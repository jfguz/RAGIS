//! Matriz de evidencia: una fila por artículo, una columna por dato. Cada celda lleva su cita literal y su página; una
//! celda cuya cita no se encuentra palabra por palabra en el documento nunca se da por comprobada.
//!
//! Para cada artículo se eligen los pasajes que tratan de cada dato (por significado), el modelo local extrae valor y
//! cita por grupos de columnas, y se comprueba contra el texto. Lo hecho se guarda celda a celda: se puede parar y
//! seguir otro día.
use crate::biblioteca::{self, Pasaje};
use crate::busqueda;
use crate::estado::App;
use crate::ia::Ia;
use crate::juez;
use crate::texto;
use crate::util::{ahora, malo, no_existe, Res};
use rusqlite::{params, Connection, OptionalExtension};
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};
use std::collections::{HashMap, HashSet};
use std::sync::Arc;

mod arreglos;
mod concordancia;
pub mod contradicciones;
mod extraer;
mod instrumentos;
mod plantillas;
pub(crate) mod redactar;
pub mod segunda;
pub mod tablas;
mod usados;
pub use extraer::{completar, de_los_que_hablan_de, de_un_borrador, frase_cercana, literal};
pub use plantillas::plantillas;
pub use redactar::sintesis;

/// Columnas que se contestan con sí o no.
pub const CRITERIO_TIPO: &str = "criterio";

#[derive(Serialize, Deserialize, Debug, Clone, PartialEq)]
pub struct Columna {
    pub id: String,
    pub nombre: String,
    /// Qué se le pide al modelo.
    pub pregunta: String,
    /// serie | propia | criterio (de elegibilidad: se contesta sí, no o no consta)
    #[serde(default = "propia")]
    pub tipo: String,
}

fn propia() -> String {
    "propia".into()
}

/// Columnas de serie: (id, nombre, qué se pide, cómo se busca en el artículo, grupo que se extrae junto).
const SERIE: &[(&str, &str, &str, &str, u8)] = &[
    ("diseno", "Diseño", "tipo de estudio de este artículo: transversal, longitudinal, ensayo controlado aleatorizado, cuasiexperimental, cualitativo, revisión sistemática, metaanálisis, instrumental (validación de una escala), teórico…", "study design: cross-sectional, longitudinal, randomized trial, qualitative, systematic review, validation study, ensayo teórico", 0),
    ("n", "n", "total de participantes analizados en el estudio, solo la cifra (no un subgrupo; si son varias muestras, la de cada una); en una revisión, los estudios incluidos", "sample size, number of participants, the final sample consisted of, muestra participantes n =", 0),
    ("poblacion", "Población", "quiénes son los participantes: edad, sexo, condición, procedencia", "participants characteristics mean age women men, participantes edad media mujeres", 0),
    ("pais", "País", "país o países donde se recogieron los datos", "data were collected in country, university, region; el estudio se realizó en", 0),
    ("instrumentos", "Instrumentos", "escalas, cuestionarios, entrevistas u otros instrumentos con que se recogieron los datos, con su fiabilidad en esta muestra si la dan", "measures questionnaire scale items Cronbach's alpha reliability, instrumentos escala alfa", 1),
    ("variables", "Variables", "variables principales: cuáles se usan como predictoras y cuáles como resultado", "independent and dependent variables, predictors, outcome, mediators, covariates, variables", 1),
    ("analisis", "Análisis", "cómo se analizaron los datos (no cómo se recogieron): técnica estadística o método principal, con su nombre: regresión de Cox, ANOVA, ecuaciones estructurales, factorial, análisis temático…", "statistical analysis regression model structural equation thematic analysis, análisis de datos", 1),
    ("resultado", "Resultado principal", "lo que el estudio encontró al contestar su pregunta u objetivo principal, en una frase completa; si cambia según la edad, el grupo o el momento, lo que encontró en cada caso", "main results findings showed that associated with significant, resultados principales", 2),
    ("efecto", "Tamaño del efecto", "tamaño del efecto del resultado principal (r, β, OR, HR, d, η²…) con su intervalo o su p, tal como aparece, por ejemplo «r = .45, p < .001» u «OR = 0.71 [0.58, 0.87]»; no la fiabilidad ni la varianza de los factores", "effect size r = β = OR = HR = d = 95% CI p <", 2),
    ("limitaciones", "Limitaciones", "limitaciones que reconocen los autores", "limitations of this study, limitaciones del estudio", 2),
];

pub fn columnas_de_serie() -> Vec<Columna> {
    SERIE.iter().map(|(id, n, p, _, _)| Columna { id: id.to_string(), nombre: n.to_string(), pregunta: p.to_string(), tipo: "serie".into() }).collect()
}

/// Pone en orden las columnas que llegan: las de serie por su id; las propias, con un id sacado del nombre.
pub fn limpiar_columnas(v: Vec<Columna>) -> Res<Vec<Columna>> {
    let serie = columnas_de_serie();
    let mut sal: Vec<Columna> = vec![];
    for c in v {
        let col = match serie.iter().find(|s| s.id == c.id) {
            Some(s) => s.clone(),
            None => {
                let nombre: String = c.nombre.split_whitespace().collect::<Vec<_>>().join(" ").chars().take(80).collect();
                let pregunta: String = c.pregunta.split_whitespace().collect::<Vec<_>>().join(" ").chars().take(400).collect();
                if nombre.is_empty() && pregunta.is_empty() {
                    continue;
                }
                let nombre = if nombre.is_empty() { pregunta.chars().take(60).collect() } else { nombre };
                let pregunta = if pregunta.is_empty() { nombre.clone() } else { pregunta };
                let base: String = texto::normalizar(&nombre).split(|c: char| !c.is_ascii_alphanumeric()).filter(|x| !x.is_empty()).take(6).collect::<Vec<_>>().join("_");
                let id = if c.id.starts_with("x_") || c.id.starts_with("p_") { c.id.clone() } else { format!("x_{}", if base.is_empty() { "columna" } else { &base }) };
                Columna { id, nombre, pregunta, tipo: if c.tipo == "criterio" { "criterio".into() } else { propia() } }
            }
        };
        let mut id = col.id.clone();
        let mut n = 2;
        while sal.iter().any(|x| x.id == id) {
            id = format!("{}_{n}", col.id);
            n += 1;
        }
        if col.tipo == "serie" && id != col.id {
            continue; // la misma columna de serie dos veces
        }
        sal.push(Columna { id, ..col });
    }
    if sal.is_empty() {
        return Err(malo("Elige al menos una columna."));
    }
    if sal.len() > 30 {
        return Err(malo("Como mucho 30 columnas."));
    }
    Ok(sal)
}

// ---------------------------------------------------------------- base

pub fn crear(con: &mut Connection, nombre: &str, columnas: &[Columna], documentos: &[i64], revision: Option<i64>) -> Res<i64> {
    let nombre = nombre.trim();
    if nombre.is_empty() {
        return Err(malo("Ponle un nombre a la matriz."));
    }
    let tx = con.transaction()?;
    tx.execute("INSERT INTO matrices(nombre, columnas, creada, revision_id) VALUES (?,?,?,?)", params![nombre, serde_json::to_string(columnas).unwrap_or_default(), ahora(), revision])?;
    let id = tx.last_insert_rowid();
    poner_documentos(&tx, id, documentos)?;
    tx.commit()?;
    Ok(id)
}

/// Añade documentos con texto (los que no lo tienen se ignoran). Devuelve cuántos entraron.
pub fn poner_documentos(con: &Connection, id: i64, documentos: &[i64]) -> rusqlite::Result<usize> {
    let mut n = 0;
    for d in documentos {
        n += con.execute("INSERT OR IGNORE INTO matriz_documentos(matriz_id, doc_id) SELECT ?, id FROM documentos WHERE id=? AND tipo='texto'", params![id, d])?;
    }
    Ok(n)
}

pub fn columnas(con: &Connection, id: i64) -> Res<Vec<Columna>> {
    let c: String = con.query_row("SELECT columnas FROM matrices WHERE id=?", [id], |r| r.get(0)).optional()?.ok_or_else(|| no_existe("No existe esa matriz."))?;
    Ok(serde_json::from_str(&c).unwrap_or_default())
}

/// Matrices con su avance (celdas hechas y por hacer).
pub fn listar(con: &Connection) -> rusqlite::Result<Vec<Value>> {
    let mut st = con.prepare(
        "SELECT m.id, m.nombre, m.columnas, m.creada, m.revision_id, (SELECT count(*) FROM matriz_documentos d WHERE d.matriz_id=m.id),
         (SELECT count(*) FROM celdas c WHERE c.matriz_id=m.id), (SELECT count(*) FROM celdas c WHERE c.matriz_id=m.id AND c.estado='revisar')
         FROM matrices m ORDER BY m.id DESC",
    )?;
    let v = st
        .query_map([], |r| {
            let n: usize = serde_json::from_str::<Vec<Columna>>(&r.get::<_, String>(2)?).map(|c| c.len()).unwrap_or(0);
            let docs: usize = r.get(5)?;
            Ok(json!({"id": r.get::<_, i64>(0)?, "nombre": r.get::<_, String>(1)?, "columnas": n, "creada": r.get::<_, i64>(3)?, "revision": r.get::<_, Option<i64>>(4)?,
                      "documentos": docs, "celdas": n * docs, "hechas": r.get::<_, usize>(6)?, "por_revisar": r.get::<_, usize>(7)?}))
        })?
        .collect();
    v
}

#[derive(Serialize, Debug, Clone, Default, PartialEq)]
pub struct Celda {
    pub valor: String,
    pub cita: String,
    pub pagina: Option<i64>,
    /// comprobada | revisar | no_consta | corregida
    pub estado: String,
}

/// La matriz entera: columnas, filas y celdas.
pub fn completa(con: &Connection, id: i64) -> Res<Value> {
    let (nombre, creada, revision): (String, i64, Option<i64>) =
        con.query_row("SELECT nombre, creada, revision_id FROM matrices WHERE id=?", [id], |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?))).optional()?.ok_or_else(|| no_existe("No existe esa matriz."))?;
    let columnas = columnas(con, id)?;
    let mut celdas: HashMap<i64, serde_json::Map<String, Value>> = HashMap::new();
    let mut st = con.prepare("SELECT doc_id, columna, valor, cita, pagina, estado, antes FROM celdas WHERE matriz_id=?")?;
    let mut hechas = 0;
    let mut filas = st.query([id])?;
    while let Some(r) = filas.next()? {
        let col: String = r.get(1)?;
        if !columnas.iter().any(|c| c.id == col) {
            continue;
        }
        hechas += 1;
        let mut c = json!(Celda { valor: r.get(2)?, cita: r.get(3)?, pagina: r.get(4)?, estado: r.get(5)? });
        // solo si alguien la cambió
        if let Some(v) = serde_json::from_str::<Vec<Value>>(&r.get::<_, String>(6)?).ok().filter(|v| !v.is_empty()) {
            c["antes"] = json!(v);
        }
        celdas.entry(r.get(0)?).or_default().insert(col, c);
    }
    let mut st = con.prepare("SELECT d.id, d.titulo, firma(d.autores, d.clase, d.libro), d.anio, d.doi FROM matriz_documentos m JOIN documentos d ON d.id=m.doc_id WHERE m.matriz_id=? ORDER BY d.autores COLLATE ES, d.anio, d.id")?;
    let filas: Vec<Value> = st
        .query_map([id], |r| Ok((r.get::<_, i64>(0)?, r.get::<_, String>(1)?, r.get::<_, String>(2)?, r.get::<_, Option<i64>>(3)?, r.get::<_, String>(4)?)))?
        .collect::<rusqlite::Result<Vec<_>>>()?
        .into_iter()
        .map(|(d, t, a, y, doi)| json!({"id": d, "titulo": t, "autores": a, "anio": y, "doi": doi, "celdas": celdas.remove(&d).unwrap_or_default()}))
        .collect();
    Ok(json!({"id": id, "nombre": nombre, "creada": creada, "revision": revision, "total": columnas.len() * filas.len(), "hechas": hechas, "columnas": columnas, "filas": filas}))
}

pub fn guardar_celda(con: &Connection, id: i64, doc: i64, columna: &str, c: &Celda, modelo: &str) -> rusqlite::Result<()> {
    con.execute(
        "INSERT INTO celdas(matriz_id, doc_id, columna, valor, cita, pagina, estado, modelo, modificada) VALUES (?,?,?,?,?,?,?,?,?)
         ON CONFLICT(matriz_id, doc_id, columna) DO UPDATE SET valor=excluded.valor, cita=excluded.cita, pagina=excluded.pagina, estado=excluded.estado,
             modelo=CASE excluded.modelo WHEN '' THEN modelo ELSE excluded.modelo END, modificada=excluded.modificada",
        params![id, doc, columna, c.valor, c.cita, c.pagina, c.estado, modelo, ahora()],
    )?;
    Ok(())
}

/// Lo que escribe una persona. Lo que decía la celda se guarda con su fecha: al extraer, un cambio sin huella no se puede revisar.
pub fn corregir(con: &Connection, id: i64, doc: i64, columna: &str, hay: &Value, nueva: &Celda, quien: &str) -> rusqlite::Result<()> {
    guardar_celda(con, id, doc, columna, nueva, "")?;
    let igual = hay["valor"] == json!(nueva.valor) && hay["cita"] == json!(nueva.cita) && hay["pagina"] == json!(nueva.pagina);
    if hay.is_null() || igual {
        return Ok(());
    }
    let antes = json!({"valor": hay["valor"], "cita": hay["cita"], "pagina": hay["pagina"], "estado": hay["estado"], "hasta": ahora(), "quien": quien});
    con.execute("UPDATE celdas SET antes=json_insert(antes, '$[#]', json(?)) WHERE matriz_id=? AND doc_id=? AND columna=?", params![antes.to_string(), id, doc, columna])?;
    Ok(())
}

/// Documentos con celdas sin hacer, y cuáles les faltan.
pub fn pendientes(con: &Connection, id: i64) -> Res<Vec<(i64, String, Vec<Columna>)>> {
    let cols = columnas(con, id)?;
    let hechas: HashSet<(i64, String)> = con.prepare("SELECT doc_id, columna FROM celdas WHERE matriz_id=?")?.query_map([id], |r| Ok((r.get(0)?, r.get(1)?)))?.collect::<Result<_, _>>()?;
    let docs: Vec<(i64, String)> = con
        .prepare("SELECT d.id, d.titulo FROM matriz_documentos m JOIN documentos d ON d.id=m.doc_id WHERE m.matriz_id=? ORDER BY d.autores COLLATE ES, d.anio, d.id")?
        .query_map([id], |r| Ok((r.get(0)?, r.get(1)?)))?
        .collect::<Result<_, _>>()?;
    Ok(docs
        .into_iter()
        .filter_map(|(d, t)| {
            let faltan: Vec<Columna> = cols.iter().filter(|c| !hechas.contains(&(d, c.id.clone()))).cloned().collect();
            (!faltan.is_empty()).then_some((d, t, faltan))
        })
        .collect())
}

// ---------------------------------------------------------------- efectos para R

#[derive(Debug, Default, PartialEq)]
pub struct Efecto {
    /// r, OR, RR, HR, d, beta… («» si no se reconoce)
    pub medida: String,
    pub r: Option<f64>,
    /// Logaritmo de la razón y su error típico, calculado del intervalo de confianza del 95 %.
    pub yi: Option<f64>,
    pub sei: Option<f64>,
    /// El valor y su intervalo tal como los da el artículo.
    pub valor: Option<f64>,
    pub intervalo: Option<(f64, f64)>,
}

/// Lee un tamaño del efecto tal como aparece en el artículo: «r = -.45», «OR = 0.71, 95% CI [0.58, 0.87]», «d = 0.4».
pub fn efecto(t: &str) -> Efecto {
    static RE: std::sync::OnceLock<(regex::Regex, regex::Regex)> = std::sync::OnceLock::new();
    let (medida, intervalo) = RE.get_or_init(|| {
        (
            regex::Regex::new(r"(?i)(?:^|[^\p{L}])(OR|aOR|RR|HR|aHR|r|d|g|β|beta|b)\s*[=:]\s*(-?\s?\d*[.,]?\d+)").expect("patrón"),
            regex::Regex::new(r"(-?\d*[.,]?\d+)\s*(?:;|,\s|–|-|\ba\b|\bto\b|\by\b)\s*(-?\d*[.,]?\d+)\s*[\])]?").expect("patrón"),
        )
    });
    let t = t.replace(['−', '–', '—'], "-");
    let num = |s: &str| s.replace(' ', "").replace(',', ".").parse::<f64>().ok();
    // «RR 0,50 [0,30; 0,80]», como lo escriben muchas revistas: solo con mayúsculas y decimales, que «OR 2 grupos» no es un efecto
    static SIN_IGUAL: std::sync::OnceLock<regex::Regex> = std::sync::OnceLock::new();
    let sin_igual = SIN_IGUAL.get_or_init(|| regex::Regex::new(r"(?:^|[^\p{L}])(a?OR|RR|a?HR)\s+(?:de |of )?(\d*[.,]\d+)").expect("patrón"));
    let Some(c) = medida.captures(&t).or_else(|| sin_igual.captures(&t)) else { return Efecto::default() };
    let nombre = match c[1].to_lowercase().as_str() {
        "or" | "aor" => "OR",
        "rr" => "RR",
        "hr" | "ahr" => "HR",
        "r" => "r",
        "d" => "d",
        "g" => "g",
        _ => "beta",
    };
    let valor = num(&c[2]);
    let mut e = Efecto { medida: nombre.into(), valor, ..Default::default() };
    match nombre {
        "r" => e.r = valor.filter(|v| v.abs() <= 1.0),
        "OR" | "RR" | "HR" => {
            e.yi = valor.filter(|v| *v > 0.0).map(f64::ln);
            let fin = c.get(0).map(|m| m.end()).unwrap_or(0);
            if let (Some(v), Some(i)) = (valor, intervalo.captures(&t[fin..])) {
                if let (Some(a), Some(b)) = (num(&i[1]), num(&i[2])) {
                    if a > 0.0 && a <= v && v <= b {
                        e.intervalo = Some((a, b));
                        e.sei = Some((b.ln() - a.ln()) / (2.0 * 1.959_964));
                    }
                }
            }
        }
        "d" | "g" => e.yi = valor,
        _ => {}
    }
    e
}

/// El primer número de un texto («1.240 adultos» → 1240).
pub fn primer_numero(t: &str) -> Option<f64> {
    juez::cifras(t, false).first().and_then(|c| c.valor())
}

#[cfg(test)]
mod pruebas;
