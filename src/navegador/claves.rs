//! Las claves de la extensión. Se enseñan una vez y aquí solo queda su huella; cada una vale para un navegador, el primero que
//! la usa, y en un servidor de equipos hace lo que pueda hacer quien la creó.
use crate::auth::token;
use crate::util::{ahora, malo, no_existe, sha256, Fallo, Res};
use axum::http::StatusCode;
use rusqlite::{params, Connection, OptionalExtension};
use serde_json::{json, Value};

/// `persona_id`: quién la creó en un servidor de equipos (0 en el modo personal). `origen`: la extensión que la usa.
pub fn preparar(con: &Connection) -> rusqlite::Result<()> {
    con.execute_batch(
        "CREATE TABLE IF NOT EXISTS navegador_claves(
            id INTEGER PRIMARY KEY AUTOINCREMENT, huella TEXT NOT NULL UNIQUE, final TEXT NOT NULL, nombre TEXT NOT NULL,
            persona_id INTEGER NOT NULL DEFAULT 0, origen TEXT NOT NULL DEFAULT '', creada INTEGER NOT NULL, usada INTEGER,
            guardadas INTEGER NOT NULL DEFAULT 0);",
    )
}

const MAXIMO: i64 = 10;
pub const MALA: &str = "Esa clave no vale: se anuló o está mal copiada. Crea otra en RAGIS, en Ajustes, Navegador.";

/// Crea una clave. Es la única vez que se ve entera.
pub fn crear(con: &Connection, persona: i64, nombre: &str) -> Res<(i64, String)> {
    let nombre = nombre.trim();
    if nombre.is_empty() || nombre.chars().count() > 60 || nombre.contains(char::is_control) {
        return Err(malo("Ponle un nombre a la clave (60 caracteres como mucho): por ejemplo, el del navegador."));
    }
    if con.query_row("SELECT count(*) FROM navegador_claves WHERE persona_id=?", [persona], |r| r.get::<_, i64>(0))? >= MAXIMO {
        return Err(malo("Ya hay diez claves: anula antes alguna que no uses."));
    }
    let t = token();
    con.execute("INSERT INTO navegador_claves(huella, final, nombre, persona_id, creada) VALUES (?,?,?,?,?)", params![sha256(t.as_bytes()), &t[t.len() - 4..], nombre, persona, ahora()])?;
    Ok((con.last_insert_rowid(), t))
}

/// Las de una persona, sin la clave.
pub fn ver(con: &Connection, persona: i64) -> Res<Vec<Value>> {
    let v = con
        .prepare("SELECT id, nombre, final, origen, creada, usada, guardadas FROM navegador_claves WHERE persona_id=? ORDER BY id")?
        .query_map([persona], |r| {
            let navegador = match r.get::<_, String>(3)?.split("://").next() {
                Some("chrome-extension") => "Chrome o Edge",
                Some("moz-extension") => "Firefox",
                Some("safari-web-extension") => "Safari",
                _ => "",
            };
            Ok(json!({"id": r.get::<_, i64>(0)?, "nombre": r.get::<_, String>(1)?, "final": r.get::<_, String>(2)?, "navegador": navegador, "creada": r.get::<_, i64>(4)?, "usada": r.get::<_, Option<i64>>(5)?, "guardadas": r.get::<_, i64>(6)?}))
        })?
        .collect::<Result<_, _>>()?;
    Ok(v)
}

pub fn anular(con: &Connection, persona: i64, id: i64) -> Res<()> {
    if con.execute("DELETE FROM navegador_claves WHERE id=? AND persona_id=?", [id, persona])? == 0 {
        return Err(no_existe("Esa clave ya no existe."));
    }
    Ok(())
}

/// Todas las de alguien que deja el proyecto.
pub fn anular_todas(con: &Connection, persona: i64) -> rusqlite::Result<usize> {
    con.execute("DELETE FROM navegador_claves WHERE persona_id=?", [persona])
}

/// ¿Vale? Devuelve de qué persona es. La primera extensión que la usa se queda con ella: copiada a otra, no sirve.
pub fn comprobar(con: &Connection, clave: &str, origen: &str) -> Res<i64> {
    let mala = || Fallo(StatusCode::UNAUTHORIZED, MALA.into());
    if clave.len() != 64 || !clave.bytes().all(|c| c.is_ascii_hexdigit()) {
        return Err(mala());
    }
    let h = sha256(clave.as_bytes());
    let (id, persona, suyo, usada): (i64, i64, String, Option<i64>) =
        con.query_row("SELECT id, persona_id, origen, usada FROM navegador_claves WHERE huella=?", [&h], |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?, r.get(3)?))).optional()?.ok_or_else(mala)?;
    let nueva = suyo.is_empty() && con.execute("UPDATE navegador_claves SET origen=? WHERE id=? AND origen=''", params![origen, id])? == 1;
    if !nueva && suyo != origen {
        return Err(Fallo(StatusCode::UNAUTHORIZED, "Esa clave ya la usa otro navegador, o volviste a instalar la extensión. Crea otra en RAGIS, en Ajustes, Navegador.".into()));
    }
    let a = ahora();
    if usada.is_none_or(|u| a - u > 60) {
        con.execute("UPDATE navegador_claves SET usada=? WHERE id=?", params![a, id])?;
    }
    Ok(persona)
}

pub fn contar(con: &Connection, clave: &str, n: usize) -> rusqlite::Result<()> {
    con.execute("UPDATE navegador_claves SET guardadas=guardadas+? WHERE huella=?", params![n as i64, sha256(clave.as_bytes())]).map(|_| ())
}

#[cfg(test)]
mod pruebas {
    use super::*;
    const EDGE: &str = "chrome-extension://abcdefghijklmnopabcdefghijklmnop";

    #[test]
    fn se_crea_se_ata_a_un_navegador_y_se_anula() {
        let con = crate::db::de_prueba("claves");
        let (id, t) = crear(&con, 0, " Edge de casa ").unwrap();
        // ni la clave ni nada con que rehacerla
        let guardado: String = con.query_row("SELECT huella||final||nombre FROM navegador_claves", [], |r| r.get(0)).unwrap();
        assert!(!guardado.contains(&t) && guardado.contains(&t[60..]));
        assert!(comprobar(&con, "", EDGE).is_err() && comprobar(&con, &"0".repeat(64), EDGE).is_err() && comprobar(&con, &t[..63], EDGE).is_err());
        assert_eq!(comprobar(&con, &t, EDGE).unwrap(), 0);
        assert_eq!(ver(&con, 0).unwrap()[0]["navegador"], "Chrome o Edge");
        let otra = comprobar(&con, &t, "moz-extension://0f1febbe-d136-41f8-b123-327d5485cfc3").unwrap_err();
        assert!(otra.1.contains("otro navegador") && comprobar(&con, &t, EDGE).is_ok());
        assert!(anular(&con, 7, id).is_err(), "la de otra persona no se toca");
        anular(&con, 0, id).unwrap();
        assert_eq!(comprobar(&con, &t, EDGE).unwrap_err().0, StatusCode::UNAUTHORIZED);
        assert!(crear(&con, 0, " ").is_err());
        for _ in 0..10 {
            crear(&con, 3, "x").unwrap();
        }
        assert!(crear(&con, 3, "x").is_err() && ver(&con, 0).unwrap().is_empty());
        assert_eq!(anular_todas(&con, 3).unwrap(), 10);
    }
}
