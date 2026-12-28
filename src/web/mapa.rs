//! Mapa: temas, citas (con lo que falta), huecos e historia de un concepto, y sus exportaciones.
use super::{descarga, St, J};
use crate::estado::App;
use crate::formatos::csv;
use crate::mapa::{citas, dibujo, historia, huecos, temas};
use crate::util::{no_existe, Res};
use axum::{
    extract::{Path as Ruta, Query, State},
    response::Response,
    routing::{get, post, put},
    Json, Router,
};
use serde::Deserialize;
use serde_json::json;
use std::sync::Arc;

pub fn rutas() -> Router<Arc<App>> {
    Router::new()
        .route("/api/mapa/temas", get(ver_temas))
        .route("/api/mapa/temas/preparar", post(preparar_temas))
        .route("/api/mapa/temas/nombre", put(nombrar_tema))
        .route("/api/mapa/citas", get(ver_citas))
        .route("/api/mapa/citas/actualizar", post(actualizar_citas))
        .route("/api/mapa/huecos", get(ver_huecos))
        .route("/api/mapa/categorias", put(poner_categorias))
        .route("/api/mapa/historia", get(ver_historia))
        .route("/api/mapa/{cual}/exportar", get(exportar))
}

async fn calcular_temas(app: &Arc<App>) -> Res<temas::Temas> {
    let modelo = app.cfg().clave_vectores();
    app.bd(move |c| temas::calcular(c, &modelo)).await
}

/// Dónde va el nombre de cada punto sin pisar a los demás.
fn con_rotulos(mut v: serde_json::Value, nodos: &[crate::mapa::Nodo]) -> serde_json::Value {
    v["rotulos"] = dibujo::rotulos(nodos).into_iter().map(|(n, x, y, ancla)| json!({"id": n.id, "x": (x * 10.0).round() / 10.0, "y": (y * 10.0).round() / 10.0, "ancla": ancla})).collect();
    v
}

async fn ver_temas(State(app): St) -> J {
    let t = calcular_temas(&app).await?;
    Ok(Json(con_rotulos(json!(t), &t.nodos)))
}

#[derive(Deserialize, Default)]
struct Preparar {
    /// Pedir también a la IA un nombre para cada grupo.
    #[serde(default)]
    nombrar: bool,
}

async fn preparar_temas(State(app): St, Json(p): Json<Preparar>) -> J {
    let t = app.tareas.nueva("Mapa por temas");
    let (app2, t2) = (app.clone(), t.clone());
    tokio::spawn(async move {
        t2.avanzar(0, 2, "Comparando los documentos por su título y su resumen…");
        if let Err(e) = temas::preparar(&app2).await {
            return t2.fallar(e);
        }
        if p.nombrar {
            t2.avanzar(1, 2, "Poniendo nombre a los grupos…");
            if let Err(e) = temas::nombrar(&app2).await {
                return t2.fallar(e);
            }
        }
        t2.terminar(json!({}), "Mapa al día");
    });
    Ok(Json(json!({"tarea": t.id})))
}

#[derive(Deserialize)]
struct Nombre {
    documentos: Vec<i64>,
    nombre: String,
}

async fn nombrar_tema(State(app): St, Json(n): Json<Nombre>) -> J {
    app.bd(move |c| Ok(temas::poner_nombre(c, &n.documentos, &n.nombre, "propio")?)).await?;
    ver_temas(State(app)).await
}

async fn ver_citas(State(app): St) -> J {
    let r = app.bd(|c| citas::red(c)).await?;
    Ok(Json(con_rotulos(json!(r), &r.nodos)))
}

async fn actualizar_citas(State(app): St) -> J {
    let t = app.tareas.nueva("Red de citas");
    let (app2, t2) = (app.clone(), t.clone());
    tokio::spawn(async move {
        match citas::actualizar(&app2, &t2).await {
            Ok(v) => {
                let m = format!("{} listas de referencias nuevas de {} pedidas", v["con_lista"], v["pedidas"]);
                t2.terminar(v, m)
            }
            Err(e) => t2.fallar(e),
        }
    });
    Ok(Json(json!({"tarea": t.id})))
}

#[derive(Deserialize)]
struct Ejes {
    matriz: Option<i64>,
    a: String,
    b: String,
}

async fn ver_huecos(State(app): St, Query(e): Query<Ejes>) -> J {
    Ok(Json(json!(app.bd(move |c| huecos::cruzar(c, e.matriz, &e.a, &e.b)).await?)))
}

#[derive(Deserialize)]
struct Categorias {
    matriz: Option<i64>,
    eje: String,
    /// «Nombre: palabra, palabra», una por línea. Vacío: volver a las de serie.
    texto: String,
}

async fn poner_categorias(State(app): St, Json(x): Json<Categorias>) -> J {
    let n = app.bd(move |c| Ok(huecos::guardar_categorias(c, x.matriz, &x.eje, &x.texto)?)).await?;
    Ok(Json(json!({"categorias": n})))
}

#[derive(Deserialize)]
struct Concepto {
    q: String,
}

async fn ver_historia(State(app): St, Query(c): Query<Concepto>) -> J {
    Ok(Json(app.bd(move |b| historia::historia(b, &c.q)).await?))
}

#[derive(Deserialize)]
struct Formato {
    formato: String,
    matriz: Option<i64>,
    #[serde(default)]
    a: String,
    #[serde(default)]
    b: String,
    #[serde(default)]
    q: String,
    #[serde(default)]
    idioma: String,
}

async fn exportar(State(app): St, Ruta(cual): Ruta<String>, Query(f): Query<Formato>) -> Res<Response> {
    const SVG: &str = "image/svg+xml";
    const XML: &str = "application/graphml+xml";
    const CSV: &str = "text/csv; charset=utf-8";
    let nada = || no_existe("Ese formato no existe.");
    let en = f.idioma == "en";
    Ok(match (cual.as_str(), f.formato.as_str()) {
        ("temas", fmt) => {
            let t = calcular_temas(&app).await?;
            let nombres: Vec<String> = t.grupos.iter().map(|g| g.nombre.clone()).collect();
            match fmt {
                "svg" => descarga("mapa-temas.svg", SVG, dibujo::svg(if en { "Map by topic" } else { "Mapa por temas" }, &t.nodos, &t.aristas, &nombres, &[], en)),
                "graphml" => descarga("mapa-temas.graphml", XML, dibujo::graphml(&t.nodos, &t.aristas, &nombres, false)),
                "csv" => descarga("mapa-temas.csv", CSV, temas::a_csv(&t)),
                _ => return Err(nada()),
            }
        }
        ("citas", fmt) => {
            let r = app.bd(|c| citas::red(c)).await?;
            match fmt {
                "svg" => descarga("red-de-citas.svg", SVG, dibujo::svg(if en { "Who cites whom" } else { "Quién cita a quién" }, &r.nodos, &r.aristas, &[], &r.anios, en)),
                "graphml" => descarga("red-de-citas.graphml", XML, dibujo::graphml(&r.nodos, &r.aristas, &[], true)),
                "csv" => {
                    let mut s = String::from("\u{feff}doi,autor,anio,titulo,revista,citada_por\n");
                    for x in &r.faltan {
                        s.push_str(&csv(&[x.doi.clone(), x.autor.clone(), x.anio.map(|a| a.to_string()).unwrap_or_default(), x.titulo.clone(), x.revista.clone(), x.veces.to_string()]));
                        s.push('\n');
                    }
                    descarga("te-falta.csv", CSV, s)
                }
                _ => return Err(nada()),
            }
        }
        ("huecos", "csv") => descarga("huecos.csv", CSV, app.bd(move |c| Ok(huecos::a_csv(&huecos::cruzar(c, f.matriz, &f.a, &f.b)?))).await?),
        ("historia", "csv") => {
            let h = app.bd(move |c| historia::historia(c, &f.q)).await?;
            let mut s = String::from("\u{feff}anio,cita,titulo,en_tu_biblioteca,citada,frase,pagina\n");
            for x in h["hitos"].as_array().into_iter().flatten() {
                let t = |k: &str| x[k].as_str().unwrap_or("").to_string();
                let n = |k: &str| x[k].as_i64().map(|v| v.to_string()).unwrap_or_default();
                s.push_str(&csv(&[n("anio"), t("cita"), t("titulo"), if x["falta"] == true { "no" } else { "sí" }.into(), n("citada"), t("frase"), n("pagina")]));
                s.push('\n');
            }
            descarga("historia-de-un-concepto.csv", CSV, s)
        }
        _ => return Err(nada()),
    })
}
