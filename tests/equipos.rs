//! El servidor de equipos visto desde fuera: quién entra, qué proyecto ve cada persona, qué puede hacer en él y qué queda anotado.
#[path = "comun/banco.rs"]
mod banco;
mod comun;
use axum::http::StatusCode;
use banco::*;
use comun::*;
use rust_ragis::equipos::{ordenes, permisos, Ajustes};
use serde_json::{json, Value};

#[tokio::test(flavor = "multi_thread")]
async fn entrada() {
    let (b, admin) = Banco::nuevo().await;
    // sin sesión: la API dice que hay que entrar y las páginas llevan a la entrada
    for ruta in ["/api/equipos/personas", "/api/equipos/registro", "/p/1/api/documentos", "/p/1/js/app.js.map/api/"] {
        assert_eq!(b.pide("GET", ruta, None, "").await.estado, 401, "{ruta}");
    }
    let x = b.pide("GET", "/p/1/", None, "").await;
    assert_eq!((x.estado.as_u16(), x.cabeceras["location"].to_str().unwrap()), (303, "/"));
    assert_eq!(b.pide("GET", "/api/equipos/yo", None, "").await.json(), json!({"dentro": false}));
    let portada = b.pide("GET", "/", None, "").await;
    assert!(portada.texto.contains("/js/equipos.js") && portada.texto.contains("id=\"i-escudo\"") && portada.cabeceras.contains_key("content-security-policy"));

    // la invitación vale una vez, y una contraseña corta no la gasta
    let x = b.pide("POST", "/api/equipos/personas", Some(json!({"nombre": "Bruno", "correo": "Bruno@Ejemplo.org"})), &admin).await.json();
    let codigo = x["invitacion"].as_str().unwrap().to_string();
    let corta = b.pide("POST", "/api/equipos/invitacion", Some(json!({"codigo": codigo, "clave": "corta"})), "").await;
    assert_eq!(corta.estado, 400);
    let bruno = b.aceptar(&codigo).await;
    assert_eq!(b.pide("POST", "/api/equipos/invitacion", Some(json!({"codigo": codigo, "clave": CLAVE})), "").await.estado, 400);
    assert!(!String::from_utf8_lossy(&b.todo_lo_guardado()).contains(&codigo), "la invitación no se guarda tal cual");
    let secreto = bruno.split('=').nth(1).unwrap();
    let guardado = b.todo_lo_guardado();
    for x in [secreto, CLAVE] {
        assert!(!guardado.windows(x.len()).any(|w| w == x.as_bytes()), "ni la sesión ni la contraseña se guardan tal cual");
    }

    // la misma respuesta para una contraseña mala y para un correo que no está; tras cinco fallos, ni la buena entra
    let entrar = |correo: &'static str, clave: &'static str| b.pide("POST", "/api/equipos/entrar", Some(json!({"correo": correo, "clave": clave})), "");
    let (mala, nadie) = (entrar("bruno@ejemplo.org", "no es esta clave").await, entrar("nadie@ejemplo.org", "no es esta clave").await);
    assert_eq!((mala.estado, &mala.texto), (nadie.estado, &nadie.texto));
    let buena = entrar("BRUNO@ejemplo.org ", CLAVE).await;
    assert_eq!(buena.estado, 200, "{}", buena.texto);
    let c = buena.cabeceras["set-cookie"].to_str().unwrap();
    assert!(c.contains("HttpOnly") && c.contains("SameSite=Strict"), "{c}");
    for correo in ["bruno@ejemplo.org", "otro-que-no-esta@ejemplo.org"] {
        for _ in 0..5 {
            assert_eq!(entrar(correo, "no es esta clave").await.estado, 401);
        }
        assert_eq!(entrar(correo, CLAVE).await.estado, 429, "bloqueado unos minutos, esté o no dado de alta");
    }
    assert_eq!(b.pide("GET", "/api/equipos/yo", None, &bruno).await.json()["dentro"], true, "quien ya estaba dentro sigue");

    // quien no administra no ve ni toca la administración
    for (m, ruta) in [("GET", "/api/equipos/personas"), ("GET", "/api/equipos/registro"), ("GET", "/api/equipos/servidor"), ("GET", "/api/equipos/proyectos"), ("POST", "/api/equipos/proyectos"), ("PUT", "/api/equipos/personas/1")] {
        let cuerpo = (m != "GET").then(|| json!({"nombre": "x", "direccion": 2, "activa": false, "admin": true}));
        assert_eq!(b.pide(m, ruta, cuerpo, &bruno).await.estado, 403, "{m} {ruta}");
    }
    // salir cierra de verdad la sesión; dar de baja, todas
    assert_eq!(b.pide("POST", "/api/equipos/salir", Some(json!({})), &galleta(&buena)).await.estado, 200);
    assert_eq!(b.pide("GET", "/api/equipos/yo", None, &galleta(&buena)).await.json()["dentro"], false);
    assert_eq!(b.pide("PUT", "/api/equipos/personas/2", Some(json!({"activa": false})), &admin).await.estado, 200);
    assert_eq!(b.pide("GET", "/api/equipos/yo", None, &bruno).await.json()["dentro"], false);
    // y no se puede dejar el servidor sin nadie que lo administre
    for x in [json!({"activa": false}), json!({"admin": false})] {
        assert_eq!(b.pide("PUT", "/api/equipos/personas/1", Some(x), &admin).await.estado, 400);
    }
    // cambiar la contraseña cierra las otras sesiones
    for i in 0..6 {
        let x = b.pide("POST", "/api/equipos/clave", Some(json!({"actual": format!("no es esta {i}"), "nueva": "otras cuatro palabras nuevas"})), &admin).await;
        assert_eq!(x.estado, if i < 5 { 400 } else { 429 }, "la contraseña de ahora tampoco se adivina desde dentro: {}", x.texto);
    }
    b.e.bd(|c| Ok(c.execute("DELETE FROM intentos", [])?)).await.unwrap();
    let x = b.pide("POST", "/api/equipos/clave", Some(json!({"actual": CLAVE, "nueva": "otras cuatro palabras nuevas"})), &admin).await;
    assert_eq!(x.estado, 200, "{}", x.texto);
    assert_eq!(b.pide("GET", "/api/equipos/yo", None, &admin).await.json()["dentro"], false);
    assert_eq!(b.pide("GET", "/api/equipos/yo", None, &galleta(&x)).await.json()["dentro"], true);
}

#[tokio::test(flavor = "multi_thread")]
async fn desde_otra_web_o_con_otro_nombre_no() {
    let (b, admin) = Banco::nuevo().await;
    let con = |metodo: &str, host: &str, mas: &[(&str, &str)]| {
        let mut q = axum::http::Request::builder().method(metodo).uri("/api/equipos/salir").header("host", host).header("cookie", &admin);
        for (k, v) in mas {
            q = q.header(*k, *v);
        }
        tower::ServiceExt::oneshot(b.r.clone(), q.body(axum::body::Body::empty()).unwrap())
    };
    let mia = ("x-ragis-peticion", "1");
    assert_eq!(con("POST", "otra.ejemplo.net", &[mia]).await.unwrap().status(), 403, "un nombre que no es el del servidor");
    assert_eq!(con("POST", "ragis.ejemplo.org", &[]).await.unwrap().status(), 403, "sin la cabecera propia");
    assert_eq!(con("POST", "ragis.ejemplo.org", &[mia, ("origin", "https://otra.ejemplo.net")]).await.unwrap().status(), 403, "desde otra web");
    let r = con("POST", "ragis.ejemplo.org", &[mia, ("origin", "https://ragis.ejemplo.org")]).await.unwrap();
    assert_eq!(r.status(), 200);
    assert!(r.headers()["set-cookie"].to_str().unwrap().contains("; Secure"), "fuera de este equipo, la sesión solo viaja cifrada");
}

#[tokio::test(flavor = "multi_thread")]
async fn cada_proyecto_es_un_mundo() {
    let (b, admin) = Banco::nuevo().await;
    let (ana, s_ana) = b.persona(&admin, "Ana").await;
    let (leo, s_leo) = b.persona(&admin, "Leo").await;
    let (uno, dos) = (b.proyecto(&admin, "Uno", ana).await, b.proyecto(&admin, "Dos", leo).await);
    let doc = |s: &str| json!({"referencia": {"titulo": s, "autores": "Soler, M.", "anio": 2020}});
    let x = b.pide("POST", &format!("/p/{uno}/api/referencias"), Some(doc("Solo de Uno")), &s_ana).await;
    assert_eq!(x.estado, 200, "{}", x.texto);
    assert_eq!(b.pide("GET", &format!("/p/{uno}/api/documentos"), None, &s_ana).await.json()["documentos"].as_array().unwrap().len(), 1);
    assert_eq!(b.pide("GET", &format!("/p/{dos}/api/documentos"), None, &s_leo).await.json()["documentos"].as_array().unwrap().len(), 0);
    assert!(b.raiz.join(format!("equipos/proyectos/{uno}/datos/ragis.sqlite")).is_file());

    // lo ajeno y lo que no existe responden igual, también para quien administra y con direcciones retorcidas
    let nada = b.pide("GET", "/p/999/api/documentos", None, &s_leo).await;
    assert_eq!(nada.estado, 404);
    for (s, ruta) in [(&s_leo, format!("/p/{uno}/api/documentos")), (&s_leo, format!("/p/{uno}/")), (&admin, format!("/p/{uno}/api/documentos")), (&s_leo, format!("/p/0{uno}/api/documentos")), (&s_leo, "/p/-1/api/documentos".into()), (&s_leo, "/p/1e0/api/documentos".into())] {
        let x = b.pide("GET", &ruta, None, s).await;
        assert_eq!((x.estado, &x.texto), (nada.estado, &nada.texto), "{ruta}");
    }
    for ruta in [format!("/p/{dos}/../{uno}/api/documentos"), format!("/p/{dos}/%2e%2e/{uno}/api/documentos"), format!("/p/{dos}//p/{uno}/api/documentos"), format!("/p/{dos}/api/../../{uno}/api/documentos"), format!("/p/{dos}%2f..%2f{uno}/api/documentos")] {
        let x = b.pide("GET", &ruta, None, &s_leo).await;
        assert!(x.estado.is_client_error() && !x.texto.contains("Solo de Uno"), "{ruta}: {} {}", x.estado, x.texto);
    }
    // la página de un proyecto lleva sus propias direcciones y la suya de administrar
    let pagina = b.pide("GET", &format!("/p/{uno}/"), None, &s_ana).await.texto;
    assert!(pagina.contains(&format!("data-proyecto=\"{uno}\"")) && pagina.contains(&format!("src=\"/p/{uno}/js/app.js\"")) && !pagina.contains("=\"/js/"));
    let js = b.pide("GET", &format!("/p/{uno}/js/app.js"), None, &s_ana).await.texto;
    assert!(js.contains(&format!("'/p/{uno}/api/estado'")) && !js.contains("'/api/estado'"));
    let js = b.pide("GET", &format!("/p/{uno}/js/compartido.js"), None, &s_ana).await.texto;
    assert!(js.contains("'/api/equipos/yo'") && !js.contains(&format!("/p/{uno}/api/equipos")), "lo del servidor no se pide al proyecto");

    // quitar a alguien o archivar vale en la petición siguiente
    assert_eq!(b.anadir(&s_ana, uno, "Leo", "revision").await.estado, 200);
    assert_eq!(b.pide("GET", &format!("/p/{uno}/api/documentos"), None, &s_leo).await.estado, 200);
    assert_eq!(b.pide("DELETE", &format!("/api/equipos/proyectos/{uno}/miembros/{leo}"), None, &s_ana).await.estado, 200);
    assert_eq!(b.pide("GET", &format!("/p/{uno}/api/documentos"), None, &s_leo).await.estado, 404);
    assert_eq!(b.pide("PUT", &format!("/api/equipos/proyectos/{uno}"), Some(json!({"nombre": "Uno", "archivado": true})), &admin).await.estado, 200);
    assert_eq!(b.pide("GET", &format!("/p/{uno}/api/documentos"), None, &s_ana).await.estado, 404);
    assert_eq!(b.pide("PUT", &format!("/api/equipos/proyectos/{uno}"), Some(json!({"nombre": "Uno", "archivado": false})), &admin).await.estado, 200);
    assert_eq!(b.pide("GET", &format!("/p/{uno}/api/documentos"), None, &s_ana).await.json()["documentos"].as_array().unwrap().len(), 1, "archivar no borra");
}

#[tokio::test(flavor = "multi_thread")]
async fn cada_papel_puede_lo_suyo() {
    let (b, admin) = Banco::nuevo().await;
    let (ana, s_ana) = b.persona(&admin, "Ana").await;
    let p = b.proyecto(&admin, "Uno", ana).await;
    let referencia = || Some(json!({"referencia": {"titulo": "Una obra", "autores": "Soler, M.", "anio": 2020}}));
    // (papel, añade referencias, crea códigos, crea revisiones, plan, tablas de datos, descarga, ve la auditoría)
    let casos = [("codireccion", [true; 7]), ("investigacion", [true, true, true, true, true, true, false]), ("asesoria", [false, true, false, false, false, false, false]), ("revision", [false, false, true, false, false, false, false]), ("asistencia", [true, false, true, false, false, false, false])];
    for (i, (rol, puede)) in casos.into_iter().enumerate() {
        let nombre = format!("Persona{i}");
        let (_, s) = b.persona(&admin, &nombre).await;
        assert_eq!(b.anadir(&s_ana, p, &nombre, rol).await.estado, 200);
        let pruebas = [
            ("POST", "referencias", referencia()),
            ("POST", "codigos", Some(json!({"nombre": format!("código {i}")}))),
            ("POST", "revisiones", Some(json!({"nombre": format!("revisión {i}"), "pregunta": "¿?"}))),
            ("POST", "tesis", Some(json!({"titulo": format!("capítulo {i}")}))),
            ("GET", "datos", None),
            ("GET", "exportar?formato=ris", None),
            ("GET", "auditoria", None),
        ];
        for ((m, ruta, cuerpo), si) in pruebas.into_iter().zip(puede) {
            let x = b.pide(m, &format!("/p/{p}/api/{ruta}"), cuerpo, &s).await;
            assert_eq!(x.estado != StatusCode::FORBIDDEN, si, "{rol} · {m} {ruta}: {} {}", x.estado, x.texto);
        }
        // leer la biblioteca, todos; las carpetas del servidor y la contraseña única, nadie
        assert_eq!(b.pide("GET", &format!("/p/{p}/api/documentos"), None, &s).await.estado, 200);
        for (m, ruta) in [("POST", "importar/carpeta"), ("POST", "clave"), ("POST", "obsidian"), ("GET", "sesion"), ("GET", "importar/zotero")] {
            assert_eq!(b.pide(m, &format!("/p/{p}/api/{ruta}"), (m == "POST").then(|| json!({"ruta": "/etc", "carpeta": "/etc", "nueva": "x"})), &s).await.estado, 403, "{rol} {ruta}");
        }
        // las personas las lleva quien tiene ese permiso
        assert_eq!(b.anadir(&s, p, "Alba", "direccion").await.estado, 403, "{rol}");
    }
    // ni quien dirige: ni archivos del servidor, ni direcciones de otros programas
    let x = b.pide("POST", &format!("/p/{p}/api/escribir"), Some(json!({"ruta": "/etc/hosts"})), &s_ana).await;
    assert_eq!(x.estado, 400, "{}", x.texto);
    for (ruta, v) in [("ajustes", json!({"ollama": "http://10.0.0.1:11434"})), ("ajustes", json!({"respaldo_carpeta": "/tmp"})), ("ajustes", json!({"hosts_extra": ["x"]})), ("ia", json!({"proveedor": "compatible", "url": "http://10.0.0.1/v1", "modelo": "x"}))] {
        let x = b.pide("PUT", &format!("/p/{p}/api/{ruta}"), Some(v.clone()), &s_ana).await;
        assert_eq!(x.estado, 403, "{ruta} {v}: {}", x.texto);
    }
    assert_eq!(b.pide("GET", &format!("/p/{p}/api/estado"), None, &s_ana).await.json()["datos"], "");

    // nadie da lo que no tiene, ni se cambia a sí mismo, ni quita a quien tiene más
    let (eva, s_eva) = b.persona(&admin, "Eva").await;
    b.anadir(&s_ana, p, "Eva", "asistencia").await;
    let cambia = |quien: String, a: i64, permisos: Value| { let b = &b; async move { b.pide("PUT", &format!("/api/equipos/proyectos/{p}/miembros/{a}"), Some(json!({"rol": "asistencia", "permisos": permisos})), &quien).await } };
    assert_eq!(cambia(s_ana.clone(), eva, json!(["revision", "equipo", "inventado"])).await.json()["miembros"].as_array().unwrap().iter().find(|m| m["id"] == eva).unwrap()["permisos"], json!(["revision", "equipo"]));
    let (_, _) = b.persona(&admin, "Noa").await;
    assert_eq!(b.anadir(&s_eva, p, "Noa", "direccion").await.estado, 403, "no puede dar «Datos» sin tenerlo");
    assert_eq!(b.anadir(&s_eva, p, "Noa", "revision").await.estado, 200);
    assert_eq!(cambia(s_eva.clone(), eva, json!(["datos"])).await.estado, 400);
    assert_eq!(b.pide("DELETE", &format!("/api/equipos/proyectos/{p}/miembros/{ana}"), None, &s_eva).await.estado, 403);
    // añadir dos veces a la misma persona no le cambia el papel sin querer
    assert_eq!(b.anadir(&s_ana, p, "Eva", "direccion").await.estado, 400);
    assert_eq!(permisos::ROLES.len(), 6);
}

#[tokio::test(flavor = "multi_thread")]
async fn nadie_criba_con_el_nombre_de_otra_persona() {
    let (b, admin) = Banco::nuevo().await;
    let (ana, s_ana) = b.persona(&admin, "Ana").await;
    let p = b.proyecto(&admin, "Uno", ana).await;
    let (_, s_eva) = b.persona(&admin, "Eva").await;
    let (_, s_ivo) = b.persona(&admin, "Ivo").await;
    b.anadir(&s_ana, p, "Eva", "revision").await;
    b.anadir(&s_ana, p, "Ivo", "revision").await;
    let api = |r: &str| format!("/p/{p}/api/{r}");
    let rev = b.pide("POST", &api("revisiones"), Some(json!({"nombre": "Una", "pregunta": "¿?"})), &s_eva).await.json()["revision"]["id"].as_i64().unwrap();
    let regs = json!([{"titulo": "Propósito y salud en la vejez", "autores": "Soler, M.", "anio": 2020, "doi": "10.1/uno"}]);
    let x = b.pide("POST", &api(&format!("revisiones/{rev}/importar")), Some(json!({"registros": regs, "fuente": "OpenAlex"})), &s_eva).await;
    assert_eq!(x.estado, 200, "{}", x.texto);
    let reg = b.pide("GET", &api(&format!("revisiones/{rev}/registros")), None, &s_eva).await.json()["registros"][0]["id"].as_i64().unwrap();
    let decide = |s: String, revisor: &'static str| { let (b, ruta) = (&b, api(&format!("registros/{reg}/segundo"))); async move { b.pide("PUT", &ruta, Some(json!({"revisor": revisor, "fase": "ta", "decision": "incluir"})), &s).await } };
    assert_eq!(decide(s_ivo.clone(), "Ivo").await.estado, 200);
    assert_eq!(decide(s_eva.clone(), "Ivo").await.estado, 400);
    // tampoco por el otro camino: un archivo con decisiones que pisaría las suyas
    let trae = |s: String, revisor: &'static str| { let (b, ruta) = (&b, format!("{BASE}{}", api(&format!("revisiones/{rev}/segundo?revisor={revisor}")))); async move { subir_como(&b.r, &ruta, &[("d.csv", "title,doi,included\nPropósito y salud en la vejez,10.1/uno,0\n")], &s).await } };
    assert_eq!(trae(s_eva.clone(), "Ivo").await.estado, 403);
    let quedan = b.pide("GET", &api(&format!("revisiones/{rev}/acuerdo?revisor=Ivo&fase=ta")), None, &s_ivo).await.json();
    assert_eq!(quedan["falta_la_primera"], 1, "sigue la decisión de Ivo: {quedan}");
    assert_eq!(trae(s_eva.clone(), "Eva").await.estado, 200);
    assert_eq!(b.pide("DELETE", &api(&format!("revisiones/{rev}/revisores?revisor=Ivo")), None, &s_eva).await.estado, 403);
    // ni con otra cuenta que se llame igual
    for (nombre, vale) in [(" ivo ", 400), ("=", 400), ("Ivo Paz", 200)] {
        let x = b.pide("POST", "/api/equipos/personas", Some(json!({"nombre": nombre, "correo": format!("otro{vale}@ejemplo.org")})), &admin).await;
        assert_eq!(x.estado, vale, "{nombre}: {}", x.texto);
    }
    // quien dirige sí puede traer el archivo de alguien de fuera
    assert_eq!(trae(s_ana.clone(), "Colega").await.estado, 200);
}

#[tokio::test(flavor = "multi_thread")]
async fn las_entrevistas_piden_el_permiso_de_datos() {
    let (b, admin) = Banco::nuevo().await;
    let (ana, s_ana) = b.persona(&admin, "Ana").await;
    let p = b.proyecto(&admin, "Uno", ana).await;
    let (_, s_ase) = b.persona(&admin, "Asesor").await;
    b.anadir(&s_ana, p, "Asesor", "asesoria").await;
    let api = |r: &str| format!("/p/{p}/api/{r}");
    let art = b.pide("POST", &api("referencias"), Some(json!({"referencia": {"titulo": "Un artículo", "autores": "Soler, M.", "anio": 2020}})), &s_ana).await;
    assert_eq!(art.estado, 200, "{}", art.texto);
    let x = b.pide("POST", &api("propios"), Some(json!({"titulo": "Entrevista de Marta", "texto": "Marta cuenta que la jubilación la dejó sin rutina y que el coro del barrio le devolvió las ganas."})), &s_ana).await;
    assert_eq!(x.estado, 200, "{}", x.texto);
    let id = b.pide("GET", &api("documentos?tipo=propio"), None, &s_ana).await.json()["documentos"][0]["id"].as_i64().unwrap();
    let r = b.pide("POST", &api(&format!("documentos/{id}/recortes")), Some(json!({"texto": "el coro del barrio le devolvió las ganas"})), &s_ana).await;
    assert_eq!(r.estado, 200, "{}", r.texto);
    b.pide("POST", &api("memos"), Some(json!({"titulo": "Sobre Marta", "texto": "ganas", "doc_id": id})), &s_ana).await;

    // quien dirige la ve; quien asesora no, ni por la lista, ni por su número, ni buscando, ni por los recortes y las notas
    for ruta in [format!("documentos/{id}"), "documentos?tipo=propio".into(), format!("documentos/{id}/recortes"), "recortes".into(), "codigos/recortes".into(), "memos".into(), format!("buscar?q=coro%20barrio&docs={id}"), "tesis/candidatos?tipo=recorte&q=coro".into()] {
        let (si, no) = (b.pide("GET", &api(&ruta), None, &s_ana).await, b.pide("GET", &api(&ruta), None, &s_ase).await);
        assert!(si.texto.contains("Marta") || si.texto.contains("coro"), "{ruta}: {}", si.texto);
        assert!(!no.texto.contains("Marta") && !no.texto.contains("coro del barrio") && no.estado != 500, "{ruta}: {} {}", no.estado, no.texto);
    }
    for (m, ruta, v) in [("POST", "preguntar".to_string(), json!({"pregunta": "¿Qué cuenta Marta?", "docs": [id]})), ("POST", format!("documentos/{id}/recortes"), json!({"texto": "x"}))] {
        assert_eq!(b.pide(m, &api(&ruta), Some(v), &s_ase).await.estado, 403, "{ruta}");
    }
    // y sigue viendo y trabajando con los artículos
    assert_eq!(b.pide("GET", &api("documentos"), None, &s_ase).await.json()["documentos"].as_array().unwrap().len(), 1);
    assert_eq!(b.pide("POST", &api("codigos"), Some(json!({"nombre": "rutina"})), &s_ase).await.estado, 200);
}

#[tokio::test(flavor = "multi_thread")]
async fn queda_escrito_quien_hizo_que() {
    let (b, admin) = Banco::nuevo().await;
    let (ana, s_ana) = b.persona(&admin, "Ana").await;
    let p = b.proyecto(&admin, "Uno", ana).await;
    b.persona(&admin, "Leo").await;
    b.anadir(&s_ana, p, "Leo", "revision").await;
    b.pide("POST", &format!("/p/{p}/api/codigos"), Some(json!({"nombre": "rutina"})), &s_ana).await;
    b.pide("POST", "/api/equipos/entrar", Some(json!({"correo": "leo@ejemplo.org", "clave": "no es esta clave"})), "").await;
    let a = b.pide("GET", &format!("/p/{p}/api/auditoria"), None, &s_ana).await.json();
    let de = |accion: &str| a["anotaciones"].as_array().unwrap().iter().find(|x| x["accion"].as_str().unwrap().contains(accion)).cloned().unwrap_or_else(|| panic!("{accion}: {a}"));
    assert_eq!(de("código")["persona"], "Ana");
    assert_eq!(de("Añadir una persona")["persona"], "Ana");
    let r = b.pide("GET", "/api/equipos/registro", None, &admin).await.json();
    let acciones: Vec<(String, String)> = r["anotaciones"].as_array().unwrap().iter().map(|x| (x["persona"].as_str().unwrap().into(), x["accion"].as_str().unwrap().into())).collect();
    for (quien, que) in [("Alba", "Crear un proyecto"), ("Alba", "Dar de alta a una persona"), ("Ana", "Añadir una persona al proyecto"), ("", "Entrada rechazada")] {
        assert!(acciones.contains(&(quien.into(), que.into())), "{quien} {que}: {acciones:?}");
    }
    assert!(!r.to_string().contains(CLAVE) && !r.to_string().contains("no es esta clave"));
    assert_eq!(r["estado"]["rota_en"], Value::Null);
    // nadie criba con el nombre de otra persona
    let x = b.pide("PUT", &format!("/p/{p}/api/registros/1/segundo"), Some(json!({"revisor": "Leo", "fase": "ta", "decision": "incluir"})), &s_ana).await;
    assert!(x.estado == 400 && x.texto.contains("tu propia cuenta"), "{}", x.texto);
    // si alguien cambia el registro a mano, se nota
    b.e.conexion().unwrap().execute("UPDATE auditoria SET persona='Otra' WHERE id=2", []).unwrap();
    assert_eq!(b.pide("GET", "/api/equipos/registro", None, &admin).await.json()["estado"]["rota_en"], 2);
}

#[tokio::test(flavor = "multi_thread")]
async fn traer_una_biblioteca_y_no_escuchar_sin_cifrar() {
    let (b, admin) = Banco::nuevo().await;
    let (_, s_ana) = b.persona(&admin, "Ana").await;
    // una biblioteca personal con un documento, su archivo original y una clave que no debe viajar
    let (app, r) = con_config(json!({"openalex_clave": "secreta-de-la-otra", "respaldo_carpeta": "/otra"}), false);
    assert_eq!(subir(&r, "/api/subir", &[("soler.md", DOC1)]).await.estado, 200);
    app.bd(|c| Ok(c.execute("INSERT INTO ind.vectores(pasaje_id, modelo, huella, datos) VALUES (1, 'm', 'h', x'00')", [])?)).await.unwrap();
    app.bd(|c| Ok(c.execute_batch("INSERT INTO revisiones(id,nombre,creada) VALUES (1,'R',0); INSERT INTO registros(revision_id,titulo,clave,creado,decision_ta) VALUES (1,'A','a',0,'incluir'),(1,'B','b',0,'');")?)).await.unwrap();
    let antes = std::fs::read(app.datos.join("ragis.sqlite")).unwrap();
    ordenes::traer(&b.raiz, &app.raiz, "La de Ana", "ana@ejemplo.org").unwrap();
    assert!(std::fs::read(app.datos.join("ragis.sqlite")).unwrap() == antes, "la original no se toca");
    let p = b.pide("GET", "/api/equipos/yo", None, &s_ana).await.json()["proyectos"][0]["id"].as_i64().unwrap();
    let indice = rusqlite::Connection::open(b.raiz.join(format!("equipos/proyectos/{p}/datos/indice.sqlite"))).unwrap();
    assert_eq!(indice.query_row("SELECT count(*) FROM vectores WHERE huella='h'", [], |r| r.get::<_, i64>(0)).unwrap(), 1, "el índice viaja con la biblioteca");
    b.e.abrir_proyecto(p).unwrap();
    let quienes: Vec<_> = b.pide("GET", &format!("/p/{p}/api/revisiones/1/registros"), None, &s_ana).await.json()["registros"].as_array().unwrap().iter().map(|r| r["quien"].clone()).collect();
    assert_eq!(quienes, ["Ana", ""], "lo que ya había decidido va a su nombre");
    let docs = b.pide("GET", &format!("/p/{p}/api/documentos"), None, &s_ana).await.json();
    let id = id_por_titulo(&docs, "Sentido de vida");
    let original = b.pide("GET", &format!("/p/{p}/api/documentos/{id}/original"), None, &s_ana).await;
    assert_eq!((original.estado.as_u16(), original.texto.contains("jubilados")), (200, true), "{}", original.texto);
    let guardado = b.todo_lo_guardado();
    assert!(!String::from_utf8_lossy(&guardado).contains("secreta-de-la-otra"));
    assert!(!String::from_utf8_lossy(&guardado).contains(&*app.datos.to_string_lossy()), "no apunta a la carpeta de la otra");

    let a = |escucha: &str, cert: &str| Ajustes { escucha: escucha.into(), certificado: cert.into(), llave: cert.into(), ..Default::default() }.direccion();
    assert_eq!(a("127.0.0.1", "").unwrap(), "127.0.0.1:19990");
    assert_eq!(a("::1", "").unwrap(), "[::1]:19990");
    assert!(a("0.0.0.0", "").is_err() && a("192.168.1.5", "").is_err() && a("cualquiera", "").is_err());
    assert_eq!(a("0.0.0.0", "/x.pem").unwrap(), "0.0.0.0:19990");
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        for (ruta, modo) in [("equipos", 0o700), ("equipos/equipos.sqlite", 0o600)] {
            assert_eq!(std::fs::metadata(b.raiz.join(ruta)).unwrap().permissions().mode() & 0o777, modo, "{ruta}");
        }
    }
}
