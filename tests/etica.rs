//! Ética y prerregistro por la API: escribir, ver qué pide cada país, congelar y descargar.
mod comun;
use comun::{pedir, preparar};
use serde_json::json;

#[tokio::test]
async fn del_estudio_al_documento_congelado() {
    let (_app, r) = preparar(false).await;
    let proyecto = json!({"nombre": "Encuesta", "tipo": "cuantitativa", "paises": ["UY", "AR"], "datos": "anonimos"});
    assert_eq!(pedir(&r, "PUT", "/api/proyecto", Some(proyecto), None).await.estado, 200);
    let poner = |clase: &'static str, g: &'static str, k: &'static str, v: &'static str| {
        let r = r.clone();
        async move { pedir(&r, "PUT", &format!("/api/planes/{clase}"), Some(json!({"grupo": g, "clave": k, "valor": v})), None).await.estado }
    };
    assert_eq!(poner("etica", "situaciones", "personas", "si").await, 200);
    assert_eq!(poner("etica", "situaciones", "inventada", "si").await, 400);
    assert_eq!(poner("otra", "situaciones", "personas", "si").await, 400);
    assert_eq!(poner("etica", "campos", "objetivos", "Medir el bienestar").await, 200);
    let v = pedir(&r, "GET", "/api/planes/etica", None, None).await.json();
    let paises: Vec<&str> = v["exigencias"].as_array().unwrap().iter().map(|e| e["pais"].as_str().unwrap()).collect();
    assert!(paises.contains(&"UY") && paises.contains(&"AR") && !paises.contains(&"BR"));
    assert_eq!(v["plan"]["campos"]["objetivos"], "Medir el bienestar");
    // se congela, se descarga y la huella es la del texto descargado
    let c = pedir(&r, "POST", "/api/planes/etica/versiones", Some(json!({})), None).await;
    assert_eq!(c.estado, 200, "{}", c.texto);
    let (id, huella) = (c.json()["version"]["id"].as_i64().unwrap(), c.json()["version"]["huella"].as_str().unwrap().to_string());
    let t = pedir(&r, "GET", &format!("/api/planes/etica/exportar?formato=json&version={id}"), None, None).await;
    assert_eq!(rust_ragis::util::sha256(t.texto.as_bytes()), huella);
    for (que, formato) in [("todo", "docx"), ("protocolo", "odt"), ("requisitos", "md"), ("hoja&pais=UY", "md"), ("todo", "tex")] {
        let x = pedir(&r, "GET", &format!("/api/planes/etica/exportar?que={que}&formato={formato}&version={id}"), None, None).await;
        assert_eq!(x.estado, 200, "{que} {formato}: {}", x.texto);
    }
    assert_eq!(pedir(&r, "GET", "/api/planes/prerregistro/exportar?formato=md&version=1", None, None).await.estado, 400, "esa versión es del otro plan");
    // un cambio posterior pide motivo
    assert_eq!(poner("etica", "campos", "objetivos", "Medir el malestar").await, 200);
    assert_eq!(pedir(&r, "POST", "/api/planes/etica/versiones", Some(json!({})), None).await.estado, 400);
    assert_eq!(pedir(&r, "POST", "/api/planes/etica/versiones", Some(json!({"nota": "Lo pidió el comité"})), None).await.estado, 200);
    let a = pedir(&r, "GET", "/api/auditoria", None, None).await.texto;
    assert!(a.contains("Congelar una versión del protocolo"));
    // sin elegir plantilla, la que va con el tipo de investigación
    assert_eq!(pedir(&r, "GET", "/api/planes/prerregistro", None, None).await.json()["plantilla"]["id"], "osf");
}
