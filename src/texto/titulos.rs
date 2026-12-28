//! El título de un documento y los títulos de sus apartados.
use super::{normalizar, sin_marcas, Metadatos};

/// Encabezados que no son el título de un artículo.
fn titulo_descartable(h: &str) -> bool {
    let n = normalizar(h);
    h.split_whitespace().count() < 3
        || ["open access", "citation", "copyright", "original article", "articulo original", "research article", "correspondencia",
            "como citar", "resumen", "abstract", "received", "edited by", "reviewed by"]
            .iter()
            .any(|x| n.starts_with(x))
}

/// Título: el del bloque YAML, el primer encabezado con aspecto de título, o el nombre del archivo.
pub fn titulo(m: &Metadatos, cuerpo: &str, archivo: &str) -> String {
    if !m.titulo.is_empty() {
        return m.titulo.clone();
    }
    let encabezados: Vec<String> = cuerpo
        .lines()
        .filter(|l| l.trim_start().starts_with('#'))
        .map(sin_marcas)
        .filter(|h| !h.is_empty())
        .take(12)
        .collect();
    if let Some(h) = encabezados.iter().find(|h| !titulo_descartable(h)).or(encabezados.first()).filter(|h| crate::pdf::seccion_conocida(h).is_none()) {
        return h.chars().take(300).collect();
    }
    let nombre = archivo.rsplit(['/', '\\']).next().unwrap_or(archivo);
    sin_codigo(nombre.rsplit_once('.').map_or(nombre, |(a, _)| a)).to_string()
}

/// «46a03ac9fc6a-Notas de Pérez 2019» es «Notas de Pérez 2019»: lo de delante es la huella con la que se guarda la copia.
pub fn sin_codigo(nombre: &str) -> &str {
    match nombre.split_once('-') {
        Some((c, resto)) if c.len() == 12 && c.chars().all(|x| x.is_ascii_digit() || ('a'..='f').contains(&x)) && !resto.is_empty() => resto,
        _ => nombre,
    }
}

/// Un título de Markdown pegado a su párrafo, como los escriben Obsidian o Zettlr, también es un título: se le ponen
/// líneas en blanco alrededor. Lo que va en un bloque de código no se toca.
pub fn separar_titulos(cuerpo: &str) -> std::borrow::Cow<'_, str> {
    let es = |l: &str| l.starts_with('#') && l.trim_start_matches('#').starts_with(' ') && l.chars().take_while(|c| *c == '#').count() <= 6;
    if !cuerpo.lines().any(es) {
        return cuerpo.into();
    }
    let (mut s, mut codigo, mut tras) = (String::with_capacity(cuerpo.len() + 64), false, false);
    for l in cuerpo.lines() {
        codigo ^= l.trim_start().starts_with("```");
        let titulo = !codigo && es(l);
        if (titulo || tras) && !l.trim().is_empty() && !s.is_empty() && !s.ends_with("\n\n") {
            s.push('\n');
        }
        s.push_str(l);
        s.push('\n');
        tras = titulo;
    }
    s.into()
}

#[cfg(test)]
mod pruebas {
    use super::*;

    #[test]
    fn el_titulo_no_lleva_el_codigo_del_archivo() {
        let m = Metadatos::default();
        assert_eq!(titulo(&m, "Sin encabezados.", "/x/originales/46a03ac9fc6a-Notas de Pérez 2019.txt"), "Notas de Pérez 2019");
        assert_eq!(titulo(&m, "", "covid-19 en mayores.txt"), "covid-19 en mayores");
        assert_eq!(sin_codigo("46A03AC9FC6A-Notas"), "46A03AC9FC6A-Notas", "la huella va en minúsculas");
    }

    #[test]
    fn un_titulo_pegado_a_su_parrafo() {
        assert_eq!(separar_titulos("# Uno\n\n## Método\nSe hizo así.\nY así.\n## Resultados\nSalió."), "# Uno\n\n## Método\n\nSe hizo así.\nY así.\n\n## Resultados\n\nSalió.\n");
        for igual in ["Sin títulos.\nNada.", "#etiqueta de Obsidian\ntexto", "```\n# comentario\nx = 1\n```\n"] {
            assert_eq!(separar_titulos(igual), igual);
        }
        let v = crate::texto::trocear_borrador("# Tesis\n\n## Método\nParticiparon 48 personas mayores de la ciudad.\n## Resultados\nEl propósito se asoció con más bienestar.", 900);
        assert_eq!(v.iter().map(|p| p.seccion.as_str()).collect::<Vec<_>>(), ["Método", "Resultados"]);
    }
}
