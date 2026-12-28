//! El plan: en qué preguntas sencillas se reparte una que pide varias cosas. Si pide una sola, no se llama al modelo; si el
//! reparto no se sostiene (inventa, o se deja algo), se sigue con la pregunta entera.
use crate::ia::{Ia, SIN_FORMATO};
use crate::texto;
use regex::Regex;
use serde_json::json;
use std::collections::BTreeSet;
use std::sync::OnceLock;

/// Partes, como mucho.
pub const PARTES: usize = 4;

#[derive(Debug, Clone, PartialEq)]
pub struct Parte {
    pub pregunta: String,
    /// Para entenderla hace falta la respuesta de una anterior («ese instrumento»).
    pub depende: bool,
}

// Los campos van en orden alfabético porque el modelo los rellena en ese orden.
const REPARTIR: &str = "Recibes una PREGUNTA que puede pedir varias cosas. Repártela en preguntas sencillas, una por cada cosa que pide, de una a cuatro. Si pide una sola, devuélvela igual.
- a_pregunta: una pregunta completa que se entienda sola, en el idioma de la PREGUNTA y con sus mismas palabras: repite en cada una de qué estudio, escala, tema o personas habla. No añadas nada que no esté ni la contestes.
- b_depende: true solo si para entenderla hace falta saber antes la respuesta de otra («¿cuántos ítems tiene ese instrumento?»).
Si pide comparar dos cosas, o si coinciden dos estudios, haz una pregunta para cada uno.";

/// ¿Puede pedir más de una cosa? Dos interrogativos unidos, dos preguntas seguidas, otra detrás de una coma o una comparación.
/// Solo decide si se le pregunta al modelo cómo repartirla: si se pasa, cuesta un segundo.
pub fn varias_cosas(pregunta: &str) -> bool {
    // «¿Coinciden Sutin et al. (2024) y Howard et al. (2025) en…?»: de cada obra se mira lo que dice ella
    if obras_nombradas(pregunta) >= 2 {
        return true;
    }
    static RE: OnceLock<[Regex; 3]> = OnceLock::new();
    let [interroga, compara, otra] = RE.get_or_init(|| {
        [
            r"(?i)(?:^|[¿?,;:.]|\b(?:y|e|o|además|también|and|or|also|ou|além disso))\s*(?:(?:en|de|con|a|para|por|según|in|of|from|at|with|by|em|com)\s+)?(?:qué|cuál|cuáles|cuánt[oa]s?|quién|quiénes|dónde|cuándo|cómo|what|which|who|where|when|how|qual|quais|quant[oa]s?|quem|onde|como)\b",
            r"(?i)^\W*(?:compara(?:r|me|ndo)?|compare|contrasta|contrast)\b|\b(?:diferencias?|differences?|diferenças?)\s+(?:hay\s+|are\s+there\s+|há\s+)?(?:entre|between)\b.+\b(?:y|e|and)\b",
            // «…, y predijeron los cambios…», «…; did it…»
            r"(?i)[,;]\s+(?:y|e|and|además|também)\s+(?:\S+\s+){4,}\S+\?",
        ]
        .map(|r| Regex::new(r).expect("patrón"))
    });
    interroga.find_iter(pregunta).count() >= 2 || compara.is_match(pregunta) || otra.is_match(pregunta) || pregunta.split('?').filter(|x| x.chars().any(char::is_alphabetic)).count() - usize::from(!pregunta.trim_end().ends_with('?')) >= 2
}

/// Cuántas obras nombra con su autor y su año.
fn obras_nombradas(pregunta: &str) -> usize {
    crate::preguntar::tema::firmas(pregunta).len()
}

/// Las partes de la pregunta; una sola si no hay nada que repartir.
pub async fn repartir(ia: &Ia, pregunta: &str) -> Result<Vec<Parte>, String> {
    let entera = || vec![Parte { pregunta: pregunta.to_string(), depende: false }];
    if !varias_cosas(pregunta) {
        return Ok(entera());
    }
    let parte = json!({"type": "object", "required": ["a_pregunta", "b_depende"], "properties": {"a_pregunta": {"type": "string"}, "b_depende": {"type": "boolean"}}});
    let forma = json!({"type": "object", "required": ["partes"], "properties": {"partes": {"type": "array", "minItems": 1, "maxItems": PARTES, "items": parte}}});
    let r = match ia.json_con_forma(REPARTIR, &format!("PREGUNTA: {pregunta}"), 320, forma).await {
        Err(e) if e == SIN_FORMATO => return Ok(entera()),
        r => r?,
    };
    let v: Vec<Parte> = r["partes"]
        .as_array()
        .into_iter()
        .flatten()
        .enumerate()
        .filter_map(|(i, p)| Some(Parte { pregunta: escrita(p["a_pregunta"].as_str()?), depende: i > 0 && p["b_depende"] == true }))
        .collect();
    // a veces traduce las partes, y la respuesta salía en otro idioma que la pregunta
    let en_el_suyo = v.iter().all(|x| x.pregunta.split_whitespace().count() < 5 || crate::preguntar::idioma(&x.pregunta) == crate::preguntar::idioma(pregunta));
    Ok(if en_el_suyo && se_sostiene(pregunta, &v) { v } else { entera() })
}

/// «cuántos ítems tiene?» → «¿Cuántos ítems tiene?»
fn escrita(t: &str) -> String {
    let t = t.trim();
    let (abre, resto) = match t.strip_prefix('¿') {
        Some(r) => ("¿", r.trim_start()),
        None if t.ends_with('?') && crate::preguntar::idioma(t) == "es" => ("¿", t),
        None => ("", t),
    };
    let mut c = resto.chars();
    c.next().map(|x| format!("{abre}{}{}", x.to_uppercase(), c.as_str())).unwrap_or_default()
}

fn raices(t: &str) -> BTreeSet<String> {
    texto::terminos(t).into_iter().map(|w| w.chars().take(5).collect()).collect()
}

fn numeros(t: &str) -> BTreeSet<String> {
    t.split(|c: char| !c.is_ascii_digit()).filter(|n| !n.is_empty()).map(String::from).collect()
}

/// ¿Dicen las partes lo mismo que la pregunta? Ni palabras ni cifras de más, ni nada sin preguntar.
fn se_sostiene(pregunta: &str, partes: &[Parte]) -> bool {
    if !(2..=PARTES).contains(&partes.len()) {
        return false;
    }
    let (suyas, cifras) = (raices(pregunta), numeros(pregunta));
    let mut dichas = BTreeSet::new();
    for (i, p) in partes.iter().enumerate() {
        let r = raices(&p.pregunta);
        let nuevas = r.difference(&suyas).count();
        if !(8..=600).contains(&p.pregunta.chars().count()) || r.is_empty() || nuevas * 3 > r.len() || !numeros(&p.pregunta).is_subset(&cifras) {
            return false;
        }
        if partes[..i].iter().any(|q| texto::normalizar(&q.pregunta) == texto::normalizar(&p.pregunta)) {
            return false;
        }
        dichas.extend(r);
    }
    let cubiertas = suyas.intersection(&dichas).count();
    cubiertas * 10 >= suyas.len() * 7 && cifras.iter().all(|c| partes.iter().any(|p| numeros(&p.pregunta).contains(c)))
}

#[cfg(test)]
mod pruebas {
    use super::*;

    #[test]
    fn reconoce_las_que_piden_varias_cosas() {
        for p in [
            "¿Cuántos adultos incluyó el estudio de soledad, y cuál era su edad media?",
            "¿Qué alfa tuvo la versión turca y qué RMSEA tuvo el análisis factorial?",
            "Compara cómo se asoció el propósito con la carga alostática y con la mortalidad.",
            "¿Qué diferencias hay entre el PIL y el MLQ?",
            "¿Qué es el PIL? ¿Quién lo creó?",
            "What is the PIL, and how many items does it have?",
            "Quantos participantes teve o estudo e qual foi a idade média?",
            "¿De qué proyecto salen los datos, y en qué país se hizo?",
            "Do Sutin et al. (2024) and Howard et al. (2025) agree on whether purpose is linked to later dementia?",
            "¿Coinciden Soler (2025) y Armas Arráez (2018) en el número de factores?",
            "¿Con qué grupo se asoció un mayor propósito, y predijeron los cambios en la esperanza la mejora del crecimiento?",
        ] {
            assert!(varias_cosas(p), "{p}");
        }
        for p in [
            "¿Cuántos ítems tiene el PIL?",
            "¿Qué ocurre con la asociación entre propósito y mortalidad cuando se mide mejor la salud basal?",
            "¿Cómo se asoció el propósito en la vida con la carga alostática medida diez años después?",
            "¿Predijeron los cambios en la esperanza la mejora del crecimiento postraumático?",
            "What is the effect of mindfulness apps on sleep quality in nurses?",
            "¿Qué ítems se eliminaron por tener correlaciones débiles o negativas?",
            "do people with more purpose feel less lonely?? the older adults one",
        ] {
            assert!(!varias_cosas(p), "{p}");
        }
    }

    #[test]
    fn un_reparto_que_inventa_o_se_deja_algo_no_vale() {
        let p = |t: &str| Parte { pregunta: t.into(), depende: false };
        let q = "¿Qué alfa de Cronbach tuvo la versión turca de 13 ítems y qué RMSEA tuvo el estudio de perfeccionismo?";
        assert!(se_sostiene(q, &[p("¿Qué alfa de Cronbach tuvo la versión turca de 13 ítems?"), p("¿Qué RMSEA tuvo el estudio de perfeccionismo?")]));
        assert!(!se_sostiene(q, &[p("¿Qué alfa de Cronbach tuvo la versión turca de 13 ítems?")]), "una sola");
        assert!(!se_sostiene(q, &[p("¿Qué alfa de Cronbach tuvo la versión turca de 13 ítems?"), p("¿Cuántos adolescentes mexicanos participaron?")]), "inventa");
        assert!(!se_sostiene(q, &[p("¿Qué alfa tuvo la versión turca?"), p("¿Qué alfa de Cronbach tuvo la versión?")]), "se deja el RMSEA y los 13 ítems");
        assert!(!se_sostiene(q, &[p("¿Qué alfa de Cronbach tuvo la versión turca de 13 ítems?"), p("¿Qué RMSEA de 0,08 tuvo el estudio de perfeccionismo?")]), "una cifra de más");
    }
}
