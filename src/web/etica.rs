//! Ética y prerregistro: lo que pide cada país, el protocolo, la hoja de consentimiento y las versiones congeladas.
use super::citas::{documento, Papel};
use super::{descarga, J, St};
use crate::estado::App;
use crate::etica::{self, hoja, informe, Foto, Version};
use crate::proyecto::Proyecto;
use crate::util::{malo, Res};
use crate::word::Bloque;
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
        .route("/api/planes/{clase}", get(ver).put(cambiar))
        .route("/api/planes/{clase}/versiones", post(congelar))
        .route("/api/planes/versiones/{id}", put(enlazar))
        .route("/api/planes/{clase}/vista", get(vista))
        .route("/api/planes/{clase}/exportar", get(exportar))
}

fn proyecto_de(app: &App) -> Proyecto {
    app.proyecto.read().map(|p| p.clone()).unwrap_or_default()
}

fn clase_valida(c: &str) -> Res<()> {
    if ["etica", "prerregistro"].contains(&c) {
        Ok(())
    } else {
        Err(malo("Ese plan no existe."))
    }
}

async fn ver(State(app): St, Ruta(clase): Ruta<String>) -> J {
    clase_valida(&clase)?;
    let p = proyecto_de(&app);
    let mut v = app.bd(move |c| if clase == "etica" { etica::ver(c, &p) } else { etica::ver_prerregistro(c, &p) }).await?;
    // para el apartado de la IA, la declaración que ya lleva el registro
    if v["sugeridos"].is_object() && v["hoja"].is_array() {
        let (es, en) = app.bd(|c| Ok((crate::usos::declaracion(c, false)?, crate::usos::declaracion(c, true)?))).await?;
        v["ia"] = json!({"es": es, "en": en});
    }
    Ok(Json(v))
}

#[derive(Deserialize)]
struct Cambio {
    grupo: String,
    clave: String,
    #[serde(default)]
    valor: String,
}

async fn cambiar(State(app): St, Ruta(clase): Ruta<String>, Json(b): Json<Cambio>) -> J {
    clase_valida(&clase)?;
    app.bd(move |c| etica::poner(c, &clase, &b.grupo, &b.clave, &b.valor)).await?;
    Ok(Json(json!({"ok": true})))
}

async fn congelar(State(app): St, Ruta(clase): Ruta<String>, Json(b): Json<Value>) -> J {
    clase_valida(&clase)?;
    let (p, nota) = (proyecto_de(&app), b["nota"].as_str().unwrap_or("").to_string());
    Ok(Json(json!({"version": app.bd(move |c| etica::congelar(c, &clase, &p, &nota)).await?})))
}

async fn enlazar(State(app): St, Ruta(id): Ruta<i64>, Json(b): Json<Value>) -> J {
    let enlace = b["enlace"].as_str().unwrap_or("").to_string();
    app.bd(move |c| etica::enlazar(c, id, &enlace)).await?;
    Ok(Json(json!({"ok": true})))
}

#[derive(Deserialize)]
struct Pedido {
    /// todo | protocolo | requisitos | hoja | representante | asentimiento
    #[serde(default)]
    que: String,
    #[serde(default)]
    pais: String,
    #[serde(default)]
    formato: String,
    #[serde(default)]
    idioma: String,
    /// 0: lo que hay ahora.
    #[serde(default)]
    version: i64,
}

/// Los bloques de un documento, su nombre de archivo y su título.
async fn bloques(app: &Arc<App>, clase: &str, q: &Pedido) -> Res<(Vec<Bloque>, String, String)> {
    let (p, clase2, id) = (proyecto_de(app), clase.to_string(), q.version);
    type Par = (Version, Foto);
    let (foto, actual, anterior): (Foto, Option<Version>, Option<Par>) = app
        .bd(move |c| {
            let todas = etica::versiones(c, &clase2)?;
            let foto_de = |v: &Version| etica::version(c, v.id).map(|x| (x.0, x.2));
            if id == 0 {
                let ultima = todas.first().map(foto_de).transpose()?;
                return Ok((Foto { proyecto: p, plan: etica::leer(c, &clase2)?, fecha: 0 }, None, ultima));
            }
            let i = todas.iter().position(|v| v.id == id).ok_or_else(|| malo("Esa versión no es de este plan."))?;
            let (v, f) = foto_de(&todas[i])?;
            Ok((f, Some(v), todas.get(i + 1).map(foto_de).transpose()?))
        })
        .await?;
    let en = q.idioma == "en";
    let (p, plan, v, a) = (&foto.proyecto, &foto.plan, actual.as_ref(), anterior.as_ref());
    let nombre_pais = informe::pais(&q.pais, en);
    let mas = |t: &str| if nombre_pais.is_empty() { t.to_string() } else { format!("{t} · {nombre_pais}") };
    let d = |es: &str, ingles: &str| if en { ingles } else { es }.to_string();
    let (b, nombre, titulo) = match (clase, q.que.as_str()) {
        ("prerregistro", _) => (informe::prerregistro(p, plan, v, a, en), "prerregistro".to_string(), d("Prerregistro", "Preregistration")),
        (_, "requisitos") => (informe::requisitos(p, plan, en), "requisitos".into(), d("Requisitos por país", "Requirements by country")),
        (_, "hoja") => (hoja::consentimiento(p, plan, &q.pais, hoja::Quien::Participante, en), format!("consentimiento-{}", q.pais), mas(&d("Información y consentimiento", "Information and consent"))),
        (_, "representante") => (hoja::consentimiento(p, plan, &q.pais, hoja::Quien::Representante, en), format!("representante-{}", q.pais), mas(&d("Consentimiento de quien representa", "Representative’s consent"))),
        (_, "asentimiento") => (hoja::asentimiento(p, plan, en), "asentimiento".into(), d("Asentimiento", "Assent")),
        (_, "protocolo") => (informe::protocolo(p, plan, v, a, en), "protocolo".into(), d("Protocolo", "Protocol")),
        (_, "" | "todo") => (informe::todo(p, plan, v, a, en), "protocolo-y-anexos".into(), d("Protocolo y anexos", "Protocol and annexes")),
        _ => return Err(malo("Ese documento no existe.")),
    };
    Ok((b, nombre.trim_end_matches('-').to_string(), titulo))
}

/// El documento tal como va a salir, para verlo mientras se escribe.
async fn vista(State(app): St, Ruta(clase): Ruta<String>, Query(q): Query<Pedido>) -> J {
    clase_valida(&clase)?;
    let (b, _, _) = bloques(&app, &clase, &q).await?;
    Ok(Json(json!({"bloques": b.iter().map(en_json).collect::<Vec<_>>()})))
}

fn en_json(b: &Bloque) -> Value {
    // la vista solo entiende las negritas: un asterisco suelto se ve tal cual
    let t = |t: &str| t.replace(crate::word::ASTERISCO, "*");
    match b {
        Bloque::Titulo(n, x) => json!({"t": t(x), "n": n}),
        Bloque::Parrafo(x) | Bloque::Cita(x) | Bloque::Referencia(x) => json!({"p": t(x)}),
        Bloque::Codigo(x) => json!({"p": x}),
        Bloque::Punto(x) => json!({"li": t(x)}),
        Bloque::Tabla(f) => json!({"tabla": f.iter().map(|f| f.iter().map(|x| t(x)).collect::<Vec<_>>()).collect::<Vec<_>>()}),
        Bloque::Salto => json!({"salto": true}),
    }
}

async fn exportar(State(app): St, Ruta(clase): Ruta<String>, Query(q): Query<Pedido>) -> Res<Response> {
    clase_valida(&clase)?;
    if q.formato == "json" {
        // el texto exacto del que sale la huella: cualquiera puede volver a calcularla
        let id = q.version;
        let (v, datos, _) = app.bd(move |c| etica::version(c, id)).await?;
        return Ok(descarga(&format!("{clase}-v{}.json", v.numero), "application/json", datos));
    }
    let (b, nombre, titulo) = bloques(&app, &clase, &q).await?;
    let nombre = if q.version > 0 { format!("{nombre}-v{}", app.bd({ let id = q.version; move |c| Ok(etica::version(c, id)?.0.numero) }).await?) } else { nombre };
    documento(&app, Papel { nombre: &nombre, titulo: &titulo, apaisado: q.que == "requisitos", en: q.idioma == "en" }, &b, &q.formato).await
}
