//! Unpaywall: direcciones de PDF de acceso abierto de un DOI. Exige un correo de contacto: solo se usa si el usuario lo puso.
use super::http::{codificar, ErrorFuente, Fuentes, Pet};
use super::Fuente;
use serde_json::Value;

pub fn leer(v: &Value) -> Vec<String> {
    let mut urls: Vec<String> = vec![];
    let mut poner = |u: &Value| {
        if let Some(s) = u.as_str().filter(|s| s.starts_with("http")) {
            if !urls.iter().any(|x| x == s) {
                urls.push(s.to_string());
            }
        }
    };
    poner(&v["best_oa_location"]["url_for_pdf"]);
    for l in v["oa_locations"].as_array().into_iter().flatten() {
        poner(&l["url_for_pdf"]);
    }
    urls
}

pub async fn pdfs(f: &Fuentes, correo: &str, doi: &str) -> Result<Vec<String>, ErrorFuente> {
    if correo.is_empty() {
        return Err(ErrorFuente::SinClave);
    }
    let pet = Pet::nueva(Fuente::Unpaywall, format!("{}/{}", f.urls.unpaywall, codificar(doi, true))).secreto("email", correo).vigencia(7 * 86_400);
    Ok(leer(&f.pedir(&pet).await?.json()?))
}

#[cfg(test)]
mod pruebas {
    use super::*;
    use serde_json::json;

    #[test]
    fn lee_las_direcciones_sin_repetir() {
        let v = json!({"best_oa_location": {"url_for_pdf": "https://a.invalid/1.pdf"}, "oa_locations": [{"url_for_pdf": "https://a.invalid/1.pdf"}, {"url_for_pdf": null}, {"url_for_pdf": "https://b.invalid/2.pdf"}]});
        assert_eq!(leer(&v), vec!["https://a.invalid/1.pdf", "https://b.invalid/2.pdf"]);
        assert!(leer(&json!({"best_oa_location": null, "oa_locations": []})).is_empty());
    }
}
