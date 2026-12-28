//! Responder a los revisores: la carta partida en comentarios, las dos versiones del manuscrito y la carta de respuesta.
use super::citas::{documento, formulario, Papel};
use super::{J, St, SUBIDA};
use crate::estado::App;
use crate::manuscrito;
use crate::revisores::{self, carta, redactar, Comentario};
use crate::util::{externo, malo, no_existe, Res};
use axum::{
    extract::{DefaultBodyLimit, Multipart, Path as Ruta, Query, State},
    response::Response,
    routing::{get, post, put},
    Json, Router,
};
use serde::Deserialize;
use serde_json::json;
use std::sync::Arc;

pub fn rutas() -> Router<Arc<App>> {
    Router::new()
        .route("/api/revisores", get(listar).merge(post(crear).layer(DefaultBodyLimit::max(SUBIDA))))
        .route("/api/revisores/{id}", get(ver).delete(borrar))
        .route("/api/revisores/{id}/version", post(version).layer(DefaultBodyLimit::max(SUBIDA)))
        .route("/api/revisores/{id}/carta", get(exportar))
        .route("/api/revisores/comentarios/{id}", put(guardar))
        .route("/api/revisores/comentarios/{id}/arreglar", post(arreglar))
        .route("/api/revisores/comentarios/{id}/redactar", post(borrador))
}

async fn listar(State(app): St) -> J {
    Ok(Json(json!({"rondas": app.bd(|c| Ok(revisores::lista(c)?)).await?})))
}

/// La carta llega pegada o en un archivo.
async fn crear(State(app): St, m: Multipart) -> J {
    let (campos, archivo) = formulario(m).await?;
    let de = |k: &str| campos.get(k).cloned().unwrap_or_default();
    let mut texto = de("carta");
    if let Some((nombre, b)) = archivo {
        texto = leer(nombre, b).await?;
    }
    let titulo = if de("titulo").is_empty() { "Respuesta a los revisores".to_string() } else { de("titulo").chars().take(300).collect() };
    let idioma = de("idioma");
    let id = app.bd(move |c| revisores::crear(c, &titulo, &idioma, &texto)).await?;
    Ok(Json(json!({"id": id})))
}

async fn leer(nombre: String, b: axum::body::Bytes) -> Res<String> {
    if !manuscrito::admitido(&nombre) {
        return Err(malo("Formatos admitidos: .docx, .odt, .md, .qmd, .tex, .txt y .pdf."));
    }
    tokio::task::spawn_blocking(move || manuscrito::texto_de(&nombre, &b)).await.map_err(|e| externo(e.to_string()))?.map_err(malo)
}

async fn ver(State(app): St, Ruta(id): Ruta<i64>) -> J {
    Ok(Json(app.bd(move |c| revisores::ver(c, id)).await?))
}

async fn borrar(State(app): St, Ruta(id): Ruta<i64>) -> J {
    match app.bd(move |c| Ok(c.execute("DELETE FROM revisores_rondas WHERE id=?", [id])?)).await? {
        0 => Err(no_existe("Esa revisión ya no existe.")),
        _ => Ok(Json(json!({"ok": true}))),
    }
}

/// El manuscrito que se envió (`antes`) o el nuevo (`despues`).
async fn version(State(app): St, Ruta(id): Ruta<i64>, m: Multipart) -> J {
    let (campos, archivo) = formulario(m).await?;
    let (nombre, b) = archivo.ok_or_else(|| malo("Elige el manuscrito (.docx, .odt, .md, .qmd, .tex, .txt o .pdf)."))?;
    let consulta = match campos.get("cual").map(String::as_str) {
        Some("antes") => "UPDATE revisores_rondas SET antes=?, nombre_antes=? WHERE id=?",
        Some("despues") => "UPDATE revisores_rondas SET despues=?, nombre_despues=? WHERE id=?",
        _ => return Err(malo("Di si es la versión que enviaste o la nueva.")),
    };
    let texto = leer(nombre.clone(), b).await?;
    if texto.chars().filter(|c| c.is_alphabetic()).count() < 200 {
        return Err(malo("El manuscrito casi no tiene texto."));
    }
    match app.bd(move |c| Ok(c.execute(consulta, rusqlite::params![texto, nombre, id])?)).await? {
        0 => Err(no_existe("Esa revisión ya no existe.")),
        _ => Ok(Json(app.bd(move |c| revisores::ver(c, id)).await?)),
    }
}

async fn guardar(State(app): St, Ruta(id): Ruta<i64>, Json(c): Json<Comentario>) -> J {
    let faltas = app
        .bd(move |con| {
            revisores::guardar(con, id, &c)?;
            let (ronda, c) = revisores::comentario(con, id)?;
            Ok(revisores::faltas_json(&c, &revisores::ronda(con, ronda)?.despues))
        })
        .await?;
    Ok(Json(json!({"faltas": faltas})))
}

#[derive(Deserialize)]
struct Arreglo {
    que: String,
    #[serde(default)]
    valor: String,
}

async fn arreglar(State(app): St, Ruta(id): Ruta<i64>, Json(a): Json<Arreglo>) -> J {
    app.bd(move |con| revisores::arreglar(con, id, &a.que, &a.valor)).await?;
    Ok(Json(json!({"ok": true})))
}

/// Un borrador hecho con lo anotado. Queda como propuesta hasta que la persona lo acepta.
async fn borrador(State(app): St, Ruta(id): Ruta<i64>) -> J {
    let (c, citas, idioma) = app
        .bd(move |con| {
            let (ronda, c) = revisores::comentario(con, id)?;
            let citas = c.apoyos.iter().map(|a| crate::biblioteca::obtener(con, a.doc_id).map(|d| crate::mapa::citas::cita(d.firma(), d.anio, &d.titulo)).unwrap_or_default()).collect::<Vec<_>>();
            Ok((c, citas, revisores::ronda(con, ronda)?.idioma))
        })
        .await?;
    if !redactar::se_puede(&c) {
        return Err(malo("Elige qué hiciste y cuéntalo en una frase, o señala el cambio. La IA no puede saberlo."));
    }
    let redactar::Borrador { texto, quitadas, escueto } = redactar::borrador(&app.ia(redactar::TAREA), &c, &citas, &idioma).await.map_err(externo)?;
    let t = texto.clone();
    app.bd(move |con| Ok(con.execute("UPDATE revisores_comentarios SET propuesta=? WHERE id=?", rusqlite::params![t, id])?)).await?;
    crate::usos::anotar(&app, redactar::TAREA, "").await;
    Ok(Json(json!({"propuesta": texto, "quitadas": quitadas, "escueto": escueto})))
}

#[derive(Deserialize)]
struct Formato {
    formato: String,
    /// carta | tabla
    #[serde(default)]
    que: String,
}

async fn exportar(State(app): St, Ruta(id): Ruta<i64>, Query(f): Query<Formato>) -> Res<Response> {
    let tabla = f.que == "tabla";
    let (b, en) = app
        .bd(move |c| {
            let r = revisores::ronda(c, id)?;
            let v = revisores::comentarios(c, id)?;
            Ok((if tabla { carta::tabla(&r, &v) } else { carta::carta(c, &r, &v)? }, r.idioma == "en"))
        })
        .await?;
    let papel = match (tabla, en) {
        (false, true) => Papel { nombre: "response-to-reviewers", titulo: "Response to the reviewers", apaisado: false, en },
        (false, false) => Papel { nombre: "respuesta-a-revisores", titulo: "Respuesta a los revisores", apaisado: false, en },
        (true, true) => Papel { nombre: "comment-tracker", titulo: "Comment tracker", apaisado: true, en },
        (true, false) => Papel { nombre: "seguimiento-de-comentarios", titulo: "Seguimiento de los comentarios", apaisado: true, en },
    };
    documento(&app, papel, &b, &f.formato).await
}
