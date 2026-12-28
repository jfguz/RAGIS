//! Zotero en los dos sentidos (`crate::zotero::sincro`): comparar, decidir y aplicar. La clave se guarda en Ajustes.
use super::{J, St};
use crate::estado::App;
use crate::util::malo;
use crate::zotero::{nube::Nube, sincro};
use axum::{extract::State, routing::{get, post}, Json, Router};
use serde::Deserialize;
use serde_json::json;
use std::sync::Arc;

pub fn rutas() -> Router<Arc<App>> {
    Router::new().route("/api/zotero", get(ver)).route("/api/zotero/comparar", post(comparar)).route("/api/zotero/aplicar", post(aplicar))
}

const TAREAS: [&str; 2] = ["Comparar con Zotero", "Poner al día con Zotero"];
const MAX_DECISIONES: usize = 5000;

async fn ver(State(app): St) -> J {
    let mut v = sincro::ver(&*app.conexion()?)?;
    v["configurada"] = json!(!app.cfg().zotero_clave.is_empty());
    v["sin_red"] = json!(app.fuentes.sin_red());
    Ok(Json(v))
}

/// Con la clave de la persona, con red y sin otra igual en marcha.
fn preparada(app: &App) -> crate::util::Res<Nube> {
    let nube = Nube::nueva(&app.cfg().zotero_clave)?;
    if app.fuentes.sin_red() {
        return Err(malo("El modo sin red está encendido. Apágalo en Ajustes, Bases científicas, para hablar con Zotero."));
    }
    if app.tareas.listar().iter().any(|t| t["estado"] == "en curso" && TAREAS.iter().any(|n| t["nombre"] == *n)) {
        return Err(malo("Ya hay una tarea con Zotero en marcha. Espera a que acabe."));
    }
    Ok(nube)
}

async fn comparar(State(app): St) -> J {
    let nube = preparada(&app)?;
    let tarea = app.tareas.nueva(TAREAS[0]);
    let (app2, t) = (app.clone(), tarea.clone());
    tokio::spawn(async move {
        let r = async {
            t.avanzar(0, 1, "Leyendo tu biblioteca de Zotero…");
            let cuenta = nube.cuenta().await?;
            let (elementos, rutas) = nube.biblioteca(cuenta.usuario, &|i, n| { t.avanzar(i, n, format!("{i} de {n} leídos de Zotero")); !t.cancelada() }).await?;
            let suyos = sincro::leer_suyos(&elementos, &rutas);
            sincro::comparar(&mut *app2.conexion()?, &cuenta, &suyos)
        }
        .await;
        match r {
            Ok(v) => t.terminar(v, "Comparación hecha"),
            Err(e) => t.fallar(e.1),
        }
    });
    Ok(Json(json!({"tarea": tarea.id})))
}

#[derive(Deserialize)]
struct Aplicar {
    decisiones: Vec<sincro::Decision>,
}

async fn aplicar(State(app): St, Json(b): Json<Aplicar>) -> J {
    if b.decisiones.is_empty() {
        return Err(malo("No has elegido nada."));
    }
    if b.decisiones.len() > MAX_DECISIONES {
        return Err(malo("Son demasiadas de una vez. Hazlo por partes."));
    }
    let nube = preparada(&app)?;
    let tarea = app.tareas.nueva(TAREAS[1]);
    let (app2, t) = (app.clone(), tarea.clone());
    tokio::spawn(async move {
        match sincro::aplicar(&app2, &nube, b.decisiones, &t).await {
            Ok(v) => {
                let n = |k: &str| v[k].as_u64().unwrap_or(0);
                let m = format!("{} cambiados aquí, {} cambiados en Zotero, {} traídos, {} llevados, {} sin hacer", n("en_ragis"), n("en_zotero"), n("traidas"), n("llevadas"), v["saltadas"].as_array().map(Vec::len).unwrap_or(0));
                t.terminar(v, m)
            }
            Err(e) => t.fallar(e.1),
        }
        app2.invalidar_indice();
        app2.hay_vectores_pendientes.notify_one();
    });
    Ok(Json(json!({"tarea": tarea.id})))
}
