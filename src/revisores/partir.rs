//! La carta de la revista, partida en comentarios numerados (E.1, R1.1…). Nada se resume ni se pierde: cada palabra de la
//! carta queda en un comentario o en un encabezado, y una prueba lo comprueba.
use regex::Regex;
use std::sync::OnceLock;

#[derive(Debug, Clone, PartialEq, Default)]
pub struct Comentario {
    /// `E` (la editorial) o `R1`, `R2`…
    pub revisor: String,
    /// importante | menor | general | vacío
    pub tipo: &'static str,
    pub texto: String,
}

#[derive(Debug, Default)]
pub struct Partida {
    pub comentarios: Vec<Comentario>,
    /// «Reviewer 1», «Major comments»…: lo que solo separa.
    pub encabezados: Vec<String>,
}

fn re(celda: &'static OnceLock<Regex>, patron: &str) -> &'static Regex {
    celda.get_or_init(|| Regex::new(patron).expect("patrón"))
}

/// «Reviewer #2:», «Revisor B», «Comentarios del revisor 1» → `Some("2")`; sin número, `Some("")`.
fn de_revisor(l: &str) -> Option<String> {
    static RE: OnceLock<Regex> = OnceLock::new();
    let r = re(&RE, r"(?i)^[\s#*_]*(?:(?:comments?|comentarios?|report|informe|observaciones|respuesta|response)\s+(?:from|by|of|del?|de la|al?|to)\s+(?:the\s+)?)?(?:anonymous\s+)?(?:reviewer|referee|revisora?|evaluadora?|árbitr[oa]|arbitr[oa]|dictaminadora?|jurad[oa]|parecerista|avaliadora?)\s*(?:#|n\.?[º°o]?\.?|number|número)?\s*[:.]?\s*(\d{1,2}|[A-F]|one|two|three|four|uno|dos|tres|cuatro|um|dois)?\b(?:['’]s)?\s*(?:comments?|comentarios?|report|informe|\([^)]{0,60}\))?[\s:.*_\-–—]*$");
    let m = r.captures(l)?;
    let n = m.get(1).map(|x| x.as_str().to_lowercase()).unwrap_or_default();
    Some(match n.as_str() {
        "a" | "one" | "uno" | "um" => "1".into(),
        "b" | "two" | "dos" | "dois" => "2".into(),
        "c" | "three" | "tres" => "3".into(),
        "d" | "four" | "cuatro" => "4".into(),
        "e" => "5".into(),
        "f" => "6".into(),
        x => x.to_string(),
    })
}

fn de_editorial(l: &str) -> bool {
    static RE: OnceLock<Regex> = OnceLock::new();
    re(&RE, r"(?i)^[\s#*_]*(?:(?:comments?|comentarios?|observaciones|notes?|notas?)\s+(?:from|by|of|del?|de la|to)\s+(?:the\s+)?)?(?:(?:associate|handling|academic|section|managing|guest|chief)\s+)?(?:editor(?:a|ial|es|s)?(?:[- ]in[- ]chief)?)(?:\s+(?:asociad[oa]|jefe|invitad[oa]|académic[oa]))?(?:['’]s)?\s*(?:comments?|comentarios?|notes?|decision)?(?:\s+(?:to|for|para|a)\s+(?:the\s+|los\s+|las\s+|el\s+|la\s+)?(?:authors?|autor(?:es|as|a)?)(?:\(s\)|/s)?)?[\s:.*_\-–—]*$").is_match(l)
}

/// «Major comments», «Observaciones menores»: el tipo de los que siguen.
fn de_tipo(l: &str) -> Option<&'static str> {
    static RE: OnceLock<Regex> = OnceLock::new();
    let r = re(&RE, r"(?i)^[\s#*_]*(?:(major|main|essential|principal(?:es)?|mayor(?:es)?|importantes?|de fondo)|(minor|menor(?:es)?|de forma|small)|(general|overall|summary|generales|specific|detailed|específic[oa]s|especific[oa]s|additional|adicionales|other|otr[oa]s))?\s*(?:comments?|issues?|points?|concerns?|revisions?|remarks?|comentarios?|observaciones|cambios|puntos|aspectos|sugerencias|suggestions?)?\s*(major|main|principales|mayores|importantes|generales|específicos|específicas|specific)?\s*(menores|minor)?[\s:.*_\-–—]*$");
    let m = r.captures(l)?;
    if m.iter().skip(1).all(|x| x.is_none()) {
        return None;
    }
    let ultimo = m.get(4).map(|x| x.as_str().to_lowercase()).unwrap_or_default();
    Some(if m.get(2).is_some() || m.get(5).is_some() {
        "menor"
    } else if m.get(1).is_some() || matches!(ultimo.as_str(), "major" | "main" | "principales" | "mayores" | "importantes") {
        "importante"
    } else {
        ""
    })
}

/// Un encabezado que no dice de quién es ni de qué tipo: «Comments to the Author».
fn neutro(l: &str) -> bool {
    static RE: OnceLock<Regex> = OnceLock::new();
    re(&RE, r"(?i)^[\s#*_]*(?:reviewers?['’]?s?\s+comments?|comments?|comentarios?|observaciones|review|revisión)\s*(?:(?:to|for|para|a)\s+(?:the\s+|los\s+|las\s+|el\s+|la\s+)?(?:authors?|autor(?:es|as|a)?)(?:\(s\)|/s)?)?(?:\s+and\s+editor)?[\s:.*_\-–—]*$").is_match(l) && !l.trim().is_empty()
}

/// Número con el que empieza un punto: «3.», «(3)», «3)», «Comment 3:», «Q3.»
fn numero(l: &str) -> Option<usize> {
    static RE: OnceLock<Regex> = OnceLock::new();
    let m = re(&RE, r"(?i)^\s*(?:(?:comment|point|question|comentario|punto|observación|pregunta|q|c)\s*#?\s*(\d{1,2})\s*[.):\-–—]?|\(?(\d{1,2})\s*(?:[.)]|[:\-–—]\s))\s*\S").captures(l)?;
    let n = m.get(1).or(m.get(2))?;
    // «0.05» o «3.2 veces» no abren un punto
    let sigue = l[n.end()..].chars().nth(1);
    (!(l[n.end()..].starts_with('.') && sigue.is_some_and(|c| c.is_ascii_digit()))).then(|| n.as_str().parse().ok()).flatten()
}

/// ¿Pide algo este párrafo? El saludo de la revista no lleva respuesta, salvo que dé un plazo o un encargo.
fn pide(l: &str) -> bool {
    static RE: OnceLock<Regex> = OnceLock::new();
    re(&RE, r"(?i)\?|\b(?:please|kindly|should|must|could you|would you|(?:you|we) (?:need|ask|require|request)\w*|address|clarify|within \d+|deadline|no later than|by \d{1,2}|por favor|deb(?:e|en|erá|ería|erían)|rogamos|le pedimos|solicit\w+|necesit\w+|hay que|hace falta|incluy[ae]n?|aclar[ae]n?|plazo|antes del?|em até|solicitamos|prazo)\b").is_match(l)
}

fn vineta(l: &str) -> bool {
    let t = l.trim_start();
    ["- ", "• ", "* ", "– ", "— ", "· ", "▪ ", "◦ "].iter().any(|v| t.starts_with(v)) || t.starts_with('•')
}

/// Párrafos: por líneas en blanco si las hay; si no, cada línea (así pega Word). Un renglón cortado por el correo se une.
fn parrafos(t: &str) -> Vec<String> {
    let t = t.replace("\r\n", "\n").replace('\r', "\n").replace('\u{a0}', " ");
    let mut v: Vec<String> = vec![];
    let mut nuevo = true;
    // el correo corta los renglones: casi todos miden lo mismo, menos de 100 letras, y acaban a media frase
    let largas: Vec<usize> = t.lines().map(|l| l.trim().chars().count()).filter(|n| *n > 45).collect();
    let cortado = largas.len() > 3 && largas.iter().filter(|n| **n <= 100).count() * 10 > largas.len() * 9;
    for l in t.lines() {
        let l = l.trim();
        if l.is_empty() {
            nuevo = true;
            continue;
        }
        let abre = de_revisor(l).is_some() || de_editorial(l) || de_tipo(l).is_some() || neutro(l) || numero(l).is_some() || vineta(l);
        let encabezaba = v.last().is_some_and(|a: &String| de_revisor(a).is_some() || de_editorial(a) || de_tipo(a).is_some() || neutro(a));
        match v.last_mut() {
            Some(a) if !nuevo && !abre && !encabezaba && cortado => {
                a.push(' ');
                a.push_str(l);
            }
            _ => v.push(l.to_string()),
        }
        nuevo = false;
    }
    v
}

pub fn partir(t: &str) -> Partida {
    let ps = parrafos(t);
    let mut sal = Partida::default();
    // cada tramo es de una persona; dentro se decide cómo separa sus puntos
    let mut tramos: Vec<(String, &'static str, Vec<String>)> = vec![("E".into(), "", vec![])];
    let mut revisores = 0;
    for p in ps {
        if let Some(n) = de_revisor(&p) {
            let n = n.parse().unwrap_or(revisores + 1);
            revisores = n;
            tramos.push((format!("R{n}"), "", vec![]));
        } else if de_editorial(&p) {
            tramos.push(("E".into(), "", vec![]));
        } else if let Some(x) = de_tipo(&p) {
            let quien = tramos.last().map(|x| x.0.clone()).unwrap_or_default();
            tramos.push((quien, x, vec![]));
        } else if !neutro(&p) {
            tramos.last_mut().expect("siempre hay uno").2.push(p);
            continue;
        }
        sal.encabezados.push(p);
    }
    // lo que va antes de los puntos (el saludo, la opinión general) queda junto: casi nunca pide nada, y se puede partir
    let presenta = |i: usize| -> bool {
        let hay_mas = tramos.len() > 1;
        let suyos_despues = tramos[i + 1..].iter().take_while(|t| t.0 == tramos[i].0).any(|t| !t.1.is_empty() && !t.2.is_empty());
        tramos[i].1.is_empty() && ((i == 0 && hay_mas) || suyos_despues)
    };
    let presentan: Vec<bool> = (0..tramos.len()).map(presenta).collect();
    // de la carta de la revista, lo que solo saluda o da la noticia no es un comentario que contestar
    if presentan[0] && !tramos[0].2.iter().any(|p| numero(p).is_some() || vineta(p)) {
        let (piden, saludan) = std::mem::take(&mut tramos[0].2).into_iter().partition(|p| pide(p));
        tramos[0].2 = piden;
        let resto: Vec<String> = saludan;
        sal.encabezados.extend(resto);
    }
    for ((quien, tipo, v), presentacion) in tramos.into_iter().zip(presentan) {
        if v.is_empty() {
            continue;
        }
        if presentacion && !v.iter().any(|p| numero(p) == Some(1)) {
            sal.comentarios.push(Comentario { revisor: quien, tipo: "general", texto: v.join("\n\n") });
            continue;
        }
        let numerado = v.iter().any(|p| numero(p) == Some(1)) || v.iter().filter(|p| numero(p).is_some()).count() > 1;
        let con_vinetas = !numerado && v.iter().filter(|p| vineta(p)).count() > 1;
        let mut anterior = 0;
        let mut abierto = false;
        let desde = sal.comentarios.len();
        for p in v {
            let empieza = if numerado {
                // solo la numeración que sigue: un «4.» suelto dentro del punto 1 es parte de él
                match numero(&p) {
                    Some(n) if n == anterior + 1 || n == 1 || (anterior > 0 && n == anterior + 2) => {
                        anterior = n;
                        true
                    }
                    _ => false,
                }
            } else {
                !con_vinetas || vineta(&p)
            };
            if empieza || sal.comentarios.len() == desde {
                abierto = empieza;
                let general = !empieza;
                sal.comentarios.push(Comentario { revisor: quien.clone(), tipo: if general { "general" } else { tipo }, texto: p });
            } else if !abierto && !numerado && !con_vinetas {
                sal.comentarios.push(Comentario { revisor: quien.clone(), tipo, texto: p });
            } else if let Some(c) = sal.comentarios.last_mut() {
                c.texto.push_str("\n\n");
                c.texto.push_str(&p);
            }
        }
    }
    sal
}

#[cfg(test)]
mod pruebas {
    use super::*;

    const CARTA: &str = "Dear Dr. Rivas,\n\nYour manuscript has been reviewed. We invite a major revision.\n\nEditor's comments:\nPlease shorten the abstract to 250 words.\n\nReviewer #1:\n\nThis is an interesting study.\n\nMajor comments\n1. The sample is small (n = 48). The effect of 0.05 may be\nunstable.\n\nCould the authors report power?\n2) The authors claim that purpose reduces mortality, but the design is cross-sectional.\n\nMinor comments:\n1. Typo in line 34.\n2. Table 2 lacks units.\n\nReviewer 2\n- Cite Steger (2006).\n- Clarify the scale used.\n  4. This is not a point.\n";

    fn palabras(t: &str) -> Vec<String> {
        t.split_whitespace().map(String::from).collect()
    }

    #[test]
    fn cada_comentario_con_su_revisor_y_su_tipo() {
        let p = partir(CARTA);
        let v: Vec<(&str, &str, &str)> = p.comentarios.iter().map(|c| (c.revisor.as_str(), c.tipo, c.texto.split_whitespace().next().unwrap())).collect();
        assert_eq!(v, vec![("E", "", "Please"), ("R1", "general", "This"), ("R1", "importante", "1."), ("R1", "importante", "2)"), ("R1", "menor", "1."), ("R1", "menor", "2."), ("R2", "", "-"), ("R2", "", "-")]);
        assert!(p.comentarios[2].texto.ends_with("Could the authors report power?"), "{}", p.comentarios[2].texto);
        // con un plazo, el saludo sigue fuera y el encargo queda
        let p = partir("Dear Dr. Rivas,\n\nWe are pleased to tell you the news.\n\nPlease return the revision within 30 days.\n\nReviewer 1\nShort paper.");
        assert_eq!(p.comentarios.iter().map(|c| c.texto.as_str()).collect::<Vec<_>>(), ["Please return the revision within 30 days.", "Short paper."]);
    }

    #[test]
    fn no_se_pierde_ni_una_palabra() {
        for t in [CARTA, "Revisor 1\nEl título no dice el diseño.\nFalta el tamaño del efecto.\nRevisor B:\nComentarios generales\nBuen trabajo.\n1. Falta 3.2 de la guía.\n5. Suelto.\n2. Otro.", "Solo un párrafo sin nada."] {
            let p = partir(t);
            let mut sale: Vec<String> = p.comentarios.iter().flat_map(|c| palabras(&c.texto)).chain(p.encabezados.iter().flat_map(|e| palabras(e))).collect();
            let mut entra = palabras(t);
            sale.sort();
            entra.sort();
            assert_eq!(sale, entra);
        }
    }

    #[test]
    fn encabezados_en_varios_idiomas() {
        for (l, n) in [("Reviewer #2:", "2"), ("**Reviewer 1**", "1"), ("Comentarios del revisor 3", "3"), ("Referee B", "2"), ("REVISOR UNO", "1"), ("Reviewer: 4", "4"), ("Reviewer 1's comments:", "1"), ("Reviewer 2 (Comments to the Author):", "2")] {
            assert_eq!(de_revisor(l).as_deref(), Some(n), "{l}");
        }
        for l in ["Reviewer 1 raised an excellent point about the sample.", "The reviewer is right."] {
            assert_eq!(de_revisor(l), None, "{l}");
        }
        assert_eq!((de_tipo("Observaciones menores:"), de_tipo("Major issues"), de_tipo("Specific comments"), de_tipo("Major revisions are needed here.")), (Some("menor"), Some("importante"), Some(""), None));
        assert!(de_editorial("Associate Editor Comments:") && de_editorial("Associate Editor Comments to Author:") && de_editorial("Comentarios del editor") && !de_editorial("The editor asks for a new title."));
        assert_eq!((numero("0.05 was used"), numero("(3) Falta"), numero("Comment 4: x"), numero("12 personas")), (None, Some(3), Some(4), None));
    }
}
