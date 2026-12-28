//! Contraseña única (opcional): entrar, salir, ponerla, cambiarla o quitarla.
use super::{J, St};
use crate::auth;
use crate::estado::App;
use crate::util::{ahora, log, malo, Fallo, Res};
use axum::{
    extract::State,
    http::{header, HeaderMap, HeaderValue, StatusCode},
    response::{IntoResponse, Response},
    routing::{get, post},
    Json, Router,
};
use serde::Deserialize;
use serde_json::{json, Value};
use std::sync::atomic::Ordering;
use std::sync::Arc;

pub fn rutas() -> Router<Arc<App>> {
    Router::new().route("/api/sesion", get(sesion)).route("/api/entrar", post(entrar)).route("/api/salir", post(salir)).route("/api/clave", post(clave))
}

fn cookie(h: &HeaderMap) -> String {
    h.get_all(header::COOKIE)
        .iter()
        .filter_map(|v| v.to_str().ok())
        .flat_map(|v| v.split(';'))
        .filter_map(|p| p.trim().split_once('='))
        .find(|(k, _)| *k == auth::COOKIE)
        .map(|(_, v)| v.to_string())
        .unwrap_or_default()
}

/// Sin contraseña puesta entra cualquiera de este equipo; con contraseña, quien tenga una sesión válida.
pub async fn puede_entrar(app: &Arc<App>, h: &HeaderMap) -> bool {
    if !app.protegido.load(Ordering::Relaxed) {
        return true;
    }
    let token = cookie(h);
    !token.is_empty() && app.bd(move |c| Ok(auth::sesion_valida(c, &token)?)).await.unwrap_or(false)
}

async fn sesion(State(app): St, h: HeaderMap) -> J {
    Ok(Json(json!({"protegido": app.protegido.load(Ordering::Relaxed), "dentro": puede_entrar(&app, &h).await})))
}

fn con_cookie(token: Option<&str>, v: Value) -> Response {
    let (valor, dura) = token.map(|t| (t, auth::DURACION)).unwrap_or(("", 0));
    let mut r = Json(v).into_response();
    if let Ok(c) = HeaderValue::from_str(&format!("{}={valor}; Path=/; HttpOnly; SameSite=Strict; Max-Age={dura}", auth::COOKIE)) {
        r.headers_mut().insert(header::SET_COOKIE, c);
    }
    r
}

#[derive(Deserialize)]
struct Entrar {
    clave: String,
}

/// Prueba una contraseña, de una en una: con muchas peticiones a la vez, todas pasaban antes de contarse el primer fallo.
async fn probar<T>(intentos: &tokio::sync::Mutex<(u32, i64)>, prueba: impl std::future::Future<Output = Res<Option<T>>>) -> Res<Option<T>> {
    let mut intentos = intentos.lock().await;
    let falta = intentos.1 - ahora();
    if falta > 0 {
        let min = (falta as f64 / 60.0).ceil();
        return Err(Fallo(StatusCode::TOO_MANY_REQUESTS, format!("Demasiados intentos fallidos. Espera {min} min.")));
    }
    let bien = prueba.await?;
    if bien.is_some() {
        *intentos = (0, 0);
        return Ok(bien);
    }
    intentos.0 += 1;
    if intentos.0 >= auth::MAX_FALLOS {
        *intentos = (0, ahora() + auth::BLOQUEO_SEG);
        log("AVISO", &format!("Contraseña bloqueada 10 min tras {} contraseñas incorrectas", auth::MAX_FALLOS));
    }
    Ok(None)
}

async fn entrar(State(app): St, Json(c): Json<Entrar>) -> Res<Response> {
    match probar(&app.intentos, app.bd(move |con| Ok(auth::entrar(con, &c.clave)?))).await? {
        Some(t) => Ok(con_cookie(Some(&t), json!({"ok": true}))),
        None => Err(Fallo(StatusCode::UNAUTHORIZED, "Contraseña incorrecta.".into())),
    }
}

async fn salir(State(app): St, h: HeaderMap) -> Res<Response> {
    let token = cookie(&h);
    app.bd(move |c| Ok(auth::salir(c, &token)?)).await?;
    Ok(con_cookie(None, json!({"ok": true})))
}

#[derive(Deserialize)]
struct Clave {
    #[serde(default)]
    actual: String,
    #[serde(default)]
    nueva: String,
}

/// Pone, cambia o quita («nueva» vacía) la contraseña. Quien la cambia sigue dentro.
async fn clave(State(app): St, Json(c): Json<Clave>) -> Res<Response> {
    let (actual, nueva) = (c.actual.clone(), c.nueva);
    probar(&app.intentos_dentro, app.bd(move |con| Ok((!auth::hay_clave(con)? || auth::es_la_clave(con, &actual)?).then_some(())))).await?.ok_or_else(|| malo("La contraseña actual no es correcta."))?;
    let token = app.bd(move |con| auth::cambiar(con, &c.actual, &nueva)).await?;
    app.protegido.store(token.is_some(), Ordering::Relaxed);
    log("INFO", if token.is_some() { "Contraseña puesta o cambiada; se cerraron las demás sesiones" } else { "Contraseña quitada" });
    Ok(con_cookie(token.as_deref(), json!({"ok": true, "protegido": token.is_some()})))
}
