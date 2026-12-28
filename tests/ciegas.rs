//! Cribar y valorar a ciegas entre varias personas: nadie ve lo que decidió otra hasta que termina lo suyo o se abren.
#[path = "comun/banco.rs"]
mod banco;
mod comun;
use banco::*;
use comun::Resp;
use serde_json::{json, Value};
use std::path::Path;

struct Mesa {
    b: Banco,
    p: i64,
    /// Dirige; criba primero.
    ana: String,
    /// Solo «Revisión».
    beto: String,
    /// Puede todo menos llevar los ajustes.
    caro: String,
}

impl Mesa {
    async fn nueva() -> Mesa {
        let (b, admin) = Banco::nuevo().await;
        let (id, ana) = b.persona(&admin, "Ana").await;
        let p = b.proyecto(&admin, "Uno", id).await;
        let (_, beto) = b.persona(&admin, "Beto").await;
        let (id_caro, caro) = b.persona(&admin, "Caro").await;
        assert_eq!(b.anadir(&ana, p, "Beto", "revision").await.estado, 200);
        assert_eq!(b.anadir(&ana, p, "Caro", "codireccion").await.estado, 200);
        let todo = json!(["biblioteca", "analizar", "revision", "escribir", "datos", "ia", "exportar", "equipo"]);
        assert_eq!(b.pide("PUT", &format!("/api/equipos/proyectos/{p}/miembros/{id_caro}"), Some(json!({"rol": "codireccion", "permisos": todo})), &ana).await.estado, 200);
        let m = Mesa { b, p, ana, beto, caro };
        m.bien("POST", "revisiones", json!({"nombre": "Propósito", "pregunta": "¿?", "incluir": "adultos", "excluir": ""}), &m.ana).await;
        for (i, t) in ["Purpose and health", "Meaning in dogs", "Loneliness and purpose"].iter().enumerate() {
            m.bien("POST", "referencias", json!({"referencia": {"titulo": t, "autores": "Soler, M.", "anio": 2020 + i}}), &m.ana).await;
        }
        m.bien("POST", "revisiones/1/biblioteca", json!({"ids": []}), &m.ana).await;
        m
    }

    async fn pide(&self, metodo: &str, ruta: &str, v: Value, quien: &str) -> Resp {
        self.b.pide(metodo, &format!("/p/{}/api/{ruta}", self.p), Some(v).filter(|x| !x.is_null()), quien).await
    }

    async fn bien(&self, metodo: &str, ruta: &str, v: Value, quien: &str) -> Value {
        let x = self.pide(metodo, ruta, v, quien).await;
        assert!(x.estado.is_success(), "{metodo} {ruta}: {} {}", x.estado, x.texto);
        x.json()
    }

    async fn primera(&self, reg: i64, fase: &str, decision: &str, razon: &str, quien: &str) -> Resp {
        self.pide("PUT", &format!("registros/{reg}"), json!({"fase": fase, "decision": decision, "razon": razon}), quien).await
    }

    async fn segunda(&self, reg: i64, fase: &str, decision: &str, nombre: &str, quien: &str) -> Resp {
        self.pide("PUT", &format!("registros/{reg}/segundo"), json!({"revisor": nombre, "fase": fase, "decision": decision, "razon": "porque sí"}), quien).await
    }

    async fn ve(&self, quien: &str) -> Vec<String> {
        self.bien("GET", "revisiones/1/registros?vista=todos", Value::Null, quien).await["registros"].as_array().unwrap().iter().map(|r| r["decision_ta"].as_str().unwrap().to_string()).collect()
    }
}

#[tokio::test(flavor = "multi_thread")]
async fn dos_personas_criban_sin_verse_y_despues_acuerdan() {
    let m = Mesa::nueva().await;
    for (i, d) in ["incluir", "excluir", "incluir"].iter().enumerate() {
        assert_eq!(m.primera(i as i64 + 1, "ta", d, "zafiro", &m.ana).await.estado, 200);
    }
    assert_eq!(m.ve(&m.ana).await, ["incluir", "excluir", "incluir"]);
    assert_eq!(m.ve(&m.beto).await, ["?", "?", "?"]);
    let e = m.bien("GET", "revisiones/1", Value::Null, &m.beto).await;
    assert_eq!((e["ciego"]["cribado"].as_bool(), e["ciego"]["tapadas_ta"].as_i64(), e["ciego"]["ve_ta"].as_bool()), (Some(true), Some(3), Some(false)));
    // las cuentas de todos, miradas entre una decisión y la siguiente, dirían cuál fue: cada quien ve las suyas
    let p = |v: &Value| [&v["identificados"], &v["excluidos_ta"], &v["a_texto_completo"], &v["pendientes_ta"], &v["sin_decidir_ta"], &v["sin_decidir_ft"], &v["incluidos"]].map(|x| x.as_i64().unwrap());
    assert_eq!((p(&e["prisma"]), e["prisma"]["solo_mios"] == true), ([3, 0, 0, 3, 0, 0, 0], true));
    let suyas = m.bien("GET", "revisiones/1", Value::Null, &m.ana).await;
    assert_eq!((p(&suyas["prisma"]), suyas["prisma"]["solo_mios"] == true), ([3, 1, 2, 0, 0, 2, 0], false));
    assert!(m.pide("GET", "revisiones/1/prisma.svg", Value::Null, &m.beto).await.texto.contains("solo cuenta las decisiones"));
    // que se pueda o no pasar a texto completo tampoco lo dice
    for i in [1, 2] {
        let x = m.primera(i, "ft", "excluir", "otra", &m.beto).await;
        assert!(x.estado == 400 && x.texto.contains("Termina antes"), "{i}: {}", x.texto);
    }
    // ni acuerda, ni se lleva lo incluido, ni mira lo que le queda a otra persona
    assert_eq!(m.pide("PUT", "registros/1/pactado", json!({"fase": "ta", "decision": "excluir"}), &m.beto).await.estado, 409);
    for ruta in ["revisiones/1/csv", "revisiones/1/incluidos"] {
        let x = m.pide("GET", ruta, Value::Null, &m.caro).await;
        assert!(x.estado == 409 && x.texto.contains("a ciegas"), "{ruta}: {}", x.texto);
    }
    assert_eq!(m.pide("POST", "revisiones/1/a-biblioteca?fase=ta", Value::Null, &m.caro).await.estado, 409);
    assert_eq!(m.pide("POST", "paquete", json!({"partes": ["literatura"], "identifican": false, "idioma": "es"}), &m.caro).await.estado, 409);
    assert_eq!(m.pide("GET", "revisiones/1/segundo?revisor=Beto&fase=ta", Value::Null, &m.caro).await.estado, 403);
    // Ana no puede ser también la segunda, ni Beto decidir a texto completo antes de tiempo
    assert_eq!(m.segunda(1, "ta", "excluir", "Ana", &m.ana).await.estado, 400);
    assert_eq!(m.segunda(1, "ft", "excluir", "Beto", &m.beto).await.estado, 400);
    // Beto criba; se corrige mientras no ha visto nada
    for (i, d) in [(1, "excluir"), (1, "incluir")] {
        assert_eq!(m.segunda(i, "ta", d, "Beto", &m.beto).await.estado, 200);
    }
    // las dos personas a la vez: Ana se adelantó con el 2 y Beto lo decide desde su lista. No pasa por encima: es la segunda opinión
    for d in ["excluir", "", "incluir"] {
        let x = m.primera(2, "ta", d, "", &m.beto).await;
        assert!(x.estado == 200 && x.json()["segunda"] == true, "{}", x.texto);
    }
    assert_eq!(m.ve(&m.ana).await[1], "excluir");
    assert_eq!(m.ve(&m.beto).await, ["?", "?", "?"]);
    let mio = m.bien("GET", "revisiones/1", Value::Null, &m.beto).await;
    assert_eq!(p(&mio["prisma"]), [3, 0, 2, 1, 0, 0, 0], "lo que lleva Beto");
    // en la biblioteca se vería lo que incluyó Ana: se pregunta antes
    let x = m.bien("POST", "revisiones/1/a-biblioteca?fase=ta", Value::Null, &m.ana).await;
    assert_eq!(x, json!({"faltan": ["Beto"]}));
    assert_eq!(m.bien("GET", "revisiones/1/segundo?revisor=Beto&fase=ta", Value::Null, &m.beto).await["registros"].as_array().unwrap().len(), 1);
    assert_eq!(m.bien("GET", "revisiones/1/acuerdo?revisor=Beto&fase=ta", Value::Null, &m.beto).await["ambas"], 0.0, "aún no toca comparar");
    assert_eq!(m.segunda(3, "ta", "incluir", "Beto", &m.beto).await.estado, 200);
    // terminó: ve, compara y acuerda, pero ya no cambia lo suyo a solas
    assert_eq!(m.ve(&m.beto).await, ["incluir", "excluir", "incluir"]);
    let a = m.bien("GET", "revisiones/1/acuerdo?revisor=Beto&fase=ta", Value::Null, &m.beto).await;
    assert_eq!((a["ambas"].as_f64(), a["desacuerdos"].as_array().unwrap().len()), (Some(3.0), 1));
    let x = m.segunda(2, "ta", "excluir", "Beto", &m.beto).await;
    assert!(x.estado == 400 && x.texto.contains("se acuerda"), "{}", x.texto);
    assert_eq!(m.primera(2, "ta", "incluir", "", &m.ana).await.estado, 400);
    assert_eq!(m.pide("DELETE", "revisiones/1/revisores?revisor=Beto", Value::Null, &m.beto).await.estado, 400);
    // ni con las decisiones abiertas decide nadie por encima de otra persona
    assert_eq!(m.primera(1, "ta", "excluir", "", &m.caro).await.json()["segunda"], true);
    m.bien("DELETE", "revisiones/1/revisores?revisor=Caro", Value::Null, &m.caro).await;
    m.bien("PUT", "registros/2/pactado", json!({"fase": "ta", "decision": "incluir"}), &m.beto).await;
    assert_eq!(m.ve(&m.ana).await, ["incluir"; 3]);
    // Caro no cribó: sigue sin ver nada hasta que quien lleva los ajustes lo abre
    assert_eq!(m.ve(&m.caro).await, ["?", "?", "?"]);
    let abrir = json!({"que": "cribado", "a_ciegas": false});
    assert_eq!(m.pide("PUT", "revisiones/1/ciegas", abrir.clone(), &m.caro).await.estado, 403);
    m.bien("PUT", "revisiones/1/ciegas", abrir, &m.ana).await;
    assert_eq!(m.ve(&m.caro).await, ["incluir"; 3]);
    assert_eq!(m.pide("GET", "revisiones/1/csv", Value::Null, &m.caro).await.estado, 200);
    assert_eq!(m.primera(1, "ta", "excluir", "", &m.caro).await.estado, 409, "abiertas, tampoco se pasa por encima");
}

/// Quien criba sin nadie más no tiene que esperar a nadie; y dos personas se pueden repartir los registros.
#[tokio::test(flavor = "multi_thread")]
async fn en_solitario_o_repartidos_no_estorba() {
    let m = Mesa::nueva().await;
    assert_eq!(m.primera(1, "ta", "incluir", "", &m.caro).await.estado, 200);
    assert_eq!(m.pide("GET", "revisiones/1/csv", Value::Null, &m.caro).await.estado, 200);
    assert_eq!(m.pide("POST", "revisiones/1/a-biblioteca?fase=ta", Value::Null, &m.caro).await.estado, 200);
    assert_eq!(m.primera(2, "ta", "excluir", "", &m.beto).await.estado, 200);
    assert_eq!(m.primera(3, "ta", "incluir", "", &m.beto).await.estado, 200);
    assert_eq!(m.pide("GET", "revisiones/1/csv", Value::Null, &m.caro).await.estado, 409, "ahora hay algo de Beto");
    let quedan = |v: Value| v["registros"].as_array().unwrap().iter().map(|r| r["id"].as_i64().unwrap()).collect::<Vec<_>>();
    assert_eq!(quedan(m.bien("GET", "revisiones/1/segundo?revisor=Caro&fase=ta", Value::Null, &m.caro).await), [2, 3], "lo suyo no se le pide otra vez");
    assert_eq!(quedan(m.bien("GET", "revisiones/1/segundo?revisor=Beto&fase=ta", Value::Null, &m.beto).await), [1]);
    assert_eq!(m.segunda(1, "ta", "incluir", "Beto", &m.beto).await.estado, 200);
    assert_eq!(m.ve(&m.beto).await, ["incluir", "excluir", "incluir"]);
    assert_eq!(m.ve(&m.caro).await, ["incluir", "?", "?"]);
}

#[tokio::test(flavor = "multi_thread")]
async fn el_riesgo_de_sesgo_tambien_va_a_ciegas() {
    let m = Mesa::nueva().await;
    for i in 1..=3 {
        assert_eq!(m.primera(i, "ta", "incluir", "", &m.ana).await.estado, 200);
        assert_eq!(m.primera(i, "ft", "incluir", "", &m.ana).await.estado, 200);
    }
    m.bien("PUT", "revisiones/1/ciegas", json!({"que": "cribado", "a_ciegas": false}), &m.ana).await;
    m.bien("PUT", "revisiones/1/sesgo", json!({"instrumento": "rob2"}), &m.ana).await;
    let j = |x: &str, r: &str| json!({"juicio": x, "razon": r, "cita": "", "pagina": null, "respuestas": []});
    m.bien("PUT", "registros/1/sesgo/0", j("alto", "sin cegar"), &m.ana).await;
    let primero = |v: Value| v["estudios"][0]["juicios"][0].clone();
    assert_eq!(m.bien("PUT", "revisiones/1/sesgo", json!({"instrumento": "rob2"}), &m.beto).await, json!({"ok": true}), "al escribir no se enseña nada");
    let visto = primero(m.bien("GET", "revisiones/1/sesgo", Value::Null, &m.beto).await);
    assert_eq!((visto["juicio"].as_str(), visto["razon"].as_str()), (Some("?"), Some("")));
    assert_eq!(m.pide("PUT", "registros/1/sesgo/0", j("bajo", ""), &m.beto).await.estado, 409);
    assert_eq!(m.pide("PUT", "registros/1/sesgo/0/pactado", j("bajo", ""), &m.beto).await.estado, 409);
    assert_eq!(m.pide("GET", "revisiones/1/sesgo/figura?formato=csv", Value::Null, &m.caro).await.estado, 409);
    m.bien("PUT", "registros/1/sesgo/0?revisor=Beto", j("bajo", ""), &m.beto).await;
    assert_eq!(primero(m.bien("GET", "revisiones/1/sesgo", Value::Null, &m.beto).await)["juicio"], "alto");
    let a = m.bien("GET", "revisiones/1/sesgo/acuerdo?revisor=Beto", Value::Null, &m.beto).await;
    assert_eq!((a["ambas"].as_i64(), a["desacuerdos"].as_array().unwrap().len()), (Some(1), 1));
    // la razón se puede corregir; el juicio ya no
    assert_eq!(m.pide("PUT", "registros/1/sesgo/0?revisor=Beto", j("bajo", "sobres cerrados"), &m.beto).await.estado, 200);
    assert_eq!(m.pide("PUT", "registros/1/sesgo/0?revisor=Beto", j("alto", ""), &m.beto).await.estado, 400);
    m.bien("PUT", "registros/1/sesgo/0/pactado", j("alto", "sin cegar"), &m.beto).await;
}

/// En una revisión abierta cada persona ve lo de la otra desde el principio: lo ya comparado se acuerda, no se cambia a solas.
#[tokio::test(flavor = "multi_thread")]
async fn en_una_revision_abierta_la_kappa_tampoco_se_arregla() {
    let m = Mesa::nueva().await;
    for que in ["cribado", "sesgo"] {
        m.bien("PUT", "revisiones/1/ciegas", json!({"que": que, "a_ciegas": false}), &m.ana).await;
    }
    assert_eq!(m.primera(1, "ta", "incluir", "", &m.ana).await.estado, 200);
    assert_eq!(m.primera(1, "ta", "excluir", "", &m.ana).await.estado, 200, "sin nadie más, se corrige");
    assert_eq!(m.segunda(1, "ta", "incluir", "Beto", &m.beto).await.estado, 200);
    for x in [m.primera(1, "ta", "incluir", "", &m.ana).await, m.segunda(1, "ta", "excluir", "Beto", &m.beto).await] {
        assert!(x.estado == 400 && x.texto.contains("se acuerda"), "{} {}", x.estado, x.texto);
    }
    m.bien("PUT", "registros/1/pactado", json!({"fase": "ta", "decision": "incluir", "como": "consenso"}), &m.beto).await;
    // el riesgo de sesgo, igual
    assert_eq!(m.primera(1, "ft", "incluir", "", &m.ana).await.estado, 200);
    m.bien("PUT", "revisiones/1/sesgo", json!({"instrumento": "rob2"}), &m.ana).await;
    let j = |x: &str, r: &str| json!({"juicio": x, "razon": r});
    m.bien("PUT", "registros/1/sesgo/0", j("dudas", ""), &m.ana).await;
    m.bien("PUT", "registros/1/sesgo/0", j("alto", ""), &m.ana).await;
    m.bien("PUT", "registros/1/sesgo/0?revisor=Beto", j("bajo", ""), &m.beto).await;
    assert_eq!(m.pide("PUT", "registros/1/sesgo/0", j("bajo", ""), &m.ana).await.estado, 400);
    assert_eq!(m.pide("PUT", "registros/1/sesgo/0?revisor=Beto", j("alto", ""), &m.beto).await.estado, 400);
    m.bien("PUT", "registros/1/sesgo/0", j("alto", "sin cegar"), &m.ana).await;
    // firma quien ha entrado, diga lo que diga la petición
    m.bien("PUT", "registros/1/sesgo/0/pactado", json!({"juicio": "alto", "como": "una", "quien": "Caro"}), &m.beto).await;
    let a = m.bien("GET", "revisiones/1/sesgo/acuerdo?revisor=Beto", Value::Null, &m.beto).await;
    assert_eq!((a["iguales"].as_i64(), a["desacuerdos"][0]["como"].as_str(), a["desacuerdos"][0]["quien"].as_str()), (Some(0), Some("una"), Some("Beto")));
}

/// Alguien que puede todo menos llevar los ajustes recorre cada ruta de lectura: ninguna le dice qué decidió Ana.
#[tokio::test(flavor = "multi_thread")]
async fn ninguna_ruta_ensena_lo_que_decidio_otra_persona() {
    let m = Mesa::nueva().await;
    for (i, d, z) in [(1, "incluir", ""), (2, "excluir", "zafiro-ta"), (3, "incluir", "")] {
        assert_eq!(m.primera(i, "ta", d, z, &m.ana).await.estado, 200);
    }
    assert_eq!(m.primera(3, "ft", "excluir", "zafiro-ft", &m.ana).await.estado, 200);
    assert_eq!(m.primera(1, "ft", "incluir", "", &m.ana).await.estado, 200);
    m.bien("PUT", "revisiones/1/sesgo", json!({"instrumento": "rob2"}), &m.ana).await;
    m.bien("PUT", "registros/1/sesgo/0", json!({"juicio": "alto", "razon": "zafiro-sesgo", "cita": "zafiro", "pagina": 2, "respuestas": []}), &m.ana).await;
    m.bien("POST", "revisiones/1/elegibilidad", Value::Null, &m.ana).await;
    let dice = |t: &str| t.contains("zafiro-") || ["\"decision_ta\":\"incluir\"", "\"decision_ta\":\"excluir\"", "\"decision_ft\":\"incluir\"", "\"decision_ft\":\"excluir\"", "\"juicio\":\"alto\"", "Elegibilidad:"].iter().any(|x| t.contains(x));
    let (mut n, mut ana, mut malas) = (0, 0, vec![]);
    for ruta in comun::rutas_de_lectura() {
        let r = ruta.trim_start_matches("/api/").replace("{id}", "1").replace("{nombre}", "x").replace("{cual}", "temas").replace("{clase}", "protocolo").replace("{clave}", "x").replace("{n}", "1").replace("{dominio}", "0");
        if (r.starts_with("literatura") && !r.contains("estrategias")) || r.contains("pdfs-abiertos") || r.starts_with("fuentes") {
            continue; // salen a internet
        }
        for q in ["", "?vista=todos", "?vista=incluidos_ta", "?vista=excluidos_ft", "?vista=pendientes_ta&orden=parecido", "?revisor=Ana&fase=ta", "?revisor=Caro&fase=ft", "?formato=csv", "?formato=md"] {
            n += 1;
            ana += dice(&m.pide("GET", &format!("{r}{q}"), Value::Null, &m.ana).await.texto) as usize;
            let x = m.pide("GET", &format!("{r}{q}"), Value::Null, &m.caro).await;
            let t = x.texto;
            if dice(&t) || x.estado == 500 {
                malas.push(format!("{r}{q}: {} {}", x.estado, t.chars().take(300).collect::<String>()));
            }
        }
    }
    assert!(n > 500 && ana > 15, "la prueba no mira nada: {n} {ana}");
    assert!(malas.is_empty(), "{} rutas enseñan algo:\n{}", malas.len(), malas.join("\n"));
    assert!(Path::new(&m.b.raiz).exists());
}

/// Dos personas sacan los mismos datos de una matriz: quien se apunta de segunda no ve lo de la primera, por ningún camino, hasta
/// que ha sacado lo mismo de ese estudio; y desde ahí nadie lo cambia sin que conste.
#[tokio::test(flavor = "multi_thread")]
async fn dos_personas_extraen_sin_verse() {
    let m = Mesa::nueva().await;
    let subidos = comun::subir_como(&m.b.r, &format!("{BASE}/p/{}/api/subir", m.p), &[("a.md", comun::DOC1), ("b.md", comun::DOC2)], &m.ana).await;
    assert_eq!(subidos.estado, 200, "{}", subidos.texto);
    let docs: Vec<i64> = m.bien("GET", "documentos?tipo=texto", Value::Null, &m.ana).await["documentos"].as_array().unwrap().iter().map(|d| d["id"].as_i64().unwrap()).collect();
    assert_eq!(docs.len(), 2);
    let x = m.bien("POST", "matrices", json!({"nombre": "Datos", "columnas": [{"id": "n", "nombre": "Muestra", "pregunta": "¿Cuántos?"}, {"id": "pais", "nombre": "País", "pregunta": "¿Dónde?"}], "documentos": docs}), &m.ana).await;
    let (ruta, n, pais) = (format!("matrices/{}", x["id"]), x["columnas"][0]["id"].clone(), x["columnas"][1]["id"].clone());
    let (n, pais) = (&n, &pais);
    let (celda, segundo, acuerdo) = (format!("{ruta}/celda"), format!("{ruta}/segundo"), format!("{ruta}/acuerdo?revisor=Caro"));
    let dato = |doc: i64, col: &Value, valor: &str| json!({"documento": doc, "columna": col, "valor": valor, "cita": "zafiro"});
    let suyo = |doc: i64, col: &Value, valor: &str| json!({"documento": doc, "columna": col, "valor": valor, "cita": "topacio"});
    for (doc, a, b) in [(docs[0], "80", "Uruguay"), (docs[1], "120", "Chile")] {
        m.bien("PUT", &celda, dato(doc, n, a), &m.ana).await;
        m.bien("PUT", &celda, dato(doc, pais, b), &m.ana).await;
    }
    let ve = |quien: String| {
        let (m, ruta) = (&m, ruta.clone());
        async move { m.bien("GET", &ruta, Value::Null, &quien).await }
    };
    assert!(ve(m.caro.clone()).await.to_string().contains("zafiro"), "sin apuntarse, se ve como siempre");
    // «Revisión» no da permiso para sacar datos; con él, nadie se apunta con el nombre de otra persona
    assert_eq!(m.pide("POST", &segundo, json!({}), &m.beto).await.estado, 403);
    let f = m.bien("POST", &segundo, json!({"revisor": "Ana"}), &m.caro).await;
    assert_eq!((f["segunda"].as_str(), f["total"].as_i64(), f.to_string().contains("zafiro")), (Some("Caro"), Some(4), false), "{f}");
    assert_eq!(m.bien("GET", &format!("{ruta}/segundas"), Value::Null, &m.ana).await["personas"][0]["habia"], 4, "consta que ya había datos a la vista");
    let tapa = |v: &Value| !["zafiro", "Uruguay", "\"80\"", "120"].iter().any(|x| v.to_string().contains(x));
    let vista = ve(m.caro.clone()).await;
    assert!(tapa(&vista) && vista.to_string().contains("tapada"), "{vista}");
    // ni al escribir, ni sacando archivos, ni por la IA, ni por el metaanálisis
    for (metodo, r, v) in [("PUT", ruta.clone(), json!({"nombre": "Datos 2"})), ("POST", format!("{ruta}/documentos"), json!({"documentos": docs}))] {
        let x = m.bien(metodo, &r, v, &m.caro).await;
        assert!(tapa(&x), "{r}: {x}");
    }
    for (metodo, r, v) in [
        ("GET", format!("{ruta}/exportar?formato=csv"), Value::Null),
        ("POST", format!("{ruta}/sintesis"), json!({})),
        ("POST", format!("{ruta}/contradicciones"), json!({})),
        ("POST", "metaanalisis".into(), json!({"nombre": "M", "medida": "r", "matriz": x["id"]})),
        ("PUT", celda.clone(), dato(docs[0], n, "99")),
        ("DELETE", celda.clone(), dato(docs[0], n, "")),
        ("PUT", format!("{ruta}/pactado"), json!({"documento": docs[0], "columna": n, "valor": "80", "como": "consenso"})),
        ("POST", "paquete".into(), json!({"partes": ["literatura"]})),
    ] {
        let x = m.pide(metodo, &r, v, &m.caro).await;
        assert!(x.estado.is_client_error() && tapa(&json!(x.texto)), "{metodo} {r}: {} {}", x.estado, x.texto);
    }
    assert_eq!(m.bien("GET", &acuerdo, Value::Null, &m.caro).await["comparadas"], 0);
    // con un estudio terminado ve ese, y solo ese
    let f = m.bien("PUT", &segundo, suyo(docs[0], n, "82"), &m.caro).await;
    assert!(tapa(&f) && tapa(&ve(m.caro.clone()).await), "le falta el país");
    m.bien("PUT", &segundo, suyo(docs[0], pais, "Uruguay"), &m.caro).await;
    let vista = ve(m.caro.clone()).await.to_string();
    assert!(vista.contains("\"80\"") && !vista.contains("120"), "{vista}");
    // desde ahí su dato no cambia a solas; y si la primera cambia el suyo, el acuerdo se sigue calculando con lo que sacó
    assert_eq!(m.pide("PUT", &segundo, suyo(docs[0], n, "80"), &m.caro).await.estado, 400);
    m.bien("PUT", &celda, dato(docs[0], n, "82"), &m.ana).await;
    let a = m.bien("GET", &acuerdo, Value::Null, &m.ana).await;
    assert_eq!((a["comparadas"].as_i64(), a["iguales"].as_i64(), a["datos"][0]["primera"]["valor"].as_str(), a["datos"][0]["acordado"]["como"].as_str(), a["datos"][0]["acordado"]["quien"].as_str()), (Some(2), Some(1), Some("80"), Some("una"), Some("Ana")), "{a}");
    // lo acuerda quien lo ve, con su nombre
    m.bien("PUT", &format!("{ruta}/pactado"), json!({"documento": docs[0], "columna": n, "valor": "82", "como": "consenso", "quien": "Otra", "razon": "tabla 1"}), &m.caro).await;
    let a = m.bien("GET", &acuerdo, Value::Null, &m.ana).await;
    assert_eq!((a["datos"][1]["acordado"]["quien"].as_str().or(a["datos"][0]["acordado"]["quien"].as_str()), a["resueltos"]["consenso"].as_i64()), (Some("Caro"), Some(1)), "{a}");
    // la primera ve cada dato en cuanto lo saca la segunda: si entonces cambia el suyo, cuenta el que tenía
    m.bien("PUT", &segundo, suyo(docs[1], n, "118"), &m.caro).await;
    m.bien("PUT", &celda, dato(docs[1], n, "118"), &m.ana).await;
    m.bien("PUT", &segundo, suyo(docs[1], pais, ""), &m.caro).await;
    let a = m.bien("GET", &acuerdo, Value::Null, &m.ana).await;
    assert!(a["datos"].as_array().unwrap().iter().any(|x| x["segunda"]["valor"] == "118" && x["primera"]["valor"] == "120"), "{a}");
    let x = m.pide("GET", &format!("{ruta}/exportar?formato=csv"), Value::Null, &m.caro).await;
    assert!(x.estado == 200 && x.texto.contains("zafiro"));
    let p = m.pide("POST", "paquete", json!({"partes": ["literatura"]}), &m.ana).await;
    assert!(p.estado == 200, "{}", p.texto);
    // lo que extrajo otra persona no lo quita cualquiera; quien lo deja no vuelve a empezar a ciegas
    assert_eq!(m.pide("DELETE", &format!("{segundo}?revisor=Ana"), Value::Null, &m.caro).await.estado, 403);
    m.bien("DELETE", &format!("{segundo}?revisor=Caro"), Value::Null, &m.caro).await;
    assert!(m.pide("POST", &segundo, json!({}), &m.caro).await.texto.contains("ya no sería independiente"));
}

/// La matriz de elegibilidad dice qué artículos incluyó otra persona: ni se lee, ni se cambia, ni se borra antes de terminar.
#[tokio::test(flavor = "multi_thread")]
async fn la_elegibilidad_no_se_toca_a_ciegas() {
    let m = Mesa::nueva().await;
    for (i, d) in [(1, "incluir"), (2, "excluir"), (3, "incluir")] {
        assert_eq!(m.primera(i, "ta", d, "", &m.ana).await.estado, 200);
    }
    let v = m.bien("POST", "revisiones/1/elegibilidad", Value::Null, &m.ana).await;
    let id = m.bien("GET", "matrices", Value::Null, &m.ana).await["matrices"][0]["id"].as_i64().unwrap_or_else(|| panic!("{v}"));
    let mut veces = 0;
    for (me, r, v) in [
        ("POST", format!("matrices/{id}/documentos"), json!({"documentos": []})),
        ("DELETE", format!("matrices/{id}/documentos"), json!({"documentos": []})),
        ("PUT", format!("matrices/{id}"), json!({"nombre": "x"})),
        ("PUT", format!("matrices/{id}/celda"), json!({"documento": 1, "columna": "c0", "confirmar": true})),
        ("POST", format!("matrices/{id}/sintesis"), json!({"documentos": []})),
        ("POST", format!("matrices/{id}/contradicciones"), json!({})),
        ("POST", format!("matrices/{id}/rellenar"), json!({})),
        ("DELETE", format!("matrices/{id}"), json!({})),
    ] {
        let x = m.pide(me, &r, v, &m.caro).await;
        assert!(x.estado == 409 && x.texto.contains("a ciegas") && !x.texto.contains("Purpose"), "{me} {r}: {} {}", x.estado, x.texto);
        veces += 1;
    }
    assert_eq!(veces, 8);
    // quien ya decidió lo mismo la ve y la cambia
    m.bien("PUT", &format!("matrices/{id}"), json!({"nombre": "De Ana"}), &m.ana).await;
    for i in 1..=3 {
        assert_eq!(m.segunda(i, "ta", "incluir", "Caro", &m.caro).await.estado, 200);
    }
    m.bien("PUT", &format!("matrices/{id}"), json!({"nombre": "De Caro"}), &m.caro).await;
}
