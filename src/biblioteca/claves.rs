//! La clave con la que se cita cada obra al escribir («[@steger2006]») y dónde dice un texto una frase.
use super::pasajes_de;
use crate::{formatos, texto};
use regex::Regex;
use rusqlite::{params, Connection};
use std::collections::HashSet;
use std::sync::LazyLock;

/// ¿Está esa frase en el texto, palabra por palabra? En qué páginas. Una frase puede empezar en un pasaje y acabar en el siguiente.
pub fn donde_lo_dice(con: &Connection, doc_id: i64, frase: &str) -> rusqlite::Result<Option<Vec<i64>>> {
    let junto = |t: &str| texto::normalizar(t).chars().filter(|c| c.is_alphanumeric()).collect::<String>();
    let (busca, ps) = (junto(frase), pasajes_de(con, doc_id)?);
    if busca.is_empty() {
        return Ok(None);
    }
    let mut v: Vec<i64> = ps.iter().filter(|p| junto(&p.texto).contains(&busca)).filter_map(|p| p.pagina_de(frase)).collect();
    v.dedup();
    if !v.is_empty() || ps.iter().any(|p| junto(&p.texto).contains(&busca)) {
        return Ok(Some(v));
    }
    let todo: Vec<String> = ps.iter().map(|p| junto(&p.texto)).collect();
    let Some(en) = todo.concat().find(&busca) else { return Ok(None) };
    let mut hasta = 0;
    let donde = todo.iter().position(|t| { hasta += t.len(); hasta > en });
    Ok(Some(donde.and_then(|i| ps[i].pagina_de(frase)).into_iter().collect()))
}

/// Pone clave de cita a los documentos que aún no la tienen, y otra a los que la recibieron sin autor («anon2019») y ya lo tienen.
pub fn poner_claves(con: &Connection) -> rusqlite::Result<()> {
    static SIN_AUTOR: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"^anon(\d{4})?[a-z]{0,2}$").expect("expresión fija"));
    let ya: Vec<(i64, String)> = con.prepare("SELECT id, clave FROM documentos WHERE clave GLOB 'anon*' AND propio=0 AND trim(firma(autores, clase, libro))<>''")?.query_map([], |r| Ok((r.get(0)?, r.get(1)?)))?.collect::<Result<_, _>>()?;
    for (id, _) in ya.into_iter().filter(|(_, c)| SIN_AUTOR.is_match(c)) {
        con.execute("UPDATE main.documentos SET clave='' WHERE id=?", [id])?;
    }
    let mut usadas: HashSet<String> = con.prepare("SELECT clave FROM documentos WHERE clave<>''")?.query_map([], |r| r.get(0))?.collect::<Result<_, _>>()?;
    let faltan: Vec<(i64, String, Option<i64>)> = con.prepare("SELECT id, firma(autores, clase, libro), anio FROM documentos WHERE clave='' AND propio=0 ORDER BY id")?.query_map([], |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?)))?.collect::<Result<_, _>>()?;
    for (id, autores, anio) in faltan {
        con.execute("UPDATE main.documentos SET clave=? WHERE id=?", params![formatos::clave_libre(&formatos::clave_de_cita(&autores, anio), &mut usadas), id])?;
    }
    Ok(())
}
