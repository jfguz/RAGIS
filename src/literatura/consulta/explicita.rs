//! La búsqueda con todo escrito, para las bases que solo entienden AND, OR y NOT entre cada palabra (Scopus, Web of Science).
use super::{Consulta, Pieza};

/// Palabras vacías: entre AND harían que no saliera nada.
const SOBRAN: &[&str] = &[
    "a", "al", "an", "and", "at", "by", "con", "da", "das", "de", "del", "do", "dos", "e", "el", "em", "en", "for", "from", "in", "is", "la", "las", "los", "na", "near", "no", "not", "o", "of", "on", "or", "para", "por", "pre", "same", "su", "sus",
    "the", "to", "u", "un", "una", "uma", "w", "with", "within", "y",
];

/// Un nivel de paréntesis: el texto y si lleva dentro más de una pieza.
fn nivel(v: &[Pieza], i: &mut usize, no: &str) -> (String, bool) {
    let mut ramas: Vec<(Vec<String>, Vec<String>)> = vec![Default::default()];
    let mut negar = false;
    while let Some(p) = v.get(*i) {
        *i += 1;
        let t = match p {
            Pieza::Cierra => break,
            Pieza::Y => continue,
            Pieza::O => {
                ramas.push(Default::default());
                negar = false;
                continue;
            }
            Pieza::No => {
                negar = true;
                continue;
            }
            Pieza::Abre => match nivel(v, i, no) {
                (t, true) => format!("({t})"),
                (t, false) => t,
            },
            Pieza::Frase(f) => format!("\"{}\"", limpia(f)),
            Pieza::Palabra(w) if SOBRAN.contains(&w.to_lowercase().as_str()) => continue,
            Pieza::Palabra(w) => limpia(w),
        };
        if !t.is_empty() {
            let r = ramas.last_mut().expect("siempre hay una rama");
            if negar { r.1.push(t) } else { r.0.push(t) }
        }
        negar = false;
    }
    // una rama que solo niega («NOT x») pediría la base entera
    let v: Vec<(String, bool)> = ramas
        .into_iter()
        .filter(|r| !r.0.is_empty())
        .map(|(si, negadas)| (si.join(" AND ") + &negadas.iter().map(|n| format!(" {no} {n}")).collect::<String>(), si.len() + negadas.len() > 1))
        .collect();
    match v.len() {
        0 => (String::new(), false),
        1 => v[0].clone(),
        _ => (v.iter().map(|(t, varias)| if *varias { format!("({t})") } else { t.clone() }).collect::<Vec<_>>().join(" OR "), true),
    }
}

fn limpia(s: &str) -> String {
    s.chars().map(|c| if c.is_alphanumeric() || "-*?'’ ".contains(c) { c } else { ' ' }).collect::<String>().split_whitespace().collect::<Vec<_>>().join(" ")
}

impl Consulta {
    /// «a b OR c» → «(a AND b) OR c». `no` es como niega cada base.
    pub fn explicita(&self, no: &str) -> String {
        nivel(&self.piezas, &mut 0, no).0
    }
}
