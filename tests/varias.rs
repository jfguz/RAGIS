//! Cambiar varias fichas a la vez por la API: verlo antes, hacerlo y deshacerlo sin perder nada.
mod comun;
use comun::{pedir, preparar, subir};
use rust_ragis::estado::App;
use serde_json::{json, Value};
use std::sync::Arc;
use std::time::Instant;

/// Todas las columnas de todas las fichas, tal como están en la base.
async fn foto(app: &Arc<App>) -> Vec<String> {
    app.bd(|c| {
        let mut st = c.prepare("SELECT * FROM documentos ORDER BY id")?;
        let n = st.column_count();
        let v = st.query_map([], |r| (0..n).map(|i| r.get_ref(i).map(|x| format!("{x:?}"))).collect::<Result<Vec<_>, _>>().map(|v| v.join("|")))?.collect::<Result<_, _>>()?;
        Ok(v)
    })
    .await
    .unwrap()
}

/// `n` fichas distintas entre sí: con y sin año, en prensa, con etiquetas, de varios tipos y con datos de libro.
async fn llenar(app: &Arc<App>, r: &axum::Router, n: usize) -> Vec<i64> {
    let ris: String = (0..n)
        .map(|i| {
            let (tipo, anio) = (["JOUR", "BOOK", "CHAP", "THES"][i % 4], [format!("{}", 1950 + i % 70), "in press".into(), String::new()][usize::from(i % 7 == 0) + usize::from(i % 11 == 0)].clone());
            format!("TY  - {tipo}\nTI  - Obra {i} sobre el tema {}\nAU  - Autor{i}, Ñ.\nPY  - {anio}\nJO  - Revista  {}\nPB  - Editorial {}\nER  - \n\n", i * 7919, i % 13, i % 5)
        })
        .collect();
    let x = subir(r, "/api/importar/bibliografia", &[("obras.ris", &ris)]).await;
    assert_eq!(x.estado, 200, "{}", x.texto.chars().take(300).collect::<String>());
    let ids: Vec<i64> = docs(r).await.iter().map(|d| d["id"].as_i64().unwrap()).collect();
    assert_eq!(ids.len(), n);
    // etiquetas también como las guardaba una versión vieja: sin ordenar
    app.bd(|c| Ok(c.execute("UPDATE documentos SET etiquetas=CASE id%3 WHEN 0 THEN 'tema'||(id%9)||', común' ELSE 'común, tema'||(id%9) END, lectura=CASE id%4 WHEN 0 THEN 'citado' ELSE '' END", [])?)).await.unwrap();
    pedir(r, "GET", &format!("/api/documentos/{}", ids[0]), None, None).await; // pone las claves que falten
    ids
}
async fn docs(r: &axum::Router) -> Vec<Value> {
    pedir(r, "GET", "/api/documentos?orden=titulo", None, None).await.json()["documentos"].as_array().unwrap().clone()
}
async fn haz(r: &axum::Router, ruta: &str, v: Value) -> (u16, Value) {
    let x = pedir(r, "POST", &format!("/api/documentos/varios{ruta}"), Some(v), None).await;
    (x.estado.as_u16(), serde_json::from_str(&x.texto).unwrap_or(Value::String(x.texto)))
}

#[tokio::test]
async fn mil_fichas_cambian_y_vuelven_enteras() {
    let (app, r) = preparar(false).await;
    let ids = llenar(&app, &r, 1000).await;
    let antes = foto(&app).await;
    let cambio = json!({"poner": "Revisión 2026, común", "quitar": "tema3", "anio": "en prensa", "revista": "Una sola", "clase": "report", "lectura": "leido"});
    let t = Instant::now();
    let (e, v) = haz(&r, "/vista", json!({"ids": ids, "cambio": cambio})).await;
    let de_vista = t.elapsed();
    assert_eq!((e, v["cambian"].as_array().unwrap().len(), v["iguales"].as_i64()), (200, 1000, Some(0)));
    assert_eq!(foto(&app).await, antes, "la vista previa no toca nada");
    let t = Instant::now();
    let (e, x) = haz(&r, "", json!({"ids": ids, "cambio": cambio, "huella": v["huella"]})).await;
    let de_cambio = t.elapsed();
    assert_eq!((e, x["cambiadas"].as_i64()), (200, Some(1000)));
    for d in docs(&r).await {
        assert_eq!((d["anio"].as_i64(), &d["en_prensa"], d["revista"].as_str(), d["clase"].as_str(), d["lectura"].as_str()), (None, &json!(true), Some("Una sola"), Some("report"), Some("leido")), "{d}");
        let et = d["etiquetas"].as_str().unwrap();
        assert!(et.contains("revisión 2026") && et.contains("común") && !et.contains("tema3"), "{et}");
    }
    // otra sesión: solo queda lo que hay guardado
    let l = pedir(&r, "GET", "/api/documentos/varios", None, None).await.json();
    let (id, l) = (l["cambios"][0]["id"].as_i64().unwrap(), l["cambios"][0].clone());
    assert_eq!((l["fichas"].as_i64(), l["quedan"].as_i64(), &l["deshecho"], &l["que"]["revista"]), (Some(1000), Some(1000), &Value::Null, &json!("Una sola")));
    let t = Instant::now();
    let (e, x) = haz(&r, &format!("/{id}/deshacer"), json!({})).await;
    let de_vuelta = t.elapsed();
    assert_eq!((e, &x["devueltas"], &x["quedan"], &x["borradas"]), (200, &json!(1000), &json!([]), &json!(0)));
    assert_eq!(foto(&app).await, antes, "cada columna de cada ficha, como estaba");
    println!("1000 fichas: vista {de_vista:?}, cambio {de_cambio:?}, deshacer {de_vuelta:?}");
    assert_eq!(haz(&r, &format!("/{id}/deshacer"), json!({})).await.0, 400, "dos veces no");
    assert!(de_cambio.as_secs() < 20 && de_vuelta.as_secs() < 20);
}

/// Lo que se cambió después de cambiar varias no se pisa sin decirlo.
#[tokio::test]
async fn deshacer_respeta_lo_que_vino_despues() {
    let (app, r) = preparar(false).await;
    let ids = llenar(&app, &r, 12).await;
    let antes = foto(&app).await;
    let (_, x) = haz(&r, "", json!({"ids": ids, "cambio": {"poner": "nueva", "revista": "Otra", "anio": "2001"}})).await;
    let lote = x["id"].as_i64().unwrap();
    let pon = |id: i64, v: Value| { let r = r.clone(); async move { assert_eq!(pedir(&r, "PUT", &format!("/api/documentos/{id}"), Some(v), None).await.estado, 200); } };
    let de = |id: i64| { let r = r.clone(); async move { pedir(&r, "GET", &format!("/api/documentos/{id}"), None, None).await.json()["documento"].clone() } };
    let etiquetas = de(ids[1]).await["etiquetas"].as_str().unwrap().to_string();
    pon(ids[0], json!({"revista": "La buena"})).await;
    pon(ids[1], json!({"etiquetas": format!("{etiquetas}, mía")})).await;
    assert_eq!(pedir(&r, "DELETE", &format!("/api/documentos/{}", ids[2]), None, None).await.estado, 200);
    let (_, x) = haz(&r, &format!("/{lote}/deshacer"), json!({})).await;
    assert_eq!((&x["devueltas"], x["quedan"].as_array().unwrap().len(), &x["borradas"]), (&json!(10), 1, &json!(1)), "{x}");
    assert_eq!((x["quedan"][0]["id"].as_i64(), &x["quedan"][0]["dice"]), (Some(ids[0]), &json!({"revista": "La buena"})));
    // la que alguien corrigió conserva su revista, y recupera su año; la etiqueta de después sigue, y la del cambio no
    let (a, b) = (de(ids[0]).await, de(ids[1]).await);
    assert!(a["revista"] == "La buena" && a["anio"] != 2001 && !a["etiquetas"].as_str().unwrap().contains("nueva"), "{a}");
    assert!(b["etiquetas"].as_str().unwrap().contains("mía") && !b["etiquetas"].as_str().unwrap().contains("nueva"), "{b}");
    // y si se quiere, también vuelve esa
    let (_, x) = haz(&r, &format!("/{lote}/deshacer"), json!({"todas": true})).await;
    assert_eq!((&x["devueltas"], &x["quedan"]), (&json!(1), &json!([])));
    assert_ne!(de(ids[0]).await["revista"], "La buena");
    // las que nadie tocó, exactamente como estaban
    let (hoy, tocadas) = (foto(&app).await, [ids[0], ids[1], ids[2]].map(|i| format!("Integer({i})|")));
    let sin = |v: &[String]| v.iter().filter(|f| !tocadas.iter().any(|t| f.starts_with(t))).cloned().collect::<Vec<_>>();
    assert_eq!((sin(&hoy).len(), sin(&hoy)), (9, sin(&antes)));
}

#[tokio::test]
async fn lo_que_no_vale_no_cambia_nada() {
    let (app, r) = preparar(false).await;
    let ids = llenar(&app, &r, 5).await;
    let antes = foto(&app).await;
    for (cambio, dice) in [
        (json!({}), "Elige qué"), (json!({"anio": "pronto"}), "en prensa"), (json!({"anio": "0"}), "cifras"), (json!({"clase": "poema"}), "no válido"), (json!({"lectura": "a medias"}), "no válido"),
        (json!({"poner": "a, b", "quitar": "B"}), "«b»"), (json!({"titulo": "Todas igual"}), "titulo"),
    ] {
        let (e, x) = haz(&r, "", json!({"ids": ids, "cambio": cambio})).await;
        assert!((400..500).contains(&e) && x.to_string().contains(dice), "{cambio}: {e} {x}");
    }
    assert_eq!(haz(&r, "", json!({"ids": [9999], "cambio": {"anio": "2000"}})).await.0, 400);
    // cambió después de verla: no se aplica a ninguna
    let cambio = json!({"revista": "Otra"});
    let (_, v) = haz(&r, "/vista", json!({"ids": ids, "cambio": cambio})).await;
    assert_eq!(foto(&app).await, antes);
    pedir(&r, "PUT", &format!("/api/documentos/{}", ids[0]), Some(json!({"revista": "Mientras tanto"})), None).await;
    assert_eq!(haz(&r, "", json!({"ids": ids, "cambio": cambio, "huella": v["huella"]})).await.0, 409);
    assert!(docs(&r).await.iter().all(|d| d["revista"] != "Otra"));
    // lo que ya estaba así no cuenta, y si no cambia ninguna no queda nada que deshacer
    assert_eq!(haz(&r, "", json!({"ids": ids, "cambio": {"poner": "común"}})).await.1, json!({"id": null, "cambiadas": 0}));
    assert_eq!(pedir(&r, "GET", "/api/documentos/varios", None, None).await.json()["cambios"], json!([]));
    // una entrevista no es una ficha de la bibliografía
    let x = pedir(&r, "POST", "/api/propios", Some(json!({"titulo": "Entrevista", "texto": "Lo que contó en la entrevista, con sus palabras y con calma."})), None).await;
    let propio = pedir(&r, "GET", "/api/documentos?tipo=propio", None, None).await.json()["documentos"][0]["id"].as_i64().unwrap_or_else(|| panic!("{}", x.texto));
    assert_eq!(haz(&r, "/vista", json!({"ids": [propio], "cambio": {"poner": "x"}})).await.0, 400);
}
