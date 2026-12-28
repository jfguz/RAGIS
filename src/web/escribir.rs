//! Mientras se escribe: el borrador que se pega o el archivo que se sigue, y lo que la biblioteca dice de cada frase.
use super::literatura::{armar, ejecutar, BuscaLit};
use super::{J, St};
use crate::equipos::personas::Quien;
use crate::estado::App;
use crate::literatura::Fuente;
use crate::manuscrito::escribir::{self, Frase};
use crate::manuscrito::{matizar, proponer};
use crate::tareas::{fase, PROPONER};
use crate::util::{externo, malo, ruta_escrita};
use axum::{
    extract::{Query, State},
    routing::{get, post, put},
    Extension, Json, Router,
};
use serde::Deserialize;
use serde_json::{json, Value};
use std::sync::Arc;

pub fn rutas() -> Router<Arc<App>> {
    Router::new()
        .route("/api/escribir", post(mirar).delete(dejar))
        .route("/api/escribir/nuevas", get(nuevas))
        .route("/api/escribir/decision", put(decidir))
        .route("/api/escribir/referencias", post(existen))
        .route("/api/escribir/proponer", post(proponer_articulos))
        .route("/api/escribir/matizar", post(rehacer))
}

#[derive(Deserialize, Default)]
#[serde(default)]
struct Borrador {
    texto: String,
    /// Un archivo de este equipo: se vuelve a leer cada vez que se guarda.
    ruta: String,
    /// Solo este apartado (el número que se da en `apartados`); vacío, todo.
    apartado: Option<usize>,
    /// Solo enseñar lo que ya se sabe.
    sin_mirar: bool,
}

/// Quién escribe: 0 en el modo personal.
pub(crate) fn persona(q: &Option<Extension<Quien>>) -> i64 {
    q.as_ref().map_or(0, |q| q.persona.id)
}

fn parar(app: &App, mesa: &escribir::Taller) {
    if let Some(t) = mesa.tarea.lock().unwrap_or_else(|x| x.into_inner()).take() {
        app.tareas.cancelar(t.id);
    }
}

/// Cada apartado con su título y cuántas afirmaciones tiene.
fn apartados(v: &[Frase]) -> (Vec<Value>, Vec<usize>) {
    let (mut sal, mut de): (Vec<(String, usize)>, Vec<usize>) = (vec![], vec![]);
    for f in v {
        if f.clase == "titulo" || sal.is_empty() {
            sal.push((if f.clase == "titulo" { f.texto.clone() } else { String::new() }, 0));
        }
        sal.last_mut().unwrap().1 += usize::from(f.clase == "afirmacion");
        de.push(sal.len() - 1);
    }
    (sal.into_iter().enumerate().map(|(i, (t, n))| json!({"n": i, "titulo": t, "afirmaciones": n})).collect(), de)
}

async fn mirar(State(app): St, quien: Option<Extension<Quien>>, Json(b): Json<Borrador>) -> J {
    let mesa = app.taller(persona(&quien));
    if app.equipo && !b.ruta.trim().is_empty() {
        return Err(malo("En un servidor compartido no se abren archivos del servidor: pega el texto."));
    }
    let (leido, guardado, nombre) = if b.ruta.trim().is_empty() {
        if b.texto.chars().filter(|c| c.is_alphabetic()).count() < 12 {
            return Err(malo("Pega un párrafo de tu texto o di qué archivo estás escribiendo."));
        }
        if b.texto.chars().count() > 200_000 {
            return Err(malo("Es demasiado texto para pegarlo: di mejor dónde está el archivo."));
        }
        (escribir::de_texto(&b.texto), 0, String::new())
    } else {
        let ruta = ruta_escrita(&b.ruta);
        let r2 = ruta.clone();
        let (l, g) = tokio::task::spawn_blocking(move || escribir::de_archivo(&r2)).await.map_err(|e| externo(e.to_string()))?.map_err(malo)?;
        (l, g, ruta.file_name().map(|x| x.to_string_lossy().into_owned()).unwrap_or_default())
    };
    *mesa.ruta.lock().unwrap_or_else(|x| x.into_inner()) = (!nombre.is_empty()).then(|| ruta_escrita(&b.ruta));
    let docs = Arc::new(app.bd(|c| Ok(crate::biblioteca::listar(c, &Default::default())?)).await?);
    let mut todas = escribir::frases(leido, &docs);
    if todas.iter().any(|f| f.citas.iter().any(|c| c.falta == "anio_distinto")) {
        let oficiales = app.bd(|c| crate::pendientes::al_citar(c, None)).await?;
        escribir::culpa_de_la_ficha(&mut todas, &oficiales);
    }
    let (lista, de) = apartados(&todas);
    let (frases, de): (Vec<Frase>, Vec<usize>) = todas.into_iter().zip(de).filter(|(_, n)| b.apartado.is_none_or(|a| a == *n)).unzip();
    let (claves, modelo) = (frases.iter().map(|f| f.clave.clone()).collect::<Vec<_>>(), app.cfg().destino().1);
    {
        // se suman a las de antes: puede tener el borrador abierto en dos pestañas
        let mut suyas = mesa.claves.lock().unwrap_or_else(|x| x.into_inner());
        if suyas.len() > 5000 {
            suyas.clear();
        }
        suyas.extend(claves.iter().filter(|k| !k.is_empty()).cloned());
    }
    let (guardadas, decisiones, desde) = app
        .bd(move |c| {
            let firma = escribir::firma(c, &modelo)?;
            let g = claves.iter().map(|k| if k.is_empty() { Ok(None) } else { escribir::guardada(c, k, &firma) }).collect::<Result<Vec<_>, _>>()?;
            Ok((g, escribir::decisiones(c)?, escribir::ultima(c)?))
        })
        .await?;
    let mut vistas = std::collections::HashSet::new();
    let pendientes: Vec<Frase> = frases.iter().zip(&guardadas).filter(|(f, g)| f.clase == "afirmacion" && !g.as_ref().is_some_and(|g| g.completa && !g.vieja) && vistas.insert(f.clave.clone())).map(|x| x.0.clone()).collect();
    let salida: Vec<Value> = frases
        .iter()
        .zip(guardadas)
        .zip(de)
        .map(|((f, g), n)| {
            let mut v = serde_json::to_value(f).unwrap_or_default();
            v["apartado"] = json!(n);
            v["guardada"] = json!(g);
            v["decisiones"] = json!(decisiones.get(&f.clave));
            v
        })
        .collect();
    if !b.sin_mirar {
        parar(&app, &mesa);
    }
    let faltan = pendientes.len();
    let tarea = (faltan > 0 && !b.sin_mirar).then(|| {
        let t = app.tareas.nueva("Mirar lo que escribes");
        *mesa.tarea.lock().unwrap_or_else(|x| x.into_inner()) = Some(t.clone());
        let (app2, t2, mesa) = (app.clone(), t.clone(), mesa.clone());
        tokio::spawn(async move {
            match escribir::mirar(&app2, &mesa, pendientes, docs, t2.clone()).await {
                Ok(n) => t2.terminar(json!({"frases": n}), format!("{n} frases miradas")),
                Err(e) => t2.fallar(e),
            }
        });
        t.id
    });
    Ok(Json(json!({"archivo": nombre, "guardado": guardado, "apartados": lista, "frases": salida, "faltan": faltan, "tarea": tarea, "desde": desde})))
}

async fn dejar(State(app): St, quien: Option<Extension<Quien>>) -> J {
    let mesa = app.taller(persona(&quien));
    parar(&app, &mesa);
    *mesa.ruta.lock().unwrap_or_else(|x| x.into_inner()) = None;
    Ok(Json(json!({"ok": true})))
}

#[derive(Deserialize)]
struct Desde {
    desde: i64,
}

/// Lo mirado después de `desde`, si sigue trabajando y cuándo se guardó el archivo por última vez.
async fn nuevas(State(app): St, quien: Option<Extension<Quien>>, Query(d): Query<Desde>) -> J {
    let mesa = app.taller(persona(&quien));
    let (modelo, claves) = (app.cfg().destino().1, mesa.claves.lock().unwrap_or_else(|x| x.into_inner()).clone());
    let v = app
        .bd(move |c| {
            let firma = escribir::firma(c, &modelo)?;
            Ok(escribir::nuevas(c, d.desde, &firma, &claves)?)
        })
        .await?;
    let ruta = mesa.ruta.lock().unwrap_or_else(|x| x.into_inner()).clone();
    let tarea = mesa.tarea.lock().unwrap_or_else(|x| x.into_inner()).as_ref().map(|t| t.json());
    Ok(Json(json!({"nuevas": v, "guardado": ruta.and_then(|r| escribir::guardado(&r)), "tarea": tarea})))
}

#[derive(Deserialize)]
struct Decision {
    huella: String,
    #[serde(default)]
    doc_id: i64,
    decision: String,
}

async fn decidir(State(app): St, Json(d): Json<Decision>) -> J {
    app.bd(move |c| escribir::decidir(c, &d.huella, d.doc_id, &d.decision)).await?;
    Ok(Json(json!({"ok": true})))
}

#[derive(Deserialize)]
struct Referencias {
    textos: Vec<String>,
}

/// Las referencias del borrador que no están en la biblioteca, comprobadas en Crossref y DataCite cuando la persona lo pide.
async fn existen(State(app): St, Json(r): Json<Referencias>) -> J {
    if app.cfg().modo_sin_red {
        return Err(malo("Está puesto el modo sin red: quítalo en Ajustes para comprobar las referencias."));
    }
    if r.textos.is_empty() || r.textos.len() > 80 || r.textos.iter().any(|t| t.chars().count() > 2000) {
        return Err(malo("Comprueba como mucho 80 referencias de una vez."));
    }
    Ok(Json(json!({"referencias": crate::manuscrito::existen(&app, &r.textos).await})))
}

#[derive(Deserialize)]
struct Una {
    frase: String,
}

#[derive(Deserialize, Default)]
#[serde(default)]
struct Rehacer {
    frase: String,
    /// El documento que la frase cita, y las palabras suyas que ya se encontraron.
    doc_id: i64,
    apoyo: String,
    /// En vez de un documento, los pasajes que hay que mirar.
    pasajes: Vec<String>,
}

/// La frase dicha como su fuente permite. Se contesta en el momento: son unos segundos.
async fn rehacer(State(app): St, Json(d): Json<Rehacer>) -> J {
    let n = d.frase.trim().chars().count();
    if !(12..=1500).contains(&n) {
        return Err(malo("Escribe una frase completa."));
    }
    let m = if d.pasajes.is_empty() {
        matizar::con_documento(&app, &d.frase, d.doc_id, &d.apoyo).await
    } else {
        matizar::matizar(&app.ia(matizar::TAREA), &d.frase, &d.pasajes.iter().map(String::as_str).collect::<Vec<_>>(), "").await
    };
    Ok(Json(json!(m.map_err(externo)?)))
}

async fn proponer_articulos(State(app): St, Json(u): Json<Una>) -> J {
    let frase = u.frase.trim().to_string();
    if frase.chars().count() < 12 || frase.chars().count() > 1500 {
        return Err(malo("Escribe una frase completa."));
    }
    // comprueba de paso que se puede salir a buscar (modo sin red, bases elegidas)
    let mut base = armar(&app, &BuscaLit { q: "sentido".into(), idiomas: "todos".into(), por_fuente: Some(15), ..Default::default() })?;
    // Crossref tarda más de diez segundos por búsqueda y casi nunca trae el resumen, que es lo que se lee aquí
    if base.fuentes.iter().any(|f| !matches!(f, Fuente::Crossref | Fuente::DataCite)) {
        base.fuentes.retain(|f| !matches!(f, Fuente::Crossref | Fuente::DataCite));
    }
    let corta: String = frase.chars().take(60).collect();
    let tarea = app.tareas.nueva(format!("Buscar artículos que digan «{corta}»"));
    let (app2, t) = (app.clone(), tarea.clone());
    tokio::spawn(tarea.clone().con_fases(PROPONER, async move {
        let r = async {
            fase("buscar");
            t.avanzar(0, 10, "Eligiendo las palabras de búsqueda…");
            let q = proponer::palabras(&app2.ia(proponer::TAREA), &frase).await?;
            if q.is_empty() {
                return Err("No se encontraron palabras con las que buscar: prueba a decir la frase de otra manera.".to_string());
            }
            t.avanzar(1, 10, format!("Buscando «{}»…", q.join("» · «")));
            let (mut listas, mut fallo) = (vec![], String::new());
            for r in futures_util::future::join_all(q.iter().map(|x| {
                let (app, p) = (app2.clone(), proponer::peticion(&base, x));
                async move { ejecutar(&app, &p, "no", &|_| {}, None).await }
            }))
            .await
            {
                match r {
                    Ok(mut v) => listas.push(v["obras"].take()),
                    Err(e) => fallo = e.1,
                }
            }
            if listas.is_empty() {
                return Err(fallo);
            }
            let obras = proponer::reunir(listas);
            let vistas = obras.len();
            fase("leer");
            let v = proponer::leer(&app2, &frase, obras, || t.cancelada(), |i, n| t.avanzar(3 + i * 7 / n.max(1), 10, format!("Leyendo el resumen {} de {n}", i + 1))).await?;
            crate::usos::anotar(&app2, proponer::TAREA, &frase.chars().take(120).collect::<String>()).await;
            Ok(json!({"busquedas": q, "vistas": vistas, "obras": v}))
        }
        .await;
        match r {
            Ok(v) => t.terminar(v, "Listo"),
            Err(e) => t.fallar(e),
        }
    }));
    Ok(Json(json!({"tarea": tarea.id})))
}
