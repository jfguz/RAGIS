//! Lo propio de cada ficha: sacarlo con sus referencias y volver a traerlo sin repetir lo que ya está.
use super::{normalizar_etiquetas, obtener};
use crate::formatos::{Apuntes, Referencia, Subrayado};
use crate::texto;
use crate::util::{ahora, Res};
use rusqlite::{params, Connection};
use serde::Serialize;
use std::collections::HashMap;

/// Pone en cada referencia sus notas, sus subrayados y su estado. Las entrevistas no están en la bibliografía: no pasan por aquí.
pub fn con_lo_propio(con: &Connection, refs: &mut [(i64, Referencia)]) -> rusqlite::Result<()> {
    let mut suyos: HashMap<i64, Vec<Subrayado>> = HashMap::new();
    let mut st = con.prepare("SELECT doc_id, pagina, texto, nota FROM recortes ORDER BY doc_id, coalesce(pagina, 0), id")?;
    for x in st.query_map([], |r| Ok((r.get(0)?, Subrayado { pagina: r.get(1)?, texto: r.get(2)?, nota: r.get(3)? })))? {
        let (doc, s) = x?;
        suyos.entry(doc).or_default().push(s);
    }
    let mut st = con.prepare("SELECT notas, lectura, favorito, etiquetas FROM documentos WHERE id=? AND propio=0")?;
    for (id, r) in refs {
        r.apuntes = st.query_row([*id], |f| Ok(Apuntes { notas: f.get(0)?, lectura: f.get(1)?, favorito: f.get(2)?, etiquetas: f.get(3)?, subrayados: suyos.remove(id).unwrap_or_default() }))?;
    }
    Ok(())
}

/// Lo que entró de verdad.
#[derive(Serialize, Default, Debug, PartialEq)]
pub struct Traido {
    pub fichas: usize,
    pub subrayados: usize,
}

/// Para saber si dos textos son el mismo: sin tildes, espacios ni comillas, pero con los signos que cambian un resultado.
fn huella(t: &str) -> String {
    texto::normalizar(t).chars().map(|c| if matches!(c, '–' | '—' | '−' | '‐' | '‑') { '-' } else { c }).filter(|c| c.is_alphanumeric() || "-<>=+%≤≥".contains(*c)).collect()
}

/// Lo de aquí y lo que llega, sin decir nada dos veces.
fn unir(mio: &str, suyo: &str) -> String {
    let (a, b) = (huella(mio), huella(suyo));
    if a.contains(&b) {
        mio.into()
    } else if b.contains(&a) {
        suyo.into()
    } else {
        format!("{}\n\n{}", mio.trim_end(), suyo.trim_start())
    }
}

/// Añade lo que falte. Nunca quita ni cambia lo que haya aquí: si la ficha ya tiene su estado de lectura, se queda.
pub fn traer(con: &Connection, id: i64, a: &Apuntes) -> Res<Traido> {
    let d = obtener(con, id)?;
    if !a.hay() || d.propio {
        return Ok(Traido::default());
    }
    let (notas, etiquetas) = (unir(&d.notas, &a.notas), normalizar_etiquetas(&format!("{},{}", d.etiquetas, a.etiquetas)));
    let etiquetas = if etiquetas == normalizar_etiquetas(&d.etiquetas) { d.etiquetas.clone() } else { etiquetas };
    let lectura = if d.lectura.is_empty() { a.lectura.clone() } else { d.lectura.clone() };
    let favorito = d.favorito || a.favorito;
    let mut cambia = (&notas, &etiquetas, &lectura, favorito) != (&d.notas, &d.etiquetas, &d.lectura, d.favorito);
    if cambia {
        con.execute("UPDATE documentos SET notas=?, etiquetas=?, lectura=?, favorito=?, modificado=? WHERE id=?", params![notas, etiquetas, lectura, favorito, ahora(), id])?;
    }
    type Hay = (i64, Option<i64>, String, String);
    let mut hay: Vec<Hay> = con.prepare_cached("SELECT id, pagina, texto, nota FROM recortes WHERE doc_id=? ORDER BY id")?.query_map([id], |r| Ok((r.get(0)?, r.get(1)?, huella(&r.get::<_, String>(2)?), r.get(3)?)))?.collect::<Result<_, _>>()?;
    let mut subrayados = 0;
    for s in &a.subrayados {
        let h = huella(&s.texto);
        // cada uno de los que hay responde por uno solo: el mismo texto puede estar subrayado dos veces
        let igual = hay.iter().position(|x| x.2 == h && x.1 == s.pagina).or_else(|| hay.iter().position(|x| x.2 == h && (x.1.is_none() || s.pagina.is_none())));
        if let Some(i) = igual {
            let (n, _, _, nota) = hay.swap_remove(i);
            let junta = unir(&nota, &s.nota);
            if junta != nota {
                con.prepare_cached("UPDATE recortes SET nota=? WHERE id=?")?.execute(params![junta, n])?;
                cambia = true;
            }
        } else if !s.texto.trim().is_empty() {
            con.prepare_cached("INSERT INTO recortes(doc_id, pagina, texto, nota, creado) VALUES (?,?,?,?,?)")?.execute(params![id, s.pagina, s.texto.trim(), s.nota.trim(), ahora()])?;
            subrayados += 1;
        }
    }
    Ok(Traido { fichas: usize::from(cambia || subrayados > 0), subrayados })
}
