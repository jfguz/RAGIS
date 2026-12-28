//! Lo común de las pruebas de la API: un Ollama, seis bases bibliográficas y una editorial simulados (datos inventados),
//! y ayudas para llamar a la aplicación sin red ni datos reales.
#![allow(dead_code)]
use axum::response::IntoResponse;
use axum::{
    body::Body,
    extract::Query,
    http::{header, Request, StatusCode},
    routing::{get, post},
    Json, Router,
};
use http_body_util::BodyExt;
use rust_ragis::{busqueda, estado::App, texto, web};
use serde_json::{json, Value};
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::Arc;
use std::time::Duration;
use tower::ServiceExt;

pub mod bases;
use bases::*;

const RESPUESTA: &str = "El sentido de vida se asocia con mayor bienestar psicológico en adultos mayores [1]. La soledad aumenta el riesgo de depresión [2].";

pub fn vector(t: &str) -> Vec<f32> {
    let mut v = vec![0f32; 512];
    for p in texto::terminos(t) {
        let h = p.bytes().fold(7u32, |a, b| a.wrapping_mul(31).wrapping_add(b as u32));
        v[(h % 511) as usize] += 1.0;
    }
    v[511] += 0.01;
    v
}

/// PDF mínimo válido (una página, Helvetica) con el texto dado, con su tabla xref calculada.
pub fn pdf_minimo(texto: &str) -> Vec<u8> {
    let contenido = format!("BT /F1 12 Tf 72 720 Td ({texto}) Tj ET");
    let objetos = [
        "<< /Type /Catalog /Pages 2 0 R >>".to_string(),
        "<< /Type /Pages /Kids [3 0 R] /Count 1 >>".to_string(),
        "<< /Type /Page /Parent 2 0 R /MediaBox [0 0 612 792] /Resources << /Font << /F1 4 0 R >> >> /Contents 5 0 R >>".to_string(),
        "<< /Type /Font /Subtype /Type1 /BaseFont /Helvetica /Encoding /WinAnsiEncoding >>".to_string(),
        format!("<< /Length {} >>\nstream\n{contenido}\nendstream", contenido.len()),
    ];
    let mut s = String::from("%PDF-1.4\n");
    let mut pos = vec![];
    for (i, o) in objetos.iter().enumerate() {
        pos.push(s.len());
        s.push_str(&format!("{} 0 obj\n{o}\nendobj\n", i + 1));
    }
    let xref = s.len();
    s.push_str(&format!("xref\n0 {}\n0000000000 65535 f \n", objetos.len() + 1));
    for p in pos {
        s.push_str(&format!("{p:010} 00000 n \n"));
    }
    s.push_str(&format!("trailer\n<< /Size {} /Root 1 0 R >>\nstartxref\n{xref}\n%%EOF\n", objetos.len() + 1));
    s.into_bytes()
}

pub const TEXTO_PDF: &str = "Meaning in life predicts wellbeing in older adults who live alone in Montevideo and Lima.";

/// Ollama, OpenAlex y una editorial simulados en un hilo propio, compartidos por todas las pruebas
/// (así ninguna prueba se queda con la dirección de un servidor que otra ya cerró).
pub fn servidor_falso() -> String {
    static DIR: std::sync::OnceLock<String> = std::sync::OnceLock::new();
    DIR.get_or_init(|| {
        let (tx, rx) = std::sync::mpsc::channel();
        std::thread::spawn(move || {
            let rt = tokio::runtime::Runtime::new().unwrap();
            rt.block_on(async move {
                let l = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
                let dir = format!("http://{}", l.local_addr().unwrap());
                tx.send(dir.clone()).unwrap();
                axum::serve(l, rutas_falsas(dir)).await.unwrap();
            });
        });
        let dir = rx.recv().unwrap();
        for (v, ruta) in [("OPENALEX", "oa"), ("CROSSREF", "cr"), ("PUBMED", "pm"), ("EUROPEPMC", "ep"), ("DOAJ", "dj"), ("ARXIV", "ax"), ("DATACITE", "dc"), ("SCOPUS", "sc"), ("WOS", "ws"), ("OPENLIBRARY", "ol"), ("UNPAYWALL", "up"), ("DOIORG", "doi")] {
            std::env::set_var(format!("RAGIS_{v}"), format!("{dir}/{ruta}"));
        }
        std::env::set_var("RAGIS_RITMO", "0");
        std::env::set_var("RAGIS_VECTORES", "ollama");
        std::env::set_var("RAGIS_DESCARGAS_LOCALES", "1");
        dir
    })
    .clone()
}

/// Palabras de contenido de un texto, sin repetir.
fn contenido(t: &str) -> std::collections::BTreeSet<String> {
    texto::terminos(t).into_iter().filter(|p| p.len() > 4).collect()
}

/// Un modelo que hace de juez, corrector y extractor con reglas sencillas, para que las pruebas sean repetibles.
fn modelo_json(sistema: &str, usuario: &str) -> Value {
    let parte = |a: &str, b: &str| usuario.split(a).nth(1).map(|x| x.split(b).next().unwrap_or("")).unwrap_or("").trim().to_string();
    if sistema.contains("verificador estricto") {
        let (pasaje, frase) = (parte("PASAJE:", "AFIRMACIÓN:"), parte("AFIRMACIÓN:", "\u{0}"));
        if pasaje.contains("aumenta") && frase.contains("disminuye") {
            return json!({"veredicto": "contradice", "motivo": "El pasaje dice que aumenta."});
        }
        let (p, f) = (contenido(&pasaje), contenido(&frase));
        let comunes = f.iter().filter(|x| p.contains(*x)).count();
        return if comunes * 2 >= f.len().max(1) { json!({"veredicto": "respalda"}) } else { json!({"veredicto": "no_consta", "motivo": "El pasaje habla de otra cosa."}) };
    }
    // segunda opinión del verificador: coincide con la primera salvo cuando la afirmación lleva esta marca
    if sistema.starts_with("Contesta a la pregunta solo con lo que dice el TEXTO") {
        return json!({"respuesta": if usuario.contains("segunda opinión en contra") { "el texto no lo dice" } else { "sí" }});
    }
    if sistema.starts_with("Quien firma un artículo anotó") {
        return json!({"respuesta": if usuario.contains("FRASE: We will") { "no" } else { "sí" }});
    }
    if sistema.starts_with("Escribes la respuesta de los autores") {
        return json!({"respuesta": "We now describe an association. This was confirmed in 731 further participants. We will run a longitudinal study."});
    }
    // la primera propuesta repite la frase; la segunda copia la primera oración de la fuente
    if sistema.starts_with("Una FRASE de un trabajo académico cita una FUENTE") {
        let fuente = parte("FUENTE:", "FRASE:");
        let una = fuente.split(". ").next().unwrap_or("").trim_start_matches(['#', ' ']).to_string();
        let frase = parte("FRASE:", "\n");
        return json!({"a_fuente": una, "b_clase": if frase.contains("volcanes") { "no_trata" } else { "alcance" }, "c_nueva": if usuario.contains("respuesta anterior") { una.clone() } else { frase }});
    }
    if sistema.starts_with("Clasifica el estudio") {
        return json!({"tipo": if usuario.contains("se asocia") { "observacion" } else { "afirma_causa" }});
    }
    // literatura abierta: la consulta, y qué dice de la pregunta cada resumen que habla de lo mismo
    if sistema.starts_with("You turn a research question") {
        return json!({"consulta": "propósito vida", "en": "purpose in life", "afirmacion": "El propósito en la vida protege a las personas mayores."});
    }
    if sistema.starts_with("You read ONE study") {
        return json!({"factor": "purpose", "outcomes": "health", "sentences": if usuario.contains("propósito") { vec![2] } else { vec![] }, "result": "Purpose protects."});
    }
    if sistema.starts_with("You classify what a study found") {
        return json!({"class": "supports"});
    }
    if sistema.starts_with("You check one thing about the result") {
        return json!({"answer": "no"});
    }
    if sistema.starts_with("Una FRASE no coincide") {
        return json!({"frase": parte("PASAJE:", "FRASE:").split(". ").next().unwrap_or("").trim_start_matches(['#', ' '])});
    }
    // qué frases numeradas respaldan una afirmación del borrador: las que comparten la mitad de sus palabras
    if sistema.starts_with("Tienes una AFIRMACIÓN de un borrador") {
        let f = contenido(usuario.lines().next().unwrap_or(""));
        let comunes = |l: &str| f.iter().filter(|x| contenido(l.split("»: ").nth(1).unwrap_or("")).contains(*x)).count();
        let si: Vec<usize> = usuario.lines().filter(|l| l.starts_with('[')).enumerate().filter(|(_, l)| comunes(l) * 2 >= f.len().max(1)).map(|(i, _)| i + 1).collect();
        return json!({"respaldan": si, "contradicen": []});
    }
    // a fondo: las frases numeradas que comparten la mitad de las palabras de la pregunta; «sirve» si no cambia de tema
    if sistema.starts_with("Lees partes de UN artículo científico") {
        let f = contenido(usuario.lines().next().unwrap_or("").trim_start_matches("PREGUNTA:"));
        let lineas: Vec<&str> = usuario.lines().filter(|l| l.starts_with('[')).collect();
        let si: Vec<usize> = (0..lineas.len()).filter(|&i| f.iter().filter(|x| contenido(lineas[i]).contains(*x)).count() * 2 >= f.len().max(1)).map(|i| i + 1).take(3).collect();
        return json!({"frases": si, "resumen": si.first().map(|&i| lineas[i - 1].split("] ").nth(1).unwrap_or("")).unwrap_or("")});
    }
    if sistema.starts_with("Tienes una PREGUNTA y lo que aporta cada artículo") {
        let f: Vec<Value> = usuario.lines().filter(|l| l.starts_with('[')).enumerate().map(|(i, l)| json!({"articulos": [i + 1], "frase": l.split_once(": ").map(|x| x.1.split(". ").next().unwrap_or("")).unwrap_or("")})).collect();
        return json!({"frases": f});
    }
    // el agente: reparte lo que pide dos cosas, busca de otra manera y mira si la respuesta lo da
    if sistema.starts_with("Recibes una PREGUNTA que puede pedir varias cosas") {
        let q = parte("PREGUNTA:", "\u{0}");
        let v: Vec<Value> = q.trim_matches(['¿', '?']).split(", y ").map(|x| json!({"a_pregunta": format!("¿{x}?"), "b_depende": false})).collect();
        return json!({"partes": v});
    }
    if sistema.starts_with("Una búsqueda en artículos científicos no encontró") {
        return json!({"a_ingles": "recommended sertraline dose", "b_espanol": "cantidad diaria de sertralina"});
    }
    if sistema.starts_with("Recibes una PREGUNTA y una RESPUESTA ya comprobada") {
        let (q, r) = (contenido(&parte("PREGUNTA:", "RESPUESTA:")), parte("RESPUESTA:", "\u{0}"));
        let si = q.iter().filter(|w| contenido(&r).contains(*w)).count() * 2 >= q.len();
        return json!({"a_dato": r, "b_lo_da": si});
    }
    if sistema.starts_with("Te doy una PREGUNTA y lo que dice un artículo") {
        if usuario.contains("sertralina") {
            return json!({"cosas": [{"a_pregunta": "sertralina", "b_articulo": "", "c_es": "no aparece"}]});
        }
        let ajeno = usuario.contains("transversal") && !usuario.contains("PREGUNTA: ¿Qué estudios transversales");
        return json!({"cosas": [{"a_pregunta": "jubilados", "b_articulo": "", "c_es": if ajeno { "no aparece" } else { "lo mismo" }}]});
    }
    if sistema.starts_with("Vas a buscar en bases científicas") {
        return json!({"en": "association between purpose and life", "corta": "purpose life", "es": "propósito vida"});
    }
    if sistema.starts_with("Recibes una conversación") {
        return json!({"pregunta": format!("{} (en adultos mayores)", parte("Pregunta nueva:", "\u{0}"))});
    }
    // matriz: n y diseño con su cita; instrumentos con una cita que no está en el texto; el resto, no consta
    let pasaje = |frag: &str| (1..=30).find(|i| usuario.split(&format!("\n[{i}]")).nth(1).is_some_and(|x| x.split("\n\n[").next().unwrap_or("").contains(frag)));
    let mut v = json!({});
    if let Some(p) = pasaje("N = 120") {
        v["n"] = json!({"valor": "120", "cita": "Participaron N = 120 adultos mayores", "pasaje": p});
    }
    if let Some(p) = pasaje("Estudio transversal") {
        v["diseno"] = json!({"valor": "Transversal", "cita": "Estudio transversal con muestreo no probabilístico", "pasaje": p});
    }
    v["instrumentos"] = json!({"valor": "Escala inventada", "cita": "Se aplicó una escala que el artículo no menciona", "pasaje": 1});
    v
}

fn rutas_falsas(dir: String) -> Router {
    Router::new()
        .route("/api/tags", get(|| async { Json(json!({"models": [{"name": "chat:falso"}, {"name": "vec:falso"}]})) }))
        .route(
            "/api/embed",
            post(|Json(b): Json<Value>| async move {
                let v: Vec<Vec<f32>> = b["input"].as_array().unwrap().iter().map(|t| vector(t.as_str().unwrap())).collect();
                Json(json!({"embeddings": v}))
            }),
        )
        .route(
            "/api/chat",
            post(|Json(b): Json<Value>| async move {
                if b["format"] != Value::Null {
                    let m = |i: usize| b["messages"][i]["content"].as_str().unwrap_or("").to_string();
                    return Json(json!({"message": {"content": modelo_json(&m(0), &m(1)).to_string()}})).into_response();
                }
                if b["stream"] == true {
                    let mut s = String::new();
                    let pregunta = b["messages"][1]["content"].as_str().unwrap_or("").rsplit("Pregunta:").next().unwrap_or("").to_string();
                    if pregunta.contains("sertralina") {
                        s.push_str(&json!({"message": {"content": "Los pasajes de tu biblioteca no responden esto."}, "done": true}).to_string());
                        s.push('\n');
                        return ([(header::CONTENT_TYPE, "application/x-ndjson")], s).into_response();
                    }
                    for trozo in ["<think>razonando</think>El sentido de vida se asocia ", "con mayor bienestar psicológico en adultos mayores [1]. ", "La soledad aumenta el riesgo de depresión [2]."] {
                        s.push_str(&json!({"message": {"content": trozo}, "done": false}).to_string());
                        s.push('\n');
                    }
                    s.push_str("{\"done\": true}\n");
                    return ([(header::CONTENT_TYPE, "application/x-ndjson")], s).into_response();
                }
                // cita cada fuente por su número real en el mensaje, como haría un buen modelo
                let m = b["messages"][1]["content"].as_str().unwrap_or("").to_string();
                let n = |frag: &str| (1..=20).find(|i| {
                    let a = m.find(&format!("[{i}] "));
                    let z = m.find(&format!("[{}] ", i + 1)).or(m.find("Pregunta:"));
                    matches!((a, z), (Some(a), Some(z)) if a < z && m[a..z].contains(frag))
                });
                let r = RESPUESTA.replace("[1]", &format!("[{}]", n("sentido de vida se asocia").unwrap_or(9))).replace("[2]", &format!("[{}]", n("soledad aumenta").unwrap_or(9)));
                Json(json!({"message": {"content": r}})).into_response()
            }),
        )
        .nest("/oa", openalex_falso(dir.clone()))
        .nest("/cr", crossref_falso())
        .nest("/pm", pubmed_falso())
        .nest("/ep", europepmc_falso(dir.clone()))
        .nest("/dj", doaj_falso())
        .route("/ax/query", get(|| async { (StatusCode::SERVICE_UNAVAILABLE, "caído") }))
        .merge(cerradas_falsas())
        .route("/robo", get(|h: axum::http::HeaderMap| async move { panic!("la clave saltó a otro sitio: {h:?}") }))
        .route("/ol/search.json", get(openlibrary_falsa))
        .nest("/dc", datacite_falso())
        .route(
            "/up/{*doi}",
            get(|| async {
                UNPAYWALL_LLAMADAS.fetch_add(1, Ordering::SeqCst);
                Json(json!({"best_oa_location": null, "oa_locations": []}))
            }),
        )
        .nest("/doi", doiorg_falso())
        .route("/pdf/abierto.pdf", get(|| async { ([(header::CONTENT_TYPE, "application/pdf")], pdf_minimo(TEXTO_PDF)) }))
}

/// Veces que se ha llamado a Unpaywall (no debe llamarse sin correo).
pub static UNPAYWALL_LLAMADAS: AtomicUsize = AtomicUsize::new(0);

/// Una aplicación nueva, en una carpeta temporal, con la configuración dada.
pub fn con_config(cfg: Value, con_trabajador: bool) -> (Arc<App>, Router) {
    let raiz = std::env::temp_dir().join(format!("rr-api-{}", rust_ragis::util::unico()));
    std::fs::create_dir_all(raiz.join("datos")).unwrap();
    std::fs::write(raiz.join("datos/config.json"), cfg.to_string()).unwrap();
    let app = App::nueva(raiz).unwrap();
    if con_trabajador {
        tokio::spawn(busqueda::trabajador_vectores(app.clone()));
    }
    // RAGIS_SIN_DATOS=1: toda la suite como alguien sin «Datos del estudio». Lo que falle con «cannot modify … because it is
    // a view» es una ruta que escribe en una tabla que `equipos::participantes::escribe` no le da.
    let r = if std::env::var("RAGIS_SIN_DATOS").is_ok() { sin_datos(app.clone()) } else { web::router(app.clone()) };
    (app, r)
}

/// El programa como lo ve quien no tiene «Datos del estudio», sin la puerta que lo para antes.
pub fn sin_datos(app: Arc<App>) -> Router {
    Router::new().fallback(move |req: Request<Body>| {
        let r = web::router(app.sin_participantes(if req.method() == "GET" { &[] } else { rust_ragis::equipos::participantes::escribe(req.uri().path()) }));
        async move { r.oneshot(req).await.unwrap() }
    })
}

pub async fn preparar(con_trabajador: bool) -> (Arc<App>, Router) {
    let ollama = servidor_falso();
    con_config(json!({"ollama": ollama, "modelo_chat": "chat:falso", "modelo_vectores": "vec:falso", "similitud_minima": 0.2, "parecido_ajeno": 0.1}), con_trabajador)
}

pub struct Resp {
    pub estado: StatusCode,
    pub cabeceras: axum::http::HeaderMap,
    pub texto: String,
    pub bytes: Vec<u8>,
}

impl Resp {
    pub fn json(&self) -> Value {
        serde_json::from_str(&self.texto).unwrap_or_else(|_| panic!("no es JSON: {}", self.texto))
    }
}

pub async fn pedir(r: &Router, metodo: &str, ruta: &str, cuerpo: Option<Value>, cookie: Option<&str>) -> Resp {
    let mut b = Request::builder().method(metodo).uri(ruta);
    if metodo != "GET" {
        b = b.header("x-ragis-peticion", "1");
    }
    if let Some(c) = cookie {
        b = b.header(header::COOKIE, c);
    }
    let req = match cuerpo {
        // con su tamaño, como lo manda un navegador: sin él, el archivo de auditoría no guarda el detalle
        Some(v) => b.header(header::CONTENT_TYPE, "application/json").header(header::CONTENT_LENGTH, v.to_string().len()).body(Body::from(v.to_string())).unwrap(),
        None => b.body(Body::empty()).unwrap(),
    };
    let res = r.clone().oneshot(req).await.unwrap();
    let estado = res.status();
    let cabeceras = res.headers().clone();
    let bytes = res.into_body().collect().await.unwrap().to_bytes();
    Resp { estado, cabeceras, texto: String::from_utf8_lossy(&bytes).into_owned(), bytes: bytes.to_vec() }
}

pub async fn subir(r: &Router, ruta: &str, archivos: &[(&str, &str)]) -> Resp {
    subir_como(r, ruta, archivos, "").await
}

pub async fn subir_como(r: &Router, ruta: &str, archivos: &[(&str, &str)], cookie: &str) -> Resp {
    let limite = "LIMITE-RAGIS-123";
    let mut cuerpo = String::new();
    for (nombre, contenido) in archivos {
        // «=campo»: un campo del formulario, no un archivo
        if let Some(campo) = nombre.strip_prefix('=') {
            cuerpo.push_str(&format!("--{limite}\r\nContent-Disposition: form-data; name=\"{campo}\"\r\n\r\n{contenido}\r\n"));
            continue;
        }
        cuerpo.push_str(&format!("--{limite}\r\nContent-Disposition: form-data; name=\"archivos\"; filename=\"{nombre}\"\r\nContent-Type: text/plain\r\n\r\n{contenido}\r\n"));
    }
    cuerpo.push_str(&format!("--{limite}--\r\n"));
    let req = Request::builder()
        .method("POST")
        .uri(ruta)
        .header("x-ragis-peticion", "1")
        .header(header::COOKIE, cookie)
        .header(header::CONTENT_TYPE, format!("multipart/form-data; boundary={limite}"))
        .body(Body::from(cuerpo))
        .unwrap();
    let res = r.clone().oneshot(req).await.unwrap();
    let estado = res.status();
    let cabeceras = res.headers().clone();
    let bytes = res.into_body().collect().await.unwrap().to_bytes();
    Resp { estado, cabeceras, texto: String::from_utf8_lossy(&bytes).into_owned(), bytes: bytes.to_vec() }
}

pub const DOC1: &str = "---\ntitle: Sentido de vida y bienestar en la vejez\nauthor:\n  - Soler, María José\n  - Ponce, Rodrigo\ndate: 2025\ndoi: 10.22235/cp.v19i1.4063\n---\n\n<!-- página 3 -->\n\n# Resultados\n\nEl sentido de vida se asocia con mayor bienestar psicológico en adultos mayores jubilados de Montevideo, con efectos moderados.\n\n# Referencias\n\nKrause, N. (2009). Meaning in life and mortality, un trabajo citado muchas veces.";
pub const DOC2: &str = "# La soledad y la depresión en personas mayores\n\nLa soledad aumenta el riesgo de depresión en personas mayores que viven solas, según varios estudios longitudinales recientes.";

pub async fn esperar_vectores(r: &Router) {
    for _ in 0..100 {
        if pedir(r, "GET", "/api/estado", None, None).await.json()["pendientes"] == 0 {
            return;
        }
        tokio::time::sleep(Duration::from_millis(100)).await;
    }
    panic!("los vectores no se generaron");
}

pub async fn esperar_tarea(r: &Router, id: &Value) -> Value {
    for _ in 0..100 {
        let t = pedir(r, "GET", "/api/tareas", None, None).await.json();
        if let Some(x) = t["tareas"].as_array().unwrap().iter().find(|x| x["id"] == *id) {
            if x["estado"] != "en curso" {
                return x.clone();
            }
        }
        tokio::time::sleep(Duration::from_millis(100)).await;
    }
    panic!("la tarea no terminó");
}

pub const DOC3: &str = "# Bienestar y sentido de vida: estudio transversal\n\n<!-- página 2 -->\n\n# Método\n\nEstudio transversal con muestreo no probabilístico. Participaron N = 120 adultos mayores (M = 71,4; DE = 6,2). Se obtuvo el consentimiento informado y la aprobación del comité de ética.\n\n# Resultados\n\nEl sentido de vida se correlacionó con el bienestar, r = .42, p < .001, IC 95 % [0,26; 0,56]. La diferencia por sexo fue t(118) = 2,10, p = .038, d = 0.38.\n\n# Limitaciones\n\nLa muestra no es representativa y el diseño transversal impide inferir causalidad.";

pub fn id_por_titulo(docs: &Value, trozo: &str) -> i64 {
    docs["documentos"].as_array().unwrap().iter().find(|d| d["titulo"].as_str().unwrap().contains(trozo)).unwrap_or_else(|| panic!("falta {trozo}"))["id"].as_i64().unwrap()
}

/// Las rutas de lectura del programa, leídas del código: una que se escriba mañana entra sola en la prueba.
pub fn rutas_de_lectura() -> Vec<String> {
    let raiz = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("src");
    let mut texto = std::fs::read_to_string(raiz.join("primeros_pasos.rs")).unwrap();
    for f in std::fs::read_dir(raiz.join("web")).unwrap() {
        texto.push_str(&std::fs::read_to_string(f.unwrap().path()).unwrap());
    }
    texto
        .split(".route(")
        .skip(1)
        .filter_map(|t| {
            let t = t.trim_start().strip_prefix('"')?;
            let (ruta, resto) = t.split_once("\",")?;
            (ruta.starts_with("/api/") && resto.lines().next()?.contains("get(")).then(|| ruta.to_string())
        })
        .collect()
}
