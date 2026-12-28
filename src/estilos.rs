//! Citas y listas de referencias en el estilo que pida la revista, con las definiciones CSL que trae `hayagriva` o con la
//! que ponga la persona (las de Zotero: más de diez mil). La lista en APA 7 es propia (`formatos::apa`): sigue los casos
//! del manual que aquí interesan.
use crate::formatos::{self, Referencia};
use hayagriva::archive::{locales, ArchivedStyle};
use hayagriva::citationberg::taxonomy::Locator;
use hayagriva::citationberg::{CitationFormat, Collapse, FontStyle, FontWeight, IndependentStyle, LocaleCode, Style, VerticalAlign};
use hayagriva::{BibliographyDriver, BibliographyRequest, CitationItem, CitationRequest, CitePurpose, ElemChild, Library, LocatorPayload, SpecificLocator};
use std::path::Path;

pub(crate) mod arreglos;
mod firmas;
mod nombres;
mod partes;
mod propios;
pub mod repositorio;
mod revisar;
mod traductores;
use arreglos::{con_clave, limpiar, preparada};
use firmas::a_la_vista;
pub use propios::{abrir, guardar, quitar, todos};

/// Con lo que se ordena una lista de referencias: quienes firman, el año y el título.
pub fn orden(r: &Referencia, en: bool) -> (Vec<String>, i64, String) {
    let (v, a) = arreglos::orden_apa(r, en);
    (v, a, arreglos::sin_articulo(&r.titulo, en))
}

/// El título sin su artículo, para poner en orden dos obras de las mismas personas.
pub fn por_titulo(titulo: &str, en: bool) -> String {
    arreglos::sin_articulo(titulo, en)
}

/// (clave que usa la interfaz, nombre, definición CSL)
pub const ESTILOS: &[(&str, &str, &str)] = &[
    ("apa", "APA 7", "apa"),
    // la edición en español del manual une los nombres con «y» también entre paréntesis y en la lista
    ("apa-y", "APA 7 en español (con «y»)", "apa"),
    // las definiciones «vancouver» y «nlm-citation-sequence» pierden los autores con hayagriva 0.10: se usa la de AMA,
    // que es la variante más extendida de Vancouver
    ("vancouver", "Vancouver (AMA)", "american-medical-association"),
    ("chicago", "Chicago (autor-fecha)", "chicago-author-date"),
    ("chicago-notas", "Chicago (notas)", "chicago-notes"),
    ("harvard", "Harvard", "harvard-cite-them-right"),
    ("mla", "MLA 9", "modern-language-association"),
    ("ieee", "IEEE", "ieee"),
    ("iso690", "ISO 690", "iso-690-author-date"),
    ("iso690-num", "ISO 690 (numérico)", "iso-690-numeric"),
    ("abnt", "ABNT", "associacao-brasileira-de-normas-tecnicas"),
    ("asa", "ASA", "american-sociological-association"),
    ("apsa", "APSA", "american-political-science-association"),
    ("aaa", "AAA", "american-anthropological-association"),
    ("nature", "Nature", "nature"),
    ("lancet", "The Lancet", "the-lancet"),
    ("bmj", "BMJ", "bmj"),
    ("cell", "Cell", "cell"),
    ("plos", "PLOS", "plos"),
    ("frontiers", "Frontiers", "frontiers"),
    ("mdpi", "MDPI", "multidisciplinary-digital-publishing-institute"),
    ("elsevier", "Elsevier (Harvard)", "elsevier-harvard"),
    ("elsevier-num", "Elsevier (numérico)", "elsevier-with-titles"),
    ("springer", "Springer (autor-fecha)", "springer-basic-author-date"),
    ("springer-num", "Springer (numérico)", "springer-vancouver"),
    ("sage", "SAGE (Vancouver)", "sage-vancouver"),
    ("tandf", "Taylor & Francis (numérico)", "taylor-and-francis-national-library-of-medicine"),
    ("annual", "Annual Reviews", "annual-reviews-author-date"),
];

/// Un trozo escrito por el estilo, con su formato.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct Trozo {
    pub texto: String,
    pub cursiva: bool,
    pub negrita: bool,
    pub volada: bool,
}

pub fn plano(v: &[Trozo]) -> String {
    v.iter().map(|x| x.texto.as_str()).collect()
}

fn en_html(v: &[Trozo]) -> String {
    let marca = |si: bool, m: &str, x: String| if si { format!("<{m}>{x}</{m}>") } else { x };
    v.iter().map(|x| marca(x.volada, "sup", marca(x.negrita, "strong", marca(x.cursiva, "em", formatos::esc(&x.texto))))).collect()
}

/// Una referencia de la lista (`Escrito::lista`), por trozos con su formato.
pub fn de_html(html: &str) -> Vec<Trozo> {
    use crate::convertir::{entidades, piezas, Pieza};
    let mut ahora = Trozo::default();
    let mut v = vec![];
    for p in piezas(html) {
        let (n, si) = match p {
            Pieza::Abre(n, _, _) => (n, true),
            Pieza::Cierra(n) => (n, false),
            Pieza::Texto(t) => {
                v.push(Trozo { texto: entidades(t), ..ahora.clone() });
                continue;
            }
        };
        match n.as_str() {
            "em" | "i" => ahora.cursiva = si,
            "strong" | "b" => ahora.negrita = si,
            "sup" => ahora.volada = si,
            _ => {}
        }
    }
    v
}

/// Con las marcas que entiende `word::Bloque`: `*cursiva*` y `**negrita**`.
pub fn en_marcas(html: &str) -> String {
    let marca = |t: Trozo| {
        let m = if t.texto.trim().is_empty() { "" } else { ["", "*", "**", "***"][usize::from(t.cursiva) + 2 * usize::from(t.negrita)] };
        format!("{m}{}{m}", crate::word::literal(&t.texto))
    };
    de_html(html).into_iter().map(marca).collect()
}

/// Una obra dentro de una cita: cuál, cómo y en qué parte.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct Citada {
    /// Posición en la lista de referencias.
    pub obra: usize,
    /// «Steger et al. (2006)»: el autor forma parte de la frase.
    pub en_la_frase: bool,
    pub solo_anio: bool,
    /// «15», «15-18»
    pub pagina: String,
    /// Si lo de arriba no es una página: capítulo, tabla…
    pub parte: Option<Locator>,
}

#[derive(Debug, Default)]
pub struct Escrito {
    /// Una por cita pedida, en el mismo orden.
    pub citas: Vec<Vec<Trozo>>,
    /// Las obras, en el orden del estilo: (texto, HTML con las cursivas y lo demás escapado).
    pub lista: Vec<(String, String)>,
}

pub struct Estilo {
    pub id: String,
    pub nombre: String,
    csl: IndependentStyle,
    /// Lo que separa dos obras de los mismos autores («2006, 2010») y lo que separa a unos autores de otros («; »).
    juntas: Option<(String, String)>,
    /// Para las citas con página, si hace falta otra: con la página, que muchos estilos numéricos se callan, y con «;» entre obras.
    con_pagina: Option<Box<IndependentStyle>>,
}

/// La página entre paréntesis detrás del número: «[5 (p. 10)]».
const PAGINA: &str = r#"<style xmlns="http://purl.org/net/xbiblio/csl" class="in-text" version="1.0"><info><title>p</title><id>p</id><updated>2020-01-01T00:00:00+00:00</updated></info><citation><layout><group prefix=" (" suffix=")" delimiter=" "><label variable="locator" form="short"/><text variable="locator"/></group></layout></citation></style>"#;

/// `hayagriva` 0.10 se equivoca al juntar las obras de los mismos autores: puede dejar sin nombre la de otro. No se le
/// deja juntar: escribe cada obra entera, separada con esta marca, y se juntan aquí.
const SEPARA: &str = "\u{1}";

impl Estilo {
    fn nuevo(id: String, nombre: String, mut csl: IndependentStyle) -> Self {
        // en APA el orden dentro del paréntesis es el de la lista (8.12), que se pone aquí mismo: el del estilo no lo sigue
        if id.starts_with("apa") {
            csl.citation.sort = None;
        }
        let por_anio = matches!(csl.citation.collapse, Some(Collapse::Year | Collapse::YearSuffix | Collapse::YearSuffixRanged));
        let juntas = por_anio.then(|| {
            csl.citation.collapse = None;
            let mismas = csl.citation.cite_group_delimiter.take().unwrap_or_else(|| ", ".into());
            (mismas, csl.citation.layout.delimiter.replace(SEPARA.into()).unwrap_or_else(|| "; ".into()))
        });
        let mut otro = csl.clone();
        let mut cambia = false;
        if csl.info.category.iter().any(|c| matches!(c, hayagriva::citationberg::StyleCategory::CitationFormat { format: CitationFormat::Numeric })) && !format!("{csl:?}").contains("Locator") {
            if let Ok(Style::Independent(p)) = Style::from_xml(PAGINA) {
                otro.citation.layout.elements.extend(p.citation.layout.elements);
                cambia = true;
            }
        }
        // «1, p. 15, 2, p. 3»: con una coma no se sabe dónde acaba una obra
        if otro.citation.layout.delimiter.as_deref().is_some_and(|d| d.trim() == ",") {
            otro.citation.layout.delimiter = Some("; ".into());
            otro.citation.collapse = None;
            cambia = true;
        }
        Estilo { id, nombre, csl, juntas, con_pagina: cambia.then(|| Box::new(otro)) }
    }

    fn es_apa(&self) -> bool {
        self.id == "apa" || self.id == "apa-y"
    }
}

impl Estilo {
    fn es_de(&self, f: CitationFormat) -> bool {
        self.csl.info.category.iter().any(|c| matches!(c, hayagriva::citationberg::StyleCategory::CitationFormat { format } if *format == f))
    }

    /// Las citas van en notas al pie, no en el texto.
    pub fn de_notas(&self) -> bool {
        self.es_de(CitationFormat::Note)
    }

    /// «[1]» o un número volado.
    pub fn numerico(&self) -> bool {
        self.es_de(CitationFormat::Numeric)
    }

    /// Las referencias escritas, en el orden del estilo (por autor o por número, según llegan).
    pub fn lista(&self, refs: &[Referencia], idioma: &str) -> Vec<(String, String)> {
        self.escribir(refs, &(0..refs.len()).map(|i| vec![Citada { obra: i, ..Default::default() }]).collect::<Vec<_>>(), idioma).lista
    }

    /// «Steger, 2006; Steger, 2010» → «Steger, 2006, 2010», si el estilo lo hace y no hay páginas de por medio.
    fn juntar(&self, v: Vec<Trozo>, con_pagina: bool) -> Vec<Trozo> {
        let Some((mismas, otras)) = &self.juntas else { return v };
        let otras = if con_pagina && otras.trim() == "," { "; " } else { otras };
        let mut sal: Vec<Trozo> = vec![];
        let mut antes = String::new();
        for (n, obra) in v.split(|x| x.texto == SEPARA).enumerate() {
            let t = plano(obra);
            let nombres = |t: &str| t.trim_start_matches(['(', '[']).split(|c: char| c.is_ascii_digit()).next().unwrap_or("").to_string();
            let (de_antes, de_ahora) = (nombres(&antes), nombres(&t));
            // detrás del nombre, la anterior solo lleva el año y quizá una letra
            let solo_anio = antes.trim_start_matches(['(', '[']).strip_prefix(&de_antes).is_some_and(|r| (4..=5).contains(&r.len()) && r.as_bytes()[..4].iter().all(u8::is_ascii_digit));
            let iguales = n > 0 && de_ahora.chars().any(char::is_alphabetic) && de_antes == de_ahora && t.len() > de_ahora.len() && solo_anio;
            if n > 0 {
                sal.push(Trozo { texto: if iguales { mismas } else { otras }.to_string(), ..sal.last().cloned().unwrap_or_default() });
            }
            let mut quitar = if iguales { de_ahora.len() } else { 0 };
            for x in obra {
                let q = quitar.min(x.texto.len());
                quitar -= q;
                sal.push(Trozo { texto: x.texto[q..].to_string(), ..x.clone() });
            }
            antes = t;
        }
        sal
    }

    fn separar(&self, v: Vec<Trozo>, con_pagina: bool) -> Vec<Trozo> {
        let mut v = self.juntar(v, con_pagina);
        // MLA, sin página, deja «Steger et al. ()»
        for x in &mut v {
            x.texto = x.texto.replace(" ()", "");
        }
        let mut sal: Vec<Trozo> = vec![];
        for x in v.into_iter().filter(|x| !x.texto.is_empty()) {
            match sal.last_mut() {
                Some(u) if (u.cursiva, u.negrita, u.volada) == (x.cursiva, x.negrita, x.volada) => u.texto.push_str(&x.texto),
                _ => sal.push(x),
            }
        }
        if let Some(u) = sal.last_mut().filter(|u| u.texto.ends_with(" ()")) {
            u.texto.truncate(u.texto.len() - 3);
        }
        sal
    }

    /// Escribe las citas y la lista de lo citado.
    pub fn escribir(&self, refs: &[Referencia], citas: &[Vec<Citada>], idioma: &str) -> Escrito {
        // en APA la lista la escribe `formatos`: basta con una vuelta
        let (mut e, otras) = revisar::con_pila(|| self.con_estilo(refs, citas, idioma, self.es_apa()));
        if otras && !self.es_apa() {
            e.citas = revisar::con_pila(|| self.con_estilo(refs, citas, idioma, true)).0.citas;
        }
        e
    }

    /// `firma`: con los nombres como van en el texto (`firmas::distinguir`). Dice si en el texto serían otros.
    fn con_estilo(&self, refs: &[Referencia], citas: &[Vec<Citada>], idioma: &str, firma: bool) -> (Escrito, bool) {
        // la biblioteca no pone letra a las obras sin fecha (APA 7, 8.19: «s. f.-a»): se le da un año que no salga en ningún
        // otro sitio y después se cambia
        let libre = |mut de: std::ops::Range<i64>| de.find(|a| !citas.iter().flatten().any(|c| c.pagina.contains(&a.to_string())) && !refs.iter().any(|r| r.anio == Some(*a) || arreglos::anio_original(r).map(i64::from) == Some(*a)));
        let falso = self.es_apa().then(|| libre(1000..1999)).flatten();
        // y las que están en prensa, en cualquier estilo, con uno que las deja detrás de las demás
        let prensa = refs.iter().any(Referencia::en_prensa).then(|| libre(2900..2999)).flatten();
        let anios: Vec<Option<i64>> = refs.iter().map(|r| r.anio.or(if r.en_prensa() { prensa } else { falso })).collect();
        let sin_falsos = |t: String| [(falso, false), (prensa, true)].into_iter().filter_map(|(a, p)| Some((a?, p))).fold(t, |t, (a, p)| {
            if !t.contains(&a.to_string()) {
                return t;
            }
            let re = regex::Regex::new(&format!(r"\b{a}([a-z]?)\b")).expect("expresión fija");
            re.replace_all(&t, |m: &regex::Captures| format!("{}{}{}", formatos::sin_anio(p, idioma == "en"), if m[1].is_empty() { "" } else { "-" }, &m[1])).into_owned()
        });
        // cada referencia pasa por BibTeX, que es lo que lee la biblioteca; una que no se entienda no estropea las demás
        let mut entradas: Vec<Option<hayagriva::Entry>> = refs
            .iter()
            .enumerate()
            .map(|(i, r)| {
                let l: Option<Library> = hayagriva::io::from_biblatex_str(&formatos::bibtex_de_estilos(&preparada(&Referencia { anio: anios[i], ..r.clone() }, &self.id))).ok();
                l.and_then(|l| l.iter().next().map(|e| con_clave(e, &format!("r{i}"), r, &self.id, idioma == "en")))
            })
            .collect();
        let otras = !self.numerico() && !self.de_notas() && {
            firmas::distinguir(&mut entradas, &anios, &citas.iter().flatten().map(|c| c.obra).filter(|i| *i < refs.len()).collect(), &self.id, firma)
        };
        // ABNT solo pone en la lista la letra de los libros
        let letras: Vec<Option<String>> = if self.id == "abnt" && !firma { self.letras(refs, citas, idioma) } else { vec![] };
        let idiomas = locales();
        let locale = Some(LocaleCode(if idioma == "en" { "en-US" } else { "es-ES" }.into()));
        let mut motor = BibliographyDriver::new();
        // las que no se pudieron pasar se citan en APA, para que no desaparezcan sin avisar
        let mut sueltas: Vec<usize> = vec![];
        let mut hechas: Vec<Result<usize, Vec<Trozo>>> = vec![];
        let mut pedidas = 0;
        let mut paginadas = vec![];
        // la letra de «2024a» la da el orden del título (APA 7, 9.47), no cuál se citó antes: se piden primero, sin que se vean
        if !self.numerico() && !self.de_notas() && self.csl.bibliography.as_ref().is_some_and(|b| b.sort.is_some()) {
            let mut v: Vec<usize> = citas.iter().flatten().map(|x| x.obra).filter(|i| entradas.get(*i).is_some_and(Option::is_some)).collect();
            v.sort_by_cached_key(|&i| (orden(&refs[i], idioma == "en"), i));
            v.dedup();
            motor.citation(CitationRequest::new(v.iter().filter_map(|&i| Some(CitationItem::new(entradas[i].as_ref()?, None, None, true, None))).collect(), &self.csl, locale.clone(), &idiomas, None));
            pedidas = 1;
            paginadas.push(false);
        }
        // sin nadie que la firme, dentro de la frase saldría solo «(2005)»: se pide entera y se escribe «Título (2005)»
        let anonima = |x: &Citada| !self.numerico() && !self.de_notas() && refs.get(x.obra).is_some_and(|r| r.firma().trim().is_empty());
        for c in citas {
            let mut c: Vec<&Citada> = c.iter().collect();
            if self.es_apa() {
                c.sort_by_cached_key(|x| refs.get(x.obra).map(|r| orden(r, idioma == "en")));
            }
            let items: Vec<_> = c
                .iter()
                .filter_map(|x| {
                    let e = entradas.get(x.obra)?.as_ref()?;
                    let donde = (!x.pagina.is_empty()).then(|| SpecificLocator(x.parte.unwrap_or(Locator::Page), LocatorPayload::Str(&x.pagina)));
                    let como = if x.en_la_frase && !anonima(x) { Some(CitePurpose::Prose) } else if x.solo_anio { Some(CitePurpose::Year) } else { None };
                    Some(CitationItem::new(e, donde, None, false, como))
                })
                .collect();
            if items.len() == c.len() && !c.is_empty() {
                let con_pagina = c.iter().any(|x| !x.pagina.is_empty());
                let csl = self.con_pagina.as_deref().filter(|_| con_pagina).unwrap_or(&self.csl);
                motor.citation(CitationRequest::new(items, csl, locale.clone(), &idiomas, None));
                paginadas.push(con_pagina);
                hechas.push(Ok(pedidas));
                pedidas += 1;
            } else {
                sueltas.extend(c.iter().map(|x| x.obra));
                let t = c.iter().filter_map(|x| refs.get(x.obra)).map(|r| formatos::cita_corta(r).trim_matches(['(', ')']).to_string()).collect::<Vec<_>>().join("; ");
                hechas.push(Err(vec![Trozo { texto: format!("({t})"), ..Default::default() }]));
            }
        }
        let hecho = motor.finish(BibliographyRequest { style: &self.csl, locale, locale_files: &idiomas });
        let mut salidas: Vec<Vec<Trozo>> = hecho.citations.iter().zip(paginadas).map(|(c, p)| self.separar(trozos(&c.citation.0), p)).collect();
        salidas.iter_mut().flatten().for_each(|x| x.texto = sin_falsos(std::mem::take(&mut x.texto)));
        let citas = hechas
            .into_iter()
            .zip(citas)
            .map(|(h, c)| {
                let mut v = h.map_or_else(|t| t, |i| salidas.get(i).cloned().unwrap_or_default());
                if let (true, [Citada { en_la_frase: true, obra, .. }], Some(x)) = (self.es_apa(), c.as_slice(), v.first_mut()) {
                    x.texto = arreglos::en_la_frase(&x.texto, &refs[*obra], idioma == "en");
                }
                if let [x] = c.as_slice() {
                    if anonima(x) && !x.solo_anio {
                        arreglos::con_titulo(&mut v, &refs[x.obra], x.en_la_frase);
                    }
                }
                if idioma != "en" {
                    c.iter().for_each(|x| partes::en_espanol(&mut v, x));
                }
                for r in c.iter().filter_map(|x| refs.get(x.obra)) {
                    if self.de_notas() && r.es_parte() {
                        arreglos::sin_repetir(&mut v, r.revista.trim());
                    }
                    for x in &mut v {
                        x.texto = arreglos::con_original(std::mem::take(&mut x.texto), r, idioma == "en");
                        if self.id == "apa-y" && idioma != "en" {
                            x.texto = arreglos::con_y(std::mem::take(&mut x.texto), r);
                        }
                    }
                }
                v
            })
            .collect();
        let mut escritas: Vec<(usize, (String, String))> = vec![];
        for item in hecho.bibliography.into_iter().flat_map(|b| b.items) {
            let i: usize = item.key[1..].parse().unwrap_or(0);
            let mut v = item.first_field.as_ref().map(|p| trozos(std::slice::from_ref(p))).unwrap_or_default();
            if !v.is_empty() {
                v.push(Trozo { texto: " ".into(), ..Default::default() });
            }
            v.extend(trozos(&item.content.0));
            let con_anio = |t: String| arreglos::con_anio(t, refs[i].anio, letras.get(i).and_then(Option::as_deref));
            let con_anio = |t: String| sin_falsos(arreglos::con_original(con_anio(t), &refs[i], idioma == "en"));
            escritas.push((i, (con_anio(limpiar(&plano(&v), &refs[i], &self.id, idioma == "en", false)), con_anio(limpiar(&en_html(&v), &refs[i], &self.id, idioma == "en", true)))));
        }
        if self.es_apa() {
            // la lista en APA la escribe `formatos`; de aquí solo se toma la letra que distingue dos obras del mismo año
            let letra = regex::Regex::new(r"\((\d{4}|s\. f\.|n\.d\.|en prensa|in press)-?([a-z])\)").expect("expresión fija");
            for (i, x) in &mut escritas {
                let l = letra.captures(&x.0).map(|m| m[2].to_string()).unwrap_or_default();
                *x = formatos::apa_con(&refs[*i], idioma == "en", self.id == "apa-y" && idioma != "en", &l);
            }
            // «Sutin, Luchetti… Sesker» va antes que «Sutin, Luchetti… Terracciano» aunque sea de otro año; a igual firma y
            // año, por la letra que ya llevan
            escritas.sort_by_cached_key(|(i, x)| (arreglos::orden_apa(&refs[*i], idioma == "en"), letra.captures(&x.0).map(|m| m[2].to_string())));
        }
        let mut lista: Vec<(String, String)> = escritas.iter().map(|x| x.1.clone()).collect();
        sueltas.sort();
        sueltas.dedup();
        lista.extend(sueltas.iter().filter(|i| !escritas.iter().any(|e| e.0 == **i)).filter_map(|i| refs.get(*i)).map(|r| formatos::apa_en(r, idioma == "en")));
        (Escrito { citas, lista }, otras)
    }
}

/// Recorre lo escrito por el estilo. No se usa la salida HTML de `hayagriva` porque no escapa los textos.
fn trozos(partes: &[ElemChild]) -> Vec<Trozo> {
    let mut v: Vec<Trozo> = vec![];
    for p in partes {
        match p {
            ElemChild::Text(x) | ElemChild::Link { text: x, .. } => {
                let f = &x.formatting;
                v.push(Trozo { texto: a_la_vista(&x.text), cursiva: f.font_style != FontStyle::Normal, negrita: f.font_weight == FontWeight::Bold, volada: f.vertical_align == VerticalAlign::Sup });
            }
            ElemChild::Elem(e) => {
                // lo que va en su propia columna o línea (AAA) no se pega a lo de antes
                if e.display.is_some() && v.last().is_some_and(|x| !x.texto.ends_with(char::is_whitespace)) {
                    v.push(Trozo { texto: " ".into(), ..Default::default() });
                }
                v.extend(trozos(&e.children.0));
            }
            ElemChild::Markup(m) => v.push(Trozo { texto: a_la_vista(m), ..Default::default() }),
            ElemChild::Transparent { .. } => {}
        }
    }
    v
}

#[cfg(test)]
mod pruebas;
#[cfg(test)]
mod pruebas_parentesis;
#[cfg(test)]
mod pruebas_traduccion;
#[cfg(test)]
mod pruebas_firmas;
#[cfg(test)]
mod pruebas_nombres;
