//! Lo que es solo de Ollama: sus peticiones, sus vectores, cargar y soltar modelos.
use super::proveedores::Formato;
use super::{sin_pensamiento, sin_url, Dicho, Ia, Metricas, Pedido, SinPensar, CONTEXTO, MANTENER_CARGADO};
use futures_util::StreamExt;
use serde_json::{json, Value};
use std::time::Duration;
use tokio::sync::mpsc;

impl Ia {
    /// La huella del modelo que hay en Ollama: con el mismo nombre puede haber otro modelo el mes que viene.
    pub(super) async fn version_instalada(&self) -> String {
        static VISTAS: std::sync::Mutex<Vec<(String, String, i64)>> = std::sync::Mutex::new(Vec::new());
        if self.destino.formato != Formato::Ollama {
            return String::new();
        }
        let (clave, ahora) = (format!("{}|{}", self.destino.url, self.modelo_chat), crate::util::ahora());
        if let Some(v) = VISTAS.lock().ok().and_then(|g| g.iter().find(|x| x.0 == clave && ahora - x.2 < 3600).map(|x| x.1.clone())) {
            return v;
        }
        let v = async { self.cliente.get(format!("{}/api/tags", self.destino.url)).timeout(Duration::from_secs(5)).send().await.ok()?.json::<Value>().await.ok() }.await.unwrap_or_default();
        let d = v["models"].as_array().and_then(|a| a.iter().find(|m| m["name"] == self.modelo_chat.as_str())?["digest"].as_str().map(|d| d.chars().take(16).collect::<String>())).unwrap_or_default();
        if let Ok(mut g) = VISTAS.lock() {
            g.retain(|x| x.0 != clave);
            g.push((clave, d.clone(), ahora));
        }
        d
    }

    pub(super) async fn post(&self, base: &str, ruta: &str, cuerpo: &Value) -> Result<reqwest::Response, String> {
        let r = self
            .cliente
            .post(format!("{base}{ruta}"))
            .json(cuerpo)
            .timeout(Duration::from_secs(600))
            .send()
            .await
            .map_err(|e| format!("No se pudo conectar con Ollama en {base}: {}", sin_url(e)))?;
        if !r.status().is_success() {
            let estado = r.status();
            let v: Value = r.json().await.unwrap_or_default();
            let detalle = v.get("error").and_then(Value::as_str).unwrap_or("");
            if detalle.contains("not found") {
                return Err(format!("El modelo no está instalado en Ollama ({detalle}). Instálalo con «ollama pull» o elige otro en Ajustes."));
            }
            return Err(format!("Ollama respondió {estado}: {detalle}"));
        }
        Ok(r)
    }

    /// Pide a Ollama que descargue un modelo de memoria (la próxima petición lo vuelve a cargar).
    pub async fn descargar(&self, modelo: &str) {
        let (ruta, cuerpo) = if modelo == self.modelo_vectores {
            ("/api/embed", json!({"model": modelo, "input": [], "keep_alive": 0}))
        } else if self.destino.formato == Formato::Ollama {
            ("/api/generate", json!({"model": modelo, "keep_alive": 0}))
        } else {
            return;
        };
        let _ = self.cliente.post(format!("{}{ruta}", self.ollama)).json(&cuerpo).timeout(Duration::from_secs(30)).send().await;
        tokio::time::sleep(Duration::from_secs(2)).await;
    }

    /// Carga el modelo de respuestas en memoria, para que la primera pregunta no espere. No hace nada si ya está.
    pub async fn precalentar(&self) {
        if self.destino.formato != Formato::Ollama || self.veto.is_some() {
            return;
        }
        let cuerpo = json!({"model": self.modelo_chat, "keep_alive": MANTENER_CARGADO, "options": {"num_ctx": CONTEXTO}});
        let _ = self.cliente.post(format!("{}/api/generate", self.destino.url)).json(&cuerpo).timeout(Duration::from_secs(120)).send().await;
    }

    pub(super) async fn vectores_una_vez(&self, textos: &[String]) -> Result<Vec<Vec<f32>>, String> {
        let v: Value = self
            .post(&self.ollama, "/api/embed", &json!({"model": self.modelo_vectores, "input": textos, "truncate": true, "keep_alive": MANTENER_CARGADO}))
            .await?
            .json()
            .await
            .map_err(|e| format!("Respuesta de Ollama no válida: {e}"))?;
        let lista = v["embeddings"].as_array().ok_or("Ollama no devolvió vectores")?;
        let sal: Vec<Vec<f32>> = lista
            .iter()
            .map(|e| e.as_array().map(|a| a.iter().map(|x| x.as_f64().unwrap_or(0.0) as f32).collect()).unwrap_or_default())
            .collect();
        if sal.len() != textos.len() || sal.iter().any(|x| x.is_empty()) {
            return Err("Ollama devolvió un número de vectores distinto del pedido.".into());
        }
        Ok(sal)
    }

    fn cuerpo_chat(&self, p: &Pedido<'_>, flujo: bool) -> Value {
        let mut c = json!({
            "model": self.modelo_chat, "stream": flujo, "think": false, "keep_alive": MANTENER_CARGADO,
            "options": {"temperature": p.temperatura, "num_ctx": CONTEXTO},
            "messages": [{"role": "system", "content": p.sistema}, {"role": "user", "content": p.usuario}]
        });
        if let Some(n) = p.maximo {
            c["options"]["num_predict"] = json!(n);
        }
        if let Some(f) = &p.forma {
            c["format"] = f.clone();
        }
        if p.puntuar {
            (c["logprobs"], c["top_logprobs"]) = (json!(true), json!(10));
        }
        c
    }

    pub(super) async fn a_ollama(&self, p: &Pedido<'_>) -> Result<Dicho, String> {
        let v: Value = self.post(&self.destino.url, "/api/chat", &self.cuerpo_chat(p, false)).await?.json().await.map_err(|e| format!("Respuesta de Ollama no válida: {e}"))?;
        Ok(Dicho { texto: sin_pensamiento(v["message"]["content"].as_str().unwrap_or("")), metricas: Metricas::de(&v), tokens_entrada: v["prompt_eval_count"].as_u64().unwrap_or(0), version: String::new(), probabilidades: v["logprobs"].clone() })
    }

    pub(super) async fn a_ollama_flujo(&self, p: &Pedido<'_>, tx: &mpsc::Sender<String>) -> Result<Dicho, String> {
        let mut flujo = self.post(&self.destino.url, "/api/chat", &self.cuerpo_chat(p, true)).await?.bytes_stream();
        let (mut pendiente, mut filtro) = (Vec::<u8>::new(), SinPensar::default());
        let (mut d, mut entera) = (Dicho::default(), false);
        while let Some(trozo) = flujo.next().await {
            pendiente.extend_from_slice(&trozo.map_err(|e| format!("Se cortó la respuesta de Ollama: {}", sin_url(e)))?);
            while let Some(fin) = pendiente.iter().position(|b| *b == b'\n') {
                let linea: Vec<u8> = pendiente.drain(..=fin).collect();
                let Ok(v) = serde_json::from_slice::<Value>(&linea) else { continue };
                if let Some(e) = v.get("error").and_then(Value::as_str) {
                    return Err(format!("Ollama: {e}"));
                }
                if v["done"].as_bool() == Some(true) {
                    entera = true;
                    d.metricas = Metricas::de(&v);
                    d.tokens_entrada = v["prompt_eval_count"].as_u64().unwrap_or(0);
                }
                let mut parte = filtro.pasar(v["message"]["content"].as_str().unwrap_or(""));
                if d.texto.is_empty() {
                    parte = parte.trim_start().to_string();
                }
                if !parte.is_empty() {
                    d.texto.push_str(&parte);
                    if tx.send(parte).await.is_err() {
                        return Ok(d); // el navegador cerró la conexión
                    }
                }
            }
        }
        if !entera {
            return Err("Se cortó la respuesta de Ollama antes de terminar.".into());
        }
        d.texto = d.texto.trim().into();
        Ok(d)
    }
}
