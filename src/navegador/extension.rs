//! La extensión va dentro del programa: se baja desde Ajustes, ya lista para cargarla en el navegador.
use crate::util::{malo, Res};
use std::io::Write;

macro_rules! archivos {
    ($($ruta:literal),* $(,)?) => { &[$(($ruta, include_bytes!(concat!("../../navegador/", $ruta)) as &[u8])),*] };
}
pub const ARCHIVOS: &[(&str, &[u8])] = archivos![
    "manifest.json", "ventana.html", "ventana.css", "ventana.js", "textos.js", "leer.js", "_locales/es/messages.json", "_locales/en/messages.json",
    "iconos/16.png", "iconos/32.png", "iconos/48.png", "iconos/128.png",
];

/// Un zip con la carpeta «ragis-navegador».
pub fn empaquetar() -> Res<Vec<u8>> {
    let mut z = zip::ZipWriter::new(std::io::Cursor::new(vec![]));
    let o = zip::write::SimpleFileOptions::default();
    let mal = |e: zip::result::ZipError| malo(format!("No se pudo preparar la extensión: {e}"));
    for (ruta, contenido) in ARCHIVOS {
        z.start_file(format!("ragis-navegador/{ruta}"), o).map_err(mal)?;
        z.write_all(contenido)?;
    }
    Ok(z.finish().map_err(mal)?.into_inner())
}

#[cfg(test)]
mod pruebas {
    use super::*;
    use regex::Regex;

    fn texto(n: &str) -> &'static str {
        std::str::from_utf8(ARCHIVOS.iter().find(|a| a.0 == n).unwrap().1).unwrap()
    }

    fn todos(dir: &std::path::Path, base: &std::path::Path, v: &mut Vec<String>) {
        for f in std::fs::read_dir(dir).unwrap().flatten().filter(|f| !f.file_name().to_string_lossy().starts_with('.')) {
            let p = f.path();
            if p.is_dir() { todos(&p, base, v) } else { v.push(p.strip_prefix(base).unwrap().to_string_lossy().replace('\\', "/")) }
        }
    }

    #[test]
    fn va_entera_y_pide_lo_justo() {
        let base = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("navegador");
        let mut v = vec![];
        todos(&base, &base, &mut v);
        for f in &v {
            assert!(ARCHIVOS.iter().any(|a| a.0 == f), "navegador/{f} no va en la extensión: apúntalo en ARCHIVOS");
        }
        assert!(empaquetar().unwrap().len() > 5000);
        let m: serde_json::Value = serde_json::from_str(texto("manifest.json")).unwrap();
        assert_eq!(m["version"], crate::VERSION.split('-').next().unwrap(), "la versión de navegador/manifest.json tiene que ser la de RAGIS");
        // ni todas las páginas ni nada que lea por su cuenta
        assert_eq!(m["permissions"], serde_json::json!(["activeTab", "scripting", "storage"]));
        assert_eq!(m["host_permissions"], serde_json::json!(["http://127.0.0.1/*", "http://localhost/*"]));
        assert!(m["content_scripts"].is_null() && m["background"].is_null() && m["externally_connectable"].is_null() && m["web_accessible_resources"].is_null());
        // sin código de fuera ni HTML hecho con texto
        let sin = Regex::new(r"innerHTML|outerHTML|insertAdjacentHTML|document\.write|\beval\(|new Function|importScripts").unwrap();
        for f in ["ventana.js", "leer.js", "textos.js"] {
            assert!(!sin.is_match(texto(f)), "{f}");
        }
        assert!(!texto("ventana.html").contains("http"));
    }

    #[test]
    fn todo_texto_tiene_su_ingles() {
        let (ventana, textos) = (texto("ventana.js"), texto("textos.js"));
        let hay = |s: &str| textos.contains(&format!("\n  '{s}': '"));
        let frase = Regex::new(r"'((?:[^'\\]|\\.)*)'").unwrap();
        // las que pasan por t(…), las de los campos y las de los errores
        for l in ventana.lines().filter(|l| ["t(", "campo('", "new Error('", "DICE", "TIPOS"].iter().any(|x| l.contains(x))) {
            for c in frase.captures_iter(l) {
                let s = &c[1];
                let visible = s.len() > 2 && s.starts_with(char::is_uppercase) && !s.contains('/') && !["DOI", "HTTP"].contains(&s) && !s.starts_with("X-") && !s.starts_with("Content-") || (s.contains(' ') && s.contains(char::is_alphabetic) && !s.contains(','));
                assert!(!visible || hay(s), "falta en navegador/textos.js: {s}");
            }
        }
        // y lo que contesta RAGIS a la extensión
        assert!(hay(super::super::claves::MALA));
    }
}
