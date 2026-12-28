//! Las preguntas hechas a la literatura abierta: qué se buscó, dónde, cuándo y cuántos resultados se miraron, para contarlo en un
//! artículo. De la respuesta de la biblioteca se guarda solo su número: puede llevar palabras de participantes.
use crate::util::{ahora, no_existe, Res};
use rusqlite::{params, Connection, OptionalExtension};
use serde_json::{json, Value};

pub fn preparar(con: &Connection) -> rusqlite::Result<()> {
    con.execute_batch(
        "CREATE TABLE IF NOT EXISTS abiertas(
            id INTEGER PRIMARY KEY AUTOINCREMENT, pregunta TEXT NOT NULL,
            detalle TEXT NOT NULL,                      -- JSON: consulta, bases, estudios, balance, frases
            respuesta TEXT NOT NULL DEFAULT '',
            pregunta_id INTEGER,                        -- la respuesta de la biblioteca, en `preguntas`
            estrategia_id INTEGER,                      -- la búsqueda, en `estrategias`
            modelo TEXT NOT NULL DEFAULT '', creada INTEGER NOT NULL);",
    )
}

/// Guarda y devuelve lo guardado, con su número y su fecha.
pub fn guardar(con: &Connection, pregunta: &str, detalle: &Value, respuesta: &str, pregunta_id: Option<i64>, estrategia_id: Option<i64>, modelo: &str) -> Res<Value> {
    con.execute(
        "INSERT INTO abiertas(pregunta, detalle, respuesta, pregunta_id, estrategia_id, modelo, creada) VALUES (?,?,?,?,?,?,?)",
        params![pregunta, detalle.to_string(), respuesta, pregunta_id, estrategia_id, modelo, ahora()],
    )?;
    leer(con, con.last_insert_rowid())
}

pub fn leer(con: &Connection, id: i64) -> Res<Value> {
    let v = con
        .query_row("SELECT pregunta, detalle, respuesta, pregunta_id, estrategia_id, modelo, creada FROM abiertas WHERE id=?", [id], |r| {
            let mut v: Value = serde_json::from_str(&r.get::<_, String>(1)?).unwrap_or_else(|_| json!({}));
            v["id"] = json!(id);
            v["pregunta"] = json!(r.get::<_, String>(0)?);
            v["respuesta"] = json!(r.get::<_, String>(2)?);
            v["pregunta_id"] = json!(r.get::<_, Option<i64>>(3)?);
            v["estrategia_id"] = json!(r.get::<_, Option<i64>>(4)?);
            v["modelo"] = json!(r.get::<_, String>(5)?);
            v["creada"] = json!(r.get::<_, i64>(6)?);
            Ok(v)
        })
        .optional()?;
    let mut v = v.ok_or_else(|| no_existe("No existe esa pregunta."))?;
    // qué estudios están ya en la biblioteca cambia después de guardar
    let mut st = con.prepare("SELECT id FROM documentos WHERE lower(doi)=?")?;
    for e in v["estudios"].as_array_mut().into_iter().flatten() {
        let doi = e["doi"].as_str().unwrap_or("").to_lowercase();
        if !doi.is_empty() {
            e["en_biblioteca"] = json!(st.query_row([doi], |r| r.get::<_, i64>(0)).optional()?);
        }
    }
    Ok(v)
}

pub fn listar(con: &Connection) -> rusqlite::Result<Vec<Value>> {
    let mut st = con.prepare("SELECT id, pregunta, creada, json_array_length(detalle, '$.estudios') FROM abiertas ORDER BY id DESC LIMIT 100")?;
    let v = st.query_map([], |r| Ok(json!({"id": r.get::<_, i64>(0)?, "pregunta": r.get::<_, String>(1)?, "creada": r.get::<_, i64>(2)?, "estudios": r.get::<_, Option<i64>>(3)?})))?.collect();
    v
}
