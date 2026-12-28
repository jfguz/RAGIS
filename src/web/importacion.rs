//! Entrada de documentos: archivos sueltos, carpetas, Zotero, bibliografías y PDF de acceso abierto.
use super::{J, St, SUBIDA};
use crate::biblioteca::{self, Resultado as Importado};
use crate::estado::App;
use crate::formatos;
use crate::importar::{self, limpiar_nombre};
use crate::util::{log, malo, ruta_escrita, Fallo, Res};
use crate::{extraer, vincular};
use axum::{
    extract::{DefaultBodyLimit, Multipart, Path as Ruta, State},
    routing::{get, post},
    Json, Router,
};
use rusqlite::params;
use serde::Deserialize;
use serde_json::{json, Value};
use std::path::PathBuf;
use std::sync::Arc;

pub fn rutas() -> Router<Arc<App>> {
    Router::new()
        .route("/api/subir", post(subir).layer(DefaultBodyLimit::max(SUBIDA)))
        .route("/api/documentos/{id}/archivo", post(adjuntar).layer(DefaultBodyLimit::max(SUBIDA)))
        .route("/api/documentos/{id}/acceso-abierto", post(acceso_abierto_uno))
        .route("/api/acceso-abierto", post(acceso_abierto_todos))
        .route("/api/importar/carpeta", post(importar_carpeta))
        .route("/api/importar/vincular", post(vincular_carpeta))
        .route("/api/importar/zotero", get(bases_zotero).post(importar_zotero))
        .route("/api/importar/bibliografia", post(importar_bibliografia).layer(DefaultBodyLimit::max(SUBIDA)))
}

async fn subir(State(app): St, mut m: Multipart) -> J {
    let mut resultados = vec![];
    while let Some(campo) = m.next_field().await.map_err(super::mal_subido)? {
        let nombre = limpiar_nombre(campo.file_name().unwrap_or("archivo"));
        let bytes = campo.bytes().await.map_err(super::mal_subido)?;
        resultados.push(importar::archivo(&app, &nombre, bytes.to_vec(), "subida").await);
    }
    if resultados.is_empty() {
        return Err(malo("No llegó ningún archivo."));
    }
    app.hay_vectores_pendientes.notify_one();
    Ok(Json(json!({"resumen": biblioteca::resumen(&resultados), "resultados": resultados})))
}

#[derive(Deserialize)]
struct Carpeta {
    ruta: String,
    #[serde(default)]
    subcarpetas: bool,
}

async fn importar_carpeta(State(app): St, Json(c): Json<Carpeta>) -> J {
    let ruta = ruta_escrita(&c.ruta);
    if !ruta.is_absolute() || !ruta.is_dir() {
        return Err(malo(format!("No encuentro la carpeta «{}» (escribe la ruta completa).", c.ruta.trim())));
    }
    let mut archivos = vec![];
    vincular::archivos_de(&ruta, c.subcarpetas, &mut archivos);
    if archivos.is_empty() {
        return Err(malo(format!("No hay archivos admitidos en la carpeta ({}).", extraer::FORMATOS.join(", "))));
    }
    let total = archivos.len();
    let tarea = app.tareas.nueva(format!("Importar carpeta {}", ruta.file_name().map(|x| x.to_string_lossy().into_owned()).unwrap_or_default()));
    let (app2, t) = (app.clone(), tarea.clone());
    tokio::spawn(async move {
        let mut resultados = vec![];
        for (i, a) in archivos.iter().enumerate() {
            if t.cancelada() {
                break;
            }
            let nombre = a.file_name().map(|x| x.to_string_lossy().into_owned()).unwrap_or_default();
            t.avanzar(i, total, format!("{} de {total}: {nombre}", i + 1));
            let r = match tokio::fs::read(a).await {
                Ok(b) => importar::archivo(&app2, &nombre, b, "carpeta").await,
                Err(e) => json!({"estado": "error", "archivo": nombre, "error": e.to_string()}),
            };
            let lleno = r["error"] == crate::util::SIN_SITIO;
            resultados.push(r);
            if lleno {
                // ninguno de los que quedan va a entrar
                let dentro = resultados.iter().filter(|r| r["estado"] != "error").count();
                return t.fallar(format!("No queda espacio en el disco: han entrado {dentro} archivos y faltan {}. Libera espacio y vuelve a importar la carpeta: los que ya están no se repiten.", total - dentro));
            }
            if i % 8 == 7 {
                app2.hay_vectores_pendientes.notify_one();
            }
        }
        let resumen = biblioteca::resumen(&resultados);
        let errores: Vec<&Value> = resultados.iter().filter(|r| r["estado"] == "error").collect();
        t.terminar(
            json!({"resumen": resumen, "errores": errores}),
            format!("{} nuevos, {} completados, {} repetidos, {} con error", resumen["nuevos"], resumen["completados"], resumen["repetidos"], resumen["errores"]),
        );
        app2.hay_vectores_pendientes.notify_one();
    });
    Ok(Json(json!({"tarea": tarea.id, "archivos": total})))
}

/// Une los PDF de una carpeta con los documentos que ya están (recupera el original y las páginas).
async fn vincular_carpeta(State(app): St, Json(c): Json<Carpeta>) -> J {
    let ruta = ruta_escrita(&c.ruta);
    if !ruta.is_absolute() || !ruta.is_dir() {
        return Err(malo(format!("No encuentro la carpeta «{}» (escribe la ruta completa).", c.ruta.trim())));
    }
    let tarea = app.tareas.nueva("Vincular originales");
    let (app2, t) = (app.clone(), tarea.clone());
    tokio::spawn(async move {
        let r = vincular::carpeta(&app2, &ruta, |i, n, nombre| {
            t.avanzar(i, n, format!("{} de {n}: {nombre}", i + 1));
            !t.cancelada()
        })
        .await;
        match r {
            Ok(v) => {
                let n = |k: &str| v[k].as_array().map(Vec::len).unwrap_or(0);
                let m = format!("{} unidos, {} ya estaban, {} sin pareja, {} con error", n("unidos"), v["ya_estaban"], n("sin_pareja"), n("errores"));
                t.terminar(v, m)
            }
            Err(e) => t.fallar(e),
        }
    });
    Ok(Json(json!({"tarea": tarea.id})))
}

async fn bases_zotero() -> J {
    Ok(Json(json!({"bases": crate::zotero::bases()})))
}

/// Etiquetas, colecciones, notas y subrayados de un elemento. Al volver a importar solo se añade lo que falta: nunca se
/// quita ni se cambia lo que hayas hecho aquí. Devuelve si hubo cambios y cuántos subrayados entraron.
fn traer_lo_tuyo(con: &rusqlite::Connection, id: i64, e: &crate::zotero::Elemento, nuevo: bool) -> Res<(bool, usize)> {
    let mut cambios = false;
    let (antes, notas): (String, String) = con.query_row("SELECT etiquetas, notas FROM documentos WHERE id=?", [id], |r| Ok((r.get(0)?, r.get(1)?)))?;
    // las colecciones solo entran la primera vez: son una etiqueta más («Tesis / Capítulo 2») y las podrías haber quitado
    let mut todas: Vec<String> = vec![antes.clone()];
    todas.extend(e.etiquetas.iter().cloned());
    if nuevo {
        todas.extend(e.colecciones.iter().cloned());
    }
    let ahora_si = biblioteca::normalizar_etiquetas(&todas.join(","));
    if ahora_si != biblioteca::normalizar_etiquetas(&antes) {
        con.execute("UPDATE documentos SET etiquetas=? WHERE id=?", params![ahora_si, id])?;
        cambios = true;
    }
    if notas.trim().is_empty() && !e.notas.is_empty() {
        con.execute("UPDATE documentos SET notas=? WHERE id=?", params![e.notas, id])?;
        cambios = true;
    }
    let mut n = 0;
    for a in &e.anotaciones {
        n += con.execute(
            "INSERT INTO recortes(doc_id, pagina, texto, nota, creado) SELECT ?1,?2,?3,?4,?5
             WHERE NOT EXISTS (SELECT 1 FROM recortes WHERE doc_id=?1 AND texto=?3 AND pagina IS ?2)",
            params![id, a.pagina, a.texto, a.nota, crate::util::ahora()],
        )?;
    }
    Ok((cambios || n > 0, n))
}

/// Importa una base de Zotero (solo lectura): metadatos de Zotero y, si hay PDF, su texto.
pub fn importar_desde_zotero(con: &mut rusqlite::Connection, datos: &std::path::Path, ruta: &std::path::Path, avanzar: &dyn Fn(usize, usize, &str) -> bool) -> Res<Value> {
    let elementos = crate::zotero::leer(ruta)?;
    let mut lote = biblioteca::Lote::leer(con)?;
    let total = elementos.len();
    let (mut nuevos, mut con_texto, mut repetidos, mut errores) = (0, 0, 0, vec![]);
    let (mut sin_archivo, mut adjuntos_sin_usar, mut faltan) = (0, 0, vec![]);
    let (mut recortes, mut cambiados) = (0, 0);
    for (i, e) in elementos.iter().enumerate() {
        if !avanzar(i, total, &e.referencia.titulo) {
            break;
        }
        let (id, nuevo) = match lote.guardar(con, &e.referencia, "zotero") {
            Ok(Importado::Nuevo { id, .. }) => (id, true),
            Ok(Importado::Repetido { id, .. }) | Ok(Importado::Completado { id, .. }) => (id, false),
            Err(f) => {
                errores.push(json!({"titulo": e.referencia.titulo, "error": f.1}));
                continue;
            }
        };
        if nuevo {
            nuevos += 1;
        } else {
            repetidos += 1;
        }
        let (c, n) = traer_lo_tuyo(con, id, e, nuevo)?;
        cambiados += usize::from(c && !nuevo);
        recortes += n;
        for f in &e.faltan {
            faltan.push(json!({"titulo": e.referencia.titulo, "adjunto": f}));
        }
        let es_referencia: bool = con.query_row("SELECT tipo='referencia' FROM documentos WHERE id=?", [id], |r| r.get(0))?;
        if !es_referencia {
            continue;
        }
        if e.pdfs.is_empty() {
            sin_archivo += 1;
            continue;
        }
        // el primer adjunto que dé texto (PDF principal, otro formato, instantánea HTML, suplemento)
        let mut fallos = vec![];
        let mut hecho = false;
        for (k, archivo) in e.pdfs.iter().enumerate() {
            let nombre = archivo.file_name().map(|x| x.to_string_lossy().into_owned()).unwrap_or_default();
            let r = std::fs::read(archivo)
                .map_err(|x| x.to_string())
                .and_then(|b| {
                    let l = extraer::leer(&nombre, &b)?;
                    // copia propia: si Zotero mueve o borra el adjunto, RAGIS conserva el suyo
                    let propio = importar::guardar_original(datos, &nombre, &b)?;
                    biblioteca::completar_texto(con, id, &propio.to_string_lossy(), &l).map_err(|f| f.1)
                });
            match r {
                Ok(_) => {
                    con_texto += 1;
                    adjuntos_sin_usar += e.pdfs.len() - k - 1;
                    hecho = true;
                    break;
                }
                Err(x) => fallos.push(json!({"archivo": nombre, "error": x})),
            }
        }
        if !hecho {
            errores.push(json!({"titulo": e.referencia.titulo, "adjuntos": fallos}));
        }
    }
    Ok(json!({"elementos": total, "nuevos": nuevos, "con_texto": con_texto, "repetidos": repetidos, "cambiados": cambiados, "recortes": recortes, "errores": errores,
              "solo_referencia": sin_archivo, "adjuntos_sin_usar": adjuntos_sin_usar, "adjuntos_que_faltan": faltan}))
}

async fn importar_zotero(State(app): St, Json(b): Json<Value>) -> J {
    let ruta = b["ruta"]
        .as_str()
        .filter(|x| !x.trim().is_empty())
        .map(ruta_escrita)
        .or_else(|| crate::zotero::bases().first().map(PathBuf::from))
        .ok_or_else(|| malo("No encontré Zotero en este equipo: escribe la ruta de zotero.sqlite."))?;
    if !ruta.is_file() {
        return Err(malo(format!("No existe el archivo {}", ruta.display())));
    }
    let tarea = app.tareas.nueva("Importar desde Zotero");
    let (app2, t) = (app.clone(), tarea.clone());
    tokio::task::spawn_blocking(move || {
        let r = app2.conexion().map_err(Fallo::from).and_then(|mut con| {
            importar_desde_zotero(&mut con, &app2.datos, &ruta, &|i, n, titulo| {
                t.avanzar(i, n, format!("{} de {n}: {titulo}", i + 1));
                !t.cancelada()
            })
        });
        match r {
            Ok(v) => {
                let faltan = v["adjuntos_que_faltan"].as_array().map(Vec::len).unwrap_or(0);
                let m = format!(
                    "{} nuevos ({} con texto, {} solo como referencia), {} ya estaban ({} puestos al día), {} subrayados, {} con error{}",
                    v["nuevos"], v["con_texto"], v["solo_referencia"], v["repetidos"], v["cambiados"], v["recortes"], v["errores"].as_array().map(Vec::len).unwrap_or(0),
                    if faltan > 0 { format!("; {faltan} adjuntos no están en el disco (¿solo en la nube de Zotero?)") } else { String::new() }
                );
                t.terminar(v, m)
            }
            Err(e) => t.fallar(e.1),
        }
        app2.invalidar_indice();
        app2.hay_vectores_pendientes.notify_one();
    });
    Ok(Json(json!({"tarea": tarea.id})))
}

/// Lo que el archivo no traía bien, para que la persona lo mire.
pub(crate) fn avisos_json(v: Vec<(String, String)>) -> Vec<Value> {
    v.into_iter().take(200).map(|(cual, que)| json!({"cual": cual, "que": que})).collect()
}

/// Una lista de referencias, en el formato que venga.
pub(crate) fn leer_lista(nombre: &str, texto: &str) -> Res<formatos::Lista> {
    let l = formatos::leer_lista(nombre, texto).ok_or_else(|| malo(formatos::NINGUNO))?;
    if l.refs.is_empty() {
        return Err(malo("El archivo no contiene referencias con título."));
    }
    Ok(l)
}

pub(crate) async fn leer_un_archivo(m: &mut Multipart) -> Res<(String, String)> {
    let campo = m.next_field().await.map_err(super::mal_subido)?.ok_or_else(|| malo("No llegó ningún archivo."))?;
    let nombre = limpiar_nombre(campo.file_name().unwrap_or("archivo"));
    let bytes = campo.bytes().await.map_err(super::mal_subido)?;
    Ok((nombre, crate::texto::codificacion::de_bytes(&bytes)))
}

async fn importar_bibliografia(State(app): St, mut m: Multipart) -> J {
    let (nombre, texto) = leer_un_archivo(&mut m).await?;
    let formatos::Lista { refs, formato, avisos } = leer_lista(&nombre, &texto)?;
    let (resultados, traido, lleva) = app
        .bd(move |c| {
            // de una vez: dos importaciones a la vez no meten la misma obra dos veces, y un corte no deja media lista
            let tx = c.transaction()?;
            let mut lote = biblioteca::Lote::leer(&tx)?;
            let (mut v, mut traido) = (vec![], biblioteca::apuntes::Traido::default());
            for r in &refs {
                v.push(match lote.guardar(&tx, r, &formato.to_lowercase()) {
                    Ok(x) => {
                        let (Importado::Nuevo { id, .. } | Importado::Repetido { id, .. } | Importado::Completado { id, .. }) = &x;
                        let t = biblioteca::apuntes::traer(&tx, *id, &r.apuntes)?;
                        (traido.fichas, traido.subrayados) = (traido.fichas + t.fichas, traido.subrayados + t.subrayados);
                        serde_json::to_value(x).unwrap_or_default()
                    }
                    Err(e) => json!({"estado": "error", "titulo": r.titulo, "error": e.1}),
                });
            }
            tx.commit()?;
            Ok((v, traido, refs.iter().any(|r| r.apuntes.hay())))
        })
        .await?;
    Ok(Json(json!({"formato": formato, "resumen": biblioteca::resumen(&resultados), "resultados": resultados, "apuntes": lleva.then_some(traido), "avisos": avisos_json(avisos)})))
}

async fn completar_con_pdf_abierto(app: &Arc<App>, id: i64) -> Result<usize, String> {
    let d = app.bd(move |c| biblioteca::obtener(c, id)).await.map_err(|e| e.1)?;
    super::obras::adjuntar_abierto(app, id, &crate::previas::Obra { titulo: d.titulo, doi: d.doi, ..Default::default() }).await
}

async fn acceso_abierto_uno(State(app): St, Ruta(id): Ruta<i64>) -> J {
    let titulo = app.bd(move |c| Ok(biblioteca::obtener(c, id)?.titulo)).await?;
    let t = app.tareas.nueva(format!("Buscar PDF abierto: {}", titulo.chars().take(60).collect::<String>()));
    let (app2, t2) = (app.clone(), t.clone());
    tokio::spawn(async move {
        t2.avanzar(0, 1, "Consultando las bases de acceso abierto…");
        match completar_con_pdf_abierto(&app2, id).await {
            Ok(p) => t2.terminar(json!({"id": id, "pasajes": p}), format!("Texto añadido ({p} pasajes)")),
            Err(e) => t2.fallar(e),
        }
    });
    Ok(Json(json!({"tarea": t.id})))
}

/// Busca el PDF abierto de todas las referencias con DOI, o solo de `{"ids": [...]}`.
async fn acceso_abierto_todos(State(app): St, cuerpo: axum::body::Bytes) -> J {
    let solo: Option<Vec<i64>> = serde_json::from_slice::<Value>(&cuerpo).ok().and_then(|v| v["ids"].as_array().map(|a| a.iter().filter_map(Value::as_i64).collect()));
    let ids: Vec<(i64, String)> = app
        .bd(move |c| {
            let mut st = c.prepare("SELECT id, titulo FROM documentos WHERE tipo='referencia' AND doi<>'' ORDER BY id")?;
            let v = st.query_map([], |r| Ok((r.get(0)?, r.get(1)?)))?.collect::<Result<Vec<(i64, String)>, _>>()?;
            Ok(v.into_iter().filter(|x| solo.as_ref().is_none_or(|s| s.contains(&x.0))).collect())
        })
        .await?;
    if ids.is_empty() {
        return Err(malo("No hay referencias con DOI pendientes de texto."));
    }
    let t = app.tareas.nueva(format!("Buscar PDF abiertos ({} referencias)", ids.len()));
    let (app2, t2) = (app.clone(), t.clone());
    tokio::spawn(async move {
        let (mut completados, mut sin_pdf) = (0, 0);
        let total = ids.len();
        for (i, (id, titulo)) in ids.into_iter().enumerate() {
            if t2.cancelada() {
                break;
            }
            t2.avanzar(i, total, titulo.chars().take(70).collect::<String>());
            match completar_con_pdf_abierto(&app2, id).await {
                Ok(_) => completados += 1,
                Err(_) => sin_pdf += 1,
            }
            tokio::time::sleep(std::time::Duration::from_millis(150)).await;
        }
        log("INFO", &format!("Acceso abierto: {completados} con texto, {sin_pdf} sin PDF descargable"));
        t2.terminar(json!({"completados": completados, "sin_pdf": sin_pdf}), format!("{completados} con texto añadido, {sin_pdf} sin PDF descargable"));
    });
    Ok(Json(json!({"tarea": t.id})))
}

async fn adjuntar(State(app): St, Ruta(id): Ruta<i64>, mut m: Multipart) -> J {
    let Some(campo) = m.next_field().await.map_err(super::mal_subido)? else {
        return Err(malo("No llegó ningún archivo."));
    };
    let nombre = campo.file_name().unwrap_or("archivo.pdf").to_string();
    if !extraer::admitido(&nombre) {
        return Err(malo(format!("Formato no admitido ({}).", extraer::FORMATOS.join(", "))));
    }
    let bytes = campo.bytes().await.map_err(super::mal_subido)?;
    let v = importar::adjuntar(&app, id, &nombre, bytes.to_vec()).await.map_err(malo)?;
    Ok(Json(v))
}
