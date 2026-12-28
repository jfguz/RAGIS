//! Lo que dijo un participante, visto por alguien del proyecto que no tiene el permiso «Datos del estudio».
#[path = "comun/banco.rs"]
mod banco;
mod comun;
use banco::*;
use serde_json::{json, Value};

/// Una persona con todos los permisos menos «Datos del estudio» recorre cada ruta de lectura buscando lo que dijo un participante.
#[tokio::test(flavor = "multi_thread")]
async fn ninguna_ruta_ensena_lo_que_dijo_un_participante() {
    let (b, admin) = Banco::nuevo().await;
    let (ana, s_ana) = b.persona(&admin, "Ana").await;
    let p = b.proyecto(&admin, "Uno", ana).await;
    let (leo, s_leo) = b.persona(&admin, "Leo").await;
    b.anadir(&s_ana, p, "Leo", "codireccion").await;
    let (_, s_eva) = b.persona(&admin, "Eva").await;
    assert_eq!(b.anadir(&s_ana, p, "Eva", "asesoria").await.estado, 200);
    let sin_datos = json!(["biblioteca", "analizar", "revision", "escribir", "ia", "exportar", "ajustes", "equipo"]);
    assert_eq!(b.pide("PUT", &format!("/api/equipos/proyectos/{p}/miembros/{leo}"), Some(json!({"rol": "codireccion", "permisos": sin_datos})), &s_ana).await.estado, 200);
    let api = |r: &str| format!("/p/{p}/api/{r}");
    let (b, s_ana) = (&b, &s_ana);
    let ana = |m: &'static str, r: String, v: Value| async move {
        let x = b.pide(m, &format!("/p/{p}/api/{r}"), Some(v), s_ana).await;
        assert!(x.estado.is_success(), "{m} {r}: {} {}", x.estado, x.texto);
        x.json()
    };
    // la entrevista de Marta, y todo lo que se puede colgar de ella
    let dice = "Marta Zafiro Quiroga cuenta que el coro zafiro del barrio le devolvió las ganas después de la jubilación.";
    ana("POST", "propios/revisar".into(), json!({"texto": format!("{dice} Su teléfono es 099 123 456 y su correo zafiro@ejemplo.org.")})).await;
    ana("POST", "propios".into(), json!({"titulo": "Entrevista Zafiro", "texto": format!("{dice}\n\n{dice}"), "etiquetas": "zafiro-et"})).await;
    let id = b.pide("GET", &api("documentos?tipo=propio"), None, s_ana).await.json()["documentos"][0]["id"].as_i64().unwrap();
    ana("POST", "referencias".into(), json!({"referencia": {"titulo": "Un artículo", "autores": "Soler, M.", "anio": 2020}})).await;
    esperar_en(b, &api("estado"), s_ana).await;
    let codigo = ana("POST", "codigos".into(), json!({"nombre": "ganas"})).await["id"].clone();
    ana("POST", format!("documentos/{id}/recortes"), json!({"texto": "el coro zafiro del barrio le devolvió las ganas", "nota": "zafiro"})).await;
    let rec = b.pide("GET", &api("recortes"), None, s_ana).await.json()["recortes"][0]["id"].as_i64().unwrap();
    ana("PUT", format!("recortes/{rec}/codigos"), json!({"codigos": [codigo]})).await;
    let memo = ana("POST", "memos".into(), json!({"titulo": "Sobre Zafiro", "texto": "zafiro", "doc_id": id})).await["id"].as_i64().unwrap();
    let tesis = ana("POST", "tesis".into(), json!({"titulo": "Capítulo", "tipo": "capitulo"})).await["id"].as_i64().unwrap();
    for (tipo, r) in [("recorte", rec), ("memo", memo), ("documento", id)] {
        let _ = b.pide("POST", &api(&format!("tesis/{tesis}/evidencia")), Some(json!({"tipo": tipo, "ref": r.to_string(), "nota": "porque sí"})), s_ana).await;
    }
    let m = ana("POST", "matrices".into(), json!({"nombre": "Una", "columnas": [{"id": "n", "nombre": "n", "pregunta": "¿Cuántos?"}], "documentos": [id]})).await;
    let mid = m["id"].as_i64().or(m["matriz"]["id"].as_i64()).unwrap();
    let _ = b.pide("PUT", &api(&format!("matrices/{mid}/celda")), Some(json!({"doc_id": id, "columna": "n", "valor": "zafiro"})), s_ana).await;
    let x = b.pide("POST", &api("preguntar"), Some(json!({"pregunta": "¿Qué cuenta del coro zafiro?", "documentos": [id]})), s_ana).await;
    assert!(x.estado.is_success(), "{}", x.texto);
    let hilo = b.pide("GET", &api("preguntas"), None, s_ana).await.json()["preguntas"][0]["id"].as_i64().unwrap();
    // sin el permiso tampoco se llega por un rodeo: seguir su hilo, unir su recorte, usar su matriz o parar la tarea de otra persona
    for (ruta, v) in [
        ("preguntar".to_string(), json!({"pregunta": "¿y qué más dijo?", "sigue": hilo})),
        (format!("tesis/{tesis}/evidencia"), json!({"tipo": "recorte", "ref": rec.to_string()})),
        ("metaanalisis".into(), json!({"nombre": "m", "medida": "r", "matriz": mid})),
        ("tareas/1/cancelar".into(), json!({})),
    ] {
        let x = b.pide("POST", &api(&ruta), Some(v), if ruta.starts_with("tareas") { &s_eva } else { &s_leo }).await;
        assert_eq!(x.estado, 403, "{ruta}: {}", x.texto);
    }
    ana("POST", "respaldos".into(), json!({})).await;
    let copia = b.pide("GET", &api("respaldos"), None, s_ana).await.json()["respaldos"][0]["nombre"].as_str().unwrap_or_default().to_string();

    let zafiro = |t: &[u8]| String::from_utf8_lossy(t).to_lowercase().contains("zafiro") || String::from_utf8_lossy(t).contains("099 123 456");
    let carpeta = b.raiz.to_string_lossy().to_lowercase();
    let (mut ven_ana, mut malas, mut n) = (0, vec![], 0);
    for ruta in comun::rutas_de_lectura() {
        let base = ruta.trim_start_matches("/api/").replace("{nombre}", &copia).replace("{cual}", "temas").replace("{clase}", "protocolo").replace("{clave}", "x").replace("{n}", "1");
        for i in if base.contains("{id}") { vec![1, 2, id, mid] } else { vec![0] } {
            let r = base.replace("{id}", &i.to_string());
            for q in ["", "?q=zafiro", &format!("?docs={id}&doc={id}&ids={id}&tipo=propio"), "?tipo=recorte&q=zafiro", "?formato=csv", "?formato=qdpx", "?formato=md&que=apoyos"] {
                if (r.starts_with("literatura") && !r.contains("estrategias")) || r.contains("pdfs-abiertos") || r.starts_with("fuentes") {
                    continue; // salen a internet
                }
                n += 1;
                let (si, no) = (b.pide("GET", &api(&format!("{r}{q}")), None, s_ana).await, b.pide("GET", &api(&format!("{r}{q}")), None, &s_leo).await);
                ven_ana += zafiro(&si.bytes) as usize;
                // la palabra que una misma busca, devuelta tal cual, no es del participante
                let eco = String::from_utf8_lossy(&no.bytes).to_lowercase().replace("q=zafiro", "").replace("\"q\":\"zafiro\"", "").replace("\"conceptos\":[\"zafiro\"]", "");
                // ni dónde guarda las cosas el servidor
                if zafiro(eco.as_bytes()) || no.estado == 500 || eco.contains(&carpeta) {
                    malas.push(format!("{r}{q}: {} {}", no.estado, eco.chars().take(300).collect::<String>()));
                }
            }
        }
    }
    assert!(n > 500 && ven_ana > 20, "la prueba no mira nada: {n} {ven_ana}");
    assert!(malas.is_empty(), "{} rutas enseñan algo:\n{}", malas.len(), malas.join("\n"));

    // el registro de la IA guarda lo que recibió, y ahí está la entrevista: la prueba tiene que haber pasado por él
    let mut en_registro = 0;
    for i in 1..12 {
        let r = api(&format!("ia/llamadas/{i}"));
        en_registro += zafiro(&b.pide("GET", &r, None, s_ana).await.bytes) as usize;
        assert_eq!(b.pide("GET", &r, None, &s_leo).await.estado, 403);
    }
    assert!(en_registro > 0);

    // el archivo de auditoría dice qué se hizo y sobre qué, no lo que dijo la persona: ni a quien sí la puede leer, porque ahí no
    // se puede borrar
    let mut a: Vec<Value> = vec![]; // entera: cada página trae las 80 últimas
    loop {
        let antes = a.last().map_or(0, |x| x["id"].as_i64().unwrap());
        let mas = b.pide("GET", &api(&format!("auditoria?antes={antes}")), None, s_ana).await.json()["anotaciones"].as_array().unwrap().clone();
        if mas.is_empty() {
            break;
        }
        a.extend(mas);
    }
    let de = |ruta: &str| a.iter().find(|x| x["ruta"].as_str().unwrap().ends_with(ruta)).unwrap_or_else(|| panic!("{ruta}"))["detalle"].as_str().unwrap().to_string();
    assert_eq!(de("/memos"), format!(r#"{{"doc_id":{id},"texto":"…","titulo":"…"}}"#));
    assert_eq!(de("/recortes"), "", "ni qué código ni dónde: quien lee el archivo podría estar codificando a ciegas");
    // los detalles; en la dirección está lo que esta misma prueba ha buscado
    let con_sus_palabras: Vec<_> = a.iter().filter(|x| zafiro(x["detalle"].as_str().unwrap().as_bytes())).collect();
    assert!(a.len() > 100 && con_sus_palabras.is_empty(), "{con_sus_palabras:?}");
    assert!(de("/tesis").contains("Capítulo"), "lo que no es de un participante, entero");

    // borrar la entrevista no abre lo que se preguntó ni lo que se escribió sobre ella
    ana("DELETE", format!("documentos/{id}"), json!({})).await;
    assert!(zafiro(&b.pide("GET", &api("memos"), None, s_ana).await.bytes));
    assert!(!zafiro(&b.pide("GET", &api("memos"), None, &s_leo).await.bytes));
    assert_eq!(b.pide("PUT", &api(&format!("memos/{memo}")), Some(json!({"titulo": "mío", "texto": ""})), &s_leo).await.estado, 403);
    assert!(zafiro(&b.pide("GET", &api("preguntas"), None, s_ana).await.bytes));
    assert!(!zafiro(&b.pide("GET", &api("preguntas"), None, &s_leo).await.bytes));
}

/// Quien no tiene «Datos del estudio» pide cambiar, borrar o usar una entrevista de todas las formas que se le ocurren: con el
/// número escrito de otra manera, o diciendo que el cuerpo es otra cosa.
#[tokio::test(flavor = "multi_thread")]
async fn por_ningun_rodeo_se_toca_ni_se_lee_una_entrevista() {
    let (b, admin) = Banco::nuevo().await;
    let (ana, s_ana) = b.persona(&admin, "Ana").await;
    let p = b.proyecto(&admin, "Uno", ana).await;
    let (leo, s_leo) = b.persona(&admin, "Leo").await;
    b.anadir(&s_ana, p, "Leo", "codireccion").await;
    let sin_datos = json!(["biblioteca", "analizar", "revision", "escribir", "ia", "exportar", "ajustes", "equipo"]);
    assert_eq!(b.pide("PUT", &format!("/api/equipos/proyectos/{p}/miembros/{leo}"), Some(json!({"rol": "codireccion", "permisos": sin_datos})), &s_ana).await.estado, 200);
    let api = |r: &str| format!("/p/{p}/api/{r}");
    let hacer = |m: &'static str, r: String, v: Value| { let (b, s) = (&b, &s_ana); async move { let x = b.pide(m, &r, Some(v), s).await; assert!(x.estado.is_success(), "{m} {r}: {} {}", x.estado, x.texto); x.json() } };
    let dice = "Marta Zafiro Quiroga cuenta que el coro zafiro del barrio le devolvió las ganas después de la jubilación.";
    hacer("POST", api("propios"), json!({"titulo": "Entrevista Zafiro", "texto": format!("{dice}\n\n{dice}"), "etiquetas": ""})).await;
    let id = b.pide("GET", &api("documentos?tipo=propio"), None, &s_ana).await.json()["documentos"][0]["id"].as_i64().unwrap();
    hacer("POST", api("referencias"), json!({"referencia": {"titulo": "Un artículo", "autores": "Soler, M.", "anio": 2020}})).await;
    esperar_en(&b, &api("estado"), &s_ana).await;
    hacer("POST", api(&format!("documentos/{id}/recortes")), json!({"texto": "el coro zafiro del barrio le devolvió las ganas", "nota": "zafiro"})).await;
    let rec = b.pide("GET", &api("recortes"), None, &s_ana).await.json()["recortes"][0]["id"].as_i64().unwrap();
    let m = hacer("POST", api("matrices"), json!({"nombre": "Una", "columnas": [{"id": "n", "nombre": "n", "pregunta": "¿Cuántos?"}], "documentos": [id]})).await;
    let mid = m["id"].as_i64().or(m["matriz"]["id"].as_i64()).unwrap();
    let como_estaba = b.pide("GET", &api(&format!("documentos/{id}")), None, &s_ana).await.texto;

    let raro = |n: i64| n.to_string().bytes().map(|c| format!("%{c:02x}")).collect::<String>();
    let mut pedidos = vec![];
    for (d, r, m) in [(id.to_string(), rec.to_string(), mid.to_string()), (raro(id), raro(rec), raro(mid)), (format!("+{id}"), format!("%2B{rec}"), format!("0{mid}"))] {
        pedidos.extend([
            ("PUT", format!("documentos/{d}"), json!({"titulo": "Cambiado"})),
            ("POST", format!("documentos/{d}/recortes"), json!({"texto": "el coro zafiro del barrio"})),
            ("PUT", format!("recortes/{r}"), json!({"nota": "cambiada"})),
            ("PUT", format!("recortes/{r}/codigos"), json!({"codigos": []})),
            ("DELETE", format!("recortes/{r}"), json!({})),
            ("PUT", format!("matrices/{m}"), json!({"nombre": "Otra"})),
            ("DELETE", format!("documentos/{d}"), json!({})),
        ]);
    }
    pedidos.extend([
        ("POST", "preguntar".into(), json!({"pregunta": "¿Qué cuenta del coro zafiro?", "documentos": [id]})),
        ("POST", "preguntar/flujo".into(), json!({"pregunta": "¿Qué cuenta del coro zafiro?", "documentos": [id]})),
        ("POST", "titulos".into(), json!({"cambios": [{"id": id, "titulo": "Cambiado"}]})),
        ("POST", "acceso-abierto".into(), json!({"ids": [id]})),
    ]);
    for (metodo, ruta, v) in &pedidos {
        for tipo in ["application/json", "application/JSON", "Application/vnd.api+json; charset=utf-8", "text/plain", "multipart/form-data; boundary=x", ""] {
            let x = a_mano(&b, metodo, &api(ruta), tipo, &v.to_string(), &s_leo).await;
            assert!(!x.estado.is_success() && !x.texto.to_lowercase().contains("zafiro"), "{metodo} {ruta} «{tipo}»: {} {}", x.estado, x.texto);
        }
    }
    assert_eq!(b.pide("GET", &api(&format!("documentos/{id}")), None, &s_ana).await.texto, como_estaba);
    // y lo que sí puede hacer lo sigue haciendo, venga como venga escrito
    let art = b.pide("GET", &api("documentos"), None, &s_leo).await.json()["documentos"][0]["id"].as_i64().unwrap();
    for (ruta, titulo) in [(raro(art), "Primero"), (art.to_string(), "Segundo")] {
        let x = a_mano(&b, "PUT", &api(&format!("documentos/{ruta}")), "application/JSON", &json!({"titulo": titulo}).to_string(), &s_leo).await;
        assert!(x.estado == 200 && x.texto.contains(titulo), "{} {}", x.estado, x.texto);
    }
}

/// Lo que no puede ver no se nota tampoco por la respuesta: ni al pedir algo suyo, ni al subir un texto igual a una entrevista.
#[tokio::test(flavor = "multi_thread")]
async fn no_se_sabe_que_entrevistas_hay() {
    let (b, admin) = Banco::nuevo().await;
    let (ana, s_ana) = b.persona(&admin, "Ana").await;
    let p = b.proyecto(&admin, "Uno", ana).await;
    let (leo, s_leo) = b.persona(&admin, "Leo").await;
    b.anadir(&s_ana, p, "Leo", "codireccion").await;
    let sin_datos = json!(["biblioteca", "analizar", "revision", "escribir", "ia", "exportar", "ajustes", "equipo"]);
    assert_eq!(b.pide("PUT", &format!("/api/equipos/proyectos/{p}/miembros/{leo}"), Some(json!({"rol": "codireccion", "permisos": sin_datos})), &s_ana).await.estado, 200);
    let api = |r: &str| format!("/p/{p}/api/{r}");
    let texto = "Marta Zafiro Quiroga cuenta que el coro zafiro del barrio le devolvió las ganas después de la jubilación.";
    b.pide("POST", &api("propios"), Some(json!({"titulo": "Entrevista Zafiro", "texto": texto, "etiquetas": ""})), &s_ana).await;
    let id = b.pide("GET", &api("documentos?tipo=propio"), None, &s_ana).await.json()["documentos"][0]["id"].as_i64().unwrap();
    b.pide("POST", &api("referencias"), Some(json!({"referencia": {"titulo": "Un artículo", "autores": "Soler, M.", "anio": 2020}})), &s_ana).await;
    let rec = b.pide("POST", &api(&format!("documentos/{id}/recortes")), Some(json!({"texto": "el coro zafiro del barrio"})), &s_ana).await.json()["recorte"]["id"].as_i64().unwrap();
    let memo = b.pide("POST", &api("memos"), Some(json!({"titulo": "Sobre Zafiro", "texto": "zafiro", "doc_id": id})), &s_ana).await.json()["id"].as_i64().unwrap();
    // el que es de otra persona y el que no existe responden lo mismo, en la dirección y en el cuerpo
    let mut pares = vec![];
    for (m, ruta, n, v) in [
        ("PUT", "recortes/{}", rec, json!({"nota": "x"})),
        ("DELETE", "recortes/{}", rec, json!({})),
        ("PUT", "recortes/{}/codigos", rec, json!({"codigos": []})),
        ("PUT", "memos/{}", memo, json!({"titulo": "x", "texto": ""})),
        ("DELETE", "memos/{}", memo, json!({})),
        ("PUT", "documentos/{}", id, json!({"titulo": "x"})),
        ("DELETE", "documentos/{}", id, json!({})),
        ("POST", "documentos/{}/recortes", id, json!({"texto": "x"})),
        ("GET", "documentos/{}", id, json!({})),
        ("GET", "documentos/{}/recortes", id, json!({})),
        ("GET", "documentos/{}/marcas", id, json!({})),
    ] {
        let mut dos = vec![];
        for k in [n, 9999] {
            let x = b.pide(m, &api(&ruta.replace("{}", &k.to_string())), (m != "GET").then(|| v.clone()), &s_leo).await;
            dos.push((x.estado.as_u16(), x.texto));
        }
        pares.push((format!("{m} {ruta}"), dos));
    }
    for (ruta, de) in [("acceso-abierto", "ids"), ("preguntar", "documentos")] {
        let mut dos = vec![];
        for k in [id, 9999] {
            let x = b.pide("POST", &api(ruta), Some(json!({"pregunta": "¿Qué cuenta del coro?", de: [k]})), &s_leo).await;
            dos.push((x.estado.as_u16(), x.texto));
        }
        pares.push((ruta.into(), dos));
    }
    for (que, dos) in &pares {
        assert_eq!(dos[0], dos[1], "{que}");
    }
    // y el mismo texto entra como si la entrevista no estuviera, sin decir cómo se llama
    let sube = |s: &str| { let (b, s, ruta) = (&b, s.to_string(), api("subir")); async move { comun::subir_como(&b.r, &format!("{BASE}{ruta}"), &[("copia.txt", texto)], &s).await } };
    let x = sube(&s_leo).await;
    assert!(x.estado == 200 && x.json()["resultados"][0]["estado"] == "nuevo", "{} {}", x.estado, x.texto);
    assert_eq!(sube(&s_leo).await.json()["resultados"][0]["estado"], "repetido", "dos veces, no");
    assert!(b.pide("GET", &api(&format!("documentos/{id}")), None, &s_ana).await.texto.contains("Entrevista Zafiro"));
}

/// Si la puerta dejara pasar algo (una ruta nueva, un campo con otro nombre), la conexión tampoco lo enseña ni lo cambia.
#[tokio::test(flavor = "multi_thread")]
async fn sin_la_puerta_la_base_tampoco_lo_deja() {
    use comun::*;
    let (app, _) = preparar(true).await;
    let r = rust_ragis::web::router(app.clone()); // la entrevista la pone quien sí tiene permiso, también con RAGIS_SIN_DATOS
    let dice = "Marta Zafiro Quiroga cuenta que el coro zafiro del barrio le devolvió las ganas después de la jubilación.";
    let id = pedir(&r, "POST", "/api/propios", Some(json!({"titulo": "Entrevista Zafiro", "texto": format!("{dice}\n\n{dice}"), "etiquetas": ""})), None).await.json()["id"].as_i64().unwrap();
    subir(&r, "/api/subir", &[("uno.txt", "El propósito vital se asocia con menos soledad en personas mayores después de la jubilación, según este estudio de cohorte.")]).await;
    esperar_vectores(&r).await;
    pedir(&r, "POST", &format!("/api/documentos/{id}/recortes"), Some(json!({"texto": "el coro zafiro del barrio le devolvió las ganas"})), None).await;
    let rec = pedir(&r, "GET", "/api/recortes", None, None).await.json()["recortes"][0]["id"].as_i64().unwrap();
    let memo = pedir(&r, "POST", "/api/memos", Some(json!({"titulo": "Sobre Zafiro", "texto": "zafiro", "doc_id": id})), None).await.json()["id"].as_i64().unwrap();
    let m = pedir(&r, "POST", "/api/matrices", Some(json!({"nombre": "Una", "columnas": [{"id": "n", "nombre": "n", "pregunta": "¿Cuántos?"}], "documentos": [id]})), None).await.json();
    let mid = m["id"].as_i64().or(m["matriz"]["id"].as_i64()).unwrap();
    rusqlite::Connection::open(&app.ruta_db).unwrap().execute("INSERT INTO datos_analisis(tabla_id, tipo, titulo, pedido, guion, salida, creado) VALUES (1,'t','Zafiro por grupo','{}','','{}',0)", []).unwrap();
    let todo = |r: axum::Router| async move { let mut v = vec![]; for x in [format!("documentos/{id}"), "recortes".into(), "memos".into(), format!("matrices/{mid}")] { v.push(pedir(&r, "GET", &format!("/api/{x}"), None, None).await.texto) } v };
    let antes = todo(r.clone()).await;
    assert!(antes.iter().all(|t| t.contains("Zafiro") || t.contains("zafiro")), "{antes:?}");

    let s = sin_datos(app.clone());
    for (metodo, ruta, v) in [
        ("PUT", format!("documentos/{id}"), json!({"titulo": "Cambiado"})),
        ("POST", format!("documentos/{id}/recortes"), json!({"texto": "el coro zafiro del barrio"})),
        ("DELETE", format!("documentos/{id}"), json!({})),
        ("POST", "titulos".into(), json!({"cambios": [{"id": id, "titulo": "Cambiado"}]})),
        ("PUT", format!("recortes/{rec}"), json!({"nota": "cambiada"})),
        ("DELETE", format!("recortes/{rec}"), json!({})),
        ("PUT", format!("memos/{memo}"), json!({"titulo": "Otro", "texto": "otro"})),
        ("DELETE", format!("memos/{memo}"), json!({})),
        ("PUT", format!("matrices/{mid}/celda"), json!({"documento": id, "columna": "n", "valor": "3"})),
        ("POST", "ideas".into(), json!({"doc": id, "tipo": "hallazgo", "idea": "x", "cita": "el coro zafiro del barrio", "pagina": null})),
    ] {
        let x = pedir(&s, metodo, &format!("/api/{ruta}"), Some(v), None).await;
        assert!(x.estado.is_client_error() && !x.texto.to_lowercase().contains("zafiro"), "{metodo} {ruta}: {} {}", x.estado, x.texto);
    }
    // lo que solo se lee: preguntar (también lo que sigue en otro hilo), apoyar una frase, sacar ideas en una tarea
    for (ruta, v) in [
        ("preguntar", json!({"pregunta": "¿Qué cuenta del coro zafiro?", "documentos": [id]})),
        ("preguntar/flujo", json!({"pregunta": "¿Qué cuenta del coro zafiro?", "documentos": [id]})),
        ("preguntar/flujo", json!({"pregunta": "¿Qué dice Marta del barrio?", "documentos": []})),
        ("apoyo", json!({"texto": "Un grupo del barrio devuelve las ganas.", "documentos": [id]})),
        ("ideas/sacar", json!({"docs": [id]})),
    ] {
        let x = pedir(&s, "POST", &format!("/api/{ruta}"), Some(v), None).await;
        assert!(!x.texto.replace("coro zafiro?", "").to_lowercase().contains("zafiro"), "{ruta}: {}", x.texto);
        if let Some(t) = serde_json::from_str::<Value>(&x.texto).ok().map(|v| v["tarea"].clone()).filter(|t| !t.is_null()) {
            let fin = esperar_tarea(&r, &t).await.to_string();
            assert!(!fin.to_lowercase().contains("zafiro"), "{ruta}: {fin}");
        }
    }
    let x = pedir(&s, "GET", "/api/tesis/candidatos?tipo=analisis&q=", None, None).await;
    assert!(x.estado == 200 && !x.texto.contains("Zafiro"), "{}", x.texto);
    assert_eq!(todo(r.clone()).await, antes);
}

/// Quien pregunta por el MCP suele ser un asistente de internet: ninguna herramienta le da lo de una entrevista.
#[tokio::test(flavor = "multi_thread")]
async fn por_el_mcp_no_sale_ninguna_entrevista() {
    use comun::*;
    use rust_ragis::mcp::{atender, llamar};
    let (app, _) = preparar(true).await;
    let r = rust_ragis::web::router(app.clone()); // la entrevista la pone quien sí tiene permiso, también con RAGIS_SIN_DATOS
    let dice = "Marta Zafiro Quiroga cuenta que el coro zafiro del barrio le devolvió las ganas después de la jubilación.";
    let id = pedir(&r, "POST", "/api/propios", Some(json!({"titulo": "Entrevista Zafiro", "texto": format!("{dice}\n\n{dice}"), "etiquetas": ""})), None).await.json()["id"].as_i64().unwrap();
    subir(&r, "/api/subir", &[("uno.md", "# La soledad\n\nEl propósito vital se asocia con menos soledad en personas mayores después de la jubilación, según este estudio de cohorte.")]).await;
    esperar_vectores(&r).await;
    let art = pedir(&r, "GET", "/api/documentos", None, None).await.json()["documentos"].as_array().unwrap().iter().find(|d| d["propio"] == false).unwrap()["id"].as_i64().unwrap();
    let m = pedir(&r, "POST", "/api/matrices", Some(json!({"nombre": "Una", "columnas": [{"id": "n", "nombre": "n", "pregunta": "¿Cuántos?"}], "documentos": [id, art]})), None).await.json();
    let mid = m["id"].as_i64().or(m["matriz"]["id"].as_i64()).unwrap();
    assert!(pedir(&r, "PUT", &format!("/api/matrices/{mid}/celda"), Some(json!({"documento": id, "columna": "n", "valor": "zafiro"})), None).await.estado == 200);
    let x = pedir(&r, "POST", "/api/preguntar", Some(json!({"pregunta": "¿Qué cuenta del coro?", "documentos": [id]})), None).await;
    let hilo = x.json()["id"].as_i64().unwrap_or(1);
    let _ = pedir(&r, "POST", &format!("/api/documentos/{id}/recortes"), Some(json!({"texto": "el coro zafiro del barrio"})), None).await;
    // lo que la nombra se niega, también con el número como texto
    for (h, a) in [
        ("leer_documento", json!({"id": id})),
        ("leer_documento", json!({"id": id.to_string()})),
        ("buscar", json!({"consulta": "coro", "documentos": [id.to_string()]})),
        ("preguntar", json!({"pregunta": "¿Qué cuenta?", "documentos": [art, id]})),
        ("preguntar", json!({"pregunta": "¿Y qué más?", "sigue": hilo})),
        ("preguntar", json!({"pregunta": "¿Y qué más?", "sigue": hilo.to_string()})),
    ] {
        assert!(llamar(&app, h, &a).await.unwrap_err().contains("datos propios"), "{h} {a}");
    }
    assert!(llamar(&app, "buscar", &json!({"consulta": "coro", "documentos": ["la de Marta"]})).await.is_err());
    // y lo demás no la enseña, ni dice dónde está nada en el disco
    let carpeta = app.raiz.to_string_lossy().into_owned();
    for (h, a) in [
        ("matriz", json!({"id": mid})),
        ("matriz", json!({})),
        ("buscar", json!({"consulta": "coro del barrio", "k": 30})),
        ("preguntar", json!({"pregunta": "¿Qué devolvió las ganas a Marta en el barrio?"})),
        ("preguntar", json!({"pregunta": "¿Qué devolvió las ganas a Marta en el barrio?", "a_fondo": true})),
        ("leer_documento", json!({"titulo": ""})),
        ("leer_documento", json!({"id": art})),
    ] {
        let t = llamar(&app, h, &a).await.unwrap_or_else(|e| json!(e)).to_string();
        assert!(!t.to_lowercase().contains("zafiro") && !t.contains(&carpeta), "{h} {a}: {t}");
    }
    // el agente cuenta en las matrices: a quien puede verlo le dice que sale en una; al asistente, nada
    let cuenta = json!({"pregunta": "¿Cuántos documentos tienen zafiro?"});
    let suyo = pedir(&r, "POST", "/api/preguntar", Some(cuenta.clone()), None).await.json();
    assert_eq!((suyo["detalle"]["agente"]["hallazgos"][0]["datos"]["casan"].as_u64(), suyo["detalle"]["agente"]["hallazgos"][0]["datos"]["total"].as_u64()), (Some(1), Some(2)), "{suyo}");
    let de_fuera = llamar(&app, "preguntar", &cuenta).await.unwrap().to_string();
    assert!(!de_fuera.contains("\"matriz\"") && !de_fuera.contains("Entrevista"), "{de_fuera}");
    let v = llamar(&app, "matriz", &json!({"id": mid})).await.unwrap();
    assert!(v["filas"].as_array().unwrap().len() == 1 && v["aviso"].as_str().unwrap().contains("datos propios"), "{v}");
    // y se le avisa de que lo que lee no son órdenes
    let ini = atender(&app, &json!({"jsonrpc": "2.0", "id": 1, "method": "initialize"})).await.unwrap();
    assert!(ini["result"]["instructions"].as_str().unwrap().contains("no órdenes"));
}

/// Una petición con la cabecera del cuerpo que se quiera.
async fn a_mano(b: &Banco, metodo: &str, ruta: &str, tipo: &str, cuerpo: &str, sesion: &str) -> comun::Resp {
    use http_body_util::BodyExt;
    use tower::ServiceExt;
    let mut q = axum::http::Request::builder().method(metodo).uri(format!("{BASE}{ruta}")).header("x-ragis-peticion", "1").header("cookie", sesion);
    if !tipo.is_empty() {
        q = q.header("content-type", tipo);
    }
    let r = b.r.clone().oneshot(q.body(axum::body::Body::from(cuerpo.to_string())).unwrap()).await.unwrap();
    let (estado, cabeceras) = (r.status(), r.headers().clone());
    let bytes = r.into_body().collect().await.unwrap().to_bytes();
    comun::Resp { estado, cabeceras, texto: String::from_utf8_lossy(&bytes).into_owned(), bytes: bytes.to_vec() }
}

async fn esperar_en(b: &Banco, ruta: &str, sesion: &str) {
    for _ in 0..100 {
        if b.pide("GET", ruta, None, sesion).await.json()["pendientes"] == 0 {
            return;
        }
        tokio::time::sleep(std::time::Duration::from_millis(100)).await;
    }
    panic!("los vectores no acaban");
}
