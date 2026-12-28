//! Obras sin DOI: con qué se identifican, cómo se comprueban y de dónde sale cada dato.
mod comun;
use axum::http::StatusCode;
use comun::*;
use serde_json::{json, Value};

#[tokio::test(flavor = "multi_thread")]
async fn un_libro_por_su_isbn() {
    let (_, r) = preparar(false).await;
    // por su ISBN de 10, con guiones; Open Library da los datos y queda dicho de dónde
    let x = pedir(&r, "POST", "/api/referencias", Some(json!({"doi": "ISBN 0-8070-1429-X"})), None).await;
    assert_eq!(x.estado, StatusCode::OK, "{}", x.texto);
    let id = x.json()["resultado"]["id"].as_i64().unwrap();
    let ruta = format!("/api/documentos/{id}");
    let ver = || pedir(&r, "GET", &ruta, None, None);
    let d = ver().await.json();
    assert_eq!((d["documento"]["titulo"].as_str(), d["documento"]["revista"].as_str(), d["documento"]["clase"].as_str()), (Some("El libro inventado del sentido"), Some("Editorial Inventada"), Some("book")));
    assert_eq!((d["documento"]["otro_id"].as_str(), d["otro"]["nombre"].as_str()), (Some("isbn:9780807014295"), Some("ISBN 9780807014295")));
    assert_eq!(pedir(&r, "POST", "/api/referencias", Some(json!({"doi": "9780807014295"})), None).await.json()["resultado"]["estado"], "repetido");

    // se comprueba comparando, y se nota si es de otra obra
    let v = pedir(&r, "POST", &format!("{ruta}/verificar-doi"), None, None).await.json();
    assert_eq!(v["resultado"]["estado"], "verificado", "{v}");
    assert_eq!(ver().await.json()["documento"]["doi_estado"], "verificado");
    let otra = pedir(&r, "POST", "/api/referencias", Some(json!({"referencia": {"titulo": "Una historia de los puentes de piedra", "anio": 1950, "tipo": "book", "otro_id": "9788425432033"}})), None).await.json();
    let o = format!("/api/documentos/{}", otra["resultado"]["id"]);
    let v = pedir(&r, "POST", &format!("{o}/verificar-doi"), None, None).await.json();
    assert!(v["resultado"]["estado"] == "sin_metadatos" && v["resultado"]["nota"].as_str().unwrap().contains("ninguna base abierta"), "{v}");
    pedir(&r, "PUT", &o, Some(json!({"otro_id": "978-0-8070-1429-5"})), None).await;
    let v = pedir(&r, "POST", &format!("{o}/verificar-doi"), None, None).await.json();
    assert_eq!(v["resultado"]["estado"], "discrepante", "{v}");
    let f = pedir(&r, "POST", &format!("{o}/ficha"), None, None).await;
    assert!(f.estado == StatusCode::BAD_REQUEST && f.texto.contains("es de otra obra"), "{}", f.texto);
    assert_eq!(pedir(&r, "GET", &o, None, None).await.json()["ficha"], Value::Null, "la ficha de otra obra no se guarda");
    // al cambiarlo, lo comprobado del anterior ya no vale
    let c = pedir(&r, "PUT", &o, Some(json!({"otro_id": "https://hdl.handle.net/10803/1"})), None).await.json();
    assert_eq!((c["documento"]["otro_id"].as_str(), c["documento"]["doi_estado"].as_str()), (Some("url:https://hdl.handle.net/10803/1"), Some("")));
    for malo in ["9780807014296", "javascript:alert(1)", "cualquier cosa"] {
        assert_eq!(pedir(&r, "PUT", &o, Some(json!({"otro_id": malo})), None).await.estado, StatusCode::BAD_REQUEST, "{malo}");
    }

    // la ficha entera de lo que la tiene, con su procedencia
    let t = pedir(&r, "POST", "/api/biblioteca/fichas", None, None).await.json();
    let hecha = esperar_tarea(&r, &t["tarea"]).await;
    assert_eq!(hecha["resultado"]["hechas"], 1, "{hecha}");
    let f = ver().await.json()["ficha"].clone();
    assert_eq!((f["procedencia"]["titulo"].as_str(), f["editorial"].as_str(), f["isbn"][0].as_str()), (Some("Open Library"), Some("Editorial Inventada"), Some("9780807014295")), "{f}");
    let otra_vez = pedir(&r, "POST", "/api/biblioteca/fichas", None, None).await;
    assert_eq!(otra_vez.estado, StatusCode::BAD_REQUEST, "{}", otra_vez.texto);
}

#[tokio::test(flavor = "multi_thread")]
async fn entra_y_sale_con_su_identificador() {
    let (_, r) = preparar(false).await;
    let bib = "@book{a1, title={Un libro}, author={Uno, Ana}, year={2001}, isbn={978-84-254-3203-3}}\n@phdthesis{t1, title={Una tesis}, author={Dos, Eva}, year={2011}, school={Universidad Inventada}, url={https://hdl.handle.net/10803/77}}\n@article{x1, title={Sin nada}, author={Tres, Luz}, year={1999}, journal={Revista}}";
    let x = subir(&r, "/api/importar/bibliografia", &[("obras.bib", bib)]).await;
    assert_eq!(x.estado, StatusCode::OK, "{}", x.texto);
    let l = pedir(&r, "GET", "/api/documentos?aviso=sin_identificador", None, None).await.json();
    assert_eq!((l["documentos"].as_array().unwrap().len(), l["documentos"][0]["titulo"].as_str()), (1, Some("Sin nada")), "{l}");
    let b = pedir(&r, "GET", "/api/exportar?formato=bibtex", None, None).await.texto;
    assert!(b.contains("isbn = {9788425432033}") && b.contains("url = {https://hdl.handle.net/10803/77}"), "{b}");
    let s = pedir(&r, "GET", "/api/exportar?formato=ris", None, None).await.texto;
    assert!(s.contains("SN  - 9788425432033") && s.contains("UR  - https://hdl.handle.net/10803/77"), "{s}");
    // la dirección va en la referencia; el ISBN, no
    let ids: Vec<i64> = pedir(&r, "GET", "/api/documentos", None, None).await.json()["documentos"].as_array().unwrap().iter().map(|d| d["id"].as_i64().unwrap()).collect();
    let mut apas = vec![];
    for i in ids {
        apas.push(pedir(&r, "GET", &format!("/api/documentos/{i}"), None, None).await.json()["apa"].as_str().unwrap().to_string());
    }
    assert!(apas.iter().any(|a| a.contains("[Tesis de doctorado, Universidad Inventada]. https://hdl.handle.net/10803/77")), "{apas:?}");
    assert!(!apas.iter().any(|a| a.contains("9788425432033")), "{apas:?}");
}
