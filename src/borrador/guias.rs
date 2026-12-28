//! Guías de reporte: lo que una revista espera encontrar en cada tipo de estudio. Cada punto está dicho con palabras propias;
//! el texto oficial es el de cada guía, y a él se remite. Las guías las elige la persona: RAGIS no decide qué tipo de estudio es.
use super::coreq;
use serde::Serialize;

#[derive(Serialize, Clone)]
pub struct Guia {
    pub id: &'static str,
    pub nombre: &'static str,
    pub para: &'static str,
    pub para_en: &'static str,
    pub fuente: &'static str,
    pub doi: &'static str,
    pub nota: &'static str,
    pub nota_en: &'static str,
    #[serde(skip)]
    pub puntos: &'static [Punto],
}

/// (número en la guía, apartado, qué hay que encontrar, lo mismo en inglés, palabras con las que se suele anunciar)
pub type Punto = (&'static str, &'static str, &'static str, &'static str, &'static [&'static str]);

pub const GUIAS: &[Guia] = &[
    Guia { id: "prisma", nombre: "PRISMA 2020", para: "Revisiones sistemáticas y metaanálisis", para_en: "Systematic reviews and meta-analyses", fuente: "Page et al., 2021, BMJ, 372, n71", doi: "10.1136/bmj.n71", nota: "Los 27 puntos en sus 42 apartados. Falta la lista para resúmenes (PRISMA 2020 for Abstracts), que aquí es un solo punto.", nota_en: "The 27 items in their 42 parts. The abstract checklist (PRISMA 2020 for Abstracts) is a single item here.", puntos: PRISMA },
    Guia { id: "strobe", nombre: "STROBE", para: "Estudios observacionales: transversales, de cohortes y de casos y controles", para_en: "Observational studies: cross-sectional, cohort and case-control", fuente: "von Elm et al., 2007, PLoS Medicine, 4(10), e296", doi: "10.1371/journal.pmed.0040296", nota: "", nota_en: "", puntos: STROBE },
    Guia { id: "cosmin", nombre: "COSMIN", para: "Estudios que validan o adaptan una escala o cuestionario", para_en: "Studies that validate or adapt a scale or questionnaire", fuente: "Gagnier et al., 2021, Quality of Life Research, 30(8), 2197–2218", doi: "10.1007/s11136-021-02822-4", nota: "Resumida: los puntos de la guía oficial están agrupados. Antes de enviar el artículo, repasa también la original.", nota_en: "Condensed: the points of the official guideline are grouped. Before submitting, go through the original too.", puntos: COSMIN },
    Guia { id: "srqr", nombre: "SRQR", para: "Investigación cualitativa", para_en: "Qualitative research", fuente: "O'Brien et al., 2014, Academic Medicine, 89(9), 1245–1251", doi: "10.1097/ACM.0000000000000388", nota: "", nota_en: "", puntos: SRQR },
    Guia { id: "coreq", nombre: "COREQ", para: "Entrevistas y grupos focales", para_en: "Interviews and focus groups", fuente: "Tong et al., 2007, International Journal for Quality in Health Care, 19(6), 349–357", doi: "10.1093/intqhc/mzm042", nota: "Es más detallada que SRQR y solo para entrevistas y grupos. Mira cuál pide tu revista.", nota_en: "It is more detailed than SRQR and only for interviews and groups. Check which one your journal asks for.", puntos: coreq::COREQ },
];

const T: &str = "Título y resumen";
const I: &str = "Introducción";
const M: &str = "Método";
const R: &str = "Resultados";
const D: &str = "Discusión";
const O: &str = "Otra información";

/// Los apartados, en inglés.
pub const APARTADOS: &[(&str, &str)] = &[(T, "Title and abstract"), (I, "Introduction"), (M, "Methods"), (R, "Results"), (D, "Discussion"), (O, "Other information"), (coreq::E, "Research team"), (coreq::D, "Study design"), (coreq::A, "Analysis and findings")];

const PRISMA: &[Punto] = &[
    ("1", T, "el título dice que es una revisión sistemática", "the title says that it is a systematic review", &["systematic review", "revision sistematica", "meta-analysis", "metaanalisis"]),
    ("2", T, "un resumen con objetivo, criterios, fuentes con fecha, número de estudios, resultados principales y límites", "an abstract with objective, criteria, sources with dates, number of studies, main results and limitations", &["abstract", "resumen", "background", "objetivo"]),
    ("3", I, "por qué hace falta esta revisión, dado lo que ya se sabe", "why this review is needed, given what is already known", &["no previous review", "gap", "to date", "hasta la fecha", "necesidad de", "falta de"]),
    ("4", I, "los objetivos o las preguntas que responde la revisión", "the objectives or questions that the review addresses", &["aim of", "objective", "research question", "objetivo", "pregunta de investigacion"]),
    ("5", M, "los criterios para incluir o excluir estudios y cómo se agruparon para la síntesis", "the criteria for including or excluding studies and how they were grouped for the synthesis", &["inclusion criteria", "exclusion criteria", "eligib", "criterios de inclusion", "criterios de exclusion"]),
    ("6", M, "todas las bases, registros y otras fuentes consultadas, con la fecha de la última búsqueda", "all databases, registers and other sources searched, with the date of the last search", &["databases", "bases de datos", "pubmed", "scopus", "web of science", "scielo", "last searched"]),
    ("7", M, "la estrategia de búsqueda completa de cada base, con sus límites y filtros", "the full search strategy for each database, with its limits and filters", &["search strategy", "search terms", "boolean", "estrategia de busqueda", "terminos de busqueda", "descriptores"]),
    ("8", M, "cómo se decidió qué estudios entraban: cuántas personas cribaron, si trabajaron por separado y qué programas usaron", "how it was decided which studies met the criteria: how many people screened, whether independently, and which tools were used", &["independently", "two reviewers", "screened", "de forma independiente", "dos revisores", "cribado", "rayyan"]),
    ("9", M, "cómo se extrajeron los datos: cuántas personas, si por separado y cómo se confirmaron", "how data were extracted: how many people, whether independently, and how data were confirmed", &["data extraction", "extracted", "extraccion de datos", "se extrajeron"]),
    ("10a", M, "qué resultados se buscaron en cada estudio y cómo se eligieron cuando había varios", "which outcomes were sought in each study and how they were chosen when there were several", &["primary outcome", "outcomes were", "resultado principal", "variables de resultado"]),
    ("10b", M, "qué otros datos se recogieron (participantes, intervención, financiación) y qué se supuso cuando faltaban", "which other data were collected (participants, intervention, funding) and what was assumed when missing", &["study characteristics", "country, sample", "caracteristicas de los estudios", "autor, ano"]),
    ("11", M, "con qué herramienta se valoró el riesgo de sesgo de los estudios y cuántas personas lo hicieron", "which tool was used to assess risk of bias in the studies and how many people did it", &["risk of bias", "quality assessment", "riesgo de sesgo", "calidad metodologica", "rob 2", "robins", "newcastle"]),
    ("12", M, "la medida del efecto que se usó para cada resultado (razón de riesgos, diferencia de medias, correlación…)", "the effect measure used for each outcome (risk ratio, mean difference, correlation…)", &["effect size", "odds ratio", "mean difference", "tamano del efecto", "medida del efecto"]),
    ("13a", M, "cómo se decidió qué estudios entraban en cada síntesis", "how it was decided which studies were eligible for each synthesis", &["were eligible for", "were included in the meta-analysis", "studies were grouped", "se agruparon", "entraron en el metaanalisis"]),
    ("13b", M, "cómo se prepararon los datos antes de sintetizarlos: conversiones y qué se hizo con lo que faltaba", "how data were prepared for synthesis: conversions and how missing values were handled", &["were converted", "standard deviations were", "missing summary", "se convirtieron", "datos faltantes", "were imputed"]),
    ("13c", M, "cómo se presentan los resultados de cada estudio y de cada síntesis: tablas y gráficos", "how the results of individual studies and syntheses are displayed: tables and graphs", &["forest plot", "were tabulated", "summary table", "diagrama de bosque", "se presentan en tablas", "harvest plot"]),
    ("13d", M, "con qué método se sintetizaron los resultados y por qué; si hubo metaanálisis, el modelo, cómo se midió la heterogeneidad y el programa", "the method used to synthesise results and why; if there was a meta-analysis, the model, how heterogeneity was measured and the software", &["random-effects", "random effects", "heterogeneity", "narrative synthesis", "efectos aleatorios", "heterogeneidad", "sintesis narrativa"]),
    ("13e", M, "cómo se buscaron las causas de la heterogeneidad, por ejemplo con subgrupos o metarregresión", "how possible causes of heterogeneity were explored, for example with subgroups or meta-regression", &["subgroup analys", "meta-regression", "moderator analys", "subgrupos", "metarregresion", "moderadores"]),
    ("13f", M, "qué análisis de sensibilidad se hicieron para ver si los resultados se mantienen", "which sensitivity analyses were done to see whether the results hold", &["sensitivity analys", "leave-one-out", "analisis de sensibilidad"]),
    ("14", M, "cómo se valoró si faltaban resultados por publicar (sesgo de publicación)", "how bias due to missing results (publication bias) was assessed", &["publication bias", "funnel plot", "egger", "sesgo de publicacion"]),
    ("15", M, "cómo se valoró la certeza de la evidencia, por ejemplo con GRADE", "how certainty of the evidence was assessed, for example with GRADE", &["grade approach", "certainty of", "certeza de la evidencia", "grade"]),
    ("16a", R, "cuántos registros se encontraron, cuántos se cribaron y cuántos quedaron, mejor con un diagrama de flujo", "how many records were found, screened and included, ideally with a flow diagram", &["flow diagram", "records were", "diagrama de flujo", "duplicates", "duplicados", "were identified"]),
    ("16b", R, "los estudios que parecían cumplir los criterios pero se excluyeron, y por qué", "studies that might appear to meet the criteria but were excluded, and why", &["were excluded because", "reasons for exclusion", "se excluyeron", "motivos de exclusion"]),
    ("17", R, "las características de cada estudio incluido, con su cita", "the characteristics of each included study, with its citation", &["characteristics of the included", "table 1", "tabla 1", "caracteristicas de los estudios incluidos"]),
    ("18", R, "el riesgo de sesgo de cada estudio incluido", "the risk of bias of each included study", &["low risk of bias", "high risk of bias", "bajo riesgo", "alto riesgo", "calidad de los estudios"]),
    ("19", R, "los resultados de cada estudio, con su efecto y su intervalo", "the results of each study, with its effect and interval", &["95% ci", "forest plot", "confidence interval", "intervalo de confianza"]),
    ("20a", R, "en cada síntesis, cómo eran los estudios que la forman y su riesgo de sesgo, en resumen", "for each synthesis, a brief account of the contributing studies and their risk of bias", &["the studies in this", "contributing studies", "studies contributed", "los estudios de esta sintesis", "k ="]),
    ("20b", R, "el resultado de cada síntesis; si hubo metaanálisis, el efecto con su intervalo, la heterogeneidad y la dirección", "the result of each synthesis; if there was a meta-analysis, the effect with its interval, heterogeneity and direction", &["pooled", "i2", "i²", "combinado", "heterogeneity was", "efecto medio"]),
    ("20c", R, "qué salió al buscar las causas de la heterogeneidad", "the results of the search for causes of heterogeneity", &["subgroup", "moderator", "meta-regression", "subgrupo", "moderador", "metarregresion"]),
    ("20d", R, "qué salió en los análisis de sensibilidad", "the results of the sensitivity analyses", &["sensitivity analys", "leave-one-out", "analisis de sensibilidad"]),
    ("21", R, "si faltan resultados por publicar en alguna síntesis", "whether results may be missing in any synthesis because of publication bias", &["publication bias", "egger", "funnel", "sesgo de publicacion"]),
    ("22", R, "la certeza de la evidencia para cada resultado", "the certainty of the evidence for each outcome", &["certainty", "very low", "low certainty", "certeza"]),
    ("23a", D, "una interpretación de los resultados junto con otra evidencia", "an interpretation of the results in the context of other evidence", &["consistent with", "in line with", "coinciden con", "previous reviews", "en linea con"]),
    ("23b", D, "los límites de la evidencia incluida", "the limitations of the evidence included", &["limitation", "limitacion", "small number of studies", "pocos estudios"]),
    ("23c", D, "los límites del propio proceso de revisión: idiomas, bases, una sola persona cribando…", "the limitations of the review process itself: languages, databases, a single screener…", &["limitation", "limitacion", "only studies published in", "solo estudios publicados en", "grey literature", "literatura gris"]),
    ("23d", D, "qué implican los resultados para la práctica, las políticas y la investigación futura", "what the results imply for practice, policy and future research", &["implications", "future research", "implicaciones", "futuras investigaciones"]),
    ("24a", O, "dónde se registró la revisión y con qué número (PROSPERO, OSF), o que no se registró", "where the review was registered and its number (PROSPERO, OSF), or that it was not registered", &["prospero", "registered", "registrad", "osf", "not registered", "no se registro"]),
    ("24b", O, "dónde se puede leer el protocolo, o que no se preparó", "where the protocol can be read, or that none was prepared", &["protocol", "protocolo"]),
    ("24c", O, "qué cambió respecto al registro o al protocolo, y por qué", "what changed from the registration or the protocol, and why", &["amendment", "deviat", "changes to the protocol", "cambios respecto al protocolo", "desviacion", "enmienda"]),
    ("25", O, "quién financió la revisión y qué papel tuvo", "who funded the review and what role they had", &["funding", "funded by", "financiacion", "financiamiento", "no external funding"]),
    ("26", O, "los conflictos de interés de quienes firman", "the competing interests of the authors", &["conflict of interest", "competing interest", "conflicto de interes", "conflictos de interes"]),
    ("27", O, "qué datos, formularios y código están disponibles y dónde", "which data, forms and code are available and where", &["data availability", "available upon request", "disponibilidad de datos", "supplementary", "material suplementario"]),
];

const STROBE: &[Punto] = &[
    ("1a", T, "el tipo de diseño, dicho en el título o en el resumen", "the study design, stated in the title or the abstract", &["cross-sectional", "cohort", "case-control", "transversal", "longitudinal", "cohorte"]),
    ("1b", T, "un resumen que cuenta qué se hizo y qué se encontró", "an abstract that says what was done and what was found", &["abstract", "resumen", "results:", "resultados:"]),
    ("2", I, "los antecedentes y la razón de hacer el estudio", "the background and the rationale of the study", &["however, little is known", "gap", "sin embargo", "poco se sabe", "previous research"]),
    ("3", I, "los objetivos concretos y las hipótesis planteadas de antemano", "the specific objectives and any prespecified hypotheses", &["we hypothesi", "aim of", "we aimed", "the objective", "our objective", "hipotesis", "el objetivo", "objetivos de"]),
    ("4", M, "el diseño del estudio, contado al principio del método", "the study design, presented early in the methods", &["design", "diseno", "cross-sectional", "longitudinal", "transversal"]),
    ("5", M, "el lugar, las fechas de reclutamiento, de seguimiento y de recogida de datos", "the setting and the dates of recruitment, follow-up and data collection", &["between january", "from 20", "data were collected", "se recogieron", "entre enero", "durante el ano"]),
    ("6", M, "los criterios para participar, de dónde salieron los participantes y cómo se eligieron", "the eligibility criteria, the sources of participants and how they were selected", &["inclusion criteria", "recruited", "eligib", "criterios de inclusion", "reclut", "muestreo", "convenience"]),
    ("7", M, "la definición de cada variable: resultado, exposición, confusoras y modificadoras", "the definition of each variable: outcome, exposure, confounders and effect modifiers", &["dependent variable", "outcome variable", "covariates", "variable dependiente", "variables"]),
    ("8", M, "de dónde sale cada variable y cómo se midió", "the source of each variable and how it was measured", &["was measured", "was assessed", "questionnaire", "se midio", "se evaluo", "cuestionario", "escala"]),
    ("9", M, "qué se hizo para evitar sesgos", "what was done to address potential sources of bias", &["bias", "sesgo", "social desirability", "deseabilidad social"]),
    ("10", M, "cómo se decidió el tamaño de la muestra", "how the sample size was arrived at", &["sample size", "power analysis", "g*power", "tamano de la muestra", "tamano muestral", "potencia"]),
    ("11", M, "cómo se trataron las variables cuantitativas y, si se agruparon, por qué", "how quantitative variables were handled and, if grouped, why", &["categorized", "categorised", "cut-off", "tertile", "standardized", "punto de corte", "se agruparon"]),
    ("12", M, "los métodos estadísticos, incluidos los que controlan la confusión, los subgrupos y las interacciones", "the statistical methods, including those controlling for confounding, subgroups and interactions", &["regression", "adjusted for", "statistical analys", "regresion", "analisis estadistico", "controlling for", "mediation model", "estimator", "correlation coefficient", "correlaciones de pearson", "anova"]),
    ("12c", M, "cómo se trataron los datos perdidos y las pérdidas de seguimiento", "how missing data and loss to follow-up were addressed", &["missing data", "imputation", "attrition", "listwise", "datos perdidos", "valores perdidos"]),
    ("13", R, "cuántas personas hubo en cada fase y por qué se quedaron fuera las demás", "how many people were at each stage and why the others dropped out", &["were excluded", "final sample", "response rate", "muestra final", "se excluyeron", "tasa de respuesta"]),
    ("14", R, "cómo eran los participantes (edad, sexo, situación) y cuántos datos faltaban", "the characteristics of participants (age, sex, social situation) and the amount of missing data", &["mean age", "women", "edad media", "mujeres", "table 1", "tabla 1"]),
    ("15", R, "los valores de la variable de resultado: número de casos o medidas resumidas", "the values of the outcome: number of events or summary measures", &["mean =", "m =", "prevalence", "media", "prevalencia", "sd ="]),
    ("16", R, "los resultados principales, sin ajustar y ajustados, con su intervalo de confianza", "the main results, unadjusted and adjusted, with their confidence interval", &["95% ci", "confidence interval", "adjusted", "intervalo de confianza", "ajustad"]),
    ("17", R, "otros análisis: subgrupos, interacciones o sensibilidad", "other analyses: subgroups, interactions or sensitivity", &["sensitivity analys", "subgroup", "interaction", "analisis de sensibilidad", "subgrupos"]),
    ("18", D, "un resumen de los resultados principales a la luz de los objetivos", "a summary of the key results with reference to the objectives", &["the present study", "our findings", "el presente estudio", "nuestros resultados", "in this study"]),
    ("19", D, "los límites del estudio y hacia dónde podría ir el sesgo", "the limitations of the study and the likely direction of any bias", &["limitation", "limitacion"]),
    ("20", D, "una interpretación prudente, junto con otros estudios parecidos", "a cautious interpretation, together with similar studies", &["consistent with", "in line with", "coincide", "similar to", "en linea con"]),
    ("21", D, "hasta qué punto valen los resultados para otras personas y lugares", "how far the results apply to other people and settings", &["generaliz", "generalis", "generalizar", "representative", "representativ"]),
    ("22", O, "quién financió el estudio y qué papel tuvo", "who funded the study and what role they had", &["funding", "funded by", "financiacion", "financiamiento", "supported by"]),
];

const COSMIN: &[Punto] = &[
    ("T1", T, "el nombre de la escala, la propiedad estudiada y la población, en el título", "the name of the scale, the property studied and the population, in the title", &["psychometric", "validation", "psicometric", "validacion", "adaptacion"]),
    ("T2", T, "un resumen con objetivo, muestra, propiedades estudiadas y sus resultados", "an abstract with objective, sample, properties studied and their results", &["abstract", "resumen", "results:", "resultados:"]),
    ("I1", I, "qué constructo mide la escala y en qué teoría se apoya", "the construct that the scale measures and the theory behind it", &["defined as", "construct", "se define como", "constructo", "teoria"]),
    ("I2", I, "la escala: versión, idioma, ítems, dimensiones, respuesta y cómo se puntúa", "the scale: version, language, items, dimensions, response options and scoring", &["items", "likert", "subscale", "subescala", "puntuacion"]),
    ("I3", I, "qué se sabía ya de sus propiedades y por qué hacía falta este estudio", "what was already known about its properties and why this study was needed", &["has not been validated", "no validated", "previous validation", "no existe", "no ha sido validad"]),
    ("I4", I, "el objetivo, con las propiedades de medida que se van a estudiar", "the objective, naming the measurement properties to be studied", &["aim of", "objective", "objetivo", "propiedades psicometricas"]),
    ("M1", M, "el diseño y, si hubo varias aplicaciones, cuándo fue cada una", "the design and, if administered more than once, when each took place", &["design", "diseno", "cross-sectional", "transversal", "instrumental"]),
    ("M2", M, "cómo se tradujo y adaptó la escala: traductores, traducción inversa, comité, prueba previa", "how the scale was translated and adapted: translators, back-translation, committee, pretest", &["back-translation", "translat", "retrotraduccion", "traduccion", "expert committee", "comite de expertos"]),
    ("M3", M, "quiénes participaron, cómo se eligieron y con qué criterios", "who took part, how they were selected and with which criteria", &["participants", "recruited", "participantes", "muestreo", "criterios de inclusion"]),
    ("M4", M, "por qué ese tamaño de muestra es suficiente", "why that sample size is adequate", &["sample size", "per item", "por item", "tamano de la muestra", "tamano muestral"]),
    ("M5", M, "cómo se aplicó la escala (papel, en línea, entrevista) y en qué condiciones", "how the scale was administered (paper, online, interview) and in which conditions", &["online", "administered", "se aplico", "en linea", "self-report", "autoadministrad"]),
    ("M6", M, "cómo se trataron las respuestas que faltaban", "how missing responses were handled", &["missing", "imputation", "datos perdidos", "valores perdidos"]),
    ("M7", M, "cómo se comprobó la validez de contenido: relevancia, claridad y que no falte nada, con expertos o con personas de la población", "how content validity was checked: relevance, clarity and completeness, with experts or with people from the population", &["content validity", "validez de contenido", "expert", "juicio de expertos", "cognitive interview"]),
    ("M8", M, "cómo se estudió la estructura: análisis factorial o de Rasch, método de estimación, criterios de ajuste", "how the structure was studied: factor or Rasch analysis, estimation method, fit criteria", &["factor analysis", "analisis factorial", "rasch", "maximum likelihood", "wlsmv", "varimax", "oblimin"]),
    ("M9", M, "qué otras medidas se usaron para comparar y qué correlaciones se esperaban de antemano", "which other measures were used for comparison and which correlations were expected beforehand", &["convergent", "convergente", "we expected", "hypothesi", "se esperaba", "criterion"]),
    ("R1", R, "cuántas personas respondieron y cómo eran", "how many people responded and what they were like", &["mean age", "edad media", "final sample", "muestra final", "women", "mujeres"]),
    ("R2", R, "la estructura encontrada: factores, cargas, varianza e índices de ajuste", "the structure found: factors, loadings, variance and fit indices", &["cfi", "rmsea", "loadings", "cargas factoriales", "varianza explicada", "variance explained"]),
    ("R3", R, "la consistencia interna de cada factor (alfa u omega)", "the internal consistency of each factor (alpha or omega)", &["cronbach", "omega", "consistencia interna", "internal consistency"]),
    ("R4", R, "si la escala mide igual en distintos grupos o idiomas (invarianza)", "whether the scale measures equally across groups or languages (invariance)", &["invariance", "invarianza", "differential item"]),
    ("R5", R, "la estabilidad en el tiempo o entre evaluadores, con su coeficiente", "stability over time or between raters, with its coefficient", &["test-retest", "intraclass", "icc", "coeficiente de correlacion intraclase"]),
    ("R6", R, "el error de medida o el cambio mínimo que se puede detectar", "the measurement error or smallest detectable change", &["measurement error", "smallest detectable", "standard error of measurement", "error de medida", "sem ="]),
    ("R7", R, "las correlaciones con otras medidas, comparadas con lo que se esperaba", "the correlations with other measures, compared with what was expected", &["correlat", "correlacion", "convergent validity", "validez convergente"]),
    ("R8", R, "si la escala capta los cambios (sensibilidad al cambio)", "whether the scale captures change (responsiveness)", &["responsiveness", "sensibilidad al cambio", "sensitivity to change"]),
    ("D1", D, "qué dicen los resultados frente a otras versiones o estudios de la escala", "what the results say compared with other versions or studies of the scale", &["original version", "version original", "previous studies", "estudios previos", "in line with"]),
    ("D2", D, "los límites del estudio y a quién se pueden aplicar los resultados", "the limitations of the study and to whom the results apply", &["limitation", "limitacion", "generaliz"]),
    ("D3", D, "para qué se puede usar la escala y qué falta por estudiar", "what the scale can be used for and what remains to be studied", &["future research", "futuras investigaciones", "can be used", "puede utilizarse", "useful tool", "herramienta"]),
    ("O1", O, "la aprobación ética, la financiación y los conflictos de interés", "ethical approval, funding and competing interests", &["ethics committee", "comite de etica", "funding", "financiacion", "conflict of interest", "conflicto de interes"]),
    ("O2", O, "dónde se consigue la escala y con qué permiso", "where the scale can be obtained and under which permission", &["permission", "permiso", "available from", "appendix", "anexo", "copyright"]),
];

const SRQR: &[Punto] = &[
    ("S1", T, "un título que dice de qué trata y que es un estudio cualitativo (o su enfoque)", "a title that says the topic and that the study is qualitative (or its approach)", &["qualitative", "cualitativ", "phenomenolog", "fenomenolog", "grounded theory", "interviews"]),
    ("S2", T, "un resumen con problema, método, resultados y conclusiones", "an abstract with background, methods, results and conclusions", &["abstract", "resumen", "results:", "resultados:"]),
    ("S3", I, "el problema, por qué importa y qué dicen la teoría y los estudios anteriores", "the problem, why it matters and what theory and earlier studies say", &["however", "gap", "sin embargo", "poco se sabe", "little is known"]),
    ("S4", I, "el propósito y las preguntas del estudio", "the purpose and questions of the study", &["aim of", "purpose of this", "research question", "objetivo", "pregunta de investigacion", "proposito de"]),
    ("S5", M, "el enfoque cualitativo y el paradigma, y por qué se eligieron", "the qualitative approach and paradigm, and why they were chosen", &["phenomenolog", "fenomenolog", "grounded theory", "teoria fundamentada", "constructivis", "interpretativ", "etnograf"]),
    ("S6", M, "quiénes investigan, su relación con los participantes y cómo pudo influir (reflexividad)", "who the researchers are, their relationship with participants and how it may have influenced the study (reflexivity)", &["reflexiv", "the first author", "researcher's", "bracketing", "posicion del investigador", "epoje"]),
    ("S7", M, "el contexto y el lugar donde se hizo", "the context and setting in which it was done", &["setting", "context", "contexto", "escenario", "was conducted in"]),
    ("S8", M, "cómo se eligió a los participantes y cuándo se decidió parar (saturación)", "how participants were selected and when sampling was stopped (saturation)", &["purposive", "saturation", "intencional", "saturacion", "snowball", "bola de nieve"]),
    ("S9", M, "la aprobación ética, el consentimiento y cómo se protegieron los datos", "ethical approval, consent and how data were protected", &["ethics committee", "informed consent", "comite de etica", "consentimiento informado", "confidencial", "anonym", "anonim"]),
    ("S10", M, "cómo y cuándo se recogieron los datos", "how and when data were collected", &["interviews were", "focus group", "entrevistas", "grupo focal", "data collection", "recoleccion de datos"]),
    ("S11", M, "los guiones, las grabadoras y otros medios que se usaron", "the interview guides, recorders and other instruments used", &["interview guide", "audio-record", "recorded", "guion", "se grabaron", "grabacion"]),
    ("S12", M, "cuántos participantes, documentos o situaciones hubo y cómo eran", "how many participants, documents or events there were and what they were like", &["participants were", "participantes", "aged", "anos de edad", "years old"]),
    ("S13", M, "cómo se transcribieron, guardaron, anonimizaron y codificaron los datos", "how data were transcribed, stored, anonymised and coded", &["transcribed", "verbatim", "transcri", "nvivo", "atlas.ti", "coded", "codific"]),
    ("S14", M, "cómo se analizaron los datos hasta llegar a los temas, y quién lo hizo", "how data were analysed to reach the themes, and who did it", &["thematic analysis", "analisis tematico", "content analysis", "analisis de contenido", "categorias", "themes"]),
    ("S15", M, "qué se hizo para que los resultados sean de fiar: triangulación, revisión por participantes, auditoría", "what was done to enhance trustworthiness: triangulation, member checking, audit trail", &["trustworth", "triangulat", "member check", "triangulacion", "rigor", "credibilidad", "audit trail"]),
    ("S16", R, "los temas o interpretaciones principales y cómo encajan entre sí", "the main themes or interpretations and how they fit together", &["theme", "tema", "categoria", "emerged", "surgieron"]),
    ("S17", R, "citas textuales, notas o fragmentos que sostienen los resultados", "quotes, field notes or extracts that support the findings", &["participant 1", "p1", "\"", "«", "entrevistad", "e1"]),
    ("S18", D, "cómo se relacionan los resultados con lo ya sabido, qué aportan y hasta dónde se pueden trasladar", "how the findings relate to what is known, what they add and how far they transfer", &["transferab", "transferib", "consistent with", "coincide", "contribut", "aporta"]),
    ("S19", D, "los límites del estudio", "the limitations of the study", &["limitation", "limitacion"]),
    ("S20", O, "los conflictos de interés y cómo se manejaron", "conflicts of interest and how they were managed", &["conflict of interest", "competing interest", "conflicto de interes", "conflictos de interes"]),
    ("S21", O, "la financiación y el papel de quien financia", "funding and the role of the funder", &["funding", "funded by", "financiacion", "financiamiento"]),
];

pub fn guia(id: &str) -> Option<&'static Guia> {
    GUIAS.iter().find(|g| g.id == id)
}

/// Un punto por el nombre de su columna: «g_prisma_10a».
fn punto(columna: &str) -> Option<&'static Punto> {
    let (g, n) = columna.strip_prefix("g_")?.split_once('_')?;
    guia(g)?.puntos.iter().find(|p| p.0 == n)
}

pub fn consulta(columna: &str) -> Option<String> {
    punto(columna).map(|p| format!("{}; {}", p.2, p.3))
}

pub fn pistas(columna: &str) -> Option<&'static [&'static str]> {
    punto(columna).map(|p| p.4)
}

#[cfg(test)]
mod pruebas {
    use super::*;

    #[test]
    fn guias_bien_formadas() {
        for g in GUIAS {
            let mut n: Vec<&str> = g.puntos.iter().map(|p| p.0).collect();
            assert!(n.len() >= 20, "{}", g.id);
            n.sort();
            n.dedup();
            assert_eq!(n.len(), g.puntos.len(), "números repetidos en {}", g.id);
            for p in g.puntos {
                assert!(APARTADOS.iter().any(|a| a.0 == p.1) && !p.2.ends_with('.') && !p.3.ends_with('.'));
                // las pistas se comparan con texto sin acentos ni mayúsculas
                assert!(!p.4.is_empty() && p.4.iter().all(|x| x.to_lowercase() == **x && !x.contains(['á', 'é', 'í', 'ó', 'ú', 'ñ'])), "{} {}", g.id, p.0);
            }
            assert!(consulta(&format!("g_{}_{}", g.id, g.puntos[0].0)).is_some());
        }
        // la lista oficial: 27 puntos en 42 apartados
        assert_eq!((PRISMA.len(), coreq::COREQ.len()), (42, 32));
        assert!(consulta("g_prisma_99").is_none() && pistas("p_escala").is_none());
    }
}
