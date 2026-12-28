//! El orden de cribado, el riesgo de sesgo y las cuentas de los artículos y del borrador, por la API.
mod comun;
use comun::*;
use serde_json::json;

fn ris(n: usize) -> String {
    (0..n)
        .map(|i| {
            let (t, a) = if i % 6 == 5 { (format!("Purpose in life and dementia: cohort {i}"), "Cognitive decline in older adults with purpose.") } else { (format!("Compost for urban gardens, trial {i}"), "Soil, rain and vegetables.") };
            format!("TY  - JOUR\nTI  - {t}\nAU  - Autor{i}, A.\nPY  - 2020\nAB  - {a}\nER  - \n")
        })
        .collect()
}

#[tokio::test(flavor = "multi_thread")]
async fn cribar_por_parecido_y_valorar_el_sesgo() {
    let (_app, r) = preparar(false).await;
    let v = pedir(&r, "POST", "/api/revisiones", Some(json!({"id": 0, "creada": 0, "nombre": "Propósito", "pregunta": "", "incluir": "", "excluir": ""})), None).await.json();
    let id = v["revision"]["id"].as_i64().unwrap();
    subir(&r, &format!("/api/revisiones/{id}/archivo"), &[("todo.ris", &ris(30))]).await;
    let lista = |orden: &'static str| {
        let r = &r;
        async move { pedir(r, "GET", &format!("/api/revisiones/{id}/registros?vista=pendientes_ta{orden}"), None, None).await.json()["registros"].as_array().unwrap().clone() }
    };
    let todos = lista("").await;
    assert_eq!(todos.len(), 30);
    let es = |x: &serde_json::Value| x["titulo"].as_str().unwrap().contains("Purpose");
    // uno dentro y uno fuera: los otros cuatro parecidos pasan delante, y no falta ninguno
    let decidir = |reg: i64, fase: &'static str, d: &'static str| {
        let r = &r;
        async move { assert_eq!(pedir(r, "PUT", &format!("/api/registros/{reg}"), Some(json!({"fase": fase, "decision": d})), None).await.estado.as_u16(), 200) }
    };
    let (dentro, fuera) = (todos.iter().find(|x| es(x)).unwrap()["id"].as_i64().unwrap(), todos[0]["id"].as_i64().unwrap());
    decidir(dentro, "ta", "incluir").await;
    decidir(fuera, "ta", "excluir").await;
    let orden = lista("&orden=parecido").await;
    assert_eq!(orden.len(), 28);
    assert!(orden[..4].iter().all(es) && !orden[4..].iter().any(es));
    assert!(!es(&lista("").await[0]), "sin pedirlo, como llegaron");

    // el sesgo: hace falta un estudio incluido y elegir instrumento
    let tabla = format!("/api/revisiones/{id}/sesgo");
    assert!(pedir(&r, "GET", &tabla, None, None).await.json()["estudios"].as_array().unwrap().is_empty());
    decidir(dentro, "ft", "incluir").await;
    let casilla = |d: i64| format!("/api/registros/{dentro}/sesgo/{d}");
    assert_eq!(pedir(&r, "PUT", &casilla(0), Some(json!({"juicio": "bajo"})), None).await.estado.as_u16(), 404, "aún sin instrumento");
    assert_eq!(pedir(&r, "PUT", &tabla, Some(json!({"instrumento": "otro"})), None).await.estado.as_u16(), 400);
    assert_eq!(pedir(&r, "PUT", &tabla, Some(json!({"instrumento": "rob2"})), None).await.estado.as_u16(), 200);
    let v = pedir(&r, "GET", &tabla, None, None).await.json();
    assert_eq!(v["instrumento"]["dominios"].as_array().unwrap().len(), 5);
    for d in 0..5 {
        let j = if d == 2 { "dudas" } else { "bajo" };
        assert_eq!(pedir(&r, "PUT", &casilla(d), Some(json!({"juicio": j, "razon": "Se fue <gente>", "cita": "12 lost", "pagina": 4})), None).await.estado.as_u16(), 200);
    }
    assert_eq!(pedir(&r, "PUT", &casilla(9), Some(json!({"juicio": "bajo"})), None).await.estado.as_u16(), 400);
    assert_eq!(pedir(&r, "PUT", &casilla(0), Some(json!({"juicio": "critico"})), None).await.estado.as_u16(), 400, "RoB 2 no tiene ese juicio");
    let e = pedir(&r, "GET", &tabla, None, None).await.json()["estudios"][0].clone();
    assert_eq!((e["propuesto"].as_str(), e["global"].is_null(), e["juicios"][2]["pagina"].as_i64()), (Some("dudas"), true, Some(4)));
    pedir(&r, "PUT", &casilla(-1), Some(json!({"juicio": "alto", "razon": "Se suman"})), None).await;
    let figura = |q: &'static str| {
        let r = &r;
        async move { pedir(r, "GET", &format!("/api/revisiones/{id}/sesgo/figura?{q}"), None, None).await }
    };
    let svg = figura("formato=svg&idioma=en").await.texto;
    assert!(svg.starts_with("<svg") && svg.contains("Risk of bias") && svg.contains("Some concerns") && !svg.contains("<gente>"));
    // el juicio de cada estudio, también con palabras
    let desc = svg.split_once("<desc>").and_then(|x| x.1.split_once("</desc>")).unwrap().0;
    assert!(svg.contains(" role=\"img\"><title>Risk of bias · ") && desc.contains("D1: ") && desc.contains("D1 low, D2 low, D3 some concerns, D4 low, D5 low, Overall high."), "{desc}");
    assert!(figura("formato=csv&idioma=en").await.texto.contains("Low,Low,Some concerns,Low,Low,High"));
    assert!(figura("formato=md").await.texto.contains("«12 lost» (p. 4)"));
    // cambiar de instrumento no borra lo valorado
    pedir(&r, "PUT", &tabla, Some(json!({"instrumento": "transversal"})), None).await;
    assert_eq!(pedir(&r, "PUT", &tabla, Some(json!({"instrumento": "rob2"})), None).await.estado.as_u16(), 200);
    let v = pedir(&r, "GET", &tabla, None, None).await.json();
    assert_eq!(v["estudios"][0]["global"]["juicio"], "alto");
    // con las preguntas de ayuda se propone un juicio, y se guardan las respuestas
    let propuesta = |i: &'static str, d: i64, v: &'static str| {
        let r = &r;
        async move { pedir(r, "GET", &format!("/api/sesgo/propuesta?instrumento={i}&dominio={d}&respuestas={v}"), None, None).await }
    };
    assert_eq!(propuesta("rob2", 0, "si,si,prob_si").await.json()["juicio"], "bajo");
    assert_eq!(propuesta("robins-i", 0, "si,si,si,si").await.json()["juicio"], "moderado", "sin reparto al azar no se propone bajo");
    for malas in [json!(["quizá"]), json!(["si", "si", "si", "si"])] {
        assert_eq!(pedir(&r, "PUT", &casilla(0), Some(json!({"juicio": "bajo", "respuestas": malas})), None).await.estado.as_u16(), 400);
    }
    assert_eq!(pedir(&r, "PUT", &casilla(0), Some(json!({"juicio": "bajo", "respuestas": ["si", "si", "prob_si"]})), None).await.estado.as_u16(), 200);
    // otra persona valora sin ver lo primero; se comparan y se acuerda
    let suya = |d: i64| format!("/api/registros/{dentro}/sesgo/{d}?revisor=Ana");
    for (d, j) in [(0, "bajo"), (1, "alto"), (2, "dudas")] {
        assert_eq!(pedir(&r, "PUT", &suya(d), Some(json!({"juicio": j, "razon": "Según Ana"})), None).await.estado.as_u16(), 200);
    }
    let v = pedir(&r, "GET", &format!("{tabla}?revisor=Ana"), None, None).await.json();
    assert_eq!((v["revisores"][0].as_str(), v["estudios"][0]["juicios"][1]["juicio"].as_str(), v["estudios"][0]["juicios"][3].is_null()), (Some("Ana"), Some("alto"), true));
    let acuerdo = |r: axum::Router| async move { pedir(&r, "GET", &format!("/api/revisiones/{id}/sesgo/acuerdo?revisor=Ana"), None, None).await.json() };
    let a = acuerdo(r.clone()).await;
    assert_eq!((a["ambas"].as_i64(), a["iguales"].as_i64(), a["sin_resolver"].as_i64(), a["por_valorar"].as_i64()), (Some(3), Some(2), Some(1), Some(2)));
    let pactar = |j: serde_json::Value| {
        let r = &r;
        async move { assert_eq!(pedir(r, "PUT", &format!("/api/registros/{dentro}/sesgo/1/pactado"), Some(j), None).await.estado.as_u16(), 200) }
    };
    pactar(json!({"juicio": "alto", "razon": "Según Ana"})).await;
    let a = acuerdo(r.clone()).await;
    assert_eq!((a["iguales"].as_i64(), a["sin_resolver"].as_i64()), (Some(2), Some(0)), "el acuerdo no sube por haberlo hablado");
    let v = pedir(&r, "GET", &tabla, None, None).await.json();
    assert_eq!((v["estudios"][0]["juicios"][1]["juicio"].as_str(), v["estudios"][0]["juicios"][1]["razon"].as_str()), (Some("alto"), Some("Según Ana")));
    let md = figura("formato=md&idioma=en").await.texto;
    assert!(md.contains("resolved after comparing") && !md.contains("consensus"), "nadie ha dicho que fuera por consenso: {md}");
    pactar(json!({"juicio": "alto", "razon": "Según Ana", "como": "consenso"})).await;
    assert!(figura("formato=md&idioma=en").await.texto.contains("resolved by consensus"));
    pactar(json!({"juicio": ""})).await;
    assert_eq!(pedir(&r, "GET", &tabla, None, None).await.json()["estudios"][0]["juicios"][1]["juicio"], "bajo", "se vuelve a lo primero");
    // QUADAS-2 tiene además tres casillas de aplicabilidad
    assert_eq!(pedir(&r, "PUT", &tabla, Some(json!({"instrumento": "quadas-2"})), None).await.estado.as_u16(), 200);
    let v = pedir(&r, "GET", &tabla, None, None).await.json();
    assert_eq!((v["instrumento"]["dominios"].as_array().unwrap().len(), v["instrumento"]["aplica"].as_array().unwrap().len()), (4, 3));
    assert_eq!(pedir(&r, "PUT", &casilla(12), Some(json!({"juicio": "alto"})), None).await.estado.as_u16(), 200);
    assert_eq!(pedir(&r, "PUT", &casilla(13), Some(json!({"juicio": "alto"})), None).await.estado.as_u16(), 400);
    let e = pedir(&r, "GET", &tabla, None, None).await.json()["estudios"][0].clone();
    assert_eq!((e["aplica"][2]["juicio"].as_str(), e["propuesto"].is_null()), (Some("alto"), true), "la aplicabilidad no entra en el total");

    // la certeza de un resultado
    let certeza = format!("/api/revisiones/{id}/certeza");
    let datos = |razon: &str| json!({"resultado": "Mortalidad", "diseno": "ensayos", "estudios": 3, "participantes": 320, "efecto": "HR = 0,83", "ajustes": {"imprecision": {"nivel": -1, "razon": razon}}});
    assert_eq!(pedir(&r, "POST", &certeza, Some(datos("")), None).await.estado.as_u16(), 400, "hay que decir por qué");
    assert_eq!(pedir(&r, "POST", &certeza, Some(datos("Poca gente")), None).await.estado.as_u16(), 200);
    let v = pedir(&r, "GET", &certeza, None, None).await.json();
    assert_eq!((v["resultados"][0]["nivel"].as_i64(), v["factores"].as_array().unwrap().len()), (Some(3), 8));
    let p = pedir(&r, "GET", &format!("{certeza}/pistas?participantes=320"), None, None).await.json();
    assert!(p["pistas"]["imprecision"][0].as_str().unwrap().contains("320"));
    let doc = pedir(&r, "GET", &format!("{certeza}/exportar?formato=md&idioma=en"), None, None).await.texto;
    assert!(doc.contains("Summary of findings") && doc.contains("Moderate") && doc.contains("Poca gente"), "{doc}");
    let uno = v["resultados"][0]["id"].as_i64().unwrap();
    assert_eq!(pedir(&r, "DELETE", &format!("/api/certezas/{uno}"), None, None).await.estado.as_u16(), 200);
    assert!(pedir(&r, "GET", &certeza, None, None).await.json()["resultados"].as_array().unwrap().is_empty());
    let prisma = pedir(&r, "GET", &format!("/api/revisiones/{id}/prisma.svg?idioma=en"), None, None).await.texto;
    assert!(prisma.contains("Records screened (n = 2)") && prisma.contains("pending (n = 28)") && !prisma.contains("Registros"), "{prisma}");
}

#[tokio::test(flavor = "multi_thread")]
async fn las_cuentas_de_un_articulo() {
    let (_app, r) = preparar(false).await;
    let t = "# Purpose and age\n\nResults. Women scored higher, t(28) = 1.20, p < .05, and 23 of 51 people (54.1 %) left. Age was unrelated, F(1, 45) = 0.40, p = .53.\n\nFunding: This research received no external funding. Data are available on Zenodo at https://doi.org/10.5281/zenodo.1.";
    subir(&r, "/api/subir", &[("cuentas.md", t)]).await;
    let id = id_por_titulo(&pedir(&r, "GET", "/api/documentos", None, None).await.json(), "Purpose and age");
    let v = pedir(&r, "GET", &format!("/api/documentos/{id}/estadisticos"), None, None).await.json();
    let estados: Vec<&str> = v["cuentas"].as_array().unwrap().iter().map(|c| c["estado"].as_str().unwrap()).collect();
    assert_eq!(estados, ["cambia", "no_cuadra", "ok"]);
    let senal = |k: &str| v["senales"].as_array().unwrap().iter().find(|x| x["clase"] == k).unwrap()["estado"].as_str().unwrap().to_string();
    assert_eq!((senal("financiacion").as_str(), senal("datos").as_str(), senal("registro").as_str()), ("no", "declara", ""));
}

/// En el modo personal basta con mirar el acuerdo para que lo que dijo cada persona quede fijo.
#[tokio::test(flavor = "multi_thread")]
async fn la_kappa_no_se_arregla_despues_de_verla() {
    let (_app, r) = preparar(false).await;
    let v = pedir(&r, "POST", "/api/revisiones", Some(json!({"id": 0, "creada": 0, "nombre": "R", "pregunta": "", "incluir": "", "excluir": ""})), None).await.json();
    let id = v["revision"]["id"].as_i64().unwrap();
    subir(&r, &format!("/api/revisiones/{id}/archivo"), &[("todo.ris", &ris(4))]).await;
    let ids: Vec<i64> = pedir(&r, "GET", &format!("/api/revisiones/{id}/registros"), None, None).await.json()["registros"].as_array().unwrap().iter().map(|x| x["id"].as_i64().unwrap()).collect();
    let pon = |ruta: String, j: serde_json::Value| {
        let r = &r;
        async move { pedir(r, "PUT", &ruta, Some(j), None).await.estado.as_u16() }
    };
    for (i, (a, b)) in [("incluir", "incluir"), ("excluir", "incluir"), ("excluir", "excluir"), ("excluir", "excluir")].iter().enumerate() {
        assert_eq!(pon(format!("/api/registros/{}", ids[i]), json!({"fase": "ta", "decision": a})).await, 200);
        assert_eq!(pon(format!("/api/registros/{}/segundo", ids[i]), json!({"revisor": "Ana", "fase": "ta", "decision": b})).await, 200);
    }
    let ver = || async { pedir(&r, "GET", &format!("/api/revisiones/{id}/acuerdo?revisor=Ana&fase=ta"), None, None).await.json() };
    // po = 3/4, pe = (1·2 + 3·2)/16: κ = 0,50
    assert_eq!(ver().await["kappa"], 0.5);
    assert_eq!(pon(format!("/api/registros/{}", ids[1]), json!({"fase": "ta", "decision": "incluir"})).await, 200);
    let a = ver().await;
    assert_eq!((a["kappa"].as_f64(), a["desacuerdos"][0]["como"].as_str()), (Some(0.5), Some("una")));
    assert_eq!(pon(format!("/api/registros/{}/segundo", ids[1]), json!({"revisor": "Ana", "fase": "ta", "decision": "excluir"})).await, 400);
    assert_eq!(pon(format!("/api/registros/{}/pactado", ids[1]), json!({"fase": "ta", "decision": "incluir", "como": "consenso"})).await, 200);
    let a = ver().await;
    assert_eq!((a["kappa"].as_f64(), a["resueltos"]["consenso"].as_i64(), a["resueltos"]["una"].as_i64()), (Some(0.5), Some(1), Some(0)));
}

/// Lo mismo en el riesgo de sesgo; y el método dice quién resolvió los desacuerdos solo si se anotó.
#[tokio::test(flavor = "multi_thread")]
async fn la_kappa_del_sesgo_tampoco_se_arregla_despues_de_verla() {
    let (_app, r) = preparar(false).await;
    let v = pedir(&r, "POST", "/api/revisiones", Some(json!({"id": 0, "creada": 0, "nombre": "R", "pregunta": "", "incluir": "", "excluir": ""})), None).await.json();
    let id = v["revision"]["id"].as_i64().unwrap();
    subir(&r, &format!("/api/revisiones/{id}/archivo"), &[("todo.ris", &ris(1))]).await;
    let reg = pedir(&r, "GET", &format!("/api/revisiones/{id}/registros"), None, None).await.json()["registros"][0]["id"].as_i64().unwrap();
    let pon = |ruta: String, j: serde_json::Value| {
        let r = &r;
        async move { pedir(r, "PUT", &ruta, Some(j), None).await.estado.as_u16() }
    };
    for fase in ["ta", "ft"] {
        assert_eq!(pon(format!("/api/registros/{reg}"), json!({"fase": fase, "decision": "incluir"})).await, 200);
    }
    assert_eq!(pon(format!("/api/revisiones/{id}/sesgo"), json!({"instrumento": "rob2"})).await, 200);
    let casilla = |d: usize, quien: &str| format!("/api/registros/{reg}/sesgo/{d}{quien}");
    let ana = "?revisor=Ana";
    for (d, (a, b)) in [("bajo", "bajo"), ("bajo", "alto"), ("alto", "alto"), ("alto", "alto"), ("dudas", "bajo")].iter().enumerate() {
        assert_eq!(pon(casilla(d, ""), json!({"juicio": a})).await, 200);
        assert_eq!(pon(casilla(d, ana), json!({"juicio": b})).await, 200);
    }
    let ver = || async { pedir(&r, "GET", &format!("/api/revisiones/{id}/sesgo/acuerdo?revisor=Ana"), None, None).await.json() };
    // po = 3/5; pe = (2·2 + 2·3 + 1·0)/25 = 0,40: κ = 1/3
    let kappa = |a: &serde_json::Value| (a["kappa"].as_f64().unwrap() * 1e6).round() / 1e6;
    let a = ver().await;
    assert_eq!((kappa(&a), a["iguales"].as_i64(), a["sin_resolver"].as_i64()), (0.333333, Some(3), Some(2)));
    // la primera persona copia a la segunda; la segunda, a la primera; y corregir la razón sigue valiendo
    assert_eq!(pon(casilla(1, ""), json!({"juicio": "alto"})).await, 200);
    assert_eq!(pon(casilla(4, ana), json!({"juicio": "dudas"})).await, 400);
    assert_eq!(pon(casilla(4, ana), json!({"juicio": ""})).await, 400);
    assert_eq!(pon(casilla(4, ana), json!({"juicio": "bajo", "razon": "Sobres cerrados"})).await, 200);
    let a = ver().await;
    assert_eq!((kappa(&a), a["iguales"].as_i64(), a["sin_resolver"].as_i64(), a["resueltos"]["una"].as_i64()), (0.333333, Some(3), Some(1), Some(1)));
    // quién lo resolvió, tal como se anotó
    assert_eq!(pon(casilla(4, "/pactado"), json!({"juicio": "bajo", "como": "votación"})).await, 400);
    assert_eq!(pon(casilla(4, "/pactado"), json!({"juicio": "bajo", "como": "tercera", "quien": "Caro"})).await, 200);
    let a = ver().await;
    let caro = a["desacuerdos"].as_array().unwrap().iter().find(|d| d["dominio"] == 4).unwrap().clone();
    assert_eq!((kappa(&a), a["sin_resolver"].as_i64(), caro["como"].as_str(), caro["quien"].as_str()), (0.333333, Some(0), Some("tercera"), Some("Caro")));
    let md = pedir(&r, "GET", &format!("/api/revisiones/{id}/sesgo/figura?formato=md"), None, None).await.texto;
    assert!(md.contains("κ = 0,33, IC 95 %") && md.contains("así: por una tercera persona, 1; por una de las dos, 1.") && !md.contains("consenso"), "{md}");
    // al quitar a la segunda persona no queda nada fijado que estorbe a la siguiente
    assert_eq!(pedir(&r, "DELETE", &format!("/api/revisiones/{id}/sesgo/segundo?revisor=Ana"), None, None).await.estado.as_u16(), 200);
    assert_eq!(pon(casilla(4, "/pactado"), json!({"juicio": ""})).await, 200);
    // con acuerdo perfecto hay kappa, pero no un intervalo de anchura cero
    for (d, j) in ["bajo", "alto", "alto", "alto", "dudas"].iter().enumerate() {
        assert_eq!(pon(casilla(d, "?revisor=Beto"), json!({"juicio": j})).await, 200);
    }
    let a = pedir(&r, "GET", &format!("/api/revisiones/{id}/sesgo/acuerdo?revisor=Beto"), None, None).await.json();
    assert_eq!((a["kappa"].as_f64(), a["li"].is_null(), a["ls"].is_null()), (Some(1.0), true, true));
    let md = pedir(&r, "GET", &format!("/api/revisiones/{id}/sesgo/figura?formato=md"), None, None).await.texto;
    assert!(md.contains("(κ = 1,00). No hubo desacuerdos."), "{md}");
}
