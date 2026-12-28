//! Una lista de referencias en el formato que sea. Manda lo que hay dentro del archivo; su nombre, solo si no se distingue.
use super::*;
use serde_json::Value;

/// (de qué obra, qué le pasa)
pub type Avisos = Vec<(String, String)>;

#[derive(Debug, Default)]
pub struct Lista {
    pub refs: Vec<Referencia>,
    pub formato: &'static str,
    /// Lo que no entró o entró a medias.
    pub avisos: Avisos,
}

pub const NINGUNO: &str = "No reconozco el formato. Sirven RIS (.ris), BibTeX (.bib), PubMed (.nbib), EndNote (.enw o .xml), CSL-JSON (.json), Web of Science (.txt) y tablas CSV con una columna de título.";

pub fn leer_lista(nombre: &str, t: &str) -> Option<Lista> {
    let mut l = leer(nombre, t)?;
    // Zotero y Crossref ponen «<i>Panax ginseng</i>» en los títulos: las marcas no son del título
    let marcas = regex::Regex::new(r"(?i)</?(?:i|b|em|strong|sub|sup|sc|span|italic|bold)(?:\s[^<>]*)?>").expect("expresión fija");
    for r in l.refs.iter_mut().filter(|r| r.titulo.contains('<')) {
        r.titulo = marcas.replace_all(&r.titulo, "").into_owned();
    }
    Some(l)
}

fn leer(nombre: &str, t: &str) -> Option<Lista> {
    let n = nombre.to_lowercase();
    let es = |v: &[&str]| v.iter().any(|x| n.ends_with(x));
    let t = t.trim_start_matches('\u{feff}').trim_start();
    // si una línea del principio empieza así
    let empieza = |f: &dyn Fn(&str) -> bool| t.split(['\n', '\r']).filter(|l| !l.trim().is_empty()).take(200).any(f);
    let de = |formato, refs: Vec<Referencia>| {
        let avisos = vec![];
        let mut l = Lista { refs, formato, avisos };
        // una obra sin título no entra, pero se dice
        let antes = l.refs.len();
        l.refs.retain(|r| !r.titulo.trim().is_empty());
        if l.refs.len() < antes {
            l.avisos.push(((antes - l.refs.len()).to_string(), "No tienen título.".into()));
        }
        l
    };
    Some(if es_markdown(t) {
        de("RAGIS", apuntes::de_markdown(t))
    } else if apuntes::es_csv(t) {
        let (refs, avisos) = apuntes::de_csv(t);
        Lista { refs, formato: "RAGIS", avisos }
    } else if empieza(&|l| l.starts_with("TY  -") || l.starts_with("TY -")) {
        let (refs, avisos) = leer_ris_con_avisos(t);
        Lista { refs, formato: "RIS", avisos }
    } else if empieza(&|l| l.starts_with("PMID-")) {
        de("PubMed", etiquetas::nbib(t))
    } else if t.starts_with("FN ") || (t.starts_with("PT ") && empieza(&|l| l.starts_with("TI "))) {
        de("Web of Science", etiquetas::wos(t))
    } else if empieza(&|l| l.starts_with("%0 ")) {
        de("EndNote", etiquetas::enw(t))
    } else if t.starts_with('<') && t.contains("<record>") && t.contains("<ref-type") {
        de("EndNote", endnote::leer(t))
    } else if t.starts_with(['[', '{']) && serde_json::from_str::<Value>(t).is_ok() {
        de("CSL-JSON", csl_json(t))
    } else if t.starts_with('@') || es(&[".bib", ".bibtex"]) || (empieza(&|l| l.trim_start().starts_with('@') && l.contains('{')) && !es(&[".csv", ".tsv"])) {
        // cada obra conserva la clave con la que ya se cita
        let (v, avisos) = leer_bibtex_con_avisos(t);
        Lista { refs: v.into_iter().map(|(clave, r)| Referencia { clave, ..r }).collect(), formato: "BibTeX", avisos }
    } else if tabla::lo_es(t) {
        let (refs, avisos) = tabla::leer(t);
        Lista { refs, formato: "CSV", avisos }
    } else {
        return None;
    })
}

fn csl_json(t: &str) -> Vec<Referencia> {
    let v: Value = serde_json::from_str(t).unwrap_or_default();
    match v {
        Value::Array(a) => a.iter().map(de_csl).collect(),
        v if v["items"].is_array() => v["items"].as_array().into_iter().flatten().map(de_csl).collect(),
        v => vec![de_csl(&v)],
    }
}

/// Un elemento CSL-JSON, como lo dan Zotero, Pandoc o Crossref.
pub fn de_csl(v: &Value) -> Referencia {
    let s = |k: &str| {
        // Crossref da algunos campos en una lista
        let x = if v[k].is_array() { &v[k][0] } else { &v[k] };
        let t = x.as_str().map(String::from).or_else(|| x.as_i64().map(|n| n.to_string())).unwrap_or_default();
        let t = if t.contains('<') { crate::literatura::xml::sin_etiquetas(&t) } else { t };
        t.split_whitespace().collect::<Vec<_>>().join(" ")
    };
    let personas = |k: &str| {
        v[k].as_array().into_iter().flatten().filter_map(|p| {
            let x = |k: &str| p[k].as_str().unwrap_or("").trim().to_string();
            if !x("literal").is_empty() || (x("family").is_empty() && !x("name").is_empty()) {
                return Some(institucion(&if x("literal").is_empty() { x("name") } else { x("literal") }));
            }
            let familia = [x("dropping-particle"), x("non-dropping-particle"), x("family")].into_iter().filter(|x| !x.is_empty()).collect::<Vec<_>>().join(" ");
            let v: Vec<String> = [familia, x("given"), x("suffix")].into_iter().filter(|x| !x.is_empty()).collect();
            (!v.is_empty()).then(|| v.join(", ").replace(';', ","))
        }).collect::<Vec<_>>().join("; ")
    };
    let tipo = match s("type").as_str() {
        "book" | "collection" | "classic" => "book",
        "chapter" | "entry" | "entry-encyclopedia" | "entry-dictionary" | "book-chapter" => "chapter",
        "thesis" | "dissertation" => "thesis",
        "paper-conference" | "proceedings-article" => "conference",
        "report" => "report",
        _ => "article",
    };
    let casa = s("publisher");
    let doi = texto::limpiar_doi(&s("DOI"));
    let de_fecha = |k: &str| {
        let d = &v[k];
        let a = &d["date-parts"][0][0];
        a.as_i64().or_else(|| a.as_str()?.parse().ok()).or_else(|| ["raw", "literal"].iter().find_map(|x| texto::primer_anio(d[*x].as_str()?)))
    };
    let original = &v["original-date"];
    let original = de_fecha("original-date").map(|a| a.to_string()).or_else(|| Some(original["literal"].as_str().or(original["raw"].as_str())?.trim().to_string())).unwrap_or_default();
    let parte = matches!(tipo, "chapter" | "conference");
    Referencia {
        apuntes: Default::default(),
        etiquetas: String::new(),
        titulo: s("title"),
        autores: personas("author"),
        anio: ["issued", "published", "submitted"].iter().find_map(|k| de_fecha(k)),
        revista: match tipo {
            "book" | "thesis" | "report" => casa.clone(),
            "article" if s("container-title").is_empty() => casa.clone(),
            _ => s("container-title"),
        },
        resumen: s("abstract"),
        volumen: s("volume"),
        numero: Some(s("issue")).filter(|x| !x.is_empty()).unwrap_or_else(|| s("number")),
        paginas: s("page").replace(['–', '—'], "-"),
        tipo: tipo.into(),
        clave: s("citation-key"),
        otro_id: identificar::elegir(&doi, &[s("ISBN"), if s("PMID").is_empty() { String::new() } else { format!("PMID {}", s("PMID")) }, s("URL")]),
        doi,
        libro: if tipo == "article" {
            Libro { genero: match s("type").as_str() { "webpage" | "post" | "post-weblog" => WEB, "article" => PREPRINT, _ => "" }.into(), ..Default::default() }
        } else {
            Libro { editores: personas("editor"), editorial: if parte { casa } else if tipo == "thesis" { s("archive") } else { String::new() }, edicion: s("edition"), lugar: s("publisher-place"), genero: if parte || tipo == "book" { String::new() } else { s("genre") }, isbn: s("ISBN").split([' ', ',']).find_map(identificar::isbn).unwrap_or_default(), traductores: personas("translator"), anio_original: original, en_prensa: false }
        },
    }
    .con_prensa(&[&s("status"), v["issued"]["literal"].as_str().unwrap_or(""), v["issued"]["raw"].as_str().unwrap_or("")])
}

#[cfg(test)]
mod pruebas;
