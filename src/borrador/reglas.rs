//! Lo que un tribunal ve sin leer dos veces. Son reglas fijas, sin modelo: solo preguntan por algo que el texto dice (con su
//! frase) y por algo que en ninguna parte aparece.
use super::tribunal::Pregunta;
use crate::biblioteca::Pasaje;
use crate::manuscrito::evidencia;
use crate::{juez, texto};
use std::sync::OnceLock;

type Regla = (&'static str, [&'static str; 2], [&'static str; 2]);

const CAUSA: Regla = (
    "evidencia",
    ["Aquí habla de causa. ¿Qué diseño le permite decirlo y qué otras explicaciones ha descartado?", "You speak of cause here. Which design allows you to say so, and which other explanations have you ruled out?"],
    ["El estudio que prueba la causa, o una redacción más prudente: «se asocia con».", "The study that shows cause, or a more careful wording: «is associated with»."],
);
const PRIMERO: Regla = (
    "aporte",
    ["Dice que nadie lo había estudiado. ¿Cómo lo sabe: en qué bases buscó, con qué palabras y hasta qué fecha?", "You say that nobody had studied this. How do you know: which databases did you search, with which terms and up to which date?"],
    ["La búsqueda hecha, con sus fechas, y los trabajos más cercanos que encontró.", "The search you ran, with its dates, and the closest works you found."],
);
const FIABILIDAD: Regla = (
    "metodo",
    ["¿Qué fiabilidad tuvo este instrumento en su propia muestra, y cómo sabe que mide lo mismo en esta población?", "What was the reliability of this instrument in your own sample, and how do you know that it measures the same in this population?"],
    ["El alfa o el omega de su muestra y el estudio que validó la escala en una población parecida.", "The alpha or omega in your sample and the study that validated the scale in a similar population."],
);
const TAMANO: Regla = (
    "metodo",
    ["¿Cómo decidió que con ese número de participantes bastaba?", "How did you decide that this number of participants was enough?"],
    ["El cálculo de potencia, el criterio de saturación o la razón práctica, dicha tal cual.", "The power analysis, the saturation criterion or the practical reason, stated plainly."],
);
const CAUSA_CITADA: Regla = (
    "evidencia",
    ["Se apoya en otra obra para decir que una cosa causa la otra. ¿Qué diseño tenía ese estudio, y permite decirlo así?", "You rely on another work to say that one thing causes the other. What was the design of that study, and does it allow you to put it like this?"],
    ["El diseño de ese estudio, o una redacción más prudente: «se asocia con».", "The design of that study, or a more careful wording: «is associated with»."],
);
const TODOS: Regla = (
    "evidencia",
    ["Lo afirma sin excepciones. ¿Lo ha comprobado uno por uno, y qué caso podría contradecirlo?", "You state this without exceptions. Have you checked every one of them, and which case could contradict it?"],
    ["El dato de cada estudio en una tabla, o una frase que diga en cuántos se cumple.", "The figure for each study in a table, or a sentence saying in how many of them it holds."],
);
const BUSQUEDA: Regla = (
    "metodo",
    ["¿Cómo encontró los estudios que cita en este texto, y qué hizo con los que dicen lo contrario?", "How did you find the studies you cite in this text, and what did you do with those that say the opposite?"],
    ["Las bases, las palabras y las fechas de la búsqueda, y al menos un estudio que no encaje.", "The databases, terms and dates of the search, and at least one study that does not fit."],
);

/// ¿Cuenta la frase lo de otro trabajo? («… (Howard et al., 2025)», «Howard et al. (2025)…», «[12]»).
fn de_otro(f: &str) -> bool {
    static R: OnceLock<regex::Regex> = OnceLock::new();
    re(r"\([^()]*\b(?:18|19|20)\d{2}[a-z]?\b[^()]*\)|\[\d{1,3}(?:\s*[,;–-]\s*\d{1,3})*\]", &R).is_match(f)
}

fn es_metodo(seccion: &str) -> bool {
    let s = texto::normalizar(seccion);
    ["metod", "method", "diseno", "participantes", "participants", "instrument", "muestra"].iter().any(|x| s.contains(x))
}

fn re(patron: &'static str, celda: &'static OnceLock<regex::Regex>) -> &'static regex::Regex {
    celda.get_or_init(|| regex::Regex::new(patron).expect("patrón"))
}

pub(super) fn preguntas(ps: &[Pasaje], ingles: bool) -> Vec<Pregunta> {
    static R1: OnceLock<regex::Regex> = OnceLock::new();
    static R2: OnceLock<regex::Regex> = OnceLock::new();
    static R3: OnceLock<regex::Regex> = OnceLock::new();
    static R4: OnceLock<regex::Regex> = OnceLock::new();
    static R5: OnceLock<regex::Regex> = OnceLock::new();
    let primero = re(r"\b(ningun (estudio|trabajo|autor|investigacion)|ninguna investigacion|por primera vez|no (existen?|hay) (estudios|trabajos|investigaciones)|nadie ha|(no|none of the) (previous|prior) (study|studies|work)|for the first time|has never been studied)\b", &R1);
    let escala = re(r"\b(se (aplico|administro|utilizo|uso|empleo)|we used|was (used|administered|measured)|were assessed).{0,60}\b(escala|test|cuestionario|inventario|scale|questionnaire|inventory)\b", &R2);
    let muestra = re(r"\b(participaron|la muestra (estuvo|quedo|fue|final)|participants were|the sample (consisted|comprised)|a total of).{0,40}\b\d{1,6}\b|\b\d{1,6} (participantes|participants)\b", &R3);
    let todos = re(r"\b(tod[oa]s l[oa]s (estudios|trabajos|investigaciones|articulos|autores|paises)|siempre|nunca|jamas|all (the )?(studies|research|authors|countries|papers)|always|never)\b", &R4);
    let matices = re(r"\b(casi|no|not|nearly|almost) (siempre|tod[oa]s|always|all)\b|\bsiempre (que|y cuando)\b", &R5);
    let todo = texto::normalizar(&ps.iter().skip(1).map(|p| p.texto.as_str()).collect::<Vec<_>>().join(" "));
    let falta = |v: &[&str]| !v.iter().any(|x| todo.contains(x));
    let sin_fiabilidad = falta(&["cronbach", "omega de", "omega coefficient", "mcdonald", "consistencia interna", "internal consistency", "fiabilidad", "confiabilidad", "reliability"]);
    let sin_tamano = falta(&["tamano de la muestra", "tamano muestral", "sample size", "potencia estadistica", "power analysis", "saturacion", "saturation", "g*power"]);
    let sin_busqueda = !ps.iter().any(|p| es_metodo(&p.seccion)) && falta(&["busqueda", "bases de datos", "prisma", "criterios de inclusion", "inclusion criteria", "databases", "literature search", "search strategy", "searched"]);
    let mut v: Vec<Pregunta> = vec![];
    let (mut causas, mut ajenas, mut citadas, mut vistas) = (0, 0, vec![], [false; 4]);
    for (i, p) in ps.iter().enumerate().skip(1).filter(|(_, p)| !texto::seccion_excluida(&p.seccion)) {
        for f in texto::frases(&p.texto) {
            if !(6..=60).contains(&f.split_whitespace().count()) || f.contains(['|', '?']) {
                continue;
            }
            let n = texto::normalizar(&f);
            // la muestra y la escala de un estudio citado no las eligió quien defiende
            let ajena = de_otro(&f) && !es_metodo(&p.seccion);
            let mut poner = |(tipo, pregunta, prepara): Regla| v.push(Pregunta { tipo: tipo.into(), pregunta: pregunta[ingles as usize].into(), prepara: prepara[ingles as usize].into(), cita: f.clone(), pasaje: i });
            if causas < 2 && f.split_whitespace().count() >= 9 && !f.contains(['(', '[']) && juez::es_causal(&f) && evidencia::es_afirmacion(&f) {
                causas += 1;
                poner(CAUSA);
            } else if ajenas < 2 && de_otro(&f) && juez::es_causal(&evidencia::sin_citas(&f)) && evidencia::es_afirmacion(&f) {
                ajenas += 1;
                poner(CAUSA_CITADA);
            } else if !vistas[3] && !de_otro(&f) && !es_metodo(&p.seccion) && todos.is_match(&n) && !matices.is_match(&n) {
                vistas[3] = true;
                poner(TODOS);
            } else if !vistas[0] && primero.is_match(&n) {
                vistas[0] = true;
                poner(PRIMERO);
            } else if !vistas[1] && sin_fiabilidad && !ajena && escala.is_match(&n) {
                vistas[1] = true;
                poner(FIABILIDAD);
            } else if !vistas[2] && sin_tamano && !ajena && muestra.is_match(&n) {
                vistas[2] = true;
                poner(TAMANO);
            }
            if de_otro(&f) {
                citadas.push((f, i));
            }
        }
    }
    // un capítulo que se apoya en muchos estudios y no cuenta cómo los eligió
    if citadas.len() >= 5 && sin_busqueda {
        let (f, i) = citadas.swap_remove(0);
        v.push(Pregunta { tipo: BUSQUEDA.0.into(), pregunta: BUSQUEDA.1[ingles as usize].into(), prepara: BUSQUEDA.2[ingles as usize].into(), cita: f, pasaje: i });
    }
    v
}

/// Lo que propone el modelo, si es justo: ni cifras que el trabajo no da, ni reproches de causa a una frase que no habla de
/// causa, ni la muestra de un estudio citado como si fuera propia, ni palabras de otro idioma en medio.
pub(super) fn justa(mut q: Pregunta, cuerpo: &str, parrafo: &Pasaje, ingles: bool) -> Option<Pregunta> {
    static CAUSAL: OnceLock<regex::Regex> = OnceLock::new();
    static INGLES: OnceLock<regex::Regex> = OnceLock::new();
    let causal = re(r"\b(causal(es|idad|ity)?|causation|relacion de causa)\b", &CAUSAL);
    let en_ingles = re(r"\b(the|which|whether|because|causality|causation|findings|with|from|does|sample size)\b", &INGLES);
    let inventa = |t: &str| !juez::cifras_ausentes(t, &[cuerpo]).is_empty();
    let frase = texto::frases(&parrafo.texto).into_iter().find(|f| f.contains(q.cita.trim())).unwrap_or_else(|| q.cita.clone());
    if q.tipo == "metodo" && de_otro(&frase) && !es_metodo(&parrafo.seccion) {
        return None;
    }
    // «PIL-Test» sale en otro apartado, sobre otro estudio: no se mezcla con este
    let siglas = |t: &str| t.split(|c: char| !c.is_alphanumeric()).any(|w| w.chars().filter(|c| c.is_uppercase()).count() >= 3 && cuerpo.contains(w) && !parrafo.texto.contains(w));
    // lo que va entre comillas es del trabajo, y puede estar en su idioma
    let suelto = texto::normalizar(&q.pregunta.split('«').map(|x| x.split_once('»').map_or(x, |y| y.1)).collect::<String>());
    if inventa(&q.pregunta) || siglas(&q.pregunta) || (causal.is_match(&suelto) && !juez::es_causal(&q.cita)) || (!ingles && en_ingles.is_match(&suelto)) {
        return None;
    }
    let quedan: Vec<String> = texto::frases(&q.prepara).into_iter().filter(|f| !inventa(f) && !siglas(f) && (ingles || !en_ingles.is_match(&texto::normalizar(f)))).collect();
    q.prepara = quedan.join(" ");
    if q.prepara.is_empty() {
        q.prepara = if ingles { "The data, the source or the argument that supports this sentence." } else { "El dato, la fuente o el argumento en que se apoya esta frase." }.into();
    }
    Some(q)
}

#[cfg(test)]
mod pruebas {
    use super::*;

    #[test]
    fn una_pregunta_justa_no_inventa_ni_acusa_de_lo_que_no_dice() {
        let cuerpo = "Respondieron 312 de 405 personas. El propósito se asoció con menos soledad. El propósito reduce la mortalidad de los mayores.";
        let q = |cita: &str, pregunta: &str, prepara: &str| justa(Pregunta { tipo: "evidencia".into(), pregunta: pregunta.into(), prepara: prepara.into(), cita: cita.into(), pasaje: 1 }, cuerpo, &Pasaje { texto: cuerpo.into(), ..Default::default() }, false);
        let asocia = "El propósito se asoció con menos soledad.";
        assert!(q(asocia, "¿Cómo justifica usted una relación causal entre propósito y soledad?", "").is_none());
        assert!(q(asocia, "¿Cómo descarta que la soledad venga antes, si no causality en su diseño?", "").is_none());
        assert!(q(asocia, "¿Por qué bastan 987 personas para afirmar esto en su trabajo?", "").is_none());
        assert!(q("El propósito reduce la mortalidad de los mayores.", "¿Qué diseño le permite sostener esa relación causal?", "").is_some());
        let r = q(asocia, "¿Cómo sabe usted que no es la soledad la que baja el propósito?", "Justificar la tasa de respuesta del 78,5 %. Llevar estudios que midan ambas cosas dos veces.").unwrap();
        assert_eq!(r.prepara, "Llevar estudios que midan ambas cosas dos veces.");
        let r = q(asocia, "¿Cómo sabe usted que no es la soledad la que baja el propósito?", "Una tasa del 78,5 %.").unwrap();
        assert!(r.prepara.starts_with("El dato"));
    }
    use crate::borrador::pasajes;

    #[test]
    fn preguntan_por_lo_que_falta() {
        let base = "# Tesis\n\n## Método\n\nParticiparon 42 personas jubiladas de la ciudad. Se aplicó el test PIL en su versión española a todas ellas.\n\n## Discusión\n\nEl propósito en la vida reduce la mortalidad de las personas mayores de cualquier país. El propósito en la vida reduce la mortalidad en adultos mayores (Hill, 2014). Ningún trabajo anterior había estudiado este asunto en la región.";
        let v = preguntas(&pasajes(base), false);
        let tipos: Vec<(&str, &str)> = v.iter().map(|p| (p.tipo.as_str(), p.cita.split_whitespace().next().unwrap())).collect();
        assert_eq!(tipos, [("metodo", "Participaron"), ("metodo", "Se"), ("evidencia", "El"), ("evidencia", "El"), ("aporte", "Ningún")]);
        assert!(v[2].cita.contains("cualquier país"));
        // si el texto ya lo cuenta, no se pregunta
        let v = preguntas(&pasajes(&format!("{base} El alfa de Cronbach fue .88 y el tamaño de la muestra se calculó con un análisis previo.")), true);
        assert_eq!(v.len(), 3);
        assert!(v[0].pregunta.starts_with("You speak") && v[1].pregunta.starts_with("You rely"));
    }

    #[test]
    fn lo_de_otro_estudio_no_es_suyo() {
        let base = "# Propósito\n\n## Introducción\n\nEn esa cohorte participaron 4321 personas mayores (Inventada et al., 2025). El propósito en la vida previene la depresión de los adolescentes (Inventada, 2026). El seguimiento fue de más de veinte años en todos los estudios citados.\n\n## Escalas\n\nEl XYZ-Test se ha estudiado en mujeres jubiladas (Otra, 2024). La soledad se asoció con el ocio (Otra & Más, 2023). El propósito se asoció con la calma [4, 5].";
        let ps = pasajes(base);
        let v = preguntas(&ps, false);
        let ve: Vec<(&str, &str)> = v.iter().map(|p| (p.pregunta.split(['.', ',']).next().unwrap(), p.cita.split_whitespace().next().unwrap())).collect();
        assert_eq!(ve, [("Se apoya en otra obra para decir que una cosa causa la otra", "El"), ("Lo afirma sin excepciones", "El"), ("¿Cómo encontró los estudios que cita en este texto", "En")]);
        // con su búsqueda contada, o si no son todos, no se pregunta
        let v = preguntas(&pasajes(&base.replace("en todos los estudios citados", "en casi todos los estudios. La búsqueda se hizo en PubMed")), false);
        assert_eq!(v.len(), 1);
        let i = ps.iter().rposition(|p| p.texto.contains("4321")).unwrap();
        let q = |tipo: &str, prepara: &str| justa(Pregunta { tipo: tipo.into(), pregunta: "¿Cómo se eligieron esas personas mayores de la cohorte?".into(), prepara: prepara.into(), cita: "En esa cohorte participaron 4321 personas mayores".into(), pasaje: i }, base, &ps[i], false);
        assert!(q("metodo", "").is_none());
        assert_eq!(q("alcance", "Mostrar la validez del XYZ-Test. Llevar el diseño de esa cohorte.").unwrap().prepara, "Llevar el diseño de esa cohorte.");
    }
}
