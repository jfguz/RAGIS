//! Segunda persona que codifica, saturación e historia del libro de códigos.
use super::{J, St};
use crate::codigos::segunda::{self, Decide, Segunda};
use crate::codigos::{historia, saturacion, sitio, Ficha};
use crate::equipos::personas::Quien as Sesion;
use crate::estado::App;
use crate::util::{malo, Fallo, Res};
use axum::{
    extract::{Path as Ruta, Query, State},
    http::StatusCode,
    routing::{get, post, put},
    Extension, Json, Router,
};
use serde::Deserialize;
use serde_json::json;
use std::sync::Arc;

pub fn rutas() -> Router<Arc<App>> {
    Router::new()
        .route("/api/codigos/segundas", get(segundas).post(empezar))
        .route("/api/codigos/segundas/voces/{id}", get(voces))
        .route("/api/codigos/segundas/{id}", get(una).delete(quitar))
        .route("/api/codigos/segundas/{id}/unidad", put(marcar))
        .route("/api/codigos/segundas/{id}/estado", put(estado))
        .route("/api/codigos/segundas/{id}/acuerdo", put(resolver))
        .route("/api/codigos/saturacion", get(ver_saturacion))
        .route("/api/codigos/historia", get(ver_historia))
        .route("/api/codigos/{id}/dividir", post(dividir))
}

type Sesiones = Option<Extension<Sesion>>;

pub(super) fn nombre(s: &Sesiones) -> String {
    s.as_ref().map(|s| s.persona.nombre.clone()).unwrap_or_default()
}

/// Con cuentas, lo que codifica una persona solo lo ve y lo cambia ella hasta que se compara.
fn suya(sesion: &Sesiones, s: &Segunda) -> Res<()> {
    if sesion.as_ref().is_some_and(|x| x.persona.nombre.trim() != s.persona) {
        let p = &s.persona;
        return Err(Fallo(StatusCode::FORBIDDEN, format!("Esa codificación es de {p}: hasta que se compare, solo esa persona la ve y la cambia, con su cuenta.")));
    }
    Ok(())
}

async fn segundas(State(app): St) -> J {
    Ok(Json(app.bd(|c| segunda::resumen(c)).await?))
}

/// Quién habla en una entrevista, para dejar fuera a quien pregunta.
async fn voces(State(app): St, Ruta(id): Ruta<i64>) -> J {
    let v = app.bd(move |c| Ok(segunda::voces(&sitio::Texto::de(c, id)?.letras))).await?;
    Ok(Json(json!({"voces": v})))
}

#[derive(Deserialize)]
struct Empieza {
    doc: i64,
    #[serde(default)]
    persona: String,
    unidad: String,
    #[serde(default)]
    fuera: String,
}

async fn empezar(State(app): St, sesion: Sesiones, Json(mut e): Json<Empieza>) -> J {
    if sesion.is_some() {
        e.persona = nombre(&sesion);
    }
    Ok(Json(json!({"id": app.bd(move |c| segunda::empezar(c, e.doc, &e.persona, &e.unidad, &e.fuera)).await?})))
}

async fn una(State(app): St, sesion: Sesiones, Ruta(id): Ruta<i64>) -> J {
    let v = app.bd(move |c| {
        let s = segunda::obtener(c, id)?;
        if s.comparada.is_some() {
            return segunda::comparada(c, &s);
        }
        suya(&sesion, &s)?;
        segunda::suya(c, &s)
    });
    Ok(Json(v.await?))
}

async fn quitar(State(app): St, sesion: Sesiones, Ruta(id): Ruta<i64>) -> J {
    app.bd(move |c| {
        let s = segunda::obtener(c, id)?;
        if !sesion.as_ref().is_some_and(|x| x.puede("ajustes")) {
            suya(&sesion, &s)?;
        }
        segunda::quitar(c, &s, sesion.is_some())
    })
    .await?;
    Ok(Json(json!({"ok": true})))
}

#[derive(Deserialize)]
struct Marca {
    unidad: usize,
    codigos: Vec<i64>,
}

async fn marcar(State(app): St, sesion: Sesiones, Ruta(id): Ruta<i64>, Json(m): Json<Marca>) -> J {
    app.bd(move |c| {
        let tx = c.transaction()?;
        let s = segunda::obtener(&tx, id)?;
        suya(&sesion, &s)?;
        segunda::marcar(&tx, &s, m.unidad, &m.codigos)?;
        Ok(tx.commit()?)
    })
    .await?;
    Ok(Json(json!({"ok": true})))
}

#[derive(Deserialize)]
struct Estado {
    estado: String,
    #[serde(default)]
    razon: String,
}

async fn estado(State(app): St, sesion: Sesiones, Ruta(id): Ruta<i64>, Json(e): Json<Estado>) -> J {
    app.bd(move |c| {
        let s = segunda::obtener(c, id)?;
        match e.estado.as_str() {
            "abierta" | "terminada" => {
                suya(&sesion, &s)?;
                segunda::terminar(c, &s, e.estado == "terminada")
            }
            "comparada" => segunda::comparar(c, &s),
            "apartada" if e.razon.trim().is_empty() => Err(malo("Di por qué se aparta: saldrá en el método.")),
            "apartada" => segunda::apartar(c, &s, &e.razon),
            "contada" => segunda::apartar(c, &s, ""),
            _ => Err(malo("Ese estado no existe.")),
        }
    })
    .await?;
    Ok(Json(json!({"ok": true})))
}

async fn resolver(State(app): St, sesion: Sesiones, Ruta(id): Ruta<i64>, Json(mut d): Json<Decide>) -> J {
    if sesion.is_some() {
        d.quien = nombre(&sesion);
    }
    app.bd(move |c| {
        let s = segunda::obtener(c, id)?;
        segunda::resolver(c, &s, &d)
    })
    .await?;
    Ok(Json(json!({"ok": true})))
}

#[derive(Deserialize)]
struct Orden {
    #[serde(default)]
    orden: String,
}

async fn ver_saturacion(State(app): St, Query(o): Query<Orden>) -> J {
    Ok(Json(app.bd(move |c| saturacion::calcular(c, &o.orden)).await?))
}

async fn ver_historia(State(app): St) -> J {
    Ok(Json(json!({"historia": app.bd(|c| Ok(historia::listar(c)?)).await?})))
}

#[derive(Deserialize)]
struct Divide {
    #[serde(flatten)]
    ficha: Ficha,
    recortes: Vec<i64>,
    #[serde(default)]
    porque: String,
}

async fn dividir(State(app): St, sesion: Sesiones, Ruta(id): Ruta<i64>, Json(d): Json<Divide>) -> J {
    let q = historia::Quien { persona: nombre(&sesion), porque: d.porque };
    Ok(Json(json!({"id": app.bd(move |c| historia::dividir(c, id, &d.ficha, &d.recortes, &q)).await?})))
}
