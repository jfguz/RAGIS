//! Lo que ve Word: un servidor https aparte, solo para este equipo, con su propia clave y solo cuatro cosas que hacer
//! (buscar una obra, ver los estilos, escribir las citas y mirar si la fuente respalda la frase). No cambia nada en RAGIS.
//! Su página es la única que admite un guion de fuera: el `office.js` de Microsoft, sin el que Word no deja hablar con el
//! documento. Quien lo enciende y lo apaga es `web::panel_word`.
use super::{certificado, panel};
use crate::equipos::tls::{configurar, ConTls};
use crate::estado::App;
use crate::estilos;
use crate::formatos;
use crate::util::{malo, sha256, Fallo};
use crate::web::citar_word::{aparte, obras};
use crate::web::{estatico, proteger, St, J};
use axum::{
    extract::{DefaultBodyLimit, Query, Request, State},
    http::{header, HeaderMap, HeaderValue, StatusCode},
    middleware::{self, Next},
    response::{IntoResponse, Response},
    routing::{get, post},
    Json, Router,
};
use serde::Deserialize;
use serde_json::{json, Value};
use std::sync::{Arc, Mutex};

const PUERTO: u16 = 19943;
const TAREA: &str = "Comprobar si las citas de un manuscrito respaldan sus frases";
/// Lo mismo que el resto de RAGIS, más el guion de Microsoft.
const CSP: &str = "default-src 'none'; script-src 'self' https://officeapis.public.onecdn.static.microsoft; style-src 'self'; img-src 'self' data:; connect-src 'self'; frame-ancestors 'none'; base-uri 'none'; form-action 'none'";

/// El servidor en marcha y la huella de la clave que admite.
static EN_MARCHA: Mutex<Option<(tokio::task::JoinHandle<()>, String)>> = Mutex::new(None);

fn en_marcha() -> std::sync::MutexGuard<'static, Option<(tokio::task::JoinHandle<()>, String)>> {
    EN_MARCHA.lock().unwrap_or_else(|x| x.into_inner())
}

pub fn puerto() -> u16 {
    std::env::var("RAGIS_PUERTO_WORD").ok().and_then(|p| p.parse().ok()).unwrap_or(PUERTO)
}

pub fn guardada(app: &App) -> std::path::PathBuf {
    app.datos.join("word").join("panel.json")
}

pub fn encendido() -> bool {
    en_marcha().is_some()
}

pub fn parar() {
    if let Some((t, _)) = en_marcha().take() {
        t.abort();
    }
}

/// Pone en marcha el servidor del panel si la persona lo dejó encendido.
pub async fn arrancar(app: &Arc<App>) -> Result<(), String> {
    let Some(huella) = std::fs::read_to_string(guardada(app)).ok().and_then(|t| serde_json::from_str::<Value>(&t).ok()).and_then(|v| v["clave"].as_str().map(String::from)) else { return Ok(()) };
    if let Some((_, h)) = en_marcha().as_mut() {
        *h = huella;
        return Ok(());
    }
    certificado::asegurar(&app.datos)?;
    let (cert, llave) = certificado::rutas(&app.datos);
    let tls = configurar(&cert, &llave)?;
    let escucha = tokio::net::TcpListener::bind(("127.0.0.1", puerto())).await.map_err(|e| format!("No se pudo abrir el puerto {} para el panel de Word: {e}", puerto()))?;
    let escucha = ConTls::nuevo(escucha, tls).map_err(|e| e.to_string())?;
    let r = router(app.clone());
    let tarea = tokio::spawn(async move {
        if let Err(e) = axum::serve(escucha, r).await {
            crate::util::log("ERROR", &format!("El panel de Word se detuvo: {e}"));
        }
    });
    *en_marcha() = Some((tarea, huella));
    crate::util::log("INFO", &format!("Panel de Word en https://localhost:{}", puerto()));
    Ok(())
}

const PAGINA: &str = include_str!("../../complemento-word/panel.html");
const GUION: &str = include_str!("../../complemento-word/panel.js");
const ESTILO: &str = include_str!("../../complemento-word/panel.css");
const INGLES: &str = include_str!("../../complemento-word/en.json");

/// Al desarrollar, del disco.
fn al_dia(nombre: &str, contenido: &'static str) -> String {
    let _ = nombre;
    #[cfg(debug_assertions)]
    if let Some(t) = std::env::var("RAGIS_WEB").ok().and_then(|d| std::fs::read_to_string(format!("{d}/../complemento-word/{nombre}")).ok()) {
        return t;
    }
    contenido.into()
}

pub(crate) fn router(app: Arc<App>) -> Router {
    let mut r = Router::new();
    for (ruta, nombre, contenido, tipo) in [("/panel.html", "panel.html", PAGINA, "text/html; charset=utf-8"), ("/panel.js", "panel.js", GUION, "text/javascript; charset=utf-8"), ("/panel.css", "panel.css", ESTILO, "text/css; charset=utf-8"), ("/en.json", "en.json", INGLES, "application/json; charset=utf-8")] {
        r = r.route(ruta, get(move |h: HeaderMap| async move { estatico(&h, al_dia(nombre, contenido), tipo) }));
    }
    for (ruta, png) in [("/icono-32.png", &include_bytes!("../../complemento-word/icono-32.png")[..]), ("/icono-64.png", &include_bytes!("../../complemento-word/icono-64.png")[..])] {
        r = r.route(ruta, get(move || async move { ([(header::CONTENT_TYPE, "image/png")], png) }));
    }
    r.route("/api/obras", get(buscar))
        .route("/api/estilos", get(ver_estilos))
        .route("/api/cita", post(cita))
        .route("/api/componer", post(componer).layer(DefaultBodyLimit::max(32 << 20)))
        .route("/api/respalda", post(respalda))
        .fallback(|| async { Fallo(StatusCode::NOT_FOUND, "No existe esa ruta.".into()) })
        .layer(middleware::from_fn(guardia))
        .with_state(app)
}

/// Solo «localhost» y, para todo lo que no sean los archivos de la página, la clave en su cabecera: ninguna otra web puede
/// ponerla sin un permiso que RAGIS no da.
async fn guardia(req: Request, next: Next) -> Response {
    let host = req.headers().get(header::HOST).and_then(|v| v.to_str().ok()).unwrap_or("");
    let api = req.uri().path().starts_with("/api/");
    let clave = req.headers().get("x-clave-ragis").map(|v| sha256(v.as_bytes()));
    let mut r = if host != format!("localhost:{}", puerto()) {
        Fallo(StatusCode::FORBIDDEN, "Host no permitido.".into()).into_response()
    } else if api && !en_marcha().as_ref().is_some_and(|m| Some(&m.1) == clave.as_ref()) {
        Fallo(StatusCode::UNAUTHORIZED, "Esa clave no vale. Crea otra en RAGIS, en Verificar → Poner las citas → Panel para Word.".into()).into_response()
    } else {
        next.run(req).await
    };
    proteger(r.headers_mut(), api);
    r.headers_mut().insert("content-security-policy", HeaderValue::from_static(CSP));
    r.headers_mut().insert("x-frame-options", HeaderValue::from_static("DENY"));
    r
}

#[derive(Deserialize)]
struct Que {
    #[serde(default)]
    q: String,
}

async fn buscar(State(app): St, Query(b): Query<Que>) -> J {
    let q = crate::texto::normalizar(&b.q);
    let palabras: Vec<&str> = q.split_whitespace().collect();
    let mut v = obras(&app).await?;
    v.retain(|r| {
        let t = crate::texto::normalizar(&format!("{} {} {} {} {}", r.autores, r.titulo, r.clave, r.revista, r.anio.unwrap_or_default()));
        !r.clave.is_empty() && palabras.iter().all(|p| t.contains(p))
    });
    v.sort_by_cached_key(|r| estilos::orden(r, false));
    let n = v.len();
    Ok(Json(json!({"hay": n, "obras": v.iter().take(25).map(|r| json!({"clave": r.clave, "cita": formatos::cita_corta(r), "titulo": r.titulo})).collect::<Vec<_>>()})))
}

async fn ver_estilos(State(app): St) -> J {
    Ok(Json(json!({"estilos": estilos::todos(&app.datos).into_iter().map(|(id, nombre, propio)| json!({"id": id, "nombre": nombre, "propio": propio})).collect::<Vec<_>>()})))
}

#[derive(Deserialize)]
struct Nueva {
    obras: Vec<panel::Pedida>,
    #[serde(default)]
    en_la_frase: bool,
    #[serde(default)]
    solo_anio: bool,
}

async fn cita(State(app): St, Json(b): Json<Nueva>) -> J {
    Ok(Json(panel::nueva(&b.obras, b.en_la_frase, b.solo_anio, &obras(&app).await?).map_err(malo)?))
}

#[derive(Deserialize)]
struct Todas {
    campos: Vec<panel::Leido>,
    #[serde(default)]
    marcas: Vec<panel::Marca>,
    estilo: String,
    idioma: String,
    #[serde(default)]
    a_mano: bool,
}

async fn componer(State(app): St, Json(b): Json<Todas>) -> J {
    let refs = obras(&app).await?;
    let estilo = estilos::abrir(&app.datos, &b.estilo)?;
    Ok(Json(aparte(move || Ok(panel::componer(&b.campos, &b.marcas, &refs, &estilo, &b.idioma, b.a_mano))).await?))
}

#[derive(Deserialize)]
struct Frase {
    codigo: String,
    /// Lo que se lee en la cita, y el párrafo donde está.
    texto: String,
    parrafo: String,
    /// Cuántas citas que se leen igual hay antes en el párrafo.
    #[serde(default)]
    vez: usize,
}

/// ¿Dice la fuente lo que dice la frase? Con el mismo verificador que «Comprobar un manuscrito».
async fn respalda(State(app): St, Json(b): Json<Frase>) -> J {
    let con_id = crate::web::citas::referencias_de(&app, "").await?;
    let refs: Vec<formatos::Referencia> = con_id.iter().map(|x| x.1.clone()).collect();
    let suyas = panel::citadas(&b.codigo, &refs);
    if suyas.is_empty() {
        return Err(malo("Esa obra no está en tu biblioteca: RAGIS no puede leer qué dice."));
    }
    let afirmacion = crate::manuscrito::atribuido(&b.parrafo, &b.texto, b.vez);
    if afirmacion.chars().filter(|c| c.is_alphabetic()).count() < 12 {
        return Err(malo("Esa frase es demasiado corta para comprobarla."));
    }
    let ia = app.ia(TAREA);
    let mut v = vec![];
    for (i, pagina) in suyas {
        let id = con_id[i].0;
        let con_texto = app.bd(move |c| Ok(!crate::biblioteca::pasajes_de(c, id)?.is_empty())).await?;
        let cita = formatos::cita_corta(&refs[i]);
        v.push(if con_texto {
            let c = crate::manuscrito::contra_documento(&app, &ia, &afirmacion, id, pagina).await.map_err(crate::util::externo)?;
            json!({"cita": cita, "estado": c.estado, "motivo": c.motivo, "apoyo": c.apoyo, "pagina": c.pagina})
        } else {
            json!({"cita": cita, "estado": "sin_texto", "motivo": "De esta obra solo tienes la referencia: añade su PDF para poder comprobarla.", "apoyo": "", "pagina": null})
        });
    }
    if v.iter().any(|x| x["estado"] != "sin_texto") {
        crate::usos::anotar(&app, TAREA, "Panel de Word").await;
    }
    Ok(Json(json!({"afirmacion": afirmacion, "obras": v})))
}
