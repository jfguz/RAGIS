//! La segunda persona que codifica, en un servidor de equipos: a ciegas de verdad, y sin que nadie sin permiso vea nada.
#[path = "comun/banco.rs"]
mod banco;
mod comun;
use axum::{body::Body, http::Request};
use banco::*;
use serde_json::{json, Value};
use tower::ServiceExt;

const TEXTO: &str = "E: ¿Vive sola?\nP1: Sí, desde que enviudé.\nE: ¿Y el coro?\nP1: El coro zafiro me salvó.";

#[tokio::test(flavor = "multi_thread")]
async fn cada_quien_codifica_sin_ver_lo_de_la_otra() {
    let (b, admin) = Banco::nuevo().await;
    let (ana, s_ana) = b.persona(&admin, "Ana").await;
    let p = b.proyecto(&admin, "Uno", ana).await;
    let (_, s_beto) = b.persona(&admin, "Beto").await;
    let (leo, s_leo) = b.persona(&admin, "Leo").await;
    b.anadir(&s_ana, p, "Beto", "codireccion").await;
    b.anadir(&s_ana, p, "Leo", "codireccion").await;
    let sin_datos = json!(["biblioteca", "analizar", "revision", "escribir", "ia", "exportar", "ajustes", "equipo"]);
    assert_eq!(b.pide("PUT", &format!("/api/equipos/proyectos/{p}/miembros/{leo}"), Some(json!({"rol": "codireccion", "permisos": sin_datos})), &s_ana).await.estado, 200);
    let b = &b;
    let pide = |m: &'static str, r: &str, v: Value, s: &str| {
        let (r, s) = (format!("/p/{p}/api/{r}"), s.to_string());
        async move { b.pide(m, &r, (m != "GET").then_some(v), &s).await }
    };
    let nada = || json!({});

    let doc = pide("POST", "propios", json!({"titulo": "P1", "texto": TEXTO}), &s_ana).await.json()["id"].as_i64().unwrap();
    let mut c = vec![];
    for n in ["Pérdidas", "Grupo"] {
        c.push(pide("POST", "codigos", json!({"nombre": n}), &s_ana).await.json()["id"].as_i64().unwrap());
    }
    assert_eq!(pide("POST", &format!("documentos/{doc}/recortes"), json!({"texto": "El coro zafiro me salvó.", "codigos": [c[1]]}), &s_ana).await.estado, 200);
    pide("POST", "memos", json!({"titulo": "Zafiro", "texto": "Ana piensa", "doc_id": doc}), &s_ana).await;

    // Ana no es la segunda persona de lo que codificó, y con cuentas nadie codifica en nombre de otra
    let nueva = json!({"doc": doc, "unidad": "parrafo", "fuera": "E", "persona": "Eva"});
    assert_eq!(pide("POST", "codigos/segundas", nueva.clone(), &s_ana).await.estado, 400);
    assert_eq!(pide("POST", "codigos/segundas", nueva.clone(), &s_leo).await.estado, 403);
    let ve = |s: String| async move {
        let mut v = String::new();
        for r in [format!("documentos/{doc}/recortes"), "codigos/recortes".into(), "memos".into(), "recortes".into(), "codigos/libro?formato=csv".into(), "codigos/libro?formato=md".into(), "codigos/exportar?formato=csv".into(), "memos/exportar?formato=csv".into(), "memos/exportar?formato=md".into()] {
            let x = pide("GET", &r, json!({}), &s).await;
            assert_eq!(x.estado, 200, "{r}");
            v += &x.texto;
        }
        v
    };
    assert!(ve(s_beto.clone()).await.contains("zafiro"), "antes de empezar sí lo ve");
    let id = pide("POST", "codigos/segundas", nueva, &s_beto).await.json()["id"].as_i64().unwrap();
    let suya = format!("codigos/segundas/{id}");
    let v = pide("GET", &suya, nada(), &s_beto).await.json();
    assert_eq!((v["persona"].as_str().unwrap(), v["unidades"].as_array().unwrap().len()), ("Beto", 2));
    let (beto_ve, ana_ve) = (ve(s_beto.clone()).await.to_lowercase(), ve(s_ana.clone()).await.to_lowercase());
    assert!(!beto_ve.contains("zafiro") && !beto_ve.contains("ana piensa") && ana_ve.contains("ana piensa"), "{beto_ve}");

    // ni Ana mira lo de Beto, ni lo cambia, ni lo da por terminado
    for (m, r, v) in [("GET", suya.clone(), nada()), ("PUT", format!("{suya}/unidad"), json!({"unidad": 0, "codigos": [c[0]]})), ("PUT", format!("{suya}/estado"), json!({"estado": "terminada"}))] {
        assert_eq!(pide(m, &r, v, &s_ana).await.estado, 403, "{m} {r}");
    }
    for (u, k) in [(0, c[0]), (1, c[0])] {
        assert_eq!(pide("PUT", &format!("{suya}/unidad"), json!({"unidad": u, "codigos": [k]}), &s_beto).await.estado, 200);
    }
    assert_eq!(pide("PUT", &format!("{suya}/estado"), json!({"estado": "comparada"}), &s_beto).await.estado, 400, "sin terminar no se compara");
    for e in ["terminada", "comparada"] {
        assert_eq!(pide("PUT", &format!("{suya}/estado"), json!({"estado": e}), &s_beto).await.estado, 200);
    }

    // comparada, la ven las dos; y Leo, que no tiene «Datos del estudio», nada
    assert!(ve(s_beto.clone()).await.contains("zafiro"));
    for s in [&s_ana, &s_beto] {
        let x = pide("GET", &suya, nada(), s).await.json();
        let casos: Vec<_> = x["desacuerdos"].as_array().unwrap().iter().flat_map(|d| d["casos"].as_array().unwrap().iter().map(|k| (d["unidad"].as_i64().unwrap(), k["codigo"].as_i64().unwrap(), k["de"].as_i64().unwrap())).collect::<Vec<_>>()).collect();
        assert_eq!((x["primera"].as_str().unwrap(), casos), ("Ana", vec![(0, c[0], 2), (1, c[0], 2), (1, c[1], 1)]));
    }
    let decide = json!({"unidad": 1, "codigo": c[1], "decision": "si", "como": "una", "quien": "Eva"});
    for (m, r, v) in [("GET", suya.clone(), nada()), ("GET", "codigos/segundas".into(), nada()), ("GET", format!("codigos/segundas/voces/{doc}"), nada()), ("GET", "codigos/saturacion".into(), nada()), ("PUT", format!("{suya}/acuerdo"), decide.clone()), ("DELETE", suya.clone(), nada())] {
        let x = pide(m, &r, v, &s_leo).await;
        assert!(x.estado == 403 && !x.texto.to_lowercase().contains("zafiro"), "{m} {r}: {} {}", x.estado, x.texto);
    }
    assert_eq!(pide("PUT", &format!("{suya}/acuerdo"), decide, &s_ana).await.estado, 200);
    let x = pide("GET", &suya, nada(), &s_ana).await.json();
    assert_eq!(x["desacuerdos"][1]["casos"].as_array().unwrap().iter().find(|k| k["codigo"] == c[1]).unwrap()["quien"], "Ana", "lo resuelve quien tiene la cuenta");
    assert_eq!(pide("DELETE", &suya, nada(), &s_ana).await.estado, 400, "comparada no se borra");

    // Leo puede unir códigos: lo que Beto puso va con ellos aunque Leo no lo vea; y la historia dice quién y por qué
    assert_eq!(pide("POST", &format!("codigos/{}/unir", c[0]), json!({"a": c[1], "porque": "eran lo mismo"}), &s_leo).await.estado, 200);
    let h = pide("GET", "codigos/historia", nada(), &s_leo).await.json()["historia"][0].clone();
    assert_eq!((h["que"].as_str().unwrap(), h["codigo"].as_str().unwrap(), h["despues"].as_str().unwrap(), h["persona"].as_str().unwrap(), h["porque"].as_str().unwrap()), ("unido", "Pérdidas", "Grupo", "Leo", "eran lo mismo"));
    assert_eq!(pide("DELETE", &format!("codigos/{}", c[1]), nada(), &s_ana).await.estado, 200);
    // cuántos recortes de entrevistas llevaba, solo quien puede ver los datos del estudio
    let cuantos = |v: Value| v["historia"].as_array().unwrap().iter().map(|x| x["recortes"].as_i64().unwrap()).sum::<i64>();
    assert!(cuantos(pide("GET", "codigos/historia", nada(), &s_ana).await.json()) > 0);
    assert_eq!(cuantos(pide("GET", "codigos/historia", nada(), &s_leo).await.json()), 0);
}

/// Se corrige un nombre que se escapó: el recorte sigue en su sitio, y el nombre no queda en la auditoría.
#[tokio::test(flavor = "multi_thread")]
async fn corregir_una_entrevista_codificada() {
    let (b, admin) = Banco::nuevo().await;
    let (ana, s_ana) = b.persona(&admin, "Ana").await;
    let p = b.proyecto(&admin, "Uno", ana).await;
    let (_, s_beto) = b.persona(&admin, "Beto").await;
    b.anadir(&s_ana, p, "Beto", "codireccion").await;
    let b = &b;
    let pide = |m: &'static str, r: String, v: Option<Value>, s: &str| {
        let s = s.to_string();
        async move { b.pide(m, &format!("/p/{p}/api/{r}"), v, &s).await }
    };
    let texto = TEXTO.replace("coro zafiro", "coro de Berta");
    let doc = pide("POST", "propios".into(), Some(json!({"titulo": "P1", "texto": texto})), &s_ana).await.json()["id"].as_i64().unwrap();
    let codigo = pide("POST", "codigos".into(), Some(json!({"nombre": "Grupo"})), &s_ana).await.json()["id"].clone();
    pide("POST", format!("documentos/{doc}/recortes"), Some(json!({"texto": "El coro de Berta me salvó.", "codigos": [codigo]})), &s_ana).await;
    let u = format!("propios/{doc}/texto");
    let v = pide("GET", u.clone(), None, &s_ana).await.json();
    assert_eq!(v["texto"], texto);
    let nuevo = |de: &Value| Some(json!({"texto": texto.replace("Berta", "[Persona 1]"), "huella": de["huella"]}));
    // quien codifica a ciegas no toca el texto: el aviso de un recorte que desaparece le diría qué subrayó la primera persona
    let segunda = pide("POST", "codigos/segundas".into(), Some(json!({"doc": doc, "unidad": "frase"})), &s_beto).await.json()["id"].clone();
    assert_eq!(pide("PUT", u.clone(), nuevo(&v), &s_beto).await.estado, 400);
    assert_eq!(pide("DELETE", format!("codigos/segundas/{segunda}"), None, &s_beto).await.estado, 200);
    let x = pide("PUT", u.clone(), nuevo(&v), &s_ana).await;
    assert_eq!((x.estado.as_u16(), x.json()), (200, json!({"cambian": 1, "sin_sitio": 0})), "{}", x.texto);
    assert_eq!(pide("PUT", u.clone(), nuevo(&v), &s_ana).await.estado, 400, "ese ya no es el texto que había");
    let r = pide("GET", format!("documentos/{doc}/recortes"), None, &s_ana).await.json()["recortes"][0].clone();
    assert_eq!((r["texto"].as_str().unwrap(), r["codigos"].clone()), ("El coro de [Persona 1] me salvó.", json!([codigo])));
    let a = pide("GET", "auditoria?q=Corregir".into(), None, &s_ana).await;
    assert!(a.texto.contains("Corregir el texto de una entrevista") && !a.texto.contains("Berta") && !a.texto.contains("Persona 1"), "{}", a.texto);
}

/// Traer un proyecto de otro programa: mirar no guarda nada, y hace falta poder con los datos y con los códigos.
#[tokio::test(flavor = "multi_thread")]
async fn traer_un_proyecto_refi() {
    let (b, admin) = Banco::nuevo().await;
    let (ana, s_ana) = b.persona(&admin, "Ana").await;
    let p = b.proyecto(&admin, "Uno", ana).await;
    let (_, s_leo) = b.persona(&admin, "Leo").await;
    assert_eq!(b.anadir(&s_ana, p, "Leo", "asesoria").await.estado, 200);
    let doc = b.pide("POST", &format!("/p/{p}/api/propios"), Some(json!({"titulo": "P1", "texto": TEXTO})), &s_ana).await.json()["id"].as_i64().unwrap();
    b.pide("POST", &format!("/p/{p}/api/documentos/{doc}/recortes"), Some(json!({"texto": "coro zafiro"})), &s_ana).await;
    let qdpx = b.pide("GET", &format!("/p/{p}/api/codigos/exportar?formato=qdpx"), None, &s_ana).await.bytes;
    let otro = b.proyecto(&admin, "Dos", ana).await;
    assert_eq!(b.anadir(&s_ana, otro, "Leo", "asesoria").await.estado, 200);
    // sube bytes tal cual: las ayudas comunes solo suben texto
    let sube = |r: &str, s: &str| {
        let cuerpo = [b"--L\r\nContent-Disposition: form-data; name=\"archivo\"; filename=\"Marta.qdpx\"\r\n\r\n", &qdpx[..], b"\r\n--L--\r\n"].concat();
        let q = Request::builder().method("POST").uri(format!("{BASE}/p/{otro}/api/propios/{r}")).header("x-ragis-peticion", "1").header("cookie", s);
        let q = q.header("content-type", "multipart/form-data; boundary=L").body(Body::from(cuerpo)).unwrap();
        let r = b.r.clone();
        async move {
            let x = r.oneshot(q).await.unwrap();
            let estado = x.status().as_u16();
            (estado, serde_json::from_slice::<Value>(&axum::body::to_bytes(x.into_body(), 1 << 20).await.unwrap()).unwrap())
        }
    };
    for r in ["proyecto/mirar", "proyecto"] {
        assert_eq!(sube(r, &s_leo).await.0, 403);
    }
    let cuantos = || async { b.pide("GET", &format!("/p/{otro}/api/documentos?tipo=propio"), None, &s_ana).await.json()["documentos"].as_array().unwrap().len() };
    assert_eq!((sube("proyecto/mirar", &s_ana).await.1["recortes"].clone(), cuantos().await), (json!(1), 0));
    assert_eq!((sube("proyecto", &s_ana).await.1["entrevistas"].clone(), cuantos().await), (json!(1), 1));
    let a = b.pide("GET", &format!("/p/{otro}/api/auditoria?q=Traer"), None, &s_ana).await;
    assert!(a.texto.matches("Traer un proyecto de análisis cualitativo").count() == 1 && !a.texto.contains("Marta") && !a.texto.contains("zafiro"), "{}", a.texto);
}

/// Lo que intentó quien revisó esta parte: mirar lo de la otra persona por los lados, o cambiarlo sin verlo.
#[tokio::test(flavor = "multi_thread")]
async fn a_ciegas_no_hay_atajos() {
    let (b, admin) = Banco::nuevo().await;
    let (ana, s_ana) = b.persona(&admin, "Ana").await;
    let p = b.proyecto(&admin, "Uno", ana).await;
    let (_, s_beto) = b.persona(&admin, "Beto").await;
    let (leo, s_leo) = b.persona(&admin, "Leo").await;
    b.anadir(&s_ana, p, "Beto", "codireccion").await;
    b.anadir(&s_ana, p, "Leo", "codireccion").await;
    let sin_datos = json!(["biblioteca", "analizar", "revision", "escribir", "ia", "ajustes", "equipo"]);
    b.pide("PUT", &format!("/api/equipos/proyectos/{p}/miembros/{leo}"), Some(json!({"rol": "codireccion", "permisos": sin_datos})), &s_ana).await;
    let b = &b;
    let pide = |m: &'static str, r: &str, v: Value, s: &str| {
        let (r, s) = (format!("/p/{p}/api/{r}"), s.to_string());
        async move { b.pide(m, &r, (m != "GET").then_some(v), &s).await }
    };
    let nada = || json!({});
    let id = |v: Value| v["id"].as_i64().unwrap_or_else(|| panic!("sin id: {v}"));
    let doc = id(pide("POST", "propios", json!({"titulo": "P1", "texto": TEXTO}), &s_ana).await.json());
    let c = id(pide("POST", "codigos", json!({"nombre": "Grupo"}), &s_ana).await.json());
    assert_eq!(pide("POST", &format!("documentos/{doc}/recortes"), json!({"texto": "El coro zafiro me salvó.", "codigos": [c]}), &s_ana).await.estado, 200);
    let memo = id(pide("POST", "memos", json!({"titulo": "Zafiro", "texto": "Ana piensa", "doc_id": doc}), &s_ana).await.json());
    let recorte = pide("GET", &format!("documentos/{doc}/recortes"), nada(), &s_ana).await.json()["recortes"][0]["id"].as_i64().unwrap();
    let nodo = id(pide("POST", "tesis", json!({"tipo": "pregunta", "titulo": "¿Qué sostiene?"}), &s_ana).await.json());
    assert_eq!(pide("POST", &format!("tesis/{nodo}/evidencia"), json!({"tipo": "recorte", "ref": recorte.to_string(), "nota": "lo del zafiro es clave"}), &s_ana).await.estado, 200);

    // sin «Datos del estudio» no se cambia un recorte de entrevista dividiendo su código, ni se lee la nota de la tesis
    let divide = json!({"nombre": "Otro", "recortes": [recorte]});
    assert_eq!(pide("POST", &format!("codigos/{c}/dividir"), divide.clone(), &s_leo).await.estado, 403);
    assert!(pide("GET", "tesis", nada(), &s_ana).await.texto.contains("lo del zafiro es clave"));
    assert!(!pide("GET", "tesis", nada(), &s_leo).await.texto.contains("zafiro"));
    assert_eq!(pide("GET", "codigos/libro?formato=csv", nada(), &s_leo).await.estado, 403, "bajar el libro pide «Sacar archivos»");

    let nueva = json!({"doc": doc, "unidad": "parrafo", "fuera": "E"});
    let suya = format!("codigos/segundas/{}", id(pide("POST", "codigos/segundas", nueva.clone(), &s_beto).await.json()));
    // la auditoría no dice qué código puso cada cual ni dónde, a nadie
    assert_eq!(pide("PUT", &format!("{suya}/unidad"), json!({"unidad": 0, "codigos": [c]}), &s_beto).await.estado, 200);
    for s in [&s_ana, &s_beto, &s_leo] {
        let x = pide("GET", "auditoria", nada(), s).await;
        assert!(x.estado == 200 && !x.texto.contains("\\\"codigos\\\"") && !x.texto.contains("desde\\\""), "{}", x.texto);
    }
    // ni la tesis, ni las ideas
    for r in ["tesis", "ideas", "memos", "codigos/recortes"] {
        let x = pide("GET", r, nada(), &s_beto).await;
        assert!(!x.texto.contains("zafiro") && !x.texto.contains("Zafiro"), "{r}: {}", x.texto);
    }
    // no cambia lo que no ve, y no se le dice si acertó
    for (m, r, v) in [
        ("PUT", format!("recortes/{recorte}/codigos"), json!({"codigos": []})),
        ("DELETE", format!("recortes/{recorte}"), nada()),
        ("PUT", format!("memos/{memo}"), json!({"titulo": "x", "texto": "x"})),
        ("POST", "memos".into(), json!({"titulo": "x", "texto": "x", "doc_id": doc})),
        ("POST", format!("documentos/{doc}/recortes"), json!({"texto": "El coro", "codigos": [c]})),
        ("POST", format!("codigos/{c}/dividir"), divide),
    ] {
        assert_eq!(pide(m, &r, v, &s_beto).await.estado, 403, "{m} {r}");
    }
    // si la quita, ve lo de Ana y ya no puede volver a empezar
    assert_eq!(pide("DELETE", &suya, nada(), &s_beto).await.estado, 200);
    assert!(pide("GET", "memos", nada(), &s_beto).await.texto.contains("Ana piensa"));
    let x = pide("POST", "codigos/segundas", nueva, &s_beto).await;
    assert!(x.estado == 400 && x.texto.contains("ya codificó"), "{} {}", x.estado, x.texto);
    assert_eq!(pide("GET", "codigos/segundas", nada(), &s_ana).await.json()["segundas"].as_array().unwrap().len(), 0);
}

/// Ninguna ruta que escriba, ni las que sacan el proyecto entero, enseña lo que puso la primera persona ni deja cambiarlo.
#[tokio::test(flavor = "multi_thread")]
async fn al_escribir_tampoco_se_ve_lo_de_la_otra() {
    let (b, admin) = Banco::nuevo().await;
    let (ana, s_ana) = b.persona(&admin, "Ana").await;
    let p = b.proyecto(&admin, "Uno", ana).await;
    let (_, s_beto) = b.persona(&admin, "Beto").await;
    b.anadir(&s_ana, p, "Beto", "codireccion").await;
    let b = &b;
    let pide = |m: &'static str, r: &str, v: Value, s: &str| {
        let (r, s) = (format!("/p/{p}/api/{r}"), s.to_string());
        async move { b.pide(m, &r, (m != "GET").then_some(v), &s).await }
    };
    let nada = || json!({});
    let id = |v: Value| v["id"].as_i64().unwrap_or_else(|| panic!("sin id: {v}"));
    let doc = id(pide("POST", "propios", json!({"titulo": "P1", "texto": TEXTO}), &s_ana).await.json());
    let otra = id(pide("POST", "propios", json!({"titulo": "P2", "texto": "P2: Me gusta la radio."}), &s_ana).await.json());
    let c = id(pide("POST", "codigos", json!({"nombre": "Grupo"}), &s_ana).await.json());
    for (d, t) in [(doc, "El coro zafiro me salvó."), (otra, "Me gusta la radio.")] {
        assert_eq!(pide("POST", &format!("documentos/{d}/recortes"), json!({"texto": t, "codigos": [c], "nota": "nota zafiro"}), &s_ana).await.estado, 200);
    }
    // una matriz con la fila de esa entrevista, y una tabla con el código como variable
    let m = id(pide("POST", "matrices", json!({"nombre": "Casos", "columnas": [{"id": "x_tema", "nombre": "Tema", "pregunta": "¿Tema?"}], "documentos": [doc, otra]}), &s_ana).await.json());
    let celda = |d: i64, v: &str| json!({"documento": d, "columna": "x_tema", "valor": v});
    assert_eq!(pide("PUT", &format!("matrices/{m}/celda"), celda(doc, "coro zafiro"), &s_ana).await.estado, 200);
    assert_eq!(pide("PUT", &format!("matrices/{m}/celda"), celda(otra, "radio"), &s_ana).await.estado, 200);
    let t = comun::subir_como(&b.r, &format!("{BASE}/p/{p}/api/datos"), &[("casos.csv", "id,edad\nP1,70\nP2,68\n")], &s_ana).await.json();
    let t = t["id"].as_i64().unwrap_or_else(|| panic!("{t}"));
    assert_eq!(pide("PUT", &format!("datos/{t}/casos"), json!({"variable": "id", "de": {doc.to_string(): "P1", otra.to_string(): "P2"}}), &s_ana).await.estado, 200);
    let x = pide("POST", &format!("datos/{t}/codigos"), json!({"codigos": [c]}), &s_ana).await;
    assert_eq!(x.estado, 200, "{}", x.texto);
    // y otra calculada con ella
    let x = pide("POST", &format!("datos/{t}/variables"), json!({"nombre": "coro", "receta": {"como": "recodificar", "de": ["cod_Grupo"], "mapa": {"1": "canta", "0": "calla"}}}), &s_ana).await;
    assert_eq!(x.estado, 200, "{}", x.texto);
    let fila = |x: Value| x["filas"][0].clone();
    assert_eq!(fila(pide("GET", &format!("datos/{t}/filas"), nada(), &s_beto).await.json()), json!(["P1", "70", "1", "canta"]), "antes de empezar sí las ve");

    let suya = format!("codigos/segundas/{}", id(pide("POST", "codigos/segundas", json!({"doc": doc, "unidad": "parrafo", "fuera": "E"}), &s_beto).await.json()));

    let x = pide("PUT", "proyecto", json!({"nombre": "Coro", "datos": "anonimos"}), &s_ana).await;
    assert_eq!(x.estado, 200, "{}", x.texto);
    // lo que sale entero espera a que comparen
    for (r, v) in [("paquete", json!({"partes": ["citas"]})), ("paquete/vista", json!({"partes": ["citas"]})), (&*format!("datos/{t}/codigos"), json!({"codigos": [c]}))] {
        let x = pide("POST", r, v.clone(), &s_beto).await;
        assert!(x.estado == 409 && x.texto.contains("a ciegas"), "{r}: {} {}", x.estado, x.texto);
        let x = pide("POST", r, v, &s_ana).await;
        assert_eq!(x.estado, 200, "{r}: Ana sí: {}", x.texto);
    }
    let copia = pide("POST", "respaldos", nada(), &s_ana).await.json()["respaldo"]["nombre"].as_str().unwrap().to_string();
    assert_eq!(pide("GET", &format!("respaldos/{copia}"), nada(), &s_beto).await.estado, 409);

    // las variables sacadas de los códigos le llegan vacías, y Ana las sigue viendo
    for r in [format!("datos/{t}/filas"), format!("datos/{t}/csv")] {
        let (de_beto, de_ana) = (pide("GET", &r, nada(), &s_beto).await, pide("GET", &r, nada(), &s_ana).await);
        assert!(de_beto.estado == 200 && !de_beto.texto.contains("canta") && de_ana.texto.contains("canta"), "{r}: {}", de_beto.texto);
    }
    // cambiar otra cosa de la tabla no las borra
    assert_eq!(pide("PUT", &format!("datos/{t}"), json!({"nombre": "Casos 2026"}), &s_beto).await.estado, 200);
    assert_eq!(fila(pide("GET", &format!("datos/{t}/filas"), nada(), &s_ana).await.json()), json!(["P1", "70", "1", "canta", "1"]));

    // el agente cuenta lo que cada cual ve, y lo que Ana preguntó antes no se lo dice a Beto
    let cuenta = json!({"pregunta": "¿Cuántos artículos dicen coro?"});
    let de_ana = pide("POST", "preguntar", cuenta.clone(), &s_ana).await;
    assert!(de_ana.estado == 200 && de_ana.texto.contains("coro zafiro"), "{} {}", de_ana.estado, de_ana.texto);
    let de_beto = pide("POST", "preguntar", cuenta, &s_beto).await;
    assert!(de_beto.estado == 200 && !de_beto.texto.contains("zafiro\",\"pagina") && !de_beto.texto.contains("coro zafiro\""), "{}", de_beto.texto);
    let (suyas, todas) = (pide("GET", "preguntas", nada(), &s_beto).await.texto, pide("GET", "preguntas", nada(), &s_ana).await.texto);
    assert!(!suyas.contains("coro zafiro\"") && todas.contains("coro zafiro\""), "{suyas}");

    // la matriz que devuelve una escritura va sin esa fila, y sus celdas no se tocan
    for (m_, r, v) in [("PUT", format!("matrices/{m}"), json!({"nombre": "Casos b"})), ("POST", format!("matrices/{m}/documentos"), json!({"documentos": []}))] {
        let x = pide(m_, &r, v, &s_beto).await;
        assert!(x.estado == 200 && x.texto.contains("radio") && !x.texto.contains("zafiro"), "{r}: {} {}", x.estado, x.texto);
    }
    for (m_, r, v) in [
        ("PUT", format!("matrices/{m}/celda"), json!({"documento": doc, "columna": "x_tema", "confirmar": true})),
        ("PUT", format!("matrices/{m}/celda"), celda(doc, "otra cosa")),
        ("DELETE", format!("matrices/{m}/celda"), celda(doc, "")),
        ("DELETE", format!("matrices/{m}/documentos"), json!({"documentos": [doc]})),
        ("PUT", format!("matrices/{m}"), json!({"columnas": []})),
        ("PUT", format!("matrices/{m}"), json!({"columnas": [{"id": "x_tema", "nombre": "Tema", "pregunta": "¿Otra?"}]})),
        ("DELETE", format!("matrices/{m}"), nada()),
        ("DELETE", format!("codigos/{c}"), nada()),
        ("DELETE", format!("documentos/{doc}"), nada()),
    ] {
        let x = pide(m_, &r, v, &s_beto).await;
        assert!(x.estado.is_client_error() && !x.texto.contains("zafiro"), "{m_} {r}: {} {}", x.estado, x.texto);
    }
    assert!(pide("GET", &format!("matrices/{m}"), nada(), &s_ana).await.texto.contains("coro zafiro"));
    // lo demás lo sigue haciendo
    for (m_, r, v) in [
        ("PUT", format!("matrices/{m}/celda"), celda(otra, "la radio")),
        ("POST", format!("documentos/{otra}/recortes"), json!({"texto": "la radio", "codigos": [c]})),
        ("POST", "memos".into(), json!({"titulo": "Libre", "texto": "Mío"})),
        ("POST", "tesis".into(), json!({"tipo": "pregunta", "titulo": "¿Y ahora?"})),
        ("POST", "codigos".into(), json!({"nombre": "Nuevo"})),
        ("POST", "propios".into(), json!({"titulo": "P3", "texto": "P3: Nada."})),
        ("DELETE", format!("documentos/{otra}"), nada()),
    ] {
        let x = pide(m_, &r, v, &s_beto).await;
        assert_eq!(x.estado, 200, "{m_} {r}: {}", x.texto);
    }
    // cuando comparan, todo vuelve
    assert_eq!(pide("DELETE", &suya, nada(), &s_beto).await.estado, 200);
    assert!(pide("GET", &format!("matrices/{m}"), nada(), &s_beto).await.texto.contains("coro zafiro"));
    assert!(pide("GET", &format!("datos/{t}/filas"), nada(), &s_beto).await.texto.contains("canta"));
    assert_eq!(pide("GET", &format!("respaldos/{copia}"), nada(), &s_beto).await.estado, 200);
}
