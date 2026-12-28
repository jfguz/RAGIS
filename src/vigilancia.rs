//! Búsquedas que se vigilan: se repiten cuando la persona quiere y solo enseñan lo que no había salido antes.
use crate::formatos::clave;
use crate::util::{ahora, malo, no_existe, Res};
use rusqlite::{params, Connection, OptionalExtension};
use serde_json::{json, Value};

pub fn crear(con: &Connection, nombre: &str, consulta: &str, filtros: &Value) -> Res<i64> {
    let nombre = nombre.trim();
    if nombre.is_empty() || nombre.chars().count() > 200 {
        return Err(malo("Ponle un nombre (200 caracteres como mucho)."));
    }
    con.execute("INSERT INTO vigilancias(nombre, consulta, fuentes, filtros, creada) VALUES (?,?,?,?,?)", params![nombre, consulta.trim(), filtros["fuentes"].to_string(), filtros.to_string(), ahora()])?;
    Ok(con.last_insert_rowid())
}

pub fn listar(con: &Connection) -> Res<Vec<Value>> {
    Ok(con
        .prepare("SELECT id, nombre, consulta, creada, ultima, (SELECT count(*) FROM vigiladas v WHERE v.vigilancia_id=w.id AND v.estado='nueva') FROM vigilancias w ORDER BY 6 DESC, nombre")?
        .query_map([], |r| {
            Ok(json!({"id": r.get::<_, i64>(0)?, "nombre": r.get::<_, String>(1)?, "consulta": r.get::<_, String>(2)?, "creada": r.get::<_, i64>(3)?, "ultima": r.get::<_, Option<i64>>(4)?, "nuevas": r.get::<_, i64>(5)?}))
        })?
        .collect::<Result<_, _>>()?)
}

/// (nombre, filtros, si ya se miró alguna vez)
pub fn leer(con: &Connection, id: i64) -> Res<(String, Value, bool)> {
    let (n, f, u): (String, String, Option<i64>) = con.query_row("SELECT nombre, filtros, ultima FROM vigilancias WHERE id=?", [id], |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?))).optional()?.ok_or_else(|| no_existe("Esa búsqueda ya no se vigila."))?;
    Ok((n, serde_json::from_str(&f).unwrap_or_default(), u.is_some()))
}

/// Guarda lo encontrado y devuelve cuántas obras son nuevas. La primera vez todo cuenta como conocido; después, lo que ya
/// está en la biblioteca tampoco es novedad. Una obra se reconoce por su DOI o por su título y año.
pub fn anotar(con: &mut Connection, id: i64, obras: &[Value]) -> Res<usize> {
    let primera = !leer(con, id)?.2;
    let tx = con.transaction()?;
    let mut nuevas = 0;
    for o in obras {
        let (titulo, doi, anio) = (o["titulo"].as_str().unwrap_or(""), o["doi"].as_str().unwrap_or(""), o["anio"].as_i64());
        if titulo.is_empty() {
            continue;
        }
        let (k, por_titulo) = (clave(titulo, doi, anio), clave(titulo, "", anio));
        if tx.query_row("SELECT 1 FROM vigiladas WHERE vigilancia_id=? AND clave IN (?,?)", params![id, k, por_titulo], |_| Ok(())).optional()?.is_some() {
            continue;
        }
        let es_nueva = !primera && o["en_biblioteca"].is_null();
        tx.execute("INSERT INTO vigiladas(vigilancia_id, clave, obra, estado, fecha) VALUES (?,?,?,?,?)", params![id, k, if es_nueva { o.to_string() } else { "{}".into() }, if es_nueva { "nueva" } else { "conocida" }, ahora()])?;
        if k != por_titulo {
            tx.execute("INSERT OR IGNORE INTO vigiladas(vigilancia_id, clave, estado, fecha) VALUES (?,?,'conocida',?)", params![id, por_titulo, ahora()])?;
        }
        nuevas += es_nueva as usize;
    }
    tx.execute("UPDATE vigilancias SET ultima=? WHERE id=?", params![ahora(), id])?;
    tx.commit()?;
    Ok(nuevas)
}

pub fn nuevas(con: &Connection, id: i64) -> Res<Vec<Value>> {
    Ok(con
        .prepare("SELECT v.clave, v.obra, v.fecha FROM vigiladas v WHERE v.vigilancia_id=? AND v.estado='nueva' ORDER BY v.fecha DESC, v.rowid")?
        .query_map([id], |r| {
            let mut o: Value = serde_json::from_str(&r.get::<_, String>(1)?).unwrap_or_default();
            o["clave_vigilada"] = json!(r.get::<_, String>(0)?);
            o["hallada"] = json!(r.get::<_, i64>(2)?);
            Ok(o)
        })?
        .collect::<Result<_, _>>()?)
}

/// Marca como vistas unas obras, o todas si no se dice cuáles.
pub fn vistas(con: &Connection, id: i64, claves: &[String]) -> Res<usize> {
    if claves.is_empty() {
        return Ok(con.execute("UPDATE vigiladas SET estado='vista', obra='{}' WHERE vigilancia_id=? AND estado='nueva'", [id])?);
    }
    let mut n = 0;
    for k in claves {
        n += con.execute("UPDATE vigiladas SET estado='vista', obra='{}' WHERE vigilancia_id=? AND clave=? AND estado='nueva'", params![id, k])?;
    }
    Ok(n)
}

pub fn borrar(con: &Connection, id: i64) -> Res<()> {
    if con.execute("DELETE FROM vigilancias WHERE id=?", [id])? == 0 {
        return Err(no_existe("Esa búsqueda ya no se vigila."));
    }
    Ok(())
}

#[cfg(test)]
mod pruebas {
    use super::*;

    #[test]
    fn solo_cuenta_lo_que_no_habia_salido() {
        let mut con = crate::db::de_prueba("vigilancia");
        let id = crear(&con, "Propósito", "purpose in life", &json!({"q": "purpose in life", "fuentes": "crossref"})).unwrap();
        let o = |t: &str, doi: &str| json!({"titulo": t, "doi": doi, "anio": 2026, "en_biblioteca": null});
        // la primera vez se toma nota de lo que ya había
        assert_eq!(anotar(&mut con, id, &[o("Uno", "10.1/a"), o("Dos", "")]).unwrap(), 0);
        assert_eq!(listar(&con).unwrap()[0]["nuevas"], 0);
        // «Uno» sin DOI y «Dos» ya con DOI son las mismas obras; «Cuatro» está en la biblioteca
        let mut cuatro = o("Cuatro", "10.1/d");
        cuatro["en_biblioteca"] = json!(7);
        assert_eq!(anotar(&mut con, id, &[o("Uno", ""), o("Dos", "10.1/b"), o("Tres", "10.1/c"), cuatro]).unwrap(), 1);
        let n = nuevas(&con, id).unwrap();
        assert_eq!((n.len(), n[0]["titulo"].as_str()), (1, Some("Tres")));
        assert_eq!(vistas(&con, id, &[n[0]["clave_vigilada"].as_str().unwrap().into()]).unwrap(), 1);
        assert_eq!(anotar(&mut con, id, &[o("Tres", "10.1/c")]).unwrap(), 0);
        assert!(crear(&con, " ", "x", &json!({})).is_err());
        borrar(&con, id).unwrap();
        assert!(borrar(&con, id).is_err() && nuevas(&con, id).unwrap().is_empty());
    }
}
