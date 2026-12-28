//! ¿Da la respuesta el dato que se le pide? «¿Cuántos participantes…?» contestado sin ninguna cifra, o «¿qué ítems…?» sin decir cuáles, es
//! cierto y no contesta: el juez lo avala, porque el pasaje lo dice, y nadie avisa de que falta algo.
use super::{sin_citas, Frase};
use crate::biblioteca::Pasaje;
use crate::texto;
use regex::Regex;
use std::sync::OnceLock;

macro_rules! patron {
    ($t:expr) => {{
        static RE: OnceLock<Regex> = OnceLock::new();
        RE.get_or_init(|| Regex::new($t).expect("patrón"))
    }};
}

#[derive(Clone, Copy, PartialEq, Debug)]
pub(super) enum Pide {
    Cuantos,
    Items,
    /// Con qué escala o cuestionario se midió: contar qué preguntaba, sin decir su nombre, no contesta.
    Instrumento,
}

fn que_pide(pregunta: &str) -> Vec<Pide> {
    let n = texto::normalizar(pregunta);
    if patron!(r"\b(que|cuales|which|what|quais) (son los |are the |sao os )?(items?|itens)\b").is_match(&n) {
        return vec![Pide::Items];
    }
    let instrumento = patron!(r"\b(que|cual|wh?ich|what|qual|quais) (escalas?|instrumentos?|cuestionarios?|inventarios?|scales?|instruments?|questionnaires?|inventory|inventories|questionarios?)\b").is_match(&n);
    let cuantos = patron!(r"\b(cuant[oa]s|quant[oa]s|how many|(que|what|which|qual) (porcentaje|percentage|proporcion|proportion|prevalencia|prevalence|porcentagem))\b").is_match(&n);
    [(instrumento, Pide::Instrumento), (cuantos, Pide::Cuantos)].into_iter().filter(|x| x.0).map(|x| x.1).collect()
}

/// El nombre de una escala o un cuestionario: «Kessler Psychological Distress Scale», «Escala de Kessler». «Escala tipo Likert de 1 a 5» no es
/// un nombre.
fn instrumento(t: &str) -> bool {
    let t = patron!(r"(?i)\b(tipo |type )?likert\b").replace_all(t, " ");
    patron!(r"\b[A-Z][\w'’-]+(\s+(and|of|in|the|for|to|[A-Z0-9][\w'’-]*)){0,7}\s+(Scale|Inventory|Questionnaire|Index|Schedule|Test)\b").is_match(&t)
        || patron!(r"\b([Ee]scala|[Ii]nventario|[Cc]uestionario|[ÍíIi]ndice|[Tt]est|[Qq]uestionário|[Ii]nventário)\s+(\p{Ll}+\s+){0,5}\p{Lu}[\p{L}'’-]+").is_match(&t)
}

/// Unas siglas que pueden ser las de una escala: K6, PHQ-9, PIL.
fn siglas(t: &str) -> bool {
    patron!(r"\b([A-Z]{1,6}-?\d{1,2}|[A-Z]{3,6})\b").is_match(t)
}

/// Cómo se escribe en un artículo el dato que se pide: un alfa, una correlación, cuántas personas… `None`: no pide ninguno de esos.
pub(crate) fn clase_de_cifra(pregunta: &str) -> Option<&'static Regex> {
    let n = texto::normalizar(pregunta);
    let pide = |r: &Regex| r.is_match(&n);
    if pide(patron!(r"\b(alfas?|alphas?|omega|fiabilidad|confiabilidad|reliability|consistencia interna|internal consistency)\b")) {
        return Some(patron!(r"(?i)([αω]|\balpha|\balfa|\bomega)[^.\d]{0,40}[01]?[.,]\d"));
    }
    if pide(patron!(r"\bcorrelat?\w+")) {
        return Some(patron!(r"(?i)\b(r|rs|rho)\s*=|ρ|\bcorrel\w+[^.]*\d"));
    }
    if pide(patron!(r"\b(hazard|odds|riesgo relativo|relative risk|cociente|razon de)\b")) {
        return Some(patron!(r"\b(HR|OR|RR|aHR|aOR)\b|(?i)(hazard|odds) ratio"));
    }
    if pide(patron!(r"\b(porcentaje|percentage|proporcion|proportion|prevalencia|prevalence|porcentagem)\b")) {
        return Some(patron!(r"\d\s*%"));
    }
    if pide(patron!(r"\b(media|promedio|mean|average|desviacion|edad|age)\b")) {
        return Some(patron!(r"(?i)\b(M|SD|DE|DT|mean|media)\b\s*(age|edad)?\s*[=(]|\b(años|years)\b"));
    }
    if pide(patron!(r"\b(cuant[oa]s|quant[oa]s|how many|sample size|tamano de la muestra)\b")) {
        return Some(patron!(r"(?i)\bn\s*=\s*\d|\d+[\d.,]*\s+(\w+\s+){0,2}(participantes|personas|estudiantes|pacientes|adultos|sujetos|encuestad\w+|casos|items|ítems|participants|respondents|students|patients|adults|people|individuals|subjects|questionnaires)\b"));
    }
    None
}

/// Una lista de ítems con su número: «ítems 1, 4 y 5», «items 1, 4, 5, 6, and 9».
pub(super) fn lista_de_items(t: &str) -> bool {
    patron!(r"\b(items?|itens|preguntas?|questions?)\s+(n\w*\.?\s*)?\d+\b|\b\d+(, \d+)+,? (y|e|and) \d+\b").is_match(&texto::normalizar(&sin_citas(t)))
}

/// Las cifras de una frase que pueden contestar: sin las citas, los años de «(Soto, 2019)» ni las que ya estaban en la pregunta.
fn cifras(t: &str, pregunta: &str, porcentajes: bool) -> Vec<String> {
    let t = patron!(r"\([^()]*\b(19|20)\d{2}[^()]*\)").replace_all(&sin_citas(t), " ").into_owned();
    let t = if porcentajes { t } else { patron!(r"\d+([.,]\d+)?\s*%").replace_all(&t, " ").into_owned() };
    let numero = patron!(r"\d+([.,]\d+)*");
    let suyas: Vec<&str> = numero.find_iter(pregunta).map(|m| m.as_str()).collect();
    let mut v: Vec<String> = numero.find_iter(&t).map(|m| m.as_str().to_string()).filter(|x| !suyas.contains(&x.as_str())).collect();
    let palabras = patron!(
        r"\b(ningun[oa]?|dos|tres|cuatro|cinco|seis|siete|ocho|nueve|diez|once|doce|trece|catorce|quince|veinte|treinta|cien|mil|none|no participants|two|three|four|five|six|seven|eight|nine|ten|eleven|twelve|fifteen|twenty|thirty|hundred|thousand|duas|dois|quatro|sete|oito|nove|dez)\b"
    );
    v.extend(palabras.find_iter(&texto::normalizar(&t)).map(|m| m.as_str().to_string()));
    v
}

fn da(t: &str, pregunta: &str, pide: Pide) -> bool {
    match pide {
        // «how many» se contesta contando; un porcentaje solo vale si es lo que se pide
        Pide::Cuantos => !cifras(t, pregunta, !patron!(r"\b(cuant[oa]s|quant[oa]s|how many)\b").is_match(&texto::normalizar(pregunta))).is_empty(),
        // por su número, o copiando al menos tres
        Pide::Instrumento => instrumento(t) || siglas(t),
        Pide::Items => lista_de_items(t) || patron!("[«“\"][^»”\"]{4,}[»”\"]").find_iter(t).count() >= 3,
    }
}

/// Lo que se pide, si la respuesta no lo da y los pasajes que leyó sí parecen traerlo.
pub(super) fn sin_dar(pregunta: &str, v: &[Frase], leidos: &[&Pasaje]) -> Option<Pide> {
    let dicho: String = v.iter().filter(|f| !f.quitada).map(|f| f.texto.as_str()).collect::<Vec<_>>().join(" ");
    que_pide(pregunta).into_iter().find(|&pide| {
        let traen = match pide {
            Pide::Cuantos => true,
            Pide::Items => leidos.iter().any(|p| lista_de_items(&p.texto)),
            Pide::Instrumento => leidos.iter().any(|p| instrumento(&p.texto)),
        };
        traen && !da(&dicho, pregunta, pide)
    })
}

/// ¿Da esta frase lo que faltaba?
pub(super) fn lo_da(frase: &str, pregunta: &str, pide: Pide) -> bool {
    da(frase, pregunta, pide)
}

#[cfg(test)]
mod pruebas {
    use super::*;

    fn falta(pregunta: &str, dicho: &str, pasaje: &str) -> bool {
        let f = Frase { texto: dicho.into(), ..Default::default() };
        let p = Pasaje { texto: pasaje.into(), ..Default::default() };
        sin_dar(pregunta, &[f], &[&p]).is_some()
    }

    #[test]
    fn cuantos_sin_ninguna_cifra() {
        let q = "¿Cuántos participantes tenían datos de genotipado de APOE?";
        assert!(falta(q, "APOE genotyping was obtained from genome-wide genotyping generated in a subset of the HRS participants [2].", ""));
        assert!(falta(q, "Se excluyeron sujetos con una tasa de falta de genotipado superior al 10% [3] (Howard, 2024).", ""));
        for bien in ["Solo 11.017 de los 13.765 participantes [3].", "Fueron doce participantes [1].", "Ningún participante los tenía [1]."] {
            assert!(!falta(q, bien, ""), "{bien}");
        }
        // un porcentaje contesta si es lo que se pide; la cifra que ya traía la pregunta, no
        assert!(!falta("¿Qué porcentaje mostró vacío existencial?", "El 21 % lo mostró [6].", ""));
        assert!(falta("How many people were followed for 28 years?", "People were followed for 28 years [1].", ""));
        // lo que no pide un dato no se toca
        assert!(!falta("¿Por qué se asocia el propósito con la mortalidad?", "Porque cuidan más su salud [1].", ""));
    }

    #[test]
    fn con_que_escala_sin_nombrarla() {
        let (q, p) = ("¿Con qué escala midieron la depresión y qué punto de corte usaron?", "Depression was measured with the 6-item Kessler Psychological Distress Scale (K6; Kessler et al., 2003).");
        assert!(falta(q, "Se midió preguntando por seis aspectos de malestar, con una escala tipo Likert de 1 a 5 [1]. El corte fue ≥13 [1].", p));
        for bien in ["Con la K6 [1].", "Con la escala de Kessler [1].", "Se usó la Escala de Malestar Psicológico de Kessler [1].", "Depression was measured with the Kessler Psychological Distress Scale [1]."] {
            assert!(!falta(q, bien, p), "{bien}");
        }
        assert!(!falta(q, "Se midió con seis preguntas [1].", "Depression was assessed with six questions."), "si ningún pasaje la nombra, no hay nada que buscar");
        assert!(!falta("¿Qué alfa tuvo la escala?", "Tuvo un alfa de .89 [1].", p));
        // si también se pide cuántos, se miran las dos cosas
        assert!(falta("¿Qué escala usaron y cuántos participantes hubo?", "Usaron la escala de Kessler con adultos jóvenes [1].", p));
    }

    #[test]
    fn que_items_sin_decir_cuales() {
        let (q, p) = ("¿Qué ítems forman la subescala de presencia de sentido del MLQ?", "the Presence subscale includes items 1, 4, 5, 6, and 9");
        assert!(falta(q, "Incluye ítems como \"I understand my life's meaning\" y otros cinco más, siendo el total de 10 preguntas [1][2].", p));
        assert!(!falta(q, "Incluye los ítems 1, 4, 5, 6 y 9 [4].", p));
        assert!(!falta(q, "Son «entiendo mi vida», «tengo un propósito» y «sé qué busco» [4].", p));
        // si ningún pasaje los trae, no hay nada que volver a buscar
        assert!(!falta(q, "Incluye ítems sobre la presencia de sentido [4].", "la subescala mide la presencia de sentido"));
        assert!(!falta("¿Qué ítem se eliminó?", "Se eliminó el ítem 15 [1].", "se eliminó el ítem 15"));
    }
}
