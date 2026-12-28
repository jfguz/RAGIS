//! Lectura mínima de XML (Atom de arXiv, efetch de PubMed) con expresiones regulares: lo justo para estas dos fuentes.
use regex::Regex;
use std::sync::LazyLock;

/// «&amp;» → «&», «&#233;» → «é».
pub fn decodificar(s: &str) -> String {
    let mut o = String::with_capacity(s.len());
    let mut resto = s;
    while let Some(i) = resto.find('&') {
        o.push_str(&resto[..i]);
        let tras = &resto[i..];
        match tras.find(';').filter(|&j| j <= 10) {
            Some(j) => {
                let ent = &tras[1..j];
                let car = match ent {
                    "amp" => Some('&'),
                    "lt" => Some('<'),
                    "gt" => Some('>'),
                    "quot" => Some('"'),
                    "apos" => Some('\''),
                    _ => ent
                        .strip_prefix("#x")
                        .and_then(|h| u32::from_str_radix(h, 16).ok())
                        .or_else(|| ent.strip_prefix('#').and_then(|d| d.parse().ok()))
                        .and_then(char::from_u32),
                };
                match car {
                    Some(c) => {
                        o.push(c);
                        resto = &tras[j + 1..];
                    }
                    None => {
                        o.push('&');
                        resto = &tras[1..];
                    }
                }
            }
            None => {
                o.push('&');
                resto = &tras[1..];
            }
        }
    }
    o.push_str(resto);
    o
}

/// Quita las etiquetas, decodifica y deja espacios simples.
pub fn sin_etiquetas(s: &str) -> String {
    static ESCRITAS: LazyLock<Regex> = LazyLock::new(|| re(r"(?i)</?(?:br|i|b|u|em|strong|su[bp]|p|div|span|scp|title|italic|bold|jats:[a-z-]+)(?:\s[^<>]*)?/?>"));
    let t = una_vez(s);
    // «&lt;br&gt;»: al decodificar aparece la etiqueta. Solo se quitan las conocidas, que «a<b» puede ser una desigualdad
    if !ESCRITAS.is_match(&t) {
        return t;
    }
    let t = ESCRITAS.replace_all(&t, |c: &regex::Captures| if ["br", "p", "/p", "div", "/div", "/title"].iter().any(|e| c[0][1..].to_lowercase().trim_end_matches(['>', '/', ' ']) == *e) { " " } else { "" });
    t.split_whitespace().collect::<Vec<_>>().join(" ")
}

fn una_vez(s: &str) -> String {
    let mut sal = String::new();
    let mut dentro = false;
    for (i, c) in s.char_indices() {
        match c {
            // «p < .05» no es una etiqueta: quitarla se llevaba el resto de la frase
            '<' if s[i + 1..].starts_with(|c: char| c.is_ascii_alphabetic() || "/!?".contains(c)) => {
                dentro = true;
                // «<h4>Results</h4>It fell»: el final de un título o de un párrafo separa
                if ["</h", "</p", "</title", "</jats:title", "</jats:p", "<br"].iter().any(|f| s[i..].starts_with(f)) {
                    sal.push(' ');
                }
            }
            '>' if dentro => dentro = false,
            _ if !dentro => sal.push(c),
            _ => {}
        }
    }
    // algunas editoriales lo escriben dos veces: «p &amp;lt; .05»
    decodificar(&decodificar(&sal)).split_whitespace().collect::<Vec<_>>().join(" ")
}

fn re(patron: &str) -> Regex {
    Regex::new(patron).expect("expresión válida")
}

/// Todos los `<tag …>…</tag>`: (atributos, contenido).
pub fn bloques<'a>(xml: &'a str, tag: &str) -> Vec<(&'a str, &'a str)> {
    let t = regex::escape(tag);
    re(&format!(r"(?s)<{t}((?:\s[^>]*)?)>(.*?)</{t}\s*>")).captures_iter(xml).filter_map(|c| Some((c.get(1)?.as_str(), c.get(2)?.as_str()))).collect()
}

/// Atributos de las etiquetas sin contenido `<tag a="b" />`.
pub fn simples<'a>(xml: &'a str, tag: &str) -> Vec<&'a str> {
    let t = regex::escape(tag);
    re(&format!(r"(?s)<{t}(\s[^>]*?)/>")).captures_iter(xml).filter_map(|c| c.get(1).map(|m| m.as_str())).collect()
}

/// Texto del primer `<tag>`.
pub fn texto(xml: &str, tag: &str) -> String {
    bloques(xml, tag).first().map(|(_, c)| sin_etiquetas(c)).unwrap_or_default()
}

/// Valor de un atributo dentro de un texto de atributos (`a="b" c='d'`).
pub fn atributo(attrs: &str, nombre: &str) -> String {
    let n = regex::escape(nombre);
    re(&format!(r#"(?s)\b{n}\s*=\s*(?:"([^"]*)"|'([^']*)')"#)).captures(attrs).and_then(|c| c.get(1).or(c.get(2)).map(|m| decodificar(m.as_str()))).unwrap_or_default()
}

#[cfg(test)]
mod pruebas {
    use super::*;

    #[test]
    fn entidades() {
        assert_eq!(decodificar("A &amp; B &lt;i&gt; &#233; &#x41; &desconocida; &"), "A & B <i> é A &desconocida; &");
        assert_eq!(sin_etiquetas("<p>Uno  <i>dos</i>\n&amp; tres</p>"), "Uno dos & tres");
        assert_eq!(sin_etiquetas("Vinos de altura &lt;br&gt;Wines from &lt;i&gt;high&lt;/i&gt; places, a&lt;b"), "Vinos de altura Wines from high places, a<b");
        assert_eq!(sin_etiquetas("<jats:p>all p &amp;lt; 0.001</jats:p>"), "all p < 0.001");
        // Europe PMC no escapa los «menor que» de sus resúmenes
        assert_eq!(sin_etiquetas("<h4>Results</h4>It fell (p <.05) and p<0.01 in <b>both</b> groups"), "Results It fell (p <.05) and p<0.01 in both groups");
    }

    #[test]
    fn bloques_y_atributos() {
        let x = r#"<a><entry><title>T &amp; 1</title><link href="http://x/abs" rel="alternate"/><link title="pdf" href="http://x/pdf"/></entry><entry><title>T2</title></entry></a>"#;
        let e = bloques(x, "entry");
        assert_eq!(e.len(), 2);
        assert_eq!(texto(e[0].1, "title"), "T & 1");
        let l = simples(e[0].1, "link");
        assert_eq!((l.len(), atributo(l[1], "title"), atributo(l[1], "href")), (2, "pdf".into(), "http://x/pdf".into()));
        assert_eq!(atributo(" Label=\"BACKGROUND\" x='y'", "Label"), "BACKGROUND");
        assert_eq!(atributo(" x='y'", "Label"), "");
        assert_eq!(texto("<arxiv:doi>10.1/x</arxiv:doi>", "arxiv:doi"), "10.1/x");
    }
}
