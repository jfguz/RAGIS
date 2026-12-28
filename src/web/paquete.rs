//! El paquete reproducible: qué entra, quién lo firma y el zip.
use super::revisiones::{nombre, Sesion};
use super::{descarga, J, St};
use crate::equipos::ciegas;
use crate::estado::App;
use crate::paquete::{self, ficha, Firma, Opciones};
use crate::proyecto;
use crate::util::{ahora, fecha, malo, Res};
use axum::{extract::State, response::Response, routing::{get, post}, Json, Router};
use serde_json::json;
use std::sync::Arc;

pub fn rutas() -> Router<Arc<App>> {
    Router::new().route("/api/paquete", get(ver).put(firmar).post(bajar)).route("/api/paquete/vista", post(vista))
}

async fn ver(State(app): St) -> J {
    let (p, f) = app.bd(|c| Ok((proyecto::leer(c)?, proyecto::firma(c)?))).await?;
    Ok(Json(json!({"firma": f, "partes": paquete::PARTES, "marcadas": paquete::de_entrada(&p.datos), "licencias": paquete::LICENCIAS, "datos": p.datos, "nombre": p.nombre})))
}

async fn firmar(State(app): St, Json(f): Json<Firma>) -> J {
    Ok(Json(json!({"firma": app.bd(move |c| proyecto::guardar_firma(c, f)).await?})))
}

async fn preparar(app: &Arc<App>, sesion: Sesion, o: Opciones) -> Res<paquete::Paquete> {
    let libro = app.libro.clone();
    let quien = nombre(&sesion);
    app.bd(move |c| {
        // dentro van las decisiones de todas las personas que cribaron
        if ["literatura", "textos"].iter().any(|p| o.partes.contains(*p)) {
            ciegas::exige_todas(c, quien.as_deref())?;
            crate::matriz::segunda::exige_todas(c, quien.as_deref())?;
        }
        libro.al_dia();
        let (p, f) = (proyecto::leer(c)?, proyecto::firma(c)?);
        let mut q = paquete::reunir(c, &p, &o)?;
        if q.piezas.is_empty() {
            return Err(malo("No hay nada que incluir con lo que marcaste."));
        }
        ficha::acompanar(&mut q, &p, &f, &fecha(ahora()));
        Ok(q)
    })
    .await
}

/// La lista de archivos y los avisos, sin crear nada.
async fn vista(State(app): St, sesion: Sesion, Json(o): Json<Opciones>) -> J {
    let q = preparar(&app, sesion, o).await?;
    let archivos: Vec<_> = q.piezas.iter().map(|p| json!({"ruta": p.ruta, "que": p.que, "bytes": p.datos.len()})).collect();
    Ok(Json(json!({"archivos": archivos, "avisos": q.avisos, "fuera": q.fuera, "bytes": q.piezas.iter().map(|p| p.datos.len()).sum::<usize>()})))
}

async fn bajar(State(app): St, sesion: Sesion, Json(o): Json<Opciones>) -> Res<Response> {
    let q = preparar(&app, sesion, o).await?;
    let z = crate::word::comprimir_bytes(q.piezas.iter().map(|p| (p.ruta.as_str(), p.datos.as_slice()))).map_err(malo)?;
    Ok(descarga(&format!("ragis-{}.zip", fecha(ahora())), "application/zip", z))
}
