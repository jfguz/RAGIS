//! Preguntar a la literatura abierta: qué se mandaría a cada base (sin mandarlo), la respuesta por partes, y lo que se guarda.
use super::literatura::{armar, correr, BuscaLit};
use super::{descarga, evento, preguntas, J, St};
use crate::abierta::{self, balance, consulta, leer, matriz, redactar, salida, tablas, texto, Estudio, TAREA};
use crate::agente::Canal;
use crate::estado::App;
use crate::ia::Ia;
use crate::literatura::{EstadoFuente, Fuente};
use crate::preguntar;
use crate::util::{externo, malo, Fallo, Res};
use axum::{
    extract::{Path as Ruta, Query, State},
    response::{
        sse::{Event, KeepAlive, Sse},
        Response,
    },
    routing::{get, post, put},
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
        .route("/api/abierta", get(listar))
        .route("/api/abierta/preparar", post(preparar))
        .route("/api/abierta/flujo", post(flujo))
        .route("/api/abierta/leer", post(leer_uno))
        .route("/api/abierta/{id}", get(abrir).delete(borrar))
        .route("/api/abierta/{id}/estudios/{n}", put(revisar))
        .route("/api/abierta/{id}/exportar", get(exportar))
        .route("/api/abierta/{id}/matriz", post(llevar))
}

/// Cuántos estudios se leen si no se dice otra cosa. Cada uno son unos segundos de modelo.
const LEER: usize = 20;
/// De cuántos resúmenes que no responden se mira además su texto abierto.
const CON_TEXTO: usize = 5;

#[derive(Deserialize, Default, Clone)]
#[serde(default)]
struct Pedido {
    pregunta: String,
    /// Lo que la persona dejó escrito. Sin consulta, la propone el modelo.
    consulta: String,
    en: String,
    afirmacion: String,
    si_no: Option<bool>,
    /// Bases separadas por comas; vacío, las de Ajustes.
    fuentes: String,
    paises: String,
    idiomas: String,
    desde: Option<i64>,
    hasta: Option<i64>,
    cuantos: Option<usize>,
    /// Vio lo que se manda y a quién, y lo acepta.
    acepta: bool,
}

impl Pedido {
    /// Se espera a todas las bases: la búsqueda se va a contar en un artículo, y una base lenta también es de las aceptadas.
    fn busca(&self) -> BuscaLit {
        BuscaLit { q: self.consulta.clone(), fuentes: self.fuentes.clone(), paises: self.paises.clone(), idiomas: self.idiomas.clone(), desde: self.desde, hasta: self.hasta, preprints: true, por_fuente: Some(40), sin_gracia: true, ..Default::default() }
    }
}

fn cerrada(app: &App) -> Option<&'static str> {
    let p = app.proyecto.read().unwrap_or_else(|e| e.into_inner());
    abierta::cerrada(&p, app.cfg().modo_sin_red)
}

/// Las bases de Ajustes y, si no se pregunta en inglés, las que reúnen las revistas latinoamericanas.
fn bases(app: &App, pregunta: &str) -> String {
    let mut v = app.cfg().fuentes_activas;
    if consulta::idioma(pregunta) != "en" {
        for f in [Fuente::Scielo, Fuente::Redalyc] {
            if !v.iter().any(|x| x == f.id()) {
                v.push(f.id().to_string());
            }
        }
    }
    v.join(",")
}

/// Lo que se propone buscar y, base por base, la cadena exacta que recibiría cada una. No sale nada del equipo.
async fn preparar(State(app): St, Json(mut p): Json<Pedido>) -> J {
    let pregunta = preguntar::validar(&p.pregunta)?;
    if let Some(porque) = cerrada(&app) {
        return Ok(Json(json!({"cerrada": porque, "si_no": consulta::es_si_no(&pregunta)})));
    }
    if p.consulta.trim().is_empty() {
        let plan = consulta::preparar(&app.ia(TAREA), &pregunta).await;
        (p.consulta, p.en, p.afirmacion, p.si_no) = (plan.q, plan.en, plan.afirmacion, Some(plan.si_no));
    }
    if p.fuentes.trim().is_empty() {
        p.fuentes = bases(&app, &pregunta);
    }
    let mut pet = armar(&app, &p.busca())?;
    pet.dos_idiomas = !p.en.trim().is_empty();
    let v = abierta::previstas(&app, &pet, &p.en).await.map_err(externo)?;
    let salen: Vec<Value> = v.iter().map(|x| json!({"fuente": x.fuente, "nombre": x.fuente.nombre(), "direccion": x.direccion, "busca": x.busca})).collect();
    Ok(Json(json!({"cerrada": null, "consulta": p.consulta, "en": p.en, "afirmacion": p.afirmacion, "si_no": p.si_no.unwrap_or_else(|| consulta::es_si_no(&pregunta)),
        "fuentes": pet.fuentes, "salen": salen, "cuantos": p.cuantos.unwrap_or(LEER)})))
}

async fn flujo(State(app): St, Json(p): Json<Pedido>) -> Res<Sse<impl Stream<Item = Result<Event, Infallible>>>> {
    preguntar::validar(&p.pregunta)?;
    if cerrada(&app).is_none() {
        if !p.acepta {
            return Err(malo("Antes de buscar fuera hay que ver lo que se va a mandar y aceptarlo."));
        }
        armar(&app, &p.busca())?;
    }
    let (tx, rx) = mpsc::channel(64);
    tokio::spawn(async move {
        let canal = Canal(Some(tx.clone()));
        let hecho = tokio::select! {
            x = recorrer(&app, p, &canal) => x,
            () = tx.closed() => return,
        };
        match hecho {
            Ok(v) => canal.decir("fin", v).await,
            Err(Fallo(_, e)) => canal.decir("error", json!({"error": e})).await,
        };
    });
    let flujo = tokio_stream::wrappers::ReceiverStream::new(rx).map(|(n, d)| Ok::<_, Infallible>(evento(n, d)));
    Ok(Sse::new(flujo).keep_alive(KeepAlive::default()))
}

/// La biblioteca y las bases, a la vez y por separado: que falle una no deja sin la otra.
async fn recorrer(app: &Arc<App>, p: Pedido, canal: &Canal) -> Res<Value> {
    let inicio = Instant::now();
    let pregunta = preguntar::validar(&p.pregunta)?;
    let porque = cerrada(app);
    let biblioteca = async {
        let r = preguntas::responder(app, preguntas::Pregunta { pregunta: pregunta.clone(), modo: Some("rapida".into()), ..Default::default() }).await;
        let (id, v) = match r {
            Ok(v) => (v["id"].as_i64(), v),
            Err(Fallo(_, e)) => (None, json!({"error": e})),
        };
        canal.decir("biblioteca", v).await;
        id
    };
    let fuera = async {
        match porque {
            Some(x) => {
                canal.decir("cerrada", json!({"cerrada": x})).await;
                None
            }
            None => Some(match buscar_y_leer(app, &p, &pregunta, canal).await {
                Ok(v) => v,
                Err(Fallo(_, e)) => {
                    canal.decir("fallo", json!({"error": e})).await;
                    json!({"fallo": e})
                }
            }),
        }
    };
    let (pregunta_id, hallado) = tokio::join!(biblioteca, fuera);
    let Some(mut d) = hallado.filter(|d| d["fallo"].is_null()) else { return Ok(json!({"id": null, "pregunta": pregunta, "pregunta_id": pregunta_id})) };
    d["segundos"] = json!((inicio.elapsed().as_secs_f64() * 10.0).round() / 10.0);
    let (respuesta, estrategia, modelo) = (d["respuesta"].as_str().unwrap_or("").to_string(), d["estrategia_id"].as_i64(), app.cfg().destino().1);
    crate::usos::anotar(app, TAREA, &pregunta.chars().take(120).collect::<String>()).await;
    app.bd(move |c| tablas::guardar(c, &pregunta, &d, &respuesta, pregunta_id, estrategia, &modelo)).await
}

async fn buscar_y_leer(app: &Arc<App>, p: &Pedido, pregunta: &str, canal: &Canal) -> Res<Value> {
    let mut pet = armar(app, &p.busca())?;
    pet.dos_idiomas = !p.en.trim().is_empty();
    let en = if pet.dos_idiomas { p.en.trim() } else { "no" };
    let tx = canal.0.clone();
    let alerta = move |e: &EstadoFuente| {
        if let Some(tx) = &tx {
            let _ = tx.try_send(("fuente", serde_json::to_value(e).unwrap_or_default()));
        }
    };
    let (s, _, estrategia) = correr(app, &pet, en, &alerta, None).await?;
    let si_no = p.si_no.unwrap_or_else(|| consulta::es_si_no(pregunta)) && !p.afirmacion.trim().is_empty();
    let encontrados = s.obras.len();
    let con_resumen = s.obras.iter().filter(|o| o.referencia.resumen.chars().count() >= texto::MINIMO).count();
    let obras = abierta::elegir(app, pregunta, &p.afirmacion, s.obras, p.cuantos.unwrap_or(LEER).clamp(5, 60)).await;
    let mut v: Vec<Estudio> = obras.into_iter().enumerate().map(|(i, obra)| Estudio { n: i + 1, texto: obra.referencia.resumen.clone(), leido: "resumen".into(), obra, ..Default::default() }).collect();
    canal.decir("encontrados", json!({"encontrados": encontrados, "con_resumen": con_resumen, "si_no": si_no, "estudios": v})).await;
    let ia = app.ia(TAREA);
    let caso = leer::Caso { pregunta, afirmacion: p.afirmacion.trim(), si_no };
    let tema = leer::tema(&ia, &caso).await;
    let mut con_texto = 0;
    for e in &mut v {
        // de lo retractado no se saca nada: se enseña, y no cuenta
        if e.obra.retractado {
            e.leido = String::new();
        } else {
            leer_estudio(app, &ia, (&caso, &tema), e, &format!("{} {}", p.consulta, p.en), &mut con_texto).await?;
        }
        canal.decir("estudio", serde_json::to_value(&*e).unwrap_or_default()).await;
    }
    balance::senalar_repetidos(&mut v);
    canal.decir("redactando", json!({})).await;
    let tx = canal.0.clone();
    let frases = redactar::redactar(&ia, pregunta, &v, |i, f| {
        if let Some(tx) = &tx {
            let _ = tx.try_send(("frase", json!({"i": i, "frase": f})));
        }
    })
    .await
    .map_err(externo)?;
    let leidos = |c: &str| v.iter().filter(|e| e.leido == c).count();
    Ok(json!({"consulta": pet.q, "en": if pet.dos_idiomas { en } else { "" }, "afirmacion": caso.afirmacion, "si_no": si_no, "filtros": super::literatura::filtros_json(&pet), "bases": s.estados, "estrategia_id": estrategia,
        "cuantos": {"encontrados": encontrados, "con_resumen": con_resumen, "leidos": leidos("resumen") + leidos("texto_abierto"), "resumen": leidos("resumen"), "texto_abierto": leidos("texto_abierto")},
        "respuesta": preguntar::montar(&frases), "recuento": preguntar::contar(&frases), "frases": frases, "balance": si_no.then(|| balance::contar(&v)), "estudios": v}))
}

/// Lee un estudio por su resumen; si no responde y su texto está abierto, por los párrafos que tratan de lo que se pregunta.
async fn leer_estudio(app: &App, ia: &Ia, (caso, tema): (&leer::Caso<'_>, &leer::Tema), e: &mut Estudio, busca: &str, con_texto: &mut usize) -> Res<()> {
    let r = &e.obra.referencia;
    let mut l = leer::leer(ia, caso, tema, &r.titulo, &e.texto, &r.tipo).await.map_err(externo)?;
    if l.postura == "no_responde" && !e.obra.ids.pmcid.is_empty() && *con_texto < CON_TEXTO {
        *con_texto += 1;
        if let Some(t) = texto::abierto(&app.fuentes, &e.obra.ids.pmcid, busca).await {
            let l2 = leer::leer(ia, caso, tema, &r.titulo, &t, &r.tipo).await.map_err(externo)?;
            if l2.postura != "no_responde" {
                // el diseño y la muestra suelen estar en el resumen
                let (diseno, muestra) = (if l.diseno.is_empty() { l2.diseno.clone() } else { l.diseno }, if l.muestra.is_empty() { l2.muestra.clone() } else { l.muestra });
                l = leer::Lectura { diseno, muestra, revision: l.revision, ..l2 };
                (e.leido, e.texto) = ("texto_abierto".into(), t);
            }
        }
    }
    (e.postura, e.frase, e.diseno, e.revision, e.muestra) = (l.postura, l.frase, l.diseno, l.revision, l.muestra);
    Ok(())
}

#[derive(Deserialize)]
struct Uno {
    pregunta: String,
    #[serde(default)]
    afirmacion: String,
    titulo: String,
    resumen: String,
    #[serde(default)]
    tipo: String,
}

/// Lee un solo resumen, sin salir a ninguna parte. Sirve para comprobar cuánto acierta (scripts/eval_abierta.py).
async fn leer_uno(State(app): St, Json(u): Json<Uno>) -> J {
    let pregunta = preguntar::validar(&u.pregunta)?;
    let ia = app.ia(TAREA);
    let afirmacion = if u.afirmacion.trim().is_empty() { consulta::preparar(&ia, &pregunta).await.afirmacion } else { u.afirmacion };
    let caso = leer::Caso { pregunta: &pregunta, afirmacion: &afirmacion, si_no: consulta::es_si_no(&pregunta) && !afirmacion.is_empty() };
    let tema = leer::tema(&ia, &caso).await;
    let mut v = serde_json::to_value(leer::leer(&ia, &caso, &tema, &u.titulo, &u.resumen.chars().take(6000).collect::<String>(), &u.tipo).await.map_err(externo)?).unwrap_or_default();
    v["afirmacion"] = json!(afirmacion);
    Ok(Json(v))
}

async fn listar(State(app): St) -> J {
    Ok(Json(json!({"abiertas": app.bd(|c| Ok(tablas::listar(c)?)).await?})))
}

async fn abrir(State(app): St, Ruta(id): Ruta<i64>) -> J {
    Ok(Json(app.bd(move |c| tablas::leer(c, id)).await?))
}

#[derive(Deserialize)]
struct Revisa {
    /// Vacía: vuelve a lo que dijo el modelo.
    #[serde(default)]
    postura: String,
}

async fn revisar(State(app): St, Ruta((id, n)): Ruta<(i64, u64)>, Json(r): Json<Revisa>) -> J {
    Ok(Json(app.bd(move |c| { crate::abierta::revisar::guardar(c, id, n, &r.postura)?; tablas::leer(c, id) }).await?))
}

async fn borrar(State(app): St, Ruta(id): Ruta<i64>) -> J {
    let n = app.bd(move |c| Ok(c.execute("DELETE FROM abiertas WHERE id=?", [id])?)).await?;
    Ok(Json(json!({"borradas": n})))
}

#[derive(Deserialize)]
struct Exporta {
    #[serde(default)]
    formato: String,
    #[serde(default)]
    idioma: String,
}

async fn exportar(State(app): St, Ruta(id): Ruta<i64>, Query(q): Query<Exporta>) -> Res<Response> {
    let v = app.bd(move |c| tablas::leer(c, id)).await?;
    let en = q.idioma == "en";
    match q.formato.as_str() {
        "csv" => Ok(descarga(&format!("literatura-abierta-{id}.csv"), "text/csv; charset=utf-8", format!("\u{feff}{}", salida::csv(&v, en)))),
        "" | "md" => Ok(descarga(&format!("literatura-abierta-{id}.md"), "text/markdown; charset=utf-8", salida::md(&v, en))),
        _ => Err(malo("El formato puede ser md o csv.")),
    }
}

async fn llevar(State(app): St, Ruta(id): Ruta<i64>, Json(l): Json<matriz::Llevar>) -> J {
    Ok(Json(app.bd(move |c| matriz::llevar(c, id, &l)).await?))
}
