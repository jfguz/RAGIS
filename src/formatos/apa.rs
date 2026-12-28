//! Referencias y citas en APA 7.
use super::personas::{es_sufijo, PARTICULAS};
use super::*;

// ---------- APA 7 ----------
/// Apellido para la cita en el texto: «Soler, María» → Soler; «Brandon Alexander» → Alexander; una institución, entera.
pub fn apellido_cita(a: &str) -> String {
    let a = a.trim();
    if es_institucion(a) {
        return sin_marca(a);
    }
    let entero = if a.contains(',') { a.to_string() } else { invertir_nombre(a) };
    entero.split_once(',').map_or(entero.as_str(), |x| x.0).trim().to_string()
}

/// Un DOI puede llevar «#» o «?», que en una dirección quieren decir otra cosa y dejan el enlace en otro sitio.
pub fn enlace_doi(doi: &str) -> String {
    format!("https://doi.org/{}", doi.replace('%', "%25").replace('#', "%23").replace('?', "%3F").replace(' ', "%20"))
}

/// «Soler, María José» → «Soler, M. J.»; «Ponce de León Chelle, Rodrigo Andrés» → «Ponce de León Chelle, R. A.»
pub(crate) fn autor_apa(a: &str) -> String {
    let a = a.trim();
    if es_institucion(a) {
        return sin_marca(a);
    }
    let entero = if a.contains(',') { a.to_string() } else { invertir_nombre(a) };
    let a = entero.as_str();
    // «King, Jr., Martin Luther» (BibTeX) o «King, Martin Luther, Jr.» → «King, M. L., Jr.»
    let trozos: Vec<&str> = a.split(',').map(str::trim).collect();
    let (a, sufijo) = match trozos.as_slice() {
        [ap, suf, no] if es_sufijo(suf) => (format!("{ap}, {no}"), Some(*suf)),
        [ap, no, suf] if es_sufijo(suf) => (format!("{ap}, {no}"), Some(*suf)),
        _ => (a.to_string(), None),
    };
    let a = a.as_str();
    let (mut apellido, mut nombres) = a.split_once(',').map_or((a.to_string(), String::new()), |(ap, no)| (ap.trim().to_string(), no.trim().to_string()));
    // «Beethoven, Ludwig van» → «van Beethoven, Ludwig»: las partículas finales van con el apellido
    let mut palabras: Vec<&str> = nombres.split_whitespace().collect();
    let mut delante = vec![];
    while palabras.len() > 1 && PARTICULAS.contains(palabras.last().unwrap_or(&"")) {
        delante.insert(0, palabras.pop().unwrap_or_default());
    }
    if !delante.is_empty() {
        apellido = format!("{} {apellido}", delante.join(" "));
        nombres = palabras.join(" ");
    }
    let iniciales: Vec<String> = nombres
        .split_whitespace()
        .filter(|n| !PARTICULAS.contains(n)) // «María del Carmen» → M. C.
        .map(|n| {
            n.split('-').filter_map(|p| p.chars().next()).map(|c| format!("{}.", c.to_uppercase())).collect::<Vec<_>>().join("-")
        })
        .filter(|x| !x.is_empty())
        .collect();
    let sufijo = sufijo
        .map(|x| if matches!(x.to_lowercase().as_str(), "jr" | "sr") { format!(", {x}.") } else { format!(", {x}") })
        .unwrap_or_default();
    if iniciales.is_empty() {
        format!("{apellido}{sufijo}")
    } else {
        format!("{apellido}, {}{sufijo}", iniciales.join(" "))
    }
}

pub(super) fn autores_apa(autores: &str, con_y: bool) -> String {
    let lista: Vec<String> = autores.split(';').map(str::trim).filter(|a| !a.is_empty()).map(autor_apa).collect();
    match lista.len() {
        0 => String::new(),
        1 => lista[0].clone(),
        // en español, «y» y sin coma delante
        n if n <= 20 && con_y => format!("{} {} {}", lista[..n - 1].join(", "), y_ante(&lista[n - 1]), lista[n - 1]),
        2 => format!("{}, & {}", lista[0], lista[1]),
        n if n <= 20 => format!("{}, & {}", lista[..n - 1].join(", "), lista[n - 1]),
        n => format!("{}, . . . {}", lista[..19].join(", "), lista[n - 1]),
    }
}

/// «Vega e Ibarra», pero «Vega y Hierro».
pub fn y_ante(nombre: &str) -> &'static str {
    let n = texto::normalizar(nombre);
    // «Ybarra» suena igual que «Ibarra»; «Yuste», no
    let como_i = n.strip_prefix('y').is_some_and(|x| x.starts_with(|c: char| c.is_alphabetic() && !"aeiou".contains(c)));
    if como_i || (n.starts_with('i') || n.starts_with("hi")) && !["ia", "ie", "io", "hia", "hie", "hio"].iter().any(|d| n.starts_with(d)) { "e" } else { "y" }
}

/// Referencia APA 7 (texto plano y HTML con cursivas).
pub fn apa(r: &Referencia) -> (String, String) {
    apa_en(r, false)
}

/// «Batthyány, Alexander; Russo-Netzer, Pninit» → «A. Batthyány & P. Russo-Netzer»: así van los editores detrás de «En».
fn editores_apa(editores: &str, con_y: bool) -> String {
    let v: Vec<String> = editores.split(';').map(str::trim).filter(|a| !a.is_empty()).map(|a| {
        let x = autor_apa(a);
        match x.split_once(", ") {
            Some((ap, resto)) if !es_institucion(a) => match resto.split_once(", ") {
                Some((ini, sufijo)) => format!("{ini} {ap}, {sufijo}"),
                None => format!("{resto} {ap}"),
            },
            _ => x,
        }
    }).collect();
    match v.as_slice() {
        [] => String::new(),
        [a] => a.clone(),
        [antes @ .., z] if con_y => format!("{} {} {z}", antes.join(", "), y_ante(z)),
        [a, b] => format!("{a} & {b}"),
        [antes @ .., z] => format!("{}, & {z}", antes.join(", ")),
    }
}

/// «(Ed.)» o «(Eds.)»
fn marca_de_editor(editores: &str) -> &'static str {
    if editores.split(';').filter(|a| !a.trim().is_empty()).count() > 1 { "(Eds.)" } else { "(Ed.)" }
}

/// «C. Fernández, Trad.», «A. Uno & B. Dos, Trads.» y, si es la misma persona, «J. Strachey, Ed. y Trad.» (APA 7, 10.2)
fn otros_papeles(r: &Referencia, en: bool, con_y: bool) -> Vec<String> {
    let varios = |t: &str| t.split(';').filter(|a| !a.trim().is_empty()).count() > 1;
    let (ed, trad) = (r.libro.editores.trim(), r.libro.traductores.trim());
    // los editores de un capítulo van delante del libro, y los de un libro sin autores lo firman
    let ed = if r.tipo != "book" || r.autores.trim().is_empty() { "" } else { ed };
    let (e, t) = (if varios(ed) { "Eds." } else { "Ed." }, match (en, varios(trad)) {
        (true, _) => "Trans.",
        (_, true) => "Trads.",
        _ => "Trad.",
    });
    if !ed.is_empty() && ed == trad {
        return vec![format!("{}, {e} {} {t}", editores_apa(ed, con_y), if en { "&" } else { "y" })];
    }
    [(ed, e), (trad, t)].into_iter().filter(|x| !x.0.is_empty()).map(|(q, m)| format!("{}, {m}", editores_apa(q, con_y))).collect()
}

/// La misma, con las palabras del manual en inglés si `en`.
pub fn apa_en(r: &Referencia, en: bool) -> (String, String) {
    apa_con(r, en, false, "")
}

/// La letra de cada obra de una lista: las de las mismas personas y del mismo año llevan «a», «b»… por orden de título
/// (APA 7, 8.19 y 9.47). Vacía si no hace falta. Las que no firma nadie ya se distinguen por el título.
pub fn letras(refs: &[Referencia], en: bool) -> Vec<String> {
    let mut iguales: std::collections::BTreeMap<(String, String), Vec<usize>> = Default::default();
    for (i, r) in refs.iter().enumerate().filter(|(_, r)| !r.firma().trim().is_empty()) {
        iguales.entry((texto::normalizar(&autores_apa(r.firma(), false)), r.fecha(en))).or_default().push(i);
    }
    let mut v = vec![String::new(); refs.len()];
    for mut g in iguales.into_values().filter(|g| g.len() > 1) {
        g.sort_by_cached_key(|&i| (crate::estilos::por_titulo(&refs[i].titulo, en), i));
        g.iter().enumerate().for_each(|(n, &i)| v[i] = super::sufijo_clave(n));
    }
    v
}

/// «2020» y «b» → «2020b»; sin año, con guion: «s. f.-b», «en prensa-b».
fn con_letra(fecha: String, letra: &str) -> String {
    let guion = if letra.is_empty() || fecha.ends_with(|c: char| c.is_ascii_digit()) { "" } else { "-" };
    format!("{fecha}{guion}{letra}")
}

pub struct EnLista {
    pub texto: String,
    pub html: String,
    pub cita: String,
    /// «2020b», «en prensa», «1946/2015»
    pub anio: String,
}

/// Una lista en APA 7 con las letras que hagan falta, en el orden en que viene.
pub fn lista_apa(refs: &[Referencia], en: bool) -> Vec<EnLista> {
    refs.iter().zip(letras(refs, en)).map(|(r, l)| { let (texto, html) = apa_con(r, en, false, &l); EnLista { texto, html, cita: cita_con(r, en, &l), anio: con_letra(r.anio_de_cita(en), &l) } }).collect()
}

/// Y, si `con_y`, con «y» entre los nombres, como la edición en español del manual. `letra`: la que la distingue de otra igual.
pub fn apa_con(r: &Referencia, en: bool, con_y: bool, letra: &str) -> (String, String) {
    let mut autores = autores_apa(r.firma(), con_y);
    if !autores.is_empty() && r.autores.trim().is_empty() {
        autores.push_str(&format!(" {}", marca_de_editor(&r.libro.editores)));
    }
    if !autores.is_empty() && !autores.ends_with('.') {
        autores.push('.'); // autor institucional o de un solo nombre: «World Health Organization. (2021).»
    }
    let anio = con_letra(r.fecha(en), letra);
    let titulo = r.titulo.trim().trim_end_matches('.');
    let doi = if r.doi.is_empty() { String::new() } else { format!(" {}", enlace_doi(&r.doi)) };
    // sin DOI, la dirección donde está, si la hay
    let otra = if r.doi.is_empty() { crate::identificar::direccion(&r.otro_id) } else { None };
    let suelta = sueltas::suelta(r);
    let paginas = if r.es_parte() { r.paginas.replace("--", "–").replace('-', "–") } else { sueltas::paginas_apa(&r.paginas, en) };
    let entera = suelta || matches!(r.tipo.as_str(), "book" | "thesis" | "report");
    // lo que va entre paréntesis detrás del título del libro: «(2.ª ed., Vol. 3, pp. 12–34)»
    let mut datos = vec![edicion(&r.libro.edicion, en)];
    match r.tipo.as_str() {
        "book" | "chapter" if !r.volumen.is_empty() => datos.push(format!("Vol. {}", r.volumen.trim())),
        // «(Informe técnico N.º 12)» (APA 7, 10.4)
        "report" if !r.numero.is_empty() => datos.push(format!("{} {} {}", r.libro.genero.trim(), if en { "No." } else { "N.º" }, r.numero.trim()).trim().to_string()),
        _ => {}
    }
    if r.es_parte() && !paginas.is_empty() {
        datos.push(format!("{} {paginas}", if paginas.contains(['–', ',']) { "pp." } else { "p." }));
    }
    datos.retain(|x| !x.is_empty());
    let mut datos = datos.join(", ");
    let mut papeles = otros_papeles(r, en, con_y).join("; ");
    if entera && !papeles.is_empty() {
        // «(H. Weaver, Trad.; 2.ª ed.)»
        datos = [std::mem::take(&mut papeles), datos].into_iter().filter(|x| !x.is_empty()).collect::<Vec<_>>().join("; ");
    }
    let datos = if datos.is_empty() { String::new() } else { format!(" ({datos})") };
    // tesis: «Título [Tesis de doctorado, Universidad]. Repositorio.» o, si no está en ninguno, «Título [Tesis de doctorado no
    // publicada]. Universidad.» (APA 7, 10.6)
    let clase = if r.tipo == "thesis" { genero(&r.libro.genero, en) } else { String::new() };
    let sin_publicar = clase.contains("no publicada") || clase.starts_with("Unpublished");
    let tras = match r.tipo.as_str() {
        "thesis" if sin_publicar => format!("{datos} [{clase}]"),
        "thesis" => format!("{datos} [{clase}{}{}]", if r.revista.is_empty() { "" } else { ", " }, r.revista.trim()),
        "report" if r.numero.is_empty() && !r.libro.genero.trim().is_empty() => format!("{datos} [{}]", r.libro.genero.trim()),
        "book" | "report" => datos.clone(),
        _ if !papeles.is_empty() => format!(" ({papeles})"),
        _ => String::new(),
    };
    let punto = if tras.is_empty() && titulo.ends_with(['?', '!']) { "" } else { "." };
    // el título del libro, de la tesis, del informe o de la página web va en cursiva
    let titulo_html = if entera { format!("<i>{}</i>", esc(titulo)) } else { esc(titulo) };
    let armar = |autores: &str, titulo: &str, tras: &str| {
        if autores.is_empty() { format!("{titulo}{tras}{punto} ({anio}).") } else { format!("{autores} ({anio}). {titulo}{tras}{punto}") }
    };
    let (mut plano, mut html) = (armar(&autores, titulo, &tras), armar(&esc(&autores), &titulo_html, &esc(&tras)));
    // la editorial no se repite si es quien firma (APA 7, 9.29)
    let casa = if suelta { repositorio(r).unwrap_or(r.revista.trim()) } else if sin_publicar { r.revista.trim() } else { r.casa() };
    let casa = Some(casa.trim_end_matches('.')).filter(|c| !c.is_empty() && !es_quien_firma(c, r)).map(|c| format!(" {c}.")).unwrap_or_default();
    if entera {
        plano.push_str(&casa);
        html.push_str(&esc(&casa));
    } else if r.es_parte() {
        // capítulo o ponencia: «En A. Uno & B. Dos (Eds.), Título del libro (pp. 12–34). Editorial.»
        if !r.revista.is_empty() {
            let editores = editores_apa(&r.libro.editores, con_y);
            let quienes = if editores.is_empty() { String::new() } else { format!("{editores} {}, ", marca_de_editor(&r.libro.editores)) };
            let en_ = if en { "In" } else { "En" };
            plano.push_str(&format!(" {en_} {quienes}{}{datos}.", r.revista));
            html.push_str(&format!(" {en_} {}<i>{}</i>{}.", esc(&quienes), esc(&r.revista), esc(&datos)));
        }
        plano.push_str(&casa);
        html.push_str(&esc(&casa));
    } else if !r.revista.is_empty() {
        let mut fuente = r.revista.clone();
        let mut fuente_html = format!("<i>{}</i>", esc(&r.revista));
        if !r.volumen.is_empty() {
            fuente.push_str(&format!(", {}", r.volumen));
            fuente_html.push_str(&format!(", <i>{}</i>", esc(&r.volumen)));
        }
        if !r.numero.is_empty() {
            let sep = if r.volumen.is_empty() { ", " } else { "" };
            fuente.push_str(&format!("{sep}({})", r.numero));
            fuente_html.push_str(&format!("{sep}({})", esc(&r.numero)));
        }
        if !paginas.is_empty() {
            fuente.push_str(&format!(", {paginas}"));
            fuente_html.push_str(&format!(", {}", esc(&paginas)));
        }
        plano.push_str(&format!(" {fuente}."));
        html.push_str(&format!(" {fuente_html}."));
    }
    plano.push_str(&doi);
    if !doi.is_empty() {
        html.push_str(&format!(" <a href=\"{0}\">{0}</a>", esc(&enlace_doi(&r.doi))));
    }
    if let Some(u) = otra {
        plano.push_str(&format!(" {u}"));
        html.push_str(&format!(" <a href=\"{0}\">{0}</a>", esc(&u)));
    }
    if let Some(o) = r.original_en(en) {
        let nota = if en { format!(" (Original work published {o})") } else { format!(" (Obra original publicada {}{o})", if o.starts_with(|c: char| c.is_ascii_digit()) { "en " } else { "" }) };
        plano.push_str(&nota);
        html.push_str(&esc(&nota));
    }
    (plano, html)
}

/// Las citas de una lista de estudios, sin paréntesis y sin que dos se llamen igual (APA 7, 8.19 y 8.20): con la inicial si son
/// dos personas con el mismo apellido («J. Lee, 2021») y, si no, con una letra por orden de título («Lee, 2021a»).
pub fn citas_distintas(refs: &[Referencia]) -> Vec<String> {
    let mut v: Vec<String> = refs.iter().map(|r| cita_corta(r).trim_matches(['(', ')']).to_string()).collect();
    let iguales = |v: &[String]| {
        let mut m: std::collections::BTreeMap<String, Vec<usize>> = Default::default();
        v.iter().enumerate().for_each(|(i, c)| m.entry(c.clone()).or_default().push(i));
        m.into_values().filter(|g| g.len() > 1).collect::<Vec<_>>()
    };
    for g in iguales(&v) {
        let ini: Vec<Option<char>> = g.iter().map(|&i| refs[i].firma().split(';').next()?.split_once(',')?.1.trim().chars().next()).collect();
        if ini.iter().all(Option::is_some) && ini.iter().any(|x| *x != ini[0]) {
            for (&i, c) in g.iter().zip(ini.iter().flatten()) {
                v[i] = format!("{}. {}", c.to_uppercase(), v[i]);
            }
        }
    }
    for mut g in iguales(&v) {
        g.sort_by_key(|&i| (crate::texto::normalizar(&refs[i].titulo), i));
        for (n, &i) in g.iter().enumerate() {
            v[i].push_str(&format!("{}{}", if refs[i].anio.is_none() { "-" } else { "" }, super::sufijo_clave(n)));
        }
    }
    v
}

/// Cita en el texto: (Soler et al., 2025), (Soler & Ponce, 2025)
pub fn cita_corta(r: &Referencia) -> String {
    cita_con(r, false, "")
}

pub fn cita_con(r: &Referencia, en: bool, letra: &str) -> String {
    // «Brandon Alexander» (sin coma) → Alexander; una institución, entera
    let ap: Vec<String> = r.firma().split(';').map(str::trim).filter(|a| !a.is_empty()).map(apellido_cita).collect();
    let anio = con_letra(r.anio_de_cita(en), letra);
    match ap.len() {
        0 => {
            // sin autor: las primeras palabras del título entre comillas (APA 7, 8.14)
            let palabras: Vec<&str> = r.titulo.split_whitespace().collect();
            let corto = palabras.iter().take(4).copied().collect::<Vec<_>>().join(" ");
            let corto = corto.trim_end_matches([',', '.', ':', ';']);
            format!("(“{corto}{}”, {anio})", if palabras.len() > 4 { "…" } else { "" })
        }
        1 => format!("({}, {anio})", ap[0]),
        2 => format!("({} & {}, {anio})", ap[0], ap[1]),
        _ => format!("({} et al., {anio})", ap[0]),
    }
}
