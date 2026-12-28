//! Encender y apagar el panel de RAGIS dentro de Word (`citar_word::servidor`), y bajar lo que Word necesita para
//! encontrarlo. Está apagado hasta que la persona lo enciende.
use super::{descarga, J, St};
use crate::citar_word::{certificado, servidor::{arrancar, encendido, guardada, parar, puerto}};
use crate::estado::App;
use crate::util::{malo, sha256, Res};
use axum::{extract::State, response::Response, routing::get, Json, Router};
use serde_json::json;
use std::sync::Arc;

pub fn rutas() -> Router<Arc<App>> {
    Router::new().route("/api/word/panel", get(ver).post(encender).delete(apagar)).route("/api/word/manifiesto", get(manifiesto)).route("/api/word/certificado", get(bajar_certificado))
}

async fn ver(State(app): St) -> J {
    let activo = encendido();
    Ok(Json(json!({
        "activo": activo, "puerto": puerto(), "sistema": std::env::consts::OS,
        "certificado": activo.then(|| certificado::rutas(&app.datos).0), "huella": certificado::huella(&app.datos), "dias": certificado::caduca(&app.datos)
    })))
}

/// Lo enciende, o le cambia la clave. La clave se enseña una vez: aquí solo queda su huella.
async fn encender(State(app): St) -> J {
    if app.equipo {
        return Err(malo("El panel de Word solo funciona con el RAGIS de tu propio equipo."));
    }
    let nuevo = certificado::asegurar(&app.datos).map_err(malo)?;
    let clave = crate::auth::token();
    let huella = sha256(clave.as_bytes());
    std::fs::write(guardada(&app), json!({"clave": huella}).to_string()).map_err(|e| malo(crate::util::al_escribir("la clave del panel", &e)))?;
    crate::util::solo_dueno(&guardada(&app), 0o600);
    arrancar(&app).await.map_err(malo)?;
    Ok(Json(json!({"clave": clave, "certificado_nuevo": nuevo})))
}

async fn apagar(State(app): St) -> J {
    parar();
    let _ = std::fs::remove_file(guardada(&app));
    certificado::borrar(&app.datos);
    Ok(Json(json!({"ok": true})))
}

async fn manifiesto(State(app): St) -> Res<Response> {
    if app.equipo {
        return Err(malo("El panel de Word solo funciona con el RAGIS de tu propio equipo."));
    }
    Ok(descarga("ragis-word.xml", "application/xml", include_str!("../../complemento-word/manifiesto.xml").replace("{puerto}", &puerto().to_string())))
}

async fn bajar_certificado(State(app): St) -> Res<Response> {
    let c = std::fs::read(certificado::rutas(&app.datos).0).map_err(|_| malo("Enciende antes el panel de Word: el certificado se crea entonces."))?;
    Ok(descarga("ragis-word.crt", "application/x-x509-ca-cert", c))
}
