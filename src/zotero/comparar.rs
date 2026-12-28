//! Un elemento de Zotero y un documento de RAGIS, campo por campo: qué cambió, en qué lado, y cómo se escribe en el otro.
use super::{a_referencia, es_autor, nombre};
use crate::biblioteca::{normalizar_etiquetas, Documento};
use crate::formatos::{self, Referencia};
use crate::navegador::obra::llano;
use serde_json::{json, Map, Value};
use std::collections::BTreeMap;

pub const CAMPOS: [&str; 10] = ["titulo", "autores", "anio", "doi", "revista", "volumen", "numero", "paginas", "resumen", "etiquetas"];

/// Lo que dice un lado de una obra. Un campo que su tipo no tiene en Zotero (el volumen de una tesis) no está.
pub type Lado = BTreeMap<String, String>;

pub struct Suyo {
    pub clave: String,
    /// La de este elemento: Zotero no acepta un cambio si ya va por otra.
    pub version: i64,
    pub lado: Lado,
    pub referencia: Referencia,
    /// Sus colecciones, que al traerlo entraron aquí como etiquetas.
    pub colecciones: Vec<String>,
}

const REVISTA: [&str; 9] = ["publicationTitle", "bookTitle", "proceedingsTitle", "university", "institution", "publisher", "websiteTitle", "blogTitle", "repository"];
const NUMERO: [&str; 2] = ["issue", "reportNumber"];

/// Dónde guarda Zotero un campo en un elemento como este.
fn donde(datos: &Value, campo: &str) -> Option<&'static str> {
    let hay = |v: &[&'static str]| v.iter().copied().find(|k| datos[*k].as_str().is_some_and(|x| !x.is_empty())).or_else(|| v.iter().copied().find(|k| datos.get(*k).is_some()));
    match campo {
        "titulo" => Some("title"),
        "anio" => Some("date"),
        "resumen" => Some("abstractNote"),
        "volumen" => hay(&["volume"]),
        "paginas" => hay(&["pages"]),
        "numero" => hay(&NUMERO),
        "revista" => hay(&REVISTA),
        _ => None,
    }
}

fn etiquetas(datos: &Value) -> Vec<String> {
    datos["tags"].as_array().into_iter().flatten().filter_map(|t| t["tag"].as_str()).map(String::from).collect()
}

/// `None`: una nota, un adjunto o algo sin título.
pub fn de_zotero(x: &Value, rutas: &std::collections::HashMap<String, String>) -> Option<Suyo> {
    let d = &x["data"];
    let tipo = d["itemType"].as_str()?;
    if matches!(tipo, "attachment" | "note" | "annotation") {
        return None;
    }
    let g = |k: &str| d[k].as_str().unwrap_or("").to_string();
    let personas: Vec<(String, String)> = d["creators"].as_array().into_iter().flatten().filter_map(|c| {
        let t = |k: &str| c[k].as_str().unwrap_or("");
        let n = if t("name").is_empty() { nombre(t("lastName"), t("firstName")) } else { nombre(t("name"), "") };
        n.map(|n| (t("creatorType").to_string(), n))
    }).collect();
    let mut r = a_referencia(tipo, &g, &personas);
    r.titulo = llano(&r.titulo, 2000);
    if r.titulo.is_empty() {
        return None;
    }
    r.etiquetas = normalizar_etiquetas(&etiquetas(d).join(","));
    let mut lado = de_referencia(&r);
    lado.retain(|k, _| matches!(k.as_str(), "doi" | "autores" | "etiquetas") || donde(d, k).is_some());
    let colecciones = d["collections"].as_array().into_iter().flatten().filter_map(|c| rutas.get(c.as_str()?)).map(|c| c.to_lowercase()).collect();
    let clave = x["key"].as_str().filter(|k| !k.is_empty() && k.bytes().all(|b| b.is_ascii_alphanumeric()))?.to_string();
    Some(Suyo { clave, version: x["version"].as_i64()?, lado, referencia: r, colecciones })
}

fn de_referencia(r: &Referencia) -> Lado {
    let anio = r.anio.map(|a| a.to_string()).unwrap_or_default();
    CAMPOS.iter().zip([&r.titulo, &r.autores, &anio, &r.doi, &r.revista, &r.volumen, &r.numero, &r.paginas, &r.resumen, &r.etiquetas]).map(|(k, v)| (k.to_string(), v.trim().to_string())).collect()
}

/// `colecciones`: las que en RAGIS son etiquetas y en Zotero no. No cuentan como diferencia.
pub fn de_ragis(d: &Documento, colecciones: &[String]) -> Lado {
    let mut l = de_referencia(&crate::biblioteca::a_referencia(d));
    let propias: Vec<&str> = d.etiquetas.split(',').map(str::trim).filter(|e| !colecciones.iter().any(|c| normalizar_etiquetas(c).split(", ").any(|c| c == e.to_lowercase()))).collect();
    l.insert("etiquetas".into(), normalizar_etiquetas(&propias.join(",")));
    l
}

/// Iguales para quien lee: no cuentan los espacios, la forma de las comillas y los guiones, un punto final ni las cursivas.
pub fn iguales(campo: &str, a: &str, b: &str) -> bool {
    let n = |t: &str| {
        let t: String = llano(t, 100_000).chars().map(|c| match c { '‘' | '’' | '´' => '\'', '“' | '”' | '«' | '»' => '"', '–' | '—' | '−' | '‐' | '‑' => '-', c => c }).collect();
        match campo {
            "autores" => t.split(';').map(|x| formatos::sin_marca(x).replace('.', " ").split_whitespace().collect::<Vec<_>>().join(" ")).collect::<Vec<_>>().join("; "),
            "paginas" | "doi" => t.replace("--", "-").replace(' ', "").to_lowercase(),
            _ => t.trim_end_matches('.').trim().to_string(),
        }
    };
    a == b || n(a) == n(b)
}

/// Quién cambió: `zotero`, `ragis`, `los_dos`, o `no_se_sabe` si es la primera vez que se comparan y los dos dicen algo.
pub fn quien(campo: &str, antes: Option<&String>, z: &str, r: &str) -> &'static str {
    match antes {
        Some(a) => match (iguales(campo, a, z), iguales(campo, a, r)) {
            (false, true) => "zotero",
            (true, false) => "ragis",
            _ => "los_dos",
        },
        None if r.is_empty() => "zotero",
        None if z.is_empty() => "ragis",
        None => "no_se_sabe",
    }
}

fn creador(papel: &str, n: &str) -> Value {
    match n.split_once(',').filter(|_| !formatos::es_institucion(n)) {
        Some((a, de_pila)) if !de_pila.trim().is_empty() => json!({"creatorType": papel, "lastName": a.trim(), "firstName": de_pila.trim()}),
        _ => json!({"creatorType": papel, "name": formatos::sin_marca(n)}),
    }
}

/// Lo que hay que escribir en Zotero para que un campo diga `valor`. `datos`: el elemento como está allí. Quien edita o traduce
/// se queda; de las etiquetas, `solo_anadir` no quita ninguna.
pub fn a_zotero(campo: &str, valor: &str, datos: &Value, solo_anadir: bool) -> Vec<(String, Value)> {
    let uno = |k: &str, v: Value| vec![(k.to_string(), v)];
    match campo {
        "autores" => {
            let antes = datos["creators"].as_array().cloned().unwrap_or_default();
            let papel = antes.iter().filter_map(|c| c["creatorType"].as_str()).find(|p| es_autor(p)).unwrap_or("author").to_string();
            let mut v: Vec<Value> = valor.split(';').map(str::trim).filter(|n| !n.is_empty()).map(|n| creador(&papel, n)).collect();
            v.extend(antes.into_iter().filter(|c| !es_autor(c["creatorType"].as_str().unwrap_or(""))));
            uno("creators", Value::Array(v))
        }
        "etiquetas" => {
            let quiere: Vec<&str> = valor.split(',').map(str::trim).filter(|x| !x.is_empty()).collect();
            let esta = |t: &str| normalizar_etiquetas(t).split(", ").all(|x| quiere.contains(&x));
            let mut v: Vec<Value> = datos["tags"].as_array().into_iter().flatten().filter(|t| solo_anadir || esta(t["tag"].as_str().unwrap_or(""))).cloned().collect();
            let hay = normalizar_etiquetas(&etiquetas(datos).join(","));
            v.extend(quiere.iter().filter(|q| !hay.split(", ").any(|h| h == **q)).map(|q| json!({"tag": q})));
            uno("tags", Value::Array(v))
        }
        "doi" if datos.get("DOI").is_some() => uno("DOI", json!(valor)),
        // un libro o un informe no tienen casilla para el DOI: Zotero lo lee de «Extra»
        "doi" => {
            let mut l: Vec<String> = datos["extra"].as_str().unwrap_or("").lines().filter(|l| !l.split_once(':').is_some_and(|(k, _)| k.trim().eq_ignore_ascii_case("doi"))).map(String::from).collect();
            if !valor.is_empty() {
                l.push(format!("DOI: {valor}"));
            }
            uno("extra", json!(l.join("\n")))
        }
        _ => donde(datos, campo).map(|k| uno(k, json!(valor))).unwrap_or_default(),
    }
}

/// Un documento de RAGIS como elemento nuevo de Zotero, con los campos que su tipo admite.
pub fn nuevo(d: &Documento) -> Value {
    let (l, r) = (de_ragis(d, &[]), &d.libro);
    let tipo = match d.clase.as_str() {
        "book" => "book",
        "chapter" => "bookSection",
        "thesis" => "thesis",
        "conference" => "conferencePaper",
        "report" => "report",
        _ if r.genero == formatos::WEB => "webpage",
        _ if r.genero == formatos::PREPRINT => "preprint",
        _ => "journalArticle",
    };
    let admite: &[&str] = match tipo {
        "book" => &["publisher", "place", "edition", "volume", "ISBN"],
        "bookSection" => &["bookTitle", "publisher", "place", "edition", "volume", "pages", "ISBN"],
        "thesis" => &["university", "thesisType", "place"],
        "conferencePaper" => &["proceedingsTitle", "publisher", "place", "volume", "pages", "DOI", "ISBN"],
        "report" => &["institution", "reportType", "reportNumber", "place", "pages"],
        "webpage" => &["websiteTitle"],
        "preprint" => &["repository", "DOI"],
        _ => &["publicationTitle", "volume", "issue", "pages", "DOI"],
    };
    let mut x = json!({"itemType": tipo, "creators": [], "tags": [], "extra": ""});
    for k in admite {
        x[*k] = json!("");
    }
    let pon: Vec<(String, Value)> = CAMPOS.iter().filter(|c| !l[**c].is_empty()).flat_map(|c| a_zotero(c, &l[*c], &x, true)).collect();
    for (k, v) in pon {
        x[k] = v;
    }
    let pagina = d.otro_id.strip_prefix("url:").unwrap_or("");
    for (k, v) in [("publisher", &r.editorial), ("place", &r.lugar), ("edition", &r.edicion), ("ISBN", &r.isbn), ("thesisType", &r.genero), ("reportType", &r.genero)] {
        if admite.contains(&k) && x[k] == "" && !v.is_empty() {
            x[k] = json!(v);
        }
    }
    if !pagina.is_empty() {
        x["url"] = json!(pagina);
    }
    for (papel, v) in [("editor", &r.editores), ("translator", &r.traductores)] {
        if let Some(c) = x["creators"].as_array_mut() {
            c.extend(v.split(';').map(str::trim).filter(|n| !n.is_empty()).map(|n| creador(papel, n)));
        }
    }
    let lleno: Map<String, Value> = x.as_object().into_iter().flatten().filter(|(_, v)| *v != "").map(|(k, v)| (k.clone(), v.clone())).collect();
    Value::Object(lleno)
}

#[cfg(test)]
mod pruebas {
    use super::*;

    fn articulo() -> Value {
        json!({"key": "ABCD2345", "version": 7, "data": {"itemType": "journalArticle", "title": "El <i>sentido</i> de la vida", "date": "2020-05-01", "DOI": "https://doi.org/10.5555/Z.1", "publicationTitle": "Revista", "volume": "3", "issue": "", "pages": "1–9", "abstractNote": "", "extra": "",
            "creators": [{"creatorType": "author", "lastName": "Vera", "firstName": "Ana"}, {"creatorType": "author", "name": "Grupo Vejez y Salud"}, {"creatorType": "editor", "lastName": "Soto", "firstName": "Luz"}],
            "tags": [{"tag": "Vejez"}, {"tag": "auto", "type": 1}], "collections": ["C1"]}})
    }

    #[test]
    fn se_lee_un_elemento_y_cuadra_con_lo_de_aqui() {
        let rutas = [("C1".to_string(), "Tesis / Capítulo 2".to_string())].into();
        let z = de_zotero(&articulo(), &rutas).unwrap();
        assert_eq!((z.lado["titulo"].as_str(), z.lado["anio"].as_str(), z.lado["doi"].as_str(), z.lado["etiquetas"].as_str()), ("El sentido de la vida", "2020", "10.5555/z.1", "auto, vejez"));
        assert!(z.lado["autores"].starts_with("Vera, Ana; Grupo Vejez y Salud") && !z.lado["autores"].contains("Soto"));
        let d = Documento { etiquetas: "auto, tesis / capítulo 2, vejez".into(), ..Default::default() };
        assert_eq!(de_ragis(&d, &z.colecciones)["etiquetas"], "auto, vejez");
        assert!(iguales("paginas", "1–9", "1-9") && iguales("titulo", "«Vida» y obra.", "\"Vida\"  y obra") && iguales("autores", "Vera, A. B.", "Vera, A B") && !iguales("titulo", "Vida", "vida"));
        assert!(de_zotero(&json!({"key": "N", "version": 1, "data": {"itemType": "note", "note": "x"}}), &rutas).is_none());
    }

    #[test]
    fn quien_cambio() {
        let a = "2020".to_string();
        let q = |z, r| quien("anio", Some(&a), z, r);
        assert_eq!((q("2021", "2020"), q("2020", "2021"), q("2021", "2022")), ("zotero", "ragis", "los_dos"));
        assert_eq!((quien("anio", None, "2020", ""), quien("anio", None, "", "2020"), quien("anio", None, "2019", "2020")), ("zotero", "ragis", "no_se_sabe"));
    }

    #[test]
    fn se_escribe_sin_perder_lo_que_no_se_toca() {
        let x = articulo();
        let c = |campo: &str, v: &str, solo| a_zotero(campo, v, &x["data"], solo).remove(0);
        let (k, v) = c("autores", "Vera, Ana María; Grupo Vejez y Salud", false);
        assert_eq!((k.as_str(), v[0]["firstName"].as_str(), v[1]["name"].as_str(), v[2]["creatorType"].as_str(), v.as_array().unwrap().len()), ("creators", Some("Ana María"), Some("Grupo Vejez y Salud"), Some("editor"), 3));
        assert_eq!(c("etiquetas", "sentido, vejez", true).1, json!([{"tag": "Vejez"}, {"tag": "auto", "type": 1}, {"tag": "sentido"}]));
        assert_eq!(c("etiquetas", "sentido, vejez", false).1, json!([{"tag": "Vejez"}, {"tag": "sentido"}]));
        assert_eq!(c("doi", "10.5555/z.2", false), ("DOI".into(), json!("10.5555/z.2")));
        let libro = json!({"itemType": "book", "extra": "PMID: 7\nDOI: 10.5555/viejo", "publisher": "Casa"});
        assert_eq!(a_zotero("doi", "10.5555/n", &libro, false)[0], ("extra".into(), json!("PMID: 7\nDOI: 10.5555/n")));
        assert_eq!(a_zotero("revista", "Otra", &libro, false)[0].0, "publisher");
        assert!(a_zotero("numero", "3", &libro, false).is_empty());
    }

    #[test]
    fn un_documento_como_elemento_nuevo() {
        let libro = formatos::Libro { editores: "Soto, Luz".into(), editorial: "Casa".into(), isbn: "9780306406157".into(), ..Default::default() };
        let d = Documento { titulo: "Capítulo uno".into(), autores: "Vera, Ana".into(), anio: Some(2020), revista: "El libro".into(), clase: "chapter".into(), doi: "10.5555/c".into(), libro, ..Default::default() };
        let x = nuevo(&d);
        assert_eq!((x["itemType"].as_str(), x["bookTitle"].as_str(), x["publisher"].as_str(), x["extra"].as_str(), x["creators"][1]["creatorType"].as_str()), (Some("bookSection"), Some("El libro"), Some("Casa"), Some("DOI: 10.5555/c"), Some("editor")));
        assert!(x.get("pages").is_none() && x.get("DOI").is_none());
    }
}
