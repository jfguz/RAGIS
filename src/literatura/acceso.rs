//! Cuando no hay copia abierta: entrar por la biblioteca de la universidad o pedírselo a quien lo escribió.
use super::http::codificar;
use regex::Regex;
use serde::{Deserialize, Serialize};
use std::sync::LazyLock;

/// El correo que quien firma puso en el propio artículo para que le escriban.
#[derive(Serialize, Deserialize, Default, Clone, Debug, PartialEq)]
#[serde(default)]
pub struct Contacto {
    pub nombre: String,
    pub correo: String,
    pub origen: String,
}

static CORREO: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"[A-Za-z0-9][A-Za-z0-9._%+\-]*@[A-Za-z0-9][A-Za-z0-9.\-]*\.[A-Za-z]{2,}").expect("expresión regular"));

pub fn correos(texto: &str) -> Vec<String> {
    CORREO.find_iter(texto).map(|m| m.as_str().to_lowercase()).collect()
}

/// La dirección que da la biblioteca, con el artículo puesto. Vale un proxy (`…login?url=`), un buscador de texto
/// completo (OpenURL) o una dirección propia con `{doi}` o `{url}`.
pub fn por_biblioteca(plantilla: &str, doi: &str) -> Option<String> {
    let (p, doi) = (plantilla.trim(), doi.trim());
    if p.is_empty() || doi.is_empty() {
        return None;
    }
    let (corto, url) = (codificar(doi, true), format!("https://doi.org/{}", codificar(doi, true)));
    let entera = codificar(&format!("https://doi.org/{doi}"), false);
    Some(if p.contains("{doi}") || p.contains("{url}") {
        p.replace("{doi}", &corto).replace("{url}", &entera)
    } else if p.ends_with("qurl=") {
        p.to_string() + &entera
    } else if p.ends_with('=') {
        p.to_string() + &url
    } else {
        format!("{p}{}url_ver=Z39.88-2004&rft_id=info%3Adoi%2F{}", if p.contains('?') { "&" } else { "?" }, codificar(doi, false))
    })
}

#[cfg(test)]
mod pruebas {
    use super::*;

    #[test]
    fn direcciones_de_biblioteca() {
        let d = "10.1000/a(b)1";
        let x = |p: &str| por_biblioteca(p, d).unwrap();
        assert_eq!(x("https://login.proxy.uni.example/login?url="), "https://login.proxy.uni.example/login?url=https://doi.org/10.1000/a%28b%291");
        assert_eq!(x("https://p.example/login?qurl="), "https://p.example/login?qurl=https%3A%2F%2Fdoi.org%2F10.1000%2Fa%28b%291");
        assert_eq!(x("https://sfx.example/uni"), "https://sfx.example/uni?url_ver=Z39.88-2004&rft_id=info%3Adoi%2F10.1000%2Fa%28b%291");
        assert_eq!(x("https://b.example/{doi}?x=1"), "https://b.example/10.1000/a%28b%291?x=1");
        assert_eq!((por_biblioteca("", d), por_biblioteca("https://x", "")), (None, None));
    }

    #[test]
    fn correos_de_una_afiliacion() {
        assert_eq!(correos("Department of X, Y University. Electronic address: Ana.Perez@uni.example.edu."), ["ana.perez@uni.example.edu"]);
        assert!(correos("Universidad de Ejemplo, Montevideo").is_empty());
    }
}
