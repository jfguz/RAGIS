//! Estado, salud, tareas, copias de seguridad y ajustes.
use super::{descarga, J, St};
use crate::equipos::personas::Quien;
use crate::estado::App;
use crate::util::{ahora, log, malo, no_existe, Fallo, Res};
use crate::{busqueda, extraer, literatura, respaldo};
use axum::{
    extract::{Extension, Path as Ruta, Query, State},
    http::StatusCode,
    response::Response,
    routing::{get, post},
    Json, Router,
};
use serde_json::{json, Value};
use std::sync::Arc;

pub fn rutas() -> Router<Arc<App>> {
    Router::new()
        .route("/api/estado", get(estado))
        .route("/api/pendientes", get(pendientes))
        .route("/api/decisiones", get(decisiones))
        .route("/api/salud", get(salud))
        .route("/api/tareas", get(tareas))
        .route("/api/tareas/{id}/cancelar", post(cancelar_tarea))
        .route("/api/respaldos", get(respaldos).post(crear_respaldo))
        .route("/api/respaldos/{nombre}", get(descargar_respaldo))
        .route("/api/respaldos/{nombre}/restaurar", post(restaurar))
        .route("/api/ajustes", get(ajustes).put(guardar_ajustes))
}

async fn estado(State(app): St) -> J {
    let cfg = app.cfg();
    let m = cfg.clave_vectores();
    let mut v = app
        .bd(move |c| {
            let n = |sql: &str| -> rusqlite::Result<i64> { c.query_row(sql, [], |r| r.get(0)) };
            Ok(json!({
                "documentos": n("SELECT count(*) FROM documentos WHERE tipo='texto' AND propio=0")?,
                "propios": n("SELECT count(*) FROM documentos WHERE propio=1")?,
                "referencias": n("SELECT count(*) FROM documentos WHERE tipo='referencia'")?,
                "pasajes": n("SELECT count(*) FROM pasajes")?,
                "pendientes": busqueda::pendientes(c, &m)?,
                "preguntas": n("SELECT count(*) FROM preguntas")?,
                "revisiones": n("SELECT count(*) FROM revisiones")?,
                "respaldo_medio": c.query_row("SELECT avg(respaldo) FROM (SELECT respaldo FROM preguntas ORDER BY id DESC LIMIT 20)", [], |r| r.get::<_, Option<f64>>(0))?,
            }))
        })
        .await?;
    let copias = respaldo::listar(&app.datos);
    v["version"] = json!(crate::VERSION);
    v["estado_vectores"] = json!(app.estado_vectores.lock().map(|x| x.clone()).unwrap_or_default());
    v["ia"] = super::proyecto::activo(&app);
    v["modelo_chat"] = v["ia"]["modelo"].clone();
    v["modelo_vectores"] = json!(cfg.modelo_vectores);
    v["papel"] = json!(cfg.papel);
    v["protegido"] = json!(app.protegido.load(std::sync::atomic::Ordering::Relaxed));
    v["tareas_activas"] = json!(app.tareas.activas());
    v["ultimo_respaldo"] = json!(copias.first());
    v["base_bytes"] = json!(std::fs::metadata(&app.ruta_db).map(|m| m.len()).unwrap_or(0));
    // en un servidor compartido no se dice dónde están los archivos
    v["datos"] = json!(if app.equipo { String::new() } else { app.datos.to_string_lossy().into_owned() });
    Ok(Json(v))
}

pub(super) async fn pendientes(State(app): St) -> J {
    Ok(Json(app.bd(|c| crate::pendientes::todo(c)).await?))
}

/// Lo que espera una respuesta de la persona, con lo que hace falta ver para darla.
async fn decisiones(State(app): St) -> J {
    Ok(Json(app.bd(|c| crate::decisiones::todo(c)).await?))
}

#[derive(serde::Deserialize)]
struct QueMirar {
    /// Solo lo de este equipo: ni una consulta fuera.
    local: Option<String>,
}

/// Cuánto queda en el disco y si alcanza: poco es no poder guardar otra copia de la base, que se hace antes de cada actualización.
fn espacio(libre: u64, ocupa: u64) -> (&'static str, String) {
    let (mb, gb) = (libre / 1_000_000, |b: u64| format!("{:.1}", b as f64 / 1e9).replace('.', ","));
    if libre < 200_000_000.max(ocupa) {
        ("error", format!("Solo quedan {mb} MB libres: lo que hagas puede no guardarse. Libera espacio antes de seguir."))
    } else if libre < 2_000_000_000.max(ocupa * 4) {
        ("aviso", format!("Quedan {} GB libres: pronto puede faltar sitio para las copias de seguridad.", gb(libre)))
    } else {
        ("ok", format!("Quedan {} GB libres.", gb(libre)))
    }
}

async fn salud(State(app): St, sesion: Option<Extension<Quien>>, Query(que): Query<QueMirar>) -> J {
    let cfg = app.cfg();
    let mut checks: Vec<Value> = vec![];
    let mut punto = |nombre: &str, estado: &str, detalle: String| checks.push(json!({"nombre": nombre, "estado": estado, "detalle": detalle}));
    let m = cfg.clave_vectores();
    let (integridad, fts, pendientes, pasajes, sin_anotar) = app
        .bd(move |c| {
            let sin_anotar = crate::auditoria::al_dia(c);
            let i: String = c.query_row("PRAGMA quick_check", [], |r| r.get(0))?;
            let f = c.execute("INSERT INTO pasajes_fts(pasajes_fts) VALUES('integrity-check')", []).map(|_| String::new()).unwrap_or_else(|e| e.to_string());
            let p: i64 = c.query_row("SELECT count(*) FROM pasajes", [], |r| r.get(0))?;
            Ok((i, f, busqueda::pendientes(c, &m)?, p, sin_anotar))
        })
        .await?;
    punto("Base de datos", if integridad == "ok" { "ok" } else { "error" }, if integridad == "ok" { "Integridad comprobada.".into() } else { integridad });
    punto("Índice de palabras (FTS5)", if fts.is_empty() { "ok" } else { "error" }, if fts.is_empty() { format!("{pasajes} pasajes indexados.") } else { fts });
    let (dir, base) = (app.datos.clone(), app.ruta_db.clone());
    let (libre, ocupa) = tokio::task::spawn_blocking(move || (crate::util::espacio_libre(&dir), respaldo::ocupa(&base))).await.unwrap_or_default();
    if let Some((estado, detalle)) = libre.map(|l| espacio(l, ocupa)) {
        punto("Espacio en el disco", estado, detalle);
    }
    if sin_anotar > 0 {
        punto("Auditoría", "error", format!("Cambios sin anotar todavía, por falta de sitio en el disco: {sin_anotar}. Libera espacio antes de cerrar RAGIS: si se cierra, esas anotaciones se pierden."));
    }
    let ia = super::proyecto::activo(&app);
    let otro = ia["id"] != "ollama";
    if otro || ia["externo"] == true {
        let quien = format!("{} con {}.", ia["nombre"].as_str().unwrap_or(""), ia["modelo"].as_str().unwrap_or(""));
        match ia["veto"].as_str() {
            Some(v) => punto("Modelo de respuestas", "error", v.to_string()),
            None => match app.ia("").modelos_de_respuesta().await {
                Ok(_) => punto("Modelo de respuestas", "ok", if ia["externo"] == true { format!("{quien} Lo que se le pregunta sale de este equipo.") } else { quien }),
                Err(e) => punto("Modelo de respuestas", "error", e),
            },
        }
    }
    // en qué dirección está lo sabe quien lleva los ajustes
    let suya = sesion.is_none_or(|q| q.puede("ajustes"));
    match app.ia("").modelos().await {
        Ok(modelos) => {
            punto("Ollama", "ok", if suya { format!("Responde en {} ({} modelos).", cfg.ollama, modelos.len()) } else { format!("Responde ({} modelos).", modelos.len()) });
            for (rol, modelo) in [("Modelo de respuestas", &cfg.modelo_chat), ("Modelo de vectores", &cfg.modelo_vectores)].into_iter().skip(usize::from(otro)) {
                let ok = modelos.iter().any(|x| x == modelo || x.trim_end_matches(":latest") == modelo.trim_end_matches(":latest"));
                punto(rol, if ok { "ok" } else { "error" }, if ok { format!("{modelo} está instalado en Ollama.") } else { format!("{modelo} no está instalado: ollama pull {modelo}") });
            }
        }
        Err(e) => punto("Ollama", "error", if suya { e } else { "Ollama no responde en el servidor.".into() }),
    }
    let estado_vectores = app.estado_vectores.lock().map(|x| x.clone()).unwrap_or_default();
    punto(
        "Búsqueda por significado",
        if pendientes == 0 { "ok" } else { "aviso" },
        if pasajes == 0 {
            "Aún no hay textos.".into()
        } else if pendientes == 0 {
            "Todos los textos están listos.".into()
        } else if let Some(motivo) = estado_vectores.strip_prefix("en espera: ") {
            format!("Faltan {pendientes} de {pasajes} y no se pueden generar ahora: {motivo}")
        } else {
            format!("Faltan {pendientes} de {pasajes} (se generan en segundo plano).")
        },
    );
    match extraer::motor_ocr() {
        Some(m) => punto("OCR", "ok", format!("{}: los PDF escaneados se leen con OCR.", m.nombre())),
        None => punto("OCR", "aviso", format!("Los PDF escaneados no se podrán leer. Para que RAGIS lea las imágenes, {}", extraer::COMO_INSTALAR_OCR)),
    }
    let copias = respaldo::listar(&app.datos);
    match copias.first() {
        Some(c) => {
            let horas = (ahora() - c.fecha) / 3600;
            let viejo = cfg.respaldo_cada_horas > 0 && horas > 2 * cfg.respaldo_cada_horas as i64;
            punto("Copia de seguridad", if viejo { "aviso" } else { "ok" }, format!("Última: {} (hace {horas} h). Guardadas: {}.", c.nombre, copias.len()));
        }
        None => punto("Copia de seguridad", "aviso", "Aún no hay copias. Se hace una automática a los pocos minutos de arrancar.".into()),
    }
    if que.local.is_none() {
        let (estado, detalle) = estado_fuentes(&app).await;
        punto("Bases científicas", estado, detalle);
    }
    let (carpeta, sensibles) = (app.datos.clone(), app.bd(|c| Ok(c.query_row("SELECT EXISTS(SELECT 1 FROM documentos WHERE propio=1) OR EXISTS(SELECT 1 FROM datos_tablas)", [], |r| r.get::<_, bool>(0))?)).await?);
    let cifrado = tokio::task::spawn_blocking(move || crate::disco::cifrado(&carpeta)).await.ok().flatten();
    punto(
        "Cifrado del disco",
        if cifrado == Some(true) || !sensibles { "ok" } else { "aviso" },
        match (cifrado, sensibles) {
            (Some(true), _) => "El disco donde está esta carpeta está cifrado.",
            (Some(false), true) => "Guardas datos de participantes en un disco sin cifrar: quien se lo lleve podría leerlos. Cífralo o pasa RAGIS a uno cifrado.",
            (Some(false), false) => "El disco donde está esta carpeta no está cifrado. Cífralo antes de guardar entrevistas o respuestas de participantes.",
            (None, _) => "No se pudo saber si el disco está cifrado. Compruébalo antes de guardar datos de personas.",
        }
        .into(),
    );
    punto(
        "Acceso",
        "ok",
        if app.equipo {
            "Cada persona entra con su cuenta.".into()
        } else if app.protegido.load(std::sync::atomic::Ordering::Relaxed) { "Protegido con contraseña.".into() } else { "Sin contraseña: solo se aceptan conexiones de este equipo.".into() },
    );
    Ok(Json(json!({"comprobaciones": checks})))
}

/// Sondeo de las bases activas para Salud. Nunca hace esperar a la página: si no hay un resultado de los últimos 10
/// minutos, lanza el sondeo en segundo plano (las bases lentas tardan hasta 25 s) y responde «comprobando».
async fn estado_fuentes(app: &Arc<App>) -> (&'static str, String) {
    if app.cfg().modo_sin_red {
        return ("ok", "Modo sin red activado: no se consulta ninguna base externa (solo la biblioteca local y Ollama).".into());
    }
    let ahora_s = ahora();
    let guardado = app.sondeo.lock().ok().and_then(|g| g.clone());
    let fresco = guardado.as_ref().map(|(t, _)| ahora_s - t < 600).unwrap_or(false);
    if !fresco && !app.sondeando.swap(true, std::sync::atomic::Ordering::SeqCst) {
        let app2 = app.clone();
        tokio::spawn(async move {
            let activas: Vec<literatura::Fuente> = app2.cfg().fuentes_activas.iter().filter_map(|i| literatura::Fuente::desde_id(i)).collect();
            let v = literatura::sondeo::sondear(&app2.fuentes, &app2.cred(), &activas).await;
            if let Ok(mut g) = app2.sondeo.lock() {
                *g = Some((ahora(), v));
            }
            app2.sondeando.store(false, std::sync::atomic::Ordering::SeqCst);
        });
    }
    let Some((_, v)) = guardado else {
        return ("aviso", "Comprobando las bases de literatura en segundo plano; vuelve a mirar en unos segundos (o pulsa «Probar las bases» en Ajustes).".into());
    };
    let partes: Vec<String> = v.iter().map(|s| if s.estado == "ok" { format!("{} ✓ {:.1} s", s.nombre, s.ms as f64 / 1000.0) } else { format!("{} ✗ {}", s.nombre, s.detalle) }).collect();
    let mut texto = partes.join(" · ");
    let cupo = app.fuentes.cupo_openalex.lock().ok().and_then(|c| c.clone());
    let sin_clave = app.cfg().openalex_clave.is_empty();
    if let Some(r) = cupo.as_ref().and_then(|c| c.restante_usd) {
        texto.push_str(&format!(" · cupo de OpenAlex hoy: {r:.2} USD"));
    }
    if sin_clave {
        texto.push_str(" · OpenAlex sin clave (el cupo gratuito se comparte; añade la tuya en Ajustes)");
    }
    let todas = v.iter().all(|s| s.estado == "ok");
    (if todas && !sin_clave { "ok" } else { "aviso" }, texto)
}

async fn tareas(State(app): St) -> J {
    Ok(Json(json!({"tareas": app.tareas.listar()})))
}

async fn cancelar_tarea(State(app): St, Ruta(id): Ruta<u64>) -> J {
    match app.tareas.se_puede_parar(id) {
        None => return Err(no_existe("No existe esa tarea.")),
        Some(false) => return Err(Fallo(StatusCode::FORBIDDEN, "Esa tarea es de otra persona: solo la para quien la empezó o quien lleva los ajustes del proyecto.".into())),
        Some(true) => app.tareas.cancelar(id),
    };
    Ok(Json(json!({"ok": true})))
}

async fn respaldos(State(app): St) -> J {
    Ok(Json(json!({"respaldos": respaldo::listar(&app.datos), "carpeta": if app.equipo { Default::default() } else { respaldo::carpeta(&app.datos) }})))
}

async fn crear_respaldo(State(app): St) -> J {
    let (c, aviso) = respaldo::hacer(&app).await.map_err(|e| Fallo(StatusCode::INTERNAL_SERVER_ERROR, e))?;
    log("INFO", &format!("Copia de seguridad creada: {}", c.nombre));
    Ok(Json(json!({"respaldo": c, "aviso": aviso})))
}

/// Vuelve a una copia. La base actual queda guardada como «antes-de-restaurar-…».
async fn restaurar(State(app): St, Ruta(nombre): Ruta<String>) -> J {
    if !respaldo::valido(&nombre) {
        return Err(malo("Nombre de copia no válido."));
    }
    let app2 = app.clone();
    let hecho = tokio::task::spawn_blocking(move || respaldo::restaurar(&app2.datos, &app2.ruta_db, &respaldo::carpeta(&app2.datos).join(&nombre), || app2.paso.cerrar(std::time::Duration::from_secs(30)))).await;
    // también si falló: pudo ser con la base ya cambiada
    releer_base(&app).await?;
    let antes = hecho.map_err(|e| Fallo(StatusCode::INTERNAL_SERVER_ERROR, e.to_string()))?.map_err(malo)?;
    Ok(Json(json!({"antes": antes})))
}

/// Lo que `App::nueva` recuerda de la base, leído otra vez. La declaración de datos decide si se puede usar un modelo de fuera:
/// tras volver a una copia no puede seguir valiendo la de antes. (Los ajustes están en `config.json`, que una copia no toca.)
async fn releer_base(app: &Arc<App>) -> Res<()> {
    let (proyecto, clave) = app.bd(|c| Ok((crate::proyecto::leer(c)?, crate::auth::hay_clave(c)?))).await?;
    *app.proyecto.write().unwrap_or_else(|x| x.into_inner()) = proyecto;
    app.protegido.store(clave, std::sync::atomic::Ordering::Relaxed);
    app.invalidar_indice();
    app.hay_vectores_pendientes.notify_one();
    Ok(())
}

async fn descargar_respaldo(State(app): St, Ruta(nombre): Ruta<String>) -> Res<Response> {
    if !respaldo::valido(&nombre) {
        return Err(malo("Nombre de copia no válido."));
    }
    let p = respaldo::carpeta(&app.datos).join(&nombre);
    let bytes = tokio::fs::read(&p).await.map_err(|_| no_existe("No existe esa copia."))?;
    Ok(descarga(&nombre, "application/vnd.sqlite3", bytes))
}

async fn ajustes(State(app): St, quien: Option<Extension<Quien>>) -> J {
    let modelos = app.ia("").modelos().await;
    let mut config = config_publica(&app.cfg());
    // en un servidor compartido, dónde está cada cosa y cómo acaban las claves no es asunto de todo el proyecto
    if let (true, Some(o)) = (app.equipo, config.as_object_mut()) {
        o.remove("respaldo_carpeta");
        if !quien.is_some_and(|q| q.puede("ajustes")) {
            o.remove("ollama");
            o.remove("hosts_extra");
            for k in CLAVES {
                if let Some(c) = o.get_mut(*k).and_then(Value::as_object_mut) {
                    c.remove("final");
                }
            }
        }
    }
    Ok(Json(json!({"config": config, "modelos": modelos.as_ref().ok(), "error_modelos": modelos.err()})))
}

/// Las claves nunca salen por la API: solo si están configuradas y sus últimos 4 caracteres.
const CLAVES: &[&str] = &["openalex_clave", "ncbi_clave", "scopus_clave", "scopus_institucion_clave", "wos_clave", "zotero_clave"];

fn config_publica(c: &crate::config::Config) -> Value {
    let mut v = serde_json::to_value(c).unwrap_or_default();
    // de las claves de los modelos, ni cuáles hay: eso lo dice /api/ia
    v.as_object_mut().map(|o| o.remove("ia_claves"));
    for k in CLAVES {
        let clave = v[*k].as_str().unwrap_or("").to_string();
        v[*k] = if clave.is_empty() {
            json!({"configurada": false})
        } else {
            let fin: String = clave.chars().rev().take(4).collect::<Vec<_>>().into_iter().rev().collect();
            json!({"configurada": true, "final": format!("…{fin}")})
        };
    }
    v
}

const EDITABLES: &[&str] =
    &["idioma", "papel", "ollama", "modelo_chat", "modelo_vectores", "pasajes_contexto", "similitud_minima", "respaldo_cada_horas", "respaldo_retener", "respaldo_carpeta", "hosts_extra", "parecido_ajeno", "contexto_en_vectores",
      "fuentes_activas", "openalex_clave", "ncbi_clave", "scopus_clave", "scopus_institucion_clave", "wos_clave", "zotero_clave", "biblioteca_acceso", "correo_contacto", "idiomas_literatura", "modo_sin_red"];

async fn guardar_ajustes(State(app): St, Json(b): Json<Value>) -> J {
    let actual = app.cfg();
    let mut v = serde_json::to_value(&actual).unwrap_or_default();
    let Some(obj) = b.as_object() else { return Err(malo("Ajustes no válidos.")) };
    for (k, val) in obj {
        if !EDITABLES.contains(&k.as_str()) {
            return Err(malo(format!("El ajuste «{k}» no se puede cambiar desde aquí.")));
        }
        // una clave que no llega (o llega null) se conserva; «» la borra; un texto la cambia
        if CLAVES.contains(&k.as_str()) {
            match val {
                Value::Null => continue,
                Value::String(s) => v[k] = json!(s.trim()),
                _ => return Err(malo(format!("«{k}» debe ser un texto."))),
            }
            continue;
        }
        v[k] = val.clone();
    }
    let mut nueva: crate::config::Config = serde_json::from_value(v).map_err(|e| malo(format!("Ajustes no válidos: {e}")))?;
    if !crate::config::idioma_valido(&nueva.idioma) {
        return Err(malo("La interfaz está en español (es) y en inglés (en)."));
    }
    if !matches!(nueva.papel.as_str(), "" | "carta") {
        return Err(malo("La hoja es A4 o carta."));
    }
    if !(nueva.ollama.starts_with("http://") || nueva.ollama.starts_with("https://")) {
        return Err(malo("La dirección de Ollama debe empezar por http:// o https://"));
    }
    if nueva.modelo_chat.trim().is_empty() || nueva.modelo_vectores.trim().is_empty() {
        return Err(malo("Elige un modelo para responder y otro para buscar por significado."));
    }
    if !(1..=20).contains(&nueva.pasajes_contexto) || !(1..=100).contains(&nueva.respaldo_retener) {
        return Err(malo("Pasajes por respuesta: de 1 a 20. Copias a conservar: de 1 a 100."));
    }
    if !nueva.respaldo_carpeta.trim().is_empty() {
        nueva.respaldo_carpeta = crate::util::ruta_escrita(&nueva.respaldo_carpeta).to_string_lossy().into_owned();
    }
    // antes de mirar si la carpeta existe: a quien lleva un proyecto no le toca saber qué hay en el servidor
    if app.equipo && (&nueva.ollama, &nueva.respaldo_carpeta, &nueva.hosts_extra) != (&actual.ollama, &actual.respaldo_carpeta, &actual.hosts_extra) {
        return Err(Fallo(StatusCode::FORBIDDEN, "Las direcciones y las carpetas las decide quien administra el servidor.".into()));
    }
    let segunda = nueva.respaldo_carpeta.trim();
    if !segunda.is_empty() && !(std::path::Path::new(segunda).is_absolute() && std::path::Path::new(segunda).is_dir()) {
        return Err(malo(format!("No encuentro la carpeta para la segunda copia: {segunda}")));
    }
    if !(0.0..=0.9).contains(&nueva.similitud_minima) || !(0.0..=0.9).contains(&nueva.parecido_ajeno) {
        return Err(malo("El parecido mínimo debe estar entre 0 y 0,9."));
    }
    if nueva.fuentes_activas.is_empty() || nueva.fuentes_activas.iter().any(|f| literatura::Fuente::desde_id(f).is_none()) {
        return Err(malo("Elige al menos una base de literatura de la lista."));
    }
    let acceso = nueva.biblioteca_acceso.trim();
    if !acceso.is_empty() && !(acceso.starts_with("https://") || acceso.starts_with("http://")) {
        return Err(malo("La dirección de tu biblioteca debe empezar por https://"));
    }
    let correo = nueva.correo_contacto.trim();
    if !correo.is_empty() {
        let ok = correo.len() <= 120 && correo.split_once('@').map(|(a, b)| !a.is_empty() && b.contains('.') && !b.starts_with('.') && !b.ends_with('.') && !correo.contains(char::is_whitespace)).unwrap_or(false);
        if !ok {
            return Err(malo("El correo de contacto no parece válido (usuario@dominio.org)."));
        }
    }
    if nueva.idiomas_literatura.iter().any(|i| i.len() < 2 || i.len() > 3 || !i.chars().all(|c| c.is_ascii_alphabetic())) {
        return Err(malo("Los idiomas se indican con su código (es, pt, en…)."));
    }
    let cambia_vectores = nueva.clave_vectores() != actual.clave_vectores();
    app.guardar_cfg(nueva.clone())?;
    if cambia_vectores {
        app.invalidar_indice();
        app.hay_vectores_pendientes.notify_one();
    }
    log("INFO", "Ajustes guardados");
    Ok(Json(json!({"config": config_publica(&nueva)})))
}
