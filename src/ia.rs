//! La IA: un solo sitio por el que pasa todo lo que RAGIS pide a un modelo, sea de este equipo o de un servicio. Aquí se
//! mira si está permitido y aquí se anota. Los vectores los calcula siempre este equipo (o el Ollama que se elija).
mod elegir;
mod ollama;
pub mod proveedores;
pub mod registro;
mod servicios;

use proveedores::Formato;
use serde_json::{json, Value};
use std::time::Duration;
use tokio::sync::mpsc;

/// Tiempos que informa Ollama al terminar una respuesta (segundos).
#[derive(Debug, Clone, Default, serde::Serialize)]
pub struct Metricas {
    /// Cargar el modelo en memoria (0 si ya estaba cargado).
    pub carga_s: f64,
    /// Leer la pregunta y los pasajes.
    pub lectura_s: f64,
    /// Escribir la respuesta.
    pub redaccion_s: f64,
    pub tokens: u64,
}

impl Metricas {
    fn de(v: &Value) -> Metricas {
        let s = |k: &str| (v[k].as_f64().unwrap_or(0.0) / 1e9 * 100.0).round() / 100.0;
        Metricas { carga_s: s("load_duration"), lectura_s: s("prompt_eval_duration"), redaccion_s: s("eval_duration"), tokens: v["eval_count"].as_u64().unwrap_or(0) }
    }
}

/// Cuánto tiempo pide RAGIS a Ollama que mantenga cargado cada modelo después de usarlo (por omisión, Ollama lo
/// descarga a los 5 minutos y la siguiente pregunta tiene que volver a cargarlo).
pub const MANTENER_CARGADO: &str = "30m";
/// Cuánto texto cabe en una petición a Ollama. El mismo en todas, para que no recargue el modelo.
const CONTEXTO: u32 = 8192;

/// ¿Merece la pena reintentar este error? No si falta el modelo, la petición es inválida o el programa no está abierto
/// (eso no se arregla en unos segundos: mejor decirlo enseguida).
pub fn reintentable(e: &str) -> bool {
    !["no está instalado", "400 Bad Request", "conexión rechazada", "no aceptó la clave", "no tiene saldo", "límite de peticiones", "no tiene el modelo", "se negó a responder", VETADO].iter().any(|x| e.contains(x))
}

/// El modelo contestó, pero no con el JSON que se le pidió.
pub const SIN_FORMATO: &str = "El modelo no devolvió una respuesta con el formato pedido.";
/// Así empieza todo motivo por el que algo no salió del equipo.
pub const VETADO: &str = "No se envió nada fuera de este equipo";

/// A quién se le pide.
#[derive(Clone, Debug)]
pub struct Destino {
    pub id: String,
    pub formato: Formato,
    pub url: String,
    pub clave: String,
    /// Lo que se le envía sale de este equipo.
    pub externo: bool,
}

impl Destino {
    pub fn nombre(&self) -> &str {
        proveedores::de(&self.id).map_or(&self.id, |p| p.nombre)
    }
}

/// Una petición, igual para todos.
struct Pedido<'a> {
    sistema: &'a str,
    usuario: &'a str,
    temperatura: f64,
    maximo: Option<u32>,
    /// `None`: texto. «json»: un objeto cualquiera. Un esquema: un objeto que lo sigue.
    forma: Option<Value>,
    /// La vez anterior no contestó con esa forma: se le dice también con palabras.
    insistir: bool,
    /// Pedir también la probabilidad de cada palabra (solo Ollama la da).
    puntuar: bool,
}

#[derive(Default)]
struct Dicho {
    texto: String,
    metricas: Metricas,
    tokens_entrada: u64,
    /// El modelo exacto que dijo el servicio.
    version: String,
    /// Lo que escribió, palabra a palabra, con las que pudo haber escrito.
    probabilidades: Value,
}

#[derive(Clone)]
pub struct Ia {
    /// El modelo que responde.
    pub modelo_chat: String,
    pub modelo_vectores: String,
    destino: Destino,
    /// El Ollama de los vectores.
    ollama: String,
    cliente: reqwest::Client,
    /// Por qué no se puede usar (falta aceptar que los datos salen, o el proyecto no lo permite).
    veto: Option<String>,
    veto_vectores: Option<String>,
    libro: Option<registro::Libro>,
    tarea: String,
    /// Anotar solo la huella de los textos (llevan datos de personas).
    sin_textos: bool,
}

impl Ia {
    /// Un Ollama, sin permisos ni registro: para medir y para las pruebas.
    pub fn nuevo(cliente: reqwest::Client, url: &str, chat: &str, vectores: &str) -> Self {
        let url = url.trim_end_matches('/').to_string();
        let externo = !proveedores::en_este_equipo(&url) || proveedores::de_la_nube(chat);
        Ia {
            modelo_chat: chat.into(),
            modelo_vectores: vectores.into(),
            destino: Destino { id: "ollama".into(), formato: Formato::Ollama, url: url.clone(), clave: String::new(), externo },
            ollama: url,
            cliente,
            veto: None,
            veto_vectores: None,
            libro: None,
            tarea: String::new(),
            sin_textos: false,
        }
    }

    pub fn con_destino(mut self, destino: Destino, modelo: &str) -> Self {
        self.destino = destino;
        self.modelo_chat = modelo.into();
        self
    }

    /// `veto(destino)`: por qué no se le puede enviar nada, si es que no se puede.
    pub fn con_permiso(mut self, veto: impl Fn(&Destino) -> Option<String>) -> Self {
        let vectores = Destino { id: "ollama".into(), formato: Formato::Ollama, url: self.ollama.clone(), clave: String::new(), externo: !proveedores::en_este_equipo(&self.ollama) };
        (self.veto, self.veto_vectores) = (veto(&self.destino), veto(&vectores));
        self
    }

    pub fn anotando(mut self, libro: registro::Libro, tarea: &str) -> Self {
        (self.libro, self.tarea) = (Some(libro), tarea.into());
        self
    }

    pub fn sin_textos(mut self, si: bool) -> Self {
        self.sin_textos |= si;
        self
    }

    pub fn destino(&self) -> &Destino {
        &self.destino
    }

    /// Todo lo que se pide pasa por aquí: permiso, envío y registro. Con `tx`, la respuesta va saliendo por partes.
    async fn pedir(&self, p: Pedido<'_>, tx: Option<&mpsc::Sender<String>>) -> Result<Dicho, String> {
        if let Some(v) = &self.veto {
            return Err(v.clone());
        }
        // todo lo que se pide pasa por aquí: lo que un artículo le diga a la máquina no le llega
        let (limpio, _) = crate::texto::ordenes::quitar(p.usuario);
        let p = Pedido { usuario: &limpio, ..p };
        let t0 = std::time::Instant::now();
        let mut apunte = Apunte(self.libro.clone().map(|l| {
            let llamada = registro::Llamada {
                fecha: crate::util::ahora(),
                tarea: self.tarea.clone(),
                proveedor: self.destino.id.clone(),
                modelo: self.modelo_chat.clone(),
                version: String::new(),
                externo: self.destino.externo,
                parametros: json!({"temperatura": p.temperatura, "maximo": p.maximo, "contexto": (self.destino.formato == Formato::Ollama).then_some(CONTEXTO), "forma": p.forma}).to_string(),
                sistema: p.sistema.into(),
                entrada: p.usuario.into(),
                salida: String::new(),
                tokens_entrada: 0,
                tokens_salida: 0,
                segundos: 0.0,
                error: "Se paró antes de que terminara de contestar.".into(),
                sin_textos: self.sin_textos,
            };
            (l, llamada)
        }));
        let r = match (self.destino.formato, tx) {
            (Formato::Ollama, None) => self.a_ollama(&p).await,
            (Formato::Ollama, Some(tx)) => self.a_ollama_flujo(&p, tx).await,
            (_, None) => servicios::pedir(self, &p).await,
            (_, Some(tx)) => servicios::pedir_flujo(self, &p, tx).await,
        };
        let d = r.as_ref().ok();
        let version = match d.map(|d| d.version.clone()).filter(|v| !v.is_empty()) {
            None if apunte.0.is_some() => self.version_instalada().await,
            v => v.unwrap_or_default(),
        };
        if let Some((l, mut x)) = apunte.0.take() {
            x.version = version;
            x.salida = d.map(|d| d.texto.clone()).unwrap_or_default();
            (x.tokens_entrada, x.tokens_salida) = (d.map_or(0, |d| d.tokens_entrada), d.map_or(0, |d| d.metricas.tokens));
            x.segundos = (t0.elapsed().as_secs_f64() * 100.0).round() / 100.0;
            x.error = r.as_ref().err().cloned().unwrap_or_default();
            l.anotar(x);
        }
        r
    }

    /// Los modelos que hay en Ollama.
    pub async fn modelos(&self) -> Result<Vec<String>, String> {
        let r = self
            .cliente
            .get(format!("{}/api/tags", self.ollama))
            .timeout(Duration::from_secs(5))
            .send()
            .await
            .map_err(|e| format!("Ollama no responde en {}: {}", self.ollama, sin_url(e)))?;
        let v: Value = r.json().await.map_err(|e| e.to_string())?;
        let mut m: Vec<String> = v["models"].as_array().map(|a| a.iter().filter_map(|m| m["name"].as_str().map(String::from)).collect()).unwrap_or_default();
        m.sort();
        Ok(m)
    }

    /// Los modelos que puede usar para responder el proveedor elegido.
    pub async fn modelos_de_respuesta(&self) -> Result<Vec<String>, String> {
        if self.destino.formato == Formato::Ollama { self.modelos().await } else { servicios::modelos(self).await }
    }

    /// Vectores de `textos`. Si Ollama responde «Compute error» (su proceso del modelo quedó en mal estado), descarga
    /// el modelo y lo intenta una vez más.
    pub async fn vectores(&self, textos: &[String]) -> Result<Vec<Vec<f32>>, String> {
        if let Some(v) = &self.veto_vectores {
            return Err(v.clone());
        }
        // dentro del programa si se puede: no desaloja al modelo que redacta
        if let Some(r) = crate::vectores::calcular(&self.cliente, &self.ollama, &self.modelo_vectores, textos).await {
            return r;
        }
        match self.vectores_una_vez(textos).await {
            Err(e) if e.contains("Compute error") => {
                crate::util::log("AVISO", &format!("Ollama: {e}; se recarga {} y se reintenta", self.modelo_vectores));
                self.descargar(&self.modelo_vectores).await;
                self.vectores_una_vez(textos).await
            }
            r => r,
        }
    }

    /// Respuesta completa. Con `json_modo`, el modelo devuelve un objeto JSON.
    pub async fn responder(&self, sistema: &str, usuario: &str, json_modo: bool) -> Result<String, String> {
        self.responder_con_metricas(sistema, usuario, json_modo).await.map(|x| x.0)
    }

    /// Respuesta corta en JSON, sin azar: para juzgar, clasificar o extraer. Mismo contexto que las respuestas, para
    /// que Ollama no recargue el modelo. Si el texto no es JSON, lo intenta una vez más.
    pub async fn json_corto(&self, sistema: &str, usuario: &str, maximo: u32) -> Result<Value, String> {
        self.json_con_forma(sistema, usuario, maximo, json!("json")).await
    }

    /// Como `json_corto`, pero la respuesta sigue por fuerza el esquema `forma`.
    pub async fn json_con_forma(&self, sistema: &str, usuario: &str, maximo: u32, forma: Value) -> Result<Value, String> {
        let mut sin_forma = false;
        for intento in 0..2 {
            // tras una respuesta sin JSON, más sitio y otra redacción: casi siempre es que no le cupo, y con temperatura 0 repetiría lo mismo
            let p = Pedido { sistema, usuario, temperatura: if sin_forma { 0.3 } else { 0.0 }, maximo: Some(if sin_forma { maximo * 2 } else { maximo }), forma: Some(forma.clone()), insistir: sin_forma, puntuar: false };
            match self.pedir(p, None).await {
                Ok(d) => {
                    if let Some(j) = json_de(&d.texto) {
                        return Ok(j);
                    }
                    sin_forma = true;
                }
                Err(e) if intento == 0 && reintentable(&e) => tokio::time::sleep(Duration::from_secs(2)).await,
                Err(e) => return Err(e),
            }
        }
        Err(SIN_FORMATO.into())
    }

    /// Como `responder`, con los tiempos.
    pub async fn responder_con_metricas(&self, sistema: &str, usuario: &str, json_modo: bool) -> Result<(String, Metricas), String> {
        let d = self.pedir(Pedido { sistema, usuario, temperatura: 0.2, maximo: None, forma: json_modo.then(|| json!("json")), insistir: false, puntuar: false }, None).await?;
        if d.texto.is_empty() {
            return Err("El modelo no devolvió texto.".into());
        }
        Ok((d.texto, d.metricas))
    }

    /// `responder_con_metricas` con hasta `intentos` intentos ante fallos pasajeros de Ollama (memoria, tiempo de
    /// espera, conexión), esperando 3 s y luego 8 s. `aviso(intento, motivo)` se llama antes de cada reintento.
    pub async fn responder_reintentando(&self, sistema: &str, usuario: &str, intentos: u32, aviso: impl Fn(u32, &str)) -> Result<(String, Metricas, u32), String> {
        let mut n = 1;
        loop {
            match self.responder_con_metricas(sistema, usuario, false).await {
                Ok((t, m)) => return Ok((t, m, n - 1)),
                Err(e) if n < intentos && reintentable(&e) => {
                    aviso(n, &e);
                    if e.contains("Compute error") {
                        self.descargar(&self.modelo_chat).await;
                    }
                    tokio::time::sleep(Duration::from_secs(if n == 1 { 3 } else { 8 })).await;
                    n += 1;
                }
                Err(e) => return Err(if n > 1 { format!("{e} (tras {n} intentos)") } else { e }),
            }
        }
    }

    /// Respuesta por partes: cada trozo va por `tx` en cuanto llega. Devuelve el texto completo.
    pub async fn responder_flujo(&self, sistema: &str, usuario: &str, tx: mpsc::Sender<String>) -> Result<(String, Metricas), String> {
        let d = self.pedir(Pedido { sistema, usuario, temperatura: 0.2, maximo: None, forma: None, insistir: false, puntuar: false }, Some(&tx)).await?;
        if d.texto.is_empty() {
            return Err("El modelo no devolvió texto.".into());
        }
        Ok((d.texto, d.metricas))
    }
}

/// La llamada que se está haciendo. Si se cancela a mitad, lo que ya salió queda anotado igual.
struct Apunte(Option<(registro::Libro, registro::Llamada)>);

impl Drop for Apunte {
    fn drop(&mut self) {
        if let Some((l, x)) = self.0.take() {
            l.anotar(x);
        }
    }
}

/// Quita de un flujo el razonamiento `<think>…</think>` que algunos modelos escriben; las marcas pueden llegar partidas.
#[derive(Default)]
struct SinPensar {
    pensando: bool,
    /// Un posible principio de marca que aún no se sabe si lo es.
    cola: String,
}

impl SinPensar {
    fn pasar(&mut self, trozo: &str) -> String {
        let mut resto = std::mem::take(&mut self.cola) + trozo;
        let mut sale = String::new();
        loop {
            let marca = if self.pensando { "</think>" } else { "<think>" };
            if let Some(i) = resto.find(marca) {
                if !self.pensando {
                    sale.push_str(&resto[..i]);
                }
                resto = resto[i + marca.len()..].to_string();
                self.pensando = !self.pensando;
                continue;
            }
            let parcial = (1..marca.len()).rev().find(|n| resto.ends_with(&marca[..*n])).unwrap_or(0);
            let corte = resto.len() - parcial;
            if !self.pensando {
                sale.push_str(&resto[..corte]);
            }
            self.cola = resto[corte..].to_string();
            return sale;
        }
    }
}

/// Mensaje de reqwest sin repetir la URL completa.
fn sin_url(e: reqwest::Error) -> String {
    if e.is_connect() {
        "conexión rechazada (¿está abierto?)".into()
    } else if e.is_timeout() {
        "tiempo de espera agotado".into()
    } else {
        e.without_url().to_string()
    }
}

pub fn sin_pensamiento(t: &str) -> String {
    let t = t.trim();
    match (t.find("<think>"), t.find("</think>")) {
        (Some(a), Some(b)) if b > a => format!("{}{}", &t[..a], &t[b + 8..]).trim().to_string(),
        _ => t.to_string(),
    }
}

/// Primer objeto JSON dentro de un texto («```json {…} ```» incluido).
pub fn json_de(t: &str) -> Option<Value> {
    let a = t.find('{')?;
    let b = t.rfind('}')?;
    serde_json::from_str(&t[a..=b]).ok()
}

#[cfg(test)]
mod pruebas {
    use super::*;

    #[test]
    fn limpieza() {
        assert_eq!(sin_pensamiento("<think>x</think> Hola"), "Hola");
        assert_eq!(json_de("```json\n{\"decision\": \"incluir\"}\n```").unwrap()["decision"], "incluir");
        assert!(json_de("nada").is_none());
        let mut f = SinPensar::default();
        let v: String = ["Ho", "la<th", "ink>secreto</", "think> mun", "do <b", ">"].iter().map(|x| f.pasar(x)).collect();
        assert_eq!(v, "Hola mundo <b>");
    }

    /// Un Ollama que escribe media frase y cuelga; si `espera`, se queda callado.
    async fn a_medias(espera: bool) -> String {
        use tokio::io::{AsyncReadExt, AsyncWriteExt};
        let l = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
        let url = format!("http://{}", l.local_addr().unwrap());
        tokio::spawn(async move {
            while let Ok((mut s, _)) = l.accept().await {
                tokio::spawn(async move {
                    let _ = s.read(&mut [0; 65536]).await;
                    let _ = s.write_all(b"HTTP/1.1 200 OK\r\nconnection: close\r\n\r\n{\"message\":{\"content\":\"El alfa fue\"}}\n").await;
                    if espera {
                        tokio::time::sleep(std::time::Duration::from_secs(30)).await;
                    }
                });
            }
        });
        url
    }

    #[tokio::test]
    async fn media_respuesta_no_es_una_respuesta() {
        let ia = Ia::nuevo(reqwest::Client::new(), &a_medias(false).await, "m", "v");
        let (tx, mut rx) = mpsc::channel(8);
        let r = ia.responder_flujo("s", "u", tx).await;
        assert!(r.as_ref().is_err_and(|e| e.contains("Se cortó") && reintentable(e)), "{r:?}");
        assert_eq!(rx.recv().await.as_deref(), Some("El alfa fue"));
    }

    /// Lo que ya salió queda en el registro aunque se pare a mitad.
    #[tokio::test]
    async fn lo_que_se_para_tambien_se_anota() {
        let con = crate::db::de_prueba("registro_ia");
        let ruta = std::path::PathBuf::from(con.path().unwrap());
        let libro = registro::Libro::abrir(ruta, Default::default());
        let ia = Ia::nuevo(reqwest::Client::new(), &a_medias(true).await, "m", "v").anotando(libro.clone(), "Preguntar");
        let (tx, mut rx) = mpsc::channel(8);
        let h = tokio::spawn(async move { ia.responder_flujo("s", "¿Qué alfa tuvo?", tx).await });
        assert_eq!(rx.recv().await.as_deref(), Some("El alfa fue"));
        h.abort();
        let _ = h.await;
        libro.al_dia();
        let v = registro::todas(&con, true).unwrap();
        assert!(v.len() == 1 && v[0]["error"].as_str().unwrap().contains("Se paró") && v[0].to_string().contains("¿Qué alfa tuvo?"), "{v:?}");
    }
}
