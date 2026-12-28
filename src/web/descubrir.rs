//! Descubrir: colecciones de artículos semilla y lo que hay cerca de ellos en la red de citas.
use super::{J, St};
use crate::descubrir::{avisos, buscar, coleccion, pedir, red, tablas, Obra};
use crate::estado::App;
use crate::literatura::{mensaje_error, verificar::forma_de_doi, Fuente};
use crate::util::{externo, malo, no_existe, Res};
use axum::{
    extract::{Path as Ruta, Query, State},
    routing::{delete, get, post},
    Json, Router,
};
use serde::Deserialize;
use serde_json::json;
use std::sync::Arc;

pub fn rutas() -> Router<Arc<App>> {
    Router::new()
        .route("/api/descubrir", get(listar).post(crear))
        .route("/api/descubrir/{id}", get(ver).put(renombrar).delete(borrar))
        .route("/api/descubrir/{id}/semillas", post(sembrar))
        .route("/api/descubrir/{id}/semillas/{semilla}", delete(quitar_semilla))
        .route("/api/descubrir/{id}/buscar", post(preguntar))
        .route("/api/descubrir/{id}/mapa", get(mapa))
        .route("/api/descubrir/{id}/descartes", get(descartadas).post(descartar).delete(recuperar))
        .route("/api/descubrir/{id}/avisos", post(vigilar).delete(dejar))
}

async fn listar(State(app): St) -> J {
    let sin_red = app.fuentes.sin_red();
    Ok(Json(json!({"colecciones": app.bd(|c| coleccion::listar(c)).await?, "sin_red": sin_red, "con_clave": !app.cfg().openalex_clave.is_empty()})))
}

#[derive(Deserialize)]
struct Nueva {
    nombre: String,
    #[serde(flatten)]
    semillas: coleccion::Nuevas,
}

async fn crear(State(app): St, Json(n): Json<Nueva>) -> J {
    let id = app
        .bd(move |c| {
            let tx = c.transaction()?;
            let id = coleccion::crear(&tx, &n.nombre)?;
            coleccion::sembrar(&tx, id, &n.semillas)?;
            tx.commit()?;
            Ok(id)
        })
        .await?;
    Ok(Json(json!({"id": id})))
}

async fn ver(State(app): St, Ruta(id): Ruta<i64>) -> J {
    let sin_red = app.fuentes.sin_red();
    let mut v = app.bd(move |c| coleccion::ver(c, id)).await?;
    v["sin_red"] = json!(sin_red);
    Ok(Json(v))
}

#[derive(Deserialize)]
struct Nombre {
    nombre: String,
}

async fn renombrar(State(app): St, Ruta(id): Ruta<i64>, Json(n): Json<Nombre>) -> J {
    app.bd(move |c| coleccion::renombrar(c, id, &n.nombre)).await?;
    Ok(Json(json!({"ok": true})))
}

async fn borrar(State(app): St, Ruta(id): Ruta<i64>) -> J {
    app.bd(move |c| coleccion::borrar(c, id)).await?;
    Ok(Json(json!({"ok": true})))
}

async fn sembrar(State(app): St, Ruta(id): Ruta<i64>, Json(n): Json<coleccion::Nuevas>) -> J {
    Ok(Json(json!({"nuevas": app.bd(move |c| coleccion::sembrar(c, id, &n)).await?})))
}

async fn quitar_semilla(State(app): St, Ruta((id, semilla)): Ruta<(i64, i64)>) -> J {
    app.bd(move |c| coleccion::quitar_semilla(c, id, semilla)).await?;
    Ok(Json(json!({"ok": true})))
}

#[derive(Deserialize, Default)]
#[serde(default)]
struct Como {
    /// Volver a preguntar también por lo que ya estaba guardado.
    todo: bool,
}

async fn preguntar(State(app): St, Ruta(id): Ruta<i64>, Json(q): Json<Como>) -> J {
    Ok(Json(json!({"tarea": buscar::lanzar(&app, id, q.todo).await?})))
}

#[derive(Deserialize, Default)]
#[serde(default)]
struct Dibujo {
    orden: String,
    /// Las sugerencias que pasan los filtros de la vista, separadas por comas; sin esto, las más cercanas.
    obras: Option<String>,
}

async fn mapa(State(app): St, Ruta(id): Ruta<i64>, Query(q): Query<Dibujo>) -> J {
    Ok(Json(app.bd(move |c| red::dibujo(c, id, q.orden == "anio", q.obras.map(|x| x.split(',').map(String::from).collect()))).await?))
}

async fn descartadas(State(app): St, Ruta(id): Ruta<i64>) -> J {
    let v = app
        .bd(move |c| {
            let b = tablas::Biblioteca::leer(c)?;
            Ok(coleccion::descartadas(c, id)?.iter().map(|(_, o)| coleccion::a_json(o, &b)).collect::<Vec<_>>())
        })
        .await?;
    Ok(Json(json!({"obras": v})))
}

/// Una obra por su identificador de OpenAlex o por su DOI.
#[derive(Deserialize, Default)]
#[serde(default)]
struct Cual {
    obra: String,
    doi: String,
}

async fn descartar(State(app): St, Ruta(id): Ruta<i64>, Json(q): Json<Cual>) -> J {
    let o = conocida(&app, &q).await?;
    app.bd(move |c| {
        tablas::guardar_obras(c, std::slice::from_ref(&o))?;
        coleccion::descartar(c, id, &o)
    })
    .await?;
    Ok(Json(json!({"ok": true})))
}

/// La obra guardada o, si no lo está, la que diga OpenAlex.
async fn conocida(app: &Arc<App>, q: &Cual) -> Res<Obra> {
    let k = q.obra.clone();
    if let Some(o) = app.bd(move |c| Ok(tablas::leer_obras(c, [&k])?.remove(&k))).await? {
        return Ok(o);
    }
    let doi = crate::texto::limpiar_doi(&q.doi);
    let id = if forma_de_doi(&doi) { format!("doi:{doi}") } else if q.obra.starts_with('W') && q.obra[1..].bytes().all(|b| b.is_ascii_digit()) { q.obra.clone() } else { return Err(malo("No se sabe qué obra es: hace falta su DOI.")) };
    let cred = app.cred();
    pedir::una(&app.fuentes, &cred, &id).await.map_err(|e| externo(mensaje_error(Fuente::OpenAlex, &e, !cred.openalex_clave.is_empty())))?.ok_or_else(|| no_existe("OpenAlex no conoce esa obra."))
}

async fn recuperar(State(app): St, Ruta(id): Ruta<i64>, Query(q): Query<Cual>) -> J {
    app.bd(move |c| coleccion::recuperar(c, id, &q.obra)).await?;
    Ok(Json(json!({"ok": true})))
}

/// Vigila la colección y toma nota de lo que ya hay: desde aquí, lo demás es nuevo.
async fn vigilar(State(app): St, Ruta(id): Ruta<i64>) -> J {
    let v = avisos::vigilar(&app, id).await?;
    Ok(Json(json!({"vigilancia": v, "tarea": super::novedades::lanzar(&app, v).await?})))
}

async fn dejar(State(app): St, Ruta(id): Ruta<i64>) -> J {
    avisos::dejar(&app, id).await?;
    Ok(Json(json!({"ok": true})))
}
