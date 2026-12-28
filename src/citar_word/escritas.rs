//! Las citas escritas a mano, «(Soto y Vega, 2020, p. 5)» o «Soto et al. (2020)», que solo pueden ser una obra de la
//! biblioteca. Se compara con la firma que esa obra lleva en el texto; ante la duda, no se tocan.
use super::Obra;
use crate::citar::lector::{parte, Una};
use crate::formatos::Referencia;
use regex::Regex;
use std::collections::HashMap;
use std::sync::LazyLock;

static PARENTESIS: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"\(([^()]{0,400})\)").expect("expresión fija"));
static CON_AUTOR: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"^\s*(?:((?i:v[ée]ase(?: tambi[ée]n)?|ver|cf\.|p\. ?ej\.,?|por ejemplo,?|see(?: also)?|e\.g\.,?))\s+)?(\p{L}.*?),?\s+((?:18|19|20)\d{2}[a-z]?|s\. ?f\.|n\. ?d\.)(?:\s*,\s*(.+?))?\s*$").expect("expresión fija"));
static SOLO_ANIO: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"^\s*((?:18|19|20)\d{2}[a-z]?|s\. ?f\.|n\. ?d\.)(?:\s*,\s*(.+?))?\s*$").expect("expresión fija"));

pub struct Firmas(HashMap<(String, Option<i64>), Vec<usize>>);

fn llana(t: &str) -> String {
    crate::texto::normalizar(&t.replace('&', "y")).split(|c: char| !c.is_alphanumeric()).filter(|x| !x.is_empty()).map(|x| if matches!(x, "and" | "e") { "y" } else { x }).collect::<Vec<_>>().join(" ")
}

enum Cual {
    Una(usize),
    Varias,
    Ninguna,
}

impl Firmas {
    pub fn de(refs: &[Referencia]) -> Self {
        let mut m: HashMap<_, Vec<usize>> = HashMap::new();
        for (i, r) in refs.iter().enumerate().filter(|x| !x.1.autores.trim().is_empty()) {
            m.entry((llana(&crate::citar::en_la_frase(r, "es")), r.anio)).or_default().push(i);
        }
        Firmas(m)
    }

    fn cual(&self, nombre: &str, anio: &str) -> Cual {
        // con letra, «2020a», no se sabe cuál es de las dos
        let n: String = anio.chars().take_while(char::is_ascii_digit).collect();
        match self.0.get(&(llana(nombre), n.parse().ok())).map(Vec::as_slice) {
            Some([i]) => Cual::Una(*i),
            Some(_) => Cual::Varias,
            None => Cual::Ninguna,
        }
    }

    /// (desde, hasta, obras) de cada cita que se reconoce entera.
    pub fn buscar(&self, t: &str, avisos: &mut Vec<String>) -> Vec<(usize, usize, Vec<Obra>)> {
        let mut v = vec![];
        for m in PARENTESIS.captures_iter(t) {
            let (Some(todo), dentro) = (m.get(0), &m[1]) else { continue };
            let mut dudosa = false;
            if let Some(a) = SOLO_ANIO.captures(dentro) {
                let Some((desde, i)) = self.nombre_antes(&t[..todo.start()], &a[1], &mut dudosa) else {
                    if dudosa {
                        avisos.push(varias(&t[todo.start()..todo.end()]));
                    }
                    continue;
                };
                v.push((desde, todo.end(), vec![(i, una("", a.get(2).map_or("", |x| x.as_str()), true))]));
                continue;
            }
            let obras: Option<Vec<Obra>> = dentro
                .split(';')
                .map(|p| {
                    let c = CON_AUTOR.captures(p)?;
                    match self.cual(&c[2], &c[3]) {
                        Cual::Una(i) => Some((i, una(c.get(1).map_or("", |x| x.as_str()), c.get(4).map_or("", |x| x.as_str()), false))),
                        Cual::Varias => {
                            dudosa = true;
                            None
                        }
                        Cual::Ninguna => None,
                    }
                })
                .collect();
            match obras {
                Some(o) => v.push((todo.start(), todo.end(), o)),
                None if dudosa => avisos.push(varias(todo.as_str())),
                None => {}
            }
        }
        v
    }

    /// «Según Soto y Vega (2020)»: las palabras de delante que son la firma de una obra de ese año.
    fn nombre_antes(&self, antes: &str, anio: &str, dudosa: &mut bool) -> Option<(usize, usize)> {
        let limpio = antes.trim_end();
        let mut inicios: Vec<usize> = limpio.char_indices().rev().filter(|(i, c)| c.is_alphanumeric() && !limpio[..*i].ends_with(char::is_alphanumeric)).map(|x| x.0).take(12).collect();
        // la más larga: «Soto y Vega» antes que «Vega»
        inicios.reverse();
        for i in inicios {
            match self.cual(&limpio[i..], anio) {
                Cual::Una(o) => return Some((i, o)),
                Cual::Varias => {
                    *dudosa = true;
                    return None;
                }
                Cual::Ninguna => {}
            }
        }
        None
    }
}

fn una(antes: &str, resto: &str, en_la_frase: bool) -> Una {
    let (parte, despues) = parte(resto);
    Una { clave: String::new(), antes: antes.trim().to_string(), parte, despues, en_la_frase, solo_anio: false }
}

fn varias(t: &str) -> String {
    format!("«{t}» puede ser más de una obra de tu biblioteca: se quedó como estaba. Ponle su clave.")
}
