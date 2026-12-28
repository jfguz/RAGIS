//! Varias personas a la vez en el servidor de equipos: cambios que se pisan, qué se sabe de las demás, qué queda escrito de lo
//! que se niega y a quién deja fuera quien prueba contraseñas.
#[path = "comun/banco.rs"]
mod banco;
mod comun;
use axum::{body::Body, extract::ConnectInfo, http::Request};
use banco::*;
use comun::*;
use http_body_util::BodyExt;
use rust_ragis::equipos::{freno::DeDonde, servidor, Ajustes, Equipos};
use serde_json::{json, Value};
use std::sync::Arc;
use tower::ServiceExt;

/// Un cambio que dice de cuándo es lo que la persona tenía delante.
async fn cambia(b: &Banco, ruta: &str, cuerpo: Value, sesion: &str, visto: &str) -> Resp {
    let q = Request::builder().method("PUT").uri(format!("{BASE}{ruta}")).header("x-ragis-peticion", "1").header("cookie", sesion).header("content-type", "application/json").header("x-ragis-visto", visto);
    let r = b.r.clone().oneshot(q.body(Body::from(cuerpo.to_string())).unwrap()).await.unwrap();
    let (estado, cabeceras) = (r.status(), r.headers().clone());
    let bytes = r.into_body().collect().await.unwrap().to_bytes().to_vec();
    Resp { estado, cabeceras, texto: String::from_utf8_lossy(&bytes).into_owned(), bytes }
}

fn hora(x: &Resp) -> String {
    assert_eq!(x.estado, 200, "{}", x.texto);
    x.cabeceras["x-ragis-hora"].to_str().unwrap().to_string()
}

#[tokio::test(flavor = "multi_thread")]
async fn nadie_borra_sin_saberlo_lo_de_otra_persona() {
    let (b, admin) = Banco::nuevo().await;
    let (ana, s_ana) = b.persona(&admin, "Ana").await;
    let (_, s_eva) = b.persona(&admin, "Eva").await;
    let p = b.proyecto(&admin, "Uno", ana).await;
    b.anadir(&s_ana, p, "Eva", "investigacion").await;
    let api = |r: &str| format!("/p/{p}/api/{r}");
    let x = subir_como(&b.r, &format!("{BASE}{}", api("subir")), &[("soler.md", DOC1), ("soledad.md", DOC2)], &s_ana).await;
    assert_eq!(x.estado, 200, "{}", x.texto);
    let todos = b.pide("GET", &api("documentos"), None, &s_ana).await.json();
    let docs = [id_por_titulo(&todos, "Sentido de vida"), id_por_titulo(&todos, "soledad")];
    let col = |id: &str| json!({"id": id, "nombre": id, "pregunta": "¿Cuántos?"});
    let m = b.pide("POST", &api("matrices"), Some(json!({"nombre": "Una", "columnas": [col("n"), col("m")], "documentos": docs})), &s_ana).await;
    assert_eq!(m.estado, 200, "{}", m.texto);
    let una = api(&format!("matrices/{}", b.pide("GET", &api("matrices"), None, &s_ana).await.json()["matrices"][0]["id"]));
    let matriz = b.pide("GET", &una, None, &s_ana).await;
    let columna = |i: usize| matriz.json()["columnas"][i]["id"].as_str().unwrap().to_string();
    let (n, otra) = (columna(0), columna(1));
    let celda = format!("{una}/celda");
    let pone = |doc: i64, col: &str, v: &str| json!({"documento": doc, "columna": col, "valor": v});

    // las dos abren la matriz; Eva escribe una celda y Ana, con lo de antes delante, la misma
    let (de_ana, de_eva) = (hora(&matriz), hora(&b.pide("GET", &una, None, &s_eva).await));
    let x = cambia(&b, &celda, pone(docs[0], &n, "de Eva"), &s_eva, &de_eva).await;
    assert_eq!(x.estado, 200, "{}", x.texto);
    let x = cambia(&b, &celda, pone(docs[0], &n, "de Ana"), &s_ana, &de_ana).await;
    assert_eq!(x.estado, 409, "{}", x.texto);
    assert_eq!(x.json(), json!({"error": "Eva lo cambió hace un momento, después de que abrieras esta página.", "choque": true}));
    let ahora = b.pide("GET", &una, None, &s_ana).await;
    assert!(ahora.texto.contains("de Eva") && !ahora.texto.contains("de Ana"), "no se aplicó nada");
    // otra fila u otra columna de la misma matriz no chocan, ni Eva consigo misma
    for (doc, col) in [(docs[1], &n), (docs[0], &otra)] {
        let x = cambia(&b, &celda, pone(doc, col, "a la vez"), &s_ana, &de_ana).await;
        assert_eq!(x.estado, 200, "{}", x.texto);
    }
    assert_eq!(cambia(&b, &celda, pone(docs[0], &n, "de Eva, otra vez"), &s_eva, &de_eva).await.estado, 200);
    // si aun así quiere guardar lo suyo, se guarda; y entonces quien no lo sabe es Eva
    assert_eq!(cambia(&b, &celda, pone(docs[0], &n, "de Ana"), &s_ana, "siempre").await.estado, 200);
    assert!(b.pide("GET", &una, None, &s_ana).await.texto.contains("de Ana"));
    assert_eq!(cambia(&b, &celda, pone(docs[0], &n, "de Eva"), &s_eva, &de_eva).await.estado, 409);
    let nueva = hora(&b.pide("GET", &una, None, &s_eva).await);
    assert_eq!(cambia(&b, &celda, pone(docs[0], &n, "tras verlo"), &s_eva, &nueva).await.estado, 200, "tras volver a leer, pasa");

    // un documento: las notas y la marca de favorito son cosas distintas; un cambio rechazado no cuenta
    let doc = api(&format!("documentos/{}", docs[0]));
    let leido = hora(&b.pide("GET", &doc, None, &s_ana).await);
    assert_eq!(cambia(&b, &doc, json!({"notas": "de Eva"}), &s_eva, &leido).await.estado, 200);
    assert_eq!(cambia(&b, &doc, json!({"favorito": true}), &s_ana, &leido).await.estado, 200);
    assert_eq!(cambia(&b, &doc, json!({"notas": "de Ana"}), &s_ana, &leido).await.estado, 409);
    let mala = cambia(&b, &celda, pone(docs[1], "no-existe", "x"), &s_eva, "siempre").await;
    assert!(mala.estado.is_client_error(), "{}", mala.texto);
    let igual = cambia(&b, &celda, pone(docs[1], "no-existe", "x"), &s_ana, &leido).await;
    assert_eq!((igual.estado, &igual.texto), (mala.estado, &mala.texto));
    // sin decir de cuándo es lo suyo (un programa propio, por ejemplo) no se le pregunta
    assert_eq!(b.pide("PUT", &doc, Some(json!({"notas": "de un guion"})), &s_ana).await.estado, 200);
    // lo que falla no trae hora
    assert!(!b.pide("GET", &api("documentos/999"), None, &s_ana).await.cabeceras.contains_key("x-ragis-hora"));
}

#[tokio::test(flavor = "multi_thread")]
async fn de_dos_a_la_vez_solo_pasa_una() {
    let (b, admin) = Banco::nuevo().await;
    let (ana, s_ana) = b.persona(&admin, "Ana").await;
    let (_, s_eva) = b.persona(&admin, "Eva").await;
    let p = b.proyecto(&admin, "Uno", ana).await;
    b.anadir(&s_ana, p, "Eva", "investigacion").await;
    let x = b.pide("POST", &format!("/p/{p}/api/memos"), Some(json!({"titulo": "Una nota", "texto": "al empezar"})), &s_ana).await;
    assert_eq!(x.estado, 200, "{}", x.texto);
    let lista = format!("/p/{p}/api/memos");
    let memos = || b.pide("GET", &lista, None, &s_ana);
    let ruta = format!("/p/{p}/api/memos/{}", memos().await.json()["memos"][0]["id"]);
    for i in 0..15 {
        let leido = hora(&memos().await);
        let de = |quien: &str| json!({"titulo": "Una nota", "texto": format!("{quien} {i}")});
        let (a, e) = tokio::join!(cambia(&b, &ruta, de("Ana"), &s_ana, &leido), cambia(&b, &ruta, de("Eva"), &s_eva, &leido));
        let (gana, pierde) = if a.estado == 200 { ("Ana", &e) } else { ("Eva", &a) };
        assert_eq!([a.estado.as_u16(), e.estado.as_u16()].iter().sum::<u16>(), 609, "una pasa y la otra no: {} · {}", a.texto, e.texto);
        assert_eq!(pierde.json()["choque"], true);
        let texto = memos().await.texto;
        assert!(texto.contains(&format!("{gana} {i}")), "queda lo de quien pasó ({gana} {i}): {texto}");
    }
}

#[tokio::test(flavor = "multi_thread")]
async fn lo_que_decide_cada_persona_no_choca_y_en_personal_nada_cambia() {
    let (b, admin) = Banco::nuevo().await;
    let (ana, s_ana) = b.persona(&admin, "Ana").await;
    let (_, s_eva) = b.persona(&admin, "Eva").await;
    let p = b.proyecto(&admin, "Uno", ana).await;
    b.anadir(&s_ana, p, "Eva", "revision").await;
    let api = |r: &str| format!("/p/{p}/api/{r}");
    let rev = b.pide("POST", &api("revisiones"), Some(json!({"nombre": "Una", "pregunta": "¿?"})), &s_ana).await.json()["revision"]["id"].as_i64().unwrap();
    let regs = json!([{"titulo": "Propósito y salud en la vejez", "autores": "Soler, M.", "anio": 2020, "doi": "10.1/uno"}]);
    assert_eq!(b.pide("POST", &api(&format!("revisiones/{rev}/importar")), Some(json!({"registros": regs, "fuente": "OpenAlex"})), &s_ana).await.estado, 200);
    let lista = b.pide("GET", &api(&format!("revisiones/{rev}/registros")), None, &s_ana).await;
    let (leido, reg) = (hora(&lista), lista.json()["registros"][0]["id"].as_i64().unwrap());
    let segundo = api(&format!("registros/{reg}/segundo"));
    // quien criba segundo no se entera, por un aviso, de que la otra persona ya decidió
    for (s, quien) in [(&s_ana, "Ana"), (&s_eva, "Eva")] {
        let x = cambia(&b, &segundo, json!({"revisor": quien, "fase": "ta", "decision": "incluir"}), s, &leido).await;
        assert_ne!(x.estado, 409, "{quien}: {}", x.texto);
    }
    // la revisión en sí es de todas
    let rev = api(&format!("revisiones/{rev}"));
    let mut r = b.pide("GET", &rev, None, &s_ana).await.json()["revision"].clone();
    r["pregunta"] = json!("¿Otra?");
    let x = cambia(&b, &rev, r.clone(), &s_eva, &leido).await;
    assert_eq!(x.estado, 200, "{}", x.texto);
    assert_eq!(cambia(&b, &rev, r, &s_ana, &leido).await.estado, 409);

    let (_, personal) = preparar(false).await;
    let x = pedir(&personal, "GET", "/api/documentos", None, None).await;
    assert!(x.estado == 200 && !x.cabeceras.contains_key("x-ragis-hora"));
}

#[tokio::test(flavor = "multi_thread")]
async fn los_correos_y_permisos_solo_los_ve_quien_lleva_las_personas() {
    let (b, admin) = Banco::nuevo().await;
    let (ana, s_ana) = b.persona(&admin, "Ana").await;
    let (eva, s_eva) = b.persona(&admin, "Eva").await;
    let p = b.proyecto(&admin, "Uno", ana).await;
    b.anadir(&s_ana, p, "Eva", "revision").await;
    let ve = |s: String| { let b = &b; async move { b.pide("GET", &format!("/api/equipos/proyectos/{p}/miembros"), None, &s).await.json()["miembros"].clone() } };
    let de = |v: &Value, id: i64| v.as_array().unwrap().iter().find(|m| m["id"] == id).unwrap().clone();
    let v = ve(s_eva.clone()).await;
    assert_eq!(de(&v, ana), json!({"id": ana, "nombre": "Ana", "rol": "direccion", "activa": true}));
    assert_eq!((&de(&v, eva)["correo"], &de(&v, eva)["permisos"]), (&json!("eva@ejemplo.org"), &json!(["revision"])), "lo suyo, sí");
    for s in [&s_ana, &admin] {
        let v = ve(s.clone()).await;
        assert_eq!((&de(&v, eva)["correo"], &de(&v, eva)["permisos"]), (&json!("eva@ejemplo.org"), &json!(["revision"])));
    }
    // si le dan «Personas», pasa a verlo
    b.pide("PUT", &format!("/api/equipos/proyectos/{p}/miembros/{eva}"), Some(json!({"rol": "revision", "permisos": ["revision", "equipo"]})), &s_ana).await;
    assert_eq!(de(&ve(s_eva.clone()).await, ana)["correo"], "ana@ejemplo.org");
    // quien no está en el proyecto no ve nada
    let (_, s_leo) = b.persona(&admin, "Leo").await;
    assert_eq!(b.pide("GET", &format!("/api/equipos/proyectos/{p}/miembros"), None, &s_leo).await.estado, 404);
}

#[tokio::test(flavor = "multi_thread")]
async fn lo_que_se_niega_queda_escrito_una_vez() {
    let (b, admin) = Banco::nuevo().await;
    let (ana, s_ana) = b.persona(&admin, "Ana").await;
    let (_, s_eva) = b.persona(&admin, "Eva").await;
    let p = b.proyecto(&admin, "Uno", ana).await;
    b.anadir(&s_ana, p, "Eva", "revision").await;
    b.pide("POST", &format!("/p/{p}/api/propios"), Some(json!({"titulo": "Entrevista", "texto": "Marta cuenta que el coro del barrio le devolvió las ganas de salir."})), &s_ana).await;
    for i in 0..3 {
        for (m, ruta) in [("GET", format!("/p/{p}/api/datos/{i}/filas")), ("POST", format!("/p/{p}/api/importar/carpeta")), ("GET", "/api/equipos/registro".into()), ("PUT", format!("/api/equipos/personas/{i}")), ("POST", format!("/api/equipos/proyectos/{p}/miembros"))] {
            let cuerpo = (m != "GET").then(|| json!({"ruta": "/etc", "correo": "x@ejemplo.org", "rol": "revision", "admin": true}));
            assert_eq!(b.pide(m, &ruta, cuerpo, &s_eva).await.estado, 403, "{m} {ruta}");
        }
    }
    // lo que no es falta de permiso no se anota: algo que no existe, un proyecto ajeno o una petición sin sesión
    b.pide("GET", &format!("/p/{p}/api/documentos/999"), None, &s_eva).await;
    b.pide("GET", "/p/77/api/datos", None, &s_eva).await;
    b.pide("GET", "/api/equipos/registro", None, "").await;
    let r = b.pide("GET", "/api/equipos/registro", None, &admin).await.json();
    let mut v: Vec<(String, String)> = r["anotaciones"].as_array().unwrap().iter().filter(|x| x["accion"] == "Intento sin permiso").map(|x| (x["persona"].as_str().unwrap().into(), x["ruta"].as_str().unwrap().into())).collect();
    v.sort();
    let esperado = ["GET /api/equipos/registro".to_string(), "PUT /api/equipos/personas/{id}".into(), format!("proyecto {p} · GET /api/datos/{{id}}/filas"), format!("proyecto {p} · POST /api/equipos/proyectos/{{id}}/miembros"), format!("proyecto {p} · POST /api/importar/carpeta")];
    assert_eq!(v, esperado.map(|x| ("Eva".to_string(), x)));
    assert_eq!(r["estado"]["rota_en"], Value::Null);
}

async fn entra(b: &Banco, desde: &str, dicha: &str, clave: &str) -> u16 {
    let mut q = Request::builder().method("POST").uri(format!("{BASE}/api/equipos/entrar")).header("x-ragis-peticion", "1").header("content-type", "application/json").header("x-forwarded-for", dicha).body(Body::from(json!({"correo": "ana@ejemplo.org", "clave": clave}).to_string())).unwrap();
    q.extensions_mut().insert(ConnectInfo(DeDonde(format!("{desde}:5000").parse().unwrap())));
    b.r.clone().oneshot(q).await.unwrap().status().as_u16()
}

#[tokio::test(flavor = "multi_thread")]
async fn quien_ataca_desde_su_equipo_no_deja_fuera_a_la_victima() {
    let (b, admin) = Banco::nuevo().await;
    b.persona(&admin, "Ana").await;
    for i in 0..5 {
        // cambiar la cabecera no da más intentos: sin proxy declarado no se mira
        assert_eq!(entra(&b, "10.0.0.66", &format!("9.9.9.{i}"), "no es esta clave").await, 401);
    }
    assert_eq!(entra(&b, "10.0.0.66", "9.9.9.9", CLAVE).await, 429, "quien ataca, ni con la buena");
    assert_eq!(entra(&b, "10.0.0.7", "", CLAVE).await, 200, "quien está en su equipo entra");
    assert_eq!(entra(&b, "10.0.0.66", "", CLAVE).await, 429, "y eso no le abre la puerta a quien ataca");
    // desde muchos sitios: el tope de una hora sí cierra para todas, y otra invitación lo quita
    b.e.conexion().unwrap().execute("WITH RECURSIVE n(i) AS (SELECT 0 UNION ALL SELECT i+1 FROM n WHERE i<44) INSERT INTO intentos SELECT 'ana@ejemplo.org', 'sitio ' || (i/4), strftime('%s','now') FROM n", []).unwrap();
    assert_eq!(entra(&b, "10.0.0.7", "", CLAVE).await, 429);
    let codigo = b.pide("POST", "/api/equipos/personas/2/invitacion", Some(json!({})), &admin).await.json()["invitacion"].as_str().unwrap().to_string();
    b.aceptar(&codigo).await;
    assert_eq!(entra(&b, "10.0.0.7", "", CLAVE).await, 200);
}

/// Un servidor de verdad, con su conexión: detrás de un proxy declarado cada persona llega con su dirección.
#[tokio::test(flavor = "multi_thread")]
async fn detras_de_un_proxy_declarado_y_con_una_base_de_antes() {
    let raiz = std::env::temp_dir().join(format!("rr-equipos-{}", rust_ragis::util::unico()));
    std::fs::create_dir_all(raiz.join("equipos")).unwrap();
    std::fs::write(raiz.join("equipos/servidor.json"), r#"{"proxy": "127.0.0.1"}"#).unwrap();
    // una base de antes, con su tabla de bloqueos y alguien bloqueado
    rusqlite::Connection::open(raiz.join("equipos/equipos.sqlite")).unwrap().execute_batch("CREATE TABLE fallos(correo TEXT PRIMARY KEY, veces INTEGER NOT NULL, hasta INTEGER NOT NULL, fecha INTEGER NOT NULL); INSERT INTO fallos VALUES ('ana@ejemplo.org', 3, 0, 1);").unwrap();
    let e = Arc::new(Equipos::crear(&raiz).unwrap());
    {
        let mut con = e.conexion().unwrap();
        let id = rust_ragis::equipos::personas::crear(&con, "Ana", "ana@ejemplo.org", true).unwrap();
        let codigo = rust_ragis::equipos::personas::invitar(&con, id).unwrap();
        rust_ragis::equipos::personas::aceptar(&mut con, &codigo, CLAVE).unwrap();
    }
    let escucha = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
    let puerto = escucha.local_addr().unwrap().port();
    let r = servidor::router(e).into_make_service_with_connect_info::<DeDonde>();
    tokio::spawn(async move { axum::serve(escucha, r).await });
    let entra = |dicha: &'static str, clave: &'static str| async move {
        use tokio::io::{AsyncReadExt, AsyncWriteExt};
        let cuerpo = json!({"correo": "ana@ejemplo.org", "clave": clave}).to_string();
        let mut s = tokio::net::TcpStream::connect(("127.0.0.1", puerto)).await.unwrap();
        s.write_all(format!("POST /api/equipos/entrar HTTP/1.1\r\nHost: 127.0.0.1:{puerto}\r\nX-RAGIS-Peticion: 1\r\nX-Forwarded-For: 7.7.7.7, {dicha}\r\nContent-Type: application/json\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{cuerpo}", cuerpo.len()).as_bytes()).await.unwrap();
        let mut t = String::new();
        s.read_to_string(&mut t).await.unwrap();
        t[9..12].parse::<u16>().unwrap()
    };
    for _ in 0..5 {
        assert_eq!(entra("203.0.113.6", "no es esta clave").await, 401);
    }
    assert_eq!(entra("203.0.113.6", CLAVE).await, 429);
    assert_eq!(entra("203.0.113.9", CLAVE).await, 200);

    let mal = Ajustes { proxy: "caddy".into(), ..Default::default() };
    assert!(mal.direccion().unwrap_err().contains("proxy"));
}

/// Cambiar varias fichas a la vez también cuenta para quien tenía una abierta, y pide el permiso de la biblioteca.
#[tokio::test(flavor = "multi_thread")]
async fn cambiar_varias_avisa_a_quien_tenia_una_abierta() {
    let (b, admin) = Banco::nuevo().await;
    let (ana, s_ana) = b.persona(&admin, "Ana").await;
    let (_, s_eva) = b.persona(&admin, "Eva").await;
    let (_, s_ase) = b.persona(&admin, "Asesor").await;
    let p = b.proyecto(&admin, "Uno", ana).await;
    b.anadir(&s_ana, p, "Eva", "investigacion").await;
    b.anadir(&s_ana, p, "Asesor", "asesoria").await;
    let api = |r: &str| format!("/p/{p}/api/{r}");
    for t in ["Una obra", "Otra obra"] {
        assert_eq!(b.pide("POST", &api("referencias"), Some(json!({"referencia": {"titulo": t, "autores": "Soler, M.", "anio": 2020}})), &s_ana).await.estado, 200);
    }
    let docs: Vec<i64> = b.pide("GET", &api("documentos"), None, &s_ana).await.json()["documentos"].as_array().unwrap().iter().map(|d| d["id"].as_i64().unwrap()).collect();
    let una = api(&format!("documentos/{}", docs[0]));
    let abierta = hora(&b.pide("GET", &una, None, &s_ana).await);
    let pedido = json!({"ids": docs, "cambio": {"revista": "Anales"}});
    assert_eq!(b.pide("POST", &api("documentos/varios"), Some(pedido.clone()), &s_ase).await.estado, 403);
    let x = b.pide("POST", &api("documentos/varios"), Some(pedido), &s_eva).await;
    assert_eq!((x.estado.as_u16(), &x.json()["cambiadas"]), (200, &json!(2)), "{}", x.texto);
    assert_eq!(cambia(&b, &una, json!({"revista": "La de antes"}), &s_ana, &abierta).await.estado, 409);
    // las etiquetas van aparte, y Eva no choca consigo misma
    assert_eq!(cambia(&b, &una, json!({"etiquetas": "mía"}), &s_ana, &abierta).await.estado, 200);
    assert_eq!(cambia(&b, &una, json!({"revista": "Anales de aquí"}), &s_eva, &abierta).await.estado, 200);
    let l = b.pide("GET", &api("documentos/varios"), None, &s_ana).await.json()["cambios"][0].clone();
    assert_eq!((&l["persona"], &l["fichas"]), (&json!("Eva"), &json!(2)));
    let x = b.pide("POST", &api(&format!("documentos/varios/{}/deshacer", l["id"])), Some(json!({})), &s_ana).await.json();
    assert_eq!((&x["devueltas"], &x["quedan"][0]["dice"]), (&json!(1), &json!({"revista": "Anales de aquí"})), "{x}");
}
