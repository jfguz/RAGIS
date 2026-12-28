//! Los formatos de una etiqueta por línea que no son RIS: PubMed (`.nbib`), Web of Science y EndNote (`.enw`).
use super::*;

/// Las etiquetas de un registro, en su orden.
pub(super) type Campos = Vec<(String, String)>;

/// Los valores de unas etiquetas, juntos.
pub(super) fn todos(c: &Campos, e: &[&str]) -> Vec<String> {
    c.iter().filter(|(k, v)| e.contains(&k.as_str()) && !v.trim().is_empty()).map(|x| x.1.trim().to_string()).collect()
}

/// El primero que haya, por orden de preferencia de las etiquetas.
pub(super) fn uno(c: &Campos, e: &[&str]) -> String {
    e.iter().find_map(|k| todos(c, &[k]).into_iter().next()).unwrap_or_default()
}

pub(super) fn gente(v: Vec<String>) -> String {
    v.iter().map(|x| persona(x)).filter(|x| !x.is_empty()).collect::<Vec<_>>().join("; ")
}

/// Corta el texto en registros. `parte` dice de cada línea si trae etiqueta; lo que no la trae sigue a la anterior.
fn registros(t: &str, parte: impl Fn(&str) -> Option<(String, String)>, empieza: &str, acaba: &str) -> Vec<Campos> {
    let (mut v, mut c): (Vec<Campos>, Campos) = (vec![], vec![]);
    for l in t.split(['\n', '\r']).filter(|l| !l.trim().is_empty()) {
        match parte(l) {
            Some((k, _)) if k == acaba => v.push(std::mem::take(&mut c)),
            Some((k, x)) => {
                if k == empieza && !c.is_empty() {
                    v.push(std::mem::take(&mut c));
                }
                c.push((k, x));
            }
            None => {
                if let Some((_, x)) = c.last_mut() {
                    x.push(' ');
                    x.push_str(l.trim());
                }
            }
        }
    }
    v.push(c);
    v.retain(|c| !c.is_empty());
    v
}

/// «1186-92» → «1186-1192»: las bases recortan la última página y APA la quiere entera.
pub(super) fn paginas_enteras(p: &str) -> String {
    let p = p.trim().replace(['–', '—'], "-");
    match p.split_once('-') {
        Some((a, b)) if b.len() < a.len() && !b.is_empty() && [a, b].iter().all(|x| x.bytes().all(|c| c.is_ascii_digit())) => format!("{a}-{}{b}", &a[..a.len() - b.len()]),
        _ => p,
    }
}

pub(super) fn sin_punto(t: &str) -> String {
    let t = t.trim();
    if t.ends_with("...") { t.into() } else { t.strip_suffix('.').unwrap_or(t).trim_end().to_string() }
}

/// PubMed: etiqueta de hasta cuatro letras, guion y espacio; lo que sigue de un campo va sangrado seis espacios.
pub(super) fn nbib(t: &str) -> Vec<Referencia> {
    let parte = |l: &str| {
        let (k, v) = (l.get(..4)?, l.get(4..)?.strip_prefix('-')?);
        k.chars().next().is_some_and(|c| c.is_ascii_uppercase()).then(|| (k.trim().to_string(), v.trim().to_string()))
    };
    registros(t, parte, "PMID", "").iter().map(de_nbib).collect()
}

fn de_nbib(c: &Campos) -> Referencia {
    // «[Título en inglés].» es una traducción: el de verdad va en TT
    let ti = uno(c, &["TI"]);
    let titulo = if ti.starts_with('[') { Some(uno(c, &["TT"])).filter(|x| !x.is_empty()).unwrap_or(ti) } else { ti };
    let libro = sin_punto(&uno(c, &["BTI"]));
    let es_libro = !libro.is_empty();
    let de_parte = es_libro && !titulo.is_empty();
    let mut autores = todos(c, &["FAU"]);
    if autores.is_empty() {
        autores = todos(c, &["AU"]);
    }
    autores.extend(todos(c, &["CN"]).iter().map(|x| format!("{{{}}}", x.replace(['{', '}'], ""))));
    let editores = Some(todos(c, &["FED"])).filter(|x| !x.is_empty()).unwrap_or_else(|| todos(c, &["ED"]));
    let doi = c.iter().filter(|(k, _)| k == "LID" || k == "AID").find_map(|(_, v)| v.strip_suffix("[doi]")).map(texto::limpiar_doi).unwrap_or_default();
    let isbn = todos(c, &["ISBN"]).iter().find_map(|x| identificar::isbn(x.split_whitespace().next()?)).unwrap_or_default();
    let casa = uno(c, &["PB"]);
    let pmid = uno(c, &["PMID"]);
    Referencia {
        titulo: if titulo.is_empty() { libro.clone() } else { sin_punto(&titulo) },
        autores: gente(autores),
        anio: texto::primer_anio(&uno(c, &["DP"])),
        revista: if de_parte { libro } else if es_libro { casa.clone() } else { uno(c, &["JT", "TA"]) },
        resumen: uno(c, &["AB"]),
        volumen: uno(c, &["VI"]),
        numero: uno(c, &["IP"]),
        paginas: paginas_enteras(&uno(c, &["PG"])),
        tipo: if de_parte { "chapter" } else if es_libro { "book" } else { "article" }.into(),
        otro_id: identificar::elegir(&doi, &[if pmid.is_empty() { String::new() } else { format!("PMID {pmid}") }]),
        doi,
        libro: if es_libro { Libro { editores: gente(editores), editorial: if de_parte { casa } else { String::new() }, lugar: uno(c, &["PL"]), isbn, ..Default::default() } } else { Libro::default() },
        ..Default::default()
    }
}

/// Web of Science da las revistas en mayúsculas: «JOURNAL OF AGING AND HEALTH» → «Journal of Aging and Health».
pub(super) fn sin_gritar(t: &str) -> String {
    const MENUDAS: &[&str] = &["of", "and", "the", "in", "on", "for", "to", "de", "del", "la", "las", "los", "el", "y", "e", "en", "da", "do", "et", "des", "du", "und", "der", "fur"];
    const SIGLAS: &[&str] = &["PLOS", "BMJ", "BMC", "JAMA", "IEEE", "ACM", "AIDS", "USA", "UK", "II", "III", "IV"];
    if t.split_whitespace().count() < 2 || t == "PLOS ONE" || t.chars().any(char::is_lowercase) {
        return t.to_string();
    }
    let palabra = |p: &str, primera: bool| {
        let min = p.to_lowercase();
        if SIGLAS.contains(&p) { return p.to_string(); }
        if !primera && MENUDAS.contains(&min.as_str()) { return min; }
        let mut c = min.chars();
        c.next().map(|x| x.to_uppercase().chain(c).collect()).unwrap_or_default()
    };
    t.split_whitespace().enumerate().map(|(i, p)| p.split('-').map(|x| palabra(x, i == 0)).collect::<Vec<_>>().join("-")).collect::<Vec<_>>().join(" ")
}

/// Web of Science: etiqueta de dos letras y espacio; lo que sigue de un campo va sangrado tres espacios.
pub(super) fn wos(t: &str) -> Vec<Referencia> {
    // cada autor va en su línea: se unen con «;» para no confundirlos con un texto que sigue
    let mut s = String::new();
    let mut de = String::new();
    for l in t.split(['\n', '\r']).filter(|l| !l.trim().is_empty()) {
        if let Some(k) = l.get(..2).filter(|k| k.bytes().all(|c| c.is_ascii_uppercase() || c.is_ascii_digit()) && l[2..].chars().next().is_none_or(|c| c == ' ')) {
            de = k.to_string();
        } else if matches!(de.as_str(), "AU" | "AF" | "BE" | "CA" | "BA" | "BF") {
            s.push_str(&format!("{de} {}\n", l.trim()));
            continue;
        }
        s.push_str(l);
        s.push('\n');
    }
    let parte = |l: &str| {
        let k = l.get(..2)?;
        let v = &l[2..];
        (k.bytes().all(|c| c.is_ascii_uppercase() || c.is_ascii_digit()) && (v.is_empty() || v.starts_with(' '))).then(|| (k.to_string(), v.trim().to_string()))
    };
    registros(&s, parte, "PT", "ER").iter().filter(|c| c.iter().any(|x| x.0 == "TI" || x.0 == "PT")).map(de_wos).collect()
}

pub(super) fn de_wos(c: &Campos) -> Referencia {
    let dt = uno(c, &["DT"]).to_lowercase();
    let tipo = match uno(c, &["PT"]).as_str() {
        "B" if dt.contains("chapter") => "chapter",
        "B" => "book",
        "S" if dt.contains("chapter") => "chapter",
        "C" => "conference",
        _ if dt.contains("proceedings paper") && !uno(c, &["CT"]).is_empty() && uno(c, &["VL"]).is_empty() => "conference",
        _ => "article",
    };
    let parte = matches!(tipo, "chapter" | "conference");
    let mut autores = Some(todos(c, &["AF"])).filter(|x| !x.is_empty()).unwrap_or_else(|| todos(c, &["AU"]));
    autores.extend(todos(c, &["CA"]).iter().map(|x| format!("{{{}}}", x.replace(['{', '}'], ""))));
    let (casa, doi) = (uno(c, &["PU"]), texto::limpiar_doi(&uno(c, &["DI"])));
    let (de, a) = (uno(c, &["BP"]), uno(c, &["EP"]));
    let pm = uno(c, &["PM"]);
    let isbn = todos(c, &["BN"]).iter().find_map(|x| identificar::isbn(x)).unwrap_or_default();
    Referencia {
        titulo: sin_punto(&uno(c, &["TI"])),
        autores: gente(autores),
        anio: texto::primer_anio(&uno(c, &["PY"])).or_else(|| texto::primer_anio(&uno(c, &["EA"]))),
        revista: if tipo == "book" { casa.clone() } else { sin_gritar(&uno(c, &["SO"])) },
        resumen: uno(c, &["AB"]),
        volumen: uno(c, &["VL"]),
        numero: uno(c, &["IS"]),
        paginas: if de.is_empty() { uno(c, &["AR"]) } else if a.is_empty() || a == de { de } else { format!("{de}-{a}") },
        tipo: tipo.into(),
        otro_id: identificar::elegir(&doi, &[if pm.is_empty() { String::new() } else { format!("PMID {pm}") }, isbn.clone()]),
        doi,
        libro: if tipo == "article" { Libro::default() } else { Libro { editores: gente(todos(c, &["BE"])), editorial: if parte { casa } else { String::new() }, lugar: uno(c, &["PI"]), isbn, ..Default::default() } },
        ..Default::default()
    }
}

/// EndNote etiquetado: «%A Vega, Ana». Cada registro empieza en %0.
pub(super) fn enw(t: &str) -> Vec<Referencia> {
    let parte = |l: &str| {
        let mut cs = l.strip_prefix('%')?.chars();
        let k = cs.next()?;
        (!k.is_whitespace() && cs.as_str().chars().next().is_none_or(char::is_whitespace)).then(|| (k.to_string(), cs.as_str().trim().to_string()))
    };
    registros(t, parte, "0", "").iter().map(|c| endnote::referencia(&DeEndNote {
        tipo: uno(c, &["0"]),
        titulo: uno(c, &["T"]),
        autores: todos(c, &["A"]),
        editores: todos(c, &["E"]),
        anio: Some(uno(c, &["D"])).filter(|x| !x.is_empty()).unwrap_or_else(|| uno(c, &["8"])),
        fuente: uno(c, &["J", "B"]),
        libro: uno(c, &["B", "J"]),
        volumen: uno(c, &["V"]),
        numero: uno(c, &["N"]),
        paginas: uno(c, &["P"]),
        doi: uno(c, &["R"]),
        direcciones: [todos(c, &["U"]), todos(c, &["@"])].concat(),
        resumen: uno(c, &["X"]),
        casa: uno(c, &["I"]),
        lugar: uno(c, &["C"]),
        edicion: uno(c, &["7"]),
        genero: uno(c, &["9"]),
        traductores: todos(c, &["?"]),
        original: String::new(),
    })).collect()
}

/// Lo que EndNote guarda de una obra, venga del formato con etiquetas o del XML.
#[derive(Default)]
pub(super) struct DeEndNote {
    pub tipo: String,
    pub titulo: String,
    pub autores: Vec<String>,
    pub editores: Vec<String>,
    pub anio: String,
    /// La revista, o el libro o las actas donde está.
    pub fuente: String,
    pub libro: String,
    pub volumen: String,
    pub numero: String,
    pub paginas: String,
    pub doi: String,
    pub direcciones: Vec<String>,
    pub resumen: String,
    pub casa: String,
    pub lugar: String,
    pub edicion: String,
    pub genero: String,
    pub traductores: Vec<String>,
    /// Lo que dice de la publicación original.
    pub original: String,
}
