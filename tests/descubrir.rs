//! «Descubrir» por la API, con un OpenAlex y un Crossref simulados que contestan sobre una red de citas pequeña e inventada.
mod comun;
use axum::extract::{Path, Query};
use axum::response::IntoResponse;
use axum::{http::StatusCode, routing::get, Json, Router};
use comun::*;
use serde_json::{json, Value};
use std::collections::{BTreeMap, BTreeSet, HashMap};
use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering::SeqCst};

static PEDIDAS: AtomicUsize = AtomicUsize::new(0);
static SIN_CUPO: AtomicBool = AtomicBool::new(false);
/// Estas pruebas comparten el servidor simulado y su cupo: van de una en una.
static TURNO: tokio::sync::Mutex<()> = tokio::sync::Mutex::const_new(());

/// (obra, año, lo que cita). W1 y W2 son las semillas; W3 no la cita nadie ni cita nada.
fn obras() -> BTreeMap<&'static str, (i64, Vec<&'static str>)> {
    BTreeMap::from([
        ("W1", (2018, vec!["W10", "W11", "W12", "W13"])),
        ("W2", (2019, vec!["W10", "W11", "W14"])),
        ("W3", (2015, vec![])),
        ("W10", (2001, vec![])), ("W11", (2002, vec![])), ("W12", (2003, vec![])), ("W13", (2004, vec![])), ("W14", (2005, vec![])),
        ("W20", (2020, vec!["W1", "W2", "W30"])), // cita a las dos, junto a W30
        ("W21", (2021, vec!["W1", "W30", "W31"])),
        ("W30", (2017, vec!["W10"])),
        ("W31", (2016, vec![])),
        ("W40", (2026, vec!["W10", "W11", "W12"])), // reciente: nadie la cita, pero comparte tres referencias
    ])
}

fn obra(id: &str) -> Value {
    let (anio, refs) = &obras()[id];
    json!({"id": format!("https://openalex.org/{id}"), "doi": format!("https://doi.org/10.1234/{}", id.to_lowercase()), "title": format!("Obra inventada {id}"), "publication_year": anio, "type": "article", "language": if id == "W30" { "es" } else { "en" },
           "authorships": [{"author": {"display_name": "Ana Prueba"}}], "cited_by_count": 5, "open_access": {"is_oa": true}, "is_retracted": id == "W31", "ids": {}, "referenced_works": refs.iter().map(|r| format!("https://openalex.org/{r}")).collect::<Vec<_>>()})
}

fn cumplen(filtro: &str) -> BTreeSet<&'static str> {
    let todas = obras();
    let mut v: BTreeSet<&'static str> = todas.keys().copied().collect();
    for (k, x) in filtro.split(',').filter_map(|p| p.split_once(':')) {
        let valores: Vec<&str> = x.split('|').collect();
        v.retain(|id| match k {
            "cites" => todas[id].1.iter().any(|r| valores.contains(r)),
            "openalex" => valores.contains(id),
            "doi" => valores.contains(&format!("10.1234/{}", id.to_lowercase()).as_str()),
            "from_publication_date" => todas[id].0 >= x[..4].parse::<i64>().unwrap(),
            _ => true,
        });
    }
    v
}

fn simulado() -> Router {
    let lista = |Query(q): Query<HashMap<String, String>>| async move {
        PEDIDAS.fetch_add(1, SeqCst);
        if SIN_CUPO.load(SeqCst) {
            return (StatusCode::TOO_MANY_REQUESTS, [("retry-after", "3600")], "{}").into_response();
        }
        let v = cumplen(&q["filter"]);
        Json(json!({"meta": {"count": v.len()}, "results": v.iter().map(|x| obra(x)).collect::<Vec<_>>()})).into_response()
    };
    let una = |Path(id): Path<String>| async move {
        PEDIDAS.fetch_add(1, SeqCst);
        if SIN_CUPO.load(SeqCst) {
            return (StatusCode::TOO_MANY_REQUESTS, [("retry-after", "3600")], "{}").into_response();
        }
        let id = id.replace("doi:10.1234/", "").to_uppercase();
        if obras().contains_key(id.as_str()) { Json(obra(&id)).into_response() } else { StatusCode::NOT_FOUND.into_response() }
    };
    // Crossref conoce las referencias de W1 y las de un libro que OpenAlex no tiene
    let crossref = |Path(doi): Path<String>| async move {
        PEDIDAS.fetch_add(1, SeqCst);
        match doi.as_str() {
            "10.1234/w1" => Json(json!({"message": {"DOI": doi, "reference": [{"DOI": "10.1234/W10", "article-title": "Obra inventada W10"}, {"DOI": "10.1234/W99", "article-title": "Solo la tiene Crossref"}, {"key": "vacía"}]}})).into_response(),
            "10.7777/libro" => Json(json!({"message": {"DOI": doi, "reference": [{"DOI": "10.1234/W12"}, {"article-title": "Un capítulo sin DOI ninguno", "year": "1999"}]}})).into_response(),
            _ => StatusCode::NOT_FOUND.into_response(),
        }
    };
    Router::new().route("/oa/works", get(lista)).route("/oa/works/{*id}", get(una)).route("/cr/works/{*doi}", get(crossref))
}

async fn preparado() -> (std::sync::Arc<rust_ragis::estado::App>, Router) {
    servidor_falso();
    let l = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
    let dir = format!("http://{}", l.local_addr().unwrap());
    tokio::spawn(async move { axum::serve(l, simulado()).await.unwrap() });
    std::env::set_var("RAGIS_OPENALEX", format!("{dir}/oa"));
    std::env::set_var("RAGIS_CROSSREF", format!("{dir}/cr"));
    SIN_CUPO.store(false, SeqCst);
    con_config(json!({}), false)
}

async fn hacer(r: &Router, metodo: &str, ruta: &str, datos: Value) -> Value {
    let x = pedir(r, metodo, ruta, Some(datos), None).await;
    assert_eq!(x.estado, StatusCode::OK, "{metodo} {ruta}: {}", x.texto);
    x.json()
}
async fn ver(r: &Router, id: &Value) -> Value {
    pedir(r, "GET", &format!("/api/descubrir/{id}"), None, None).await.json()
}
async fn buscar(r: &Router, id: &Value) -> Value {
    let t = hacer(r, "POST", &format!("/api/descubrir/{id}/buscar"), json!({})).await;
    esperar_tarea(r, &t["tarea"]).await
}
fn la<'a>(v: &'a Value, obra: &str) -> &'a Value {
    v["obras"].as_array().unwrap().iter().find(|o| o["obra"] == obra).unwrap_or_else(|| panic!("falta {obra}: {v}"))
}

#[tokio::test]
async fn de_las_semillas_a_las_sugerencias_con_su_motivo() {
    let _t = TURNO.lock().await;
    let (_, r) = preparado().await;
    subir(&r, "/api/subir", &[("uno.md", "---\ntitle: Obra inventada W30\nauthor: Prueba, Ana\ndate: 2017\ndoi: 10.1234/w30\n---\n\n# Resultados\n\nUn texto suficiente para que se guarde como documento de la biblioteca.")]).await;
    let id = hacer(&r, "POST", "/api/descubrir", json!({"nombre": "Mi tema", "dois": "10.1234/w1 10.1234/w2 10.1234/w3 10.9999/nada"})).await["id"].clone();
    let t = buscar(&r, &id).await;
    assert_eq!(t["estado"], "terminada", "{t}");
    let v = ver(&r, &id).await;
    // cada semilla dice qué se sabe de ella, y las que no tienen datos no paran a las demás
    let estados: Vec<&str> = v["semillas"].as_array().unwrap().iter().map(|s| s["estado"].as_str().unwrap()).collect();
    assert_eq!(estados, ["ok", "ok", "sin_citas", "no_esta"], "{v}");
    assert_eq!(v["semillas"][0]["titulo"], "Obra inventada W1", "el título lo da OpenAlex");
    // los cuatro caminos, con sus números
    assert_eq!(la(&v, "W10")["motivos"]["la_citan"], json!([0, 1]));
    assert_eq!(la(&v, "W20")["motivos"]["cita_a"], json!([0, 1]));
    assert_eq!(la(&v, "W30")["motivos"]["junto_a"], json!([[0, 2], [1, 1]]));
    assert_eq!((&la(&v, "W40")["motivos"]["compartidas"], &la(&v, "W40")["motivos"]["comparte_con"]), (&json!(3), &json!([[0, 3], [1, 2]])));
    assert!(v["obras"].as_array().unwrap().iter().all(|o| ["la_citan", "cita_a", "junto_a", "comparte_con"].iter().any(|k| !o["motivos"][k].as_array().unwrap().is_empty())), "ninguna sin motivo");
    assert!(la(&v, "W30")["en_biblioteca"].is_i64() && la(&v, "W10")["en_biblioteca"].is_null());
    assert_eq!((la(&v, "W31")["retractado"].as_bool(), la(&v, "W30")["idioma"].as_str()), (Some(true), Some("es")));
    // volver a abrirla no pregunta nada; volver a buscar, solo por lo que no se sabía
    let n = PEDIDAS.load(SeqCst);
    ver(&r, &id).await;
    pedir(&r, "GET", &format!("/api/descubrir/{id}/mapa?orden=anio"), None, None).await;
    assert_eq!(PEDIDAS.load(SeqCst), n);
    // descartar, verlo y deshacer
    hacer(&r, "POST", &format!("/api/descubrir/{id}/descartes"), json!({"obra": "W20"})).await;
    let sin = ver(&r, &id).await;
    assert!(!sin["obras"].as_array().unwrap().iter().any(|o| o["obra"] == "W20") && sin["descartadas"] == 1);
    assert_eq!(la(&sin, "W30")["motivos"]["junto_a"], json!([[0, 1]]), "lo descartado tampoco une");
    assert_eq!(pedir(&r, "GET", &format!("/api/descubrir/{id}/descartes"), None, None).await.json()["obras"][0]["titulo"], "Obra inventada W20");
    hacer(&r, "DELETE", &format!("/api/descubrir/{id}/descartes?obra=W20"), json!({})).await;
    assert_eq!(ver(&r, &id).await["obras"], v["obras"]);
    // seguir desde una sugerencia
    assert_eq!(hacer(&r, "POST", &format!("/api/descubrir/{id}/semillas"), json!({"obras": ["W30"]})).await["nuevas"], 1);
    let v = ver(&r, &id).await;
    assert_eq!((v["pendiente"].as_bool(), v["semillas"][4]["titulo"].as_str()), (Some(true), Some("Obra inventada W30")));
    buscar(&r, &id).await;
    let v = ver(&r, &id).await;
    assert!(v["pendiente"] == false && !v["obras"].as_array().unwrap().iter().any(|o| o["obra"] == "W30"), "ya es semilla");
    // el dibujo: semillas y sugerencias, cada punto unido a algo
    let m = pedir(&r, "GET", &format!("/api/descubrir/{id}/mapa"), None, None).await.json();
    assert_eq!((m["semillas"].as_u64(), m["obras"].as_array().unwrap().len()), (Some(4), m["nodos"].as_array().unwrap().len()));
    let unidos: BTreeSet<i64> = m["aristas"].as_array().unwrap().iter().flat_map(|a| [a["a"].as_i64().unwrap(), a["b"].as_i64().unwrap()]).collect();
    assert!((4..m["nodos"].as_array().unwrap().len() as i64).all(|i| unidos.contains(&i)), "{m}");
    let m = pedir(&r, "GET", &format!("/api/descubrir/{id}/mapa?obras=W10,W40"), None, None).await.json();
    assert_eq!(m["obras"].as_array().unwrap()[4..].iter().map(|x| x.as_str().unwrap()).collect::<BTreeSet<_>>(), BTreeSet::from(["W10", "W40"]), "solo lo que pasa los filtros");
    // nombre y borrado
    hacer(&r, "PUT", &format!("/api/descubrir/{id}"), json!({"nombre": "Otro"})).await;
    assert_eq!(pedir(&r, "GET", "/api/descubrir", None, None).await.json()["colecciones"][0]["nombre"], "Otro");
    hacer(&r, "DELETE", &format!("/api/descubrir/{id}"), json!({})).await;
    assert_eq!(pedir(&r, "GET", &format!("/api/descubrir/{id}"), None, None).await.estado, StatusCode::NOT_FOUND);
}

#[tokio::test]
async fn sin_cupo_usa_crossref_y_luego_se_completa() {
    let _t = TURNO.lock().await;
    let (_, r) = preparado().await;
    let id = hacer(&r, "POST", "/api/descubrir", json!({"nombre": "Sin cupo", "dois": "10.1234/w1 10.7777/libro"})).await["id"].clone();
    SIN_CUPO.store(true, SeqCst);
    let t = buscar(&r, &id).await;
    assert_eq!(t["estado"], "terminada", "{t}");
    let v = ver(&r, &id).await;
    assert!(v["aviso"].as_str().unwrap().contains("Crossref") && v["pendiente"] == true, "{v}");
    assert_eq!(la(&v, "doi:10.1234/w10")["motivos"]["la_citan"], json!([0]));
    assert!(v["obras"].as_array().unwrap().iter().any(|o| o["titulo"] == "Un capítulo sin DOI ninguno"));
    // otra aplicación (sin el enfriamiento) con cupo: las obras pasan a su identificador y no quedan repetidas
    SIN_CUPO.store(false, SeqCst);
    let (_, r) = preparado().await;
    let id = hacer(&r, "POST", "/api/descubrir", json!({"nombre": "Con cupo", "dois": "10.1234/w1 10.7777/libro"})).await["id"].clone();
    buscar(&r, &id).await;
    let v = ver(&r, &id).await;
    assert_eq!((v["semillas"][1]["estado"].as_str(), v["aviso"].as_str()), (Some("crossref"), Some("")), "el libro no está en OpenAlex: valen las referencias de Crossref");
    assert_eq!(la(&v, "W12")["motivos"]["la_citan"], json!([0, 1]), "{v}");
}

#[tokio::test]
async fn sin_red_ensena_lo_guardado_y_lo_dice() {
    let _t = TURNO.lock().await;
    let (app, r) = preparado().await;
    let id = hacer(&r, "POST", "/api/descubrir", json!({"nombre": "x", "dois": "10.1234/w1"})).await["id"].clone();
    buscar(&r, &id).await;
    app.fuentes.fijar_sin_red(true);
    let x = pedir(&r, "POST", &format!("/api/descubrir/{id}/buscar"), Some(json!({})), None).await;
    assert!(x.estado == StatusCode::BAD_REQUEST && x.texto.contains("sin red"), "{}", x.texto);
    let v = ver(&r, &id).await;
    assert!(v["sin_red"] == true && !v["obras"].as_array().unwrap().is_empty());
}

#[tokio::test]
async fn avisa_de_lo_nuevo_cerca_de_una_coleccion() {
    let _t = TURNO.lock().await;
    let (app, r) = preparado().await;
    let id = hacer(&r, "POST", "/api/descubrir", json!({"nombre": "Con avisos", "dois": "10.1234/w1 10.1234/w2"})).await["id"].clone();
    // sin haber buscado no se sabe qué vigilar
    assert_eq!(pedir(&r, "POST", &format!("/api/descubrir/{id}/avisos"), Some(json!({})), None).await.estado, StatusCode::BAD_REQUEST);
    buscar(&r, &id).await;
    let a = hacer(&r, "POST", &format!("/api/descubrir/{id}/avisos"), json!({})).await;
    esperar_tarea(&r, &a["tarea"]).await;
    let n = pedir(&r, "GET", "/api/novedades", None, None).await.json();
    assert_eq!((n["vigilancias"][0]["nombre"].as_str(), n["vigilancias"][0]["nuevas"].as_i64()), (Some("Con avisos"), Some(0)), "la primera vez se toma nota de lo que hay");
    // se borra la nota de W40 como si se acabara de publicar: al mirar, es nueva y dice por qué
    app.bd(|c| { c.execute("DELETE FROM vigiladas", [])?; Ok(()) }).await.unwrap();
    let t = hacer(&r, "POST", &format!("/api/novedades/{}/mirar", a["vigilancia"]), json!({})).await;
    assert_eq!(esperar_tarea(&r, &t["tarea"]).await["resultado"]["nuevas"], 1);
    let o = pedir(&r, "GET", &format!("/api/novedades/{}", a["vigilancia"]), None, None).await.json();
    assert_eq!((o["obras"][0]["titulo"].as_str(), o["obras"][0]["razon"].as_str()), (Some("Obra inventada W40"), Some("Comparte 3 referencias con ellas")));
    assert_eq!(pedir(&r, "GET", "/api/descubrir", None, None).await.json()["colecciones"][0]["nuevas"], 1);
    // se deja de vigilar desde la colección, y borrar la colección se lleva su vigilancia
    hacer(&r, "DELETE", &format!("/api/descubrir/{id}/avisos"), json!({})).await;
    assert!(ver(&r, &id).await["vigilancia"].is_null());
    hacer(&r, "POST", &format!("/api/descubrir/{id}/avisos"), json!({})).await;
    hacer(&r, "DELETE", &format!("/api/descubrir/{id}"), json!({})).await;
    assert!(pedir(&r, "GET", "/api/novedades", None, None).await.json()["vigilancias"].as_array().unwrap().is_empty());
}
