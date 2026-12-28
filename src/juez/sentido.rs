//! Dos trampas que no se ven leyendo solo la frase más parecida: que esa frase cuente qué se quiso estudiar, y no qué se encontró; y que el
//! artículo diga lo contrario en otra. «Exploramos si el marcador se asociaba con la audición» no respalda que se asociara.
use crate::ia::Ia;
use crate::texto;
use regex::Regex;
use std::sync::OnceLock;

fn re(celda: &'static OnceLock<Regex>, patron: &str) -> &'static Regex {
    celda.get_or_init(|| Regex::new(patron).expect("patrón"))
}

/// ¿La frase cuenta un propósito, una pregunta o lo que se esperaba, sin decir qué salió?
pub(super) fn solo_intencion(frase: &str) -> bool {
    static PIDE: OnceLock<Regex> = OnceLock::new();
    static SALE: OnceLock<Regex> = OnceLock::new();
    let f = texto::normalizar(frase);
    let pide = re(&PIDE, r"\b(we|this (study|paper|article|work)|the (present|current) study|authors?)\b[^.]{0,30}\b(explored?|examined?|aim(s|ed)?|sought|investigated?|assess(ed)?|evaluated?|test(ed)?|hypothesi[sz]ed?|expected)\b|\b(aims?|purpose|objectives?|goal) (of|was|were|is)\b|^to (explore|examine|investigate|assess|evaluate|determine|test)\b|\b(objetivos?|proposito) (del?|de este|fue|fueron|era|es|consist\w+)\b|\b(se (exploro|examino|investigo|evaluo|analizo|propuso|esperaba)|busco|pretendio|exploramos|examinamos|evaluamos|investigamos)\b|\bhipotesis\b");
    let sale = re(&SALE, r"\b(found|show(s|ed|n)?|reveal(s|ed)?|observed|indicat\w+|results?|significant\w*|confirm\w*|support(s|ed)|did not|was not|were not|encontr\w+|mostr\w+|hall(o|amos|aron|ad[oa]s?)|resultados?|significativ\w+|revel\w+|confirm\w+|observ(o|aron)|p ?[<=>])");
    pide.is_match(&f) && !sale.is_match(&f)
}

/// ¿Afirma la frase que algo se asocia, cambia o difiere? Solo entonces importa lo de arriba: «evaluamos la soledad con la UCLA» sí respalda
/// que se midió con ella.
pub(super) fn afirma_resultado(afirmacion: &str) -> bool {
    static RE: OnceLock<Regex> = OnceLock::new();
    re(&RE, r"\b(asoci(o|a|an|aron|ad[oa]s?)|relacion(o|a|an|aron)|correlacion(o|a|an|aron)|predij\w+|predic(e|en)|redu(jo|jeron|ce|cen)|aument(o|a|an|aron)|mejor(o|a|an|aron|es)|peor(es)?|empeor\w+|influ(yo|ye|yeron|yen)|afect(o|a|an|aron)|(con|un|una|tuvo|hubo|with) (mas|menos|mayor(es)?|menor(es)?|higher|lower) \w+|associated|correlated|predict(s|ed)|reduc(es|ed)|increas(es|ed)|improv(es|ed)|worse|better|higher|lower)\b")
        .is_match(&texto::normalizar(afirmacion)) && !solo_intencion(afirmacion)
}

/// Lo que el estudio quería saber no respalda que lo encontrara: esas frases no se miran, si hay otras.
pub(super) fn sin_intenciones(afirmacion: &str, mut trozos: Vec<(usize, String)>) -> Vec<(usize, String)> {
    if afirma_resultado(afirmacion) && trozos.iter().any(|x| !solo_intencion(&x.1)) {
        trozos.retain(|x| !solo_intencion(&x.1));
    }
    trozos
}

/// ¿Dice la frase que algo no se asoció, no cambió o no difirió?
fn niega(frase: &str) -> bool {
    static RE: OnceLock<Regex> = OnceLock::new();
    re(&RE, r"\b(no|not|nor|neither|without|sin|ni|nao|sem|ningun\w*|absence of|ausencia de)\b[^.;]{0,60}\b(associat\w*|relat\w*|correlat\w*|differ\w*|significan\w*|predict\w*|effects?|asoci\w*|relacion\w*|correlacion\w*|difer\w*|significativ\w*|predi\w*|efectos?|cambi\w*|change\w*)|\b(was|were|did|does|do) not\.?$")
        .is_match(texto::normalizar(frase).trim_end_matches(['.', ' ']))
}

/// Las frases del artículo que podrían negar la afirmación: dicen que algo no pasó y son las que más se le parecen. Vacío si no afirma nada
/// que se pueda negar así, o si ya es ella misma una negación.
pub async fn que_podrian_negarla(ia: &Ia, afirmacion: &str, pasajes: &[&str]) -> Vec<String> {
    if !afirma_resultado(afirmacion) || niega(afirmacion) {
        return vec![];
    }
    let mut frases: Vec<String> = pasajes.iter().flat_map(|p| super::frases_de(p)).filter(|f| (30..600).contains(&f.len()) && niega(f)).take(80).collect();
    if frases.is_empty() {
        return vec![];
    }
    let mut textos = vec![afirmacion.to_string()];
    textos.append(&mut frases);
    let Ok(v) = ia.vectores(&textos).await else { return vec![] };
    let coseno = |b: &[f32]| v[0].iter().zip(b).map(|(x, y)| x * y).sum::<f32>();
    let mut orden: Vec<(f32, usize)> = (1..v.len()).map(|i| (coseno(&v[i]), i)).filter(|x| x.0 >= PARECIDA).collect();
    orden.sort_by(|a, b| b.0.total_cmp(&a.0));
    orden.into_iter().take(3).map(|(_, i)| textos[i].clone()).collect()
}
const PARECIDA: f32 = 0.55;

const LO_NIEGA: &str = "Lee la FRASE DEL ARTÍCULO y la AFIRMACIÓN. ¿Dice la frase que justo eso NO ocurre?
«lo niega»: habla de las mismas dos cosas que la afirmación, en las mismas personas, y dice que entre ellas no hay relación, diferencia ni efecto.
«otra cosa»: lo que no ocurre es con otra variable, otra medida, otro grupo, otro momento o después de otro ajuste, o la frase no llega a decirlo.";

/// La primera de esas frases que dice justo lo contrario que la afirmación.
pub async fn la_niega(ia: &Ia, obra: &str, afirmacion: &str, frases: &[String]) -> Result<Option<String>, String> {
    for f in frases {
        let (dice, _) = ia.elegir(LO_NIEGA, &format!("FRASE DEL ARTÍCULO: {f}\nAFIRMACIÓN: {}", afirmacion.trim()), "respuesta", &["lo niega", "otra cosa"]).await?;
        // se avisa de una contradicción, que es grave: la tiene que ver también el juez, con esa frase delante y nada más
        if dice == "lo niega" && super::juzgar(ia, afirmacion, &[super::Pieza { de: obra, texto: f }]).await?.veredicto == super::Veredicto::Contradice {
            return Ok(Some(f.clone()));
        }
    }
    Ok(None)
}

#[cfg(test)]
mod pruebas {
    use super::*;

    #[test]
    fn querer_saberlo_no_es_encontrarlo() {
        for f in ["Third, we explored factors associated with hearing thresholds, including age and plasma levels.", "This study aimed to examine whether purpose predicts mortality.",
            "El objetivo del estudio fue analizar la relación entre sentido y burnout.", "We hypothesized that higher purpose would be associated with less pain.", "To explore whether hearing differed by severity, we assessed phenotype."] {
            assert!(solo_intencion(f), "{f}");
        }
        for f in ["We examined both groups together and found that age was associated with purpose.", "Older age was associated with higher thresholds.", "Se evaluó la relación y resultó significativa (p < .05).", "Higher purpose predicted lower mortality."] {
            assert!(!solo_intencion(f), "{f}");
        }
    }

    #[test]
    fn que_afirma_y_que_niega() {
        assert!(afirma_resultado("Los niveles del marcador se asociaron con peores umbrales auditivos."));
        assert!(!afirma_resultado("La versión se validó con 185 adultos mayores y sus subescalas tuvieron alfas de 0,81 y 0,77."));
        assert!(!afirma_resultado("La soledad se midió con la escala UCLA.") && !afirma_resultado("El estudio exploró si el propósito se asocia con la mortalidad: se exploró sin más."));
        for f in ["Phenotype and plasma level were not associated with hearing thresholds.", "Older age was associated with higher thresholds, whereas phenotype and level were not.", "No se encontraron diferencias entre los grupos.", "No significant associations were identified."] {
            assert!(niega(f), "{f}");
        }
        assert!(!niega("Older age was associated with higher thresholds."));
    }
}
