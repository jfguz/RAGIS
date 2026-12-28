//! La segunda persona que extrae los datos de una matriz.
use super::revisiones::{nombre, Sesion};
use super::{J, St};
use crate::estado::App;
use crate::matriz::{segunda, Celda};
use crate::util::{malo, Fallo};
use axum::{
    extract::{Path as Ruta, Query, State},
    http::StatusCode,
    routing::{get, put},
    Json, Router,
};
use serde::Deserialize;
use serde_json::json;
use std::sync::Arc;

pub fn rutas() -> Router<Arc<App>> {
    Router::new()
        .route("/api/matrices/{id}/segundo", get(ficha).post(empezar).put(poner).delete(quitar))
        .route("/api/matrices/{id}/segundas", get(personas))
        .route("/api/matrices/{id}/acuerdo", get(acuerdo))
        .route("/api/matrices/{id}/pactado", put(acordar))
}

#[derive(Deserialize)]
struct Quien {
    #[serde(default)]
    revisor: String,
    #[serde(default)]
    idioma: String,
}

/// En un servidor de equipos cada cual extrae con su cuenta: el nombre que llegue no cuenta.
fn propia(sesion: &Sesion, revisor: String) -> String {
    nombre(sesion).unwrap_or(revisor)
}

async fn personas(State(app): St, Ruta(id): Ruta<i64>) -> J {
    Ok(Json(json!({"personas": app.bd(move |c| segunda::personas(c, id)).await?})))
}

async fn ficha(State(app): St, sesion: Sesion, Ruta(id): Ruta<i64>, Query(q): Query<Quien>) -> J {
    let quien = propia(&sesion, q.revisor);
    Ok(Json(app.bd(move |c| segunda::ficha(c, id, &quien)).await?))
}

async fn empezar(State(app): St, sesion: Sesion, Ruta(id): Ruta<i64>, Json(q): Json<Quien>) -> J {
    let hecho = app.bd(move |c| {
        let quien = propia(&sesion, q.revisor);
        segunda::empezar(c, id, &quien, sesion.is_some())?;
        segunda::ficha(c, id, &quien)
    });
    Ok(Json(hecho.await?))
}

#[derive(Deserialize)]
struct Dato {
    #[serde(default)]
    revisor: String,
    documento: i64,
    columna: String,
    /// Sin él, se quita lo que hubiera; vacío, el artículo no lo dice.
    #[serde(default)]
    valor: Option<String>,
    #[serde(default)]
    cita: String,
    #[serde(default)]
    pagina: Option<i64>,
}

async fn poner(State(app): St, sesion: Sesion, Ruta(id): Ruta<i64>, Json(d): Json<Dato>) -> J {
    if d.pagina.is_some_and(|p| p < 1) {
        return Err(malo("La página tiene que ser un número mayor que cero."));
    }
    let hecho = app.bd(move |c| {
        let quien = propia(&sesion, d.revisor);
        let nueva = d.valor.map(|v| Celda { valor: v.trim().into(), cita: d.cita.trim().into(), pagina: d.pagina, estado: "corregida".into() });
        let tx = c.transaction()?;
        segunda::empezar(&tx, id, &quien, sesion.is_some())?;
        segunda::poner(&tx, id, &quien, d.documento, &d.columna, nueva.as_ref(), sesion.is_some())?;
        tx.commit()?;
        segunda::ficha(c, id, &quien)
    });
    Ok(Json(hecho.await?))
}

async fn quitar(State(app): St, sesion: Sesion, Ruta(id): Ruta<i64>, Query(q): Query<Quien>) -> J {
    if sesion.as_ref().is_some_and(|s| s.persona.nombre.trim() != q.revisor.trim() && !s.puede("ajustes")) {
        return Err(Fallo(StatusCode::FORBIDDEN, "Lo que extrajo otra persona solo lo quita quien lleva los ajustes del proyecto.".into()));
    }
    Ok(Json(json!({"quitadas": app.bd(move |c| segunda::quitar(c, id, &q.revisor, sesion.is_some())).await?})))
}

async fn acuerdo(State(app): St, sesion: Sesion, Ruta(id): Ruta<i64>, Query(q): Query<Quien>) -> J {
    let hecho = app.bd(move |c| {
        // con cuentas, lo fija cada estudio al terminarse
        if sesion.is_none() {
            segunda::fijar(c, id, &q.revisor, None)?;
        }
        let mut a = segunda::acuerdo(c, id, &q.revisor)?;
        a["frase"] = json!(segunda::salida::frase(&a, q.idioma == "en"));
        Ok(a)
    });
    Ok(Json(hecho.await?))
}

async fn acordar(State(app): St, sesion: Sesion, Ruta(id): Ruta<i64>, Json(mut x): Json<segunda::Acordado>) -> J {
    let hecho = app.bd(move |c| {
        if let Some(q) = nombre(&sesion) {
            segunda::puede_tocar(c, id, x.documento, &x.columna, Some(&q))?;
            x.quien = q;
        }
        segunda::acordar(c, id, &x)
    });
    hecho.await?;
    Ok(Json(json!({"ok": true})))
}
