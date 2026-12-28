//! La grabación de una entrevista: oírla al lado del texto, pasarla a texto en este equipo y bajar el modelo que lo hace.
use super::codificacion::nombre;
use super::{J, St};
use crate::entrevistas::grabacion::{self, Encargo, Provisional};
use crate::entrevistas::{audio, voz, voz::bajar};
use crate::equipos::personas::Quien as Sesion;
use crate::estado::App;
use crate::util::{malo, no_existe, Fallo, Res};
use axum::{
    body::Body,
    extract::{multipart::Field, DefaultBodyLimit, Multipart, Path as Ruta, State},
    http::{header, HeaderMap, StatusCode},
    response::Response,
    routing::{delete, get, post, put},
    Extension, Json, Router,
};
use serde::Deserialize;
use serde_json::json;
use std::sync::Arc;
use tokio::io::{AsyncReadExt, AsyncSeekExt, AsyncWriteExt};

type Sesiones = Option<Extension<Sesion>>;

/// Dos horas de .wav de estudio, o de vídeo de una videollamada. Se guarda según llega: no pasa por la memoria.
const SUBIDA: usize = 2 * 1024 * 1024 * 1024;

pub fn rutas() -> Router<Arc<App>> {
    Router::new()
        .route("/api/voz", get(estado))
        .route("/api/voz/modelo", post(bajar_modelo))
        .route("/api/voz/modelo/{id}", delete(quitar_modelo))
        .route("/api/propios/voz", post(pasar).layer(DefaultBodyLimit::max(SUBIDA)))
        .route("/api/propios/por-revisar", get(por_revisar))
        .route("/api/propios/{id}/audio", get(oir).post(unir).delete(quitar).layer(DefaultBodyLimit::max(SUBIDA)))
        .route("/api/propios/{id}/revisada", put(revisada))
}

async fn estado(State(app): St) -> J {
    let d = bajar::carpeta(&app.datos);
    let v: Vec<_> = bajar::modelos()
        .iter()
        .map(|m| json!({"id": m.id, "nombre": m.nombre, "para": m.para, "licencia": m.licencia, "repo": m.repo, "bytes": m.bytes(), "puesto": bajar::puesto(&d, m), "llevaba": bajar::llevaba(&d, m)}))
        .collect();
    Ok(Json(json!({"motor": voz::HAY_MOTOR, "sin_red": app.cfg().modo_sin_red, "equipo": app.equipo, "modelos": v, "formatos": audio::FORMATOS})))
}

#[derive(Deserialize)]
struct Cual {
    id: String,
}

async fn bajar_modelo(State(app): St, Json(x): Json<Cual>) -> J {
    if app.cfg().modo_sin_red {
        return Err(malo("Está puesto el modo sin red: quítalo en Ajustes para bajar el modelo de voz."));
    }
    let m = bajar::modelos().into_iter().find(|m| m.id == x.id).ok_or_else(|| no_existe("No existe ese modelo."))?;
    let t = app.tareas.nueva(format!("Bajar {}", m.nombre));
    let id = t.id;
    tokio::spawn(async move {
        match bajar::bajar(&bajar::carpeta(&app.datos), &m, &t).await {
            Ok(()) => t.terminar(json!({"id": m.id}), "Listo: ya se puede pasar la voz a texto."),
            Err(e) => t.fallar(e),
        }
    });
    Ok(Json(json!({"tarea": id})))
}

async fn quitar_modelo(State(app): St, Ruta(id): Ruta<String>) -> J {
    bajar::quitar(&bajar::carpeta(&app.datos), &id).map_err(malo)?;
    Ok(Json(json!({"ok": true})))
}

/// Guarda lo que llega en `datos/audios`. Si se corta, no queda nada.
async fn recibir(app: &App, mut campo: Field<'_>) -> Res<(Provisional, String)> {
    let nombre = crate::importar::limpiar_nombre(campo.file_name().unwrap_or("audio"));
    if !audio::admitido(&nombre) {
        return Err(malo("Ese archivo no es de los que RAGIS sabe oír. Guárdalo antes como .m4a, .mp3 o .wav."));
    }
    let p = Provisional::nuevo(&app.datos, &audio::extension(&nombre))?;
    let mut f = tokio::fs::OpenOptions::new().write(true).open(&p.ruta).await?;
    while let Some(x) = campo.chunk().await.map_err(super::mal_subido)? {
        f.write_all(&x).await.map_err(|e| if e.kind() == std::io::ErrorKind::StorageFull { malo("No queda sitio en el disco para esa grabación.") } else { e.into() })?;
    }
    f.flush().await?;
    Ok((p, nombre.rsplit_once('.').map_or(nombre.as_str(), |x| x.0).replace(['_', '-'], " ")))
}

async fn pasar(State(app): St, mut m: Multipart) -> J {
    let (mut p, mut titulo, mut etiquetas, mut idioma, mut modelo) = (None, String::new(), String::new(), String::new(), String::new());
    if !voz::HAY_MOTOR {
        return Err(malo(voz::SOLO_MAC));
    }
    while let Some(c) = m.next_field().await.map_err(super::mal_subido)? {
        match c.name().unwrap_or("") {
            "titulo" => titulo = c.text().await.map_err(super::mal_subido)?,
            "etiquetas" => etiquetas = c.text().await.map_err(super::mal_subido)?,
            "idioma" => idioma = c.text().await.map_err(super::mal_subido)?,
            "modelo" => modelo = c.text().await.map_err(super::mal_subido)?,
            "archivo" => p = Some(recibir(&app, c).await?),
            _ => {}
        }
    }
    let (p, suyo) = p.ok_or_else(|| malo("No llegó ningún archivo."))?;
    let modelo = bajar::elegido(&bajar::carpeta(&app.datos), &modelo).ok_or_else(|| malo("Falta el modelo de voz. Bájalo antes: RAGIS no lo trae."))?;
    let titulo = if titulo.trim().is_empty() { suyo } else { titulo.trim().to_string() };
    let t = app.tareas.nueva(grabacion::TAREA);
    let id = t.id;
    tokio::spawn(grabacion::pasar(app, t, p, Encargo { titulo, etiquetas, idioma, modelo }));
    Ok(Json(json!({"tarea": id})))
}

async fn unir(State(app): St, Ruta(id): Ruta<i64>, mut m: Multipart) -> J {
    let c = m.next_field().await.map_err(super::mal_subido)?.ok_or_else(|| malo("No llegó ningún archivo."))?;
    let (p, _) = recibir(&app, c).await?;
    grabacion::unir(&app, id, p).await?;
    Ok(Json(json!({"ok": true})))
}

async fn quitar(State(app): St, Ruta(id): Ruta<i64>) -> J {
    let datos = app.datos.clone();
    app.bd(move |c| grabacion::quitar(c, &datos, id)).await?;
    Ok(Json(json!({"ok": true})))
}

async fn por_revisar(State(app): St) -> J {
    Ok(Json(json!({"ids": app.bd(|c| Ok(grabacion::por_revisar(c)?)).await?})))
}

#[derive(Deserialize)]
struct Si {
    si: bool,
}

async fn revisada(State(app): St, sesion: Sesiones, Ruta(id): Ruta<i64>, Json(x): Json<Si>) -> J {
    let quien = nombre(&sesion);
    app.bd(move |c| grabacion::revisada(c, id, x.si, &quien)).await?;
    Ok(Json(json!({"ok": true})))
}

/// `bytes=100-` → de dónde a dónde, incluidos. Nada si no se entiende o no cae dentro.
fn trozo(rango: &str, total: u64) -> Option<(u64, u64)> {
    let (a, b) = rango.strip_prefix("bytes=")?.split_once('-')?;
    let (a, b) = match (a.trim(), b.trim()) {
        ("", n) => (total.saturating_sub(n.parse().ok()?), total.checked_sub(1)?),
        (a, "") => (a.parse().ok()?, total.checked_sub(1)?),
        (a, b) => (a.parse().ok()?, b.parse::<u64>().ok()?.min(total.checked_sub(1)?)),
    };
    (a <= b && a < total).then_some((a, b))
}

/// El audio, por trozos: así se puede saltar a un minuto sin esperar a que llegue entero.
async fn oir(State(app): St, Ruta(id): Ruta<i64>, h: HeaderMap) -> Res<Response> {
    let no = || no_existe("Esta entrevista no tiene audio.");
    let g = app.bd(move |c| Ok(grabacion::de(c, id)?)).await?.ok_or_else(no)?;
    let mut f = tokio::fs::File::open(grabacion::ruta(&app.datos, &g.archivo).ok_or_else(no)?).await?;
    let total = f.metadata().await?.len();
    let pide = h.get(header::RANGE).and_then(|v| v.to_str().ok()).filter(|v| !v.contains(','));
    let r = Response::builder().header(header::ACCEPT_RANGES, "bytes").header(header::CONTENT_TYPE, &g.tipo).header(header::CACHE_CONTROL, "no-store");
    let (r, desde, cuanto) = match pide.map(|p| trozo(p, total)) {
        Some(None) => return r.status(StatusCode::RANGE_NOT_SATISFIABLE).header(header::CONTENT_RANGE, format!("bytes */{total}")).body(Body::empty()).map_err(mal),
        Some(Some((a, b))) => (r.status(StatusCode::PARTIAL_CONTENT).header(header::CONTENT_RANGE, format!("bytes {a}-{b}/{total}")), a, b - a + 1),
        None => (r, 0, total),
    };
    f.seek(std::io::SeekFrom::Start(desde)).await?;
    let flujo = futures_util::stream::try_unfold((f, cuanto), |(mut f, queda)| async move {
        let mut b = vec![0; queda.min(256 * 1024) as usize];
        let n = if queda == 0 { 0 } else { f.read(&mut b).await? };
        b.truncate(n);
        Ok::<_, std::io::Error>((n > 0).then_some((b, (f, queda - n as u64))))
    });
    r.header(header::CONTENT_LENGTH, cuanto).body(Body::from_stream(flujo)).map_err(mal)
}

fn mal(e: axum::http::Error) -> Fallo {
    malo(e.to_string())
}

#[cfg(test)]
mod pruebas {
    use super::*;

    #[test]
    fn los_trozos_de_un_audio() {
        let v = ["bytes=0-", "bytes=10-19", "bytes=90-500", "bytes=-20", "bytes=100-", "bytes=5-2", "bytes=x-", "otra=1-2", "bytes=-"].map(|r| trozo(r, 100));
        assert_eq!(v, [Some((0, 99)), Some((10, 19)), Some((90, 99)), Some((80, 99)), None, None, None, None, None]);
        assert_eq!(trozo("bytes=0-", 0), None);
    }
}
