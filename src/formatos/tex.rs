//! El texto de un campo de BibTeX: de las órdenes de LaTeX a letras corrientes, y al revés.
use unicode_normalization::UnicodeNormalization;

/// Órdenes que son un signo.
const SIGNOS: &[(&str, &str)] = &[
    ("ss", "ß"), ("o", "ø"), ("O", "Ø"), ("l", "ł"), ("L", "Ł"), ("ae", "æ"), ("AE", "Æ"), ("oe", "œ"), ("OE", "Œ"), ("aa", "å"), ("AA", "Å"), ("i", "ı"), ("j", "ȷ"), ("dh", "ð"), ("DH", "Ð"), ("dj", "đ"), ("DJ", "Đ"),
    ("th", "þ"), ("TH", "Þ"), ("ng", "ŋ"), ("NG", "Ŋ"), ("textendash", "–"), ("textemdash", "—"), ("textquoteleft", "‘"), ("textquoteright", "’"), ("textquotesingle", "'"), ("textquotedblleft", "“"), ("textquotedblright", "”"),
    ("textquotedbl", "\""), ("quotedblbase", "„"), ("quotesinglbase", "‚"), ("guillemotleft", "«"), ("guillemotright", "»"), ("guillemetleft", "«"), ("guillemetright", "»"), ("flqq", "«"), ("frqq", "»"), ("textless", "<"), ("textgreater", ">"),
    ("textbackslash", "\\"), ("backslash", "\\"), ("textbar", "|"), ("textasciitilde", "~"), ("textasciicircum", "^"), ("textasciigrave", "`"), ("textunderscore", "_"), ("textbraceleft", "{"), ("textbraceright", "}"), ("lbrace", "{"), ("rbrace", "}"),
    ("textdollar", "$"), ("textasteriskcentered", "*"), ("textbullet", "•"), ("textperiodcentered", "·"), ("cdot", "·"), ("textregistered", "®"), ("textcopyright", "©"), ("copyright", "©"), ("texttrademark", "™"), ("textdegree", "°"), ("degree", "°"),
    ("textordfeminine", "ª"), ("textordmasculine", "º"), ("textexclamdown", "¡"), ("textquestiondown", "¿"), ("textsection", "§"), ("S", "§"), ("P", "¶"), ("pounds", "£"), ("textsterling", "£"), ("texteuro", "€"), ("euro", "€"),
    ("dots", "…"), ("ldots", "…"), ("textellipsis", "…"), ("LaTeX", "LaTeX"), ("TeX", "TeX"), ("textpm", "±"), ("texttimes", "×"), ("textmu", "µ"), ("textdagger", "†"), ("dag", "†"),
    ("alpha", "α"), ("beta", "β"), ("gamma", "γ"), ("delta", "δ"), ("epsilon", "ε"), ("varepsilon", "ε"), ("zeta", "ζ"), ("eta", "η"), ("theta", "θ"), ("iota", "ι"), ("kappa", "κ"), ("lambda", "λ"), ("mu", "μ"), ("nu", "ν"), ("xi", "ξ"),
    ("pi", "π"), ("rho", "ρ"), ("sigma", "σ"), ("tau", "τ"), ("upsilon", "υ"), ("phi", "φ"), ("varphi", "φ"), ("chi", "χ"), ("psi", "ψ"), ("omega", "ω"), ("Gamma", "Γ"), ("Delta", "Δ"), ("Theta", "Θ"), ("Lambda", "Λ"), ("Xi", "Ξ"),
    ("Pi", "Π"), ("Sigma", "Σ"), ("Phi", "Φ"), ("Psi", "Ψ"), ("Omega", "Ω"), ("leq", "≤"), ("le", "≤"), ("geq", "≥"), ("ge", "≥"), ("neq", "≠"), ("ne", "≠"), ("approx", "≈"), ("sim", "∼"), ("times", "×"), ("pm", "±"), ("ast", "*"),
    ("infty", "∞"), ("rightarrow", "→"), ("to", "→"), ("leftarrow", "←"), ("sqrt", "√"),
];
/// Las que solo dan formato: se quedan con lo que llevan dentro.
const FORMATO: &[&str] = &[
    "textit", "emph", "textbf", "textsc", "textrm", "textsf", "texttt", "textup", "textnormal", "textsl", "underline", "enquote", "mkbibquote", "mkbibemph", "ensuremath", "mathrm", "mathit", "mathbf", "mathsf", "mathcal", "text", "mbox", "hbox",
    "url", "path", "nolinkurl", "itshape", "bfseries", "scshape", "upshape", "normalfont", "it", "bf", "em", "sc", "rm", "sf", "tt", "sl", "small", "footnotesize", "relax", "protect", "noopsort", "selectlanguage", "foreignlanguage", "left", "right",
];

/// El signo que se pone encima o debajo de la letra que sigue.
fn acento(c: &str) -> Option<char> {
    Some(match c {
        "'" => '\u{301}', "`" => '\u{300}', "^" => '\u{302}', "\"" => '\u{308}', "~" => '\u{303}', "=" => '\u{304}', "." => '\u{307}', "u" => '\u{306}', "v" => '\u{30c}', "H" => '\u{30b}', "c" => '\u{327}', "k" => '\u{328}', "r" => '\u{30a}',
        "b" => '\u{331}', "d" => '\u{323}',
        _ => return None,
    })
}

fn volada(c: char, arriba: bool) -> char {
    const ARRIBA: [char; 10] = ['⁰', '¹', '²', '³', '⁴', '⁵', '⁶', '⁷', '⁸', '⁹'];
    match c.to_digit(10) {
        Some(n) if arriba => ARRIBA[n as usize],
        Some(n) => char::from_u32(0x2080 + n).unwrap_or(c),
        None => c,
    }
}

/// Lo que va detrás de una orden: un grupo entre llaves, otra orden o una letra. Devuelve (qué es, dónde sigue).
fn argumento(cs: &[char], mut i: usize) -> (&[char], usize) {
    while cs.get(i).is_some_and(|c| c.is_whitespace()) {
        i += 1;
    }
    match cs.get(i) {
        Some('{') => {
            let mut nivel = 0usize;
            for (k, c) in cs.iter().enumerate().skip(i) {
                match c {
                    '{' => nivel += 1,
                    '}' => {
                        nivel -= 1;
                        if nivel == 0 {
                            return (&cs[i + 1..k], k + 1);
                        }
                    }
                    _ => {}
                }
            }
            (&cs[i + 1..], cs.len())
        }
        Some('\\') => {
            let letras = cs[i + 1..].iter().take_while(|c| c.is_ascii_alphabetic()).count().max(1);
            let fin = (i + 1 + letras).min(cs.len());
            (&cs[i..fin], fin)
        }
        Some('}') | None => (&[], i),
        Some(_) => (&cs[i..=i], i + 1),
    }
}

/// «Garc{\'\i}a» → «García»; «{\textquotedblleft}ciego{\textquotedblright}» → «“ciego”»; «$\alpha$ = .85 \& 5\,\%» → «α = .85 & 5 %».
pub fn a_texto(s: &str) -> String {
    let cs: Vec<char> = s.chars().collect();
    let t: String = pasar(&cs, 0).nfc().collect();
    t.split_whitespace().collect::<Vec<_>>().join(" ")
}

fn pasar(cs: &[char], hondo: usize) -> String {
    let mut s = String::new();
    let mut i = 0;
    while let Some(&c) = cs.get(i) {
        let igual = |n: usize| cs[i..].iter().take_while(|x| **x == c).count() >= n;
        i += match c {
            '\\' => {
                i = orden(cs, i + 1, hondo, &mut s);
                continue;
            }
            '{' | '}' => 1,
            '~' => { s.push(' '); 1 }
            '$' => {
                // solo es una fórmula si se cierra y lleva algo de fórmula: «$5 y $6» son precios
                let fin = cs[i + 1..].iter().take(300).position(|x| *x == '$');
                match fin.map(|f| &cs[i + 1..i + 1 + f]).filter(|d| hondo < 8 && !d.is_empty() && (d.iter().any(|x| "\\^_{=<>".contains(*x)) || d.iter().all(|x| x.is_alphabetic()) && d.len() < 4)) {
                    Some(d) => { s.push_str(&formula(d, hondo + 1)); d.len() + 2 }
                    None => { s.push('$'); 1 }
                }
            }
            '-' if igual(3) => { s.push('—'); 3 }
            '-' if igual(2) => { s.push('–'); 2 }
            '`' if igual(2) => { s.push('“'); 2 }
            '\'' if igual(2) => { s.push('”'); 2 }
            _ => { s.push(c); 1 }
        };
    }
    s
}

/// Dentro de `$…$`: exponentes y subíndices.
fn formula(cs: &[char], hondo: usize) -> String {
    let mut s = String::new();
    let mut i = 0;
    while let Some(&c) = cs.get(i) {
        match c {
            '^' | '_' => {
                let (d, sigue) = argumento(cs, i + 1);
                s.extend(pasar(d, hondo).chars().map(|x| volada(x, c == '^')));
                i = sigue.max(i + 1);
            }
            '\\' => i = orden(cs, i + 1, hondo, &mut s),
            '{' | '}' => i += 1,
            _ => { s.push(c); i += 1; }
        }
    }
    s
}

/// Lo que sigue a una barra. Devuelve dónde continúa.
fn orden(cs: &[char], i: usize, hondo: usize, s: &mut String) -> usize {
    let Some(&c) = cs.get(i) else { return i };
    let con_acento = |marca: char, desde: usize, s: &mut String| {
        let (d, sigue) = argumento(cs, desde);
        let dentro = if hondo < 8 { pasar(d, hondo + 1) } else { d.iter().collect() };
        let mut v = dentro.chars();
        match v.next() {
            Some(l) => {
                s.push(match l { 'ı' => 'i', 'ȷ' => 'j', l => l });
                s.push(marca);
                s.push_str(v.as_str());
            }
            None if marca == '\u{303}' => s.push('~'),
            None if marca == '\u{302}' => s.push('^'),
            None => {}
        }
        sigue
    };
    if !c.is_ascii_alphabetic() {
        if let Some(m) = acento(&c.to_string()) {
            return con_acento(m, i + 1, s);
        }
        match c {
            '\\' | ',' | ';' | ':' | ' ' | '\n' | '\t' => s.push(' '),
            '-' | '/' | '!' | '(' | ')' | '[' | ']' => {}
            c => s.push(c), // «\&», «\%», «\{»
        }
        return i + 1;
    }
    let nombre: String = cs[i..].iter().take_while(|c| c.is_ascii_alphabetic()).collect();
    let tras = i + nombre.len();
    if let Some(m) = acento(&nombre) {
        return con_acento(m, tras, s);
    }
    // LaTeX se come los espacios que siguen a una orden
    let sigue = tras + cs[tras..].iter().take_while(|c| c.is_whitespace()).count();
    match nombre.as_str() {
        "textsuperscript" | "textsubscript" if hondo < 8 => {
            let (d, fin) = argumento(cs, tras);
            s.extend(pasar(d, hondo + 1).chars().map(|x| volada(x, nombre == "textsuperscript")));
            return fin;
        }
        n if FORMATO.contains(&n) => {}
        n => match SIGNOS.iter().find(|x| x.0 == n) {
            Some(x) => s.push_str(x.1),
            // una orden que no se conoce: mejor su nombre que perder lo que decía
            None => { s.push_str(n); return tras; }
        },
    }
    sigue
}

/// Una dirección o un DOI: van tal cual, pero hay quien los escapa.
pub fn literal(s: &str) -> String {
    let mut t = s.trim().to_string();
    while let Some(d) = super::personas::entre_llaves(&t) {
        t = d.to_string();
    }
    if let Some(d) = t.strip_prefix("\\url{").and_then(|x| x.strip_suffix('}')) {
        t = d.to_string();
    }
    for (de, a) in [("{\\textasciitilde}", "~"), ("\\textasciitilde{}", "~"), ("\\textasciitilde ", "~"), ("\\textasciitilde", "~"), ("\\~{}", "~"), ("{\\_}", "_"), ("\\_", "_"), ("\\&", "&"), ("\\%", "%"), ("\\#", "#"), ("\\$", "$"), ("\\{", "{"), ("\\}", "}")] {
        t = t.replace(de, a);
    }
    t.split_whitespace().collect::<Vec<_>>().join(" ")
}

/// Un texto corriente, listo para ir entre llaves en un `.bib`: con las llaves siempre a juego.
pub fn escapar(s: &str) -> String {
    let mut o = String::with_capacity(s.len() + 8);
    for c in s.chars() {
        match c {
            '&' | '%' | '$' | '#' | '_' => { o.push('\\'); o.push(c); }
            '\\' => o.push_str("{\\textbackslash}"),
            '{' => o.push_str("{\\textbraceleft}"),
            '}' => o.push_str("{\\textbraceright}"),
            '~' => o.push_str("{\\textasciitilde}"),
            '^' => o.push_str("{\\textasciicircum}"),
            c if c.is_control() => o.push(' '),
            c => o.push(c),
        }
    }
    // dos guiones seguidos serían una raya, y dos comillas simples, unas dobles
    o.replace("--", "-{}-").replace("''", "'{}'").replace("``", "`{}`")
}

/// Las siglas de un título y lo que tiene su propia forma, entre llaves: BibTeX pone en minúscula lo demás («Escala {PIL} en
/// {COVID-19}») y los estilos en inglés, en mayúscula («{p53}», «{pH}»).
pub fn con_siglas(s: &str) -> String {
    s.split(' ')
        .map(|p| {
            let mut c = p.chars().skip_while(|c| !c.is_alphanumeric());
            let minuscula = c.next().is_some_and(char::is_lowercase);
            let sigla = c.any(|c| c.is_uppercase() || minuscula && c.is_ascii_digit()) && !p.contains(['{', '}', '\\', '$']);
            if sigla { format!("{{{p}}}") } else { p.to_string() }
        })
        .collect::<Vec<_>>()
        .join(" ")
}

#[cfg(test)]
mod pruebas {
    use super::*;

    #[test]
    fn de_latex_a_letras() {
        for (t, bien) in [
            (r#"M{\"u}ller, J{\"o}rg"#, "Müller, Jörg"), (r"{\v S}ev{\v c}{\'i}k", "Ševčík"), (r"{\O}deg{\aa}rd, K{\aa}re", "Ødegård, Kåre"), (r"Erd{\H{o}}s", "Erdős"), (r"{\L}ukasz", "Łukasz"), (r"Garc{\'\i}a Mu{\~n}oz", "García Muñoz"),
            (r"Fran{\c c}ois \c{C}elik", "François Çelik"), (r"N\'{u}\~{n}ez, Jos\'e", "Núñez, José"), (r"\textit{Panax ginseng} y \emph{Pan}", "Panax ginseng y Pan"), (r"{\itshape Homo sapiens}: un 10\,\%", "Homo sapiens: un 10 %"),
            (r"{\textquotedblleft}ciego{\textquotedblright}", "“ciego”"), (r"p {\textless} .05", "p < .05"), ("``dobles'' --- uno--dos", "“dobles” — uno–dos"), (r"$\alpha$ = .85, $\chi^2$, H$_2$O, CO\textsubscript{2}", "α = .85, χ², H₂O, CO₂"),
            ("cuesta $5 y $6", "cuesta $5 y $6"), (r"a \& b \_ c \# d \$ e \{f\}", "a & b _ c # d $ e {f}"), (r#"M\"{\i} \~{} \^{}"#, "Mï ~ ^"), (r"\desconocida{x}", "desconocidax"), ("Meaning in {L}ife", "Meaning in Life"),
            (r"Stra{\ss}e in {\'E}vora", "Straße in Évora"), (r"un\ espacio~duro", "un espacio duro"), ("\\", ""),
        ] {
            assert_eq!(a_texto(t), bien, "{t}");
        }
        // miles de órdenes una dentro de otra no lo tumban
        assert!(!a_texto(&format!("{}a{}", "\\'{".repeat(50_000), "}".repeat(50_000))).is_empty());
        assert_eq!(literal(r"https://e.org/a\_b?x=1\&y=2{\textasciitilde}z%20"), "https://e.org/a_b?x=1&y=2~z%20");
        assert_eq!(literal(r"\url{https://e.org/a_b}"), "https://e.org/a_b");
        assert_eq!(literal("{{10.1/a_b}}"), "10.1/a_b");
    }

    #[test]
    fn de_letras_a_latex_y_vuelta() {
        for t in ["Un {título}, 100 % de a_b, C# y $5 \\ barra ~ tilde ^ gorro & más", "Llave } suelta { cruzada", "uno -- dos", "«ñ» ‘x’ “y” α ≤ β 王", "a) primero, b) (segundo"] {
            let e = escapar(t);
            assert_eq!(a_texto(&e), t, "{e}");
            assert_eq!(e.matches('{').count(), e.matches('}').count());
            assert_eq!(a_texto(&con_siglas(&e)), t);
        }
        assert_eq!(con_siglas("Escala PIL en la COVID-19 de McAdams"), "Escala {PIL} en la {COVID-19} de {McAdams}");
    }
}
