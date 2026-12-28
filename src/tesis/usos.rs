//! Dónde se usa un documento, para decirlo antes de borrarlo.
use rusqlite::Connection;
use serde::Serialize;

#[derive(Serialize, Debug, Default, PartialEq)]
pub struct Usos {
    /// Piezas de la tesis que lo tienen como prueba: el artículo, un recorte, una idea o su fila de una matriz.
    pub tesis: i64,
    /// Matrices en las que tiene una fila.
    pub matrices: i64,
    /// Recortes con algún código.
    pub codificados: i64,
}

/// Los de varios documentos juntos. Solo cuentan los que esta persona puede ver.
pub fn de(con: &Connection, ids: &[i64]) -> rusqlite::Result<Usos> {
    let lista = serde_json::to_string(ids).unwrap_or_else(|_| "[]".into());
    let cuenta = |sql: &str| con.query_row(&format!("WITH d(id) AS (SELECT id FROM documentos WHERE id IN (SELECT value FROM json_each(?1))) {sql}"), [&lista], |r| r.get::<_, i64>(0));
    Ok(Usos {
        tesis: cuenta(
            "SELECT count(*) FROM tesis_evidencia e WHERE (e.tipo='documento' AND CAST(e.ref AS INTEGER) IN d)
               OR (e.tipo='recorte' AND CAST(e.ref AS INTEGER) IN (SELECT id FROM recortes WHERE doc_id IN d))
               OR (e.tipo='idea' AND CAST(e.ref AS INTEGER) IN (SELECT id FROM ideas WHERE doc_id IN d))
               OR (e.tipo='fila' AND CAST(substr(e.ref, instr(e.ref, ':') + 1) AS INTEGER) IN d)",
        )?,
        matrices: cuenta("SELECT count(DISTINCT matriz_id) FROM matriz_documentos WHERE doc_id IN d")?,
        codificados: cuenta("SELECT count(DISTINCT r.id) FROM recortes r JOIN recorte_codigos c ON c.recorte_id=r.id WHERE r.doc_id IN d")?,
    })
}

#[cfg(test)]
mod pruebas {
    use super::*;

    #[test]
    fn cuenta_cada_forma_de_uso() {
        let c = crate::db::de_prueba("usos");
        c.execute_batch(
            "INSERT INTO documentos(id, titulo, creado, modificado) VALUES (3,'Uno',0,0),(33,'Otro',0,0);
             INSERT INTO recortes(id, doc_id, texto, creado) VALUES (7,3,'x',0),(8,33,'y',0);
             INSERT INTO codigos(id, nombre, creado) VALUES (1,'duelo',0); INSERT INTO recorte_codigos(recorte_id, codigo_id) VALUES (7,1),(8,1);
             INSERT INTO matrices(id, nombre, columnas, creada) VALUES (3,'M','[]',0); INSERT INTO matriz_documentos VALUES (3,3),(3,33);
             INSERT INTO tesis_nodos(id, tipo, titulo, creado, modificado) VALUES (1,'capitulo','C',0,0);
             INSERT INTO tesis_evidencia(nodo_id, tipo, ref, creado) VALUES (1,'documento','3',0),(1,'recorte','7',0),(1,'fila','3:3',0),(1,'fila','3:33',0),(1,'memo','3',0);",
        )
        .unwrap();
        assert_eq!(de(&c, &[3]).unwrap(), Usos { tesis: 3, matrices: 1, codificados: 1 });
        assert_eq!(de(&c, &[3, 33]).unwrap(), Usos { tesis: 4, matrices: 1, codificados: 2 });
        assert_eq!(de(&c, &[9]).unwrap(), Usos::default());
    }
}
