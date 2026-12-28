//! Lo que espera a que la persona decida, con aquello en lo que se basa cada cosa: celdas por revisar, referencias que no
//! coinciden con su registro, desacuerdos entre dos personas y propuestas de la IA. Aquí solo se lee: se decide por las rutas de
//! siempre (la celda, la idea, la contradicción, la referencia), y todas saben volver atrás.
use crate::matriz::{self, contradicciones, segunda};
use crate::pendientes;
use crate::util::{ahora, malo, Res};
use crate::{biblioteca, revision};
use rusqlite::{params, Connection, OptionalExtension};
use serde_json::{json, Value};
use std::collections::HashMap;

/// Cuántas de cada clase se mandan: se enseñan unas pocas y, al decidir una, se piden otra vez.
const CUANTAS: usize = 8;

/// Lo que decía una referencia antes de decidir sobre ella, por si se deshace.
pub fn preparar(con: &Connection) -> rusqlite::Result<()> {
    con.execute_batch("CREATE TABLE IF NOT EXISTS diferencias_antes(doc_id INTEGER PRIMARY KEY REFERENCES documentos(id) ON DELETE CASCADE, antes TEXT NOT NULL, modificado INTEGER NOT NULL);")
}

/// Las columnas de `documentos` que cambia `pendientes::resolver_diferencias`.
const SUYAS: [&str; 12] = ["titulo", "autores", "anio", "revista", "volumen", "numero", "paginas", "libro", "doi", "doi_estado", "doi_comprobado", "diferencias"];

/// Elige los datos oficiales o los propios, y apunta cómo estaba la referencia.
pub fn diferencias(con: &mut Connection, id: i64, usar: bool) -> Res<biblioteca::Documento> {
    let tx = con.transaction()?;
    let campos = SUYAS.map(|c| format!("'{c}', {c}")).join(", ");
    let antes: Option<String> = tx.query_row(&format!("SELECT json_object({campos}) FROM documentos WHERE id=?"), [id], |r| r.get(0)).optional()?;
    let d = pendientes::resolver_diferencias(&tx, id, usar)?;
    tx.execute("INSERT OR REPLACE INTO diferencias_antes(doc_id, antes, modificado) SELECT id, ?, modificado FROM documentos WHERE id=?", params![antes, id])?;
    tx.commit()?;
    Ok(d)
}

/// Deja la referencia como estaba antes de decidir. Si se ha editado después, no: se perdería lo que se escribió.
pub fn deshacer_diferencias(con: &mut Connection, id: i64) -> Res<biblioteca::Documento> {
    let tx = con.transaction()?;
    let antes: Option<String> = tx.query_row("SELECT a.antes FROM diferencias_antes a JOIN documentos d ON d.id=a.doc_id AND d.modificado=a.modificado WHERE a.doc_id=?", [id], |r| r.get(0)).optional()?;
    let antes = antes.ok_or_else(|| malo("Esa referencia ha cambiado después: corrígela en su ficha."))?;
    let campos = SUYAS.map(|c| format!("{c}=json_extract(?1, '$.{c}')")).join(", ");
    tx.execute(&format!("UPDATE documentos SET {campos}, modificado=?2 WHERE id=?3"), params![antes, ahora(), id])?;
    tx.execute("DELETE FROM diferencias_antes WHERE doc_id=?", [id])?;
    tx.commit()?;
    biblioteca::obtener(con, id)
}

/// Una celda que la persona dio por buena, o corrigió, vuelve a estar por revisar con lo que decía entonces.
pub fn deshacer_celda(con: &Connection, matriz: i64, doc: i64, columna: &str) -> Res<Value> {
    let fila: Option<(String, i64)> = con
        .query_row("SELECT antes, modificada FROM celdas WHERE matriz_id=? AND doc_id=? AND columna=? AND estado='corregida'", params![matriz, doc, columna], |r| Ok((r.get(0)?, r.get(1)?)))
        .optional()?;
    let (antes, cuando) = fila.ok_or_else(|| malo("Esa celda ya no está como la dejaste: ábrela en su matriz."))?;
    let mut v: Vec<Value> = serde_json::from_str(&antes).unwrap_or_default();
    // si al decidir cambió algo, lo de antes es lo último que se apuntó; si se dio por buena tal cual, no se apuntó nada
    match v.pop().filter(|a| a["estado"] == "revisar" && a["hasta"].as_i64().is_some_and(|h| (h - cuando).abs() <= 1)) {
        Some(a) => con.execute(
            "UPDATE celdas SET valor=?, cita=?, pagina=?, antes=?, estado='revisar', quien='', modificada=? WHERE matriz_id=? AND doc_id=? AND columna=?",
            params![a["valor"].as_str(), a["cita"].as_str(), a["pagina"].as_i64(), json!(v).to_string(), ahora(), matriz, doc, columna],
        )?,
        None => con.execute("UPDATE celdas SET estado='revisar', quien='', modificada=? WHERE matriz_id=? AND doc_id=? AND columna=?", params![ahora(), matriz, doc, columna])?,
    };
    Ok(json!(con.query_row("SELECT valor, cita, pagina, estado FROM celdas WHERE matriz_id=? AND doc_id=? AND columna=?", params![matriz, doc, columna], |r| {
        Ok(matriz::Celda { valor: r.get(0)?, cita: r.get(1)?, pagina: r.get(2)?, estado: r.get(3)? })
    })?))
}

fn clase(nombre: &str, total: usize, v: Vec<Value>) -> Value {
    json!({"clase": nombre, "total": total, "lista": v})
}

/// ¿Está esa frase, tal cual, en el texto del documento? Si no, no basta con leerla para decidir.
fn en_su_texto(con: &Connection, doc: i64, frase: &str) -> rusqlite::Result<bool> {
    if frase.is_empty() {
        return Ok(false);
    }
    let v = con.prepare_cached("SELECT texto FROM pasajes WHERE doc_id=? ORDER BY orden")?.query_map([doc], |r| r.get::<_, String>(0))?.collect::<Result<Vec<_>, _>>()?;
    // casi siempre está con los mismos signos: solo si no, se compara palabra a palabra
    Ok(v.iter().any(|p| p.contains(frase)) || v.iter().any(|p| matriz::literal(frase, p)))
}

fn celdas(con: &Connection) -> Res<Value> {
    let mut nombres: HashMap<i64, Vec<matriz::Columna>> = HashMap::new();
    let filas: Vec<(i64, String, i64, String, matriz::Celda, String, String)> = con
        .prepare("SELECT c.matriz_id, m.nombre, c.doc_id, c.columna, c.valor, c.cita, c.pagina, c.estado, firma(d.autores, d.clase, d.libro), d.anio, d.titulo
                  FROM celdas c JOIN matrices m ON m.id=c.matriz_id JOIN documentos d ON d.id=c.doc_id WHERE c.estado='revisar' ORDER BY c.matriz_id DESC, c.doc_id, c.columna")?
        .query_map([], |r| {
            let titulo: String = r.get(10)?;
            let cita = crate::mapa::citas::cita(&r.get::<_, String>(8)?, r.get(9)?, &titulo);
            Ok((r.get(0)?, r.get(1)?, r.get(2)?, r.get(3)?, matriz::Celda { valor: r.get(4)?, cita: r.get(5)?, pagina: r.get(6)?, estado: r.get(7)? }, cita, titulo))
        })?
        .collect::<Result<_, _>>()?;
    let (mut total, mut v) = (0, vec![]);
    for (m, matriz, doc, col, c, cita, titulo) in filas {
        if let std::collections::hash_map::Entry::Vacant(e) = nombres.entry(m) {
            e.insert(matriz::columnas(con, m)?);
        }
        // de una columna que ya se quitó no hay nada que decidir
        let Some(k) = nombres[&m].iter().find(|k| k.id == col) else { continue };
        total += 1;
        if v.len() < CUANTAS {
            v.push(json!({"matriz": m, "donde": matriz, "doc_id": doc, "columna": col, "que": k.nombre, "pregunta": k.pregunta, "valor": c.valor, "cita": c.cita, "pagina": c.pagina,
                "fuente": cita, "titulo": titulo, "se_ve": en_su_texto(con, doc, &c.cita)?}));
        }
    }
    Ok(clase("celda", total, v))
}

/// Los datos de aquí junto a los del registro oficial.
fn referencias(con: &Connection) -> Res<Value> {
    let p = pendientes::distintos(con)?;
    let total = p.len();
    let mut v = vec![];
    for x in p.into_iter().take(CUANTAS) {
        let d = biblioteca::obtener(con, x["id"].as_i64().unwrap_or(0))?;
        let mia = json!({"titulo": d.titulo, "autores": d.autores, "anio": d.anio, "revista": d.revista, "volumen": d.volumen, "numero": d.numero, "paginas": d.paginas});
        v.push(json!({"doc_id": d.id, "doi": d.doi, "titulo": mia["titulo"], "diferencias": x["diferencias"], "mia": mia, "oficial": x["oficial"]}));
    }
    Ok(clase("referencia", total, v))
}

/// DOI que no existen o son de otra obra: hay que buscar el bueno, no basta con decir sí o no.
fn identificadores(con: &Connection) -> Res<Value> {
    let v: Vec<Value> = con
        .prepare("SELECT id, titulo, doi, doi_estado FROM documentos WHERE propio=0 AND doi_estado IN ('no_existe','discrepante') ORDER BY titulo")?
        .query_map([], |r| Ok(json!({"doc_id": r.get::<_, i64>(0)?, "titulo": r.get::<_, String>(1)?, "doi": r.get::<_, String>(2)?, "estado": r.get::<_, String>(3)?})))?
        .collect::<Result<_, _>>()?;
    Ok(clase("identificador", v.len(), v.into_iter().take(CUANTAS).collect()))
}

/// Desacuerdos que ya se han comparado y nadie ha resuelto. Quién los resuelve se dice en su pantalla.
fn desacuerdos(con: &Connection) -> Res<Value> {
    let mut v = vec![];
    for r in revision::listar(con)? {
        if let Some(n) = r["prisma"]["sin_acordar"].as_u64().filter(|n| *n > 0) {
            v.push(json!({"de": "revision", "id": r["revision"]["id"], "donde": r["revision"]["nombre"], "n": n}));
        }
    }
    let matrices: Vec<(i64, String)> =
        con.prepare("SELECT id, nombre FROM matrices m WHERE EXISTS(SELECT 1 FROM celdas_segundas s WHERE s.matriz_id=m.id AND s.revisor='') ORDER BY id DESC")?.query_map([], |r| Ok((r.get(0)?, r.get(1)?)))?.collect::<Result<_, _>>()?;
    for (id, nombre) in matrices {
        let mut n = 0;
        for p in segunda::personas(con, id)? {
            n += segunda::acuerdo(con, id, p["nombre"].as_str().unwrap_or(""))?["sin_resolver"].as_u64().unwrap_or(0);
        }
        if n > 0 {
            v.push(json!({"de": "matriz", "id": id, "donde": nombre, "n": n}));
        }
    }
    for s in crate::codigos::segunda::resumen(con)?["segundas"].as_array().into_iter().flatten() {
        let n = s["desacuerdos"].as_u64().unwrap_or(0).saturating_sub(s["resueltos"].as_u64().unwrap_or(0));
        if n > 0 && s["apartada"] == "" {
            v.push(json!({"de": "codigos", "id": s["id"], "donde": s["titulo"], "n": n}));
        }
    }
    Ok(clase("desacuerdo", v.iter().filter_map(|x| x["n"].as_u64()).sum::<u64>() as usize, v))
}

fn contradichas(con: &Connection) -> Res<Value> {
    let de: Vec<(i64, String)> = con
        .prepare("SELECT m.id, m.nombre FROM matrices m WHERE EXISTS(SELECT 1 FROM contradicciones c WHERE c.matriz_id=m.id AND c.estado='propuesta') ORDER BY m.id DESC")?
        .query_map([], |r| Ok((r.get(0)?, r.get(1)?)))?
        .collect::<Result<_, _>>()?;
    let mut v = vec![];
    for (id, nombre) in de {
        for mut c in contradicciones::listar(con, id)?.into_iter().filter(|c| c["estado"] == "propuesta") {
            (c["matriz"], c["donde"]) = (json!(id), json!(nombre));
            v.push(c);
        }
    }
    let total = v.len();
    v.truncate(CUANTAS);
    Ok(clase("contradiccion", total, v))
}

/// Las que se escribieron comparando mal con su frase van delante: son las que más conviene mirar.
fn ideas(con: &Connection) -> Res<Value> {
    let total = con.query_row("SELECT count(*) FROM ideas WHERE estado IN ('propuesta','revisar')", [], |r| r.get(0))?;
    let ids: Vec<i64> = con.prepare("SELECT id FROM ideas WHERE estado IN ('propuesta','revisar') ORDER BY estado='propuesta', doc_id, id LIMIT ?")?.query_map([CUANTAS], |r| r.get(0))?.collect::<Result<_, _>>()?;
    Ok(clase("idea", total, ids.into_iter().map(|id| Ok(json!(crate::ideas::una(con, id)?))).collect::<Res<_>>()?))
}

/// Todo lo que espera, por clases. Las que no tienen nada no salen.
pub fn todo(con: &Connection) -> Res<Value> {
    let v: Vec<Value> = [desacuerdos(con)?, referencias(con)?, identificadores(con)?, celdas(con)?, contradichas(con)?, ideas(con)?].into_iter().filter(|c| c["total"] != 0).collect();
    Ok(json!({"clases": v}))
}

#[cfg(test)]
mod pruebas;
