//! Búsqueda en la biblioteca y Preguntar (de una vez o por partes).
use super::{evento, ids, J, St};
use crate::{a_fondo, agente::{self, Canal}, busqueda};
use crate::estado::App;
use crate::juez::{self, Veredicto};
use crate::preguntar::{self, Frase, Respuesta};
use crate::tareas::TODAS;
use crate::util::{externo, malo, no_existe, Fallo, Res};
use axum::{
    extract::{Path as Ruta, Query, State},
    response::sse::{Event, KeepAlive, Sse},
    routing::{get, post},
    Json, Router,
};
use futures_util::{Stream, StreamExt};
use serde::Deserialize;
use serde_json::{json, Value};
use std::convert::Infallible;
use std::sync::Arc;
use std::time::Instant;
use tokio::sync::mpsc;

pub fn rutas() -> Router<Arc<App>> {
    Router::new()
        .route("/api/buscar", get(buscar))
        .route("/api/preguntar", post(preguntar_json))
        .route("/api/preguntar/flujo", post(preguntar_flujo))
        .route("/api/preguntar/a-fondo", post(preguntar_a_fondo))
        .route("/api/preguntas", get(historial))
        .route("/api/preguntas/{id}", get(conversacion).delete(borrar_pregunta))
        .route("/api/apoyo", post(apoyo))
        .route("/api/verificar", post(verificar))
}

#[derive(Deserialize)]
struct Busca {
    q: String,
    #[serde(default)]
    k: Option<usize>,
    #[serde(default)]
    docs: String,
}

async fn buscar(State(app): St, Query(b): Query<Busca>) -> J {
    let r = busqueda::buscar_palabras(&app, &b.q, b.k.unwrap_or(20).clamp(1, 100), Some(ids(&b.docs)), 5).await?;
    Ok(Json(serde_json::to_value(r).unwrap_or_default()))
}

#[derive(Deserialize, Default)]
pub struct Pregunta {
    pub pregunta: String,
    #[serde(default)]
    pub documentos: Vec<i64>,
    /// Pregunta anterior de la que sigue esta.
    #[serde(default)]
    pub sigue: Option<i64>,
    /// «rapida»: una sola búsqueda. Si no, como agente.
    #[serde(default)]
    pub modo: Option<String>,
    /// El plan, si la persona lo corrigió: una pregunta por parte.
    #[serde(default)]
    pub plan: Vec<String>,
    /// Buscar también en las bases de literatura lo que la biblioteca no conteste.
    #[serde(default)]
    pub fuera: bool,
}

/// Todo el recorrido de una pregunta: entenderla, contestarla (con el ciclo del agente o de una vez) y guardarla.
pub async fn responder(app: &Arc<App>, p: Pregunta) -> Res<Value> {
    recorrer(app, p, &Canal::default()).await.map(|v| v.unwrap_or_default())
}

/// `Ok(None)`: el navegador cerró la conexión a medias.
async fn recorrer(app: &Arc<App>, p: Pregunta, canal: &Canal) -> Res<Option<Value>> {
    let pregunta = preguntar::validar(&p.pregunta)?;
    let plan = agente::plan_dado(&p.plan)?;
    let inicio = Instant::now();
    let ia = app.ia("Responder preguntas con los artículos de la biblioteca");
    // una pregunta de seguimiento se reescribe para que se entienda sola
    let (mut hilo, mut entendida, mut privada) = (None, None, false);
    if let Some(anterior) = p.sigue {
        let (raiz, previas, propias) = app
            .bd(move |c| {
                let raiz = preguntar::raiz_del_hilo(c, anterior)?.ok_or_else(|| no_existe("No existe la pregunta anterior."))?;
                let propias: bool = c.query_row("SELECT EXISTS(SELECT 1 FROM preguntas WHERE con_propios=1 AND (id=?1 OR hilo=?1))", [raiz], |r| r.get(0))?;
                Ok((raiz, preguntar::hilo(c, raiz)?, propias))
            })
            .await?;
        (hilo, privada) = (Some(raiz), propias);
        // un plan escrito a mano ya se entiende solo
        if plan.is_empty() {
            entendida = Some(preguntar::reformular(&ia, &previas, &pregunta).await).filter(|n| *n != pregunta);
        }
    }
    // reducir el plan a una parte es hacer otra pregunta: se dice cuál se contestó
    if let [una] = &plan[..] {
        entendida = Some(una.clone()).filter(|n| *n != pregunta);
    }
    let consulta = entendida.clone().unwrap_or_else(|| pregunta.clone());
    let recorre = preguntar::exige_recorrer(&consulta);
    if !canal.decir("entendida", json!({"entendida": entendida, "recorre_todo": recorre})).await {
        return Ok(None);
    }
    let pedido = agente::Pedido { pregunta: consulta, documentos: p.documentos, agente: p.modo.as_deref() != Some("rapida"), plan, fuera: p.fuera, privada };
    let Some(h) = agente::contestar(app, &ia, &pedido, canal).await? else { return Ok(None) };
    let (m, r1) = (h.marcha, |x: f64| (x * 10.0).round() / 10.0);
    let segundos = r1(inicio.elapsed().as_secs_f64());
    let tiempos = json!({"busqueda_s": r1(m.busqueda_s), "primera_s": m.primera.map(r1), "carga_s": m.metricas.carga_s, "lectura_s": m.metricas.lectura_s, "redaccion_s": m.metricas.redaccion_s,
                         "tokens": m.metricas.tokens, "verificacion_s": r1(m.verificacion_s)});
    // cómo se entendió se guarda con la respuesta: al volver a abrirla se tiene que ver qué se contestó
    let detalle = match (&entendida, h.detalle) {
        (Some(e), d) => {
            let mut d = d.unwrap_or_else(|| json!({}));
            d["entendida"] = json!(e);
            Some(d)
        }
        (None, d) => d,
    };
    let analiza = detalle.as_ref().is_some_and(|d| d["agente"]["hallazgos"].as_array().into_iter().flatten().any(|x| x["herramienta"] == "analisis"));
    let (modelo, documentos) = (ia.modelo_chat.clone(), pedido.documentos);
    let mut v = app
        .bd(move |c| {
            let tx = c.transaction()?;
            let v = preguntar::guardar(&tx, &Respuesta { pregunta: &pregunta, entendida: entendida.as_deref(), respuesta: &h.respuesta, fuentes: &h.fuentes, frases: &h.frases, segundos, modelo: &modelo, hilo, documentos: &documentos, detalle: detalle.as_ref() })?;
            // lleva cifras de los datos del estudio: solo la ve quien puede verlos
            if analiza {
                tx.execute("UPDATE preguntas SET con_propios=1 WHERE id=?", [v["id"].as_i64()])?;
            }
            tx.commit()?;
            Ok(v)
        })
        .await?;
    v["aviso"] = json!(h.aviso);
    v["tiempos"] = tiempos;
    v["reintentos"] = json!(m.reintentos);
    v["recorre_todo"] = json!(recorre);
    v["parecido"] = json!(h.parecido);
    Ok(Some(v))
}

async fn preguntar_json(State(app): St, Json(p): Json<Pregunta>) -> J {
    Ok(Json(responder(&app, p).await?))
}

/// Preguntar por partes (Server-Sent Events): «entendida», «fuentes», «texto» por cada trozo, «frases» al acabar de redactar,
/// «frase» por cada una ya comprobada y «fin» con la respuesta definitiva; «error» si algo falla. Si el agente busca otra vez,
/// «paso» y vuelta a empezar; si reparte la pregunta, «plan», «parte» y «avance» en vez de los trozos.
/// Siempre, «fase» cuando de verdad cambia lo que hace y «hecho» al acabar cada paso, con lo que tardó y lo que encontró.
async fn preguntar_flujo(State(app): St, Json(p): Json<Pregunta>) -> Res<Sse<impl Stream<Item = Result<Event, Infallible>>>> {
    preguntar::validar(&p.pregunta)?;
    agente::plan_dado(&p.plan)?;
    let (tx, rx) = mpsc::channel(64);
    tokio::spawn(async move {
        let canal = Canal(Some(tx.clone()));
        // si quien preguntó se va, se deja todo donde esté: el modelo, las búsquedas y lo que fuera a salir a internet
        let hecho = tokio::select! {
            x = recorrer(&app, p, &canal) => x,
            () = tx.closed() => return,
        };
        match hecho {
            Ok(Some(v)) => canal.decir("fin", v).await,
            Ok(None) => false,
            Err(Fallo(_, e)) => canal.decir("error", json!({"error": e})).await,
        };
    });
    let flujo = tokio_stream::wrappers::ReceiverStream::new(rx).map(|(n, d)| Ok::<_, Infallible>(evento(n, d)));
    Ok(Sse::new(flujo).keep_alive(KeepAlive::default()))
}

#[derive(Deserialize, Default)]
#[serde(default)]
struct AFondo {
    pregunta: String,
    documentos: Vec<i64>,
    /// Cuántos artículos leer como mucho.
    maximo: Option<usize>,
}

/// Recorre los artículos uno a uno: tarda minutos, así que va como tarea y la respuesta queda guardada.
async fn preguntar_a_fondo(State(app): St, Json(p): Json<AFondo>) -> J {
    let pregunta = preguntar::validar(&p.pregunta)?;
    let pedido = a_fondo::Pedido { maximo: a_fondo::maximo(p.maximo)?, documentos: p.documentos, pregunta: pregunta.clone() };
    let tarea = app.tareas.nueva(format!("Preguntar a fondo: «{}»", pregunta.chars().take(60).collect::<String>()));
    let (app2, t) = (app.clone(), tarea.clone());
    tokio::spawn(tarea.clone().con_fases(TODAS, async move {
        match a_fondo::responder(&app2, pedido, || t.cancelada(), |i, n, m| t.avanzar(i, n, m)).await {
            Ok(Some(v)) => {
                crate::usos::anotar(&app2, a_fondo::TAREA, &pregunta.chars().take(120).collect::<String>()).await;
                t.terminar(json!({"pregunta": v["id"]}), "Listo");
            }
            Ok(None) => t.terminar(json!(null), ""), // la paró la persona
            Err(e) => t.fallar(e.1),
        }
    }));
    Ok(Json(json!({"tarea": tarea.json()})))
}

/// Cuántas se dan de una vez.
const POR_PAGINA: i64 = 100;

#[derive(Deserialize, Default)]
struct Desde {
    /// Las de antes de esta.
    #[serde(default)]
    antes: Option<i64>,
}

async fn guardadas(app: &Arc<App>, cuales: preguntar::Guardadas) -> Res<Vec<Value>> {
    let mut h = app.bd(move |c| Ok(preguntar::historial(c, cuales)?)).await?;
    for x in &mut h {
        x["entendida"] = x["detalle"]["entendida"].clone();
    }
    Ok(h)
}

async fn historial(State(app): St, Query(d): Query<Desde>) -> J {
    let h = guardadas(&app, preguntar::Guardadas::Ultimas(POR_PAGINA, d.antes)).await?;
    Ok(Json(json!({"hay_mas": h.len() as i64 == POR_PAGINA, "preguntas": h})))
}

/// La conversación de una pregunta: la dirección guardada de una antigua también se abre.
pub(super) async fn conversacion(State(app): St, Ruta(id): Ruta<i64>) -> J {
    let h = guardadas(&app, preguntar::Guardadas::DelHilo(id)).await?;
    if h.is_empty() {
        return Err(no_existe("No existe esa pregunta."));
    }
    Ok(Json(json!({"preguntas": h})))
}

async fn borrar_pregunta(State(app): St, Ruta(id): Ruta<i64>) -> J {
    let n = app
        .bd(move |c| {
            // si era la primera de un hilo, la siguiente pasa a serlo
            let siguiente: Option<i64> = c.query_row("SELECT min(id) FROM preguntas WHERE hilo=?", [id], |r| r.get(0))?;
            if let Some(s) = siguiente {
                c.execute("UPDATE preguntas SET hilo=CASE WHEN id=?1 THEN NULL ELSE ?1 END WHERE hilo=?2", [s, id])?;
            }
            Ok(c.execute("DELETE FROM preguntas WHERE id=?", [id])?)
        })
        .await?;
    if n == 0 {
        return Err(no_existe("No existe esa pregunta."));
    }
    Ok(Json(json!({"ok": true})))
}

#[derive(Deserialize)]
struct Apoyo {
    frase: String,
    #[serde(default)]
    documentos: Vec<i64>,
}

/// ¿Qué dice tu biblioteca de esta frase? Los pasajes más cercanos, cada uno con su veredicto.
async fn apoyo(State(app): St, Json(a): Json<Apoyo>) -> J {
    let frase = preguntar::sin_citas(a.frase.trim());
    if frase.chars().count() < 12 {
        return Err(malo("Escribe una frase completa."));
    }
    let r = busqueda::buscar(&app, &frase, 6, Some(a.documentos), 2).await?;
    let ia = app.ia("Responder preguntas con los artículos de la biblioteca");
    let mut sal = vec![];
    for e in &r.encontrados {
        let j = juez::juzgar(&ia, &frase, &[juez::Pieza { de: &juez::obra(&e.pasaje.titulo, &e.pasaje.autores, e.pasaje.anio), texto: &e.pasaje.texto }]).await.map_err(externo)?;
        let mut v = serde_json::to_value(e).unwrap_or_default();
        v["veredicto"] = json!(j.veredicto);
        v["motivo"] = json!(j.motivo);
        v["apoyo"] = json!(j.apoyo);
        sal.push(v);
    }
    let orden = |v: &Value| match v["veredicto"].as_str() {
        Some("respalda") => 0,
        Some("contradice") => 1,
        _ => 2,
    };
    sal.sort_by_key(orden);
    if !sal.is_empty() {
        crate::usos::anotar(&app, "Buscar en la biblioteca respaldo o contradicción para una frase", "").await;
    }
    let n = |x: Veredicto| sal.iter().filter(|v| v["veredicto"] == x.id()).count();
    Ok(Json(json!({"respalda": n(Veredicto::Respalda), "contradice": n(Veredicto::Contradice), "pasajes": sal, "aviso": r.aviso})))
}

#[derive(Deserialize)]
struct Verificar {
    texto: String,
    pasajes: Vec<String>,
}

/// Un texto con citas [n] contra los pasajes dados. No corrige: solo informa.
async fn verificar(State(app): St, Json(v): Json<Verificar>) -> J {
    let frases = informar(&app, &v.texto, &v.pasajes).await.map_err(externo)?;
    Ok(Json(json!({"frases": frases, "recuento": preguntar::contar(&frases)})))
}

pub async fn informar(app: &Arc<App>, texto: &str, pasajes: &[String]) -> Result<Vec<Frase>, String> {
    let refs: Vec<&str> = pasajes.iter().map(String::as_str).collect();
    let ia = app.ia("Responder preguntas con los artículos de la biblioteca");
    let mut frases = preguntar::frases(texto, refs.len());
    for f in frases.iter_mut().filter(|f| f.estado == "sin_comprobar") {
        let citados: Vec<juez::Pieza> = f.citas.iter().map(|&c| refs[c - 1].into()).collect();
        let j = juez::juzgar(&ia, &preguntar::sin_citas(&f.texto), &citados).await?;
        f.estado = j.veredicto.id().into();
        f.motivo = j.motivo;
        f.apoyo = Some(preguntar::Apoyo { fuente: f.citas[j.pasaje.min(f.citas.len() - 1)], texto: j.apoyo });
    }
    Ok(frases)
}
