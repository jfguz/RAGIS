use super::*;
use crate::ia::Destino;
use axum::{extract::State, http::HeaderMap, http::StatusCode, response::IntoResponse, routing::post, Json, Router};
use std::sync::{Arc, Mutex as M};

type Visto = Arc<M<Vec<(HeaderMap, Value)>>>;

/// Un servicio que apunta lo que recibe y contesta con `f`.
async fn servicio(f: fn(usize, &Value) -> (u16, String)) -> (String, Visto) {
    let visto: Visto = Arc::default();
    let h = move |State(v): State<Visto>, c: HeaderMap, Json(b): Json<Value>| async move {
        let n = v.lock().unwrap().len();
        let (e, t) = f(n, &b);
        v.lock().unwrap().push((c, b));
        (StatusCode::from_u16(e).unwrap(), [("retry-after", "0")], t).into_response()
    };
    let r = Router::new().route("/v1/messages", post(h)).route("/chat/completions", post(h)).with_state(visto.clone());
    let l = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
    let url = format!("http://{}", l.local_addr().unwrap());
    tokio::spawn(async move { axum::serve(l, r).await.unwrap() });
    (url, visto)
}

fn ia(id: &str, formato: Formato, url: &str) -> Ia {
    Ia::nuevo(reqwest::Client::new(), "http://127.0.0.1:9", "", "").con_destino(Destino { id: id.into(), formato, url: url.into(), clave: "k-1".into(), externo: true }, "modelo-x")
}

fn forma() -> Value {
    json!({"type": "object", "required": ["v"], "properties": {"v": {"type": "array", "maxItems": 3, "minItems": 2, "items": {"type": "object", "properties": {"n": {"type": "integer", "minimum": 1}}}}}})
}

#[tokio::test]
async fn habla_con_claude() {
    let (url, visto) = servicio(|_, b| {
        if b["stream"] == true {
            let l = ["{\"type\":\"message_start\",\"message\":{\"model\":\"claude-x-1\",\"usage\":{\"input_tokens\":12}}}", "{\"type\":\"content_block_delta\",\"delta\":{\"type\":\"thinking_delta\",\"thinking\":\"a ver\"}}",
                "{\"type\":\"content_block_delta\",\"delta\":{\"type\":\"text_delta\",\"text\":\"El sen\"}}", "{\"type\":\"content_block_delta\",\"delta\":{\"type\":\"text_delta\",\"text\":\"tido\"}}", "{\"type\":\"message_delta\",\"delta\":{\"stop_reason\":\"end_turn\"},\"usage\":{\"output_tokens\":7}}"];
            return (200, l.iter().map(|x| format!("event: x\ndata: {x}\n\n")).collect());
        }
        (200, json!({"model": "claude-x-1", "stop_reason": "end_turn", "content": [{"type": "thinking", "thinking": "…"}, {"type": "text", "text": "{\"v\": [1]}"}], "usage": {"input_tokens": 5, "output_tokens": 3}}).to_string())
    })
    .await;
    let ia = ia("anthropic", Formato::Claude, &url);
    assert_eq!(ia.json_con_forma("S", "U", 100, forma()).await.unwrap()["v"][0], 1);
    let (c, b) = visto.lock().unwrap()[0].clone();
    assert!(c["x-api-key"] == "k-1" && c["anthropic-version"] == VERSION_CLAUDE && c.get("authorization").is_none());
    // sin temperatura (la rechaza), con el esquema cerrado y sin límites que no entiende
    assert!(b.get("temperature").is_none() && b["system"] == "S" && b["max_tokens"] == 100 + PENSAR);
    let f = &b["output_config"]["format"]["schema"];
    assert!(f["additionalProperties"] == false && f["properties"]["v"].get("maxItems").is_none() && f["properties"]["v"].get("minItems").is_none() && f["properties"]["v"]["items"]["additionalProperties"] == false, "{f}");
    let (tx, mut rx) = mpsc::channel(9);
    let (t, m) = ia.responder_flujo("S", "U", tx).await.unwrap();
    assert!(t == "El sentido" && m.tokens == 7 && rx.recv().await.unwrap() == "El sen");
}

#[tokio::test]
async fn habla_como_openai_y_aprende_lo_que_no_aceptan() {
    let (url, visto) = servicio(|_, b| {
        let mal = |t: &str| (400, json!({"error": {"message": t}}).to_string());
        if b.get("temperature").is_some() {
            return mal("Unsupported value: 'temperature' does not support 0");
        }
        if b.get("response_format").is_some() {
            return mal("response_format json_schema is not supported by this model");
        }
        (200, json!({"model": "x-2026", "choices": [{"message": {"content": "<think>mm</think>```json\n{\"v\": []}\n```"}}], "usage": {"prompt_tokens": 9, "completion_tokens": 2}}).to_string())
    })
    .await;
    let ia = ia("openai", Formato::OpenAi, &url);
    assert!(ia.json_con_forma("S", "U", 50, forma()).await.unwrap()["v"].is_array());
    let v = visto.lock().unwrap().clone();
    assert_eq!(v.len(), 3); // con todo, sin temperatura y sin formato
    assert!(v[0].0["authorization"] == "Bearer k-1" && v[0].1["max_completion_tokens"] == 50 + PENSAR && v[0].1["response_format"]["json_schema"]["schema"] == forma());
    assert!(v[2].1["messages"][0]["content"].as_str().unwrap().contains("Tiene que seguir este esquema"));
    // la segunda vez ya lo sabe
    ia.json_con_forma("S", "U", 50, forma()).await.unwrap();
    assert_eq!(visto.lock().unwrap().len(), 4);
}

#[tokio::test]
async fn espera_si_esta_ocupado_y_explica_lo_que_no_tiene_arreglo() {
    let (url, visto) = servicio(|n, _| if n < 2 { (429, json!({"error": {"message": "slow down"}}).to_string()) } else { (200, json!({"choices": [{"message": {"content": "hola"}}]}).to_string()) }).await;
    assert_eq!(ia("openrouter", Formato::OpenAi, &url).responder("S", "U", false).await.unwrap(), "hola");
    let v = visto.lock().unwrap().clone();
    assert!(v.len() == 3 && v[0].1["provider"]["data_collection"] == "deny");
    let (url, visto) = servicio(|_, _| (401, json!({"error": {"message": "invalid key"}}).to_string())).await;
    let e = ia("openai", Formato::OpenAi, &url).json_corto("S", "U", 10).await.unwrap_err();
    assert!(e.contains("no aceptó la clave") && !e.contains("k-1") && !crate::ia::reintentable(&e), "{e}");
    assert_eq!(visto.lock().unwrap().len(), 1);
    let (url, visto) = servicio(|_, _| (429, json!({"error": {"message": "You exceeded your current quota"}}).to_string())).await;
    assert!(ia("openai", Formato::OpenAi, &url).responder("S", "U", false).await.unwrap_err().contains("saldo"));
    assert_eq!(visto.lock().unwrap().len(), 1);
}

#[tokio::test]
async fn sin_permiso_no_sale_nada() {
    let (url, visto) = servicio(|_, _| (200, "{}".into())).await;
    let ia = ia("openai", Formato::OpenAi, &url).con_permiso(|d| d.externo.then(|| "No".to_string()));
    let (tx, _rx) = mpsc::channel(1);
    assert!(ia.responder("S", "U", false).await.is_err() && ia.json_corto("S", "U", 5).await.is_err() && ia.responder_flujo("S", "U", tx).await.is_err());
    assert!(visto.lock().unwrap().is_empty());
}

/// Con un modelo de verdad: Ollama también habla los dos formatos. `cargo test --lib de_verdad -- --ignored`
#[tokio::test]
#[ignore]
async fn de_verdad() {
    let m = std::env::var("RAGIS_MODELO").unwrap_or("qwen3.5:4b-mlx".into());
    for (f, url) in [(Formato::OpenAi, "http://127.0.0.1:11434/v1"), (Formato::Claude, "http://127.0.0.1:11434")] {
        let ia = Ia::nuevo(reqwest::Client::new(), "http://127.0.0.1:11434", "", "").con_destino(Destino { id: "local".into(), formato: f, url: url.into(), clave: String::new(), externo: false }, &m);
        let e = json!({"type": "object", "required": ["capital"], "properties": {"capital": {"type": "string"}}});
        let v = ia.json_con_forma("Respondes en español.", "¿Cuál es la capital de Uruguay?", 60, e).await;
        println!("{f:?}: {v:?}");
        assert!(v.unwrap()["capital"].as_str().unwrap().contains("Montevideo"));
        let (tx, mut rx) = mpsc::channel(500);
        let r = ia.responder_flujo("Respondes en español, en una frase.", "¿Quién escribió «El hombre en busca de sentido»?", tx).await;
        println!("{f:?}: {r:?}; {} trozos", std::iter::from_fn(|| rx.try_recv().ok()).count());
        assert!(r.unwrap().0.contains("Frankl"));
        assert!(modelos(&ia).await.unwrap().contains(&m));
    }
}
