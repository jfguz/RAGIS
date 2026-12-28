//! Metaanálisis para explorar, dentro de la Matriz.
use super::{descarga, J, St};
use crate::estado::App;
use crate::metaanalisis::{self as meta, guardados, Entrada, Estudio};
use crate::util::Res;
use axum::{
    extract::{Path as Ruta, Query, State},
    http::header,
    response::{IntoResponse, Response},
    routing::get,
    Json, Router,
};
use serde::Deserialize;
use serde_json::{json, Value};
use std::sync::Arc;

pub fn rutas() -> Router<Arc<App>> {
    Router::new()
        .route("/api/metaanalisis", get(listar).post(crear))
        .route("/api/metaanalisis/convertir", get(convertir))
        .route("/api/metaanalisis/{id}", get(ver).put(guardar).delete(borrar))
        .route("/api/metaanalisis/{id}/grafico/{cual}", get(grafico))
        .route("/api/metaanalisis/{id}/r", get(guion))
}

async fn listar(State(app): St) -> J {
    Ok(Json(json!({"metaanalisis": app.bd(|c| guardados::listar(c)).await?})))
}

#[derive(Deserialize)]
struct Nuevo {
    nombre: String,
    medida: String,
    #[serde(default)]
    matriz: Option<i64>,
    #[serde(default)]
    documentos: Vec<i64>,
    #[serde(default)]
    estudios: Vec<Estudio>,
}

async fn crear(State(app): St, sesion: super::revisiones::Sesion, Json(n): Json<Nuevo>) -> J {
    let id = app
        .bd(move |c| {
            let estudios = match n.matriz {
                Some(m) => {
                    crate::matriz::segunda::exige(c, m, super::revisiones::nombre(&sesion).as_deref())?;
                    guardados::de_matriz(c, m, &n.medida, &n.documentos)?
                }
                None => n.estudios,
            };
            guardados::guardar(c, None, &Entrada { medida: n.medida, titulo: n.nombre, estudios, ..Default::default() })
        })
        .await?;
    Ok(Json(json!({"id": id})))
}

fn con_resultado(id: i64, e: Entrada) -> Value {
    let (resultado, aviso) = match meta::calcular(&e) {
        Ok(r) => (Some(r), None),
        Err(f) => (None, Some(f.1)),
    };
    // por qué no entra cada estudio al que le falta algo
    let motivos: Vec<Option<String>> = e.estudios.iter().map(|s| meta::efecto(&e.medida, s).err()).collect();
    json!({"id": id, "nombre": e.titulo, "medida": e.medida, "metodo": e.metodo, "grupo": e.grupo, "moderador": e.moderador, "estudios": e.estudios, "motivos": motivos, "resultado": resultado, "aviso": aviso})
}

/// El análisis con sus avisos: a los que salen de las cifras se suma lo que ya se dijo en una revisión.
fn ficha(c: &rusqlite::Connection, id: i64) -> Res<Value> {
    let e = guardados::leer(c, id)?;
    let otros = guardados::mismo_estudio(c, &e)?;
    let mut x = con_resultado(id, e);
    // con corchetes, un resultado vacío pasaría a ser {"avisos": null} y la pantalla creería que lo hay
    if let Some(a) = x.pointer_mut("/resultado/avisos").and_then(Value::as_array_mut) {
        a.extend(otros.into_iter().map(Value::from));
    }
    Ok(x)
}

pub(super) async fn ver(State(app): St, Ruta(id): Ruta<i64>) -> J {
    Ok(Json(app.bd(move |c| ficha(c, id)).await?))
}

async fn guardar(State(app): St, Ruta(id): Ruta<i64>, Json(e): Json<Entrada>) -> J {
    Ok(Json(app.bd(move |c| guardados::guardar(c, Some(id), &e).and_then(|_| ficha(c, id))).await?))
}

async fn borrar(State(app): St, Ruta(id): Ruta<i64>) -> J {
    app.bd(move |c| Ok(c.execute("DELETE FROM metaanalisis WHERE id=?", [id])?)).await?;
    Ok(Json(json!({"ok": true})))
}

#[derive(Deserialize)]
struct Idioma {
    #[serde(default)]
    idioma: String,
}

async fn grafico(State(app): St, Ruta((id, cual)): Ruta<(i64, String)>, Query(i): Query<Idioma>) -> Res<Response> {
    let e = app.bd(move |c| guardados::leer(c, id)).await?;
    let r = meta::calcular(&e)?;
    let en = i.idioma == "en";
    let svg = match cual.as_str() {
        "embudo" => meta::embudo_svg(&r, en),
        "burbujas" => meta::burbujas_svg(&r, &e.moderador, en),
        _ => meta::bosque_svg(&r, &e.titulo, en),
    };
    Ok(([(header::CONTENT_TYPE, "image/svg+xml; charset=utf-8"), (header::CACHE_CONTROL, "no-store")], svg).into_response())
}

async fn guion(State(app): St, Ruta(id): Ruta<i64>, Query(i): Query<Idioma>) -> Res<Response> {
    let e = app.bd(move |c| guardados::leer(c, id)).await?;
    Ok(descarga(&format!("{}.R", e.titulo), "text/plain; charset=utf-8", guardados::guion(&e, i.idioma == "en")))
}

#[derive(Deserialize)]
struct Conversion {
    de: String,
    valor: f64,
}

async fn convertir(Query(c): Query<Conversion>) -> J {
    Ok(Json(meta::convertir(&c.de, c.valor)?))
}
