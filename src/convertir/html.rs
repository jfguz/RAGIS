//! HTML a Markdown, y los datos del artículo que las editoriales ponen en la cabecera de la página.
use super::{atributo, entidades, piezas, punto, Convertido, Hoja, Pieza};

/// Lo que no es texto del documento.
const FUERA: &[&str] = &["script", "style", "nav", "footer", "aside", "form", "button", "svg", "noscript", "template", "iframe", "select", "head"];
const BLOQUES: &[&str] = &["p", "div", "section", "article", "main", "header", "figure", "figcaption", "address", "dl", "dt", "dd", "caption", "body", "html", "details", "summary", "hr"];
const SOLAS: &[&str] = &["br", "hr", "img", "meta", "link", "input", "col", "wbr", "source", "area", "base", "embed", "track"];

pub fn leer(h: &str, enfasis: bool) -> Result<Convertido, String> {
    let mut c = cabecera(h);
    c.markdown = a_markdown(principal(h), enfasis)?;
    if c.titulo.is_empty() {
        c.titulo = c.markdown.lines().find_map(|l| l.strip_prefix("# ")).unwrap_or("").to_string();
    }
    Ok(c)
}

/// `<main>` o `<article>`, si casi todo el texto está dentro: lo demás es la barra de la página.
fn principal(h: &str) -> &str {
    for n in ["main", "article"] {
        let Some(a) = super::buscar_sin_caja(h, &format!("<{n}")) else { continue };
        let cierre = format!("</{n}>");
        let Some(z) = h.to_ascii_lowercase().rfind(&cierre).filter(|z| *z > a) else { continue };
        // varios artículos en la página: es una portada o una lista, se lee entera
        let largo = |t: &str| t.split('<').map(|x| x.split_once('>').map_or(0, |y| y.1.trim().len())).sum::<usize>();
        if largo(&h[a..z]) * 10 > largo(h) * 4 {
            return &h[a..z];
        }
    }
    h
}

/// Etiquetas «citation_…» (Google Académico) y Dublin Core.
fn cabecera(h: &str) -> Convertido {
    let mut c = Convertido::default();
    let (mut en_titulo, mut titulo) = (false, String::new());
    let mut autores: Vec<String> = vec![];
    let mut og = String::new();
    for p in piezas(h) {
        match p {
            Pieza::Abre(n, a, _) if n == "meta" => {
                let k = atributo(a, "name").or_else(|| atributo(a, "property")).unwrap_or_default().to_lowercase();
                let v = atributo(a, "content").unwrap_or_default().trim().to_string();
                let v = v.split_whitespace().collect::<Vec<_>>().join(" ");
                match k.as_str() {
                    "citation_title" => c.titulo = v,
                    "dc.title" if c.titulo.is_empty() => c.titulo = v,
                    "og:title" => og = v,
                    "citation_author" if autores.len() < 5000 => autores.push(v),
                    "dc.creator" if autores.len() < 5000 && !autores.contains(&v) => autores.push(v),
                    "citation_doi" => c.doi = crate::texto::limpiar_doi(&v),
                    "dc.identifier" if c.doi.is_empty() => c.doi = crate::texto::buscar_doi(&v).unwrap_or_default(),
                    "citation_journal_title" => c.revista = v,
                    "citation_publication_date" | "citation_date" | "citation_year" | "dc.date" if c.anio.is_none() => c.anio = crate::texto::primer_anio(&v),
                    _ => {}
                }
            }
            Pieza::Abre(n, _, _) if n == "title" => en_titulo = titulo.is_empty(),
            Pieza::Cierra(n) if n == "title" => en_titulo = false,
            Pieza::Texto(t) if en_titulo => titulo.push_str(&entidades(t)),
            Pieza::Abre(n, _, _) if n == "body" => break,
            _ => {}
        }
    }
    if c.titulo.is_empty() {
        c.titulo = if og.is_empty() { titulo.split_whitespace().collect::<Vec<_>>().join(" ") } else { og };
    }
    autores.dedup();
    c.autores = autores.join("; ");
    c
}

pub fn a_markdown(h: &str, enfasis: bool) -> Result<String, String> {
    let mut m = Hoja::default();
    let mut fuera: Vec<String> = vec![];
    // listas abiertas: el número que toca, si es numerada
    let mut listas: Vec<Option<usize>> = vec![];
    let mut delante = String::new();
    let (mut cita, mut codigo) = (0usize, false);
    for p in piezas(h) {
        match p {
            Pieza::Abre(n, a, sola) => {
                if !fuera.is_empty() {
                    if fuera.last() == Some(&n) && !sola {
                        fuera.push(n);
                    }
                    continue;
                }
                // página de la edición impresa, en los EPUB
                if atributo(a, "epub:type").is_some_and(|t| t.contains("pagebreak")) || atributo(a, "role").is_some_and(|t| t == "doc-pagebreak") {
                    m.pagina(&atributo(a, "title").or_else(|| atributo(a, "aria-label")).or_else(|| atributo(a, "id")).unwrap_or_default());
                    if !sola {
                        fuera.push(n);
                    }
                    continue;
                }
                let n = n.as_str();
                if FUERA.contains(&n) && !sola {
                    fuera.push(n.to_string());
                    continue;
                }
                match n {
                    "br" => m.salto(),
                    "h1" | "h2" | "h3" | "h4" | "h5" | "h6" => {
                        m.cerrar(&delante);
                        delante = format!("{} ", "#".repeat(usize::from(n.as_bytes()[1] - b'0')));
                    }
                    "ul" | "ol" => {
                        m.cerrar(&delante);
                        delante.clear();
                        listas.push((n == "ol").then(|| atributo(a, "start").and_then(|x| x.parse().ok()).unwrap_or(1)));
                    }
                    "li" => {
                        m.cerrar(&delante);
                        let nivel = listas.len();
                        let numero = listas.last_mut().and_then(|x| x.as_mut()).map(|k| {
                            *k += 1;
                            *k - 1
                        });
                        delante = punto(nivel, numero);
                    }
                    "blockquote" => {
                        m.cerrar(&delante);
                        cita += 1;
                        delante = "> ".into();
                    }
                    "pre" => {
                        m.cerrar(&delante);
                        codigo = true;
                    }
                    "table" => m.abrir_tabla(),
                    "tr" => m.fila(),
                    "td" | "th" => m.celda(atributo(a, "colspan").and_then(|x| x.parse().ok()).unwrap_or(1)),
                    "b" | "strong" if enfasis && !m.en_tabla() => m.escribir("**"),
                    "i" | "em" | "cite" if enfasis => m.escribir("*"),
                    _ if BLOQUES.contains(&n) => {
                        m.cerrar(&delante);
                        if !matches!(delante.trim_start().chars().next(), Some('-' | '0'..='9')) {
                            delante = if cita > 0 { "> ".into() } else { String::new() };
                        }
                    }
                    _ => {}
                }
            }
            Pieza::Cierra(n) => {
                if let Some(f) = fuera.last() {
                    if *f == n {
                        fuera.pop();
                    }
                    continue;
                }
                match n.as_str() {
                    "ul" | "ol" => {
                        m.cerrar(&delante);
                        delante.clear();
                        listas.pop();
                    }
                    "blockquote" => {
                        m.cerrar(&delante);
                        cita = cita.saturating_sub(1);
                        delante = if cita > 0 { "> ".into() } else { String::new() };
                    }
                    "pre" => {
                        let t = m.apartar();
                        codigo = false;
                        if !t.trim().is_empty() {
                            m.bloque(format!("```\n{}\n```", t.trim_matches('\n')));
                        }
                    }
                    "table" => m.cerrar_tabla(),
                    "b" | "strong" if enfasis && !m.en_tabla() => m.escribir("**"),
                    "i" | "em" | "cite" if enfasis => m.escribir("*"),
                    x if BLOQUES.contains(&x) || x == "li" || (x.len() == 2 && x.starts_with('h') && x.as_bytes()[1].is_ascii_digit()) => {
                        m.cerrar(&delante);
                        delante = if cita > 0 { "> ".into() } else { String::new() };
                    }
                    _ => {}
                }
            }
            Pieza::Texto(t) if fuera.is_empty() => {
                let t = entidades(t);
                m.escribir(&if codigo { t } else { t.replace(['\n', '\r', '\t'], " ") });
            }
            Pieza::Texto(_) => {}
        }
        // las que no llevan cierre no abren nada
        debug_assert!(fuera.last().is_none_or(|f| !SOLAS.contains(&f.as_str())));
    }
    m.cerrar(&delante);
    m.terminar()
}
