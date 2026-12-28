//! Entrevistas con tiempos: el minuto de cada frase, y sacarlas otra vez en .srt o .vtt.
use super::citas::{documento, Papel};
use super::{descarga, J, St};
use crate::entrevistas::{grabacion, subtitulos, tiempos};
use crate::estado::App;
use crate::util::{malo, Res};
use axum::{
    extract::{Path as Ruta, Query, State},
    response::Response,
    routing::get,
    Json, Router,
};
use serde::Deserialize;
use serde_json::json;
use std::sync::Arc;

pub fn rutas() -> Router<Arc<App>> {
    Router::new().route("/api/propios/{id}/tiempos", get(los_tiempos)).route("/api/propios/{id}/transcripcion", get(transcripcion))
}

/// Dónde está cada frase en el texto y cuándo se dice, y lo que se sabe de su grabación.
async fn los_tiempos(State(app): St, Ruta(id): Ruta<i64>) -> J {
    let datos = app.datos.clone();
    let (marcas, g) = app.bd(move |c| Ok((tiempos::de(c, id)?, grabacion::de(c, id)?))).await?;
    let suena = g.as_ref().is_some_and(|g| grabacion::ruta(&datos, &g.archivo).is_some());
    Ok(Json(json!({"marcas": marcas, "grabacion": g, "suena": suena})))
}

#[derive(Deserialize)]
struct Sacar {
    /// srt | vtt | csv, y los de un documento
    formato: String,
    #[serde(default)]
    idioma: String,
}

async fn transcripcion(State(app): St, Ruta(id): Ruta<i64>, Query(q): Query<Sacar>) -> Res<Response> {
    let en = q.idioma == "en";
    let (titulo, v, g) = app.bd(move |c| Ok((crate::biblioteca::obtener(c, id)?.titulo, tiempos::frases(c, id)?, grabacion::de(c, id)?))).await?;
    if v.is_empty() {
        return Err(malo("Esta entrevista no tiene tiempos."));
    }
    let nota = match g.filter(|g| g.por_revisar()) {
        Some(g) if en => format!("Automatic transcript made with {}, not yet reviewed against the recording.", g.modelo),
        Some(g) => format!("Transcripción automática hecha con {}, sin revisar todavía con la grabación.", g.modelo),
        None => String::new(),
    };
    // el nombre del archivo no lleva el título: puede decir de quién es
    let nombre = format!("{}-{id}", if en { "interview" } else { "entrevista" });
    Ok(match q.formato.as_str() {
        "srt" => descarga(&format!("{nombre}.srt"), "application/x-subrip; charset=utf-8", subtitulos::a_srt(&v)),
        "vtt" => descarga(&format!("{nombre}.vtt"), "text/vtt; charset=utf-8", subtitulos::a_vtt(&v, &nota)),
        "csv" => descarga(&format!("{nombre}.csv"), "text/csv; charset=utf-8", subtitulos::a_csv(&v, en)),
        f => documento(&app, Papel { nombre: &nombre, titulo: &titulo, apaisado: false, en }, &subtitulos::en_bloques(&v, &nota, en), f).await?,
    })
}
