//! Cambiar varias fichas a la vez, con vista previa y vuelta atrás.
use super::{J, St};
use crate::biblioteca::varios::{self, Cambio};
use crate::equipos::{choques::Libro, personas::Quien};
use crate::estado::App;
use axum::{
    extract::{Path as Ruta, State},
    routing::{get, post},
    Extension, Json, Router,
};
use serde::Deserialize;
use serde_json::json;
use std::sync::Arc;

pub fn rutas() -> Router<Arc<App>> {
    Router::new()
        .route("/api/documentos/varios", get(ultimos).post(aplicar))
        .route("/api/documentos/varios/vista", post(vista))
        .route("/api/documentos/varios/{id}/deshacer", post(deshacer))
}

#[derive(Deserialize)]
struct Pedido {
    ids: Vec<i64>,
    cambio: Cambio,
    #[serde(default)]
    huella: Option<String>,
}

async fn vista(State(app): St, Json(p): Json<Pedido>) -> J {
    Ok(Json(json!(app.bd(move |c| varios::vista(c, &p.ids, p.cambio)).await?)))
}

type Sesion = (Option<Extension<Quien>>, Option<Extension<Libro>>);
fn avisar(s: &Sesion, tocadas: &varios::Tocadas) {
    if let (Some(q), Some(l)) = s {
        l.choques.anotar(l.proyecto, &q.persona, tocadas);
    }
}

async fn aplicar(State(app): St, sesion: Sesion, Json(p): Json<Pedido>) -> J {
    let quien = sesion.0.as_ref().map(|s| s.persona.nombre.clone()).unwrap_or_default();
    let (id, tocadas) = app.bd(move |c| varios::aplicar(c, &p.ids, p.cambio, p.huella.as_deref(), &quien)).await?;
    avisar(&sesion, &tocadas);
    Ok(Json(json!({"id": id, "cambiadas": tocadas.len()})))
}

async fn ultimos(State(app): St) -> J {
    Ok(Json(json!({"cambios": app.bd(|c| Ok(varios::ultimos(c)?)).await?})))
}

#[derive(Deserialize)]
struct Vuelta {
    #[serde(default)]
    todas: bool,
}

async fn deshacer(State(app): St, sesion: Sesion, Ruta(id): Ruta<i64>, Json(v): Json<Vuelta>) -> J {
    let (dice, tocadas) = app.bd(move |c| varios::deshacer(c, id, v.todas)).await?;
    avisar(&sesion, &tocadas);
    Ok(Json(dice))
}
