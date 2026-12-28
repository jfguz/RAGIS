//! Python en este equipo: buscarlo, prepararlo si la persona lo pide y correr los guiones de RAGIS. Solo se ejecutan
//! guiones de `catalogo`, con lo elegido como datos: nada de lo que se escribe en la pantalla llega a ser código.
use crate::util::{externo, malo, Res};
use serde::Serialize;
use serde_json::Value;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::sync::Mutex;
use std::time::{Duration, Instant};

pub const PAQUETES: [&str; 4] = ["numpy", "scipy", "pandas", "statsmodels"];
const TOPE: Duration = Duration::from_secs(240);

#[derive(Debug, Clone, Default, Serialize, PartialEq)]
pub struct Motor {
    /// El primero que tiene todo lo necesario.
    pub ruta: Option<PathBuf>,
    pub version: String,
    pub paquetes: Vec<(String, String)>,
    /// Un Python con el que se puede preparar el entorno.
    #[serde(skip)]
    pub base: Option<PathBuf>,
    pub se_puede_preparar: bool,
}

static ULTIMO: Mutex<Option<Motor>> = Mutex::new(None);
static UNO: Mutex<()> = Mutex::new(());

/// La carpeta del entorno que prepara RAGIS.
pub fn entorno(datos: &Path) -> PathBuf {
    datos.join("python")
}

fn python_de(entorno: &Path) -> PathBuf {
    if cfg!(windows) { entorno.join("Scripts/python.exe") } else { entorno.join("bin/python3") }
}

fn candidatos(datos: &Path) -> Vec<PathBuf> {
    let mut v: Vec<PathBuf> = std::env::var_os("RAGIS_PYTHON").map(PathBuf::from).into_iter().collect();
    v.push(python_de(&entorno(datos)));
    let nombre = if cfg!(windows) { "python.exe" } else { "python3" };
    let carpetas = std::env::var_os("PATH").map(|p| std::env::split_paths(&p).collect::<Vec<_>>()).unwrap_or_default();
    // un servicio arranca con un PATH corto: se añaden los sitios habituales
    let habituales = ["/opt/homebrew/bin", "/usr/local/bin", "/Library/Frameworks/Python.framework/Versions/Current/bin", "/usr/bin"].map(PathBuf::from);
    v.extend(carpetas.into_iter().chain(habituales).map(|c| c.join(nombre)));
    let mut vistos = std::collections::HashSet::new();
    v.retain(|p| p.is_file() && vistos.insert(p.clone()) && !es_falso(p));
    v
}

/// En un Mac sin las herramientas de Apple, `/usr/bin/python3` no es Python: abre una ventana para instalarlas.
fn es_falso(p: &Path) -> bool {
    cfg!(target_os = "macos") && p == Path::new("/usr/bin/python3") && !Command::new("/usr/bin/xcode-select").arg("-p").stdout(Stdio::null()).stderr(Stdio::null()).status().is_ok_and(|s| s.success())
}

/// ¿Con qué se calcula? Lo mira una vez y lo recuerda; con `otra_vez`, vuelve a mirar.
pub fn buscar(datos: &Path, otra_vez: bool) -> Motor {
    let mut u = ULTIMO.lock().unwrap_or_else(|e| e.into_inner());
    if let Some(m) = u.as_ref().filter(|m| !otra_vez && m.ruta.as_ref().is_some_and(|r| r.is_file())) {
        return m.clone();
    }
    let ver = "import sys, json\nfrom importlib import metadata\nv = {}\nfor n in sys.argv[1:]:\n    try:\n        v[n] = metadata.version(n)\n    except Exception:\n        pass\nprint(json.dumps({'version': '.'.join(map(str, sys.version_info[:3])), 'paquetes': v, 'venv': __import__('importlib.util').util.find_spec('ensurepip') is not None}))";
    let mut m = Motor::default();
    for p in candidatos(datos) {
        let args: Vec<&str> = ["-I", "-B", "-c", ver].into_iter().chain(PAQUETES).collect();
        let Ok(o) = correr(&p, &args, &std::env::temp_dir(), Duration::from_secs(15)) else { continue };
        let Ok(j) = serde_json::from_str::<Value>(o.salida.trim()) else { continue };
        let version = j["version"].as_str().unwrap_or("").to_string();
        let menor = version.split('.').nth(1).and_then(|x| x.parse::<u32>().ok()).unwrap_or(0);
        if menor < 9 || !version.starts_with("3.") {
            continue;
        }
        // el del propio entorno no sirve para rehacerlo: se borraría a sí mismo al empezar
        if m.base.is_none() && j["venv"] == true && p != python_de(&entorno(datos)) {
            m.base = Some(p.clone());
        }
        if m.ruta.is_none() && PAQUETES.iter().all(|n| j["paquetes"][n].is_string()) {
            m.paquetes = PAQUETES.iter().map(|n| (n.to_string(), j["paquetes"][n].as_str().unwrap_or("").to_string())).collect();
            m.version = version;
            m.ruta = Some(p);
        }
        if m.ruta.is_some() && m.base.is_some() {
            break;
        }
    }
    m.se_puede_preparar = m.base.is_some();
    *u = Some(m.clone());
    m
}

struct Fin {
    bien: bool,
    salida: String,
    error: String,
}

fn correr(programa: &Path, args: &[&str], carpeta: &Path, tope: Duration) -> Result<Fin, String> {
    let nombre = crate::util::unico();
    let (s, e) = (carpeta.join(format!("{nombre}.salida")), carpeta.join(format!("{nombre}.error")));
    let crear = |r: &Path| std::fs::File::create(r).map_err(|e| e.to_string());
    let mut hijo = Command::new(programa)
        .args(args)
        .current_dir(carpeta)
        .env("OMP_NUM_THREADS", "2")
        .stdin(Stdio::null())
        .stdout(crear(&s)?)
        .stderr(crear(&e)?)
        .spawn()
        .map_err(|e| e.to_string())?;
    let inicio = Instant::now();
    let estado = loop {
        match hijo.try_wait().map_err(|e| e.to_string())? {
            Some(x) => break Some(x),
            None if inicio.elapsed() > tope => {
                let _ = hijo.kill();
                let _ = hijo.wait();
                break None;
            }
            None => std::thread::sleep(Duration::from_millis(25)),
        }
    };
    let leer = |r: &Path| {
        let t = std::fs::read(r).map(|b| String::from_utf8_lossy(&b).into_owned()).unwrap_or_default();
        let _ = std::fs::remove_file(r);
        t
    };
    let (salida, error) = (leer(&s), leer(&e));
    match estado {
        Some(x) => Ok(Fin { bien: x.success(), salida, error }),
        None => Err("Tardó demasiado y se detuvo.".into()),
    }
}

/// Corre un guion con sus datos en una carpeta de usar y tirar. Uno cada vez. Devuelve lo que deja en `salida.json`.
pub fn calcular(m: &Motor, datos: &Path, guion: &str, csv: &str) -> Res<Value> {
    let ruta = m.ruta.as_ref().ok_or_else(|| malo("No hay un Python con lo necesario para calcular. Prepáralo desde «Análisis», o baja el guion."))?;
    let _uno = UNO.lock().unwrap_or_else(|e| e.into_inner());
    let carpeta = datos.join("calculo").join(crate::util::unico());
    let _limpia = Limpia(carpeta.clone());
    let mal = |e: std::io::Error| externo(format!("No se pudo preparar el cálculo: {e}"));
    std::fs::create_dir_all(&carpeta).map_err(mal)?;
    std::fs::write(carpeta.join("datos.csv"), csv).map_err(mal)?;
    std::fs::write(carpeta.join("guion.py"), guion).map_err(mal)?;
    let f = correr(ruta, &["-I", "-B", "-X", "utf8", "guion.py"], &carpeta, TOPE).map_err(|e| malo(format!("El cálculo no terminó. {e}")))?;
    if !f.bien {
        // `SystemExit("…")` es un aviso escrito para la persona; lo demás, un fallo
        let e = f.error.trim();
        if e.contains("Traceback") {
            crate::util::log("ERROR", &format!("un análisis falló: {}", e.lines().last().unwrap_or("").chars().take(200).collect::<String>()));
            return Err(externo(format!("El cálculo falló: {}", e.lines().last().unwrap_or("").chars().take(300).collect::<String>())));
        }
        return Err(malo(e.lines().last().unwrap_or("El cálculo falló.").to_string()));
    }
    let t = std::fs::read_to_string(carpeta.join("salida.json")).map_err(mal)?;
    serde_json::from_str(&t).map_err(|e| externo(format!("No se entiende el resultado: {e}")))
}

/// Los datos de las personas no se quedan en la carpeta de trabajo, pase lo que pase.
struct Limpia(PathBuf);
impl Drop for Limpia {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.0);
    }
}

/// Crea un entorno propio y baja los paquetes de PyPI. No toca el Python del sistema.
pub fn preparar(datos: &Path, avanzar: impl Fn(usize, &str)) -> Result<Motor, String> {
    let base = buscar(datos, true).base.ok_or("Hace falta Python 3.9 o posterior: instálalo desde python.org y vuelve a intentarlo.")?;
    let e = entorno(datos);
    let _ = std::fs::create_dir_all(datos);
    avanzar(1, "Creando un entorno aparte…");
    let ultima = |f: Fin| f.error.trim().lines().last().unwrap_or("").chars().take(300).collect::<String>();
    let f = correr(&base, &["-m", "venv", "--clear", &e.to_string_lossy()], datos, Duration::from_secs(180))?;
    if !f.bien {
        return Err(format!("No se pudo crear el entorno: {}", ultima(f)));
    }
    avanzar(2, "Bajando numpy, scipy, pandas y statsmodels…");
    let args: Vec<&str> = ["-m", "pip", "install", "--disable-pip-version-check", "--no-input", "--only-binary=:all:"].into_iter().chain(PAQUETES).collect();
    let f = correr(&python_de(&e), &args, datos, Duration::from_secs(1800))?;
    if !f.bien {
        let _ = std::fs::remove_dir_all(&e);
        return Err(format!("No se pudieron bajar los paquetes: {}", ultima(f)));
    }
    avanzar(3, "Comprobando…");
    let m = buscar(datos, true);
    if m.ruta.is_none() {
        return Err("El entorno se creó, pero le falta algún paquete.".into());
    }
    Ok(m)
}

#[cfg(test)]
mod pruebas {
    use super::*;

    /// Preparar otra vez el entorno fallaba: elegía el Python de dentro, y `--clear` lo borra antes de copiarlo.
    #[test]
    fn el_entorno_no_se_rehace_con_su_propio_python() {
        let datos = std::env::temp_dir().join(format!("rr-motor-{}", crate::util::unico()));
        std::fs::create_dir_all(&datos).unwrap();
        let e = entorno(&datos);
        for vez in 1..=2 {
            let Some(base) = buscar(&datos, true).base else { return };
            assert!(!base.starts_with(&datos), "{}", base.display());
            let f = correr(&base, &["-m", "venv", "--clear", &e.to_string_lossy()], &datos, Duration::from_secs(120)).unwrap();
            assert!(f.bien && python_de(&e).is_file(), "vez {vez}: {}", f.error);
        }
        let _ = std::fs::remove_dir_all(&datos);
    }
}
