//! Preguntar por una colección, paso a paso y guardando cada respuesta: si se para a mitad o se corta la conexión, lo hecho queda
//! y la próxima vez se sigue desde ahí. Lo ya preguntado no se vuelve a pedir, salvo que la persona quiera ponerlo al día.
use super::coleccion::{self, anotar_semilla, clave_comparten, clave_puente, Fila};
use super::pedir::{self, POR_PAGINA, RECIENTES, SIN_COPIAS};
use super::puntuar::ordenar;
use super::tablas::{guardar_lista, guardar_obras, leer_lista, leer_obras, sin_guardar, sin_repetir, Lista};
use super::Obra;
use crate::estado::App;
use crate::literatura::http::ErrorFuente;
use crate::literatura::{mensaje_error, Cred, Fuente};
use crate::tareas::Tarea;
use crate::util::{ahora, malo, Res};
use rusqlite::params;
use serde_json::{json, Value};
use std::collections::{HashMap, HashSet};
use std::sync::Arc;

/// De cuántas candidatas se piden los datos (título, año, lo que citan): cien por petición.
const CANDIDATAS: usize = 500;
/// Una referencia que citan más de estas obras no dice nada del tema (un manual de estadística, una guía de informes).
const MUY_CITADA: i64 = 3000;
/// Semillas por las que se pregunta quién las cita junto a otra: con más, las cuentas generales ya bastan.
const CON_PUENTES: usize = 30;
const PARADA: &str = "Se paró. Lo que ya se había consultado queda guardado.";

/// Por qué se dejó de preguntar.
enum Corte {
    Parada,
    /// OpenAlex no responde, o se acabó el cupo.
    Fuente(ErrorFuente),
    Base(String),
}
impl From<ErrorFuente> for Corte {
    fn from(e: ErrorFuente) -> Corte {
        Corte::Fuente(e)
    }
}
impl From<crate::util::Fallo> for Corte {
    fn from(e: crate::util::Fallo) -> Corte {
        Corte::Base(e.1)
    }
}

struct Paso<'a> {
    app: &'a Arc<App>,
    t: &'a Tarea,
    cred: Cred,
    id: i64,
    /// Volver a preguntar también por lo guardado.
    todo: bool,
    hechos: usize,
    total: usize,
    /// Lo que respondió OpenAlex a la última semilla por la que no se pudo preguntar.
    fallo: Option<ErrorFuente>,
}

impl Paso<'_> {
    fn dice(&mut self, m: impl Into<String>) -> Result<(), Corte> {
        if self.t.cancelada() {
            return Err(Corte::Parada);
        }
        self.t.avanzar(self.hechos, self.total, m);
        self.hechos += 1;
        Ok(())
    }
    async fn falta(&self, clave: &str) -> Result<bool, Corte> {
        let k = clave.to_string();
        Ok(self.todo || self.app.bd(move |c| leer_lista(c, &k)).await?.is_none())
    }
    async fn guardar(&self, clave: String, l: Lista, obras: Vec<Obra>) -> Result<(), Corte> {
        Ok(self.app.bd(move |c| { guardar_obras(c, &obras)?; guardar_lista(c, &clave, &l) }).await?)
    }
    /// Pide una lista de obras y la guarda con su clave.
    async fn lista(&self, clave: String, filtro: &str) -> Result<Lista, Corte> {
        let (total, obras) = pedir::lista(&self.app.fuentes, &self.cred, filtro, RECIENTES).await?;
        let l = Lista { total, ids: obras.iter().map(|o| o.id.clone()).collect(), ..Default::default() };
        self.guardar(clave, l.clone(), obras).await?;
        Ok(l)
    }
}

pub async fn lanzar(app: &Arc<App>, id: i64, todo: bool) -> Res<u64> {
    let filas = app.bd(move |c| coleccion::semillas(c, id)).await?;
    if filas.is_empty() {
        return Err(malo("Esta colección no tiene semillas: añade algún artículo."));
    }
    if app.fuentes.sin_red() {
        return Err(malo("El modo sin red está puesto: se ve lo que ya estaba guardado. Se quita en «Ajustes»."));
    }
    let nombre: String = app.bd(move |c| Ok(c.query_row("SELECT nombre FROM descubrir_colecciones WHERE id=?", [id], |r| r.get(0))?)).await?;
    let nombre = format!("Relacionados con «{nombre}»");
    // pulsar dos veces, o volver a abrir la página, no la empieza otra vez
    if let Some(t) = app.tareas.listar().iter().find(|t| t["nombre"] == nombre.as_str() && t["estado"] == "en curso") {
        return Ok(t["id"].as_u64().unwrap_or(0));
    }
    let tarea = app.tareas.nueva(nombre);
    let (app, t) = (app.clone(), tarea.clone());
    tokio::spawn(async move {
        match buscar(&app, &t, id, todo, filas).await {
            Ok(v) => {
                let n = v["sugerencias"].as_u64().unwrap_or(0);
                t.terminar(v, format!("{n} sugerencias"));
            }
            Err(e) => t.fallar(e),
        }
    });
    Ok(tarea.id)
}

async fn buscar(app: &Arc<App>, t: &Tarea, id: i64, todo: bool, filas: Vec<Fila>) -> Result<Value, String> {
    let mut p = Paso { app, t, cred: app.cred(), id, todo, hechos: 0, total: filas.len() * 3 + CANDIDATAS / POR_PAGINA + 3, fallo: None };
    let mut aviso = String::new();
    let completa;
    match con_openalex(&mut p, &filas).await {
        Ok(()) => completa = p.fallo.is_none(),
        Err(Corte::Parada) => return Err(PARADA.into()),
        Err(Corte::Base(e)) => return Err(e),
        Err(Corte::Fuente(e)) => {
            completa = false;
            aviso = format!("{}.", mensaje_error(Fuente::OpenAlex, &e, !p.cred.openalex_clave.is_empty()).trim_end_matches('.'));
            match solo_crossref(&mut p).await {
                Ok(0) => {}
                Ok(_) => aviso.push_str(" Se usaron las listas de referencias de Crossref: faltan las obras que citan a tus semillas."),
                Err(Corte::Parada) => return Err(PARADA.into()),
                Err(Corte::Base(e)) => return Err(e),
                Err(Corte::Fuente(_)) => aviso.push_str(" Crossref tampoco respondió."),
            }
        }
    }
    let texto = aviso.clone();
    let n = app
        .bd(move |c| {
            let n = coleccion::red(c, id)?.sugerencias().len();
            // sin nada nuevo que enseñar, la fecha sigue siendo la de lo que se ve
            c.execute("UPDATE descubrir_colecciones SET aviso=?1, pendiente=?2, consultada=CASE WHEN ?3 THEN ?4 ELSE consultada END WHERE id=?5", params![texto, !completa, completa || n > 0, ahora(), id])?;
            Ok(n)
        })
        .await
        .map_err(|e| e.1)?;
    if n == 0 && !completa {
        return Err(aviso);
    }
    Ok(json!({"id": id, "sugerencias": n, "aviso": aviso}))
}

async fn con_openalex(p: &mut Paso<'_>, filas: &[Fila]) -> Result<(), Corte> {
    let id = p.id;
    for f in filas.iter().filter(|f| f.estado != "sin_id") {
        semilla(p, f).await?;
    }
    // ya con su identificador, y sin las que resultaron ser la misma
    let suyas: Vec<String> = p.app.bd(move |c| coleccion::semillas(c, id)).await?.into_iter().map(|f| f.obra).filter(|o| o.starts_with('W')).collect();
    if let (true, Some(e)) = (suyas.is_empty(), &p.fallo) {
        return Err(Corte::Fuente(e.clone())); // no es una semilla rara: es OpenAlex
    }
    for (i, s) in suyas.iter().enumerate() {
        p.dice(format!("Quién cita a tus semillas ({} de {})", i + 1, suyas.len()))?;
        let clave = format!("citan:{s}");
        let l = if p.falta(&clave).await? { p.lista(clave, &format!("cites:{s},{SIN_COPIAS}")).await? } else { p.app.bd(move |c| leer_lista(c, &clave)).await?.unwrap_or_default() };
        if l.total <= POR_PAGINA as i64 {
            p.hechos += 1;
            continue; // se han leído todas: lo demás se cuenta aquí
        }
        p.dice(format!("Qué se cita junto a tus semillas ({} de {})", i + 1, suyas.len()))?;
        let clave = format!("junto:{s}");
        if p.falta(&clave).await? {
            let l = pedir::citadas_junto_a(&p.app.fuentes, &p.cred, s).await?;
            p.guardar(clave, l, vec![]).await?;
        }
        let clave = clave_puente(id, s);
        if (2..=CON_PUENTES).contains(&suyas.len()) && p.falta(&clave).await? {
            let otras = suyas.iter().filter(|x| *x != s).cloned().collect::<Vec<_>>().join("|");
            p.lista(clave, &format!("cites:{s},cites:{otras},{SIN_COPIAS}")).await?;
        }
    }
    candidatas(p).await?;
    p.dice("Buscando las que comparten referencias con tus semillas…")?;
    let lotes = p.app.bd(move |c| referencias_propias(c, id)).await?;
    for (n, (a, b)) in lotes.into_iter().enumerate() {
        match p.lista(clave_comparten(id, n), &format!("cites:{},cites:{},{SIN_COPIAS}", a.join("|"), b.join("|"))).await {
            // es la pregunta más pesada: si OpenAlex no llega a contestarla, lo demás vale igual
            Ok(_) | Err(Corte::Fuente(ErrorFuente::Respuesta(_) | ErrorFuente::Tiempo(_))) => {}
            Err(e) => return Err(e),
        }
    }
    Ok(())
}

/// Qué obra es y qué cita. Si OpenAlex la conoce sin su lista de referencias, o no la conoce, se mira en Crossref.
async fn semilla(p: &mut Paso<'_>, f: &Fila) -> Result<(), Corte> {
    p.dice(format!("Preguntando por «{}»", if f.titulo.is_empty() { &f.doi } else { &f.titulo }.chars().take(80).collect::<String>()))?;
    if f.obra.starts_with('W') && !p.todo {
        return Ok(());
    }
    let mut o = match pedir::una(&p.app.fuentes, &p.cred, &f.clave).await {
        // una respuesta rara a una semilla no impide seguir con las demás
        Err(e @ ErrorFuente::Respuesta(_)) => {
            p.fallo = Some(e);
            let (id, f) = (p.id, f.clone());
            return Ok(p.app.bd(move |c| anotar_semilla(c, id, &f, None, "error")).await?);
        }
        r => r?,
    };
    let sabe = o.is_some();
    if o.as_ref().is_none_or(|o| o.refs.is_empty()) && !f.doi.is_empty() {
        // sin respuesta de Crossref, la semilla se queda con lo que hay
        if let Ok((refs, nuevas)) = pedir::citadas_segun_crossref(&p.app.fuentes, &p.cred, &f.doi, true).await {
            if !refs.is_empty() {
                p.app.bd(move |c| guardar_obras(c, &nuevas)).await?;
                o = Some(Obra { refs, ..o.unwrap_or_else(|| de_la_fila(f)) });
            }
        }
    }
    let estado = if sabe { "ok" } else if o.is_some() { "crossref" } else { "no_esta" };
    let (id, f) = (p.id, f.clone());
    Ok(p.app.bd(move |c| anotar_semilla(c, id, &f, o.as_ref(), estado)).await?)
}

/// Una semilla que OpenAlex no conoce, con lo que dice la biblioteca.
fn de_la_fila(f: &Fila) -> Obra {
    let mut o = Obra { id: format!("doi:{}", f.doi), ..Default::default() };
    (o.referencia.titulo, o.referencia.autores, o.referencia.anio, o.referencia.doi) = (f.titulo.clone(), f.autores.clone(), f.anio, f.doi.clone());
    o.ids.doi = f.doi.clone();
    o
}

/// Los datos de las candidatas más cercanas, que hasta aquí son solo identificadores.
async fn candidatas(p: &mut Paso<'_>) -> Result<(), Corte> {
    let id = p.id;
    let faltan = p
        .app
        .bd(move |c| {
            let r = coleccion::red(c, id)?;
            let v: Vec<String> = ordenar(&r.semillas, &r.obras, &r.fuera).into_iter().take(CANDIDATAS).map(|s| s.id).collect();
            Ok(sin_guardar(c, &v)?.into_iter().filter(|x| x.starts_with('W')).collect::<Vec<_>>())
        })
        .await?;
    let n = faltan.len();
    for (i, lote) in faltan.chunks(POR_PAGINA).enumerate() {
        p.dice(format!("Leyendo los datos de {n} obras cercanas ({} de {})", i + 1, n.div_ceil(POR_PAGINA)))?;
        let v = pedir::fichas(&p.app.fuentes, &p.cred, lote).await?;
        p.app.bd(move |c| guardar_obras(c, &v)).await?;
    }
    Ok(())
}

/// Las referencias que mejor describen a las semillas, en dos repartos de dos mitades: una obra que cita algo de cada mitad
/// comparte al menos dos. Primero las que citan varias semillas y, a igualdad, las menos citadas por los demás.
pub fn referencias_propias(con: &rusqlite::Connection, id: i64) -> Res<Vec<(Vec<String>, Vec<String>)>> {
    let r = coleccion::red(con, id)?;
    let mut veces: HashMap<&String, usize> = HashMap::new();
    r.semillas.iter().flat_map(|s| &s.refs).filter(|x| x.starts_with('W')).for_each(|x| *veces.entry(x).or_default() += 1);
    let citas = |x: &String| r.obras.get(x).map_or(MUY_CITADA / 2, |o| o.citas);
    let mut v: Vec<(&String, usize)> = veces.into_iter().collect();
    v.sort_by(|a, b| b.1.cmp(&a.1).then(citas(a.0).cmp(&citas(b.0))).then(a.0.cmp(b.0)));
    let propias: Vec<String> = v.iter().map(|x| x.0).filter(|x| citas(x) <= MUY_CITADA).take(POR_PAGINA).cloned().collect();
    if propias.len() < 4 {
        return Ok(vec![]);
    }
    let mitades = |f: fn(usize) -> bool| -> (Vec<String>, Vec<String>) {
        let (a, b): (Vec<_>, Vec<_>) = propias.iter().cloned().enumerate().partition(|(i, _)| f(*i));
        (a.into_iter().map(|x| x.1).collect(), b.into_iter().map(|x| x.1).collect())
    };
    Ok(vec![mitades(|i| i % 2 == 0), mitades(|i| i / 2 % 2 == 0)])
}

/// Sin OpenAlex: solo se puede saber qué citan las semillas. Devuelve cuántas tienen su lista.
async fn solo_crossref(p: &mut Paso<'_>) -> Result<usize, Corte> {
    let id = p.id;
    let filas = p.app.bd(move |c| coleccion::semillas(c, id)).await?;
    let suyas: HashSet<String> = { let f: Vec<String> = filas.iter().map(|f| f.obra.clone()).collect(); p.app.bd(move |c| Ok(leer_obras(c, &f)?.into_iter().filter(|(_, o)| !o.refs.is_empty()).map(|x| x.0).collect())).await? };
    let mut n = 0;
    for f in filas.iter().filter(|f| !f.doi.is_empty() && !suyas.contains(&f.obra)) {
        p.dice(format!("Pidiendo a Crossref las referencias de «{}»", f.titulo.chars().take(60).collect::<String>()))?;
        let (refs, nuevas) = pedir::citadas_segun_crossref(&p.app.fuentes, &p.cred, &f.doi, false).await?;
        if refs.is_empty() {
            continue;
        }
        let o = Obra { refs: sin_repetir(refs), ..de_la_fila(f) };
        let f = f.clone();
        p.app.bd(move |c| { guardar_obras(c, &nuevas)?; anotar_semilla(c, id, &f, Some(&o), "crossref") }).await?;
        n += 1;
    }
    Ok(n)
}
