//! El texto que resume una matriz. Primero, qué encontró cada estudio, escrito leyendo solo lo suyo; después, en qué coinciden y en qué no,
//! diciendo siempre cuáles y en qué. Nada se da por común sin preguntárselo a cada uno de los estudios que se citan.
use super::completa;
use super::contradicciones::{parejas, se_contradicen, Hallazgo};
use crate::estado::App;
use crate::ia::{Ia, SIN_FORMATO};
use crate::juez::{self, Pieza, Veredicto};
use crate::preguntar::{self, Apoyo, Frase};
use crate::texto;
use serde_json::{json, Value};
use std::collections::{BTreeMap, BTreeSet};
use std::sync::Arc;

const UNO: &str = "Te doy lo que se sabe de UN estudio. Escribe en IDIOMA, con estilo académico, una sola oración de 40 palabras como mucho con lo que encontró: su resultado principal, con su cifra si la hay, y en quiénes.
Conserva las condiciones del resultado (la edad, el grupo, el momento de la medida); si cambia con ellas, di qué pasó en cada caso. No nombres a los autores ni empieces por «el estudio encontró». No digas que algo causa, reduce o mejora si solo se asocia. No añadas nada que no esté en el texto.";

const COMUN: &str = "Tienes lo que encontró cada estudio de una tabla, numerado. Busca en qué coinciden: resultados que son ciertos de DOS o más estudios a la vez, sobre lo mismo.
- estudios: los números de los que lo encontraron.
- frase: eso que encontraron TODOS ellos, en IDIOMA y en 25 palabras como mucho, sin números de estudio ni autores.
Mirar el mismo tema no es coincidir. No sirven las frases generales («abordan el propósito de vida»). Lo normal es que haya una o ninguna: si no hay, deja la lista vacía.";

/// Hasta cuántos estudios se escribe uno a uno, y se lee también el resumen del artículo: la celda sola pierde las condiciones.
const UNO_A_UNO: usize = 12;
/// Parejas que se comparan, como mucho, para ver si se contradicen.
const PAREJAS: usize = 6;
const CABEN: usize = 20_000;

struct Estudio<'a> {
    fila: &'a Value,
    /// Todo lo que se sabe de él: es lo que lee el modelo y contra lo que se comprueba.
    texto: String,
    /// Su resultado, tal como está en la tabla.
    hallazgo: Hallazgo,
}

/// Texto de una fila para el modelo y para comprobar después lo que escriba. Solo entran celdas comprobadas o corregidas.
fn fila_en_texto(f: &Value, columnas: &Value) -> Option<String> {
    let mut s = format!("{} ({}). {}", f["autores"].as_str().unwrap_or("").split(';').next().unwrap_or("").trim(), f["anio"].as_i64().map(|a| a.to_string()).unwrap_or("s. f.".into()), f["titulo"].as_str().unwrap_or(""));
    let mut alguna = false;
    for c in columnas.as_array().into_iter().flatten() {
        if let Some((valor, cita)) = celda(f, c) {
            alguna = true;
            s.push_str(&format!("\n- {}: {valor}", c["nombre"].as_str().unwrap_or("")));
            if !cita.is_empty() {
                s.push_str(&format!(" («{}»)", cita.chars().take(220).collect::<String>()));
            }
        }
    }
    alguna.then_some(s)
}

/// El valor y la cita de una celda, si está comprobada o corregida.
fn celda<'a>(f: &'a Value, c: &Value) -> Option<(&'a str, &'a str)> {
    let x = &f["celdas"][c["id"].as_str().unwrap_or("")];
    let valor = x["valor"].as_str().unwrap_or("").trim();
    (matches!(x["estado"].as_str(), Some("comprobada" | "corregida")) && !valor.is_empty()).then(|| (valor, x["cita"].as_str().unwrap_or("")))
}

/// Lo que encontró el estudio: su resultado principal o, si la tabla no lo tiene, la celda más larga.
fn hallazgo(f: &Value, columnas: &Value) -> Hallazgo {
    let cols = || columnas.as_array().into_iter().flatten();
    let suya = cols().filter(|c| c["id"] == "resultado").find_map(|c| celda(f, c)).or_else(|| cols().filter_map(|c| celda(f, c)).max_by_key(|x| x.0.chars().count())).unwrap_or(("", ""));
    Hallazgo { doc: f["id"].as_i64().unwrap_or(0), valor: suya.0.into(), cita: suya.1.into() }
}

fn citas(v: &[usize]) -> String {
    v.iter().map(|n| format!("[{n}]")).collect()
}

fn frase(t: &str, v: &[usize], apoyo: &str) -> Frase {
    let t = preguntar::sin_citas(t);
    let texto = format!("{} {}.", t.trim().trim_end_matches(['.', ' ']), citas(v));
    Frase { texto, citas: v.to_vec(), estado: Veredicto::Respalda.id().into(), apoyo: (!apoyo.is_empty()).then(|| Apoyo { fuente: v[0], texto: apoyo.into() }), ..Default::default() }
}

/// «longitudinal [1][4]; transversal [2]»: el diseño de cada uno sale de la tabla, sin IA. Solo si los hay de varias clases y son pocas palabras.
fn disenos(v: &[Estudio], columnas: &Value, idioma: &str) -> Option<Frase> {
    let c = columnas.as_array()?.iter().find(|c| c["id"] == "diseno")?;
    let mut grupos: BTreeMap<String, Vec<usize>> = BTreeMap::new();
    let mut orden: Vec<String> = vec![];
    for (i, e) in v.iter().enumerate() {
        let Some((valor, _)) = celda(e.fila, c).filter(|x| x.0.split_whitespace().count() <= 6) else { continue };
        let clave = valor.trim_end_matches('.').to_lowercase();
        if !orden.contains(&clave) {
            orden.push(clave.clone());
        }
        grupos.entry(clave).or_default().push(i + 1);
    }
    let todos: Vec<usize> = orden.iter().flat_map(|k| grupos[k].clone()).collect();
    if todos.len() < 2 || idioma != "es" {
        return None;
    }
    let lista: Vec<String> = orden.iter().map(|k| format!("{k} {}", citas(&grupos[k]))).collect();
    Some(Frase { texto: format!("Por su diseño: {}.", lista.join("; ")), citas: todos, estado: Veredicto::Respalda.id().into(), corte: true, ..Default::default() })
}

/// Lo que se sabe de un estudio: lo que se dijo de él, y el texto contra el que se comprueba lo que se diga después.
pub(crate) struct Sabido {
    pub dicho: String,
    pub texto: String,
}

async fn lo_dice(ia: &Ia, t: &str, texto: &str) -> Result<bool, String> {
    Ok(juez::con_apoyo(ia, t.trim_end_matches('.'), &[Pieza { de: "", texto }], 0, String::new()).await?.veredicto == Veredicto::Respalda)
}

fn en_nombre(idioma: &str) -> &'static str {
    match idioma { "en" => "inglés (English)", "pt" => "portugués", _ => "español" }
}

/// Qué encontró un estudio, escrito leyendo solo lo suyo. Si no se confirma, lo que dice su celda, que ya estaba comprobada.
async fn uno(ia: &Ia, idioma: &str, e: &Estudio<'_>, n: usize) -> Result<Frase, String> {
    let (t, _, _) = ia.responder_reintentando(&UNO.replace("IDIOMA", en_nombre(idioma)), &e.texto, 2, |_, _| {}).await?;
    // una sola oración: «EE. UU.» no la corta
    let t = texto::frases(&preguntar::sin_citas(t.trim())).into_iter().next().unwrap_or_default();
    if t.split_whitespace().count() > 5 && lo_dice(ia, &t, &e.texto).await? {
        return Ok(frase(&t, &[n], &e.hallazgo.cita));
    }
    Ok(frase(&e.hallazgo.valor, &[n], &e.hallazgo.cita))
}

/// En qué coinciden, con los que de verdad lo dicen: se le pregunta a cada uno por separado. El estudio 1 es el primero de la lista.
pub(crate) async fn coinciden(ia: &Ia, idioma: &str, v: &[Sabido]) -> Result<Vec<Frase>, String> {
    let lista: String = v.iter().enumerate().map(|(i, e)| format!("[{}] {}\n", i + 1, preguntar::sin_citas(&e.dicho))).collect();
    let forma = json!({"type": "object", "required": ["coinciden"], "properties": {"coinciden": {"type": "array", "maxItems": 4, "items": {"type": "object", "required": ["estudios", "frase"], "properties": {
        "estudios": {"type": "array", "items": {"type": "integer", "minimum": 1, "maximum": v.len()}, "minItems": 2, "maxItems": 8}, "frase": {"type": "string"}}}}}});
    let r = match ia.json_con_forma(&COMUN.replace("IDIOMA", en_nombre(idioma)), &lista, 500, forma).await {
        Err(e) if e == SIN_FORMATO => Value::Null,
        r => r?,
    };
    let mut sal: Vec<Frase> = vec![];
    for x in r["coinciden"].as_array().into_iter().flatten() {
        let t = preguntar::sin_citas(x["frase"].as_str().unwrap_or(""));
        let cuales: BTreeSet<usize> = x["estudios"].as_array().into_iter().flatten().filter_map(|n| n.as_u64()).map(|n| n as usize).filter(|n| (1..=v.len()).contains(n)).collect();
        let mut si = vec![];
        for n in cuales {
            if t.split_whitespace().count() > 4 && lo_dice(ia, &t, &v[n - 1].texto).await? {
                si.push(n);
            }
        }
        if si.len() > 1 {
            let dentro = preguntar::segunda::en_medio(t.trim(), "");
            sal.push(frase(&match idioma { "en" => format!("They agree that {dentro}"), "pt" => format!("Coincidem em que {dentro}"), _ => format!("Coinciden en que {dentro}") }, &si, ""));
        }
    }
    preguntar::sin_repetir(&mut sal, true);
    Ok(sal)
}

/// Las parejas que responden lo contrario a la misma pregunta, con el mismo comparador que «Contradicciones».
pub(crate) async fn se_oponen(ia: &Ia, idioma: &str, v: &[Hallazgo], maximo: usize) -> Result<Vec<Frase>, String> {
    let textos: Vec<String> = v.iter().map(|e| e.valor.clone()).collect();
    let vectores = ia.vectores(&textos).await.unwrap_or_default();
    let mut sal = vec![];
    for (a, b) in parejas(&vectores).into_iter().take(maximo) {
        if let Some(p) = se_contradicen(ia, &v[a], &v[b]).await? {
            let t = match idioma { "en" => format!("They give opposite answers to the same question, “{p}”"), "pt" => format!("Respondem o contrário à mesma pergunta, «{p}»"), _ => format!("Responden lo contrario a la misma pregunta, «{p}»") };
            sal.push(frase(&t, &[a + 1, b + 1], ""));
        }
    }
    Ok(sal)
}

/// Síntesis escrita a partir de las filas, con cada frase comprobada contra las filas que cita.
pub async fn sintesis(app: &Arc<App>, id: i64, filas: &[i64], idioma: &str) -> Result<Value, String> {
    let m = app.bd(move |c| completa(c, id)).await.map_err(|e| e.1)?;
    let mut elegidas: Vec<Estudio> = m["filas"]
        .as_array()
        .into_iter()
        .flatten()
        .filter(|f| filas.is_empty() || f["id"].as_i64().is_some_and(|d| filas.contains(&d)))
        .filter_map(|f| fila_en_texto(f, &m["columnas"]).map(|texto| Estudio { fila: f, texto, hallazgo: hallazgo(f, &m["columnas"]) }))
        .collect();
    if elegidas.len() < 2 {
        return Err("Hacen falta al menos dos filas con celdas comprobadas.".into());
    }
    let habia = elegidas.len();
    let uno_a_uno = habia <= UNO_A_UNO;
    if uno_a_uno {
        let ids: Vec<i64> = elegidas.iter().map(|e| e.hallazgo.doc).collect();
        let resumenes = app.bd(move |c| Ok(ids.iter().map(|d| c.query_row("SELECT resumen FROM documentos WHERE id=?", [d], |r| r.get::<_, String>(0))).collect::<Result<Vec<_>, _>>()?)).await.map_err(|e| e.1)?;
        for (e, r) in elegidas.iter_mut().zip(resumenes).filter(|(_, r)| r.chars().count() > 100) {
            e.texto.push_str(&format!("\n- Resumen del artículo: {}", r.chars().take(1800).collect::<String>()));
        }
    } else {
        // con muchos solo se lee su resultado: hasta donde quepan
        let mut largo = 0;
        elegidas.retain(|e| { largo += e.hallazgo.valor.len() + 8; largo <= CABEN });
    }
    let ia = app.ia("Resumir una matriz de evidencia");
    let mut frases: Vec<Frase> = disenos(&elegidas, &m["columnas"], idioma).into_iter().collect();
    let mut dicho = vec![];
    for n in 1..=if uno_a_uno { elegidas.len() } else { 0 } {
        dicho.push(uno(&ia, idioma, &elegidas[n - 1], n).await?);
    }
    let sabidos: Vec<Sabido> = elegidas.iter().enumerate().map(|(i, e)| Sabido { dicho: dicho.get(i).map_or(e.hallazgo.valor.clone(), |f| f.texto.clone()), texto: e.texto.clone() }).collect();
    let comun = coinciden(&ia, idioma, &sabidos).await?;
    let hallazgos: Vec<Hallazgo> = elegidas.iter().map(|e| e.hallazgo.clone()).collect();
    let distinto = se_oponen(&ia, idioma, &hallazgos, PAREJAS).await?;
    if !uno_a_uno {
        // los que no coinciden con nadie, con lo que dice su celda
        let fuera = (1..=elegidas.len()).filter(|n| comun.iter().chain(&distinto).all(|f| !f.citas.contains(n)));
        dicho = fuera.map(|n| frase(&elegidas[n - 1].hallazgo.valor, &[n], &elegidas[n - 1].hallazgo.cita)).collect();
    }
    if let Some(u) = dicho.last_mut() {
        u.corte = true;
    }
    let nada = comun.is_empty() && distinto.is_empty();
    // con muchos, primero lo que comparten: lo de cada uno, detrás
    if uno_a_uno { frases.extend(dicho); frases.extend(comun); frases.extend(distinto) } else { frases.extend(comun); frases.extend(distinto); frases.extend(dicho) }
    if nada {
        let t = match idioma {
            "en" => "No shared or opposite finding could be confirmed: each study looked at something different.",
            "pt" => "Não se pôde confirmar nenhum resultado comum nem contrário: cada estudo olhou para algo diferente.",
            _ => "No se pudo confirmar ningún resultado común ni contrario: cada estudio miró algo distinto.",
        };
        frases.push(Frase { texto: t.into(), estado: "aviso".into(), ..Default::default() });
    }
    crate::usos::anotar(app, "Resumir una matriz de evidencia", m["nombre"].as_str().unwrap_or("")).await;
    let fuentes: Vec<Value> = elegidas.iter().enumerate().map(|(i, e)| json!({"n": i + 1, "doc_id": e.fila["id"], "titulo": e.fila["titulo"], "autores": e.fila["autores"], "anio": e.fila["anio"], "texto": e.texto})).collect();
    let aviso = (elegidas.len() < habia).then(|| format!("Solo cupieron {} de {habia} filas: elige menos documentos o menos columnas.", elegidas.len()));
    Ok(json!({"texto": preguntar::montar(&frases), "frases": frases, "recuento": preguntar::contar(&frases), "fuentes": fuentes, "aviso": aviso}))
}

#[cfg(test)]
mod pruebas {
    use super::*;

    #[test]
    fn el_diseno_sale_de_la_tabla() {
        let cols = json!([{"id": "diseno", "nombre": "Diseño"}, {"id": "resultado", "nombre": "Resultado"}]);
        let fila = |id: i64, d: &str, estado: &str| json!({"id": id, "autores": "Hill, P.; Otro, A.", "anio": 2020, "titulo": "Obra", "celdas": {"diseno": {"valor": d, "estado": estado, "cita": ""}, "resultado": {"valor": "Se asoció con menos riesgo", "estado": "comprobada", "cita": "It was associated"}}});
        let filas = [fila(1, "Longitudinal.", "comprobada"), fila(2, "transversal", "corregida"), fila(3, "longitudinal", "comprobada"), fila(4, "cualitativo", "revisar")];
        let v: Vec<Estudio> = filas.iter().map(|f| Estudio { fila: f, texto: fila_en_texto(f, &cols).unwrap(), hallazgo: hallazgo(f, &cols) }).collect();
        assert_eq!(v[0].texto, "Hill, P. (2020). Obra\n- Diseño: Longitudinal.\n- Resultado: Se asoció con menos riesgo («It was associated»)");
        assert_eq!((v[3].hallazgo.doc, v[3].hallazgo.valor.as_str(), v[3].hallazgo.cita.as_str()), (4, "Se asoció con menos riesgo", "It was associated"));
        let d = disenos(&v, &cols, "es").unwrap();
        assert_eq!((d.texto.as_str(), d.citas), ("Por su diseño: longitudinal [1][3]; transversal [2].", vec![1, 3, 2]));
        assert!(disenos(&v[..1], &cols, "es").is_none() && disenos(&v, &json!([]), "es").is_none());
        assert_eq!(frase("Se asoció con menos riesgo [9].", &[2, 3], "").texto, "Se asoció con menos riesgo [2][3].");
    }
}
