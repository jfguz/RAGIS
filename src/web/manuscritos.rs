//! Verificar un manuscrito: subirlo, ver el informe y descargarlo (HTML o CSV). Los informes se guardan en
//! `datos/manuscritos`; del manuscrito en sí no se guarda copia.
use super::informe_manuscrito::{en_csv, en_html};
use super::citas::{documento, Papel};
use super::{descarga, J, St, SUBIDA};
use crate::estado::App;
use crate::manuscrito;
use crate::util::{externo, malo, no_existe, Res};
use axum::{
    extract::{DefaultBodyLimit, Multipart, Path as Ruta, Query, State},
    response::Response,
    routing::{get, post},
    Json, Router,
};
use serde::Deserialize;
use serde_json::{json, Value};
use std::path::PathBuf;
use std::sync::Arc;

pub fn rutas() -> Router<Arc<App>> {
    Router::new()
        .route("/api/manuscritos", get(listar).merge(post(comprobar).layer(DefaultBodyLimit::max(SUBIDA))))
        .route("/api/manuscritos/{id}", get(ver).delete(borrar))
        .route("/api/manuscritos/{id}/informe", get(informe))
}

fn carpeta(app: &App) -> PathBuf {
    app.datos.join("manuscritos")
}

fn leer(app: &App, id: i64) -> Res<Value> {
    let t = std::fs::read_to_string(carpeta(app).join(format!("{id}.json"))).map_err(|_| no_existe("No existe ese informe."))?;
    let mut v: Value = serde_json::from_str(&t).map_err(|e| externo(format!("Informe dañado: {e}")))?;
    v["id"] = json!(id);
    Ok(v)
}

async fn listar(State(app): St) -> J {
    let mut v: Vec<Value> = std::fs::read_dir(carpeta(&app))
        .into_iter()
        .flatten()
        .flatten()
        .filter_map(|e| e.path().file_stem()?.to_str()?.parse::<i64>().ok())
        .filter_map(|id| leer(&app, id).ok())
        .map(|v| json!({"id": v["id"], "archivo": v["archivo"], "fecha": v["fecha"], "resumen": v["resumen"]}))
        .collect();
    v.sort_by_key(|x| std::cmp::Reverse(x["id"].as_i64()));
    Ok(Json(json!({"informes": v})))
}

async fn comprobar(State(app): St, mut m: Multipart) -> J {
    let (mut archivo, mut bib, mut ademas) = (None, None, manuscrito::Ademas { internet: true, biblioteca: false });
    while let Some(c) = m.next_field().await.map_err(super::mal_subido)? {
        let campo = c.name().unwrap_or("").to_string();
        let nombre = c.file_name().unwrap_or("").to_string();
        let b = c.bytes().await.map_err(super::mal_subido)?;
        if campo == "internet" {
            ademas.internet = b.as_ref() != b"0";
        } else if campo == "biblioteca" {
            ademas.biblioteca = b.as_ref() == b"1";
        } else if nombre.to_lowercase().ends_with(".bib") {
            bib = Some(crate::texto::codificacion::de_bytes(&b));
        } else if !nombre.is_empty() {
            archivo = Some((nombre, b));
        }
    }
    let (nombre, bytes) = archivo.ok_or_else(|| malo("Elige el manuscrito (.docx, .odt, .md, .qmd, .tex, .txt o .pdf)."))?;
    if !manuscrito::admitido(&nombre) {
        return Err(malo("Formatos admitidos: .docx, .odt, .md, .qmd, .tex, .txt y .pdf, y el .bib que lo acompañe."));
    }
    let n2 = nombre.clone();
    let leido = tokio::task::spawn_blocking(move || manuscrito::leer(&n2, &bytes, bib.as_deref())).await.map_err(|e| externo(e.to_string()))?.map_err(malo)?;
    let tarea = app.tareas.nueva(format!("Verificar «{nombre}»"));
    let (app2, t) = (app.clone(), tarea.clone());
    tokio::spawn(async move {
        match manuscrito::comprobar(&app2, &nombre, leido, ademas, || t.cancelada(), |h, n, m| t.avanzar(h, n, m)).await {
            Ok(v) => {
                let dir = carpeta(&app2);
                let mut id = v["fecha"].as_i64().unwrap_or(0);
                while dir.join(format!("{id}.json")).exists() {
                    id += 1;
                }
                let r = std::fs::create_dir_all(&dir).and_then(|_| std::fs::write(dir.join(format!("{id}.json")), v.to_string()));
                match r {
                    Ok(()) => t.terminar(json!({"informe": id}), format!("{} citas comprobadas", v["resumen"]["citas"])),
                    Err(e) => t.fallar(format!("No se pudo guardar el informe: {e}")),
                }
            }
            Err(e) => t.fallar(e),
        }
    });
    Ok(Json(json!({"tarea": tarea.id})))
}

pub(super) async fn ver(State(app): St, Ruta(id): Ruta<i64>) -> J {
    Ok(Json(leer(&app, id)?))
}

async fn borrar(State(app): St, Ruta(id): Ruta<i64>) -> J {
    std::fs::remove_file(carpeta(&app).join(format!("{id}.json"))).map_err(|_| no_existe("No existe ese informe."))?;
    Ok(Json(json!({"ok": true})))
}

#[derive(Deserialize)]
struct Formato {
    #[serde(default)]
    formato: String,
    #[serde(default)]
    idioma: String,
}

async fn informe(State(app): St, Ruta(id): Ruta<i64>, Query(f): Query<Formato>) -> Res<Response> {
    let v = leer(&app, id)?;
    let base = v["archivo"].as_str().unwrap_or("manuscrito").rsplit_once('.').map(|x| x.0).unwrap_or("manuscrito").to_string();
    if let Some(tipo) = f.formato.strip_prefix("cuaderno-") {
        // por si después se corrigió la ficha de alguna obra, los datos se leen ahora
        let docs = app.bd(|c| Ok(crate::biblioteca::listar(c, &Default::default())?)).await?;
        let en = f.idioma == "en";
        let papel = Papel { nombre: &format!("cuaderno-de-evidencia-{base}"), titulo: "Cuaderno de evidencia", apaisado: true, en };
        return documento(&app, papel, &manuscrito::cuaderno(&v, &docs, en), tipo).await;
    }
    let en = f.idioma == "en";
    let nombre = format!("{}-{base}", if en { "check" } else { "verificacion" });
    Ok(match f.formato.as_str() {
        "csv" => descarga(&format!("{nombre}.csv"), "text/csv; charset=utf-8", format!("\u{feff}{}", en_csv(&v, en))),
        _ => descarga(&format!("{nombre}.html"), "text/html; charset=utf-8", en_html(&v, en)),
    })
}
