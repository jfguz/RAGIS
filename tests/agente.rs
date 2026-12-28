//! Preguntar como agente cuando algo no va bien: el modelo se cae a medias, no se puede comprobar, quien pregunta se va; y lo que
//! no debe salir nunca: a internet, lo de los participantes; a quien no tiene «Datos del estudio», los análisis.
mod comun;
use axum::{body::Bytes, http::StatusCode, response::IntoResponse, routing::any, Router};
use comun::*;
use http_body_util::BodyExt;
use serde_json::{json, Value};
use std::sync::{Arc, Mutex, OnceLock};
use std::time::Duration;
use tower::ServiceExt;

/// Lo que pasa con una petición al modelo, en vez de contestarla el modelo simulado de siempre.
enum Que {
    Falla,
    Di(String),
    Tarda(u64),
}

/// Un modelo que apunta lo que se le pide y hace lo que diga la regla: recibe las instrucciones, el mensaje y si va por partes.
struct Modelo {
    dir: String,
    pedidas: Arc<Mutex<Vec<String>>>,
}

async fn servir(r: Router) -> String {
    let l = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
    let dir = format!("http://{}", l.local_addr().unwrap());
    tokio::spawn(async move { axum::serve(l, r).await.unwrap() });
    dir
}

impl Modelo {
    async fn con(regla: impl Fn(&str, &str, bool) -> Option<Que> + Send + Sync + 'static) -> Modelo {
        internet();
        let pedidas: Arc<Mutex<Vec<String>>> = Default::default();
        let (suyas, regla) = (pedidas.clone(), Arc::new(regla));
        let r = Router::new().fallback(any(move |m: axum::http::Method, u: axum::http::Uri, b: Bytes| {
            let (suyas, regla) = (suyas.clone(), regla.clone());
            async move {
                let v: Value = serde_json::from_slice(&b).unwrap_or_default();
                let de = |i: usize| v["messages"][i]["content"].as_str().unwrap_or("").to_string();
                let (sistema, usuario, partes) = (de(0), de(1), v["stream"] == true);
                if u.path() == "/api/chat" {
                    suyas.lock().unwrap().push(sistema.clone());
                    match regla(&sistema, &usuario, partes) {
                        Some(Que::Falla) => return (StatusCode::BAD_REQUEST, "{\"error\": \"el modelo se cayó\"}").into_response(),
                        Some(Que::Di(t)) => return format!("{}\n", json!({"message": {"content": t}, "done": true})).into_response(),
                        Some(Que::Tarda(ms)) => tokio::time::sleep(Duration::from_millis(ms)).await,
                        None => {}
                    }
                }
                let r = reqwest::Client::new().request(m, format!("{}{}", servidor_falso(), u.path())).header("content-type", "application/json").body(b).send().await.unwrap();
                r.bytes().await.unwrap().into_response()
            }
        }));
        Modelo { dir: servir(r).await, pedidas }
    }

    fn cuantas(&self) -> usize {
        self.pedidas.lock().unwrap().len()
    }

    /// Una biblioteca con los documentos dados.
    async fn biblioteca(&self, docs: &[(&str, &str)]) -> (Arc<rust_ragis::estado::App>, Router) {
        let (app, _) = con_config(json!({"ollama": self.dir, "modelo_chat": "chat:falso", "modelo_vectores": "vec:falso", "similitud_minima": 0.2, "parecido_ajeno": 0.0, "pasajes_contexto": 2}), true);
        let r = rust_ragis::web::router(app.clone()); // quien pregunta tiene todos los permisos, también con RAGIS_SIN_DATOS
        subir(&r, "/api/subir", docs).await;
        esperar_vectores(&r).await;
        (app, r)
    }
}

/// Todo lo que ha salido a internet en estas pruebas (a unas bases que no contestan nada).
fn internet() -> &'static Mutex<Vec<String>> {
    static V: OnceLock<Mutex<Vec<String>>> = OnceLock::new();
    V.get_or_init(|| {
        servidor_falso();
        let (tx, rx) = std::sync::mpsc::channel();
        std::thread::spawn(move || {
            tokio::runtime::Runtime::new().unwrap().block_on(async move {
                let r = Router::new().fallback(any(|u: axum::http::Uri| async move {
                    internet().lock().unwrap().push(u.to_string().to_lowercase());
                    StatusCode::NOT_FOUND
                }));
                tx.send(servir(r).await).unwrap();
                std::future::pending::<()>().await
            })
        });
        let dir = rx.recv().unwrap();
        for v in ["OPENALEX", "CROSSREF", "PUBMED", "EUROPEPMC", "DOAJ", "ARXIV"] {
            std::env::set_var(format!("RAGIS_{v}"), &dir);
        }
        Mutex::default()
    })
}

fn salio(palabra: &str) -> bool {
    internet().lock().unwrap().iter().any(|u| u.contains(palabra))
}

async fn preguntar(r: &Router, v: Value) -> Value {
    let x = pedir(r, "POST", "/api/preguntar", Some(v), None).await;
    assert_eq!(x.estado, StatusCode::OK, "{}", x.texto);
    x.json()
}

fn plan(q: &Value, que: &str) -> Vec<bool> {
    q["detalle"]["agente"]["plan"].as_array().unwrap_or_else(|| panic!("{q}")).iter().map(|p| p[que] == true).collect()
}

const DOS: &str = "¿Con qué bienestar se asocia el sentido de vida en adultos mayores, y qué riesgo aumenta la soledad en personas mayores que viven solas?";
const OTROS: [(&str, &str); 2] = [
    ("c.md", "# Jubilación y sentido de vida\n\nEl sentido de vida cambia tras la jubilación en adultos mayores de Lima, según las entrevistas."),
    ("d.md", "# Bienestar y sentido en la vejez\n\nEl bienestar y el sentido de vida de los adultos mayores se midieron con dos escalas."),
];

#[tokio::test(flavor = "multi_thread")]
async fn si_el_modelo_se_cae_queda_lo_que_ya_contesto() {
    // al redactar la segunda parte
    let m = Modelo::con(|_, u, partes| (partes && u.contains("Pregunta: ¿Qué riesgo")).then_some(Que::Falla)).await;
    let (_a, r) = m.biblioteca(&[("a.md", DOC1), ("b.md", DOC2)]).await;
    let q = preguntar(&r, json!({"pregunta": DOS})).await;
    let t = q["respuesta"].as_str().unwrap();
    assert!(t.contains("bienestar psicológico") && t.contains("No se pudo terminar de buscar esta parte: «¿Qué riesgo"), "{t}");
    assert_eq!((plan(&q, "contestada"), plan(&q, "buscada")), (vec![true, false], vec![true, false]), "{q}");
    assert!(q["aviso"].as_str().unwrap().contains("se cayó"), "se dice por qué: {q}");
    // si no hay nada contestado, es un error como siempre
    let m = Modelo::con(|_, _, partes| partes.then_some(Que::Falla)).await;
    let (_a, r) = m.biblioteca(&[("a.md", DOC1), ("b.md", DOC2)]).await;
    assert!(!pedir(&r, "POST", "/api/preguntar", Some(json!({"pregunta": DOS})), None).await.estado.is_success());

    // en la segunda vuelta de una pregunta contestada a medias
    let n = Arc::new(Mutex::new(0));
    let m = Modelo::con(move |s, _, partes| {
        if !partes {
            return s.starts_with("Una búsqueda en artículos").then(|| Que::Di(json!({"a_ingles": "sentido de vida jubilación entrevistas Lima", "b_espanol": "sentido de vida en la vejez, escalas"}).to_string()));
        }
        let mut n = n.lock().unwrap();
        *n += 1;
        Some(if *n > 1 { Que::Falla } else { Que::Di("El sentido de vida se asocia con mayor bienestar psicológico en adultos mayores [1]. Los pasajes no mencionan la edad media.".into()) })
    })
    .await;
    let (_a, r) = m.biblioteca(&[("a.md", DOC1), OTROS[0], OTROS[1], ("b.md", DOC2)]).await;
    let q = preguntar(&r, json!({"pregunta": "¿Con qué bienestar psicológico se asocia el sentido de vida en adultos mayores jubilados de Montevideo?"})).await;
    assert!(q["respuesta"].as_str().unwrap().contains("bienestar psicológico"), "{q}");
    assert!(q["aviso"].as_str().is_some_and(|a| a.contains("se cayó")), "{q}");
}

#[tokio::test(flavor = "multi_thread")]
async fn sin_comprobador_no_se_dice_que_no_esta() {
    let m = Modelo::con(|s, _, _| s.contains("verificador estricto").then_some(Que::Falla)).await;
    let (_a, r) = m.biblioteca(&[("a.md", DOC1), ("b.md", DOC2)]).await;
    let q = preguntar(&r, json!({"pregunta": DOS})).await;
    let t = q["respuesta"].as_str().unwrap();
    assert!(t.contains("bienestar psicológico") && !t.contains("no responde"), "lo que dijo el modelo se enseña, sin comprobar: {t}");
    assert!(q["frases"].as_array().unwrap().iter().any(|f| f["estado"] == "sin_comprobar"), "{q}");
    assert!(!q["frases"].as_array().unwrap().iter().any(|f| f["estado"] == "respalda"), "{q}");
    assert_eq!(plan(&q, "buscada"), [false, false], "no se sabe si está: {q}");
    assert!(q["aviso"].as_str().unwrap().contains("No se pudo terminar de comprobar"), "{q}");
}

/// Pide por partes y se va en cuanto llega `evento`.
async fn irse_en(r: &Router, v: Value, evento: &str) {
    let req = axum::http::Request::post("/api/preguntar/flujo").header("x-ragis-peticion", "1").header("content-type", "application/json").body(axum::body::Body::from(v.to_string())).unwrap();
    let mut b = r.clone().oneshot(req).await.unwrap().into_body();
    let mut t = String::new();
    while !t.contains(&format!("event: {evento}")) {
        let f = b.frame().await.unwrap_or_else(|| panic!("no llegó «{evento}»: {t}")).unwrap();
        t.push_str(&String::from_utf8_lossy(f.data_ref().unwrap()));
    }
}

#[tokio::test(flavor = "multi_thread")]
async fn quien_se_va_lo_para_todo() {
    // redactar la primera parte tarda: al irse, ni se comprueba ni se sigue con la segunda, ni se guarda, ni sale nada a internet
    let m = Modelo::con(|s, _, partes| if partes { Some(Que::Tarda(700)) } else { s.contains("verificador estricto").then_some(Que::Tarda(700)) }).await;
    let (_a, r) = m.biblioteca(&[("a.md", DOC1), ("b.md", DOC2)]).await;
    let dos = "¿Con qué bienestar se asocia el sentido de vida en adultos mayores, y qué dosis de sertralina calamina se recomienda en personas mayores?";
    irse_en(&r, json!({"pregunta": dos, "fuera": true}), "parte").await;
    let antes = m.cuantas();
    tokio::time::sleep(Duration::from_millis(3000)).await;
    assert!(m.cuantas() <= antes + 1, "se siguió preguntando al modelo: de {antes} a {}", m.cuantas());
    assert!(!salio("calamina"), "salió a internet después de parar");
    assert!(pedir(&r, "GET", "/api/preguntas", None, None).await.json()["preguntas"].as_array().unwrap().is_empty());
    // mientras se comprueba
    irse_en(&r, json!({"pregunta": "¿Con qué bienestar se asocia el sentido de vida en adultos mayores?"}), "frases").await;
    let antes = m.cuantas();
    tokio::time::sleep(Duration::from_millis(2000)).await;
    assert!(m.cuantas() <= antes + 1, "de {antes} a {}", m.cuantas());
}

#[tokio::test(flavor = "multi_thread")]
async fn nada_de_los_participantes_sale_a_internet() {
    let m = Modelo::con(|s, u, partes| {
        if partes {
            return Some(Que::Di("Los pasajes de tu biblioteca no responden esto.".into()));
        }
        // la pregunta de seguimiento se reescribe con lo que contó la persona entrevistada
        s.starts_with("Recibes una conversación").then(|| Que::Di(json!({"pregunta": if u.contains("coro") { "¿Qué hizo Marta Zafiro tras dejar el coro?" } else { "¿Qué escala de sentido topacio se usó?" }}).to_string()))
    })
    .await;
    let (_a, r) = m.biblioteca(&[("a.md", DOC1), ("b.md", DOC2)]).await;
    let dice = "Marta Zafiro Quiroga cuenta que dejó el coro del barrio después de la jubilación.";
    let id = pedir(&r, "POST", "/api/propios", Some(json!({"titulo": "Entrevista 1", "texto": format!("{dice}\n\n{dice}"), "etiquetas": ""})), None).await.json()["id"].as_i64().unwrap();
    esperar_vectores(&r).await;
    let suya = preguntar(&r, json!({"pregunta": "¿Por qué dejó el coro?", "documentos": [id], "fuera": true})).await;
    let q = preguntar(&r, json!({"pregunta": "¿Y qué hizo después?", "sigue": suya["id"], "fuera": true})).await;
    assert!(!salio("zafiro") && !salio("coro"), "{:?}", internet().lock().unwrap());
    assert!(q["aviso"].as_str().unwrap().contains("No se buscó en las bases de literatura"), "y se dice: {q}");
    // lo que se pregunta de los datos del estudio, tampoco
    preguntar(&r, json!({"pregunta": "¿Qué relación hay en mis datos entre la granadina y el bienestar?", "fuera": true})).await;
    assert!(!salio("granadina"));
    // una conversación sobre artículos sí
    let otra = preguntar(&r, json!({"pregunta": "¿Qué escala se usó con los adultos mayores?"})).await;
    let q = preguntar(&r, json!({"pregunta": "¿Y de sentido?", "sigue": otra["id"], "fuera": true})).await;
    assert!(salio("topacio"), "{q}");
}

#[tokio::test(flavor = "multi_thread")]
async fn los_analisis_solo_los_ve_quien_puede() {
    // el dato entero, y no «417»: la hora de la pregunta puede llevar esos dígitos
    let dice = |t: &str| t.contains("0,417") || t.contains(".417");
    let m = Modelo::con(|_, _, _| None).await;
    let (app, r) = m.biblioteca(&[("a.md", DOC1), ("b.md", DOC2)]).await;
    app.conexion()
        .unwrap()
        .execute(r#"INSERT INTO datos_analisis(tabla_id,tipo,titulo,pedido,guion,salida,creado) VALUES (1,'correlaciones','Correlaciones','{"roles":{"vars":["soledad","bienestar"]}}','','{"apa":"r(238) = -.417, p < .001.","lectura":[]}',0)"#, [])
        .unwrap();
    let suya = json!({"pregunta": "¿Qué relación hay en mis datos entre la soledad y el bienestar?"});
    let q = preguntar(&r, suya.clone()).await.to_string();
    assert!(dice(&q), "quien tiene los datos lo ve: {q}");
    // quien no tiene «Datos del estudio»: ni preguntando, ni en las preguntas de los demás, ni por el MCP
    let sin = sin_datos(app.clone());
    let q = preguntar(&sin, suya.clone()).await.to_string();
    assert!(!dice(&q), "preguntando: {q}");
    let h = pedir(&sin, "GET", "/api/preguntas", None, None).await.texto;
    assert!(!dice(&h), "en las de los demás: {h}");
    let v = rust_ragis::mcp::llamar(&app, "preguntar", &suya).await.unwrap().to_string();
    assert!(!dice(&v), "por el MCP: {v}");
}

#[tokio::test(flavor = "multi_thread")]
async fn el_plan_a_mano_se_respeta() {
    let m = Modelo::con(|_, _, _| None).await;
    let (_a, r) = m.biblioteca(&[("a.md", DOC1), ("b.md", DOC2)]).await;
    let una = "¿Con qué bienestar se asocia el sentido de vida en adultos mayores?";
    let q = preguntar(&r, json!({"pregunta": DOS})).await;
    // reducido a una parte: se dice qué se buscó, también al volver a abrirla; y no se reescribe lo que ya escribió la persona
    let antes = m.cuantas();
    let u = preguntar(&r, json!({"pregunta": DOS, "sigue": q["id"], "plan": [una, format!("  {una} ")]})).await;
    assert_eq!(u["entendida"], una, "{u}");
    assert!(!m.pedidas.lock().unwrap()[antes..].iter().any(|s| s.starts_with("Recibes una conversación")), "el plan ya se entiende solo");
    let h = pedir(&r, "GET", "/api/preguntas", None, None).await.json();
    assert_eq!(h["preguntas"][0]["entendida"], una, "{h}");
    // un plan que no vale se dice antes de empezar
    for (plan, f) in [((0..5).map(|i| format!("¿Pregunta {i}?")).collect::<Vec<_>>(), "cuatro partes"), (vec!["a".into()], "pregunta")] {
        let x = pedir(&r, "POST", "/api/preguntar/flujo", Some(json!({"pregunta": DOS, "plan": plan})), None).await;
        assert_eq!(x.estado, StatusCode::BAD_REQUEST, "{}", x.texto);
        assert!(x.texto.contains(f), "{}", x.texto);
    }
}
