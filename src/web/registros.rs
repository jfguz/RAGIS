//! De dónde salen los registros de una revisión y cuáles son el mismo.
use super::citas::{documento, Papel};
use super::importacion::{avisos_json, leer_lista, leer_un_archivo};
use super::literatura::{armar, BuscaLit};
use super::{J, St, SUBIDA};
use crate::biblioteca::{self, Filtro};
use crate::estado::App;
use crate::formatos::Referencia;
use crate::literatura::{self, Fuente};
use crate::revision::{self, duplicados, importaciones, Importacion};
use crate::util::{fecha, malo, Res};
use axum::{
    extract::{DefaultBodyLimit, Multipart, Path as Ruta, Query, State},
    response::Response,
    routing::{get, post, put},
    Json, Router,
};
use rusqlite::{params, OptionalExtension};
use serde::Deserialize;
use serde_json::{json, Value};
use std::collections::BTreeMap;
use std::sync::Arc;

pub fn rutas() -> Router<Arc<App>> {
    Router::new()
        .route("/api/revisiones/{id}/importar", post(importar))
        .route("/api/revisiones/{id}/archivo", post(de_archivo).layer(DefaultBodyLimit::max(SUBIDA)))
        .route("/api/revisiones/{id}/biblioteca", post(de_biblioteca))
        .route("/api/revisiones/{id}/importar-obras", post(de_obras))
        .route("/api/revisiones/{id}/importar-busqueda", post(de_busqueda))
        .route("/api/revisiones/{id}/importaciones", get(ver_importaciones))
        .route("/api/revisiones/{id}/busqueda/informe", get(informe))
        .route("/api/revisiones/{id}/posibles", get(posibles).post(distintos))
        .route("/api/importaciones/{id}", put(cambiar).delete(deshacer))
        .route("/api/registros/{id}/duplicado", put(duplicado))
        .route("/api/registros/{id}/estudio", put(estudio))
}

#[derive(Deserialize)]
struct Lote {
    registros: Vec<Referencia>,
    #[serde(default)]
    fuente: String,
}

async fn importar(State(app): St, Ruta(id): Ruta<i64>, Json(l): Json<Lote>) -> J {
    let base = if l.fuente.trim().is_empty() { "manual".to_string() } else { l.fuente };
    Ok(Json(app.bd(move |c| revision::importar(c, id, &l.registros, &base)).await?))
}

async fn de_archivo(State(app): St, Ruta(id): Ruta<i64>, Query(mut de): Query<Importacion>, mut m: Multipart) -> J {
    let (nombre, texto) = leer_un_archivo(&mut m).await?;
    let crate::formatos::Lista { refs, formato, avisos } = leer_lista(&nombre, &texto)?;
    if de.base.trim().is_empty() {
        de.base = formato.to_string();
    }
    de.archivo = nombre;
    let mut v = app.bd(move |c| revision::importar_de(c, id, &refs, &de)).await?;
    v["formato"] = json!(formato);
    v["avisos"] = json!(avisos_json(avisos));
    Ok(Json(v))
}

async fn de_biblioteca(State(app): St, Ruta(id): Ruta<i64>, Json(b): Json<Value>) -> J {
    let lista: Vec<i64> = b["ids"].as_array().map(|a| a.iter().filter_map(Value::as_i64).collect()).unwrap_or_default();
    let v = app
        .bd(move |c| {
            let docs = biblioteca::listar(c, &Filtro::default())?;
            // las entrevistas y los textos propios no son estudios que cribar
            let refs: Vec<Referencia> = docs.iter().filter(|d| !d.propio && (lista.is_empty() || lista.contains(&d.id))).map(biblioteca::a_referencia).collect();
            if refs.is_empty() {
                return Err(malo("La biblioteca no tiene documentos que añadir."));
            }
            revision::importar(c, id, &refs, "Biblioteca")
        })
        .await?;
    Ok(Json(v))
}

#[derive(Deserialize)]
struct ObraEntrada {
    #[serde(flatten)]
    referencia: Referencia,
    #[serde(default)]
    fuentes: Vec<String>,
}

#[derive(Deserialize)]
struct ImportarObras {
    obras: Vec<ObraEntrada>,
    #[serde(default)]
    estrategia_id: Option<i64>,
}

/// Lo que se elige de una búsqueda. Una obra hallada en tres bases son tres registros: así los números de PRISMA cuadran.
/// De cada base se guarda lo que se le envió y cuántos resultados tenía, para PRISMA-S.
async fn de_obras(State(app): St, Ruta(id): Ruta<i64>, Json(b): Json<ImportarObras>) -> J {
    if b.obras.is_empty() {
        return Err(malo("No hay obras que importar."));
    }
    let v = app
        .bd(move |c| {
            let busqueda: Option<(String, String, i64)> = match b.estrategia_id {
                Some(e) => c.query_row("SELECT fuentes, filtros, creada FROM estrategias WHERE id=?", [e], |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?))).optional()?,
                None => None,
            };
            let (estados, filtros, dia) = busqueda.map(|(f, x, d)| (serde_json::from_str::<Value>(&f).unwrap_or_default(), importaciones::filtros_texto(&serde_json::from_str(&x).unwrap_or_default()), fecha(d))).unwrap_or_default();
            let mut grupos: BTreeMap<&'static str, Vec<Referencia>> = Default::default();
            for o in b.obras {
                let mut bases: Vec<&'static str> = o.fuentes.iter().filter_map(|x| Fuente::desde_id(x)).map(|f| f.nombre()).collect();
                if bases.is_empty() {
                    bases.push("Literatura");
                }
                for base in bases {
                    grupos.entry(base).or_default().push(o.referencia.clone());
                }
            }
            let (mut nuevos, mut duplicados) = (0, 0);
            for (base, refs) in grupos {
                let e = estados.as_array().into_iter().flatten().find(|x| x["nombre"] == base).cloned().unwrap_or_default();
                let de = Importacion { consulta: e["consulta_enviada"].as_str().unwrap_or("").into(), resultados: e["total"].as_i64(), filtros: filtros.clone(), fecha: dia.clone(), ..Importacion::de(base) };
                let r = revision::importar_de(c, id, &refs, &de)?;
                nuevos += r["nuevos"].as_i64().unwrap_or(0);
                duplicados += r["duplicados"].as_i64().unwrap_or(0);
            }
            if let Some(e) = b.estrategia_id {
                c.execute("UPDATE estrategias SET revision_id=? WHERE id=?", params![id, e])?;
            }
            Ok(json!({"nuevos": nuevos, "duplicados": duplicados}))
        })
        .await?;
    Ok(Json(v))
}

#[derive(Deserialize)]
struct ImportarBusqueda {
    #[serde(flatten)]
    busqueda: BuscaLit,
    /// Cuántos registros como mucho de cada base.
    #[serde(default)]
    max: Option<usize>,
}

/// Trae todos los resultados de cada base, página a página, en una tarea. Cada base entra por separado, con lo que se le
/// envió, cuántos tenía y cuántos se trajeron.
async fn de_busqueda(State(app): St, Ruta(id): Ruta<i64>, Json(b): Json<ImportarBusqueda>) -> J {
    app.bd(move |c| revision::obtener(c, id)).await?;
    let p = armar(&app, &b.busqueda)?;
    let max = b.max.unwrap_or(1000).clamp(1, 5000);
    let cred = app.cred();
    let traduccion = p.fuentes.iter().any(|f| f.en_ingles() && cred.vale(*f)).then(|| crate::traducir::preparar(&app, &p.q, &b.busqueda.en)).flatten();
    let filtros = importaciones::filtros_texto(&super::literatura::filtros_json(&p));
    let t = app.tareas.nueva(format!("Traer a la revisión: {}", p.q.chars().take(50).collect::<String>()));
    let (app2, t2) = (app.clone(), t.clone());
    tokio::spawn(async move {
        let mut hechas = vec![];
        let bases: Vec<Fuente> = p.fuentes.iter().copied().filter(|f| cred.vale(*f)).collect();
        for (i, &fu) in bases.iter().enumerate() {
            if t2.cancelada() {
                break;
            }
            let avance = |n: usize, total: usize| {
                t2.avanzar(i * 100 + n * 100 / total.max(1), bases.len() * 100, format!("{}: {n} de {total}", fu.nombre()));
                !t2.cancelada()
            };
            let (estado, refs) = literatura::motor::traer_todo(&app2.fuentes, &cred, &p, fu, traduccion.as_ref(), max, &avance).await;
            let mut v = json!({"base": fu.nombre(), "resultados": estado.total, "traidos": refs.len(), "aviso": estado.mensaje});
            if !refs.is_empty() {
                let de = Importacion { consulta: estado.consulta_enviada, resultados: Some(estado.total as i64), filtros: filtros.clone(), fecha: fecha(crate::util::ahora()), ..Importacion::de(fu.nombre()) };
                match app2.bd(move |c| revision::importar_de(c, id, &refs, &de)).await {
                    Ok(r) => (v["nuevos"], v["duplicados"]) = (r["nuevos"].clone(), r["duplicados"].clone()),
                    Err(e) => return t2.fallar(e.1),
                }
            }
            hechas.push(v);
        }
        let n = |k: &str| hechas.iter().filter_map(|x| x[k].as_i64()).sum::<i64>();
        let mensaje = format!("{} registros traídos: {} nuevos y {} repetidos.", n("traidos"), n("nuevos"), n("duplicados"));
        t2.terminar(json!({"bases": hechas}), mensaje);
    });
    Ok(Json(json!({"tarea": t.id})))
}

async fn ver_importaciones(State(app): St, Ruta(id): Ruta<i64>) -> J {
    Ok(Json(json!({"importaciones": app.bd(move |c| importaciones::listar(c, id)).await?})))
}

#[derive(Deserialize)]
struct Salida {
    #[serde(default)]
    formato: String,
    #[serde(default)]
    idioma: String,
}

async fn informe(State(app): St, Ruta(id): Ruta<i64>, Query(s): Query<Salida>) -> Res<Response> {
    let (r, v) = app.bd(move |c| Ok((revision::obtener(c, id)?, importaciones::listar(c, id)?))).await?;
    let en = s.idioma == "en";
    let nombre = format!("{}-{}", if en { "search" } else { "busqueda" }, r.nombre);
    let mut bloques = importaciones::documento(&v, &r.nombre, en);
    bloques.extend(revision::criterios::documento(&r, en));
    documento(&app, Papel { nombre: &nombre, titulo: if en { "Search" } else { "Búsqueda" }, apaisado: false, en }, &bloques, &s.formato).await
}

async fn cambiar(State(app): St, Ruta(id): Ruta<i64>, Json(i): Json<Importacion>) -> J {
    app.bd(move |c| importaciones::cambiar(c, id, &i)).await?;
    Ok(Json(json!({"ok": true})))
}

async fn deshacer(State(app): St, Ruta(id): Ruta<i64>) -> J {
    Ok(Json(json!({"quitados": app.bd(move |c| importaciones::deshacer(c, id)).await?})))
}

/// Las parejas que podrían ser la misma obra, cada una con los datos de las dos para compararlas.
async fn posibles(State(app): St, Ruta(id): Ruta<i64>) -> J {
    let v = app
        .bd(move |c| -> Res<Value> {
            let pares = duplicados::posibles(c, id)?;
            let regs: std::collections::HashMap<i64, _> = revision::registros(c, id, "todos")?.into_iter().map(|r| (r.id, r)).collect();
            let v: Vec<Value> = pares.iter().take(200).filter_map(|(a, b, m)| Some(json!({"a": regs.get(a)?, "b": regs.get(b)?, "motivo": m}))).collect();
            Ok(json!({"total": pares.len(), "parejas": v}))
        })
        .await?;
    Ok(Json(v))
}

#[derive(Deserialize)]
struct Pareja {
    a: i64,
    b: i64,
}

async fn distintos(State(app): St, Ruta(_): Ruta<i64>, Json(p): Json<Pareja>) -> J {
    app.bd(move |c| duplicados::distintos(c, p.a, p.b)).await?;
    Ok(Json(json!({"ok": true})))
}

#[derive(Deserialize)]
struct De {
    /// De cuál es duplicado, u otra publicación. Sin él, se deshace.
    de: Option<i64>,
}

async fn duplicado(State(app): St, Ruta(id): Ruta<i64>, Json(d): Json<De>) -> J {
    let queda = app
        .bd(move |c| match d.de {
            Some(de) => duplicados::unir(c, de, id).map(Some),
            None => duplicados::separar(c, id).map(|_| None),
        })
        .await?;
    Ok(Json(json!({"queda": queda})))
}

async fn estudio(State(app): St, Ruta(id): Ruta<i64>, Json(d): Json<De>) -> J {
    app.bd(move |c| duplicados::mismo_estudio(c, id, d.de)).await?;
    Ok(Json(json!({"ok": true})))
}
