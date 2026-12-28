//! Riesgo de sesgo de los estudios incluidos: la tabla, cada juicio y las figuras.
use super::citas::{documento, Papel};
use super::{descarga, J, St};
use crate::estado::App;
use crate::equipos::{ciegas, personas::Quien as Sesion};
use crate::sesgo::{self, salida, segunda, Juicio};
use crate::util::{malo, Fallo, Res};
use axum::http::StatusCode;
use crate::revision;
use axum::extract::{Path as Ruta, Query, State};
use axum::response::Response;
use axum::routing::{delete, get, put};
use axum::{Extension, Json, Router};
use serde::Deserialize;
use serde_json::json;
use std::sync::Arc;

pub fn rutas() -> Router<Arc<App>> {
    Router::new().route("/api/revisiones/{id}/sesgo", get(ver).put(elegir)).route("/api/revisiones/{id}/sesgo/figura", get(figura))
        .route("/api/revisiones/{id}/sesgo/acuerdo", get(acuerdo))
        .route("/api/revisiones/{id}/sesgo/segundo", delete(quitar))
        .route("/api/registros/{id}/sesgo/{dominio}", put(juzgar))
        .route("/api/registros/{id}/sesgo/{dominio}/pactado", put(pactar))
        .route("/api/sesgo/propuesta", get(proponer))
}

/// Con `revisor`, lo que valoró esa persona, sin nada de lo que puso la primera.
#[derive(Deserialize, Default)]
struct De {
    #[serde(default)]
    revisor: String,
}

async fn ver(State(app): St, Ruta(id): Ruta<i64>, Query(q): Query<De>) -> J {
    let en_equipo = app.equipo;
    Ok(Json(
        app.bd(move |c| {
            let mut v = sesgo::en_json(&if q.revisor.trim().is_empty() { sesgo::tabla_de(c, id, "")? } else { segunda::suya(c, id, q.revisor.trim())? });
            v["revisores"] = json!(segunda::revisores(c, id)?);
            if en_equipo {
                v["a_ciegas"] = json!(c.query_row("SELECT sesgo_a_ciegas FROM revisiones WHERE id=?", [id], |r| r.get::<_, bool>(0))?);
            }
            Ok(v)
        })
        .await?,
    ))
}

#[derive(Deserialize)]
struct Elegido {
    #[serde(default)]
    instrumento: Option<String>,
    /// De qué resultado son los juicios.
    #[serde(default)]
    resultado: Option<String>,
}

async fn elegir(State(app): St, Ruta(id): Ruta<i64>, Json(e): Json<Elegido>) -> J {
    app.bd(move |c| {
        if let Some(i) = &e.instrumento {
            sesgo::elegir(c, id, i)?;
        }
        e.resultado.map_or(Ok(()), |r| sesgo::poner_resultado(c, id, &r))
    })
    .await?;
    Ok(Json(json!({"ok": true})))
}

async fn juzgar(State(app): St, sesion: Option<Extension<Sesion>>, Ruta((id, dominio)): Ruta<(i64, i64)>, Query(q): Query<De>, Json(j): Json<Juicio>) -> J {
    let quien = q.revisor.trim().to_string();
    // en un servidor de equipos nadie valora con el nombre de otra persona
    if !quien.is_empty() && sesion.as_ref().is_some_and(|s| s.persona.nombre != quien) {
        return Err(malo("Valora con tu propia cuenta: tus juicios llevan tu nombre."));
    }
    let hecho = app.bd(move |c| {
        let tx = c.transaction()?;
        if let Some(s) = &sesion {
            ciegas::casilla(&tx, id, dominio, &j.juicio, !quien.is_empty(), s)?;
        }
        if !quien.is_empty() {
            segunda::juzgar(&tx, id, dominio, &quien, &j)?;
        } else {
            sesgo::juzgar(&tx, id, dominio, &j)?;
            if let Some(s) = &sesion {
                ciegas::firmar_casilla(&tx, id, dominio, &s.persona.nombre)?;
            }
        }
        Ok(tx.commit()?)
    });
    hecho.await?;
    Ok(Json(json!({"ok": true})))
}

async fn acuerdo(State(app): St, sesion: Option<Extension<Sesion>>, Ruta(id): Ruta<i64>, Query(q): Query<De>) -> J {
    let hecho = app.bd(move |c| {
        if sesion.is_none() {
            segunda::fijar(c, id, &q.revisor)?;
        }
        Ok(segunda::en_json(&segunda::acuerdo(c, id, &q.revisor)?))
    });
    Ok(Json(hecho.await?))
}

#[derive(Deserialize)]
struct Acordado {
    #[serde(flatten)]
    juicio: Juicio,
    /// Quién lo resuelve: consenso, tercera o una, y el nombre.
    #[serde(default)]
    como: String,
    #[serde(default)]
    quien: String,
}

async fn pactar(State(app): St, sesion: Option<Extension<Sesion>>, Ruta((id, dominio)): Ruta<(i64, i64)>, Json(mut a): Json<Acordado>) -> J {
    let quien = super::revisiones::nombre(&sesion);
    let hecho = app.bd(move |c| {
        ciegas::exige_estudio(c, id, quien.as_deref())?;
        // en un servidor de equipos firma quien ha entrado
        a.quien = quien.unwrap_or(a.quien);
        segunda::pactar(c, id, dominio, &a.juicio, &a.como, &a.quien)
    });
    hecho.await?;
    Ok(Json(json!({"ok": true})))
}

async fn quitar(State(app): St, sesion: Option<Extension<Sesion>>, Ruta(id): Ruta<i64>, Query(q): Query<De>) -> J {
    if sesion.is_some_and(|s| s.persona.nombre != q.revisor && !s.puede("ajustes")) {
        return Err(Fallo(StatusCode::FORBIDDEN, "Los juicios de otra persona solo los quita quien lleva los ajustes del proyecto.".into()));
    }
    Ok(Json(json!({"quitados": app.bd(move |c| segunda::quitar(c, id, &q.revisor)).await?})))
}

#[derive(Deserialize)]
struct Contestado {
    instrumento: String,
    dominio: usize,
    respuestas: String,
}

async fn proponer(Query(q): Query<Contestado>) -> J {
    Ok(Json(sesgo::proponer(&q.instrumento, q.dominio, &q.respuestas)?))
}

#[derive(Deserialize)]
struct Salida {
    #[serde(default)]
    formato: String,
    #[serde(default)]
    idioma: String,
}

async fn figura(State(app): St, sesion: Option<Extension<Sesion>>, Ruta(id): Ruta<i64>, Query(s): Query<Salida>) -> Res<Response> {
    let quien = super::revisiones::nombre(&sesion);
    let hecho = app.bd(move |c| {
        ciegas::exige_sesgo(c, id, quien.as_deref())?;
        Ok((revision::obtener(c, id)?, sesgo::tabla(c, id)?))
    });
    let (r, t) = hecho.await?;
    let en = s.idioma == "en";
    if t.estudios.is_empty() || t.instrumento.is_none() {
        return Err(malo("Aún no hay estudios valorados."));
    }
    let nombre = format!("{}-{}", if en { "risk-of-bias" } else { "riesgo-de-sesgo" }, r.nombre);
    Ok(match s.formato.as_str() {
        "" | "svg" => descarga(&format!("{nombre}.svg"), "image/svg+xml; charset=utf-8", salida::svg(&t, en).unwrap_or_default()),
        "csv" => descarga(&format!("{nombre}.csv"), "text/csv; charset=utf-8", format!("\u{feff}{}", salida::csv(&t))),
        f => documento(&app, Papel { nombre: &nombre, titulo: if en { "Risk of bias" } else { "Riesgo de sesgo" }, apaisado: true, en }, &salida::documento(&t, &r.nombre, en), f).await?,
    })
}
