//! Las partes de una obra que la traducción española de los estilos deja en inglés: «Table 3» → «Tabla 3».
use super::*;

/// Cada nombre en inglés, entero, corto y en plural, con el suyo en español.
const PARTES: &[(Locator, &[(&str, &str)])] = &[
    (Locator::Table, &[("tables", "tablas"), ("table", "tabla"), ("tbls.", "tablas"), ("tbl.", "tabla")]),
    (Locator::Appendix, &[("appendices", "apéndices"), ("appendix", "apéndice"), ("apps.", "apénds."), ("app.", "apénd.")]),
    (Locator::ArticleLocator, &[("articles", "artículos"), ("article", "artículo")]),
    (Locator::Act, &[("acts", "actos"), ("act", "acto")]),
    (Locator::Equation, &[("equations", "ecuaciones"), ("equation", "ecuación"), ("eqs.", "ecs."), ("eq.", "ec.")]),
    (Locator::Elocation, &[("locations", "ubicaciones"), ("location", "ubicación"), ("locs.", "ubics."), ("loc.", "ubic.")]),
    (Locator::Rule, &[("rules", "reglas"), ("rule", "regla")]),
    (Locator::Scene, &[("scenes", "escenas"), ("scene", "escena"), ("scs.", "escs."), ("sc.", "esc.")]),
    (Locator::Supplement, &[("supplements", "suplementos"), ("supplement", "suplemento"), ("supps.", "supls."), ("supp.", "supl.")]),
    (Locator::TitleLocator, &[("titles", "títulos"), ("title", "título"), ("tits.", "títs."), ("tit.", "tít.")]),
];

/// Pone en español el nombre de la parte que va delante de su número.
pub(super) fn en_espanol(v: &mut [Trozo], c: &Citada) {
    let Some((_, nombres)) = c.parte.and_then(|p| PARTES.iter().find(|x| x.0 == p)) else { return };
    let numero: String = c.pagina.chars().take_while(|c| c.is_alphanumeric()).collect();
    let todos = nombres.iter().map(|x| regex::escape(x.0)).collect::<Vec<_>>().join("|");
    let r = regex::Regex::new(&format!(r"(?i)(^|[^\p{{L}}])({todos})(\s+{})", regex::escape(&numero))).expect("se arma con textos escapados");
    for x in v {
        x.texto = r
            .replace(&x.texto, |m: &regex::Captures| {
                let nuevo = nombres.iter().find(|x| m[2].eq_ignore_ascii_case(x.0)).map_or("", |x| x.1);
                let mut l = nuevo.chars();
                let nuevo = if m[2].starts_with(char::is_uppercase) { l.next().map(|c| c.to_uppercase().chain(l).collect()).unwrap_or_default() } else { nuevo.to_string() };
                format!("{}{nuevo}{}", &m[1], &m[3])
            })
            .into_owned();
    }
}
