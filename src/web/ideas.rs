//! Ideas de cada artículo y notas para Obsidian.
use super::{descarga, J, St};
use crate::estado::App;
use crate::ideas::{self, Idea};
use crate::obsidian;
use crate::util::{ahora, fecha, malo, ruta_escrita, Res};
use axum::{
    extract::{Path as Ruta, Query, State},
    response::Response,
    routing::{get, post, put},
    Json, Router,
};
use serde::Deserialize;
use serde_json::{json, Value};
use std::sync::Arc;

pub fn rutas() -> Router<Arc<App>> {
    Router::new()
        .route("/api/ideas", get(listar).post(anadir))
        .route("/api/ideas/sacar", post(sacar))
        .route("/api/ideas/exportar", get(exportar))
        .route("/api/ideas/{id}", put(editar))
        .route("/api/obsidian", get(en_zip).post(en_carpeta))
}

#[derive(Deserialize, Default)]
#[serde(default)]
struct Consulta {
    doc: Option<i64>,
    q: String,
    tipo: String,
    estado: String,
    descartadas: bool,
}

async fn elegidas(app: &Arc<App>, f: &Consulta) -> Res<Vec<Idea>> {
    let v = if f.q.trim().is_empty() {
        let (d, x) = (f.doc, f.descartadas || f.estado == "descartada");
        app.bd(move |c| Ok(ideas::listar(c, d, x)?)).await?
    } else {
        ideas::buscar(app, f.q.trim(), 60).await?
    };
    // sin revisar: lo que propuso la IA y nadie ha aceptado ni descartado
    let vale = |e: &str| match f.estado.as_str() {
        "" => true,
        "sin_revisar" => ["propuesta", "revisar"].contains(&e),
        x => x == e,
    };
    Ok(v.into_iter().filter(|i| (f.tipo.is_empty() || i.tipo == f.tipo) && f.doc.is_none_or(|d| i.doc_id == d) && vale(&i.estado)).collect())
}

async fn listar(State(app): St, Query(f): Query<Consulta>) -> J {
    let v = elegidas(&app, &f).await?;
    let r = app.bd(|c| Ok(ideas::resumen(c)?)).await?;
    Ok(Json(json!({"total": v.len(), "ideas": v.iter().take(400).collect::<Vec<_>>(), "resumen": r})))
}

async fn exportar(State(app): St, Query(f): Query<Consulta>) -> Res<Response> {
    let v = elegidas(&app, &f).await?;
    let mut t = String::from("\u{feff}fuente,titulo,doi,tipo,idea,cita,pagina,estado,modelo\n");
    for i in &v {
        let pagina = i.pagina.map(|p| p.to_string()).unwrap_or_default();
        t.push_str(crate::formatos::csv(&[&i.fuente, &i.titulo, &i.doi, &i.tipo, &i.idea, &i.cita, &pagina, &i.estado, &i.modelo].map(|x| x.to_string())).trim_end());
        t.push('\n');
    }
    Ok(descarga("ideas.csv", "text/csv; charset=utf-8", t))
}

#[derive(Deserialize)]
struct Nueva {
    doc: i64,
    tipo: String,
    idea: String,
    cita: String,
}

async fn anadir(State(app): St, Json(n): Json<Nueva>) -> J {
    Ok(Json(json!({"id": app.bd(move |c| ideas::anadir(c, n.doc, &n.tipo, &n.idea, &n.cita)).await?})))
}

async fn editar(State(app): St, Ruta(id): Ruta<i64>, Json(b): Json<Value>) -> J {
    Ok(Json(json!({"idea": app.bd(move |c| ideas::editar(c, id, &b)).await?})))
}

#[derive(Deserialize, Default)]
#[serde(default)]
struct Sacar {
    /// Vacío: todos los artículos con texto que aún no tienen ideas.
    docs: Vec<i64>,
    idioma: String,
}

async fn sacar(State(app): St, Json(b): Json<Sacar>) -> J {
    let docs: Vec<(i64, String)> = app
        .bd(move |c| {
            let v = c.prepare("SELECT id, titulo FROM documentos d WHERE tipo='texto' AND propio=0 AND (?1 OR NOT EXISTS (SELECT 1 FROM ideas i WHERE i.doc_id=d.id)) ORDER BY id")?.query_map([!b.docs.is_empty()], |r| Ok((r.get(0)?, r.get(1)?)))?.collect::<Result<Vec<(i64, String)>, _>>()?;
            Ok(v.into_iter().filter(|x| b.docs.is_empty() || b.docs.contains(&x.0)).collect())
        })
        .await?;
    if docs.is_empty() {
        return Err(malo("No hay artículos con texto a los que les falten las ideas."));
    }
    let ingles = b.idioma == "en";
    let n = docs.len();
    let tarea = app.tareas.nueva(if n == 1 { "Sacar las ideas de un artículo".into() } else { format!("Sacar las ideas de {n} artículos") });
    let (app2, t) = (app.clone(), tarea.clone());
    tokio::spawn(tarea.clone().con_fases(crate::tareas::IDEAS, async move {
        let (mut hechos, mut total) = (0, 0);
        for (k, (id, titulo)) in docs.iter().enumerate() {
            if t.cancelada() {
                break;
            }
            let corto: String = titulo.chars().take(60).collect();
            let avanzar = |h: usize, de: usize| t.avanzar(k * 100 + h * 100 / de.max(1), n * 100, format!("{} de {n}: {corto}", k + 1));
            match ideas::sacar(&app2, *id, ingles, &|| t.cancelada(), &avanzar).await {
                Ok(x) => {
                    crate::usos::anotar(&app2, "Sacar las ideas de cada artículo con su frase", &corto).await;
                    (hechos, total) = (hechos + 1, total + x);
                }
                Err(e) if n == 1 => return t.fallar(e),
                Err(e) => crate::util::log("AVISO", &format!("Ideas de «{corto}»: {e}")),
            }
        }
        t.terminar(json!({"documentos": hechos, "ideas": total}), format!("{total} ideas de {hechos} artículos"));
    }));
    Ok(Json(json!({"tarea": tarea.id})))
}

// ---------------------------------------------------------------- Obsidian

#[derive(Deserialize, Default)]
#[serde(default)]
struct Destino {
    idioma: String,
    carpeta: String,
}

async fn las_notas(app: &Arc<App>, ingles: bool) -> Res<Vec<obsidian::Nota>> {
    let cfg = app.cfg();
    let (m, enlace) = (cfg.clave_vectores(), format!("http://127.0.0.1:{}", cfg.puerto));
    app.bd(move |c| obsidian::notas(c, &m, &enlace, ingles)).await
}

async fn en_zip(State(app): St, Query(d): Query<Destino>) -> Res<Response> {
    let z = obsidian::a_zip(&las_notas(&app, d.idioma == "en").await?).map_err(malo)?;
    Ok(descarga("ragis-obsidian.zip", "application/zip", z))
}

/// Crea o renueva las notas en la carpeta de Obsidian, y la recuerda para la próxima vez.
async fn en_carpeta(State(app): St, Json(d): Json<Destino>) -> J {
    let mut cfg = app.cfg();
    let carpeta = if d.carpeta.trim().is_empty() { cfg.obsidian_carpeta.clone() } else { ruta_escrita(&d.carpeta).to_string_lossy().into_owned() };
    if carpeta.is_empty() {
        return Err(malo("Escribe la carpeta de tu Obsidian."));
    }
    let v = las_notas(&app, d.idioma == "en").await?;
    let ruta = std::path::PathBuf::from(&carpeta);
    let boveda = ruta.join(".obsidian").is_dir();
    let inf = tokio::task::spawn_blocking(move || obsidian::a_carpeta(&ruta, &v, &fecha(ahora())[..10])).await.map_err(|e| malo(e.to_string()))??;
    if cfg.obsidian_carpeta != carpeta {
        cfg.obsidian_carpeta = carpeta.clone();
        app.guardar_cfg(cfg)?;
    }
    Ok(Json(json!({"informe": inf, "carpeta": carpeta, "es_de_obsidian": boveda})))
}
