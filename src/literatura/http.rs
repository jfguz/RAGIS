//! Cliente común para las bases externas: ritmo de peticiones por base, reintentos, tiempo máximo, caché y errores
//! claros. Nunca se registra una clave ni un correo: `url_segura` los tapa.
use super::cache::Cache;
use super::Fuente;
use reqwest::header::{HeaderMap, RETRY_AFTER};
use std::collections::HashMap;
use std::sync::Mutex;
use std::time::{Duration, Instant};

/// Parámetros cuyo valor nunca debe verse en registros ni en mensajes.
const SECRETOS: [&str; 5] = ["api_key", "email", "mailto", "key", "x-api-key"];

/// Direcciones base de cada servicio (se pueden cambiar con variables de entorno para las pruebas).
#[derive(Clone, Debug)]
pub struct Urls {
    pub openalex: String,
    pub crossref: String,
    pub pubmed: String,
    pub europepmc: String,
    pub doaj: String,
    pub arxiv: String,
    pub scopus: String,
    pub wos: String,
    pub openlibrary: String,
    pub datacite: String,
    pub unpaywall: String,
    pub doiorg: String,
}

impl Urls {
    pub fn desde_entorno() -> Urls {
        let v = |n: &str, d: &str| std::env::var(n).map(|x| x.trim_end_matches('/').to_string()).unwrap_or_else(|_| d.to_string());
        Urls {
            openalex: v("RAGIS_OPENALEX", "https://api.openalex.org"),
            crossref: v("RAGIS_CROSSREF", "https://api.crossref.org"),
            pubmed: v("RAGIS_PUBMED", "https://eutils.ncbi.nlm.nih.gov/entrez/eutils"),
            europepmc: v("RAGIS_EUROPEPMC", "https://www.ebi.ac.uk/europepmc/webservices/rest"),
            doaj: v("RAGIS_DOAJ", "https://doaj.org/api"),
            arxiv: v("RAGIS_ARXIV", "https://export.arxiv.org/api"),
            scopus: v("RAGIS_SCOPUS", "https://api.elsevier.com"),
            wos: v("RAGIS_WOS", "https://api.clarivate.com/apis/wos-starter/v1"),
            openlibrary: v("RAGIS_OPENLIBRARY", "https://openlibrary.org"),
            datacite: v("RAGIS_DATACITE", "https://api.datacite.org"),
            unpaywall: v("RAGIS_UNPAYWALL", "https://api.unpaywall.org/v2"),
            doiorg: v("RAGIS_DOIORG", "https://doi.org"),
        }
    }
}

/// Qué salió mal con una base (mensajes pensados para el usuario).
#[derive(Debug, Clone, PartialEq)]
pub enum ErrorFuente {
    Red(String),
    Tiempo(u64),
    Limitada { reintentar_en: Option<u64> },
    SinClave,
    NoEncontrado,
    Respuesta(String),
    /// El modo sin red está activado: no se consulta nada fuera del equipo.
    SinRed,
}

impl ErrorFuente {
    /// Estado corto para la interfaz: error | limitada | sin_clave | no_encontrado.
    pub fn estado(&self) -> &'static str {
        match self {
            ErrorFuente::Limitada { .. } => "limitada",
            ErrorFuente::SinClave => "sin_clave",
            ErrorFuente::SinRed => "sin_red",
            ErrorFuente::NoEncontrado => "no_encontrado",
            _ => "error",
        }
    }

    pub fn mensaje(&self, base: &str) -> String {
        match self {
            ErrorFuente::Red(e) => format!("{base} no respondió (sin conexión o caída): {e}"),
            ErrorFuente::Tiempo(s) => format!("{base} no respondió en {s} s."),
            ErrorFuente::Limitada { reintentar_en: Some(s) } => format!("{base} limitó las peticiones; reintenta en {s} s."),
            ErrorFuente::Limitada { reintentar_en: None } => format!("{base} limitó las peticiones; reintenta más tarde."),
            ErrorFuente::SinClave => format!("{base} necesita una clave: añádela en Ajustes → Bases científicas."),
            ErrorFuente::NoEncontrado => format!("{base} no encontró nada."),
            ErrorFuente::SinRed => "Modo sin red activado en Ajustes: no se consulta ninguna base externa.".to_string(),
            ErrorFuente::Respuesta(e) => format!("{base}: {e}"),
        }
    }
}

/// Dirección sin claves ni correos: `https://x/y?api_key=***&q=a`. Para registros y mensajes.
pub fn url_segura(url: &str) -> String {
    let Some((base, consulta)) = url.split_once('?') else { return url.to_string() };
    let (consulta, ancla) = consulta.split_once('#').map(|(a, b)| (a, Some(b))).unwrap_or((consulta, None));
    let partes: Vec<String> = consulta
        .split('&')
        .map(|p| match p.split_once('=') {
            Some((k, _)) if SECRETOS.contains(&k.to_lowercase().as_str()) => format!("{k}=***"),
            _ => p.to_string(),
        })
        .collect();
    format!("{base}?{}{}", partes.join("&"), ancla.map(|a| format!("#{a}")).unwrap_or_default())
}

/// Codifica un texto para ponerlo en la ruta o la consulta de una dirección (deja `/` si `barra`).
pub fn codificar(s: &str, barra: bool) -> String {
    let mut o = String::with_capacity(s.len());
    for b in s.bytes() {
        match b {
            b'A'..=b'Z' | b'a'..=b'z' | b'0'..=b'9' | b'-' | b'_' | b'.' | b'~' => o.push(b as char),
            b'/' if barra => o.push('/'),
            _ => o.push_str(&format!("%{b:02X}")),
        }
    }
    o
}

/// Lo contrario de `codificar`.
fn descodificar(s: &str) -> String {
    let (b, mut v, mut i) = (s.as_bytes(), vec![], 0);
    while i < b.len() {
        match (b[i], s.get(i + 1..i + 3).and_then(|h| u8::from_str_radix(h, 16).ok())) {
            (b'%', Some(x)) => (v.push(x), i += 3).1,
            (x, _) => (v.push(x), i += 1).1,
        }
    }
    String::from_utf8_lossy(&v).into_owned()
}

/// Una petición: lo que va en la dirección (con caché) y lo que no (claves, correos, cabeceras).
pub struct Pet {
    pub fuente: Fuente,
    pub url: String,
    pub params: Vec<(String, String)>,
    pub secretos: Vec<(String, String)>,
    pub cabeceras: Vec<(String, String)>,
    /// Segundos que vale la respuesta en caché (0 = no se guarda).
    pub vigencia: i64,
    /// Separación mínima entre dos peticiones a esta base.
    pub intervalo_ms: u64,
    pub tiempo: Duration,
    pub ipv4: bool,
    pub aceptar: &'static str,
}

impl Pet {
    pub fn nueva(fuente: Fuente, url: impl Into<String>) -> Pet {
        Pet {
            fuente,
            url: url.into(),
            params: vec![],
            secretos: vec![],
            cabeceras: vec![],
            vigencia: 0,
            intervalo_ms: fuente.intervalo_ms(),
            tiempo: fuente.tiempo(),
            ipv4: matches!(fuente, Fuente::EuropePmc | Fuente::Arxiv),
            aceptar: "application/json",
        }
    }
    pub fn param(mut self, k: &str, v: impl Into<String>) -> Pet {
        self.params.push((k.to_string(), v.into()));
        self
    }
    /// Solo si hay valor.
    pub fn param_si(self, k: &str, v: &str) -> Pet {
        if v.is_empty() {
            self
        } else {
            self.param(k, v)
        }
    }
    pub fn secreto(mut self, k: &str, v: &str) -> Pet {
        if !v.is_empty() {
            self.secretos.push((k.to_string(), v.to_string()));
        }
        self
    }
    pub fn cabecera(mut self, k: &str, v: &str) -> Pet {
        if !v.is_empty() {
            self.cabeceras.push((k.to_string(), v.to_string()));
        }
        self
    }
    pub fn vigencia(mut self, s: i64) -> Pet {
        self.vigencia = s;
        self
    }
    pub fn aceptar(mut self, a: &'static str) -> Pet {
        self.aceptar = a;
        self
    }

    /// Dirección con sus parámetros (sin claves ni correos), para el registro de la estrategia de búsqueda.
    pub fn enviada(&self) -> String {
        let p: Vec<String> = self.params.iter().map(|(k, v)| format!("{k}={}", codificar(v, false))).collect();
        if p.is_empty() {
            self.url.clone()
        } else {
            format!("{}?{}", self.url, p.join("&"))
        }
    }

    fn prevista(&self) -> Prevista {
        const BUSCAN: [&str; 6] = ["search", "query", "term", "query.bibliographic", "search_query", "q"];
        let mut busca: Vec<String> = self.params.iter().filter(|(k, _)| BUSCAN.contains(&k.as_str())).map(|(_, v)| v.clone()).collect();
        busca.extend(self.params.iter().filter(|(k, _)| k == "filter").map(|(_, v)| v.clone()));
        if busca.is_empty() {
            // DOAJ lleva la búsqueda en la propia dirección
            busca.extend(self.url.rsplit('/').next().map(descodificar));
        }
        Prevista { fuente: self.fuente, direccion: self.enviada(), busca }
    }

    /// Clave de la caché: dirección y parámetros sin secretos (los secretos no están en `params`).
    fn clave(&self) -> String {
        let mut p: Vec<String> = self.params.iter().map(|(k, v)| format!("{k}={v}")).collect();
        p.sort();
        crate::util::sha256(format!("{}|{}?{}", self.fuente.id(), self.url, p.join("&")).as_bytes())
    }
}

/// Cupo de OpenAlex tomado de las cabeceras de la última respuesta.
#[derive(Clone, Debug, Default, serde::Serialize)]
pub struct Cupo {
    pub restante_usd: Option<f64>,
    pub limite_usd: Option<f64>,
    pub reinicia_en_s: Option<i64>,
}

pub struct Respuesta {
    pub cuerpo: Vec<u8>,
    pub de_cache: bool,
}

impl Respuesta {
    pub fn json(&self) -> Result<serde_json::Value, ErrorFuente> {
        serde_json::from_slice(&self.cuerpo).map_err(|e| ErrorFuente::Respuesta(format!("respuesta no válida ({e})")))
    }
    pub fn texto(&self) -> String {
        String::from_utf8_lossy(&self.cuerpo).into_owned()
    }
}

pub struct Fuentes {
    http: reqwest::Client,
    http4: reqwest::Client,
    /// Para las claves que viajan en una cabecera: no sigue saltos, que podrían llevarla a otro sitio.
    http_clave: reqwest::Client,
    pub urls: Urls,
    pub cache: Cache,
    limites: Mutex<HashMap<Fuente, Instant>>,
    /// Multiplicador de esperas (1 normal; 0 en pruebas para no esperar).
    ritmo: f64,
    pub cupo_openalex: Mutex<Option<Cupo>>,
    /// Peticiones hechas a cada base (para comprobar que se respetan los límites).
    pub contadores: Mutex<HashMap<Fuente, u64>>,
    /// Respuestas «429 demasiadas peticiones» recibidas de cada base.
    pub respuestas_429: Mutex<HashMap<Fuente, u64>>,
    /// Bases que acaban de limitarnos: hasta esa hora no se les vuelve a pedir nada (enfriamiento).
    frios: Mutex<HashMap<Fuente, Instant>>,
    /// Peticiones simultáneas a Crossref.
    crossref: tokio::sync::Semaphore,
    /// Modo sin red (Ajustes): ninguna petición sale del equipo.
    sin_red: std::sync::atomic::AtomicBool,
    /// En un ensayo, lo que se habría pedido: nada sale del equipo.
    ensayo: Option<Mutex<Vec<Prevista>>>,
}

/// Una petición que se haría: la dirección entera y lo que se busca, legible. Sin claves ni correos.
#[derive(Clone, Debug, PartialEq, serde::Serialize)]
pub struct Prevista {
    pub fuente: Fuente,
    pub direccion: String,
    pub busca: Vec<String>,
}

/// Tiempo máximo que una base limitada se deja en paz (aunque pida más: el aviso sigue visible en su estado).
const ENFRIAMIENTO_MAX: Duration = Duration::from_secs(600);
const ENFRIAMIENTO_POR_DEFECTO: Duration = Duration::from_secs(60);

fn base_cliente() -> reqwest::ClientBuilder {
    reqwest::Client::builder().user_agent(concat!("RAGIS/", env!("CARGO_PKG_VERSION"), " (local research library)")).connect_timeout(Duration::from_secs(10))
}

fn cliente(ipv4: bool) -> Result<reqwest::Client, String> {
    let mut b = base_cliente();
    if ipv4 {
        b = b.local_address(std::net::IpAddr::V4(std::net::Ipv4Addr::UNSPECIFIED));
    }
    b.build().map_err(|e| e.to_string())
}

impl Fuentes {
    pub fn nuevo(urls: Urls, cache: Cache, ritmo: f64) -> Result<Fuentes, String> {
        Ok(Fuentes {
            http: cliente(false)?,
            http4: cliente(true)?,
            http_clave: base_cliente().redirect(reqwest::redirect::Policy::none()).build().map_err(|e| e.to_string())?,
            urls,
            cache,
            limites: Mutex::new(HashMap::new()),
            ritmo,
            cupo_openalex: Mutex::new(None),
            contadores: Mutex::new(HashMap::new()),
            respuestas_429: Mutex::new(HashMap::new()),
            frios: Mutex::new(HashMap::new()),
            crossref: tokio::sync::Semaphore::new(3),
            sin_red: std::sync::atomic::AtomicBool::new(false),
            ensayo: None,
        })
    }

    /// Las mismas bases, para saber qué se les pediría sin pedírselo.
    pub fn en_ensayo(&self) -> Result<Fuentes, String> {
        Ok(Fuentes { ensayo: Some(Mutex::new(vec![])), ..Fuentes::nuevo(self.urls.clone(), Cache::en_memoria(), 0.0)? })
    }

    pub fn previstas(&self) -> Vec<Prevista> {
        self.ensayo.as_ref().map(|e| e.lock().unwrap_or_else(|x| x.into_inner()).clone()).unwrap_or_default()
    }

    /// Crossref atiende una sola petición a la vez de quien no da un correo; con él, hasta tres.
    async fn carril(&self, pet: &Pet) -> Option<tokio::sync::SemaphorePermit<'_>> {
        if pet.fuente != Fuente::Crossref {
            return None;
        }
        let pide = if pet.secretos.iter().any(|(k, _)| k == "mailto") { 1 } else { 3 };
        self.crossref.acquire_many(pide).await.ok()
    }

    /// Reserva el próximo turno de la base y espera hasta él.
    async fn esperar_turno(&self, f: Fuente, intervalo_ms: u64) {
        let intervalo = Duration::from_millis((intervalo_ms as f64 * self.ritmo) as u64);
        let espera = {
            let mut m = self.limites.lock().unwrap_or_else(|x| x.into_inner());
            let ahora = Instant::now();
            let turno = m.get(&f).copied().filter(|t| *t > ahora).unwrap_or(ahora);
            m.insert(f, turno + intervalo);
            turno - ahora
        };
        if !espera.is_zero() {
            tokio::time::sleep(espera).await;
        }
    }

    fn anotar_cupo(&self, h: &HeaderMap) {
        let num = |n: &str| h.get(n).and_then(|v| v.to_str().ok()).and_then(|v| v.parse::<f64>().ok());
        if let Some(r) = num("x-ratelimit-remaining-usd") {
            if let Ok(mut c) = self.cupo_openalex.lock() {
                *c = Some(Cupo { restante_usd: Some(r), limite_usd: num("x-ratelimit-limit-usd"), reinicia_en_s: num("x-ratelimit-reset").map(|x| x as i64) });
            }
        }
    }

    pub async fn pedir(&self, pet: &Pet) -> Result<Respuesta, ErrorFuente> {
        self.pedir_con(pet, crate::util::ahora()).await
    }

    pub fn fijar_sin_red(&self, activo: bool) {
        self.sin_red.store(activo, std::sync::atomic::Ordering::Relaxed);
    }

    pub fn sin_red(&self) -> bool {
        self.sin_red.load(std::sync::atomic::Ordering::Relaxed)
    }

    /// Pone a la base en enfriamiento: no se le pide nada durante `espera` (como mucho 10 minutos).
    fn enfriar(&self, f: Fuente, espera: Option<Duration>) {
        let d = espera.unwrap_or(ENFRIAMIENTO_POR_DEFECTO).min(ENFRIAMIENTO_MAX);
        if let Ok(mut m) = self.frios.lock() {
            m.insert(f, Instant::now() + d);
        }
    }

    /// Segundos que le quedan de enfriamiento a la base, si está enfriándose.
    fn frio_restante(&self, f: Fuente) -> Option<u64> {
        let m = self.frios.lock().ok()?;
        let hasta = *m.get(&f)?;
        let ahora = Instant::now();
        (hasta > ahora).then(|| (hasta - ahora).as_secs() + 1)
    }

    /// Como `pedir`, con la hora inyectada (para probar la caducidad de la caché).
    pub async fn pedir_con(&self, pet: &Pet, ahora: i64) -> Result<Respuesta, ErrorFuente> {
        if let Some(e) = &self.ensayo {
            e.lock().unwrap_or_else(|x| x.into_inner()).push(pet.prevista());
            return Err(ErrorFuente::SinRed);
        }
        let clave = pet.clave();
        if let Some(c) = self.cache.leer(&clave, pet.vigencia, ahora) {
            return Ok(Respuesta { cuerpo: c, de_cache: true });
        }
        if self.sin_red() {
            return Err(ErrorFuente::SinRed);
        }
        // una base que acaba de limitarnos se deja en paz: insistir solo empeora el límite
        if let Some(s) = self.frio_restante(pet.fuente) {
            return Err(ErrorFuente::Limitada { reintentar_en: Some(s) });
        }
        let cliente = if !pet.cabeceras.is_empty() { &self.http_clave } else if pet.ipv4 { &self.http4 } else { &self.http };
        let mut ultimo = ErrorFuente::Red("sin respuesta".into());
        for intento in 0..3u32 {
            let _carril = self.carril(pet).await;
            self.esperar_turno(pet.fuente, pet.intervalo_ms).await;
            if let Ok(mut c) = self.contadores.lock() {
                *c.entry(pet.fuente).or_insert(0) += 1;
            }
            let mut rb = cliente.get(&pet.url).timeout(pet.tiempo).header("accept", pet.aceptar);
            let todos: Vec<(&String, &String)> = pet.params.iter().map(|(k, v)| (k, v)).chain(pet.secretos.iter().map(|(k, v)| (k, v))).collect();
            if !todos.is_empty() {
                rb = rb.query(&todos);
            }
            for (k, v) in &pet.cabeceras {
                rb = rb.header(k.as_str(), v.as_str());
            }
            let backoff = Duration::from_millis(((500 + 1000 * intento as u64) as f64 * self.ritmo) as u64);
            match rb.send().await {
                Err(e) => {
                    ultimo = if e.is_timeout() { ErrorFuente::Tiempo(pet.tiempo.as_secs()) } else { ErrorFuente::Red(url_segura(&e.without_url().to_string())) };
                    if intento < 2 {
                        tokio::time::sleep(backoff).await;
                        continue;
                    }
                }
                Ok(r) => {
                    let estado = r.status();
                    if estado.as_u16() == 429 {
                        if let Ok(mut c) = self.respuestas_429.lock() {
                            *c.entry(pet.fuente).or_insert(0) += 1;
                        }
                    }
                    if pet.fuente == Fuente::OpenAlex {
                        self.anotar_cupo(r.headers());
                    }
                    if estado.is_success() {
                        let cuerpo = r.bytes().await.map_err(|e| ErrorFuente::Red(e.without_url().to_string()))?.to_vec();
                        if pet.vigencia > 0 {
                            self.cache.guardar(&clave, pet.fuente.id(), &cuerpo, ahora);
                        }
                        return Ok(Respuesta { cuerpo, de_cache: false });
                    }
                    let espera_servidor = r.headers().get(RETRY_AFTER).and_then(|v| v.to_str().ok()).and_then(|v| v.trim().parse::<u64>().ok());
                    match estado.as_u16() {
                        404 => return Err(ErrorFuente::NoEncontrado),
                        401 | 403 => return Err(ErrorFuente::Respuesta(format!("acceso denegado ({estado})"))),
                        429 | 500 | 502 | 503 | 504 => {
                            if estado.as_u16() == 429 && espera_servidor.map(|s| s > 10).unwrap_or(false) {
                                self.enfriar(pet.fuente, espera_servidor.map(Duration::from_secs));
                                return Err(ErrorFuente::Limitada { reintentar_en: espera_servidor });
                            }
                            ultimo = if estado.as_u16() == 429 { ErrorFuente::Limitada { reintentar_en: espera_servidor } } else { ErrorFuente::Respuesta(format!("respondió {estado}")) };
                            // arXiv limita por IP y no se recupera en segundos: insistir solo suma 429
                            if estado.as_u16() == 429 && espera_servidor.is_none() && pet.fuente == Fuente::Arxiv {
                                break;
                            }
                            if intento < 2 {
                                tokio::time::sleep(espera_servidor.map(Duration::from_secs).unwrap_or(backoff).min(Duration::from_secs(10))).await;
                                continue;
                            }
                        }
                        _ => return Err(ErrorFuente::Respuesta(format!("respondió {estado}"))),
                    }
                }
            }
        }
        if matches!(ultimo, ErrorFuente::Limitada { .. }) {
            self.enfriar(pet.fuente, None);
        }
        Err(ultimo)
    }
}

#[cfg(test)]
mod pruebas;
