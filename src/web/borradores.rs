//! Guías de reporte y preguntas de tribunal sobre un borrador propio.
use super::citas::{documento, Papel};
use super::{J, St, SUBIDA};
use crate::borrador::{self, guias};
use crate::estado::App;
use crate::manuscrito;
use crate::util::{externo, malo, Res};
use axum::{
    extract::{DefaultBodyLimit, Multipart, Path as Ruta, Query, State},
    response::Response,
    routing::{get, post, put},
    Json, Router,
};
use serde::Deserialize;
use serde_json::{json, Value};
use std::sync::Arc;

pub fn rutas() -> Router<Arc<App>> {
    Router::new()
        .route("/api/guias", get(ver_guias))
        .route("/api/borradores", get(listar).merge(post(mirar).layer(DefaultBodyLimit::max(SUBIDA))))
        .route("/api/borradores/{id}", get(ver).delete(borrar))
        .route("/api/borradores/{id}/puntos/{i}", put(anotar))
        .route("/api/borradores/{id}/informe", get(informe))
}

async fn ver_guias() -> J {
    let v: Vec<Value> = guias::GUIAS
        .iter()
        .map(|g| {
            let mut x = serde_json::to_value(g).unwrap_or_default();
            x["puntos"] = g.puntos.iter().map(|p| json!({"n": p.0, "apartado": p.1, "es": p.2, "en": p.3})).collect();
            x
        })
        .collect();
    Ok(Json(json!({"guias": v})))
}

async fn listar(State(app): St) -> J {
    Ok(Json(json!({"informes": app.bd(|c| Ok(borrador::listar(c)?)).await?})))
}

async fn mirar(State(app): St, mut m: Multipart) -> J {
    let (mut archivo, mut que, mut cuantas, mut ingles) = (None, String::new(), 12usize, false);
    while let Some(c) = m.next_field().await.map_err(super::mal_subido)? {
        let campo = c.name().unwrap_or("").to_string();
        let nombre = c.file_name().unwrap_or("").to_string();
        let b = c.bytes().await.map_err(super::mal_subido)?;
        let texto = || String::from_utf8_lossy(&b).trim().to_string();
        match campo.as_str() {
            "que" => que = texto(),
            "cuantas" => cuantas = texto().parse().unwrap_or(12).clamp(4, 30),
            "idioma" => ingles = texto() == "en",
            _ if !nombre.is_empty() => archivo = Some((nombre, b)),
            _ => {}
        }
    }
    let (nombre, bytes) = archivo.ok_or_else(|| malo("Elige el manuscrito (.docx, .odt, .md, .qmd, .tex, .txt o .pdf)."))?;
    if !manuscrito::admitido(&nombre) {
        return Err(malo("Formatos admitidos: .docx, .odt, .md, .qmd, .tex, .txt y .pdf."));
    }
    if que != "tribunal" && guias::guia(&que).is_none() {
        return Err(malo("Elige una guía de la lista."));
    }
    let n2 = nombre.clone();
    let texto = tokio::task::spawn_blocking(move || manuscrito::texto_de(&n2, &bytes)).await.map_err(|e| externo(e.to_string()))?.map_err(malo)?;
    if texto.chars().filter(|c| c.is_alphabetic()).count() < 400 {
        return Err(malo("El manuscrito casi no tiene texto."));
    }
    let tarea = app.tareas.nueva(format!("Leer «{nombre}»"));
    let (app2, t) = (app.clone(), tarea.clone());
    tokio::spawn(async move {
        let r = if que == "tribunal" {
            borrador::tribunal(&app2, &nombre, &texto, cuantas, ingles, || t.cancelada(), |h, n, m| t.avanzar(h, n, m)).await
        } else {
            borrador::con_guia(&app2, &nombre, &texto, &que, || t.cancelada(), |h, n, m| t.avanzar(h, n, m)).await
        };
        let tipo = if que == "tribunal" { "tribunal" } else { "guia" };
        match r {
            Ok(v) => match app2.bd(move |c| borrador::guardar(c, tipo, &v)).await {
                Ok(id) => t.terminar(json!({"informe": id}), "Informe listo".to_string()),
                Err(e) => t.fallar(e.1),
            },
            Err(e) => t.fallar(e),
        }
    });
    Ok(Json(json!({"tarea": tarea.id})))
}

async fn ver(State(app): St, Ruta(id): Ruta<i64>) -> J {
    let (tipo, datos) = app.bd(move |c| borrador::leer(c, id)).await?;
    Ok(Json(json!({"id": id, "tipo": tipo, "datos": datos})))
}

async fn borrar(State(app): St, Ruta(id): Ruta<i64>) -> J {
    app.bd(move |c| borrador::borrar(c, id)).await?;
    Ok(Json(json!({"ok": true})))
}

async fn anotar(State(app): St, Ruta((id, i)): Ruta<(i64, usize)>, Json(v): Json<Value>) -> J {
    Ok(Json(app.bd(move |c| borrador::anotar(c, id, i, &v)).await?))
}

#[derive(Deserialize)]
struct Formato {
    formato: String,
    #[serde(default)]
    idioma: String,
}

async fn informe(State(app): St, Ruta(id): Ruta<i64>, Query(f): Query<Formato>) -> Res<Response> {
    let (tipo, v) = app.bd(move |c| borrador::leer(c, id)).await?;
    let base = v["archivo"].as_str().unwrap_or("borrador").rsplit_once('.').map_or("borrador", |x| x.0).to_string();
    let nombre = if tipo == "guia" { format!("{}-{base}", v["guia"].as_str().unwrap_or("guia")) } else { format!("tribunal-{base}") };
    let en = f.idioma == "en";
    documento(&app, Papel { nombre: &nombre, titulo: &base, apaisado: tipo == "guia", en }, &borrador::bloques(&tipo, &v, en), &f.formato).await
}
