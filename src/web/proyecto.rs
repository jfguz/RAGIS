//! El proyecto y su declaración de datos, el modelo que responde, el libro de la IA y el archivo de auditoría.
use super::{descarga, St, J};
use crate::config::destino_aceptable;
use crate::equipos::{participantes, personas::Quien, puerta};
use crate::estado::App;
use crate::ia::proveedores;
use crate::ia::registro::{self, con_textos, fila, COLUMNAS};
use crate::proyecto::{self, Proyecto};
use crate::util::{ahora, fecha, malo, no_existe, Fallo, Res};
use crate::auditoria;
use axum::{
    body::{to_bytes, Body},
    extract::{MatchedPath, Path as Ruta, Query, Request, State},
    http::{header, StatusCode},
    middleware::Next,
    response::Response,
    routing::{delete, get, post},
    Json, Router,
};
use rusqlite::{params, Connection, OptionalExtension};
use serde::Deserialize;
use serde_json::{json, Value};
use std::sync::Arc;

pub fn rutas() -> Router<Arc<App>> {
    Router::new()
        .route("/api/proyecto", get(ver).put(cambiar))
        .route("/api/ia", get(ver_ia).put(cambiar_ia))
        .route("/api/ia/modelos", get(modelos))
        .route("/api/ia/aceptar", post(aceptar).delete(retirar))
        .route("/api/ia/probar", post(probar))
        .route("/api/ia/llamadas", get(llamadas))
        .route("/api/ia/llamadas/exportar", get(exportar_llamadas))
        .route("/api/ia/llamadas/{id}", get(una_llamada))
        .route("/api/ia/textos", delete(borrar_textos))
        .route("/api/auditoria", get(ver_auditoria))
        .route("/api/auditoria/exportar", get(exportar_auditoria))
}

/// Anota en el archivo de auditoría cada cambio que salió bien.
pub async fn auditar(State(app): St, req: Request, next: Next) -> Response {
    let nombre = req.extensions().get::<MatchedPath>().and_then(|m| auditoria::accion(req.method().as_str(), m.as_str()));
    let Some((accion, con_detalle)) = nombre else { return next.run(req).await };
    // lo que no se puede anotar no se hace: con el disco lleno, primero entra lo que estaba en espera
    if app.bd(|c| Ok(auditoria::al_dia(c))).await.is_ok_and(|n| n > 0) {
        return axum::response::IntoResponse::into_response(crate::util::Fallo(axum::http::StatusCode::INSUFFICIENT_STORAGE, crate::util::SIN_SITIO.into()));
    }
    let ruta = req.uri().path_and_query().map(|p| p.to_string()).unwrap_or_default();
    let cabe = {
        let cabecera = |n: header::HeaderName| req.headers().get(n).and_then(|v| v.to_str().ok()).unwrap_or("");
        cabecera(header::CONTENT_TYPE).starts_with("application/json") && cabecera(header::CONTENT_LENGTH).parse::<usize>().is_ok_and(|n| n <= 1 << 20)
    };
    let (req, detalle) = if con_detalle && cabe {
        let (partes, cuerpo) = req.into_parts();
        let b = to_bytes(cuerpo, 1 << 20).await.unwrap_or_default();
        let mut d = auditoria::detalle(&b);
        if !d.is_empty() {
            // de lo que dijo un participante, qué se hizo y sobre qué, pero no sus palabras. Se mira antes: después puede no estar
            let valor = serde_json::from_slice(&b).ok();
            let suyo = match puerta::pedido(&partes).await {
                Ok((camino, consulta)) => app.bd(move |c| Ok(participantes::los_nombra(c, &camino, &consulta, valor.as_ref())?)).await.unwrap_or(true),
                Err(_) => true,
            };
            if suyo {
                d = auditoria::detalle(auditoria::sin_palabras(&String::from_utf8_lossy(&b)).as_bytes());
            }
        }
        (Request::from_parts(partes, Body::from(b)), d)
    } else {
        (req, String::new())
    };
    let persona = req.extensions().get::<Quien>().map(|q| q.persona.nombre.clone()).unwrap_or_default();
    let r = next.run(req).await;
    if r.status().as_u16() < 400 {
        if let Err(e) = app.bd(move |c| Ok(auditoria::anotar(c, &persona, accion, &ruta, &detalle)?)).await {
            crate::util::log("AVISO", &format!("No se pudo anotar en la auditoría: {}", e.1));
        }
    }
    r
}

/// El modelo activo, dicho para la interfaz: quién es, si lo que se le envía sale del equipo y por qué no se puede usar.
pub(crate) fn activo(app: &App) -> Value {
    let c = app.cfg();
    let (d, modelo) = c.destino();
    let p = app.proyecto.read().map(|p| p.clone()).unwrap_or_default();
    json!({"id": d.id, "nombre": d.nombre(), "modelo": modelo, "url": d.url, "externo": d.externo, "veto": proyecto::veto(&p, &c, &d), "aceptado": c.ia_aceptados.get(&destino_aceptable(&d))})
}

async fn ver(State(app): St) -> J {
    let p = app.proyecto.read().map(|p| p.clone()).unwrap_or_default();
    let (l, a) = app.bd(|c| Ok((resumen(c)?, auditoria::comprobar(c)?))).await?;
    Ok(Json(json!({"proyecto": p, "guarda_textos": p.guarda_textos(), "tipos": proyecto::TIPOS, "datos": proyecto::DATOS, "ia": activo(&app), "llamadas": l, "auditoria": a})))
}

async fn cambiar(State(app): St, Json(p): Json<Proyecto>) -> J {
    let p = app.bd(move |c| proyecto::guardar(c, p)).await?;
    if let Ok(mut g) = app.proyecto.write() {
        *g = p.clone();
    }
    Ok(Json(json!({"proyecto": p, "guarda_textos": p.guarda_textos(), "ia": activo(&app)})))
}

// ------------------------------------------------------------------ modelos

async fn ver_ia(State(app): St) -> J {
    let c = app.cfg();
    let lista: Vec<Value> = proveedores::PROVEEDORES
        .iter()
        .map(|p| {
            let (d, modelo) = crate::config::Config { ia_proveedor: p.id.into(), ..c.clone() }.destino();
            json!({"id": p.id, "nombre": p.nombre, "local": p.local, "pide_clave": p.pide_clave, "url": d.url, "url_propia": p.url.is_empty() || p.local, "modelo": modelo, "externo": d.externo,
                   "clave": !d.clave.is_empty(), "condiciones": p.condiciones, "paginas": p.paginas, "aceptado": c.ia_aceptados.get(&destino_aceptable(&d))})
        })
        .collect();
    let (datos, externos) = app.proyecto.read().map(|p| (p.datos.clone(), p.datos != "identificables" || p.externos)).unwrap_or_default();
    Ok(Json(json!({"proveedores": lista, "leidas": proveedores::LEIDAS, "activo": activo(&app), "datos": datos, "permite_externos": externos})))
}

#[derive(Deserialize)]
struct CambioIa {
    proveedor: String,
    modelo: Option<String>,
    url: Option<String>,
    /// No llega: se conserva. Vacía: se borra.
    clave: Option<String>,
    /// Usarlo desde ahora.
    #[serde(default)]
    usar: bool,
}

async fn cambiar_ia(State(app): St, Json(x): Json<CambioIa>) -> J {
    let p = proveedores::de(&x.proveedor).ok_or_else(|| malo("Ese proveedor no está en la lista."))?;
    let mut c = app.cfg();
    if let Some(u) = x.url.map(|u| u.trim().trim_end_matches('/').to_string()) {
        let ahora = crate::config::Config { ia_proveedor: p.id.into(), ..c.clone() }.destino().0.url;
        if app.equipo && !u.is_empty() && u != ahora {
            return Err(Fallo(StatusCode::FORBIDDEN, "Las direcciones y las carpetas las decide quien administra el servidor.".into()));
        }
        let valida = reqwest::Url::parse(&u).is_ok_and(|v| matches!(v.scheme(), "http" | "https") && v.host_str().is_some() && v.username().is_empty());
        if !u.is_empty() && !valida {
            return Err(malo("La dirección debe empezar por http:// o https://"));
        }
        if p.id == "ollama" {
            if u.is_empty() {
                return Err(malo("Escribe la dirección de Ollama."));
            }
            c.ollama = u;
        } else if p.url.is_empty() || p.local {
            c.ia_direcciones.insert(p.id.into(), u);
        }
    }
    if let Some(m) = x.modelo.map(|m| m.trim().to_string()) {
        if p.id == "ollama" && !m.is_empty() {
            c.modelo_chat = m;
        } else {
            c.ia_modelos.insert(p.id.into(), m);
        }
    }
    if let Some(k) = x.clave.map(|k| k.trim().to_string()) {
        if k.is_empty() { c.ia_claves.remove(p.id) } else { c.ia_claves.insert(p.id.into(), k) };
    }
    // una clave no puede viajar sin cifrar por la red; se mira aquí porque la dirección y la clave pueden llegar por separado
    let u = crate::config::Config { ia_proveedor: p.id.into(), ..c.clone() }.destino().0.url;
    let sin_cifrar = reqwest::Url::parse(&u).is_ok_and(|v| v.scheme() == "http") && !proveedores::en_este_equipo(&u);
    if sin_cifrar && (p.pide_clave || c.ia_claves.contains_key(p.id)) {
        return Err(malo("Fuera de este equipo, la dirección tiene que ser https://: la clave y los textos viajarían a la vista."));
    }
    if x.usar {
        let (d, modelo) = crate::config::Config { ia_proveedor: p.id.into(), ..c.clone() }.destino();
        if modelo.is_empty() || d.url.is_empty() {
            return Err(malo("Falta elegir el modelo o escribir la dirección."));
        }
        c.ia_proveedor = p.id.into();
    }
    app.guardar_cfg(c)?;
    ver_ia(State(app)).await
}

#[derive(Deserialize, Default)]
#[serde(default)]
struct Cual {
    proveedor: String,
}

fn cliente_de(app: &App, id: &str) -> Res<crate::ia::Ia> {
    let c = crate::config::Config { ia_proveedor: proveedores::de(id).ok_or_else(|| malo("Ese proveedor no está en la lista."))?.id.into(), ..app.cfg() };
    if c.destino().0.url.is_empty() {
        return Err(malo("Escribe primero la dirección."));
    }
    Ok(app.ia_con(&c, "Probar la conexión con un modelo"))
}

/// Los modelos que ofrece. Solo viaja la clave, ningún texto.
async fn modelos(State(app): St, Query(q): Query<Cual>) -> J {
    let ia = cliente_de(&app, &q.proveedor)?;
    Ok(Json(json!({"modelos": ia.modelos_de_respuesta().await.map_err(malo)?})))
}

async fn aceptar(State(app): St, Json(q): Json<Cual>) -> J {
    let mut c = app.cfg();
    let d = crate::config::Config { ia_proveedor: q.proveedor.clone(), ..c.clone() }.destino().0;
    if d.id != q.proveedor || d.url.is_empty() {
        return Err(malo("Ese proveedor no está en la lista."));
    }
    if app.proyecto.read().map(|p| p.datos.is_empty()).unwrap_or(true) {
        return Err(malo("Antes declara qué datos maneja la investigación, en «Proyecto»."));
    }
    c.ia_aceptados.insert(destino_aceptable(&d), ahora());
    app.guardar_cfg(c)?;
    ver_ia(State(app)).await
}

async fn retirar(State(app): St, Json(q): Json<Cual>) -> J {
    let mut c = app.cfg();
    c.ia_aceptados.retain(|k, _| k.split(' ').next() != Some(q.proveedor.as_str()));
    app.guardar_cfg(c)?;
    ver_ia(State(app)).await
}

/// Una frase de prueba, sin nada de la biblioteca.
async fn probar(State(app): St, Json(q): Json<Cual>) -> J {
    let ia = cliente_de(&app, &q.proveedor)?;
    let t0 = std::time::Instant::now();
    let v = ia.json_con_forma("Contestas en JSON.", "Di la palabra «listo» en el campo «r».", 60, json!({"type": "object", "required": ["r"], "properties": {"r": {"type": "string"}}})).await.map_err(malo)?;
    Ok(Json(json!({"respuesta": v["r"], "segundos": (t0.elapsed().as_secs_f64() * 10.0).round() / 10.0, "modelo": ia.modelo_chat})))
}

// ------------------------------------------------------------------ el libro de la IA

fn resumen(con: &Connection) -> rusqlite::Result<Value> {
    con.query_row("SELECT count(*), coalesce(sum(externo),0), coalesce(sum(error<>''),0), min(fecha), max(fecha), coalesce(sum(tokens_entrada),0), coalesce(sum(tokens_salida),0), (SELECT count(*) FROM ia_textos), (SELECT coalesce(sum(length(datos)),0) FROM ia_textos) FROM ia_llamadas", [], |r| {
        Ok(json!({"total": r.get::<_, i64>(0)?, "externas": r.get::<_, i64>(1)?, "fallidas": r.get::<_, i64>(2)?, "desde": r.get::<_, Option<i64>>(3)?, "hasta": r.get::<_, Option<i64>>(4)?,
                  "tokens_entrada": r.get::<_, i64>(5)?, "tokens_salida": r.get::<_, i64>(6)?, "textos": r.get::<_, i64>(7)?, "bytes": r.get::<_, i64>(8)?}))
    })
}

#[derive(Deserialize, Default)]
#[serde(default)]
struct Filtro {
    q: String,
    antes: i64,
    formato: String,
    textos: Option<bool>,
}

async fn llamadas(State(app): St, Query(f): Query<Filtro>) -> J {
    let libro = app.libro.clone();
    let v = app
        .bd(move |c| {
            libro.al_dia();
            let q = format!("%{}%", f.q.trim().replace('%', ""));
            let mut st = c.prepare(&format!("SELECT {COLUMNAS} FROM ia_llamadas WHERE (tarea LIKE ?1 OR modelo LIKE ?1 OR error LIKE ?1) AND id < ?2 ORDER BY id DESC LIMIT 60"))?;
            let v: Vec<Value> = st.query_map(params![q, if f.antes > 0 { f.antes } else { i64::MAX }], fila)?.collect::<Result<_, _>>()?;
            Ok(json!({"llamadas": v, "resumen": resumen(c)?}))
        })
        .await?;
    Ok(Json(v))
}

async fn una_llamada(State(app): St, Ruta(id): Ruta<i64>) -> J {
    let v = app
        .bd(move |c| {
            let v = c.query_row(&format!("SELECT {COLUMNAS} FROM ia_llamadas WHERE id=?"), [id], fila).optional()?.ok_or_else(|| no_existe("Esa llamada no está en el registro."))?;
            Ok(con_textos(c, v)?)
        })
        .await?;
    Ok(Json(v))
}

/// El anexo de uso de IA. Con datos identificables, sin los textos, salvo que se pidan.
async fn exportar_llamadas(State(app): St, Query(f): Query<Filtro>) -> Res<Response> {
    let textos = f.textos.unwrap_or(app.proyecto.read().map(|p| p.datos != "identificables").unwrap_or(false));
    let libro = app.libro.clone();
    if f.formato == "json" {
        let v = app.bd(move |c| { libro.al_dia(); Ok(registro::todas(c, textos)?) }).await?;
        return Ok(descarga("uso-de-ia.json", "application/json; charset=utf-8", serde_json::to_string_pretty(&json!({"ragis": crate::VERSION, "exportado": fecha(ahora()), "con_textos": textos, "llamadas": v})).unwrap_or_default()));
    }
    let s = app.bd(move |c| { libro.al_dia(); Ok(registro::en_csv(c, textos)?) }).await?;
    Ok(descarga("uso-de-ia.csv", "text/csv; charset=utf-8", format!("\u{feff}{s}")))
}

/// Borra lo que recibieron y respondieron los modelos. Queda qué se pidió, cuándo, a quién y la huella de cada texto.
async fn borrar_textos(State(app): St) -> J {
    let libro = app.libro.clone();
    let n = app
        .bd(move |c| {
            libro.al_dia();
            Ok(c.execute("DELETE FROM ia_textos", [])?)
        })
        .await?;
    Ok(Json(json!({"borrados": n})))
}

// ------------------------------------------------------------------ auditoría

async fn ver_auditoria(State(app): St, Query(f): Query<Filtro>) -> J {
    Ok(Json(app.bd(move |c| Ok(json!({"anotaciones": auditoria::listar(c, &f.q, f.antes, 80)?, "estado": auditoria::comprobar(c)?}))).await?))
}

async fn exportar_auditoria(State(app): St, Query(f): Query<Filtro>) -> Res<Response> {
    let detalles = f.textos.unwrap_or(app.proyecto.read().map(|p| p.datos != "identificables").unwrap_or(false));
    let s = app.bd(move |c| Ok(auditoria::en_csv(c, detalles)?)).await?;
    Ok(descarga("auditoria.csv", "text/csv; charset=utf-8", format!("\u{feff}{s}")))
}
