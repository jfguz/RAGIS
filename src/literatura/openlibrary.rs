//! Open Library: los datos de un libro por su ISBN. La edita cualquiera, así que se compara siempre con lo que tiene la
//! persona. Se usa la búsqueda, que es lo que recomiendan (openlibrary.org/dev/docs/api/books, leído el 23-12-2026).
use super::http::{ErrorFuente, Fuentes, Pet};
use super::{Fuente, ObraFuente};
use crate::formatos::{es_institucion, invertir_nombre, Referencia};
use serde_json::Value;

const CAMPOS: &str = "key,author_name,editions,editions.key,editions.title,editions.subtitle,editions.publisher,editions.publish_date,editions.isbn,editions.language";

/// Los nombres los teclea cualquiera: se quitan los que llevan cifras o paréntesis y los repetidos con otra caja u orden.
fn autores(nombres: impl Iterator<Item = String>) -> String {
    let mut vistos: Vec<Vec<String>> = vec![];
    let mut v = vec![];
    for n in nombres {
        let n = n.trim_end_matches('.').trim().to_string();
        let mut clave: Vec<String> = crate::texto::normalizar(&n).split(|c: char| !c.is_alphanumeric()).filter(|p| !p.is_empty()).map(String::from).collect();
        clave.sort();
        if clave.is_empty() || n.contains(|c: char| c.is_ascii_digit() || "()[]".contains(c)) || vistos.contains(&clave) {
            continue;
        }
        vistos.push(clave);
        v.push(if es_institucion(&n) { n } else { invertir_nombre(&n) });
    }
    v.join("; ")
}

/// La edición que lleva ese ISBN, y su editorial.
pub fn convertir(v: &Value, isbn: &str) -> Option<(ObraFuente, String)> {
    let obra = v["docs"].as_array()?.first()?;
    let e = obra["editions"]["docs"].as_array()?.iter().find(|e| e["isbn"].as_array().into_iter().flatten().any(|x| x.as_str().and_then(crate::identificar::isbn).as_deref() == Some(isbn)))?;
    let t = |x: &Value| x.as_str().unwrap_or("").trim().to_string();
    let (titulo, sub) = (t(&e["title"]), t(&e["subtitle"]));
    if titulo.is_empty() {
        return None;
    }
    let editorial = t(&e["publisher"][0]);
    let r = Referencia {
        titulo: if sub.is_empty() { titulo } else { format!("{titulo}: {sub}") },
        autores: autores(obra["author_name"].as_array().into_iter().flatten().map(t)),
        anio: crate::texto::primer_anio(&t(&e["publish_date"][0])),
        revista: editorial.clone(),
        tipo: "book".into(),
        otro_id: format!("isbn:{isbn}"),
        ..Default::default()
    };
    let mut o = ObraFuente::nueva(Fuente::OpenLibrary, r);
    o.url = format!("https://openlibrary.org{}", t(&e["key"]));
    o.idioma = match t(&e["language"][0]).as_str() { "eng" => "en", "spa" => "es", "por" => "pt", "fre" => "fr", "ger" => "de", "ita" => "it", _ => "" }.into();
    Some((o, editorial))
}

pub async fn por_isbn(f: &Fuentes, isbn: &str) -> Result<(ObraFuente, String), ErrorFuente> {
    let pet = Pet::nueva(Fuente::OpenLibrary, format!("{}/search.json", f.urls.openlibrary)).param("isbn", isbn).param("limit", "1").param("fields", CAMPOS).vigencia(30 * 86_400);
    convertir(&f.pedir(&pet).await?.json()?, isbn).ok_or(ErrorFuente::NoEncontrado)
}

#[cfg(test)]
mod pruebas {
    use super::*;

    #[test]
    fn la_edicion_de_ese_isbn() {
        let v = serde_json::json!({"numFound": 1, "docs": [{"key": "/works/OL1W", "author_name": ["Viktor Emil Frankl"], "title": "El original", "editions": {"docs": [
            {"key": "/books/OL1M", "title": "Man's Search for Meaning", "publisher": ["Beacon Press"], "publish_date": ["June 2007"], "isbn": ["080701429X"], "language": ["eng"]}]}}]});
        let (o, editorial) = convertir(&v, "9780807014295").unwrap();
        let r = &o.referencia;
        assert_eq!((r.titulo.as_str(), r.autores.as_str(), r.anio, r.tipo.as_str(), editorial.as_str(), o.idioma.as_str()), ("Man's Search for Meaning", "Frankl, Viktor Emil", Some(2007), "book", "Beacon Press", "en"));
        let sucios = ["American Psychological Association", "American Psychological Association.", "AMERICAN PSYCHOLOGICAL ASSOCIATION", "(2010), APA", "Viktor Emil Frankl"];
        assert_eq!(autores(sucios.iter().map(|x| x.to_string())), "American Psychological Association; Frankl, Viktor Emil");
        assert!(convertir(&v, "9788425432033").is_none() && convertir(&serde_json::json!({"docs": []}), "x").is_none());
    }
}
