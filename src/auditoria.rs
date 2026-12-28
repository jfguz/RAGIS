//! El archivo de auditoría: qué se hizo, cuándo y con qué datos. Cada anotación lleva la huella de la anterior; si alguien
//! cambia o borra una, la cadena deja de cuadrar y se ve dónde.
use crate::equipos::participantes;
use crate::util::{ahora, fecha_hora, sha256};
use rusqlite::{params, Connection, OptionalExtension};
use serde_json::{json, Value};
use std::collections::HashMap;
use std::sync::{Arc, LazyLock, Mutex};

mod acciones;
pub use acciones::{accion, ACCIONES, SIN_ANOTAR};
#[cfg(test)]
pub(crate) use acciones::rutas_del_programa;

/// Cada cosa que pide un programa conectado por MCP (Claude u otro).
pub const POR_MCP: &str = "Consultar la biblioteca desde un programa conectado";

/// Lo que cabe del detalle; si no cabe entero, se añade su huella para poder comprobarlo.
const MAXIMO: usize = 3000;

/// De un cambio sobre lo que dijo un participante queda qué se hizo y sobre qué (los números), y no sus palabras: el archivo no
/// se puede corregir, y seguirían aquí después de borrar la entrevista.
pub fn sin_palabras(detalle: &str) -> String {
    fn quitar(v: &mut Value) {
        match v {
            Value::Object(o) => o.values_mut().for_each(quitar),
            Value::Array(a) => a.iter_mut().for_each(quitar),
            Value::String(s) if !s.chars().all(|c| c.is_ascii_digit() || c == ':') => *v = json!("…"),
            _ => {}
        }
    }
    if detalle.is_empty() {
        return String::new();
    }
    let Ok(mut v) = serde_json::from_str::<Value>(detalle) else { return "…".into() };
    quitar(&mut v);
    v.to_string()
}

/// Lo que se enseña de una anotación a quien no puede leer a los participantes: las antiguas llevaban sus palabras.
fn a_la_vista(ruta: &str, detalle: String) -> String {
    let suyo = participantes::apartados() && (ruta.starts_with("/api/tesis/") || !participantes::escribe(ruta.split('?').next().unwrap_or("")).is_empty());
    if suyo { sin_palabras(&detalle) } else { detalle }
}

/// El cuerpo de una petición, sin claves ni contraseñas y sin pasarse de largo.
pub fn detalle(cuerpo: &[u8]) -> String {
    fn tapar(v: &mut Value) {
        match v {
            Value::Object(o) => {
                for (k, x) in o.iter_mut() {
                    if k.contains("clave") || k.contains("contrasena") {
                        *x = json!("•••");
                    } else {
                        tapar(x);
                    }
                }
            }
            Value::Array(a) => a.iter_mut().for_each(tapar),
            _ => {}
        }
    }
    let Ok(mut v) = serde_json::from_slice::<Value>(cuerpo) else { return String::new() };
    tapar(&mut v);
    let t = if v.is_null() || v.as_object().is_some_and(|o| o.is_empty()) { String::new() } else { v.to_string() };
    match t.char_indices().nth(MAXIMO) {
        Some((i, _)) => format!("{}… [{} caracteres; sha256 {}]", &t[..i], t.chars().count(), sha256(t.as_bytes())),
        None => t,
    }
}

fn huella(anterior: &str, id: i64, fecha: i64, persona: &str, accion: &str, ruta: &str, detalle: &str) -> String {
    sha256(json!([anterior, id, fecha, persona, accion, ruta, detalle]).to_string().as_bytes())
}

struct Anotacion {
    fecha: i64,
    persona: String,
    accion: String,
    ruta: String,
    detalle: String,
}

type Cola = Arc<Mutex<Vec<Anotacion>>>;

/// Lo que no se pudo escribir (el disco lleno), de cada base. Entra, con su hora, antes que lo siguiente que se anote: el
/// cambio ya está hecho y no puede faltar aquí.
fn cola(con: &Connection) -> Cola {
    static COLAS: LazyLock<Mutex<HashMap<String, Cola>>> = LazyLock::new(Default::default);
    COLAS.lock().unwrap_or_else(|e| e.into_inner()).entry(con.path().unwrap_or_default().to_string()).or_default().clone()
}

fn escribir(con: &mut Connection, espera: &mut Vec<Anotacion>) -> rusqlite::Result<()> {
    if espera.is_empty() {
        return Ok(());
    }
    // inmediata: dos a la vez no pueden encadenarse a la misma
    let tx = con.transaction_with_behavior(rusqlite::TransactionBehavior::Immediate)?;
    let (mut n, mut antes): (i64, String) = tx.query_row("SELECT id, huella FROM auditoria ORDER BY id DESC LIMIT 1", [], |r| Ok((r.get(0)?, r.get(1)?))).optional()?.unwrap_or_default();
    for a in espera.iter() {
        n += 1;
        antes = huella(&antes, n, a.fecha, &a.persona, &a.accion, &a.ruta, &a.detalle);
        tx.execute("INSERT INTO auditoria(id, fecha, persona, accion, ruta, detalle, huella) VALUES (?,?,?,?,?,?,?)", params![n, a.fecha, a.persona, a.accion, a.ruta, a.detalle, antes])?;
    }
    tx.commit()?;
    espera.clear();
    Ok(())
}

/// `persona`: quién lo hizo, en un servidor de equipos; vacía en el modo personal. Si falla, queda en espera (`al_dia`).
pub fn anotar(con: &mut Connection, persona: &str, accion: &str, ruta: &str, detalle: &str) -> rusqlite::Result<()> {
    let c = cola(con);
    let mut espera = c.lock().unwrap_or_else(|e| e.into_inner());
    espera.push(Anotacion { fecha: ahora(), persona: persona.into(), accion: accion.into(), ruta: ruta.into(), detalle: detalle.into() });
    escribir(con, &mut espera)
}

/// Escribe lo que estaba en espera. Devuelve cuántas anotaciones siguen sin poder escribirse.
pub fn al_dia(con: &mut Connection) -> usize {
    let c = cola(con);
    let mut espera = c.lock().unwrap_or_else(|e| e.into_inner());
    let _ = escribir(con, &mut espera);
    espera.len()
}

#[derive(Debug, PartialEq, serde::Serialize)]
pub struct Estado {
    pub total: i64,
    /// La primera anotación que no cuadra con la anterior.
    pub rota_en: Option<i64>,
    /// La última huella: quien la tenga apuntada fuera puede comprobar que no se recortó el final.
    pub sello: String,
}

/// Recorre la cadena entera.
pub fn comprobar(con: &Connection) -> rusqlite::Result<Estado> {
    let mut st = con.prepare("SELECT id, fecha, persona, accion, ruta, detalle, huella FROM auditoria ORDER BY id")?;
    let mut filas = st.query([])?;
    let mut e = Estado { total: 0, rota_en: None, sello: String::new() };
    while let Some(r) = filas.next()? {
        let (id, h): (i64, String) = (r.get(0)?, r.get(6)?);
        e.total += 1;
        let debe = huella(&e.sello, id, r.get(1)?, &r.get::<_, String>(2)?, &r.get::<_, String>(3)?, &r.get::<_, String>(4)?, &r.get::<_, String>(5)?);
        if e.rota_en.is_none() && (id != e.total || h != debe) {
            e.rota_en = Some(id);
        }
        e.sello = h;
    }
    Ok(e)
}

/// Las últimas (o las anteriores a `antes`) que contienen `q`.
pub fn listar(con: &Connection, q: &str, antes: i64, cuantas: i64) -> rusqlite::Result<Vec<Value>> {
    let q = format!("%{}%", q.trim().replace('%', ""));
    let mut st = con.prepare("SELECT id, fecha, accion, ruta, detalle, huella, persona FROM auditoria WHERE (accion LIKE ?1 OR persona LIKE ?1 OR (?4 AND detalle LIKE ?1) OR ruta LIKE ?1) AND id < ?2 ORDER BY id DESC LIMIT ?3")?;
    let v = st
        .query_map(params![q, if antes > 0 { antes } else { i64::MAX }, cuantas, !participantes::apartados()], |r| {
            Ok(json!({"id": r.get::<_, i64>(0)?, "fecha": r.get::<_, i64>(1)?, "accion": r.get::<_, String>(2)?, "ruta": r.get::<_, String>(3)?, "detalle": a_la_vista(&r.get::<_, String>(3)?, r.get(4)?), "huella": r.get::<_, String>(5)?, "persona": r.get::<_, String>(6)?}))
        })?
        .collect();
    v
}

/// Todo en CSV, con lo que hace falta para volver a calcular las huellas. Sin detalles si pueden llevar datos de personas.
pub fn en_csv(con: &Connection, detalles: bool) -> rusqlite::Result<String> {
    let mut s = crate::formatos::csv(&["id", "fecha_utc", "segundos", "persona", "accion", "ruta", "detalle", "huella"].map(String::from)) + "\n";
    let mut st = con.prepare("SELECT id, fecha, persona, accion, ruta, detalle, huella FROM auditoria ORDER BY id")?;
    let mut filas = st.query([])?;
    while let Some(r) = filas.next()? {
        s.push_str(&crate::formatos::csv(&[r.get::<_, i64>(0)?.to_string(), fecha_hora(r.get(1)?), r.get::<_, i64>(1)?.to_string(), r.get(2)?, r.get(3)?, r.get(4)?, if detalles { a_la_vista(&r.get::<_, String>(4)?, r.get(5)?) } else { String::new() }, r.get(6)?]));
        s.push('\n');
    }
    Ok(s)
}

#[cfg(test)]
mod pruebas {
    use super::*;

    #[test]
    fn se_nota_si_alguien_toca_el_archivo() {
        let mut con = crate::db::de_prueba("auditoria");
        for i in 0..4 {
            anotar(&mut con, "Ana", "Editar un documento", &format!("/api/documentos/{i}"), "{}").unwrap();
        }
        let e = comprobar(&con).unwrap();
        assert!(e.total == 4 && e.rota_en.is_none() && e.sello.len() == 64);
        con.execute("UPDATE auditoria SET detalle='{\"decision\":\"incluir\"}' WHERE id=2", []).unwrap();
        assert_eq!(comprobar(&con).unwrap().rota_en, Some(2));
        con.execute("UPDATE auditoria SET detalle='{}' WHERE id=2", []).unwrap();
        assert_eq!(comprobar(&con).unwrap().rota_en, None);
        con.execute("DELETE FROM auditoria WHERE id=3", []).unwrap();
        assert_eq!(comprobar(&con).unwrap().rota_en, Some(4));
        assert_eq!(listar(&con, "documentos/3", 0, 10).unwrap().len(), 1);
        assert_eq!(en_csv(&con, false).unwrap().lines().count(), 4);
    }

    #[test]
    fn con_el_disco_lleno_nada_se_queda_sin_anotar() {
        let mut con = crate::db::de_prueba("auditoria-llena");
        anotar(&mut con, "Ana", "Uno", "/1", "").unwrap();
        // una base que no puede crecer responde lo mismo que un disco lleno
        let paginas: i64 = con.query_row("PRAGMA page_count", [], |r| r.get(0)).unwrap();
        con.query_row(&format!("PRAGMA max_page_count={paginas}"), [], |r| r.get::<_, i64>(0)).unwrap();
        let largo = "x".repeat(20_000);
        let e = anotar(&mut con, "Ana", "Dos", "/2", &largo).unwrap_err();
        assert_eq!(e.sqlite_error_code(), Some(rusqlite::ErrorCode::DiskFull));
        assert_eq!(crate::util::Fallo::from(e).0, axum::http::StatusCode::INSUFFICIENT_STORAGE);
        assert!(anotar(&mut con, "Ana", "Tres", "/3", &largo).is_err());
        assert_eq!((al_dia(&mut con), comprobar(&con).unwrap().total), (2, 1));
        con.query_row("PRAGMA max_page_count=1000000", [], |r| r.get::<_, i64>(0)).unwrap();
        anotar(&mut con, "Ana", "Cuatro", "/4", "").unwrap();
        let v = listar(&con, "", 0, 10).unwrap();
        assert_eq!(v.iter().map(|x| x["accion"].as_str().unwrap()).collect::<Vec<_>>(), ["Cuatro", "Tres", "Dos", "Uno"]);
        assert!(comprobar(&con).unwrap().rota_en.is_none() && al_dia(&mut con) == 0);
    }

    /// Las anotaciones de antes llevaban lo que dijo el participante, y no se pueden corregir: quien no tiene el permiso no las lee,
    /// ni las encuentra buscando sus palabras.
    #[test]
    fn lo_antiguo_no_se_lee_sin_permiso() {
        use crate::equipos::mirada::{dentro, Mirada};
        let mut con = crate::db::de_prueba("auditoria-antigua");
        for (ruta, d) in [("/api/documentos/7/recortes", r#"{"codigos":[4],"texto":"me siento sola"}"#), ("/api/memos/3", r#"{"doc_id":7,"texto":"está sola… [9000 caracteres; sha256 x]"#), ("/api/tesis/1/evidencia", r#"{"nota":"sola","ref":"12"}"#), ("/api/ajustes", r#"{"modelo":"sola"}"#)] {
            anotar(&mut con, "Ana", "Hacer", ruta, d).unwrap();
        }
        let ve = |datos: bool, q: &str| dentro(Some(Mirada { nombre: "Leo".into(), datos }), || (listar(&con, q, 0, 10).unwrap().iter().map(|x| x["detalle"].as_str().unwrap().to_string()).collect::<Vec<_>>(), en_csv(&con, true).unwrap()));
        let (v, csv) = ve(false, "");
        assert_eq!(v, [r#"{"modelo":"sola"}"#, r#"{"nota":"…","ref":"12"}"#, "…", r#"{"codigos":[4],"texto":"…"}"#]);
        assert!(!csv.contains("siento") && csv.contains("ajustes"), "{csv}");
        assert_eq!((ve(false, "siento").0.len(), ve(true, "siento").0.len()), (0, 1));
    }

    #[test]
    fn ni_claves_ni_textos_sin_fin() {
        let t = detalle(br#"{"openalex_clave":"secreta","scopus_institucion_clave":"secreta","ia":{"claves":{"openai":"sk-1"}},"titulo":"Hola"}"#);
        assert!(t.contains("Hola") && !t.contains("secreta") && !t.contains("sk-1"), "{t}");
        let largo = detalle(json!({"texto": "ñ".repeat(9000)}).to_string().as_bytes());
        assert!(largo.chars().count() < 3200 && largo.contains("sha256"));
        assert!(detalle(b"{}").is_empty() && detalle(b"no es json").is_empty());
    }
}
