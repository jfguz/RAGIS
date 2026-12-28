//! De lo que declara una página a una referencia: texto llano, nombres en su orden, un año posible y un identificador. Lo que
//! viene de una página son datos, nunca órdenes, y se guarda sin etiquetas ni caracteres invisibles.
use crate::biblioteca::{self, Resultado};
use crate::formatos::{self, Referencia, PREPRINT, WEB};
use crate::identificar;
use crate::literatura::{fusion, xml, Ids};
use crate::texto;
use crate::util::Res;
use regex::Regex;
use rusqlite::{params, Connection};
use serde::Deserialize;
use std::sync::LazyLock;

/// Lo que la extensión leyó, tal como venía.
#[derive(Deserialize, Default, Clone, Debug)]
#[serde(default)]
pub struct Vista {
    pub titulo: String,
    pub autores: Vec<String>,
    pub editores: Vec<String>,
    /// «2021/03/04», «Mar 2021», «2021».
    pub fecha: String,
    pub doi: String,
    /// `texto`: el DOI se vio escrito en la página y puede ser de otra obra.
    pub doi_de: String,
    pub revista: String,
    pub resumen: String,
    pub volumen: String,
    pub numero: String,
    pub paginas: String,
    pub tipo: String,
    pub editorial: String,
    pub idioma: String,
    pub pmid: String,
    pub pmcid: String,
    pub arxiv: String,
    pub isbn: String,
    pub url: String,
    /// El PDF que la propia página enlaza.
    pub pdf_url: String,
}

/// Texto llano: sin etiquetas (también las que llegan escritas como «&lt;i&gt;»), sin caracteres invisibles ni de cambio de
/// dirección, con espacios simples y sin pasarse de `max` caracteres. «p < .05» se queda.
pub fn llano(t: &str, max: usize) -> String {
    static ETIQUETA: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"(?s)<!--.*?-->|<(?:script|style)\b[^>]*>.*?</(?:script|style)\s*>|</?[A-Za-z!?][^<>]*>").expect("patrón"));
    let mut s: String = t.chars().take(max * 4).collect();
    for _ in 0..3 {
        let antes = s.clone();
        s = xml::decodificar(&s);
        // «</i>» no separa palabras; «<br>» y «</p>», sí
        s = ETIQUETA.replace_all(&s, |c: &regex::Captures| if c[0].len() > 5 && !c[0].starts_with("</s") || c[0].starts_with("<br") || c[0].starts_with("</p") { " " } else { "" }).into_owned();
        if s == antes {
            break;
        }
    }
    let invisible = |c: char| matches!(c, '\u{200b}'..='\u{200f}' | '\u{202a}'..='\u{202e}' | '\u{2060}'..='\u{2069}' | '\u{feff}' | '\u{ad}');
    let s: String = s.chars().filter(|c| !invisible(*c)).map(|c| if c.is_control() { ' ' } else { c }).collect();
    s.split_whitespace().collect::<Vec<_>>().join(" ").chars().take(max).collect()
}

/// Un nombre con su apellido delante. En español hay dos apellidos y nadie dice dónde empiezan: «Juan Carlos Pérez García».
fn nombre(n: &str, idioma: &str) -> String {
    let n = llano(n, 200);
    // llamadas a la afiliación («Pérez1,2*»), correos y direcciones de ORCID no son nombre
    let n = n.trim_end_matches(|c: char| c.is_ascii_digit() || " ,;*†‡§.".contains(c) && !n.ends_with(['.', ','])).trim_start_matches([',', ';', ' ']).trim();
    if !n.contains(char::is_alphabetic) || n.contains('@') || n.contains("://") {
        return String::new();
    }
    let n = if n.chars().any(char::is_lowercase) || formatos::es_institucion(n) { n.to_string() } else { con_minusculas(n) };
    if n.contains(',') || formatos::es_institucion(&n) {
        return formatos::persona(&n);
    }
    // «De Juanas» y «de la Luz» cuentan como un solo nombre; en minúscula puede ser de pila («Juan de Dios Pérez»)
    let (mut p, mut suelto, mut en_minuscula): (Vec<String>, String, bool) = (vec![], String::new(), false);
    for w in n.split(' ') {
        if !p.is_empty() && matches!(w.to_lowercase().as_str(), "de" | "del" | "la" | "las" | "los") {
            en_minuscula |= suelto.is_empty() && w.starts_with(char::is_lowercase);
            suelto += w;
            suelto.push(' ');
        } else {
            p.push(std::mem::take(&mut suelto) + w);
        }
    }
    let entero = |w: &String| w.rsplit(' ').next().is_some_and(|w| w.chars().filter(|c| c.is_alphabetic()).count() > 2 && w.starts_with(char::is_uppercase));
    if idioma.starts_with("es") && suelto.is_empty() && (p.len() == 4 || p.len() == 3 && !en_minuscula) && p.iter().all(entero) {
        let de_pila = if p.len() == 4 || crate::codigos::nombres::es_de_pila(&p[1]) { 2 } else { 1 };
        return format!("{}, {}", p[de_pila..].join(" "), p[..de_pila].join(" "));
    }
    formatos::invertir_nombre(&n)
}

/// «PÉREZ-GARCÍA, JUAN DE LA CRUZ» → «Pérez-García, Juan de la Cruz»; «SMITH JA» conserva sus iniciales.
fn con_minusculas(n: &str) -> String {
    let mut v = vec![];
    for w in n.split(' ') {
        let bajo = w.to_lowercase();
        let solo_iniciales = w.chars().filter(|c| c.is_alphabetic()).count() <= 2 && !matches!(bajo.as_str(), "de" | "la" | "da" | "do" | "di" | "du" | "y" | "e" | "le");
        if solo_iniciales || w.contains('.') {
            v.push(w.to_string());
        } else if matches!(bajo.as_str(), "de" | "la" | "del" | "las" | "los" | "da" | "do" | "das" | "dos" | "di" | "du" | "y" | "e" | "van" | "von") && !v.is_empty() {
            v.push(bajo);
        } else {
            let mut arriba = true;
            v.push(bajo.chars().map(|c| { let x = if arriba { c.to_uppercase().next().unwrap_or(c) } else { c }; arriba = !c.is_alphabetic(); x }).collect());
        }
    }
    v.join(" ")
}

/// Todos los nombres, en su orden y sin repetir. Una sola casilla puede traerlos juntos.
fn nombres(v: &[String], idioma: &str) -> String {
    let mut sal: Vec<String> = vec![];
    let juntos = |x: &String| -> Vec<String> {
        if x.contains(';') {
            return x.split(';').map(String::from).collect();
        }
        if v.len() == 1 && (x.matches(',').count() > 1 || x.contains(" and ") || x.contains(" y ") && x.contains(',')) {
            return formatos::personas_de_celda(&llano(x, 20_000)).split(';').map(String::from).collect();
        }
        vec![x.clone()]
    };
    for n in v.iter().take(3000).flat_map(juntos).map(|x| nombre(&x, idioma)).filter(|x| !x.is_empty()) {
        if !sal.contains(&n) {
            sal.push(n);
        }
    }
    sal.join("; ")
}

fn anio(fecha: &str) -> Option<i64> {
    let tope: i64 = crate::util::fecha(crate::util::ahora())[..4].parse().unwrap_or(2026) + 1;
    texto::primer_anio(fecha).filter(|a| *a <= tope)
}

fn doi(t: &str) -> String {
    let d = texto::limpiar_doi(&llano(t, 300));
    if crate::literatura::verificar::forma_de_doi(&d) { d } else { String::new() }
}

impl Vista {
    pub fn ids(&self) -> Ids {
        let cifras = |t: &str| t.chars().filter(char::is_ascii_digit).take(12).collect::<String>();
        let pmc = cifras(&self.pmcid);
        Ids { doi: doi(&self.doi), pmid: cifras(&self.pmid), pmcid: if pmc.is_empty() { pmc } else { format!("PMC{pmc}") }, arxiv: fusion::norm_arxiv(&llano(&self.arxiv, 40)), isbn: identificar::isbn_en(&llano(&self.isbn, 60)).unwrap_or_default(), ..Default::default() }
    }

    pub fn referencia(&self) -> Referencia {
        let i = self.ids();
        let idioma = llano(&self.idioma, 10).to_lowercase();
        let suelta = match self.tipo.as_str() { "web" => WEB, "preprint" => PREPRINT, _ => "" };
        let candidatos = [
            if i.isbn.is_empty() || !matches!(self.tipo.as_str(), "book" | "chapter") { String::new() } else { format!("isbn:{}", i.isbn) },
            if i.pmid.is_empty() { String::new() } else { format!("pmid:{}", i.pmid) },
            i.pmcid.clone(),
            if i.arxiv.is_empty() { String::new() } else { format!("arxiv:{}", i.arxiv) },
            llano(&self.url, 600),
        ];
        limpia(&Referencia {
            titulo: self.titulo.clone(),
            autores: nombres(&self.autores, &idioma),
            anio: anio(&self.fecha),
            otro_id: identificar::elegir(&i.doi, &candidatos),
            doi: i.doi,
            revista: self.revista.clone(),
            resumen: self.resumen.clone(),
            volumen: self.volumen.clone(),
            numero: self.numero.clone(),
            paginas: self.paginas.clone(),
            tipo: self.tipo.clone(),
            libro: formatos::Libro { genero: suelta.into(), editorial: self.editorial.clone(), editores: nombres(&self.editores, &idioma), isbn: i.isbn, ..Default::default() },
            ..Default::default()
        })
    }
}

/// Lo que se va a guardar, venga de la página o de lo que la persona escribió en la extensión.
pub fn limpia(r: &Referencia) -> Referencia {
    let l = &r.libro;
    // sin los nombres de campo que ponen algunas páginas («Vol. 12», «Núm. 3», «pp. 1-9»)
    let suelto = |t: &str| llano(t, 60).trim_start_matches(|c: char| c.is_alphabetic() || c == '.' || c == ' ' || c == 'º').to_string();
    let campo = |t: &str| { let s = suelto(t); if s.is_empty() { llano(t, 60) } else { s } };
    let paginas = llano(&r.paginas, 60);
    Referencia {
        titulo: llano(&r.titulo, 1000),
        autores: r.autores.split(';').map(|a| llano(a, 200)).filter(|a| !a.is_empty()).collect::<Vec<_>>().join("; "),
        anio: r.anio.filter(|a| (1000..=2100).contains(a)),
        doi: doi(&r.doi),
        revista: llano(&r.revista, 400),
        resumen: llano(&r.resumen, 12_000),
        volumen: campo(&r.volumen),
        numero: campo(&r.numero),
        paginas: paginas.trim_start_matches("pp.").trim_start_matches("p.").trim().to_string(),
        tipo: biblioteca::clase_valida(&r.tipo),
        otro_id: identificar::leer(&llano(&r.otro_id, 620)).unwrap_or_default(),
        libro: formatos::Libro { genero: llano(&l.genero, 100), editorial: llano(&l.editorial, 300), editores: l.editores.split(';').map(|a| llano(a, 200)).filter(|a| !a.is_empty()).collect::<Vec<_>>().join("; "), isbn: identificar::isbn(&l.isbn).unwrap_or_default(), ..Default::default() },
        ..Default::default()
    }
}

/// Los apellidos de una lista de autores, para compararla con otra.
fn apellidos(a: &str) -> Vec<String> {
    a.split(';').map(|x| fusion::norm_titulo(x.split(',').next().unwrap_or(""))).filter(|x| !x.is_empty()).collect()
}

/// Junta lo de la página con lo del registro, que es de la misma obra. Manda la página, que es lo que la persona está viendo;
/// el registro pone lo que falta y separa mejor los nombres de los apellidos.
pub fn completar(mia: &Referencia, oficial: &Referencia) -> Referencia {
    let o = |a: &str, b: &str| if a.trim().is_empty() { b.trim().to_string() } else { a.to_string() };
    let (ma, oa) = (apellidos(&mia.autores), apellidos(&oficial.autores));
    // los mismos autores: cada apellido del registro está en el nombre de la página, en su orden
    let mios: Vec<String> = mia.autores.split(';').map(|a| format!(" {} ", fusion::norm_titulo(a))).collect();
    let mismos = !oa.is_empty() && oa.len() >= ma.len() && mios.iter().zip(&oa).all(|(m, x)| x.split(' ').all(|w| m.contains(&format!(" {w} "))));
    // un preprint sigue siéndolo aunque el registro lo junte con el artículo que salió después
    let suelta = mia.libro.genero == PREPRINT;
    let oficial = &if suelta { Referencia { revista: String::new(), volumen: String::new(), numero: String::new(), paginas: String::new(), tipo: String::new(), libro: Default::default(), ..oficial.clone() } } else { oficial.clone() };
    let gritado = |t: &str| t.chars().any(char::is_alphabetic) && !t.chars().any(char::is_lowercase);
    Referencia {
        titulo: if mia.titulo.is_empty() || (gritado(&mia.titulo) && !gritado(&oficial.titulo) && !oficial.titulo.is_empty()) { oficial.titulo.clone() } else { mia.titulo.clone() },
        autores: if ma.is_empty() || mismos { o(&oficial.autores, &mia.autores) } else { mia.autores.clone() },
        anio: mia.anio.or(oficial.anio),
        doi: o(&mia.doi, &oficial.doi),
        revista: o(&mia.revista, &oficial.revista),
        resumen: o(&mia.resumen, &oficial.resumen),
        volumen: o(&mia.volumen, &oficial.volumen),
        numero: o(&mia.numero, &oficial.numero),
        paginas: o(&mia.paginas, &oficial.paginas),
        tipo: if !suelta && (mia.tipo.is_empty() || mia.tipo == "article") { oficial.tipo.clone() } else { mia.tipo.clone() },
        otro_id: if mia.doi.is_empty() && oficial.doi.is_empty() { o(&mia.otro_id, &oficial.otro_id) } else { String::new() },
        libro: mia.libro.completado(&oficial.libro),
        ..mia.clone()
    }
}

/// Guarda la referencia con sus etiquetas y su nota. Si la obra ya estaba, solo se añade lo que le falte.
pub fn guardar(con: &Connection, lote: &mut biblioteca::Lote, r: &Referencia, etiquetas: &str, nota: &str) -> Res<Resultado> {
    let res = lote.guardar(con, r, "navegador")?;
    let (Resultado::Nuevo { id, .. } | Resultado::Completado { id, .. } | Resultado::Repetido { id, .. }) = &res;
    lo_tuyo(con, *id, etiquetas, nota)?;
    Ok(res)
}

pub fn lo_tuyo(con: &Connection, id: i64, etiquetas: &str, nota: &str) -> Res<()> {
    let (antes, notas): (String, String) = con.query_row("SELECT etiquetas, notas FROM documentos WHERE id=?", [id], |r| Ok((r.get(0)?, r.get(1)?)))?;
    let todas = biblioteca::normalizar_etiquetas(&format!("{antes},{}", llano(&etiquetas.replace(';', ","), 600)));
    let nota: String = nota.trim().chars().filter(|c| !c.is_control() || *c == '\n').take(20_000).collect();
    let junta = if nota.is_empty() || notas.contains(&nota) { notas.clone() } else { format!("{notas}\n\n{nota}").trim().to_string() };
    if todas != antes || junta != notas {
        con.execute("UPDATE documentos SET etiquetas=?, notas=?, modificado=? WHERE id=?", params![todas, junta, crate::util::ahora(), id])?;
    }
    Ok(())
}

#[cfg(test)]
mod pruebas {
    use super::*;

    #[test]
    fn texto_llano() {
        for (t, r) in [
            ("The <i>Homo</i> &amp; its <b>kin</b>", "The Homo & its kin"),
            ("&lt;script&gt;alert(1)&lt;/script&gt;Título", "Título"),
            ("<img src=x onerror=alert(1)>Uno<br>dos", "Uno dos"),
            ("Efecto con p < .05 y n > 30", "Efecto con p < .05 y n > 30"),
            ("CO<sub>2</sub> en\u{202e} la\u{200b} vejez\u{0}", "CO2 en la vejez"),
            ("  a\n\tb  ", "a b"),
        ] {
            assert_eq!(llano(t, 200), r, "{t}");
        }
        assert_eq!(llano(&"ñ".repeat(5000), 1000).chars().count(), 1000);
    }

    #[test]
    fn nombres_en_su_orden() {
        let v = |x: &[&str], i: &str| nombres(&x.iter().map(|s| s.to_string()).collect::<Vec<_>>(), i);
        assert_eq!(v(&["Pérez García, Juan", "Pérez García, Juan", "Ana María Soto Ruiz"], "es"), "Pérez García, Juan; Soto Ruiz, Ana María");
        assert_eq!(v(&["Juan Pérez García"], "es-AR"), "Pérez García, Juan");
        assert_eq!(v(&["María José García"], "es"), "García, María José");
        assert_eq!(v(&["Ángel De Juanas Oliva", "María de la Luz Soto Ruiz", "Juan de Dios Pérez"], "es"), "De Juanas Oliva, Ángel; Soto Ruiz, María de la Luz; Pérez, Juan de Dios");
        assert_eq!(v(&["Maria Aparecida Silva"], "pt"), "Silva, Maria Aparecida");
        assert_eq!(v(&["GONZÁLEZ-RUIZ, MARÍA DE LA LUZ", "SMITH JA"], "es"), "González-Ruiz, María de la Luz; Smith, J. A.");
        assert_eq!(v(&["Ana Soto1,2*", "https://orcid.org/0000-0001", "ana@ejemplo.org"], "es"), "Soto, Ana");
        assert_eq!(v(&["John Smith; Jane Doe"], "en"), "Smith, John; Doe, Jane");
        assert_eq!(v(&["World Health Organization"], "en"), "World Health Organization");
    }

    #[test]
    fn de_la_pagina_a_la_referencia() {
        let x = Vista { titulo: "Un <i>título</i>".into(), autores: vec!["Vera, Ana".into()], fecha: "2021/03/04".into(), doi: "https://doi.org/10.5555/ABC.1".into(), volumen: "Vol. 12".into(), numero: "Núm. 3".into(), paginas: "pp. 1-9".into(), ..Default::default() }.referencia();
        assert_eq!((x.titulo.as_str(), x.anio, x.doi.as_str(), x.volumen.as_str(), x.numero.as_str(), x.paginas.as_str(), x.tipo.as_str()), ("Un título", Some(2021), "10.5555/abc.1", "12", "3", "1-9", "article"));
        // sin DOI, la dirección; y nada que no sea de internet
        let web = |u: &str| Vista { titulo: "T".into(), url: u.into(), ..Default::default() }.referencia().otro_id;
        assert_eq!(web("https://revista.org/a/1"), "url:https://revista.org/a/1");
        assert_eq!(web("javascript:alert(1)"), "");
        assert_eq!(Vista { doi: "10.1/x".into(), fecha: "3021".into(), ..Default::default() }.referencia().anio, None);
    }

    #[test]
    fn el_registro_completa_y_no_pisa() {
        let r = |t: &str, a: &str, y: i64| Referencia { titulo: t.into(), autores: a.into(), anio: Some(y), tipo: "article".into(), ..Default::default() };
        let c = completar(&r("EL SENTIDO DE LA VIDA", "García, Juan Pérez", 2020), &Referencia { revista: "Revista".into(), volumen: "3".into(), ..r("El sentido de la vida", "Pérez García, Juan; Soto, Ana", 2019) });
        assert_eq!((c.titulo.as_str(), c.autores.as_str(), c.anio, c.revista.as_str(), c.volumen.as_str()), ("El sentido de la vida", "Pérez García, Juan; Soto, Ana", Some(2020), "Revista", "3"));
        let pre = Referencia { libro: formatos::Libro { genero: PREPRINT.into(), ..Default::default() }, revista: "arXiv".into(), ..r("T", "Vera, Ana", 2020) };
        let c = completar(&pre, &Referencia { revista: "Actas".into(), volumen: "3".into(), tipo: "conference".into(), ..r("T", "Vera, Ana", 2020) });
        assert_eq!((c.revista.as_str(), c.volumen.as_str(), c.tipo.as_str()), ("arXiv", "", "article"));
        // otros autores: se quedan los de la página
        assert_eq!(completar(&r("T", "Vera, Ana", 2020), &r("T", "Otra, Luz", 2020)).autores, "Vera, Ana");
    }

    #[test]
    fn se_guarda_con_etiquetas_y_nota_sin_pisar() {
        let con = crate::db::de_prueba("nav-guardar");
        let r = Vista { titulo: "Una obra inventada".into(), autores: vec!["Vera, Ana".into()], fecha: "2020".into(), doi: "10.5555/nav.1".into(), ..Default::default() }.referencia();
        let mut l = biblioteca::Lote::leer(&con).unwrap();
        assert!(matches!(guardar(&con, &mut l, &r, "Vejez; sentido", "Leer pronto").unwrap(), Resultado::Nuevo { .. }));
        assert!(matches!(guardar(&con, &mut l, &r, "ocio", "Leer pronto").unwrap(), Resultado::Repetido { .. }));
        let (e, n, o): (String, String, String) = con.query_row("SELECT etiquetas, notas, origen FROM documentos", [], |x| Ok((x.get(0)?, x.get(1)?, x.get(2)?))).unwrap();
        assert_eq!((e.as_str(), n.as_str(), o.as_str()), ("ocio, sentido, vejez", "Leer pronto", "navegador"));
    }
}
