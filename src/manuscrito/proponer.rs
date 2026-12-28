//! Para una frase sin respaldo: artículos que existen en las bases públicas y cuyo resumen la afirma. Lo que se propone sale
//! siempre de una base, con su DOI o su dirección; el modelo solo elige las palabras de búsqueda y lee los resúmenes.
use super::evidencia::sin_citas;
use super::*;
use crate::literatura::Peticion;

pub const TAREA: &str = "Proponer artículos de las bases para una frase del borrador";
/// Cuántos resúmenes lee el juez.
const LEER: usize = 8;

const PALABRAS: &str = "Vas a buscar en bases científicas artículos que traten lo mismo que una AFIRMACIÓN. Escribe búsquedas de 2 a 5 palabras, solo con los conceptos (qué se estudia, con qué se relaciona y en quiénes), sin verbos ni palabras vacías:
- en: en inglés, con los términos que usan los artículos.
- corta: en inglés, solo los dos conceptos principales.
- es: en español.";

/// Sin palabras de enlace ni las que solo dicen que hay una relación: PubMed exige que estén todas.
fn conceptos(q: &str) -> String {
    const SOBRAN: &[&str] = &[
        "a", "al", "among", "an", "and", "asociacion", "association", "between", "by", "con", "correlation", "de", "del", "e", "efecto", "efectos", "effect", "effects", "el", "en", "entre", "for", "from", "impact", "impacto", "in", "influence",
        "la", "las", "los", "o", "of", "on", "or", "para", "por", "relacion", "relationship", "study", "the", "to", "with", "y",
    ];
    q.split_whitespace().map(|w| w.trim_matches(|c: char| !c.is_alphanumeric())).filter(|w| !w.is_empty() && !SOBRAN.contains(&texto::normalizar(w).as_str())).take(6).collect::<Vec<_>>().join(" ")
}

/// Las búsquedas que se hacen para una frase.
pub async fn palabras(ia: &crate::ia::Ia, frase: &str) -> Result<Vec<String>, String> {
    let t = json!({"type": "string"});
    let forma = json!({"type": "object", "required": ["en", "corta", "es"], "properties": {"en": t, "corta": t, "es": t}});
    let r = ia.json_con_forma(PALABRAS, &format!("AFIRMACIÓN: {}", sin_citas(frase)), 90, forma).await?;
    let mut v: Vec<String> = vec![];
    for k in ["en", "corta", "es"] {
        let q = conceptos(r[k].as_str().unwrap_or(""));
        if q.split_whitespace().count() >= 2 && !v.iter().any(|x| x.eq_ignore_ascii_case(&q)) {
            v.push(q);
        }
    }
    Ok(v)
}

/// Junta lo de varias búsquedas sin repetir y deja lo que tiene resumen y aún no está en la biblioteca.
pub fn reunir(listas: Vec<Value>) -> Vec<Value> {
    let t = |o: &Value, k: &str| o[k].as_str().unwrap_or("").to_string();
    let mut v: Vec<Value> = vec![];
    for o in listas.iter().filter_map(Value::as_array).flatten() {
        let doi = t(o, "doi");
        let vale = o["en_biblioteca"].is_null() && o["retractado"] != true && t(o, "resumen").chars().count() >= 200;
        if vale && !v.iter().any(|x| (!doi.is_empty() && t(x, "doi").eq_ignore_ascii_case(&doi)) || similitud(&t(x, "titulo"), &t(o, "titulo")) > 0.92) {
            v.push(o.clone());
        }
    }
    v
}

/// Ordena por cuánto se parece cada resumen a la frase y le pide al juez que lea los primeros.
pub async fn leer(app: &Arc<App>, frase: &str, obras: Vec<Value>, parar: impl Fn() -> bool, avanzar: impl Fn(usize, usize)) -> Result<Vec<Value>, String> {
    let ia = app.ia(TAREA);
    let limpia = sin_citas(frase);
    let entero = |o: &Value| format!("{}. {}", o["titulo"].as_str().unwrap_or("").trim_end_matches('.'), o["resumen"].as_str().unwrap_or(""));
    let mut textos = vec![limpia.clone()];
    textos.extend(obras.iter().map(|o| entero(o).chars().take(1800).collect::<String>()));
    let mut vs = ia.vectores(&textos).await?;
    vs.iter_mut().for_each(|x| busqueda::normalizar(x));
    let q = vs.remove(0);
    let mut v: Vec<(f32, Value)> = vs.iter().map(|x| x.iter().zip(&q).map(|(a, b)| a * b).sum()).zip(obras).collect();
    v.sort_by(|a, b| b.0.total_cmp(&a.0));
    v.truncate(LEER);
    let (total, mut sal) = (v.len(), vec![]);
    for (i, (_, mut o)) in v.into_iter().enumerate() {
        if parar() {
            break;
        }
        avanzar(i, total);
        let obra = juez::obra(o["titulo"].as_str().unwrap_or(""), o["autores"].as_str().unwrap_or(""), o["anio"].as_i64());
        let j = juez::juzgar(&ia, &limpia, &[juez::Pieza { de: &obra, texto: &entero(&o) }]).await?;
        (o["veredicto"], o["motivo"], o["apoyo"]) = (json!(j.veredicto), json!(j.motivo), json!(j.apoyo));
        sal.push(o);
    }
    let orden = |v: &Value| match v["veredicto"].as_str() {
        Some("respalda") => 0,
        Some("contradice") => 1,
        _ => 2,
    };
    sal.sort_by_key(orden);
    Ok(sal)
}

/// La petición a las bases para una de las búsquedas.
pub fn peticion(base: &Peticion, q: &str) -> Peticion {
    Peticion { q: q.to_string(), ..base.clone() }
}

#[cfg(test)]
mod pruebas {
    use super::*;

    #[test]
    fn quedan_los_conceptos() {
        assert_eq!(conceptos("association between loneliness and dementia risk in older adults"), "loneliness dementia risk older adults");
        assert_eq!(conceptos("«voluntariado», sentido de la vida"), "voluntariado sentido vida");
    }

    #[test]
    fn solo_lo_nuevo_con_resumen_y_una_vez() {
        let o = |doi: &str, titulo: &str, n: usize, ya: Value| json!({"doi": doi, "titulo": titulo, "resumen": "a".repeat(n), "en_biblioteca": ya, "retractado": false});
        let v = reunir(vec![
            json!([o("10.1/a", "Loneliness and dementia in later life", 300, Value::Null), o("10.1/b", "Ya la tengo en mi biblioteca", 300, json!(4)), o("10.1/c", "Sin resumen que leer", 20, Value::Null)]),
            json!([o("10.1/A", "Otro título", 300, Value::Null), o("", "Loneliness and dementia in later life.", 300, Value::Null)]),
        ]);
        assert_eq!(v.iter().map(|x| x["doi"].as_str().unwrap()).collect::<Vec<_>>(), ["10.1/a"]);
    }
}
