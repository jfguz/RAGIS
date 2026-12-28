//! Evaluación reproducible de la búsqueda y de Preguntar contra un conjunto de referencia («oro»).
//!
//! `rust-ragis eval [--oro eval/oro-borrador.json] [--particion ajuste|reservada|todas] [--solo-busqueda]
//!                  [--etiqueta nombre] [--modelo m] [--comprobar-oro]`
//! `rust-ragis eval --exportar-calibracion eval/resultados/<detalle>.json [--n 60]`
//! `rust-ragis eval --calibrar eval/calibracion-borrador.json`
//! `rust-ragis eval --juez eval/juez-casos.json [--particion ajuste|reserva|todas]`
//! `rust-ragis eval --contradicciones eval/contradicciones.json [--particion parejas|nuevas|reserva|todas]`
//! `rust-ragis eval --cribado listas.json` (las hace `scripts/eval_cribado.py`)
//!
//! No guarda nada en el historial de preguntas: solo lee la base.
use crate::{biblioteca, busqueda, estado::App, preguntar, texto};
use serde_json::{json, Value};
use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::time::Instant;

mod calibracion;
mod cribado;
mod respuesta;
pub use calibracion::*;
pub use cribado::cribado;

/// Texto comparable: sin acentos, en minúsculas y con la puntuación cambiada por espacios.
/// Minúsculas sin acentos ni signos; los decimales quedan unidos con punto («0,87» → «0.87»).
pub fn plano(s: &str) -> String {
    let n = texto::normalizar(s);
    let c: Vec<char> = n.chars().collect();
    let mut t = String::with_capacity(n.len());
    for (i, &x) in c.iter().enumerate() {
        let decimal = matches!(x, '.' | ',') && i > 0 && c[i - 1].is_ascii_digit() && c.get(i + 1).is_some_and(|d| d.is_ascii_digit());
        t.push(if decimal { '.' } else if x.is_alphanumeric() { x } else { ' ' });
    }
    t.split_whitespace().collect::<Vec<_>>().join(" ")
}

/// Fragmento de evidencia. El conjunto privado guarda el texto («fragmento»); el que se publica guarda solo su huella
/// («fragmento_sha256» del texto normalizado con `plano` y «fragmento_largo» en caracteres), para no distribuir texto
/// de los artículos. Las dos formas encuentran los mismos pasajes.
#[derive(Debug, Clone, PartialEq)]
pub enum Fragmento {
    Texto(String),
    Huella { largo: usize, sha: String },
}

impl Fragmento {
    pub fn de(ev: &Value) -> Option<Fragmento> {
        if let Some(t) = ev["fragmento"].as_str() {
            let p = plano(t);
            return (!p.is_empty()).then_some(Fragmento::Texto(p));
        }
        let sha = ev["fragmento_sha256"].as_str()?.to_lowercase();
        let largo = ev["fragmento_largo"].as_u64()? as usize;
        (largo > 0).then_some(Fragmento::Huella { largo, sha })
    }

    /// ¿Está en el texto (ya pasado por `plano`)?
    pub fn en(&self, plano_pasaje: &str) -> bool {
        match self {
            Fragmento::Texto(f) => plano_pasaje.contains(f.as_str()),
            Fragmento::Huella { largo, sha } => {
                let cs: Vec<char> = plano_pasaje.chars().collect();
                cs.len() >= *largo && cs.windows(*largo).any(|w| crate::util::sha256(w.iter().collect::<String>().as_bytes()) == *sha)
            }
        }
    }
}

/// Copia del conjunto de referencia sin el texto de los artículos: cada «fragmento» se cambia por su huella.
pub fn oro_con_huellas(oro: &Value) -> Value {
    let mut o = oro.clone();
    for q in o["preguntas"].as_array_mut().into_iter().flatten() {
        for ev in q["evidencia"].as_array_mut().into_iter().flatten() {
            if let Some(t) = ev.get("fragmento").and_then(Value::as_str).map(plano) {
                let m = ev.as_object_mut().expect("evidencia es un objeto");
                m.remove("fragmento");
                m.insert("fragmento_sha256".into(), json!(crate::util::sha256(t.as_bytes())));
                m.insert("fragmento_largo".into(), json!(t.chars().count()));
            }
        }
    }
    if let Some(m) = o.as_object_mut() {
        m.insert(
            "fragmentos".into(),
            json!("Cada fragmento de evidencia se publica como huella SHA-256 de su texto normalizado (minúsculas, sin acentos ni signos), no como texto, para no distribuir texto de los artículos. `rust-ragis eval` encuentra el pasaje igual con la huella o con el texto."),
        );
    }
    o
}

/// ¿Contiene la respuesta alguna variante del hecho? (las variantes valen como comienzo de palabra)
pub fn cumple(respuesta_plana: &str, variantes: &[String]) -> bool {
    let r = format!(" {respuesta_plana} ");
    variantes.iter().any(|v| {
        let v = plano(v);
        if v.is_empty() {
            return false;
        }
        // una cifra vale entera: «0.8» no es «0.87» ni «18» es «180»
        let numero = v.ends_with(|c: char| c.is_ascii_digit());
        let aguja = format!(" {v}");
        r.match_indices(&aguja).any(|(i, _)| !numero || !r[i + aguja.len()..].starts_with(|c: char| c.is_ascii_digit() || c == '.'))
    })
}

fn percentil(v: &mut [f64], p: f64) -> Option<f64> {
    if v.is_empty() {
        return None;
    }
    v.sort_by(|a, b| a.partial_cmp(b).unwrap_or(std::cmp::Ordering::Equal));
    let i = ((v.len() as f64 - 1.0) * p).round() as usize;
    Some((v[i] * 100.0).round() / 100.0)
}

fn media(v: &[f64]) -> Option<f64> {
    (!v.is_empty()).then(|| (v.iter().sum::<f64>() / v.len() as f64 * 1000.0).round() / 1000.0)
}

pub struct Opciones {
    pub oro: PathBuf,
    pub particion: String,
    pub solo_busqueda: bool,
    pub etiqueta: String,
    pub modelo: Option<String>,
    pub comprobar_oro: bool,
    /// No pasar el verificador (para medir solo la respuesta).
    pub sin_juez: bool,
    /// Con el ciclo entero (reparte, busca otra vez, dice qué falta), como en el modo Agente.
    pub agente: bool,
    /// Instrucciones del modelo distintas de las de RAGIS (archivo de texto), para probar variantes.
    pub sistema: Option<String>,
}

fn leer(ruta: &Path) -> Result<Value, String> {
    let t = std::fs::read_to_string(ruta).map_err(|e| format!("No se pudo leer {}: {e}", ruta.display()))?;
    serde_json::from_str(&t).map_err(|e| format!("{} no es JSON válido: {e}", ruta.display()))
}

fn variantes(v: &Value) -> Vec<Vec<String>> {
    v.as_array().into_iter().flatten().map(|g| g.as_array().into_iter().flatten().filter_map(|x| x.as_str().map(String::from)).collect()).collect()
}

/// Comprueba que cada fragmento de evidencia existe en la base y en qué documento y página está.
pub async fn comprobar_oro(app: &Arc<App>, oro: &Value) -> Result<Vec<Value>, String> {
    let pasajes: Vec<(i64, i64, Option<i64>, String)> = app
        .bd(|c| {
            let mut st = c.prepare("SELECT id, doc_id, pagina, texto FROM pasajes")?;
            let v = st.query_map([], |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?, r.get::<_, String>(3)?)))?.collect::<Result<Vec<_>, _>>()?;
            Ok(v)
        })
        .await
        .map_err(|e| e.1)?;
    let planos: Vec<String> = pasajes.iter().map(|p| plano(&p.3)).collect();
    let mut problemas = vec![];
    for q in oro["preguntas"].as_array().into_iter().flatten() {
        for ev in q["evidencia"].as_array().into_iter().flatten() {
            let Some(f) = Fragmento::de(ev) else {
                problemas.push(json!({"id": q["id"], "problema": "evidencia sin fragmento ni huella"}));
                continue;
            };
            let doc = ev["doc_id"].as_i64();
            // primero en el documento indicado (con huellas, recorrer toda la base es lento); si no está, en todos
            let buscar = |solo_doc: bool| -> Vec<(i64, Option<i64>)> {
                pasajes.iter().zip(&planos).filter(|(p, t)| (!solo_doc || Some(p.1) == doc) && f.en(t)).map(|(p, _)| (p.1, p.2)).collect()
            };
            let mut donde = buscar(true);
            if donde.is_empty() {
                donde = buscar(false);
            }
            let pagina = ev["pagina"].as_i64();
            if donde.is_empty() {
                problemas.push(json!({"id": q["id"], "problema": "el fragmento no está en ningún pasaje"}));
            } else if !donde.iter().any(|(d, _)| Some(*d) == doc) {
                problemas.push(json!({"id": q["id"], "problema": "el fragmento está en otro documento", "encontrado": donde}));
            } else if pagina.is_some() && !donde.iter().any(|(d, p)| Some(*d) == doc && *p == pagina) {
                problemas.push(json!({"id": q["id"], "problema": "la página no coincide", "encontrado": donde}));
            }
        }
    }
    Ok(problemas)
}

/// Ejecuta el conjunto (o una partición) y devuelve (detalle, resumen).
pub async fn ejecutar(app: &Arc<App>, op: &Opciones) -> Result<(Value, Value), String> {
    let oro = leer(&op.oro)?;
    let problemas = comprobar_oro(app, &oro).await?;
    let preguntas: Vec<&Value> = oro["preguntas"]
        .as_array()
        .ok_or("El archivo de referencia no tiene «preguntas».")?
        .iter()
        .filter(|q| op.particion == "todas" || q["particion"] == op.particion.as_str())
        .collect();
    let cfg = app.cfg();
    let ia = match &op.modelo {
        Some(m) => crate::ia::Ia::nuevo(app.http.clone(), &cfg.ollama, m, &cfg.modelo_vectores),
        None => app.ia(""),
    };
    let modelo = op.modelo.clone().unwrap_or(cfg.modelo_chat.clone());
    let mut filas = vec![];
    for (i, q) in preguntas.iter().enumerate() {
        let pregunta = q["pregunta"].as_str().unwrap_or("").to_string();
        let sin_respuesta = q["sin_respuesta"].as_bool().unwrap_or(false);
        let fragmentos: Vec<Fragmento> = q["evidencia"].as_array().into_iter().flatten().filter_map(Fragmento::de).collect();
        let es_evidencia = |t: &str| {
            let p = plano(t);
            fragmentos.iter().any(|f| f.en(&p))
        };
        eprintln!("[{}/{}] {} {}", i + 1, preguntas.len(), q["id"].as_str().unwrap_or(""), pregunta);

        // 1. recuperación (los 10 primeros, como mucho 3 pasajes por documento)
        let t0 = Instant::now();
        let r = busqueda::buscar(app, &pregunta, 10, None, 3).await.map_err(|e| e.1)?;
        let ms_busqueda = t0.elapsed().as_secs_f64() * 1000.0;
        let puesto = r.encontrados.iter().position(|e| es_evidencia(&e.pasaje.texto)).map(|x| x + 1);

        // el dato de la respuesta, en un pasaje del documento correcto: no depende de cómo se extrajo el texto del PDF
        let datos = variantes(&q["hechos"]);
        let suyos: Vec<i64> = q["evidencia"].as_array().into_iter().flatten().filter_map(|e| e["doc_id"].as_i64()).collect();
        let puesto_dato = r.encontrados.iter().position(|e| {
            let t = plano(&e.pasaje.texto);
            suyos.contains(&e.pasaje.doc_id) && !datos.is_empty() && datos.iter().all(|g| cumple(&t, g))
        });

        let mut fila = json!({
            "puesto_dato": puesto_dato.map(|x| x + 1),
            "id": q["id"], "particion": q["particion"], "lote": q["lote"].as_i64().unwrap_or(1), "pregunta": pregunta, "sin_respuesta": sin_respuesta,
            "puesto_evidencia": puesto, "ms_busqueda": ms_busqueda.round(), "modo_busqueda": r.modo,
            "recuperados": r.encontrados.iter().map(|e| json!({"pasaje_id": e.pasaje.id, "doc_id": e.pasaje.doc_id, "pagina": e.pasaje.pagina})).collect::<Vec<_>>(),
        });
        if op.solo_busqueda {
            filas.push(fila);
            continue;
        }

        // 2. respuesta completa, igual que en la interfaz, sin guardarla
        let t1 = Instant::now();
        let r = if op.agente { respuesta::con_agente(app, &ia, &pregunta).await } else { respuesta::rapida(app, &ia, op, &pregunta).await };
        let respuesta::Contestada { respuesta, borrador, frases, fuentes, parecido, idioma, tiempos, reintentos, detalle } = match r {
            Ok(c) => c,
            Err(e) => {
                eprintln!("  FALLO: {e}");
                fila["fallo"] = json!(e);
                fila["correccion"] = json!(if sin_respuesta { None } else { Some(0.0) });
                fila["abstiene"] = json!(false);
                filas.push(fila);
                continue;
            }
        };
        fila["tiempos"] = tiempos;
        fila["reintentos"] = json!(reintentos);
        if !detalle.is_null() {
            fila["detalle"] = detalle;
        }
        let textos: Vec<&str> = fuentes.iter().map(|(_, t)| t.as_str()).collect();
        let segundos = t1.elapsed().as_secs_f64();
        let con_cita = frases.iter().filter(|f| !f.citas.is_empty() && !f.quitada).count();
        // se abstiene si no cita nada o si empieza con la frase de negativa que piden las instrucciones (a veces la
        // explica después citando lo que sí dicen los pasajes)
        let niega = plano(&respuesta).starts_with(&plano(preguntar::negativa(idioma)));
        let abstiene = fuentes.is_empty() || con_cita == 0 || niega;
        let cita_evidencia = frases.iter().filter(|f| !f.quitada).flat_map(|f| f.citas.iter()).any(|&c| c >= 1 && c <= textos.len() && es_evidencia(textos[c - 1]));
        let grupos = variantes(&q["hechos"]);
        let rp = plano(&respuesta);
        let cumplidos = grupos.iter().filter(|g| cumple(&rp, g)).count();
        let correccion = if sin_respuesta || grupos.is_empty() { None } else { Some(cumplidos as f64 / grupos.len() as f64) };
        fila["respuesta"] = json!(respuesta);
        fila["segundos"] = json!((segundos * 100.0).round() / 100.0);
        fila["borrador"] = json!(borrador);
        fila["recuento"] = json!(preguntar::contar(&frases));
        fila["parecido"] = json!(parecido);
        fila["abstiene"] = json!(abstiene);
        fila["cita_evidencia"] = json!(cita_evidencia);
        fila["evidencia_en_contexto"] = json!(textos.iter().any(|t| es_evidencia(t)));
        fila["correccion"] = json!(correccion);
        fila["frases"] = json!(frases);
        fila["fuentes"] = json!(fuentes.iter().map(|(id, _)| id).collect::<Vec<_>>());
        filas.push(fila);
    }
    let resumen = resumir(&filas, op, &modelo, &cfg, problemas.len());
    let detalle = json!({"resumen": resumen, "problemas_oro": problemas, "filas": filas});
    Ok((detalle, resumen))
}

fn resumir(filas: &[Value], op: &Opciones, modelo: &str, cfg: &crate::config::Config, problemas: usize) -> Value {
    let mut s = resumir_filas(filas, op, modelo, cfg, problemas);
    // el lote 1 son las preguntas del conjunto inicial: las únicas comparables con la línea base de la fase 1
    let lote1: Vec<Value> = filas.iter().filter(|f| f["lote"].as_i64().unwrap_or(1) == 1).cloned().collect();
    if lote1.len() < filas.len() {
        let l = resumir_filas(&lote1, op, modelo, cfg, problemas);
        let mut m = serde_json::Map::new();
        for k in ["preguntas_con_respuesta", "recall_5", "recall_10", "mrr", "correccion_media", "respuestas_exactas", "evidencia_en_contexto", "abstencion_indebida", "respuesta_s_p50"] {
            if !l[k].is_null() {
                m.insert(k.into(), l[k].clone());
            }
        }
        s["lote_1"] = Value::Object(m);
    }
    s
}

/// Intervalo de confianza del 95 % de la media por *bootstrap* percentil (2000 remuestreos, semilla fija: el mismo
/// resultado siempre). Con muestras chicas el intervalo es ancho, y eso es lo que hay que ver: ver docs/VALIDACION.md.
pub fn ic_bootstrap(v: &[f64]) -> [f64; 2] {
    if v.is_empty() {
        return [0.0, 0.0];
    }
    let mut estado: u64 = 0x9E37_79B9_7F4A_7C15;
    let mut siguiente = || {
        estado ^= estado << 13;
        estado ^= estado >> 7;
        estado ^= estado << 17;
        estado
    };
    let mut medias: Vec<f64> = (0..2000).map(|_| (0..v.len()).map(|_| v[(siguiente() % v.len() as u64) as usize]).sum::<f64>() / v.len() as f64).collect();
    medias.sort_by(|a, b| a.partial_cmp(b).unwrap_or(std::cmp::Ordering::Equal));
    let r = |x: f64| (x * 1000.0).round() / 1000.0;
    [r(medias[(medias.len() as f64 * 0.025) as usize]), r(medias[(medias.len() as f64 * 0.975) as usize - 1])]
}

fn resumir_filas(filas: &[Value], op: &Opciones, modelo: &str, cfg: &crate::config::Config, problemas: usize) -> Value {
    let con: Vec<&Value> = filas.iter().filter(|f| !f["sin_respuesta"].as_bool().unwrap_or(false)).collect();
    let sin: Vec<&Value> = filas.iter().filter(|f| f["sin_respuesta"].as_bool().unwrap_or(false)).collect();
    let puesto = |f: &&Value| f["puesto_evidencia"].as_u64();
    let n = con.len().max(1) as f64;
    let recall = |k: u64| (con.iter().filter(|f| puesto(f).is_some_and(|p| p <= k)).count() as f64 / n * 1000.0).round() / 1000.0;
    let mrr = (con.iter().map(|f| puesto(f).map(|p| 1.0 / p as f64).unwrap_or(0.0)).sum::<f64>() / n * 1000.0).round() / 1000.0;
    let mut ms: Vec<f64> = filas.iter().filter_map(|f| f["ms_busqueda"].as_f64()).collect();
    let uno_si = |c: bool| if c { 1.0 } else { 0.0 };
    let mut ic = serde_json::Map::new();
    ic.insert("recall_5".into(), json!(ic_bootstrap(&con.iter().map(|f| uno_si(puesto(f).is_some_and(|p| p <= 5))).collect::<Vec<_>>())));
    ic.insert("mrr".into(), json!(ic_bootstrap(&con.iter().map(|f| puesto(f).map(|p| 1.0 / p as f64).unwrap_or(0.0)).collect::<Vec<_>>())));
    let mut s = json!({
        "fecha": crate::util::ahora(), "etiqueta": op.etiqueta, "particion": op.particion, "oro": op.oro.display().to_string(),
        "modelo_respuestas": modelo, "modo": if op.agente { "agente" } else { "rapida" }, "modelo_vectores": cfg.modelo_vectores, "pasajes_contexto": cfg.pasajes_contexto, "similitud_minima": cfg.similitud_minima,
        "parecido_ajeno": cfg.parecido_ajeno, "contexto_en_vectores": cfg.contexto_en_vectores,
        "instrucciones": if op.sistema.is_some() { "variante" } else { "RAGIS" }, "verificador": if op.sin_juez { "ninguno" } else { "juez" },
        "preguntas_con_respuesta": con.len(), "preguntas_sin_respuesta": sin.len(), "problemas_en_oro": problemas,
        "dato_en_5": con.iter().filter(|f| f["puesto_dato"].as_u64().is_some_and(|p| p <= 5)).count(),
        "dato_en_8": con.iter().filter(|f| f["puesto_dato"].as_u64().is_some_and(|p| p <= 8)).count(),
        "recall_5": recall(5), "recall_10": recall(10), "mrr": mrr,
        "busqueda_ms_p50": percentil(&mut ms.clone(), 0.5), "busqueda_ms_p95": percentil(&mut ms, 0.95),
    });
    if !op.solo_busqueda {
        let respondidas: Vec<&&Value> = con.iter().filter(|f| !f["abstiene"].as_bool().unwrap_or(true)).collect();
        let fr = |c: &dyn Fn(&Value) -> bool, v: &[&Value]| (v.iter().filter(|f| c(f)).count() as f64 / v.len().max(1) as f64 * 1000.0).round() / 1000.0;
        let mut seg: Vec<f64> = filas.iter().filter_map(|f| f["segundos"].as_f64()).collect();
        let corr: Vec<f64> = con.iter().map(|f| f["correccion"].as_f64().unwrap_or(0.0)).collect();
        s["correccion_media"] = json!(media(&corr));
        ic.insert("correccion_media".into(), json!(ic_bootstrap(&corr)));
        ic.insert("abstencion_correcta".into(), json!(ic_bootstrap(&sin.iter().map(|f| uno_si(f["abstiene"].as_bool().unwrap_or(false))).collect::<Vec<_>>())));
        s["respuestas_exactas"] = json!(fr(&|f| f["correccion"].as_f64() == Some(1.0), &con));
        // por frase: todas las de las respuestas juntas, y cuántas respuestas tienen alguna sin respaldo
        let suma = |k: &str| respondidas.iter().filter_map(|f| f["recuento"][k].as_u64()).sum::<u64>() as f64;
        let total = suma("respalda") + suma("contradice") + suma("no_consta") + suma("sin_cita");
        if total > 0.0 {
            let r3 = |x: f64| (x * 1000.0).round() / 1000.0;
            s["frases_respaldadas"] = json!(r3(suma("respalda") / total));
            s["frases_no_constan"] = json!(r3((suma("no_consta") + suma("contradice")) / total));
            s["frases_sin_cita"] = json!(r3(suma("sin_cita") / total));
            s["frases_corregidas"] = json!(suma("corregidas"));
            s["frases_quitadas"] = json!(suma("quitadas"));
        }
        s["cita_la_evidencia"] = json!(fr(&|f| f["cita_evidencia"].as_bool().unwrap_or(false), &con));
        s["evidencia_en_contexto"] = json!(fr(&|f| f["evidencia_en_contexto"].as_bool().unwrap_or(false), &con));
        s["abstencion_correcta"] = json!(fr(&|f| f["abstiene"].as_bool().unwrap_or(false), &sin));
        s["abstencion_indebida"] = json!(fr(&|f| f["abstiene"].as_bool().unwrap_or(false), &con));
        s["fallos"] = json!(filas.iter().filter(|f| f.get("fallo").is_some()).count());
        for (k, nombre) in [("carga_s", "carga_s_p50"), ("lectura_s", "lectura_s_p50"), ("redaccion_s", "redaccion_s_p50"), ("verificacion_s", "verificacion_s_p50"), ("busqueda_s", "busqueda_preguntar_s_p50")] {
            let mut x: Vec<f64> = filas.iter().filter_map(|f| f["tiempos"][k].as_f64()).collect();
            s[nombre] = json!(percentil(&mut x, 0.5));
        }
        s["reintentos"] = json!(filas.iter().filter_map(|f| f["reintentos"].as_u64()).sum::<u64>());
        s["respuesta_s_p50"] = json!(percentil(&mut seg.clone(), 0.5));
        s["respuesta_s_p95"] = json!(percentil(&mut seg, 0.95));
    }
    s["ic95_bootstrap"] = Value::Object(ic);
    s
}


pub fn imprimir(r: &Value) {
    let campos = [
        ("dato_en_5", "Preguntas con el dato entre los 5 primeros"), ("dato_en_8", "… entre los 8 primeros"), ("recall_5", "Recall@5"), ("recall_10", "Recall@10"), ("mrr", "MRR"), ("evidencia_en_contexto", "Evidencia en el contexto"),
        ("correccion_media", "Corrección (hechos)"), ("respuestas_exactas", "Respuestas con todos los hechos"), ("frases_respaldadas", "Frases que la fuente respalda"), ("frases_no_constan", "Frases que no constan"), ("frases_sin_cita", "Frases sin cita"), ("frases_corregidas", "Frases corregidas"), ("frases_quitadas", "Frases quitadas"),
        ("cita_la_evidencia", "Cita el pasaje de evidencia"), ("abstencion_correcta", "Se abstiene sin respuesta"), ("abstencion_indebida", "Se abstiene con respuesta"),
        ("fallos", "Preguntas fallidas (Ollama)"), ("reintentos", "Reintentos"), ("carga_s_p50", "Carga del modelo p50 (s)"), ("lectura_s_p50", "Lectura p50 (s)"), ("redaccion_s_p50", "Redacción p50 (s)"), ("verificacion_s_p50", "Verificación p50 (s)"), ("busqueda_ms_p50", "Búsqueda p50 (ms)"), ("busqueda_ms_p95", "Búsqueda p95 (ms)"), ("respuesta_s_p50", "Respuesta p50 (s)"), ("respuesta_s_p95", "Respuesta p95 (s)"),
    ];
    println!("Evaluación «{}» · partición {} · {} con respuesta, {} sin respuesta · modelo {}", r["etiqueta"].as_str().unwrap_or(""), r["particion"].as_str().unwrap_or(""),
        r["preguntas_con_respuesta"], r["preguntas_sin_respuesta"], r["modelo_respuestas"].as_str().unwrap_or(""));
    if r["problemas_en_oro"].as_u64().unwrap_or(0) > 0 {
        println!("AVISO: {} fragmentos de evidencia no se encuentran tal cual en la base (ver «problemas_oro» en el detalle).", r["problemas_en_oro"]);
    }
    for (k, t) in campos {
        if !r[k].is_null() {
            println!("  {t:<34} {}", r[k]);
        }
    }
    if let Some(ic) = r["ic95_bootstrap"].as_object() {
        println!("  Intervalos del 95 % (bootstrap): {}", ic.iter().map(|(k, v)| format!("{k} {v}")).collect::<Vec<_>>().join(" · "));
    }
    if let Some(l) = r["lote_1"].as_object() {
        println!("  Lote 1 (comparable con la línea base): {}", l.iter().map(|(k, v)| format!("{k} {v}")).collect::<Vec<_>>().join(" · "));
    }
}

#[cfg(test)]
mod pruebas;
