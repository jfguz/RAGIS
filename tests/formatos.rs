//! Lo que entra y sale en archivos, por la API: con la codificación que traigan, enteros o cortados, de cualquier programa.
mod comun;
use axum::body::Body;
use axum::http::{header, Request, StatusCode};
use comun::*;
use http_body_util::BodyExt;
use serde_json::{json, Value};
use tower::ServiceExt;

/// Sube bytes tal cual (las ayudas comunes solo suben texto).
async fn subir_bytes(r: &axum::Router, ruta: &str, nombre: &str, b: &[u8]) -> (StatusCode, Value) {
    let mut c = format!("--L\r\nContent-Disposition: form-data; name=\"archivo\"; filename=\"{nombre}\"\r\n\r\n").into_bytes();
    c.extend_from_slice(b);
    c.extend_from_slice(b"\r\n--L--\r\n");
    let q = Request::builder().method("POST").uri(ruta).header("x-ragis-peticion", "1").header(header::CONTENT_TYPE, "multipart/form-data; boundary=L").body(Body::from(c)).unwrap();
    let x = r.clone().oneshot(q).await.unwrap();
    let estado = x.status();
    (estado, serde_json::from_slice(&x.into_body().collect().await.unwrap().to_bytes()).unwrap())
}

fn utf16(t: &str, grande: bool, marca: bool) -> Vec<u8> {
    let v: Vec<u16> = marca.then_some(0xFEFF).into_iter().chain(t.encode_utf16()).collect();
    v.iter().flat_map(|x| if grande { x.to_be_bytes() } else { x.to_le_bytes() }).collect()
}

fn latin1(t: &str) -> Vec<u8> {
    t.chars().map(|c| if c == '—' { 0x97 } else { u8::try_from(c as u32).unwrap() }).collect()
}

#[tokio::test(flavor = "multi_thread")]
async fn cada_programa_con_su_codificacion() {
    let ris = "TY  - JOUR\nTI  - Señas de la niñez — año uno\nAU  - Muñoz, Íñigo\nPY  - 2020\nER  - \n";
    let tabla = "Title;Authors;Year\nSeñas de la niñez — año uno;Muñoz, Íñigo;2020\n";
    let casos: Vec<(&str, Vec<u8>)> = vec![
        ("a.ris", latin1(ris)), ("a.ris", utf16(ris, false, true)), ("a.ris", utf16(ris, true, false)), ("a.ris", [b"\xEF\xBB\xBF", ris.as_bytes()].concat()), ("a.ris", ris.replace('\n', "\r").into_bytes()),
        ("a.csv", latin1(tabla)), ("a.txt", ris.replace("ER  - \n", "").into_bytes()),
        ("a.nbib", "PMID- 1\nDP  - 2020\nTI  - Señas de la niñez — año uno\nFAU - Muñoz, Íñigo\n".into()),
        ("a.enw", "%0 Journal Article\n%T Señas de la niñez — año uno\n%A Muñoz, Íñigo\n%D 2020\n".into()),
    ];
    for (nombre, b) in casos {
        let (_, r) = preparar(false).await;
        let (e, v) = subir_bytes(&r, "/api/importar/bibliografia", nombre, &b).await;
        assert!(e == 200 && v["resumen"]["nuevos"] == 1, "{nombre}: {v}");
        let d = pedir(&r, "GET", "/api/documentos", None, None).await.json()["documentos"][0].clone();
        assert_eq!((d["titulo"].as_str(), d["autores"].as_str(), d["anio"].as_i64()), (Some("Señas de la niñez — año uno"), Some("Muñoz, Íñigo"), Some(2020)), "{nombre}");
    }
    let (_, r) = preparar(false).await;
    let texto = "Señas de la niñez — un texto corriente, con sus eñes y sus acentos, lo bastante largo para que entre en la biblioteca.";
    for (nombre, b) in [("uno.txt", latin1(texto)), ("dos.md", utf16(&format!("# Dos\n\n{texto} Dos."), false, true)), ("tres.html", latin1(&format!("<html><body><h1>Tres</h1><p>{texto} Tres.</p></body></html>")))] {
        let (_, v) = subir_bytes(&r, "/api/subir", nombre, &b).await;
        let d = pedir(&r, "GET", &format!("/api/documentos/{}", v["resultados"][0]["id"]), None, None).await;
        assert!(d.texto.contains("Señas de la niñez — un texto corriente"), "{nombre}: {}", d.texto);
    }
    // un programa con nombre de texto no entra; un formato que no se conoce dice cuáles sí
    let programa: Vec<u8> = (0..6000u32).map(|i| (i * 7919 % 251) as u8).collect();
    let (_, v) = subir_bytes(&r, "/api/subir", "programa.txt", &programa).await;
    assert!(v["resultados"][0]["error"].as_str().is_some_and(|x| x.contains("no es de texto")), "{v}");
    let (e, v) = subir_bytes(&r, "/api/importar/bibliografia", "carta.txt", "Hola: te mando la lista otro día.".as_bytes()).await;
    assert!(e == 400 && v["error"].as_str().unwrap().contains("PubMed (.nbib)"), "{v}");
}

/// Una lista larga no repasa la biblioteca entera con cada obra, y las repetidas se reconocen igual que de una en una.
#[tokio::test(flavor = "multi_thread")]
async fn una_lista_larga() {
    let (_, r) = preparar(false).await;
    let ris: String = (0..6000).map(|i| format!("TY  - JOUR\nTI  - Estudio número {i} sobre el sentido\nAU  - Vega, Ana\nPY  - 2020\n{}ER  - \n", match i % 3 { 0 => format!("DO  - 10.9999/l{i}\n"), 1 => format!("UR  - https://ejemplo.org/{i}\n"), _ => String::new() })).collect();
    let t = std::time::Instant::now();
    let x = subir(&r, "/api/importar/bibliografia", &[("x.ris", &ris)]).await.json();
    assert_eq!(x["resumen"]["nuevos"], 6000);
    let x = subir(&r, "/api/importar/bibliografia", &[("x.ris", &ris)]).await.json();
    assert_eq!((&x["resumen"]["nuevos"], &x["resumen"]["repetidos"]), (&json!(0), &json!(6000)));
    // antes, minutos; ahora, un par de segundos sin optimizar y con el equipo ocupado
    assert!(t.elapsed().as_secs() < 25, "{:?}", t.elapsed());
}

/// Lo que bajan PubMed y Scopus entra también en una revisión, con lo que hace falta para cribar y para citar.
#[tokio::test(flavor = "multi_thread")]
async fn en_una_revision() {
    let (_, r) = preparar(false).await;
    let rev = pedir(&r, "POST", "/api/revisiones", Some(json!({"nombre": "R", "pregunta": "P"})), None).await.json()["revision"]["id"].as_i64().unwrap();
    let nbib = "PMID- 1\nDP  - 2006 Jan\nTI  - The questionnaire of\n      one thing\nAB  - Resumen uno.\nAU  - Duarte I\nJT  - Journal\nLID - 10.9999/n1 [doi]\n\n";
    let csv = "Authors,Title,Year,Source title,DOI,Abstract\n\"Duarte I., Moreno J.\",\"<i>Otra</i> cosa, distinta\",2020,Revista,10.9999/c1,Resumen dos\n";
    for (nombre, t) in [("pubmed.nbib", nbib), ("scopus.csv", csv)] {
        let (e, v) = subir_bytes(&r, &format!("/api/revisiones/{rev}/archivo?base=PubMed&via=bases&resultados=1&fecha=2026-12-24"), nombre, t.as_bytes()).await;
        assert!(e == 200 && v["nuevos"] == 1 && v["avisos"] == json!([]), "{nombre}: {v}");
    }
    // lo que no se pudo leer se dice: si no, PRISMA contaría de menos sin que nadie lo sepa
    let (e, v) = subir_bytes(&r, &format!("/api/revisiones/{rev}/archivo?base=Otra&via=bases&resultados=2&fecha=2026-12-24"), "a.csv", "title,year\nTercera cosa,2019\n,2021\n".as_bytes()).await;
    assert!(e == 200 && v["avisos"].as_array().unwrap().len() == 1 && !v["avisos"][0]["que"].as_str().unwrap().is_empty(), "{v}");
    let v = pedir(&r, "GET", &format!("/api/revisiones/{rev}/registros?vista=todos"), None, None).await.json();
    let mut v: Vec<_> = v["registros"].as_array().unwrap().iter().map(|x| [&x["titulo"], &x["autores"], &x["doi"], &x["resumen"]].map(|x| x.as_str().unwrap().to_string())).collect();
    v.sort();
    assert_eq!(v, [["Otra cosa, distinta", "Duarte, I.; Moreno, J.", "10.9999/c1", "Resumen dos"], ["Tercera cosa", "", "", ""], ["The questionnaire of one thing", "Duarte, I.", "10.9999/n1", "Resumen uno."]].map(|x| x.map(String::from)));
}
