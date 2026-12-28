//! Guardar desde el navegador: lo que hace la extensión y, sobre todo, lo que no puede hacer nadie más con su puerta.
mod comun;
#[path = "comun/banco.rs"]
mod banco;
use axum::{body::Body, http::Request, Router};
use banco::*;
use comun::*;
use http_body_util::BodyExt;
use rust_ragis::biblioteca;
use serde_json::{json, Value};
use tower::ServiceExt;

const EDGE: &str = "chrome-extension://abcdefghijklmnopabcdefghijklmnop";
const FIREFOX: &str = "moz-extension://0f1febbe-d136-41f8-b123-327d5485cfc3";

/// Una petición con las cabeceras que se digan, y ninguna más.
async fn cruda(r: &Router, metodo: &str, ruta: &str, cabeceras: &[(&str, &str)], cuerpo: impl Into<Body>) -> Resp {
    let mut b = Request::builder().method(metodo).uri(ruta);
    for (k, v) in cabeceras {
        b = b.header(*k, *v);
    }
    let res = r.clone().oneshot(b.body(cuerpo.into()).unwrap()).await.unwrap();
    let (estado, cabeceras) = (res.status(), res.headers().clone());
    let bytes = res.into_body().collect().await.unwrap().to_bytes();
    Resp { estado, cabeceras, texto: String::from_utf8_lossy(&bytes).into_owned(), bytes: bytes.to_vec() }
}

async fn extension(r: &Router, ruta: &str, clave: &str, cuerpo: Value) -> Resp {
    cruda(r, "POST", ruta, &[("host", "127.0.0.1:19991"), ("origin", EDGE), ("x-ragis-clave", clave), ("content-type", "application/json")], cuerpo.to_string()).await
}

async fn clave(r: &Router) -> (i64, String) {
    let x = pedir(r, "POST", "/api/navegador/claves", Some(json!({"nombre": "Edge de prueba"})), None).await;
    assert_eq!(x.estado, 200, "{}", x.texto);
    (x.json()["id"].as_i64().unwrap(), x.json()["clave"].as_str().unwrap().to_string())
}

fn pagina(doi: &str) -> Value {
    json!({"titulo": "Obra real inventada sobre la resiliencia", "autores": ["Rosa Real"], "fecha": "2018/03/01", "doi": doi, "revista": "Revista Imaginaria", "idioma": "es", "url": "https://revista.ejemplo.org/a/1"})
}

async fn documentos(r: &Router) -> Vec<Value> {
    pedir(r, "GET", "/api/documentos", None, None).await.json()["documentos"].as_array().unwrap().clone()
}

#[tokio::test]
async fn mira_y_guarda_lo_que_la_persona_acepta() {
    let (app, r) = preparar(false).await;
    let (_, k) = clave(&r).await;
    // sin obras: ¿vale la clave?
    assert_eq!(extension(&r, "/api/navegador/mirar", &k, json!({"obras": []})).await.estado, 200);
    let x = extension(&r, "/api/navegador/mirar", &k, json!({"obras": [pagina("10.5555/real")]})).await.json();
    let o = &x["obras"][0];
    assert_eq!((o["doi_estado"].as_str(), o["ya_esta"].is_null(), o["referencia"]["autores"].as_str()), (Some("verificado"), true, Some("Real, Rosa")), "{o}");
    assert!(documentos(&r).await.is_empty(), "mirar no guarda nada");
    // la persona corrige el título y pone etiquetas y nota
    let mut referencia = o["referencia"].clone();
    referencia["titulo"] = json!("Obra real inventada sobre la resiliencia (corregido)");
    let g = extension(&r, "/api/navegador/guardar", &k, json!({"obras": [{"referencia": referencia, "ids": o["ids"]}], "etiquetas": "Vejez, sentido", "nota": "Para el capítulo 2"})).await.json();
    assert_eq!(g["resultados"][0]["nuevo"], true, "{g}");
    let d = &documentos(&r).await[0];
    assert_eq!((d["titulo"].as_str().unwrap(), d["etiquetas"].as_str().unwrap(), d["notas"].as_str().unwrap()), ("Obra real inventada sobre la resiliencia (corregido)", "sentido, vejez", "Para el capítulo 2"));
    // otra vez: se dice que ya está, y no se duplica ni se pierde nada
    assert_eq!(extension(&r, "/api/navegador/mirar", &k, json!({"obras": [pagina("10.5555/real")]})).await.json()["obras"][0]["ya_esta"], d["id"]);
    let g = extension(&r, "/api/navegador/guardar", &k, json!({"obras": [{"referencia": o["referencia"]}], "etiquetas": "ocio"})).await.json();
    assert_eq!(g["resultados"][0]["nuevo"], false);
    let v = documentos(&r).await;
    assert_eq!((v.len(), v[0]["etiquetas"].as_str().unwrap(), v[0]["titulo"].as_str().unwrap()), (1, "ocio, sentido, vejez", "Obra real inventada sobre la resiliencia (corregido)"));
    // queda en la auditoría, y las claves dicen cuánto se ha guardado con cada una
    let n: i64 = app.bd(|c| Ok(c.query_row("SELECT count(*) FROM auditoria WHERE accion='Guardar desde el navegador'", [], |r| r.get(0))?)).await.unwrap();
    assert_eq!(n, 2);
    let c = pedir(&r, "GET", "/api/navegador/claves", None, None).await;
    assert_eq!((c.json()["claves"][0]["guardadas"].as_i64(), c.json()["claves"][0]["navegador"].as_str()), (Some(1), Some("Chrome o Edge")));
    assert!(!c.texto.contains(&k), "la clave no se vuelve a enseñar");
}

#[tokio::test]
async fn dice_lo_que_falla_en_la_obra() {
    let (_, r) = preparar(false).await;
    let (_, k) = clave(&r).await;
    let mira = |v: Value| { let (r, k) = (r.clone(), k.clone()); async move { extension(&r, "/api/navegador/mirar", &k, json!({"obras": [v]})).await.json()["obras"][0].clone() } };
    // retractado
    let o = mira(json!({"titulo": "Estudio retractado inventado", "fecha": "2015", "autores": ["Real, Rosa"], "doi": "10.5555/retractado"})).await;
    assert_eq!((o["retractado"].as_bool(), o["doi_estado"].as_str()), (Some(true), Some("verificado")), "{o}");
    // el DOI de la página es de otra obra: se dice, y no se mezclan sus datos
    let o = mira(json!({"titulo": "Volcanes de Islandia y sus cenizas", "fecha": "1999", "autores": ["Otra, Luz"], "doi": "10.5555/real"})).await;
    assert_eq!((o["aviso"].as_str(), o["doi_estado"].as_str(), o["referencia"]["revista"].as_str()), (Some("otra_obra"), Some("discrepante"), Some("")), "{o}");
    // si solo se vio escrito en la página, ese DOI no es suyo: se deja sin él
    let o = mira(json!({"titulo": "Volcanes de Islandia y sus cenizas", "fecha": "1999", "autores": ["Otra, Luz"], "doi": "10.5555/real", "doi_de": "texto"})).await;
    assert_eq!((o["referencia"]["doi"].as_str(), o["doi_estado"].as_str()), (Some(""), Some("sin_doi")), "{o}");
    // un título traducido, con el mismo autor y el mismo año, es la misma obra: se enseña cómo está en el registro
    let o = mira(json!({"titulo": "Uma obra inventada em português", "fecha": "2018", "autores": ["Real, Rosa"], "doi": "10.5555/real"})).await;
    assert_eq!((o["doi_estado"].as_str(), o["registro"]["titulo"].as_str()), (Some("verificado"), Some("Obra real inventada sobre la resiliencia")), "{o}");
    // sin DOI en la página, se propone el de Crossref
    let o = mira(json!({"titulo": "Meaning in life in older adults", "fecha": "2020", "autores": ["Pérez, Ana"], "revista": "Revista Imaginaria"})).await;
    assert_eq!((o["propuesta"]["doi"].as_str(), o["propuesta"]["seguro"].as_bool(), o["referencia"]["doi"].as_str()), (Some("10.9/falso"), Some(true), Some("")), "{o}");
}

#[tokio::test]
async fn una_pagina_web_no_puede_llamar() {
    let (_, r) = preparar(false).await;
    let (id, k) = clave(&r).await;
    let cuerpo = json!({"obras": [{"referencia": {"titulo": "Metido por una web"}}]}).to_string();
    // aunque supiera la clave: el navegador dice de dónde viene
    for origen in ["https://malo.ejemplo.org", "null", "http://127.0.0.1:19991", "http://localhost:19991", "chrome-extension://corta", "file://"] {
        for ruta in ["mirar", "guardar", "pdf"] {
            let x = cruda(&r, "POST", &format!("/api/navegador/{ruta}"), &[("host", "127.0.0.1:19991"), ("origin", origen), ("x-ragis-clave", &k), ("content-type", "application/json"), ("x-ragis-peticion", "1")], cuerpo.clone()).await;
            assert_eq!(x.estado, 403, "{origen} {ruta}: {}", x.texto);
            assert!(!x.cabeceras.contains_key("access-control-allow-origin"));
        }
    }
    assert_eq!(cruda(&r, "POST", "/api/navegador/guardar", &[("host", "127.0.0.1:19991"), ("x-ragis-clave", &k), ("content-type", "application/json")], cuerpo.clone()).await.estado, 403, "sin origen");
    // el permiso previo (CORS) que pediría el navegador de una web no se da
    let x = cruda(&r, "OPTIONS", "/api/navegador/guardar", &[("host", "127.0.0.1:19991"), ("origin", "https://malo.ejemplo.org"), ("access-control-request-method", "POST"), ("access-control-request-headers", "x-ragis-clave")], "").await;
    assert!(!x.estado.is_success() && !x.cabeceras.contains_key("access-control-allow-origin"));
    // un nombre de fuera que apunta a este equipo
    assert_eq!(cruda(&r, "POST", "/api/navegador/guardar", &[("host", "malo.ejemplo.org"), ("origin", EDGE), ("x-ragis-clave", &k), ("content-type", "application/json")], cuerpo.clone()).await.estado, 403);
    // ni puede crear una clave, ni verlas, ni anularlas
    for (m, ruta) in [("POST", "/api/navegador/claves".to_string()), ("DELETE", format!("/api/navegador/claves/{id}"))] {
        let x = cruda(&r, m, &ruta, &[("host", "127.0.0.1:19991"), ("origin", "https://malo.ejemplo.org"), ("content-type", "application/json"), ("x-ragis-peticion", "1")], "{\"nombre\":\"x\"}").await;
        assert_eq!(x.estado, 403, "{m} {ruta}");
    }
    assert_eq!(cruda(&r, "GET", "/api/navegador/claves", &[("host", "127.0.0.1:19991"), ("sec-fetch-site", "cross-site")], "").await.estado, 403);
    // otra dirección con lo mismo escrito de otra forma
    assert!(!cruda(&r, "POST", "/api/navegador/%67uardar", &[("host", "127.0.0.1:19991"), ("content-type", "application/json"), ("x-ragis-peticion", "1")], cuerpo).await.estado.is_success());
    assert!(documentos(&r).await.is_empty());
}

#[tokio::test]
async fn la_clave_mala_la_anulada_y_la_de_otro_navegador() {
    let (app, r) = preparar(false).await;
    let (id, k) = clave(&r).await;
    let nada = json!({"obras": []});
    for mala in ["", "x", &"0".repeat(64), &k[1..], &format!("{k}0"), &format!("{} ", &k[..63])] {
        assert_eq!(extension(&r, "/api/navegador/mirar", mala, nada.clone()).await.estado, 401, "{mala}");
    }
    assert_eq!(extension(&r, "/api/navegador/mirar", &k, nada.clone()).await.estado, 200);
    let otro = cruda(&r, "POST", "/api/navegador/mirar", &[("host", "127.0.0.1:19991"), ("origin", FIREFOX), ("x-ragis-clave", &k), ("content-type", "application/json")], nada.to_string()).await;
    assert_eq!(otro.estado, 401);
    assert!(otro.json()["error"].as_str().unwrap().contains("otro navegador"));
    // en la base no está la clave, solo su huella
    let k2 = k.clone();
    assert_eq!(app.bd(move |c| Ok(c.query_row("SELECT count(*) FROM navegador_claves WHERE huella=? OR final=? OR nombre=?", [&k2, &k2, &k2], |r| r.get::<_, i64>(0))?)).await.unwrap(), 0);
    assert_eq!(pedir(&r, "DELETE", &format!("/api/navegador/claves/{id}"), None, None).await.estado, 200);
    assert_eq!(extension(&r, "/api/navegador/mirar", &k, nada).await.estado, 401);
}

#[tokio::test]
async fn la_clave_no_lee_la_biblioteca() {
    let (_, r) = preparar(false).await;
    // con contraseña, para que se vea que la clave no hace de sesión
    pedir(&r, "POST", "/api/referencias", Some(json!({"titulo": "Título reservado de la biblioteca", "autores": "Vera, Ana", "anio": 2020, "doi": "10.5555/real"})), None).await;
    let (_, k) = clave(&r).await;
    let x = pedir(&r, "POST", "/api/clave", Some(json!({"nueva": "una contraseña larga de prueba"})), None).await;
    assert_eq!(x.estado, 200, "{}", x.texto);
    let galleta = x.cabeceras.get("set-cookie").map(|v| v.to_str().unwrap().split(';').next().unwrap().to_string()).unwrap_or_default();
    for ruta in rutas_de_lectura() {
        let x = cruda(&r, "GET", &ruta, &[("host", "127.0.0.1:19991"), ("origin", EDGE), ("x-ragis-clave", &k)], "").await;
        assert!(!x.texto.contains("reservado"), "{ruta}: {}", x.texto);
        assert!(x.estado != 200 || ["/api/sesion"].contains(&ruta.as_str()) || !ruta.starts_with("/api/"), "{ruta} responde a la clave de la extensión");
    }
    for ruta in ["/api/documentos/1", "/api/referencias", "/api/ajustes", "/api/navegador/claves"] {
        let x = cruda(&r, "POST", ruta, &[("host", "127.0.0.1:19991"), ("origin", EDGE), ("x-ragis-clave", &k), ("content-type", "application/json"), ("x-ragis-peticion", "1")], "{}").await;
        assert!(x.estado == 401 || x.estado == 403, "{ruta}: {}", x.estado);
    }
    // con ella sí se guarda, y lo que contesta no enseña cómo está escrito en la biblioteca
    let x = extension(&r, "/api/navegador/mirar", &k, json!({"obras": [pagina("10.5555/real")]})).await;
    assert!(x.estado == 200 && !x.texto.contains("reservado") && x.json()["obras"][0]["ya_esta"].is_i64(), "{}", x.texto);
    let x = extension(&r, "/api/navegador/guardar", &k, json!({"obras": [{"referencia": x.json()["obras"][0]["referencia"]}]})).await;
    assert!(x.estado == 200 && !x.texto.contains("reservado"), "{}", x.texto);
    // y una sesión abierta no abre la puerta de la extensión
    let x = pedir(&r, "POST", "/api/navegador/guardar", Some(json!({"obras": []})), Some(&galleta)).await;
    assert_eq!(x.estado, 403, "{}", x.texto);
}

#[tokio::test]
async fn cuerpos_enormes_y_html_en_los_datos() {
    let (_, r) = preparar(false).await;
    let (_, k) = clave(&r).await;
    let enorme = json!({"obras": [{"titulo": "x".repeat(2 << 20)}]});
    for ruta in ["mirar", "guardar"] {
        let x = extension(&r, &format!("/api/navegador/{ruta}"), &k, enorme.clone()).await;
        assert_eq!(x.estado, 413, "{ruta}: {}", x.texto);
    }
    // sin clave no se llega a leer el cuerpo
    assert_eq!(extension(&r, "/api/navegador/mirar", "x", enorme).await.estado, 401);
    let muchas: Vec<Value> = (0..51).map(|_| pagina("")).collect();
    assert_eq!(extension(&r, "/api/navegador/mirar", &k, json!({"obras": muchas})).await.estado, 400);
    for roto in ["", "{", "[3]", "{\"obras\": 3}", "{\"obras\": [{\"autores\": \"no es una lista\"}]}"] {
        let x = cruda(&r, "POST", "/api/navegador/mirar", &[("host", "127.0.0.1:19991"), ("origin", EDGE), ("x-ragis-clave", &k), ("content-type", "application/json")], roto).await;
        assert!(x.estado.is_client_error(), "{roto}: {}", x.estado);
        assert!(x.json()["error"].is_string());
    }
    // HTML, guiones y caracteres que engañan, tanto al mirar como al guardar
    let malo = json!({"titulo": "<script>alert(1)</script>Un <b>título</b><img src=x onerror=alert(1)> &lt;svg onload=alert(1)&gt;con\u{202e} trampa", "autores": ["<i>Vera</i>, Ana<script>x()</script>"], "fecha": "2020", "revista": "<a href=\"javascript:alert(1)\">Revista</a>", "url": "javascript:alert(1)", "resumen": "<style>*{}</style>Texto\u{0} llano"});
    let v = extension(&r, "/api/navegador/mirar", &k, json!({"obras": [malo]})).await.json()["obras"][0]["referencia"].clone();
    assert_eq!((v["titulo"].as_str().unwrap(), v["autores"].as_str().unwrap(), v["revista"].as_str().unwrap(), v["otro_id"].as_str().unwrap_or(""), v["resumen"].as_str().unwrap()), ("Un título con trampa", "Vera, Ana", "Revista", "", "Texto llano"));
    let cruda_ = json!({"titulo": "<script>alert(1)</script>Directo <b>a guardar</b>", "autores": "<img src=x onerror=alert(1)>Vera, Ana", "anio": 99999, "tipo": "loquesea", "otro_id": "javascript:alert(1)", "clave": "x\"y", "doi": "10.5555/<b>x</b>"});
    assert_eq!(extension(&r, "/api/navegador/guardar", &k, json!({"obras": [{"referencia": cruda_, "pdf_url": "file:///etc/passwd"}], "etiquetas": "<b>uno</b>, dos", "nota": "nota\u{7}"})).await.estado, 200);
    let d = documentos(&r).await[0].clone();
    assert_eq!((d["titulo"].as_str().unwrap(), d["autores"].as_str().unwrap(), d["anio"].is_null(), d["clase"].as_str().unwrap(), d["etiquetas"].as_str().unwrap(), d["notas"].as_str().unwrap()), ("Directo a guardar", "Vera, Ana", true, "article", "dos, uno", "nota"));
    // sin título no hay nada que guardar, y se dice
    assert!(extension(&r, "/api/navegador/guardar", &k, json!({"obras": [{"referencia": {"titulo": " <b></b> "}}]})).await.json()["resultados"][0]["error"].is_string());
}

async fn manda_pdf(r: &Router, ruta: &str, k: &str, contenido: &[u8]) -> Resp {
    let mut c = b"--L\r\nContent-Disposition: form-data; name=\"archivo\"; filename=\"../../art<i>culo\"\r\nContent-Type: application/pdf\r\n\r\n".to_vec();
    c.extend_from_slice(contenido);
    c.extend_from_slice(b"\r\n--L--\r\n");
    cruda(r, "POST", ruta, &[("host", "127.0.0.1:19991"), ("origin", EDGE), ("x-ragis-clave", k), ("content-type", "multipart/form-data; boundary=L")], c).await
}

#[tokio::test]
async fn el_pdf_que_la_persona_tiene_abierto() {
    let (app, r) = preparar(false).await;
    let (_, k) = clave(&r).await;
    let g = extension(&r, "/api/navegador/guardar", &k, json!({"obras": [{"referencia": {"titulo": TEXTO_PDF, "autores": "Vera, Ana", "anio": 2020}}]})).await.json();
    let id = g["resultados"][0]["id"].as_i64().unwrap();
    assert_eq!(manda_pdf(&r, &format!("/api/navegador/pdf?doc={id}"), &k, b"<html>Inicia sesion</html>").await.estado, 400);
    let x = manda_pdf(&r, &format!("/api/navegador/pdf?doc={id}"), &k, &pdf_minimo(TEXTO_PDF)).await;
    assert_eq!(x.estado, 200, "{}", x.texto);
    let d = app.bd(move |c| biblioteca::obtener(c, id)).await.unwrap();
    assert_ne!(d.tipo, "referencia");
    // la segunda vez no lo cambia
    assert_eq!(manda_pdf(&r, &format!("/api/navegador/pdf?doc={id}"), &k, &pdf_minimo("Otro texto distinto")).await.json()["ya_tenia"], true);
    assert_eq!(manda_pdf(&r, "/api/navegador/pdf?doc=9999", &k, &pdf_minimo(TEXTO_PDF)).await.estado, 404);
    // suelto: los datos salen del propio PDF
    let x = manda_pdf(&r, "/api/navegador/pdf", &k, &pdf_minimo("Un texto suelto sobre la memoria de las personas mayores en Montevideo.")).await;
    assert!(x.estado == 200 && x.json()["nuevo"] == true, "{}", x.texto);
    assert_eq!(manda_pdf(&r, "/api/navegador/pdf", "mala", &pdf_minimo(TEXTO_PDF)).await.estado, 401);
}

#[tokio::test]
async fn restaurar_una_copia_no_revive_una_clave_anulada() {
    let (app, r) = preparar(false).await;
    let (id, k) = clave(&r).await;
    let copia = pedir(&r, "POST", "/api/respaldos", None, None).await.json();
    let nombre = copia["respaldo"]["nombre"].as_str().unwrap().to_string();
    pedir(&r, "DELETE", &format!("/api/navegador/claves/{id}"), None, None).await;
    let (_, nueva) = clave(&r).await;
    let x = pedir(&r, "POST", &format!("/api/respaldos/{nombre}/restaurar"), None, None).await;
    assert_eq!(x.estado, 200, "{}", x.texto);
    assert_eq!(extension(&r, "/api/navegador/mirar", &k, json!({"obras": []})).await.estado, 401);
    assert_eq!(extension(&r, "/api/navegador/mirar", &nueva, json!({"obras": []})).await.estado, 200);
    drop(app);
}

#[tokio::test]
async fn en_equipos_hace_lo_que_pueda_quien_la_creo() {
    let (b, admin) = Banco::nuevo().await;
    let (blanca, s_blanca) = b.persona(&admin, "Blanca").await;
    let (dario, s_dario) = b.persona(&admin, "Dario").await;
    let p = b.proyecto(&admin, "Vejez", blanca).await;
    let otro = b.proyecto(&admin, "Otro", blanca).await;
    assert_eq!(b.anadir(&s_blanca, p, "Dario", "revision").await.estado, 200);
    let crear = |s: String, p: i64| { let b = &b; async move { b.pide("POST", &format!("/p/{p}/api/navegador/claves"), Some(json!({"nombre": "Edge"})), &s).await } };
    let k = crear(s_blanca.clone(), p).await.json()["clave"].as_str().unwrap().to_string();
    let guardar = |p: i64, k: String, t: &str| {
        let (r, t) = (b.r.clone(), t.to_string());
        async move { cruda(&r, "POST", &format!("{BASE}/p/{p}/api/navegador/guardar"), &[("host", "127.0.0.1:19990"), ("origin", EDGE), ("x-ragis-clave", &k), ("content-type", "application/json")], json!({"obras": [{"referencia": {"titulo": t}}]}).to_string()).await }
    };
    let x = guardar(p, k.clone(), "Desde el navegador de Blanca").await;
    assert_eq!(x.estado, 200, "{}", x.texto);
    // solo en su proyecto, y sin decir cuáles hay
    assert_eq!(guardar(otro, k.clone(), "x").await.estado, 401);
    assert_eq!(guardar(999, k.clone(), "x").await.estado, 401);
    // no lee el proyecto ni la administración
    for ruta in [format!("/p/{p}/api/documentos"), format!("/p/{p}/"), "/api/equipos/proyectos".into(), format!("/p/{p}/api/navegador/claves")] {
        let x = cruda(&b.r, "GET", &format!("{BASE}{ruta}"), &[("host", "127.0.0.1:19990"), ("origin", EDGE), ("x-ragis-clave", &k)], "").await;
        assert!(!x.estado.is_success() && !x.texto.contains("navegador de Blanca"), "{ruta}: {}", x.estado);
    }
    // quien no puede tocar la biblioteca no crea claves
    assert_eq!(crear(s_dario.clone(), p).await.estado, 403);
    let cambia = |permisos: Value| { let (b, s) = (&b, s_blanca.clone()); async move { b.pide("PUT", &format!("/api/equipos/proyectos/{p}/miembros/{dario}"), Some(json!({"rol": "asistencia", "permisos": permisos})), &s).await } };
    let x = cambia(json!(["biblioteca", "revision"])).await;
    assert_eq!(x.estado, 200, "{}", x.texto);
    let kd = crear(s_dario.clone(), p).await.json()["clave"].as_str().unwrap().to_string();
    assert_eq!(guardar(p, kd.clone(), "Desde el navegador de Dario").await.estado, 200);
    // cada quien ve las suyas
    let ve = b.pide("GET", &format!("/p/{p}/api/navegador/claves"), None, &s_dario).await.json();
    assert_eq!(ve["claves"].as_array().unwrap().len(), 1);
    let de_blanca = b.pide("GET", &format!("/p/{p}/api/navegador/claves"), None, &s_blanca).await.json()["claves"][0]["id"].as_i64().unwrap();
    assert_eq!(b.pide("DELETE", &format!("/p/{p}/api/navegador/claves/{de_blanca}"), None, &s_dario).await.estado, 404);
    // si pierde el permiso, su clave lo pierde también; y si deja el proyecto, se anula
    assert_eq!(cambia(json!(["revision"])).await.estado, 200);
    assert_eq!(guardar(p, kd.clone(), "x").await.estado, 403);
    assert_eq!(cambia(json!(["biblioteca"])).await.estado, 200);
    assert_eq!(b.pide("DELETE", &format!("/api/equipos/proyectos/{p}/miembros/{dario}"), None, &s_blanca).await.estado, 200);
    assert_eq!(guardar(p, kd.clone(), "x").await.estado, 401);
    b.anadir(&s_blanca, p, "Dario", "direccion").await;
    assert_eq!(guardar(p, kd, "x").await.estado, 401, "al volver, la de antes no revive");
    // con la cuenta desactivada, tampoco
    assert_eq!(b.pide("PUT", &format!("/api/equipos/personas/{blanca}"), Some(json!({"activa": false})), &admin).await.estado, 200);
    assert_eq!(guardar(p, k, "x").await.estado, 401);
    let registro = b.pide("GET", &format!("/p/{p}/api/auditoria"), None, &admin).await;
    assert_ne!(registro.estado, 200, "quien administra no ve el proyecto");
    let con = rust_ragis::db::abrir(&b.raiz.join(format!("equipos/proyectos/{p}/datos/ragis.sqlite"))).unwrap();
    let quien: Vec<String> = con.prepare("SELECT persona FROM auditoria WHERE accion='Guardar desde el navegador' ORDER BY id").unwrap().query_map([], |r| r.get(0)).unwrap().collect::<Result<_, _>>().unwrap();
    assert_eq!(quien, ["Blanca", "Dario"]);
}
