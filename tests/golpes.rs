//! Lo que tiene que aguantar: volver a una copia, cortes a mitad, el disco lleno y varias cosas a la vez.
mod comun;
use axum::http::{header, StatusCode};
use comun::*;
use serde_json::{json, Value};

fn galleta(r: &Resp) -> String {
    r.cabeceras[header::SET_COOKIE].to_str().unwrap().split(';').next().unwrap().to_string()
}

async fn copiar(r: &axum::Router, cookie: Option<&str>) -> String {
    pedir(r, "POST", "/api/respaldos", None, cookie).await.json()["respaldo"]["nombre"].as_str().unwrap().to_string()
}

async fn volver(r: &axum::Router, copia: &str, cookie: Option<&str>) {
    let v = pedir(r, "POST", &format!("/api/respaldos/{copia}/restaurar"), None, cookie).await;
    assert_eq!(v.estado, StatusCode::OK, "{}", v.texto);
}

/// La contraseña es de quien usa RAGIS ahora: volver a una copia ni la quita, ni pone la de entonces, ni deja a nadie fuera.
#[tokio::test]
async fn volver_a_una_copia_no_cambia_quien_entra() {
    let (_app, r) = preparar(false).await;
    let entrar = |c: &'static str| json!({"clave": c});
    let sin_clave = copiar(&r, None).await;

    // contraseña puesta después de la copia: sigue puesta, y quien estaba dentro sigue dentro
    let ana = galleta(&pedir(&r, "POST", "/api/clave", Some(json!({"nueva": "primera-clave"})), None).await);
    let fuera = galleta(&pedir(&r, "POST", "/api/entrar", Some(entrar("primera-clave")), None).await);
    volver(&r, &sin_clave, Some(&ana)).await;
    assert_eq!(pedir(&r, "GET", "/api/documentos", None, Some(&ana)).await.estado, StatusCode::OK);
    assert_eq!(pedir(&r, "GET", "/api/documentos", None, None).await.estado, StatusCode::UNAUTHORIZED);
    assert_eq!(pedir(&r, "POST", "/api/entrar", Some(entrar("primera-clave")), None).await.estado, StatusCode::OK);

    // copia con esa contraseña; después sale una sesión y se cambia la contraseña: no vuelven ni la una ni la otra
    let con_clave = copiar(&r, Some(&ana)).await;
    pedir(&r, "POST", "/api/salir", None, Some(&fuera)).await;
    volver(&r, &con_clave, Some(&ana)).await;
    assert_eq!(pedir(&r, "GET", "/api/documentos", None, Some(&fuera)).await.estado, StatusCode::UNAUTHORIZED, "una sesión cerrada no revive");
    let ana = galleta(&pedir(&r, "POST", "/api/clave", Some(json!({"actual": "primera-clave", "nueva": "segunda-clave"})), Some(&ana)).await);
    volver(&r, &con_clave, Some(&ana)).await;
    assert_eq!(pedir(&r, "GET", "/api/documentos", None, Some(&ana)).await.estado, StatusCode::OK);
    assert_eq!(pedir(&r, "POST", "/api/entrar", Some(entrar("primera-clave")), None).await.estado, StatusCode::UNAUTHORIZED);
    assert_eq!(pedir(&r, "POST", "/api/entrar", Some(entrar("segunda-clave")), None).await.estado, StatusCode::OK);

    // sin contraseña ahora: la de la copia no vuelve, y lo que se dice es lo que hay en la base
    pedir(&r, "POST", "/api/clave", Some(json!({"actual": "segunda-clave", "nueva": ""})), Some(&ana)).await;
    volver(&r, &con_clave, None).await;
    assert_eq!(pedir(&r, "GET", "/api/sesion", None, None).await.json(), json!({"protegido": false, "dentro": true}));
    let c = rust_ragis::db::abrir(&_app.ruta_db).unwrap();
    assert!(!rust_ragis::auth::hay_clave(&c).unwrap(), "al volver a abrir RAGIS pediría una contraseña que nadie puso");
}

/// La declaración de datos decide si se puede usar un modelo de fuera: tras volver a una copia vale la de la copia.
#[tokio::test]
async fn volver_a_una_copia_relee_el_proyecto() {
    let (app, r) = preparar(false).await;
    let poner = |nombre: &str, datos: &str| json!({"nombre": nombre, "datos": datos, "tipo": "", "enfoque": "", "paises": [], "pregunta": "", "externos": false});
    assert_eq!(pedir(&r, "PUT", "/api/proyecto", Some(poner("Entrevistas", "identificables")), None).await.estado, StatusCode::OK);
    let copia = copiar(&r, None).await;
    assert_eq!(pedir(&r, "PUT", "/api/proyecto", Some(poner("Otra cosa", "ninguno")), None).await.estado, StatusCode::OK);
    volver(&r, &copia, None).await;
    let p = pedir(&r, "GET", "/api/proyecto", None, None).await.json()["proyecto"].clone();
    assert_eq!((&p["nombre"], &p["datos"]), (&json!("Entrevistas"), &json!("identificables")), "{p}");
    assert_eq!(app.proyecto.read().unwrap().datos, "identificables");
    let _: Value = p;
}

fn n(app: &rust_ragis::estado::App, sql: &str) -> i64 {
    rust_ragis::db::abrir(&app.ruta_db).unwrap().query_row(sql, [], |r| r.get(0)).unwrap()
}

fn originales(app: &rust_ragis::estado::App) -> Vec<std::path::PathBuf> {
    std::fs::read_dir(app.datos.join("originales")).unwrap().flatten().map(|e| e.path()).collect()
}

/// Un documento guardado sin su original (se cortó en medio) lo recupera al volver a subir el mismo archivo.
#[tokio::test]
async fn volver_a_subir_repone_el_original() {
    let (app, r) = preparar(false).await;
    subir(&r, "/api/subir", &[("a.md", DOC1)]).await;
    let ruta = originales(&app).remove(0);
    std::fs::remove_file(&ruta).unwrap();
    let v = subir(&r, "/api/subir", &[("a.md", DOC1)]).await.json();
    assert_eq!(v["resultados"][0]["estado"], "repetido", "{v}");
    assert!(ruta.is_file(), "el original sigue sin estar");
    assert!(v["resultados"][0]["aviso"].as_str().unwrap_or("").contains("original"), "{v}");
    // con otro nombre: el documento apunta al que se acaba de guardar
    std::fs::remove_file(&ruta).unwrap();
    subir(&r, "/api/subir", &[("otro-nombre.md", DOC1)]).await;
    let d = pedir(&r, "GET", "/api/documentos", None, None).await.json()["documentos"][0]["id"].clone();
    let a = pedir(&r, "GET", &format!("/api/documentos/{d}"), None, None).await.json()["documento"]["archivo"].as_str().unwrap().to_string();
    assert!(a.ends_with("otro-nombre.md") && app.datos.join("originales").join(&a).is_file(), "{a}");
    // si no falta nada, subirlo otra vez no deja otra copia
    subir(&r, "/api/subir", &[("tercero.md", DOC1)]).await;
    assert_eq!(originales(&app).len(), 1);
}

/// El original va antes que el documento: si no se puede guardar, no entra un documento que promete un archivo que no está.
#[cfg(unix)]
#[tokio::test]
async fn sin_original_no_entra_el_documento() {
    use std::os::unix::fs::PermissionsExt;
    let (app, r) = preparar(false).await;
    let d = app.datos.join("originales");
    std::fs::set_permissions(&d, std::fs::Permissions::from_mode(0o500)).unwrap();
    let v = subir(&r, "/api/subir", &[("a.md", DOC1)]).await.json();
    assert_eq!((&v["resultados"][0]["estado"], n(&app, "SELECT count(*) FROM documentos")), (&json!("error"), 0), "{v}");
    std::fs::set_permissions(&d, std::fs::Permissions::from_mode(0o700)).unwrap();
    assert_eq!(subir(&r, "/api/subir", &[("a.md", DOC1)]).await.json()["resultados"][0]["estado"], "nuevo");
    // y al revés: lo que no entra en la biblioteca no deja su archivo
    let v = subir(&r, "/api/subir", &[("vacio.md", "# Nada")]).await.json();
    assert_eq!((&v["resultados"][0]["estado"], originales(&app).len()), (&json!("error"), 1), "{v}");
}

/// Veinte cosas a la vez sobre la misma base: todas entran. Antes, la que leía y luego escribía fallaba con «database is locked».
#[tokio::test(flavor = "multi_thread", worker_threads = 8)]
async fn escribir_a_la_vez_no_falla() {
    let (app, r) = preparar(false).await;
    let rev = pedir(&r, "POST", "/api/revisiones", Some(json!({"nombre": "A la vez"})), None).await.json()["revision"]["id"].clone();
    let ris: String = (0..40).map(|i| format!("TY  - JOUR\nTI  - Estudio número {i} de la revisión\nAU  - Autor{i}, A.\nPY  - 2020\nER  - \n")).collect();
    let v = subir(&r, &format!("/api/revisiones/{rev}/archivo"), &[("b.ris", &ris)]).await;
    assert_eq!(v.estado, StatusCode::OK, "{}", v.texto);
    let ids: Vec<i64> = {
        let c = rust_ragis::db::abrir(&app.ruta_db).unwrap();
        let mut st = c.prepare("SELECT id FROM registros").unwrap();
        let v = st.query_map([], |f| f.get(0)).unwrap().map(Result::unwrap).collect();
        v
    };
    assert_eq!(ids.len(), 40);
    let mut hilos = vec![];
    for h in 0..8 {
        let (r, ids) = (r.clone(), ids.clone());
        hilos.push(tokio::spawn(async move {
            let mut mal = vec![];
            for i in &ids {
                let d = json!({"fase": "ta", "decision": if h % 2 == 0 { "incluir" } else { "excluir" }, "razon": format!("{h}")});
                let v = pedir(&r, "PUT", &format!("/api/registros/{i}"), Some(d), None).await;
                if v.estado != 200 {
                    mal.push(v.texto);
                }
            }
            mal
        }));
    }
    let mut mal = vec![];
    for h in hilos {
        mal.extend(h.await.unwrap());
    }
    assert!(mal.is_empty(), "{} de 320 fallaron: {}", mal.len(), mal[0]);
    // el mismo archivo desde seis sitios a la vez: entra una vez y los demás dicen «repetido»
    let mut hilos = vec![];
    for _ in 0..6 {
        let r = r.clone();
        hilos.push(tokio::spawn(async move { subir(&r, "/api/subir", &[("a.md", DOC2)]).await.json()["resultados"][0]["estado"].as_str().unwrap().to_string() }));
    }
    let mut v = vec![];
    for h in hilos {
        v.push(h.await.unwrap());
    }
    v.sort();
    assert_eq!(v, ["nuevo", "repetido", "repetido", "repetido", "repetido", "repetido"]);
    assert_eq!(originales(&app).len(), 1);
}

/// El mapa por temas y las notas para Obsidian con títulos en ruso, árabe, chino, japonés y griego.
#[tokio::test]
async fn mapa_y_notas_en_cualquier_alfabeto() {
    let (_app, r) = preparar(true).await;
    let titulos = [
        ("Смысл жизни и благополучие пожилых людей", "Исследование показало, что смысл жизни связан с благополучием пожилых людей."),
        ("Смысл жизни у пожилых: обзор исследований", "Обзор исследований о смысле жизни и здоровье пожилых людей."),
        ("معنى الحياة والرفاه النفسي لدى المسنين", "وجدت الدراسة أن معنى الحياة يرتبط بالرفاه النفسي لدى المسنين."),
        ("معنى الحياة عند كبار السن", "مراجعة للدراسات حول معنى الحياة والصحة النفسية."),
        ("生命意义与老年人主观幸福感研究", "研究发现生命意义与老年人的主观幸福感显著相关。"),
        ("高齢者の生きがいと幸福感の関連", "高齢者の生きがいは幸福感と関連していた。"),
        ("Νόημα ζωής και ευεξία ηλικιωμένων", "Η μελέτη έδειξε ότι το νόημα ζωής σχετίζεται με την ευεξία."),
        ("Sentido de vida y bienestar en la vejez", "El sentido de vida se asocia con el bienestar."),
    ];
    let ris: String = titulos.iter().enumerate().map(|(i, (t, a))| format!("TY  - JOUR\nTI  - {t}\nAU  - Autor{i}, A.\nPY  - 2020\nAB  - {a}\nER  - \n")).collect();
    assert_eq!(subir(&r, "/api/importar/bibliografia", &[("x.ris", &ris)]).await.json()["resumen"]["nuevos"], 8);
    let t = pedir(&r, "POST", "/api/mapa/temas/preparar", Some(json!({"nombrar": false})), None).await.json()["tarea"].clone();
    assert_eq!(esperar_tarea(&r, &t).await["estado"], "terminada");
    let m = pedir(&r, "GET", "/api/mapa/temas", None, None).await;
    assert!(m.estado == StatusCode::OK && !m.json()["grupos"].as_array().unwrap().is_empty(), "{}", m.texto);
    let o = pedir(&r, "GET", "/api/obsidian", None, None).await;
    assert_eq!(o.estado, StatusCode::OK, "{}", o.texto);
}

/// Sin sitio donde escribir el registro (el disco lleno, la terminal cerrada) RAGIS sigue atendiendo.
#[tokio::test]
async fn arranca_y_responde_aunque_no_pueda_escribir_el_registro() {
    use std::io::{Read, Write};
    let raiz = std::env::temp_dir().join(format!("rr-sin-registro-{}", rust_ragis::util::unico()));
    std::fs::create_dir_all(raiz.join("datos")).unwrap();
    std::fs::write(raiz.join("datos/config.json"), r#"{"ollama":"http://127.0.0.1:9","modo_sin_red":true}"#).unwrap();
    let puerto = std::net::TcpListener::bind("127.0.0.1:0").unwrap().local_addr().unwrap().port();
    let mut p = std::process::Command::new(env!("CARGO_BIN_EXE_rust-ragis")).env("RAGIS_RAIZ", &raiz).env("RAGIS_PUERTO", puerto.to_string()).stdout(std::process::Stdio::piped()).stderr(std::process::Stdio::piped()).spawn().unwrap();
    // nadie lee ya lo que escribe: cada línea del registro da error
    p.stdout.take();
    p.stderr.take();
    let mut sal = String::new();
    // un minuto: con el equipo cargado tarda en arrancar
    for _ in 0..600 {
        tokio::time::sleep(std::time::Duration::from_millis(100)).await;
        if let Ok(mut s) = std::net::TcpStream::connect(("127.0.0.1", puerto)) {
            write!(s, "GET /api/sesion HTTP/1.1\r\nHost: 127.0.0.1:{puerto}\r\nConnection: close\r\n\r\n").unwrap();
            let _ = s.read_to_string(&mut sal);
            break;
        }
    }
    let murio = p.try_wait().unwrap();
    let _ = (p.kill(), p.wait());
    let _ = std::fs::remove_dir_all(&raiz);
    assert!(murio.is_none() && sal.starts_with("HTTP/1.1 200"), "{murio:?} {sal}");
}

/// Estado dice cuánto sitio queda.
#[tokio::test]
async fn estado_dice_el_espacio_libre() {
    let (_app, r) = preparar(false).await;
    let s = pedir(&r, "GET", "/api/salud?local=1", None, None).await.json();
    let e = s["comprobaciones"].as_array().unwrap().iter().find(|c| c["nombre"] == "Espacio en el disco").unwrap_or_else(|| panic!("{s}")).clone();
    assert!(e["detalle"].as_str().unwrap().contains(" libres"), "{e}");
}

/// Dos pestañas que importan la misma lista a la vez no dejan cada obra dos veces.
#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn la_misma_lista_dos_veces_a_la_vez_no_se_repite() {
    let (app, r) = preparar(false).await;
    let ris: String = (0..120).map(|i| format!("TY  - JOUR\nTI  - Obra {i} sobre el sentido de la vida en la vejez\nAU  - Prueba, A.\nPY  - 2020\nER  - \n")).collect();
    let una = || async { subir(&r, "/api/importar/bibliografia", &[("x.ris", &ris)]).await };
    let v = tokio::join!(una(), una(), una());
    let nuevos = |x: &Resp| x.json()["resumen"]["nuevos"].as_i64().unwrap();
    assert_eq!(nuevos(&v.0) + nuevos(&v.1) + nuevos(&v.2), 120);
    assert_eq!(n(&app, "SELECT count(*) FROM documentos"), 120);
}
