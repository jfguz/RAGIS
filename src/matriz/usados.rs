//! Con qué recogió sus datos un artículo. Preguntado como un dato más, el modelo nombraba una escala y callaba las otras tres: aquí lee
//! entero el apartado del método y las apunta una a una. Cada una vale solo si su nombre está en el pasaje que dice.
use super::extraer::{de_otro_estudio, palabras, MAX_CARACTERES};
use super::Celda;
use crate::biblioteca::Pasaje;
use crate::ia::{Ia, SIN_FORMATO};
use crate::{juez, texto};
use regex::Regex;
use serde_json::{json, Value};
use std::sync::OnceLock;

const LEER: &str = "Lees el método de UN artículo científico y apuntas TODOS los instrumentos con los que ese estudio recogió sus datos: escalas, subescalas, cuestionarios, inventarios, pruebas, entrevistas, grupos focales, diarios, registros o aparatos. Una entrada por instrumento, en el orden del texto, sin repetir ninguno y sin dejar ninguno.
- instrumento: su nombre, COPIADO tal como lo escribe el artículo, con sus siglas si las lleva. Si no tiene nombre propio, las palabras del artículo que lo describen («semi-structured interviews», «three-item scale»; «the item», si mide algo con una sola pregunta).
- mide: qué mide en este estudio, en español, de 1 a 4 palabras.
- pasaje: el número del pasaje donde se describe.
- suya: la fiabilidad que obtuvo en la muestra de ESTE estudio, copiada («α = 0.89», «ω = .90»). Si no la da, o es la de otros estudios, null.
No apuntes los que el artículo solo menciona al hablar de otros estudios, ni las técnicas de análisis, ni los programas informáticos, ni las preguntas de edad, sexo o estudios.
Responde solo JSON.";

/// Lotes del método que se leen y entradas que caben en la celda.
const LOTES: usize = 3;
const MAXIMO: usize = 16;

fn habla_de_instrumentos(t: &str) -> bool {
    static RE: OnceLock<Regex> = OnceLock::new();
    RE.get_or_init(|| Regex::new(r"\b(sub)?(scales?|questionnaires?|inventor(y|ies)|tests?|checklists?|interviews?|focus groups?|instruments?|diar(y|ies)|items?|escalas?|cuestionarios?|inventarios?|pruebas?|entrevistas?|grupos? focal(es)?|instrumentos?|diarios?|questionarios?|cronbach|alfa|alpha|omega)\b").expect("patrón"))
        .is_match(&texto::normalizar(t))
}

/// Los pasajes del método que hablan de instrumentos o, si el artículo no tiene apartados señalados, los de todo el texto.
fn del_metodo(todos: &[Pasaje]) -> Vec<&Pasaje> {
    let hablan = |p: &&Pasaje| habla_de_instrumentos(&p.texto);
    let v: Vec<&Pasaje> = todos.iter().filter(|p| p.seccion == "Método").filter(hablan).collect();
    if !v.is_empty() {
        return v;
    }
    todos.iter().filter(|p| !matches!(p.seccion.as_str(), "Introducción" | "Marco teórico" | "Discusión" | "Conclusiones" | "Limitaciones" | "Tablas")).filter(hablan).collect()
}

fn lotes<'a>(v: &[&'a Pasaje]) -> Vec<Vec<&'a Pasaje>> {
    let mut lotes: Vec<Vec<&Pasaje>> = vec![vec![]];
    let mut lleva = 0;
    for p in v {
        let n = p.texto.chars().count();
        if lleva + n > MAX_CARACTERES && lleva > 0 {
            lotes.push(vec![]);
            lleva = 0;
        }
        lleva += n;
        lotes.last_mut().expect("siempre hay uno").push(p);
    }
    lotes.truncate(LOTES);
    lotes.retain(|l| !l.is_empty());
    lotes
}

#[derive(Debug, PartialEq)]
struct Usado {
    nombre: String,
    mide: String,
    fiabilidad: String,
    pagina: Option<i64>,
    cita: String,
}

fn siglas(t: &str) -> Vec<String> {
    t.split(|c: char| !(c.is_alphanumeric() || matches!(c, '-' | '–' | '‐' | '‑'))).filter(|w| w.chars().filter(|c| c.is_uppercase()).count() >= 2).map(|w| w.replace(['–', '‐', '‑'], "-").to_uppercase()).collect()
}

/// Una forma de recoger («online questionnaire») no es un instrumento cuando se sabe cuáles se pasaron por ella.
fn es_solo_la_via(nombre: &str) -> bool {
    static RE: OnceLock<Regex> = OnceLock::new();
    RE.get_or_init(|| {
        Regex::new(r"^(an? |the |una? |el |la )?((online|on line|web based|electronic|paper|self (administered|designed|reported?)|structured( telephone)?|(tele)?phone|personal|face to face) (.{0,20} )?(questionnaires?|surveys?|interviews?)|(cuestionarios?|encuestas?|entrevistas?) ((en )?linea|virtual(es)?|autoadministrad[oa]s?|telefonic[oa]s?|electronic[oa]s?|online))$")
            .expect("patrón")
    })
    .is_match(&palabras(nombre).join(" "))
}

/// ¿Nombra algo con lo que se mide? «Academic engagement» es lo medido; «POM», una parte de otra escala si el artículo la desarrolla
/// sin decir escala, cuestionario o prueba.
fn es_instrumento(nombre: &str, todos: &[Pasaje]) -> bool {
    // con lo que se informa, se valora o se calcula un estudio, no con lo que se mide a sus participantes
    static GUIAS: OnceLock<Regex> = OnceLock::new();
    if GUIAS.get_or_init(|| Regex::new(r"\b(coreq|srqr|strobe|prisma|consort|casp|equator|entreq|rob ?2|robins i|amstar|newcastle ottawa|jbi|cherries|egger|begg|anova|ancova|manova|bootstrap\w*|shapiro|kolmogorov|levene|mann whitney|kruskal|wilcoxon|chi (square|cuadrado)|fisher|spss|amos|mplus|lavaan)\b").expect("patrón")).is_match(&palabras(nombre).join(" ")) {
        return false;
    }
    if habla_de_instrumentos(nombre) {
        return true;
    }
    let s = siglas(nombre);
    let [una] = &s[..] else { return !s.is_empty() || nombre.split_whitespace().filter(|w| w.chars().next().is_some_and(char::is_uppercase)).count() >= 2 };
    if nombre.split_whitespace().count() > 1 {
        return true;
    }
    let entre = format!("({una})");
    let antes = todos.iter().find_map(|p| p.texto.find(&entre).map(|i| p.texto[..i].split_whitespace().rev().take(una.chars().filter(|c| c.is_alphabetic()).count() + 2).collect::<Vec<_>>().join(" ")));
    antes.is_none_or(|a| habla_de_instrumentos(&a))
}

/// «item Likert scale» cuando el artículo dice «7-item Likert scale».
fn con_su_numero(nombre: String, texto: &str) -> String {
    if !nombre.to_lowercase().starts_with("item") {
        return nombre;
    }
    let Some(i) = texto.find(&nombre) else { return nombre };
    match texto[..i].split_whitespace().last().filter(|w| !texto[..i].ends_with(' ') && w.ends_with(['-', '‐', '‑', '–'])) {
        Some(w) => format!("{}{nombre}", w.trim_start_matches(['(', '“', '"'])),
        None => nombre,
    }
}

/// Lo que mide cada uno, en español: el modelo suele copiarlo del artículo.
async fn en_espanol(ia: &Ia, v: &mut [Usado], leido: &str) {
    let faltan: Vec<usize> = (0..v.len()).filter(|&i| super::arreglos::sin_traducir(&format!("{} x", v[i].mide), &format!("{leido} x"))).filter(|&i| !v[i].mide.is_empty()).collect();
    if faltan.is_empty() {
        return;
    }
    let lista = faltan.iter().enumerate().map(|(n, &i)| format!("{}. {}", n + 1, v[i].mide)).collect::<Vec<_>>().join("\n");
    let forma = json!({"type": "object", "required": ["espanol"], "properties": {"espanol": {"type": "array", "minItems": faltan.len(), "maxItems": faltan.len(), "items": {"type": "string"}}}});
    let r = ia.json_con_forma("Traduces al español lo que mide cada instrumento de un estudio, en el mismo orden y sin añadir nada. Usa el término habitual en ese campo. Responde solo JSON.", &lista, 300, forma).await;
    let dichos: Vec<String> = r.ok().and_then(|r| r["espanol"].as_array().map(|a| a.iter().map(|t| t.as_str().unwrap_or("").trim().trim_end_matches('.').to_string()).collect())).unwrap_or_default();
    if dichos.len() == faltan.len() {
        for (i, t) in faltan.into_iter().zip(dichos).filter(|(_, t)| !t.is_empty() && t.chars().count() <= 80) {
            v[i].mide = t;
        }
    }
}

/// ¿Es el mismo? Por sus siglas o porque el nombre de uno está en el del otro.
fn mismo(a: &str, b: &str) -> bool {
    let (x, y) = (siglas(a), siglas(b));
    if x.iter().any(|s| y.contains(s)) {
        return true;
    }
    let (p, q) = (palabras(a).join(" "), palabras(b).join(" "));
    p.contains(&q) || q.contains(&p)
}

/// Lo que dijo el modelo, si el pasaje lo dice: el nombre (o sus siglas) y la cifra de la fiabilidad, que puede ir en el siguiente.
fn comprobado(x: &Value, leidos: &[&Pasaje], todos: &[Pasaje]) -> Option<Usado> {
    let texto_de = |k: &str| x[k].as_str().map(|s| s.split_whitespace().collect::<Vec<_>>().join(" ")).filter(|s| !["null", "none", "-", "no consta"].contains(&s.to_lowercase().as_str())).unwrap_or_default();
    let nombre = texto_de("instrumento").trim_matches(['"', '«', '»', '“', '”', '.', ' ']).to_string();
    let suyas = palabras(&nombre);
    if suyas.is_empty() || nombre.chars().count() > 160 {
        return None;
    }
    let esta = |t: &str| {
        let hay = palabras(t);
        let junto = hay.concat();
        junto.contains(&suyas.concat()) || siglas(&nombre).iter().any(|s| siglas(t).contains(s)) || (suyas.len() >= 3 && suyas.iter().filter(|w| hay.contains(w)).count() * 5 >= suyas.len() * 4)
    };
    let dijo = x["pasaje"].as_u64().and_then(|n| leidos.get((n as usize).wrapping_sub(1)));
    let p = dijo.into_iter().chain(leidos.iter()).find(|p| esta(&p.texto))?;
    let frases = juez::frases_de(&p.texto);
    // la frase que lo nombra; si solo lo menciona como de otros, no es suyo
    let cita = frases.iter().find(|f| esta(f)).cloned().unwrap_or_else(|| p.texto.chars().take(200).collect());
    if !es_instrumento(&nombre, todos) {
        return None;
    }
    let nombre = con_su_numero(nombre, &p.texto);
    let i = todos.iter().position(|y| y.id == p.id)?;
    let cerca = &todos[i..(i + 2).min(todos.len())];
    let fiabilidad = Some(texto_de("suya")).filter(|f| f.chars().any(|c| c.is_ascii_digit()) && f.chars().count() <= 90).filter(|f| {
        cerca.iter().any(|y| juez::cifras_ausentes(f, &[&y.texto]).is_empty() && juez::frases_de(&y.texto).iter().any(|s| juez::cifras_ausentes(f, &[s]).is_empty() && !de_otro_estudio(s)))
    });
    let mide = Some(texto_de("mide")).filter(|m| m.split_whitespace().count() <= 7 && !mismo(m, &nombre)).unwrap_or_default();
    Some(Usado { pagina: p.pagina_de(&cita), nombre, mide, fiabilidad: fiabilidad.unwrap_or_default(), cita })
}

fn en_una_celda(v: &[Usado]) -> String {
    let una_pagina = v.iter().all(|u| u.pagina == v[0].pagina);
    v.iter()
        .map(|u| {
            let mut t = u.nombre.clone();
            if !u.mide.is_empty() {
                t.push_str(&format!(": {}", texto::minuscula(&u.mide)));
            }
            if !u.fiabilidad.is_empty() {
                t.push_str(&format!(", {}", u.fiabilidad));
            }
            match u.pagina.filter(|_| !una_pagina) {
                Some(n) => format!("{t} (p. {n})"),
                None => t,
            }
        })
        .collect::<Vec<_>>()
        .join("; ")
}

/// La celda con todos, o `None` si no encontró ninguno: entonces se pregunta como los demás datos.
pub(super) async fn celda(ia: &Ia, todos: &[Pasaje], parar: &(dyn Fn() -> bool + Sync)) -> Result<Option<Celda>, String> {
    let uno = json!({"type": "object", "required": ["instrumento", "mide", "pasaje", "suya"], "properties": {
        "instrumento": {"type": "string"}, "mide": {"type": "string"}, "pasaje": {"type": "integer"}, "suya": {"type": ["string", "null"]}}});
    let forma = json!({"type": "object", "required": ["instrumentos"], "properties": {"instrumentos": {"type": "array", "maxItems": 12, "items": uno}}});
    let mut v: Vec<Usado> = vec![];
    let metodo = del_metodo(todos);
    let leido = metodo.iter().map(|p| p.texto.as_str()).collect::<Vec<_>>().join("\n");
    for lote in lotes(&metodo) {
        if parar() {
            return Ok(None);
        }
        let mut m = String::new();
        for (i, p) in lote.iter().enumerate() {
            m.push_str(&format!("[{}] {}\n\n", i + 1, p.texto));
        }
        let r = match ia.json_con_forma(LEER, &m, 900, forma.clone()).await {
            Err(e) if e == SIN_FORMATO => continue,
            r => r?,
        };
        for u in r["instrumentos"].as_array().into_iter().flatten().filter_map(|x| comprobado(x, &lote, todos)) {
            match v.iter_mut().find(|y| mismo(&y.nombre, &u.nombre)) {
                Some(y) if y.fiabilidad.is_empty() => y.fiabilidad = u.fiabilidad,
                Some(_) => {}
                None => v.push(u),
            }
        }
    }
    if v.iter().any(|u| !es_solo_la_via(&u.nombre)) {
        v.retain(|u| !es_solo_la_via(&u.nombre));
    }
    v.truncate(MAXIMO);
    en_espanol(ia, &mut v, &leido).await;
    Ok((!v.is_empty()).then(|| Celda { valor: en_una_celda(&v), cita: v[0].cita.clone(), pagina: v[0].pagina, estado: "comprobada".into() }))
}

#[cfg(test)]
mod pruebas {
    use super::*;

    fn p(id: i64, pagina: i64, t: &str) -> Pasaje {
        Pasaje { id, pagina: Some(pagina), seccion: "Método".into(), texto: t.into(), ..Default::default() }
    }

    #[test]
    fn cada_escala_con_su_pagina_y_su_fiabilidad() {
        let v = [
            p(1, 7, "This study utilized the Self-Control Scale (SCS), originally developed by Tangney et al. (2004). In this study, the Cronbach's alpha of the scale was 0.884."),
            p(2, 8, "The Utrecht Work Engagement Scale for Students (UWES-S) has 17 items. In previous studies its alpha was 0.91."),
            p(3, 8, "In the present study, Cronbach’s α was 0.95."),
        ];
        let r: Vec<&Pasaje> = v.iter().collect();
        let dice = |i: &str, mide: &str, n: u64, suya: Value| comprobado(&json!({"instrumento": i, "mide": mide, "pasaje": n, "suya": suya}), &r, &v);
        let a = dice("Self-Control Scale (SCS)", "Autocontrol", 1, json!("α = 0.884")).unwrap();
        assert_eq!((a.pagina, a.fiabilidad.as_str()), (Some(7), "α = 0.884"));
        // la de otros estudios no es la suya; la que dice el pasaje siguiente, sí
        assert_eq!(dice("UWES-S", "Compromiso académico", 2, json!("alpha 0.91")).unwrap().fiabilidad, "");
        let b = dice("Utrecht Work Engagement Scale for Students (UWES-S)", "Compromiso académico", 2, json!("α = 0.95")).unwrap();
        assert_eq!(b.fiabilidad, "α = 0.95");
        assert_eq!(dice("Beck Depression Inventory (BDI)", "Depresión", 1, Value::Null), None, "no está en el artículo");
        assert_eq!(en_una_celda(&[a, b]), "Self-Control Scale (SCS): autocontrol, α = 0.884 (p. 7); Utrecht Work Engagement Scale for Students (UWES-S): compromiso académico, α = 0.95 (p. 8)");
        assert!(mismo("UWES-S", "Utrecht Work Engagement Scale for Students (UWES-S)") && mismo("Ryff scales", "the Ryff scales") && !mismo("PHQ-9", "GAD-7"));
    }

    #[test]
    fn que_es_un_instrumento() {
        let v = [
            p(1, 4, "The Meaning in Life Questionnaire distinguishes two dimensions: Presence of Meaning (POM), which reflects purpose."),
            p(2, 5, "We used the Patient Health Questionnaire (PHQ-9) and an 8‐item Likert Scale."),
        ];
        for si in ["Self-Control Scale", "PHQ-9", "semi-structured interviews", "two items", "Beck and Everson", "Mini-Cog", "Hamilton Anxiety"] {
            assert!(es_instrumento(si, &v), "{si}");
        }
        assert!(!es_instrumento("lista de verificación COREQ", &v));
        assert!(!es_instrumento("POM", &v) && !es_instrumento("academic engagement", &v));
        for via in ["online questionnaire", "self-administered questionnaires", "structured telephone interviews", "a self-designed questionnaire", "cuestionario en línea", "telephone survey", "Phone interviews"] {
            assert!(es_solo_la_via(via), "{via}");
        }
        for si in ["semi-structured interviews", "Self-Control Scale", "Online Anxiety Scale", "Purpose in Life Test", "structured clinical interview for DSM-5", "Self-Report Habit Index"] {
            assert!(!es_solo_la_via(si), "{si}");
        }
        assert_eq!(con_su_numero("item Likert Scale".into(), &v[1].texto), "8‐item Likert Scale");
        assert_eq!(con_su_numero("item response".into(), "the item response"), "item response");
    }

    #[test]
    fn que_se_lee() {
        let sin = |id, seccion: &str, t: &str| Pasaje { seccion: seccion.into(), ..p(id, 1, t) };
        let v = [sin(1, "Introducción", "The scale was used before."), sin(2, "Método", "Loneliness was measured with a three-item scale."), sin(3, "Método", "We used Elastic Net.")];
        assert_eq!(del_metodo(&v).iter().map(|x| x.id).collect::<Vec<_>>(), [2]);
        let v = [sin(1, "", "Se hicieron entrevistas semiestructuradas."), sin(2, "Discusión", "Otra escala."), sin(3, "", "El clima es seco.")];
        assert_eq!(del_metodo(&v).iter().map(|x| x.id).collect::<Vec<_>>(), [1]);
        let largo = [p(1, 1, &"scale ".repeat(900)), p(2, 1, &"scale ".repeat(900)), p(3, 1, "scale")];
        assert_eq!(lotes(&del_metodo(&largo)).iter().map(Vec::len).collect::<Vec<_>>(), [1, 2]);
    }
}
