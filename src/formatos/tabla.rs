//! Bibliografías en una tabla: el CSV de Scopus, PubMed, Zotero o Rayyan, el separado por tabuladores de Web of Science, o
//! uno hecho a mano con sus columnas en español o en inglés.
use super::etiquetas::{paginas_enteras, sin_gritar, sin_punto};
use super::*;

/// (qué es, cómo se llama en cada programa: en minúsculas, sin acentos ni signos)
const COLUMNAS: &[(&str, &[&str])] = &[
    ("titulo", &["title", "documenttitle", "articletitle", "primarytitle", "titulo", "titulodelarticulo", "titulooriginal", "ti"]),
    // el nombre entero antes que las iniciales
    ("autores", &["authorfullnames", "af", "authors", "author", "autores", "autor", "autorias", "au"]),
    ("anio", &["publicationyear", "year", "ano", "anio", "anodepublicacion", "py", "date", "publicationdate", "fecha"]),
    ("revista", &["sourcetitle", "publicationtitle", "journalbook", "journal", "journalname", "journaltitle", "revista", "fuente", "so"]),
    ("volumen", &["volume", "vol", "volumen", "vl"]),
    ("numero", &["issue", "number", "no", "numero", "is"]),
    ("paginas", &["pages", "paginas"]),
    ("desde", &["pagestart", "startpage", "beginningpage", "bp"]),
    ("hasta", &["pageend", "endpage", "endingpage", "ep"]),
    ("articulo", &["artno", "articlenumber", "ar"]),
    ("doi", &["doi", "di"]),
    ("resumen", &["abstract", "abstractnote", "resumen", "ab"]),
    ("pmid", &["pubmedid", "pmid", "pm"]),
    ("url", &["url", "enlace", "direccion", "link"]),
    ("isbn", &["isbn", "bn"]),
    ("tipo", &["documenttype", "itemtype", "publicationtype", "type", "tipo", "dt"]),
    // Zotero: al lado de «Item Type», «Tesis de doctorado no publicada»
    ("genero", &["type"]),
    ("editorial", &["publisher", "editorial", "pu"]),
    ("editores", &["editors", "editor", "editores", "be"]),
    ("lugar", &["place", "publisherlocation", "lugar", "ciudad", "pi"]),
    ("edicion", &["edition", "edicion"]),
    ("traductores", &["translator", "translators", "traductor", "traductores"]),
    ("original", &["originaldate", "originalyear", "anooriginal", "aniooriginal"]),
];

/// Para cada dato, en qué columna está.
struct Cabecera(Vec<(&'static str, usize)>);

impl Cabecera {
    fn leer(fila: &[String]) -> Cabecera {
        let v: Vec<String> = fila.iter().map(|c| texto::normalizar(c).chars().filter(|x| x.is_alphanumeric()).collect()).collect();
        Cabecera(COLUMNAS.iter().flat_map(|(k, n)| n.iter().filter_map(|x| v.iter().position(|c| c == x)).map(|i| (*k, i)).collect::<Vec<_>>()).collect())
    }
    fn tiene(&self, k: &str) -> bool {
        self.0.iter().any(|x| x.0 == k)
    }
}

/// ¿Es una tabla de referencias? Hace falta la columna del título y otra más.
pub(super) fn lo_es(t: &str) -> bool {
    let primera: String = con_sep(t).1.lines().find(|l| !l.trim().is_empty()).unwrap_or("").chars().take(20_000).collect();
    let c = filas_csv(&primera).first().map(|f| Cabecera::leer(f));
    c.is_some_and(|c| c.tiene("titulo") && ["autores", "anio", "revista", "doi"].iter().any(|k| c.tiene(k)))
}

/// Las obras y las filas sin título, por su número en la tabla.
pub(super) fn leer(t: &str) -> (Vec<Referencia>, Avisos) {
    let (filas, rota) = csv_revisado(t);
    let Some((primera, filas)) = filas.split_first() else { return Default::default() };
    let cab = Cabecera::leer(primera);
    let (mut v, mut avisos) = (vec![], vec![]);
    if let Some(n) = rota {
        avisos.push((format!("Línea {n}"), "Abre unas comillas que no se cierran: lo que sigue puede estar mal repartido.".into()));
    }
    // en el CSV de Zotero van en columnas que aquí no tienen sitio
    let de_mas = |nombres: &[&str]| primera.iter().enumerate().any(|(i, c)| nombres.contains(&texto::normalizar(c).as_str()) && filas.iter().any(|f| f.get(i).is_some_and(|x| !x.trim().is_empty())));
    if de_mas(&["manual tags", "automatic tags", "notes", "etiquetas", "notas"]) {
        avisos.push(("Las etiquetas y las notas".into(), "No se leen de una tabla: para conservarlas, usa «Traer de Zotero».".into()));
    }
    for (n, f) in filas.iter().enumerate() {
        // lo que se protegió con un apóstrofo para que una hoja de cálculo no lo ejecute
        let dato = |k: &str| cab.0.iter().filter(|x| x.0 == k).find_map(|x| f.get(x.1).map(|c| sin_apostrofo(c.trim())).filter(|c| !c.is_empty())).unwrap_or_default().to_string();
        if matches!(texto::normalizar(&dato("tipo")).as_str(), "attachment" | "note") {
            avisos.push((format!("Fila {}", n + 2), "Es un archivo adjunto o una nota, no una obra.".into()));
            continue;
        }
        let r = obra(&dato);
        if r.anio.is_none() && dato("anio").contains(|c: char| c.is_ascii_digit()) {
            avisos.push((r.titulo.clone(), format!("El año «{}» no se entiende: queda sin año.", dato("anio"))));
        }
        if r.titulo.is_empty() { avisos.push((format!("Fila {}", n + 2), "No tiene título.".into())) } else { v.push(r) }
    }
    (v, avisos)
}

/// «'=1+1» → «=1+1»
pub fn sin_apostrofo(c: &str) -> &str {
    c.strip_prefix('\'').filter(|x| x.starts_with(['=', '+', '-', '@', '\t'])).unwrap_or(c)
}

fn obra(dato: &dyn Fn(&str) -> String) -> Referencia {
    let t = texto::normalizar(&dato("tipo"));
    let dice = |v: &[&str]| v.iter().any(|x| t.contains(x));
    let tipo = if dice(&["chapter", "booksection", "book section", "capitulo"]) {
        "chapter"
    } else if dice(&["conference", "proceedings paper", "ponencia", "congreso"]) && !dice(&["review", "article;"]) {
        "conference"
    } else if dice(&["thesis", "dissertation", "tesis"]) {
        "thesis"
    } else if dice(&["report", "informe"]) {
        "report"
    } else if (t == "book" || dice(&["libro"])) && !dice(&["review"]) {
        "book"
    } else {
        "article"
    };
    // Scopus: «Steger, Michael F. (7003297325); Frazier, Patricia (7005…)»
    let sin_numero = |a: String| a.split(';').map(|x| { let x = x.trim(); x.rsplit_once(" (").filter(|(_, n)| n.ends_with(')') && n[..n.len() - 1].bytes().all(|c| c.is_ascii_digit())).map_or(x, |p| p.0).to_string() }).collect::<Vec<_>>().join("; ");
    let (de, a) = (dato("desde"), dato("hasta"));
    let paginas = if !de.is_empty() { if a.is_empty() || a == de { de } else { format!("{de}-{a}") } } else { Some(dato("paginas")).filter(|x| !x.is_empty()).unwrap_or_else(|| dato("articulo")) };
    let doi = texto::limpiar_doi(&dato("doi"));
    let (pmid, url, isbn, casa) = (dato("pmid"), dato("url"), dato("isbn"), dato("editorial"));
    // la dirección de la ficha en Scopus no es la de la obra
    let url = if url.contains("scopus.com") { String::new() } else { url };
    let parte = matches!(tipo, "chapter" | "conference");
    Referencia {
        titulo: sin_punto(&dato("titulo")),
        autores: personas_de_celda(&sin_numero(dato("autores"))),
        anio: texto::primer_anio(&dato("anio")),
        revista: if matches!(tipo, "book" | "thesis" | "report") && !casa.is_empty() { casa.clone() } else { sin_gritar(&dato("revista")) },
        resumen: Some(dato("resumen")).filter(|x| x != "[No abstract available]").unwrap_or_default(),
        volumen: dato("volumen"),
        numero: dato("numero"),
        paginas: paginas_enteras(&paginas),
        tipo: tipo.into(),
        otro_id: identificar::elegir(&doi, &[if pmid.is_empty() { String::new() } else { format!("PMID {pmid}") }, isbn.clone(), url]),
        doi,
        libro: if tipo == "article" { Libro { genero: if dice(&["webpage", "web page", "blogpost", "pagina web"]) { WEB } else if t == "preprint" { PREPRINT } else { "" }.into(), ..Default::default() } } else { Libro { editores: personas_de_celda(&dato("editores")), editorial: if parte { casa } else { String::new() }, lugar: dato("lugar"), edicion: dato("edicion"), isbn: isbn.split([';', ',', ' ']).find_map(identificar::isbn).unwrap_or_default(), traductores: personas_de_celda(&dato("traductores")), anio_original: anio_original(&dato("original")), genero: Some(dato("genero")).filter(|g| matches!(tipo, "thesis" | "report") && *g != dato("tipo")).unwrap_or_default(), en_prensa: false } },
        ..Default::default()
    }
    .con_prensa(&[&dato("anio")])
}
