//! Los datos del estudio: tablas, variables, análisis y lo cualitativo cruzado con lo cuantitativo.
use super::citas::{documento, Papel};
use super::{descarga, J, St};
use crate::estadistica::{self as est, catalogo, crear, informe, leer, mixto, motor, r, Tabla};
use crate::estado::App;
use crate::util::{malo, Res};
use axum::{
    extract::{DefaultBodyLimit, Multipart, Path as Ruta, Query, State},
    response::Response,
    routing::{get, post, put},
    Json, Router,
};
use rusqlite::Connection;
use serde::Deserialize;
use serde_json::{json, Value};
use std::sync::Arc;

const SUBIDA: usize = 60 << 20;

pub fn rutas() -> Router<Arc<App>> {
    Router::new()
        .route("/api/datos", get(listar).merge(post(subir).layer(DefaultBodyLimit::max(SUBIDA))))
        .route("/api/datos/catalogo", get(ver_catalogo))
        .route("/api/datos/motor", get(ver_motor).post(preparar_motor))
        .route("/api/datos/{id}", get(ver).put(renombrar).delete(borrar))
        .route("/api/datos/{id}/filas", get(filas))
        .route("/api/datos/{id}/csv", get(bajar))
        .route("/api/datos/{id}/con-diccionario", get(bajar_con_diccionario))
        .route("/api/datos/{id}/variables", post(nueva_variable))
        .route("/api/datos/{id}/variables/{nombre}", put(cambiar_variable).delete(quitar_variable))
        .route("/api/datos/{id}/analisis", get(hechos).post(analizar))
        .route("/api/datos/{id}/guion", post(guion))
        .route("/api/datos/{id}/casos", put(casos))
        .route("/api/datos/{id}/conjunta", get(conjunta))
        .route("/api/datos/{id}/codigos", post(codigos))
        .route("/api/datos/analisis/{id}", get(ver_hecho).put(anotar).delete(borrar_hecho))
        .route("/api/datos/analisis/{id}/exportar", get(exportar))
}

/// Cambia la tabla dentro de una sola operación.
async fn con_tabla<T: Send + 'static>(app: &Arc<App>, id: i64, f: impl FnOnce(&Connection, &mut Tabla) -> Res<T> + Send + 'static) -> Res<(T, Value)> {
    app.bd(move |c| {
        let tx = c.transaction()?;
        let mut t = est::obtener_entera(&tx, id)?;
        let x = f(&tx, &mut t)?;
        est::guardar(&tx, &t)?;
        let t = est::obtener(&tx, id)?;
        tx.commit()?;
        Ok((x, est::ficha(&t)))
    })
    .await
}

async fn listar(State(app): St) -> J {
    Ok(Json(json!({"tablas": app.bd(|c| Ok(est::listar(c)?)).await?})))
}

async fn subir(State(app): St, mut m: Multipart) -> J {
    let (mut archivo, mut hoja, mut nombre) = (None, String::new(), String::new());
    while let Some(c) = m.next_field().await.map_err(super::mal_subido)? {
        let (campo, n) = (c.name().unwrap_or("").to_string(), c.file_name().unwrap_or("").to_string());
        let b = c.bytes().await.map_err(super::mal_subido)?;
        match campo.as_str() {
            "hoja" => hoja = String::from_utf8_lossy(&b).to_string(),
            "nombre" => nombre = String::from_utf8_lossy(&b).trim().to_string(),
            _ if !n.is_empty() => archivo = Some((n, b)),
            _ => {}
        }
    }
    let (archivo, bytes) = archivo.ok_or_else(|| malo("Elige el archivo de datos (.csv, .xlsx, .ods o .sav)."))?;
    let (a, l) = tokio::task::spawn_blocking(move || {
        let l = leer::leer(&archivo, &bytes, &hoja);
        (archivo, l)
    })
    .await
    .map_err(|e| malo(e.to_string()))?;
    let l = l.map_err(malo)?;
    if nombre.is_empty() {
        nombre = a.rsplit_once('.').map_or(a.as_str(), |x| x.0).to_string();
        if l.hojas.len() > 1 {
            nombre += &format!(" · {}", l.hoja);
        }
    }
    let (miles, sin_nombre) = (l.miles, l.sin_nombre);
    let otras: Vec<String> = l.hojas.iter().filter(|h| **h != l.hoja).cloned().collect();
    let t = Tabla { id: 0, nombre, archivo: a, variables: l.variables, filas: l.filas, huella: String::new(), casos: Default::default() };
    let id = app.bd(move |c| est::guardar(c, &t)).await?;
    Ok(Json(json!({"id": id, "hoja": l.hoja, "otras_hojas": otras, "miles": miles, "sin_nombre": sin_nombre})))
}

async fn ver_catalogo() -> Json<Value> {
    Json(json!({"analisis": catalogo::ANALISIS}))
}

#[derive(Deserialize, Default)]
#[serde(default)]
struct Mirar {
    otra_vez: bool,
}

async fn ver_motor(State(app): St, Query(q): Query<Mirar>) -> J {
    let m = tokio::task::spawn_blocking(move || motor::buscar(&app.datos, q.otra_vez)).await.map_err(|e| malo(e.to_string()))?;
    Ok(Json(json!(m)))
}

/// Baja los paquetes de cálculo. Solo cuando la persona lo pide, sabiendo lo que ocupa.
async fn preparar_motor(State(app): St) -> J {
    if app.cfg().modo_sin_red {
        return Err(malo("Está puesto el modo sin red: quítalo en Ajustes para bajar los paquetes de cálculo."));
    }
    let tarea = app.tareas.nueva("Preparar Python para los análisis");
    let id = tarea.id;
    tokio::task::spawn_blocking(move || match motor::preparar(&app.datos, |i, m| tarea.avanzar(i, 4, m)) {
        Ok(m) => tarea.terminar(json!(m), "Listo para calcular"),
        Err(e) => tarea.fallar(e),
    });
    Ok(Json(json!({"tarea": id})))
}

async fn ver(State(app): St, Ruta(id): Ruta<i64>) -> J {
    let (ficha, docs) = app.bd(move |c| Ok((est::ficha(&est::obtener(c, id)?), mixto::propios(c)?))).await?;
    let docs: Vec<Value> = docs.into_iter().map(|(id, t)| json!({"id": id, "titulo": t})).collect();
    let mut f = ficha;
    f["documentos"] = json!(docs);
    Ok(Json(f))
}

#[derive(Deserialize)]
struct Nombre {
    nombre: String,
}

async fn renombrar(State(app): St, Ruta(id): Ruta<i64>, Json(b): Json<Nombre>) -> J {
    Ok(Json(con_tabla(&app, id, move |_, t| { t.nombre = b.nombre; Ok(()) }).await?.1))
}

async fn borrar(State(app): St, Ruta(id): Ruta<i64>) -> J {
    app.bd(move |c| est::borrar(c, id)).await?;
    Ok(Json(json!({"ok": true})))
}

#[derive(Deserialize, Default)]
#[serde(default)]
struct Tramo {
    desde: usize,
}

async fn filas(State(app): St, Ruta(id): Ruta<i64>, Query(q): Query<Tramo>) -> J {
    let t = app.bd(move |c| est::obtener(c, id)).await?;
    let v: Vec<&Vec<String>> = t.filas.iter().skip(q.desde).take(100).collect();
    Ok(Json(json!({"nombres": t.variables.iter().map(|v| &v.nombre).collect::<Vec<_>>(), "filas": v, "desde": q.desde, "total": t.filas.len()})))
}

fn archivo_de(n: &str) -> String {
    let s: String = n.chars().map(|c| if c.is_alphanumeric() { c } else { '_' }).collect();
    s.trim_matches('_').chars().take(60).collect()
}

async fn bajar(State(app): St, Ruta(id): Ruta<i64>) -> Res<Response> {
    let t = app.bd(move |c| est::obtener(c, id)).await?;
    Ok(descarga(&format!("{}.csv", archivo_de(&t.nombre)), "text/csv; charset=utf-8", t.para_hoja()))
}

async fn bajar_con_diccionario(State(app): St, Ruta(id): Ruta<i64>) -> Res<Response> {
    let t = app.bd(move |c| est::obtener(c, id)).await?;
    let n = archivo_de(&t.nombre);
    empaquetar(&n, est::diccionario::archivos(&t, &n), String::new())
}

#[derive(Deserialize)]
struct Nueva {
    nombre: String,
    #[serde(default)]
    etiqueta: String,
    receta: crear::Receta,
}

async fn nueva_variable(State(app): St, Ruta(id): Ruta<i64>, Json(b): Json<Nueva>) -> J {
    let (nombre, tabla) = con_tabla(&app, id, move |_, t| crear::crear(t, &b.nombre, &b.etiqueta, b.receta)).await?;
    Ok(Json(json!({"nombre": nombre, "tabla": tabla})))
}

async fn cambiar_variable(State(app): St, Ruta((id, nombre)): Ruta<(i64, String)>, Json(b): Json<est::Cambio>) -> J {
    Ok(Json(con_tabla(&app, id, move |_, t| est::cambiar(t, &nombre, b)).await?.1))
}

async fn quitar_variable(State(app): St, Ruta((id, nombre)): Ruta<(i64, String)>) -> J {
    Ok(Json(con_tabla(&app, id, move |_, t| est::quitar(t, &nombre)).await?.1))
}

async fn hechos(State(app): St, Ruta(id): Ruta<i64>) -> J {
    Ok(Json(json!({"analisis": app.bd(move |c| Ok(est::hechos(c, id)?)).await?})))
}

#[derive(Deserialize, Default)]
#[serde(default)]
struct Pide {
    idioma: String,
    titulo: String,
    pedido: Value,
}

/// La tabla (si hace falta) y el pedido, comprobado.
async fn preparar(app: &Arc<App>, id: i64, b: &Pide) -> Res<(Option<Tabla>, catalogo::Pedido)> {
    let t = if id == 0 { None } else { Some(app.bd(move |c| est::obtener(c, id)).await?) };
    let p = catalogo::preparar(t.as_ref(), &b.pedido, b.idioma == "en")?;
    let Some(t) = t else { return Ok((t, p)) };
    let usadas = p.usadas.clone();
    let t = app.bd(move |c| mixto::exige_verlas(c, &t, &usadas).map(|()| t)).await?;
    Ok((Some(t), p))
}

fn csv_de(t: &Option<Tabla>, p: &catalogo::Pedido) -> String {
    let u: Vec<&str> = p.usadas.iter().map(String::as_str).collect();
    t.as_ref().map(|t| t.a_csv(Some(&u))).unwrap_or_default()
}

async fn analizar(State(app): St, Ruta(id): Ruta<i64>, Json(b): Json<Pide>) -> J {
    let (t, p) = preparar(&app, id, &b).await?;
    let (guion, csv, carpeta) = (p.python(), csv_de(&t, &p), app.datos.clone());
    let g = guion.clone();
    let salida = tokio::task::spawn_blocking(move || motor::calcular(&motor::buscar(&carpeta, false), &carpeta, &g, &csv)).await.map_err(|e| malo(e.to_string()))??;
    let titulo = if b.titulo.trim().is_empty() { p.analisis.nombre.to_string() } else { b.titulo.trim().chars().take(200).collect() };
    let (pedido, huella) = (b.pedido, t.map(|t| t.huella).unwrap_or_default());
    let n = app.bd(move |c| est::anotar(c, id, &pedido, &titulo, &guion, &salida, &huella)).await?;
    Ok(Json(json!({"id": n})))
}

#[derive(Deserialize, Default)]
#[serde(default)]
struct Lengua {
    lengua: String,
}

/// El guion y sus datos en un zip, para correrlo fuera.
async fn guion(State(app): St, Ruta(id): Ruta<i64>, Query(q): Query<Lengua>, Json(b): Json<Pide>) -> Res<Response> {
    let (t, p) = preparar(&app, id, &b).await?;
    let (nombre, texto) = if q.lengua == "r" { ("guion.R", r::guion(&p)) } else { ("guion.py", p.python()) };
    empaquetar(p.analisis.id, vec![(nombre.into(), texto)], csv_de(&t, &p))
}

fn empaquetar(nombre: &str, mut v: Vec<(String, String)>, csv: String) -> Res<Response> {
    if !csv.is_empty() {
        v.push(("datos.csv".into(), csv));
    }
    Ok(descarga(&format!("{nombre}.zip"), "application/zip", crate::word::comprimir(&v).map_err(malo)?))
}

pub(super) async fn ver_hecho(State(app): St, Ruta(id): Ruta<i64>) -> J {
    let (h, ahora) = app
        .bd(move |c| {
            let h = est::hecho(c, id)?;
            let t = if h.tabla == 0 { None } else { est::obtener(c, h.tabla).ok() };
            Ok((h, t))
        })
        .await?;
    let cambiaron = ahora.as_ref().is_some_and(|t| t.huella != h.huella);
    Ok(Json(json!({"id": h.id, "tabla": h.tabla, "titulo": h.titulo, "pedido": h.pedido, "guion": h.guion, "salida": est::decimales::a_la_vista(&h.salida, &h.guion), "nota": h.nota, "creado": h.creado, "huella": h.huella,
                   "datos_cambiados": cambiaron, "metodo": {"es": informe::metodo(&h, ahora.as_ref(), false), "en": informe::metodo(&h, ahora.as_ref(), true)}})))
}

#[derive(Deserialize)]
struct Nota {
    nota: Option<String>,
    titulo: Option<String>,
}

async fn anotar(State(app): St, Ruta(id): Ruta<i64>, Json(b): Json<Nota>) -> J {
    app.bd(move |c| {
        est::hecho(c, id)?;
        if let Some(n) = b.nota {
            c.execute("UPDATE datos_analisis SET nota=?2 WHERE id=?1", (id, n.trim()))?;
        }
        if let Some(t) = b.titulo.filter(|t| !t.trim().is_empty()) {
            c.execute("UPDATE datos_analisis SET titulo=?2 WHERE id=?1", (id, t.trim()))?;
        }
        Ok(())
    })
    .await?;
    Ok(Json(json!({"ok": true})))
}

async fn borrar_hecho(State(app): St, Ruta(id): Ruta<i64>) -> J {
    app.bd(move |c| Ok(c.execute("DELETE FROM datos_analisis WHERE id=?1", [id])?)).await?;
    Ok(Json(json!({"ok": true})))
}

#[derive(Deserialize, Default)]
#[serde(default)]
struct Exportar {
    formato: String,
    idioma: String,
}

/// Las conclusiones y los supuestos los escribe el guion en el idioma en que se hizo el análisis. Para llevarlo en el otro
/// se calcula otra vez con los mismos datos; si ya no son los mismos, sale entero en el idioma en que se hizo.
async fn en_su_idioma(app: &Arc<App>, h: est::Hecho, t: Option<&Tabla>, en: bool) -> est::Hecho {
    if informe::en_ingles(&h) == en || (h.tabla != 0 && t.is_none_or(|t| t.huella != h.huella)) {
        return h;
    }
    let Ok(p) = catalogo::preparar(t, &h.pedido, en) else { return h };
    let (guion, csv, carpeta) = (p.python(), t.map(|t| t.a_csv(Some(&p.usadas.iter().map(String::as_str).collect::<Vec<_>>()))).unwrap_or_default(), app.datos.clone());
    let g = guion.clone();
    match tokio::task::spawn_blocking(move || motor::calcular(&motor::buscar(&carpeta, false), &carpeta, &g, &csv)).await {
        Ok(Ok(salida)) if salida["n"] == h.salida["n"] => est::Hecho { guion, salida, ..h },
        _ => h,
    }
}

async fn exportar(State(app): St, Ruta(id): Ruta<i64>, Query(q): Query<Exportar>) -> Res<Response> {
    let (h, t) = app
        .bd(move |c| {
            let h = est::hecho(c, id)?;
            let t = if h.tabla == 0 { None } else { Some(est::obtener(c, h.tabla)?) };
            Ok((h, t))
        })
        .await?;
    let en = q.idioma == "en";
    if q.formato == "guion" {
        // el guion que se corrió, tal cual; los datos, los de ahora
        let p = catalogo::preparar(t.as_ref(), &h.pedido, en);
        let csv = p.as_ref().map(|p| csv_de(&t, p)).unwrap_or_default();
        let mut v = vec![("guion.py".to_string(), h.guion), ("resultado.json".into(), h.salida.to_string())];
        v.extend(p.ok().map(|p| ("guion.R".to_string(), r::guion(&p))));
        return empaquetar(&archivo_de(&h.titulo), v, csv);
    }
    let h = en_su_idioma(&app, h, t.as_ref(), en).await;
    let en = informe::en_ingles(&h);
    let b = informe::bloques(&h, t.as_ref(), en, 1);
    documento(&app, Papel { nombre: &archivo_de(&h.titulo), titulo: &h.titulo, apaisado: false, en }, &b, &q.formato).await
}

#[derive(Deserialize)]
struct PideCasos {
    variable: String,
    /// Sin esto, se empareja solo por los títulos.
    de: Option<std::collections::BTreeMap<i64, String>>,
}

async fn casos(State(app): St, Ruta(id): Ruta<i64>, Json(b): Json<PideCasos>) -> J {
    let (_, t) = con_tabla(&app, id, move |c, t| {
        t.casos = match b.de {
            Some(de) => {
                t.posicion(&b.variable)?;
                est::Casos { variable: b.variable, de: de.into_iter().filter(|x| !x.1.is_empty()).collect() }
            }
            None => mixto::emparejar(c, t, &b.variable)?,
        };
        Ok(())
    })
    .await?;
    Ok(Json(t))
}

#[derive(Deserialize)]
struct Por {
    por: String,
}

async fn conjunta(State(app): St, Ruta(id): Ruta<i64>, Query(q): Query<Por>) -> J {
    Ok(Json(app.bd(move |c| mixto::conjunta(c, &est::obtener(c, id)?, &q.por)).await?))
}

#[derive(Deserialize)]
struct Codigos {
    codigos: Vec<i64>,
}

async fn codigos(State(app): St, Ruta(id): Ruta<i64>, Json(b): Json<Codigos>) -> J {
    let (nuevas, tabla) = con_tabla(&app, id, move |c, t| mixto::a_variables(c, t, &b.codigos)).await?;
    Ok(Json(json!({"nuevas": nuevas, "tabla": tabla})))
}
