//! Literatura: búsqueda en varias bases, metadatos, vista previa, claves y comprobación de DOI (bases simuladas).
mod comun;
use axum::http::StatusCode;
use comun::*;
use serde_json::{json, Value};

const SEIS: &str = "openalex,crossref,pubmed,europepmc,doaj,arxiv";

fn dois_de(v: &Value) -> Vec<String> {
    v["obras"].as_array().unwrap().iter().filter_map(|o| o["doi"].as_str()).filter(|d| !d.is_empty()).map(String::from).collect()
}

#[tokio::test]
async fn literatura_en_varias_bases() {
    let (_app, r) = preparar(false).await;
    let lit = pedir(&r, "GET", &format!("/api/literatura?q=meaning%20in%20life&fuentes={SEIS}"), None, None).await;
    assert_eq!(lit.estado, StatusCode::OK, "{}", lit.texto);
    let j = lit.json();
    let estados = j["estado_fuentes"].as_array().unwrap();
    assert_eq!(estados.len(), 6, "un estado por base");
    let est = |id: &str| estados.iter().find(|e| e["fuente"] == id).unwrap_or_else(|| panic!("falta {id}"));
    assert_eq!(est("arxiv")["estado"], "error", "una base caída no tumba las demás");
    assert!(est("arxiv")["mensaje"].as_str().unwrap().contains("arXiv"));
    for ok in ["openalex", "crossref", "pubmed", "europepmc", "doaj"] {
        assert_eq!(est(ok)["estado"], "ok", "{ok}");
    }
    assert!(est("pubmed")["consulta_traducida"].as_str().unwrap().contains("meaning"));
    assert!(j["traduccion"].as_str().is_some());
    // sin repetidos: ningún DOI dos veces, y la obra común aparece una sola vez con todas sus bases
    let dois = dois_de(&j);
    let mut unicos = dois.clone();
    unicos.sort();
    unicos.dedup();
    assert_eq!(dois.len(), unicos.len(), "DOI repetidos: {dois:?}");
    let comun = j["obras"].as_array().unwrap().iter().find(|o| o["doi"] == "10.9/falso").unwrap();
    assert_eq!(comun["fuentes"].as_array().unwrap().len(), 4, "{comun}");
    assert_eq!(comun["estado_doi"], "verificado", "Crossref la entregó");
    assert_eq!(comun["citas"], 9);
    assert!(comun["razon"].as_str().unwrap().starts_with("en 4 bases"));
    assert_eq!(comun["resumen"], "Resumen inventado de PubMed.");
    // la retractada se marca y queda al final
    let obras = j["obras"].as_array().unwrap();
    let ret = obras.last().unwrap();
    assert_eq!((ret["doi"].as_str(), ret["retractado"].as_bool()), (Some("10.5555/retractado"), Some(true)), "{ret}");
    assert!(ret["razon"].as_str().unwrap().contains("RETRACTADA"));
    for solo in ["solo-cr", "solo-pm", "solo-ep", "solo-dj"] {
        assert!(dois.iter().any(|d| d.ends_with(solo)), "falta {solo}");
    }
    // estrategia registrada, exportable y sin claves
    let sid = j["estrategia_id"].as_i64().unwrap();
    let e = pedir(&r, "GET", "/api/literatura/estrategias", None, None).await.json();
    let mia = e["estrategias"].as_array().unwrap().iter().find(|x| x["id"] == sid).unwrap();
    assert_eq!(mia["consulta"], "meaning in life");
    assert!(mia["fuentes"].as_array().unwrap().iter().any(|f| f["nombre"] == "PubMed" && f["consulta_enviada"].as_str().unwrap().contains("esearch.fcgi")));
    let csv = pedir(&r, "GET", "/api/literatura/estrategias.csv", None, None).await;
    assert!(csv.texto.contains("cadena_enviada") && csv.texto.contains("PubMed"));
    assert!(pedir(&r, "GET", "/api/literatura/estrategias.md", None, None).await.texto.contains("| Fecha | Base |"));

    // un DOI que una base lista pero doi.org no conoce se marca «no existe»
    let falso = obras.iter().find(|o| o["doi"] == "10.5555/noexiste-ep").unwrap();
    assert_eq!(falso["estado_doi"], "no_existe", "{falso}");
    assert!(obras.iter().filter(|o| o["estado_doi"] == "no_existe").count() == 1, "solo el inexistente");
    // errores de uso
    assert_eq!(pedir(&r, "GET", "/api/literatura?q=a", None, None).await.estado, StatusCode::BAD_REQUEST);
    assert_eq!(pedir(&r, "GET", "/api/literatura?q=meaning&fuentes=inventada", None, None).await.estado, StatusCode::BAD_REQUEST);
    assert_eq!(pedir(&r, "GET", "/api/literatura?q=meaning&desde=2020&hasta=2010", None, None).await.estado, StatusCode::BAD_REQUEST);
    assert_eq!(pedir(&r, "GET", "/api/literatura?q=meaning&tipo=libro", None, None).await.estado, StatusCode::BAD_REQUEST);
    let todas_caidas = pedir(&r, "GET", "/api/literatura?q=meaning&fuentes=arxiv", None, None).await;
    assert_eq!(todas_caidas.estado, StatusCode::BAD_GATEWAY, "{}", todas_caidas.texto);
    assert!(todas_caidas.json()["error"].as_str().unwrap().contains("Ninguna base respondió"));
    // acceso abierto: Crossref no lo puede filtrar y lo dice
    let ab = pedir(&r, "GET", "/api/literatura?q=meaning&fuentes=openalex,crossref&abierto=true", None, None).await.json();
    assert_eq!(ab["estado_fuentes"][1]["estado"], "desactivada");

    // por partes (SSE): un evento por base y el resultado al final
    let f = pedir(&r, "POST", "/api/literatura/flujo", Some(json!({"q": "meaning in life"})), None).await;
    assert_eq!(f.estado, StatusCode::OK);
    assert_eq!(f.texto.matches("event: fuente").count(), 3, "{}", f.texto);
    assert_eq!(f.texto.matches("event: resultado").count(), 1);
    assert_eq!(pedir(&r, "POST", "/api/literatura/flujo", Some(json!({"q": ""})), None).await.estado, StatusCode::BAD_REQUEST);

    // obras relacionadas (bola de nieve)
    let rel = pedir(&r, "GET", "/api/literatura/relacionadas?doi=10.5555/real&tipo=referencias", None, None).await;
    assert_eq!(rel.estado, StatusCode::OK, "{}", rel.texto);
    assert_eq!(rel.json()["obras"].as_array().unwrap().len(), 2);
    // si OpenAlex no tiene la lista, la que depositó la editorial en Crossref, con los datos de las que llevan DOI
    let rel = pedir(&r, "GET", "/api/literatura/relacionadas?doi=10.5555/sin-lista&tipo=referencias", None, None).await.json();
    assert_eq!((rel["base"].as_str(), rel["total"].as_i64()), (Some("Crossref"), Some(2)), "{rel}");
    let titulos: Vec<&str> = rel["obras"].as_array().unwrap().iter().filter_map(|o| o["titulo"].as_str()).collect();
    assert!(titulos.contains(&"Solo en Crossref") && titulos.contains(&"Un libro inventado sobre la vida"), "{titulos:?}");
    assert_eq!(pedir(&r, "GET", "/api/literatura/relacionadas?doi=10.5555/real&tipo=citas", None, None).await.estado, StatusCode::OK);
    assert_eq!(pedir(&r, "GET", "/api/literatura/relacionadas?doi=nada", None, None).await.estado, StatusCode::BAD_REQUEST);

    // la ficha completa de una obra, y su archivo de metadatos en los formatos de los gestores
    let f = pedir(&r, "GET", "/api/literatura/ficha?doi=10.5555/real", None, None).await;
    assert_eq!(f.estado, StatusCode::OK, "{}", f.texto);
    assert_eq!(f.json()["ficha"]["titulo"], "Obra real inventada sobre la resiliencia", "{}", f.texto);
    assert!(f.json()["apa"].as_str().unwrap().contains("(2018)"), "{}", f.texto);
    for (formato, trozo) in [("ris", "TY  - JOUR"), ("bibtex", "@article{"), ("csl", "\"title\""), ("csv", "Obra real"), ("json", "10.5555/real")] {
        let x = pedir(&r, "GET", &format!("/api/literatura/metadatos?doi=10.5555/real&formato={formato}"), None, None).await;
        assert!(x.estado == StatusCode::OK && x.texto.contains(trozo), "{formato}: {}", x.texto);
    }
    assert_eq!(pedir(&r, "GET", "/api/literatura/metadatos?doi=10.5555/real&formato=pdf", None, None).await.estado, StatusCode::BAD_REQUEST);
    let dos: Vec<Value> = j["obras"].as_array().unwrap().iter().take(2).cloned().collect();
    let t = pedir(&r, "POST", "/api/literatura/metadatos", Some(json!({"formato": "ris", "obras": dos})), None).await.json();
    let fin = esperar_tarea(&r, &t["tarea"]).await;
    assert_eq!(fin["resultado"]["contenido"].as_str().unwrap().matches("TY  - ").count(), 2, "{fin}");
    assert_eq!(pedir(&r, "POST", "/api/literatura/metadatos", Some(json!({"formato": "ris", "obras": []})), None).await.estado, StatusCode::BAD_REQUEST);
}

#[tokio::test]
async fn claves_ocultas_y_ajustes_de_fuentes() {
    let (app, r) = preparar(false).await;
    let clave = "CLAVE-SECRETA-ABCD";
    let g = pedir(&r, "PUT", "/api/ajustes", Some(json!({"openalex_clave": clave, "ncbi_clave": "OTRA-SECRETA-WXYZ", "correo_contacto": "yo@ejemplo.org"})), None).await;
    assert_eq!(g.estado, StatusCode::OK, "{}", g.texto);
    assert_eq!(g.json()["config"]["openalex_clave"], json!({"configurada": true, "final": "…ABCD"}));
    assert!(!g.texto.contains("CLAVE-SECRETA") && !g.texto.contains("OTRA-SECRETA"));
    let leer = pedir(&r, "GET", "/api/ajustes", None, None).await;
    assert!(!leer.texto.contains("CLAVE-SECRETA") && !leer.texto.contains("OTRA-SECRETA"), "{}", leer.texto);
    assert_eq!(leer.json()["config"]["ncbi_clave"]["final"], "…WXYZ");
    // una búsqueda con las claves no las deja en la estrategia, en /api/fuentes ni en el registro
    assert_eq!(pedir(&r, "GET", "/api/literatura?q=meaning%20in%20life", None, None).await.estado, StatusCode::OK);
    let est = pedir(&r, "GET", "/api/literatura/estrategias", None, None).await;
    let fu = pedir(&r, "GET", "/api/fuentes", None, None).await;
    for x in [&est.texto, &fu.texto] {
        assert!(!x.contains("CLAVE-SECRETA") && !x.contains("OTRA-SECRETA") && !x.contains("ejemplo.org"), "{x}");
    }
    assert_eq!(fu.json()["claves"]["openalex"]["configurada"], true);
    assert_eq!(fu.json()["correo"], true);
    if let Ok(d) = std::fs::read_dir(app.raiz.join("registro")) {
        for f in d.flatten() {
            let t = std::fs::read_to_string(f.path()).unwrap_or_default();
            assert!(!t.contains("CLAVE-SECRETA") && !t.contains("OTRA-SECRETA"), "la clave llegó al registro");
        }
    }
    // omitir o null conserva; «» borra
    assert_eq!(pedir(&r, "PUT", "/api/ajustes", Some(json!({"openalex_clave": null, "idiomas_literatura": ["es"]})), None).await.estado, StatusCode::OK);
    assert_eq!(pedir(&r, "GET", "/api/ajustes", None, None).await.json()["config"]["openalex_clave"]["final"], "…ABCD");
    assert_eq!(pedir(&r, "PUT", "/api/ajustes", Some(json!({"openalex_clave": ""})), None).await.json()["config"]["openalex_clave"], json!({"configurada": false}));
    // validaciones
    for malo in [json!({"correo_contacto": "no-es-un-correo"}), json!({"fuentes_activas": []}), json!({"fuentes_activas": ["inventada"]}), json!({"idiomas_literatura": ["español"]}), json!({"openalex_clave": 5})] {
        assert_eq!(pedir(&r, "PUT", "/api/ajustes", Some(malo.clone()), None).await.estado, StatusCode::BAD_REQUEST, "{malo}");
    }
    // idiomas por omisión de Ajustes (es) frente a «todos»
    let con = pedir(&r, "GET", "/api/literatura?q=meaning&fuentes=openalex", None, None).await.json();
    assert!(con["obras"].as_array().unwrap().is_empty(), "el filtro es del inglés simulado frente a es por omisión: {con}");
    let todos = pedir(&r, "GET", "/api/literatura?q=meaning&fuentes=openalex&idiomas=todos", None, None).await.json();
    assert!(!todos["obras"].as_array().unwrap().is_empty());
    // las bases activas de Ajustes mandan cuando la búsqueda no elige
    assert_eq!(pedir(&r, "PUT", "/api/ajustes", Some(json!({"fuentes_activas": ["openalex", "pubmed"]})), None).await.estado, StatusCode::OK);
    let j = pedir(&r, "GET", "/api/literatura?q=meaning", None, None).await.json();
    assert_eq!(j["estado_fuentes"].as_array().unwrap().len(), 2);
    // modo sin red: nada sale del equipo y la biblioteca local sigue
    assert_eq!(pedir(&r, "PUT", "/api/ajustes", Some(json!({"modo_sin_red": true})), None).await.estado, StatusCode::OK);
    let sin = pedir(&r, "GET", "/api/literatura?q=meaning", None, None).await;
    assert_eq!(sin.estado, StatusCode::BAD_REQUEST);
    assert!(sin.json()["error"].as_str().unwrap().contains("Modo sin red"));
    let ver = pedir(&r, "POST", "/api/doi/verificar", Some(json!({"dois": ["10.5555/real"]})), None).await.json();
    assert_eq!(ver["resultados"][0]["estado"], "sin_comprobar", "sin red nunca es «no existe»: {ver}");
    assert_eq!(pedir(&r, "GET", "/api/documentos", None, None).await.estado, StatusCode::OK);
    assert_eq!(pedir(&r, "PUT", "/api/ajustes", Some(json!({"modo_sin_red": false})), None).await.estado, StatusCode::OK);
    // probar las bases y vaciar la caché
    let p = pedir(&r, "POST", "/api/fuentes/probar", None, None).await.json();
    assert_eq!(p["ok"], true, "{p}");
    assert!(p["sondeo"].as_array().unwrap().iter().any(|s| s["fuente"] == "doiorg" && s["estado"] == "ok"));
    assert!(pedir(&r, "DELETE", "/api/fuentes/cache", None, None).await.json()["borradas"].as_u64().is_some());
}

#[tokio::test]
async fn verificar_dois() {
    let (_app, r) = preparar(false).await;
    let refs = json!({"referencias": [
        {"titulo": "Obra real inventada sobre la resiliencia", "doi": "10.5555/real", "anio": 2018, "autores": "Real, Rosa"},
        {"titulo": "Un título que no tiene nada que ver con el registro oficial", "doi": "10.5555/real", "anio": 2018},
        {"titulo": "Inventada", "doi": "10.5555/noexiste-1"},
        {"titulo": "Estudio retractado inventado", "doi": "https://doi.org/10.5555/RETRACTADO.", "anio": 2015},
        {"titulo": "Otra agencia", "doi": "10.5555/x-otra"},
        {"titulo": "Tesis inventada en DataCite", "doi": "10.5555/x-dc", "anio": 2012},
        {"titulo": "Sin DOI", "doi": ""},
        {"titulo": "Mal formado", "doi": "10.12/sinforma"}]});
    let v = pedir(&r, "POST", "/api/doi/verificar", Some(refs), None).await;
    assert_eq!(v.estado, StatusCode::OK, "{}", v.texto);
    let j = v.json();
    let e: Vec<&str> = j["resultados"].as_array().unwrap().iter().map(|x| x["estado"].as_str().unwrap()).collect();
    assert_eq!(e, vec!["verificado", "discrepante", "no_existe", "verificado", "sin_metadatos", "verificado", "sin_doi", "no_existe"], "{j}");
    let res = &j["resultados"];
    assert_eq!(res[0]["agencia"], "Crossref");
    assert!(res[1]["nota"].as_str().unwrap().contains("otra obra") && !res[1]["diferencias"].as_array().unwrap().is_empty());
    assert_eq!((res[3]["retractado"].as_bool(), res[3]["avisos"][0]["tipo"].as_str()), (Some(true), Some("retraction")));
    assert_eq!(res[5]["agencia"], "DataCite");
    assert_eq!(j["resumen"]["verificados"], 3);
    assert_eq!(j["resumen"]["retractados"], 1);
    // solo DOI sueltos
    let s = pedir(&r, "POST", "/api/doi/verificar", Some(json!({"dois": ["10.5555/real"]})), None).await.json();
    assert_eq!(s["resultados"][0]["estado"], "verificado");
    assert_eq!(pedir(&r, "POST", "/api/doi/verificar", Some(json!({})), None).await.estado, StatusCode::BAD_REQUEST);
    // más de 50: tarea
    let muchos: Vec<String> = (0..60).map(|i| format!("10.5555/noexiste-{i}")).collect();
    let t = pedir(&r, "POST", "/api/doi/verificar", Some(json!({"dois": muchos})), None).await.json();
    let fin = esperar_tarea(&r, &t["tarea"]).await;
    assert_eq!(fin["estado"], "terminada", "{fin}");
    assert_eq!(fin["resultado"]["resumen"]["no_existen"], 60);

    // texto con DOI y una referencia APA sin DOI
    let texto = "Referencias\nReal, R. (2018). Obra real inventada sobre la resiliencia. Revista Imaginaria, 1, 1-9. https://doi.org/10.5555/real\nCruz, C. (2019). Solo en Crossref. Revista Imaginaria, 1, 1-2.\nCruz, C. (2019). Solo en Crossref. Una revista distinta, 3, 4-5.\nOtra, O. (2020). Un DOI inventado. Rev, 2, 3. doi:10.5555/noexiste-9.";
    let t = pedir(&r, "POST", "/api/doi/verificar-texto", Some(json!({"texto": texto})), None).await.json();
    assert_eq!((t["dois"].as_u64(), t["sin_doi"].as_u64()), (Some(2), Some(2)), "{t}");
    let fin = esperar_tarea(&r, &t["tarea"]).await;
    assert_eq!(fin["estado"], "terminada", "{fin}");
    let res = &fin["resultado"];
    assert_eq!((res["resumen"]["verificados"].as_u64(), res["resumen"]["no_existen"].as_u64()), (Some(1), Some(1)));
    assert_eq!(res["sin_doi"][0]["doi_propuesto"], "10.5555/solo-cr", "{res}");
    assert!(res["sin_doi"][1]["doi_propuesto"].is_null(), "la revista no coincide: no se propone nada ({res})");
    assert_eq!(pedir(&r, "POST", "/api/doi/verificar-texto", Some(json!({"texto": "nada que ver"})), None).await.estado, StatusCode::BAD_REQUEST);
}

/// Vista previa del PDF abierto, añadir la obra con su PDF y quedarse sin PDF cuando no lo hay.
#[tokio::test]
async fn previsualizar_y_anadir_con_su_pdf() {
    let (_app, r) = preparar(false).await;
    let abierta = json!({"titulo": "Meaning in life: open access version", "doi": "10.5555/abierto", "autores": "Pérez, Ana", "anio": 2021});
    let p = pedir(&r, "POST", "/api/literatura/pdf", Some(abierta.clone()), None).await;
    assert_eq!(p.estado, StatusCode::OK, "{}", p.texto);
    let p = p.json()["previa"].clone();
    assert!(p["paginas"] == 1 && p["clave"].is_string(), "{p}");
    let clave = p["clave"].as_str().unwrap();
    let pdf = pedir(&r, "GET", &format!("/api/previas/{clave}/pdf"), None, None).await;
    assert!(pdf.estado == StatusCode::OK && pdf.texto.starts_with("%PDF"));
    if rust_ragis::pdf::disponible() {
        let img = pedir(&r, "GET", &format!("/api/previas/{clave}/pagina/1?ancho=400"), None, None).await;
        assert!(img.estado == StatusCode::OK && img.cabeceras["content-type"].to_str().unwrap().starts_with("image/"), "{}", img.estado);
        assert_ne!(pedir(&r, "GET", &format!("/api/previas/{clave}/pagina/9"), None, None).await.estado, StatusCode::OK);
    }
    assert_eq!(pedir(&r, "GET", "/api/previas/..%2F..%2Fragis/pdf", None, None).await.estado, StatusCode::NOT_FOUND);
    let cerrada = json!({"titulo": "Closed paper", "doi": "10.5555/cerrado"});
    assert_eq!(pedir(&r, "POST", "/api/literatura/pdf", Some(cerrada.clone()), None).await.estado, StatusCode::BAD_GATEWAY);

    let a = pedir(&r, "POST", "/api/literatura/anadir", Some(json!({"obras": [abierta, cerrada], "con_pdf": true})), None).await.json();
    assert_eq!(a["nuevos"], 2, "{a}");
    let fin = esperar_tarea(&r, &a["tarea"]).await;
    assert_eq!(fin["estado"], "terminada", "{fin}");
    assert_eq!((fin["resultado"]["con_texto"].as_array().unwrap().len(), fin["resultado"]["sin_pdf"].as_array().unwrap().len()), (0, 2), "el PDF simulado no lleva el título del artículo: no se da por bueno sin más ({fin})");
    let otra = json!({"titulo": "Meaning in life predicts wellbeing in older adults", "doi": "10.5555/abierto-2", "autores": "Pérez, Ana", "anio": 2021});
    let a = pedir(&r, "POST", "/api/literatura/anadir", Some(json!({"obras": [otra], "con_pdf": true})), None).await.json();
    let fin = esperar_tarea(&r, &a["tarea"]).await;
    assert_eq!(fin["resultado"]["con_texto"].as_array().unwrap().len(), 1, "{fin}");
    let det = pedir(&r, "GET", &format!("/api/documentos/{}", a["resultados"][0]["id"]), None, None).await.json();
    assert!(det["documento"]["tipo"] == "texto" && det["pasajes"][0]["texto"].as_str().unwrap().contains("wellbeing"), "{det}");
}

#[tokio::test(flavor = "multi_thread")]
async fn scopus_y_wos_con_la_clave_de_cada_quien() {
    let (_, r) = preparar(false).await;
    let f = pedir(&r, "GET", "/api/fuentes", None, None).await.json();
    let lista = |f: &Value, id: &str| f["fuentes"].as_array().unwrap().iter().find(|x| x["id"] == id).unwrap()["lista"].clone();
    assert_eq!((lista(&f, "scopus"), lista(&f, "wos"), lista(&f, "crossref")), (json!(false), json!(false), json!(true)));
    let buscar = |v: &'static str| pedir(&r, "GET", v, None, None);
    let q = "/api/literatura?q=purpose&en=no&sin_cache=true&fuentes=scopus,wos";
    let x = buscar(q).await;
    assert!(x.estado != StatusCode::OK && x.texto.contains("Scopus necesita una clave") && x.texto.contains("Web of Science necesita una clave"), "{}", x.texto);
    for (clave, dice) in [("CLAVE-MALA", "no aceptó la clave"), ("CLAVE-SIN-PERMISO", "VPN de tu universidad"), ("CLAVE-SALTO", "respondió 302"), ("CLAVE-BUENA", "")] {
        let g = pedir(&r, "PUT", "/api/ajustes", Some(json!({"scopus_clave": clave, "wos_clave": clave, "scopus_institucion_clave": "TOKEN-SECRETO"})), None).await;
        assert!(g.estado == StatusCode::OK && !g.texto.contains(clave) && !g.texto.contains("TOKEN-SECRETO"), "{}", g.texto);
        let x = buscar(q).await;
        assert!(!x.texto.contains("CLAVE") && !x.texto.contains("TOKEN"), "{}", x.texto);
        if !dice.is_empty() {
            assert!(x.estado != StatusCode::OK && x.texto.matches(dice).count() == 2, "{clave}: {}", x.texto);
            continue;
        }
        let v = x.json();
        assert_eq!((x.estado, v["obras"].as_array().unwrap().len()), (StatusCode::OK, 3), "{v}");
    }
    let a = pedir(&r, "GET", "/api/auditoria/exportar?textos=true", None, None).await;
    assert!(a.estado == StatusCode::OK && !a.texto.contains("CLAVE-BUENA") && !a.texto.contains("TOKEN-SECRETO"), "{}", a.texto);
    // la dirección de la biblioteca de la universidad
    assert_eq!(pedir(&r, "PUT", "/api/ajustes", Some(json!({"biblioteca_acceso": "javascript:alert(1)"})), None).await.estado, StatusCode::BAD_REQUEST);
    assert_eq!(pedir(&r, "PUT", "/api/ajustes", Some(json!({"biblioteca_acceso": "https://proxy.ejemplo.edu/login?url="})), None).await.estado, StatusCode::OK);
}
