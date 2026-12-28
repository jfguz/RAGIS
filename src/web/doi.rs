//! Comprobación de DOI: sueltos, de un texto o de toda la biblioteca.
use super::{J, St};
use crate::estado::App;
use crate::formatos::Referencia;
use crate::literatura::{self, proponer, verificar, EstadoDoi};
use crate::util::{ahora, externo, malo};
use axum::{
    extract::{Path as Ruta, State},
    routing::{get, post},
    Json, Router,
};
use rusqlite::params;
use serde::Deserialize;
use serde_json::{json, Value};
use std::sync::Arc;

pub fn rutas() -> Router<Arc<App>> {
    Router::new()
        .route("/api/doi/verificar", post(verificar_doi))
        .route("/api/doi/verificar-texto", post(verificar_texto))
        .route("/api/biblioteca/verificar", post(verificar_biblioteca))
        .route("/api/documentos/{id}/verificar-doi", post(verificar_documento))
        .route("/api/documentos/{id}/pdfs-abiertos", get(pdfs_candidatos))
}

fn resumen_estados(r: &[verificar::ResultadoDoi]) -> Value {
    let n = |e: EstadoDoi| r.iter().filter(|x| x.estado == e).count();
    json!({"total": r.len(), "verificados": n(EstadoDoi::Verificado), "discrepantes": n(EstadoDoi::Discrepante), "no_existen": n(EstadoDoi::NoExiste),
           "sin_metadatos": n(EstadoDoi::SinMetadatos), "sin_comprobar": n(EstadoDoi::SinComprobar), "sin_doi": n(EstadoDoi::SinDoi), "retractados": r.iter().filter(|x| x.retractado).count()})
}

const MAX_VERIFICAR: usize = 500;

#[derive(Deserialize, Default)]
#[serde(default)]
struct EntradaVerif {
    dois: Vec<String>,
    referencias: Vec<Referencia>,
}

async fn verificar_doi(State(app): St, Json(b): Json<EntradaVerif>) -> J {
    let mut entradas: Vec<verificar::Entrada> = b.dois.iter().map(|d| verificar::Entrada { doi: d.clone(), referencia: None }).collect();
    entradas.extend(b.referencias.iter().map(|r| verificar::Entrada { doi: r.doi.clone(), referencia: Some(r.clone()) }));
    if entradas.is_empty() {
        return Err(malo("Indica DOI (dois) o referencias."));
    }
    if entradas.len() > MAX_VERIFICAR {
        return Err(malo(format!("Máximo {MAX_VERIFICAR} por vez.")));
    }
    if entradas.len() <= 50 {
        let r = verificar::verificar(&app.fuentes, &app.cred(), &entradas, &|_, _| {}).await;
        return Ok(Json(json!({"resumen": resumen_estados(&r), "resultados": r})));
    }
    let t = app.tareas.nueva(format!("Comprobar {} DOI", entradas.len()));
    let (app2, t2) = (app.clone(), t.clone());
    tokio::spawn(async move {
        let r = verificar::verificar(&app2.fuentes, &app2.cred(), &entradas, &|h, n| t2.avanzar(h, n, format!("{h} de {n}"))).await;
        let res = resumen_estados(&r);
        t2.terminar(json!({"resumen": res, "resultados": r}), format!("{} comprobados", r.len()));
    });
    Ok(Json(json!({"tarea": t.id})))
}

#[derive(Deserialize)]
struct TextoVerif {
    texto: String,
}

/// Extrae los DOI de un texto y comprueba los que hay; a las líneas que parecen referencias sin DOI les busca uno en
/// Crossref y lo propone solo si el título (≥ 0,90) y el año coinciden.
async fn verificar_texto(State(app): St, Json(b): Json<TextoVerif>) -> J {
    if b.texto.trim().is_empty() {
        return Err(malo("Pega un texto con referencias o DOI."));
    }
    if b.texto.len() > 400_000 {
        return Err(malo("El texto es demasiado largo (máximo 400 000 caracteres)."));
    }
    let dois = verificar::dois_con_linea(&b.texto);
    let sin_doi = verificar::referencias_sin_doi(&b.texto);
    if dois.is_empty() && sin_doi.is_empty() {
        return Err(malo("No encontré DOI ni líneas que parezcan referencias (autor, año entre paréntesis y título)."));
    }
    if dois.len() > MAX_VERIFICAR {
        return Err(malo(format!("Máximo {MAX_VERIFICAR} DOI por vez.")));
    }
    let t = app.tareas.nueva(format!("Comprobar referencias ({} DOI, {} sin DOI)", dois.len(), sin_doi.len().min(40)));
    let (app2, t2) = (app.clone(), t.clone());
    let (n_dois, n_sin) = (dois.len(), sin_doi.len());
    tokio::spawn(async move {
        let cred = app2.cred();
        let entradas: Vec<verificar::Entrada> = dois.iter().map(|(d, _)| verificar::Entrada { doi: d.clone(), referencia: None }).collect();
        let mut r = verificar::verificar(&app2.fuentes, &cred, &entradas, &|h, n| t2.avanzar(h, n + sin_doi.len().min(40), format!("DOI {h} de {n}"))).await;
        for (x, (_, linea)) in r.iter_mut().zip(&dois) {
            verificar::cotejar_linea(x, linea);
        }
        let mut propuestas = vec![];
        for (i, (linea, titulo, anio)) in sin_doi.iter().take(40).enumerate() {
            t2.avanzar(dois.len() + i, dois.len() + sin_doi.len().min(40), format!("Buscando DOI de la referencia {} de {}", i + 1, sin_doi.len().min(40)));
            let p = proponer::proponer_doi(&app2.fuentes, &cred, linea, titulo, *anio).await;
            let mirada = p.is_ok();
            let p = p.ok().flatten();
            propuestas.push(json!({"linea": linea, "titulo": titulo, "anio": anio, "mirada": mirada, "doi_propuesto": p.as_ref().map(|x| x.doi.clone()), "aviso": p.as_ref().map(|x| x.aviso.clone()), "oficial": p.map(|x| x.obra)}));
        }
        let res = resumen_estados(&r);
        t2.terminar(json!({"resumen": res, "resultados": r, "sin_doi": propuestas}), format!("{} DOI comprobados, {} referencias sin DOI revisadas", r.len(), propuestas.len()));
    });
    Ok(Json(json!({"tarea": t.id, "dois": n_dois, "sin_doi": n_sin})))
}

/// Guarda el resultado de la comprobación en el documento.
fn guardar_resultado(con: &rusqlite::Connection, id: i64, r: &verificar::ResultadoDoi) -> rusqlite::Result<()> {
    let estado = serde_json::to_value(r.estado).ok().and_then(|v| v.as_str().map(String::from)).unwrap_or_default();
    // «sin comprobar» es un fallo pasajero: no se anota para poder repetirlo
    if r.estado == EstadoDoi::SinComprobar {
        return Ok(());
    }
    con.execute(
        "UPDATE documentos SET doi_estado=?, doi_comprobado=?, retractado=?, avisos=? WHERE id=?",
        params![estado, ahora(), r.retractado as i64, serde_json::to_string(&r.avisos).unwrap_or_default(), id],
    )?;
    crate::pendientes::anotar_diferencias(con, id, &r.diferencias, r.oficial.as_ref())
}

async fn verificar_documento(State(app): St, Ruta(id): Ruta<i64>) -> J {
    let d = app.bd(move |c| crate::biblioteca::obtener(c, id)).await?;
    super::obras::no_es_propio(&d)?;
    let mio = crate::biblioteca::a_referencia(&d);
    let r = if !d.doi.trim().is_empty() {
        verificar::verificar(&app.fuentes, &app.cred(), &[verificar::Entrada { doi: d.doi.clone(), referencia: Some(mio) }], &|_, _| {}).await.remove(0)
    } else if !d.otro_id.is_empty() {
        verificar::por_otro(&app.fuentes, &app.cred(), &mio).await
    } else {
        return Err(malo("Este documento no tiene DOI ni otro identificador."));
    };
    let r2 = r.clone();
    app.bd(move |c| Ok(guardar_resultado(c, id, &r2)?)).await?;
    Ok(Json(json!({"resultado": r})))
}

async fn verificar_biblioteca(State(app): St) -> J {
    let docs: Vec<(i64, Referencia)> = app
        .bd(|c| {
            let todos: Vec<_> = crate::biblioteca::listar(c, &crate::biblioteca::Filtro::default())?.into_iter().filter(|d| !d.propio).collect();
            // primero las que tienen DOI, que se piden juntas; una dirección web no se puede comprobar sola
            let (con, sin): (Vec<_>, Vec<_>) = todos.iter().filter(|d| !d.doi.trim().is_empty() || (!d.otro_id.is_empty() && !d.otro_id.starts_with("url:"))).partition(|d| !d.doi.trim().is_empty());
            Ok(con.into_iter().chain(sin).map(|d| (d.id, crate::biblioteca::a_referencia(d))).collect())
        })
        .await?;
    if docs.is_empty() {
        return Err(malo("No hay documentos con DOI ni otro identificador que se pueda comprobar."));
    }
    let t = app.tareas.nueva(format!("Comprobar los identificadores de la biblioteca ({})", docs.len()));
    let (app2, t2) = (app.clone(), t.clone());
    tokio::spawn(async move {
        let (total, cred) = (docs.len(), app2.cred());
        let entradas: Vec<verificar::Entrada> = docs.iter().filter(|x| !x.1.doi.is_empty()).map(|(_, r)| verificar::Entrada { doi: r.doi.clone(), referencia: Some(r.clone()) }).collect();
        let mut r = if entradas.is_empty() { vec![] } else { verificar::verificar(&app2.fuentes, &cred, &entradas, &|h, _| t2.avanzar(h, total, format!("{h} de {total}"))).await };
        for (_, x) in &docs[r.len()..] {
            if t2.cancelada() {
                break;
            }
            t2.avanzar(r.len(), total, crate::identificar::nombre(&x.otro_id));
            r.push(verificar::por_otro(&app2.fuentes, &cred, x).await);
        }
        let pares: Vec<(i64, verificar::ResultadoDoi)> = docs.iter().map(|d| d.0).zip(r.iter().cloned()).collect();
        let guardado = app2
            .bd(move |c| {
                for (id, x) in &pares {
                    guardar_resultado(c, *id, x)?;
                }
                Ok(())
            })
            .await;
        match guardado {
            Ok(()) => {
                let res = resumen_estados(&r);
                t2.terminar(json!({"resumen": res, "resultados": r}), format!("{} comprobados", r.len()))
            }
            Err(e) => t2.fallar(e.1),
        }
    });
    Ok(Json(json!({"tarea": t.id})))
}

/// Direcciones de PDF de acceso abierto que se conocen de un documento con DOI y de qué base viene cada una (no descarga
/// nada: sirve para ver la cobertura de cada fuente).
async fn pdfs_candidatos(State(app): St, Ruta(id): Ruta<i64>) -> J {
    let d = app.bd(move |c| crate::biblioteca::obtener(c, id)).await?;
    super::obras::no_es_propio(&d)?;
    if d.doi.trim().is_empty() {
        return Err(malo("Este documento no tiene DOI."));
    }
    let v = literatura::pdfs_abiertos(&app.fuentes, &app.cred(), &d.doi).await.map_err(externo)?;
    Ok(Json(json!({"doi": d.doi, "candidatos": v.iter().map(|(u, o)| json!({"url": u, "origen": o})).collect::<Vec<_>>()})))
}
