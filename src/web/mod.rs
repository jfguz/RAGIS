//! Servidor web: API JSON, archivos de la interfaz y capa de seguridad. Cada grupo de rutas tiene su módulo.
pub mod abierta;
pub mod acceso;
pub mod asistente;
pub mod borradores;
pub mod certeza;
pub mod escribir;
pub mod ideas;
pub mod citar_word;
pub mod citas;
pub mod panel_word;
pub mod codificacion;
pub mod codigos;
pub mod entrevistas;
pub mod descubrir;
pub mod documentos;
mod varios;
pub mod voz;
pub mod doi;
pub mod estadistica;
pub mod estado;
pub mod importacion;
pub mod literatura;
mod informe_manuscrito;
pub mod manuscritos;
pub mod mapa;
pub mod meta;
pub mod navegador;
mod extraccion;
pub mod matrices;
pub mod escalas;
pub mod novedades;
pub mod obras;
pub mod paquete;
pub mod preguntas;
pub mod etica;
pub mod proyecto;
pub mod registros;
pub mod revisiones;
pub mod revisores;
pub mod sesgo;
pub mod segundo;
pub mod tesis;
mod zotero;

use crate::estado::App;
use crate::util::{sha256, Fallo, Res};
use axum::{
    extract::{Request, State},
    http::{header, HeaderMap, HeaderValue, Method, StatusCode},
    middleware::{self, Next},
    response::{sse::Event, IntoResponse, Response},
    routing::get,
    Json, Router,
};
use serde_json::{json, Value};
use std::sync::Arc;

pub(crate) type St = State<Arc<App>>;
pub(crate) type J = Res<Json<Value>>;

pub(crate) const ICONO: &str = include_str!("../../web/icono.svg");
/// Archivos de la interfaz: dirección, contenido y tipo.
macro_rules! archivos {
    ($($ruta:literal $tipo:literal),* $(,)?) => { &[$((concat!("/", $ruta), include_str!(concat!("../../web/", $ruta)), $tipo)),*] };
}
pub(crate) const INDICE: &str = include_str!("../../web/index.html");
pub(crate) const ARCHIVOS: &[(&str, &str, &str)] = archivos![
    "icono.svg" "image/svg+xml",
    "estilos/base.css" "text/css; charset=utf-8",
    "estilos/lectura.css" "text/css; charset=utf-8",
    "estilos/piezas.css" "text/css; charset=utf-8",
    "estilos/vistas.css" "text/css; charset=utf-8",
    "idiomas/en.json" "application/json; charset=utf-8",
    "js/app.js" "text/javascript; charset=utf-8",
    "js/teclado.js" "text/javascript; charset=utf-8",
    "js/flotante.js" "text/javascript; charset=utf-8",
    "js/piezas.js" "text/javascript; charset=utf-8",
    "js/decisiones.js" "text/javascript; charset=utf-8",
    "js/lado.js" "text/javascript; charset=utf-8",
    "js/equipos.js" "text/javascript; charset=utf-8",
    "js/compartido.js" "text/javascript; charset=utf-8",
    "vistas/personas.js" "text/javascript; charset=utf-8",
    "js/graficas.js" "text/javascript; charset=utf-8",
    "js/diagrama.js" "text/javascript; charset=utf-8",
    "vistas/analisis.js" "text/javascript; charset=utf-8",
    "vistas/variables.js" "text/javascript; charset=utf-8",
    "vistas/mixto.js" "text/javascript; charset=utf-8",
    "vistas/ecuaciones.js" "text/javascript; charset=utf-8",
    "vistas/codificacion.js" "text/javascript; charset=utf-8",
    "vistas/paquete.js" "text/javascript; charset=utf-8",
    "estilos/datos.css" "text/css; charset=utf-8",
    "vistas/citar.js" "text/javascript; charset=utf-8",
    "vistas/citar_word.js" "text/javascript; charset=utf-8",
    "vistas/panel_word.js" "text/javascript; charset=utf-8",
    "vistas/borradores.js" "text/javascript; charset=utf-8",
    "vistas/revisores.js" "text/javascript; charset=utf-8",
    "vistas/sesgo.js" "text/javascript; charset=utf-8",
    "vistas/certeza.js" "text/javascript; charset=utf-8",
    "vistas/diferencias.js" "text/javascript; charset=utf-8",
    "vistas/escribir.js" "text/javascript; charset=utf-8",
    "vistas/matiz.js" "text/javascript; charset=utf-8",
    "vistas/presentar.js" "text/javascript; charset=utf-8",
    "vistas/ideas.js" "text/javascript; charset=utf-8",
    "vistas/proyecto.js" "text/javascript; charset=utf-8",
    "vistas/etica.js" "text/javascript; charset=utf-8",
    "vistas/prerregistro.js" "text/javascript; charset=utf-8",
    "js/plan.js" "text/javascript; charset=utf-8",
    "vistas/modelos.js" "text/javascript; charset=utf-8",
    "vistas/novedades.js" "text/javascript; charset=utf-8",
    "vistas/descubrir.js" "text/javascript; charset=utf-8",
    "vistas/cifras.js" "text/javascript; charset=utf-8",
    "vistas/escalas.js" "text/javascript; charset=utf-8",
    "vistas/acuerdo.js" "text/javascript; charset=utf-8",
    "vistas/meta.js" "text/javascript; charset=utf-8",
    "vistas/contradicciones.js" "text/javascript; charset=utf-8",
    "vistas/extraccion.js" "text/javascript; charset=utf-8",
    "estilos/tesis.css" "text/css; charset=utf-8",
    "estilos/mapa.css" "text/css; charset=utf-8",
    "estilos/descubrir.css" "text/css; charset=utf-8",
    "js/base.js" "text/javascript; charset=utf-8",
    "js/dialogos.js" "text/javascript; charset=utf-8",
    "js/alexportar.js" "text/javascript; charset=utf-8",
    "js/estilos.js" "text/javascript; charset=utf-8",
    "js/revistas.js" "text/javascript; charset=utf-8",
    "js/afondo.js" "text/javascript; charset=utf-8",
    "js/agente.js" "text/javascript; charset=utf-8",
    "js/taller.js" "text/javascript; charset=utf-8",
    "js/paleta.js" "text/javascript; charset=utf-8",
    "estilos/taller.css" "text/css; charset=utf-8",
    "js/asistente.js" "text/javascript; charset=utf-8",
    "js/asistente_mando.js" "text/javascript; charset=utf-8",
    "estilos/asistente.css" "text/css; charset=utf-8",
    "estilos/equipos.css" "text/css; charset=utf-8",
    "vistas/creditos.js" "text/javascript; charset=utf-8",
    "vistas/cuentas.js" "text/javascript; charset=utf-8",
    "js/fuente.js" "text/javascript; charset=utf-8",
    "js/obra.js" "text/javascript; charset=utf-8",
    "js/paises.js" "text/javascript; charset=utf-8",
    "js/pedirlo.js" "text/javascript; charset=utf-8",
    "js/ficha.js" "text/javascript; charset=utf-8",
    "js/codigos.js" "text/javascript; charset=utf-8",
    "js/lienzo.js" "text/javascript; charset=utf-8",
    "js/seleccion.js" "text/javascript; charset=utf-8",
    "js/visor.js" "text/javascript; charset=utf-8",
    "vistas/ajustes.js" "text/javascript; charset=utf-8",
    "vistas/puesta.js" "text/javascript; charset=utf-8",
    "vistas/navegador.js" "text/javascript; charset=utf-8",
    "vistas/zotero.js" "text/javascript; charset=utf-8",
    "vistas/abierta.js" "text/javascript; charset=utf-8",
    "estilos/abierta.css" "text/css; charset=utf-8",
    "vistas/biblioteca.js" "text/javascript; charset=utf-8",
    "vistas/buscar.js" "text/javascript; charset=utf-8",
    "vistas/entrevistas.js" "text/javascript; charset=utf-8",
    "js/interna.js" "text/javascript; charset=utf-8",
    "js/grabacion.js" "text/javascript; charset=utf-8",
    "vistas/codigos.js" "text/javascript; charset=utf-8",
    "js/apuntes.js" "text/javascript; charset=utf-8",
    "js/lector.js" "text/javascript; charset=utf-8",
    "vistas/varias.js" "text/javascript; charset=utf-8",
    "vistas/documento.js" "text/javascript; charset=utf-8",
    "vistas/inicio.js" "text/javascript; charset=utf-8",
    "vistas/literatura.js" "text/javascript; charset=utf-8",
    "vistas/mapa.js" "text/javascript; charset=utf-8",
    "vistas/matriz.js" "text/javascript; charset=utf-8",
    "vistas/preguntar.js" "text/javascript; charset=utf-8",
    "vistas/registros.js" "text/javascript; charset=utf-8",
    "vistas/revision.js" "text/javascript; charset=utf-8",
    "vistas/tesis.js" "text/javascript; charset=utf-8",
    "vistas/verificar.js" "text/javascript; charset=utf-8",
];

/// Rutas de la API que no piden sesión aunque haya contraseña.
const PUBLICAS: &[&str] = &["/api/sesion", "/api/entrar"];

/// Tamaño máximo de una subida.
pub(crate) const SUBIDA: usize = 300 * 1024 * 1024;

pub fn router(app: Arc<App>) -> Router {
    let mut r = Router::new().route("/manifest.webmanifest", get(manifiesto)).route("/", get(portada));
    for (ruta, contenido, tipo) in ARCHIVOS.iter().copied().chain([("/favicon.ico", ICONO, "image/svg+xml")]) {
        r = r.route(ruta, get(move |h: HeaderMap| async move { estatico(&h, al_dia(ruta, contenido).into_owned(), tipo) }));
    }
    for modulo in [acceso::rutas, asistente::rutas, proyecto::rutas, etica::rutas, estadistica::rutas, paquete::rutas, estado::rutas, documentos::rutas, voz::rutas, varios::rutas, citas::rutas, citar_word::rutas, panel_word::rutas, importacion::rutas, preguntas::rutas, literatura::rutas, abierta::rutas, novedades::rutas, descubrir::rutas, escalas::rutas, obras::rutas, matrices::rutas, meta::rutas, mapa::rutas, codigos::rutas, entrevistas::rutas, codificacion::rutas, tesis::rutas, manuscritos::rutas, borradores::rutas, escribir::rutas, ideas::rutas, doi::rutas, revisiones::rutas, registros::rutas, revisores::rutas, segundo::rutas, sesgo::rutas, certeza::rutas, crate::primeros_pasos::rutas, navegador::rutas, zotero::rutas] {
        r = r.merge(modulo());
    }
    r.fallback(|| async { Fallo(StatusCode::NOT_FOUND, "No existe esa ruta.".into()) })
        .method_not_allowed_fallback(|| async { Fallo(StatusCode::METHOD_NOT_ALLOWED, "Esa ruta no admite esa operación.".into()) })
        .layer(middleware::map_response(errores_claros))
        .layer(middleware::from_fn_with_state(app.clone(), proyecto::auditar))
        .layer(middleware::from_fn_with_state(app.clone(), crate::equipos::puerta::permiso))
        .layer(middleware::from_fn_with_state(app.clone(), seguridad))
        .with_state(app)
}

pub(crate) fn host_permitido(host: &str, extra: &[String]) -> bool {
    if host.is_empty() {
        return true;
    }
    let nombre = if host.starts_with('[') { host.split(']').next().map(|x| format!("{x}]")).unwrap_or_default() } else { host.split(':').next().unwrap_or("").to_string() };
    ["127.0.0.1", "localhost", "[::1]"].contains(&nombre.as_str()) || extra.iter().any(|e| e.eq_ignore_ascii_case(&nombre))
}

/// Las cabeceras que protegen la página en el navegador.
pub(crate) fn proteger(h: &mut HeaderMap, api: bool) {
    for (nombre, valor) in [
        ("content-security-policy", "default-src 'self'; script-src 'self'; style-src 'self'; img-src 'self' data:; connect-src 'self'; object-src 'none'; frame-ancestors 'self'; base-uri 'none'; form-action 'self'"),
        ("x-content-type-options", "nosniff"),
        ("referrer-policy", "no-referrer"),
        ("x-frame-options", "SAMEORIGIN"),
        ("cross-origin-resource-policy", "same-origin"),
        ("cross-origin-opener-policy", "same-origin"),
    ] {
        h.insert(nombre, HeaderValue::from_static(valor));
    }
    if api && !h.contains_key(header::CACHE_CONTROL) {
        h.insert(header::CACHE_CONTROL, HeaderValue::from_static("no-store"));
    }
}

/// Un formulario o un script de otra web no puede poner la cabecera propia sin permiso CORS, que RAGIS no da.
/// Las lecturas tampoco: con una imagen, otra página no ve lo que responde RAGIS, pero gastaría la clave de la persona o su
/// modelo. El navegador dice de dónde viene cada petición, y ninguna página puede cambiarlo.
pub(crate) fn de_otra_web(req: &Request, host: &str) -> Option<Response> {
    if matches!(*req.method(), Method::GET | Method::HEAD | Method::OPTIONS) {
        let ajena = req.headers().get("sec-fetch-site").is_some_and(|v| v != "same-origin" && v != "none");
        return (ajena && req.uri().path().contains("/api/")).then(|| Fallo(StatusCode::FORBIDDEN, "Esa petición viene de otra página. Ábrela desde RAGIS.".into()).into_response());
    }
    if req.headers().get("x-ragis-peticion").map(|v| v != "1").unwrap_or(true) {
        return Some(Fallo(StatusCode::FORBIDDEN, "Petición rechazada: falta la cabecera X-RAGIS-Peticion.".into()).into_response());
    }
    let origen = req.headers().get(header::ORIGIN).and_then(|v| v.to_str().ok())?;
    (origen.split("://").nth(1).unwrap_or("") != host).then(|| Fallo(StatusCode::FORBIDDEN, "Origen no permitido.".into()).into_response())
}

/// Lo que rechaza la biblioteca web antes de llegar a RAGIS (un cuerpo enorme, un JSON incompleto) sale en inglés y sin
/// formato: se dice como el resto de los errores.
async fn errores_claros(r: Response) -> Response {
    let suyo = r.status().is_client_error() && r.headers().get(header::CONTENT_TYPE).is_some_and(|x| x.as_bytes().starts_with(b"text/plain"));
    if !suyo {
        return r;
    }
    let estado = r.status();
    let detalle = axum::body::to_bytes(r.into_body(), 4096).await.map(|b| String::from_utf8_lossy(&b).trim().to_string()).unwrap_or_default();
    match estado {
        StatusCode::PAYLOAD_TOO_LARGE => demasiado(),
        _ => Fallo(estado, format!("La petición no tiene la forma esperada. Detalle: {detalle}")),
    }
    .into_response()
}

fn demasiado() -> Fallo {
    Fallo(StatusCode::PAYLOAD_TOO_LARGE, "Lo que se envía pesa demasiado.".into())
}

/// Un archivo que no llegó entero o que pesa más de lo que se admite.
pub(crate) fn mal_subido(e: axum::extract::multipart::MultipartError) -> Fallo {
    if e.status() == StatusCode::PAYLOAD_TOO_LARGE {
        demasiado()
    } else {
        crate::util::malo("El archivo no llegó entero. Vuelve a intentarlo.")
    }
}

async fn seguridad(State(app): St, mut req: Request, next: Next) -> Response {
    if app.equipo {
        // el servidor de equipos ya miró el nombre, el origen y la sesión; sin la persona, `equipos::puerta` no deja pasar
        return next.run(req).await;
    }
    let host = req.headers().get(header::HOST).and_then(|v| v.to_str().ok()).unwrap_or("").to_string();
    // solo este equipo (o los hosts añadidos en Ajustes): evita ataques de «DNS rebinding»
    if !host_permitido(&host, &app.cfg().hosts_extra) {
        return Fallo(StatusCode::FORBIDDEN, format!("Host no permitido: {host}")).into_response();
    }
    let ruta = req.uri().path().to_string();
    let api = ruta.starts_with("/api/");
    // la extensión del navegador no tiene sesión: trae su clave, que no abre nada más
    let suya = crate::navegador::es_suya(&ruta);
    if suya {
        match navegador::puerta(&app, req.headers()).await {
            Ok((paso, _)) => req.extensions_mut().insert(paso),
            Err(e) => return e.into_response(),
        };
    } else if let Some(no) = api.then(|| de_otra_web(&req, &host)).flatten() {
        return no;
    }
    if api && !suya && !PUBLICAS.contains(&ruta.as_str()) && !acceso::puede_entrar(&app, req.headers()).await {
        return (StatusCode::UNAUTHORIZED, Json(json!({"error": "Escribe la contraseña para continuar.", "login": true}))).into_response();
    }
    let mut r = next.run(req).await;
    proteger(r.headers_mut(), api);
    r
}

/// La página, en el idioma que se eligió al instalar o en Ajustes; cada navegador puede tener otro.
async fn portada(State(app): State<Arc<App>>, h: HeaderMap) -> Response {
    const TIPO: &str = "text/html; charset=utf-8";
    match app.cfg().idioma.as_str() {
        i @ ("es" | "en") => estatico(&h, al_dia("/", INDICE).replacen("<html lang=\"es\">", &format!("<html lang=\"{i}\" data-idioma=\"{i}\">"), 1), TIPO),
        _ => estatico(&h, al_dia("/", INDICE).into_owned(), TIPO),
    }
}

/// Al desarrollar (con `RAGIS_WEB`), la interfaz se lee del disco, sin volver a compilar.
pub(crate) fn al_dia(_ruta: &str, contenido: &'static str) -> std::borrow::Cow<'static, str> {
    #[cfg(debug_assertions)]
    if let Some(t) = std::env::var("RAGIS_WEB").ok().and_then(|d| std::fs::read_to_string(format!("{d}{}", if _ruta == "/" { "/index.html" } else { _ruta })).ok()) {
        return t.into();
    }
    contenido.into()
}

pub(crate) fn estatico<T: AsRef<[u8]> + IntoResponse>(h: &HeaderMap, contenido: T, tipo: &'static str) -> Response {
    let etag = format!("\"{}\"", &sha256(contenido.as_ref())[..16]);
    if h.get(header::IF_NONE_MATCH).and_then(|v| v.to_str().ok()) == Some(etag.as_str()) {
        return (StatusCode::NOT_MODIFIED, [(header::ETAG, etag)]).into_response();
    }
    ([(header::CONTENT_TYPE, tipo.to_string()), (header::CACHE_CONTROL, "no-cache".into()), (header::ETAG, etag)], contenido).into_response()
}

async fn manifiesto() -> Response {
    let m = json!({
        "name": "RAGIS", "short_name": "RAGIS", "start_url": "/", "scope": "/", "display": "standalone",
        "background_color": "#0f1420", "theme_color": "#2b5fab", "lang": "es",
        "description": "Biblioteca de investigación local con respuestas verificadas.",
        "icons": [{"src": "/icono.svg", "sizes": "any", "type": "image/svg+xml", "purpose": "any"}]
    });
    ([(header::CONTENT_TYPE, "application/manifest+json"), (header::CACHE_CONTROL, "no-cache")], m.to_string()).into_response()
}

/// Descarga con nombre (también con acentos: RFC 5987).
pub(crate) fn descarga(nombre: &str, tipo: &str, contenido: impl Into<axum::body::Body>) -> Response {
    let ascii: String = nombre.chars().map(|c| if c.is_ascii_alphanumeric() || "-_.".contains(c) { c } else { '_' }).collect();
    let codificado: String = nombre.bytes().map(|b| if b.is_ascii_alphanumeric() || b"-_.".contains(&b) { (b as char).to_string() } else { format!("%{b:02X}") }).collect();
    let disp = format!("attachment; filename=\"{ascii}\"; filename*=UTF-8''{codificado}");
    let mut r = (StatusCode::OK, contenido.into()).into_response();
    r.headers_mut().insert(header::CONTENT_TYPE, HeaderValue::from_str(tipo).unwrap_or(HeaderValue::from_static("application/octet-stream")));
    r.headers_mut().insert(header::CONTENT_DISPOSITION, HeaderValue::from_str(&disp).unwrap_or(HeaderValue::from_static("attachment")));
    r
}

/// Un evento con nombre del flujo (Server-Sent Events).
pub(crate) fn evento(nombre: &str, datos: Value) -> Event {
    Event::default().event(nombre).data(datos.to_string())
}

/// «1, 2,3» → [1, 2, 3].
pub(crate) fn ids(s: &str) -> Vec<i64> {
    s.split(',').filter_map(|x| x.trim().parse().ok()).collect()
}

#[cfg(test)]
mod pruebas {
    use super::*;

    #[test]
    fn hosts_e_ids() {
        assert!(host_permitido("127.0.0.1:19991", &[]) && host_permitido("localhost:19991", &[]) && host_permitido("[::1]:19991", &[]));
        assert!(!host_permitido("ataque.com:19991", &[]) && !host_permitido("127.0.0.1.ataque.com", &[]));
        assert!(host_permitido("ragis.midominio.org", &["ragis.midominio.org".into()]));
        assert_eq!(ids("1, 2,x,3"), vec![1, 2, 3]);
    }

    #[test]
    fn todo_archivo_de_la_interfaz_se_sirve() {
        for carpeta in ["js", "vistas", "estilos", "idiomas"] {
            for f in std::fs::read_dir(format!("{}/web/{carpeta}", env!("CARGO_MANIFEST_DIR"))).unwrap().flatten() {
                let ruta = format!("/{carpeta}/{}", f.file_name().to_string_lossy());
                assert!(ruta.contains("/.") || ARCHIVOS.iter().any(|a| a.0 == ruta), "{ruta} no está en ARCHIVOS");
            }
        }
    }
}
