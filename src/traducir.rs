//! Traducción de una búsqueda al inglés con el modelo local (PubMed, Europe PMC y arXiv indexan en inglés).
use crate::estado::App;
use crate::literatura::{consulta, Traduccion};
use crate::util::{ahora, sha256};
use futures_util::FutureExt;
use std::sync::Arc;
use std::time::Duration;

const INSTRUCCIONES: &str = "You translate literature search queries into English. Use the established scientific term in English for each concept. Translate only what is written: never add synonyms, alternatives or extra words. If the query has quotation marks, parentheses or AND/OR/NOT, keep them in the same places; if it has none, do not add any. Reply with the translated query only, on one line.\nExample: apoyo social y depresión en cuidadores → social support and depression in caregivers";
/// Si el modelo tarda más, se busca con el texto original: nunca se retiene la búsqueda por esto.
const PLAZO: Duration = Duration::from_secs(20);

/// La traducción, en marcha: `None` si la búsqueda ya está en inglés o no se quiere traducir.
/// `escrita`: la que corrigió el usuario («no» = sin traducir).
pub fn preparar(app: &Arc<App>, q: &str, escrita: &str) -> Option<Traduccion> {
    let escrita = escrita.trim().to_string();
    if escrita == "no" {
        return None;
    }
    if !escrita.is_empty() {
        return Some(async move { Some(escrita) }.boxed().shared());
    }
    let c = consulta::Consulta::leer(q);
    let libre = c.con_sintaxis();
    if libre.is_empty() || !matches!(consulta::idioma(q), "es" | "pt") {
        return None;
    }
    let (app, campos) = (app.clone(), c.campos());
    Some(async move { traducir(&app, &libre).await.map(|t| format!("{t} {campos}").trim().to_string()) }.boxed().shared())
}

async fn traducir(app: &Arc<App>, q: &str) -> Option<String> {
    let ia = app.ia("Traducir una búsqueda");
    let clave = sha256(format!("traducir2|{}|{}", ia.modelo_chat, q.to_lowercase()).as_bytes());
    if let Some(t) = app.fuentes.cache.leer(&clave, 30 * 86_400, ahora()).and_then(|b| String::from_utf8(b).ok()) {
        return Some(t);
    }
    let r = tokio::time::timeout(PLAZO, ia.responder(INSTRUCCIONES, q, false)).await.ok()?.ok()?;
    let t = limpiar(&r, q)?;
    app.fuentes.cache.guardar(&clave, "traduccion", t.as_bytes(), ahora());
    Some(t)
}

/// Primera línea útil de la respuesta, sin las comillas que el modelo añade por su cuenta.
fn limpiar(r: &str, original: &str) -> Option<String> {
    let l = r.lines().map(str::trim).find(|l| !l.is_empty())?;
    let l = l.trim_start_matches("Query:").trim();
    let l = if !original.contains('"') { l.replace(['"', '“', '”', '«', '»'], "") } else { l.to_string() };
    // si la búsqueda no llevaba operadores, los que añada el modelo estorban
    let l = if [" OR ", " AND ", " O ", " Y ", "("].iter().any(|x| original.contains(x)) { l } else {
        l.split(" OR ").next().unwrap_or("").replace(" AND ", " ").replace(['(', ')'], "")
    };
    let l = l.trim_end_matches('.').trim().to_string();
    (!l.is_empty() && l.chars().count() <= 4 * original.chars().count() + 80 && l.to_lowercase() != original.to_lowercase()).then_some(l)
}

#[cfg(test)]
mod pruebas {
    use super::*;

    #[test]
    fn se_queda_con_la_consulta() {
        assert_eq!(limpiar("\n\"meaning in life in older adults\".\nNote: x", "sentido de vida en mayores").as_deref(), Some("meaning in life in older adults"));
        assert_eq!(limpiar("\"meaning in life\" AND aged", "\"sentido de vida\" AND mayores").as_deref(), Some("\"meaning in life\" AND aged"));
        assert_eq!(limpiar("burnout", "burnout"), None);
        assert_eq!(limpiar("Sense of Meaning in Life OR Meaning in Life AND (Adults)", "sentido de vida en adultos").as_deref(), Some("Sense of Meaning in Life"));
        assert_eq!(limpiar(&"palabra ".repeat(100), "sentido"), None, "una parrafada no es una consulta");
    }
}
