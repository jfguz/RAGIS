//! Mientras se escribe: el borrador que se sigue, lo que se mira de cada frase y lo que no se repite.
mod comun;
use axum::http::StatusCode;
use comun::*;
use serde_json::{json, Value};

fn de<'a>(v: &'a Value, trozo: &str) -> &'a Value {
    v["frases"].as_array().unwrap().iter().find(|f| f["texto"].as_str().unwrap().contains(trozo)).unwrap_or_else(|| panic!("falta «{trozo}»: {v}"))
}

const CAPITULO: &str = "# Introducción\n\nEl sentido de vida se asocia con mayor bienestar psicológico en adultos mayores jubilados (Soler & Ponce, 2025). La altitud modifica bastante el rendimiento de corredores profesionales de fondo. En este capítulo se presenta el problema.\n\n# Antecedentes\n\nLa soledad aumenta el riesgo de depresión en personas mayores que viven solas. En este apartado se alarga un poco el texto para que tenga un tamaño parecido al de uno de verdad.";

#[tokio::test(flavor = "multi_thread")]
async fn se_sigue_un_archivo_y_solo_se_mira_lo_nuevo() {
    let (app, r) = preparar(true).await;
    subir(&r, "/api/subir", &[("uno.md", DOC1), ("dos.md", DOC2)]).await;
    esperar_vectores(&r).await;
    let ruta = app.datos.join("Capítulo 1.md");
    std::fs::write(&ruta, CAPITULO).unwrap();
    let leer = |mas: Value| {
        let mut d = json!({"ruta": format!("'{}'", ruta.display())});
        d.as_object_mut().unwrap().extend(mas.as_object().unwrap().clone());
        let r = r.clone();
        async move { pedir(&r, "POST", "/api/escribir", Some(d), None).await }
    };
    // primero, solo mirar qué apartados tiene
    let v = leer(json!({"sin_mirar": true})).await.json();
    assert_eq!((v["archivo"].as_str(), v["tarea"].is_null(), v["faltan"].as_i64()), (Some("Capítulo 1.md"), true, Some(3)), "{v}");
    assert_eq!(v["apartados"], json!([{"n": 0, "titulo": "Introducción", "afirmaciones": 2}, {"n": 1, "titulo": "Antecedentes", "afirmaciones": 1}]));
    // y luego uno
    let v = leer(json!({"apartado": 0})).await.json();
    assert_eq!(v["faltan"], 2, "{v}");
    assert!(de(&v, "En este capítulo")["clase"] == "otra" && v["frases"].as_array().unwrap().iter().all(|f| f["apartado"] == 0));
    esperar_tarea(&r, &v["tarea"]).await;
    let n = pedir(&r, "GET", &format!("/api/escribir/nuevas?desde={}", v["desde"]), None, None).await.json();
    assert!(n["nuevas"].as_array().unwrap().len() == 2 && n["tarea"]["estado"] == "terminada" && n["guardado"] == v["guardado"], "{n}");
    let v = leer(json!({"apartado": 0})).await.json();
    assert!(v["faltan"] == 0 && v["tarea"].is_null(), "lo ya mirado no se repite: {v}");
    let f = de(&v, "sentido de vida");
    let m = &f["guardada"]["mirada"];
    assert!(m["respaldos"][0]["citada"] == true && m["respaldos"][0]["pagina"] == 3 && m["respaldos"][0]["doi"] == "10.22235/cp.v19i1.4063", "{m}");
    assert!(de(&v, "altitud")["guardada"]["mirada"]["respaldos"].as_array().unwrap().is_empty());

    // se cambia una frase y se guarda: solo falta esa
    std::fs::write(&ruta, CAPITULO.replace("bastante", "mucho")).unwrap();
    let v = leer(json!({"apartado": 0})).await.json();
    assert_eq!(v["faltan"], 1, "{v}");
    esperar_tarea(&r, &v["tarea"]).await;

    // la persona decide, y queda anotado
    let clave = de(&v, "altitud")["clave"].clone();
    let d = |x: Value| pedir(&r, "PUT", "/api/escribir/decision", Some(x), None);
    assert_eq!(d(json!({"huella": clave, "frase": "La altitud…", "decision": "mia"})).await.estado, StatusCode::OK);
    assert_eq!(d(json!({"huella": clave, "decision": "respalda"})).await.estado, StatusCode::BAD_REQUEST);
    assert_eq!(de(&leer(json!({"apartado": 0})).await.json(), "altitud")["decisiones"], json!({"0": "mia"}));
    assert!(pedir(&r, "GET", "/api/auditoria", None, None).await.texto.contains("Decidir qué respalda una frase del borrador"));

    // con un artículo nuevo se vuelve a buscar, pero lo que se sabía sigue a la vista mientras tanto
    subir(&r, "/api/subir", &[("tres.md", DOC3)]).await;
    esperar_vectores(&r).await;
    let v = leer(json!({"apartado": 0})).await.json();
    assert!(v["faltan"] == 2 && de(&v, "sentido de vida")["guardada"]["vieja"] == true && de(&v, "sentido de vida")["guardada"]["completa"] == true, "{v}");
    esperar_tarea(&r, &v["tarea"]).await;
    assert_eq!(leer(json!({"apartado": 0})).await.json()["faltan"], 0);

    assert_eq!(pedir(&r, "DELETE", "/api/escribir", None, None).await.estado, StatusCode::OK);
    assert!(pedir(&r, "GET", "/api/escribir/nuevas?desde=0", None, None).await.json()["guardado"].is_null());
    for (mala, dice) in [("tesis.docx", "ruta completa"), ("/no/existe.docx", "No encuentro"), ("/etc/hosts", "ruta completa")] {
        let x = pedir(&r, "POST", "/api/escribir", Some(json!({"ruta": mala})), None).await;
        assert!(x.estado == StatusCode::BAD_REQUEST && x.texto.contains(dice), "{mala}: {}", x.texto);
    }
    assert_eq!(pedir(&r, "POST", "/api/escribir", Some(json!({"texto": "poco"})), None).await.estado, StatusCode::BAD_REQUEST);
}

#[tokio::test(flavor = "multi_thread")]
async fn se_proponen_articulos_que_existen() {
    let (_, r) = preparar(false).await;
    pedir(&r, "PUT", "/api/ajustes", Some(json!({"fuentes_activas": ["crossref", "europepmc"]})), None).await;
    let t = pedir(&r, "POST", "/api/escribir/proponer", Some(json!({"frase": "Tener un propósito en la vida protege a las personas mayores."})), None).await;
    assert_eq!(t.estado, StatusCode::OK, "{}", t.texto);
    let x = esperar_tarea(&r, &t.json()["tarea"]).await;
    assert_eq!((x["estado"].as_str(), &x["resultado"]["busquedas"]), (Some("terminada"), &json!(["purpose life", "propósito vida"])), "{x}");
    let o = &x["resultado"]["obras"][0];
    assert_eq!((o["doi"].as_str(), o["veredicto"].as_str(), o["fuentes"][0].as_str()), (Some("10.5555/solo-ep"), Some("respalda"), Some("europepmc")), "{x}");
    assert!(o["apoyo"].as_str().unwrap().starts_with("Tener un propósito en la vida protege"), "la frase literal del resumen: {o}");
    pedir(&r, "PUT", "/api/ajustes", Some(json!({"modo_sin_red": true})), None).await;
    let t = pedir(&r, "POST", "/api/escribir/proponer", Some(json!({"frase": "Tener un propósito en la vida protege a las personas mayores."})), None).await;
    assert!(t.estado == StatusCode::BAD_REQUEST && t.texto.contains("sin red"), "{}", t.texto);
}

/// Una frase que dice más que su fuente: en qué se pasa, y otra redacción que vuelve a pasar por el juez.
#[tokio::test(flavor = "multi_thread")]
async fn una_frase_sin_pasarse_de_su_fuente() {
    let (_, r) = preparar(false).await;
    let pide = |d: Value| pedir(&r, "POST", "/api/escribir/matizar", Some(d), None);
    let p = "En adultos mayores, el propósito se asocia con menor mortalidad. Participaron 340 personas.";
    let m = pide(json!({"frase": "El propósito reduce la mortalidad de los adultos mayores (Hill, 2014).", "pasajes": [p]})).await;
    assert_eq!(m.estado, StatusCode::OK, "{}", m.texto);
    let m = m.json();
    assert_eq!((m["clase"].as_str(), m["nueva"].as_str()), (Some("causa"), Some("En adultos mayores, el propósito se asocia con menor mortalidad.")), "{m}");
    let m = pide(json!({"frase": "Los volcanes de la región son muy activos desde hace siglos.", "pasajes": [p]})).await.json();
    assert_eq!((m["clase"].as_str(), m["nueva"].as_str()), (Some("no_trata"), Some("")), "{m}");
    assert_eq!(pide(json!({"frase": "corta", "pasajes": [p]})).await.estado, StatusCode::BAD_REQUEST);
    assert!(!pide(json!({"frase": "Una frase entera de un documento que no existe.", "doc_id": 999})).await.estado.is_success());
}
