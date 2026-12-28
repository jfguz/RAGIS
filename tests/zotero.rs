//! Zotero en los dos sentidos, contra un Zotero de mentira que cumple las reglas de su API: versiones, tandas y esperas.
mod comun;
use axum::extract::{Path, Query, State};
use axum::http::{HeaderMap, StatusCode};
use axum::response::{IntoResponse, Response};
use axum::routing::get;
use axum::{Json, Router};
use comun::*;
use serde_json::{json, Value};
use std::collections::HashMap;
use std::sync::{Arc, Mutex};

const CLAVE: &str = "clave-de-mentira-0001";

#[derive(Default)]
struct Falso {
    elementos: Vec<Value>,
    version: i64,
    escribe: bool,
    /// (método, ruta) de cada petición.
    pedidas: Vec<(String, String)>,
    /// Cuántas veces dirá «más despacio» antes de atender.
    despacio: usize,
}
type F = Arc<Mutex<Falso>>;

fn suya(h: &HeaderMap) -> bool {
    h.get("zotero-api-key").is_some_and(|k| k == CLAVE) && h.get("zotero-api-version").is_some_and(|v| v == "3")
}

fn elemento(clave: &str, version: i64, mut datos: Value) -> Value {
    (datos["key"], datos["version"]) = (json!(clave), json!(version));
    for (k, v) in [("creators", json!([])), ("tags", json!([])), ("collections", json!([])), ("extra", json!("")), ("abstractNote", json!("")), ("date", json!(""))] {
        if datos.get(k).is_none() {
            datos[k] = v;
        }
    }
    json!({"key": clave, "version": version, "library": {"type": "user"}, "data": datos})
}

async fn lista(State(f): State<F>, h: HeaderMap, Path((_, que)): Path<(i64, String)>, Query(q): Query<HashMap<String, String>>) -> Response {
    let mut f = f.lock().unwrap();
    f.pedidas.push(("GET".into(), que.clone()));
    if !suya(&h) {
        return StatusCode::FORBIDDEN.into_response();
    }
    if f.despacio > 0 {
        f.despacio -= 1;
        return (StatusCode::TOO_MANY_REQUESTS, [("retry-after", "1")]).into_response();
    }
    let todo = if que == "collections" { vec![json!({"key": "COL1", "data": {"name": "Tesis", "parentCollection": false}}), json!({"key": "COL2", "data": {"name": "Capítulo 2", "parentCollection": "COL1"}})] } else { f.elementos.clone() };
    let n = |k: &str| q.get(k).and_then(|x| x.parse::<usize>().ok());
    let trozo: Vec<Value> = todo.iter().skip(n("start").unwrap_or(0)).take(n("limit").unwrap_or(25).min(100)).cloned().collect();
    ([("total-results", todo.len().to_string())], Json(trozo)).into_response()
}

async fn uno(State(f): State<F>, h: HeaderMap, Path((_, clave)): Path<(i64, String)>) -> Response {
    let mut f = f.lock().unwrap();
    f.pedidas.push(("GET".into(), clave.clone()));
    match f.elementos.iter().find(|x| x["key"] == clave.as_str()) {
        _ if !suya(&h) => StatusCode::FORBIDDEN.into_response(),
        Some(x) => Json(x.clone()).into_response(),
        None => StatusCode::NOT_FOUND.into_response(),
    }
}

async fn cambia(State(f): State<F>, h: HeaderMap, Path((_, clave)): Path<(i64, String)>, Json(campos): Json<Value>) -> Response {
    let mut f = f.lock().unwrap();
    f.pedidas.push(("PATCH".into(), format!("{clave} {campos}")));
    if !suya(&h) || !f.escribe {
        return StatusCode::FORBIDDEN.into_response();
    }
    let Some(v) = h.get("if-unmodified-since-version").and_then(|v| v.to_str().ok()).and_then(|v| v.parse::<i64>().ok()) else { return StatusCode::PRECONDITION_REQUIRED.into_response() };
    f.version += 1;
    let nueva = f.version;
    let Some(x) = f.elementos.iter_mut().find(|x| x["key"] == clave.as_str()) else { return StatusCode::NOT_FOUND.into_response() };
    if x["version"].as_i64() != Some(v) {
        return StatusCode::PRECONDITION_FAILED.into_response();
    }
    for (k, v) in campos.as_object().unwrap() {
        if x["data"].get(k).is_none() {
            return (StatusCode::BAD_REQUEST, format!("'{k}' is not a valid field")).into_response();
        }
        x["data"][k] = v.clone();
    }
    (x["version"], x["data"]["version"]) = (json!(nueva), json!(nueva));
    (StatusCode::NO_CONTENT, [("last-modified-version", nueva.to_string())]).into_response()
}

async fn crea(State(f): State<F>, h: HeaderMap, Json(v): Json<Vec<Value>>) -> Response {
    let mut f = f.lock().unwrap();
    f.pedidas.push(("POST".into(), v.len().to_string()));
    if !suya(&h) || !f.escribe {
        return StatusCode::FORBIDDEN.into_response();
    }
    if v.len() > 50 || h.get("zotero-write-token").is_none_or(|t| t.len() != 32) {
        return StatusCode::PAYLOAD_TOO_LARGE.into_response();
    }
    let (mut bien, mut mal) = (json!({}), json!({}));
    for (i, x) in v.into_iter().enumerate() {
        if x["title"].as_str().unwrap_or("").contains("imposible") {
            mal[i.to_string()] = json!({"code": 400, "message": "no me gusta"});
            continue;
        }
        f.version += 1;
        let e = elemento(&format!("NUEVO{:03}", f.elementos.len()), f.version, x);
        bien[i.to_string()] = e.clone();
        f.elementos.push(e);
    }
    Json(json!({"successful": bien, "unchanged": {}, "failed": mal})).into_response()
}

async fn cuenta(State(f): State<F>, h: HeaderMap) -> Response {
    if !suya(&h) {
        return (StatusCode::FORBIDDEN, "Forbidden").into_response();
    }
    let escribe = f.lock().unwrap().escribe;
    Json(json!({"key": CLAVE, "userID": 7, "username": "persona-inventada", "access": {"user": {"library": true, "files": true, "notes": true, "write": escribe}}})).into_response()
}

async fn zotero(elementos: Vec<Value>, escribe: bool) -> (F, String) {
    let f: F = Arc::new(Mutex::new(Falso { elementos, version: 100, escribe, ..Default::default() }));
    let r = Router::new()
        .route("/keys/current", get(cuenta))
        .route("/users/{u}/items/top", get(|s, h, Path(u): Path<i64>, q| lista(s, h, Path((u, "top".into())), q)))
        .route("/users/{u}/collections", get(|s, h, Path(u): Path<i64>, q| lista(s, h, Path((u, "collections".into())), q)))
        .route("/users/{u}/items", axum::routing::post(crea))
        .route("/users/{u}/items/{k}", get(uno).patch(cambia))
        .with_state(f.clone());
    let l = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
    let dir = format!("http://{}", l.local_addr().unwrap());
    tokio::spawn(async move { axum::serve(l, r).await.unwrap() });
    (f, dir)
}

async fn acaba(r: &Router, ruta: &str, cuerpo: Value) -> Value {
    let x = pedir(r, "POST", ruta, Some(cuerpo), None).await;
    assert_eq!(x.estado, 200, "{}", x.texto);
    esperar_tarea(r, &x.json()["tarea"]).await
}

fn articulo(titulo: &str, doi: &str, anio: &str, volumen: &str) -> Value {
    json!({"itemType": "journalArticle", "title": titulo, "DOI": doi, "date": anio, "publicationTitle": "Revista Imaginaria", "volume": volumen, "issue": "", "pages": "", "creators": [{"creatorType": "author", "lastName": "Vera", "firstName": "Ana"}, {"creatorType": "editor", "lastName": "Soto", "firstName": "Luz"}]})
}

async fn documentos(r: &Router) -> Vec<Value> {
    pedir(r, "GET", "/api/documentos", None, None).await.json()["documentos"].as_array().unwrap().clone()
}

/// Un solo recorrido: la dirección de Zotero es una variable de entorno y las pruebas de un archivo corren a la vez.
#[tokio::test]
async fn en_los_dos_sentidos() {
    let mut suyos = vec![
        elemento("AAAA0001", 11, articulo("Uno que cambió allí", "10.5555/uno", "2020", "3")),
        elemento("AAAA0002", 12, articulo("Dos que cambia aquí", "10.5555/dos", "2019", "")),
        elemento("AAAA0003", 13, articulo("Solo en Zotero", "10.5555/tres", "2018-03-01", "9")),
        elemento("AAAA0004", 14, json!({"itemType": "note", "note": "una nota"})),
    ];
    (suyos[0]["data"]["tags"], suyos[0]["data"]["collections"]) = (json!([{"tag": "Vejez"}]), json!(["COL2"]));
    // de relleno: más de una página
    suyos.extend((0..230).map(|i| elemento(&format!("REL{i:05}"), 20, articulo(&format!("Relleno {i}"), &format!("10.5555/relleno.{i}"), "2001", ""))));
    let (falso, dir) = zotero(suyos, true).await;
    std::env::set_var("RAGIS_ZOTERO", &dir);
    let (app, r) = preparar(false).await;
    let bib = "@article{a,title={Uno que cambió allí},author={Vera, Ana},year={2020},journal={Revista Imaginaria},doi={10.5555/uno},volume={3}}
@article{b,title={Dos que cambia aquí},author={Vera, Ana},year={2019},journal={Revista Imaginaria},doi={10.5555/dos}}
@article{c,title={Solo en RAGIS},author={Mora, Eva},year={2022},journal={Otra},doi={10.5555/cuatro}}
@article{d,title={Esto es imposible},author={Mora, Eva},year={2022},journal={Otra},doi={10.5555/cinco}}";
    let x = subir(&r, "/api/importar/bibliografia", &[("mis.bib", bib)]).await;
    assert_eq!(x.estado, 200, "{}", x.texto);
    let id = |v: &[Value], t: &str| v.iter().find(|d| d["titulo"] == t).map(|d| d["id"].as_i64().unwrap());
    let docs = documentos(&r).await;
    let (uno, dos) = (id(&docs, "Uno que cambió allí").unwrap(), id(&docs, "Dos que cambia aquí").unwrap());

    pedir(&r, "PUT", &format!("/api/documentos/{uno}"), Some(json!({"etiquetas": "vejez, tesis / capítulo 2"})), None).await;

    // sin clave no se llama a nadie
    let x = pedir(&r, "POST", "/api/zotero/comparar", None, None).await;
    assert!(x.estado == 400 && x.texto.contains("clave de Zotero"), "{}", x.texto);
    assert!(falso.lock().unwrap().pedidas.is_empty());
    // con una que no vale, lo dice; y la clave no vuelve a salir
    let pon = |k: &str| json!({"zotero_clave": k});
    pedir(&r, "PUT", "/api/ajustes", Some(pon("otra")), None).await;
    assert!(acaba(&r, "/api/zotero/comparar", json!({})).await["mensaje"].as_str().unwrap().contains("no acepta tu clave"));
    let x = pedir(&r, "PUT", "/api/ajustes", Some(pon(CLAVE)), None).await;
    assert!(!x.texto.contains(CLAVE) && x.json()["config"]["zotero_clave"]["configurada"] == true);

    // la primera comparación: lee tres páginas, espera cuando se lo piden y no cambia nada en ningún lado
    falso.lock().unwrap().despacio = 1;
    let antes = documentos(&r).await;
    let t = acaba(&r, "/api/zotero/comparar", json!({})).await;
    assert_eq!((t["estado"].as_str(), t["resultado"]["elementos"].as_i64(), t["resultado"]["iguales"].as_i64()), (Some("terminada"), Some(233), Some(2)), "{t}");
    assert_eq!(documentos(&r).await, antes);
    assert!(falso.lock().unwrap().pedidas.iter().all(|p| p.0 == "GET"));
    let v = pedir(&r, "GET", "/api/zotero", None, None).await.json();
    assert_eq!((v["cuantas"]["solo_zotero"].as_i64(), v["cuantas"]["solo_ragis"].as_i64(), v["cuantas"]["distinto"].is_null(), v["cuenta"]["escribe"].as_bool()), (Some(231), Some(2), true, Some(true)), "{}", v["cuantas"]);

    // cambia cada uno en un lado, y uno en los dos
    {
        let mut f = falso.lock().unwrap();
        (f.elementos[0]["version"], f.elementos[0]["data"]["volume"], f.elementos[0]["data"]["title"]) = (json!(50), json!("4"), json!("Uno, con otro título"));
    }
    pedir(&r, "PUT", &format!("/api/documentos/{uno}"), Some(json!({"titulo": "Uno, corregido aquí", "etiquetas": "vejez, tesis / capítulo 2, sentido"})), None).await;
    pedir(&r, "PUT", &format!("/api/documentos/{dos}"), Some(json!({"paginas": "10-20", "autores": "Vera, Ana María; Mora, Eva"})), None).await;
    acaba(&r, "/api/zotero/comparar", json!({})).await;
    let v = pedir(&r, "GET", "/api/zotero", None, None).await.json();
    let de = |v: &Value, doc: i64| v["diferencias"].as_array().unwrap().iter().find(|d| d["doc_id"] == doc).cloned().unwrap();
    let campo = |d: &Value, c: &str| d["campos"].as_array().unwrap().iter().find(|x| x["campo"] == c).cloned().unwrap_or_default();
    let (a, b) = (de(&v, uno), de(&v, dos));
    assert_eq!((campo(&a, "titulo")["quien"].as_str(), campo(&a, "volumen")["quien"].as_str(), campo(&a, "etiquetas")["quien"].as_str(), a["campos"].as_array().unwrap().len()), (Some("los_dos"), Some("zotero"), Some("ragis"), 3), "{a}");
    assert_eq!((campo(&b, "autores")["quien"].as_str(), campo(&b, "paginas")["quien"].as_str()), (Some("ragis"), Some("ragis")), "{b}");
    assert!(!campo(&a, "etiquetas")["ragis"].as_str().unwrap().contains("capítulo"), "la colección no es una diferencia");

    // se decide: el título de aquí, el volumen de allí, las etiquetas de los dos; del segundo, solo los autores
    let solo = |v: &Value, t: &str| v["diferencias"].as_array().unwrap().iter().find(|d| d["titulo"] == t).map(|d| d["id"].clone()).unwrap();
    let decisiones = json!({"decisiones": [
        {"id": a["id"], "campos": {"titulo": "ragis", "volumen": "zotero", "etiquetas": "los_dos"}},
        {"id": b["id"], "campos": {"autores": "ragis"}},
        {"id": solo(&v, "Solo en Zotero"), "accion": "traer"},
        {"id": solo(&v, "Solo en RAGIS"), "accion": "llevar"},
        {"id": solo(&v, "Esto es imposible"), "accion": "llevar"}]});
    let t = acaba(&r, "/api/zotero/aplicar", decisiones).await;
    let x = &t["resultado"];
    assert_eq!((x["en_ragis"].as_i64(), x["en_zotero"].as_i64(), x["traidas"].as_i64(), x["llevadas"].as_i64(), x["saltadas"].as_array().unwrap().len()), (Some(1), Some(2), Some(1), Some(1), 1), "{t}");
    {
        let f = falso.lock().unwrap();
        let z = |k: &str| f.elementos.iter().find(|x| x["key"] == k).unwrap()["data"].clone();
        let (u, d) = (z("AAAA0001"), z("AAAA0002"));
        assert_eq!((u["title"].as_str(), u["volume"].as_str(), &u["tags"]), (Some("Uno, corregido aquí"), Some("4"), &json!([{"tag": "Vejez"}, {"tag": "sentido"}])));
        // solo lo aprobado: las páginas siguen como estaban, y quien edita no se pierde
        assert_eq!((d["creators"].as_array().unwrap().len(), d["creators"][1]["lastName"].as_str(), d["creators"][2]["creatorType"].as_str(), d["pages"].as_str()), (3, Some("Mora"), Some("editor"), Some("")));
        let n = f.elementos.last().unwrap()["data"].clone();
        assert_eq!((n["itemType"].as_str(), n["title"].as_str(), n["DOI"].as_str(), n["creators"][0]["lastName"].as_str()), (Some("journalArticle"), Some("Solo en RAGIS"), Some("10.5555/cuatro"), Some("Mora")));
        assert!(f.pedidas.iter().all(|p| p.0 != "DELETE"));
    }
    let docs = documentos(&r).await;
    let u = docs.iter().find(|d| d["id"] == uno).unwrap();
    assert_eq!((u["titulo"].as_str(), u["volumen"].as_str(), u["etiquetas"].as_str()), (Some("Uno, corregido aquí"), Some("4"), Some("sentido, tesis / capítulo 2, vejez")));
    assert!(docs.iter().any(|d| d["titulo"] == "Solo en Zotero" && d["volumen"] == "9"));

    // al volver a comparar solo queda lo que no se decidió, y se sabe quién lo cambió
    acaba(&r, "/api/zotero/comparar", json!({})).await;
    let v = pedir(&r, "GET", "/api/zotero", None, None).await.json();
    assert_eq!((v["cuantas"]["distinto"].as_i64(), v["cuantas"]["solo_ragis"].as_i64(), v["cuantas"]["solo_zotero"].as_i64()), (Some(1), Some(1), Some(230)), "{}", v["cuantas"]);
    let b = de(&v, dos);
    assert_eq!((b["campos"].as_array().unwrap().len(), campo(&b, "paginas")["quien"].as_str()), (1, Some("ragis")));

    // lo que cambia después de comparar se salta, en los dos lados
    falso.lock().unwrap().elementos[1]["version"] = json!(999);
    let t = acaba(&r, "/api/zotero/aplicar", json!({"decisiones": [{"id": b["id"], "campos": {"paginas": "ragis"}}]})).await;
    assert!(t["resultado"]["saltadas"][0]["causa"].as_str().unwrap().contains("Cambió en Zotero"), "{t}");
    pedir(&r, "PUT", &format!("/api/documentos/{dos}"), Some(json!({"paginas": "11-21"})), None).await;
    let t = acaba(&r, "/api/zotero/aplicar", json!({"decisiones": [{"id": b["id"], "campos": {"paginas": "zotero"}}]})).await;
    assert!(t["resultado"]["saltadas"][0]["causa"].as_str().unwrap().contains("Cambió en RAGIS"), "{t}");
    assert!(documentos(&r).await.iter().any(|d| d["paginas"] == "11-21"));

    // lo que se borra allí no se borra aquí: se dice
    falso.lock().unwrap().elementos.remove(0);
    acaba(&r, "/api/zotero/comparar", json!({})).await;
    let v = pedir(&r, "GET", "/api/zotero", None, None).await.json();
    assert_eq!((v["cuantas"]["quitado"].as_i64(), de(&v, uno)["clase"].as_str()), (Some(1), Some("quitado")));
    assert!(documentos(&r).await.iter().any(|d| d["id"] == uno));

    // con una clave que solo lee no se escribe; y los datos de un participante no salen
    falso.lock().unwrap().escribe = false;
    app.conexion().unwrap().execute("UPDATE documentos SET propio=1 WHERE id=?", [uno]).unwrap();
    acaba(&r, "/api/zotero/comparar", json!({})).await;
    let v = pedir(&r, "GET", "/api/zotero", None, None).await.json();
    assert!(v["cuantas"]["quitado"].is_null() && !v["diferencias"].as_array().unwrap().iter().any(|d| d["doc_id"] == uno), "{}", v["cuantas"]);
    let n = falso.lock().unwrap().pedidas.len();
    let t = acaba(&r, "/api/zotero/aplicar", json!({"decisiones": [{"id": de(&v, dos)["id"], "campos": {"paginas": "ragis"}}]})).await;
    assert!(t["resultado"]["saltadas"][0]["causa"].as_str().unwrap().contains("solo deja leer"), "{t}");
    assert_eq!(falso.lock().unwrap().pedidas.len(), n, "ni se intenta");

    // sin red, ni comparar
    pedir(&r, "PUT", "/api/ajustes", Some(json!({"modo_sin_red": true})), None).await;
    assert!(pedir(&r, "POST", "/api/zotero/comparar", None, None).await.texto.contains("modo sin red"));
    // y sin clave se vuelve a apagar
    pedir(&r, "PUT", "/api/ajustes", Some(json!({"modo_sin_red": false, "zotero_clave": ""})), None).await;
    assert!(pedir(&r, "POST", "/api/zotero/comparar", None, None).await.texto.contains("Falta tu clave"));
}
