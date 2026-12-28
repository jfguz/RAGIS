//! Búsqueda de artículos en las bases públicas, obras relacionadas, estrategias (PRISMA-S) y estado de las bases.
use super::{descarga, evento, J, St};
use crate::estado::App;
use crate::formatos;
use crate::literatura::{self, consulta, motor, regional, sondeo, verificar, EstadoFuente, Fuente, ObraFusionada, Orden, Peticion};
use crate::util::{ahora, externo, malo, no_existe, Res};
use axum::{
    extract::{Query, State},
    response::{
        sse::{Event, KeepAlive, Sse},
        Response,
    },
    routing::{delete, get, post},
    Json, Router,
};
use futures_util::{Stream, StreamExt};
use rusqlite::params;
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};
use std::convert::Infallible;
use std::sync::Arc;
use tokio::sync::mpsc;

pub fn rutas() -> Router<Arc<App>> {
    Router::new()
        .route("/api/literatura", get(buscar_get))
        .route("/api/literatura/flujo", post(buscar_flujo))
        .route("/api/preparar", post(preparar))
        .route("/api/literatura/relacionadas", get(relacionadas))
        .route("/api/literatura/estrategias", get(estrategias))
        .route("/api/literatura/estrategias.csv", get(estrategias_csv))
        .route("/api/literatura/estrategias.md", get(estrategias_md))
        .route("/api/fuentes", get(fuentes))
        .route("/api/fuentes/probar", post(probar))
        .route("/api/fuentes/cache", delete(vaciar_cache))
}

#[derive(Deserialize, Serialize, Default, Clone)]
#[serde(default)]
pub struct BuscaLit {
    pub q: String,
    pub desde: Option<i64>,
    pub hasta: Option<i64>,
    pub abierto: bool,
    pub pagina: Option<u32>,
    pub orden: String,
    /// Identificadores separados por comas.
    pub fuentes: String,
    pub idiomas: String,
    /// Códigos de país separados por comas; «latam» es América Latina y el Caribe.
    pub paises: String,
    pub tipo: String,
    /// Traducción al inglés escrita por el usuario; «no» = no traducir; vacío = la hace el modelo local.
    pub en: String,
    pub preprints: bool,
    pub por_fuente: Option<usize>,
    /// No leer ni guardar la caché (mediciones de tiempo y comprobaciones).
    pub sin_cache: bool,
    /// Esperar a todas las bases, sin el plazo de gracia.
    pub sin_gracia: bool,
}

fn lista(s: &str) -> Vec<String> {
    s.split(',').map(|x| x.trim().to_lowercase()).filter(|x| !x.is_empty()).collect()
}

/// Valida lo que llega y lo convierte en una `Peticion` (con las bases y los idiomas de Ajustes por omisión).
pub fn armar(app: &App, b: &BuscaLit) -> Res<Peticion> {
    let q = literatura::consulta_limpia(&b.q);
    if q.chars().count() < 2 {
        return Err(malo("Escribe qué quieres buscar."));
    }
    if q.chars().count() > 1000 {
        return Err(malo("La consulta es demasiado larga (máximo 1000 caracteres)."));
    }
    let cfg = app.cfg();
    if cfg.modo_sin_red {
        return Err(malo("Modo sin red activado en Ajustes: no se consulta ninguna base externa. Desactívalo para buscar en la literatura."));
    }
    let pedidas = if b.fuentes.trim().is_empty() { cfg.fuentes_activas.clone() } else { lista(&b.fuentes) };
    let mut fuentes: Vec<Fuente> = vec![];
    for id in &pedidas {
        let f = Fuente::desde_id(id).ok_or_else(|| malo(format!("No conozco la base «{id}». Las que hay: {}.", Fuente::TODAS.iter().map(|f| f.id()).collect::<Vec<_>>().join(", "))))?;
        if !fuentes.contains(&f) {
            fuentes.push(f);
        }
    }
    if fuentes.is_empty() {
        return Err(malo("Elige al menos una base de datos."));
    }
    // vacío = los de Ajustes; «todos» = sin filtrar por idioma
    let idiomas = match b.idiomas.trim() {
        "" => cfg.idiomas_literatura.clone(),
        "todos" => vec![],
        _ => lista(&b.idiomas),
    };
    if idiomas.iter().any(|i| i.len() < 2 || i.len() > 3 || !i.chars().all(|c| c.is_ascii_alphabetic())) {
        return Err(malo("Los idiomas se indican con su código de dos letras (es, pt, en…)."));
    }
    let mut paises: Vec<String> = vec![];
    for x in lista(&b.paises) {
        match x.as_str() {
            "latam" => paises.extend(regional::REGION.iter().map(|x| x.to_string())),
            x if x.len() == 2 && x.chars().all(|c| c.is_ascii_alphabetic()) => paises.push(x.to_uppercase()),
            _ => return Err(malo("Los países se indican con su código de dos letras (UY, AR, BR…) o con «latam».")),
        }
    }
    paises.sort();
    paises.dedup();
    let tipo = match b.tipo.as_str() {
        "" | "todos" => String::new(),
        "article" | "review" => b.tipo.clone(),
        otro => return Err(malo(format!("Tipo «{otro}» no válido: usa article o review."))),
    };
    // «año:2015-2020» dentro de la búsqueda vale lo mismo que los filtros
    let c = consulta::Consulta::leer(&q);
    if c.vacia() && c.desde.is_none() && c.hasta.is_none() {
        return Err(malo("Escribe qué quieres buscar."));
    }
    let (desde, hasta) = (b.desde.or(c.desde), b.hasta.or(c.hasta));
    if let (Some(d), Some(h)) = (desde, hasta) {
        if d > h {
            return Err(malo("El año «desde» no puede ser mayor que «hasta»."));
        }
    }
    Ok(Peticion {
        q,
        fuentes,
        desde,
        hasta,
        abierto: b.abierto,
        idiomas,
        paises,
        dos_idiomas: false,
        tipo,
        preprints: b.preprints,
        orden: Orden::desde(&b.orden),
        por_fuente: b.por_fuente.unwrap_or(25).clamp(5, 100),
        pagina: b.pagina.unwrap_or(1).clamp(1, 40),
        sin_cache: b.sin_cache,
        sin_gracia: b.sin_gracia,
    })
}

fn json_estado(e: &EstadoFuente) -> Value {
    serde_json::to_value(e).unwrap_or_default()
}

pub(super) fn filtros_json(p: &Peticion) -> Value {
    json!({"desde": p.desde, "hasta": p.hasta, "abierto": p.abierto, "idiomas": p.idiomas, "paises": p.paises, "tipo": p.tipo, "preprints": p.preprints, "orden": format!("{:?}", p.orden).to_lowercase()})
}

/// Anota la búsqueda (cadena exacta enviada a cada base, sin claves ni correo) y devuelve su número.
fn registrar(con: &rusqlite::Connection, consulta: &str, estados: &[EstadoFuente], filtros: &Value) -> rusqlite::Result<i64> {
    let f: Vec<Value> = estados.iter().map(json_estado).collect();
    con.execute("INSERT INTO estrategias(consulta, fuentes, filtros, creada) VALUES (?,?,?,?)", params![consulta, Value::Array(f).to_string(), filtros.to_string(), ahora()])?;
    let id = con.last_insert_rowid();
    // se conservan las últimas 1000 que no pertenecen a una revisión
    con.execute("DELETE FROM estrategias WHERE revision_id IS NULL AND id NOT IN (SELECT id FROM estrategias WHERE revision_id IS NULL ORDER BY id DESC LIMIT 1000)", [])?;
    Ok(id)
}

/// Busca, señala lo que ya está en la biblioteca y anota la búsqueda. Devuelve también de qué tipo era y su número.
pub(crate) async fn correr(app: &Arc<App>, p: &Peticion, en: &str, alerta: &(dyn Fn(&EstadoFuente) + Sync), parcial: Option<&motor::Parcial<'_>>) -> Res<(motor::Salida, &'static str, Option<i64>)> {
    let cred = app.cred();
    let tipo = match consulta::reconocer(&p.q) {
        consulta::Entrada::Identificadores(_) => "identificadores",
        consulta::Entrada::Cita(_) => "cita",
        consulta::Entrada::Temas => "temas",
    };
    let necesita = p.fuentes.iter().any(|f| f.en_ingles() && cred.vale(*f));
    let traduccion = if tipo == "temas" && necesita { crate::traducir::preparar(app, &p.q, en) } else { None };
    let mut s = literatura::buscar(&app.fuentes, &cred, p, literatura::Con { alerta, parcial, traduccion: traduccion.as_ref() }).await;
    if tipo == "identificadores" && s.obras.is_empty() {
        return Err(no_existe(s.no_encontradas.join(" · ")));
    }
    if !s.estados.is_empty() && !s.estados.iter().any(|e| e.estado == "ok" || e.estado == "desactivada") {
        let detalle = s.estados.iter().map(|e| e.mensaje.trim_end_matches('.').to_string()).collect::<Vec<_>>().join(" · ");
        return Err(externo(format!("Ninguna base respondió. {detalle}.")));
    }
    let dois: Vec<String> = s.obras.iter().map(|o| o.referencia.doi.clone()).collect();
    let estados = s.estados.clone();
    let (q, filtros) = (p.q.clone(), filtros_json(p));
    let (en, sid) = app
        .bd(move |c| {
            let mut st = c.prepare("SELECT id FROM documentos WHERE lower(doi)=?")?;
            let en = dois.iter().map(|d| if d.is_empty() { None } else { st.query_row([d], |r| r.get::<_, i64>(0)).ok() }).collect::<Vec<Option<i64>>>();
            let sid = if estados.is_empty() { None } else { Some(registrar(c, &q, &estados, &filtros)?) };
            Ok((en, sid))
        })
        .await?;
    for (o, e) in s.obras.iter_mut().zip(en) {
        o.en_biblioteca = e;
    }
    Ok((s, tipo, sid))
}

pub(crate) async fn ejecutar(app: &Arc<App>, p: &Peticion, en: &str, alerta: &(dyn Fn(&EstadoFuente) + Sync), parcial: Option<&motor::Parcial<'_>>) -> Res<Value> {
    let (s, tipo, sid) = correr(app, p, en, alerta, parcial).await?;
    Ok(json!({"consulta": p.q, "tipo": tipo, "en_ingles": s.en_ingles, "no_encontradas": s.no_encontradas, "aviso": s.aviso, "idioma": consulta::idioma(&p.q), "estado_fuentes": s.estados.iter().map(json_estado).collect::<Vec<_>>(), "total_fusionado": s.obras.len(), "total": s.obras.len(),
              "pagina": p.pagina, "obras": s.obras, "estrategia_id": sid, "traduccion": s.estados.iter().find(|e| !e.consulta_traducida.is_empty()).map(|e| e.consulta_traducida.clone())}))
}

async fn buscar_get(State(app): St, Query(b): Query<BuscaLit>) -> J {
    let p = armar(&app, &b)?;
    Ok(Json(ejecutar(&app, &p, &b.en, &|_| {}, None).await?))
}

/// Lo mismo por partes (SSE): un evento «fuente» cuando responde cada base y «resultado» al final; «error» si falla.
async fn buscar_flujo(State(app): St, Json(b): Json<BuscaLit>) -> Res<Sse<impl Stream<Item = Result<Event, Infallible>>>> {
    let p = armar(&app, &b)?;
    let (tx, rx) = mpsc::channel::<Event>(64);
    tokio::spawn(async move {
        let tx2 = tx.clone();
        let alerta = move |e: &EstadoFuente| {
            let _ = tx2.try_send(evento("fuente", json_estado(e)));
        };
        let tx3 = tx.clone();
        // lista fusionada hasta el momento, sin resúmenes (la final los trae): la interfaz no espera a la base más lenta
        let parcial = move |obras: &[ObraFusionada]| {
            let ligeras: Vec<Value> = obras.iter().map(|o| {
                let mut v = serde_json::to_value(o).unwrap_or_default();
                v["resumen"] = json!("");
                v
            }).collect();
            let _ = tx3.try_send(evento("parcial", json!({"obras": ligeras})));
        };
        match ejecutar(&app, &p, &b.en, &alerta, Some(&parcial)).await {
            Ok(v) => {
                let _ = tx.send(evento("resultado", v)).await;
            }
            Err(e) => {
                let _ = tx.send(evento("error", json!({"error": e.1}))).await;
            }
        }
    });
    let flujo = tokio_stream::wrappers::ReceiverStream::new(rx).map(Ok::<_, Infallible>);
    Ok(Sse::new(flujo).keep_alive(KeepAlive::default()))
}

#[derive(Deserialize)]
struct RelQ {
    doi: String,
    #[serde(default)]
    tipo: String,
    #[serde(default)]
    pagina: Option<u32>,
}

/// La vista avisa de que se va a usar el modelo: se carga mientras el usuario escribe.
async fn preparar(State(app): St) -> Json<Value> {
    tokio::spawn(async move { app.ia("").precalentar().await });
    Json(json!({"ok": true}))
}

async fn relacionadas(State(app): St, Query(q): Query<RelQ>) -> J {
    let doi = crate::texto::limpiar_doi(&q.doi);
    if !verificar::forma_de_doi(&doi) {
        return Err(malo("Eso no parece un DOI."));
    }
    let citas = match q.tipo.as_str() {
        "citas" => true,
        "referencias" | "" => false,
        otro => return Err(malo(format!("Tipo «{otro}» no válido: usa referencias o citas."))),
    };
    let pagina = q.pagina.unwrap_or(1).clamp(1, 40);
    let cred = app.cred();
    let mut base = Fuente::OpenAlex;
    let mut r = literatura::openalex::relacionadas(&app.fuentes, &cred, &doi, citas, pagina).await;
    // lo que cita una obra también lo deposita la editorial en Crossref; quién la cita, solo lo sabe OpenAlex
    if !citas && !matches!(&r, Ok((total, _)) if *total > 0) {
        match literatura::crossref::referencias(&app.fuentes, &cred, &doi, pagina).await {
            Ok(x) if x.0 > 0 || r.is_err() => (base, r) = (Fuente::Crossref, Ok(x)),
            _ => {}
        }
    }
    let (total, obras) = r.map_err(|e| match e {
        literatura::http::ErrorFuente::NoEncontrado => no_existe("OpenAlex no conoce ese DOI."),
        e => externo(literatura::mensaje_error(Fuente::OpenAlex, &e, !app.cfg().openalex_clave.is_empty())),
    })?;
    let anio = crate::util::fecha(ahora())[..4].parse().unwrap_or(2026);
    let mut fusion = literatura::fusion::fusionar(vec![obras], if citas { Orden::Citas } else { Orden::Mejores }, anio);
    let dois: Vec<String> = fusion.iter().map(|o| o.referencia.doi.clone()).collect();
    let en = app
        .bd(move |c| {
            let mut st = c.prepare("SELECT id FROM documentos WHERE lower(doi)=?")?;
            Ok(dois.iter().map(|d| if d.is_empty() { None } else { st.query_row([d], |r| r.get::<_, i64>(0)).ok() }).collect::<Vec<Option<i64>>>())
        })
        .await?;
    for (o, e) in fusion.iter_mut().zip(en) {
        o.en_biblioteca = e;
    }
    Ok(Json(json!({"doi": doi, "tipo": if citas { "citas" } else { "referencias" }, "total": total, "pagina": pagina, "base": base.nombre(), "obras": fusion})))
}

fn leer_estrategias(con: &rusqlite::Connection, revision: Option<i64>) -> rusqlite::Result<Vec<Value>> {
    let mut st = con.prepare("SELECT id, revision_id, consulta, fuentes, filtros, creada FROM estrategias WHERE (?1 IS NULL OR revision_id=?1) ORDER BY id DESC LIMIT 500")?;
    let v = st
        .query_map([revision], |r| {
            Ok(json!({"id": r.get::<_, i64>(0)?, "revision_id": r.get::<_, Option<i64>>(1)?, "consulta": r.get::<_, String>(2)?,
                      "fuentes": serde_json::from_str::<Value>(&r.get::<_, String>(3)?).unwrap_or(Value::Null),
                      "filtros": serde_json::from_str::<Value>(&r.get::<_, String>(4)?).unwrap_or(Value::Null), "creada": r.get::<_, i64>(5)?}))
        })?
        .collect();
    v
}

#[derive(Deserialize, Default)]
#[serde(default)]
struct EstrQ {
    revision: Option<i64>,
}

async fn estrategias(State(app): St, Query(q): Query<EstrQ>) -> J {
    let v = app.bd(move |c| Ok(leer_estrategias(c, q.revision)?)).await?;
    Ok(Json(json!({"estrategias": v})))
}

/// Una fila por búsqueda y base.
fn filas_estrategia(v: &[Value]) -> Vec<Vec<String>> {
    let mut filas = vec![];
    for e in v {
        for f in e["fuentes"].as_array().into_iter().flatten() {
            if f["estado"] == "desactivada" {
                continue;
            }
            filas.push(vec![
                e["id"].to_string(),
                crate::util::fecha(e["creada"].as_i64().unwrap_or(0)),
                e["consulta"].as_str().unwrap_or("").to_string(),
                f["nombre"].as_str().unwrap_or("").to_string(),
                f["consulta_enviada"].as_str().unwrap_or("").to_string(),
                f["consulta_traducida"].as_str().unwrap_or("").to_string(),
                crate::revision::importaciones::filtros_texto(&e["filtros"]),
                f["total"].to_string(),
                f["estado"].as_str().unwrap_or("").to_string(),
            ]);
        }
    }
    filas
}

async fn estrategias_csv(State(app): St, Query(q): Query<EstrQ>) -> Res<Response> {
    let v = app.bd(move |c| Ok(leer_estrategias(c, q.revision)?)).await?;
    let mut s = formatos::csv(&["id", "fecha", "consulta", "base", "cadena_enviada", "traduccion_de_la_base", "filtros", "resultados", "estado"].map(String::from));
    s.push('\n');
    for f in filas_estrategia(&v) {
        s.push_str(&formatos::csv(&f));
        s.push('\n');
    }
    Ok(descarga("estrategias-de-busqueda.csv", "text/csv; charset=utf-8", format!("\u{feff}{s}")))
}

/// Texto listo para la sección de métodos (PRISMA-S): una línea por base con fecha, cadena, filtros y resultados.
async fn estrategias_md(State(app): St, Query(q): Query<EstrQ>) -> Res<Response> {
    let v = app.bd(move |c| Ok(leer_estrategias(c, q.revision)?)).await?;
    let mut s = String::from("# Estrategia de búsqueda\n\nBúsquedas hechas con RAGIS en bases de datos públicas. Las cadenas son exactamente las que se enviaron a cada base.\n\n| Fecha | Base | Cadena enviada | Filtros | Resultados |\n|---|---|---|---|---|\n");
    for f in filas_estrategia(&v) {
        let cadena = f[4].replace('|', "\\|");
        s.push_str(&format!("| {} | {} | `{}` | {} | {} |\n", f[1], f[3], cadena, f[6], f[7]));
        if !f[5].is_empty() {
            s.push_str(&format!("| | | _{} lo entendió como:_ `{}` | | |\n", f[3], f[5].replace('|', "\\|")));
        }
    }
    Ok(descarga("estrategias-de-busqueda.md", "text/markdown; charset=utf-8", s))
}

fn ocultar(clave: &str) -> Value {
    if clave.is_empty() {
        json!({"configurada": false})
    } else {
        let fin: String = clave.chars().rev().take(4).collect::<Vec<_>>().into_iter().rev().collect();
        json!({"configurada": true, "final": format!("…{fin}")})
    }
}

async fn fuentes(State(app): St) -> J {
    let (cfg, cred) = (app.cfg(), app.cred());
    let lista: Vec<Value> = Fuente::TODAS
        .iter()
        .map(|f| {
            json!({"id": f.id(), "nombre": f.nombre(), "sigla": f.sigla(), "activa": cfg.fuentes_activas.iter().any(|x| x == f.id()), "por_defecto": f.por_defecto(), "necesita_clave": f.necesita_clave(), "lista": cred.vale(*f), "nota": regional::nota(*f)})
        })
        .collect();
    let (entradas, bytes) = app.fuentes.cache.tamano();
    let cupo = app.fuentes.cupo_openalex.lock().ok().and_then(|c| c.clone());
    let cuentas = |m: &std::sync::Mutex<std::collections::HashMap<Fuente, u64>>| -> Value {
        m.lock().map(|g| g.iter().map(|(f, n)| (f.id().to_string(), json!(n))).collect::<serde_json::Map<_, _>>()).map(Value::Object).unwrap_or_default()
    };
    Ok(Json(json!({"peticiones": cuentas(&app.fuentes.contadores), "respuestas_429": cuentas(&app.fuentes.respuestas_429), "fuentes": lista, "claves": {"openalex": ocultar(&cfg.openalex_clave), "ncbi": ocultar(&cfg.ncbi_clave)},
                   "correo": !cfg.correo_contacto.is_empty(), "cupo_openalex": cupo, "cache": {"entradas": entradas, "bytes": bytes}})))
}

async fn probar(State(app): St) -> J {
    let cfg = app.cfg();
    let activas: Vec<Fuente> = cfg.fuentes_activas.iter().filter_map(|i| Fuente::desde_id(i)).collect();
    let v = sondeo::sondear(&app.fuentes, &app.cred(), &activas).await;
    Ok(Json(json!({"sondeo": v, "ok": v.iter().all(|s| s.estado == "ok")})))
}

async fn vaciar_cache(State(app): St) -> J {
    let n = app.fuentes.cache.vaciar();
    Ok(Json(json!({"borradas": n})))
}
