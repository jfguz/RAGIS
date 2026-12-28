//! «Compara el estudio de Fabry y el de adenomas», «los dos artículos de la Revista X»: la pregunta dice de qué estudios habla sin dar autor
//! ni año. Buscando los pasajes más parecidos a la pregunta entera salía uno de ellos, u otro que no era. Se averigua cuál es cada uno, se lee
//! cada uno por separado y se dice de cuál no se sacó nada.
use super::partes;
use crate::biblioteca::{self, Documento};
use crate::estado::App;
use crate::ia::Ia;
use crate::preguntar;
use crate::texto::normalizar;
use crate::util::{externo, log, Res};
use regex::Regex;
use serde_json::json;
use std::sync::{Arc, OnceLock};

const MAXIMO: usize = 6;
/// Cuánto más se parece a la descripción el primero que el segundo. Con menos, «los estudios sobre el propósito» serían uno cualquiera.
const VENTAJA: f32 = 0.05;
/// Entre cuántos se elige por el título cuando no hay uno claro.
const CANDIDATOS: usize = 10;

pub struct Nombrados {
    pub documentos: Vec<i64>,
    /// La pregunta, escrita para uno solo.
    pub a_cada_uno: String,
}

impl Nombrados {
    /// ¿Se pregunta qué encontró? Entonces se lee primero su resumen: la introducción cuenta lo que hallaron otros.
    pub fn por_hallazgos(&self) -> bool {
        static RE: OnceLock<Regex> = OnceLock::new();
        RE.get_or_init(|| Regex::new(r"\b(encontr\w+|hall\w+|resultados?|conclu\w+|efectos?|papel|found|find(ings?)?|results?|conclu\w+|effects?|role|achados?|resultou)\b").unwrap()).is_match(&normalizar(&self.a_cada_uno))
    }
}

/// ¿Habla de dos estudios concretos o más, dichos por su tema? No decide: solo evita preguntarlo siempre.
fn puede_nombrarlos(pregunta: &str) -> bool {
    static RE: OnceLock<[Regex; 3]> = OnceLock::new();
    const COSA: &str = "(estudi?os?|articulos?|trabajos?|ensayos?|escalas?|cuestionarios?|instrumentos?|versi(on|ones)|metaanalisis|investigacion(es)?|studies|study|papers?|articles?|trials?|scales?|reviews?|artigos?|ensaios?)";
    let re = RE.get_or_init(|| {
        [
            format!(r"\b(los|las|estos|estas|ambos|the|these|both|os|as) ((dos|tres|cuatro|cinco|two|three|four|five|dois|tres) )?{COSA}\b.*\b(y|e|and)\b"),
            format!(r"\b(el|la|the|o|a) {COSA}\b.*\b(y|e|con|and|with) (el|la|the|o|a)( (one|study|paper|trial|estudio|articulo|estudo))? (del?|sobre|que|en|con|on|of|about|in|with|do|da)\b"),
            r"\b(los|the|os) (dos|tres|cuatro|two|three|four|dois) (articulos|estudios|articles|papers|studies|artigos|estudos)\b".to_string(),
        ]
        .map(|r| Regex::new(&r).expect("patrón"))
    });
    let p = normalizar(pregunta);
    re.iter().any(|r| r.is_match(&p))
}

const CUALES: &str = "La PREGUNTA habla de varios estudios concretos sin decir sus autores. Responde en JSON:
«a_estudios»: cómo describe a cada uno, uno por uno y completo, con las palabras de la PREGUNTA. «los estudios sobre sueño y sobre asma» son dos: «estudio sobre sueño» y «estudio sobre asma».
«b_a_cada_uno»: todo lo que quiere saber, escrito como una pregunta que se le pueda hacer a un solo estudio, sin nombrar ninguno, sin pedir comparar y en el idioma de la PREGUNTA. Si quiere saber dos cosas, van las dos.
Si pide buscar estudios («¿qué estudios hay…?») o habla de un tema en general («los estudios sobre la ansiedad y el sueño dicen…»), «a_estudios» queda vacío.
Ejemplos:
PREGUNTA: ¿Qué limitaciones reconocen los estudios sobre asma infantil y sobre fractura de cadera? → {\"a_estudios\":[\"estudio sobre asma infantil\",\"estudio sobre fractura de cadera\"],\"b_a_cada_uno\":\"¿Qué limitaciones reconoce el estudio?\"}
PREGUNTA: Compara los tamaños de muestra y el alfa de las escalas adaptadas al griego y al danés. → {\"a_estudios\":[\"escala adaptada al griego\",\"escala adaptada al danés\"],\"b_a_cada_uno\":\"¿Qué tamaño de muestra y qué alfa tuvo la escala?\"}
PREGUNTA: Sobre café y sueño, ¿en qué se contradicen el estudio de turnos y el de ancianos? → {\"a_estudios\":[\"estudio de turnos\",\"estudio de ancianos\"],\"b_a_cada_uno\":\"¿Qué encontró el estudio sobre el café y el sueño?\"}
PREGUNTA: Los tres artículos de esa revista, ¿a quién estudian y qué concluye cada uno? → {\"a_estudios\":[],\"b_a_cada_uno\":\"¿A quién estudia y qué concluye el artículo?\"}
PREGUNTA: Do the trial on yoga and the one on tai chi differ in dropout? → {\"a_estudios\":[\"trial on yoga\",\"trial on tai chi\"],\"b_a_cada_uno\":\"What was the dropout in the study?\"}";

/// Los que nombra, si se sabe sin duda cuáles son. `documentos`: a cuáles se limita la pregunta (vacío: todos).
pub async fn buscar(app: &Arc<App>, ia: &Ia, pregunta: &str, documentos: &[i64]) -> Res<Option<Nombrados>> {
    if !puede_nombrarlos(pregunta) || preguntar::tema::firmas(pregunta).len() > 1 {
        return Ok(None);
    }
    let docs: Vec<Documento> = app.bd(|c| Ok(biblioteca::listar(c, &Default::default())?)).await?;
    let docs: Vec<&Documento> = docs.iter().filter(|d| documentos.is_empty() || documentos.contains(&d.id)).collect();
    let forma = json!({"type": "object", "required": ["a_estudios", "b_a_cada_uno"], "properties": {"a_estudios": {"type": "array", "maxItems": MAXIMO, "items": {"type": "string"}}, "b_a_cada_uno": {"type": "string"}}});
    let r = ia.json_con_forma(CUALES, &format!("PREGUNTA: {pregunta}"), 260, forma).await.map_err(externo)?;
    let a_cada_uno = r["b_a_cada_uno"].as_str().unwrap_or("").trim().to_string();
    log("INFO", &format!("Nombrados: {r}"));
    // si la escribe en otro idioma, o casi vacía, no se puede usar
    if a_cada_uno.chars().count() < 12 || preguntar::idioma(&a_cada_uno) != preguntar::idioma(pregunta) {
        return Ok(None);
    }
    // «los dos artículos de la Revista Médica de X»: los de esa revista
    let p = normalizar(pregunta);
    let suyos: Vec<i64> = docs.iter().filter(|d| { let r = normalizar(&d.revista); r.split_whitespace().count() >= 3 && p.contains(&r) }).map(|d| d.id).collect();
    if (2..=MAXIMO).contains(&suyos.len()) {
        return Ok(Some(Nombrados { documentos: suyos, a_cada_uno }));
    }
    // «¿en qué se contradicen el de X y el de Z?» no se le puede preguntar a uno solo: a cada uno, qué encontró
    let a_cada_uno = if pide_comparar(&a_cada_uno) { que_encontro(pregunta) } else { a_cada_uno };
    let nombres: Vec<&str> = r["a_estudios"].as_array().into_iter().flatten().filter_map(|x| x.as_str()).map(str::trim).filter(|x| sale_de(x, &p)).collect();
    if nombres.len() < 2 {
        return Ok(None);
    }
    let a_cada_uno = sin_su_tema(&a_cada_uno, &nombres);
    let mut cuales: Vec<i64> = vec![];
    for n in nombres {
        let v = partes::por_articulo(app, n, documentos.to_vec()).await?;
        let v: Vec<(i64, f32)> = v.into_iter().map(|a| (a.doc_id, a.parecido)).filter(|a| !cuales.contains(&a.0)).take(CANDIDATOS).collect();
        let suyo = match v.as_slice() {
            [] => None,
            [a] => Some(a.0),
            [a, b, ..] if a.1 - b.1 >= VENTAJA => Some(a.0),
            // «la escala adaptada al cingalés» se llama «Sinhala version»: el parecido no lo sabe; quien lee los títulos, sí
            _ => por_su_titulo(ia, pregunta, n, &v.iter().filter_map(|a| docs.iter().find(|d| d.id == a.0).copied()).collect::<Vec<_>>()).await.map_err(externo)?,
        };
        log("INFO", &format!("Nombrados: «{n}» → {suyo:?} de {:?}", v.iter().take(3).collect::<Vec<_>>()));
        let Some(suyo) = suyo else { return Ok(None) };
        cuales.push(suyo);
    }
    Ok(Some(Nombrados { documentos: cuales, a_cada_uno }))
}

fn pide_comparar(a_cada_uno: &str) -> bool {
    let p = normalizar(a_cada_uno);
    ["contradi", "diferenci", "coincid", "compar", " differ", "disagree", " agree", "discrep", "concorda", "diferem"].iter().any(|x| p.contains(x))
}

/// Lo que se le pregunta a cada uno cuando la pregunta entera es una comparación. «Sobre X, ¿en qué…?» dice de qué.
fn que_encontro(pregunta: &str) -> String {
    static RE: OnceLock<Regex> = OnceLock::new();
    let re = RE.get_or_init(|| Regex::new(r"(?i)^\s*(?:sobre|acerca de|en cuanto a|respecto a|about|on|regarding|as for)\s+([^,?¿]{3,120}),").expect("patrón"));
    let tema = re.captures(pregunta).map(|c| c[1].trim().to_string());
    match (preguntar::idioma(pregunta), tema) {
        ("en", Some(t)) => format!("What did the study find about {t}, and what does it conclude?"),
        ("en", None) => "What did the study find, and what does it conclude?".into(),
        ("pt", Some(t)) => format!("O que o estudo encontrou sobre {t} e o que conclui?"),
        ("pt", None) => "O que o estudo encontrou e o que conclui?".into(),
        (_, Some(t)) => format!("¿Qué encontró el estudio sobre {t} y qué concluye?"),
        _ => "¿Qué encontró el estudio y qué concluye?".into(),
    }
}

const CUAL_ES: &str = "La PREGUNTA habla de un ESTUDIO y lo describe con sus palabras, quizá en otro idioma que el del título. ¿Cuál de la LISTA es? Responde con su número, o «ninguno» si ninguno encaja o encajan varios por igual.";

/// Cuál de los candidatos es el que la pregunta describe, leyendo sus títulos y cómo empiezan sus resúmenes.
async fn por_su_titulo(ia: &Ia, pregunta: &str, cual: &str, v: &[&Documento]) -> Result<Option<i64>, String> {
    let lista: Vec<String> = v.iter().enumerate().map(|(i, d)| format!("{}. {} — {}", i + 1, d.titulo.chars().take(200).collect::<String>(), d.resumen.chars().take(160).collect::<String>())).collect();
    let numeros: Vec<String> = (1..=v.len()).map(|i| i.to_string()).collect();
    let opciones: Vec<&str> = numeros.iter().map(String::as_str).chain(["ninguno"]).collect();
    let (dice, _) = ia.elegir(CUAL_ES, &format!("PREGUNTA: {pregunta}\nESTUDIO: {cual}\nLISTA:\n{}", lista.join("\n")), "numero", &opciones).await?;
    Ok(dice.parse::<usize>().ok().and_then(|i| Some(v.get(i.checked_sub(1)?)?.id)))
}

/// «¿Qué limitaciones reconoce el estudio sobre asma?» → «¿Qué limitaciones reconoce el estudio?»: al otro no se le pregunta por el asma.
fn sin_su_tema(a_cada_uno: &str, nombres: &[&str]) -> String {
    let mut t = a_cada_uno.to_string();
    for n in nombres {
        let cosa = n.split_whitespace().next().unwrap_or("");
        if let Ok(re) = Regex::new(&format!("(?i){}", regex::escape(n))) {
            t = re.replace_all(&t, cosa).into_owned();
        }
    }
    t
}

/// ¿Está hecha la descripción con palabras de la pregunta?
fn sale_de(x: &str, pregunta: &str) -> bool {
    let v: Vec<String> = normalizar(x).split(|c: char| !c.is_alphanumeric()).filter(|w| w.len() > 3).map(|w| w.chars().take(5).collect()).collect();
    !v.is_empty() && v.iter().filter(|w| pregunta.contains(w.as_str())).count() * 3 >= v.len() * 2
}

#[cfg(test)]
mod pruebas {
    use super::*;

    #[test]
    fn cuando_puede_nombrar_estudios() {
        for si in ["¿Qué papel juega el sexo en los resultados de los estudios sobre sueño en combate, adenomas y Fabry?", "Compara lo que encontraron el estudio de adolescentes del PSID y el de universitarios españoles.", "Los dos artículos de la Revista Médica del Instituto, ¿qué población estudian?",
            "Compara los tamaños de las escalas adaptadas al cingalés, al chino y al español.", "Do the trial on yoga and the one on tai chi differ in dropout?"] {
            assert!(puede_nombrarlos(si), "{si}");
        }
        for no in ["¿Cuántos participantes tuvo el estudio de Fabry?", "¿Qué es el propósito en la vida?", "¿Qué estudios usan el PIL?", "What did the study find about sleep?"] {
            assert!(!puede_nombrarlos(no), "{no}");
        }
    }

    #[test]
    fn una_comparacion_se_pregunta_a_cada_uno() {
        assert!(pide_comparar("¿En qué se contradicen el estudio de soledad y el de la salud?") && pide_comparar("Do they differ?") && !pide_comparar("¿Qué encontró el estudio?"));
        assert_eq!(que_encontro("Sobre propósito y mortalidad, ¿en qué se contradicen el estudio de soledad y el de la salud basal?"), "¿Qué encontró el estudio sobre propósito y mortalidad y qué concluye?");
        assert_eq!(que_encontro("¿En qué se contradicen el estudio de soledad y el de la salud basal?"), "¿Qué encontró el estudio y qué concluye?");
        assert_eq!(que_encontro("How do the trial on yoga and the one on tai chi differ?"), "What did the study find, and what does it conclude?");
    }

    #[test]
    fn a_cada_uno_no_se_le_habla_de_otro() {
        let v = ["estudio sobre asma infantil", "estudio sobre cadera"];
        assert_eq!(sin_su_tema("¿Qué limitaciones reconoce el estudio sobre asma infantil?", &v), "¿Qué limitaciones reconoce el estudio?");
        assert_eq!(sin_su_tema("¿Qué limitaciones reconoce?", &v), "¿Qué limitaciones reconoce?");
    }

    #[test]
    fn la_descripcion_sale_de_la_pregunta() {
        let p = normalizar("Compara las escalas adaptadas al cingalés y al chino");
        assert!(sale_de("escala adaptada al cingalés", &p) && !sale_de("estudio de Li sobre motivación", &p));
    }
}
