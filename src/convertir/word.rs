//! Word (.docx) a Markdown. Lo borrado con control de cambios y los códigos de campo no son texto del documento.
use super::{abrir_zip_de, atributo, de_zip, entidades, piezas, punto, Convertido, Hoja, Pieza};
use std::collections::HashMap;

pub fn leer(bytes: &[u8], enfasis: bool) -> Result<Convertido, String> {
    let mut z = abrir_zip_de(bytes, "El .docx no es válido.")?;
    let documento = de_zip(&mut z, "word/document.xml").ok_or("El .docx no tiene word/document.xml.")?;
    let niveles = niveles(&de_zip(&mut z, "word/styles.xml").unwrap_or_default());
    let notas = notas(&[de_zip(&mut z, "word/footnotes.xml"), de_zip(&mut z, "word/endnotes.xml")]);
    let nucleo = de_zip(&mut z, "docProps/core.xml").unwrap_or_default();
    Ok(Convertido { markdown: a_markdown(&documento, &niveles, &notas, enfasis)?, titulo: de_elemento(&nucleo, "dc:title"), ..Default::default() })
}

fn de_elemento(xml: &str, nombre: &str) -> String {
    xml.split_once(&format!("<{nombre}>")).and_then(|(_, r)| r.split_once('<')).map(|(t, _)| entidades(t).trim().to_string()).unwrap_or_default()
}

/// Estilo → nivel de título. Vale el nivel de esquema o el nombre: «heading 2», «Título 2», «Title».
fn niveles(estilos: &str) -> HashMap<String, usize> {
    let mut v = HashMap::new();
    let mut id = String::new();
    for p in piezas(estilos) {
        let Pieza::Abre(n, a, _) = p else { continue };
        match n.as_str() {
            "w:style" => id = atributo(a, "w:styleId").unwrap_or_default(),
            "w:name" => {
                if let Some(k) = por_nombre(&atributo(a, "w:val").unwrap_or_default()) {
                    v.entry(id.clone()).or_insert(k);
                }
            }
            "w:outlinelvl" => {
                if let Some(k) = atributo(a, "w:val").and_then(|x| x.parse::<usize>().ok()).filter(|k| *k < 9) {
                    v.insert(id.clone(), (k + 1).min(6));
                }
            }
            _ => {}
        }
    }
    v
}

fn por_nombre(n: &str) -> Option<usize> {
    let n = crate::texto::normalizar(n).replace(' ', "");
    if matches!(n.as_str(), "title" | "titulo" | "ttulo") {
        return Some(1);
    }
    ["heading", "titulo", "ttulo", "encabezado"].iter().find_map(|p| n.strip_prefix(p)?.parse::<usize>().ok()).filter(|k| (1..=9).contains(k)).map(|k| k.min(6))
}

/// Notas al pie y al final: «f3» o «e3» → texto.
fn notas(partes: &[Option<String>; 2]) -> HashMap<String, String> {
    let mut v = HashMap::new();
    for (prefijo, xml) in ["f", "e"].iter().zip(partes) {
        let mut id = None;
        let mut t = String::new();
        let mut borrado = 0;
        for p in piezas(xml.as_deref().unwrap_or("")) {
            match p {
                Pieza::Abre(n, a, _) if n == "w:footnote" || n == "w:endnote" => {
                    // las que llevan tipo son la línea que separa las notas
                    id = atributo(a, "w:id").filter(|_| atributo(a, "w:type").is_none());
                    t.clear();
                }
                Pieza::Cierra(n) if n == "w:footnote" || n == "w:endnote" => {
                    if let Some(i) = id.take() {
                        v.insert(format!("{prefijo}{i}"), t.split_whitespace().collect::<Vec<_>>().join(" "));
                    }
                }
                Pieza::Abre(n, _, false) if n == "w:instrtext" || n == "w:deltext" => borrado += 1,
                Pieza::Cierra(n) if n == "w:instrtext" || n == "w:deltext" => borrado -= 1,
                Pieza::Cierra(n) if n == "w:p" => t.push(' '),
                Pieza::Texto(x) if borrado == 0 => t.push_str(&entidades(x)),
                _ => {}
            }
        }
    }
    v
}

pub fn a_markdown(xml: &str, niveles: &HashMap<String, usize>, notas: &HashMap<String, String>, enfasis: bool) -> Result<String, String> {
    let mut m = Hoja::default();
    let mut numero = 0;
    let (mut titulo, mut lista, mut saltar) = (0usize, None::<usize>, 0usize);
    let (mut en_propiedades, mut negrita, mut cursiva, mut en_texto) = (false, false, false, false);
    let mut marca = "";
    for p in piezas(xml) {
        match p {
            Pieza::Abre(n, a, sola) => {
                let v = || atributo(a, "w:val");
                match n.as_str() {
                    // la alternativa repite el cuadro de texto para programas antiguos
                    "w:instrtext" | "w:deltext" | "w:del" | "mc:fallback" if !sola => saltar += 1,
                    _ if saltar > 0 => {}
                    "w:p" => {
                        if !m.en_tabla() {
                            m.cerrar("");
                        }
                        (titulo, lista) = (0, None);
                    }
                    "w:pstyle" => {
                        let e = v().unwrap_or_default();
                        titulo = niveles.get(&e).copied().or_else(|| por_nombre(&e)).unwrap_or(0);
                    }
                    "w:outlinelvl" => titulo = v().and_then(|x| x.parse::<usize>().ok()).filter(|k| *k < 9).map_or(titulo, |k| (k + 1).min(6)),
                    "w:ilvl" => lista = v().and_then(|x| x.parse::<usize>().ok()).map(|x| x + 1),
                    "w:numid" => {
                        if v().as_deref() == Some("0") {
                            lista = None;
                        } else if lista.is_none() {
                            lista = Some(1);
                        }
                    }
                    "w:rpr" if !sola => {
                        en_propiedades = true;
                        (negrita, cursiva) = (false, false);
                    }
                    "w:b" if en_propiedades => negrita = !matches!(v().as_deref(), Some("0" | "false")),
                    "w:i" if en_propiedades => cursiva = !matches!(v().as_deref(), Some("0" | "false")),
                    "w:r" => (negrita, cursiva) = (false, false),
                    "w:t" if !sola => {
                        en_texto = true;
                        marca = match (enfasis && titulo == 0 && !m.en_tabla(), negrita, cursiva) {
                            (true, true, true) => "***",
                            (true, true, false) => "**",
                            (true, false, true) => "*",
                            _ => "",
                        };
                    }
                    "w:tab" if !en_propiedades => m.escribir(" "),
                    "w:br" | "w:cr" => m.salto(),
                    "w:nobreakhyphen" => m.escribir("-"),
                    "w:footnotereference" | "w:endnotereference" => {
                        let clave = format!("{}{}", if n.starts_with("w:foot") { "f" } else { "e" }, atributo(a, "w:id").unwrap_or_default());
                        if let Some(t) = notas.get(&clave).filter(|t| !t.is_empty()) {
                            numero += 1;
                            m.llamada(&numero.to_string(), t);
                        }
                    }
                    "w:tbl" => m.abrir_tabla(),
                    "w:tr" => m.fila(),
                    "w:tc" => m.celda(1),
                    _ => {}
                }
            }
            Pieza::Cierra(n) => match n.as_str() {
                "w:instrtext" | "w:deltext" | "w:del" | "mc:fallback" => saltar = saltar.saturating_sub(1),
                _ if saltar > 0 => {}
                "w:rpr" => en_propiedades = false,
                "w:t" => en_texto = false,
                "w:p" => m.cerrar(&match (titulo, lista) {
                    (0, None) => String::new(),
                    (0, Some(k)) => punto(k, None),
                    (k, _) => format!("{} ", "#".repeat(k)),
                }),
                "w:tbl" => m.cerrar_tabla(),
                _ => {}
            },
            Pieza::Texto(t) if en_texto && saltar == 0 => {
                let t = entidades(t);
                // los asteriscos, pegados a la palabra: «** a**» no es negrita
                let (l, d) = (t.len() - t.trim_start().len(), t.trim_end().len());
                m.escribir(&if marca.is_empty() || l >= d { t } else { format!("{}{marca}{}{marca}{}", &t[..l], &t[l..d], &t[d..]) });
            }
            Pieza::Texto(_) => {}
        }
    }
    let s = m.terminar()?;
    // dos trozos seguidos con el mismo formato son uno
    Ok(if enfasis { s.replace("******", "").replace("****", "") } else { s })
}
