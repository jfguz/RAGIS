//! El catálogo de escalas.
use super::{descarga, J, St};
use crate::escalas;
use crate::estado::App;
use crate::util::{malo, Res};
use axum::{
    extract::{Path as Ruta, State},
    response::Response,
    routing::{get, put},
    Json, Router,
};
use serde::Deserialize;
use serde_json::json;
use std::sync::Arc;

pub fn rutas() -> Router<Arc<App>> {
    Router::new()
        .route("/api/escalas", get(listar).post(crear))
        .route("/api/escalas/detectadas", get(detectadas))
        .route("/api/escalas/{id}", get(ver).put(cambiar).delete(borrar))
        .route("/api/escalas/{id}/csv", get(csv))
        .route("/api/escalas/{id}/estudios", axum::routing::post(sacar))
        .route("/api/escalas/{id}/estudios/{doc}", put(corregir).delete(quitar))
}

async fn listar(State(app): St) -> J {
    Ok(Json(json!({"escalas": app.bd(|c| escalas::listar(c)).await?})))
}

async fn detectadas(State(app): St) -> J {
    Ok(Json(json!({"escalas": app.bd(|c| escalas::detectadas(c)).await?})))
}

#[derive(Deserialize)]
struct Datos {
    nombre: String,
    #[serde(default)]
    siglas: String,
    #[serde(default)]
    nota: String,
}

async fn crear(State(app): St, Json(d): Json<Datos>) -> J {
    Ok(Json(json!({"id": app.bd(move |c| escalas::guardar(c, None, &d.nombre, &d.siglas, &d.nota)).await?})))
}

async fn cambiar(State(app): St, Ruta(id): Ruta<i64>, Json(d): Json<Datos>) -> J {
    app.bd(move |c| escalas::guardar(c, Some(id), &d.nombre, &d.siglas, &d.nota)).await?;
    Ok(Json(json!({"ok": true})))
}

async fn ver(State(app): St, Ruta(id): Ruta<i64>) -> J {
    Ok(Json(app.bd(move |c| escalas::ver(c, id)).await?))
}

async fn borrar(State(app): St, Ruta(id): Ruta<i64>) -> J {
    app.bd(move |c| escalas::borrar(c, id)).await?;
    Ok(Json(json!({"ok": true})))
}

async fn csv(State(app): St, Ruta(id): Ruta<i64>) -> Res<Response> {
    let (nombre, texto) = app.bd(move |c| Ok((escalas::ver(c, id)?, escalas::csv(c, id)?))).await?;
    let siglas = nombre["siglas"].as_str().filter(|s| !s.is_empty()).or(nombre["nombre"].as_str()).unwrap_or("escala").to_string();
    // con marca de orden de bytes: sin ella Excel lee mal los acentos
    Ok(descarga(&format!("escala-{siglas}.csv"), "text/csv; charset=utf-8", format!("\u{feff}{texto}")))
}

#[derive(Deserialize)]
struct Cuales {
    documentos: Vec<i64>,
}

async fn sacar(State(app): St, Ruta(id): Ruta<i64>, Json(q): Json<Cuales>) -> J {
    if q.documentos.is_empty() || q.documentos.len() > 200 {
        return Err(malo("Elige entre 1 y 200 estudios."));
    }
    let nombre = app.bd(move |c| escalas::ver(c, id)).await?["nombre"].as_str().unwrap_or("").to_string();
    let tarea = app.tareas.nueva(format!("Datos de «{nombre}»"));
    let (app2, t) = (app.clone(), tarea.clone());
    tokio::spawn(tarea.clone().con_fases(crate::tareas::EXTRAER, async move {
        match escalas::sacar(&app2, id, q.documentos, || t.cancelada(), |h, n| t.avanzar(h, n, format!("{h} de {n} estudios"))).await {
            Ok(n) => t.terminar(json!({"estudios": n}), format!("{n} estudios")),
            Err(e) => t.fallar(e),
        }
    }));
    Ok(Json(json!({"tarea": tarea.id})))
}

#[derive(Deserialize)]
struct Dato {
    campo: String,
    valor: String,
}

async fn corregir(State(app): St, Ruta((id, doc)): Ruta<(i64, i64)>, Json(d): Json<Dato>) -> J {
    app.bd(move |c| escalas::corregir(c, id, doc, &d.campo, &d.valor)).await?;
    Ok(Json(json!({"ok": true})))
}

async fn quitar(State(app): St, Ruta((id, doc)): Ruta<(i64, i64)>) -> J {
    app.bd(move |c| escalas::quitar_uso(c, id, doc)).await?;
    Ok(Json(json!({"ok": true})))
}
