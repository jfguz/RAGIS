//! Lo que pasa alrededor de las cuentas de un servidor de equipos: claves que dejan de valer, nombres que se confunden, quién
//! puede irse, qué se dice del servidor, y recuperar una copia mientras otra persona escribe.
#[path = "comun/banco.rs"]
mod banco;
mod comun;
use banco::*;
use comun::*;
use serde_json::{json, Value};

#[tokio::test(flavor = "multi_thread")]
async fn con_la_contrasena_nueva_o_tras_una_baja_no_vale_ninguna_clave_de_antes() {
    let (b, admin) = Banco::nuevo().await;
    let (ana, s) = b.persona(&admin, "Ana").await;
    let (_, eva) = b.persona(&admin, "Eva").await;
    let (p, archivado) = (b.proyecto(&admin, "Uno", ana).await, b.proyecto(&admin, "Dos", ana).await);
    b.anadir(&s, p, "Eva", "direccion").await;
    let crear = |p: i64, s: String| { let b = &b; async move { b.pide("POST", &format!("/p/{p}/api/navegador/claves"), Some(json!({"nombre": "Edge"})), &s).await } };
    let cuantas = |p: i64| -> i64 { rust_ragis::db::abrir(&b.raiz.join(format!("equipos/proyectos/{p}/datos/ragis.sqlite"))).unwrap().query_row("SELECT count(*) FROM navegador_claves WHERE persona_id=?", [ana], |r| r.get(0)).unwrap() };
    for q in [p, archivado] {
        assert_eq!(crear(q, s.clone()).await.estado, 200);
    }
    assert_eq!(crear(p, eva).await.estado, 200);
    assert_eq!(b.pide("PUT", &format!("/api/equipos/proyectos/{archivado}"), Some(json!({"nombre": "Dos", "archivado": true})), &admin).await.estado, 200);
    assert_eq!((cuantas(p), cuantas(archivado)), (1, 1));
    let x = b.pide("POST", "/api/equipos/clave", Some(json!({"actual": CLAVE, "nueva": "otras cuatro palabras distintas"})), &s).await;
    assert_eq!(x.estado, 200, "{}", x.texto);
    let s = galleta(&x);
    assert_eq!((cuantas(p), cuantas(archivado)), (0, 0));
    // una baja también las anula: si vuelve, no reviven
    assert_eq!(crear(p, s).await.estado, 200);
    for activa in [false, true] {
        assert_eq!(b.pide("PUT", &format!("/api/equipos/personas/{ana}"), Some(json!({"activa": activa})), &admin).await.estado, 200);
    }
    assert_eq!(cuantas(p), 0);
    let todas: i64 = rust_ragis::db::abrir(&b.raiz.join(format!("equipos/proyectos/{p}/datos/ragis.sqlite"))).unwrap().query_row("SELECT count(*) FROM navegador_claves", [], |r| r.get(0)).unwrap();
    assert_eq!(todas, 1, "las de Eva siguen");
}

#[tokio::test(flavor = "multi_thread")]
async fn dos_nombres_que_se_leen_igual_no() {
    let (b, admin) = Banco::nuevo().await;
    let alta = |n: &str, i: usize| { let (b, a, n) = (&b, admin.clone(), n.to_string()); async move { b.pide("POST", "/api/equipos/personas", Some(json!({"nombre": n, "correo": format!("p{i}@ejemplo.org")})), &a).await } };
    assert_eq!(alta("Carla  Soto", 0).await.estado, 200);
    let v = b.pide("GET", "/api/equipos/personas", None, &admin).await;
    assert!(v.texto.contains("\"Carla Soto\""), "{}", v.texto);
    for (i, n) in ["carla  soto", "Carla\u{200b} Soto", "\u{421}arla Soto", "Carla\u{a0}Sotó", "Carla-Soto", "Carla Soto\u{202e}"].iter().enumerate() {
        assert_eq!(alta(n, i + 1).await.estado, 400, "{n:?}");
    }
    for (i, n) in ["Carla Sotomayor", "Мария Иванова", "José Ñúñez-O’Brien", "李 雷"].iter().enumerate() {
        assert_eq!(alta(n, i + 20).await.estado, 200, "{n}");
    }
}

#[tokio::test(flavor = "multi_thread")]
async fn nadie_deja_el_proyecto_sin_quien_lo_lleve_ni_averigua_lo_del_servidor() {
    let (b, admin) = Banco::nuevo().await;
    let (ana, s) = b.persona(&admin, "Ana").await;
    let (eva, s_eva) = b.persona(&admin, "Eva").await;
    let p = b.proyecto(&admin, "Uno", ana).await;
    b.anadir(&s, p, "Eva", "revision").await;
    let irse = |id: i64, s: String| { let b = &b; async move { b.pide("DELETE", &format!("/api/equipos/proyectos/{p}/miembros/{id}"), None, &s).await } };
    let x = irse(ana, s.clone()).await;
    assert!(x.estado == 400 && x.texto.contains("Nadie más"), "{}", x.texto);
    // si la carpeta existe o no, se dice lo mismo
    let carpeta = |c: String| { let (b, s) = (&b, s.clone()); async move { b.pide("PUT", &format!("/p/{p}/api/ajustes"), Some(json!({"respaldo_carpeta": c})), &s).await } };
    let (si, no) = (carpeta(b.raiz.to_string_lossy().into_owned()).await, carpeta("/no/existe".into()).await);
    assert_eq!((si.estado.as_u16(), &si.texto), (403, &no.texto));
    // dónde está Ollama lo sabe quien lleva los ajustes
    let dir = "http://127.0.0.1";
    for (ruta, quien, sale) in [("salud?local=1", &s, true), ("salud?local=1", &s_eva, false), ("primeros-pasos", &s, true), ("primeros-pasos", &s_eva, false)] {
        let x = b.pide("GET", &format!("/p/{p}/api/{ruta}"), None, quien).await;
        assert_eq!((x.estado.as_u16(), x.texto.contains(dir)), (200, sale), "{ruta}: {}", x.texto);
    }
    // con otra persona que las lleve, sí se puede ir
    assert_eq!(b.pide("PUT", &format!("/api/equipos/proyectos/{p}/miembros/{eva}"), Some(json!({"rol": "revision", "permisos": ["revision", "equipo"]})), &s).await.estado, 200);
    assert_eq!(irse(ana, s).await.estado, 200);
}

/// El título de una entrevista puede llevar el nombre de quien la dio.
#[tokio::test(flavor = "multi_thread")]
async fn lo_propio_no_se_busca_en_las_bases_de_fuera() {
    let (app, r) = preparar(false).await;
    let x = pedir(&r, "POST", "/api/propios", Some(json!({"titulo": "Entrevista a Obdulia Carrascal", "texto": "Obdulia: el huerto me da la vida. ".repeat(12)})), None).await;
    assert!(x.estado.is_success(), "{}", x.texto);
    let id: i64 = app.conexion().unwrap().query_row("SELECT id FROM documentos WHERE propio=1", [], |r| r.get(0)).unwrap();
    for (metodo, ruta) in [("POST", "ficha"), ("GET", "pdfs-abiertos"), ("POST", "verificar-doi")] {
        let x = pedir(&r, metodo, &format!("/api/documentos/{id}/{ruta}"), None, None).await;
        assert!(x.estado == 400 && x.texto.contains("material tuyo"), "{ruta}: {} {}", x.estado, x.texto);
    }
}

/// Nada de lo que RAGIS dio por guardado se pierde al volver a una copia: o está en la base recuperada, o en la que se guardó antes.
#[tokio::test(flavor = "multi_thread")]
async fn recuperar_una_copia_no_pierde_lo_que_otra_persona_guarda_entretanto() {
    let (b, admin) = Banco::nuevo().await;
    let (ana, s) = b.persona(&admin, "Ana").await;
    let p = b.proyecto(&admin, "Uno", ana).await;
    let copia = b.pide("POST", &format!("/p/{p}/api/respaldos"), None, &s).await.json()["respaldo"]["nombre"].as_str().unwrap().to_string();
    let parar = std::sync::Arc::new(std::sync::atomic::AtomicBool::new(false));
    let escriben: Vec<_> = (0..4)
        .map(|h| {
            let (r, s, parar) = (b.r.clone(), s.clone(), parar.clone());
            tokio::spawn(async move {
                let mut v: Vec<String> = vec![];
                for n in 0.. {
                    if parar.load(std::sync::atomic::Ordering::Relaxed) {
                        break;
                    }
                    let t = format!("memo-{h}-{n}.");
                    let x = pedir(&r, "POST", &format!("{BASE}/p/{p}/api/memos"), Some(json!({"titulo": t, "texto": t})), Some(&s)).await;
                    assert!(x.estado.is_success(), "{} {}", x.estado, x.texto);
                    v.push(t);
                }
                v
            })
        })
        .collect();
    tokio::time::sleep(std::time::Duration::from_millis(150)).await;
    let mut antes = vec![];
    for _ in 0..3 {
        let x = b.pide("POST", &format!("/p/{p}/api/respaldos/{copia}/restaurar"), None, &s).await;
        assert_eq!(x.estado, 200, "{}", x.texto);
        antes.push(x.json()["antes"].as_str().unwrap().to_string());
        // cada copia lleva en su nombre el segundo en que se hizo
        tokio::time::sleep(std::time::Duration::from_millis(1100)).await;
    }
    parar.store(true, std::sync::atomic::Ordering::Relaxed);
    // se mira cuando han acabado todas: la última de cada una podía entrar después de leer la base
    let mut dados = vec![];
    for e in escriben {
        dados.extend(e.await.unwrap());
    }
    let datos = b.raiz.join(format!("equipos/proyectos/{p}/datos"));
    let mut hay = std::collections::HashSet::new();
    for ruta in antes.iter().map(|a| datos.join("respaldos").join(a)).chain([datos.join("ragis.sqlite")]) {
        let c = rusqlite::Connection::open(ruta).unwrap();
        hay.extend(c.prepare("SELECT texto FROM memos").unwrap().query_map([], |r| r.get::<_, String>(0)).unwrap().map(Result::unwrap));
    }
    let perdidos: Vec<&String> = dados.iter().filter(|t| !hay.contains(*t)).collect();
    assert!(perdidos.is_empty(), "de {} se perdieron {perdidos:?}", dados.len());
    assert!(dados.len() > 20, "casi no escribió nadie: {}", dados.len());
    let _: Value = b.pide("GET", &format!("/p/{p}/api/memos"), None, &s).await.json();
}
