//! «¿Qué estudios encontraron…?» en modo Agente: seis pasajes sueltos daban una frase general sin nombrar ningún estudio. Se leen uno a
//! uno los artículos más cercanos, como en A fondo, y se dice qué encontró cada uno, con su nombre. A fondo los recorre todos.
use super::{nombrados, numerar, palabras, partes, resumen, Aporte, Leido, Lector};
use crate::agente::plan::Parte;
use crate::biblioteca::{self, Documento, Pasaje};
use crate::busqueda::Encontrado;
use crate::estado::App;
use crate::ia::Ia;
use crate::juez;
use crate::preguntar::{self, Frase};
use crate::texto;
use crate::util::{externo, Res};
use regex::Regex;
use std::future::Future;
use std::sync::{Arc, OnceLock};

const ARTICULOS: usize = 6;

pub struct Breve {
    pub frases: Vec<Frase>,
    /// Un artículo cada una, abierto por la frase que mejor lo dice.
    pub fuentes: Vec<Encontrado>,
    /// Todos los que se leyeron, digan algo o no.
    pub leidos: Vec<crate::agente::memoria::Leido>,
    pub pasajes: usize,
}

/// Qué se lee y qué se le pregunta a cada artículo.
#[derive(Debug, PartialEq)]
pub struct Lectura {
    /// Con ella se escoge el idioma y cómo se nombra a cada uno.
    pregunta: String,
    a_cada_uno: String,
    documentos: Vec<i64>,
    /// Decir también en qué coinciden y en qué se oponen.
    comparar: bool,
    /// Lo que se pregunta si comparten: «el propósito protege de la demencia». Se le comprueba a cada uno.
    comun: String,
    /// Leer primero su resumen: se pregunta qué encontró.
    resumen: bool,
    /// La pregunta dice cuáles son: de cuál no se saca nada, se dice.
    nombrados: bool,
}

/// «¿Coinciden Sutin et al. (2024) y Howard et al. (2025) en que…?»: lo que se compara, si es eso lo que pide.
fn lo_que_se_compara(pregunta: &str) -> Option<(String, String)> {
    static RE: OnceLock<Regex> = OnceLock::new();
    let re = RE.get_or_init(|| {
        Regex::new(r"(?i)\b(?:coinciden|concuerdan|discrepan|difieren|est[aá]n de acuerdo)\b.*?\b(?P<si>(?:en|sobre|acerca de|respecto a|en cuanto a) (?:si|que)|en|sobre|acerca de|respecto a|en cuanto a)\s+(?P<que>.+)$|\b(?:agree|disagree|differ)\b\s+(?P<si2>(?:on |about |over )?(?:whether|that|if)|on|about|over|in)\s+(?P<que2>.+)$").expect("patrón")
    });
    let c = re.captures(pregunta.trim().trim_end_matches(['?', '.', ' ']))?;
    let (si, que) = c.name("si").zip(c.name("que")).or(c.name("si2").zip(c.name("que2")))?;
    // «coinciden Sutin y Howard en la edad», «agree on the role of age»: un tema; «en que…», «on whether…»: algo que es o no es
    let frase = si.as_str().split_whitespace().last().is_some_and(|w| ["si", "que", "whether", "that", "if"].contains(&w.to_lowercase().as_str()));
    let comun = if frase { que.as_str().trim().to_string() } else { String::new() };
    let a_cada_uno = match (preguntar::idioma(pregunta), frase) {
        ("en", true) => format!("What did the study find about whether {}?", que.as_str()),
        ("en", false) => format!("What did the study find about {}?", que.as_str()),
        (_, true) => format!("¿Qué encontró el estudio sobre si {}?", que.as_str()),
        (_, false) => format!("¿Qué encontró el estudio sobre {}?", que.as_str()),
    };
    Some((a_cada_uno, comun))
}

/// «Coinciden en que el propósito se asocia con menos demencia», si el juez lo confirma en cada uno por separado.
async fn lo_comparten(ia: &Ia, comun: &str, v: &[Aporte], idioma: &str) -> Result<Option<Frase>, String> {
    if comun.split_whitespace().count() < 4 {
        return Ok(None);
    }
    for a in v {
        if juez::con_apoyo(ia, comun, &[juez::Pieza { de: "", texto: &a.texto() }], 0, String::new()).await?.veredicto != juez::Veredicto::Respalda {
            return Ok(None);
        }
    }
    let citas: Vec<usize> = v.iter().map(|a| a.n).collect();
    let marcas: String = citas.iter().map(|n| format!("[{n}]")).collect();
    let texto = match idioma {
        "en" => format!("They agree that {comun} {marcas}."),
        "pt" => format!("Coincidem em que {comun} {marcas}."),
        _ => format!("Coinciden en que {comun} {marcas}."),
    };
    Ok(Some(Frase { texto, citas, estado: juez::Veredicto::Respalda.id().into(), corte: true, ..Default::default() }))
}

/// Si la pregunta se contesta mejor leyendo los artículos uno a uno, qué leer.
/// `entera`: no se repartió en partes.
pub async fn que_leer(app: &Arc<App>, ia: &Ia, pregunta: &str, documentos: &[i64], entera: bool) -> Res<Option<Lectura>> {
    if let Some((a_cada_uno, comun)) = lo_que_se_compara(pregunta) {
        let firmas = preguntar::tema::firmas(pregunta);
        let docs: Vec<Documento> = app.bd(|c| Ok(biblioteca::listar(c, &Default::default())?)).await?;
        let suyo = |f: &String| docs.iter().filter(|d| preguntar::tema::es_la_de(f, d.firma(), d.anio)).map(|d| d.id).collect::<Vec<_>>();
        let nombrados: Vec<Vec<i64>> = firmas.iter().map(suyo).collect();
        // solo si se sabe cuáles son: uno por cada nombre
        if nombrados.len() > 1 && nombrados.iter().all(|v| v.len() == 1) {
            return Ok(Some(Lectura { pregunta: pregunta.into(), a_cada_uno, documentos: nombrados.concat(), comparar: true, comun, resumen: true, nombrados: true }));
        }
    }
    if let Some(n) = nombrados::buscar(app, ia, pregunta, documentos).await? {
        let resumen = n.por_hallazgos();
        return Ok(Some(Lectura { pregunta: pregunta.into(), a_cada_uno: n.a_cada_uno, documentos: n.documentos, comparar: false, comun: String::new(), resumen, nombrados: true }));
    }
    let a_cada_uno = para_cada_uno(pregunta, preguntar::idioma(pregunta));
    let resumen = a_cada_uno != pregunta;
    Ok((entera && pide_estudios(pregunta)).then(|| Lectura { pregunta: pregunta.into(), a_cada_uno, documentos: documentos.to_vec(), comparar: false, comun: String::new(), resumen, nombrados: false }))
}

/// ¿Pide que se digan cuáles, en plural? «¿Qué estudio dio 0,71?» lo contesta uno, y «¿cuántos estudios…?» es una cuenta.
fn pide_estudios(pregunta: &str) -> bool {
    static RE: OnceLock<Regex> = OnceLock::new();
    RE.get_or_init(|| Regex::new(r"\b(que|cuales|which|what|quais)( (son|are|sao))?( (de|of))?( (los|las|mis|the|my|os|as|meus))? (otros |other |outros )?(estudios|articulos|trabajos|investigaciones|autores|studies|articles|papers|authors|estudos|artigos)\b").expect("patrón"))
        .is_match(&texto::normalizar(pregunta))
}

/// Lo que se le pregunta a cada uno. Con «¿qué estudios encontraron que X predice Y?», del que lo matizaba no salía nada: se le pregunta
/// qué encontró sobre eso, sea lo que sea.
fn para_cada_uno(pregunta: &str, idioma: &str) -> String {
    static RE: OnceLock<Regex> = OnceLock::new();
    let re = RE.get_or_init(|| {
        Regex::new(r"(?i)\b(?:(?:encontr|hall|mostr|muestr|demostr|demuestr|report|inform|conclu|sug[ei]r|sugier|indic|confirm|observ|apoy)\p{L}+|dicen)\s+que\s+(.+)$|\b(?:found|find|show(?:ed|s|n)?|report(?:ed|s)?|conclu\w+|suggest\w*|indicat\w+|confirm\w*|observ\w+|say)\s+that\s+(.+)$").expect("patrón")
    });
    let Some(que) = re.captures(pregunta.trim().trim_end_matches(['?', '.', ' '])).and_then(|c| c.get(1).or(c.get(2))) else { return pregunta.into() };
    match idioma {
        "en" => format!("What did the study find about whether {}?", que.as_str()),
        "pt" => format!("O que o estudo encontrou sobre se {}?", que.as_str()),
        _ => format!("¿Qué encontró el estudio sobre si {}?", que.as_str()),
    }
}

/// Lee los más cercanos. `Ok(None)`: ninguno dice nada, o quien preguntaba se fue (lo dice `sigue`).
pub async fn uno_a_uno<F: Future<Output = bool>>(app: &Arc<App>, ia: &Ia, l: &Lectura, sigue: impl Fn() -> F) -> Res<Option<Breve>> {
    let (pregunta, documentos, suya) = (l.pregunta.as_str(), l.documentos.as_slice(), l.a_cada_uno.clone());
    let idioma = preguntar::idioma(pregunta);
    let primero_resumen = l.resumen;
    // «¿qué población estudian y qué encontró cada uno?»: son dos cosas, y con las dos a la vez solo contaba una
    let pide = if l.nombrados && !l.comparar { partes::que_pide(ia, &suya).await.map_err(externo)? } else { partes::Pide { todo: vec![Parte { pregunta: suya, depende: false }] } };
    let minimo = app.cfg().parecido_ajeno;
    let cercanos = partes::cercanos(app, &pide, documentos).await?;
    let docs: Vec<Documento> = app.bd(|c| Ok(biblioteca::listar(c, &Default::default())?)).await?;
    let mut lector = Lector { app, ia, idioma, nombres: palabras::Nombres::default(), primero_resumen, nombrado: l.nombrados };
    let mut v: Vec<Aporte> = vec![];
    let mut leidos: Vec<Encontrado> = vec![];
    for a in cercanos.iter().filter(|a| !documentos.is_empty() || a.parecido >= minimo).take(ARTICULOS) {
        if !sigue().await {
            return Ok(None);
        }
        let Some(d) = docs.iter().find(|d| d.id == a.doc_id) else { continue };
        if a.lecturas.iter().all(|x| numerar(&x.1, &[]).is_empty()) {
            continue;
        }
        leidos.extend(a.lecturas.iter().flat_map(|x| &x.1).cloned().map(encontrado));
        if let Leido::Aporta(x) = lector.articulo(d, &pide, &a.lecturas).await? {
            v.push(Aporte { n: v.len() + 1, ..*x });
        }
    }
    if v.is_empty() || !sigue().await {
        return Ok(None);
    }
    // al preguntar qué encontró cada uno, ya se miró al leerlo que tratara de eso: el que lo matiza («se atenúa al ajustar por la salud»)
    // se quedaba fuera por no contestar que sí
    let mut v = if primero_resumen || l.nombrados { v } else { lector.ordenar(&pide, &docs, v).await.map_err(externo)? };
    v.retain(|a| (!a.cerca || l.comparar || l.nombrados) && a.pasaje.is_some());
    // de uno solo no se puede decir si coincide
    if l.comparar && v.len() < 2 {
        return Ok(None);
    }
    v.iter_mut().enumerate().for_each(|(i, a)| a.n = i + 1);
    let mut frases = if l.comparar {
        let mut f = resumen::de_uno_en_uno(ia, pregunta, idioma, &v).await.map_err(externo)?;
        if !f.iter().any(|x| x.citas.len() > 1) {
            f.splice(0..0, lo_comparten(ia, &l.comun, &v, idioma).await.map_err(externo)?);
        }
        f
    } else { resumen::lo_de_cada_uno(&v, pregunta, idioma) };
    if preguntar::montar(&frases).trim().is_empty() {
        return Ok(None);
    }
    if l.nombrados {
        frases.extend(docs.iter().filter(|d| documentos.contains(&d.id) && !v.iter().any(|a| a.doc_id == d.id)).map(|d| de_este_nada(d, idioma)));
    }
    let fuentes = v.into_iter().filter_map(|a| a.pasaje).map(encontrado).collect();
    Ok(Some(Breve { frases, fuentes, pasajes: leidos.len(), leidos: crate::agente::memoria::de_que(&leidos) }))
}

/// Callarlo haría creer que se miró y que lo dicho vale para todos.
pub(super) fn de_este_nada(d: &Documento, idioma: &str) -> Frase {
    let quien = crate::mapa::citas::cita(d.firma(), d.anio, &d.titulo);
    let texto = match idioma {
        "en" => format!("I found no answer to this in {quien}: check it yourself."),
        "pt" => format!("Em {quien} não encontrei resposta para isto: confira você mesmo."),
        _ => format!("En {quien} no encontré respuesta a esto: míralo tú."),
    };
    Frase { texto, estado: "aviso".into(), corte: true, ..Default::default() }
}

fn encontrado(pasaje: Pasaje) -> Encontrado {
    Encontrado { pasaje, puntuacion: 0.0, por_palabras: None, por_significado: None, fragmento: String::new() }
}

#[cfg(test)]
mod pruebas {
    use super::*;

    #[test]
    fn que_se_compara() {
        let c = |t: &str| lo_que_se_compara(t).unwrap_or_default().0;
        assert_eq!(c("Do Sutin et al. (2024) and Howard et al. (2025) agree on whether purpose in life is linked to later dementia?"), "What did the study find about whether purpose in life is linked to later dementia?");
        assert_eq!(c("¿Coinciden Sutin et al. (2024) y Howard et al. (2025) en que el propósito protege de la demencia?"), "¿Qué encontró el estudio sobre si el propósito protege de la demencia?");
        assert_eq!(c("¿Difieren Soler et al. (2025) y Reyes et al. (2026) en la fiabilidad del PIL?"), "¿Qué encontró el estudio sobre la fiabilidad del PIL?");
        assert_eq!(c("¿Qué encontraron Soler et al. (2025) sobre la edad?"), "");
    }

    #[test]
    fn cuando_se_leen_uno_a_uno() {
        for si in ["¿Qué estudios de mi biblioteca encontraron que el propósito en la vida predice menos mortalidad?", "¿Cuáles son los artículos que usan el PIL?", "Which studies found an effect of age?", "What papers report the PIL's reliability?", "Quais estudos usaram entrevistas?"] {
            assert!(pide_estudios(si), "{si}");
        }
        assert_eq!(para_cada_uno("¿Qué estudios de mi biblioteca encontraron que el propósito predice menos mortalidad?", "es"), "¿Qué encontró el estudio sobre si el propósito predice menos mortalidad?");
        assert_eq!(para_cada_uno("Which studies found that loneliness is related to meaning?", "en"), "What did the study find about whether loneliness is related to meaning?");
        assert_eq!(para_cada_uno("¿Qué artículos usaron el PIL?", "es"), "¿Qué artículos usaron el PIL?");
        for no in ["¿Cuántos estudios usan el PIL?", "¿Qué estudio dio un RMSEA de 0,071?", "¿Qué dicen los estudios sobre la edad?", "¿Qué encontró el estudio de Soler?", "¿Qué escala usaron los estudios?"] {
            assert!(!pide_estudios(no), "{no}");
        }
    }
}
