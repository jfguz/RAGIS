//! La certeza de la evidencia (GRADE) de cada resultado de una revisión.
use super::citas::{documento, Papel};
use super::{descarga, J, St};
use crate::certeza::{self, Datos};
use crate::estado::App;
use crate::revision;
use crate::util::{malo, Res};
use axum::extract::{Path as Ruta, Query, State};
use axum::response::Response;
use axum::routing::{get, put};
use axum::{Json, Router};
use serde::Deserialize;
use serde_json::json;
use std::sync::Arc;

pub fn rutas() -> Router<Arc<App>> {
    Router::new()
        .route("/api/revisiones/{id}/certeza", get(ver).post(crear))
        .route("/api/revisiones/{id}/certeza/pistas", get(pistas))
        .route("/api/revisiones/{id}/certeza/exportar", get(exportar))
        .route("/api/certezas/{id}", put(guardar).delete(borrar))
}

async fn ver(State(app): St, Ruta(id): Ruta<i64>) -> J {
    Ok(Json(app.bd(move |c| certeza::en_json(c, id)).await?))
}

#[derive(Deserialize)]
struct Valorado {
    resultado: String,
    #[serde(flatten)]
    datos: Datos,
}

async fn crear(State(app): St, Ruta(id): Ruta<i64>, Json(v): Json<Valorado>) -> J {
    Ok(Json(json!({"id": app.bd(move |c| certeza::crear(c, id, &v.resultado, &v.datos)).await?})))
}

async fn guardar(State(app): St, Ruta(id): Ruta<i64>, Json(v): Json<Valorado>) -> J {
    app.bd(move |c| certeza::guardar(c, id, &v.resultado, &v.datos)).await?;
    Ok(Json(json!({"ok": true})))
}

async fn borrar(State(app): St, Ruta(id): Ruta<i64>) -> J {
    app.bd(move |c| certeza::borrar(c, id)).await?;
    Ok(Json(json!({"ok": true})))
}

#[derive(Deserialize)]
struct Mirar {
    meta: Option<i64>,
    participantes: Option<i64>,
    #[serde(default)]
    efecto: String,
    basal: Option<f64>,
    #[serde(default)]
    basal_de: String,
}

async fn pistas(State(app): St, Ruta(id): Ruta<i64>, Query(q): Query<Mirar>) -> J {
    Ok(Json(app.bd(move |c| certeza::pistas(c, id, &Datos { meta: q.meta, participantes: q.participantes, efecto: q.efecto, basal: q.basal, basal_de: q.basal_de, ..Default::default() })).await?))
}

#[derive(Deserialize)]
struct Salida {
    #[serde(default)]
    formato: String,
    #[serde(default)]
    idioma: String,
}

async fn exportar(State(app): St, Ruta(id): Ruta<i64>, Query(s): Query<Salida>) -> Res<Response> {
    let en = s.idioma == "en";
    let (r, hay, bloques, csv) = app.bd(move |c| Ok((revision::obtener(c, id)?, certeza::hay(c, id)?, certeza::documento(c, id, en)?, certeza::csv(c, id, en)?))).await?;
    if !hay {
        return Err(malo("Aún no hay resultados valorados."));
    }
    let nombre = format!("{}-{}", if en { "summary-of-findings" } else { "resumen-de-resultados" }, r.nombre);
    if s.formato == "csv" {
        return Ok(descarga(&format!("{nombre}.csv"), "text/csv; charset=utf-8", format!("\u{feff}{csv}")));
    }
    documento(&app, Papel { nombre: &nombre, titulo: if en { "Summary of findings" } else { "Resumen de resultados" }, apaisado: true, en }, &bloques, &s.formato).await
}
