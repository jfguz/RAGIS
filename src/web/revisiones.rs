//! Revisión sistemática: registros, cribado, PRISMA y exportación.
use super::citas::{documento, Exportar, Papel};
use super::importacion::leer_un_archivo;
use super::{descarga, J, St, SUBIDA};
use crate::biblioteca;
use crate::equipos::{ciegas, personas::Quien};
use crate::estado::App;
use crate::formatos::{self, Referencia};
use crate::revision::{self, diferencias};
use crate::util::{malo, Res};
use axum::{
    extract::{DefaultBodyLimit, Multipart, Path as Ruta, Query, State},
    http::header,
    response::{IntoResponse, Response},
    routing::{get, post, put},
    Extension, Json, Router,
};
use serde::Deserialize;
use serde_json::{json, Value};
use std::sync::Arc;

pub fn rutas() -> Router<Arc<App>> {
    Router::new()
        .route("/api/revisiones", get(revisiones).post(crear_revision))
        .route("/api/revisiones/{id}", get(ver_revision).put(editar_revision).delete(borrar_revision))
        .route("/api/revisiones/{id}/registros", get(registros))
        .route("/api/revisiones/{id}/prisma.svg", get(prisma_svg))
        .route("/api/revisiones/{id}/fuera", put(fuera))
        .route("/api/revisiones/{id}/diferencias", get(ver_diferencias))
        .route("/api/revisiones/{id}/diferencias/exportar", get(exportar_diferencias))
        .route("/api/revisiones/{id}/csv", get(revision_csv))
        .route("/api/revisiones/{id}/incluidos", get(revision_incluidos))
        .route("/api/revisiones/{id}/a-biblioteca", post(incluidos_a_biblioteca))
        .route("/api/revisiones/{id}/cribado", get(exportar_cribado).merge(post(importar_cribado).layer(DefaultBodyLimit::max(SUBIDA))))
        .route("/api/revisiones/{id}/elegibilidad", get(ver_elegibilidad).post(preparar_elegibilidad))
        .route("/api/revisiones/{id}/ciegas", put(a_ciegas))
        .route("/api/registros/{id}", put(decidir))
}

/// Quién lo pide, en un servidor de equipos.
pub(super) type Sesion = Option<Extension<Quien>>;

pub(super) fn nombre(s: &Sesion) -> Option<String> {
    s.as_ref().map(|q| q.persona.nombre.clone())
}

async fn revisiones(State(app): St) -> J {
    let v = app.bd(|c| revision::listar(c)).await?;
    Ok(Json(json!({"revisiones": v})))
}

async fn crear_revision(State(app): St, Json(mut r): Json<revision::Revision>) -> J {
    r.id = 0;
    // entre varias personas se empieza a ciegas: quien lleva los ajustes lo abre cuando toque
    let equipo = app.equipo;
    let r = app
        .bd(move |c| {
            let r = revision::guardar(c, &r)?;
            for que in ["cribado", "sesgo"].iter().filter(|_| equipo) {
                ciegas::poner(c, r.id, que, true)?;
            }
            Ok(r)
        })
        .await?;
    Ok(Json(json!({"revision": r})))
}

pub(super) async fn ver_revision(State(app): St, sesion: Sesion, Ruta(id): Ruta<i64>) -> J {
    let quien = nombre(&sesion);
    let (r, p, ciego, congelado) = app.bd(move |c| Ok((revision::obtener(c, id)?, revision::prisma(c, id)?, quien.map(|q| ciegas::estado(c, id, &q)).transpose()?, !matches!(diferencias::congelado(c), Ok(None))))).await?;
    Ok(Json(json!({"revision": r, "prisma": p, "ciego": ciego, "congelado": congelado})))
}

#[derive(Deserialize)]
struct Ciegas {
    /// «cribado» o «sesgo».
    que: String,
    a_ciegas: bool,
}

async fn a_ciegas(State(app): St, Ruta(id): Ruta<i64>, Json(x): Json<Ciegas>) -> J {
    if !app.equipo {
        return Err(malo("Solo hace falta cuando varias personas trabajan en un servidor."));
    }
    app.bd(move |c| ciegas::poner(c, id, &x.que, x.a_ciegas)).await?;
    Ok(Json(json!({"ok": true})))
}

/// Lo que se quitó antes de traer los registros: solo lo sabe la persona.
async fn fuera(State(app): St, sesion: Sesion, Ruta(id): Ruta<i64>, Json(f): Json<revision::Fuera>) -> J {
    let quien = nombre(&sesion);
    Ok(Json(json!({"prisma": app.bd(move |c| { revision::poner_fuera(c, id, &f)?; revision::prisma_para(c, id, quien.as_deref()) }).await?})))
}

/// Qué cambió desde que se congeló el protocolo.
async fn ver_diferencias(State(app): St, Ruta(id): Ruta<i64>) -> J {
    Ok(Json(app.bd(move |c| Ok(diferencias::en_json(diferencias::calcular(c, id)?.as_ref()))).await?))
}

#[derive(Deserialize)]
struct Salida {
    #[serde(default)]
    formato: String,
    #[serde(default)]
    idioma: String,
}

async fn exportar_diferencias(State(app): St, Ruta(id): Ruta<i64>, Query(s): Query<Salida>) -> Res<Response> {
    let (r, d) = app.bd(move |c| Ok((revision::obtener(c, id)?, diferencias::calcular(c, id)?))).await?;
    let d = d.ok_or_else(|| malo("Todavía no hay un protocolo de revisión congelado."))?;
    let en = s.idioma == "en";
    let nombre = format!("{}-{}", if en { "differences-from-protocol" } else { "diferencias-con-el-protocolo" }, r.nombre);
    documento(&app, Papel { nombre: &nombre, titulo: if en { "Differences from the protocol" } else { "Diferencias con el protocolo" }, apaisado: true, en }, &diferencias::documento(&d, en), &s.formato).await
}

async fn editar_revision(State(app): St, sesion: Sesion, Ruta(id): Ruta<i64>, Json(mut r): Json<revision::Revision>) -> J {
    r.id = id;
    r.quien = nombre(&sesion).unwrap_or_default();
    let r = app.bd(move |c| revision::guardar(c, &r)).await?;
    Ok(Json(json!({"revision": r})))
}

async fn borrar_revision(State(app): St, Ruta(id): Ruta<i64>) -> J {
    app.bd(move |c| revision::borrar(c, id)).await?;
    Ok(Json(json!({"ok": true})))
}

/// Los registros sin duplicados, para cribarlos en ASReview o Rayyan (RIS o CSV).
async fn exportar_cribado(State(app): St, Ruta(id): Ruta<i64>, Query(e): Query<Exportar>) -> Res<Response> {
    let (r, regs) = app.bd(move |c| Ok((revision::obtener(c, id)?, revision::registros(c, id, "todos")?))).await?;
    if regs.is_empty() {
        return Err(malo("La revisión no tiene registros."));
    }
    Ok(if e.formato == "csv" {
        descarga(&format!("cribado-{}.csv", r.nombre), "text/csv; charset=utf-8", format!("\u{feff}{}", crate::cribado::exportar_csv(&regs)))
    } else {
        descarga(&format!("cribado-{}.ris", r.nombre), "application/x-research-info-systems; charset=utf-8", crate::cribado::exportar_ris(&regs))
    })
}

async fn importar_cribado(State(app): St, sesion: Sesion, Ruta(id): Ruta<i64>, Query(s): Query<Sobrescribir>, mut m: Multipart) -> J {
    let (nombre, texto) = leer_un_archivo(&mut m).await?;
    Ok(Json(app.bd(move |c| crate::cribado::importar_decisiones(c, id, &nombre, &texto, s.sobrescribir, sesion.as_ref().map(|q| &q.0))).await?))
}

#[derive(Deserialize)]
struct Sobrescribir {
    #[serde(default)]
    sobrescribir: bool,
}

async fn ver_elegibilidad(State(app): St, Ruta(id): Ruta<i64>) -> J {
    Ok(Json(app.bd(move |c| crate::cribado::elegibilidad(c, id, false)).await?))
}

async fn preparar_elegibilidad(State(app): St, sesion: Sesion, Ruta(id): Ruta<i64>) -> J {
    let quien = nombre(&sesion);
    let hecho = app.bd(move |c| {
        ciegas::exige(c, id, quien.as_deref(), "ta")?;
        crate::cribado::elegibilidad(c, id, true)
    });
    Ok(Json(hecho.await?))
}

#[derive(Deserialize)]
struct Vista {
    #[serde(default)]
    vista: String,
    /// «parecido»: primero lo que más se parece a lo ya incluido.
    #[serde(default)]
    orden: String,
    /// Los que se van a pintar; sin decirlo, todos. `total` dice cuántos hay.
    cuantos: Option<usize>,
    /// «no»: sin los resúmenes, que son casi todo lo que pesa.
    #[serde(default)]
    resumen: String,
}

#[derive(Deserialize)]
struct Idioma {
    #[serde(default)]
    idioma: String,
}

async fn registros(State(app): St, Ruta(id): Ruta<i64>, Query(v): Query<Vista>) -> J {
    let (cuantos, sin_resumen) = (v.cuantos.unwrap_or(usize::MAX), v.resumen == "no");
    let mut r = app
        .bd(move |c| match v.orden.as_str() {
            "parecido" if v.vista == "pendientes_ta" => Ok(crate::prioridad::ordenar(&revision::obtener(c, id)?, revision::registros(c, id, "todos")?)),
            _ => revision::registros(c, id, &v.vista),
        })
        .await?;
    let total = r.len();
    r.truncate(cuantos);
    if sin_resumen {
        r.iter_mut().for_each(|x| x.resumen.clear());
    }
    Ok(Json(json!({"registros": r, "total": total})))
}

#[derive(Deserialize)]
struct Decision {
    fase: String,
    decision: String,
    #[serde(default)]
    razon: String,
}

async fn decidir(State(app): St, sesion: Sesion, Ruta(id): Ruta<i64>, Json(d): Json<Decision>) -> J {
    let hecho = app.bd(move |c| {
        let tx = c.transaction()?;
        if let Some(q) = &sesion {
            if ciegas::llega_despues(&tx, id, &d.fase, &q.persona.nombre)? {
                ciegas::como_segunda(&tx, id, &d.fase, &d.decision, q)?;
                crate::segundo::decidir(&tx, id, &q.persona.nombre, &d.fase, &d.decision, &d.razon)?;
                tx.commit()?;
                return Ok(json!({"ok": true, "segunda": true}));
            }
            ciegas::como_primera(&tx, id, &d.fase, &d.decision, q)?;
        }
        crate::segundo::exige_sin_acordar(&tx, id, &d.fase, &d.decision)?;
        let r = revision::decidir(&tx, id, &d.fase, &d.decision, &d.razon)?;
        if let Some(q) = &sesion {
            ciegas::firmar(&tx, id, &d.fase, &q.persona.nombre)?;
        }
        tx.commit()?;
        // lo que decidiera otra persona en la otra fase no se devuelve: puede ir a ciegas
        Ok(if sesion.is_some() { json!({"ok": true}) } else { json!({"registro": r}) })
    });
    Ok(Json(hecho.await?))
}

async fn prisma_svg(State(app): St, Ruta(id): Ruta<i64>, Query(i): Query<Idioma>) -> Res<Response> {
    let (r, p) = app.bd(move |c| Ok((revision::obtener(c, id)?, revision::prisma(c, id)?))).await?;
    Ok(([(header::CONTENT_TYPE, "image/svg+xml; charset=utf-8")], revision::prisma_svg(&p, &r.nombre, i.idioma == "en")).into_response())
}

async fn revision_csv(State(app): St, sesion: Sesion, Ruta(id): Ruta<i64>) -> Res<Response> {
    let quien = nombre(&sesion);
    let hecho = app.bd(move |c| {
        ciegas::exige(c, id, quien.as_deref(), "ft")?;
        Ok((revision::obtener(c, id)?, revision::csv(c, id)?))
    });
    let (r, c) = hecho.await?;
    Ok(descarga(&format!("revision-{}.csv", r.nombre), "text/csv; charset=utf-8", format!("\u{feff}{c}")))
}

async fn revision_incluidos(State(app): St, sesion: Sesion, Ruta(id): Ruta<i64>, Query(e): Query<Exportar>) -> Res<Response> {
    let quien = nombre(&sesion);
    let hecho = app.bd(move |c| {
        ciegas::exige(c, id, quien.as_deref(), "ft")?;
        Ok((revision::obtener(c, id)?, revision::registros(c, id, "incluidos")?))
    });
    let (r, regs) = hecho.await?;
    let refs: Vec<Referencia> = regs.iter().map(revision::a_referencia).collect();
    if refs.is_empty() {
        return Err(malo("Aún no hay estudios incluidos."));
    }
    Ok(if e.formato == "ris" {
        descarga(&format!("incluidos-{}.ris", r.nombre), "application/x-research-info-systems; charset=utf-8", formatos::escribir_ris(&refs))
    } else {
        descarga(&format!("incluidos-{}.bib", r.nombre), "application/x-bibtex; charset=utf-8", formatos::bibtex_con_resumen(&refs))
    })
}

#[derive(Deserialize)]
struct Fase {
    /// «ta»: los que pasan a texto completo; sin ella, los incluidos al final.
    #[serde(default)]
    fase: String,
    /// Aunque alguien siga cribando a ciegas y lo vea en la biblioteca.
    #[serde(default)]
    aun_asi: String,
}

async fn incluidos_a_biblioteca(State(app): St, sesion: Sesion, Ruta(id): Ruta<i64>, Query(f): Query<Fase>) -> J {
    let quien = nombre(&sesion);
    let resultados = app
        .bd(move |c| {
            ciegas::exige(c, id, quien.as_deref(), if f.fase == "ta" { "ta" } else { "ft" })?;
            if let Some(q) = quien.as_deref().filter(|_| f.aun_asi.is_empty()) {
                let faltan = ciegas::les_falta(c, id, q)?;
                if !faltan.is_empty() {
                    return Ok(Err(faltan));
                }
            }
            let regs = revision::registros(c, id, if f.fase == "ta" { "incluidos_ta" } else { "incluidos" })?;
            if regs.is_empty() {
                return Err(malo("Aún no hay estudios incluidos."));
            }
            let mut lote = biblioteca::Lote::leer(c)?;
            Ok(Ok(regs
                .iter()
                .map(|r| match lote.guardar(c, &revision::a_referencia(r), "revision") {
                    Ok(x) => serde_json::to_value(x).unwrap_or_default(),
                    Err(e) => json!({"estado": "error", "error": e.1}),
                })
                .collect::<Vec<_>>()))
        })
        .await?;
    let resultados: Vec<Value> = match resultados {
        Ok(v) => v,
        Err(faltan) => return Ok(Json(json!({"faltan": faltan}))),
    };
    let ids: Vec<&Value> = resultados.iter().map(|r| &r["id"]).filter(|i| i.is_i64()).collect();
    Ok(Json(json!({"resumen": biblioteca::resumen(&resultados), "ids": ids})))
}
