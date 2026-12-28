//! Guardar desde el navegador: la extensión lee la página abierta y manda aquí los datos de la obra. Sus peticiones llevan
//! una clave que solo sirve para eso y vienen siempre de una extensión: ninguna página web puede hacerlas.
use crate::util::{Fallo, Res};
use axum::http::{header, HeaderMap, StatusCode};

pub mod claves;
pub mod extension;
pub mod mirar;
pub mod obra;

pub const CABECERA: &str = "x-ragis-clave";
/// Lo que se puede hacer con una clave. Ninguna de estas rutas enseña nada de la biblioteca.
const SUYAS: [&str; 3] = ["/api/navegador/mirar", "/api/navegador/guardar", "/api/navegador/pdf"];

/// ¿Es una dirección de la extensión? `ruta`, ya sin el «/p/<número>» de un proyecto de equipos.
pub fn es_suya(ruta: &str) -> bool {
    SUYAS.contains(&ruta)
}

/// De qué extensión viene. El navegador pone el origen y ninguna página puede cambiarlo.
fn origen(h: &HeaderMap) -> Option<&str> {
    let o = h.get(header::ORIGIN)?.to_str().ok()?;
    let (esquema, id) = o.split_once("://")?;
    let bien = match esquema {
        "chrome-extension" => id.len() == 32 && id.bytes().all(|c| (b'a'..=b'p').contains(&c)),
        "moz-extension" | "safari-web-extension" => id.len() == 36 && id.bytes().all(|c| c.is_ascii_hexdigit() || c == b'-'),
        _ => false,
    };
    bien.then_some(o)
}

/// La clave y la extensión que la trae, o por qué no se atiende. Se mira antes de leer el cuerpo.
pub fn credencial(h: &HeaderMap) -> Res<(String, String)> {
    let de = origen(h).ok_or_else(|| Fallo(StatusCode::FORBIDDEN, "Esto solo lo puede pedir la extensión de RAGIS para el navegador.".into()))?;
    let clave = h.get(CABECERA).and_then(|v| v.to_str().ok()).unwrap_or("");
    Ok((clave.to_string(), de.to_string()))
}

#[cfg(test)]
mod pruebas {
    use super::*;

    #[test]
    fn solo_origenes_de_extension() {
        let con = |o: &str| {
            let mut h = HeaderMap::new();
            h.insert(header::ORIGIN, o.parse().unwrap());
            credencial(&h).is_ok()
        };
        assert!(con("chrome-extension://abcdefghijklmnopabcdefghijklmnop") && con("moz-extension://0f1febbe-d136-41f8-b123-327d5485cfc3"));
        for o in ["https://revista.org", "null", "http://127.0.0.1:19991", "chrome-extension://abc", "chrome-extension://abcdefghijklmnopabcdefghijklmnop.malo.org", "https://chrome-extension://abcdefghijklmnopabcdefghijklmnop", "file://"] {
            assert!(!con(o), "{o}");
        }
        assert!(credencial(&HeaderMap::new()).is_err());
        assert!(es_suya("/api/navegador/mirar") && !es_suya("/api/navegador/claves") && !es_suya("/api/documentos"));
    }
}
