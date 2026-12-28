//! Preguntar a la literatura abierta, con bases y modelo simulados: nada sale sin verlo y aceptarlo, y lo leído queda guardado.
mod comun;
use axum::http::StatusCode;
use comun::*;
use serde_json::{json, Value};

const CINCO: &str = "openalex,crossref,pubmed,europepmc,doaj";

/// Los eventos de un flujo: (nombre, datos).
fn eventos(texto: &str) -> Vec<(String, Value)> {
    texto.split("\n\n").filter_map(|b| {
        let de = |p: &str| b.lines().find_map(|l| l.strip_prefix(p)).map(|x| x.trim().to_string());
        Some((de("event:")?, serde_json::from_str(&de("data:")?).ok()?))
    }).collect()
}

fn salidas(app: &rust_ragis::estado::App) -> u64 {
    app.fuentes.contadores.lock().unwrap().values().sum()
}

#[tokio::test]
async fn antes_de_salir_se_ve_lo_que_se_manda() {
    let (app, r) = preparar(false).await;
    let p = pedir(&r, "POST", "/api/abierta/preparar", Some(json!({"pregunta": "¿El sentido de vida protege a las personas mayores?", "consulta": "sentido de vida vejez", "en": "meaning in life older adults", "fuentes": CINCO})), None).await;
    assert_eq!(p.estado, StatusCode::OK, "{}", p.texto);
    let j = p.json();
    assert_eq!((j["cerrada"].is_null(), j["si_no"].as_bool()), (true, Some(true)), "{j}");
    let salen = j["salen"].as_array().unwrap();
    for b in CINCO.split(',') {
        let de: Vec<&Value> = salen.iter().filter(|x| x["fuente"] == b).collect();
        assert!(!de.is_empty(), "falta {b}");
        assert!(de.iter().any(|x| x["busca"].to_string().contains("meaning") || x["busca"].to_string().contains("sentido")), "{b}: {de:?}");
    }
    assert!(!j["salen"].to_string().contains("protege"), "la pregunta no se manda");
    assert_eq!(salidas(&app), 0, "enseñarlo no manda nada");
    // sin aceptarlo no se busca
    let n = pedir(&r, "POST", "/api/abierta/flujo", Some(json!({"pregunta": "¿El sentido de vida protege?", "consulta": "sentido de vida"})), None).await;
    assert_eq!((n.estado, salidas(&app)), (StatusCode::BAD_REQUEST, 0), "{}", n.texto);
}

#[tokio::test]
async fn con_datos_de_participantes_solo_contesta_la_biblioteca() {
    let (app, r) = preparar(false).await;
    let g = pedir(&r, "PUT", "/api/proyecto", Some(json!({"nombre": "P", "datos": "identificables", "externos": false})), None).await;
    assert_eq!(g.estado, StatusCode::OK, "{}", g.texto);
    let p = pedir(&r, "POST", "/api/abierta/preparar", Some(json!({"pregunta": "¿El sentido de vida protege?"})), None).await.json();
    assert!(p["cerrada"].as_str().unwrap().contains("participantes"), "{p}");
    let f = pedir(&r, "POST", "/api/abierta/flujo", Some(json!({"pregunta": "¿El sentido de vida protege?", "consulta": "sentido de vida", "fuentes": CINCO, "acepta": true})), None).await;
    let v = eventos(&f.texto);
    assert!(v.iter().any(|e| e.0 == "cerrada") && v.iter().any(|e| e.0 == "biblioteca") && !v.iter().any(|e| e.0 == "fuente"), "{}", f.texto);
    assert_eq!(salidas(&app), 0, "aunque se acepte, no sale nada");
    assert_eq!(pedir(&r, "GET", "/api/abierta", None, None).await.json()["abiertas"], json!([]));
}

#[tokio::test]
async fn lee_guarda_exporta_y_lleva_a_una_matriz() {
    let (app, r) = preparar(false).await;
    let pregunta = "¿El propósito en la vida protege a las personas mayores?";
    let f = pedir(&r, "POST", "/api/abierta/flujo", Some(json!({"pregunta": pregunta, "consulta": "propósito vida", "en": "purpose in life", "si_no": true, "afirmacion": "El propósito en la vida protege a las personas mayores.", "fuentes": CINCO, "acepta": true})), None).await;
    let v = eventos(&f.texto);
    let de = |n: &str| v.iter().filter(|e| e.0 == n).map(|e| &e.1).collect::<Vec<_>>();
    assert_eq!((de("fuente").len(), de("fin").len(), de("biblioteca").len()), (5, 1, 1), "{}", f.texto);
    let x = de("fin")[0];
    let estudios = x["estudios"].as_array().unwrap();
    assert!(!estudios.is_empty(), "{x}");
    for e in estudios {
        let (frase, resumen) = (e["frase"].as_str().unwrap(), e["resumen"].as_str().unwrap());
        assert!(e["leido"] == "resumen", "nadie abrió el texto: {e}");
        assert!(frase.is_empty() || resumen.contains(frase), "la frase es del resumen: {e}");
    }
    let uno = estudios.iter().find(|e| e["doi"] == "10.5555/solo-ep").unwrap();
    assert_eq!((uno["postura"].as_str(), uno["frase"].as_str().unwrap().starts_with("Tener un propósito en la vida")), (Some("apoya"), true), "{uno}");
    assert_eq!(x["balance"]["estudios"]["apoya"], json!([uno["n"]]), "{}", x["balance"]);
    assert!(salidas(&app) >= 5);
    // se guarda qué se buscó, dónde y cuántos se miraron
    let id = x["id"].as_i64().unwrap();
    let g = pedir(&r, "GET", &format!("/api/abierta/{id}"), None, None).await.json();
    assert_eq!((g["consulta"].as_str(), g["en"].as_str(), g["bases"].as_array().unwrap().len()), (Some("propósito vida"), Some("purpose in life"), 5));
    assert_eq!(g["cuantos"]["leidos"], json!(estudios.len()));
    assert_eq!(g["balance"]["estudios"]["bastan"], json!(false), "con uno no se cuenta");
    let md = pedir(&r, "GET", &format!("/api/abierta/{id}/exportar?formato=md"), None, None).await;
    assert!(md.texto.contains("## Método") && md.texto.contains("«propósito vida» y «purpose in life»") && md.texto.contains("Solo el resumen"), "{}", md.texto);
    let csv = pedir(&r, "GET", &format!("/api/abierta/{id}/exportar?formato=csv&idioma=en"), None, None).await;
    assert_eq!(csv.texto.trim_end().lines().count(), estudios.len() + 1, "{}", csv.texto);
    assert_eq!(pedir(&r, "GET", &format!("/api/abierta/{id}/exportar?formato=pdf"), None, None).await.estado, StatusCode::BAD_REQUEST);
    // a una matriz: cada estudio con su fila, y en la biblioteca una sola vez
    let n = estudios[0]["n"].clone();
    let m = pedir(&r, "POST", &format!("/api/abierta/{id}/matriz"), Some(json!({"nombre": "Propósito", "estudios": [n]})), None).await;
    assert_eq!(m.estado, StatusCode::OK, "{}", m.texto);
    let mid = m.json()["matriz"].as_i64().unwrap();
    let z = pedir(&r, "GET", &format!("/api/matrices/{mid}"), None, None).await.json();
    assert_eq!((z["columnas"].as_array().unwrap().len(), z["filas"].as_array().map(Vec::len)), (4, Some(1)), "{z}");
    assert!(z.to_string().contains("Solo el resumen"), "{z}");
    let otra = pedir(&r, "POST", &format!("/api/abierta/{id}/matriz"), Some(json!({"nombre": "Otra", "estudios": [n]})), None).await.json();
    assert_eq!(otra["nuevos"], 0, "ya estaba en la biblioteca");
    assert!(pedir(&r, "GET", &format!("/api/abierta/{id}"), None, None).await.json()["estudios"][0]["en_biblioteca"].is_i64());
    assert_eq!(pedir(&r, "DELETE", &format!("/api/abierta/{id}"), None, None).await.json()["borradas"], 1);
    assert_eq!(pedir(&r, "GET", &format!("/api/abierta/{id}"), None, None).await.estado, StatusCode::NOT_FOUND);
}

#[tokio::test]
async fn el_pais_y_las_revistas_de_la_region_van_en_la_consulta() {
    let (_app, r) = preparar(false).await;
    let j = pedir(&r, "GET", "/api/literatura?q=soledad&fuentes=openalex,scielo,redalyc,saludregional,crossref&paises=uy,ar", None, None).await.json();
    let enviada = |id: &str| j["estado_fuentes"].as_array().unwrap().iter().find(|e| e["fuente"] == id).unwrap_or_else(|| panic!("falta {id}: {j}"))["consulta_enviada"].as_str().unwrap().to_string();
    assert!(enviada("openalex").contains("authorships.countries%3Aar%7Cuy"), "{}", enviada("openalex"));
    assert!(enviada("scielo").contains("scielo"), "{}", enviada("scielo"));
    assert!(enviada("redalyc").contains("S4377196100"), "{}", enviada("redalyc"));
    let mala = pedir(&r, "GET", "/api/literatura?q=soledad&fuentes=openalex&paises=uruguay", None, None).await;
    assert_eq!(mala.estado, StatusCode::BAD_REQUEST);
    // se dice por qué camino se llega a cada una
    let f = pedir(&r, "GET", "/api/fuentes", None, None).await.json();
    let nota = |id: &str| f["fuentes"].as_array().unwrap().iter().find(|x| x["id"] == id).unwrap()["nota"].as_str().unwrap().to_string();
    assert!(nota("scielo").contains("OpenAlex") && nota("redalyc").contains("OpenAlex") && nota("saludregional").contains("LILACS"));
}
