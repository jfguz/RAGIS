//! Las dos cosas que junta una pregunta: en «¿el sentido de vida cambia con la edad?», el sentido de vida y la edad. Primero, con
//! reglas; si la frase no se deja, las dice el modelo y aquí se comprueba que salen de la pregunta.
use super::tema::{es_un_tema, sin_el_estudio};
use crate::ia::{Ia, SIN_FORMATO};
use crate::texto;
use regex::Regex;
use serde_json::json;
use std::sync::OnceLock;

const TEMAS: &str = "Te doy una PREGUNTA sobre artículos científicos. Escribe en «temas» las cosas que relaciona o compara (de una a tres), cada una con las palabras de la pregunta y sin verbos: qué se mide y según qué. No cuentes «relación», «efecto», «cambio» ni «estudios».";

/// «¿Qué factores predicen el burnout?» no junta dos cosas: pide la segunda.
const POR_SABER: &[&str] = &["factores", "variables", "predictores", "intervenciones", "instrumentos", "escalas", "terapias", "tratamientos", "factors", "predictors", "interventions", "measures", "treatments", "fatores", "preditores", "intervencoes"];

/// Palabras que no distinguen una cosa de otra: «nivel de sentido de vida», «riesgo de mortalidad».
const SUELTAS: &[&str] = &["vida", "life", "nivel", "niveles", "level", "levels", "nivels", "puntuacion", "score", "scores", "escala", "scale", "riesgo", "risk", "risco", "grado", "alto", "alta", "high", "lower", "higher", "mayor", "menor", "persona", "personas", "people", "salud", "health", "rate", "tasa", "taxa"];

/// Cómo se nombra la edad cuando la frase no dice «edad»: «entre los 52 y los 70 años», «los más jóvenes».
fn habla_de_edad(llano: &str) -> bool {
    static RE: OnceLock<Regex> = OnceLock::new();
    RE.get_or_init(|| Regex::new(r"\b([1-9]\d)\b[^.;]{0,40}\b(anos|years)\b|\b(anos|years|age|ages)\b[^.;]{0,12}\b([1-9]\d)\b|\b(joven(es)?|mayores|vejez|younger|older|jovens|idosos)\b").expect("patrón")).is_match(llano)
}

fn limpia(x: &str) -> String {
    static RE: OnceLock<Regex> = OnceLock::new();
    let re = RE.get_or_init(|| Regex::new(r"(?i)^(?:(?:el|la|los|las|un|una|su|sus|the|an?|o|os|as|um|uma|tener|having|ter|haya|que)\s+)+").expect("patrón"));
    re.replace(x.trim_matches(|c: char| !c.is_alphanumeric()), "").trim().to_string()
}

/// Lo que va antes y después del verbo o del «entre… y…».
fn con_reglas(pregunta: &str) -> Vec<String> {
    const VERBO: &str = r"cambia\w*|varí?a\w*|aumenta\w*|disminuye\w*|sube\w*|baja\w*|crece\w*|depende\w*|difiere\w*|mejora\w*|reduce\w*|predice\w*|predij\w+|influye\w*|protege\w*|afecta\w*|relaciona\w*|asocia\w*|correlaciona\w*|changes?|var(?:y|ies)|differs?|increases?|decreases?|declines?|predicts?|affects?|improves?|depends?|associated|related|linked|mudam?|diminu\w+|prediz\w*|reduz\w*|afeta\w*|protects?|influences?";
    const CON: &str = r"con|según|a lo largo de|en función de|de acuerdo con|contra|frente a|sobre|en|de|a|with|by|across|on|to|against|com|conforme|ao longo de|em|segundo";
    static RE: OnceLock<[Regex; 5]> = OnceLock::new();
    let re = RE.get_or_init(|| {
        [
            r"(?i)^.*\b(?:sobre si|si|cómo|whether|if|how)\s+(.+)$".to_string(),
            r"(?i)\b(?:relaci[óo]n(?:es)?|asociaci[óo]n|correlaci[óo]n|diferencias?|relationship|association|correlation|link|rela[çc][ãa]o|associa[çc][ãa]o)\b[^?]{0,20}?\b(?:entre|between)\s+(.+?)\s+(?:y|e|and)\s+(.+)$".to_string(),
            r"(?i)\b(?:efecto|influencia|impacto|effect|influence|impact|efeito|influência)s?\s+(?:de|del|of|do|da)\s+(.+?)\s+(?:en|sobre|on|em|no|na)\s+(.+)$".to_string(),
            format!(r"(?i)^(?:se\s+)?(?:{VERBO})\s+(.+?)\s+(?:{CON})\s+(.+)$"),
            format!(r"(?i)^(?:(?:does|do|did|is|are|can|será que|é que)\s+)?(.+?)\s+(?:no\s+)?(?:se\s+|está[n]?\s+|is\s+|are\s+)?(?:{VERBO})\s+(?:(?:{CON})\s+)?(.+)$"),
        ]
        .map(|r| Regex::new(&r).expect("patrón"))
    });
    let entera = pregunta.trim().trim_start_matches('¿').split(['?', ',', ';', ':', '(']).next().unwrap_or("").trim().to_string();
    let trozo = re[0].captures(&entera).map(|c| c[1].to_string()).unwrap_or_else(|| entera.clone());
    let pide_una = |x: &str| ["que ", "cual", "cuant", "what", "which", "who", "quem ", "quais", "qual", "quant", "how "].iter().any(|p| texto::normalizar(x).starts_with(p));
    for (r, donde) in [(&re[1], &entera), (&re[2], &entera), (&re[3], &trozo), (&re[4], &trozo)] {
        let Some(c) = r.captures(donde) else { continue };
        if pide_una(&c[1]) {
            return vec![];
        }
        let v = [limpia(&c[1]), limpia(&c[2])];
        if v.iter().all(|x| vale(x)) {
            return v.to_vec();
        }
    }
    vec![]
}

fn vale(x: &str) -> bool {
    let w = texto::normalizar(x);
    (1..=6).contains(&x.split_whitespace().count()) && es_un_tema(x) && !w.split(' ').any(|p| POR_SABER.contains(&p))
}

/// «sentido de vida según edad» son dos cosas.
fn partir(tema: &str) -> Vec<String> {
    static RE: OnceLock<Regex> = OnceLock::new();
    RE.get_or_init(|| Regex::new(r"(?i)\s+(?:según|segun|en función de|de acuerdo con|segundo|em função de|according to|as a function of|depending on|by)\s+").expect("patrón")).split(tema).map(limpia).collect()
}

/// ¿Está en la pregunta? El modelo añade a veces cosas suyas («según tiempo»).
fn sale(tema: &str, pregunta: &str) -> bool {
    let raices = |t: &str| texto::normalizar(t).split(|c: char| !c.is_alphanumeric()).filter(|w| w.chars().count() > 3).map(|w| w.chars().take(5).collect::<String>()).collect::<Vec<_>>();
    let en = raices(pregunta);
    let suyas = raices(tema);
    !suyas.is_empty() && suyas.iter().all(|w| en.contains(w))
}

/// «¿Qué RMSEA tuvo el análisis factorial?», «¿cuántos participantes…?»: pide un dato, no qué tienen que ver dos cosas. Un artículo que
/// lo da contesta, aunque no relacione nada.
fn pide_un_dato(pregunta: &str) -> bool {
    static RE: OnceLock<[Regex; 2]> = OnceLock::new();
    let [dato, relacion] = RE.get_or_init(|| {
        [
            r"^(?:(?:en|con|de|a|para|in|with|of|for|em|com) )?(?:que|cual(?:es)?|cuant[oa]s?|what|which|how (?:many|much|old|long)|quantos?|quantas?|qua(?:l|is)|quem|quien(?:es)?|who) ",
            r"\b(?:relaci|relacao|relat|asoci|associa|correla|diferen|difier|differ|efect|effect|efeito|influ|impact|predic|predij|predict|prediz|cambi|chang|mud|vari(?:a|o|an|aron|ar|es|ed|y)\b|aument|dismin|diminu|increas|decreas|declin|reduc|reduz|redujo|depend|mejor|melhor|improv|protect|proteg|afect|afet|affect|compar|segun|segundo|across|between)|^(?:que|what) (?:dice|dicen|se (?:sabe|ha|dice)|sabemos|muestra|muestran|encuentra|encuentran|hay|do|does|is known|diz|dizem)\b",
        ]
        .map(|r| Regex::new(r).expect("patrón"))
    });
    let llano = texto::normalizar(&sin_el_estudio(pregunta));
    let llano = llano.trim_start_matches(|c: char| !c.is_alphanumeric());
    dato.is_match(llano) && !relacion.is_match(llano)
}

pub(crate) async fn temas(ia: &Ia, pregunta: &str) -> Result<Vec<String>, String> {
    let v = con_reglas(pregunta);
    if v.len() == 2 {
        return Ok(v);
    }
    if pide_un_dato(pregunta) {
        return Ok(vec![]);
    }
    let forma = json!({"type": "object", "required": ["temas"], "properties": {"temas": {"type": "array", "items": {"type": "string"}, "minItems": 1, "maxItems": 3}}});
    let r = match ia.json_con_forma(TEMAS, &format!("PREGUNTA: {}", sin_el_estudio(pregunta)), 100, forma).await {
        Err(e) if e == SIN_FORMATO => return Ok(vec![]),
        r => r?,
    };
    Ok(de_la_pregunta(r["temas"].as_array().into_iter().flatten().filter_map(|x| x.as_str()), pregunta))
}

fn de_la_pregunta<'a>(v: impl Iterator<Item = &'a str>, pregunta: &str) -> Vec<String> {
    let mut suyos: Vec<String> = vec![];
    for x in v.flat_map(partir) {
        if vale(&x) && sale(&x, pregunta) && !suyos.iter().any(|y| texto::normalizar(y) == texto::normalizar(&x)) {
            suyos.push(x);
        }
    }
    suyos
}

/// «la demencia a los 80 años» va de la demencia: los años solo dicen cuándo se midió. «A los 52 frente a los 70 años» sí compara edades.
fn sin_el_momento(llano: &str) -> String {
    static RE: OnceLock<Regex> = OnceLock::new();
    let re = RE.get_or_init(|| Regex::new(r"\b(?:a|at|aos|en|em) (?:los |the |unos |about |around |ages? |edad(?:es)? de |of )*\d+(?:(?:,| y| o| and| or| e| ou)+ (?:los |the )?\d+)*(?: anos| years)?(?: old| of age| de edad)?").expect("patrón"));
    static INICIO: OnceLock<Regex> = OnceLock::new();
    let inicio = INICIO.get_or_init(|| Regex::new(r"\b(?:onset age|age (?:of|at) (?:onset|diagnosis)|edad (?:de|al) (?:inicio|comienzo|aparicion|diagnostico))\b").expect("patrón"));
    let t = inicio.replace_all(llano, "inicio").into_owned();
    if re.find_iter(&t).count() != 1 {
        return t;
    }
    let resto = re.replace(&t, "").into_owned();
    if resto.split(|c: char| !c.is_alphabetic()).any(|w| w.chars().count() > 3) { resto } else { t }
}

/// ¿Nombra este trozo esa cosa? Basta con una palabra suya que la distinga: «mayor propósito» es el propósito en la vida.
pub(crate) fn la_nombra(trozo: &str, nombres: &[String]) -> bool {
    let t = texto::normalizar(trozo);
    let de_edad = nombres.iter().any(|n| n == "edad" || n == "age");
    let t = if de_edad { sin_el_momento(&t) } else { t };
    let en: Vec<&str> = t.split(|c: char| !c.is_alphanumeric()).filter(|w| !w.is_empty()).collect();
    if de_edad && habla_de_edad(&t) {
        return true;
    }
    nombres.iter().any(|n| {
        let n = texto::normalizar(n);
        let w: Vec<&str> = n.split(|c: char| !c.is_alphanumeric()).filter(|w| !w.is_empty()).collect();
        if let [sigla] = w[..] {
            if sigla.len() < 5 {
                return en.contains(&sigla);
            }
        }
        w.iter().filter(|x| x.chars().count() > 3 && !SUELTAS.contains(x)).any(|x| {
            let raiz: String = x.chars().take(6).collect();
            en.iter().any(|y| y.starts_with(&raiz))
        })
    })
}

#[cfg(test)]
mod pruebas {
    use super::*;

    #[test]
    fn con_reglas_salen_las_dos() {
        for (q, a, b) in [
            ("¿Qué dicen los estudios de la biblioteca sobre si el sentido de vida cambia con la edad?", "sentido de vida", "edad"),
            ("¿El propósito en la vida reduce la mortalidad?", "propósito en la vida", "mortalidad"),
            ("¿Qué relación hay entre la soledad y la mortalidad?", "soledad", "mortalidad"),
            ("¿Se asocia la soledad con la mortalidad?", "soledad", "mortalidad"),
            ("Does purpose in life change with age?", "purpose in life", "age"),
            ("Is loneliness associated with mortality?", "loneliness", "mortality"),
            ("What is the relationship between purpose in life and dementia?", "purpose in life", "dementia"),
            ("¿Qué efecto tiene… el efecto de la logoterapia sobre la depresión?", "logoterapia", "depresión"),
            ("O sentido da vida muda com a idade?", "sentido da vida", "idade"),
        ] {
            assert_eq!(con_reglas(q), [a, b], "{q}");
        }
        for q in ["¿Qué factores predicen el burnout?", "¿Cuántos participantes tuvo el estudio uruguayo?", "What factors predict burnout in nurses?", "¿Qué fiabilidad tiene el PIL-Test?", "¿Qué intervenciones mejoran el sentido de vida?"] {
            assert!(con_reglas(q).len() != 2, "{q}: {:?}", con_reglas(q));
        }
    }

    #[test]
    fn pedir_un_dato_no_es_relacionar_dos_cosas() {
        for q in ["¿Qué RMSEA tuvo el análisis factorial confirmatorio de cuatro factores del estudio de perfeccionismo y compromiso académico?", "¿Cuántos participantes tuvo el estudio uruguayo?", "¿Qué alfa de Cronbach tuvo la versión turca?", "How many items does the PIL have?", "¿En qué país se hizo el estudio de cuidadores?", "¿Qué porcentaje de varianza explicó el primer factor?"] {
            assert!(pide_un_dato(q), "{q}");
        }
        for q in ["¿Qué dicen los estudios de la biblioteca sobre si el sentido de vida cambia con la edad?", "¿Qué relación hay entre la soledad y la mortalidad?", "¿Con qué grupo racial se asoció el deterioro cognitivo?", "¿Qué factores predicen el burnout?", "¿Qué diferencias hay entre hombres y mujeres?", "¿Qué dicen los estudios sobre el sentido de vida y la depresión?", "Is loneliness associated with mortality?", "¿Cómo se asoció el propósito con la carga alostática?"] {
            assert!(!pide_un_dato(q), "{q}");
        }
    }

    #[test]
    fn lo_que_dice_el_modelo_sale_de_la_pregunta() {
        let q = "¿Qué dicen los estudios de la biblioteca sobre si el sentido de vida cambia con la edad?";
        assert_eq!(de_la_pregunta(["sentido de vida según edad", "sentido de vida según tiempo", "sentido de vida según años"].into_iter(), q), ["sentido de vida", "edad"]);
        assert_eq!(de_la_pregunta(["factores", "burnout"].into_iter(), "¿Qué factores predicen el burnout?"), ["burnout"]);
    }

    #[test]
    fn un_trozo_nombra_la_cosa() {
        let edad = vec!["edad".to_string(), "age".into(), "ciclo vital".into()];
        let vida = vec!["sentido de vida".to_string(), "purpose in life".into(), "pil".into()];
        for x in ["el ciclo vital", "edad más joven", "el paso del tiempo entre los años 52 y 70", "los jóvenes de 18 a 29 años", "los grupos de edad"] {
            assert!(la_nombra(x, &edad), "{x}");
        }
        assert!(la_nombra("a los 52 frente a los 70 años", &edad) && la_nombra("a los 60 años", &edad));
        for x in ["la demencia a los 80 años", "dementia at about age 80", "el sentido de vida a los 63 o 70 años", "onset age for cognitive impairment", "tras la remisión de la depresión", "en el tiempo (a los 2 y 6 años)", "desconexión digital", ""] {
            assert!(!la_nombra(x, &edad), "{x}");
        }
        assert!(la_nombra("mayor PiL vs menor PiL", &vida) && la_nombra("purpose", &vida) && !la_nombra("la calidad de vida", &vida));
    }
}
