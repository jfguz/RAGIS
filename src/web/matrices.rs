//! Matrices de evidencia: crearlas, rellenarlas (en una tarea que se puede parar), corregir celdas, sintetizar y exportar.
use super::{descarga, J, St};
use crate::estado::App;
use super::revisiones::{nombre, Sesion};
use crate::matriz::{self, segunda, tablas::*, Celda, Columna};
use crate::util::{externo, malo, no_existe, Res};
use axum::{
    extract::{Path as Ruta, Query, State},
    response::Response,
    routing::{get, post, put},
    Json, Router,
};
use rusqlite::params;
use serde::Deserialize;
use serde_json::json;
use std::sync::Arc;

pub fn rutas() -> Router<Arc<App>> {
    Router::new()
        .route("/api/matrices", get(listar).post(crear))
        .route("/api/matrices/columnas", get(columnas_de_serie))
        .route("/api/matrices/{id}/contradicciones", get(contradicciones).post(buscar_contradicciones))
        .route("/api/contradicciones/{id}", put(decidir_contradiccion))
        .route("/api/matrices/{id}", get(ver).put(editar).delete(borrar))
        .route("/api/matrices/{id}/documentos", post(poner_documentos).delete(quitar_documentos))
        .route("/api/matrices/{id}/rellenar", post(rellenar))
        .route("/api/matrices/{id}/celda", put(corregir).delete(vaciar))
        .route("/api/matrices/{id}/sintesis", post(sintesis))
        .route("/api/matrices/{id}/exportar", get(exportar))
        .merge(super::extraccion::rutas())
}

async fn listar(State(app): St) -> J {
    let m = app.bd(|c| Ok(matriz::listar(c)?)).await?;
    Ok(Json(json!({"matrices": m})))
}

async fn columnas_de_serie() -> J {
    Ok(Json(json!({"columnas": matriz::columnas_de_serie(), "plantillas": matriz::plantillas()})))
}

#[derive(Deserialize)]
struct Nueva {
    nombre: String,
    columnas: Vec<Columna>,
    #[serde(default)]
    documentos: Vec<i64>,
    #[serde(default)]
    revision: Option<i64>,
}

async fn crear(State(app): St, Json(n): Json<Nueva>) -> J {
    let columnas = matriz::limpiar_columnas(n.columnas)?;
    let v = app
        .bd(move |c| {
            let id = matriz::crear(c, &n.nombre, &columnas, &n.documentos, n.revision)?;
            matriz::completa(c, id)
        })
        .await?;
    Ok(Json(v))
}

pub(super) async fn ver(State(app): St, Ruta(id): Ruta<i64>) -> J {
    Ok(Json(app.bd(move |c| matriz::completa(c, id)).await?))
}

#[derive(Deserialize)]
struct Edicion {
    nombre: Option<String>,
    columnas: Option<Vec<Columna>>,
}

async fn editar(State(app): St, sesion: Sesion, Ruta(id): Ruta<i64>, Json(e): Json<Edicion>) -> J {
    let columnas = e.columnas.map(matriz::limpiar_columnas).transpose()?;
    let v = app
        .bd(move |c| {
            let antes = matriz::columnas(c, id)?;
            let tx = c.transaction()?;
            if let Some(n) = e.nombre.as_deref().map(str::trim).filter(|n| !n.is_empty()) {
                tx.execute("UPDATE matrices SET nombre=? WHERE id=?", params![n, id])?;
            }
            if let Some(cols) = columnas {
                tx.execute("UPDATE matrices SET columnas=? WHERE id=?", params![serde_json::to_string(&cols).unwrap_or_default(), id])?;
                for a in antes {
                    // si la columna se quitó, o ahora pregunta otra cosa, lo que había deja de valer
                    if cols.iter().all(|n| n.id != a.id || n.pregunta != a.pregunta) {
                        tx.execute("DELETE FROM celdas WHERE matriz_id=? AND columna=?", params![id, a.id])?;
                        segunda::olvidar(&tx, id, None, Some(&a.id))?;
                    }
                }
            }
            tx.commit()?;
            segunda::como_la_ve(c, id, nombre(&sesion).as_deref())
        })
        .await?;
    Ok(Json(v))
}

async fn borrar(State(app): St, Ruta(id): Ruta<i64>) -> J {
    let n = app.bd(move |c| Ok(c.execute("DELETE FROM matrices WHERE id=?", [id])?)).await?;
    if n == 0 {
        return Err(no_existe("No existe esa matriz."));
    }
    Ok(Json(json!({"ok": true})))
}

#[derive(Deserialize)]
struct Documentos {
    documentos: Vec<i64>,
}

async fn poner_documentos(State(app): St, sesion: Sesion, Ruta(id): Ruta<i64>, Json(d): Json<Documentos>) -> J {
    let v = app
        .bd(move |c| {
            matriz::columnas(c, id)?;
            let n = matriz::poner_documentos(c, id, &d.documentos)?;
            Ok(json!({"anadidos": n, "matriz": segunda::como_la_ve(c, id, nombre(&sesion).as_deref())?}))
        })
        .await?;
    Ok(Json(v))
}

async fn quitar_documentos(State(app): St, sesion: Sesion, Ruta(id): Ruta<i64>, Json(d): Json<Documentos>) -> J {
    let v = app
        .bd(move |c| {
            let tx = c.transaction()?;
            for doc in &d.documentos {
                tx.execute("DELETE FROM celdas WHERE matriz_id=? AND doc_id=?", params![id, doc])?;
                tx.execute("DELETE FROM matriz_documentos WHERE matriz_id=? AND doc_id=?", params![id, doc])?;
                segunda::olvidar(&tx, id, Some(*doc), None)?;
            }
            tx.commit()?;
            segunda::como_la_ve(c, id, nombre(&sesion).as_deref())
        })
        .await?;
    Ok(Json(v))
}

#[derive(Deserialize, Default)]
struct Rellenar {
    /// Solo este documento; si no, todos los que tengan celdas sin hacer.
    #[serde(default)]
    documento: Option<i64>,
}

async fn rellenar(State(app): St, Ruta(id): Ruta<i64>, Json(r): Json<Rellenar>) -> J {
    let nombre: String = app
        .bd(move |c| {
            matriz::columnas(c, id)?;
            Ok(c.query_row("SELECT nombre FROM matrices WHERE id=?", [id], |r| r.get(0))?)
        })
        .await?;
    if !app.rellenando.lock().unwrap_or_else(|e| e.into_inner()).insert(id) {
        return Err(malo("Esta matriz ya se está rellenando."));
    }
    let tarea = app.tareas.nueva(format!("Rellenar la matriz «{nombre}»"));
    let (app2, t) = (app.clone(), tarea.clone());
    tokio::spawn(tarea.clone().con_fases(crate::tareas::EXTRAER, async move {
        let r = matriz::completar(&app2, id, r.documento, || t.cancelada(), |h, n, d| t.avanzar(h, n, format!("{h} de {n} celdas · {d}"))).await;
        app2.rellenando.lock().unwrap_or_else(|e| e.into_inner()).remove(&id);
        match r {
            Ok(n) => t.terminar(json!({"matriz": id, "celdas": n}), if t.cancelada() { format!("En pausa: {n} celdas hechas") } else { format!("{n} celdas hechas") }),
            Err(e) => t.fallar(e),
        }
    }));
    Ok(Json(json!({"tarea": tarea.id})))
}

#[derive(Deserialize)]
struct Correccion {
    documento: i64,
    columna: String,
    #[serde(default)]
    valor: String,
    /// Dar por buena la celda tal como está.
    #[serde(default)]
    confirmar: bool,
    /// Volver a dejarla por revisar, con lo que decía entonces.
    #[serde(default)]
    deshacer: bool,
    /// De dónde sale: la frase del artículo y su página. Sin decirlas, un valor nuevo se queda sin ellas: las de antes eran de otro.
    #[serde(default)]
    cita: Option<String>,
    #[serde(default)]
    pagina: Option<i64>,
}

/// Lo que escribe la persona manda: queda como «corregida» y rellenar no lo vuelve a tocar.
async fn corregir(State(app): St, sesion: Sesion, Ruta(id): Ruta<i64>, Json(k): Json<Correccion>) -> J {
    if k.pagina.is_some_and(|p| p < 1) {
        return Err(malo("La página tiene que ser un número mayor que cero."));
    }
    let v = app
        .bd(move |c| {
            let quien = nombre(&sesion);
            segunda::puede_tocar(c, id, k.documento, &k.columna, quien.as_deref())?;
            if !matriz::columnas(c, id)?.iter().any(|x| x.id == k.columna) {
                return Err(no_existe("No existe esa columna."));
            }
            if k.deshacer {
                return Ok(json!({"celda": crate::decisiones::deshacer_celda(c, id, k.documento, &k.columna)?}));
            }
            let m = matriz::completa(c, id)?;
            let fila = m["filas"].as_array().and_then(|f| f.iter().find(|f| f["id"] == k.documento)).ok_or_else(|| no_existe("Ese documento no está en la matriz."))?;
            let hay = &fila["celdas"][&k.columna];
            let valor = if k.confirmar { hay["valor"].as_str().unwrap_or("").to_string() } else { k.valor.trim().to_string() };
            let (cita, pagina) = match k.cita {
                Some(cita) if !k.confirmar => (cita.trim().to_string(), k.pagina),
                _ if hay["valor"] == json!(valor) => (hay["cita"].as_str().unwrap_or("").to_string(), k.pagina.or(hay["pagina"].as_i64())),
                _ => (String::new(), k.pagina),
            };
            let nueva = Celda { valor, cita, pagina, estado: "corregida".into() };
            let tx = c.transaction()?;
            if quien.is_some() {
                segunda::conservar(&tx, id, k.documento, &k.columna)?;
            }
            let quien = quien.unwrap_or_default();
            matriz::corregir(&tx, id, k.documento, &k.columna, hay, &nueva, &quien)?;
            segunda::firmar(&tx, id, k.documento, &k.columna, &quien)?;
            tx.commit()?;
            Ok(json!({"celda": nueva}))
        })
        .await?;
    Ok(Json(v))
}

/// Vacía una celda para que se vuelva a extraer.
async fn vaciar(State(app): St, sesion: Sesion, Ruta(id): Ruta<i64>, Json(k): Json<Correccion>) -> J {
    app.bd(move |c| {
        let quien = nombre(&sesion);
        segunda::puede_tocar(c, id, k.documento, &k.columna, quien.as_deref())?;
        if quien.is_some() {
            segunda::conservar(c, id, k.documento, &k.columna)?;
        }
        Ok(c.execute("DELETE FROM celdas WHERE matriz_id=? AND doc_id=? AND columna=?", params![id, k.documento, k.columna])?)
    })
    .await?;
    Ok(Json(json!({"ok": true})))
}

#[derive(Deserialize, Default)]
struct Filas {
    #[serde(default)]
    documentos: Vec<i64>,
    #[serde(default)]
    idioma: String,
}

#[derive(Deserialize)]
struct QueColumna {
    #[serde(default)]
    columna: String,
}

async fn contradicciones(State(app): St, Ruta(id): Ruta<i64>) -> J {
    Ok(Json(json!({"contradicciones": app.bd(move |c| matriz::contradicciones::listar(c, id)).await?})))
}

async fn buscar_contradicciones(State(app): St, sesion: Sesion, Ruta(id): Ruta<i64>, Json(q): Json<QueColumna>) -> J {
    let columna = if q.columna.is_empty() { "resultado".to_string() } else { q.columna };
    let nombre = app
        .bd(move |c| {
            segunda::exige(c, id, nombre(&sesion).as_deref())?;
            Ok(matriz::completa(c, id)?["nombre"].as_str().unwrap_or("").to_string())
        })
        .await?;
    let tarea = app.tareas.nueva(format!("Contradicciones de «{nombre}»"));
    let (app2, t) = (app.clone(), tarea.clone());
    tokio::spawn(async move {
        match matriz::contradicciones::buscar(&app2, id, columna, || t.cancelada(), |h, n, x| t.avanzar(h, n, format!("{h} de {n} parejas · {x} propuestas"))).await {
            Ok((parejas, n)) => t.terminar(json!({"matriz": id, "parejas": parejas, "propuestas": n}), format!("{parejas} parejas comparadas, {n} propuestas")),
            Err(e) => t.fallar(e),
        }
    });
    Ok(Json(json!({"tarea": tarea.id})))
}

#[derive(Deserialize)]
struct Decide {
    estado: String,
    #[serde(default)]
    nota: Option<String>,
}

async fn decidir_contradiccion(State(app): St, Ruta(id): Ruta<i64>, Json(d): Json<Decide>) -> J {
    app.bd(move |c| matriz::contradicciones::decidir(c, id, &d.estado, d.nota.as_deref())).await?;
    Ok(Json(json!({"ok": true})))
}

async fn sintesis(State(app): St, sesion: Sesion, Ruta(id): Ruta<i64>, Json(f): Json<Filas>) -> J {
    app.bd(move |c| segunda::exige(c, id, nombre(&sesion).as_deref())).await?;
    Ok(Json(matriz::sintesis(&app, id, &f.documentos, if f.idioma == "en" { "en" } else { "es" }).await.map_err(externo)?))
}

#[derive(Deserialize)]
struct Formato {
    #[serde(default)]
    formato: String,
    #[serde(default)]
    idioma: String,
}

async fn exportar(State(app): St, sesion: Sesion, Ruta(id): Ruta<i64>, Query(f): Query<Formato>) -> Res<Response> {
    let (m, dos) = app
        .bd(move |c| {
            segunda::exige(c, id, nombre(&sesion).as_deref())?;
            Ok((matriz::completa(c, id)?, segunda::todas(c, id)?))
        })
        .await?;
    let nombre = m["nombre"].as_str().unwrap_or("matriz").to_string();
    let en = f.idioma == "en";
    Ok(match f.formato.as_str() {
        "docx" | "odt" => super::citas::documento(&app, super::citas::Papel { nombre: &nombre, titulo: &nombre, apaisado: true, en }, &documento(&m, en), &f.formato).await?,
        "xlsx" => descarga(&format!("{nombre}.xlsx"), "application/vnd.openxmlformats-officedocument.spreadsheetml.sheet", {
            let v: Vec<_> = hojas(&m, en).into_iter().chain(segunda::salida::hojas(&dos, en)).collect();
            crate::xlsx::libro(&nombre, &v).map_err(malo)?
        }),
        "" | "csv" => descarga(&format!("{nombre}.csv"), "text/csv; charset=utf-8", format!("\u{feff}{}", tabla_csv(&m, en))),
        "md" => descarga(&format!("{nombre}.md"), "text/markdown; charset=utf-8", tabla_md(&m, en)),
        "metafor" => descarga(&format!("{nombre}-metafor.csv"), "text/csv; charset=utf-8", format!("\u{feff}{}", tabla_metafor(&m))),
        "r" => descarga(&format!("{nombre}.R"), "text/plain; charset=utf-8", guion(&nombre, en)),
        _ => return Err(malo("Formatos: xlsx, docx, odt, csv, md, metafor o r.")),
    })
}
