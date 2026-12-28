//! Lo que la versión 16 de la base gana para los códigos. Se puede pasar las veces que haga falta.
use rusqlite::Connection;
use std::collections::BTreeSet;

pub fn preparar(con: &Connection) -> rusqlite::Result<()> {
    // de un participante, aunque su entrevista ya no esté: lo sigue leyendo solo quien tiene «Datos del estudio»
    let habia = con.prepare("SELECT 1 FROM pragma_table_info('memos') WHERE name='propio'")?.exists([])?;
    crate::migrar::anadir(con, "memos", &[("propio", "INTEGER NOT NULL DEFAULT 0")])?;
    if !habia {
        con.execute("UPDATE memos SET propio=1 WHERE doc_id IN (SELECT id FROM documentos WHERE propio=1)", [])?;
        huerfanos(con)?;
    }
    // dónde está el recorte en el texto de la entrevista, en caracteres; vacío, se busca
    crate::migrar::anadir(con, "recortes", &[("desde", "INTEGER"), ("hasta", "INTEGER")])?;
    // quién lo puso, con cuentas: nadie se compara consigo mismo
    crate::migrar::anadir(con, "recorte_codigos", &[("quien", "TEXT NOT NULL DEFAULT ''")])?;
    con.execute_batch(super::segunda::TABLAS)?;
    con.execute_batch(super::historia::TABLA)?;
    // para los identificadores de REFI-QDA: iguales en cada exportación de este proyecto, y distintos de los de otro
    con.execute_batch("CREATE TABLE IF NOT EXISTS refi_semilla(valor TEXT NOT NULL); INSERT INTO refi_semilla SELECT hex(randomblob(16)) WHERE NOT EXISTS(SELECT 1 FROM refi_semilla);")
}

/// Los memos que se quedaron sin documento porque se borró. La base ya no dice de cuál eran, pero el archivo de auditoría sí:
/// cuándo se escribieron y sobre qué documento. Si ese documento ya no está, no se sabe si era una entrevista, y se tratan como si
/// lo fuera: unirlos a un artículo los devuelve a la literatura.
fn huerfanos(con: &Connection) -> rusqlite::Result<()> {
    let sueltos: BTreeSet<(i64, i64)> = con.prepare("SELECT id, creado FROM memos WHERE doc_id IS NULL")?.query_map([], |r| Ok((r.get(0)?, r.get(1)?)))?.collect::<Result<_, _>>()?;
    if sueltos.is_empty() {
        return Ok(());
    }
    let documentos: BTreeSet<i64> = con.prepare("SELECT id FROM documentos")?.query_map([], |r| r.get(0))?.collect::<Result<_, _>>()?;
    let suyo = regex::Regex::new(r#""doc_id":(\d+)"#).unwrap();
    let mut st = con.prepare("SELECT fecha, ruta, detalle FROM auditoria WHERE ruta='/api/memos' OR ruta LIKE '/api/memos/%'")?;
    let filas = st.query_map([], |r| Ok((r.get::<_, i64>(0)?, r.get::<_, String>(1)?, r.get::<_, String>(2)?)))?;
    for f in filas {
        let (fecha, ruta, detalle) = f?;
        let Some(doc) = suyo.captures(&detalle).and_then(|c| c[1].parse::<i64>().ok()) else { continue };
        if documentos.contains(&doc) {
            continue;
        }
        // al crearlo, la dirección no lleva su número: se reconoce por el segundo en que se escribió
        let id: Option<i64> = ruta.strip_prefix("/api/memos/").and_then(|x| x.parse().ok());
        for (m, _) in sueltos.iter().filter(|(m, creado)| id.map_or((fecha - creado).abs() <= 2, |i| i == *m)) {
            con.execute("UPDATE memos SET propio=1 WHERE id=?", [m])?;
        }
    }
    Ok(())
}
