//! Códigos, memos y datos propios.
use super::citas::{documento, Papel};
use super::{codificacion::nombre, descarga, J, St, SUBIDA};
use crate::codigos::{self, corregir, historia, propios, refi, salida, traer, Ficha, Filtro, Memo};
use crate::entrevistas::{subtitulos, tiempos};
use crate::equipos::personas::Quien as Sesion;
use crate::estado::App;
use crate::extraer;
use crate::util::{malo, no_existe, Res};
use axum::{
    extract::{DefaultBodyLimit, Multipart, Path as Ruta, Query, State},
    response::Response,
    routing::{get, post, put},
    Extension, Json, Router,
};
use serde::Deserialize;
use serde_json::{json, Value};
use std::sync::Arc;

pub fn rutas() -> Router<Arc<App>> {
    Router::new()
        .route("/api/codigos", get(lista).post(crear))
        .route("/api/codigos/{id}", put(editar).delete(borrar))
        .route("/api/codigos/{id}/unir", post(unir))
        .route("/api/codigos/tabla", get(tabla))
        .route("/api/codigos/recortes", get(recortes))
        .route("/api/codigos/exportar", get(exportar))
        .route("/api/codigos/libro", get(libro))
        .route("/api/recortes/{id}/codigos", put(poner))
        .route("/api/memos", get(memos).post(crear_memo))
        .route("/api/memos/exportar", get(exportar_memos))
        .route("/api/memos/{id}", put(editar_memo).delete(borrar_memo))
        .route("/api/propios", post(guardar_propio))
        .route("/api/propios/{id}/texto", get(texto_de).put(corregir))
        .route("/api/propios/leer", post(leer_propio).layer(DefaultBodyLimit::max(SUBIDA)))
        .route("/api/propios/proyecto", post(traer_proyecto).layer(DefaultBodyLimit::max(SUBIDA)))
        .route("/api/propios/proyecto/mirar", post(mirar_proyecto).layer(DefaultBodyLimit::max(SUBIDA)))
        .route("/api/propios/revisar", post(revisar_propio))
}

async fn lista(State(app): St) -> J {
    let (c, sin) = app.bd(|c| Ok((codigos::codigos(c)?, c.query_row("SELECT count(*) FROM recortes WHERE id NOT IN (SELECT recorte_id FROM recorte_codigos)", [], |r| r.get::<_, i64>(0))?))).await?;
    Ok(Json(json!({"codigos": c, "sin_codigo": sin})))
}

/// Por qué se cambia el libro de códigos, si se dice: queda en su historia.
#[derive(Deserialize, Default)]
struct Porque {
    #[serde(default)]
    porque: String,
}

#[derive(Deserialize)]
struct Cambio {
    #[serde(flatten)]
    ficha: Ficha,
    #[serde(flatten)]
    motivo: Porque,
}

const PESA: &str = "Ese proyecto pesa más de 300 MB. Casi todo suele ser audio, vídeo o imágenes, que RAGIS no trae: en el otro programa, haz una copia del proyecto sin ellos y expórtala.";

type Sesiones = Option<Extension<Sesion>>;

fn quien(s: &Sesiones, m: Porque) -> historia::Quien {
    historia::Quien { persona: nombre(s), porque: m.porque }
}

async fn crear(State(app): St, sesion: Sesiones, Json(f): Json<Cambio>) -> J {
    let q = quien(&sesion, f.motivo);
    let id = app.bd(move |c| historia::guardar(c, None, &f.ficha, &q)).await?;
    Ok(Json(json!({"id": id})))
}

async fn editar(State(app): St, sesion: Sesiones, Ruta(id): Ruta<i64>, Json(f): Json<Cambio>) -> J {
    let q = quien(&sesion, f.motivo);
    app.bd(move |c| historia::guardar(c, Some(id), &f.ficha, &q)).await?;
    Ok(Json(json!({"ok": true})))
}

async fn borrar(State(app): St, sesion: Sesiones, Ruta(id): Ruta<i64>, m: Option<Json<Porque>>) -> J {
    let q = quien(&sesion, m.map(|m| m.0).unwrap_or_default());
    app.bd(move |c| historia::borrar(c, id, &q)).await?;
    Ok(Json(json!({"ok": true})))
}

async fn unir(State(app): St, sesion: Sesiones, Ruta(id): Ruta<i64>, Json(b): Json<Value>) -> J {
    let q = quien(&sesion, Porque { porque: b["porque"].as_str().unwrap_or("").into() });
    let a = b["a"].as_i64().ok_or_else(|| malo("Indica con qué código unirlo."))?;
    app.bd(move |c| historia::unir(c, id, a, &q)).await?;
    Ok(Json(json!({"ok": true})))
}

async fn tabla(State(app): St, Query(f): Query<Filtro>) -> J {
    let t = app.bd(move |c| codigos::tabla(c, &f.ambito)).await?;
    Ok(Json(json!(t)))
}

async fn recortes(State(app): St, Query(f): Query<Filtro>) -> J {
    let v = app.bd(move |c| codigos::recortes(c, &f)).await?;
    Ok(Json(json!({"recortes": v})))
}

#[derive(Deserialize)]
struct Poner {
    codigos: Vec<i64>,
}

async fn poner(State(app): St, sesion: Sesiones, Ruta(id): Ruta<i64>, Json(p): Json<Poner>) -> J {
    app.bd(move |c| {
        let tx = c.transaction()?;
        codigos::poner_por(&tx, id, &p.codigos, &nombre(&sesion))?;
        Ok(tx.commit()?)
    })
    .await?;
    Ok(Json(json!({"ok": true})))
}

#[derive(Deserialize)]
struct Exportar {
    /// csv | tabla | qdpx; el libro de códigos y los memos, csv | docx | odt | md | tex
    formato: String,
    #[serde(default)]
    ambito: String,
    #[serde(default)]
    idioma: String,
}

async fn exportar(State(app): St, Query(e): Query<Exportar>) -> Res<Response> {
    let a = e.ambito.clone();
    Ok(match e.formato.as_str() {
        "csv" => descarga("recortes-con-codigos.csv", "text/csv; charset=utf-8", app.bd(move |c| codigos::a_csv(c, &Filtro { ambito: a, ..Default::default() })).await?),
        "tabla" => descarga("codigos-por-documento.csv", "text/csv; charset=utf-8", app.bd(move |c| codigos::tabla_csv(c, &a)).await?),
        "qdpx" => descarga("codigos.qdpx", "application/zip", app.bd(move |c| refi::proyecto(c, "RAGIS", &a)).await?.bytes),
        _ => return Err(malo("Formato no válido.")),
    })
}

async fn libro(State(app): St, Query(e): Query<Exportar>) -> Res<Response> {
    let en = e.idioma == "en";
    let v = app.bd(move |c| salida::libro(c, &e.ambito)).await?;
    let (nombre, titulo) = if en { ("codebook", "Codebook") } else { ("libro-de-codigos", "Libro de códigos") };
    if e.formato == "csv" {
        return Ok(descarga(&format!("{nombre}.csv"), "text/csv; charset=utf-8", salida::libro_csv(&v, en)));
    }
    documento(&app, Papel { nombre, titulo, apaisado: true, en }, &salida::libro_en_bloques(&v, en), &e.formato).await
}

// ---------------------------------------------------------------- memos

async fn exportar_memos(State(app): St, Query(e): Query<Exportar>) -> Res<Response> {
    let en = e.idioma == "en";
    if e.formato == "csv" {
        return Ok(descarga("memos.csv", "text/csv; charset=utf-8", app.bd(move |c| salida::memos_csv(c, en)).await?));
    }
    let b = app.bd(move |c| salida::memos_en_bloques(c, en)).await?;
    documento(&app, Papel { nombre: "memos", titulo: if en { "Analytic memos" } else { "Memos del análisis" }, apaisado: false, en }, &b, &e.formato).await
}

async fn memos(State(app): St) -> J {
    Ok(Json(json!({"memos": app.bd(|c| Ok(codigos::memos(c)?)).await?})))
}

async fn crear_memo(State(app): St, Json(m): Json<Memo>) -> J {
    Ok(Json(json!({"id": app.bd(move |c| codigos::guardar_memo(c, None, &m)).await?})))
}

async fn editar_memo(State(app): St, Ruta(id): Ruta<i64>, Json(m): Json<Memo>) -> J {
    Ok(Json(json!({"id": app.bd(move |c| codigos::guardar_memo(c, Some(id), &m)).await?})))
}

async fn borrar_memo(State(app): St, Ruta(id): Ruta<i64>) -> J {
    match app.bd(move |c| Ok(c.execute("DELETE FROM memos WHERE id=?", [id])?)).await? {
        0 => Err(no_existe("No existe ese memo.")),
        _ => Ok(Json(json!({"ok": true}))),
    }
}

// ---------------------------------------------------------------- datos propios

/// Saca el texto de una transcripción sin guardar nada: el archivo no se queda en RAGIS.
async fn leer_propio(mut m: Multipart) -> J {
    let campo = m.next_field().await.map_err(super::mal_subido)?.ok_or_else(|| malo("No llegó ningún archivo."))?;
    let nombre = crate::importar::limpiar_nombre(campo.file_name().unwrap_or("archivo"));
    let bytes = campo.bytes().await.map_err(super::mal_subido)?;
    let titulo = nombre.rsplit_once('.').map(|x| x.0).unwrap_or(&nombre).replace(['_', '-'], " ");
    // un .srt o un .vtt trae quién habla y cuándo; hay quien los guarda como .txt
    if subtitulos::es_de_tiempos(&nombre) || (nombre.to_lowercase().ends_with(".txt") && subtitulos::leer(&bytes).is_ok_and(|x| x.frases.len() > 1)) {
        let leido = tokio::task::spawn_blocking(move || subtitulos::leer(&bytes)).await.map_err(|e| malo(e.to_string()))?.map_err(malo)?;
        let t = tiempos::componer(&leido.frases);
        let voces: std::collections::BTreeSet<&str> = leido.frases.iter().map(|f| f.quien.as_str()).filter(|q| !q.is_empty()).collect();
        let dura = leido.frases.iter().map(|f| f.fin).max();
        return Ok(Json(json!({"titulo": titulo, "texto": t.texto, "marcas": t.marcas, "voces": voces, "dura": dura, "frases": leido.frases.len(),
            "avisos": {"sin_tiempo": leido.sin_tiempo, "hacia_atras": leido.hacia_atras, "solapadas": leido.solapadas, "repetidas": leido.repetidas}})));
    }
    let n2 = nombre.clone();
    let texto = tokio::task::spawn_blocking(move || extraer::a_texto(&n2, &bytes)).await.map_err(|e| malo(e.to_string()))?.map_err(malo)?;
    Ok(Json(json!({"titulo": titulo, "texto": texto})))
}

async fn mirar_proyecto(State(app): St, sesion: Sesiones, m: Multipart) -> J {
    de_proyecto(&app, m, &sesion, true).await
}

async fn traer_proyecto(State(app): St, sesion: Sesiones, m: Multipart) -> J {
    let x = de_proyecto(&app, m, &sesion, false).await?;
    app.invalidar_indice();
    app.hay_vectores_pendientes.notify_one();
    Ok(x)
}

/// Un proyecto de otro programa. `probar`: solo dice qué traería.
async fn de_proyecto(app: &Arc<App>, mut m: Multipart, sesion: &Sesiones, probar: bool) -> J {
    let mal = |e: axum::extract::multipart::MultipartError| if e.status() == axum::http::StatusCode::PAYLOAD_TOO_LARGE { malo(PESA) } else { super::mal_subido(e) };
    let mut e = traer::Encargo { quien: nombre(sesion), probar, sin_biblioteca: sesion.as_ref().is_some_and(|s| !s.puede("biblioteca")), ..Default::default() };
    while let Some(campo) = m.next_field().await.map_err(mal)? {
        if campo.name() == Some("elige") {
            e.elige = serde_json::from_str(&campo.text().await.map_err(mal)?).map_err(|_| malo("No se entiende qué hacer con cada texto."))?;
            continue;
        }
        let bytes = campo.bytes().await.map_err(mal)?;
        return Ok(Json(json!(app.bd(move |c| traer::traer(c, &bytes, &e)).await?)));
    }
    Err(malo("No llegó ningún archivo."))
}

#[derive(Deserialize)]
struct Propio {
    #[serde(default)]
    titulo: String,
    texto: String,
    #[serde(default)]
    etiquetas: String,
    #[serde(default)]
    cambios: Vec<propios::Cambio>,
    /// De un .srt o un .vtt: el texto como se leyó y el minuto de cada frase.
    #[serde(default)]
    tiempos: Option<tiempos::Tiempos>,
}

/// Propone qué nombres y datos personales cambiar. No guarda nada.
async fn revisar_propio(State(app): St, Json(p): Json<Propio>) -> J {
    let t = app.tareas.nueva("Buscar datos personales en el texto");
    let (app2, t2) = (app.clone(), t.clone());
    tokio::spawn(async move {
        let (cambios, con_ia) = propios::buscar(&app2, &p.texto, &t2).await;
        let n = cambios.len();
        t2.terminar(json!({"cambios": cambios, "con_ia": con_ia}), format!("{n} datos para revisar"));
    });
    Ok(Json(json!({"tarea": t.id})))
}

async fn texto_de(State(app): St, Ruta(id): Ruta<i64>) -> J {
    Ok(Json(json!(app.bd(move |c| corregir::leer(c, id)).await?)))
}

#[derive(Deserialize)]
struct Corregido {
    texto: String,
    huella: String,
    /// Nombres y otros datos que cambiar en todo el texto.
    #[serde(default)]
    cambios: Vec<propios::Cambio>,
}

async fn corregir(State(app): St, sesion: Sesiones, Ruta(id): Ruta<i64>, Json(x): Json<Corregido>) -> J {
    let hecho = app.bd(move |c| {
        // el aviso de un recorte que desaparece le diría qué subrayó la primera persona
        if codigos::segunda::a_ciegas(c, id, &nombre(&sesion))? {
            return Err(crate::util::malo("Estás codificando esta entrevista a ciegas: corrígela cuando se comparen, o pídeselo a otra persona."));
        }
        corregir::corregir(c, id, &propios::aplicar(&x.texto, &x.cambios), &x.huella)
    });
    let hecho = hecho.await?;
    app.invalidar_indice();
    app.hay_vectores_pendientes.notify_one();
    Ok(Json(json!(hecho)))
}

async fn guardar_propio(State(app): St, Json(p): Json<Propio>) -> J {
    let id = app.bd(move |c| {
        let Some(t) = p.tiempos.filter(|t| !t.marcas.is_empty()) else { return propios::guardar(c, &p.titulo, &propios::aplicar(&p.texto, &p.cambios), &p.etiquetas) };
        let tx = c.transaction()?;
        let id = propios::guardar_con_tiempos(&tx, (&p.titulo, &p.texto, &p.etiquetas), &p.cambios, &t)?;
        tx.commit()?;
        Ok(id)
    });
    let id = id.await?;
    app.invalidar_indice();
    app.hay_vectores_pendientes.notify_one();
    Ok(Json(json!({"id": id})))
}
