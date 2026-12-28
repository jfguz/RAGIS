//! «¿Por qué tener propósito a los 52 protege de la demencia?» da algo por hecho. Quien contesta el porqué lo da por bueno,
//! aunque los artículos digan otra cosa: aquí se comprueba como cualquier afirmación y, si no se sostiene, se avisa delante.
use super::segunda::{self, no_dicen};
use super::{tema, texto, Contexto, Frase};
use crate::ia::{Ia, SIN_FORMATO};
use crate::juez::{self, Veredicto};
use regex::Regex;
use serde_json::json;
use std::collections::HashSet;
use std::sync::OnceLock;

/// Pasajes contra los que se comprueba: los más cercanos.
pub(super) const CUANTOS: usize = 4;

const SUPONE: &str = "Una PREGUNTA pide explicar algo que da por cierto. Escribe eso que da por cierto como una afirmación completa, en el idioma de la pregunta, con sus edades, cifras y condiciones, y sin nombrar autores. «¿Por qué el ejercicio diario previene la depresión en mayores según Ruiz?» → «El ejercicio diario previene la depresión en mayores». Responde solo JSON.";
const SUPONE_EN: &str = "A QUESTION asks for the reason behind something it takes as true. Write that something as one complete statement in English, using only the words of the question, with its ages, figures and conditions, and without naming authors. Add nothing. \"Why does daily exercise prevent depression in older people according to Ruiz?\" → \"Daily exercise prevents depression in older people\". Answer with JSON only.";

/// ¿Pide el porqué de algo?
pub fn pide_razon(pregunta: &str) -> bool {
    static RE: OnceLock<Regex> = OnceLock::new();
    let re = RE.get_or_init(|| Regex::new(r"^[^a-z]*(y )?(por que|a que se debe|cual es la razon|cuales son las razones|que explica que|como se explica que|why|how come|what explains why|por qual razao)\b").expect("patrón"));
    re.is_match(&texto::normalizar(pregunta))
}

/// ¿Da algo por cierto? Las del porqué, y «¿qué ventajas encontró…?».
pub(crate) fn da_por_hecho(pregunta: &str) -> bool {
    static RE: OnceLock<Regex> = OnceLock::new();
    let re = RE.get_or_init(|| Regex::new(r"\b(que|cuales son l[ao]s|what( are the)?|which|quais( sao [ao]s)?) (ventajas?|beneficios?|mejoras?|advantages?|benefits?|improvements?|vantagens|vantagem|melhorias?)\b").expect("patrón"));
    pide_razon(pregunta) || re.is_match(&texto::normalizar(pregunta))
}

/// En español y en portugués lo que se da por hecho está escrito tal cual detrás de «por qué»: no hace falta pedírselo al
/// modelo, que lo adorna con datos suyos.
pub(super) fn escrita(pregunta: &str) -> Option<String> {
    static INICIO: OnceLock<Regex> = OnceLock::new();
    static COLA: OnceLock<Regex> = OnceLock::new();
    let inicio = INICIO.get_or_init(|| Regex::new(r"(?i)^[^\p{L}]*(?:y )?(?:por qu[eéê]|a qu[eé] se debe que|cu[aá]l es la raz[oó]n (?:de|por la) que|qu[eé] explica que|c[oó]mo se explica que|por qual raz[aã]o)\s*,?\s*(?:(?:seg[uú]n|segundo|de acuerdo con)\s[^,?]+,\s*)?([^?]+)").expect("patrón"));
    // «… según Sutin», «… y cómo cambió el alfa»: eso ya es otra cosa
    let cola = COLA.get_or_init(|| Regex::new(r"(?i),?\s+(?:seg[uú]n|segundo|de acuerdo con|(?:y|e) (?:c[oó]mo|qu[eé]|cu[aá]l(?:es)?|cu[aá]nt[oa]s?|d[oó]nde|cu[aá]ndo|por qu[eé]|quais?|quant[oa]s?))\s.*$").expect("patrón"));
    let resto = inicio.captures(pregunta)?.get(1)?.as_str().trim();
    let resto = cola.replace(resto, "");
    let mut letras = resto.trim().chars();
    Some(letras.next()?.to_uppercase().chain(letras).collect())
}

/// ¿Lo que se da por hecho es una relación o una comparación («protege», «más que»)? Es donde se cuelan las premisas falsas. De un
/// hecho suelto («se eliminó el ítem 15») el juez dice a menudo que no consta aunque el artículo lo cuente con otras palabras.
fn relaciona(supone: &str) -> bool {
    static RE: OnceLock<Regex> = OnceLock::new();
    let re = RE.get_or_init(|| {
        Regex::new(r"\b(mas|menos|mayor(es)?|menor(es)?|mejor(es)?|peor(es)?|more|less|fewer|higher|lower|better|worse|greater|than|maior(es)?|melhor(es)?|pior(es)?|asoci\w*|associa\w*|relacion\w*|relat(ed|es?)|relaciona\w*|predi[cjz]\w*|predict\w*|preve\w*|previ[ente]\w*|prote[cgj]\w*|caus\w*|provoc\w*|produ[cz]\w*|aument\w*|increas\w*|disminu\w*|diminu\w*|reduc\w*|reduz\w*|decreas\w*|mejor[ae]\w*|improv\w*|empeor\w*|worsen\w*|influ\w*|afect\w*|affect\w*|favorec\w*|impid\w*|evita\w*|alarg\w*|lead(s|ing)?|led|deriv\w*|depend\w*|determin\w*)\b").expect("patrón")
    });
    re.is_match(&texto::normalizar(supone))
}

/// Pone delante de la respuesta lo que la pregunta da por hecho y los artículos no sostienen.
pub async fn avisar(ia: &Ia, pregunta: &str, ctx: &Contexto, v: &mut Vec<Frase>) -> Result<(), String> {
    // si ya empieza con un aviso, la segunda lectura lo miró
    if !pide_razon(pregunta) || v.first().is_none_or(|f| f.estado == "aviso") || ctx.fuentes.is_empty() {
        return Ok(());
    }
    let supone = match escrita(pregunta) {
        Some(x) => x,
        None => {
            let forma = json!({"type": "object", "required": ["afirmacion"], "properties": {"afirmacion": {"type": "string"}}});
            match ia.json_con_forma(if ctx.idioma == "en" { SUPONE_EN } else { SUPONE }, &format!("{}: {pregunta}", if ctx.idioma == "en" { "QUESTION" } else { "PREGUNTA" }), 120, forma).await {
                Err(e) if e == SIN_FORMATO => return Ok(()),
                r => r?["afirmacion"].as_str().unwrap_or("").trim().trim_matches(['.', '«', '»', '"', '¿', '?', ' ']).to_string(),
            }
        }
    };
    if supone.chars().count() < 12 || !tema::sale_de(&supone, pregunta) {
        return Ok(());
    }
    let piezas = ctx.piezas();
    let mut lo_dicen = false;
    for i in 0..piezas.len().min(CUANTOS) {
        let j = juez::juzgar(ia, &supone, &piezas[i..=i]).await?;
        match j.veredicto {
            // un pasaje que dice lo contrario pesa más que otro que lo sugiere
            Veredicto::Contradice => {
                quitar_lo_supuesto(v, &supone);
                v.insert(0, al_contrario(ctx.idioma, &segunda::en_medio(&supone, pregunta), i + 1, &j.apoyo));
                return Ok(());
            }
            Veredicto::Respalda => lo_dicen = true,
            _ => {}
        }
    }
    if !lo_dicen && relaciona(&supone) {
        quitar_lo_supuesto(v, &supone);
        v.insert(0, no_dicen(ctx.idioma, &supone, pregunta));
    }
    Ok(())
}

/// Tras avisar de que no lo dicen, sobra la frase que lo repite como si lo dijeran y que tampoco se pudo confirmar.
fn quitar_lo_supuesto(v: &mut [Frase], supone: &str) {
    let raices = |t: &str| -> HashSet<String> { texto::terminos(t).into_iter().map(|w| w.chars().take(5).collect()).collect() };
    let suyas = raices(supone);
    for f in v.iter_mut().filter(|f| !f.quitada && f.estado != "aviso" && f.estado != Veredicto::Respalda.id()) {
        let dichas = raices(&f.texto);
        f.quitada = suyas.len() > 1 && suyas.iter().filter(|w| dichas.contains(*w)).count() * 5 >= suyas.len() * 4;
    }
}

/// «La pregunta da por hecho que «…», pero [5] dice: «…».»
fn al_contrario(idioma: &str, supone: &str, fuente: usize, dice: &str) -> Frase {
    let dice = dice.trim().trim_end_matches('.');
    let texto = match idioma {
        "en" => format!("The question takes for granted that “{supone}”, but [{fuente}] says: “{dice}”."),
        "pt" => format!("A pergunta dá por certo que «{supone}», mas [{fuente}] diz: «{dice}»."),
        _ => format!("La pregunta da por hecho que «{supone}», pero [{fuente}] dice: «{dice}»."),
    };
    Frase { texto, estado: "aviso".into(), citas: vec![fuente], ..Default::default() }
}

#[cfg(test)]
mod pruebas {
    use super::*;

    #[test]
    fn la_frase_que_repite_lo_que_no_dicen_se_quita() {
        let f = |t: &str, e: &str| Frase { texto: t.into(), estado: e.into(), citas: vec![1], ..Default::default() };
        let mut v = vec![
            f("Según el estudio, tener propósito a los 52 años podría proteger contra la demencia a los 80 porque establece una cascada [1].", "no_consta"),
            f("El propósito se asocia con estilos de vida más saludables [6].", "respalda"),
            f("La asociación entre el propósito a los 52 años y la demencia fue nula [2].", "no_consta"),
        ];
        quitar_lo_supuesto(&mut v, "Tener propósito a los 52 años protege de la demencia a los 80");
        assert_eq!(v.iter().map(|f| f.quitada).collect::<Vec<_>>(), [true, false, false]);
    }

    #[test]
    fn solo_las_que_piden_un_porque() {
        for q in ["¿Por qué tener propósito protege de la demencia?", "Why does purpose protect against dementia?", "¿A qué se debe que las mujeres puntúen más?", "¿Y por qué ocurre?"] {
            assert!(pide_razon(q), "{q}");
        }
        for q in ["¿Qué porcentaje abandonó?", "¿Qué dicen los autores sobre por qué ocurre?", "What is the reason given by the authors?"] {
            assert!(!pide_razon(q) && !da_por_hecho(q), "{q}");
        }
        assert!(da_por_hecho("¿Qué ventajas encontró Soler (2025) en la de tres factores?") && da_por_hecho("What benefits did they find?") && !da_por_hecho("¿Qué relación encontró Soler (2025) con la mortalidad?"));
    }

    #[test]
    fn relaciones_y_hechos_sueltos() {
        for x in ["Tener más propósito en la vida aumenta la mortalidad", "Tener propósito a los 52 años protege de la demencia a los 80", "Purpose in life at age 52 predicted dementia at age 80", "Los sedentarios tienen más sentido de la vida que quienes hacen CrossFit", "O propósito previne a demência", "Healthcare workers have more negative attitudes"] {
            assert!(relaciona(x), "{x}");
        }
        for x in ["Se eliminó el ítem 15 del PIL en la muestra clínica española", "The authors excluded participants under 50", "Se usó la rotación oblimin"] {
            assert!(!relaciona(x), "{x}");
        }
    }

    #[test]
    fn lo_supuesto_se_toma_de_la_pregunta() {
        for (q, x) in [
            ("¿Por qué tener propósito a los 52 años protege de la demencia a los 80 según Sutin y colaboradores?", "Tener propósito a los 52 años protege de la demencia a los 80"),
            ("¿Por qué se eliminó el ítem 15 del PIL en la muestra clínica española y cómo cambió el alfa?", "Se eliminó el ítem 15 del PIL en la muestra clínica española"),
            ("¿A qué se debe que las mujeres puntúen más? Explícalo.", "Las mujeres puntúen más"),
            ("¿Por qué, según Hill, el propósito alarga la vida?", "El propósito alarga la vida"),
            ("Por que o propósito protege contra a demência?", "O propósito protege contra a demência"),
        ] {
            assert_eq!(escrita(q).as_deref(), Some(x));
        }
        assert_eq!(escrita("Why does purpose protect against dementia?"), None, "en inglés hay que darle la vuelta");
    }
}
