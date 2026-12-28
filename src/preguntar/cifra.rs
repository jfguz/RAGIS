//! ¿Es esa la cifra que se pide? Un artículo da la misma medida varias veces (con otro ajuste, en otro grupo, sin los que
//! ya estaban enfermos), y una respuesta puede ser cierta y no contestar: el juez la avala porque el pasaje la dice. Aquí
//! se vuelve a mirar qué pone como condición la pregunta y qué frase del artículo da el dato justo en esas condiciones.
use super::{ajena, dato, sin_citas, Apoyo, Frase};
use crate::ia::{Ia, SIN_FORMATO};
use crate::juez::{self, Pieza, Veredicto};
use crate::texto;
use regex::Regex;
use serde_json::json;
use std::sync::OnceLock;

const FRASES: usize = 14;

// Los campos van en orden alfabético porque el modelo los rellena en ese orden.
const CUAL: &str = "Una PREGUNTA pide un dato, y las FRASES de un artículo dan cifras parecidas en condiciones distintas: con otro ajuste, en otro grupo, en otro momento, sin algunas personas. Di cuál es la que se pide.
- a_condiciones: las condiciones que pone la PREGUNTA, y ninguna más, en menos de diez palabras.
- b_frase: el número de la frase que da el dato justo en esas condiciones. Si una frase añade otra condición que la PREGUNTA no dice, no es esa. 0 si ninguna lo da.
- c_cifra: la cifra que se pide, copiada de esa frase tal como está, sin el intervalo ni la p. Vacío si b_frase es 0.";

const DUELO: &str = "Una PREGUNTA pide un dato. La oración A y la oración B dan cifras parecidas, obtenidas en condiciones distintas. Lo que va entre paréntesis es lo que el artículo dice justo antes.
- a_pide: las condiciones que pone la PREGUNTA (ajuste, grupo, momento, medida).
- b_a: en qué condiciones se obtuvo la cifra de A.
- c_b: en qué condiciones se obtuvo la cifra de B.
- d_mejor: «A» o «B», la que cumple las condiciones de la PREGUNTA sin añadir otras. «ninguna» si no se puede saber.";

const DECIR: &str = "Contesta a la PREGUNTA en una sola oración, en IDIOMA, solo con lo que dice la FRASE. Da la cifra CUAL, con su intervalo o su p si la FRASE los trae, y en qué condiciones se obtuvo. No añadas nada que no esté en la FRASE.";

/// Cifras que miden algo: con decimales o porcentajes, no años ni números de tabla.
pub(super) fn medidas(t: &str) -> Vec<juez::Cifra> {
    juez::cifras(t, false).into_iter().filter(|c| c.es_medida()).collect()
}

/// Lo que puede confundirse con la respuesta: sin las p («p < 0,001») ni el nivel del intervalo («IC 95 %»).
fn datos(t: &str) -> Vec<juez::Cifra> {
    static RE: OnceLock<Regex> = OnceLock::new();
    let re = RE.get_or_init(|| Regex::new(r"(?i)\bps?\s*(?:<|>|=|≤|≥|de|of)\s*0?[.,]\d+|\b\d{2}(?:[.,]\d)?\s*%[\s-]*(?:bootstrap\s*)?(?:CI|IC|CrI|confidence|de confianza)\b|\b(?:CI|IC|confian[zç]a|confidence(?:\s+(?:interval|level))?)\s*(?:de[l]?\s*|do\s*|of\s*|at\s*|al\s*)?\d{2}(?:[.,]\d)?\s*%").expect("patrón"));
    medidas(&re.replace_all(t, " "))
}

/// ¿Se pide una cifra? En «¿cuál fue la trayectoria más frecuente?» se pide cuál, y otro porcentaje no la mejora.
fn pide_una_cifra(pregunta: &str) -> bool {
    static RE: OnceLock<Regex> = OnceLock::new();
    let otras = RE.get_or_init(|| Regex::new(r"\b(rmsea|srmr|cfi|tli|agfi|gfi|chi|valor|value|coefic\w+|coeffic\w+|puntua\w+|puntaje|pontua\w+|scores?|tamano|size|cohen|beta|tasa|taxa|rate|riesgo|risk|risco|cuant[oa]|quant[oa]|how (much|old|long)|varianza|variance|variancia|razon|ratio|razao|cifra|figure|indice|index|carga|loading|efecto|effect|efeito)\b").expect("patrón"));
    dato::clase_de_cifra(pregunta).is_some() || otras.is_match(&texto::normalizar(pregunta))
}

struct Candidata {
    orden: usize,
    fuente: usize,
    texto: String,
    /// La oración anterior, para entender «este valor», «tras incluirlas»…
    previa: String,
}

impl Candidata {
    fn con_contexto(&self) -> String {
        if self.previa.is_empty() { self.texto.clone() } else { format!("({}) {}", self.previa, self.texto) }
    }
}

/// Las frases con cifras de los pasajes de las obras citadas, las más cercanas a la pregunta.
fn candidatas(pregunta: &str, citadas: &[usize], fuentes: &[Pieza<'_>]) -> Vec<Candidata> {
    let obras: Vec<&str> = citadas.iter().map(|&c| fuentes[c - 1].de).collect();
    let raices = |t: &str| -> std::collections::HashSet<String> { texto::terminos(t).iter().map(|x| x.chars().take(5).collect()).collect() };
    let suyas = raices(pregunta);
    let mut vistas = std::collections::HashSet::new();
    let mut v: Vec<(usize, Candidata)> = vec![];
    for (i, p) in fuentes.iter().enumerate() {
        // sin saber de qué obra es cada pasaje, solo se miran los citados
        if !citadas.contains(&(i + 1)) && (p.de.is_empty() || !obras.contains(&p.de)) {
            continue;
        }
        let mut previa = String::new();
        for f in juez::frases_de(p.texto) {
            let antes = std::mem::replace(&mut previa, f.clone());
            if !f.contains(" | ") && !f.contains("|---") && !datos(&f).is_empty() && vistas.insert(texto::normalizar(&f)) {
                let r = raices(&f);
                v.push((suyas.iter().filter(|x| r.contains(*x)).count() + 2 * usize::from(citadas.contains(&(i + 1))), Candidata { orden: v.len(), fuente: i + 1, texto: f, previa: antes }));
            }
        }
    }
    v.sort_by_key(|x| std::cmp::Reverse(x.0));
    v.truncate(FRASES);
    // y se leen en el orden del artículo: «este valor bajó a…» solo se entiende detrás de la anterior
    v.sort_by_key(|x| x.1.orden);
    v.into_iter().map(|x| x.1).collect()
}

/// A veces el modelo repite la frase y la pregunta antes de contestar: se queda la línea que está en el idioma de quien
/// pregunta y da la cifra. Vacío si ninguna.
fn una_sola(escrito: &str, idioma: &str, cifra: &juez::Cifra) -> String {
    escrito
        .lines()
        .map(|l| l.split_once(": ").filter(|(a, _)| !a.contains(' ') && a.chars().all(char::is_uppercase)).map_or(l, |(_, b)| b).trim().trim_end_matches('.'))
        .find(|l| l.chars().count() >= 15 && super::idioma(l) == idioma && medidas(l).iter().any(|c| c.igual(cifra)))
        .unwrap_or("")
        .to_string()
}

/// ¿Gana la candidata a la frase que usó la respuesta, se pongan en el orden que se pongan? Un modelo pequeño tiende a
/// quedarse con la primera: si al darles la vuelta cambia de opinión, no se toca nada.
async fn gana(ia: &Ia, pregunta: &str, nueva: &Candidata, usada: &Candidata) -> Result<bool, String> {
    let forma = json!({"type": "object", "required": ["a_pide", "b_a", "c_b", "d_mejor"], "properties": {"a_pide": {"type": "string"}, "b_a": {"type": "string"}, "c_b": {"type": "string"}, "d_mejor": {"type": "string", "enum": ["A", "B", "ninguna"]}}});
    for (a, b, esperada) in [(nueva, usada, "A"), (usada, nueva, "B")] {
        let r = match ia.json_con_forma(DUELO, &format!("PREGUNTA: {pregunta}\n\nA: {}\n\nB: {}", a.con_contexto(), b.con_contexto()), 260, forma.clone()).await {
            Err(e) if e == SIN_FORMATO => return Ok(false),
            r => r?,
        };
        if r["d_mejor"] != esperada {
            return Ok(false);
        }
    }
    Ok(true)
}

/// ¿Va la candidata más de lo que se pregunta que la frase usada, cada una con la oración de antes? El duelo solo no basta: cambió un RMSEA
/// bueno por el de otro modelo del mismo artículo. De seis cambios que había hecho, esto deja los tres buenos y frena dos
/// de los tres malos.
async fn mas_cercana(ia: &Ia, pregunta: &str, nueva: &Candidata, usada: &Candidata) -> bool {
    let v = ia.vectores(&[pregunta.to_string(), nueva.con_contexto(), usada.con_contexto()]).await.unwrap_or_default();
    let [q, a, b] = &v[..] else { return false };
    let cos = |x: &[f32], y: &[f32]| {
        let punto = |x: &[f32], y: &[f32]| x.iter().zip(y).map(|(i, j)| i * j).sum::<f32>();
        punto(x, y) / (punto(x, x) * punto(y, y)).sqrt().max(f32::EPSILON)
    };
    cos(q, a) > cos(q, b)
}

/// Si la respuesta da una cifra que no es la que se pide, la cambia por la que sí lo es (comprobada) o lo advierte.
/// Devuelve la posición de la frase tocada.
pub async fn la_que_se_pide(ia: &Ia, pregunta: &str, idioma: &str, frases: &mut [Frase], fuentes: &[Pieza<'_>]) -> Result<Option<usize>, String> {
    if !pide_una_cifra(pregunta) {
        return Ok(None);
    }
    let da = |f: &Frase| !f.quitada && !f.citas.is_empty() && f.citas.iter().all(|&c| (1..=fuentes.len()).contains(&c)) && !medidas(&sin_citas(&f.texto)).is_empty();
    let Some(i) = frases.iter().position(da) else { return Ok(None) };
    let mut citadas: Vec<usize> = frases.iter().filter(|f| da(f)).flat_map(|f| f.citas.clone()).collect();
    citadas.sort_unstable();
    citadas.dedup();
    let todas = candidatas(pregunta, &citadas, fuentes);
    // la fiabilidad de una validación anterior no es la de este estudio, aunque la frase se parezca más a la pregunta
    let valen = ajena::pide_lo_de_otros(pregunta) || ajena::vale_la_de_otros(pregunta);
    let ajena = |c: &Candidata| !valen && ajena::es_ajena(&c.texto, "");
    let propias: Vec<&Candidata> = todas.iter().filter(|c| !ajena(c)).collect();
    let v = if propias.is_empty() { todas.iter().collect() } else { propias };
    // la frase de la que salió la respuesta es la que comparte sus cifras; si ninguna otra da un dato, no hay con qué confundirse
    let suyas = datos(&sin_citas(&frases[i].texto));
    let comunes = |c: &Candidata| datos(&c.texto).iter().filter(|x| suyas.iter().any(|s| s.igual(x))).count();
    if v.iter().all(|c| comunes(c) > 0) && frases.iter().all(|f| f.antes.is_none()) {
        return Ok(None);
    }
    let forma = json!({"type": "object", "required": ["a_condiciones", "b_frase", "c_cifra"], "properties": {"a_condiciones": {"type": "string"}, "b_frase": {"type": "integer", "minimum": 0, "maximum": v.len()}, "c_cifra": {"type": "string"}}});
    let lista: Vec<String> = v.iter().enumerate().map(|(k, c)| format!("[{}] {}", k + 1, c.texto)).collect();
    let r = match ia.json_con_forma(CUAL, &format!("PREGUNTA: {pregunta}\n\nFRASES:\n{}", lista.join("\n")), 160, forma).await {
        Err(e) if e == SIN_FORMATO => return Ok(None),
        r => r?,
    };
    let Some(elegida) = r["b_frase"].as_u64().and_then(|n| v.get((n as usize).checked_sub(1)?)) else { return Ok(None) };
    let Some(cifra) = medidas(r["c_cifra"].as_str().unwrap_or("")).into_iter().next() else { return Ok(None) };
    // la cifra tiene que estar en la frase que señala, y faltar en toda la respuesta
    if !medidas(&elegida.texto).iter().any(|c| c.igual(&cifra)) || frases.iter().filter(|f| !f.quitada).any(|f| medidas(&f.texto).iter().any(|c| c.igual(&cifra))) {
        return Ok(None);
    }
    // la respuesta la daba bien y la corrección la cambió por otra: con la frase delante, el juez decide si vuelve
    if let Some(f) = frases.iter_mut().find(|f| f.antes.as_ref().is_some_and(|a| medidas(&sin_citas(a)).iter().any(|c| c.igual(&cifra)))) {
        let original = f.antes.clone().unwrap_or_default();
        let sola = Pieza { de: fuentes[elegida.fuente - 1].de, texto: &elegida.texto };
        let j = juez::con_apoyo(ia, sin_citas(&original).trim().trim_end_matches('.'), &[sola], 0, elegida.texto.clone()).await?;
        if j.veredicto == Veredicto::Respalda {
            (f.texto, f.antes, f.estado, f.motivo) = (original, None, j.veredicto.id().into(), String::new());
            f.apoyo = Some(Apoyo { fuente: elegida.fuente, texto: elegida.texto.clone() });
        }
        return Ok(None);
    }
    // si la frase usada es la misma que señala, o no se sabe cuál es, se deja como está
    let Some(usada) = todas.iter().filter(|c| comunes(c) > 0).max_by_key(|c| comunes(c)) else { return Ok(None) };
    // un alfa no se cambia por un RMSEA, ni el odds ratio de una tabla por un porcentaje del texto
    let otra_medida = dato::clase_de_cifra(pregunta).is_some_and(|re| !re.is_match(&elegida.texto));
    if comunes(elegida) > 0 || otra_medida || !ajena(usada) && !(mas_cercana(ia, pregunta, elegida, usada).await && gana(ia, pregunta, elegida, usada).await?) {
        return Ok(None);
    }
    let nombre = match idioma { "en" => "inglés (English)", "pt" => "portugués", _ => "español" };
    let forma = json!({"type": "object", "required": ["frase"], "properties": {"frase": {"type": "string"}}});
    let d = ia.json_con_forma(&DECIR.replace("IDIOMA", nombre).replace("CUAL", &cifra.escrita), &format!("PREGUNTA: {pregunta}\nFRASE: {}\n\nEscribe la oración en {nombre}.", elegida.texto), 200, forma).await;
    let nueva = match d {
        Err(e) if e == SIN_FORMATO => String::new(),
        d => una_sola(&sin_citas(d?["frase"].as_str().unwrap_or("")), idioma, &cifra),
    };
    let vale = !nueva.is_empty() && juez::con_apoyo(ia, &nueva, &[fuentes[elegida.fuente - 1]], 0, elegida.texto.clone()).await?.veredicto == Veredicto::Respalda;
    let f = &mut frases[i];
    f.antes = Some(std::mem::take(&mut f.texto));
    // si no la supo decir en su idioma o no se confirmó, habla el artículo
    f.texto = if vale { format!("{nueva} [{}].", elegida.fuente) } else { literal(idioma, elegida) };
    (f.citas, f.estado, f.motivo) = (vec![elegida.fuente], Veredicto::Respalda.id().into(), String::new());
    f.apoyo = Some(Apoyo { fuente: elegida.fuente, texto: elegida.texto.clone() });
    // lo que seguía hablando de la cifra de antes («este valor tiene un intervalo de…») ya no viene a cuento
    let nuevas = medidas(&elegida.texto);
    let ajena = |t: &str| { let v = medidas(&sin_citas(t)); !v.is_empty() && !v.iter().any(|c| nuevas.iter().any(|n| n.igual(c))) };
    for g in frases.iter_mut().skip(i + 1).filter(|g| g.citas.iter().any(|c| citadas.contains(c)) && ajena(&g.texto)) {
        g.quitada = true;
    }
    Ok(Some(i))
}

/// «El artículo lo dice así: «…» [5].»
fn literal(idioma: &str, c: &Candidata) -> String {
    al_pie(idioma, c.texto.trim().trim_end_matches('.'), c.fuente)
}

pub(super) fn al_pie(idioma: &str, t: &str, n: usize) -> String {
    match idioma {
        "en" => format!("The article puts it this way: “{t}” [{n}]."),
        "pt" => format!("O artigo diz assim: «{t}» [{n}]."),
        _ => format!("El artículo lo dice así: «{t}» [{n}]."),
    }
}

#[cfg(test)]
mod pruebas {
    use super::*;

    #[test]
    fn la_p_y_el_nivel_del_intervalo_no_son_datos() {
        let v = |t: &str| datos(t).iter().map(|c| c.escrita.clone()).collect::<Vec<_>>();
        assert!(v("was significant (all p < 0.001)").is_empty());
        assert!(v("significativo (p > 0,05), con IC 95 %").is_empty());
        assert_eq!(v("HR = 0.81, 95% CI 0.70–0.92, p = .003"), ["0.81", "0.70", "0.92"]);
        // el nivel del intervalo no es una cifra en común entre dos frases
        assert_eq!(v("fue de 3.38 con un intervalo de confianza del 95% entre 1.88 y 6.07"), ["3.38", "1.88", "6.07"]);
        assert_eq!(v("was 2.59, with a confidence interval of 95% from 1.43 to 4.68"), ["2.59", "1.43", "4.68"]);
        assert_eq!(v("explicaba el 59,9% de la varianza").len(), 1);
    }

    #[test]
    fn solo_se_cambia_si_se_pide_una_cifra() {
        for q in ["¿Qué valor de RMSEA tuvo el análisis factorial?", "¿Cuál es el hazard ratio de mortalidad tras ajustar?", "¿Qué porcentaje mejoró?", "How does the mortality hazard ratio change?", "¿Qué alfa de Cronbach tuvo la escala?"] {
            assert!(pide_una_cifra(q), "{q}");
        }
        for q in ["¿Cuál fue la trayectoria de ideación suicida más frecuente en las personas mayores con depresión seguidas seis años?", "¿Qué escala se usó para medir el sentido de vida?", "¿En qué país se hizo el estudio?"] {
            assert!(!pide_una_cifra(q), "{q}");
        }
    }

    #[test]
    fn si_no_se_sabe_decir_habla_el_articulo() {
        let c = Candidata { orden: 0, fuente: 5, texto: "The hazard ratio falls to 1.77.".into(), previa: String::new() };
        assert_eq!(literal("es", &c), "El artículo lo dice así: «The hazard ratio falls to 1.77» [5].");
        assert_eq!(literal("en", &c), "The article puts it this way: “The hazard ratio falls to 1.77” [5].");
    }

    #[test]
    fn se_queda_la_oracion_que_contesta() {
        let c = medidas("1.77").remove(0);
        let t = "Once adjusting for more measures of health, the hazard ratio falls to 1.77.\n\nPREGUNTA: ¿Cuál es la razón de riesgo?\n\nORACIÓN: Tras ajustar por medidas más robustas de salud, la razón de riesgo baja a 1.77.";
        assert_eq!(una_sola(t, "es", &c), "Tras ajustar por medidas más robustas de salud, la razón de riesgo baja a 1.77");
        assert_eq!(una_sola("The hazard ratio of the group falls to 1.77.", "es", &c), "");
        assert_eq!(una_sola("La razón de riesgo del grupo baja a 1.20.", "es", &c), "");
    }

    #[test]
    fn se_miran_las_frases_con_cifras_de_la_misma_obra() {
        let p = |de: &'static str, texto: &'static str| Pieza { de, texto };
        let f = [
            p("A", "Con las medidas habituales, la razón de riesgo fue de 2.59. Al ajustar por medidas objetivas bajó a 1.77."),
            p("B", "En otro estudio la razón de riesgo fue de 3.15 para el grupo más bajo."),
            p("A", "Al excluir a los enfermos, la razón de riesgo fue de 1.20. Participaron 5953 personas en 2006."),
        ];
        let v = candidatas("¿Cuál es la razón de riesgo tras ajustar por medidas objetivas?", &[1], &f);
        let t: Vec<&str> = v.iter().map(|c| c.texto.as_str()).collect();
        assert_eq!(t.len(), 3, "{t:?}");
        assert!(t[1].contains("1.77") && t[2].contains("1.20"), "en el orden del artículo: {t:?}");
        assert!(t.iter().all(|x| !x.contains("3.15") && !x.contains("5953")), "{t:?}");
        // sin obra, solo lo citado
        let s = [p("", "La razón fue de 1.20 en un grupo concreto."), p("", "La razón fue de 1.77 en el otro grupo.")];
        assert_eq!(candidatas("¿Cuál es la razón?", &[1], &s).len(), 1);
    }
}
