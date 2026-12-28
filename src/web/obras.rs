//! Una obra de la literatura: su ficha completa, su PDF antes de añadirla, la descarga de metadatos y «Añadir».
use super::documentos::{pagina_de, Tamano};
use super::{descarga, J, St};
use crate::biblioteca::{self, Resultado};
use crate::estado::App;
use crate::formatos::Referencia;
use crate::literatura::{ficha, ficha::Ficha, salida, Ids};
use crate::previas::{self, Obra};
use crate::tareas::Tarea;
use crate::util::{externo, malo, no_existe, Res};
use crate::{importar, literatura};
use axum::{
    extract::{Path as Ruta, Query, State},
    response::Response,
    routing::{get, post},
    Json, Router,
};
use futures_util::StreamExt;
use rusqlite::params;
use serde::Deserialize;
use serde_json::{json, Value};
use std::sync::Arc;

pub fn rutas() -> Router<Arc<App>> {
    Router::new()
        .route("/api/literatura/ficha", get(ver_ficha))
        .route("/api/literatura/metadatos", get(descargar_una).post(descargar_varias))
        .route("/api/literatura/pdf", post(previa))
        .route("/api/literatura/anadir", post(anadir))
        .route("/api/previas/{clave}/pagina/{n}", get(pagina_previa))
        .route("/api/previas/{clave}/pdf", get(pdf_previa))
        .route("/api/documentos/{id}/ficha", post(actualizar_ficha))
        .route("/api/biblioteca/fichas", post(completar_fichas))
}

#[derive(Deserialize, Default, Clone)]
#[serde(default)]
struct IdQ {
    doi: String,
    pmid: String,
    pmcid: String,
    arxiv: String,
    isbn: String,
    formato: String,
}

impl IdQ {
    fn ids(&self) -> Ids {
        Ids { doi: self.doi.clone(), pmid: self.pmid.clone(), pmcid: self.pmcid.clone(), arxiv: self.arxiv.clone(), isbn: self.isbn.clone(), ..Default::default() }
    }
}

const SIN_ID: &str = "Esta obra no tiene DOI, PMID, PMCID, ISBN ni número de arXiv: no se puede consultar su ficha completa.";

pub(crate) async fn pedir_ficha(app: &Arc<App>, ids: &Ids) -> Res<Ficha> {
    let id = ficha::identificador(ids).ok_or_else(|| malo(SIN_ID))?;
    ficha::obtener(&app.fuentes, &app.cred(), &id).await.map_err(externo)
}

async fn ver_ficha(State(app): St, Query(q): Query<IdQ>) -> J {
    let f = pedir_ficha(&app, &q.ids()).await?;
    let (apa, apa_html) = crate::formatos::apa(&f.referencia);
    let doi = f.referencia.doi.clone();
    let acceso = crate::literatura::acceso::por_biblioteca(&app.cfg().biblioteca_acceso, &doi);
    let en = app.bd(move |c| en_biblioteca(c, &doi)).await?;
    Ok(Json(json!({"ficha": f, "apa": apa, "apa_html": apa_html, "en_biblioteca": en, "por_biblioteca": acceso})))
}

fn en_biblioteca(c: &rusqlite::Connection, doi: &str) -> Res<Option<i64>> {
    use rusqlite::OptionalExtension;
    if doi.is_empty() {
        return Ok(None);
    }
    Ok(c.query_row("SELECT id FROM documentos WHERE lower(doi)=?", [doi], |r| r.get(0)).optional()?)
}

fn formato_valido(f: &str) -> Res<()> {
    if salida::FORMATOS.contains(&f) { Ok(()) } else { Err(malo(format!("Formato «{f}» no válido: usa {}.", salida::FORMATOS.join(", ")))) }
}

async fn descargar_una(State(app): St, Query(q): Query<IdQ>) -> Res<Response> {
    formato_valido(&q.formato)?;
    let f = pedir_ficha(&app, &q.ids()).await?;
    let nombre = salida::nombre_de(&f);
    let (n, tipo, texto) = salida::escribir(&q.formato, &[f], &nombre).ok_or_else(|| malo("No se pudo escribir el archivo."))?;
    Ok(descarga(&n, tipo, texto))
}

#[derive(Deserialize, Clone)]
struct ObraLista {
    #[serde(flatten)]
    referencia: Referencia,
    #[serde(default)]
    ids: Ids,
    #[serde(default)]
    pdf_url: String,
}

impl ObraLista {
    fn ids(&self) -> Ids {
        let mut i = self.ids.clone();
        if i.doi.is_empty() {
            i.doi = self.referencia.doi.clone();
        }
        i
    }
    fn obra(&self) -> Obra {
        Obra { titulo: self.referencia.titulo.clone(), doi: self.referencia.doi.clone(), ids: self.ids(), pdf_url: self.pdf_url.clone() }
    }
}

#[derive(Deserialize)]
struct Varias {
    formato: String,
    obras: Vec<ObraLista>,
}

const MAX_FICHAS: usize = 200;

/// Metadatos completos de las obras elegidas en un solo archivo. Es una tarea: cada ficha se pide a cinco bases.
async fn descargar_varias(State(app): St, Json(b): Json<Varias>) -> J {
    formato_valido(&b.formato)?;
    if b.obras.is_empty() || b.obras.len() > MAX_FICHAS {
        return Err(malo(format!("Elige entre 1 y {MAX_FICHAS} obras.")));
    }
    let t = app.tareas.nueva(format!("Descargar los metadatos de {} obras", b.obras.len()));
    let (app2, t2) = (app.clone(), t.clone());
    tokio::spawn(async move {
        let (fichas, parciales) = fichas_de(&app2, &b.obras, &t2).await;
        match salida::escribir(&b.formato, &fichas, "metadatos") {
            Some((nombre, tipo, contenido)) => {
                let m = if parciales == 0 { format!("{} obras", fichas.len()) } else { format!("{} obras; {parciales} solo con los datos de la búsqueda", fichas.len()) };
                t2.terminar(json!({"nombre": nombre, "tipo": tipo, "contenido": contenido, "parciales": parciales}), m)
            }
            None => t2.fallar("No se pudo escribir el archivo."),
        }
    });
    Ok(Json(json!({"tarea": t.id})))
}

/// Fichas completas, en el mismo orden. Si una no se consigue, queda con lo que ya se sabía por la búsqueda.
async fn fichas_de(app: &Arc<App>, obras: &[ObraLista], t: &Arc<Tarea>) -> (Vec<Ficha>, usize) {
    let total = obras.len();
    let hechas = std::sync::atomic::AtomicUsize::new(0);
    let parciales = std::sync::atomic::AtomicUsize::new(0);
    use std::sync::atomic::Ordering::Relaxed;
    let v = futures_util::stream::iter(obras.to_vec())
        .map(|o| {
            let (hechas, parciales) = (&hechas, &parciales);
            async move {
                let r = if t.cancelada() { Err(malo("")) } else { pedir_ficha(app, &o.ids()).await };
                let f = r.unwrap_or_else(|_| {
                    parciales.fetch_add(1, Relaxed);
                    Ficha { referencia: o.referencia.clone(), ids: o.ids(), ..Default::default() }
                });
                let n = hechas.fetch_add(1, Relaxed) + 1;
                t.avanzar(n, total, format!("{n} de {total}"));
                f
            }
        })
        .buffered(4)
        .collect()
        .await;
    (v, parciales.load(Relaxed))
}

async fn previa(State(app): St, Json(o): Json<ObraLista>) -> J {
    let p = previas::obtener(&app, &o.obra()).await.map_err(externo)?;
    Ok(Json(json!({"previa": p})))
}

async fn pagina_previa(State(app): St, Ruta((clave, n)): Ruta<(String, usize)>, Query(t): Query<Tamano>) -> Res<Response> {
    pagina_de(previas::ruta(&app, &clave).ok_or_else(|| no_existe("Esa vista previa ya no está: ábrela otra vez."))?, n, t).await
}

async fn pdf_previa(State(app): St, Ruta(clave): Ruta<String>) -> Res<Response> {
    let p = previas::ruta(&app, &clave).ok_or_else(|| no_existe("Esa vista previa ya no está: ábrela otra vez."))?;
    Ok(descarga("articulo.pdf", "application/pdf", tokio::fs::read(p).await?))
}

#[derive(Deserialize)]
struct Anadir {
    obras: Vec<ObraLista>,
    /// Buscar también el PDF abierto y dejar el artículo listo para preguntar.
    #[serde(default)]
    con_pdf: bool,
}

/// Guarda la ficha completa en el documento (y rellena lo que le faltara).
fn guardar_ficha(c: &rusqlite::Connection, id: i64, f: &Ficha) -> Res<()> {
    let r = &f.referencia;
    c.execute(
        "UPDATE documentos SET ficha=?, resumen=CASE WHEN resumen='' THEN ? ELSE resumen END, revista=CASE WHEN revista='' THEN ? ELSE revista END,
         volumen=CASE WHEN volumen='' THEN ? ELSE volumen END, numero=CASE WHEN numero='' THEN ? ELSE numero END, paginas=CASE WHEN paginas='' THEN ? ELSE paginas END,
         anio=coalesce(anio, ?), autores=CASE WHEN autores='' THEN ? ELSE autores END,
         retractado=max(retractado, ?), avisos=CASE WHEN avisos='' THEN ? ELSE avisos END WHERE id=?",
        params![serde_json::to_string(f).unwrap_or_default(), r.resumen.trim(), r.revista.trim(), r.volumen, r.numero, r.paginas, r.anio, r.autores.trim(), f.retractado as i64,
                if f.avisos.is_empty() { String::new() } else { serde_json::to_string(&f.avisos).unwrap_or_default() }, id],
    )?;
    biblioteca::completar_libro(c, id, &r.libro)?;
    Ok(())
}

/// La búsqueda a veces trae el nombre entero («Francisco Javier Abad Zamora») y hubo que suponer el apellido. Al acabar de
/// añadir la obra, antes de que nadie la toque, se ponen los autores como los registró la revista, si es la misma obra.
fn poner_autores(c: &rusqlite::Connection, id: i64, f: &Ficha, de_la_lista: &Referencia) -> Res<()> {
    let ficha = serde_json::to_value(f).unwrap_or_default();
    let (Some(a), true) = (crate::pendientes::autores_seguros(&ficha), literatura::fusion::similitud(&f.referencia.titulo, &de_la_lista.titulo) >= 0.85) else { return Ok(()) };
    let d = biblioteca::obtener(c, id)?;
    if !literatura::verificar::otros_apellidos(&d.autores, &de_la_lista.autores) && literatura::verificar::otros_apellidos(&d.autores, a) {
        biblioteca::actualizar(c, id, &biblioteca::Cambios { autores: Some(a.to_string()), ..Default::default() })?;
    }
    Ok(())
}

/// Añade obras a la biblioteca: la referencia entra al momento; la ficha completa y el PDF siguen en segundo plano.
async fn anadir(State(app): St, Json(b): Json<Anadir>) -> J {
    if b.obras.is_empty() || b.obras.len() > MAX_FICHAS {
        return Err(malo(format!("Elige entre 1 y {MAX_FICHAS} obras.")));
    }
    let obras = b.obras.clone();
    let hechas: Vec<Value> = app
        .bd(move |c| {
            Ok(obras
                .iter()
                .map(|o| {
                    let r = Referencia { doi: o.ids().doi, ..o.referencia.clone() };
                    match biblioteca::guardar_referencia(c, &r, "literatura") {
                        Ok(x) => {
                            let nuevo = matches!(x, Resultado::Nuevo { .. });
                            let mut v = serde_json::to_value(x).unwrap_or_default();
                            v["nuevo"] = json!(nuevo);
                            v
                        }
                        Err(e) => json!({"estado": "error", "titulo": r.titulo, "error": e.1}),
                    }
                })
                .collect())
        })
        .await?;
    let pendientes: Vec<(i64, bool, ObraLista)> = hechas.iter().zip(&b.obras).filter_map(|(v, o)| Some((v["id"].as_i64()?, v["nuevo"] == true, o.clone()))).collect();
    let nuevos = hechas.iter().filter(|v| v["nuevo"] == true).count();
    let t = app.tareas.nueva(match pendientes.as_slice() {
        [(_, _, o)] => format!("Completar «{}»", o.referencia.titulo.chars().take(60).collect::<String>()),
        v => format!("Completar {} obras", v.len()),
    });
    let (app2, t2, con_pdf) = (app.clone(), t.clone(), b.con_pdf);
    tokio::spawn(async move {
        let total = pendientes.len();
        let (mut con_texto, mut sin_pdf) = (vec![], vec![]);
        for (i, (id, nuevo, o)) in pendientes.into_iter().enumerate() {
            if t2.cancelada() {
                break;
            }
            t2.avanzar(i * 2, total * 2, format!("{}: leyendo sus metadatos", o.referencia.titulo));
            if let Ok(f) = pedir_ficha(&app2, &o.ids()).await {
                let de_la_lista = o.referencia.clone();
                let _ = app2.bd(move |c| {
                    guardar_ficha(c, id, &f)?;
                    if nuevo { poner_autores(c, id, &f, &de_la_lista) } else { Ok(()) }
                }).await;
            }
            if !con_pdf {
                continue;
            }
            t2.avanzar(i * 2 + 1, total * 2, format!("{}: buscando el PDF", o.referencia.titulo));
            match adjuntar_abierto(&app2, id, &o.obra()).await {
                Ok(p) => con_texto.push(json!({"id": id, "pasajes": p})),
                Err(e) => sin_pdf.push(json!({"id": id, "titulo": o.referencia.titulo, "motivo": e})),
            }
        }
        let m = match (con_pdf, total) {
            (false, _) => "Metadatos completos".into(),
            (true, 1) => match (con_texto.first(), sin_pdf.first()) {
                (Some(x), _) => format!("Con su PDF ({} pasajes)", x["pasajes"]),
                (_, Some(x)) => x["motivo"].as_str().unwrap_or("Sin PDF").to_string(),
                _ => "Hecho".into(),
            },
            _ => format!("{} con PDF, {} sin copia abierta", con_texto.len(), sin_pdf.len()),
        };
        t2.terminar(json!({"con_texto": con_texto, "sin_pdf": sin_pdf}), m);
    });
    Ok(Json(json!({"resultados": hechas, "nuevos": nuevos, "tarea": t.id})))
}

/// Busca el PDF abierto de un documento de la biblioteca y le añade el texto. Devuelve cuántos pasajes salieron.
pub(crate) async fn adjuntar_abierto(app: &Arc<App>, id: i64, o: &Obra) -> Result<usize, String> {
    let d = app.bd(move |c| biblioteca::obtener(c, id)).await.map_err(|e| e.1)?;
    if d.tipo != "referencia" {
        return Err("Ya tenía su texto.".into());
    }
    let p = previas::obtener(app, o).await?;
    if !p.coincide {
        return Err("Encontré un PDF, pero no pude comprobar que sea de este artículo: ábrelo en la vista previa y añádelo a mano si lo es.".into());
    }
    let ruta = previas::ruta(app, &p.clave).ok_or("La copia descargada ya no está.")?;
    let bytes = tokio::fs::read(&ruta).await.map_err(|e| e.to_string())?;
    let base = if d.doi.is_empty() { d.titulo.clone() } else { d.doi.clone() };
    let v = importar::adjuntar(app, id, &format!("{}.pdf", base.replace(['/', '\\', ':'], "_")), bytes).await?;
    Ok(v["pasajes"].as_u64().unwrap_or(0) as usize)
}

/// El título de una entrevista puede llevar el nombre de quien la dio: ninguna base de fuera lo recibe.
pub(crate) fn no_es_propio(d: &biblioteca::Documento) -> Res<()> {
    if d.propio { Err(malo("Es un material tuyo, no un artículo: no se busca en las bases externas.")) } else { Ok(()) }
}

/// La ficha que corresponde a un documento por su identificador. Si es de otra obra no se guarda: se anota y se dice.
pub(crate) async fn ficha_de(app: &Arc<App>, d: &biblioteca::Documento) -> Res<Ficha> {
    no_es_propio(d)?;
    if d.doi.is_empty() && d.clase == "chapter" && d.otro_id.starts_with("isbn:") {
        return Err(malo("Ese ISBN es del libro, no del capítulo: completa sus datos a mano."));
    }
    let f = pedir_ficha(app, &crate::identificar::ids(&d.doi, &d.otro_id)).await?;
    let (estado, diferencias, _) = literatura::verificar::comparar(&biblioteca::a_referencia(d), &f.referencia);
    let otra = estado == literatura::EstadoDoi::Discrepante;
    // solo quien registra el identificador puede decir que existe
    let registro = if d.doi.is_empty() { !f.fuentes.is_empty() } else { f.fuentes.iter().any(|x| x == "Crossref" || x == "DataCite") };
    let (id, f2) = (d.id, f.clone());
    app.bd(move |c| {
        if registro {
            c.execute("UPDATE documentos SET doi_estado=?, doi_comprobado=? WHERE id=?", params![if otra { "discrepante" } else { "verificado" }, crate::util::ahora(), id])?;
            crate::pendientes::anotar_diferencias(c, id, &diferencias, Some(&f2.referencia))?;
        }
        if otra { Ok(()) } else { guardar_ficha(c, id, &f2) }
    })
    .await?;
    if otra {
        return Err(malo(format!("Su identificador es de otra obra: «{}».", f.referencia.titulo)));
    }
    Ok(f)
}

/// Vuelve a pedir la ficha completa de un documento de la biblioteca. Sin identificador, la busca por su título, autores
/// y año, y propone el que encuentre: no lo pone sin preguntar.
async fn actualizar_ficha(State(app): St, Ruta(id): Ruta<i64>) -> J {
    let d = app.bd(move |c| biblioteca::obtener(c, id)).await?;
    no_es_propio(&d)?;
    let (f, propuesto) = if ficha::identificador(&crate::identificar::ids(&d.doi, &d.otro_id)).is_some() {
        (ficha_de(&app, &d).await?, Value::Null)
    } else {
        let cita = crate::formatos::apa(&biblioteca::a_referencia(&d)).0;
        let s = literatura::motor::buscar_cita(&app.fuentes, &app.cred(), &cita, literatura::Con::nada()).await;
        let o = s.obras.into_iter().next().filter(|_| s.aviso.is_none()).ok_or_else(|| no_existe("No encontré esta obra en las bases: completa sus datos a mano."))?;
        let f = pedir_ficha(&app, &o.ids).await?;
        let otro = if f.ids.pmid.is_empty() { f.referencia.otro_id.clone() } else { format!("pmid:{}", f.ids.pmid) };
        let f2 = f.clone();
        app.bd(move |c| guardar_ficha(c, id, &f2)).await?;
        let p = json!({"doi": f.referencia.doi, "otro_id": if f.referencia.doi.is_empty() { otro } else { String::new() }, "titulo": f.referencia.titulo, "autores": f.referencia.autores, "anio": f.referencia.anio});
        (f, p)
    };
    let d = app.bd(move |c| biblioteca::obtener(c, id)).await?;
    Ok(Json(json!({"ficha": f, "documento": d, "propuesto": propuesto})))
}

/// Trae la ficha completa de todo lo que tiene identificador y aún no la tiene.
async fn completar_fichas(State(app): St) -> J {
    let docs: Vec<biblioteca::Documento> = app
        .bd(|c| {
            let ya: std::collections::HashSet<i64> = c.prepare("SELECT id FROM documentos WHERE ficha<>''")?.query_map([], |r| r.get(0))?.collect::<Result<_, _>>()?;
            Ok(biblioteca::listar(c, &biblioteca::Filtro::default())?.into_iter().filter(|d| !d.propio && !ya.contains(&d.id) && ficha::identificador(&crate::identificar::ids(&d.doi, &d.otro_id)).is_some()).collect())
        })
        .await?;
    if docs.is_empty() {
        return Err(malo("Todo lo que tiene DOI u otro identificador ya tiene su ficha."));
    }
    let t = app.tareas.nueva(format!("Completar los datos de {} obras", docs.len()));
    let (app2, t2) = (app.clone(), t.clone());
    tokio::spawn(async move {
        let total = docs.len();
        let (mut hechas, mut mal) = (0, vec![]);
        // de tres en tres: cada base tiene además su propia pausa entre peticiones
        let mut v = futures_util::stream::iter(docs).map(|d| { let app = app2.clone(); async move { (ficha_de(&app, &d).await, d) } }).buffer_unordered(3);
        while let Some((r, d)) = v.next().await {
            match r {
                Ok(_) => hechas += 1,
                Err(e) => mal.push(json!({"id": d.id, "titulo": d.titulo, "motivo": e.1})),
            }
            t2.avanzar(hechas + mal.len(), total, d.titulo);
            if t2.cancelada() {
                break;
            }
        }
        let nota = if mal.is_empty() { format!("{hechas} con su ficha") } else { format!("{hechas} con su ficha, {} sin ella", mal.len()) };
        t2.terminar(json!({"hechas": hechas, "sin_ficha": mal}), nota);
    });
    Ok(Json(json!({"tarea": t.id})))
}
