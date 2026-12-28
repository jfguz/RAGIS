//! Mi tesis: el plan, su evidencia, la matriz de consistencia y la declaración de uso de IA.
use super::citas::{documento, Papel};
use super::descarga;
use super::{J, St};
use crate::estado::App;
use crate::tesis::{self, informe, presentacion as laminas, Nodo};
use crate::util::{malo, no_existe, Res};
use axum::{
    extract::{Path as Ruta, Query, State},
    response::{IntoResponse, Response},
    routing::{delete, get, post, put},
    Json, Router,
};
use serde::Deserialize;
use serde_json::{json, Value};
use std::sync::Arc;

pub fn rutas() -> Router<Arc<App>> {
    Router::new()
        .route("/api/tesis", get(ver).post(crear))
        .route("/api/tesis/{id}", put(editar).delete(borrar))
        .route("/api/tesis/{id}/mover", post(mover))
        .route("/api/tesis/{id}/evidencia", post(unir))
        .route("/api/tesis/{id}/sugerir", get(sugerir))
        .route("/api/tesis/evidencia/{id}", delete(soltar))
        .route("/api/tesis/candidatos", get(candidatos))
        .route("/api/tesis/exportar", get(exportar))
        .route("/api/tesis/presentacion", get(presentacion))
        .route("/api/usos-ia", get(usos))
}

/// En qué idioma se escribe lo que redacta RAGIS (PRISMA, certeza, metaanálisis).
#[derive(Deserialize, Default)]
#[serde(default)]
pub(super) struct Idioma {
    pub(super) idioma: String,
}

pub(super) async fn ver(State(app): St, Query(i): Query<Idioma>) -> J {
    Ok(Json(app.bd(move |c| tesis::todo(c, i.idioma == "en")).await?))
}

async fn crear(State(app): St, Json(n): Json<Nodo>) -> J {
    Ok(Json(json!({"id": app.bd(move |c| tesis::guardar(c, None, &n)).await?})))
}

async fn editar(State(app): St, Ruta(id): Ruta<i64>, Json(n): Json<Nodo>) -> J {
    Ok(Json(json!({"id": app.bd(move |c| tesis::guardar(c, Some(id), &n)).await?})))
}

async fn borrar(State(app): St, Ruta(id): Ruta<i64>) -> J {
    app.bd(move |c| tesis::borrar(c, id)).await?;
    Ok(Json(json!({"ok": true})))
}

async fn mover(State(app): St, Ruta(id): Ruta<i64>, Json(b): Json<Value>) -> J {
    let abajo = b["abajo"].as_bool().unwrap_or(false);
    app.bd(move |c| tesis::mover(c, id, abajo)).await?;
    Ok(Json(json!({"ok": true})))
}

#[derive(Deserialize)]
struct Pieza {
    tipo: String,
    #[serde(rename = "ref")]
    referencia: String,
    #[serde(default)]
    nota: String,
}

async fn unir(State(app): St, Ruta(id): Ruta<i64>, Json(p): Json<Pieza>) -> J {
    Ok(Json(json!({"id": app.bd(move |c| tesis::unir(c, id, &p.tipo, &p.referencia, &p.nota)).await?})))
}

#[derive(Deserialize)]
struct Busca {
    tipo: String,
    #[serde(default)]
    q: String,
}

async fn candidatos(State(app): St, Query(b): Query<Busca>, Query(i): Query<Idioma>) -> J {
    Ok(Json(json!({"candidatos": app.bd(move |c| tesis::candidatos(c, &b.tipo, &b.q, i.idioma == "en")).await?})))
}

/// Pasajes de la biblioteca cercanos por significado a un objetivo, una hipótesis o un apartado. Se elige a mano.
async fn sugerir(State(app): St, Ruta(id): Ruta<i64>) -> J {
    let t: String = app.bd(move |c| c.query_row("SELECT titulo || '. ' || substr(texto, 1, 400) FROM tesis_nodos WHERE id=?", [id], |r| r.get(0)).map_err(|_| no_existe("Ya no existe."))).await?;
    let r = crate::busqueda::buscar(&app, &t, 10, None, 2).await?;
    Ok(Json(serde_json::to_value(r).unwrap_or_default()))
}

async fn soltar(State(app): St, Ruta(id): Ruta<i64>) -> J {
    match app.bd(move |c| Ok(c.execute("DELETE FROM tesis_evidencia WHERE id=?", [id])?)).await? {
        0 => Err(no_existe("Ya no estaba.")),
        _ => Ok(Json(json!({"ok": true}))),
    }
}

#[derive(Deserialize)]
struct Exportar {
    /// plan | consistencia
    que: String,
    formato: String,
    #[serde(default)]
    idioma: String,
}

async fn exportar(State(app): St, Query(e): Query<Exportar>) -> Res<Response> {
    let (que, en) = (e.que.clone(), e.idioma == "en");
    let b = app
        .bd(move |c| {
            let v = tesis::nodos_en(c, en)?;
            Ok(if que == "consistencia" { informe::matriz_de_consistencia(&v, en) } else { informe::plan(c, &v, en)? })
        })
        .await?;
    let papel = if e.que == "consistencia" { Papel { nombre: "matriz-de-consistencia", titulo: informe::rotulo("Matriz de consistencia", en), apaisado: true, en } } else { Papel { nombre: "plan-de-tesis", titulo: informe::rotulo("Plan de tesis", en), apaisado: false, en } };
    documento(&app, papel, &b, &e.formato).await
}

#[derive(Deserialize)]
#[serde(default)]
struct Presentar {
    /// presentacion | poster
    que: String,
    /// ver (JSON) | pptx | docx | odt | md
    formato: String,
    minutos: usize,
    idioma: String,
    estilo: String,
}

impl Default for Presentar {
    fn default() -> Self {
        Presentar { que: "presentacion".into(), formato: "ver".into(), minutos: 15, idioma: "es".into(), estilo: "apa".into() }
    }
}

/// Las láminas que salen de «Mi tesis»: para verlas antes, en PowerPoint, o el guion con sus fuentes.
async fn presentacion(State(app): St, Query(d): Query<Presentar>) -> Res<Response> {
    let (en, minutos, poster) = (d.idioma == "en", d.minutos.clamp(3, 120), d.que == "poster");
    let estilo = crate::estilos::abrir(&app.datos, &d.estilo)?;
    let p = app.bd(move |c| laminas::preparar(c, &tesis::nodos_en(c, en)?, &estilo, if poster { laminas::POSTER } else { minutos }, en)).await?;
    let tipo = "application/vnd.openxmlformats-officedocument.presentationml.presentation";
    Ok(match d.formato.as_str() {
        "ver" => Json(json!({"titulo": p.titulo, "firma": p.firma, "laminas": if poster { laminas::apartados(&p.laminas) } else { p.laminas }, "faltan": p.faltan, "solo_generales": p.solo_generales})).into_response(),
        "pptx" if poster => descarga("poster-a0.pptx", tipo, crate::diapositivas::poster(&p.titulo, &p.firma, &laminas::apartados(&p.laminas), en).map_err(malo)?),
        "pptx" => descarga("presentacion.pptx", tipo, crate::diapositivas::pptx(&p.titulo, &p.laminas, en).map_err(malo)?),
        f => documento(&app, Papel { nombre: "guion", titulo: &p.titulo, apaisado: false, en }, &laminas::guion(&p), f).await?,
    })
}

/// Lo que se ha hecho con IA y la declaración que se puede copiar en la tesis.
async fn usos(State(app): St) -> J {
    let (r, es, en) = app.bd(|c| Ok((crate::usos::resumen(c)?, crate::usos::declaracion(c, false)?, crate::usos::declaracion(c, true)?))).await?;
    Ok(Json(json!({"usos": r, "declaracion": {"es": es, "en": en}})))
}
