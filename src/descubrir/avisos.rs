//! Lo que se publica después cerca de una colección. Se apoya en las búsquedas vigiladas: la primera vez se toma nota de lo que
//! hay, y luego solo cuenta como nuevo lo que no había salido. Se mira cuando la persona quiere, en «Novedades».
use super::pedir::{self, RECIENTES, SIN_COPIAS};
use super::tablas::{guardar_obras, Biblioteca};
use super::{buscar, coleccion, Obra};
use crate::estado::App;
use crate::literatura::{mensaje_error, Fuente};
use crate::tareas::Tarea;
use crate::util::{ahora, fecha, malo, Res};
use crate::vigilancia;
use rusqlite::params;
use serde_json::{json, Value};
use std::collections::{BTreeMap, HashSet};
use std::sync::Arc;

/// Cuántas referencias tiene que compartir con las semillas una obra que no las cita.
const COMPARTIDAS: usize = 3;

/// Empieza a vigilar una colección. Devuelve la vigilancia.
pub async fn vigilar(app: &Arc<App>, id: i64) -> Res<i64> {
    app.bd(move |c| {
        let r = coleccion::red(c, id)?;
        if r.semillas.is_empty() {
            return Err(malo("Antes hay que buscar una vez: así se sabe qué artículos son tus semillas."));
        }
        let (nombre, ya): (String, Option<i64>) = c.query_row("SELECT nombre, vigilancia_id FROM descubrir_colecciones WHERE id=?", [id], |r| Ok((r.get(0)?, r.get(1)?)))?;
        if let Some(v) = ya {
            return Ok(v);
        }
        let v = vigilancia::crear(c, &nombre, "Relacionados con una colección de Descubrir", &json!({"descubrir": id}))?;
        c.execute("UPDATE descubrir_colecciones SET vigilancia_id=? WHERE id=?", params![v, id])?;
        Ok(v)
    })
    .await
}

pub async fn dejar(app: &Arc<App>, id: i64) -> Res<()> {
    app.bd(move |c| {
        c.execute("DELETE FROM vigilancias WHERE id=(SELECT vigilancia_id FROM descubrir_colecciones WHERE id=?)", [id])?;
        Ok(())
    })
    .await
}

/// Mira qué hay nuevo: lo publicado desde el año pasado que cita a una semilla o comparte referencias con ellas.
pub fn mirar(app: &Arc<App>, vigilancia: i64, id: i64, nombre: &str) -> u64 {
    let tarea = app.tareas.nueva(format!("Novedades de «{nombre}»"));
    let (app, t) = (app.clone(), tarea.clone());
    tokio::spawn(async move {
        match nuevas(&app, &t, id).await {
            Ok(v) => match app.bd(move |c| vigilancia::anotar(c, vigilancia, &v)).await {
                Ok(n) => t.terminar(json!({"id": vigilancia, "nuevas": n, "sin_respuesta": []}), format!("{n} novedades")),
                Err(e) => t.fallar(e.1),
            },
            Err(e) => t.fallar(e),
        }
    });
    tarea.id
}

async fn nuevas(app: &Arc<App>, t: &Tarea, id: i64) -> Result<Vec<Value>, String> {
    let anio: i64 = fecha(ahora())[..4].parse().unwrap_or(2026);
    let (r, lotes) = app.bd(move |c| Ok((coleccion::red(c, id)?, buscar::referencias_propias(c, id)?))).await.map_err(|e| e.1)?;
    let suyas: Vec<&str> = r.semillas.iter().map(|s| s.id.as_str()).filter(|x| x.starts_with('W')).collect();
    let desde = format!("from_publication_date:{}-01-01,{SIN_COPIAS}", anio - 1);
    let mut filtros = vec![];
    if !suyas.is_empty() {
        filtros.push(format!("cites:{},{desde}", suyas.join("|")));
    }
    filtros.extend(lotes.iter().map(|(a, b)| format!("cites:{},cites:{},{desde}", a.join("|"), b.join("|"))));
    let cred = app.cred();
    let mut obras: BTreeMap<String, Obra> = BTreeMap::new();
    let n = filtros.len();
    for (i, f) in filtros.iter().enumerate() {
        if t.cancelada() {
            return Err("Se paró antes de acabar.".into());
        }
        t.avanzar(i, n, "Preguntando a OpenAlex…");
        let (_, v) = pedir::lista(&app.fuentes, &cred, f, RECIENTES).await.map_err(|e| mensaje_error(Fuente::OpenAlex, &e, !cred.openalex_clave.is_empty()))?;
        obras.extend(v.into_iter().map(|o| (o.id.clone(), o)));
    }
    let citadas: HashSet<&String> = r.semillas.iter().flat_map(|s| &s.refs).collect();
    // algunas llevan un año imposible (2121)
    obras.retain(|x, o| {
        let comparte = o.refs.iter().filter(|y| citadas.contains(y)).count();
        !r.fuera.contains(x) && !suyas.contains(&x.as_str()) && o.referencia.anio.is_none_or(|a| a <= anio + 1) && (comparte >= COMPARTIDAS || o.refs.iter().any(|y| suyas.contains(&y.as_str())))
    });
    let total = r.filas.len();
    let razon = |o: &Obra| {
        let cita = suyas.iter().filter(|s| o.refs.iter().any(|x| x == *s)).count();
        let comparte = o.refs.iter().filter(|y| citadas.contains(y)).count();
        let citadas = (cita > 0).then(|| format!("Cita a {cita} de tus {total} semillas"));
        let comunes = (comparte > 0).then(|| if comparte == 1 { "Comparte 1 referencia con ellas".into() } else { format!("Comparte {comparte} referencias con ellas") });
        [citadas, comunes].into_iter().flatten().collect::<Vec<_>>().join(" · ")
    };
    let v: Vec<(Obra, String)> = obras.into_values().map(|o| { let r = razon(&o); (o, r) }).collect();
    app.bd(move |c| {
        guardar_obras(c, &v.iter().map(|x| x.0.clone()).collect::<Vec<_>>())?;
        let b = Biblioteca::leer(c)?;
        Ok(v.iter().map(|(o, r)| { let mut j = coleccion::a_json(o, &b); j["razon"] = json!(r); j }).collect())
    })
    .await
    .map_err(|e| e.1)
}
