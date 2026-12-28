//! Una obra por su DOI: los datos de OpenAlex y de Crossref en forma de referencia.
use super::*;
use regex::Regex;
use std::sync::OnceLock;

#[derive(Serialize, Debug, Clone, Default)]
pub struct Obra {
    #[serde(flatten)]
    pub referencia: Referencia,
    pub openalex: String,
    pub citas: i64,
    pub abierto: bool,
    pub url: String,
    pub en_biblioteca: Option<i64>,
}

/// Resumen a partir del «índice invertido» de OpenAlex (palabra → posiciones).
pub fn resumen_invertido(v: &Value) -> String {
    let Some(mapa) = v.as_object() else { return String::new() };
    let mut pos: Vec<(u64, &str)> = Vec::new();
    for (palabra, lista) in mapa {
        for p in lista.as_array().into_iter().flatten() {
            if let Some(n) = p.as_u64() {
                pos.push((n, palabra.as_str()));
            }
        }
    }
    pos.sort();
    pos.into_iter().map(|x| x.1).collect::<Vec<_>>().join(" ")
}

/// Países donde se firma con dos apellidos.
const DOS_APELLIDOS: &str = "AR BO CL CO CR CU DO EC ES GT HN MX NI PA PE PR PY SV UY VE";

/// OpenAlex da el nombre entero, sin decir cuál es el apellido. Se sabe por el país de quien firma o por el idioma de la obra.
pub(super) fn firma_openalex(a: &Value, idioma: &Value) -> String {
    let (n, revista) = (a["author"]["display_name"].as_str().unwrap_or("").trim(), a["raw_author_name"].as_str().unwrap_or("").trim());
    // «García-Pérez» en la revista y «García Pérez» en su ficha: el guion dice que van juntos
    let guion = |t: &str| t.contains(['-', '\u{2010}']);
    let n = if guion(revista) && !guion(n) && super::fusion::norm_titulo(n) == super::fusion::norm_titulo(revista) { revista } else { n };
    let mut paises = a["countries"].as_array().into_iter().flatten().filter_map(Value::as_str).peekable();
    let en_espanol = idioma.as_str() == Some("es");
    if paises.peek().is_none() && en_espanol || paises.any(|p| DOS_APELLIDOS.contains(p)) {
        crate::formatos::invertir_con_dos_apellidos(n, en_espanol)
    } else {
        invertir_nombre(n)
    }
}

pub fn obra_openalex(w: &Value) -> Obra {
    let s = |v: &Value| v.as_str().unwrap_or("").trim().to_string();
    let autores = w["authorships"]
        .as_array()
        .map(|a| a.iter().map(|x| firma_openalex(x, &w["language"])).filter(|x| !x.is_empty()).collect::<Vec<_>>().join("; "))
        .unwrap_or_default();
    let tipo = match w["type"].as_str().unwrap_or("") {
        "book" => "book",
        "book-chapter" => "chapter",
        "dissertation" => "thesis",
        "report" => "report",
        _ => "article",
    };
    let biblio = &w["biblio"];
    let paginas = match (s(&biblio["first_page"]), s(&biblio["last_page"])) {
        (a, b) if !a.is_empty() && !b.is_empty() && a != b => format!("{a}-{b}"),
        (a, _) => a,
    };
    let titulo = if w["title"].is_string() { s(&w["title"]) } else { s(&w["display_name"]) };
    Obra {
        referencia: Referencia {
            titulo: texto::sin_marcas(&super::xml::sin_etiquetas(&titulo)),
            autores,
            anio: w["publication_year"].as_i64(),
            doi: texto::limpiar_doi(&s(&w["doi"])),
            revista: s(&w["primary_location"]["source"]["display_name"]),
            resumen: resumen_invertido(&w["abstract_inverted_index"]),
            volumen: s(&biblio["volume"]),
            numero: s(&biblio["issue"]),
            paginas,
            tipo: tipo.into(),
            ..Default::default()
        },
        openalex: s(&w["id"]),
        citas: w["cited_by_count"].as_i64().unwrap_or(0),
        abierto: w["open_access"]["is_oa"].as_bool().unwrap_or(false),
        url: [s(&w["open_access"]["oa_url"]), s(&w["doi"])].into_iter().find(|x| !x.is_empty()).unwrap_or_default(),
        en_biblioteca: None,
    }
}

/// Quienes firman, sin las instituciones que algunas revistas registran como si fueran autoras: una detrás de cada persona
/// («Di Marco, Argentina, Gottfried, Universidad Católica…»). Un grupo que firma de verdad («Grupo X») se queda.
pub fn firmantes(lista: &Value) -> Vec<&Value> {
    static CASA: OnceLock<Regex> = OnceLock::new();
    let v: Vec<&Value> = lista.as_array().into_iter().flatten().collect();
    let persona = |x: &Value| x["family"].as_str().is_some_and(|f| !f.trim().is_empty());
    let personas = v.iter().filter(|x| persona(x)).count();
    let resto = v.len() - personas;
    let alternan = resto > 1 && resto + 1 >= personas && v.windows(2).all(|p| persona(p[0]) || persona(p[1]));
    let casa = CASA.get_or_init(|| Regex::new(r"(?i)\b(universi\w+|facultad|faculty|departamento|department|school of|conicet)\b").expect("regex"));
    let sobra = |x: &Value| !persona(x) && (alternan || resto == 1 && x["name"].as_str().is_some_and(|n| casa.is_match(n)));
    v.iter().filter(|x| personas == 0 || !sobra(x)).copied().collect()
}

/// «Usán Supervía.», como lo registró la revista: el punto de un apellido entero sobra; el de «Jr.» o «M.», no.
fn sin_punto(apellido: String) -> String {
    let limpio = apellido.trim_end_matches(['.', ',', ';', '*', ' ']);
    if limpio.split_whitespace().last().is_some_and(|w| w.chars().count() > 3) { limpio.to_string() } else { apellido }
}

pub fn referencia_crossref(m: &Value) -> Referencia {
    let s = |v: &Value| v.as_str().unwrap_or("").trim().to_string();
    let primero = |v: &Value| v.as_array().and_then(|a| a.first()).map(s).unwrap_or_default();
    let personas = |k: &str| {
        firmantes(&m[k])
            .into_iter()
            .map(|x| match (sin_punto(s(&x["family"])), s(&x["given"])) {
                (f, g) if !f.is_empty() && !g.is_empty() => format!("{f}, {g}"),
                (f, _) if !f.is_empty() => f,
                _ => s(&x["name"]),
            })
            .filter(|x| !x.is_empty())
            .collect::<Vec<_>>()
            .join("; ")
    };
    // una tesis o un informe lo publica la institución; un libro, la editorial
    let casa = [s(&m["institution"][0]["name"]), s(&m["publisher"])].into_iter().find(|x| !x.is_empty()).unwrap_or_default();
    let anio = ["published-print", "published-online", "issued", "created"]
        .iter()
        .find_map(|k| m[*k]["date-parts"][0][0].as_i64());
    let tipo = match m["type"].as_str().unwrap_or("") {
        "book" | "monograph" | "edited-book" | "reference-book" => "book",
        "book-chapter" => "chapter",
        "dissertation" => "thesis",
        "proceedings-article" => "conference",
        "report" | "report-component" => "report",
        _ => "article",
    };
    Referencia {
        titulo: super::xml::sin_etiquetas(&primero(&m["title"])),
        autores: personas("author"),
        anio,
        doi: texto::limpiar_doi(&s(&m["DOI"])),
        revista: [primero(&m["container-title"]), if matches!(tipo, "book" | "thesis" | "report") { casa } else { String::new() }].into_iter().find(|x| !x.is_empty()).unwrap_or_default(),
        resumen: super::xml::sin_etiquetas(&s(&m["abstract"])),
        volumen: s(&m["volume"]),
        numero: s(&m["issue"]),
        paginas: s(&m["page"]),
        tipo: tipo.into(),
        libro: crate::formatos::Libro {
            editores: if tipo == "article" { String::new() } else { personas("editor") },
            editorial: s(&m["publisher"]),
            edicion: s(&m["edition-number"]),
            lugar: s(&m["publisher-location"]),
            genero: s(&m["degree"][0]),
            isbn: m["ISBN"].as_array().into_iter().flatten().find_map(|x| crate::identificar::isbn(x.as_str()?)).unwrap_or_default(),
            traductores: personas("translator"),
            ..Default::default()
        },
        ..Default::default()
    }
}

/// Datos de un DOI: Crossref, luego DataCite y, si ninguna lo tiene, OpenAlex.
pub async fn por_doi(f: &http::Fuentes, c: &Cred, doi: &str) -> Result<Referencia, String> {
    let doi = texto::limpiar_doi(doi);
    if !doi.starts_with("10.") || !doi.contains('/') {
        return Err("Eso no parece un DOI (debe empezar por «10.» y tener una «/»).".into());
    }
    let mut errores = Vec::new();
    match crossref::obra(f, c, &doi).await {
        Ok(mut o) => {
            if o.referencia.doi.is_empty() {
                o.referencia.doi = doi.clone();
            }
            return Ok(o.referencia);
        }
        Err(e) => errores.push(e.mensaje("Crossref")),
    }
    match datacite::obra(f, &doi).await {
        Ok(o) => return Ok(o.referencia),
        Err(http::ErrorFuente::NoEncontrado) => {}
        Err(e) => errores.push(e.mensaje("DataCite")),
    }
    let ruta = format!("{}/works/doi:{}", f.urls.openalex, http::codificar(&doi, true));
    match f.pedir(&http::Pet::nueva(Fuente::OpenAlex, ruta).param("select", openalex::SELECCION).secreto("api_key", &c.openalex_clave).vigencia(30 * 86_400)).await {
        Ok(r) => match r.json() {
            Ok(v) => {
                let o = obra_openalex(&v);
                if !o.referencia.titulo.is_empty() {
                    return Ok(o.referencia);
                }
                errores.push("OpenAlex: respuesta sin título".into());
            }
            Err(e) => errores.push(e.mensaje("OpenAlex")),
        },
        Err(e) => errores.push(mensaje_error(Fuente::OpenAlex, &e, !c.openalex_clave.is_empty())),
    }
    Err(format!("No encontré el DOI {doi} ({})", errores.join("; ")))
}
