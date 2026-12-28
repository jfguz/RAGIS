//! La conclusión que el modelo añade al final: «…, lo que indica que el propósito no predice menos mortalidad». El juez daba por buena la
//! frase por su primera parte. Lo que va detrás de «lo que indica que» se comprueba solo y, si la fuente no lo dice, se quita.
use super::{con_apoyo, Pieza, Veredicto};
use crate::ia::Ia;
use regex::Regex;
use std::sync::OnceLock;

#[derive(Debug, PartialEq)]
struct Cola {
    /// La frase sin ella, con sus citas en su sitio.
    sin: String,
    /// Lo que afirma, como frase aparte.
    dice: String,
}

fn cola(frase: &str) -> Option<Cola> {
    static RE: OnceLock<Regex> = OnceLock::new();
    let re = RE.get_or_init(|| {
        Regex::new(r"(?is)^(?P<antes>.{25,}?),? (?:(?:lo que|lo cual|o que) (?:indic|sug[ei]|implic|signific|demuestr|demonstr|confirm|evidenci|muestr|mostr|refuerz|refleja)\w* que|(?:indicando|sugiriendo|sugerindo|demostrando|demonstrando|confirmando|evidenciando) que|which (?:suggests?|indicates?|implies|means|shows|confirms|demonstrates) that|(?:suggesting|indicating|implying|showing|confirming|demonstrating|meaning) that) (?P<dice>[^\[\]]{12,}?)(?P<citas>(?:\s*\[[\d,\s]+\])*)\s*\.?(?P<mas>(?:\s*\[[\d,\s]+\])*)\s*$")
            .expect("patrón")
    });
    let c = re.captures(frase.trim())?;
    let antes = c["antes"].trim_end_matches([',', ' ', ';']);
    // dentro de una cita literal lo dice el artículo; con dos frases, no es una cola
    if antes.matches(['“', '«']).count() != antes.matches(['”', '»']).count() || c["dice"].contains(". ") {
        return None;
    }
    let marcas = format!("{}{}", c["citas"].trim(), c["mas"].trim());
    let dice = c["dice"].trim();
    let mut letras = dice.chars();
    let dice = letras.next().map(|l| l.to_uppercase().chain(letras).collect::<String>())?;
    let marcas = if antes.ends_with(']') { "" } else { &marcas };
    Some(Cola { sin: format!("{antes}{}{marcas}.", if marcas.is_empty() { "" } else { " " }), dice: format!("{dice}.") })
}

/// La frase, sin la conclusión que su fuente no dice.
pub async fn sin_la_suya(ia: &Ia, frase: &str, pasajes: &[Pieza<'_>], pasaje: usize, apoyo: &str) -> Result<String, String> {
    let Some(c) = cola(frase) else { return Ok(frase.to_string()) };
    let j = con_apoyo(ia, &c.dice, pasajes, pasaje, apoyo.to_string()).await?;
    Ok(if j.veredicto == Veredicto::Respalda { frase.to_string() } else { c.sin })
}

#[cfg(test)]
mod pruebas {
    use super::*;

    #[test]
    fn donde_empieza_su_conclusion() {
        let c = |t: &str| cola(t).map(|c| (c.sin, c.dice));
        assert_eq!(
            c("La causalidad inversa juega un papel central, lo que indica que el propósito no predice menos mortalidad [1]."),
            Some(("La causalidad inversa juega un papel central [1].".into(), "El propósito no predice menos mortalidad.".into()))
        );
        assert_eq!(
            c("The hazard ratio fell from 2.59 to 1.77 [3], suggesting that previous claims of an independent effect are premature [3][6]."),
            Some(("The hazard ratio fell from 2.59 to 1.77 [3].".into(), "Previous claims of an independent effect are premature.".into()))
        );
        assert_eq!(c("La razón de riesgo cae a 1.20 al ajustar, lo que sugiere que la salud basal explica la asociación. [4]").unwrap().0, "La razón de riesgo cae a 1.20 al ajustar [4].");
        for no in [
            "El propósito predijo menos mortalidad en los dos modelos [1].",
            "According to Wang (2025): “Purpose was inversely associated with disconnection, indicating that older adults showed lower loneliness.” [2].",
            "Los autores dicen que la edad importa, lo que respalda las hipótesis 2a–2c [1].",
        ] {
            assert_eq!(c(no), None, "{no}");
        }
    }
}
