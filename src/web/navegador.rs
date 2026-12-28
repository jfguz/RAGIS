//! Lo que pide la extensión del navegador (`crate::navegador`) y la gestión de sus claves en Ajustes.
use super::{descarga, mal_subido, obras, J, St, SUBIDA};
use crate::biblioteca::{self, Lote, Resultado};
use crate::equipos::personas::Quien;
use crate::estado::App;
use crate::formatos::Referencia;
use crate::literatura::Ids;
use crate::navegador::{claves, extension, mirar, obra};
use crate::previas::Obra;
use crate::util::{malo, no_existe, Fallo, Res};
use crate::{identificar, importar};
use axum::{
    extract::{DefaultBodyLimit, Multipart, Path as Ruta, Query, State},
    http::{HeaderMap, StatusCode},
    response::Response,
    routing::{delete, get, post},
    Extension, Json, Router,
};
use futures_util::StreamExt;
use serde::Deserialize;
use serde_json::{json, Value};
use std::sync::Arc;

pub fn rutas() -> Router<Arc<App>> {
    Router::new()
        .route("/api/navegador/mirar", post(ver_obras).layer(DefaultBodyLimit::max(CUERPO)))
        .route("/api/navegador/guardar", post(guardar).layer(DefaultBodyLimit::max(CUERPO)))
        .route("/api/navegador/pdf", post(guardar_pdf).layer(DefaultBodyLimit::max(SUBIDA)))
        .route("/api/navegador/claves", get(ver_claves).post(crear_clave))
        .route("/api/navegador/claves/{id}", delete(anular_clave))
        .route("/api/navegador/extension", get(bajar_extension))
}

/// Una página de resultados entera cabe de sobra.
const CUERPO: usize = 1 << 20;
const MAX_OBRAS: usize = 50;

/// Lo pone la puerta cuando la petición trae una clave que vale: sin él no se atiende a nadie, tampoco a quien tiene sesión.
#[derive(Clone)]
pub struct Paso(pub String);

/// Mira la clave de una petición de la extensión. Devuelve de qué persona es.
pub async fn puerta(app: &Arc<App>, h: &HeaderMap) -> Res<(Paso, i64)> {
    let (clave, de) = crate::navegador::credencial(h)?;
    let c2 = clave.clone();
    let persona = app.bd(move |c| claves::comprobar(c, &c2, &de)).await?;
    Ok((Paso(clave), persona))
}

type Con = Option<Extension<Paso>>;

fn exige(p: Con) -> Res<Paso> {
    p.map(|x| x.0).ok_or_else(|| Fallo(StatusCode::FORBIDDEN, "Esto solo lo puede pedir la extensión de RAGIS para el navegador.".into()))
}

#[derive(Deserialize)]
struct Paginas {
    #[serde(default)]
    obras: Vec<obra::Vista>,
}

/// Lo que la extensión encontró en la página, comprobado. Sin obras, sirve para saber si la clave vale.
async fn ver_obras(State(app): St, p: Con, Json(b): Json<Paginas>) -> J {
    exige(p)?;
    if b.obras.len() > MAX_OBRAS {
        return Err(malo(format!("Elige {MAX_OBRAS} obras como mucho.")));
    }
    let v: Vec<Value> = futures_util::stream::iter(b.obras).map(|x| { let app = app.clone(); async move { mirar::una(&app, &x).await } }).buffered(3).collect().await;
    Ok(Json(json!({"obras": v, "version": crate::VERSION, "sin_red": app.fuentes.sin_red()})))
}

#[derive(Deserialize)]
struct Elegida {
    referencia: Referencia,
    #[serde(default)]
    ids: Ids,
    /// El PDF que enlaza la página: se prueba como cualquiera, sin la sesión de la persona. Si no es abierto, no baja.
    #[serde(default)]
    pdf_url: String,
}

#[derive(Deserialize)]
struct Guardar {
    obras: Vec<Elegida>,
    #[serde(default)]
    etiquetas: String,
    #[serde(default)]
    nota: String,
    /// Buscar también su PDF, si hay una copia abierta.
    #[serde(default)]
    con_pdf: bool,
}

/// Guarda lo que la persona aceptó, con lo que haya corregido. Los datos que falten y el PDF abierto siguen en segundo plano.
async fn guardar(State(app): St, p: Con, Json(b): Json<Guardar>) -> J {
    let Paso(clave) = exige(p)?;
    if b.obras.is_empty() || b.obras.len() > MAX_OBRAS {
        return Err(malo(format!("Elige entre 1 y {MAX_OBRAS} obras.")));
    }
    let obras: Vec<(Referencia, Ids, String)> = b.obras.into_iter().map(|o| (obra::limpia(&o.referencia), o.ids, o.pdf_url)).collect();
    let (lista, etiquetas, nota) = (obras.clone(), b.etiquetas, b.nota);
    let hechas: Vec<(Option<i64>, Value)> = app
        .bd(move |c| {
            let mut lote = Lote::leer(c)?;
            let v: Vec<_> = lista
                .iter()
                .map(|(r, ..)| match obra::guardar(c, &mut lote, r, &etiquetas, &nota) {
                    Ok(x) => {
                        let (Resultado::Nuevo { id, .. } | Resultado::Completado { id, .. } | Resultado::Repetido { id, .. }) = x;
                        (Some(id), json!({"id": id, "nuevo": matches!(x, Resultado::Nuevo { .. })}))
                    }
                    Err(e) => (None, json!({"error": e.1})),
                })
                .collect();
            claves::contar(c, &clave, v.iter().filter(|x| x.1["nuevo"] == true).count())?;
            Ok(v)
        })
        .await?;
    let pendientes: Vec<_> = hechas.iter().zip(obras).filter_map(|(h, o)| Some((h.0?, o))).collect();
    if !pendientes.is_empty() && !app.fuentes.sin_red() {
        completar(&app, pendientes, b.con_pdf);
    }
    Ok(Json(json!({"resultados": hechas.into_iter().map(|x| x.1).collect::<Vec<_>>()})))
}

/// La ficha completa y el PDF abierto de lo que se acaba de guardar.
fn completar(app: &Arc<App>, obras: Vec<(i64, (Referencia, Ids, String))>, con_pdf: bool) {
    let t = app.tareas.nueva(match obras.as_slice() {
        [(_, (r, ..))] => format!("Completar «{}»", r.titulo.chars().take(60).collect::<String>()),
        v => format!("Completar {} obras", v.len()),
    });
    let app = app.clone();
    tokio::spawn(async move {
        let (total, mut pasajes) = (obras.len(), 0);
        for (i, (id, (r, mut ids, pdf_url))) in obras.into_iter().enumerate() {
            if t.cancelada() {
                break;
            }
            t.avanzar(i, total, r.titulo.clone());
            let Ok(d) = app.bd(move |c| biblioteca::obtener(c, id)).await else { continue };
            // con un DOI de otra obra no se busca su PDF
            let propia = d.doi.is_empty() && d.otro_id.is_empty() || obras::ficha_de(&app, &d).await.is_ok();
            ids = Ids { doi: d.doi.clone(), ..if ids.doi == d.doi { ids } else { identificar::ids(&d.doi, &d.otro_id) } };
            if con_pdf && propia {
                pasajes += obras::adjuntar_abierto(&app, id, &Obra { titulo: d.titulo, doi: d.doi, ids, pdf_url }).await.unwrap_or(0);
            }
        }
        t.terminar(json!({"pasajes": pasajes}), if pasajes > 0 { format!("Con su PDF ({pasajes} pasajes)") } else { "Metadatos completos".into() });
    });
}

#[derive(Deserialize)]
struct DePdf {
    /// El documento que se acaba de guardar. Sin él, se guarda como un archivo nuevo.
    doc: Option<i64>,
}

/// El PDF que la persona tiene abierto en el navegador y ha decidido guardar.
async fn guardar_pdf(State(app): St, p: Con, Query(q): Query<DePdf>, mut m: Multipart) -> J {
    let Paso(clave) = exige(p)?;
    let campo = m.next_field().await.map_err(mal_subido)?.ok_or_else(|| malo("No llegó ningún archivo."))?;
    let nombre = obra::llano(&importar::limpiar_nombre(campo.file_name().unwrap_or("articulo.pdf")), 120);
    let nombre = if nombre.to_lowercase().ends_with(".pdf") { nombre } else { format!("{nombre}.pdf") };
    let bytes = campo.bytes().await.map_err(mal_subido)?;
    if !bytes.starts_with(b"%PDF-") {
        return Err(malo("Lo que hay en esa pestaña no es un PDF."));
    }
    if let Some(id) = q.doc {
        let d = app.bd(move |c| biblioteca::obtener(c, id)).await.map_err(|_| no_existe("Esa referencia ya no está."))?;
        if d.tipo != "referencia" {
            return Ok(Json(json!({"id": id, "ya_tenia": true})));
        }
        let v = importar::adjuntar(&app, id, &nombre, bytes.to_vec()).await.map_err(malo)?;
        return Ok(Json(json!({"id": id, "pasajes": v["pasajes"]})));
    }
    let v = importar::archivo(&app, &nombre, bytes.to_vec(), "navegador").await;
    if let Some(e) = v["error"].as_str() {
        return Err(malo(e));
    }
    app.hay_vectores_pendientes.notify_one();
    let nuevo = v["estado"] == "nuevo";
    if nuevo {
        app.bd(move |c| Ok(claves::contar(c, &clave, 1)?)).await?;
    }
    Ok(Json(json!({"id": v["id"], "nuevo": nuevo, "pasajes": v["pasajes"], "aviso": v["aviso"]})))
}

// ------------------------------------------------------------------ las claves, en Ajustes

type De = Option<Extension<Quien>>;

/// Cada persona ve y anula las suyas. En el modo personal, 0.
fn de_quien(q: &De) -> i64 {
    q.as_ref().map_or(0, |q| q.persona.id)
}

async fn ver_claves(State(app): St, q: De) -> J {
    let de = de_quien(&q);
    Ok(Json(json!({"claves": app.bd(move |c| claves::ver(c, de)).await?})))
}

#[derive(Deserialize)]
struct Nueva {
    nombre: String,
}

async fn crear_clave(State(app): St, q: De, Json(b): Json<Nueva>) -> J {
    let de = de_quien(&q);
    let (id, clave) = app.bd(move |c| claves::crear(c, de, &b.nombre)).await?;
    Ok(Json(json!({"id": id, "clave": clave})))
}

async fn anular_clave(State(app): St, q: De, Ruta(id): Ruta<i64>) -> J {
    let de = de_quien(&q);
    app.bd(move |c| claves::anular(c, de, id)).await?;
    Ok(Json(json!({"ok": true})))
}

async fn bajar_extension() -> Res<Response> {
    Ok(descarga("ragis-navegador.zip", "application/zip", extension::empaquetar()?))
}
