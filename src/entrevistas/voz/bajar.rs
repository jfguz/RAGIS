//! Los modelos de voz: cuáles hay, qué ocupan, de quién son y cómo se bajan. Nada se baja sin que la persona lo pida viéndolo.
use super::PARADA;
use crate::tareas::Tarea;
use futures_util::StreamExt;
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};
use std::io::{Read, Write};
use std::path::{Path, PathBuf};
use std::sync::OnceLock;

#[derive(Serialize, Deserialize, Clone, Debug)]
pub struct Archivo {
    pub nombre: String,
    pub bytes: u64,
    /// Vacía en los pequeños: de esos se comprueba el tamaño y que se puedan leer.
    #[serde(default)]
    pub sha256: String,
}

#[derive(Serialize, Deserialize, Clone, Debug)]
pub struct Modelo {
    pub id: String,
    pub nombre: String,
    pub para: String,
    pub licencia: String,
    /// En Hugging Face, con la versión exacta: lo que se baja es siempre lo mismo.
    pub repo: String,
    pub version: String,
    pub archivos: Vec<Archivo>,
}

impl Modelo {
    pub fn bytes(&self) -> u64 {
        self.archivos.iter().map(|a| a.bytes).sum()
    }
}

const PESOS: &str = "model.safetensors";
type Uno = (&'static str, &'static str, &'static str, &'static str, &'static str, &'static str, [(&'static str, u64, &'static str); 4]);
/// Tamaños y huellas de los propios archivos, leídos en Hugging Face el 27-12-2026.
const MODELOS: [Uno; 2] = [
    ("turbo", "Whisper large-v3-turbo", "El que mejor entiende. Necesita unos 4 GB de memoria libre mientras trabaja.", "MIT", "openai/whisper-large-v3-turbo", "41f01f3fe87f28c78e2fbf8b568835947dd65ed9",
        [("config.json", 1256, ""), ("generation_config.json", 3772, ""), ("tokenizer.json", 2_710_337, ""), (PESOS, 1_617_824_864, "542566a422ae4f3fd23f1ba11add198fca01bbf82e66e6a2857b3f608b1eb9d1")]),
    ("small", "Whisper small", "Ocupa menos y pide menos memoria; se equivoca más, sobre todo con ruido o acentos marcados.", "Apache-2.0", "openai/whisper-small", "973afd24965f72e36ca33b3055d56a652f456b4d",
        [("config.json", 1967, ""), ("generation_config.json", 3868, ""), ("tokenizer.json", 2_480_466, ""), (PESOS, 966_995_080, "1d7734884874f1a1513ed9aa760a4f8e97aaa02fd6d93a3a85d27b2ae9ca596b")]),
];

/// En un programa sin optimizar, que es con el que se prueba, la lista y la dirección se pueden cambiar por unas de mentira.
fn de_prueba(que: &str) -> Option<String> {
    if cfg!(debug_assertions) { std::env::var(que).ok().filter(|x| !x.is_empty()) } else { None }
}

pub fn modelos() -> Vec<Modelo> {
    if let Some(v) = de_prueba("RAGIS_VOZ_MODELOS").and_then(|r| serde_json::from_slice(&std::fs::read(r).ok()?).ok()) {
        return v;
    }
    let s = String::from;
    MODELOS.iter().map(|m| Modelo { id: s(m.0), nombre: s(m.1), para: s(m.2), licencia: s(m.3), repo: s(m.4), version: s(m.5), archivos: m.6.iter().map(|a| Archivo { nombre: s(a.0), bytes: a.1, sha256: s(a.2) }).collect() }).collect()
}

static CARPETA: OnceLock<PathBuf> = OnceLock::new();
/// Uno a la vez, y mientras baja no se borra.
static BAJANDO: tokio::sync::Mutex<()> = tokio::sync::Mutex::const_new(());
const YA: &str = "Ya se está bajando un modelo de voz: espera a que acabe o páralo en Tareas.";

/// Dónde se guardan: una vez para todo el programa, también con varios proyectos.
pub fn guardar_en(d: PathBuf) {
    let _ = CARPETA.set(d);
}

pub fn carpeta(datos: &Path) -> PathBuf {
    CARPETA.get().cloned().unwrap_or_else(|| datos.join("modelos-voz"))
}

/// Está entero: se apunta al acabar de comprobarlo.
pub fn puesto(dir: &Path, m: &Modelo) -> bool {
    let d = dir.join(&m.id);
    std::fs::read_to_string(d.join("listo")).is_ok_and(|v| v.trim() == m.version) && m.archivos.iter().all(|a| std::fs::metadata(d.join(&a.nombre)).is_ok_and(|x| x.len() == a.bytes))
}

/// El que se usa: el pedido, o el primero de la lista que esté.
pub fn elegido(dir: &Path, id: &str) -> Option<Modelo> {
    let v: Vec<Modelo> = modelos().into_iter().filter(|m| puesto(dir, m)).collect();
    v.iter().find(|m| m.id == id).or(v.first()).cloned()
}

fn al_escribir(e: std::io::Error) -> String {
    match e.kind() {
        std::io::ErrorKind::StorageFull => "No queda sitio en el disco para el modelo.".into(),
        _ => format!("No se pudo guardar el modelo: {e}"),
    }
}

/// Cuánto quedó bajado la última vez.
pub fn llevaba(dir: &Path, m: &Modelo) -> u64 {
    let d = dir.join(&m.id);
    m.archivos.iter().map(|a| [d.join(&a.nombre), parte(&d.join(&a.nombre))].iter().filter_map(|r| std::fs::metadata(r).ok()).map(|x| x.len()).max().unwrap_or(0)).sum()
}

fn parte(r: &Path) -> PathBuf {
    r.with_extension("parte")
}

/// Baja lo que falte. Si se corta o se para, sigue otro día por donde iba.
pub async fn bajar(dir: &Path, m: &Modelo, t: &Tarea) -> Result<(), String> {
    let _solo = BAJANDO.try_lock().map_err(|_| YA)?;
    let d = dir.join(&m.id);
    std::fs::create_dir_all(&d).map_err(al_escribir)?;
    let prueba = de_prueba("RAGIS_VOZ_URL");
    let http = reqwest::Client::builder().user_agent("RAGIS").connect_timeout(std::time::Duration::from_secs(20)).read_timeout(std::time::Duration::from_secs(60)).https_only(prueba.is_none()).build().map_err(|e| e.to_string())?;
    let base = prueba.unwrap_or_else(|| "https://huggingface.co".into());
    let mut antes = 0;
    for a in &m.archivos {
        let final_ = d.join(&a.nombre);
        if !std::fs::metadata(&final_).is_ok_and(|x| x.len() == a.bytes) {
            uno(&http, &format!("{base}/{}/resolve/{}/{}", m.repo, m.version, a.nombre), a, &final_, &|n| {
                let gb = |x: u64| format!("{:.2}", x as f64 / 1e9).replace('.', ",");
                t.avanzar(((antes + n) / 1000) as usize, (m.bytes() / 1000) as usize, format!("{} de {} GB", gb(antes + n), gb(m.bytes())));
                !t.cancelada()
            })
            .await?;
        }
        antes += a.bytes;
    }
    std::fs::write(d.join("listo"), &m.version).map_err(al_escribir)
}

async fn uno(http: &reqwest::Client, url: &str, a: &Archivo, final_: &Path, sigue: &(dyn Fn(u64) -> bool + Sync)) -> Result<(), String> {
    const RED: &str = "Se cortó la conexión. Lo bajado se guarda: vuelve a pedirlo y seguirá por donde iba.";
    let parte = parte(final_);
    let mut huella = Sha256::new();
    let mut hay = 0u64;
    if let Ok(mut f) = std::fs::File::open(&parte) {
        let mut b = vec![0; 1 << 20];
        while let Ok(n @ 1..) = f.read(&mut b) {
            huella.update(&b[..n]);
            hay += n as u64;
        }
    }
    if hay > a.bytes {
        (hay, huella) = (0, Sha256::new());
    }
    if hay < a.bytes {
        let mut p = http.get(url);
        if hay > 0 {
            p = p.header(reqwest::header::RANGE, format!("bytes={hay}-"));
        }
        let r = p.send().await.map_err(|_| "No se pudo conectar con Hugging Face. Mira si hay internet.".to_string())?;
        if !r.status().is_success() {
            return Err(format!("Hugging Face respondió {} a «{}».", r.status().as_u16(), a.nombre));
        }
        // si no sabe seguir por la mitad, manda el archivo desde el principio
        if hay > 0 && r.status() != reqwest::StatusCode::PARTIAL_CONTENT {
            (hay, huella) = (0, Sha256::new());
        }
        let mut f = std::fs::OpenOptions::new().create(true).append(hay > 0).write(true).truncate(hay == 0).open(&parte).map_err(al_escribir)?;
        let mut flujo = r.bytes_stream();
        while let Some(x) = flujo.next().await {
            let x = x.map_err(|_| RED.to_string())?;
            hay += x.len() as u64;
            if hay > a.bytes {
                break;
            }
            f.write_all(&x).map_err(al_escribir)?;
            huella.update(&x);
            if !sigue(hay) {
                return Err(PARADA.into());
            }
        }
        f.flush().map_err(al_escribir)?;
        if hay < a.bytes {
            return Err(RED.into());
        }
    }
    let suya = huella.finalize().iter().map(|b| format!("{b:02x}")).collect::<String>();
    let bien = hay == a.bytes && if a.sha256.is_empty() { std::fs::read(&parte).is_ok_and(|b| serde_json::from_slice::<serde_json::Value>(&b).is_ok()) } else { suya == a.sha256 };
    if !bien {
        let _ = std::fs::remove_file(&parte);
        return Err(format!("«{}» no es el archivo que se esperaba: se ha borrado. Vuelve a pedirlo.", a.nombre));
    }
    std::fs::rename(&parte, final_).map_err(al_escribir)
}

/// Quita el modelo del disco. Se puede volver a bajar.
pub fn quitar(dir: &Path, id: &str) -> Result<(), String> {
    let m = modelos().into_iter().find(|m| m.id == id).ok_or("No existe ese modelo.")?;
    let _solo = BAJANDO.try_lock().map_err(|_| YA)?;
    let d = dir.join(&m.id);
    // solo lo que puso RAGIS, archivo a archivo
    for r in m.archivos.iter().map(|a| d.join(&a.nombre)).flat_map(|r| [parte(&r), r]).chain([d.join("listo")]) {
        let _ = std::fs::remove_file(r);
    }
    let _ = std::fs::remove_dir(d);
    Ok(())
}

#[cfg(test)]
#[path = "bajar_pruebas.rs"]
mod pruebas;
