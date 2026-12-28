//! Lo que dice un estudio sobre la pregunta, leído de su texto y nada más. La frase en que se basa es siempre del texto, palabra
//! por palabra; el diseño y la muestra, también, o se dice que no constan.
use crate::ia::Ia;

use crate::texto::normalizar;
use regex::Regex;
use serde::Serialize;
use serde_json::json;
use std::sync::OnceLock;

/// La pregunta y lo que significa contestarla con un «sí».
pub struct Caso<'a> {
    pub pregunta: &'a str,
    pub afirmacion: &'a str,
    pub si_no: bool,
}

#[derive(Debug, Default, Clone, Serialize, PartialEq)]
pub struct Lectura {
    pub postura: String,
    pub frase: String,
    pub diseno: String,
    pub revision: bool,
    pub muestra: String,
}

/// Diseños que se reconocen por cómo los nombra el propio texto, del más preciso al menos. La marca dice si es una revisión.
const DISENOS: &[(&str, &str, bool)] = &[
    (r"umbrella review|overview of (systematic )?reviews|revision de revisiones|revisao guarda-chuva", "Revisión de revisiones", true),
    (r"meta-?\s?analy|meta-?\s?anali", "Metaanálisis", true),
    (r"systematic(ally)? (literature )?(review|search)|(revision|revisao) sistematica", "Revisión sistemática", true),
    (r"scoping review|revision (exploratoria|de alcance)|revisao de escopo", "Revisión de alcance", true),
    (r"(narrative|literature|integrative|critical|mini-?|state-of-the-art) ?review|this review|we review(ed)? (the )?(literature|evidence|studies)|(revision|revisao) (narrativa|bibliografica|integrativa|de la literatura|da literatura)|(esta|nossa|nuestra) (revision|revisao)", "Revisión narrativa", true),
    (r"mendelian randomi[sz]ation|aleatorizacion mendeliana", "Aleatorización mendeliana", false),
    (r"cluster[- ]randomi[sz]ed|randomi[sz]ed (cluster|controlled|clinical|placebo|double|crossover|cross-over|trial|field|experiment|intervention|pilot|study|parallel)|randomi[sz]ed,|randomly (assigned|allocated)|were randomi[sz]ed|\brct\b|random assignment|ensayo (clinico|controlado)? ?(controlado )?(aleatori|al azar)|ensaio (clinico )?(controlado )?(aleatori|randomi)|asignad[oa]s (al azar|aleatoriamente)", "Ensayo aleatorizado", false),
    (r"quasi-?\s?experiment|cuasi-?\s?experiment|quase-?\s?experiment|difference-in-differences?|diferencias en diferencias|regression discontinuity|natural experiment|synthetic control|event study", "Cuasiexperimental", false),
    (r"case-control|casos y controles|caso-controle", "Casos y controles", false),
    (r"\bcohorts?\b|cohortes?\b|coorte|prospective(ly)? (study|follow)|follow-?up (study|of)|years of follow-?up|estudio prospectivo", "Cohorte o seguimiento", false),
    (r"longitudinal|panel data|datos de panel|dados em painel|fixed[- ]effects", "Longitudinal", false),
    (r"cross-?sectional|transversal|transversales|transversais", "Transversal", false),
    (r"qualitative|cualitativ|qualitativ|semi-?structured interviews|focus groups|entrevistas semiestructuradas|grupos focales", "Cualitativo", false),
    (r"simulat(ion|ed|ions)|simulacion|simulacao|numerical model|energyplus|modelling study|modeling study", "Simulación o modelo", false),
    (r"field (experiment|trial|study|measurements)|pot experiment|greenhouse experiment|laboratory (experiment|study)|experimento (de campo|en macetas)|\bin vitro\b", "Experimento", false),
    (r"\bmice\b|\bmouse\b|\brats?\b|murine|ratones|\bratas\b|camundongos", "Experimento con animales", false),
    (r"experiment(s|al)?\b|experimentos?\b|crossover|cross-over|double-blind|placebo", "Experimento", false),
    (r"\bsurvey(ed)?\b|questionnaire|encuesta|cuestionario|questionario", "Encuesta", false),
    (r"case (study|report)|estudio de caso|informe de un caso|estudo de caso", "Estudio de caso", false),
];

/// El diseño que nombra el título o el resumen, y si es una revisión. «» si no lo dice.
pub fn diseno(titulo: &str, texto: &str, tipo: &str) -> (String, bool) {
    static RE: OnceLock<Vec<Regex>> = OnceLock::new();
    let re = RE.get_or_init(|| DISENOS.iter().map(|d| Regex::new(d.0).expect("patrón")).collect());
    let (t, x) = (normalizar(titulo), normalizar(texto));
    let nombre = |i: usize| (DISENOS[i].1.to_string(), DISENOS[i].2);
    // el título manda: un estudio puede nombrar las revisiones de otros en su resumen
    if let Some(i) = re.iter().position(|r| r.is_match(&t)) {
        return nombre(i);
    }
    let revision = tipo.contains("review") || t.contains("review") || t.contains("revision") || t.contains("revisao");
    match re.iter().enumerate().position(|(i, r)| (!DISENOS[i].2 || revision || dice_ser_revision(&x)) && r.is_match(&x)) {
        Some(i) => nombre(i),
        None if revision => ("Revisión narrativa".into(), true),
        None => (String::new(), false),
    }
}

/// El resumen cuenta que se buscaron o juntaron estudios, no solo que existen.
fn dice_ser_revision(x: &str) -> bool {
    static RE: OnceLock<Regex> = OnceLock::new();
    RE.get_or_init(|| {
        Regex::new(r"(this|we|our|present|conducted|performed|carried out|undertook|current) [^.]{0,60}(review|meta-?\s?analy)|(studies|trials|articles|papers) (were|was)? ?(included|identified|met|retrieved)|(pubmed|medline|scopus|web of science|embase|cochrane)[^.]{0,120}(search|review|databases?)|(search|review)[^.]{0,120}(pubmed|medline|scopus|web of science|embase|cochrane)|(esta|se realizo una|presente) (revision|metaanalisis)|estudios (incluidos|fueron incluidos)")
            .expect("patrón")
    })
    .is_match(x)
}

const QUIENES: &str = r"participants?|patients?|adults?|individuals?|people|persons?|subjects?|respondents?|women|men|children|adolescents?|students?|workers?|employees?|nurses?|physicians?|residents|caregivers?|males|females|households?|families|infants?|mothers?|athletes?|cyclists?|runners?|players?|volunteers?|veterans?|survivors?|teachers?|professionals|clinicians|girls|boys|youths?|twins|users|firms|counties|municipalities|countries|villages|farms|fields|sites|colonies|buildings|plots|observations|studies|trials|articles|papers|rcts|cohorts|effect sizes|participantes?|pacientes?|adultos|personas|mujeres|hombres|ninos|adolescentes|estudiantes|trabajadores|hogares|familias|estudios|ensayos|articulos|empresas|municipios|pessoas|mulheres|homens|criancas|estudantes|trabalhadores|domicilios|estudos|artigos";

/// A cuántos se estudió, tal como está escrito: «1,204 women», «n = 45», «una muestra de 300 adultos». «» si no lo dice.
pub fn muestra(texto: &str, revision: bool) -> String {
    static RE: OnceLock<[Regex; 4]> = OnceLock::new();
    let re = RE.get_or_init(|| {
        let num = r"\d{1,3}(?:[,.\s\u{202f}\u{a0}]\d{3})+|\d+";
        // «Twelve participants», «treinta y dos mujeres»: solo si no hay ninguna en cifras
        let letras = r"(?:(?:twent|thirt|fort|fift|sixt|sevent|eight|ninet)y(?:[- ](?:one|two|three|four|five|six|seven|eight|nine))?|three|four|five|six|seven|eight|nine|ten|eleven|twelve|(?:thir|four|fif|six|seven|eigh|nine)teen|tres|cuatro|cinco|seis|siete|ocho|nueve|diez|once|doce|trece|catorce|quince|dieci\w+|veint\w+|(?:treinta|cuarenta|cincuenta|sesenta|setenta|ochenta|noventa)(?: y (?:uno|una|dos|tres|cuatro|cinco|seis|siete|ocho|nueve))?)";
        [
            Regex::new(&format!(r"(?i)\b({num})\s+(?:[\p{{L}}][\p{{L}}\-’']*\s+(?:and\s+|y\s+|e\s+)?){{0,5}}?({QUIENES})\b")).expect("patrón"),
            Regex::new(&format!(r"\b[Nn]\s?=\s?({num})")).expect("patrón"),
            Regex::new(&format!(r"(?i)\b(?:sample (?:size )?(?:of|was|comprised)|total of|muestra (?:de|fue de)|total de|amostra de)\s+({num})")).expect("patrón"),
            Regex::new(&format!(r"(?i)\b({letras})\s+(?:[\p{{L}}][\p{{L}}\-’']*\s+){{0,3}}?({QUIENES})\b")).expect("patrón"),
        ]
    });
    let cifra = |s: &str| s.chars().filter(char::is_ascii_digit).collect::<String>().parse::<u64>().unwrap_or(0);
    let de_estudios = |s: &str| ["studies", "trials", "articles", "papers", "rcts", "cohorts", "estudios", "ensayos", "articulos", "estudos", "artigos"].iter().any(|p| normalizar(s).split_whitespace().last() == Some(p));
    let mut v: Vec<(bool, u64, String)> = vec![];
    for (i, r) in re.iter().enumerate() {
        for c in r.captures_iter(texto) {
            let (todo, n) = (c.get(0).expect("entero"), cifra(&c[1]));
            // un año, un porcentaje, una edad o un decimal no son una muestra
            let antes = texto[..todo.start()].chars().last().unwrap_or(' ');
            let entre = todo.as_str()[c[1].len().min(todo.as_str().len())..].to_lowercase();
            let edad = ["year", "años", "anos", "month", "week", "day", "hour", "minute"].iter().any(|p| i != 1 && entre.contains(p));
            if i < 3 && n < 3 || edad || matches!(antes, '.' | ',' | '-' | '–' | '=' | '<' | '>') || (1900..=2100).contains(&n) && i != 1 && !c[1].contains([',', '.']) {
                continue;
            }
            v.push((de_estudios(todo.as_str()) == revision, n, todo.as_str().split_whitespace().collect::<Vec<_>>().join(" ")));
        }
    }
    // la cifra mayor suele ser el total; las otras, los grupos
    v.into_iter().max_by(|a, b| a.0.cmp(&b.0).then(a.1.cmp(&b.1)).then(b.2.len().cmp(&a.2.len()))).map(|x| x.2).unwrap_or_default()
}

/// Lo que se compara en una pregunta de sí o no: qué actúa, qué cambia y qué diría un «sí».
#[derive(Debug, Default, Clone)]
pub struct Tema {
    factor: String,
    resultado: String,
    si: String,
}

const TEMA: &str = r#"From a yes/no research question, reply with JSON, in English:
- "factor": what acts or is compared, in a few words, as the question says it.
- "outcome": what may change, in a few words.
- "yes": the sentence a YES answer states: the given one, in English."#;

pub async fn tema(ia: &Ia, caso: &Caso<'_>) -> Tema {
    if !caso.si_no {
        return Tema::default();
    }
    let forma = json!({"type": "object", "properties": {"factor": {"type": "string"}, "outcome": {"type": "string"}, "yes": {"type": "string"}}, "required": ["factor", "outcome", "yes"]});
    let v = ia.json_con_forma(TEMA, &format!("Question: {}\nStatement: {}", caso.pregunta, caso.afirmacion), 200, forma).await.unwrap_or_default();
    let t = |k: &str, sino: &str| v[k].as_str().map(str::trim).filter(|x| !x.is_empty()).unwrap_or(sino).to_string();
    Tema { factor: t("factor", caso.pregunta), resultado: t("outcome", caso.pregunta), si: t("yes", caso.afirmacion) }
}

const RESULTADO: &str = r#"You read ONE study and extract its own result about FACTOR and OUTCOME. Use only the text. Reply with JSON:
1. "factor": what this study itself changed, gave or compared (short).
2. "outcomes": what it measured (short).
3. "sentences": the numbers of the sentences that report its results about the FACTOR and the OUTCOME (1 to 4 numbers; empty if there are none). Aims, background and recommendations are not results.
4. "result": one or two sentences that say exactly what it found about the FACTOR and the OUTCOME: the direction (more, less, no difference) for each group, measure or model if they differ, and what happened after adjusting. If it does not report that, say what it reports instead."#;

const POSTURA: &str = r#"You classify what a study found with respect to a STATEMENT. Reply with JSON {"class": …}:
- "supports": the result goes in the direction of the statement. A smaller secondary result that is null does not change this.
- "against": no effect, no association, no significant difference, or the opposite direction.
- "mixed": the main results differ: true for some groups, measures, doses or models and not for others, or it disappears after adjusting.
- "unrelated": the study did not test the factor or did not measure the outcome of the statement, or the result is not given.

Examples for the statement "Exercise reduces falls in older adults":
- "Falls were 23% lower in the exercise group" → supports
- "There was no difference in falls between the exercise and control groups" → against
- "Falls fell in women but not in men" → mixed
- "Exercise improved leg strength; falls were not measured" → unrelated
- "Vitamin D reduced falls" → unrelated"#;

const COMPRUEBA: &str = "You check one thing about the result of ONE study. Use only the text. Answer with JSON.";
/// Un «apoya» se queda en mixto si a las dos contesta que sí con claridad: solo, el modelo casi nunca dice «mixto».
const PARTIDO: [&str; 2] = [
    "Is the effect of the factor on the outcome PRESENT in some groups, measures, doses, conditions or models and ABSENT or REVERSED in others (or does it disappear after adjusting)? Ignore other factors and other outcomes. Answer yes or no.",
    "Is there a main result about this factor and this outcome for which the statement does NOT hold? Ignore other factors and other outcomes. Answer yes or no.",
];
/// Ventaja del «sí» (logaritmo de la razón) para darlo por claro: ajustada con los 42 pares de ajuste de `eval/abierta.json`.
const CLARO: f64 = 0.5;

async fn partido(ia: &Ia, tema: &Tema, titulo: &str, resultado: &str) -> Result<bool, String> {
    for q in PARTIDO {
        let u = format!("STATEMENT: {}\nFACTOR: {}\nOUTCOME: {}\n\nTITLE: {titulo}\n{resultado}\n\n{q}", tema.si, tema.factor, tema.resultado);
        // sin probabilidades (otros servicios) no se corrige nada
        if ia.elegir(COMPRUEBA, &u, "answer", &["yes", "no"]).await?.1.is_none_or(|v| v < CLARO) {
            return Ok(false);
        }
    }
    Ok(true)
}

const ABIERTA: &str = r#"You read ONE study. Use only its numbered sentences. Reply with JSON:
1. "sentences": the numbers of the sentences where the study reports results that answer the QUESTION (1 to 4 numbers; empty if there are none). Aims, background and recommendations are not results.
2. "result": one sentence that says what it found about the QUESTION, or what it reports instead."#;

/// Letras que se le dan a leer: un resumen entero, o los párrafos elegidos del texto abierto.
const LETRAS: usize = 4500;

/// Con una pregunta de sí o no, qué encontró el estudio: apoya, no apoya, mixto o no responde. Con las demás, si responde.
pub async fn leer(ia: &Ia, caso: &Caso<'_>, tema: &Tema, titulo: &str, texto: &str, tipo: &str) -> Result<Lectura, String> {
    let (diseno, revision) = diseno(titulo, texto, tipo);
    let l = Lectura { diseno, revision, muestra: muestra(texto, revision), postura: "no_responde".into(), ..Default::default() };
    let mut letras = 0;
    let frases: Vec<String> = crate::texto::frases(texto).into_iter().map(|f| f.trim().to_string()).filter(|f| !f.is_empty()).take_while(|f| { letras += f.len(); letras <= LETRAS }).collect();
    let numeradas: String = frases.iter().enumerate().map(|(i, f)| format!("{}. {f}\n", i + 1)).collect();
    let texto_corto = |max: usize| json!({"type": "string", "maxLength": max});
    let numeros = json!({"type": "array", "items": {"type": "integer"}, "maxItems": 4});
    let (sistema, pide, forma) = if caso.si_no {
        (RESULTADO, format!("FACTOR: {}\nOUTCOME: {}", tema.factor, tema.resultado), json!({"type": "object", "properties": {"factor": texto_corto(160), "outcomes": texto_corto(200), "sentences": numeros, "result": texto_corto(500)}, "required": ["factor", "outcomes", "sentences", "result"]}))
    } else {
        (ABIERTA, format!("QUESTION: {}", caso.pregunta), json!({"type": "object", "properties": {"sentences": numeros, "result": texto_corto(400)}, "required": ["sentences", "result"]}))
    };
    let v = ia.json_con_forma(sistema, &format!("{pide}\n\nTITLE: {titulo}\n{numeradas}"), 420, forma).await?;
    let citadas: Vec<&String> = v["sentences"].as_array().into_iter().flatten().filter_map(|n| frases.get((n.as_u64()? as usize).checked_sub(1)?)).collect();
    let Some(primera) = citadas.first() else { return Ok(l) };
    let t = |k: &str| v[k].as_str().unwrap_or("").to_string();
    let postura = if caso.si_no {
        let juntas = citadas.iter().map(|f| f.as_str()).collect::<Vec<_>>().join(" ");
        let resultado = format!("SENTENCES OF THE STUDY: {juntas}\nRESULT: {}", t("result"));
        let u = format!("STATEMENT: {}\n\nTITLE: {titulo}\nTHE STUDY TESTED: {}\nIT MEASURED: {}\n{resultado}", tema.si, t("factor"), t("outcomes"));
        match ia.elegir(POSTURA, &u, "class", &["supports", "against", "mixed", "unrelated"]).await?.0.as_str() {
            "supports" if partido(ia, tema, titulo, &resultado).await? => "mixto",
            "supports" => "apoya",
            "against" => "no_apoya",
            "mixed" => "mixto",
            _ => "no_responde",
        }
    } else {
        "responde"
    };
    if postura == "no_responde" {
        return Ok(l);
    }
    Ok(Lectura { postura: postura.into(), frase: primera.to_string(), ..l })
}

#[cfg(test)]
mod pruebas {
    use super::*;

    #[test]
    fn el_diseno_sale_de_las_palabras_del_texto() {
        let d = |t: &str, x: &str| diseno(t, x, "article");
        assert_eq!(d("Loneliness and death: a systematic review and meta-analysis", ""), ("Metaanálisis".into(), true));
        assert_eq!(d("Loneliness and death", "Previous meta-analyses disagree. In this randomized controlled trial, 60 adults…"), ("Ensayo aleatorizado".into(), false));
        assert_eq!(d("Loneliness and death", "We conducted a systematic review. Twelve studies were included."), ("Revisión sistemática".into(), true));
        assert_eq!(d("Soledad", "Estudio transversal con 300 adultos."), ("Transversal".into(), false));
        assert_eq!(d("Soledad", "Se habló de la soledad."), (String::new(), false));
        assert_eq!(diseno("On loneliness", "Many things.", "review"), ("Revisión narrativa".into(), true));
    }

    #[test]
    fn la_muestra_es_la_que_esta_escrita() {
        assert_eq!(muestra("We followed 1,204 older women (mean age 71 years) for 10 years; 300 women died in 2015.", false), "1,204 older women");
        assert_eq!(muestra("Forty nurses took part (N = 40). Adults aged 65 years and over.", false), "N = 40");
        assert_eq!(muestra("Se estudió a 1 350 adultos mayores de 12 ciudades.", false), "1 350 adultos");
        assert_eq!(muestra("Twelve databases; 35 studies with 77,000 participants were included.", true), "35 studies");
        assert_eq!(muestra("Twelve participants were recruited and six completed it.", false), "Twelve participants");
        assert_eq!(muestra("Participaron treinta y dos mujeres mayores.", false), "treinta y dos mujeres");
        assert_eq!(muestra("Between 2010 and 2015 people changed; 45% of adults, 65-year-old adults.", false), "");
    }
}
