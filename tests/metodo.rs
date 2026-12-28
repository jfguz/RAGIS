//! Lo que pide el método de una revisión: qué se juzga, quién lo decide y con qué criterios, por la API.
mod comun;
use comun::*;
use serde_json::{json, Value};

/// El texto de los archivos de un ZIP cuyo nombre contiene `que`.
fn del_zip(x: &Resp, que: &str) -> String {
    let mut z = zip::ZipArchive::new(std::io::Cursor::new(x.bytes.clone())).unwrap();
    let v: Vec<String> = z.file_names().filter(|n| n.contains(que)).map(String::from).collect();
    v.iter().map(|n| std::io::read_to_string(z.by_name(n).unwrap()).unwrap()).collect()
}

/// Una revisión con `n` registros. Devuelve su número y los de los registros.
async fn revision(r: &axum::Router, n: usize) -> (i64, Vec<i64>) {
    let v = pedir(r, "POST", "/api/revisiones", Some(json!({"id": 0, "creada": 0, "nombre": "Sentido", "pregunta": "¿Protege?", "incluir": "Personas mayores", "excluir": ""})), None).await.json();
    let id = v["revision"]["id"].as_i64().unwrap();
    let ris: String = (0..n).map(|i| format!("TY  - JOUR\nTI  - {} trial of meaning\nAU  - Autor{i}, A.\nPY  - 2020\nER  - \n", ["First", "Second", "Third", "Fourth", "Fifth"][i])).collect();
    subir(r, &format!("/api/revisiones/{id}/archivo"), &[("todo.ris", &ris)]).await;
    let v = pedir(r, "GET", &format!("/api/revisiones/{id}/registros?vista=todos"), None, None).await.json();
    (id, v["registros"].as_array().unwrap().iter().map(|x| x["id"].as_i64().unwrap()).collect())
}

async fn incluir(r: &axum::Router, registros: &[i64]) {
    for reg in registros {
        for fase in ["ta", "ft"] {
            hecho(r, "PUT", &format!("/api/registros/{reg}"), json!({"fase": fase, "decision": "incluir"})).await;
        }
    }
}

async fn hecho(r: &axum::Router, metodo: &str, ruta: &str, datos: Value) -> Value {
    let x = pedir(r, metodo, ruta, Some(datos), None).await;
    assert_eq!(x.estado.as_u16(), 200, "{metodo} {ruta}: {}", x.texto);
    x.json()
}

async fn ver(r: &axum::Router, ruta: &str) -> Value {
    pedir(r, "GET", ruta, None, None).await.json()
}

#[tokio::test(flavor = "multi_thread")]
async fn el_sesgo_es_de_un_resultado_y_de_un_estudio() {
    let (_app, r) = preparar(false).await;
    let (id, reg) = revision(&r, 3).await;
    incluir(&r, &reg).await;
    let tabla = format!("/api/revisiones/{id}/sesgo");
    let figura = |q: &'static str| {
        let r = &r;
        async move { pedir(r, "GET", &format!("/api/revisiones/{id}/sesgo/figura?{q}"), None, None).await.texto }
    };
    // el segundo es otra publicación del primero: una fila menos, y vuelve si se valora aparte
    hecho(&r, "PUT", &format!("/api/registros/{}/estudio", reg[1]), json!({"de": reg[0]})).await;
    hecho(&r, "PUT", &tabla, json!({"instrumento": "rob2"})).await;
    let v = ver(&r, &tabla).await;
    let filas = |v: &Value| v["estudios"].as_array().unwrap().iter().map(|e| e["registro"].as_i64().unwrap()).collect::<Vec<_>>();
    assert_eq!((filas(&v), v["otras"].as_i64(), v["instrumento"]["por_resultado"].as_bool()), (vec![reg[0], reg[2]], Some(1), Some(true)));

    // de qué resultado son los juicios
    assert!(figura("formato=md").await.contains("Falta decir de qué resultado"));
    hecho(&r, "PUT", &tabla, json!({"resultado": "Depresión a los 3 meses"})).await;
    hecho(&r, "PUT", &tabla, json!({"instrumento": "transversal"})).await;
    assert!(!figura("formato=md").await.contains("Falta decir"), "una lista de comprobación no es por resultado");
    hecho(&r, "PUT", &tabla, json!({"instrumento": "rob2"})).await;
    assert!(figura("formato=svg").await.contains("Resultado: Depresión a los 3 meses") && figura("formato=md&idioma=en").await.contains("Outcome assessed: Depresión a los 3 meses."));

    // dudas en dos dominios: se propone «algunas dudas» y se avisa de que juntas pueden ser «alto»; el total lo pone la persona
    let casilla = |d: i64| format!("/api/registros/{}/sesgo/{d}", reg[0]);
    for d in 0..5 {
        hecho(&r, "PUT", &casilla(d), json!({"juicio": if d < 2 { "dudas" } else { "bajo" }})).await;
    }
    let e = ver(&r, &tabla).await["estudios"][0].clone();
    assert_eq!((e["propuesto"].as_str(), e["varias_dudas"].as_bool(), e["global"].is_null()), (Some("dudas"), Some(true), true));
    let md = figura("formato=md").await;
    assert!(md.contains("sin confirmar: Autor0") && md.contains("falta decidir si juntas suman «alto»: Autor0"), "{md}");
    hecho(&r, "PUT", &casilla(-1), json!({"juicio": "alto", "razon": "Juntas restan mucha confianza"})).await;
    let md = figura("formato=md").await;
    assert!(!md.contains("sin confirmar") && !md.contains("falta decidir"), "{md}");

    // lo contestado cuando el dominio 2 tenía tres preguntas se lee en su sitio
    let rob = |q: &'static str| { let r = &r; async move { ver(r, &format!("/api/sesgo/propuesta?instrumento=rob2&{q}")).await["juicio"].clone() } };
    assert_eq!((rob("dominio=1&respuestas=no,si,,,si,").await, rob("dominio=1&respuestas=no,,,,si,").await), (json!("bajo"), json!(null)));
    hecho(&r, "PUT", &casilla(1), json!({"juicio": "bajo", "respuestas": ["no", "si", "", "", "si"]})).await;
    assert_eq!(ver(&r, &tabla).await["estudios"][0]["juicios"][1]["respuestas"], json!(["no", "si", "", "", "si", ""]));

    // valorada aparte, la otra publicación tiene su fila
    hecho(&r, "PUT", &format!("/api/registros/{}/sesgo/0", reg[1]), json!({"juicio": "bajo"})).await;
    assert_eq!(filas(&ver(&r, &tabla).await), reg);
}

#[tokio::test(flavor = "multi_thread")]
async fn la_certeza_no_existe_hasta_que_alguien_la_juzga() {
    let (_app, r) = preparar(false).await;
    let (id, reg) = revision(&r, 3).await;
    incluir(&r, &reg).await;
    pedir(&r, "POST", &format!("/api/revisiones/{id}/a-biblioteca?fase=ft"), None, None).await;
    let tabla = format!("/api/revisiones/{id}/sesgo");
    hecho(&r, "PUT", &tabla, json!({"instrumento": "rob2"})).await;
    for (i, j) in [(0, "bajo"), (1, "bajo"), (2, "alto")] {
        hecho(&r, "PUT", &format!("/api/registros/{}/sesgo/-1", reg[i]), json!({"juicio": j})).await;
    }
    let docs: Vec<i64> = ver(&r, &tabla).await["estudios"].as_array().unwrap().iter().map(|e| e["doc_id"].as_i64().unwrap()).collect();

    // las cifras son las del metaanálisis elegido: el estudio con riesgo alto no está en él
    let estudio = |i: usize, d: f64| json!({"nombre": format!("Autor{i}"), "d": d, "n1": 50, "n2": 60, "doc_id": docs[i]});
    let m = hecho(&r, "POST", "/api/metaanalisis", json!({"nombre": "Depresión", "medida": "smd", "estudios": [estudio(0, 0.4), estudio(1, 0.5)]})).await["id"].as_i64().unwrap();
    let certeza = format!("/api/revisiones/{id}/certeza");
    let p = ver(&r, &format!("{certeza}/pistas?meta={m}")).await;
    assert!(p["pistas"]["sesgo"][0].as_str().unwrap().contains("0 de 2 valorados"), "{p}");
    assert_eq!(p["propuesto"]["participantes"], 220);
    assert!(p["pistas"]["imprecision"].to_string().contains("Son 220 participantes"), "{p}");
    assert!(ver(&r, &format!("{certeza}/pistas")).await["pistas"]["sesgo"][0].as_str().unwrap().contains("1 de 3 valorados"));

    // guardar sin tocar ningún factor no es valorar
    let datos = |ajustes: Value| json!({"resultado": "Depresión", "diseno": "ensayos", "estudios": 2, "participantes": 220, "efecto": "", "meta": m, "ajustes": ajustes});
    let uno = hecho(&r, "POST", &certeza, datos(json!({}))).await["id"].as_i64().unwrap();
    let salida = |f: &'static str| {
        let (r, ruta) = (&r, format!("{certeza}/exportar?formato={f}"));
        async move { pedir(r, "GET", &ruta, None, None).await.texto }
    };
    let x = ver(&r, &certeza).await["resultados"][0].clone();
    assert_eq!((x["certeza"].is_null(), x["nivel"].is_null(), x["faltan"].as_array().unwrap().len()), (true, true, 5));
    let md = salida("md").await;
    assert!(md.contains("Sin valorar") && md.contains("Falta decidir: riesgo de sesgo, inconsistencia") && !md.contains("Alta"), "{md}");
    assert!(salida("csv").await.contains("220,,,,,,,,,,,,0,,0,,0,,Sin valorar"), "{}", salida("csv").await);

    // con los cinco dichos, sí
    let dicho = json!({"sesgo": {"nivel": 0}, "inconsistencia": {"nivel": 0}, "indirecta": {"nivel": 0}, "imprecision": {"nivel": -1, "razon": "Poca gente"}, "publicacion": {"nivel": 0}});
    hecho(&r, "PUT", &format!("/api/certezas/{uno}"), datos(dicho)).await;
    let x = ver(&r, &certeza).await["resultados"][0].clone();
    assert_eq!((x["certeza"].as_str(), x["nivel"].as_i64(), x["faltan"].as_array().unwrap().len()), (Some("moderada"), Some(3), 0));
    let md = salida("md").await;
    assert!(md.contains("⊕⊕⊕◯ Moderada (a)") && !md.contains("Falta decidir"), "{md}");
}

#[tokio::test(flavor = "multi_thread")]
async fn los_criterios_no_cambian_en_silencio() {
    let (_app, r) = preparar(false).await;
    let (id, reg) = revision(&r, 3).await;
    let ruta = format!("/api/revisiones/{id}");
    let datos = |incluir: &str, motivo: &str| json!({"nombre": "Sentido", "pregunta": "¿Protege?", "incluir": incluir, "excluir": "", "motivo": motivo});
    // antes de cribar se corrigen sin más
    hecho(&r, "PUT", &ruta, datos("Mayores de 60", "")).await;
    assert!(ver(&r, &ruta).await["revision"]["criterios_antes"].as_array().unwrap().is_empty());

    hecho(&r, "PUT", &format!("/api/registros/{}", reg[0]), json!({"fase": "ta", "decision": "excluir"})).await;
    let x = pedir(&r, "PUT", &ruta, Some(datos("Mayores de 75", "")), None).await;
    assert!(x.estado.as_u16() == 400 && x.texto.contains("escribe por qué los cambias"), "{}", x.texto);
    assert_eq!(ver(&r, &ruta).await["revision"]["incluir"], "Mayores de 60", "no se ha tocado");
    // cambiar el nombre, o una línea en blanco, no es cambiar los criterios
    let mut otro = datos("Mayores de 60\n", "");
    otro["nombre"] = json!("Sentido y vejez");
    hecho(&r, "PUT", &ruta, otro).await;
    assert!(ver(&r, &ruta).await["revision"]["criterios_antes"].as_array().unwrap().is_empty());

    hecho(&r, "PUT", &ruta, datos("Mayores de 75", "El tribunal pidió la cuarta edad")).await;
    let v = ver(&r, &ruta).await["revision"].clone();
    let a = &v["criterios_antes"][0];
    assert_eq!((v["incluir"].as_str(), a["incluir"].as_str(), a["decididos"].as_i64()), (Some("Mayores de 75"), Some("Mayores de 60"), Some(1)));
    // la decisión que ya había sigue: no la cambia RAGIS
    assert_eq!(ver(&r, &format!("{ruta}/registros?vista=excluidos_ta")).await["registros"][0]["id"].as_i64(), Some(reg[0]));
    let md = pedir(&r, "GET", &format!("{ruta}/busqueda/informe?formato=md"), None, None).await.texto;
    let (ahora, antes) = md.split_once("Hasta el").unwrap();
    assert!(ahora.contains("- Mayores de 75") && antes.contains("- Mayores de 60") && antes.contains("cuarta edad") && !antes.contains("¿Protege?"), "{md}");
}

#[tokio::test(flavor = "multi_thread")]
async fn lo_extraido_a_mano_dice_de_donde_sale() {
    let (_app, r) = preparar(false).await;
    subir(&r, "/api/subir", &[("soler.md", DOC1)]).await;
    let doc = id_por_titulo(&ver(&r, "/api/documentos").await, "Sentido de vida");
    let m = hecho(&r, "POST", "/api/matrices", json!({"nombre": "Extracción", "columnas": [{"id": "n", "nombre": "Muestra", "pregunta": "¿Cuántos?"}], "documentos": [doc]})).await["id"].as_i64().unwrap();
    let ruta = format!("/api/matrices/{m}");
    let columna = ver(&r, &ruta).await["columnas"][0]["id"].clone();
    let pon = |mas: Value| {
        let mut datos = json!({"documento": doc, "columna": columna});
        datos.as_object_mut().unwrap().extend(mas.as_object().unwrap().clone());
        let (r, ruta) = (&r, format!("{ruta}/celda"));
        async move { hecho(r, "PUT", &ruta, datos).await["celda"].clone() }
    };
    let c = pon(json!({"valor": "80", "cita": "Eighty people took part.", "pagina": 4})).await;
    assert_eq!((c["cita"].as_str(), c["pagina"].as_i64()), (Some("Eighty people took part."), Some(4)));
    let celda = || async { ver(&r, &ruta).await["filas"][0]["celdas"][columna.as_str().unwrap()].clone() };
    assert!(celda().await["antes"].is_null(), "la primera vez no hay nada antes");
    // decir solo la página no pierde la frase; con otro valor y sin frase, la de antes no puede seguir ahí como si lo dijera
    assert_eq!(pon(json!({"valor": "80", "pagina": 5})).await["cita"], "Eighty people took part.");
    let c = pon(json!({"valor": "82"})).await;
    assert_eq!((c["cita"].as_str(), c["pagina"].is_null()), (Some(""), true));
    let a = celda().await["antes"].clone();
    assert_eq!((a.as_array().unwrap().len(), a[1]["valor"].as_str(), a[1]["pagina"].as_i64(), a[1]["cita"].as_str()), (2, Some("80"), Some(5), Some("Eighty people took part.")));
    pon(json!({"valor": "82"})).await;
    assert_eq!(celda().await["antes"].as_array().unwrap().len(), 2, "guardar lo mismo no es un cambio");
    assert_eq!(pedir(&r, "PUT", &format!("{ruta}/celda"), Some(json!({"documento": doc, "columna": columna, "valor": "1", "pagina": 0})), None).await.estado.as_u16(), 400);
}

#[tokio::test(flavor = "multi_thread")]
async fn el_registro_de_decisiones_dice_quien_dijo_que() {
    let (_app, r) = preparar(false).await;
    let (id, reg) = revision(&r, 1).await;
    hecho(&r, "PUT", &format!("/api/registros/{}", reg[0]), json!({"fase": "ta", "decision": "incluir"})).await;
    hecho(&r, "PUT", &format!("/api/registros/{}/segundo", reg[0]), json!({"revisor": "Ana", "fase": "ta", "decision": "excluir", "razon": "Otra población"})).await;
    hecho(&r, "PUT", &format!("/api/registros/{}/pactado", reg[0]), json!({"fase": "ta", "decision": "excluir", "razon": "No es de 60 o más"})).await;
    let x = pedir(&r, "GET", &format!("/api/revisiones/{id}/csv"), None, None).await.texto;
    assert!(x.contains("segunda_persona_titulo_resumen") && x.contains("Ana: excluir (Otra población),incluir,excluir (No es de 60 o más)"), "{x}");
}

#[tokio::test(flavor = "multi_thread")]
async fn el_prerregistro_distingue_los_criterios_y_dice_lo_que_falta() {
    let (_app, r) = preparar(false).await;
    hecho(&r, "PUT", "/api/proyecto", json!({"nombre": "Una", "tipo": "revision"})).await;
    hecho(&r, "POST", "/api/revisiones", json!({"nombre": "Sentido", "pregunta": "¿Protege?", "incluir": "Mayores de 60", "excluir": "Otra población"})).await;
    let p = ver(&r, "/api/planes/prerregistro").await.to_string();
    assert!(p.contains("Se incluye:\\nMayores de 60\\n\\nSe excluye:\\nOtra población"), "{p}");
    let md = pedir(&r, "GET", "/api/planes/prerregistro/exportar?formato=md", None, None).await.texto;
    assert!(md.contains("Apartados de la plantilla sin rellenar:"), "{md}");
}

/// Otra persona saca los mismos datos en el mismo equipo: no ve los de la primera, y la comparación sale en el Excel y en el paquete.
#[tokio::test(flavor = "multi_thread")]
async fn una_segunda_persona_saca_los_datos() {
    let (_app, r) = preparar(false).await;
    subir(&r, "/api/subir", &[("soler.md", DOC1)]).await;
    let doc = id_por_titulo(&ver(&r, "/api/documentos").await, "Sentido de vida");
    let m = hecho(&r, "POST", "/api/matrices", json!({"nombre": "Extracción", "columnas": [{"id": "n", "nombre": "Muestra", "pregunta": "¿Cuántos?"}, {"id": "", "nombre": "Seguimiento", "pregunta": "¿Cuánto?"}], "documentos": [doc]})).await;
    let (ruta, n, otra) = (format!("/api/matrices/{}", m["id"]), m["columnas"][0]["id"].clone(), m["columnas"][1]["id"].clone());
    for (col, v) in [(&n, "80"), (&otra, "tres meses")] {
        hecho(&r, "PUT", &format!("{ruta}/celda"), json!({"documento": doc, "columna": col, "valor": v, "cita": "zafiro"})).await;
    }
    let segundo = format!("{ruta}/segundo");
    assert_eq!(pedir(&r, "POST", &segundo, Some(json!({"revisor": " "})), None).await.estado.as_u16(), 400, "hace falta un nombre");
    let f = hecho(&r, "PUT", &segundo, json!({"revisor": "Beto", "documento": doc, "columna": n, "valor": "82"})).await;
    assert!(f["hechas"] == 1 && !f.to_string().contains("zafiro") && !f.to_string().contains("tres meses"), "{f}");
    hecho(&r, "PUT", &segundo, json!({"revisor": "Beto", "documento": doc, "columna": otra, "valor": "12 semanas"})).await;
    let acuerdo = format!("{ruta}/acuerdo?revisor=Beto");
    let a = ver(&r, &acuerdo).await;
    assert_eq!((a["comparadas"].as_i64(), a["iguales"].as_i64(), a["sin_resolver"].as_i64()), (Some(2), Some(0), Some(2)), "{a}");
    assert_eq!(pedir(&r, "PUT", &segundo, Some(json!({"revisor": "Beto", "documento": doc, "columna": n, "valor": "80"})), None).await.estado.as_u16(), 400, "ya lo ha visto");
    hecho(&r, "PUT", &format!("{ruta}/pactado"), json!({"documento": doc, "columna": otra, "valor": "tres meses", "como": "igual"})).await;
    hecho(&r, "PUT", &format!("{ruta}/pactado"), json!({"documento": doc, "columna": n, "valor": "82", "como": "consenso", "razon": "tabla 1"})).await;
    let a = ver(&r, &format!("{acuerdo}&idioma=en")).await;
    assert_eq!((a["iguales"].as_i64(), a["otras_palabras"].as_i64(), a["resueltos"]["consenso"].as_i64()), (Some(1), Some(1), Some(1)), "{a}");
    assert!(a["frase"].as_str().unwrap().contains("agreed on 50%") && a["frase"].as_str().unwrap().contains("resolved by consensus"), "{}", a["frase"]);
    assert_eq!(ver(&r, &ruta).await["filas"][0]["celdas"][n.as_str().unwrap()]["valor"], "82", "lo acordado es el dato de la matriz");
    let hojas = del_zip(&pedir(&r, "GET", &format!("{ruta}/exportar?formato=xlsx"), None, None).await, "xl/workbook.xml");
    assert!(hojas.contains("Dos extracciones") && hojas.contains("Acuerdo"), "{hojas}");
    let p = pedir(&r, "POST", "/api/paquete", Some(json!({"partes": ["literatura"], "idioma": "es"})), None).await;
    let csv = del_zip(&p, "dos-extracciones-");
    assert!(csv.contains("por consenso") && csv.contains("tabla 1") && !csv.contains("Beto"), "{csv}");
    // si la columna pregunta otra cosa, lo comparado deja de valer
    hecho(&r, "PUT", &ruta, json!({"columnas": [m["columnas"][0], {"id": otra, "nombre": "Seguimiento", "pregunta": "¿Cuántas visitas?"}]})).await;
    assert_eq!(ver(&r, &acuerdo).await["comparadas"], 1);
}

/// Cuántas personas de cada 1000 cambian: sale de la razón que se publica y del riesgo de partida que pone la persona.
#[tokio::test(flavor = "multi_thread")]
async fn el_efecto_absoluto_sale_en_la_tabla() {
    let (_app, r) = preparar(false).await;
    let (id, _) = revision(&r, 1).await;
    let ruta = format!("/api/revisiones/{id}/certeza");
    let datos = |efecto: &str| json!({"resultado": "Mortalidad", "diseno": "ensayos", "efecto": efecto, "basal": 200, "basal_de": "grupos de control", "ajustes": {}});
    let x = pedir(&r, "POST", &ruta, Some(datos("g = 0,42 [0,18; 0,66]")), None).await;
    assert!(x.estado.as_u16() == 400 && x.texto.contains("OR, un RR o un HR"), "{}", x.texto);
    hecho(&r, "POST", &ruta, datos("RR = 0,71 [0,58; 0,87]")).await;
    let v = ver(&r, &ruta).await["resultados"][0]["absoluto"].clone();
    assert_eq!(v["es"], "58 menos de cada 1000 [84 menos; 26 menos], con un riesgo de partida de 200 de cada 1000 (grupos de control)");
    let p = ver(&r, &format!("{ruta}/pistas?basal=200&efecto=RR%20%3D%200%2C71%20%5B0%2C58%3B%200%2C87%5D")).await;
    assert!(p["absoluto"]["en"].as_str().unwrap().starts_with("58 fewer per 1000 [84 fewer, 26 fewer]"), "{p}");
    let csv = pedir(&r, "GET", &format!("{ruta}/exportar?formato=csv"), None, None).await.texto;
    assert!(csv.contains("200,grupos de control,-58.0,-84.0,-26.0"), "{csv}");
    let doc = del_zip(&pedir(&r, "GET", &format!("{ruta}/exportar?formato=docx&idioma=en"), None, None).await, "word/document.xml");
    assert!(doc.contains("Absolute effect") && doc.contains("58 fewer per 1000"), "{doc}");
}

/// Lo que se quitó antes de traer los registros lo escribe la persona, y el diagrama lo cuenta.
#[tokio::test(flavor = "multi_thread")]
async fn prisma_cuenta_lo_quitado_antes_de_importar() {
    let (_app, r) = preparar(false).await;
    let (id, _) = revision(&r, 3).await;
    let v = hecho(&r, "PUT", &format!("/api/revisiones/{id}/fuera"), json!({"automaticas": 40, "otras": 7, "nota": "filtro de tipo"})).await;
    assert_eq!((v["prisma"]["identificados"].as_i64(), v["prisma"]["fuera"]["automaticas"].as_i64()), (Some(3), Some(40)));
    let svg = pedir(&r, "GET", &format!("/api/revisiones/{id}/prisma.svg"), None, None).await.texto;
    for x in ["Registros identificados (n = 50)", "herramientas automáticas (n = 40)", "Eliminados por otras razones (n = 7)"] {
        assert!(svg.replace("</text>", " ").split('<').filter_map(|t| t.split_once('>').map(|x| x.1.trim())).collect::<Vec<_>>().join(" ").contains(x), "{x}: {svg}");
    }
    assert_eq!(pedir(&r, "PUT", &format!("/api/revisiones/{id}/fuera"), Some(json!({"otras": -3})), None).await.estado.as_u16(), 400);
}

/// Lo que cambió desde que se congeló el protocolo sale en una sección lista para la tesis, y en el paquete.
#[tokio::test(flavor = "multi_thread")]
async fn las_diferencias_con_el_protocolo_salen_escritas() {
    let (_app, r) = preparar(false).await;
    hecho(&r, "PUT", "/api/proyecto", json!({"nombre": "Una", "tipo": "revision"})).await;
    let (id, _) = revision(&r, 1).await;
    let ruta = format!("/api/revisiones/{id}");
    let datos = |incluir: &str, motivo: &str| json!({"nombre": "Sentido", "pregunta": "¿Protege?", "incluir": incluir, "excluir": "", "motivo": motivo});
    hecho(&r, "PUT", &ruta, datos("Mayores de 60", "")).await;
    let v = ver(&r, &format!("{ruta}/diferencias")).await;
    assert!(v["protocolo"].is_null() && ver(&r, &ruta).await["congelado"] == false, "{v}");
    assert_eq!(pedir(&r, "GET", &format!("{ruta}/diferencias/exportar?formato=md"), None, None).await.estado.as_u16(), 400);

    hecho(&r, "PUT", "/api/planes/prerregistro", json!({"grupo": "revision", "clave": "criterios", "valor": "Mayores de 60"})).await;
    hecho(&r, "POST", "/api/planes/prerregistro/versiones", json!({"nota": ""})).await;
    let x = pedir(&r, "PUT", &ruta, Some(datos("Mayores de 75", "")), None).await;
    assert!(x.estado.as_u16() == 400 && x.texto.contains("El protocolo ya está congelado"), "{}", x.texto);
    hecho(&r, "PUT", &ruta, datos("Mayores de 75", "El tribunal pidió la cuarta edad")).await;
    let v = ver(&r, &format!("{ruta}/diferencias")).await;
    assert!(v["cambios"][0]["ahora"] == "Mayores de 75" && v["repasar"].is_null(), "{v}");
    let md = pedir(&r, "GET", &format!("{ruta}/diferencias/exportar?formato=md"), None, None).await.texto;
    assert!(md.contains("| Criterios de inclusión | Mayores de 60 | Mayores de 75 | El tribunal pidió la cuarta edad |"), "{md}");
    let p = pedir(&r, "POST", "/api/paquete", Some(json!({"partes": ["literatura"], "idioma": "en"})), None).await;
    assert!(del_zip(&p, "differences-from-protocol").contains("The protocol was fixed on"));
}
