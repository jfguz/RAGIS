//! Si la pregunta es de un instrumento con sus siglas («la fiabilidad del PIL»), un artículo contesta solo si nombra ese instrumento donde
//! da el dato. Se mira sin modelo: con solo la frase («alpha = 0.67») el modelo daba por buena la de cualquier escala parecida.
use crate::biblioteca::Pasaje;
use crate::texto::normalizar;
use regex::Regex;
use std::sync::OnceLock;

/// Siglas que salen en estas preguntas y no son un instrumento.
const NO: &[&str] = &["OR", "HR", "RR", "CI", "IC", "SD", "DE", "DT", "EE", "UU", "USA", "UK", "UE", "EU", "AFE", "AFC", "CFA", "EFA", "SEM", "KMO", "CFI", "TLI", "RMSEA", "SRMR", "ICC", "COVID", "VIH", "HIV", "IA", "AI", "PDF", "DOI", "ONU", "OMS", "WHO"];

/// Las maneras de nombrar el instrumento de la pregunta: sus siglas y, si van entre paréntesis, el nombre que llevan delante.
#[derive(Debug, PartialEq)]
pub(super) struct Escala {
    siglas: String,
    nombre: String,
}

pub(super) fn de(pregunta: &str) -> Option<Escala> {
    static MIDE: OnceLock<Regex> = OnceLock::new();
    static SIGLAS: OnceLock<Regex> = OnceLock::new();
    let mide = MIDE.get_or_init(|| Regex::new(r"\b(test|escalas?|subescalas?|scales?|subscales?|cuestionarios?|questionnaires?|questionarios?|inventari\w*|inventor(y|ies)|alfas?|alphas?|omegas?|fiabilidad|confiabilidad\w*|reliability|consistenc\w+|items?|itens|factor\w*|valide\w*|validity|validation|psicometr\w*|psychometr\w*)\b").expect("patrón"));
    if !mide.is_match(&normalizar(pregunta)) {
        return None;
    }
    let siglas = SIGLAS.get_or_init(|| Regex::new(r"\b([A-ZÁÉÍÓÚÑ]{2,}[a-z]?)(?:-?[A-Z]{0,2}-?\d+\w?|-[A-Z]{1,3})?\b").expect("patrón"));
    let mut hay = siglas.captures_iter(pregunta).filter_map(|c| Some((c.get(0)?, c.get(1)?.as_str()))).filter(|x| !NO.contains(&x.1));
    let (sitio, raiz) = hay.next()?;
    // con dos instrumentos en la pregunta, basta cualquiera de los dos: eso ya lo mira el modelo
    if hay.any(|x| x.1 != raiz) {
        return None;
    }
    let delante = &pregunta[..sitio.start()];
    let nombre = delante.trim_end().strip_suffix('(').map(|t| {
        let v: Vec<&str> = t.split_whitespace().collect();
        // «the Purpose in Life Test»: desde la primera palabra con mayúscula de las últimas ocho
        let desde = (v.len().saturating_sub(8)..v.len()).find(|&i| i > 0 && v[i].starts_with(char::is_uppercase));
        desde.map_or(String::new(), |i| normalizar(&v[i..].join(" ")).replace('-', " "))
    });
    Some(Escala { siglas: raiz.into(), nombre: nombre.filter(|n| n.split(' ').count() > 1).unwrap_or_default() })
}

impl Escala {
    pub(super) fn esta_en(&self, t: &str) -> bool {
        let siglas = t.match_indices(&self.siglas).any(|(i, _)| {
            let (antes, despues) = (t[..i].chars().next_back(), t[i + self.siglas.len()..].chars().next());
            !antes.is_some_and(char::is_alphanumeric) && !despues.is_some_and(char::is_alphabetic)
        });
        siglas || (!self.nombre.is_empty() && normalizar(t).replace('-', " ").contains(&self.nombre))
    }

    /// ¿Se nombra en los pasajes de los que sale el dato, o en el de justo antes?
    pub(super) fn nombrada(&self, todos: &[Pasaje], citados: &[i64]) -> bool {
        todos.iter().enumerate().filter(|(_, p)| citados.contains(&p.id)).any(|(i, p)| self.esta_en(&p.texto) || (i > 0 && self.esta_en(&todos[i - 1].texto)))
    }
}

#[cfg(test)]
mod pruebas {
    use super::*;

    #[test]
    fn se_sabe_de_que_instrumento_va_la_pregunta() {
        let e = de("What do the papers in my library report about the internal consistency of the Purpose in Life Test (PIL)?").unwrap();
        assert_eq!((e.siglas.as_str(), e.nombre.as_str()), ("PIL", "purpose in life test"));
        assert!(e.esta_en("The PIL-10 showed α = .89.") && e.esta_en("the Purpose-in-Life Test was used") && !e.esta_en("PILOT study of purpose in life, alpha = 0.67"));
        assert_eq!(de("¿Qué fiabilidad tiene el MLQ-P en cada estudio?").unwrap().siglas, "MLQ");
        for q in ["¿Qué dicen los estudios sobre el sentido de vida y la edad?", "¿Qué HR y qué IC dan para la mortalidad en EE. UU.?", "¿Qué validez tienen el PIL y el MLQ?", "¿Qué encontró el estudio HRS sobre la mortalidad?"] {
            assert_eq!(de(q), None, "{q}");
        }
    }
}
