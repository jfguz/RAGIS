//! Juegos de columnas ya pensados: psicometría, marco teórico, calidad de los estudios y cifras de los ensayos. Son columnas propias como las
//! demás: se pueden quitar, cambiar o mezclar.
use super::{Columna, CRITERIO_TIPO};
use serde::Serialize;

#[derive(Serialize, Debug)]
pub struct Plantilla {
    pub id: &'static str,
    pub nombre: &'static str,
    pub nota: &'static str,
    /// Si pide un concepto, sustituye a {concepto} en las preguntas.
    pub concepto: bool,
    /// Columnas de serie que conviene llevar además.
    pub serie: &'static [&'static str],
    pub columnas: Vec<Columna>,
}

/// (id, nombre, qué se pide, cómo se busca, con qué palabras lo anuncia el artículo)
type Fila = (&'static str, &'static str, &'static str, &'static str, &'static [&'static str]);

const PSICOMETRIA: &[Fila] = &[
    ("p_escala", "Escala evaluada", "nombre y siglas del cuestionario, escala o test cuyas propiedades psicométricas estudia este artículo, y su versión", "the questionnaire, scale or test validated in this study; escala validada en este estudio", &["validation of", "psychometric properties", "propiedades psicometricas", "validacion de", "adaptacion de"]),
    ("p_items", "Ítems y respuesta", "cuántos ítems tiene la escala y cómo se responden, por ejemplo «10 ítems, Likert de 1 a 7»", "number of items, Likert response format; ítems formato de respuesta", &["items", "likert", "reactivos"]),
    ("p_idioma", "Idioma y país", "idioma de la versión de la escala que se aplicó y país donde se aplicó", "language version, translated, back-translation, country; versión en español traducción", &["translat", "back-translation", "spanish version", "version en espanol", "traduccion", "adaptacion"]),
    ("p_factores", "Factores", "cuántos factores o dimensiones tiene la escala según este estudio, y cómo se obtuvo (análisis factorial exploratorio o confirmatorio, varianza explicada)", "factor structure, exploratory factor analysis, confirmatory factor analysis, variance explained; estructura factorial", &["factor analysis", "factor structure", "analisis factorial", "estructura factorial", "factores"]),
    ("p_ajuste", "Ajuste del modelo", "índices de ajuste del modelo factorial elegido, tal como aparecen: CFI, TLI, RMSEA, SRMR, χ²/gl", "model fit indices CFI TLI RMSEA SRMR chi-square; índices de ajuste", &["cfi", "rmsea", "srmr", "tli"]),
    ("p_fiabilidad", "Fiabilidad", "fiabilidad de la escala en esta muestra, con su coeficiente: alfa de Cronbach, omega de McDonald, test-retest o fiabilidad compuesta; de cada factor si se da", "Cronbach's alpha, McDonald's omega, test-retest reliability, internal consistency; fiabilidad consistencia interna", &["cronbach", "omega", "test-retest", "internal consistency", "consistencia interna", "fiabilidad", "confiabilidad"]),
    ("p_invarianza", "Invarianza", "si se comprobó la invarianza de medida, entre qué grupos (sexo, edad, país) y hasta qué nivel se cumplió (configural, métrica, escalar)", "measurement invariance across gender age configural metric scalar; invarianza factorial", &["invariance", "invarianza"]),
    ("p_validez", "Relación con otras medidas", "correlaciones de la escala con otros instrumentos (validez convergente, divergente o de criterio), con su cifra", "convergent validity, discriminant validity, criterion validity, correlation with other measures; validez convergente", &["convergent", "discriminant validity", "criterion validity", "concurrent validity", "validez convergente", "validez de criterio"]),
];

const MARCO: &[Fila] = &[
    ("p_definicion", "Definición", "cómo define este artículo {concepto}, con las palabras más cercanas al original y diciendo de qué autor toma la definición si no es suya", "{concepto} is defined as, definition of {concepto}; se define como, se entiende por", &["defined as", "is defined", "definition", "refers to", "se define como", "se entiende", "definicion", "concepto de"]),
    ("p_teoria", "Teoría y autores", "en qué teoría o autores se apoya este artículo para explicar {concepto}", "theoretical framework, according to theory of {concepto}; marco teórico, según la teoría de", &["theory", "theoretical", "according to", "teoria", "teorico", "segun"]),
    ("p_dimensiones", "Componentes", "en qué dimensiones, componentes o tipos divide este artículo {concepto}", "dimensions, components, facets of {concepto}; dimensiones componentes", &["dimensions", "components", "facets", "dimensiones", "componentes"]),
    ("p_medida", "Cómo se mide", "con qué instrumento se mide o cómo se estudia {concepto} en este artículo", "measured with, scale, questionnaire, interview {concepto}; se midió con", &["measured with", "was assessed", "se midio", "se evaluo", "escala", "scale"]),
    ("p_relacion", "Con qué se relaciona", "con qué otros conceptos relaciona este artículo {concepto} o de cuáles lo distingue", "{concepto} related to, differs from, distinct from; se relaciona con, se diferencia de", &["differs from", "distinct from", "distinguish", "se diferencia", "se distingue", "related to"]),
    ("p_critica", "Críticas y límites", "qué críticas, límites o problemas señala este artículo sobre {concepto} o su teoría", "criticism, limitations, conceptual problems of {concepto}; críticas al concepto", &["criticism", "critique", "ambigu", "lack of consensus", "critica", "falta de consenso"]),
];

/// Preguntas de calidad metodológica con palabras propias. La respuesta se propone con su frase; el juicio es de la persona.
const CALIDAD: &[Fila] = &[
    ("p_cmuestra", "¿Justifica el tamaño de la muestra?", "¿explica el artículo por qué eligió ese número de participantes, por ejemplo con un análisis de potencia?", "power analysis, sample size calculation, justification; cálculo del tamaño de la muestra", &["power analysis", "sample size was", "sample size calculation", "g*power", "tamano de la muestra", "potencia estadistica"]),
    ("p_cseleccion", "¿Dice cómo eligió a los participantes?", "¿describe el artículo cómo se seleccionó o reclutó a los participantes y con qué criterios de inclusión?", "recruited, inclusion criteria, sampling method; criterios de inclusión muestreo", &["recruited", "inclusion criteria", "eligib", "convenience sampl", "muestreo", "criterios de inclusion", "reclut"]),
    ("p_cinstrumentos", "¿Usa medidas con validez o fiabilidad conocidas?", "¿informa el artículo de la fiabilidad o la validez de los instrumentos que usa?", "reliability and validity of the measures, Cronbach's alpha; fiabilidad y validez de los instrumentos", &["cronbach", "validated", "reliab", "fiabilidad", "validez", "confiabilidad"]),
    ("p_cconfusion", "¿Controla variables de confusión?", "¿tiene en cuenta el análisis otras variables que podrían explicar el resultado (covariables, ajuste, emparejamiento, grupo de control)?", "adjusted for, controlling for, covariates, confounders; ajustado por, variables de control", &["adjusted for", "controlling for", "controlled for", "covariate", "confound", "ajustad", "covariable", "control group", "grupo control"]),
    ("p_cperdidos", "¿Dice qué hizo con los datos perdidos?", "¿explica el artículo cuántos datos o participantes se perdieron y cómo los trató?", "missing data, attrition, dropout, multiple imputation, listwise deletion; datos perdidos", &["missing data", "missing values", "imputation", "attrition", "dropout", "listwise", "datos perdidos", "valores perdidos"]),
    ("p_cefecto", "¿Da el tamaño del efecto o su intervalo?", "¿da el artículo tamaños del efecto o intervalos de confianza, y no solo valores p?", "effect size, 95% confidence interval; tamaño del efecto, intervalo de confianza", &["effect size", "confidence interval", "95% ci", "cohen", "tamano del efecto", "intervalo de confianza"]),
    ("p_cetica", "¿Tiene aprobación ética y consentimiento?", "¿declara el artículo la aprobación de un comité de ética o el consentimiento informado?", "ethics committee approval, informed consent; comité de ética, consentimiento informado", &["ethics committee", "institutional review board", "informed consent", "ethical approval", "comite de etica", "consentimiento informado"]),
    ("p_cinteres", "¿Declara financiación o conflictos de interés?", "¿declara el artículo quién lo financió o si hay conflictos de interés?", "funding, conflict of interest, declaration of interests; financiación, conflicto de intereses", &["conflict of interest", "conflicts of interest", "competing interest", "funding", "conflicto de interes", "financiacion", "financiamiento"]),
];

/// Las cifras de cada grupo de un ensayo. `metaanalisis::guardados::de_matriz` las lee por su id. Van de tres en tres, como se
/// preguntan: un grupo, el otro, y los sucesos con el resultado del que son.
const ENSAYOS: &[Fila] = &[
    ("p_e_n1", "n, intervención", "cuántos participantes del grupo de intervención (el experimental) se analizaron en el resultado principal, solo la cifra", "number analysed in the intervention group, n = treatment arm; participantes analizados en el grupo de intervención", &["intervention group", "experimental group", "treatment group", "grupo de intervencion", "grupo experimental"]),
    ("p_e_m1", "Media, intervención", "media del resultado principal en el grupo de intervención al terminar, solo la cifra", "post-treatment mean and standard deviation in the intervention group, M SD posttest; media postest grupo de intervención", &["mean", "posttest", "post-test", "media", "postest"]),
    ("p_e_de1", "DE, intervención", "desviación estándar (no el error estándar ni el intervalo) de esa media en el grupo de intervención, solo la cifra", "standard deviation posttest intervention group M (SD); desviación estándar grupo de intervención", &["standard deviation", "sd", "desviacion"]),
    ("p_e_n2", "n, comparación", "cuántos participantes del grupo de comparación (control) se analizaron en el resultado principal, solo la cifra", "number analysed in the control group, n = comparison arm; participantes analizados en el grupo control", &["control group", "comparison group", "waitlist", "waiting list", "grupo control", "lista de espera"]),
    ("p_e_m2", "Media, comparación", "media del resultado principal en el grupo de comparación al terminar, solo la cifra", "post-treatment mean and standard deviation in the control group, M SD posttest; media postest grupo control", &["mean", "posttest", "post-test", "media", "postest"]),
    ("p_e_de2", "DE, comparación", "desviación estándar (no el error estándar ni el intervalo) de esa media en el grupo de comparación, solo la cifra", "standard deviation posttest control group M (SD); desviación estándar grupo control", &["standard deviation", "sd", "desviacion"]),
    ("p_e_s1", "Con el suceso, intervención", "si el resultado principal es algo que ocurre o no ocurre, a cuántas personas del grupo de intervención les ocurrió, solo la cifra", "number of participants with the event in the intervention group, remission, response, events; número de personas con el suceso", &["events", "remission", "responders", "remision", "sucesos"]),
    ("p_e_s2", "Con el suceso, comparación", "si el resultado principal es algo que ocurre o no ocurre, a cuántas personas del grupo de comparación les ocurrió, solo la cifra", "number of participants with the event in the control group, remission, response, events; número de personas con el suceso", &["events", "remission", "responders", "remision", "sucesos"]),
    ("p_e_que", "Resultado y momento", "de qué resultado principal son las cifras de cada grupo, con qué escala se midió y cuándo, por ejemplo «depresión, GDS-15, al terminar»", "primary outcome measured with, at post-treatment, follow-up; resultado principal medido con, al terminar, seguimiento", &["primary outcome", "outcome measure", "follow-up", "resultado principal", "seguimiento"]),
];

fn todas() -> impl Iterator<Item = &'static Fila> {
    PSICOMETRIA.iter().chain(MARCO).chain(CALIDAD).chain(ENSAYOS)
}

pub fn plantillas() -> Vec<Plantilla> {
    let columnas = |v: &'static [Fila], tipo: &str| v.iter().map(|f| Columna { id: f.0.into(), nombre: f.1.into(), pregunta: f.2.into(), tipo: tipo.into() }).collect::<Vec<_>>();
    vec![
        Plantilla { id: "psicometria", nombre: "Psicometría", nota: "Para estudios que validan escalas: factores, ajuste, fiabilidad, invarianza y validez.", concepto: false, serie: &["n", "poblacion"], columnas: columnas(PSICOMETRIA, "propia") },
        Plantilla { id: "marco", nombre: "Marco teórico", nota: "Cómo define cada autor un concepto, en qué teoría se apoya y qué le critican, con su página.", concepto: true, serie: &[], columnas: columnas(MARCO, "propia") },
        Plantilla { id: "calidad", nombre: "Calidad de los estudios", nota: "La IA propone sí o no y enseña la frase. El juicio final lo pones tú.", concepto: false, serie: &["diseno"], columnas: columnas(CALIDAD, CRITERIO_TIPO) },
        Plantilla { id: "ensayos", nombre: "Ensayos: cifras de cada grupo", nota: "Cuántas personas, media y desviación, o cuántas tuvieron el suceso, en cada grupo. Pasan solas al metaanálisis; compruébalas antes.", concepto: false, serie: &["diseno", "efecto"], columnas: columnas(ENSAYOS, "propia") },
    ]
}

/// ¿Es un dato de la escala que evalúa el estudio?
pub(super) fn de_la_escala(id: &str) -> bool {
    id != "p_escala" && PSICOMETRIA.iter().any(|f| f.0 == id)
}

/// Con qué texto se buscan los pasajes de una columna de plantilla. El concepto sale de la pregunta que quedó guardada.
pub(super) fn consulta(c: &Columna) -> Option<String> {
    if let Some(q) = crate::borrador::guias::consulta(&c.id) {
        return Some(q);
    }
    let f = todas().find(|f| f.0 == c.id)?;
    let concepto = c.pregunta.split_once('«').and_then(|x| x.1.split_once('»')).map(|x| x.0).unwrap_or("");
    Some(f.3.replace("{concepto}", concepto))
}

pub(super) fn pistas(id: &str) -> &'static [&'static str] {
    todas().find(|f| f.0 == id).map(|f| f.4).or_else(|| crate::borrador::guias::pistas(id)).unwrap_or(&[])
}
