//! La segunda persona que criba una revisión.
use super::{importacion::leer_un_archivo, J, St};
use crate::equipos::{ciegas, personas::Quien as Sesion};
use crate::estado::App;
use crate::segundo;
use crate::util::{malo, no_existe, Fallo};
use axum::{
    extract::{DefaultBodyLimit, Multipart, Path as Ruta, Query, State},
    http::StatusCode,
    routing::{get, post, put},
    Extension, Json, Router,
};
use rusqlite::OptionalExtension;
use serde::Deserialize;
use serde_json::json;
use std::sync::Arc;

pub fn rutas() -> Router<Arc<App>> {
    Router::new()
        .route("/api/revisiones/{id}/revisores", get(revisores).delete(quitar))
        .route("/api/revisiones/{id}/acuerdo", get(acuerdo))
        .route("/api/revisiones/{id}/segundo", get(pendientes).merge(post(importar).layer(DefaultBodyLimit::max(super::SUBIDA))))
        .route("/api/registros/{id}/segundo", put(decidir))
        .route("/api/registros/{id}/pactado", put(pactar))
}

#[derive(Deserialize)]
struct Quien {
    #[serde(default)]
    revisor: String,
    #[serde(default = "ta")]
    fase: String,
}

fn ta() -> String {
    "ta".into()
}

async fn revisores(State(app): St, Ruta(id): Ruta<i64>) -> J {
    Ok(Json(json!({"revisores": app.bd(move |c| segundo::revisores(c, id)).await?})))
}

/// En un servidor de equipos, las decisiones de otra persona solo las toca quien lleva los ajustes del proyecto.
fn de_otra(sesion: &Option<Extension<Sesion>>, revisor: &str, mensaje: &str) -> Result<(), Fallo> {
    if sesion.as_ref().is_some_and(|s| s.persona.nombre.trim() != revisor.trim() && !s.puede("ajustes")) {
        return Err(Fallo(StatusCode::FORBIDDEN, mensaje.into()));
    }
    Ok(())
}

async fn quitar(State(app): St, sesion: Option<Extension<Sesion>>, Ruta(id): Ruta<i64>, Query(q): Query<Quien>) -> J {
    de_otra(&sesion, &q.revisor, "Las decisiones de otra persona solo las quita quien lleva los ajustes del proyecto.")?;
    let hecho = app.bd(move |c| {
        sesion.map(|s| ciegas::de_golpe(c, id, &s)).transpose()?;
        segundo::quitar(c, id, &q.revisor)
    });
    Ok(Json(json!({"quitadas": hecho.await?})))
}

async fn acuerdo(State(app): St, sesion: Option<Extension<Sesion>>, Ruta(id): Ruta<i64>, Query(q): Query<Quien>) -> J {
    let hecho = app.bd(move |c| {
        if sesion.is_none() {
            segundo::fijar(c, id, &q.revisor, &q.fase)?;
        }
        segundo::acuerdo(c, id, &q.revisor, &q.fase)
    });
    Ok(Json(hecho.await?))
}

async fn pendientes(State(app): St, sesion: Option<Extension<Sesion>>, Ruta(id): Ruta<i64>, Query(q): Query<Quien>) -> J {
    de_otra(&sesion, &q.revisor, "Lo que le queda por cribar a otra persona solo lo ve quien lleva los ajustes del proyecto.")?;
    Ok(Json(json!({"registros": app.bd(move |c| segundo::pendientes(c, id, &q.revisor, &q.fase)).await?})))
}

async fn importar(State(app): St, sesion: Option<Extension<Sesion>>, Ruta(id): Ruta<i64>, Query(q): Query<Quien>, mut m: Multipart) -> J {
    // el archivo pisa lo que esa persona ya hubiera decidido
    de_otra(&sesion, &q.revisor, "Trae solo tu propio archivo: el de otra persona lo trae quien lleva los ajustes del proyecto.")?;
    let (nombre, texto) = leer_un_archivo(&mut m).await?;
    let hecho = app.bd(move |c| {
        sesion.map(|s| ciegas::de_golpe(c, id, &s)).transpose()?;
        segundo::importar(c, id, &q.revisor, &nombre, &texto)
    });
    Ok(Json(hecho.await?))
}

#[derive(Deserialize)]
struct Decide {
    #[serde(default)]
    revisor: String,
    fase: String,
    decision: String,
    #[serde(default)]
    razon: String,
    /// Al resolver un desacuerdo: consenso, tercera o una, y el nombre.
    #[serde(default)]
    como: String,
    #[serde(default)]
    quien: String,
}

async fn decidir(State(app): St, sesion: Option<Extension<Sesion>>, Ruta(id): Ruta<i64>, Json(d): Json<Decide>) -> J {
    // en un servidor de equipos nadie criba con el nombre de otra persona
    if sesion.as_ref().is_some_and(|s| s.persona.nombre != d.revisor) {
        return Err(malo("Criba con tu propia cuenta: tus decisiones llevan tu nombre."));
    }
    let hecho = app.bd(move |c| {
        let tx = c.transaction()?;
        sesion.map(|s| ciegas::como_segunda(&tx, id, &d.fase, &d.decision, &s)).transpose()?;
        segundo::decidir(&tx, id, &d.revisor, &d.fase, &d.decision, &d.razon)?;
        Ok(tx.commit()?)
    });
    hecho.await?;
    Ok(Json(json!({"ok": true})))
}

async fn pactar(State(app): St, sesion: Option<Extension<Sesion>>, Ruta(id): Ruta<i64>, Json(mut d): Json<Decide>) -> J {
    let hecho = app.bd(move |c| {
        if let Some(s) = sesion {
            d.quien = s.persona.nombre.clone();
            let revision = c.query_row("SELECT revision_id FROM registros WHERE id=?", [id], |r| r.get(0)).optional()?.ok_or_else(|| no_existe("No existe ese registro."))?;
            ciegas::exige(c, revision, Some(&s.persona.nombre), &d.fase)?;
        }
        segundo::resolver(c, id, &d.fase, &d.decision, &d.razon, &d.como, &d.quien)
    });
    hecho.await?;
    Ok(Json(json!({"ok": true})))
}
