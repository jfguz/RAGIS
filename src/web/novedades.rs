//! Novedades: las búsquedas que se vigilan.
use super::{literatura::{armar, ejecutar, BuscaLit}, J, St};
use crate::estado::App;
use crate::util::{ahora, fecha};
use crate::vigilancia;
use axum::{
    extract::{Path as Ruta, State},
    routing::{get, post},
    Json, Router,
};
use serde::Deserialize;
use serde_json::json;
use std::sync::Arc;

pub fn rutas() -> Router<Arc<App>> {
    Router::new()
        .route("/api/novedades", get(listar).post(vigilar))
        .route("/api/novedades/{id}", get(ver).delete(dejar))
        .route("/api/novedades/{id}/mirar", post(mirar))
        .route("/api/novedades/{id}/vistas", post(vistas))
}

async fn listar(State(app): St) -> J {
    Ok(Json(json!({"vigilancias": app.bd(|c| vigilancia::listar(c)).await?})))
}

#[derive(Deserialize)]
struct Nueva {
    nombre: String,
    busqueda: BuscaLit,
}

/// Guarda la búsqueda y toma nota de lo que ya hay: desde aquí, lo demás es nuevo.
async fn vigilar(State(app): St, Json(n): Json<Nueva>) -> J {
    armar(&app, &n.busqueda)?;
    let f = serde_json::to_value(&n.busqueda).unwrap_or_default();
    let id = app.bd(move |c| vigilancia::crear(c, &n.nombre, &n.busqueda.q, &f)).await?;
    Ok(Json(json!({"id": id, "tarea": lanzar(&app, id).await?})))
}

async fn mirar(State(app): St, Ruta(id): Ruta<i64>) -> J {
    Ok(Json(json!({"tarea": lanzar(&app, id).await?})))
}

/// Si una obra es de verdad del tema: su título o su resumen tienen la mayoría de los términos buscados, y su año es posible
/// (algunas bases traen 2121).
fn del_tema(o: &serde_json::Value, anio: i64) -> bool {
    o["anio"].as_i64().is_none_or(|a| a <= anio + 1) && o["cobertura"].as_f64().is_none_or(|c| c >= 0.6)
}

/// Repite la búsqueda entre lo publicado desde el año pasado, sin caché y esperando a todas las bases. No se pide
/// por fecha ni por citas: así las bases devuelven cosas que apenas tienen que ver.
pub(super) async fn lanzar(app: &Arc<App>, id: i64) -> crate::util::Res<u64> {
    let (nombre, filtros, _) = app.bd(move |c| vigilancia::leer(c, id)).await?;
    if let Some(coleccion) = filtros["descubrir"].as_i64() {
        return Ok(crate::descubrir::avisos::mirar(app, id, coleccion, &nombre));
    }
    let mut b: BuscaLit = serde_json::from_value(filtros).unwrap_or_default();
    let anio: i64 = fecha(ahora())[..4].parse().unwrap_or(2026);
    b.desde = Some(b.desde.unwrap_or(0).max(anio - 1));
    (b.orden, b.pagina, b.por_fuente, b.sin_cache, b.sin_gracia) = ("relevancia".into(), None, Some(50), true, true);
    let p = armar(app, &b)?;
    let tarea = app.tareas.nueva(format!("Novedades de «{nombre}»"));
    let (app2, t) = (app.clone(), tarea.clone());
    tokio::spawn(async move {
        t.avanzar(0, 1, "Preguntando a las bases…");
        let r = match ejecutar(&app2, &p, &b.en, &|_| {}, None).await {
            Ok(v) => {
                let calladas: Vec<String> = v["estado_fuentes"].as_array().into_iter().flatten().filter(|e| e["estado"] != "ok" && e["estado"] != "desactivada").map(|e| e["nombre"].as_str().unwrap_or("").to_string()).collect();
                let obras: Vec<_> = v["obras"].as_array().into_iter().flatten().filter(|o| del_tema(o, anio)).cloned().collect();
                app2.bd(move |c| vigilancia::anotar(c, id, &obras)).await.map(|n| (n, calladas))
            }
            Err(e) => Err(e),
        };
        match r {
            Ok((n, calladas)) => t.terminar(json!({"id": id, "nuevas": n, "sin_respuesta": calladas}), format!("{n} novedades")),
            Err(e) => t.fallar(e.1),
        }
    });
    Ok(tarea.id)
}

async fn ver(State(app): St, Ruta(id): Ruta<i64>) -> J {
    Ok(Json(json!({"obras": app.bd(move |c| vigilancia::nuevas(c, id)).await?})))
}

#[derive(Deserialize)]
struct Claves {
    #[serde(default)]
    claves: Vec<String>,
}

async fn vistas(State(app): St, Ruta(id): Ruta<i64>, Json(k): Json<Claves>) -> J {
    Ok(Json(json!({"vistas": app.bd(move |c| vigilancia::vistas(c, id, &k.claves)).await?})))
}

async fn dejar(State(app): St, Ruta(id): Ruta<i64>) -> J {
    app.bd(move |c| vigilancia::borrar(c, id)).await?;
    Ok(Json(json!({"ok": true})))
}
