//! Lo que la persona corrige a mano en un documento.
use super::{normalizar_etiquetas, obtener, Documento, LECTURAS};
use crate::formatos::Libro;
use crate::texto;
use crate::util::{ahora, malo, Res};
use rusqlite::{params, Connection, OptionalExtension};
use serde::Deserialize;

#[derive(Deserialize, Default)]
#[serde(default)]
pub struct Cambios {
    pub titulo: Option<String>,
    pub autores: Option<String>,
    pub anio: Option<Option<i64>>,
    /// En el sitio del año. Va siempre con `anio`.
    pub en_prensa: Option<bool>,
    pub doi: Option<String>,
    pub revista: Option<String>,
    pub resumen: Option<String>,
    pub volumen: Option<String>,
    pub numero: Option<String>,
    pub paginas: Option<String>,
    pub clase: Option<String>,
    pub etiquetas: Option<String>,
    pub notas: Option<String>,
    pub favorito: Option<bool>,
    pub lectura: Option<String>,
    /// Sin DOI: un ISBN, un PMID, un número de arXiv o una dirección, tal como lo escriba la persona.
    pub otro_id: Option<String>,
    pub editores: Option<String>,
    pub editorial: Option<String>,
    pub edicion: Option<String>,
    pub lugar: Option<String>,
    pub genero: Option<String>,
    pub traductores: Option<String>,
    pub anio_original: Option<String>,
    /// Con la que se cita al escribir: «[@steger2006]».
    pub clave: Option<String>,
}

pub const CLASES: &[&str] = &["article", "book", "chapter", "thesis", "conference", "report"];

pub fn clase_valida(c: &str) -> String {
    if CLASES.contains(&c) { c.to_string() } else { "article".into() }
}

pub fn actualizar(con: &Connection, id: i64, c: &Cambios) -> Res<Documento> {
    let d = obtener(con, id)?;
    let titulo = c.titulo.clone().unwrap_or(d.titulo).trim().to_string();
    if titulo.is_empty() {
        return Err(malo("El título no puede quedar vacío."));
    }
    let doi = c.doi.as_deref().map(texto::limpiar_doi).unwrap_or_else(|| d.doi.clone());
    if !doi.is_empty() {
        let otro: Option<i64> = con.query_row("SELECT id FROM documentos WHERE lower(doi)=? AND id<>?", params![doi, id], |r| r.get(0)).optional()?;
        if let Some(o) = otro {
            return Err(malo(format!("Ese DOI ya está en otro documento (id {o}).")));
        }
    }
    let otro = match c.otro_id.as_deref().map(str::trim) {
        None => d.otro_id.clone(),
        Some("") => String::new(),
        Some(t) => crate::identificar::leer(t).ok_or_else(|| malo("Ese identificador no vale: escribe un ISBN (con todas sus cifras), un PMID, un número de arXiv o una dirección que empiece por https://."))?,
    };
    // lo que se comprobó era del identificador de antes
    if doi != d.doi || (doi.is_empty() && otro != d.otro_id) {
        con.execute("UPDATE documentos SET doi_estado='', doi_comprobado=NULL, diferencias='' WHERE id=?", [id])?;
    }
    con.execute("UPDATE documentos SET otro_id=? WHERE id=?", params![otro, id])?;
    let etiquetas = c.etiquetas.as_deref().map(normalizar_etiquetas).unwrap_or(d.etiquetas);
    if let Some(cl) = &c.clase {
        if !CLASES.contains(&cl.as_str()) {
            return Err(malo(format!("Tipo de obra no válido (usa: {}).", CLASES.join(", "))));
        }
    }
    if let Some(l) = &c.lectura {
        if !LECTURAS.contains(&l.as_str()) {
            return Err(malo("Estado de lectura no válido."));
        }
        con.execute("UPDATE documentos SET lectura=? WHERE id=?", params![l, id])?;
    }
    // «-0398» puede ser el 398 o el 399 a. C., según quién lo escriba
    if c.anio_original.as_deref().is_some_and(|a| a.trim().starts_with('-')) {
        return Err(malo("Escribe el año de la obra original con su era: «398 a. C.»."));
    }
    if let Some(k) = c.clave.as_deref().map(|k| k.trim().trim_start_matches('@')).filter(|k| *k != d.clave) {
        // lo que admiten a la vez BibTeX, Pandoc y Quarto
        if !k.is_empty() && (k.chars().count() > 80 || !k.starts_with(|c: char| c.is_ascii_alphanumeric() || c == '_') || !k.chars().all(|c| c.is_ascii_alphanumeric() || "_-:.+/".contains(c))) {
            return Err(malo("La clave empieza por una letra o un número y no lleva espacios, tildes ni otros signos que - _ : . + /"));
        }
        if !k.is_empty() && con.query_row("SELECT 1 FROM documentos WHERE lower(clave)=lower(?) AND id<>?", params![k, id], |_| Ok(())).optional()?.is_some() {
            return Err(malo(format!("Otra obra ya tiene la clave «{k}».")));
        }
        con.execute("UPDATE documentos SET clave=? WHERE id=?", params![k, id])?;
    }
    let o = |x: &Option<String>, antes: &str| x.as_deref().unwrap_or(antes).trim().to_string();
    let l = &d.libro;
    let libro = Libro { editores: o(&c.editores, &l.editores), editorial: o(&c.editorial, &l.editorial), edicion: o(&c.edicion, &l.edicion), lugar: o(&c.lugar, &l.lugar), genero: o(&c.genero, &l.genero), isbn: l.isbn.clone(), traductores: o(&c.traductores, &l.traductores), anio_original: o(&c.anio_original, &l.anio_original), en_prensa: if c.anio.is_some() || c.en_prensa.is_some() { c.en_prensa.unwrap_or(false) && c.anio.flatten().is_none() } else { l.en_prensa } };
    con.execute(
        "UPDATE documentos SET volumen=?, numero=?, paginas=?, clase=?, libro=? WHERE id=?",
        params![
            c.volumen.clone().unwrap_or(d.volumen).trim(),
            c.numero.clone().unwrap_or(d.numero).trim(),
            c.paginas.clone().unwrap_or(d.paginas).trim(),
            c.clase.clone().unwrap_or(d.clase),
            libro.a_texto(),
            id
        ],
    )?;
    con.execute(
        "UPDATE documentos SET titulo=?, autores=?, anio=?, doi=?, revista=?, resumen=?, etiquetas=?, notas=?, favorito=?, modificado=? WHERE id=?",
        params![
            titulo,
            c.autores.clone().unwrap_or(d.autores).trim(),
            c.anio.unwrap_or(if c.en_prensa == Some(true) { None } else { d.anio }),
            doi,
            c.revista.clone().unwrap_or(d.revista).trim(),
            c.resumen.clone().unwrap_or(d.resumen),
            etiquetas,
            c.notas.clone().unwrap_or(d.notas),
            c.favorito.unwrap_or(d.favorito) as i64,
            ahora(),
            id
        ],
    )?;
    // la persona ya miró quién la firma: deja de estar por revisar
    if c.autores.is_some() {
        con.execute("UPDATE documentos SET meta_estado='propio' WHERE id=? AND meta_estado='revisar' AND trim(firma(autores, clase, libro))<>'' AND (anio IS NOT NULL OR libro LIKE '%\"en_prensa\":true%')", [id])?;
    }
    obtener(con, id)
}

/// Une dos fichas de la misma obra: lo que colgaba de `de` pasa a `a`, y `de` desaparece.
pub fn fundir(con: &Connection, de: i64, a: i64) -> rusqlite::Result<()> {
    for (tabla, col) in [("recortes", "doc_id"), ("memos", "doc_id"), ("ideas", "doc_id"), ("matriz_documentos", "doc_id"), ("celdas", "doc_id"), ("celdas_segundas", "doc_id"), ("escala_usos", "doc_id"), ("contradicciones", "doc_a"), ("contradicciones", "doc_b")] {
        con.execute(&format!("UPDATE OR IGNORE {tabla} SET {col}=?2 WHERE {col}=?1"), [de, a])?;
    }
    con.execute("UPDATE OR IGNORE tesis_evidencia SET ref=?2 WHERE tipo='documento' AND ref=?1", [de.to_string(), a.to_string()])?;
    con.execute("UPDATE OR IGNORE tesis_evidencia SET ref=substr(ref, 1, instr(ref, ':'))||?2 WHERE tipo='fila' AND substr(ref, instr(ref, ':')+1)=?1", [de.to_string(), a.to_string()])?;
    // y en las respuestas guardadas y los metaanálisis, donde va escrito dentro
    for (tabla, col) in [("preguntas", "fuentes"), ("preguntas", "detalle"), ("metaanalisis", "estudios")] {
        let v: Vec<(i64, String)> = con.prepare(&format!("SELECT id, {col} FROM {tabla} WHERE instr({col}, '\"doc_id\":'||?1)>0"))?.query_map([de], |r| Ok((r.get(0)?, r.get(1)?)))?.collect::<Result<_, _>>()?;
        for (id, t) in v {
            let Ok(mut j) = serde_json::from_str::<serde_json::Value>(&t) else { continue };
            cambiar_doc(&mut j, de, a);
            con.execute(&format!("UPDATE {tabla} SET {col}=? WHERE id=?"), params![j.to_string(), id])?;
        }
    }
    // de quién es cada caso de una tabla de datos: {"variable": "id", "de": {"135": "1"}}
    let v: Vec<(i64, String)> = con.prepare("SELECT id, casos FROM datos_tablas WHERE casos<>'{}'")?.query_map([], |r| Ok((r.get(0)?, r.get(1)?)))?.collect::<Result<_, _>>()?;
    for (id, t) in v {
        let Ok(mut j) = serde_json::from_str::<serde_json::Value>(&t) else { continue };
        let Some(m) = j["de"].as_object_mut() else { continue };
        if let Some(caso) = m.remove(&de.to_string()) {
            m.entry(a.to_string()).or_insert(caso);
            con.execute("UPDATE datos_tablas SET casos=? WHERE id=?", params![j.to_string(), id])?;
        }
    }
    con.execute("DELETE FROM documentos WHERE id=?", [de])?;
    Ok(())
}

fn cambiar_doc(j: &mut serde_json::Value, de: i64, a: i64) {
    match j {
        serde_json::Value::Object(m) => {
            if m.get("doc_id").and_then(|x| x.as_i64()) == Some(de) {
                m.insert("doc_id".into(), a.into());
            }
            m.values_mut().for_each(|x| cambiar_doc(x, de, a));
        }
        serde_json::Value::Array(v) => v.iter_mut().for_each(|x| cambiar_doc(x, de, a)),
        _ => {}
    }
}
