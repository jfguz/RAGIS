//! Responder a los revisores por la API: de la carta pegada a la carta de respuesta.
mod comun;
use comun::{pedir, preparar, subir, DOC1};
use serde_json::json;

const CARTA: &str = "Editor's comments:\nPlease shorten the abstract.\n\nReviewer #1\nMajor comments\n1. The sample is small.\n2. The authors claim that purpose reduces mortality, but the design is cross-sectional.\n\nReviewer #2\nThe scale is not described.";

#[tokio::test]
async fn de_la_carta_a_la_respuesta() {
    let (_app, r) = preparar(false).await;
    assert_eq!(subir(&r, "/api/subir", &[("soler.md", DOC1)]).await.estado, 200);
    assert_eq!(subir(&r, "/api/revisores", &[("=titulo", "Purpose"), ("=carta", " ")]).await.estado, 400);
    let c = subir(&r, "/api/revisores", &[("=titulo", "Purpose and mortality"), ("=idioma", "en"), ("=carta", CARTA)]).await;
    assert_eq!(c.estado, 200, "{}", c.texto);
    let id = c.json()["id"].as_i64().unwrap();
    let ver = || async { pedir(&r, "GET", &format!("/api/revisores/{id}"), None, None).await.json() };
    let v = ver().await;
    let claves: Vec<&str> = v["comentarios"].as_array().unwrap().iter().map(|c| c["clave"].as_str().unwrap()).collect();
    assert_eq!(claves, ["E.1", "R1.1", "R1.2", "R2.1"]);
    assert_eq!((v["comentarios"][2]["tipo"].as_str(), v["comentarios"][2]["faltas"][0]["que"].as_str()), (Some("importante"), Some("sin_respuesta")));

    // las dos versiones del manuscrito y lo que cambió
    let relleno = "We studied four hundred adults living in three cities and asked them about their daily life, their health and their goals over the following years. ".repeat(3);
    let (antes, despues) = (format!("# Method\n{relleno}\n# Discussion\nPurpose reduces mortality."), format!("# Method\n{relleno}\n# Discussion\nPurpose was associated with lower mortality."));
    let version = format!("/api/revisores/{id}/version");
    assert_eq!(subir(&r, &version, &[("=cual", "otra"), ("v1.md", &antes)]).await.estado, 400);
    assert_eq!(subir(&r, &version, &[("=cual", "antes"), ("v1.md", "corto")]).await.estado, 400);
    assert_eq!(subir(&r, &version, &[("=cual", "antes"), ("v1.md", &antes)]).await.estado, 200);
    let v = subir(&r, &version, &[("=cual", "despues"), ("v2.md", &despues)]).await.json();
    assert_eq!((v["cambios"].as_array().unwrap().len(), v["sin_senalar"].as_i64()), (1, Some(1)), "{v}");

    // sin nada anotado, la IA no redacta: tendría que inventarlo
    let mut c = v["comentarios"][2].clone();
    let ruta = format!("/api/revisores/comentarios/{}", c["id"]);
    assert_eq!(pedir(&r, "POST", &format!("{ruta}/redactar"), Some(json!({})), None).await.estado, 400);
    c["accion"] = json!("suavizar");
    c["cambios"] = json!([v["cambios"][0]]);
    c["apoyos"] = json!([{"doc_id": 1, "pagina": 3, "frase": "El sentido de vida se asocia con el bienestar."}]);
    let g = pedir(&r, "PUT", &ruta, Some(c.clone()), None).await;
    assert_eq!((g.estado.as_u16(), g.json()["faltas"][0]["que"].as_str().unwrap()), (200, "sin_respuesta"));
    let b = pedir(&r, "POST", &format!("{ruta}/redactar"), Some(json!({})), None).await.json();
    assert_eq!(b, json!({"propuesta": "We now describe an association.", "quitadas": 2, "escueto": false}), "ni la cifra que nadie anotó ni la promesa entran");
    // con una nota que no cuenta nada, una frase fija que no promete nada
    let vacia = json!({"accion": "fuera", "hecho": "Out of scope.", "cambios": [], "apoyos": []});
    assert_eq!(pedir(&r, "PUT", &ruta, Some(vacia), None).await.estado, 200);
    let e = pedir(&r, "POST", &format!("{ruta}/redactar"), Some(json!({})), None).await.json();
    assert_eq!(e, json!({"propuesta": "This falls outside the scope of the present study.", "quitadas": 0, "escueto": true}));
    assert_eq!(pedir(&r, "PUT", &ruta, Some(c.clone()), None).await.estado, 200);

    // la propuesta no sale en la carta hasta que se acepta
    let carta = |que: &'static str, f: &'static str| { let r = r.clone(); async move { pedir(&r, "GET", &format!("/api/revisores/{id}/carta?que={que}&formato={f}"), None, None).await } };
    let t = carta("carta", "md").await.texto;
    assert!(!t.contains("We now describe") && t.contains("*2. The authors claim that purpose reduces mortality, but the design is cross-sectional.*"), "{t}");
    c["respuesta"] = b["propuesta"].clone();
    c["lista"] = json!(true);
    assert_eq!(pedir(&r, "PUT", &ruta, Some(c), None).await.json(), json!({"faltas": []}));
    let t = carta("carta", "md").await.texto;
    for x in ["**Response:** We now describe an association.", "**Revised text** (Discussion)", "Purpose was associated with lower mortality.", "Soler", "# Referencias"] {
        assert!(t.contains(x), "falta {x}:\n{t}");
    }
    assert_eq!(ver().await["sin_senalar"], 0);
    for (que, f) in [("carta", "docx"), ("carta", "odt"), ("carta", "tex"), ("tabla", "docx"), ("tabla", "md")] {
        assert_eq!(carta(que, f).await.estado, 200, "{que} {f}");
    }

    // corregir la separación, y borrar se lleva los comentarios
    let v = ver().await;
    let primero = format!("/api/revisores/comentarios/{}/arreglar", v["comentarios"][3]["id"]);
    assert_eq!(pedir(&r, "POST", &primero, Some(json!({"que": "revisor", "valor": "R1"})), None).await.estado, 200);
    assert_eq!(ver().await["comentarios"][3]["clave"], "R1.3");
    assert_eq!(pedir(&r, "POST", &primero, Some(json!({"que": "nada"})), None).await.estado, 400);
    assert_eq!(pedir(&r, "GET", "/api/revisores", None, None).await.json()["rondas"][0]["listos"], 1);
    assert_eq!(pedir(&r, "DELETE", &format!("/api/revisores/{id}"), None, None).await.estado, 200);
    assert_eq!(pedir(&r, "PUT", &ruta, Some(json!({})), None).await.estado, 404);
    let a = pedir(&r, "GET", "/api/auditoria", None, None).await.texto;
    assert!(a.contains("Responder a un comentario de revisión"));
}
