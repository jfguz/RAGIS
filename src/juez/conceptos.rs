//! Conceptos vecinos que un modelo pequeño cambia al traducir: «loneliness» por «aislamiento social», «distress» por «estrés». El juez, con el
//! texto delante, lo daba por bueno. Aquí se mira sin modelo, y solo se dice cuando la fuente nombra al vecino y nunca al que se afirma.
use super::Pieza;
use crate::texto::normalizar;
use regex::Regex;
use std::sync::OnceLock;

struct Vecinos {
    /// Cómo se nombra lo que se afirma, en los tres idiomas y sin tildes.
    dice: &'static str,
    /// Cómo se nombra lo que de verdad dice la fuente.
    era: &'static str,
    /// Los dos en español, con su género: para cambiarlo sin volver a preguntar.
    nombres: [(&'static str, bool); 2],
}

const AISLAMIENTO: &str = r"aislamiento|aislad[oa]s?|isolat\w+|isolamento|isolad[oa]s?";
const SOLEDAD: &str = r"soledad|solitari[oa]s?|lonel\w+|solidao";
const DETERIORO: &str = r"deterioro cognitivo|cognitive (impairment|decline)|declive cognitivo|comprometimento cognitivo";
const FIABLE: &str = r"fiabilidad|confiabilidad\w*|reliab\w+|consistencia interna|internal consistency|alfas?|alphas?|omegas?|fidedign\w+";
const VALIDEZ: &str = r"valid\w+";
const PREVALENCIA: &str = r"prevalen\w+";
const INCIDENCIA: &str = r"inciden\w+";
const AUTOESTIMA: &str = r"autoestima|self[ -]?esteem";
const AUTOEFICACIA: &str = r"auto[ -]?eficacia|self[ -]?efficacy";
const RELIGION: &str = r"religi\w+";
const ESPIRITU: &str = r"espirit\w+|spirit\w+";
const ANSIEDAD: &str = r"ansied\w+|ansios\w+|anxi\w+";
const DEPRESION: &str = r"depres\w+|depress\w+";
const MORTALIDAD: &str = r"mort\w+|muert\w+|death\w*|died|dying|surviv\w+|superviv\w+|fallec\w+|longev\w+|obito\w*";
const MORBILIDAD: &str = r"morbi\w+|comorbi\w+";

const VECINOS: &[Vecinos] = &[
    Vecinos { dice: AISLAMIENTO, era: SOLEDAD, nombres: [("aislamiento social", false), ("soledad", true)] },
    Vecinos { dice: SOLEDAD, era: AISLAMIENTO, nombres: [("soledad", true), ("aislamiento social", false)] },
    Vecinos { dice: r"estres\w*|stress\w*", era: r"distress\w*|malestar", nombres: [("estrés", false), ("malestar", false)] },
    Vecinos { dice: r"demenci\w+|dementia\w*|alzheimer", era: DETERIORO, nombres: [("demencia", true), ("deterioro cognitivo", false)] },
    Vecinos { dice: VALIDEZ, era: FIABLE, nombres: [("validez", true), ("fiabilidad", true)] },
    Vecinos { dice: r"fiabilidad|confiabilidad\w*|reliab\w+", era: VALIDEZ, nombres: [("fiabilidad", true), ("validez", true)] },
    Vecinos { dice: PREVALENCIA, era: INCIDENCIA, nombres: [("prevalencia", true), ("incidencia", true)] },
    Vecinos { dice: INCIDENCIA, era: PREVALENCIA, nombres: [("incidencia", true), ("prevalencia", true)] },
    Vecinos { dice: AUTOESTIMA, era: AUTOEFICACIA, nombres: [("autoestima", true), ("autoeficacia", true)] },
    Vecinos { dice: AUTOEFICACIA, era: AUTOESTIMA, nombres: [("autoeficacia", true), ("autoestima", true)] },
    Vecinos { dice: RELIGION, era: ESPIRITU, nombres: [("religiosidad", true), ("espiritualidad", true)] },
    Vecinos { dice: ESPIRITU, era: RELIGION, nombres: [("espiritualidad", true), ("religiosidad", true)] },
    Vecinos { dice: ANSIEDAD, era: DEPRESION, nombres: [("ansiedad", true), ("depresión", true)] },
    Vecinos { dice: DEPRESION, era: ANSIEDAD, nombres: [("depresión", true), ("ansiedad", true)] },
    Vecinos { dice: r"morbilidad|morbidity|morbidade", era: MORTALIDAD, nombres: [("morbilidad", true), ("mortalidad", true)] },
    Vecinos { dice: r"mortalidad|mortality|mortalidade", era: MORBILIDAD, nombres: [("mortalidad", true), ("morbilidad", true)] },
    Vecinos { dice: r"suicidios?|suicides?", era: r"suicid[a-z]+ (ideation|thoughts?)|ideacion suicida|ideacao suicida|pensamientos suicidas", nombres: [("suicidio", false), ("ideación suicida", true)] },
    Vecinos { dice: r"(relacion|asociacion|correlacion)(es)? inversas?|inverse(ly)? (relat|associat|correlat)\w+", era: r"reverse causa\w+|causa(lidad|cion) (inversa|reversa)", nombres: [("relación inversa", true), ("causalidad inversa", true)] },
    Vecinos { dice: r"riesgos? relativos?|relative risks?|riscos? relativos?", era: r"hazard ratios?|odds ratios?", nombres: [("riesgo relativo", false), ("cociente", false)] },
];

fn patrones() -> &'static [(Regex, Regex)] {
    static RE: OnceLock<Vec<(Regex, Regex)>> = OnceLock::new();
    RE.get_or_init(|| VECINOS.iter().map(|v| (Regex::new(&format!(r"\b(?:{})\b", v.dice)).expect("patrón"), Regex::new(&format!(r"\b(?:{})\b", v.era)).expect("patrón"))).collect())
}

fn cambiados(afirmacion: &str, fuente: &str) -> Vec<&'static Vecinos> {
    let (a, f) = (normalizar(afirmacion), normalizar(fuente));
    VECINOS.iter().zip(patrones()).filter(|(_, (dice, era))| dice.is_match(&a) && !era.is_match(&a) && !dice.is_match(&f) && era.is_match(&f)).map(|x| x.0).collect()
}

/// Lo que la afirmación nombra y la fuente no, con lo que la fuente nombra en su lugar.
pub(super) fn vecino(afirmacion: &str, pasajes: &[Pieza]) -> Option<(&'static str, &'static str)> {
    let fuente = pasajes.iter().flat_map(|p| [p.de, p.texto]).collect::<Vec<_>>().join("\n");
    cambiados(afirmacion, &fuente).first().map(|v| (v.nombres[0].0, v.nombres[1].0))
}

/// La misma frase con el concepto que dice la fuente, si basta con cambiar una palabra: «del aislamiento social» → «de la soledad».
pub fn en_su_sitio(frase: &str, fuente: &str) -> String {
    let mut t = frase.to_string();
    for v in cambiados(frase, fuente) {
        let [(mal, _), (bien, ella)] = v.nombres;
        if bien == "cociente" {
            continue;
        }
        // si detrás va un adjetivo («el aislamiento social percibido») no concordaría: que lo rechace el juez
        let re = Regex::new(&format!(r"(?i)\b(?:(del|al|el|de la|a la|la) )?{mal}\b( \p{{L}}+(?:ad[oa]s?|id[oa]s?|iv[oa]s?|ic[oa]s?|os[oa]s?)\b)?")).expect("patrón");
        if re.captures_iter(&t).any(|c| c.get(2).is_some()) {
            continue;
        }
        t = re.replace_all(&t, |c: &regex::Captures| {
            let delante = c.get(1).map_or("", |m| m.as_str());
            let nuevo = match (delante.to_lowercase().as_str(), ella) {
                ("", _) => String::new(),
                ("del" | "de la", true) => "de la ".into(),
                ("del" | "de la", false) => "del ".into(),
                ("al" | "a la", true) => "a la ".into(),
                ("al" | "a la", false) => "al ".into(),
                (_, true) => "la ".into(),
                (_, false) => "el ".into(),
            };
            let junto = format!("{nuevo}{bien}");
            if c[0].starts_with(char::is_uppercase) { junto[..1].to_uppercase() + &junto[1..] } else { junto }
        }).into_owned();
    }
    t
}

#[cfg(test)]
mod pruebas {
    use super::*;

    const O: &str = "Purpose in life explained an estimated 88 % of the association between loneliness and mortality risk.";

    #[test]
    fn un_concepto_no_se_cambia_por_su_vecino() {
        let v = |a: &str, f: &str| vecino(a, &super::super::sueltos(&[f]));
        let mal = "El propósito explica un 88 % de la asociación entre el aislamiento social y el riesgo de mortalidad.";
        assert_eq!(v(mal, O), Some(("aislamiento social", "soledad")));
        assert_eq!(en_su_sitio(mal, O), "El propósito explica un 88 % de la asociación entre la soledad y el riesgo de mortalidad.");
        assert_eq!(en_su_sitio("El efecto del aislamiento social percibido es indirecto.", O), "El efecto del aislamiento social percibido es indirecto.");
        assert_eq!(en_su_sitio("Aislamiento social y mortalidad van juntos.", O), "Soledad y mortalidad van juntos.");
        assert_eq!(en_su_sitio("La relación inversa entre propósito y mortalidad juega un papel central.", "The results suggested that reverse causation plays the central role in explaining the negative relation."), "La causalidad inversa entre propósito y mortalidad juega un papel central.");
        assert_eq!(en_su_sitio("Aumentó la demencia.", "Risk of cognitive impairment increased."), "Aumentó el deterioro cognitivo.");
        assert!(v("Redujo el estrés.", "It reduced psychological distress.").is_some());
        // si la fuente nombra los dos, o ninguno, no se dice nada
        for (a, f) in [(mal, "Loneliness and social isolation predicted mortality."), ("La soledad predice la mortalidad.", O), ("Baja el estrés.", "It lowers stress and distress."), ("Tiene validez y fiabilidad.", "Alpha was .90."), ("Mejoró el ánimo.", O)] {
            assert_eq!(v(a, f), None, "{a}");
            assert_eq!(en_su_sitio(a, f), a);
        }
    }
}
