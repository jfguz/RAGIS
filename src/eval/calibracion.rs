//! Medir al verificador: frases etiquetadas a mano y casos con respuesta conocida.
use super::*;

// ---------------------------------------------------------------- calibración del verificador

/// Prepara un archivo para etiquetar a mano: frases con cita y los pasajes que citan.
pub async fn exportar_calibracion(app: &Arc<App>, detalle: &Path, n: usize) -> Result<(Value, String), String> {
    let d = leer(detalle)?;
    let mut items = vec![];
    for f in d["filas"].as_array().into_iter().flatten() {
        let fuentes: Vec<i64> = f["fuentes"].as_array().into_iter().flatten().filter_map(Value::as_i64).collect();
        for (j, fr) in f["frases"].as_array().into_iter().flatten().enumerate() {
            let citas: Vec<usize> = fr["citas"].as_array().into_iter().flatten().filter_map(|x| x.as_u64().map(|x| x as usize)).collect();
            if citas.is_empty() || citas.iter().any(|&c| c == 0 || c > fuentes.len()) {
                continue;
            }
            items.push(json!({"id": format!("{}-{}", f["id"].as_str().unwrap_or(""), j + 1), "frase": fr["texto"], "verificador": fr["estado"],
                "pasajes": citas.iter().map(|&c| fuentes[c - 1]).collect::<Vec<_>>(), "etiqueta_humana": null}));
        }
    }
    // muestra repartida de forma regular, sin azar, para que sea reproducible
    let paso = (items.len() as f64 / n.max(1) as f64).max(1.0);
    let muestra: Vec<Value> = (0..n.min(items.len())).map(|i| items[(i as f64 * paso) as usize].clone()).collect();
    // texto para leer al etiquetar (no se guarda en el repositorio: contiene texto de los artículos)
    let ids: Vec<i64> = muestra.iter().flat_map(|m| m["pasajes"].as_array().unwrap().iter().filter_map(Value::as_i64)).collect();
    let pasajes: HashMap<i64, String> = app
        .bd(move |c| Ok(biblioteca::pasajes_por_id(c, &ids)?.into_iter().map(|p| (p.id, p.texto)).collect()))
        .await
        .map_err(|e| e.1)?;
    let mut lectura = String::new();
    for m in &muestra {
        lectura.push_str(&format!("=== {} · verificador: {}\nFRASE: {}\n", m["id"].as_str().unwrap_or(""), m["verificador"].as_str().unwrap_or(""), m["frase"].as_str().unwrap_or("")));
        for p in m["pasajes"].as_array().unwrap() {
            let id = p.as_i64().unwrap_or(0);
            lectura.push_str(&format!("--- pasaje {id}\n{}\n", pasajes.get(&id).map(String::as_str).unwrap_or("(no encontrado)")));
        }
        lectura.push('\n');
    }
    Ok((json!({"estado": "BORRADOR: etiquetas puestas por el asistente; revísalas. Valores: respalda | contradice | no_consta", "frases": muestra}), lectura))
}

pub(super) fn kappa(pares: &[(bool, bool)]) -> f64 {
    let n = pares.len() as f64;
    if n == 0.0 {
        return 0.0;
    }
    let acuerdo = pares.iter().filter(|(a, b)| a == b).count() as f64 / n;
    let pa = pares.iter().filter(|(a, _)| *a).count() as f64 / n;
    let pb = pares.iter().filter(|(_, b)| *b).count() as f64 / n;
    let azar = pa * pb + (1.0 - pa) * (1.0 - pb);
    if (1.0 - azar).abs() < 1e-12 {
        return 1.0;
    }
    ((acuerdo - azar) / (1.0 - azar) * 1000.0).round() / 1000.0
}

/// Precisión, sensibilidad y kappa del verificador frente a las etiquetas humanas.
/// Positivo = «la frase está respaldada por lo que cita». Se dan dos cortes del verificador.
pub fn calibrar(archivo: &Path) -> Result<Value, String> {
    let d = leer(archivo)?;
    let etiquetadas: Vec<(String, String)> = d["frases"]
        .as_array()
        .into_iter()
        .flatten()
        .filter_map(|f| Some((f["verificador"].as_str()?.to_string(), f["etiqueta_humana"].as_str()?.to_string())))
        .collect();
    // positivo = «la fuente respalda la frase»
    let pares: Vec<(bool, bool)> = etiquetadas.iter().map(|(v, h)| (v == "respalda", h == "respalda")).collect();
    let cuenta = |a: bool, b: bool| pares.iter().filter(|p| **p == (a, b)).count() as f64;
    let (vp, fp, fneg) = (cuenta(true, true), cuenta(true, false), cuenta(false, true));
    let r3 = |x: f64| (x * 1000.0).round() / 1000.0;
    Ok(json!({"frases_etiquetadas": pares.len(), "kappa": kappa(&pares),
              "precision": (vp + fp > 0.0).then(|| r3(vp / (vp + fp))), "sensibilidad": (vp + fneg > 0.0).then(|| r3(vp / (vp + fneg))),
              "falsos_respalda": fp, "respaldos_perdidos": fneg}))
}

/// Mide al juez con frases de las que se sabe la respuesta (`eval/juez-casos.json`).
pub async fn juez(app: &Arc<App>, archivo: &Path, particion: &str, modelo: Option<String>) -> Result<Value, String> {
    let d = leer(archivo)?;
    let cfg = app.cfg();
    let modelo = modelo.unwrap_or(cfg.modelo_chat);
    let ia = crate::ia::Ia::nuevo(app.http.clone(), &cfg.ollama, &modelo, &cfg.modelo_vectores);
    let casos: Vec<&Value> = d["casos"].as_array().ok_or("sin casos")?.iter().filter(|c| particion == "todas" || c["parte"].as_str().is_some_and(|p| particion.starts_with(p))).collect();
    if casos.is_empty() {
        return Err(format!("No hay casos en la partición «{particion}»: usa ajuste, reservada o todas."));
    }
    let (mut pares, mut exactos, mut fallos, mut segundos) = (vec![], 0, vec![], vec![]);
    for c in &casos {
        let t = Instant::now();
        let j = crate::juez::juzgar(&ia, c["afirmacion"].as_str().unwrap_or(""), &[crate::juez::Pieza { de: c["de"].as_str().unwrap_or(""), texto: c["pasaje"].as_str().unwrap_or("") }]).await?;
        segundos.push(t.elapsed().as_secs_f64());
        let (dice, es) = (j.veredicto.id(), c["esperado"].as_str().unwrap_or(""));
        pares.push((dice == "respalda", es == "respalda"));
        exactos += (dice == es) as usize;
        if (dice == "respalda") != (es == "respalda") {
            fallos.push(json!({"id": c["id"], "tipo": c["tipo"], "esperado": es, "dice": dice, "motivo": j.motivo, "afirmacion": c["afirmacion"], "pasaje": c["pasaje"]}));
        }
    }
    let falsas = pares.iter().filter(|p| !p.1).count();
    let fr = pares.iter().filter(|p| p.0 && !p.1).count();
    Ok(json!({"modelo": modelo, "particion": particion, "casos": casos.len(), "falsas": falsas, "falsos_respalda": fr, "verdaderas": casos.len() - falsas,
              "respaldos_perdidos": pares.iter().filter(|p| !p.0 && p.1).count(), "exactos_de_tres": exactos, "kappa": kappa(&pares),
              "segundos_por_caso": percentil(&mut segundos, 0.5), "fallos": fallos}))
}

/// Mide cuántas contradicciones se proponen bien entre parejas de las que se sabe la respuesta (`eval/contradicciones.json`).
pub async fn contradicciones(app: &Arc<App>, archivo: &Path, grupo: &str) -> Result<Value, String> {
    use crate::matriz::contradicciones::{se_contradicen, Hallazgo};
    let d = leer(archivo)?;
    let ia = app.ia("");
    let lado = |c: &Value| Hallazgo { doc: 0, valor: c["valor"].as_str().unwrap_or("").into(), cita: c["cita"].as_str().unwrap_or("").into() };
    let mut sal = json!({});
    for g in ["parejas", "nuevas", "reserva"].into_iter().filter(|g| grupo == "todas" || grupo == *g) {
        let (mut si, mut no, mut bien, mut falsas, mut fallos) = (0, 0, 0, 0, vec![]);
        let t = Instant::now();
        for c in d[g].as_array().into_iter().flatten() {
            let es = c["tipo"] == "si";
            let r = se_contradicen(&ia, &lado(&c["a"]), &lado(&c["b"])).await?;
            *(if es { &mut si } else { &mut no }) += 1;
            *(if es { &mut bien } else { &mut falsas }) += r.is_some() as usize;
            if r.is_some() != es {
                fallos.push(json!({"id": c["id"], "tipo": c["tipo"], "a": c["a"]["valor"], "b": c["b"]["valor"], "pregunta": r}));
            }
        }
        sal[g] = json!({"contradicciones": si, "halladas": bien, "las_demas": no, "falsas": falsas, "segundos_por_pareja": t.elapsed().as_secs_f64() / (si + no).max(1) as f64, "fallos": fallos});
    }
    Ok(sal)
}
