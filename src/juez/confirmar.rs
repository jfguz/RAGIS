//! La segunda opinión: la misma frase, como pregunta de sí o no. Encuentra papeles cambiados y grupos distintos que el
//! veredicto deja pasar, pero a veces dice «no» a frases ciertas por muy poco: entonces desempata una tercera.
use crate::ia::Ia;
use crate::texto;
use regex::Regex;
use std::sync::OnceLock;

const PREGUNTA: &str = "Contesta a la pregunta solo con lo que dice el TEXTO, al pie de la letra. «sí»: el TEXTO lo dice, con las mismas variables en el mismo papel, el mismo grupo de personas y la misma cantidad. «no»: el TEXTO dice lo contrario. «el texto no lo dice»: habla de otra variable, de otro grupo, de otra cantidad, o no da ese dato.";
const DESEMPATE: &str = "Lee el TEXTO y la FRASE. ¿Quien lea el TEXTO puede dar la FRASE por cierta? «sí»: el TEXTO la dice, aunque sea con otras palabras, en otro idioma, resumida o con menos detalle. «no»: cambia una cifra, el grupo, la dirección o quién predice a quién; convierte una asociación en causa; exagera; o añade algo que el TEXTO no dice.";
/// Cuánto han de sumar las dos respuestas (en logaritmos de la razón) para dar la frase por buena tras un «no». Elegido con
/// 72 desacuerdos reales, leídos uno a uno, y los casos de `eval/juez-*.json`: la falsa más alta que no es de `papeles` se
/// queda en 1,8, salvo una que mezcla dos cuestionarios.
const BASTA: f64 = 2.5;

/// ¿Dice la frase quién predice, media o modera a quién? Al cambiarlos de sitio todas las palabras coinciden, y el desempate
/// no lo nota: con ellas vale el primer «no».
fn papeles(afirmacion: &str) -> bool {
    static RE: OnceLock<Regex> = OnceLock::new();
    RE.get_or_init(|| Regex::new(r"\b(predi(jo|cen?|jeron|ctor\w*|cts?|cted|cting)|medi(o|an?|aron)( \w+mente)? (la|el|los|las|entre)|mediador\w*|mediat(es?|ed|ing|ion)|moder(o|an?|aron|ador\w*|ates?|ated|ating)|explic(o|an?|aron)|explain(s|ed)?|influy\w*|influenc\w*|depende\w*|efecto indirecto|indirect effect)\b").expect("patrón"))
        .is_match(&texto::normalizar(afirmacion))
}

/// «La edad predijo…» → «¿Es cierto que la edad predijo…?», en el idioma de la frase: mezclarlos confunde al modelo.
fn en_pregunta(afirmacion: &str) -> String {
    let a = afirmacion.trim().trim_end_matches('.');
    if crate::literatura::consulta::idioma(a) == "en" {
        // «Is it true that The median…»: el artículo del principio va en minúscula; un nombre propio, no
        let comun = ["The ", "In ", "A ", "An ", "This ", "These ", "There ", "It ", "No ", "Higher ", "Lower ", "More ", "Most ", "People "].iter().any(|x| a.starts_with(x));
        return if comun { format!("Is it true that {}{}?", a[..1].to_lowercase(), &a[1..]) } else { format!("Is it true that {a}?") };
    }
    let primera: Vec<char> = a.chars().take_while(|c| !c.is_whitespace()).collect();
    // una sigla («MLQ») o una cifra se quedan como están
    let sigla = primera.len() > 1 && !primera[1..].iter().all(|c| c.is_lowercase() || !c.is_alphabetic());
    let mut cs = a.chars();
    match cs.next() {
        Some(x) if !sigla => format!("¿Es cierto que {}{}?", x.to_lowercase(), cs.as_str()),
        _ => format!("¿Es cierto que {a}?"),
    }
}

/// Por qué no se da por buena una frase a la que el veredicto dijo «respalda»; `None` si se confirma.
pub(super) async fn reparo(ia: &Ia, texto: &str, afirmacion: &str) -> Result<Option<&'static str>, String> {
    let (dice, primera) = ia.elegir(PREGUNTA, &format!("TEXTO: {texto}\nPREGUNTA: {}", en_pregunta(afirmacion)), "respuesta", &["sí", "no", "el texto no lo dice"]).await?;
    if dice == "sí" {
        return Ok(None);
    }
    if let Some(a) = primera.filter(|_| !papeles(afirmacion)) {
        let (dice, segunda) = ia.elegir(DESEMPATE, &format!("TEXTO: {texto}\nFRASE: {}", afirmacion.trim()), "respuesta", &["sí", "no"]).await?;
        if dice == "sí" && segunda.is_some_and(|b| a + b > BASTA) {
            return Ok(None);
        }
    }
    Ok(Some(if dice == "no" { "Dos comprobaciones no coinciden: compara la frase con el pasaje." } else { "El pasaje habla del asunto, pero no dice exactamente eso." }))
}

/// «El bajo propósito podría causar…», «se menciona que una cosa causa la otra»: cuenta una explicación posible, no la afirma. Si el
/// pasaje la plantea con sus palabras, da igual que el estudio solo haya observado.
pub(super) fn como_hipotesis(afirmacion: &str) -> bool {
    static RE: OnceLock<Regex> = OnceLock::new();
    let re = RE.get_or_init(|| {
        Regex::new(r"\b(podrian?|es posible que|hipotesis|se (menciona|plantea|propone|sugiere|contempla) que|(los|las) autor[ae]s (plantean|proponen|sugieren) que|might|could|hypothes\w+|(authors|they) (propose|suggest)|it is (suggested|proposed|possible) that|poderia[m]?)\b").expect("patrón")
    });
    re.is_match(&texto::normalizar(afirmacion))
}

#[cfg(test)]
mod pruebas {
    use super::*;

    #[test]
    fn afirmacion_en_pregunta() {
        assert_eq!(en_pregunta("La edad predijo la soledad."), "¿Es cierto que la edad predijo la soledad?");
        assert_eq!(en_pregunta("MLQ tiene diez ítems"), "¿Es cierto que MLQ tiene diez ítems?");
        assert_eq!(en_pregunta("The median follow-up of the study was 8 years."), "Is it true that the median follow-up of the study was 8 years?");
        assert_eq!(en_pregunta("Howard and colleagues followed the participants for 8 years."), "Is it true that Howard and colleagues followed the participants for 8 years?");
        assert_eq!(en_pregunta("O apoio social ajuda."), "¿Es cierto que o apoio social ajuda?");
    }

    #[test]
    fn lo_que_se_plantea_no_se_afirma() {
        for f in ["El vínculo podría surgir porque el bajo propósito causa una peor salud.", "También se menciona que una peor salud causa mayor mortalidad.", "Purpose might reduce mortality."] {
            assert!(como_hipotesis(f), "{f}");
        }
        for f in ["El propósito reduce la mortalidad.", "El ejercicio puede mejorar el ánimo.", "Se sugiere un seguimiento más largo."] {
            assert!(!como_hipotesis(f), "{f}");
        }
    }

    #[test]
    fn frases_que_reparten_papeles() {
        for f in ["La autocompasión medió la relación entre sentido y depresión.", "El sentido del trabajo predijo el abandono.", "La soledad media parcialmente la asociación.", "Age moderated the effect."] {
            assert!(papeles(f), "{f}");
        }
        for f in ["La edad media fue de 72,1 años.", "The median follow-up was 8 years.", "El sentido de vida se asocia con menos depresión.", "La escala tiene dos factores."] {
            assert!(!papeles(f), "{f}");
        }
    }
}
