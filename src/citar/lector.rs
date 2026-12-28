//! Las citas escritas con claves, como en Pandoc y Quarto: `[@steger2006, p. 5; @frankl1946]`, `@steger2006 [p. 5]`,
//! `[-@steger2006]` (solo el año), `[véase @steger2006]`, y el sitio de la lista, `[@bibliografia]`.
use hayagriva::citationberg::taxonomy::Locator;
use regex::Regex;
use std::sync::LazyLock;

#[derive(Debug, Clone, PartialEq)]
pub struct Una {
    pub clave: String,
    /// «véase», «cf.»
    pub antes: String,
    pub parte: Option<(Locator, String)>,
    /// «énfasis añadido»
    pub despues: String,
    pub en_la_frase: bool,
    pub solo_anio: bool,
}

#[derive(Debug, Clone, PartialEq)]
pub enum Marca {
    Citas(Vec<Una>),
    Lista,
}

/// Posiciones en bytes dentro del texto.
#[derive(Debug, Clone, PartialEq)]
pub struct Hallada {
    pub desde: usize,
    pub hasta: usize,
    pub marca: Marca,
}

const CLAVE: &str = r"\{?([\p{L}\p{N}_](?:[\p{L}\p{N}_:.#$%&\-+?~/()]*[\p{L}\p{N}_/])?)\}?";
static UNA: LazyLock<Regex> = LazyLock::new(|| Regex::new(&format!(r"^(.*?)(-?)@{CLAVE}(.*)$")).expect("expresión fija"));
static SUELTA: LazyLock<Regex> = LazyLock::new(|| Regex::new(&format!(r"^@{CLAVE}(?:\s?\[([^\[\]@]{{1,120}})\])?")).expect("expresión fija"));
static PARTE: LazyLock<Regex> = LazyLock::new(|| {
    let n = r"(?:\d+|[ivxlcdm]+\b)";
    Regex::new(&format!(
        r"(?i)^(?:(pp?|p[áa]gs?|p[áa]ginas?|pages?|caps?|cap[íi]tulos?|chaps?|chapters?|secc?|secci[óo]n|section|§|p[áa]rrs?|p[áa]rrafos?|paras?|paragraphs?|¶|tablas?|tables?|figs?|figuras?|figures?|vols?|l[íi]neas?|lines?|n|notas?|notes?)\.?\s*)({n}(?:\s*[-–]\s*{n})?(?:,\s*\d+(?:\s*[-–]\s*\d+)?)*)(.*)$"
    ))
    .expect("expresión fija")
});
static NUMERO: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"^(\d+(?:\s*[-–]\s*\d+)?)(\D.*)?$").expect("expresión fija"));

/// «, p. 5, énfasis añadido» → (página 5, «énfasis añadido»)
pub fn parte(t: &str) -> (Option<(Locator, String)>, String) {
    let t = t.trim().trim_start_matches(',').trim();
    let resto = |r: &str| r.trim().trim_start_matches(',').trim().to_string();
    if let Some(m) = PARTE.captures(t) {
        let n = crate::texto::normalizar(&m[1]);
        let que = match n.as_str() {
            x if x.starts_with("cap") || x.starts_with("chap") => Locator::Chapter,
            x if x.starts_with("sec") || x.contains('§') || m[1].contains('§') => Locator::Section,
            x if x.starts_with("parr") || x.starts_with("para") || m[1].contains('¶') => Locator::Paragraph,
            x if x.starts_with("tab") => Locator::Table,
            x if x.starts_with("fig") => Locator::Figure,
            x if x.starts_with("vol") => Locator::Volume,
            x if x.starts_with("lin") => Locator::Line,
            x if x.starts_with('n') => Locator::Note,
            _ => Locator::Page,
        };
        return (Some((que, guion(&m[2]))), resto(&m[3]));
    }
    match NUMERO.captures(t) {
        Some(m) => (Some((Locator::Page, guion(&m[1]))), resto(m.get(2).map_or("", |x| x.as_str()))),
        None => (None, t.to_string()),
    }
}

fn guion(n: &str) -> String {
    n.replace('–', "-").split_whitespace().collect::<Vec<_>>().join(" ").replace(" - ", "-").replace("- ", "-").replace(" -", "-")
}

/// «@bibliografia» entre corchetes: el sitio de la lista de referencias, no una cita.
pub fn es_sitio_de_lista(dentro: &str) -> bool {
    dentro.trim().strip_prefix('@').is_some_and(|t| matches!(crate::texto::normalizar(t).as_str(), "bibliografia" | "bibliography" | "referencias" | "references" | "refs"))
}

fn grupo(dentro: &str) -> Option<Marca> {
    let t = dentro.trim();
    if es_sitio_de_lista(t) {
        return Some(Marca::Lista);
    }
    let mut v = vec![];
    for p in dentro.split(';') {
        let m = UNA.captures(p.trim())?;
        let antes = m[1].to_string();
        // un correo entre corchetes no es una cita
        if !antes.is_empty() && !antes.ends_with([' ', '\u{a0}', '(']) {
            return None;
        }
        let (parte, despues) = parte(&m[4]);
        v.push(Una { clave: m[3].to_string(), antes: antes.trim().to_string(), parte, despues, en_la_frase: false, solo_anio: &m[2] == "-" });
    }
    Some(Marca::Citas(v))
}

pub fn citas(t: &str) -> Vec<Hallada> {
    let mut v = vec![];
    let mut i = 0;
    while let Some(d) = t[i..].find(['[', '@']).map(|d| d + i) {
        i = d + 1;
        if t.as_bytes()[d] == b'[' {
            let Some(z) = t[i..].find(['[', ']']).map(|z| z + i).filter(|z| t.as_bytes()[*z] == b']' && z - d < 1500) else { continue };
            let dentro = &t[i..z];
            // «[texto](enlace)» es un enlace de Markdown
            if !dentro.contains('@') || t[z + 1..].starts_with('(') {
                continue;
            }
            if let Some(marca) = grupo(dentro) {
                v.push(Hallada { desde: d, hasta: z + 1, marca });
                i = z + 1;
            }
        } else if !t[..d].chars().next_back().is_some_and(|c| c.is_alphanumeric() || "._-@/\\".contains(c)) {
            let Some(m) = SUELTA.captures(&t[d..]) else { continue };
            let (parte, despues) = m.get(2).map_or((None, String::new()), |x| parte(x.as_str()));
            let todo = if parte.is_none() && despues.is_empty() || parte.is_some() && despues.is_empty() { m.get(0) } else { None };
            // si el corchete no dice una página, no es de la cita
            let (hasta, parte) = match (todo, &parte) {
                (Some(x), Some(_)) => (d + x.end(), parte),
                _ => {
                    let fin = m.get(1).map_or(1, |x| x.end());
                    (d + fin + usize::from(t[d + fin..].starts_with('}') && t[d + 1..].starts_with('{')), None)
                }
            };
            v.push(Hallada { desde: d, hasta, marca: Marca::Citas(vec![Una { clave: m[1].to_string(), antes: String::new(), parte, despues: String::new(), en_la_frase: true, solo_anio: false }]) });
            i = hasta;
        }
    }
    v
}

#[cfg(test)]
mod pruebas {
    use super::*;

    fn una(clave: &str) -> Una {
        Una { clave: clave.into(), antes: String::new(), parte: None, despues: String::new(), en_la_frase: false, solo_anio: false }
    }

    #[test]
    fn se_leen_como_en_pandoc() {
        let p = |n: &str| Some((Locator::Page, n.to_string()));
        let una_de = |t: &str| match citas(t).remove(0).marca {
            Marca::Citas(v) => v,
            m => panic!("{m:?}"),
        };
        assert_eq!(una_de("Protege [@steger2006, p. 5; véase @frankl1946, pp. 10–12, énfasis añadido]."), [Una { parte: p("5"), ..una("steger2006") }, Una { antes: "véase".into(), parte: p("10-12"), despues: "énfasis añadido".into(), ..una("frankl1946") }]);
        assert_eq!(una_de("[-@steger2006]"), [Una { solo_anio: true, ..una("steger2006") }]);
        assert_eq!(una_de("[@steger2006, 15]"), [Una { parte: p("15"), ..una("steger2006") }]);
        assert_eq!(una_de("[@steger2006, cap. 3]")[0].parte, Some((Locator::Chapter, "3".into())));
        assert_eq!(una_de("[@steger2006, Tabla 2]")[0].parte, Some((Locator::Table, "2".into())));
        assert_eq!(una_de("[@steger2006 pról. xii]")[0].despues, "pról. xii");
        let t = "Según @steger2006 [p. 5], y @frankl1946. Más [nota].";
        let v = citas(t);
        assert_eq!(v.iter().map(|x| &t[x.desde..x.hasta]).collect::<Vec<_>>(), ["@steger2006 [p. 5]", "@frankl1946"]);
        let t = "Lo dice @steger2006 [nota de autor] y @{raro.x}.";
        assert_eq!(citas(t).iter().map(|x| &t[x.desde..x.hasta]).collect::<Vec<_>>(), ["@steger2006", "@{raro.x}"]);
        assert_eq!(citas("[@bibliografía]")[0].marca, Marca::Lista);
        for nada in ["Escribe a ana@ejemplo.org o [ana@ejemplo.org].", "[ver](https://x.y/@z)", "sin nada [1]", "[ @ ]", "@", "[@", "[[@]]"] {
            assert_eq!(citas(nada), [], "{nada}");
        }
    }
}
