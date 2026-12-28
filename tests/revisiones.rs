//! Revisión sistemática, importación (Zotero, referencias, PDF abierto) y primeros pasos, con bases simuladas.
mod comun;
use axum::http::StatusCode;
use comun::*;
use serde_json::{json, Value};
use std::sync::atomic::Ordering::SeqCst;

#[tokio::test]
async fn revision_de_principio_a_fin() {
    let (_app, r) = preparar(false).await;
    let rev = pedir(&r, "POST", "/api/revisiones", Some(json!({"nombre": "Sentido", "pregunta": "¿Sentido de vida en mayores?", "incluir": "Personas de 60 años o más\nDato cuantitativo", "excluir": "Solo población clínica"})), None).await.json();
    let rid = rev["revision"]["id"].clone();
    let regs = json!([{"titulo": "Meaning in life in late adulthood", "doi": "10.1/a", "anio": 2020}, {"titulo": "[Meaning in life in late adulthood]", "doi": "10.1/A"}, {"titulo": "Loneliness and health", "anio": 2021}, {"titulo": "Estudio transversal de bienestar", "anio": 2022}]);
    let i = pedir(&r, "POST", &format!("/api/revisiones/{rid}/importar"), Some(json!({"registros": regs, "fuente": "OpenAlex"})), None).await.json();
    assert_eq!((&i["nuevos"], &i["duplicados"]), (&json!(3), &json!(1)));

    // cribado fuera de RAGIS: sale a ASReview y vuelve con sus decisiones
    let fuera = pedir(&r, "GET", &format!("/api/revisiones/{rid}/cribado?formato=csv"), None, None).await;
    assert!(fuera.estado == StatusCode::OK && fuera.texto.contains("Loneliness and health"), "{}", fuera.texto);
    let vuelta = "title,year,doi,included\nMeaning in life in late adulthood,2020,10.1/a,1\nLoneliness and health,2021,,0\n";
    let d = subir(&r, &format!("/api/revisiones/{rid}/cribado"), &[("asreview.csv", vuelta)]).await;
    assert_eq!(d.estado, StatusCode::OK, "{}", d.texto);
    assert_eq!((d.json()["incluidos"].as_i64(), d.json()["excluidos"].as_i64()), (Some(1), Some(1)), "{}", d.texto);
    let pend = pedir(&r, "GET", &format!("/api/revisiones/{rid}/registros?vista=pendientes_ta"), None, None).await.json();
    assert_eq!(pend["registros"].as_array().unwrap().len(), 1, "{pend}");
    let tercero = pend["registros"][0]["id"].clone();
    assert_eq!(pedir(&r, "PUT", &format!("/api/registros/{tercero}"), Some(json!({"fase": "ta", "decision": "incluir"})), None).await.estado, StatusCode::OK);

    // a texto completo: los que pasan entran en la biblioteca y se comparan con los criterios
    let b = pedir(&r, "POST", &format!("/api/revisiones/{rid}/a-biblioteca?fase=ta"), None, None).await.json();
    assert_eq!(b["ids"].as_array().unwrap().len(), 2, "{b}");
    let e = pedir(&r, "POST", &format!("/api/revisiones/{rid}/elegibilidad"), None, None).await.json();
    assert_eq!((e["criterios"].as_array().map_or(0, Vec::len), e["registros"].as_array().map_or(0, Vec::len)), (3, 2), "{e}");

    // excluir a texto completo exige el motivo; PRISMA cuadra
    assert_eq!(pedir(&r, "PUT", &format!("/api/registros/{tercero}"), Some(json!({"fase": "ft", "decision": "excluir"})), None).await.estado, StatusCode::BAD_REQUEST);
    assert_eq!(pedir(&r, "PUT", &format!("/api/registros/{tercero}"), Some(json!({"fase": "ft", "decision": "excluir", "razon": "Otra población"})), None).await.estado, StatusCode::OK);
    let inc = pedir(&r, "GET", &format!("/api/revisiones/{rid}/registros?vista=pendientes_ft"), None, None).await.json();
    let uno = inc["registros"][0]["id"].clone();
    assert_eq!(pedir(&r, "PUT", &format!("/api/registros/{uno}"), Some(json!({"fase": "ft", "decision": "incluir"})), None).await.estado, StatusCode::OK, "{inc}");
    let svg = pedir(&r, "GET", &format!("/api/revisiones/{rid}/prisma.svg"), None, None).await;
    assert!(svg.texto.starts_with("<svg") && !svg.texto.contains("style=") && !svg.texto.contains("<script"));
    assert!(svg.texto.contains("Estudios incluidos en la revisión (n = 1)") && svg.texto.contains("Registros duplicados (n = 1)") && svg.texto.contains("Otra población"), "{}", svg.texto);
    assert_eq!(pedir(&r, "GET", &format!("/api/revisiones/{rid}/csv"), None, None).await.texto.lines().count(), 5);
    assert!(pedir(&r, "GET", &format!("/api/revisiones/{rid}/incluidos?formato=ris"), None, None).await.texto.contains("TY  - JOUR"));
    assert_eq!(pedir(&r, "DELETE", &format!("/api/revisiones/{rid}"), None, None).await.estado, StatusCode::OK);
}

/// Con miles de registros, la pantalla pide solo los que pinta: cuántos hay va aparte y los resúmenes, solo a quien criba.
#[tokio::test]
async fn los_registros_se_piden_por_partes() {
    let (_app, r) = preparar(false).await;
    let rid = pedir(&r, "POST", "/api/revisiones", Some(json!({"nombre": "Muchos", "pregunta": "¿Sentido de vida?"})), None).await.json()["revision"]["id"].clone();
    let regs: Vec<Value> = (0..12).map(|i| json!({"titulo": format!("Estudio {i} de sentido de vida"), "resumen": "Texto largo del resumen.", "anio": 2000 + i})).collect();
    pedir(&r, "POST", &format!("/api/revisiones/{rid}/importar"), Some(json!({"registros": regs, "fuente": "OpenAlex"})), None).await;
    for orden in ["", "&orden=parecido"] {
        let ruta = format!("/api/revisiones/{rid}/registros?vista=pendientes_ta{orden}");
        let todos = pedir(&r, "GET", &ruta, None, None).await.json();
        let parte = pedir(&r, "GET", &format!("{ruta}&cuantos=5"), None, None).await.json();
        assert_eq!((todos["total"].as_u64(), todos["registros"].as_array().unwrap().len()), (Some(12), 12), "sin decir cuántos, todos");
        assert_eq!((parte["total"].as_u64(), parte["registros"].as_array().unwrap().len()), (Some(12), 5));
        assert_eq!(parte["registros"][4], todos["registros"][4], "los primeros, en el mismo orden y con su resumen");
    }
    let lista = pedir(&r, "GET", &format!("/api/revisiones/{rid}/registros?vista=todos&resumen=no"), None, None).await.json();
    assert!(lista["registros"].as_array().unwrap().iter().all(|x| x["resumen"] == "" && x["titulo"] != ""), "{lista}");
}

/// Lo que encontró la revisión independiente: obras distintas unidas sin vuelta atrás, y un resumen que no era el de la revista.
#[tokio::test]
async fn repetidos_que_se_preguntan_y_se_deshacen() {
    let (app, r) = preparar(false).await;
    let id = pedir(&r, "POST", "/api/revisiones", Some(json!({"nombre": "Dudas"})), None).await.json()["revision"]["id"].clone();
    let ris = "TY  - JOUR\nTI  - Editorial\nAU  - Pérez, Ana\nPY  - 2021\nDO  - 10.1000/aaa.1\nER  - \n\nTY  - JOUR\nTI  - Editorial\nAU  - Smith, John\nPY  - 2021\nDO  - 10.2000/bbb.2\nER  - \n\n\
        TY  - JOUR\nTI  - Meaning in life interventions: a meta-analysis\nAU  - Vos, Joel\nPY  - 2018\nER  - \n\nTY  - JOUR\nTI  - Meaning in life interventions: a metaanalysis\nAU  - Vos, Joel\nPY  - 2019\nER  - \n";
    let x = subir(&r, &format!("/api/revisiones/{id}/archivo?base=Scopus&fecha=2026-12-01&consulta=TITLE(meaning)&resultados=40"), &[("s.ris", ris)]).await;
    assert_eq!((x.json()["nuevos"].as_i64(), x.json()["duplicados"].as_i64()), (Some(4), Some(0)), "{}", x.texto);
    let de = &pedir(&r, "GET", &format!("/api/revisiones/{id}/importaciones"), None, None).await.json()["importaciones"][0];
    assert_eq!((&de["base"], &de["resultados"], &de["traidos"], &de["archivo"]), (&json!("Scopus"), &json!(40), &json!(4), &json!("s.ris")));
    let p = pedir(&r, "GET", &format!("/api/revisiones/{id}/posibles"), None, None).await.json();
    assert_eq!(p["total"], 1, "{p}");
    let (a, b) = (p["parejas"][0]["a"]["id"].clone(), p["parejas"][0]["b"]["id"].clone());
    assert_eq!(pedir(&r, "PUT", &format!("/api/registros/{b}/duplicado"), Some(json!({"de": a})), None).await.json()["queda"], a);
    assert_eq!(pedir(&r, "PUT", &format!("/api/registros/{b}"), Some(json!({"fase": "ta", "decision": "incluir"})), None).await.estado, StatusCode::BAD_REQUEST);
    assert_eq!(pedir(&r, "PUT", &format!("/api/registros/{b}/duplicado"), Some(json!({"de": null})), None).await.estado, StatusCode::OK);
    assert_eq!(pedir(&r, "PUT", &format!("/api/registros/{b}"), Some(json!({"fase": "ta", "decision": "incluir"})), None).await.estado, StatusCode::OK);
    assert_eq!(pedir(&r, "GET", &format!("/api/revisiones/{id}/posibles"), None, None).await.json()["total"], 0);
    // no conseguir un texto no es excluirlo
    assert_eq!(pedir(&r, "PUT", &format!("/api/registros/{b}"), Some(json!({"fase": "ft", "decision": "sin_acceso"})), None).await.estado, StatusCode::OK);
    let v = pedir(&r, "GET", &format!("/api/revisiones/{id}"), None, None).await.json()["prisma"].clone();
    assert_eq!((&v["no_recuperados"], &v["excluidos_ft"], &v["evaluados_ft"]), (&json!(1), &json!(0), &json!(0)));

    // desde la biblioteca se criba con el resumen de la revista, y si no lo hay se dice
    for (t, doi) in [("Con ficha", "10.7/f"), ("Sin ficha", "10.7/s")] {
        pedir(&r, "POST", "/api/referencias", Some(json!({"referencia": {"titulo": t, "doi": doi, "anio": 2020, "autores": "Vos, J.", "resumen": "Un arreglo en español."}})), None).await;
    }
    app.bd(|c| Ok(c.execute("UPDATE documentos SET ficha='{\"resumen\":\"The journal abstract.\"}' WHERE doi='10.7/f'", [])?)).await.unwrap();
    pedir(&r, "POST", &format!("/api/revisiones/{id}/biblioteca"), Some(json!({"ids": []})), None).await;
    let l = pedir(&r, "GET", &format!("/api/revisiones/{id}/registros?vista=todos"), None, None).await.json();
    let de = |t: &str| l["registros"].as_array().unwrap().iter().find(|x| x["titulo"] == t).unwrap().clone();
    assert_eq!((&de("Con ficha")["resumen"], &de("Con ficha")["resumen_de"]), (&json!("The journal abstract."), &json!("revista")));
    assert_eq!(de("Sin ficha")["resumen_de"], "biblioteca");
}

#[tokio::test]
async fn biblioteca_revision_y_pdfs_con_las_bases() {
    let (app, r) = preparar(false).await;
    // referencias por DOI (Crossref simulado) y comprobación de toda la biblioteca
    for d in ["10.5555/real", "10.5555/retractado"] {
        assert_eq!(pedir(&r, "POST", "/api/referencias", Some(json!({"doi": d})), None).await.estado, StatusCode::OK);
    }
    let t = pedir(&r, "POST", "/api/biblioteca/verificar", None, None).await.json();
    let fin = esperar_tarea(&r, &t["tarea"]).await;
    assert_eq!(fin["estado"], "terminada", "{fin}");
    assert_eq!(fin["resultado"]["resumen"]["retractados"], 1);
    let docs = pedir(&r, "GET", "/api/documentos", None, None).await.json();
    let docs = docs["documentos"].as_array().unwrap();
    assert!(docs.iter().all(|d| d["doi_estado"] == "verificado"), "{docs:?}");
    assert_eq!(docs.iter().filter(|d| d["retractado"] == true).count(), 1);
    let f = pedir(&r, "GET", "/api/documentos?aviso=retractados", None, None).await.json();
    assert_eq!(f["documentos"].as_array().unwrap().len(), 1);
    assert_eq!(pedir(&r, "GET", "/api/documentos?aviso=doi_sin_verificar", None, None).await.json()["documentos"].as_array().unwrap().len(), 0);
    let id = docs[0]["id"].clone();
    let uno = pedir(&r, "POST", &format!("/api/documentos/{id}/verificar-doi"), None, None).await.json();
    assert_eq!(uno["resultado"]["estado"], "verificado");

    // a una revisión: cada obra con todas sus bases; PRISMA cuenta una vez por base
    let rev = pedir(&r, "POST", "/api/revisiones", Some(json!({"nombre": "Prueba"})), None).await.json()["revision"]["id"].clone();
    let b = pedir(&r, "GET", "/api/literatura?q=meaning%20in%20life&fuentes=openalex,crossref,pubmed,europepmc", None, None).await.json();
    let sid = b["estrategia_id"].clone();
    let obras: Vec<Value> = b["obras"].as_array().unwrap().iter().filter(|o| o["doi"] == "10.9/falso" || o["doi"] == "10.5555/solo-cr").cloned().collect();
    assert_eq!(obras.len(), 2);
    let i = pedir(&r, "POST", &format!("/api/revisiones/{rev}/importar-obras"), Some(json!({"obras": obras, "estrategia_id": sid})), None).await;
    assert_eq!(i.estado, StatusCode::OK, "{}", i.texto);
    // cinco registros en cuatro bases, que son dos obras
    assert_eq!(i.json(), json!({"nuevos": 2, "duplicados": 3}));
    let v = pedir(&r, "GET", &format!("/api/revisiones/{rev}"), None, None).await.json();
    let por: std::collections::HashMap<String, i64> = v["prisma"]["por_fuente"].as_array().unwrap().iter().map(|x| (x[0].as_str().unwrap().to_string(), x[1].as_i64().unwrap())).collect();
    assert_eq!((por["OpenAlex"], por["PubMed"], por["Crossref"], por["Europe PMC"]), (1, 1, 2, 1), "{por:?}");
    assert_eq!((&v["prisma"]["identificados"], &v["prisma"]["duplicados"], &v["prisma"]["cribados"]), (&json!(5), &json!(3), &json!(2)));
    let de = pedir(&r, "GET", &format!("/api/revisiones/{rev}/importaciones"), None, None).await.json();
    let pm = de["importaciones"].as_array().unwrap().iter().find(|x| x["base"] == "PubMed").unwrap().clone();
    assert!(!pm["consulta"].as_str().unwrap().is_empty() && pm["resultados"].is_i64() && pm["fecha"].as_str().unwrap().len() == 10, "{pm}");
    assert!(pedir(&r, "GET", &format!("/api/revisiones/{rev}/busqueda/informe?formato=md&idioma=en"), None, None).await.texto.contains("| PubMed |"));
    let e = pedir(&r, "GET", &format!("/api/literatura/estrategias?revision={rev}"), None, None).await.json();
    assert_eq!(e["estrategias"].as_array().unwrap().len(), 1);
    let t = pedir(&r, "POST", &format!("/api/revisiones/{rev}/importar-busqueda"), Some(json!({"q": "meaning in life", "fuentes": "openalex,crossref", "max": 10})), None).await.json();
    let fin = esperar_tarea(&r, &t["tarea"]).await;
    assert_eq!(fin["estado"], "terminada", "{fin}");
    let bases = fin["resultado"]["bases"].as_array().unwrap();
    assert!(bases.len() == 2 && bases.iter().all(|b| b["traidos"].as_u64().unwrap() > 0 && b["resultados"].as_u64().is_some()), "{fin}");
    assert_eq!(pedir(&r, "POST", &format!("/api/revisiones/{rev}/importar-obras"), Some(json!({"obras": []})), None).await.estado, StatusCode::BAD_REQUEST);

    // PDF abierto desde Europe PMC; sin correo no se llama a Unpaywall
    let antes = UNPAYWALL_LLAMADAS.load(SeqCst);
    let nueva = pedir(&r, "POST", "/api/referencias", Some(json!({"referencia": {"titulo": "Meaning in life predicts wellbeing in older adults", "doi": "10.5555/epmc-libre"}})), None).await.json();
    let doc = nueva["resultado"]["id"].clone();
    let t = pedir(&r, "POST", &format!("/api/documentos/{doc}/acceso-abierto"), None, None).await.json();
    let fin = esperar_tarea(&r, &t["tarea"]).await;
    assert_eq!(fin["estado"], "terminada", "{fin}");
    let cand = pedir(&r, "GET", &format!("/api/documentos/{doc}/pdfs-abiertos"), None, None).await.json();
    assert!(cand["candidatos"].as_array().unwrap().iter().any(|c| c["origen"] == "Europe PMC"), "{cand}");
    assert_eq!(UNPAYWALL_LLAMADAS.load(SeqCst), antes, "sin correo no se consulta Unpaywall");
    drop(app);
}

/// Importa una base de Zotero falsa (esquema real reducido) con un PDF adjunto; la base de Zotero no cambia.
#[tokio::test]
async fn importar_desde_zotero() {
    let (_app, r) = preparar(false).await;
    let dir = std::env::temp_dir().join(format!("rr-zot-{}", rust_ragis::util::unico()));
    std::fs::create_dir_all(dir.join("storage/ADJ00001")).unwrap();
    std::fs::write(dir.join("storage/ADJ00001/articulo.pdf"), pdf_minimo(TEXTO_PDF)).unwrap();
    let ruta = dir.join("zotero.sqlite");
    {
        let c = rusqlite::Connection::open(&ruta).unwrap();
        c.execute_batch(
            "CREATE TABLE itemTypes(itemTypeID INTEGER PRIMARY KEY, typeName TEXT);
             CREATE TABLE items(itemID INTEGER PRIMARY KEY, itemTypeID INT, key TEXT, libraryID INT);
             CREATE TABLE fields(fieldID INTEGER PRIMARY KEY, fieldName TEXT);
             CREATE TABLE itemDataValues(valueID INTEGER PRIMARY KEY, value);
             CREATE TABLE itemData(itemID INT, fieldID INT, valueID INT);
             CREATE TABLE creators(creatorID INTEGER PRIMARY KEY, firstName TEXT, lastName TEXT, fieldMode INT);
             CREATE TABLE itemCreators(itemID INT, creatorID INT, creatorTypeID INT, orderIndex INT);
             CREATE TABLE itemAttachments(itemID INTEGER PRIMARY KEY, parentItemID INT, linkMode INT, contentType TEXT, path TEXT);
             CREATE TABLE deletedItems(itemID INTEGER PRIMARY KEY);
             INSERT INTO itemTypes VALUES (1,'journalArticle'),(2,'attachment'),(3,'book');
             INSERT INTO fields VALUES (1,'title'),(2,'date'),(3,'DOI');
             INSERT INTO items VALUES (1,1,'ART00001',1),(2,2,'ADJ00001',1),(3,3,'LIB00001',1);
             INSERT INTO itemDataValues VALUES (1,'Meaning in life among older adults living alone'),(2,'2024-03'),(3,'10.1000/zotero.prueba'),(4,'Un libro sin PDF');
             INSERT INTO itemData VALUES (1,1,1),(1,2,2),(1,3,3),(3,1,4);
             INSERT INTO creators VALUES (1,'Ana','García',0);
             INSERT INTO itemCreators VALUES (1,1,1,0);
             INSERT INTO itemAttachments VALUES (2,1,0,'application/pdf','storage:articulo.pdf');
             CREATE TABLE itemAnnotations(itemID INTEGER PRIMARY KEY, parentItemID INT, type INT, authorName TEXT, text TEXT, comment TEXT, color TEXT, pageLabel TEXT, sortIndex TEXT, position TEXT, isExternal INT);
             CREATE TABLE itemNotes(itemID INTEGER PRIMARY KEY, parentItemID INT, note TEXT, title TEXT);
             INSERT INTO itemAnnotations VALUES (50,2,1,'','meaning in life protects older adults','para el capítulo 2','#ffd400','12','00000','{\"pageIndex\":0,\"rects\":[]}',0),
                 (51,2,2,'',NULL,'Comparar con Krause','#ffd400','12','00001','{\"pageIndex\":0,\"rects\":[]}',0),(52,2,3,'',NULL,NULL,'#ffd400','12','00002','{}',0);
             INSERT INTO itemNotes VALUES (60,1,'<div><p>Nota <b>inventada</b> de Zotero.</p></div>','Nota');",
        )
        .unwrap();
    }
    let antes = std::fs::read(&ruta).unwrap();
    assert!(pedir(&r, "GET", "/api/importar/zotero", None, None).await.json()["bases"].is_array());
    let t = pedir(&r, "POST", "/api/importar/zotero", Some(json!({"ruta": ruta.to_string_lossy()})), None).await.json();
    let fin = esperar_tarea(&r, &t["tarea"]).await;
    assert_eq!(fin["estado"], "terminada", "{fin}");
    assert_eq!((fin["resultado"]["nuevos"].as_u64(), fin["resultado"]["con_texto"].as_u64()), (Some(2), Some(1)), "{fin}");
    let docs = pedir(&r, "GET", "/api/documentos", None, None).await.json();
    let lista = docs["documentos"].as_array().unwrap();
    let art = lista.iter().find(|d| d["doi"] == "10.1000/zotero.prueba").expect("artículo importado");
    assert_eq!((art["tipo"].as_str(), art["autores"].as_str(), art["anio"].as_i64()), (Some("texto"), Some("García, Ana"), Some(2024)));
    assert!(lista.iter().any(|d| d["titulo"] == "Un libro sin PDF" && d["tipo"] == "referencia"));
    // los subrayados y las notas de Zotero vienen con su página; el recuadro de imagen sin comentario, no
    assert_eq!(fin["resultado"]["recortes"], 2, "{fin}");
    let rec = pedir(&r, "GET", &format!("/api/documentos/{}/recortes", art["id"]), None, None).await.json();
    let rec = rec["recortes"].as_array().unwrap();
    assert!(rec.iter().any(|x| x["texto"] == "meaning in life protects older adults" && x["nota"] == "para el capítulo 2" && x["pagina"] == 1), "{rec:?}");
    let ficha = pedir(&r, "GET", &format!("/api/documentos/{}", art["id"]), None, None).await;
    assert!(ficha.texto.contains("Nota inventada de Zotero."), "{}", ficha.texto);
    // segunda importación: nada nuevo
    let t2 = pedir(&r, "POST", "/api/importar/zotero", Some(json!({"ruta": ruta.to_string_lossy()})), None).await.json();
    let fin2 = esperar_tarea(&r, &t2["tarea"]).await;
    assert_eq!((fin2["resultado"]["nuevos"].as_u64(), fin2["resultado"]["recortes"].as_u64(), fin2["resultado"]["cambiados"].as_u64()), (Some(0), Some(0), Some(0)), "{fin2}");
    assert_eq!(std::fs::read(&ruta).unwrap(), antes, "la base de Zotero no debe cambiar");
    let _ = std::fs::remove_dir_all(&dir);
}

#[tokio::test]
async fn primeros_pasos_y_biblioteca_de_ejemplo() {
    let (app, r) = preparar(false).await;
    let e = pedir(&r, "GET", "/api/primeros-pasos", None, None).await;
    assert_eq!(e.estado, StatusCode::OK, "{}", e.texto);
    let j = e.json();
    assert_eq!(j["ollama"]["responde"], true);
    assert_eq!(j["biblioteca_vacia"], true);
    assert!(j["memoria"]["nivel"].is_string() && j["modelos"]["faltan"].as_array().unwrap().is_empty());
    // sin carpeta «ejemplo» en la raíz de prueba: se dice con claridad
    assert_eq!(pedir(&r, "POST", "/api/primeros-pasos/ejemplo", None, None).await.estado, StatusCode::BAD_REQUEST);
    std::fs::create_dir_all(app.raiz.join("ejemplo")).unwrap();
    std::fs::write(app.raiz.join("ejemplo/biblioteca-ejemplo.ris"), "TY  - JOUR\nTI  - Artículo inventado de ejemplo\nAU  - Ejemplo, Ana\nPY  - 2020///\nER  - \n").unwrap();
    let c = pedir(&r, "POST", "/api/primeros-pasos/ejemplo", None, None).await.json();
    assert_eq!(c["resumen"]["nuevos"], 1, "{c}");
    assert_eq!(pedir(&r, "GET", "/api/primeros-pasos", None, None).await.json()["biblioteca_vacia"], false);
}
