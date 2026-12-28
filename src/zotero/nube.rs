//! La API web de Zotero (versión 3): lee la biblioteca de la persona con su clave y escribe solo lo que ella aprobó. No borra
//! nada. Sin clave no se llama a nadie. <https://www.zotero.org/support/dev/web_api/v3/start>
use super::rutas;
use crate::util::{malo, externo, Res};
use reqwest::{Method, RequestBuilder, Response, StatusCode};
use serde_json::{json, Value};
use std::collections::HashMap;
use std::sync::Mutex;
use std::time::{Duration, Instant};

pub struct Nube {
    http: reqwest::Client,
    base: String,
    clave: String,
    /// Cuándo pidió Zotero que se volviera.
    espera: Mutex<Option<Instant>>,
}

pub struct Cuenta {
    pub usuario: i64,
    pub nombre: String,
    pub escribe: bool,
}

pub enum Cambio {
    /// La versión nueva del elemento.
    Hecho(i64),
    /// Alguien lo cambió en Zotero mientras tanto.
    YaEsOtro,
}

const PAGINA: usize = 100;
/// Más allá no se compara: una biblioteca así no cabe en una lista que se decide a mano.
const TOPE: usize = 50_000;
pub const POR_TANDA: usize = 50;
const ESPERA_MAXIMA: u64 = 120;

impl Nube {
    pub fn nueva(clave: &str) -> Res<Nube> {
        if clave.trim().is_empty() {
            return Err(malo("Falta tu clave de Zotero: ponla en Ajustes, Zotero."));
        }
        let http = reqwest::Client::builder()
            .user_agent(concat!("RAGIS/", env!("CARGO_PKG_VERSION"), " (local research library)"))
            .connect_timeout(Duration::from_secs(10))
            .timeout(Duration::from_secs(60))
            // la clave no se va detrás de una redirección
            .redirect(reqwest::redirect::Policy::none())
            .build()
            .map_err(|e| externo(e.to_string()))?;
        let base = std::env::var("RAGIS_ZOTERO").unwrap_or_else(|_| "https://api.zotero.org".into()).trim_end_matches('/').to_string();
        Ok(Nube { http, base, clave: clave.trim().into(), espera: Mutex::new(None) })
    }

    fn aplazar(&self, r: &Response, cabecera: &str, si_no: u64) {
        let s = r.headers().get(cabecera).and_then(|v| v.to_str().ok()).and_then(|v| v.trim().parse().ok()).unwrap_or(si_no).min(ESPERA_MAXIMA);
        if s > 0 {
            *self.espera.lock().unwrap_or_else(|e| e.into_inner()) = Some(Instant::now() + Duration::from_secs(s));
        }
    }

    /// Una petición cada vez, y esperando cuando Zotero lo pide.
    async fn pide(&self, metodo: Method, ruta: &str, con: impl Fn(RequestBuilder) -> RequestBuilder) -> Res<Response> {
        for intento in 0..4u32 {
            let hasta = self.espera.lock().unwrap_or_else(|e| e.into_inner()).take();
            if let Some(h) = hasta {
                tokio::time::sleep(h.saturating_duration_since(Instant::now())).await;
            }
            let p = self.http.request(metodo.clone(), format!("{}{ruta}", self.base)).header("Zotero-API-Version", "3").header("Zotero-API-Key", &self.clave);
            let r = con(p).send().await.map_err(|e| externo(if e.is_timeout() { "Zotero tardó demasiado en responder. Prueba dentro de un rato." } else { "No se pudo hablar con Zotero. Comprueba la conexión a internet." }))?;
            match r.status() {
                StatusCode::TOO_MANY_REQUESTS | StatusCode::SERVICE_UNAVAILABLE if intento < 3 => self.aplazar(&r, "retry-after", 2 << intento),
                StatusCode::FORBIDDEN | StatusCode::UNAUTHORIZED => return Err(malo("Zotero no acepta tu clave, o esa clave no deja hacer esto. Mira en zotero.org qué permisos tiene.")),
                s if s.is_server_error() || s == StatusCode::TOO_MANY_REQUESTS => return Err(externo("Zotero no puede atender ahora. Prueba dentro de un rato.")),
                _ => {
                    self.aplazar(&r, "backoff", 0);
                    return Ok(r);
                }
            }
        }
        Err(externo("Zotero no puede atender ahora. Prueba dentro de un rato."))
    }

    async fn json(&self, ruta: &str) -> Res<(Value, usize)> {
        let r = self.pide(Method::GET, ruta, |p| p).await?;
        if !r.status().is_success() {
            return Err(externo(format!("Zotero respondió {} y no dio la lista.", r.status().as_u16())));
        }
        let total = r.headers().get("total-results").and_then(|v| v.to_str().ok()).and_then(|v| v.parse().ok()).unwrap_or(0);
        Ok((r.json().await.map_err(|_| externo("Zotero respondió algo que no se entiende."))?, total))
    }

    pub async fn cuenta(&self) -> Res<Cuenta> {
        let (v, _) = self.json("/keys/current").await?;
        let suya = &v["access"]["user"];
        let usuario = v["userID"].as_i64().ok_or_else(|| externo("Zotero respondió algo que no se entiende."))?;
        if suya["library"] != true {
            return Err(malo("Esa clave no deja leer tu biblioteca de Zotero. Crea otra en zotero.org con «Allow library access»."));
        }
        Ok(Cuenta { usuario, nombre: v["username"].as_str().unwrap_or("").to_string(), escribe: suya["write"] == true })
    }

    async fn todo(&self, ruta: &str, avanzar: &(dyn Fn(usize, usize) -> bool + Send + Sync)) -> Res<Vec<Value>> {
        let mut v = vec![];
        loop {
            let (x, total) = self.json(&format!("{ruta}?format=json&limit={PAGINA}&start={}", v.len())).await?;
            let x = x.as_array().cloned().unwrap_or_default();
            let fin = x.is_empty();
            v.extend(x);
            if fin || v.len() >= total {
                return Ok(v);
            }
            if total > TOPE {
                return Err(malo("Esa biblioteca de Zotero es demasiado grande para compararla aquí (más de 50.000 elementos)."));
            }
            if !avanzar(v.len(), total) {
                return Err(malo("Comparación parada: no se cambió nada."));
            }
        }
    }

    /// Los elementos de la biblioteca personal, sin la papelera, y el nombre completo de cada colección.
    pub async fn biblioteca(&self, usuario: i64, avanzar: &(dyn Fn(usize, usize) -> bool + Send + Sync)) -> Res<(Vec<Value>, HashMap<String, String>)> {
        let colecciones = self.todo(&format!("/users/{usuario}/collections"), &|_, _| true).await?;
        let por_id = colecciones.iter().filter_map(|c| Some((c["key"].as_str()?.to_string(), (c["data"]["name"].as_str()?.to_string(), c["data"]["parentCollection"].as_str().map(String::from))))).collect();
        Ok((self.todo(&format!("/users/{usuario}/items/top"), avanzar).await?, rutas(&por_id)))
    }

    /// Un elemento como está ahora. `None`: ya no está.
    pub async fn elemento(&self, usuario: i64, clave: &str) -> Res<Option<Value>> {
        let r = self.pide(Method::GET, &format!("/users/{usuario}/items/{clave}?format=json"), |p| p).await?;
        if r.status() == StatusCode::NOT_FOUND {
            return Ok(None);
        }
        r.json().await.map(Some).map_err(|_| externo("Zotero respondió algo que no se entiende."))
    }

    /// Cambia los campos que se digan de un elemento, y ninguno más.
    pub async fn cambiar(&self, usuario: i64, clave: &str, version: i64, campos: &Value) -> Res<Cambio> {
        let r = self.pide(Method::PATCH, &format!("/users/{usuario}/items/{clave}"), |p| p.header("If-Unmodified-Since-Version", version).json(campos)).await?;
        match r.status() {
            s if s.is_success() => Ok(Cambio::Hecho(r.headers().get("last-modified-version").and_then(|v| v.to_str().ok()).and_then(|v| v.parse().ok()).unwrap_or(version))),
            StatusCode::PRECONDITION_FAILED | StatusCode::NOT_FOUND => Ok(Cambio::YaEsOtro),
            StatusCode::CONFLICT => Err(externo("La biblioteca de Zotero está ocupada. Prueba dentro de un rato.")),
            _ => Err(malo(format!("Zotero no aceptó el cambio: {}", breve(r).await))),
        }
    }

    /// Crea hasta 50 elementos. Por cada uno, su clave y su versión, o por qué no se pudo.
    pub async fn crear(&self, usuario: i64, elementos: &[Value]) -> Res<Vec<Result<(String, i64), String>>> {
        // si la respuesta se pierde y se repite, Zotero no los crea dos veces
        let seguro = &crate::auth::token()[..32];
        let r = self.pide(Method::POST, &format!("/users/{usuario}/items"), |p| p.header("Zotero-Write-Token", seguro).json(elementos)).await?;
        if !r.status().is_success() {
            return Err(malo(format!("Zotero no aceptó los elementos nuevos: {}", breve(r).await)));
        }
        let v: Value = r.json().await.map_err(|_| externo("Zotero respondió algo que no se entiende."))?;
        Ok((0..elementos.len())
            .map(|i| {
                let i = i.to_string();
                let x = &v["successful"][&i];
                match x["key"].as_str() {
                    Some(k) => Ok((k.to_string(), x["version"].as_i64().unwrap_or(0))),
                    None => Err(v["failed"][&i]["message"].as_str().unwrap_or("no dijo por qué").chars().take(200).collect()),
                }
            })
            .collect())
    }
}

async fn breve(r: Response) -> String {
    let s = r.status().as_u16();
    let t = r.text().await.unwrap_or_default();
    json!(t.chars().take(200).collect::<String>()).as_str().filter(|t| !t.trim().is_empty()).map(String::from).unwrap_or_else(|| s.to_string())
}
