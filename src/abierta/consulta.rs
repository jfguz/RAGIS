//! De la pregunta a lo que se va a buscar: pocas palabras, en su idioma y en inglés. La persona las ve y las corrige antes
//! de que salga nada; si el modelo falla, se proponen las palabras de la propia pregunta.
use crate::ia::Ia;
use crate::texto::{es_vacia, normalizar};
use regex::Regex;
use serde::Serialize;
use serde_json::json;
use std::sync::OnceLock;

#[derive(Debug, Clone, Default, PartialEq, Serialize)]
pub struct Plan {
    /// La búsqueda, en el idioma de la pregunta.
    pub q: String,
    /// La misma, en inglés («» si la pregunta ya lo está).
    pub en: String,
    /// Lo que significaría un «sí», escrito como frase.
    pub afirmacion: String,
    pub si_no: bool,
}

const INSTRUCCIONES: &str = r#"You turn a research question into a literature search. Reply with JSON:
- "consulta": the 2 to 5 key terms of the question (the factor, the outcome and, only if the question names it, the population), in the SAME language as the question. Only the words, separated by spaces: no question words, no verbs such as "reduce" or "improve", no operators, no quotes.
- "en": the same terms in English, using the established scientific term for each one.
- "afirmacion": the sentence that a YES answer would state, in the SAME language as the question. A statement, never a question.
Examples. Question (Spanish): ¿El ejercicio reduce las caídas en las personas mayores? → {"consulta": "ejercicio caídas personas mayores", "en": "exercise falls older adults", "afirmacion": "El ejercicio reduce las caídas en las personas mayores."}
Question (English): Does exercise reduce falls in older adults? → {"consulta": "exercise falls older adults", "en": "exercise falls older adults", "afirmacion": "Exercise reduces falls in older adults."}"#;

pub async fn preparar(ia: &Ia, pregunta: &str) -> Plan {
    let forma = json!({"type": "object", "properties": {"consulta": {"type": "string"}, "en": {"type": "string"}, "afirmacion": {"type": "string"}}, "required": ["consulta", "en", "afirmacion"]});
    let si_no = es_si_no(pregunta);
    let idioma = idioma(pregunta);
    let en_ingles = idioma == "en";
    let lengua = if en_ingles { " (English)" } else if idioma == "es" { " (Spanish)" } else { "" };
    let v = ia.json_con_forma(INSTRUCCIONES, &format!("Question{lengua}: {pregunta}"), 200, forma).await.unwrap_or_default();
    let (q, en) = (limpiar(v["consulta"].as_str().unwrap_or("")), limpiar(v["en"].as_str().unwrap_or("")));
    let q = if en_ingles && !en.is_empty() { en.clone() } else { q };
    let afirmacion: String = v["afirmacion"].as_str().unwrap_or("").trim().chars().take(300).collect();
    Plan { q: if q.is_empty() { claves(pregunta) } else { q }, en: if en_ingles { String::new() } else { en }, afirmacion: if si_no { afirmacion } else { String::new() }, si_no }
}

/// En una pregunta corta («Does caffeine improve endurance?») pesa más cómo empieza que las pocas palabras que tiene.
pub fn idioma(pregunta: &str) -> &'static str {
    let llana = normalizar(pregunta);
    let primera = llana.split(|c: char| !c.is_alphanumeric()).find(|w| !w.is_empty()).unwrap_or("");
    match crate::preguntar::idioma(pregunta) {
        "es" if AUXILIARES.contains(&primera) || matches!(primera, "what" | "which" | "how" | "why" | "when" | "where" | "who") => "en",
        x => x,
    }
}

/// Una sola línea, sin comillas ni signos sueltos, y corta: con muchas palabras las bases no encuentran nada.
fn limpiar(s: &str) -> String {
    s.replace(['"', '“', '”', '«', '»', ',', ';', '?', '¿'], " ").split_whitespace().take(9).collect::<Vec<_>>().join(" ").trim_end_matches('.').to_string()
}

/// Las palabras de la pregunta que dicen algo, tal como están escritas.
pub fn claves(pregunta: &str) -> String {
    pregunta.split(|c: char| !c.is_alphanumeric() && c != '-').filter(|w| w.chars().count() >= 3 && !es_vacia(&normalizar(w))).take(6).collect::<Vec<_>>().join(" ")
}

const INTERROGATIVAS: &[&str] = &[
    "que", "cual", "cuales", "como", "cuando", "cuanto", "cuanta", "cuantos", "cuantas", "donde", "quien", "quienes", // español
    "qual", "quais", "quando", "quanto", "quanta", "quantos", "quantas", "onde", "quem", "o", // portugués («o que»)
    "what", "which", "how", "why", "when", "where", "who", "whom", "whose",
];
const AUXILIARES: &[&str] = &["is", "are", "was", "were", "do", "does", "did", "can", "could", "has", "have", "had", "will", "would", "should", "may", "might", "must"];

/// ¿Se contesta con sí o no? Se mira cómo empieza la pregunta; la persona puede cambiarlo antes de buscar.
pub fn es_si_no(pregunta: &str) -> bool {
    static ELIGE: OnceLock<Regex> = OnceLock::new();
    let llana = normalizar(pregunta);
    let parte = llana.rsplit('¿').next().unwrap_or("");
    let palabras: Vec<&str> = parte.split(|c: char| !c.is_alphanumeric()).filter(|w| !w.is_empty()).collect();
    let (Some(primera), segunda) = (palabras.first(), palabras.get(1).copied().unwrap_or("")) else { return false };
    if ELIGE.get_or_init(|| Regex::new(r"\b(mejor|peor|melhor|pior|mas eficaz|mas efectiv[oa]|better|worse|more effective)\b[^?]*\b(o|u|ou|or)\b").expect("patrón")).is_match(parte) {
        return false; // «¿es mejor esto o aquello?»
    }
    // «In older adults, does loneliness…?»
    if parte.split([',', ':']).any(|t| t.split_whitespace().next().is_some_and(|w| AUXILIARES.contains(&w))) {
        return true;
    }
    if !llana.contains('?') || idioma(pregunta) == "en" {
        return false;
    }
    // «¿En qué…», «¿Hasta qué punto…», «A que se deve…»
    let empieza = |w: &str| INTERROGATIVAS.contains(&w);
    !(empieza(primera) && !(*primera == "o" && segunda != "que") || ["a", "con", "de", "desde", "en", "hasta", "para", "por", "sobre", "segun", "em", "com", "ate"].contains(primera) && empieza(segunda) || *primera == "porque")
}

#[cfg(test)]
mod pruebas {
    use super::*;

    #[test]
    fn distingue_las_de_si_o_no() {
        for p in [
            "¿La soledad aumenta la mortalidad en las personas mayores?", "Does caffeine improve endurance performance?", "¿Los techos verdes reducen el consumo de energía?", "In older adults, does loneliness predict mortality?",
            "En adultos mayores, ¿el ejercicio reduce las caídas?", "O exercício reduz as quedas em idosos?", "A solidão aumenta a mortalidade?", "Is bilingualism associated with later dementia?", "¿Existe relación entre el apego y el duelo?",
        ] {
            assert!(es_si_no(p), "{p}");
        }
        for p in [
            "¿Qué factores aumentan la mortalidad?", "¿En qué medida la soledad aumenta la mortalidad?", "¿Hasta qué punto sirve el ejercicio?", "¿Por qué aumenta la soledad?", "What are the effects of caffeine?", "How does loneliness affect health?",
            "O que é o sentido da vida?", "Quais fatores aumentam a mortalidade?", "sentido de vida en adultos mayores", "¿Es mejor la terapia o la medicación?", "Is therapy better than or equal to medication?", "", "¿?", "older adults' loneliness",
        ] {
            assert!(!es_si_no(p), "{p}");
        }
    }

    #[test]
    fn sin_modelo_quedan_las_palabras_de_la_pregunta() {
        assert_eq!(claves("¿La soledad aumenta la mortalidad en las personas mayores?"), "soledad aumenta mortalidad personas mayores");
        assert_eq!(limpiar("\"exercise\", falls; older adults."), "exercise falls older adults");
    }

    #[test]
    fn una_pregunta_corta_en_ingles_es_inglesa() {
        assert_eq!((idioma("Does caffeine improve endurance performance?"), idioma("How is burnout measured?")), ("en", "en"));
        assert_eq!((idioma("¿La cafeína mejora la resistencia?"), idioma("A solidão aumenta a mortalidade das pessoas idosas?")), ("es", "pt"));
    }
}
