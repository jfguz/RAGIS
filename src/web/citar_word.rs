//! Citas vivas en un Word: ver las que tiene un documento, ponerlas en otro estilo y rehacer la lista. El archivo va y
//! vuelve en la misma petición: no se guarda.
use super::citas::{formulario, referencias_de};
use super::{J, St, SUBIDA};
use crate::citar_word::{self, Opciones};
use crate::estado::App;
use crate::estilos;
use crate::formatos::Referencia;
use crate::util::{externo, malo, Res};
use axum::{
    extract::{DefaultBodyLimit, Multipart, State},
    routing::post,
    Json, Router,
};
use serde_json::{json, Value};
use std::sync::Arc;

pub fn rutas() -> Router<Arc<App>> {
    Router::new().route("/api/citar/word", post(rehacer).layer(DefaultBodyLimit::max(SUBIDA))).route("/api/citar/word/mirar", post(mirar).layer(DefaultBodyLimit::max(SUBIDA)))
}

pub(crate) async fn obras(app: &Arc<App>) -> Res<Vec<Referencia>> {
    Ok(referencias_de(app, "").await?.into_iter().map(|x| x.1).collect())
}

/// Un trabajo largo sin parar a los demás.
pub(crate) async fn aparte<T: Send + 'static>(f: impl FnOnce() -> Result<T, String> + Send + 'static) -> Res<T> {
    tokio::task::spawn_blocking(f).await.map_err(|e| externo(e.to_string()))?.map_err(malo)
}

async fn mirar(State(app): St, m: Multipart) -> J {
    let (_, archivo) = formulario(m).await?;
    let (_, bytes) = archivo.ok_or_else(|| malo("Elige tu documento (.docx)."))?;
    let refs = obras(&app).await?;
    let mut v: Value = aparte(move || citar_word::leer(&bytes, &refs)).await?;
    // el estilo en que están, con su nombre: el que apuntó RAGIS o el que dice Zotero
    let (id, zotero) = (v["estilo"]["id"].as_str().unwrap_or(""), v["estilo"]["zotero"].as_str().unwrap_or(""));
    let suyo = estilos::todos(&app.datos).into_iter().find(|e| if id.is_empty() { !zotero.is_empty() && estilos::abrir(&app.datos, &e.0).is_ok_and(|x| x.direccion() == zotero) } else { e.0 == id });
    v["estilo"] = json!({"id": suyo.as_ref().map(|e| &e.0), "nombre": suyo.as_ref().map(|e| e.1.as_str()).or(zotero.rsplit('/').next().filter(|x| !x.is_empty())), "idioma": v["estilo"]["idioma"]});
    Ok(Json(v))
}

async fn rehacer(State(app): St, m: Multipart) -> J {
    use base64::Engine;
    let (campos, archivo) = formulario(m).await?;
    let (nombre, bytes) = archivo.ok_or_else(|| malo("Elige tu documento (.docx)."))?;
    let campo = |k: &str, otro: &str| campos.get(k).filter(|x| !x.is_empty()).cloned().unwrap_or_else(|| otro.into());
    let si = |k: &str| campo(k, "") == "si";
    let op = Opciones { a_mano: si("a_mano"), escritas: si("escritas"), lista: si("lista") };
    let (estilo, idioma) = (estilos::abrir(&app.datos, &campo("estilo", "apa"))?, campo("idioma", "es"));
    let refs = obras(&app).await?;
    let r = aparte(move || citar_word::rehacer(&bytes, &refs, &estilo, &idioma, &op)).await?;
    let base = nombre.rsplit_once('.').map_or(nombre.as_str(), |x| x.0);
    let mut v = r.informe;
    v["nombre"] = json!(format!("{}-con-citas.docx", base.trim_end_matches("-con-citas")));
    v["archivo"] = json!(base64::engine::general_purpose::STANDARD.encode(r.archivo));
    Ok(Json(v))
}
