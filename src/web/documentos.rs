//! Biblioteca: documentos, ficha, página del PDF, recortes, etiquetas, exportación y bibliografía.
use super::{descarga, J, St};
use crate::biblioteca::{self, Cambios, Filtro};
use crate::codigos::sitio;
use crate::entrevistas::{grabacion, tiempos};
use crate::estado::App;
use crate::formatos::{self, Referencia};
use crate::util::{ahora, externo, malo, no_existe, Res};
use crate::{analisis, busqueda, extraer, literatura, pdf, repaso};
use axum::{
    extract::{Path as Ruta, Query, State},
    http::header,
    response::{IntoResponse, Response},
    routing::{get, post},
    Extension, Json, Router,
};
use rusqlite::{params, OptionalExtension};
use serde::Deserialize;
use serde_json::{json, Value};
use std::path::PathBuf;
use std::sync::Arc;

pub fn rutas() -> Router<Arc<App>> {
    Router::new()
        .route("/api/documentos", get(documentos))
        .route("/api/documentos/usos", get(usos))
        .route("/api/documentos/{id}", get(documento).put(editar).delete(borrar))
        .route("/api/documentos/{id}/original", get(original))
        .route("/api/documentos/{id}/markdown", get(en_markdown))
        .route("/api/documentos/{id}/pagina/{n}", get(pagina))
        .route("/api/documentos/{id}/zona", get(zona))
        .route("/api/documentos/{id}/renglones/{n}", get(renglones))
        .route("/api/documentos/{id}/marcas", get(marcas))
        .route("/api/documentos/{id}/estadisticos", get(estadisticos))
        .route("/api/documentos/{id}/relacionados", get(relacionados))
        .route("/api/documentos/{id}/recortes", get(recortes).post(nuevo_recorte))
        .route("/api/documentos/{id}/diferencias", post(resolver_diferencias).delete(deshacer_diferencias))
        .route("/api/titulos", get(titulos).post(poner_titulos))
        .route("/api/recortes", get(todos_los_recortes))
        .route("/api/recortes/{id}", axum::routing::put(editar_recorte).delete(borrar_recorte))
        .route("/api/etiquetas", get(etiquetas))
        .route("/api/cifras", get(cifras))
        .route("/api/referencias", post(nueva_referencia))
        .route("/api/doi", post(consultar_doi))
}

async fn documentos(State(app): St, Query(f): Query<Filtro>) -> J {
    let docs = app.bd(move |c| Ok(biblioteca::listar(c, &f)?)).await?;
    Ok(Json(json!({"documentos": docs})))
}

#[derive(Deserialize)]
struct Cuales {
    ids: String,
}

/// Dónde se usan unos documentos: se dice antes de borrarlos.
async fn usos(State(app): St, Query(q): Query<Cuales>) -> J {
    let ids: Vec<i64> = q.ids.split(',').filter_map(|x| x.trim().parse().ok()).collect();
    Ok(Json(json!(app.bd(move |c| Ok(crate::tesis::usos::de(c, &ids)?)).await?)))
}

async fn documento(State(app): St, Ruta(id): Ruta<i64>) -> J {
    let (d, p, (ficha, diferencias)) = app
        .bd(move |c| {
            biblioteca::poner_claves(c)?;
            Ok((biblioteca::obtener(c, id)?, biblioteca::pasajes_de(c, id)?, c.query_row("SELECT ficha, diferencias FROM documentos WHERE id=?", [id], |r| Ok((r.get::<_, String>(0)?, r.get::<_, String>(1)?)))?))
        })
        .await?;
    let r = biblioteca::a_referencia(&d);
    let (apa, apa_html) = formatos::apa(&r);
    let paginas = match es_pdf(&d.archivo) {
        true => leer_pdf(PathBuf::from(&d.archivo), |b| pdf::numero_de_paginas(&b)).await.unwrap_or(0),
        false => 0,
    };
    let acceso = crate::literatura::acceso::por_biblioteca(&app.cfg().biblioteca_acceso, &d.doi);
    let otro = (!d.otro_id.is_empty()).then(|| json!({"nombre": crate::identificar::nombre(&d.otro_id), "enlace": crate::identificar::enlace(&d.otro_id)}));
    let json_de = |t: &str| serde_json::from_str::<Value>(t).unwrap_or(Value::Null);
    let (ficha, diferencias) = (json_de(&ficha), json_de(&diferencias));
    Ok(Json(json!({"documento": d, "otra_cita": crate::pendientes::otra_cita(&d, &ficha, &diferencias), "ficha": ficha, "diferencias": diferencias, "no_coincide": if d.propio { vec![] } else { repaso::interna::de_pasajes(&p) }, "pasajes": p, "apa": apa, "apa_html": apa_html, "cita": formatos::cita_corta(&r), "paginas_pdf": paginas, "por_biblioteca": acceso, "otro": otro})))
}

// ---------------------------------------------------------------- visor

fn es_pdf(archivo: &str) -> bool {
    archivo.to_lowercase().ends_with(".pdf") && std::path::Path::new(archivo).is_file()
}

/// Lee el archivo y trabaja con PDFium fuera de los hilos asíncronos.
pub(crate) async fn leer_pdf<T: Send + 'static>(ruta: PathBuf, f: impl FnOnce(Vec<u8>) -> Result<T, String> + Send + 'static) -> Res<T> {
    let bytes = tokio::fs::read(&ruta).await.map_err(|_| no_existe("El PDF no está disponible."))?;
    tokio::task::spawn_blocking(move || f(bytes)).await.map_err(|e| malo(e.to_string()))?.map_err(malo)
}

#[derive(Deserialize)]
pub(crate) struct Tamano {
    #[serde(default)]
    ancho: Option<u32>,
}

/// Página de un PDF dibujada en JPEG.
pub(crate) async fn pagina_de(ruta: PathBuf, n: usize, t: Tamano) -> Res<Response> {
    let ancho = t.ancho.unwrap_or(1000).clamp(200, 2400);
    let jpg = leer_pdf(ruta, move |b| pdf::dibujar(&b, n, ancho)).await?;
    Ok(([(header::CONTENT_TYPE, "image/jpeg"), (header::CACHE_CONTROL, "private, max-age=86400")], jpg).into_response())
}

async fn pagina(State(app): St, Ruta((id, n)): Ruta<(i64, usize)>, Query(t): Query<Tamano>) -> Res<Response> {
    let archivo = app.bd(move |c| Ok(biblioteca::obtener(c, id)?.archivo)).await?;
    if !es_pdf(&archivo) {
        return Err(no_existe("Este documento no tiene un PDF que mostrar."));
    }
    pagina_de(PathBuf::from(archivo), n, t).await
}

#[derive(Deserialize)]
struct ZonaQ {
    #[serde(default)]
    pasaje: Option<i64>,
    #[serde(default)]
    texto: String,
    #[serde(default)]
    pagina: Option<usize>,
}

/// Página y rectángulos donde está un pasaje (o un texto) para resaltarlo en el visor.
async fn zona(State(app): St, Ruta(id): Ruta<i64>, Query(q): Query<ZonaQ>) -> J {
    let (archivo, pag, texto) = app
        .bd(move |c| {
            let d = biblioteca::obtener(c, id)?;
            let (p, t) = match q.pasaje {
                Some(p) => c
                    .query_row("SELECT pagina, texto FROM pasajes WHERE id=? AND doc_id=?", params![p, id], |r| Ok((r.get::<_, Option<i64>>(0)?, r.get::<_, String>(1)?)))
                    .optional()?
                    .ok_or_else(|| no_existe("No existe ese pasaje."))?,
                None => (q.pagina.map(|x| x as i64), q.texto),
            };
            Ok((d.archivo, p, t))
        })
        .await?;
    let Some(pag) = pag.filter(|p| *p > 0 && es_pdf(&archivo)) else { return Ok(Json(json!({"pagina": pag, "zonas": []}))) };
    // un pasaje puede empezar al final de una página y seguir en la siguiente
    let (zonas, siguiente) = leer_pdf(PathBuf::from(archivo), move |b| {
        let p = pag as usize;
        Ok((pdf::zonas(&b, p, &texto)?, pdf::zonas(&b, p + 1, &texto).unwrap_or_default()))
    })
    .await?;
    Ok(Json(json!({"pagina": pag, "zonas": zonas, "zonas_siguiente": siguiente})))
}

/// El texto de una página con el sitio de cada renglón, para elegirlo con el ratón sobre el dibujo.
async fn renglones(State(app): St, Ruta((id, n)): Ruta<(i64, usize)>) -> J {
    let archivo = app.bd(move |c| Ok(biblioteca::obtener(c, id)?.archivo)).await?;
    if !es_pdf(&archivo) {
        return Err(no_existe("Este documento no tiene un PDF que mostrar."));
    }
    let v = leer_pdf(PathBuf::from(archivo), move |b| pdf::renglones(&b, n)).await?;
    Ok(Json(json!({"renglones": v})))
}

/// Dónde está cada recorte en el PDF, con el color de su primer código, para verlos subrayados.
async fn marcas(State(app): St, Ruta(id): Ruta<i64>) -> J {
    let (archivo, v) = app
        .bd(move |c| {
            let v: Vec<(i64, i64, String, String)> = c
                .prepare(
                    "SELECT r.id, r.pagina, r.texto, coalesce((SELECT c.color FROM recorte_codigos k JOIN codigos c ON c.id=k.codigo_id WHERE k.recorte_id=r.id ORDER BY c.id LIMIT 1), '')
                     FROM recortes r WHERE r.doc_id=? AND r.pagina>0 ORDER BY r.pagina, r.id LIMIT 2000",
                )?
                .query_map([id], |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?, r.get(3)?)))?
                .collect::<Result<_, _>>()?;
            Ok((biblioteca::obtener(c, id)?.archivo, v))
        })
        .await?;
    if v.is_empty() || !es_pdf(&archivo) {
        return Ok(Json(json!({"marcas": []})));
    }
    // cada recorte se busca en su página y en la siguiente, por si sigue en ella
    let pedidos: Vec<(usize, String)> = v.iter().flat_map(|m| [(m.1 as usize, m.2.clone()), (m.1 as usize + 1, m.2.clone())]).collect();
    let z = leer_pdf(PathBuf::from(archivo), move |b| pdf::varias(&b, &pedidos)).await?;
    let marcas: Vec<Value> = v
        .iter()
        .zip(z.chunks(2))
        .flat_map(|(m, z)| {
            let sigue = if z[0].is_empty() { 1 } else { z.len() }; // si no está en su página, no se busca en otra
            z.iter().take(sigue).enumerate().filter(|(_, z)| !z.is_empty()).map(|(i, z)| json!({"id": m.0, "pagina": m.1 + i as i64, "color": m.3, "zonas": z})).collect::<Vec<_>>()
        })
        .collect();
    Ok(Json(json!({"marcas": marcas})))
}

// ---------------------------------------------------------------- recortes

fn recorte_json(r: &rusqlite::Row) -> rusqlite::Result<Value> {
    Ok(json!({"id": r.get::<_, i64>(0)?, "doc_id": r.get::<_, i64>(1)?, "pagina": r.get::<_, Option<i64>>(2)?, "texto": r.get::<_, String>(3)?,
              "codigos": r.get::<_, Option<String>>(9)?.unwrap_or_default().split(',').filter_map(|x| x.parse::<i64>().ok()).collect::<Vec<_>>(),
              "nota": r.get::<_, String>(4)?, "creado": r.get::<_, i64>(5)?, "titulo": r.get::<_, String>(6)?, "autores": r.get::<_, String>(7)?, "anio": r.get::<_, Option<i64>>(8)?}))
}

const RECORTES: &str = "SELECT r.id, r.doc_id, r.pagina, r.texto, r.nota, r.creado, d.titulo, firma(d.autores, d.clase, d.libro), d.anio,
    (SELECT group_concat(codigo_id) FROM recorte_codigos k WHERE k.recorte_id=r.id) FROM recortes r JOIN documentos d ON d.id=r.doc_id";

async fn recortes(State(app): St, Ruta(id): Ruta<i64>) -> J {
    let v = app
        .bd(move |c| {
            let mut v = c.prepare(&format!("{RECORTES} WHERE r.doc_id=? ORDER BY r.pagina, r.id"))?.query_map([id], recorte_json)?.collect::<Result<Vec<_>, _>>()?;
            if c.query_row("SELECT propio FROM documentos WHERE id=?", [id], |r| r.get(0)).optional()?.unwrap_or(false) {
                let sitios = sitio::de_documento(c, id, &sitio::Texto::de(c, id)?)?;
                let marcas = tiempos::de(c, id)?;
                for r in &mut v {
                    r["cuando"] = json!(r["id"].as_i64().and_then(|i| tiempos::cuando(&marcas, *sitios.get(&i)?)));
                    r["sitio"] = json!(r["id"].as_i64().and_then(|i| sitios.get(&i)));
                }
            }
            Ok(v)
        })
        .await?;
    Ok(Json(json!({"recortes": v})))
}

async fn todos_los_recortes(State(app): St) -> J {
    let v = app.bd(|c| Ok(c.prepare(&format!("{RECORTES} ORDER BY r.id DESC LIMIT 1000"))?.query_map([], recorte_json)?.collect::<Result<Vec<_>, _>>()?)).await?;
    Ok(Json(json!({"recortes": v})))
}

#[derive(Deserialize)]
struct NuevoRecorte {
    texto: String,
    #[serde(default)]
    pagina: Option<i64>,
    #[serde(default)]
    nota: String,
    #[serde(default)]
    codigos: Vec<i64>,
    /// En una entrevista, dónde está en su texto, en caracteres: la misma frase puede estar dicha dos veces.
    #[serde(default)]
    desde: Option<usize>,
    #[serde(default)]
    hasta: Option<usize>,
    /// Lo escribió la persona, no lo eligió en la página: antes de guardarlo se mira si está en el texto.
    #[serde(default)]
    comprobar: bool,
}

async fn nuevo_recorte(State(app): St, sesion: Option<Extension<crate::equipos::personas::Quien>>, Ruta(id): Ruta<i64>, Json(r): Json<NuevoRecorte>) -> J {
    let texto = r.texto.trim().to_string();
    if texto.is_empty() || texto.chars().count() > 10_000 {
        return Err(malo("El recorte debe tener entre 1 y 10 000 caracteres."));
    }
    let v = app
        .bd(move |c| {
            let d = biblioteca::obtener(c, id)?;
            let mut pagina = r.pagina;
            if r.comprobar && d.tipo == "texto" {
                match biblioteca::donde_lo_dice(c, id, &texto)? {
                    None => return Ok(json!({"no_esta": true})),
                    Some(paginas) => if !paginas.is_empty() && !pagina.is_some_and(|p| paginas.contains(&p)) { pagina = paginas.first().copied() },
                }
            }
            let suyo = if d.propio { Some(sitio::Texto::de(c, id)?) } else { None };
            if suyo.as_ref().zip(r.desde.zip(r.hasta)).is_some_and(|(t, d)| t.se_movio(&texto, d)) {
                return Err(malo("El texto de la entrevista cambió mientras la tenías abierta, y esa frase está más de una vez. Vuelve a abrirla y subráyala otra vez."));
            }
            let sitio = suyo.and_then(|t| t.situar(&texto, r.desde.zip(r.hasta)));
            c.execute("INSERT INTO recortes(doc_id, pagina, texto, nota, creado, desde, hasta) VALUES (?,?,?,?,?,?,?)", params![id, pagina, texto, r.nota.trim(), ahora(), sitio.map(|s| s.0), sitio.map(|s| s.1)])?;
            let n = c.last_insert_rowid();
            crate::codigos::poner_por(c, n, &r.codigos, &super::codificacion::nombre(&sesion))?;
            let mut v = c.query_row(&format!("{RECORTES} WHERE r.id=?"), [n], recorte_json)?;
            v["cuando"] = json!(sitio.and_then(|s| tiempos::cuando(&tiempos::de(c, id).ok()?, s)));
            Ok(json!({"recorte": v}))
        })
        .await?;
    Ok(Json(v))
}

async fn editar_recorte(State(app): St, Ruta(id): Ruta<i64>, Json(b): Json<Value>) -> J {
    let nota: String = b["nota"].as_str().unwrap_or("").trim().chars().take(5000).collect();
    if app.bd(move |c| Ok(c.execute("UPDATE recortes SET nota=? WHERE id=?", params![nota, id])?)).await? == 0 {
        return Err(no_existe("No existe ese recorte."));
    }
    Ok(Json(json!({"ok": true})))
}

async fn borrar_recorte(State(app): St, Ruta(id): Ruta<i64>) -> J {
    if app.bd(move |c| Ok(c.execute("DELETE FROM recortes WHERE id=?", [id])?)).await? == 0 {
        return Err(no_existe("No existe ese recorte."));
    }
    Ok(Json(json!({"ok": true})))
}

async fn editar(State(app): St, Ruta(id): Ruta<i64>, Json(c): Json<Cambios>) -> J {
    let d = app.bd(move |con| biblioteca::actualizar(con, id, &c)).await?;
    Ok(Json(json!({"documento": d})))
}

/// Los títulos Con Mayúsculas En Cada Palabra, y cómo quedarían escritos como una frase.
async fn titulos(State(app): St) -> J {
    let v = app
        .bd(|c| {
            let mut texto = c.prepare("SELECT resumen || char(10) || coalesce((SELECT group_concat(texto, char(10)) FROM (SELECT texto FROM pasajes WHERE doc_id=documentos.id ORDER BY orden LIMIT 60)), '') FROM documentos WHERE id=?")?;
            let mut v = vec![];
            for d in biblioteca::listar(c, &Default::default())?.into_iter().filter(|d| !d.propio) {
                let t: String = texto.query_row([d.id], |r| r.get(0))?;
                if let Some(p) = formatos::titulos::como_frase(&d.titulo, &t) {
                    v.push(json!({"id": d.id, "titulo": d.titulo, "propuesta": p}));
                }
            }
            Ok(v)
        })
        .await?;
    Ok(Json(json!({"titulos": v})))
}

#[derive(Deserialize)]
struct Titulos {
    cambios: Vec<Titulo>,
}
#[derive(Deserialize)]
struct Titulo {
    id: i64,
    titulo: String,
}

async fn poner_titulos(State(app): St, Json(b): Json<Titulos>) -> J {
    let n = app
        .bd(move |c| {
            let tx = c.unchecked_transaction()?;
            for x in &b.cambios {
                biblioteca::actualizar(&tx, x.id, &biblioteca::Cambios { titulo: Some(x.titulo.clone()), ..Default::default() })?;
            }
            tx.commit()?;
            Ok(b.cambios.len())
        })
        .await?;
    Ok(Json(json!({"cambiados": n})))
}

/// `{"usar": true}` copia los datos oficiales del DOI; `false` conserva los propios.
async fn resolver_diferencias(State(app): St, Ruta(id): Ruta<i64>, Json(b): Json<Value>) -> J {
    let usar = b["usar"].as_bool().unwrap_or(false);
    let d = app.bd(move |c| crate::decisiones::diferencias(c, id, usar)).await?;
    Ok(Json(json!({"documento": d})))
}

/// Vuelve a dejar la referencia como estaba antes de elegir, y la pregunta sin responder.
async fn deshacer_diferencias(State(app): St, Ruta(id): Ruta<i64>) -> J {
    Ok(Json(json!({"documento": app.bd(move |c| crate::decisiones::deshacer_diferencias(c, id)).await?})))
}

async fn borrar(State(app): St, Ruta(id): Ruta<i64>) -> J {
    let (archivo, voz) = app
        .bd(move |c| {
            let a: Option<String> = c.query_row("SELECT original(archivo) FROM documentos WHERE id=?", [id], |r| r.get(0)).optional()?;
            let voz = grabacion::de(c, id)?.map(|g| g.archivo).unwrap_or_default();
            biblioteca::borrar(c, id)?;
            Ok((a, voz))
        })
        .await?;
    // la grabación de una entrevista se va con ella
    grabacion::borrar_archivo(&app.datos, &voz)?;
    // el original solo se borra si es una copia guardada por RAGIS
    if let Some(a) = archivo {
        let p = PathBuf::from(&a);
        if p.starts_with(app.datos.join("originales")) {
            let _ = std::fs::remove_file(p);
        }
    }
    app.invalidar_indice();
    Ok(Json(json!({"ok": true})))
}

async fn original(State(app): St, Ruta(id): Ruta<i64>) -> Res<Response> {
    let archivo: String = app.bd(move |c| Ok(biblioteca::obtener(c, id)?.archivo)).await?;
    let p = PathBuf::from(&archivo);
    if archivo.is_empty() || !p.is_file() || !extraer::admitido(&archivo) {
        return Err(no_existe("El archivo original no está disponible."));
    }
    let bytes = tokio::fs::read(&p).await?;
    let nombre = p.file_name().map(|x| x.to_string_lossy().into_owned()).unwrap_or_else(|| "original".into());
    let tipo = match nombre.rsplit('.').next().unwrap_or("").to_lowercase().as_str() {
        "pdf" => "application/pdf",
        "docx" => "application/vnd.openxmlformats-officedocument.wordprocessingml.document",
        "odt" => "application/vnd.oasis.opendocument.text",
        "epub" => "application/epub+zip",
        "html" | "htm" | "xhtml" => "text/plain; charset=utf-8", // como texto: no se ejecuta en el navegador
        _ => "text/plain; charset=utf-8",
    };
    Ok(descarga(&nombre, tipo, bytes))
}

/// El documento entero en Markdown, con sus datos en la cabecera, para llevarlo a otro programa.
async fn en_markdown(State(app): St, Ruta(id): Ruta<i64>) -> Res<Response> {
    let d = app
        .bd(move |c| {
            biblioteca::poner_claves(c)?;
            biblioteca::obtener(c, id)
        })
        .await?;
    let ruta = PathBuf::from(&d.archivo);
    if d.archivo.is_empty() || !ruta.is_file() || !extraer::admitido(&d.archivo) {
        return Err(no_existe("El archivo original no está disponible."));
    }
    let bytes = tokio::fs::read(&ruta).await?;
    let n = d.archivo.clone();
    let texto = tokio::task::spawn_blocking(move || extraer::a_markdown(&n, &bytes)).await.map_err(|e| malo(e.to_string()))?.map_err(malo)?;
    let nombre = if d.clave.is_empty() { format!("documento-{id}") } else { d.clave.clone() };
    Ok(descarga(&format!("{nombre}.md"), "text/markdown; charset=utf-8", format!("{}{}", crate::obsidian::cabecera(&d), crate::texto::separar_frontmatter(&texto).1)))
}

async fn etiquetas(State(app): St) -> J {
    let e = app.bd(|c| Ok(biblioteca::etiquetas(c)?)).await?;
    Ok(Json(json!({"etiquetas": e.into_iter().map(|(t, n)| json!({"etiqueta": t, "n": n})).collect::<Vec<_>>()})))
}

#[derive(Deserialize)]
struct QueCuenta {
    #[serde(default)]
    etiqueta: String,
    #[serde(default)]
    tipo: String,
}

async fn cifras(State(app): St, Query(q): Query<QueCuenta>) -> J {
    Ok(Json(app.bd(move |c| crate::cifras::calcular(c, &q.etiqueta, &q.tipo)).await?))
}

#[derive(Deserialize)]
struct NuevaRef {
    #[serde(default)]
    doi: String,
    referencia: Option<Referencia>,
}

async fn nueva_referencia(State(app): St, Json(n): Json<NuevaRef>) -> J {
    let (r, origen) = match n.referencia {
        Some(r) if !r.titulo.trim().is_empty() => (r, "manual"),
        // en la misma casilla se puede escribir un ISBN, un PMID o un número de arXiv
        _ if crate::identificar::leer(&n.doi).is_some_and(|x| !x.starts_with("url:")) => {
            let otro = crate::identificar::leer(&n.doi).unwrap_or_default();
            let i = literatura::ficha::identificador(&crate::identificar::ids("", &otro)).ok_or_else(|| malo("Ese identificador no vale."))?;
            let f = literatura::ficha::obtener(&app.fuentes, &app.cred(), &i).await.map_err(externo)?;
            (Referencia { otro_id: otro, ..f.referencia }, "identificador")
        }
        _ if !n.doi.trim().is_empty() => (literatura::por_doi(&app.fuentes, &app.cred(), &n.doi).await.map_err(externo)?, "doi"),
        _ => return Err(malo("Indica un DOI o al menos el título de la referencia.")),
    };
    let r2 = r.clone();
    let res = app.bd(move |c| biblioteca::guardar_referencia(c, &r2, origen)).await?;
    Ok(Json(json!({"resultado": res, "referencia": r})))
}

async fn consultar_doi(State(app): St, Json(b): Json<Value>) -> J {
    let doi = b["doi"].as_str().unwrap_or("").to_string();
    let r = literatura::por_doi(&app.fuentes, &app.cred(), &doi).await.map_err(externo)?;
    let d = r.doi.clone();
    let en = app.bd(move |c| Ok(c.query_row("SELECT id FROM documentos WHERE lower(doi)=?", [d], |f| f.get::<_, i64>(0)).optional()?)).await?;
    Ok(Json(json!({"referencia": r, "en_biblioteca": en})))
}

async fn estadisticos(State(app): St, Ruta(id): Ruta<i64>) -> J {
    let v = app
        .bd(move |c| {
            biblioteca::obtener(c, id)?;
            let ps = biblioteca::pasajes_de(c, id)?;
            let v = analisis::estadisticos(&ps);
            Ok(json!({"resumen": analisis::resumen_estadisticos(&v), "estadisticos": v, "cuentas": repaso::de_pasajes(&ps), "senales": repaso::transparencia::mirar(&ps)}))
        })
        .await?;
    Ok(Json(v))
}

async fn relacionados(State(app): St, Ruta(id): Ruta<i64>) -> J {
    let ind = busqueda::indice(&app).await?;
    let rel = analisis::relacionados(&ind, id, 30);
    let v = app
        .bd(move |c| {
            let mut v = vec![];
            for (d, s) in rel {
                // lo propio (entrevistas…) no se ofrece junto a la literatura
                if let Some(doc) = biblioteca::obtener(c, d).ok().filter(|x| !x.propio && v.len() < 8) {
                    v.push(json!({"id": d, "titulo": doc.titulo, "autores": doc.autores, "anio": doc.anio, "similitud": (s * 100.0).round() / 100.0}));
                }
            }
            Ok(v)
        })
        .await?;
    Ok(Json(json!({"relacionados": v, "aviso": if ind.is_empty() { Some("Aún no hay vectores: espera a que terminen de generarse.") } else { None }})))
}
