//! Exportación REFI-QDA (.qdpx), el formato con el que se entienden QualCoder, NVivo, ATLAS.ti y MAXQDA: un proyecto con
//! los códigos, los textos de los documentos y los recortes en su posición exacta.
use super::{sitio, Codigo, Filtro, Memo, Recorte};
use crate::util::{ahora, fecha_hora, sha256, Res};
use rusqlite::Connection;
use std::collections::BTreeMap;

/// Códigos dentro de códigos: lo que se escribe y lo que se lee.
pub(super) const NIVELES: usize = 200;
pub(super) const COLORES: [&str; super::COLORES] = ["#3b5bdb", "#d9480f", "#0b7a5b", "#c2255c", "#7048e8", "#8a6700", "#0c7c91", "#5f6875", "#4a7a0a", "#9c36b5"];

/// Identificador estable: el mismo elemento lleva siempre el mismo, así que dos exportaciones se pueden comparar. Los de otro
/// proyecto son distintos: al juntar los dos en un programa, nada se confunde.
fn guid(semilla: &str, que: &str, id: i64) -> String {
    let h = sha256(format!("ragis:{semilla}:{que}:{id}").as_bytes());
    format!("{}-{}-4{}-a{}-{}", &h[..8], &h[8..12], &h[13..16], &h[17..20], &h[20..32])
}

fn cuando(seg: i64) -> String {
    format!("{}Z", fecha_hora(seg).replace(' ', "T"))
}

/// Las referencias a los memos que cumplen algo.
type Notas<'a> = dyn Fn(&dyn Fn(&Memo) -> bool) -> String + 'a;

fn rama(v: &[Codigo], padre: Option<i64>, nivel: usize, guid: &dyn Fn(&str, i64) -> String, notas: &Notas) -> String {
    // un proyecto con más niveles tampoco se puede traer
    if nivel >= NIVELES {
        return String::new();
    }
    v.iter()
        .filter(|c| c.padre_id == padre)
        .map(|c| {
            let color = COLORES[c.color.parse::<usize>().unwrap_or(0) % COLORES.len()];
            let nota = if c.descripcion.is_empty() { String::new() } else { format!("<Description>{}</Description>", esc(&c.descripcion)) };
            format!("<Code guid=\"{}\" name=\"{}\" isCodable=\"true\" color=\"{color}\">{nota}{}{}</Code>", guid("codigo", c.id), esc(&c.nombre), notas(&|m| m.codigo_id == Some(c.id)), rama(v, Some(c.id), nivel + 1, guid, notas))
        })
        .collect()
}

/// Para poner dentro del XML. También los nombres pueden traer caracteres que no admite.
fn esc(t: &str) -> String {
    crate::formatos::esc(&limpio(t))
}

/// Los caracteres que XML no admite (algunos PDF los traen) rompen el archivo entero.
fn limpio(t: &str) -> String {
    t.chars().filter(|c| !c.is_control() || matches!(c, '\n' | '\t')).collect()
}

/// Qué artículo es, para quien lo lea y para cuando vuelva.
fn marca(con: &Connection, doc: i64) -> rusqlite::Result<String> {
    let (autores, anio, doi): (String, Option<i64>, String) = con.query_row("SELECT autores, anio, doi FROM documentos WHERE id=?", [doc], |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?)))?;
    Ok([super::destino::MARCA.into(), autores, anio.map_or(String::new(), |a| a.to_string()), doi].join(" · "))
}

pub struct Proyecto {
    pub bytes: Vec<u8>,
    pub documentos: usize,
    pub recortes: usize,
    /// Recortes cuyo texto no está en el del documento: van al final, bajo «Recortes».
    pub aparte: usize,
}

/// El proyecto entero, o solo los datos propios o la literatura (`ambito`). Entran los artículos que tienen recortes y todas las
/// entrevistas: las que aún no se han codificado también son del estudio.
pub fn proyecto(con: &Connection, nombre: &str, ambito: &str) -> Res<Proyecto> {
    let codigos = super::codigos(con)?;
    let recortes = super::recortes(con, &Filtro { ambito: ambito.into(), ..Default::default() })?;
    let semilla: String = con.query_row("SELECT valor FROM refi_semilla", [], |r| r.get(0))?;
    let guid = |que: &str, id: i64| guid(&semilla, que, id);
    let yo = guid("usuario", 0);
    // quién puso cada código, con su nombre: así lo lee el otro programa
    let puso: BTreeMap<(i64, i64), String> = con.prepare("SELECT recorte_id, codigo_id, quien FROM recorte_codigos WHERE quien<>''")?.query_map([], |r| Ok(((r.get(0)?, r.get(1)?), r.get(2)?)))?.collect::<Result<_, _>>()?;
    let de_quien = |quien: &str| guid(&format!("usuario:{quien}"), 0);
    let mut personas: BTreeMap<String, String> = [(yo.clone(), "RAGIS".to_string())].into();
    let ahora = cuando(ahora());
    let firma = |seg: i64| format!("creatingUser=\"{yo}\" creationDateTime=\"{}\"", cuando(seg));
    let mut por_doc: BTreeMap<i64, Vec<&Recorte>> = BTreeMap::new();
    recortes.iter().for_each(|r| por_doc.entry(r.doc_id).or_default().push(r));
    let propias: BTreeMap<i64, (String, i64)> = if ambito == "literatura" { Default::default() } else { con.prepare("SELECT id, titulo, creado FROM documentos WHERE propio=1")?.query_map([], |r| Ok((r.get(0)?, (r.get(1)?, r.get(2)?))))?.collect::<Result<_, _>>()? };
    for d in propias.keys() {
        por_doc.entry(*d).or_default();
    }
    // los de una entrevista van con las entrevistas; los que no son de ningún documento, siempre
    let mut memos = super::memos(con)?;
    memos.retain(|m| match ambito {
        "literatura" => !m.propio,
        "propios" => m.propio || m.doc_id.is_none(),
        _ => true,
    });
    // a qué código y a qué documento se refiere cada memo
    let notas_de = |suya: &dyn Fn(&Memo) -> bool| memos.iter().filter(|m| suya(m)).map(|m| format!("<NoteRef targetGUID=\"{}\"/>", guid("memo", m.id))).collect::<String>();
    let mut fuentes = String::new();
    let mut archivos: Vec<(String, String)> = vec![];
    let mut aparte = 0;
    for (doc, rs) in &por_doc {
        let leido = sitio::Texto::nuevo(&limpio(&sitio::Texto::de(con, *doc)?.letras.into_iter().collect::<String>()));
        let sitios = sitio::de_documento(con, *doc, &leido)?;
        let mut texto = leido.letras;
        let mut sin_sitio = false;
        let mut trozos = String::new();
        for r in rs {
            let (a, b) = sitios.get(&r.id).copied().unwrap_or_else(|| {
                // no está en el texto leído (o el documento es solo una referencia): se añade al final
                if !std::mem::replace(&mut sin_sitio, true) {
                    texto.extend(if texto.is_empty() { "Recortes" } else { "\n\nRecortes" }.chars());
                }
                aparte += 1;
                texto.extend("\n\n".chars());
                let a = texto.len();
                texto.extend(limpio(&r.texto).chars());
                (a, texto.len())
            });
            let inicio: String = r.texto.split_whitespace().take(8).collect::<Vec<_>>().join(" ");
            let nota = [r.lugar().unwrap_or_default(), r.nota.clone()].into_iter().filter(|x| !x.is_empty()).collect::<Vec<_>>().join(". ");
            let nota = if nota.is_empty() { nota } else { format!("<Description>{}</Description>", esc(&limpio(&nota))) };
            let mut codigos = String::new();
            for c in &r.codigos {
                let autor = puso.get(&(r.id, *c)).map_or(yo.clone(), |q| de_quien(q));
                if let Some(q) = puso.get(&(r.id, *c)) {
                    personas.insert(autor.clone(), q.clone());
                }
                codigos += &format!("<Coding guid=\"{}\" creatingUser=\"{autor}\" creationDateTime=\"{}\"><CodeRef targetGUID=\"{}\"/></Coding>", guid(&format!("codificacion:{c}"), r.id), cuando(r.creado), guid("codigo", *c));
            }
            trozos.push_str(&format!("<PlainTextSelection guid=\"{}\" name=\"{}\" startPosition=\"{a}\" endPosition=\"{b}\" {}>{nota}{codigos}</PlainTextSelection>", guid("recorte", r.id), esc(&limpio(&inicio)), firma(r.creado)));
        }
        let g = guid("documento", *doc);
        let (titulo, creado) = propias.get(doc).cloned().unwrap_or_else(|| (rs[0].titulo.clone(), rs.iter().map(|r| r.creado).min().unwrap_or(0)));
        let suyas = notas_de(&|m| m.doc_id == Some(*doc));
        // al volver, un artículo no se confunde con una entrevista
        let marca = match propias.contains_key(doc) || rs.iter().any(|r| r.propio) {
            true => String::new(),
            false => format!("<Description>{}</Description>", esc(&limpio(&marca(con, *doc)?))),
        };
        fuentes.push_str(&format!("<TextSource guid=\"{g}\" name=\"{}\" plainTextPath=\"internal://{g}.txt\" {}>{marca}{trozos}{suyas}</TextSource>", esc(&limpio(&titulo)), firma(creado)));
        archivos.push((format!("Sources/{g}.txt"), texto.into_iter().collect()));
    }
    // cada memo, en su archivo: así los leen los programas que los guardan como diario
    let mut notas = String::new();
    for m in &memos {
        let g = guid("memo", m.id);
        let de = [m.documento.clone(), m.codigo_id.and_then(|c| codigos.iter().find(|x| x.id == c)).map(|c| c.nombre.clone()).unwrap_or_default()];
        let de = de.iter().filter(|x| !x.is_empty()).cloned().collect::<Vec<_>>().join(" · ");
        notas.push_str(&format!("<Note guid=\"{g}\" name=\"{}\" plainTextPath=\"internal://{g}.txt\" {}/>", esc(&limpio(&m.titulo)), firma(m.creado)));
        archivos.push((format!("Sources/{g}.txt"), limpio(&if de.is_empty() { m.texto.clone() } else { format!("{}\n\n[{de}]", m.texto) })));
    }
    let bloque = |n: &str, x: String| if x.is_empty() { x } else { format!("<{n}>{x}</{n}>") };
    let xml = format!(
        "<?xml version=\"1.0\" encoding=\"utf-8\"?>\n<Project name=\"{}\" origin=\"RAGIS {}\" creatingUserGUID=\"{yo}\" creationDateTime=\"{ahora}\" xmlns=\"urn:QDA-XML:project:1.0\" xmlns:xsi=\"http://www.w3.org/2001/XMLSchema-instance\" xsi:schemaLocation=\"urn:QDA-XML:project:1.0 http://schema.qdasoftware.org/versions/Project/v1.0/Project.xsd\"><Users>{}</Users>{}{}{}</Project>\n",
        esc(nombre),
        crate::VERSION,
        personas.iter().map(|(g, n)| format!("<User guid=\"{g}\" name=\"{}\"/>", esc(n))).collect::<String>(),
        bloque("CodeBook", bloque("Codes", rama(&codigos, None, 0, &guid, &notas_de))),
        bloque("Sources", fuentes),
        bloque("Notes", notas)
    );
    archivos.insert(0, ("project.qde".into(), xml));
    Ok(Proyecto { bytes: crate::word::comprimir(&archivos).map_err(crate::util::malo)?, documentos: por_doc.len(), recortes: recortes.len(), aparte })
}
