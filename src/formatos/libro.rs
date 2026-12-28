//! Lo que solo llevan los libros, los capítulos, las tesis y los informes: quién los editó, quién los publicó, qué edición.
use super::*;

#[derive(Serialize, Deserialize, Default, Debug, Clone, PartialEq)]
#[serde(default)]
pub struct Libro {
    /// «Apellido, Nombre; Apellido, Nombre»
    #[serde(skip_serializing_if = "String::is_empty")]
    pub editores: String,
    /// La de un capítulo, unas actas o una revista; en una tesis, el repositorio. La de un libro o un informe va en `Referencia::revista`.
    #[serde(skip_serializing_if = "String::is_empty")]
    pub editorial: String,
    /// «2», «2.ª», «revisada»
    #[serde(skip_serializing_if = "String::is_empty")]
    pub edicion: String,
    #[serde(skip_serializing_if = "String::is_empty")]
    pub lugar: String,
    /// «Tesis de doctorado», «Informe técnico»
    #[serde(skip_serializing_if = "String::is_empty")]
    pub genero: String,
    #[serde(skip_serializing_if = "String::is_empty")]
    pub isbn: String,
    /// «Apellido, Nombre; Apellido, Nombre»
    #[serde(skip_serializing_if = "String::is_empty")]
    pub traductores: String,
    /// De cuándo es la obra que se tradujo o se volvió a publicar: «1946», «ca. 350 a. C.»
    #[serde(skip_serializing_if = "String::is_empty")]
    pub anio_original: String,
    /// Aceptada y sin publicar. Solo cuenta si no hay año.
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    pub en_prensa: bool,
}

impl Libro {
    /// Como se guarda en la base: vacío si no hay nada.
    pub fn a_texto(&self) -> String {
        if *self == Libro::default() { String::new() } else { serde_json::to_string(self).unwrap_or_default() }
    }

    pub fn de_texto(t: &str) -> Libro {
        serde_json::from_str(t).unwrap_or_default()
    }

    /// Con lo que le falta tomado de `otro`.
    pub fn completado(&self, otro: &Libro) -> Libro {
        let o = |a: &String, b: &String| if a.trim().is_empty() { b.trim().to_string() } else { a.clone() };
        Libro {
            editores: o(&self.editores, &otro.editores),
            editorial: o(&self.editorial, &otro.editorial),
            edicion: o(&self.edicion, &otro.edicion),
            lugar: o(&self.lugar, &otro.lugar),
            genero: o(&self.genero, &otro.genero),
            isbn: o(&self.isbn, &otro.isbn),
            traductores: o(&self.traductores, &otro.traductores),
            anio_original: o(&self.anio_original, &otro.anio_original),
            en_prensa: self.en_prensa || otro.en_prensa,
        }
    }
}

/// «1946», «1946-05-01» y «Deuticke, Wien, 1946» son 1946; «ca. 350 a. C.» se queda como está.
pub fn anio_original(t: &str) -> String {
    let t = t.trim();
    let fecha = t.bytes().all(|c| c.is_ascii_digit() || matches!(c, b'-' | b'/' | b' '));
    match texto::primer_anio(t) {
        Some(a) if fecha || t.chars().count() > 12 => a.to_string(),
        // BibLaTeX cuenta el año cero: -0349 es el 350 a. C.
        None if t.starts_with('-') && fecha => t[1..].parse::<i64>().map_or_else(|_| String::new(), |a| format!("{} a. C.", a + 1)),
        None if t.chars().count() > 20 => String::new(),
        _ => t.to_string(),
    }
}

/// Lo que se escribe en el sitio del año.
pub fn sin_anio(en_prensa: bool, en: bool) -> &'static str {
    match (en_prensa, en) {
        (true, true) => "in press",
        (true, _) => "en prensa",
        (_, true) => "n.d.",
        _ => "s. f.",
    }
}

/// ¿Dice que está aceptada y sin publicar? «in press», «En prensa», «forthcoming», «no prelo»…
pub fn dice_en_prensa(t: &str) -> bool {
    let t = texto::normalizar(t).replace(|c: char| !c.is_alphabetic(), " ");
    matches!(t.split_whitespace().collect::<Vec<_>>().join(" ").as_str(), "en prensa" | "in press" | "inpress" | "forthcoming" | "to appear" | "in stampa" | "no prelo" | "sous presse" | "im druck" | "en imprenta" | "proxima publicacion")
}

/// Quien firma: los autores o, en un libro que solo tiene editores, los editores.
pub fn firma<'a>(autores: &'a str, clase: &str, libro: &'a Libro) -> &'a str {
    if autores.trim().is_empty() && !matches!(clase, "chapter" | "conference") { &libro.editores } else { autores }
}

impl Referencia {
    pub fn firma(&self) -> &str {
        firma(&self.autores, &self.tipo, &self.libro)
    }

    pub fn en_prensa(&self) -> bool {
        self.anio.is_none() && self.libro.en_prensa
    }

    /// Si no trae año y alguno de estos campos dice que está en prensa.
    pub(crate) fn con_prensa(mut self, dicen: &[&str]) -> Self {
        self.libro.en_prensa |= self.anio.is_none() && dicen.iter().any(|t| dice_en_prensa(t));
        self
    }

    /// «2020», «en prensa» o «s. f.»
    pub fn fecha(&self, en: bool) -> String {
        match (self.anio, self.libro.en_prensa) {
            (Some(a), _) => a.to_string(),
            (_, true) => sin_anio(true, en).into(),
            _ => sin_anio(false, en).into(),
        }
    }

    /// El año con el que se cita: «2015» o, si es una traducción o una reedición, «1946/2015» (APA 7, 8.15).
    pub fn anio_de_cita(&self, en: bool) -> String {
        let anio = self.fecha(en);
        match self.original_en(en) {
            Some(o) => format!("{o}/{anio}"),
            None => anio,
        }
    }

    /// El año de la obra original en el idioma en que se cita: «ca. 350 a. C.» → «ca. 350 B.C.E.» (APA 7, 9.42).
    pub fn original_en(&self, en: bool) -> Option<String> {
        let o = self.original()?;
        Some(if en { ["a. C.", "a.C.", "a. de C."].iter().fold(o.to_string(), |t, x| t.replace(x, "B.C.E.")).replace("d. C.", "C.E.").replace("d.C.", "C.E.") } else { o.into() })
    }

    /// El año de la obra original, si no es el mismo.
    pub fn original(&self) -> Option<&str> {
        let o = self.libro.anio_original.trim();
        (!o.is_empty() && self.anio.is_none_or(|a| a.to_string() != o)).then_some(o)
    }

    /// Está dentro de otra obra, que es lo que guarda `revista`.
    pub fn es_parte(&self) -> bool {
        matches!(self.tipo.as_str(), "chapter" | "conference")
    }

    /// La editorial, esté donde esté.
    pub fn casa(&self) -> &str {
        match self.tipo.as_str() {
            "book" | "report" if !self.revista.trim().is_empty() => self.revista.trim(),
            // la universidad ya va con el tipo de tesis: aquí, solo el repositorio
            "thesis" if texto::normalizar(&self.revista).trim() == texto::normalizar(&self.libro.editorial).trim() => "",
            _ => self.libro.editorial.trim(),
        }
    }
}

/// «2», «2nd», «2.ª ed.», «Segunda edición» → 2
fn numero_de_edicion(t: &str) -> Option<u32> {
    const NOMBRES: [&[&str]; 10] = [&["primera", "first"], &["segunda", "second"], &["tercera", "third"], &["cuarta", "fourth"], &["quinta", "fifth"],
        &["sexta", "sixth"], &["septima", "seventh"], &["octava", "eighth"], &["novena", "ninth"], &["decima", "tenth"]];
    let t = texto::normalizar(t);
    let t = t.trim();
    let cifras: String = t.chars().take_while(char::is_ascii_digit).collect();
    if !cifras.is_empty() {
        // «2 ed. revisada» dice más que un número
        let resto = t[cifras.len()..].replace(['.', 'ª', 'º', '°'], " ");
        let de_mas = resto.split_whitespace().any(|p| !matches!(p, "a" | "o" | "st" | "nd" | "rd" | "th" | "ed" | "edicion" | "edition" | "edicao"));
        return if de_mas { None } else { cifras.parse().ok().filter(|n| *n < 1000) };
    }
    let primera = t.split_whitespace().next()?;
    let sola = t.split_whitespace().skip(1).all(|p| matches!(p.trim_end_matches('.'), "ed" | "edicion" | "edition"));
    NOMBRES.iter().position(|n| n.contains(&primera)).filter(|_| sola).map(|i| i as u32 + 1)
}

/// «2.ª ed.» o «2nd ed.». La primera no se dice (APA 7, 9.19).
pub fn edicion(t: &str, en: bool) -> String {
    let t = t.trim();
    match numero_de_edicion(t) {
        Some(0 | 1) => String::new(),
        Some(n) if en => {
            let fin = match (n % 10, n % 100) {
                (_, 11..=13) => "th",
                (1, _) => "st",
                (2, _) => "nd",
                (3, _) => "rd",
                _ => "th",
            };
            format!("{n}{fin} ed.")
        }
        Some(n) => format!("{n}.ª ed."),
        None if t.is_empty() => String::new(),
        None if texto::normalizar(t).split(|c: char| !c.is_alphanumeric()).any(|p| p.starts_with("ed")) => t.to_string(),
        None => format!("{t} ed."),
    }
}

/// Las tesis se llaman como manda el manual en cada idioma; lo demás, como lo escribió la persona.
pub fn genero(t: &str, en: bool) -> String {
    let n = texto::normalizar(t);
    let dice = |v: &[&str]| v.iter().any(|x| n.contains(x));
    let (es, ingles) = if n.trim().is_empty() || matches!(n.trim(), "tesis" | "thesis" | "dissertation") {
        ("Tesis", "Thesis")
    } else if dice(&["doctor", "phd", "ph.d", "ph. d", "doutorado"]) {
        if dice(&["no publicada", "unpublished", "sin publicar", "inedita"]) { ("Tesis de doctorado no publicada", "Unpublished doctoral dissertation") } else { ("Tesis de doctorado", "Doctoral dissertation") }
    } else if dice(&["maestr", "master", "mestrado", "magister", "mathesis"]) {
        if dice(&["no publicada", "unpublished", "sin publicar", "inedita"]) { ("Tesis de maestría no publicada", "Unpublished master’s thesis") } else { ("Tesis de maestría", "Master’s thesis") }
    } else if dice(&["grado", "licenciatura", "bachelor", "undergraduate"]) {
        ("Tesis de grado", "Bachelor’s thesis")
    } else {
        return t.trim().to_string();
    };
    if en { ingles } else { es }.into()
}
