//! Los dos formatos que hablan los demás programas y servicios: el de OpenAI (`/chat/completions`) y el de Claude
//! (`/v1/messages`). No todos aceptan lo mismo: si uno rechaza un parámetro, se quita, se recuerda y se repite.
use super::proveedores::Formato;
use super::{sin_url, Dicho, Ia, Metricas, Pedido, SinPensar};
use futures_util::StreamExt;
use serde_json::{json, Value};
use std::collections::HashMap;
use std::sync::Mutex;
use std::time::{Duration, Instant};
use tokio::sync::mpsc;

/// Versión de la API de Claude con la que está escrito este cliente.
const VERSION_CLAUDE: &str = "2026-10-21";
/// Sitio de más para los modelos que piensan antes de contestar: lo que piensan cuenta en el límite.
const PENSAR: u32 = 4000;

/// Lo que un modelo no acepta, aprendido de sus errores.
#[derive(Clone, Copy, Default, Debug, PartialEq)]
struct Manias {
    sin_temperatura: bool,
    sin_forma: bool,
    sin_esfuerzo: bool,
    limite_antiguo: bool,
}

static MANIAS: Mutex<Option<HashMap<String, Manias>>> = Mutex::new(None);

/// Qué quitar tras un rechazo. `None`: el error no es de un parámetro.
fn aprender(m: Manias, error: &str, con_forma: bool) -> Option<Manias> {
    let e = error.to_lowercase();
    let mut n = m;
    if e.contains("temperature") || e.contains("sampling") {
        n.sin_temperatura = true;
    } else if e.contains("effort") {
        n.sin_esfuerzo = true;
    } else if e.contains("max_completion_tokens") && !m.limite_antiguo {
        n.limite_antiguo = true;
    } else if con_forma {
        n.sin_forma = true;
    }
    (n != m).then_some(n)
}

/// El esquema como lo pide Claude: objetos cerrados y sin límites de tamaño, que comprueba el programa.
fn cerrado(v: &Value) -> Value {
    match v {
        Value::Object(o) => {
            let mut n: serde_json::Map<String, Value> = o
                .iter()
                .filter(|(k, v)| !matches!(k.as_str(), "maxItems" | "minimum" | "maximum" | "minLength" | "maxLength") && !(*k == "minItems" && v.as_i64() > Some(1)))
                .map(|(k, v)| (k.clone(), if k == "enum" { v.clone() } else { cerrado(v) }))
                .collect();
            if o.get("type").and_then(Value::as_str) == Some("object") {
                n.insert("additionalProperties".into(), json!(false));
            }
            Value::Object(n)
        }
        Value::Array(a) => Value::Array(a.iter().map(cerrado).collect()),
        x => x.clone(),
    }
}

fn cuerpo(ia: &Ia, p: &Pedido, m: Manias, flujo: bool) -> Value {
    // «json» a secas: no hay esquema, basta con pedirlo
    let esquema = p.forma.as_ref().filter(|f| f.is_object());
    let mut sistema = p.sistema.to_string();
    if p.forma.is_some() && (esquema.is_none() || m.sin_forma || p.insistir) {
        sistema.push_str("\n\nResponde solo con un objeto JSON, sin texto alrededor.");
        if let Some(e) = esquema {
            sistema.push_str(&format!(" Tiene que seguir este esquema: {e}"));
        }
    }
    if ia.destino.formato == Formato::Claude {
        let mut c = json!({"model": ia.modelo_chat, "max_tokens": p.maximo.map_or(12_000, |x| x + PENSAR), "stream": flujo, "system": sistema, "messages": [{"role": "user", "content": p.usuario}]});
        let mut salida = json!({});
        if p.forma.is_some() && !m.sin_esfuerzo {
            salida["effort"] = json!("low");
        }
        if let (Some(e), false) = (esquema, m.sin_forma) {
            salida["format"] = json!({"type": "json_schema", "schema": cerrado(e)});
        }
        if salida.as_object().is_some_and(|o| !o.is_empty()) {
            c["output_config"] = salida;
        }
        return c;
    }
    let mut c = json!({"model": ia.modelo_chat, "stream": flujo, "messages": [{"role": "system", "content": sistema}, {"role": "user", "content": p.usuario}]});
    if !m.sin_temperatura {
        c["temperature"] = json!(p.temperatura);
    }
    if let Some(n) = p.maximo {
        c[if ia.destino.id == "openai" && !m.limite_antiguo { "max_completion_tokens" } else { "max_tokens" }] = json!(n + PENSAR);
    }
    if let (Some(e), false) = (esquema, m.sin_forma) {
        c["response_format"] = json!({"type": "json_schema", "json_schema": {"name": "respuesta", "strict": false, "schema": e}});
    }
    if ia.destino.id == "openrouter" {
        c["provider"] = json!({"data_collection": "deny"});
    }
    if flujo {
        c["stream_options"] = json!({"include_usage": true});
    }
    c
}

fn con_clave(ia: &Ia, r: reqwest::RequestBuilder) -> reqwest::RequestBuilder {
    let k = &ia.destino.clave;
    match (ia.destino.formato, k.is_empty()) {
        (Formato::Claude, vacia) => {
            let r = r.header("anthropic-version", VERSION_CLAUDE);
            if vacia { r } else { r.header("x-api-key", k) }
        }
        (_, false) => r.bearer_auth(k),
        _ => r,
    }
}

fn ruta(ia: &Ia, final_: &str) -> String {
    format!("{}{}{final_}", ia.destino.url, if ia.destino.formato == Formato::Claude { "/v1" } else { "" })
}

/// Un error del servicio, dicho para que se sepa qué hacer.
fn explicar(ia: &Ia, estado: u16, detalle: &str) -> String {
    let n = ia.destino.nombre();
    let d: String = detalle.chars().take(300).collect();
    match estado {
        401 | 403 => format!("{n} no aceptó la clave (error {estado}). Revísala en Ajustes, Modelos. {d}"),
        402 => format!("La cuenta de {n} no tiene saldo. {d}"),
        404 => format!("{n} no tiene el modelo «{}» o la dirección no es la suya. {d}", ia.modelo_chat),
        413 => format!("El texto es demasiado largo para {n}. {d}"),
        429 => format!("{n} pide esperar: se llegó al límite de peticiones o de saldo. {d}"),
        500.. => format!("{n} no está disponible ahora (error {estado}). {d}"),
        _ => format!("{n} respondió con el error {estado}: {d}"),
    }
}

/// Lo envía. Espera y repite si el servicio está ocupado, y quita lo que no acepta.
async fn enviar(ia: &Ia, p: &Pedido<'_>, flujo: bool) -> Result<reqwest::Response, String> {
    let llave = format!("{}|{}", ia.destino.url, ia.modelo_chat);
    let final_ = if ia.destino.formato == Formato::Claude { "/messages" } else { "/chat/completions" };
    let mut m = MANIAS.lock().ok().and_then(|g| g.as_ref().and_then(|x| x.get(&llave).copied())).unwrap_or_default();
    let mut esperas = [2u64, 8, 20].into_iter();
    loop {
        let r = con_clave(ia, ia.cliente.post(ruta(ia, final_)))
            .json(&cuerpo(ia, p, m, flujo))
            .timeout(Duration::from_secs(600))
            .send()
            .await
            .map_err(|e| format!("No se pudo conectar con {} en {}: {}", ia.destino.nombre(), ia.destino.url, sin_url(e)))?;
        let estado = r.status().as_u16();
        if estado < 400 {
            return Ok(r);
        }
        let pide: Option<u64> = r.headers().get("retry-after").and_then(|v| v.to_str().ok()?.parse().ok());
        let t = r.text().await.unwrap_or_default();
        let v: Value = serde_json::from_str(&t).unwrap_or_default();
        let detalle = v["error"]["message"].as_str().or(v["error"].as_str()).or(v[0]["error"]["message"].as_str()).unwrap_or(&t).to_string();
        if matches!(estado, 400 | 422) {
            if let Some(n) = aprender(m, &detalle, p.forma.as_ref().is_some_and(Value::is_object)) {
                m = n;
                if let Ok(mut g) = MANIAS.lock() {
                    g.get_or_insert_default().insert(llave.clone(), m);
                }
                continue;
            }
        }
        // sin saldo también responde 429: esperar no lo arregla
        if matches!(estado, 429 | 500 | 502 | 503 | 529) && !detalle.to_lowercase().contains("quota") {
            if let Some(s) = esperas.next() {
                tokio::time::sleep(Duration::from_secs(pide.unwrap_or(s).min(60))).await;
                continue;
            }
        }
        return Err(explicar(ia, estado, &detalle));
    }
}

const NEGADO: &str = "El modelo se negó a responder a esto.";

pub(super) async fn pedir(ia: &Ia, p: &Pedido<'_>) -> Result<Dicho, String> {
    let t0 = Instant::now();
    let v: Value = enviar(ia, p, false).await?.json().await.map_err(|e| format!("Respuesta de {} no válida: {}", ia.destino.nombre(), sin_url(e)))?;
    let (texto, negado) = if ia.destino.formato == Formato::Claude {
        (v["content"].as_array().map(|a| a.iter().filter_map(|b| b["text"].as_str()).collect::<String>()).unwrap_or_default(), v["stop_reason"] == "refusal")
    } else {
        let m = &v["choices"][0]["message"];
        (m["content"].as_str().unwrap_or("").to_string(), m["refusal"].is_string())
    };
    if negado {
        return Err(NEGADO.into());
    }
    let u = &v["usage"];
    let n = |a: &str, b: &str| u[a].as_u64().or(u[b].as_u64()).unwrap_or(0);
    Ok(Dicho {
        texto: super::sin_pensamiento(&texto),
        metricas: Metricas { redaccion_s: (t0.elapsed().as_secs_f64() * 100.0).round() / 100.0, tokens: n("output_tokens", "completion_tokens"), ..Default::default() },
        tokens_entrada: n("input_tokens", "prompt_tokens"),
        version: v["model"].as_str().unwrap_or("").into(),
        ..Default::default()
    })
}

/// Lo que trae un trozo del flujo: texto nuevo, y si es el último, lo gastado.
#[derive(Default)]
struct Trozo {
    texto: String,
    entrada: u64,
    salida: u64,
    version: String,
    error: Option<String>,
}

fn leer_trozo(formato: Formato, v: &Value) -> Trozo {
    let error = v["error"]["message"].as_str().map(String::from);
    if formato == Formato::Claude {
        let u = if v["type"] == "message_start" { &v["message"]["usage"] } else { &v["usage"] };
        return Trozo {
            texto: v["delta"]["text"].as_str().unwrap_or("").into(),
            entrada: u["input_tokens"].as_u64().unwrap_or(0),
            salida: u["output_tokens"].as_u64().unwrap_or(0),
            version: v["message"]["model"].as_str().unwrap_or("").into(),
            error: error.or_else(|| (v["delta"]["stop_reason"] == "refusal").then(|| NEGADO.into())),
        };
    }
    Trozo {
        texto: v["choices"][0]["delta"]["content"].as_str().unwrap_or("").into(),
        entrada: v["usage"]["prompt_tokens"].as_u64().unwrap_or(0),
        salida: v["usage"]["completion_tokens"].as_u64().unwrap_or(0),
        version: v["model"].as_str().unwrap_or("").into(),
        error,
    }
}

pub(super) async fn pedir_flujo(ia: &Ia, p: &Pedido<'_>, tx: &mpsc::Sender<String>) -> Result<Dicho, String> {
    let mut lectura = 0.0;
    let t0 = Instant::now();
    let mut flujo = enviar(ia, p, true).await?.bytes_stream();
    let (mut pendiente, mut filtro) = (Vec::<u8>::new(), SinPensar::default());
    let mut d = Dicho::default();
    'todo: while let Some(b) = flujo.next().await {
        pendiente.extend_from_slice(&b.map_err(|e| format!("Se cortó la respuesta de {}: {}", ia.destino.nombre(), sin_url(e)))?);
        while let Some(fin) = pendiente.iter().position(|b| *b == b'\n') {
            let linea: Vec<u8> = pendiente.drain(..=fin).collect();
            let linea = String::from_utf8_lossy(&linea);
            let Some(v) = linea.trim().strip_prefix("data:").and_then(|x| serde_json::from_str::<Value>(x.trim()).ok()) else { continue };
            let t = leer_trozo(ia.destino.formato, &v);
            if let Some(e) = t.error {
                return Err(if e == NEGADO { e } else { format!("{}: {e}", ia.destino.nombre()) });
            }
            d.tokens_entrada = d.tokens_entrada.max(t.entrada);
            d.metricas.tokens = d.metricas.tokens.max(t.salida);
            if !t.version.is_empty() {
                d.version = t.version;
            }
            let parte = filtro.pasar(&t.texto);
            if !parte.is_empty() {
                if d.texto.is_empty() {
                    lectura = t0.elapsed().as_secs_f64();
                }
                d.texto.push_str(&parte);
                if tx.send(parte).await.is_err() {
                    break 'todo; // el navegador cerró la conexión
                }
            }
        }
    }
    let dos = |x: f64| (x * 100.0).round() / 100.0;
    (d.metricas.lectura_s, d.metricas.redaccion_s) = (dos(lectura), dos(t0.elapsed().as_secs_f64() - lectura));
    d.texto = d.texto.trim().into();
    Ok(d)
}

/// Los modelos que ofrece el servicio con esta clave.
pub(super) async fn modelos(ia: &Ia) -> Result<Vec<String>, String> {
    let mut url = ruta(ia, "/models");
    if ia.destino.formato == Formato::Claude {
        url.push_str("?limit=1000");
    }
    let r = con_clave(ia, ia.cliente.get(url)).timeout(Duration::from_secs(15)).send().await.map_err(|e| format!("No se pudo conectar con {} en {}: {}", ia.destino.nombre(), ia.destino.url, sin_url(e)))?;
    let estado = r.status().as_u16();
    let t = r.text().await.unwrap_or_default();
    let v: Value = serde_json::from_str(&t).unwrap_or_default();
    if estado >= 400 {
        return Err(explicar(ia, estado, v["error"]["message"].as_str().unwrap_or("")));
    }
    let lista = v["data"].as_array().ok_or_else(|| format!("{} no devolvió su lista de modelos: puede que la dirección no sea la correcta.", ia.destino.nombre()))?;
    let mut m: Vec<String> = lista.iter().filter_map(|x| x["id"].as_str().map(|s| s.trim_start_matches("models/").to_string())).collect();
    m.sort();
    m.dedup();
    Ok(m)
}

#[cfg(test)]
mod pruebas;
