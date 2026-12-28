//! EPUB a Markdown: los capítulos en su orden y, si el libro las lleva, las páginas de la edición impresa.
use super::{abrir_zip_de, atributo, de_zip, entidades, html, piezas, Convertido, Pieza, DEMASIADO, TOPE_TEXTO};
use std::collections::{HashMap, HashSet};

pub fn leer(bytes: &[u8], enfasis: bool) -> Result<Convertido, String> {
    let mut z = abrir_zip_de(bytes, "El .epub no es válido.")?;
    let caja = de_zip(&mut z, "META-INF/container.xml").ok_or("El .epub no dice dónde está su contenido.")?;
    let opf = piezas(&caja).find_map(|p| match p {
        Pieza::Abre(n, a, _) if n == "rootfile" => atributo(a, "full-path"),
        _ => None,
    });
    let opf = opf.ok_or("El .epub no dice dónde está su contenido.")?;
    let paquete = de_zip(&mut z, &opf).ok_or("Al .epub le falta su índice.")?;
    let base = opf.rsplit_once('/').map_or(String::new(), |(b, _)| format!("{b}/"));
    if z.file_names().any(|n| n == "META-INF/encryption.xml") && de_zip(&mut z, "META-INF/rights.xml").is_some() {
        return Err("Ese libro tiene protección anticopia (DRM): RAGIS no la quita.".into());
    }
    let (mut c, capitulos) = indice(&paquete);
    let (mut partes, mut vistos, mut largo) = (vec![], HashSet::new(), 0);
    for ruta in capitulos {
        let ruta = normal(&format!("{base}{}", sin_escapes(&ruta)));
        // el mismo capítulo no va dos veces en un libro
        if !vistos.insert(ruta.clone()) {
            continue;
        }
        if let Some(h) = de_zip(&mut z, &ruta) {
            let t = html::a_markdown(&h, enfasis)?;
            largo += t.len();
            if largo > TOPE_TEXTO {
                return Err(DEMASIADO.into());
            }
            if !t.is_empty() {
                partes.push(t);
            }
        }
    }
    c.markdown = partes.join("\n\n");
    Ok(c)
}

/// Los datos del libro y las rutas de sus capítulos, en el orden de lectura.
fn indice(xml: &str) -> (Convertido, Vec<String>) {
    let mut c = Convertido { clase: "book", ..Default::default() };
    let mut archivos: HashMap<String, String> = HashMap::new();
    let (mut orden, mut autores) = (vec![], vec![]);
    let mut dentro = String::new();
    for p in piezas(xml) {
        match p {
            Pieza::Abre(n, a, _) if n.ends_with("item") && !n.ends_with("spineitem") => {
                // el índice de navegación no es texto del libro
                if atributo(a, "media-type").is_some_and(|t| t.contains("html")) && !atributo(a, "properties").is_some_and(|p| p.split(' ').any(|x| x == "nav")) {
                    archivos.insert(atributo(a, "id").unwrap_or_default(), atributo(a, "href").unwrap_or_default());
                }
            }
            Pieza::Abre(n, a, _) if n.ends_with("itemref") => orden.push(atributo(a, "idref").unwrap_or_default()),
            Pieza::Abre(n, _, _) => dentro = n,
            Pieza::Cierra(_) => dentro.clear(),
            Pieza::Texto(t) => {
                let t = entidades(t).trim().to_string();
                match dentro.as_str() {
                    _ if t.is_empty() => {}
                    "dc:title" if c.titulo.is_empty() => c.titulo = t,
                    "dc:creator" => autores.push(t),
                    "dc:publisher" => c.revista = t,
                    "dc:date" if c.anio.is_none() => c.anio = crate::texto::primer_anio(&t),
                    "dc:identifier" => {
                        let cifras: String = t.chars().filter(|x| x.is_ascii_digit() || *x == 'X').collect();
                        if let Some(d) = crate::texto::buscar_doi(&t) {
                            c.doi = d;
                        } else if cifras.len() == 13 && (cifras.starts_with("978") || cifras.starts_with("979")) {
                            c.isbn = cifras;
                        }
                    }
                    _ => {}
                }
            }
        }
    }
    c.autores = autores.join("; ");
    (c, orden.iter().filter_map(|i| archivos.get(i).cloned()).collect())
}

/// «a/b/../c» → «a/c»
fn normal(r: &str) -> String {
    let mut v: Vec<&str> = vec![];
    for p in r.split('/') {
        match p {
            "" | "." => {}
            ".." => {
                v.pop();
            }
            p => v.push(p),
        }
    }
    v.join("/")
}

/// «cap%201.xhtml» → «cap 1.xhtml»
fn sin_escapes(s: &str) -> String {
    let s = s.split('#').next().unwrap_or("");
    let b = s.as_bytes();
    let (mut v, mut i) = (vec![], 0);
    while i < b.len() {
        match (b[i] == b'%').then(|| s.get(i + 1..i + 3).and_then(|h| u8::from_str_radix(h, 16).ok())).flatten() {
            Some(x) => {
                v.push(x);
                i += 3;
            }
            None => {
                v.push(b[i]);
                i += 1;
            }
        }
    }
    String::from_utf8_lossy(&v).into_owned()
}
