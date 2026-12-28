//! Lo que escribe quien busca: identificadores (DOI, PMID, PMCID, arXiv, direcciones), una referencia completa pegada
//! o una búsqueda por temas con comillas, AND/OR/NOT (también Y/O/NO) y campos: `autor:`, `título:`, `revista:`, `año:`.
//! Cada base entiende una sintaxis distinta: aquí se separan las piezas y cada conector arma la suya.
use super::verificar;
use crate::texto;
use regex::Regex;
use std::sync::LazyLock;

mod explicita;

#[derive(Clone, Debug, PartialEq)]
pub enum Identificador {
    Doi(String),
    Pmid(String),
    Pmcid(String),
    Arxiv(String),
    /// 13 cifras.
    Isbn(String),
}

#[derive(Clone, Debug, PartialEq)]
pub enum Entrada {
    Identificadores(Vec<Identificador>),
    /// Una referencia completa: se busca esa obra.
    Cita(String),
    Temas,
}

fn re(s: &str) -> Regex {
    Regex::new(s).expect("expresión regular")
}

static DOI: LazyLock<Regex> = LazyLock::new(|| re(r#"10\.\d{4,9}/[^\s"<>]+"#));
static PMID: LazyLock<Regex> = LazyLock::new(|| re(r"(?i)(?:\bpmid\s*:?\s*|pubmed\.ncbi\.nlm\.nih\.gov/|ncbi\.nlm\.nih\.gov/pubmed/|europepmc\.org/(?:article|abstract)/med/)(\d{1,9})"));
static PMCID: LazyLock<Regex> = LazyLock::new(|| re(r"(?i)\b(PMC\d{3,9})\b"));
static ARXIV: LazyLock<Regex> = LazyLock::new(|| re(r"(?i)(?:arxiv\s*:\s*|arxiv\.org/(?:abs|pdf|html)/)((?:\d{4}\.\d{4,5}|[a-z\-]+(?:\.[a-z]{2})?/\d{7})(?:v\d+)?)"));
static ARXIV_SOLO: LazyLock<Regex> = LazyLock::new(|| re(r"^\d{4}\.\d{4,5}(?:v\d+)?$"));
static ANIO: LazyLock<Regex> = LazyLock::new(|| re(r"\b(?:19|20)\d{2}\b"));

/// ¿Qué escribió? Los identificadores mandan; una línea larga con año y puntuación de referencia es una cita.
pub fn reconocer(q: &str) -> Entrada {
    let q = q.trim();
    let mut ids: Vec<Identificador> = vec![];
    for d in verificar::extraer_dois(q) {
        // «10.48550/arXiv.2101.00001» es el DOI que arXiv da a sus preprints
        match d.strip_prefix("10.48550/arxiv.") {
            Some(a) => ids.push(Identificador::Arxiv(super::fusion::norm_arxiv(a))),
            None => ids.push(Identificador::Doi(d)),
        }
    }
    let sin_doi = DOI.replace_all(q, " ").into_owned();
    for c in PMID.captures_iter(&sin_doi) {
        ids.push(Identificador::Pmid(c[1].to_string()));
    }
    for c in PMCID.captures_iter(&sin_doi) {
        ids.push(Identificador::Pmcid(c[1].to_uppercase()));
    }
    for c in ARXIV.captures_iter(&sin_doi) {
        ids.push(Identificador::Arxiv(super::fusion::norm_arxiv(&c[1])));
    }
    for p in sin_doi.split(|c: char| c.is_whitespace() || c == ',' || c == ';').filter(|p| !p.is_empty()) {
        if ARXIV_SOLO.is_match(p) {
            ids.push(Identificador::Arxiv(super::fusion::norm_arxiv(p)));
        }
    }
    // un número suelto de 7 u 8 cifras es un PMID
    if ids.is_empty() && (7..=8).contains(&q.len()) && q.chars().all(|c| c.is_ascii_digit()) {
        ids.push(Identificador::Pmid(q.to_string()));
    }
    // un ISBN: con su nombre delante o, solo, si su cifra de control cuadra
    if ids.is_empty() && q.len() < 40 {
        ids.extend(crate::identificar::isbn_en(q).map(Identificador::Isbn));
    }
    let mut unicos: Vec<Identificador> = vec![];
    for i in ids {
        if !unicos.contains(&i) {
            unicos.push(i);
        }
    }
    if !unicos.is_empty() {
        return Entrada::Identificadores(unicos);
    }
    if parece_cita(q) {
        return Entrada::Cita(q.split_whitespace().collect::<Vec<_>>().join(" "));
    }
    Entrada::Temas
}

/// «Steger, M. F., Frazier, P., & Oishi, S. (2006). The meaning in life questionnaire. Journal…»
fn parece_cita(q: &str) -> bool {
    let palabras = q.split_whitespace().count();
    if palabras < 5 || !ANIO.is_match(q) || q.contains('"') || CAMPO.is_match(q) {
        return false;
    }
    // «Frankl VE. El hombre en busca de sentido (libro). 1946»: empieza por apellido e iniciales
    if EMPIEZA_POR_AUTOR.is_match(q) {
        return true;
    }
    if palabras < 8 {
        return false;
    }
    let comas = q.matches(',').count();
    let puntos = q.matches(". ").count() + usize::from(q.ends_with('.'));
    verificar::titulo_apa(q).is_some() || (comas >= 2 && puntos >= 2)
}

// ---------------------------------------------------------------- búsqueda por temas

static CAMPO: LazyLock<Regex> = LazyLock::new(|| re(r#"(?i)(?:^|[\s(])(autora?|author|au|t[ií]tulo|title|ti|revista|journal|fuente|a[nñ]os?|years?)\s*:\s*("[^"]*"|[^\s"()]+)"#));

static EMPIEZA_POR_AUTOR: LazyLock<Regex> = LazyLock::new(|| re(r"^\p{Lu}[\p{L}'’-]+(?: \p{Lu}[\p{L}'’-]+)?(?:,\s*(?:\p{Lu}\.[\s-]?)+| \p{Lu}{1,3}[.,;:](?:\s|$)| (?:\p{Lu}\.[\s-]?)+)"));

#[derive(Clone, Debug, PartialEq)]
enum Pieza {
    Palabra(String),
    Frase(String),
    Y,
    O,
    No,
    Abre,
    Cierra,
}

/// Una búsqueda por temas, ya separada en piezas.
#[derive(Clone, Debug, Default)]
pub struct Consulta {
    piezas: Vec<Pieza>,
    pub autor: Vec<String>,
    pub titulo: Vec<String>,
    pub revista: Vec<String>,
    pub desde: Option<i64>,
    pub hasta: Option<i64>,
}

fn intervalo(v: &str) -> (Option<i64>, Option<i64>) {
    let n = |s: &str| s.trim().parse::<i64>().ok().filter(|a| (1000..=2200).contains(a));
    match v.split_once(['-', '–']) {
        Some((a, b)) => (n(a), n(b)),
        None => (n(v), n(v)),
    }
}

impl Consulta {
    pub fn leer(q: &str) -> Consulta {
        let q: String = q.chars().map(|c| if matches!(c, '“' | '”' | '«' | '»' | '„') { '"' } else { c }).collect();
        let mut c = Consulta::default();
        for m in CAMPO.captures_iter(&q) {
            let valor = m[2].trim_matches('"').trim().to_string();
            if valor.is_empty() {
                continue;
            }
            match texto::normalizar(&m[1]).chars().next() {
                Some('a') if m[1].to_lowercase().starts_with("au") => c.autor.push(valor),
                Some('a') | Some('y') => (c.desde, c.hasta) = intervalo(&valor),
                Some('t') => c.titulo.push(valor),
                _ => c.revista.push(valor),
            }
        }
        let libre = CAMPO.replace_all(&q, " ").into_owned();
        // en una consulta toda en mayúsculas, «Y», «O» y «NO» son palabras, no operadores
        let minusculas = libre.chars().any(char::is_lowercase);
        c.piezas = piezas(&libre, minusculas);
        c.ordenar_operadores();
        c
    }

    /// Quita operadores sueltos («AND meaning», «(OR)», «a AND OR b») que harían fallar a las bases.
    fn ordenar_operadores(&mut self) {
        let abre = self.piezas.iter().filter(|p| **p == Pieza::Abre).count();
        let cierra = self.piezas.iter().filter(|p| **p == Pieza::Cierra).count();
        if abre != cierra {
            self.piezas.retain(|p| !matches!(p, Pieza::Abre | Pieza::Cierra));
        }
        let mut sal: Vec<Pieza> = vec![];
        for p in self.piezas.drain(..) {
            let binario = matches!(p, Pieza::Y | Pieza::O);
            let previo_vale = matches!(sal.last(), Some(Pieza::Palabra(_) | Pieza::Frase(_) | Pieza::Cierra));
            if binario && !previo_vale {
                continue;
            }
            if p == Pieza::Cierra {
                while matches!(sal.last(), Some(Pieza::Y | Pieza::O | Pieza::No)) {
                    sal.pop();
                }
                if sal.last() == Some(&Pieza::Abre) {
                    sal.pop();
                    continue;
                }
            }
            sal.push(p);
        }
        while matches!(sal.last(), Some(Pieza::Y | Pieza::O | Pieza::No)) {
            sal.pop();
        }
        self.piezas = sal;
    }

    pub fn vacia(&self) -> bool {
        self.piezas.is_empty() && self.autor.is_empty() && self.titulo.is_empty() && self.revista.is_empty()
    }
    pub fn solo_campos(&self) -> bool {
        self.piezas.is_empty()
    }
    pub fn con_operadores(&self) -> bool {
        self.piezas.iter().any(|p| matches!(p, Pieza::Y | Pieza::O | Pieza::No | Pieza::Frase(_)))
    }

    /// Con comillas y operadores AND/OR/NOT: para las bases que los entienden (OpenAlex, PubMed, Europe PMC).
    pub fn con_sintaxis(&self) -> String {
        let mut s = String::new();
        for p in &self.piezas {
            let t = match p {
                Pieza::Palabra(w) => w.clone(),
                Pieza::Frase(f) => format!("\"{f}\""),
                Pieza::Y => "AND".into(),
                Pieza::O => "OR".into(),
                Pieza::No => "NOT".into(),
                Pieza::Abre => "(".into(),
                Pieza::Cierra => ")".into(),
            };
            if !s.is_empty() && !s.ends_with('(') && t != ")" {
                s.push(' ');
            }
            s.push_str(&t);
        }
        s
    }

    /// Palabras y frases afirmadas y negadas (lo que sigue a NOT: una palabra, una frase o un paréntesis).
    fn partes(&self) -> (Vec<&Pieza>, Vec<&Pieza>) {
        let (mut si, mut no) = (vec![], vec![]);
        let (mut negar, mut nivel) = (false, 0usize);
        for p in &self.piezas {
            match p {
                Pieza::No => negar = true,
                Pieza::Abre if negar => nivel += 1,
                Pieza::Cierra if negar => {
                    nivel = nivel.saturating_sub(1);
                    negar = nivel > 0;
                }
                Pieza::Palabra(_) | Pieza::Frase(_) => {
                    if negar { no.push(p) } else { si.push(p) }
                    negar = negar && nivel > 0;
                }
                _ => {}
            }
        }
        (si, no)
    }

    /// Solo las palabras, sin signos ni lo negado: para las bases que no entienden operadores (Crossref, DOAJ, arXiv).
    pub fn plana(&self) -> String {
        self.partes().0.iter().map(|p| texto_de(p)).collect::<Vec<_>>().join(" ")
    }

    pub fn negadas(&self) -> Vec<String> {
        self.partes().1.iter().map(|p| texto_de(p).to_string()).collect()
    }

    pub fn frases(&self) -> Vec<String> {
        self.partes().0.iter().filter(|p| matches!(p, Pieza::Frase(_))).map(|p| texto_de(p).to_string()).collect()
    }

    /// ¿Cumple la obra lo que se pidió? Hace falta porque algunas bases ignoran comillas, NOT o los campos.
    pub fn cumple(&self, titulo: &str, resumen: &str, autores: &str, revista: &str) -> bool {
        let t = format!(" {} ", super::fusion::norm_titulo(titulo));
        let a = format!(" {} ", super::fusion::norm_titulo(autores));
        let r = format!(" {} ", super::fusion::norm_titulo(revista));
        let dentro = |donde: &str, que: &str| donde.contains(&format!(" {}", super::fusion::norm_titulo(que)));
        if !self.autor.iter().all(|x| x.split_whitespace().all(|p| p.trim_end_matches('.').chars().count() < 2 || dentro(&a, p))) {
            return false;
        }
        if !self.titulo.iter().all(|x| x.split_whitespace().all(|p| dentro(&t, p))) {
            return false;
        }
        if !self.revista.is_empty() && !revista.is_empty() && !self.revista.iter().any(|x| x.split_whitespace().all(|p| dentro(&r, p))) {
            return false;
        }
        let todo = format!("{t}{} ", super::fusion::norm_titulo(resumen));
        if self.negadas().iter().any(|n| dentro(&todo, n)) {
            return false;
        }
        // con OR basta una parte, y sin resumen no se puede saber si la frase está
        if self.piezas.contains(&Pieza::O) || resumen.trim().is_empty() {
            return true;
        }
        self.frases().iter().all(|f| dentro(&todo, f))
    }

    /// Palabras con significado de la búsqueda (para medir cuántas aparecen en cada obra).
    pub fn terminos(&self) -> Vec<String> {
        let todo = format!("{} {}", self.plana(), self.titulo.join(" "));
        let mut v: Vec<String> = super::fusion::norm_titulo(&todo).split_whitespace().filter(|w| w.chars().count() > 2 && !VACIAS.contains(w)).map(raiz).collect();
        v.sort();
        v.dedup();
        v
    }

    /// Los campos escritos de vuelta, para añadirlos a la consulta traducida.
    pub fn campos(&self) -> String {
        let c = |n: &str, v: &[String]| v.iter().map(|x| format!(" {n}:\"{x}\"")).collect::<String>();
        format!("{}{}{}", c("autor", &self.autor), c("título", &self.titulo), c("revista", &self.revista)).trim().to_string()
    }
}

fn texto_de(p: &Pieza) -> &str {
    match p {
        Pieza::Palabra(x) | Pieza::Frase(x) => x,
        _ => "",
    }
}

fn piezas(s: &str, operadores_es: bool) -> Vec<Pieza> {
    let mut v = vec![];
    let mut palabra = String::new();
    let cerrar = |palabra: &mut String, v: &mut Vec<Pieza>| {
        let w = std::mem::take(palabra);
        match w.as_str() {
            "" => {}
            "AND" => v.push(Pieza::Y),
            "OR" => v.push(Pieza::O),
            "NOT" => v.push(Pieza::No),
            "Y" if operadores_es => v.push(Pieza::Y),
            "O" | "U" if operadores_es => v.push(Pieza::O),
            "NO" if operadores_es => v.push(Pieza::No),
            w if w.starts_with('-') && w.chars().count() > 3 => {
                v.push(Pieza::No);
                v.push(Pieza::Palabra(w.trim_start_matches('-').to_string()));
            }
            w => {
                let w = w.trim_matches(|c: char| ",;:¿?¡!-–—".contains(c));
                if !w.is_empty() {
                    v.push(Pieza::Palabra(w.to_string()))
                }
            }
        }
    };
    let mut it = s.chars();
    while let Some(c) = it.next() {
        match c {
            '"' => {
                cerrar(&mut palabra, &mut v);
                let f: String = it.by_ref().take_while(|c| *c != '"').collect();
                let f = f.split_whitespace().collect::<Vec<_>>().join(" ");
                if f.contains(' ') {
                    v.push(Pieza::Frase(f));
                } else if !f.is_empty() {
                    v.push(Pieza::Palabra(f));
                }
            }
            '(' => {
                cerrar(&mut palabra, &mut v);
                v.push(Pieza::Abre);
            }
            ')' => {
                cerrar(&mut palabra, &mut v);
                v.push(Pieza::Cierra);
            }
            c if c.is_whitespace() => cerrar(&mut palabra, &mut v),
            c => palabra.push(c),
        }
    }
    cerrar(&mut palabra, &mut v);
    v
}

const VACIAS: &[&str] = &[
    "the", "and", "for", "with", "from", "into", "that", "this", "among", "between", "their", "its", "are", "del", "las", "los", "con", "por", "para", "una", "uno", "que", "sobre", "entre", "como", "durante", "desde", "sus", "dos",
    "das", "com", "uma", "nos", "nas",
];

/// Raíz aproximada para comparar palabras: sin plurales ni terminaciones frecuentes.
fn raiz(p: &str) -> String {
    let n = p.chars().count();
    let corte = match n {
        0..=5 => n.saturating_sub(usize::from(p.ends_with('s') && n > 3)),
        6..=8 => n - 2,
        _ => n - 3,
    };
    p.chars().take(corte).collect()
}

/// Parte de los términos de la búsqueda que aparecen en la obra (0 a 1); en el título valen el doble que en el resumen.
pub fn cobertura(terminos: &[String], titulo: &str, resumen: &str) -> f64 {
    if terminos.is_empty() {
        return 0.0;
    }
    let t = format!(" {}", super::fusion::norm_titulo(titulo));
    let r = format!(" {}", super::fusion::norm_titulo(resumen));
    let s: f64 = terminos.iter().map(|x| {
        let x = format!(" {x}");
        if t.contains(&x) { 1.0 } else if r.contains(&x) { 0.5 } else { 0.0 }
    }).sum();
    s / terminos.len() as f64
}

// terminan como una palabra española, pero son términos científicos de uso en inglés
const LATINAS: [&str; 28] = ["africa", "america", "china", "india", "data", "media", "placebo", "libido", "embryo", "formula", "agenda", "replica", "camera", "persona", "diarrhea", "cornea", "candida", "salmonella", "pancreas", "versus", "propaganda", "bacteria", "criteria", "quota", "chaos", "ethos", "pathos", "innuendo"];

/// ¿Hay una palabra que solo puede ser española, y ningún enlace inglés («of», «and»…)?
fn palabra_espanola(bajo: &str) -> bool {
    const INGLES: [&str; 12] = ["the", "of", "and", "in", "for", "on", "with", "to", "among", "from", "between", "by"];
    let palabras: Vec<&str> = bajo.split(|c: char| !c.is_alphanumeric()).filter(|w| !w.is_empty()).collect();
    !palabras.iter().any(|w| INGLES.contains(w))
        && palabras.iter().filter(|w| !LATINAS.contains(w)).any(|w| {
            let fin = |l: &[&str]| l.iter().any(|f| w.len() > f.len() + 2 && w.ends_with(f));
            w.contains('ñ') || fin(&["ción", "cion", "ciones", "miento", "mientos", "idad", "idades"]) || (w.len() > 5 && fin(&["as", "os", "o"])) || (w.len() > 5 && w.ends_with('a') && !fin(&["ia", "ma", "ta", "ea"]))
        })
}

/// Idioma probable de la búsqueda: «es», «pt», «en» o «» si no está claro.
pub fn idioma(q: &str) -> &'static str {
    let bajo = q.to_lowercase();
    let mut p = [0i32; 3]; // es, pt, en
    if bajo.contains('ñ') || bajo.contains('¿') || bajo.contains('¡') {
        p[0] += 4;
    }
    if bajo.contains("ção") || bajo.contains("ções") || bajo.contains('ã') || bajo.contains('õ') || bajo.contains("lh") && bajo.contains('ç') {
        p[1] += 4;
    }
    for w in bajo.split(|c: char| !c.is_alphanumeric()).filter(|w| !w.is_empty()) {
        match w {
            "el" | "los" | "las" | "y" | "del" | "una" | "un" | "con" | "en" | "su" | "sus" | "la" | "al" => p[0] += 2,
            "o" | "os" | "da" | "do" | "dos" | "das" | "em" | "uma" | "um" | "com" | "na" | "no" | "nas" | "nos" | "e" => p[1] += 2,
            "de" | "para" | "por" | "que" | "entre" | "sobre" | "como" => {
                p[0] += 1;
                p[1] += 1;
            }
            "the" | "of" | "and" | "in" | "for" | "on" | "with" | "to" | "among" | "from" | "between" | "an" | "by" | "is" | "are" => p[2] += 2,
            _ => {
                let fin = |l: &[&str]| l.iter().any(|f| w.len() > f.len() + 1 && w.ends_with(f));
                if fin(&["ción", "cion", "ciones", "sión", "miento", "mientos", "dad", "dades", "tud", "ez", "ista", "ismo", "illo", "iva", "ivo", "ivas", "ivos"]) || w.chars().any(|c| "áéíóú".contains(c)) {
                    p[0] += 2;
                }
                if fin(&["dade", "dades", "mento", "mentos", "agem", "ência", "ância", "ões"]) {
                    p[1] += 3;
                }
                if fin(&["tion", "tions", "ness", "ing", "ment", "ments", "ity", "ship", "ies", "ed", "th", "ght", "ical", "ous", "ful", "ic", "ics", "ss", "ck", "ee", "ive", "y"]) || w.contains('w') || w.contains('k') {
                    p[2] += 2;
                }
                // vocal final: propio del español y del portugués, raro en inglés (salvo «e»)
                // (dementia, trauma, placebo…: términos que el inglés usa tal cual no cuentan)
                if w.len() > 4 && !LATINAS.contains(&w) && !w.ends_with("ia") && !w.ends_with("ma") && (w.ends_with('a') || w.ends_with('o') || w.ends_with("as") || w.ends_with("os")) {
                    p[0] += 1;
                }
                if w.len() > 4 && (w.ends_with("ente") || w.ends_with("encia") || w.ends_with("encias") || w.ends_with("ancia") || w.ends_with("ores") || w.ends_with("ales")) {
                    p[0] += 1;
                }
            }
        }
    }
    let m = *p.iter().max().unwrap_or(&0);
    // «mindfulness burnout enfermeras»: en español se escribe con términos ingleses; una palabra claramente española decide,
    // si no hay ninguna de enlace inglesa
    if p[0] >= p[1] && (p[0] < m || p.iter().filter(|x| **x == m).count() > 1) && palabra_espanola(&bajo) {
        return "es";
    }
    if m == 0 || p.iter().filter(|x| **x == m).count() > 1 {
        return "";
    }
    ["es", "pt", "en"][p.iter().position(|x| *x == m).unwrap_or(2)]
}

#[cfg(test)]
mod pruebas;
