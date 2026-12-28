//! «Mi tesis» por la API: la evidencia de un análisis de datos y las láminas que salen del plan.
mod comun;
use axum::http::StatusCode;
use comun::*;
use serde_json::{json, Value};

#[tokio::test(flavor = "multi_thread")]
async fn del_plan_a_las_laminas() {
    let (app, r) = preparar(false).await;
    // sin nada escrito, dice todo lo que falta, y cada aviso tiene su inglés
    let v = pedir(&r, "GET", "/api/tesis/presentacion", None, None).await.json();
    let en: Value = serde_json::from_str(include_str!("../web/idiomas/en.json")).unwrap();
    let faltan = v["faltan"].as_array().unwrap();
    assert!(faltan.len() == 8 && faltan.iter().all(|x| en.get(x.as_str().unwrap()).is_some()), "{v}");

    let nodo = |d: Value| pedir(&r, "POST", "/api/tesis", Some(d), None);
    let p = nodo(json!({"tipo": "pregunta", "titulo": "¿Va el sentido con la salud?", "datos": {"porque": "Casi nadie lo mira", "decision": "Van juntos"}})).await.json()["id"].clone();
    let h = nodo(json!({"tipo": "hipotesis", "padre_id": p, "titulo": "A más sentido, más salud"})).await.json()["id"].clone();
    app.bd(|c| {
        c.execute("INSERT INTO datos_analisis(id,tabla_id,tipo,titulo,pedido,guion,salida,creado) VALUES (5,0,'correlaciones','Sentido y salud','{}','',?,0)", [json!({"apa": "r(238) = .54, p < .001.", "lectura": ["Van juntas."], "n": 240, "tablas": [{"columnas": ["Variable", "M"], "filas": [["Sentido", "4.11"]]}], "supuestos": []}).to_string()])?;
        Ok(())
    })
    .await
    .unwrap();
    // el análisis se ofrece y se une como cualquier otra evidencia
    let c = pedir(&r, "GET", "/api/tesis/candidatos?tipo=analisis&q=salud", None, None).await.json();
    assert_eq!((c["candidatos"][0]["ref"].as_str(), c["candidatos"][0]["texto"].as_str()), (Some("5"), Some("Van juntas. r(238) = 0,54, p < 0,001.")), "{c}");
    let u = pedir(&r, "POST", &format!("/api/tesis/{h}/evidencia"), Some(json!({"tipo": "analisis", "ref": "5"})), None).await;
    assert_eq!(u.estado, StatusCode::OK, "{}", u.texto);

    let v = pedir(&r, "GET", "/api/tesis/presentacion?minutos=10&idioma=en", None, None).await.json();
    let l = v["laminas"].as_array().unwrap();
    assert!(l.iter().any(|x| x["titulo"] == "A más sentido, más salud" && x["tabla"][1][1] == "4,11") && l.iter().any(|x| x["titulo"] == "Conclusions"), "{v}");
    for (que, formato, firma) in [("presentacion", "pptx", &b"PK"[..]), ("poster", "pptx", b"PK"), ("presentacion", "docx", b"PK"), ("presentacion", "md", b"# ")] {
        let x = pedir(&r, "GET", &format!("/api/tesis/presentacion?que={que}&formato={formato}"), None, None).await;
        assert!(x.estado == StatusCode::OK && x.bytes.starts_with(firma), "{que} {formato}: {}", x.estado);
    }
    assert_eq!(pedir(&r, "GET", "/api/tesis/presentacion?formato=exe", None, None).await.estado, StatusCode::BAD_REQUEST);
}
