//! ¿El artículo trata de lo que se pregunta? Al leer, el modelo da por bueno lo que solo se parece (depresión por mortalidad).
//! Aquí dice, para cada cosa que nombra la pregunta, con qué palabras la trata el artículo y si es la misma; decide el programa.
use crate::ia::{Ia, SIN_FORMATO};
use crate::texto;
use regex::Regex;
use serde::Deserialize;
use serde_json::json;
use std::collections::BTreeSet;

// Los nombres de los campos van en orden alfabético porque el modelo los rellena en ese orden.
const COSAS: &str = "Te doy una PREGUNTA y lo que dice un artículo. Para cada cosa que nombra la pregunta (de una a cuatro: los temas, y las personas o el lugar si los dice; no cuentes «relación», «efecto» ni «qué se sabe»), escribe:
- a_pregunta: la cosa, con las palabras de la pregunta.
- b_articulo: con qué palabras habla de ella el artículo, tal como están. Vacío si no habla de ella.
- c_es:
  «lo mismo»: la misma cosa con otras palabras, traducida, su medida, sus síntomas o un caso de ella. «Sleep quality score» es lo mismo que el sueño, «anxious symptoms» lo mismo que la ansiedad, «enfermeras» un caso de personal sanitario.
  «lo contrario»: la misma cosa mirada al revés. «Desempleo» por empleo, «supervivencia» por muerte.
  «otra cosa»: algo distinto, aunque suela ir unido. «Ansiedad» por sueño, «ancianos» por adolescentes.
  «no aparece»: no habla de ella.";

#[derive(Deserialize, Debug, Clone, Default)]
#[serde(default)]
pub(super) struct Cosa {
    a_pregunta: String,
    b_articulo: String,
    c_es: String,
}

/// Palabras que no dicen de qué personas se habla: «personas con cáncer» y «pacientes con cáncer» son las mismas.
const CUALQUIERA: &[&str] = &["grupo", "grupos", "group", "groups", "persona", "personas", "paciente", "pacientes", "sujetos", "individuos", "participantes", "people", "person", "persons", "patient", "patients", "individuals", "subjects", "participants", "con", "with", "del", "las", "los", "the"];

/// Lo que se pregunta de los temas, no un tema: «¿predijo…?», «¿qué efecto tuvo…?». A veces el modelo lo cuenta como una cosa más.
const RELACION: &[&str] = &[
    "relacion", "relaciones", "asociacion", "asociaciones", "correlacion", "prediccion", "predijeron", "predijo", "predice", "predicen", "efecto", "efectos", "influencia", "impacto", "papel", "cambio", "cambios",
    "mejora", "mejoras", "aumento", "reduccion", "diferencia", "diferencias", "comparacion", "causa", "causas", "consecuencias", "resultado", "resultados", "que", "sabe", "cambia", "cambian", "varia", "varian", "vary", "varies", "muda", "mudam", "relationship", "relation", "association", "correlation",
    "prediction", "predict", "predicted", "predicts", "effect", "effects", "influence", "impact", "role", "change", "changes", "improvement", "increase", "decrease", "difference", "differences", "comparison", "cause", "outcome", "results",
    "coincide", "coinciden", "coincidir", "contradice", "contradicen", "contradiccion", "contradicciones", "difieren", "coincidem", "contradizem", "agree", "disagree", "contradict", "contradictions",
    "relacao", "associacao", "correlacao", "previsao", "efeito", "efeitos", "influencia", "mudanca", "mudancas", "melhora", "diferenca", "diferencas",
];

/// De qué clase de trabajos se pregunta, no de qué tratan: «los estudios longitudinales», «los artículos de mi biblioteca».
/// Un artículo no deja de tratar del tema porque la frase elegida no diga su diseño.
const OBRA: &[&str] = &[
    "estudio", "estudios", "articulo", "articulos", "trabajo", "trabajos", "investigacion", "investigaciones", "literatura", "biblioteca", "evidencia", "publicaciones", "documentos", "autores", "ensayo", "ensayos", "clinicos",
    "aleatorizados", "controlados", "longitudinal", "longitudinales", "transversal", "transversales", "prospectivos", "cohorte", "cohortes", "experimentales", "empiricos", "cualitativos", "cuantitativos", "revision", "revisiones",
    "sistematicas", "metaanalisis", "recientes", "existentes", "disponibles", "incluidos", "mis", "tus", "sus", "seus", "their", "estos", "esta", "los", "study", "studies", "article", "articles", "paper", "papers", "research", "literature", "library",
    "evidence", "documents", "authors", "trial", "trials", "clinical", "randomized", "randomised", "controlled", "prospective", "cohort", "cross", "sectional", "experimental", "empirical", "qualitative", "quantitative", "review",
    "reviews", "systematic", "meta", "analyses", "recent", "available", "included", "these", "estudo", "estudos", "artigo", "artigos", "longitudinais", "transversais", "ensaios", "pesquisas", "revisoes",
];

/// Otras maneras de hablar de la edad, del sexo o de la raza que el modelo tomaba por otra cosa: «aumenta a lo largo del ciclo vital» contesta si cambia con la edad.
const EQUIVALEN: &[(&[&str], &[&str])] = &[
    (&["edad", "edades", "age", "ages", "ageing", "aging", "idade", "envejecimiento", "envelhecimento"], &["edad", "ciclo vital", "ciclo de vida", "etapas", "crisis normativas", "envejec", "vejez", "adultez", "life span", "lifespan", "life course", "life stage", "aging", "ageing", "old age", "idade", "envelhec"]),
    (&["sexo", "genero", "sex", "gender"], &["mujeres", "hombres", "women", "female", "males", "mulheres", "homens", "sexo", "genero", "gender"]),
    (&["raza", "razas", "racial", "raciales", "etnia", "etnias", "etnico", "etnicos", "etnica", "race", "races", "ethnicity", "ethnic", "raca", "racas", "raciais"], &["raza", "racial", "etni", "ethni", "race", "raca", "negr", "blanc", "branc", "black", "white", "hispan", "latin", "afro", "african", "asiatic", "asian", "indigen"]),
];

/// Las otras maneras de decir la edad, el sexo o la raza, si la cosa es una de ellas.
pub(crate) fn equivalentes(cosa: &str) -> Vec<String> {
    let propias: Vec<String> = palabras(cosa).into_iter().filter(|w| !CUALQUIERA.contains(&w.as_str())).collect();
    let de = |(a, b): &&(&[&str], &[&str])| propias.len() == 1 && a.contains(&propias[0].as_str()) && !b.is_empty();
    EQUIVALEN.iter().find(de).into_iter().flat_map(|(a, b)| a.iter().chain(b.iter())).map(|x| x.to_string()).collect()
}

/// ¿Es un tema, o solo la relación por la que se pregunta («cambia»), la clase de trabajo («los estudios») o de quién es la obra?
pub(super) fn es_un_tema(cosa: &str) -> bool {
    let w = palabras(cosa);
    !es_una_firma(cosa) && w.iter().any(|w| !RELACION.contains(&w.as_str()) && !OBRA.contains(&w.as_str()) && !CUALQUIERA.contains(&w.as_str()))
}

fn palabras(t: &str) -> Vec<String> {
    texto::normalizar(t).split(|c: char| !c.is_alphanumeric()).filter(|w| w.chars().count() > 2).map(String::from).collect()
}

impl Cosa {
    fn trata(&self) -> bool {
        let pide = palabras(&self.a_pregunta);
        if self.c_es == "lo mismo" || (!pide.is_empty() && pide.iter().all(|w| RELACION.contains(&w.as_str()) || OBRA.contains(&w.as_str()) || CUALQUIERA.contains(&w.as_str()) && pide.len() > 1)) {
            return true;
        }
        let en_articulo = palabras(&self.b_articulo);
        if en_articulo.is_empty() {
            return false;
        }
        let propias: Vec<String> = palabras(&self.a_pregunta).into_iter().filter(|w| !CUALQUIERA.contains(&w.as_str())).collect();
        let suyo = texto::normalizar(&self.b_articulo);
        if propias.len() == 1 && EQUIVALEN.iter().any(|(a, b)| a.contains(&propias[0].as_str()) && b.iter().any(|x| suyo.contains(x))) {
            return true;
        }
        self.c_es == "lo contrario" || (!propias.is_empty() && propias.iter().all(|w| en_articulo.contains(w)))
    }
}

/// «El estudio uruguayo», de un artículo sobre mujeres uruguayas: el modelo no lo vio, pero está escrito.
fn esta_escrito(cosa: &str, articulo: &str) -> bool {
    let raiz = |w: &str| w.chars().take(6).collect::<String>();
    let en: Vec<String> = palabras(articulo).iter().map(|w| raiz(w)).collect();
    let propias: Vec<String> = palabras(cosa).into_iter().filter(|w| !CUALQUIERA.contains(&w.as_str()) && !OBRA.contains(&w.as_str())).collect();
    let estan = propias.iter().filter(|w| en.contains(&raiz(w))).count();
    // «el estudio de perfeccionismo y compromiso académico» describe un trabajo de memoria: no tiene que coincidir palabra por palabra
    let de_memoria = palabras(cosa).iter().find(|w| !CUALQUIERA.contains(&w.as_str())).is_some_and(|w| OBRA.contains(&w.as_str())) && propias.len() > 2;
    !propias.is_empty() && if de_memoria { estan * 3 >= propias.len() * 2 } else { estan == propias.len() }
}

/// «Función cognitiva», de un artículo que habla de «cognitive impairment»: lo que se deteriora o rinde es la misma función.
fn es_su_funcion(cosa: &str, articulo: &str) -> bool {
    const FUNCION: &[&str] = &["funcion", "funciones", "funcionamiento", "rendimiento", "funcao", "funcoes", "function", "functions", "functioning", "performance"];
    const COMO: &[&str] = &["funcio", "functi", "funcao", "funcoe", "deteri", "impair", "declin", "rendim", "perfor", "desemp", "abilit", "capaci"];
    let raiz = |w: &str| w.chars().take(6).collect::<String>();
    let w = palabras(cosa);
    let de_que: Vec<String> = w.iter().filter(|w| !FUNCION.contains(&w.as_str())).map(|w| raiz(w)).collect();
    if de_que.len() != 1 || w.len() != 2 {
        return false;
    }
    let en: Vec<String> = palabras(articulo).iter().map(|w| raiz(w)).collect();
    en.windows(2).any(|p| (p[0] == de_que[0] && COMO.contains(&p[1].as_str())) || (p[1] == de_que[0] && COMO.contains(&p[0].as_str())))
}

/// ¿Nombra la pregunta esa cosa? El modelo cuenta a veces como pedido algo que ha leído en el artículo.
fn la_nombra(pregunta: &str, cosa: &str) -> bool {
    let raiz = |w: &String| w.chars().take(5).collect::<String>();
    let en: Vec<String> = palabras(pregunta).iter().map(raiz).collect();
    let suyas: Vec<String> = palabras(cosa).iter().map(raiz).collect();
    suyas.is_empty() || suyas.iter().filter(|w| en.contains(w)).count() * 2 >= suyas.len()
}

/// Lo mismo cuando el modelo separa en trozos cómo se describe el trabajo («perfeccionismo», «compromiso académico»): se mira la
/// descripción entera, no el trozo.
fn lo_describe(pregunta: &str, cosa: &str, articulo: &str) -> bool {
    static RE: std::sync::OnceLock<Regex> = std::sync::OnceLock::new();
    let re = RE.get_or_init(|| Regex::new(r"(?i)\b(?:estudio|ensayo|artículo|trabajo|estudo|ensaio|artigo|trabalho|study|trial|paper|article) (?:de|sobre|acerca de|of|on|about) ([^,;:?()\d]+)").expect("patrón"));
    re.captures_iter(pregunta).any(|c| {
        let descrito = palabras(&c[1]);
        palabras(cosa).iter().all(|w| descrito.contains(w)) && esta_escrito(&format!("estudio {}", &c[1]), articulo)
    })
}

/// ¿Sale de la pregunta lo que el modelo dice que da por hecho? A veces repite el ejemplo de las instrucciones.
pub(super) fn sale_de(supone: &str, pregunta: &str) -> bool {
    let raiz = |w: &str| w.chars().take(5).collect::<String>();
    let en: Vec<String> = palabras(pregunta).iter().map(|w| raiz(w)).collect();
    let suyas: Vec<String> = palabras(supone).into_iter().filter(|w| w.chars().count() > 3 && !RELACION.contains(&w.as_str())).collect();
    let estan = suyas.iter().filter(|w| en.contains(&raiz(w))).count();
    let numeros = |t: &str| t.split(|c: char| !c.is_ascii_digit()).filter(|n| !n.is_empty()).map(String::from).collect::<Vec<_>>();
    let de_ella = numeros(pregunta);
    !suyas.is_empty() && suyas.len() <= en.len() && estan * 5 >= suyas.len() * 3 && numeros(supone).iter().all(|n| de_ella.contains(n))
}

/// «El sentido de la vida o el bienestar espiritual»: basta con una de las dos.
fn alternativas(pregunta: &str, a: &str, b: &str) -> bool {
    let limpio = |t: &str| texto::normalizar(t).split(|c: char| !c.is_alphanumeric()).filter(|w| !w.is_empty()).collect::<Vec<_>>().join(" ");
    const ARTICULOS: &str = r"(?:(?:el|la|los|las|un|una|the|an?|de|del|su|sus|en|con|in|of|ou?|os|as|um|uma) )*";
    let (a, b, q) = (limpio(a), limpio(b), limpio(pregunta));
    let b = Regex::new(&format!("^{ARTICULOS}")).map(|r| r.replace(&b, "").into_owned()).unwrap_or(b);
    !a.is_empty() && !b.is_empty() && Regex::new(&format!(r"\b{} (?:o|u|or|ou) {ARTICULOS}{}\b", regex::escape(&a), regex::escape(&b))).is_ok_and(|r| r.is_match(&q))
}

/// Lo que la pregunta nombra y el artículo no trata. Vacío: habla de todo lo que se pregunta.
pub(super) fn que_falta(pregunta: &str, cosas: &[Cosa]) -> Vec<String> {
    let mut grupos: Vec<Vec<&Cosa>> = vec![];
    for c in cosas {
        match grupos.last_mut() {
            Some(g) if g.last().is_some_and(|x| alternativas(pregunta, &x.a_pregunta, &c.a_pregunta)) => g.push(c),
            _ => grupos.push(vec![c]),
        }
    }
    grupos.iter().filter(|g| !g.iter().any(|c| c.trata())).map(|g| g[0].a_pregunta.trim().to_string()).filter(|x| !x.is_empty()).collect()
}

/// «…de tres perfiles del estudio de adicción a vídeos cortos» → «…de tres perfiles sobre adicción a vídeos cortos». Con «estudio de»
/// delante, el modelo buscaba un estudio y no el tema, y decía que no aparece.
pub(super) fn sin_el_estudio(pregunta: &str) -> String {
    static RE: std::sync::OnceLock<[(Regex, &str); 3]> = std::sync::OnceLock::new();
    let re = RE.get_or_init(|| {
        [
            (r"(?i)\b(?:del|en el|el|al) (?:estudio|ensayo|artículo|trabajo) (?:de|sobre|acerca de) ([^\d\s])", "sobre $1"),
            (r"(?i)\b(?:do|no|o|ao) (?:estudo|ensaio|artigo|trabalho) (?:de|sobre) ([^\d\s])", "sobre $1"),
            (r"(?i)\b(?:(?:in|of|from) )?the (?:study|trial|paper|article) (?:of|on|about) ([^\d\s])", "about $1"),
        ]
        .map(|(a, b)| (Regex::new(a).expect("patrón"), b))
    });
    // «los estudios de la biblioteca»: dónde se busca no es de qué tratan
    static DONDE: std::sync::OnceLock<Regex> = std::sync::OnceLock::new();
    let donde = DONDE.get_or_init(|| Regex::new(r"(?i) (?:de|en|da|na|do|no|in|from|of) (?:la|mi|a|minha|the|my) (?:biblioteca|library)\b").expect("patrón"));
    re.iter().fold(donde.replace_all(pregunta, "").into_owned(), |p, (r, b)| r.replace_all(&p, *b).into_owned())
}

/// «conclusiones de Sias y Turtle (2026)»: de quién es una obra no es un tema del que el artículo tenga que hablar. Al comparar dos
/// estudios, a cada uno le faltaría siempre el otro.
fn es_una_firma(x: &str) -> bool {
    firma().is_match(x)
}

fn firma() -> &'static Regex {
    static RE: std::sync::OnceLock<Regex> = std::sync::OnceLock::new();
    RE.get_or_init(|| Regex::new(r"\p{Lu}[\p{L}'’-]+(,? et al\.?| y otr[oa]s| y cols?\.?| y colaborador[ea]s| and colleagues|,? (y|e|and|&) \p{Lu}[\p{L}'’-]+)?,? \(?(19|20)\d\d[a-z]?\b").expect("patrón"))
}

/// Las obras que nombra la pregunta con su año, tal como están escritas.
pub(crate) fn firmas(pregunta: &str) -> BTreeSet<String> {
    firma().find_iter(pregunta).map(|m| m.as_str().to_string()).collect()
}

/// ¿Es `d` la obra que nombra «Sutin et al. (2024)»? El primer apellido y el año.
pub(crate) fn es_la_de(firma: &str, autores: &str, anio: Option<i64>) -> bool {
    let apellido = texto::normalizar(firma.split([' ', ',']).next().unwrap_or(""));
    let suyo = firma.trim_end_matches(char::is_alphabetic);
    let del_anio = anio.is_some_and(|a| suyo.ends_with(&a.to_string()));
    let primero = texto::normalizar(autores.split(';').next().unwrap_or(""));
    del_anio && apellido.len() >= 3 && primero.split(|c: char| c.is_whitespace() || c == ',').any(|w| w == apellido)
}

/// Los apellidos de las obras que nombra la pregunta con su año: «Sias y Turtle (2026)».
pub(crate) fn firmantes(pregunta: &str) -> Vec<String> {
    let apellidos = firma().find_iter(pregunta).flat_map(|m| m.as_str().split(|c: char| c.is_whitespace() || c == ',').map(str::to_string).collect::<Vec<_>>());
    apellidos.filter(|w| w.chars().count() >= 3 && w.starts_with(char::is_uppercase)).map(|w| texto::normalizar(&w).trim().to_string()).collect()
}

/// Compara la pregunta con lo que dice el artículo: su título, su resumen y las frases elegidas.
pub(crate) async fn falta(ia: &Ia, pregunta: &str, articulo: &str) -> Result<Vec<String>, String> {
    Ok(comparar(ia, pregunta, articulo).await?.0)
}

/// Lo que falta, y si trata alguna otra de las cosas que se preguntan.
pub(crate) async fn comparar(ia: &Ia, pregunta: &str, articulo: &str) -> Result<(Vec<String>, bool), String> {
    let cosa = json!({"type": "object", "required": ["a_pregunta", "b_articulo", "c_es"], "properties": {"a_pregunta": {"type": "string"}, "b_articulo": {"type": "string"},
        "c_es": {"type": "string", "enum": ["lo mismo", "lo contrario", "otra cosa", "no aparece"]}}});
    let forma = json!({"type": "object", "required": ["cosas"], "properties": {"cosas": {"type": "array", "minItems": 1, "maxItems": 4, "items": cosa}}});
    match ia.json_con_forma(COSAS, &format!("PREGUNTA: {}\nARTÍCULO: {articulo}", sin_el_estudio(pregunta)), 260, forma).await {
        Ok(v) => {
            let cosas = serde_json::from_value::<Vec<Cosa>>(v["cosas"].clone()).unwrap_or_default();
            let mut falta = que_falta(pregunta, &cosas);
            falta.retain(|x| la_nombra(pregunta, x) && !es_una_firma(x) && !es_su_funcion(x, articulo) && !esta_escrito(x, articulo) && !lo_describe(pregunta, x, articulo));
            Ok((falta, cosas.iter().any(|c| c.trata() && !palabras(&c.b_articulo).is_empty() && !es_una_firma(&c.a_pregunta))))
        }
        // si no se entiende la respuesta, se enseña el artículo: es peor perderlo que mostrar uno de más
        Err(e) if e == SIN_FORMATO => Ok((vec![], true)),
        Err(e) => Err(e),
    }
}

#[cfg(test)]
mod pruebas {
    use super::*;

    fn cosas(v: &[(&str, &str, &str)]) -> Vec<Cosa> {
        v.iter().map(|(a, b, c)| Cosa { a_pregunta: (*a).into(), b_articulo: (*b).into(), c_es: (*c).into() }).collect()
    }

    #[test]
    fn la_edad_tambien_es_el_ciclo_vital() {
        let c = |a: &str, b: &str| Cosa { a_pregunta: a.into(), b_articulo: b.into(), c_es: "otra cosa".into() }.trata();
        assert!(c("edad", "ciclo vital") && c("la edad", "las crisis normativas") && c("género", "mujeres y hombres"));
        assert!(c("grupo racial", "poblaciones negras y blancas") && c("la raza", "Black and White participants") && !c("grupo racial", "personas mayores"));
        assert!(!c("edad", "mujeres uruguayas") && !c("ansiedad", "ciclo vital") && !c("edad", ""));
    }

    #[test]
    fn solo_falta_lo_que_se_pregunta() {
        let q = "¿Qué limitaciones principales reconoce el estudio?";
        assert!(!la_nombra(q, "valor único de VENC") && la_nombra(q, "limitaciones") && la_nombra("¿Reduce el VIH?", "VIH"));
        assert!(es_su_funcion("función cognitiva", "higher risk for developing cognitive impairment") && es_su_funcion("función renal", "deterioro renal"));
        assert!(!es_su_funcion("función renal", "pediatric renal transplant recipients") && !es_su_funcion("terapia cognitiva", "cognitive impairment"));
        assert!(!es_un_tema("coinciden sus resultados") && !es_un_tema("en qué se contradicen"));
        assert_eq!(sin_el_estudio("¿Qué encontró el estudio de la biblioteca hecho con niños?"), "¿Qué encontró el estudio hecho con niños?");
    }

    #[test]
    fn que_es_un_tema() {
        assert!(es_un_tema("sentido de vida") && es_un_tema("la edad") && !es_un_tema("cambia") && !es_un_tema("los estudios de la biblioteca") && !es_un_tema("Soler, 2025"));
        assert!(equivalentes("la edad").contains(&"age".to_string()) && equivalentes("sentido de vida").is_empty());
    }

    #[test]
    fn la_firma_de_una_obra_no_es_un_tema() {
        assert!(es_una_firma("conclusiones de Sias y Turtle (2026)") && es_una_firma("O'Súilleabháin et al. (2026)") && es_una_firma("Soler, 2025"));
        assert!(!es_una_firma("relación entre propósito y mortalidad") && !es_una_firma("encuesta de 2019") && !es_una_firma("Purpose in Life Test"));
        assert_eq!(firmantes("¿En qué se diferencian Sias y Turtle (2026) y Howard et al. (2025)?"), ["sias", "turtle", "howard"]);
        assert!(firmantes("¿Qué dicen los estudios sobre el Purpose in Life Test?").is_empty());
    }

    #[test]
    fn hace_falta_todo_lo_que_nombra_la_pregunta() {
        let q = "¿Qué relación hay entre el propósito en la vida y la mortalidad?";
        assert!(que_falta(q, &cosas(&[("propósito en la vida", "life purpose", "lo mismo"), ("mortalidad", "longevity", "lo contrario")])).is_empty());
        assert_eq!(que_falta(q, &cosas(&[("propósito en la vida", "purpose", "lo mismo"), ("mortalidad", "depression", "otra cosa")])), ["mortalidad"]);
        assert_eq!(que_falta(q, &cosas(&[("propósito en la vida", "purpose", "lo mismo"), ("mortalidad", "", "lo contrario")])), ["mortalidad"], "sin palabras del artículo no hay contrario que valga");
    }

    #[test]
    fn lo_que_da_por_hecho_sale_de_la_pregunta() {
        let q = "¿Qué porcentaje de los estudiantes de Pedagogía de la Informática mostró vacío existencial en el PIL?";
        assert!(!sale_de("El ejercicio previene la depresión", q));
        assert!(sale_de("Los estudiantes de Pedagogía mostraron vacío existencial", q));
        assert!(sale_de("Tener propósito a los 52 años protege de la demencia", "¿Por qué tener propósito a los 52 protege de la demencia?"));
        assert!(sale_de("El propósito causa menos mortalidad", "¿El propósito en la vida reduce la mortalidad?"));
        let q = "¿Por qué se eliminó el ítem 15 del PIL en la muestra clínica española y cómo cambió el alfa?";
        assert!(sale_de("Se eliminó el ítem 15 del PIL en la muestra clínica española", q));
        assert!(!sale_de("Se eliminó el ítem 15 del PIL en la muestra clínica española y el alfa bajó de 0,842 a 0,798", q));
    }

    #[test]
    fn la_descripcion_de_un_estudio_se_mira_entera() {
        let q = "¿Qué RMSEA tuvo el análisis factorial del estudio de perfeccionismo y compromiso académico?";
        let suyo = "Associations between adaptive perfectionism-related orderliness and academic engagement. RMSEA = 0.074";
        assert!(lo_describe(q, "compromiso académico", suyo) && lo_describe(q, "perfeccionismo", suyo));
        assert!(!lo_describe(q, "compromiso académico", "Social exclusion and meaning in life. RMSEA = 0.03"));
        assert!(!lo_describe(q, "análisis factorial", suyo), "eso no describe el estudio");
        assert!(!lo_describe("¿Cómo se relacionan el perfeccionismo y el compromiso académico?", "compromiso académico", suyo));
    }

    #[test]
    fn se_pregunta_por_el_tema_y_no_por_el_estudio() {
        assert_eq!(sin_el_estudio("¿Qué entropía tuvo la solución del estudio de adicción a vídeos cortos?"), "¿Qué entropía tuvo la solución sobre adicción a vídeos cortos?");
        assert_eq!(sin_el_estudio("How many adults were in the study on loneliness?"), "How many adults were about loneliness?");
        for igual in ["¿Cuántas personas se analizaron en el estudio de 28 años?", "¿Qué instrumentos miden el propósito?", "¿Cuántos participaron en el estudio uruguayo?"] {
            assert_eq!(sin_el_estudio(igual), igual);
        }
    }

    #[test]
    fn lo_que_esta_escrito_no_falta() {
        let a = "«El Sentido de la Vida (PIL-Test) en mujeres uruguayas» (Pérez, 2025)\nLa muestra fue de 950 mujeres.";
        assert!(esta_escrito("estudio uruguayo", a) && esta_escrito("PIL", a));
        let b = "«Associations between adaptive perfectionism-related orderliness and academic engagement»";
        assert!(esta_escrito("del estudio de perfeccionismo y compromiso académico", b), "dos de tres: es ese estudio, dicho de memoria");
        assert!(!esta_escrito("perfeccionismo y compromiso académico", b) && !esta_escrito("estudio de perfeccionismo, soledad y mortalidad", b));
        assert!(!esta_escrito("hombres", a) && !esta_escrito("invarianza por sexo", a) && !esta_escrito("el estudio", a));
    }

    #[test]
    fn la_relacion_no_es_un_tema() {
        let q = "¿Predijeron los cambios en la esperanza la mejora del crecimiento postraumático?";
        assert!(que_falta(q, &cosas(&[("esperanza", "hope", "lo mismo"), ("predicción", "", "no aparece"), ("los cambios", "", "no aparece")])).is_empty());
        // con algo más ya es un tema
        assert_eq!(que_falta("¿Qué efectos adversos tuvo?", &cosas(&[("efectos adversos", "", "no aparece")])), ["efectos adversos"]);
        // ni la clase de estudios que se piden
        for x in ["estudios longitudinales", "los estudios de la biblioteca", "longitudinal studies", "randomized controlled trials"] {
            assert!(que_falta(q, &cosas(&[("esperanza", "hope", "lo mismo"), (x, "", "no aparece")])).is_empty(), "{x}");
        }
        assert_eq!(que_falta("¿Qué dicen los estudios sobre sueño?", &cosas(&[("estudios sobre sueño", "", "no aparece")])), ["estudios sobre sueño"]);
        assert_eq!(que_falta("¿Y las personas con cáncer?", &cosas(&[("personas con cáncer", "", "no aparece")])), ["personas con cáncer"]);
    }

    #[test]
    fn de_a_o_b_basta_una() {
        let q = "¿Qué intervenciones mejoran el sentido de la vida o el bienestar espiritual de las personas con cáncer?";
        let v = |s: &str, b: &str| cosas(&[("intervenciones", "terapia", "lo mismo"), ("sentido de la vida", "", s), ("el bienestar espiritual", "", b), ("personas con cáncer", "pacientes con cáncer", "otra cosa")]);
        assert!(que_falta(q, &v("no aparece", "lo mismo")).is_empty());
        assert_eq!(que_falta(q, &v("no aparece", "no aparece")), ["sentido de la vida"]);
        // «sentido y bienestar» pide las dos
        assert_eq!(que_falta("¿Sentido de la vida y bienestar espiritual?", &cosas(&[("sentido de la vida", "", "lo mismo"), ("bienestar espiritual", "", "no aparece")])), ["bienestar espiritual"]);
        assert!(alternativas("What is known about burnout or stress among nurses?", "burnout", "stress"));
    }
}
