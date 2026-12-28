//! Asistente de primer uso: ¿el equipo alcanza?, ¿está Ollama con los modelos?, ¿qué modelo conviene?, y carga de la
//! biblioteca de ejemplo (solo metadatos de artículos de acceso abierto).
use crate::estado::App;
use crate::formatos;
use crate::util::{malo, Res};
use axum::{extract::State, routing::{get, post}, Json, Router};
use serde_json::{json, Value};
use std::sync::Arc;

type St = State<Arc<App>>;
type J = Res<Json<Value>>;

pub fn rutas() -> Router<Arc<App>> {
    Router::new().route("/api/primeros-pasos", get(estado)).route("/api/primeros-pasos/ejemplo", post(cargar_ejemplo))
}

fn orden(prog: &str, args: &[&str]) -> Option<String> {
    let o = std::process::Command::new(prog).args(args).output().ok()?;
    o.status.success().then(|| String::from_utf8_lossy(&o.stdout).trim().to_string())
}

/// Memoria total en GB, como la anuncia quien vende el equipo: 16, no 17,2 (macOS: sysctl; Linux: /proc/meminfo, que
/// descuenta lo del núcleo y por eso se redondea hacia arriba). `None` si no se puede saber.
pub fn ram_gb() -> Option<f64> {
    if let Some(b) = orden("/usr/sbin/sysctl", &["-n", "hw.memsize"]).and_then(|s| s.parse::<f64>().ok()) {
        return Some((b / 1_073_741_824.0).round());
    }
    let t = std::fs::read_to_string("/proc/meminfo").ok()?;
    let kb: f64 = t.lines().find(|l| l.starts_with("MemTotal:"))?.split_whitespace().nth(1)?.parse().ok()?;
    Some((kb / 1_048_576.0).ceil())
}

/// Espacio libre (GB) en la carpeta de datos.
pub fn disco_libre_gb(ruta: &std::path::Path) -> Option<f64> {
    crate::util::espacio_libre(ruta).map(|b| (b as f64 / 1e8).round() / 10.0)
}

/// Qué modelo de respuestas conviene según la memoria. Es una guía, no una garantía.
pub fn recomendacion(ram: Option<f64>) -> (&'static str, &'static str) {
    match ram {
        Some(r) if r < 8.0 => ("justo", "Con menos de 8 GB RAGIS irá muy justo: usa un modelo de respuestas pequeño (de 1B a 3B; la B mide su tamaño) y cierra otros programas."),
        Some(r) if r < 16.0 => ("bien", "Con 8 a 15 GB sirve el modelo por omisión (4B; la B mide su tamaño). Si Ollama solo mantiene un modelo cargado, cada pregunta espera unos 10 s a que cambie."),
        Some(_) => ("holgado", "Con 16 GB o más puedes probar un modelo de respuestas mayor (9B; contesta mejor y pide más memoria) y dejar que Ollama mantenga dos modelos cargados a la vez: así responde antes."),
        None => ("desconocido", "No pude medir la memoria de este equipo; se recomiendan 8 GB libres como mínimo."),
    }
}

async fn estado(State(app): St, sesion: Option<axum::Extension<crate::equipos::personas::Quien>>) -> J {
    let cfg = app.cfg();
    let (modelos, error) = match app.ia("").modelos().await {
        Ok(m) => (m, None),
        Err(e) => (vec![], Some(e)),
    };
    let suya = sesion.is_none_or(|q| q.puede("ajustes"));
    let tiene = |n: &str| modelos.iter().any(|x| x == n || x.trim_end_matches(":latest") == n.trim_end_matches(":latest"));
    // si responde otro programa, a Ollama solo se le piden los vectores
    let faltan: Vec<String> = [&cfg.modelo_chat, &cfg.modelo_vectores].into_iter().skip(usize::from(cfg.ia_proveedor != "ollama")).filter(|m| !tiene(m)).cloned().collect();
    let (docs, refs) = app.bd(|c| Ok((c.query_row("SELECT count(*) FROM documentos WHERE tipo='texto' AND propio=0", [], |r| r.get::<_, i64>(0))?, c.query_row("SELECT count(*) FROM documentos WHERE tipo='referencia'", [], |r| r.get::<_, i64>(0))?))).await?;
    let ram = ram_gb();
    let (nivel, texto) = recomendacion(ram);
    Ok(Json(json!({
        "ram_gb": ram, "disco_libre_gb": disco_libre_gb(&app.datos), "memoria": {"nivel": nivel, "texto": texto},
        "ollama": {"responde": error.is_none(), "error": error.filter(|_| suya), "direccion": suya.then_some(&cfg.ollama)},
        "modelos": {"chat": cfg.modelo_chat, "vectores": cfg.modelo_vectores, "faltan": faltan,
                    "comandos": faltan.iter().map(|m| format!("ollama pull {m}")).collect::<Vec<_>>()},
        "declarado": app.proyecto.read().map(|p| !p.datos.is_empty()).unwrap_or(false),
        "biblioteca_vacia": docs + refs == 0, "documentos": docs, "referencias": refs,
        "ejemplo_disponible": app.raiz.join("ejemplo").join("biblioteca-ejemplo.ris").is_file(),
    })))
}

async fn cargar_ejemplo(State(app): St) -> J {
    let ruta = app.raiz.join("ejemplo").join("biblioteca-ejemplo.ris");
    let texto = std::fs::read_to_string(&ruta).map_err(|_| malo("No encuentro la biblioteca de ejemplo (ejemplo/biblioteca-ejemplo.ris)."))?;
    let refs = formatos::leer_ris(&texto);
    let n = refs.len();
    let resultados = app
        .bd(move |c| {
            Ok(refs
                .iter()
                .map(|r| match crate::biblioteca::guardar_referencia(c, r, "ejemplo") {
                    Ok(x) => serde_json::to_value(x).unwrap_or_default(),
                    Err(e) => json!({"estado": "error", "titulo": r.titulo, "error": e.1}),
                })
                .collect::<Vec<_>>())
        })
        .await?;
    Ok(Json(json!({"leidas": n, "resumen": crate::biblioteca::resumen(&resultados)})))
}

#[cfg(test)]
mod pruebas {
    use super::*;

    #[test]
    fn recomienda_segun_la_memoria() {
        assert_eq!(recomendacion(Some(4.0)).0, "justo");
        assert_eq!(recomendacion(Some(8.0)).0, "bien");
        assert_eq!(recomendacion(Some(15.9)).0, "bien");
        assert_eq!(recomendacion(Some(16.0)).0, "holgado");
        assert_eq!(recomendacion(None).0, "desconocido");
    }

    #[test]
    fn mide_memoria_y_disco_en_este_equipo() {
        assert!(ram_gb().map(|r| r > 0.5).unwrap_or(true));
        assert!(disco_libre_gb(&std::env::temp_dir()).map(|d| d > 0.0).unwrap_or(true));
    }
}
