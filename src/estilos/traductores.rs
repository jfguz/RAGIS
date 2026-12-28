//! Quién tradujo la obra. Los estilos autor-fecha de humanidades lo dicen solos; otras definiciones se lo callan, y en una
//! tesis hace falta.
use crate::formatos::{self, y_ante, Referencia};

/// Los que lo escriben como Citing Medicine: «Kopplhuber C, Insausti G, trads.»
const COMO_VANCOUVER: &[&str] = &["vancouver", "lancet", "bmj", "plos", "springer-num", "sage", "tandf"];
/// «Traducido por Christine Kopplhuber y Gabriel Insausti.»
const COMO_ISO: &[&str] = &["iso690", "iso690-num", "asa", "apsa", "ieee"];

/// (apellido, nombre) de cada quien; una institución, sin nombre.
fn gente(t: &str) -> Vec<(String, String)> {
    t.split(';').map(str::trim).filter(|a| !a.is_empty()).map(|a| match a.split_once(',').filter(|_| !formatos::es_institucion(a)) {
        Some((ap, no)) => (ap.trim().to_string(), no.trim().to_string()),
        None => (formatos::sin_marca(a), String::new()),
    }).collect()
}

/// Con los traductores detrás del título, si el estilo no los puso y su manual los pide.
pub(super) fn poner(t: String, r: &Referencia, estilo: &str, en: bool, html: bool) -> String {
    let v = gente(&r.libro.traductores);
    let e = |x: &str| if html { formatos::esc(x) } else { x.to_string() };
    if v.is_empty() {
        return t;
    }
    if estilo == "abnt" {
        // «Tradução: Fulano de Tal» (NBR 6023): la definición deja los nombres solos
        let nombres = e(&v.iter().map(|(a, n)| format!("{n} {a}").trim().to_string()).collect::<Vec<_>>().join("; "));
        return t.replacen(&format!(". {nombres}. "), &format!(". {}: {nombres}. ", if en { "Translated by" } else { "Traducción" }), 1);
    }
    let quien = if COMO_VANCOUVER.contains(&estilo) {
        let uno = |(a, n): &(String, String)| format!("{a} {}", n.split([' ', '-']).filter_map(|p| p.chars().next()).filter(|c| c.is_uppercase()).collect::<String>()).trim().to_string();
        let que = match (en, v.len()) {
            (true, _) => "trans",
            (_, 1) => "trad",
            _ => "trads",
        };
        format!("{}, {que}", v.iter().map(uno).collect::<Vec<_>>().join(", "))
    } else if COMO_ISO.contains(&estilo) {
        let v: Vec<String> = v.iter().map(|(a, n)| format!("{n} {a}").trim().to_string()).collect();
        let juntos = match v.as_slice() {
            [antes @ .., x, z] => {
                let y = if en { "and" } else { y_ante(z) };
                format!("{}{x} {y} {z}", antes.iter().map(|a| format!("{a}, ")).collect::<String>())
            }
            _ => v.concat(),
        };
        format!("{} {juntos}", match (en, estilo) {
            (true, "ieee") => "translated by",
            (_, "ieee") => "traducido por",
            (true, _) => "Translated by",
            _ => "Traducido por",
        })
    } else {
        return t;
    };
    let titulo = e(r.titulo.trim().trim_end_matches('.'));
    let Some(fin) = t.find(&titulo).map(|i| i + titulo.len()) else { return t };
    // detrás de «Título</em>.», «“Título”.» o «Título,»
    let mut fin = fin;
    while let Some(x) = ["</em>", "»", "”", "\""].iter().find(|x| t[fin..].starts_with(**x)) {
        fin += x.len();
    }
    let (antes, resto) = t.split_at(fin);
    let (sep, resto) = match resto.chars().next() {
        Some(',') => (", ", &resto[1..]),
        Some('.') => (". ", &resto[1..]),
        _ => (if antes.ends_with([',', '.']) { " " } else { ". " }, resto),
    };
    format!("{antes}{sep}{}{}{resto}", e(&quien), if sep == ", " { "," } else { "." })
}
