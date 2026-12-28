//! Llevarse las notas, los subrayados y el estado de lectura, y volver a traerlos: enteros y sin repetir nada.
mod comun;
use comun::{id_por_titulo, pedir, preparar, subir};
use rust_ragis::estado::App;
use serde_json::{json, Value};
use std::sync::Arc;

const FORMATOS: [(&str, &str); 4] = [("formato=apuntes", "notas.md"), ("formato=apuntes-csv", "notas.csv"), ("formato=ris&apuntes=true", "notas.ris"), ("formato=bibtex&apuntes=true", "notas.bib")];

/// Lo propio de cada ficha, por título: (notas, lectura, favorito, etiquetas, [(página, texto, nota)]).
async fn lo_propio(app: &Arc<App>) -> Vec<String> {
    app.bd(|c| {
        let mut st = c.prepare("SELECT titulo, notas, lectura, favorito, etiquetas, (SELECT json_group_array(json_array(pagina, texto, nota)) FROM (SELECT * FROM recortes r WHERE r.doc_id=d.id ORDER BY coalesce(pagina,0), id)) FROM documentos d WHERE propio=0 ORDER BY titulo")?;
        let v = st.query_map([], |r| Ok(format!("{:?}", (r.get::<_, String>(0)?, r.get::<_, String>(1)?, r.get::<_, String>(2)?, r.get::<_, bool>(3)?, r.get::<_, String>(4)?, r.get::<_, String>(5)?))))?.collect::<Result<_, _>>()?;
        Ok(v)
    })
    .await
    .unwrap()
}

async fn llenar(r: &axum::Router) {
    let obras = [
        json!({"titulo": "Sentido de vida: una revisión", "autores": "Soler, M.; Ñandú, A.", "anio": 2020, "doi": "10.1000/uno", "revista": "Clínica", "tipo": "article"}),
        json!({"titulo": "El hombre en busca", "autores": "Frankl, V.", "anio": 1946, "revista": "Herder", "tipo": "book"}),
        json!({"titulo": "Sin año ni DOI", "autores": "{Instituto Nacional de Estadística}", "tipo": "report"}),
        json!({"titulo": "Todavía no ha salido", "autores": "Paz, L.", "en_prensa": true, "tipo": "article"}),
        json!({"titulo": "Una sin nada propio", "autores": "Nadie, N.", "anio": 2001, "tipo": "article"}),
    ];
    for o in obras {
        let x = pedir(r, "POST", "/api/referencias", Some(json!({"referencia": o})), None).await;
        assert_eq!(x.estado, 200, "{}", x.texto);
    }
    let docs = pedir(r, "GET", "/api/documentos", None, None).await.json();
    let id = |t: &str| id_por_titulo(&docs, t);
    // lo que más se rompe al pasar por cada formato
    let notas = "- Primera idea: 100% & más_cosas {con llaves} $5 #2 ~a^b\\c\n- «Segunda» -- con ''comillas'' y ``otras``\n\n## No es un título del archivo\n> ni una cita\n¿Y \"esto\"? ¶ ya estaba, etiquetas: x · favorito";
    for (t, v) in [
        ("Sentido de vida", json!({"notas": notas, "lectura": "leido", "favorito": true, "etiquetas": "tesis, capítulo 2 · marco"})), ("El hombre", json!({"lectura": "por_leer"})),
        ("Sin año", json!({"notas": "=SUMA(A1:A9)", "etiquetas": "datos"})), ("Todavía", json!({"notas": "Pedirlo a la autora", "lectura": "citado"})),
    ] {
        assert_eq!(pedir(r, "PUT", &format!("/api/documentos/{}", id(t)), Some(v), None).await.estado, 200);
    }
    for (t, v) in [
        ("Sentido de vida", json!({"texto": "La correlación fue r = -.45 (p < .001; IC 95 % [−.60, −.30])", "pagina": 12, "nota": "Ojo:\nes negativa"})),
        ("Sentido de vida", json!({"texto": "La correlación fue r = .45 (p < .001; IC 95 % [−.60, −.30])", "pagina": 12})),
        ("Sentido de vida", json!({"texto": "Dos párrafos.\n\nEl segundo --> con <!-- comentario -->", "pagina": 3})), ("Sentido de vida", json!({"texto": "repetido", "pagina": 20})), ("Sentido de vida", json!({"texto": "repetido", "pagina": 20, "nota": "a propósito"})),
        ("El hombre", json!({"texto": "Quien tiene un porqué", "nota": "Nota: sin página"})), ("Sin año", json!({"texto": "-3 % interanual", "pagina": 1})),
    ] {
        assert_eq!(pedir(r, "POST", &format!("/api/documentos/{}/recortes", id(t)), Some(v), None).await.estado, 200);
    }
}
async fn sacar(r: &axum::Router, formato: &str) -> String {
    let x = pedir(r, "GET", &format!("/api/exportar?{formato}"), None, None).await;
    assert_eq!(x.estado, 200, "{formato}: {}", x.texto);
    x.texto
}
async fn traer(r: &axum::Router, nombre: &str, t: &str) -> Value {
    let x = subir(r, "/api/importar/bibliografia", &[(nombre, t)]).await;
    assert_eq!(x.estado, 200, "{nombre}: {}", x.texto);
    x.json()
}

#[tokio::test]
async fn va_y_vuelve_entero_en_cada_formato() {
    let (app, r) = preparar(false).await;
    llenar(&r).await;
    let antes = lo_propio(&app).await;
    for (formato, nombre) in FORMATOS {
        for idioma in ["es", "en"] {
            let t = sacar(&r, &format!("{formato}&idioma={idioma}")).await;
            // aquí mismo: no se repite nada, ni a la primera ni a la segunda
            for _ in 0..2 {
                let x = traer(&r, nombre, &t).await;
                assert_eq!((&x["apuntes"], &x["resumen"]["nuevos"], &x["resumen"]["errores"]), (&json!({"fichas": 0, "subrayados": 0}), &json!(0), &json!(0)), "{nombre} {idioma}: {x}");
                assert_eq!(lo_propio(&app).await, antes, "{nombre} {idioma}");
            }
            // en una biblioteca vacía: todo lo que se llevó
            let (otra, r2) = preparar(false).await;
            let x = traer(&r2, nombre, &t).await;
            assert_eq!((&x["apuntes"]["fichas"], &x["apuntes"]["subrayados"]), (&json!(4), &json!(7)), "{nombre} {idioma}: {x}\n{t}");
            let llego: Vec<String> = lo_propio(&otra).await.into_iter().filter(|x| !x.contains("Una sin nada")).collect();
            let queria: Vec<String> = antes.iter().filter(|x| !x.contains("Una sin nada")).cloned().collect();
            assert_eq!(llego, queria, "{nombre} {idioma}\n{t}");
        }
    }
}

/// Lo que se hizo aquí mientras tanto se queda, y lo que llega de nuevo se añade.
#[tokio::test]
async fn volver_a_traer_no_pisa_lo_de_aqui() {
    let (app, r) = preparar(false).await;
    llenar(&r).await;
    for (formato, nombre) in FORMATOS {
        let t = sacar(&r, formato).await;
        let (otra, r2) = preparar(false).await;
        let x = pedir(&r2, "POST", "/api/referencias", Some(json!({"referencia": {"titulo": "Sentido de vida: una revisión", "doi": "10.1000/uno", "autores": "Soler, M."}})), None).await;
        let id = x.json()["resultado"]["id"].as_i64().unwrap();
        pedir(&r2, "PUT", &format!("/api/documentos/{id}"), Some(json!({"notas": "Lo mío de aquí", "lectura": "citado", "etiquetas": "propia"})), None).await;
        pedir(&r2, "POST", &format!("/api/documentos/{id}/recortes"), Some(json!({"texto": "REPETIDO.", "pagina": 20, "nota": "lo apunté aquí"})), None).await;
        for _ in 0..2 {
            traer(&r2, nombre, &t).await;
        }
        let d = pedir(&r2, "GET", &format!("/api/documentos/{id}"), None, None).await.json()["documento"].clone();
        let notas = d["notas"].as_str().unwrap();
        assert!(notas.starts_with("Lo mío de aquí\n\n- Primera idea") && notas.matches("Primera idea").count() == 1, "{nombre}: {notas}");
        assert_eq!((&d["lectura"], &d["favorito"], &d["etiquetas"]), (&json!("citado"), &json!(true), &json!("capítulo 2 · marco, propia, tesis")), "{nombre}");
        let n: i64 = otra.bd(move |c| Ok(c.query_row("SELECT count(*) FROM recortes WHERE doc_id=?", [id], |r| r.get(0))?)).await.unwrap();
        assert_eq!(n, 5, "{nombre}: el «repetido» de aquí responde por uno de los dos");
    }
    // el archivo corregido a mano: la nota cambiada entra, y lo demás no se repite
    let antes = lo_propio(&app).await;
    let t = sacar(&r, "formato=apuntes").await.replace("Pedirlo a la autora", "Pedirlo a la autora en enero").replace('\n', "\r\n");
    traer(&r, "notas.md", &t).await;
    let ahora = lo_propio(&app).await;
    assert_eq!(ahora.iter().zip(&antes).filter(|(a, b)| a != b).count(), 1);
    assert!(ahora.iter().any(|x| x.contains("\"Pedirlo a la autora en enero\"")));
}

#[tokio::test]
async fn lo_que_no_es_suyo_no_se_mezcla() {
    let (app, r) = preparar(false).await;
    assert_eq!(pedir(&r, "GET", "/api/exportar?formato=apuntes", None, None).await.estado, 400);
    // la nota de otro programa y las entrevistas se quedan fuera
    traer(&r, "x.ris", "TY  - JOUR\nTI  - De Scopus\nPY  - 2020\nN1  - Cited By: 12\nER  - \n").await;
    let x = pedir(&r, "POST", "/api/propios", Some(json!({"titulo": "Entrevista de Marta", "texto": "Marta cuenta que el coro le devolvió las ganas."})), None).await;
    assert_eq!(x.estado, 200, "{}", x.texto);
    let id = pedir(&r, "GET", "/api/documentos?tipo=propio", None, None).await.json()["documentos"][0]["id"].as_i64().unwrap();
    pedir(&r, "POST", &format!("/api/documentos/{id}/recortes"), Some(json!({"texto": "el coro le devolvió las ganas"})), None).await;
    assert!(lo_propio(&app).await.iter().all(|x| !x.contains("Cited By")));
    llenar(&r).await;
    for (formato, _) in FORMATOS {
        let t = sacar(&r, formato).await;
        assert!(!t.contains("Marta") && !t.contains("coro"), "{formato}");
    }
    // sin pedirlo, las notas no van: una lista para compartir no las lleva
    assert!(!sacar(&r, "formato=ris").await.contains("RAGIS") && !sacar(&r, "formato=bibtex").await.contains("annote"));
    // subido como si fuera un documento, dice por dónde se trae
    let t = sacar(&r, "formato=apuntes").await;
    let x = subir(&r, "/api/subir", &[("mis-notas.md", &t)]).await.json();
    assert!(x["resultados"][0]["error"].as_str().unwrap().contains("Referencias"), "{x}");
}
