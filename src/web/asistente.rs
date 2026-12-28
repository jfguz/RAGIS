//! El asistente de cada pantalla.
use super::{revisiones::Sesion, J, St};
use crate::asistente::{self, recetas, repasar, Pedido};
use crate::estado::App;
use crate::util::{externo, malo};
use axum::{
    extract::{Path as Ruta, Query, State},
    routing::{get, post},
    Json, Router,
};
use serde::Deserialize;
use serde_json::json;
use std::sync::Arc;

pub fn rutas() -> Router<Arc<App>> {
    Router::new()
        .route("/api/asistente", post(atender))
        .route("/api/asistente/guias", get(guias))
        .route("/api/asistente/pantalla", get(pantalla))
        .route("/api/asistente/repaso", get(repaso))
        // en su grupo: quien no puede ver los datos del estudio tampoco ve este repaso
        .route("/api/datos/analisis/{id}/repaso", get(repaso_de_analisis))
}

async fn atender(State(app): St, Json(p): Json<Pedido>) -> J {
    let m = p.mensaje.trim();
    if m.is_empty() {
        return Err(malo("Escribe qué necesitas."));
    }
    if m.chars().count() > 2000 {
        return Err(malo("Es demasiado largo: cuéntalo en menos de 2000 letras."));
    }
    let ia = app.ia(asistente::TAREA);
    match asistente::atender(&ia, &p, &*crate::busqueda::indice(&app).await?).await {
        Ok(v) => {
            crate::usos::anotar(&app, asistente::TAREA, "").await;
            Ok(Json(v))
        }
        // sin modelo también se puede enseñar cómo se hace
        Err(e) => {
            let v = recetas::cercanas(&p.mensaje, 4);
            if v.is_empty() {
                return Err(externo(e));
            }
            Ok(Json(json!({"clase": "sin_modelo", "aviso": e, "guias": v.iter().map(|x| x.1.en_json(p.idioma == "en")).collect::<Vec<_>>()})))
        }
    }
}

#[derive(Deserialize)]
struct Donde {
    #[serde(default)]
    ruta: String,
    #[serde(default)]
    idioma: String,
    /// Las que se parecen a lo que se pide, para quien no tiene el permiso de IA. Vacío: todas.
    #[serde(default)]
    pide: String,
}

async fn guias(State(app): St, Query(d): Query<Donde>) -> J {
    // se piden al abrir el panel: buen momento para tener a punto lo que hace falta para entender
    tokio::spawn(async move { asistente::destino::preparar(&app.ia(asistente::TAREA)).await });
    let en = d.idioma == "en";
    let v: Vec<_> = if d.pide.is_empty() { recetas::RECETAS.iter().collect() } else { recetas::cercanas(&d.pide, 6).into_iter().map(|x| x.1).collect() };
    Ok(Json(json!({"guias": v.iter().map(|r| r.en_json(en)).collect::<Vec<_>>()})))
}

/// Para qué sirve la pantalla `ruta`.
async fn pantalla(Query(d): Query<Donde>) -> J {
    let (f, en) = (asistente::fichas::de_pantalla(&d.ruta), d.idioma == "en");
    Ok(Json(json!({"titulo": f.titulo(en), "texto": f.texto(en)})))
}

/// Repasa lo que hay en la pantalla `ruta`, con lo mismo que ella recibe.
async fn repaso(State(app): St, sesion: Sesion, Query(d): Query<Donde>) -> J {
    let en = d.idioma == "en";
    let (que, id) = repasar::de_ruta(&d.ruta);
    let estado = || State(app.clone());
    let puntos = match (que, id) {
        ("respuesta", Some(id)) => {
            let v = super::preguntas::conversacion(estado(), Ruta(id)).await?.0;
            // la última de la conversación que está abierta
            match v["preguntas"].as_array().into_iter().flatten().filter(|p| p["id"] == id || p["hilo"] == id).max_by_key(|p| p["id"].as_i64()) {
                Some(p) => repasar::respuesta(p, en),
                None => vec![],
            }
        }
        ("matriz", Some(id)) => repasar::matriz(&super::matrices::ver(estado(), Ruta(id)).await?.0, en),
        ("meta", Some(id)) => repasar::meta(&super::meta::ver(estado(), Ruta(id)).await?.0, en),
        ("revision", Some(id)) => repasar::revision(&super::revisiones::ver_revision(estado(), sesion, Ruta(id)).await?.0, en),
        ("manuscrito", Some(id)) => repasar::manuscrito(&super::manuscritos::ver(estado(), Ruta(id)).await?.0, en),
        ("plan", _) => repasar::plan(&super::tesis::ver(estado(), Query(super::tesis::Idioma { idioma: d.idioma.clone() })).await?.0, en),
        _ => return Ok(Json(json!({"que": "todo", "puntos": repasar::todo(&super::estado::pendientes(estado()).await?.0, en)}))),
    };
    Ok(Json(json!({"que": que, "puntos": puntos})))
}

async fn repaso_de_analisis(State(app): St, Ruta(id): Ruta<i64>, Query(d): Query<Donde>) -> J {
    let v = super::estadistica::ver_hecho(State(app), Ruta(id)).await?.0;
    Ok(Json(json!({"que": "analisis", "puntos": repasar::analisis(&v, d.idioma == "en")})))
}
