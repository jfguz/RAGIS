//! OpenDocument (.odt) a Markdown.
use super::{abrir_zip_de, atributo, de_zip, entidades, piezas, punto, Convertido, Hoja, Pieza};
use std::collections::HashMap;

pub fn leer(bytes: &[u8], enfasis: bool) -> Result<Convertido, String> {
    let mut z = abrir_zip_de(bytes, "El .odt no es válido.")?;
    let xml = de_zip(&mut z, "content.xml").ok_or("El .odt no tiene content.xml.")?;
    let meta = de_zip(&mut z, "meta.xml").unwrap_or_default();
    let titulo = meta.split_once("<dc:title>").and_then(|(_, r)| r.split_once('<')).map(|(t, _)| entidades(t).trim().to_string()).unwrap_or_default();
    Ok(Convertido { markdown: a_markdown(&xml, enfasis)?, titulo, ..Default::default() })
}

/// Estilo de letra → marcas («**», «*»).
fn letras(xml: &str) -> HashMap<String, &'static str> {
    let mut v = HashMap::new();
    let mut nombre = String::new();
    for p in piezas(xml) {
        let Pieza::Abre(n, a, _) = p else { continue };
        if n == "style:style" {
            nombre = atributo(a, "style:name").filter(|_| atributo(a, "style:family").as_deref() == Some("text")).unwrap_or_default();
        } else if n == "style:text-properties" && !nombre.is_empty() {
            let (b, i) = (atributo(a, "fo:font-weight").as_deref() == Some("bold"), atributo(a, "fo:font-style").as_deref() == Some("italic"));
            v.insert(std::mem::take(&mut nombre), match (b, i) { (true, true) => "***", (true, _) => "**", (_, true) => "*", _ => "" });
        } else if n == "office:body" {
            break;
        }
    }
    v
}

pub fn a_markdown(xml: &str, enfasis: bool) -> Result<String, String> {
    let letras = if enfasis { letras(xml) } else { HashMap::new() };
    let mut m = Hoja::default();
    let (mut en_cuerpo, mut saltar) = (false, 0usize);
    let (mut listas, mut delante, mut notas) = (0usize, String::new(), 0usize);
    let mut spans: Vec<&str> = vec![];
    // dentro de una nota: lo que se escribía y con qué empezaba el párrafo
    let mut nota: Option<(String, String)> = None;
    for p in piezas(xml) {
        match p {
            Pieza::Abre(n, a, sola) => match n.as_str() {
                "office:text" => en_cuerpo = true,
                _ if !en_cuerpo => {}
                // lo borrado, los comentarios, la llamada de la nota (el número lo pone RAGIS) y los índices
                "text:tracked-changes" | "office:annotation" | "text:note-citation" | "text:sequence-decls" | "text:table-of-content" if !sola => saltar += 1,
                _ if saltar > 0 => {}
                "text:h" => delante = format!("{} ", "#".repeat(atributo(a, "text:outline-level").and_then(|x| x.parse().ok()).unwrap_or(1).clamp(1, 6))),
                "text:p" => delante = if listas > 0 { punto(listas, None) } else { String::new() },
                "text:list" => listas += 1,
                "text:line-break" => m.salto(),
                "text:tab" => m.escribir(" "),
                "text:s" => m.escribir(" "),
                "text:span" if !sola => {
                    let x = letras.get(&atributo(a, "text:style-name").unwrap_or_default()).copied().filter(|_| !m.en_tabla() && !delante.starts_with('#')).unwrap_or("");
                    m.escribir(x);
                    spans.push(x);
                }
                "text:note" => {
                    notas += 1;
                    nota = Some((m.apartar(), delante.clone()));
                }
                "table:table" => m.abrir_tabla(),
                "table:table-row" => m.fila(),
                "table:table-cell" => m.celda(1),
                _ => {}
            },
            Pieza::Cierra(n) => match n.as_str() {
                "text:tracked-changes" | "office:annotation" | "text:note-citation" | "text:sequence-decls" | "text:table-of-content" => saltar = saltar.saturating_sub(1),
                _ if saltar > 0 || !en_cuerpo => {}
                "text:p" | "text:h" if nota.is_some() => m.escribir(" "),
                "text:p" | "text:h" => m.cerrar(&delante),
                "text:list" => listas = listas.saturating_sub(1),
                "text:span" => {
                    let x = spans.pop().unwrap_or("");
                    m.escribir(x);
                }
                "text:note" => {
                    if let Some((antes, d)) = nota.take() {
                        m.nota(antes, &notas.to_string());
                        delante = d;
                    }
                }
                "table:table" => m.cerrar_tabla(),
                _ => {}
            },
            Pieza::Texto(t) if en_cuerpo && saltar == 0 => m.escribir(&entidades(t).replace('\n', " ")),
            Pieza::Texto(_) => {}
        }
    }
    m.terminar()
}
