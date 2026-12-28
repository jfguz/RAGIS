//! Utilidades: tiempo, registro, errores HTTP y hash.
use axum::{http::StatusCode, response::IntoResponse, Json};
use serde_json::json;
use sha2::{Digest, Sha256};
use std::path::PathBuf;
use std::sync::OnceLock;

pub fn ahora() -> i64 {
    std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map(|d| d.as_secs() as i64).unwrap_or(0)
}

pub fn ahora_ns() -> u128 {
    std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map(|d| d.as_nanos()).unwrap_or(0)
}

/// Sufijo único para archivos temporales (hora en ns + proceso + contador: dos hilos nunca coinciden).
pub fn unico() -> String {
    static N: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(0);
    format!("{}-{}-{}", ahora_ns(), std::process::id(), N.fetch_add(1, std::sync::atomic::Ordering::Relaxed))
}

/// «2026-12-11 14:03:22» (UTC) sin dependencias externas.
pub fn fecha_hora(seg: i64) -> String {
    let dias = seg.div_euclid(86_400);
    let resto = seg.rem_euclid(86_400);
    let (a, m, d) = civil(dias);
    format!("{a:04}-{m:02}-{d:02} {:02}:{:02}:{:02}", resto / 3600, (resto % 3600) / 60, resto % 60)
}

const MESES: [&str; 12] = ["enero", "febrero", "marzo", "abril", "mayo", "junio", "julio", "agosto", "septiembre", "octubre", "noviembre", "diciembre"];
const MESES_EN: [&str; 12] = ["January", "February", "March", "April", "May", "June", "July", "August", "September", "October", "November", "December"];

/// «2026-12-23» → «diciembre de 2026».
pub fn mes(f: &str, en: bool) -> String {
    let mut p = f.split('-');
    let (a, m) = (p.next().unwrap_or(""), p.next().and_then(|m| m.parse::<usize>().ok()).unwrap_or(1).clamp(1, 12) - 1);
    if en { format!("{} {a}", MESES_EN[m]) } else { format!("{} de {a}", MESES[m]) }
}

/// «2026-12-03» → «3 de diciembre de 2026».
pub fn dia(f: &str, en: bool) -> String {
    match f.get(8..10).and_then(|d| d.parse::<u32>().ok()) {
        Some(d) if en => format!("{d} {}", mes(f, en)),
        Some(d) => format!("{d} de {}", mes(f, en)),
        None => f.to_string(),
    }
}

pub fn este_anio() -> i64 {
    fecha(ahora())[..4].parse().unwrap_or(2026)
}

/// El día en este equipo: un informe hecho a las diez de la noche no lleva la fecha de mañana.
pub fn fecha(seg: i64) -> String {
    fecha_hora(seg + desfase(seg))[..10].to_string()
}

/// Los segundos entre la hora UTC y la de este equipo en ese momento, que cambian con el horario de verano. Los sabe SQLite.
fn desfase(seg: i64) -> i64 {
    thread_local!(static CON: Option<rusqlite::Connection> = rusqlite::Connection::open_in_memory().ok());
    CON.with(|c| c.as_ref()?.query_row("SELECT CAST(strftime('%s', ?1, 'unixepoch', 'localtime') AS INTEGER) - ?1", [seg], |r| r.get(0)).ok()).unwrap_or(0)
}

fn civil(z: i64) -> (i64, u32, u32) {
    let z = z + 719_468;
    let era = z.div_euclid(146_097);
    let doe = z.rem_euclid(146_097);
    let yoe = (doe - doe / 1460 + doe / 36_524 - doe / 146_096) / 365;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let d = (doy - (153 * mp + 2) / 5 + 1) as u32;
    let m = if mp < 10 { mp + 3 } else { mp - 9 } as u32;
    (yoe + era * 400 + if m <= 2 { 1 } else { 0 }, m, d)
}

pub fn sha256(datos: &[u8]) -> String {
    Sha256::digest(datos).iter().map(|b| format!("{b:02x}")).collect()
}

static REGISTRO: OnceLock<PathBuf> = OnceLock::new();
pub static A_STDERR: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);

pub fn iniciar_registro(ruta: PathBuf) {
    let _ = REGISTRO.set(ruta);
}

/// Registro en registro/rust-ragis.log (rota a los 5 MB) y en la salida estándar. Si no se puede escribir (el disco está
/// lleno, se cerró la terminal), se sigue: `println!` cortaría la petición justo cuando toca decir qué pasa.
pub fn log(nivel: &str, m: &str) {
    use std::io::Write;
    let linea = format!("{} {nivel:<5} {m}", fecha_hora(ahora()));
    if A_STDERR.load(std::sync::atomic::Ordering::Relaxed) {
        let _ = writeln!(std::io::stderr(), "{linea}"); // en modo MCP la salida estándar es solo para el protocolo
    } else {
        let _ = writeln!(std::io::stdout(), "{linea}");
    }
    if let Some(ruta) = REGISTRO.get() {
        if std::fs::metadata(ruta).map(|x| x.len() > 5_000_000).unwrap_or(false) {
            let _ = std::fs::rename(ruta, ruta.with_extension("log.1"));
        }
        if let Ok(mut f) = std::fs::OpenOptions::new().create(true).append(true).open(ruta) {
            let _ = writeln!(f, "{linea}");
        }
    }
}

/// Error de una ruta: se responde como JSON {"error": …} con su código.
#[derive(Debug)]
pub struct Fallo(pub StatusCode, pub String);

impl IntoResponse for Fallo {
    fn into_response(self) -> axum::response::Response {
        if self.0.is_server_error() {
            log("ERROR", &self.1);
        }
        (self.0, Json(json!({"error": self.1}))).into_response()
    }
}

impl From<rusqlite::Error> for Fallo {
    fn from(e: rusqlite::Error) -> Self {
        match e.sqlite_error_code() {
            Some(rusqlite::ErrorCode::DatabaseBusy) if e.to_string().contains(crate::paso::RECUPERANDO) => Fallo(StatusCode::SERVICE_UNAVAILABLE, crate::paso::RECUPERANDO.into()),
            Some(rusqlite::ErrorCode::DiskFull) => Fallo(StatusCode::INSUFFICIENT_STORAGE, SIN_SITIO.into()),
            _ => Fallo(StatusCode::INTERNAL_SERVER_ERROR, format!("Error de la base de datos: {e}")),
        }
    }
}

impl From<std::io::Error> for Fallo {
    fn from(e: std::io::Error) -> Self {
        match e.kind() {
            std::io::ErrorKind::StorageFull => Fallo(StatusCode::INSUFFICIENT_STORAGE, SIN_SITIO.into()),
            _ => Fallo(StatusCode::INTERNAL_SERVER_ERROR, format!("Error de archivo: {e}")),
        }
    }
}

pub const SIN_SITIO: &str = "No queda espacio en el disco. Libera espacio y vuelve a intentarlo: lo que ya estaba guardado sigue ahí.";

/// Un error al escribir un archivo, dicho para quien lo lee.
pub fn al_escribir(que: &str, e: &std::io::Error) -> String {
    if e.kind() == std::io::ErrorKind::StorageFull { SIN_SITIO.into() } else { format!("{que}: {e}") }
}

/// Bytes libres en el disco de `ruta` (`df`). `None` si no se puede saber.
pub fn espacio_libre(ruta: &std::path::Path) -> Option<u64> {
    let o = std::process::Command::new("df").arg("-Pk").arg(ruta).output().ok()?;
    // «disco total usado libre 45% montado»: el nombre del disco puede llevar espacios, así que se cuenta desde el tanto por ciento
    let t = String::from_utf8_lossy(&o.stdout);
    let c: Vec<&str> = t.lines().nth(1)?.split_whitespace().collect();
    let i = c.iter().position(|x| x.strip_suffix('%').is_some_and(|n| n.parse::<u32>().is_ok()))?;
    Some(c.get(i.checked_sub(1)?)?.parse::<u64>().ok()? * 1024)
}

pub fn malo(m: impl Into<String>) -> Fallo {
    Fallo(StatusCode::BAD_REQUEST, m.into())
}

pub fn no_existe(m: impl Into<String>) -> Fallo {
    Fallo(StatusCode::NOT_FOUND, m.into())
}

/// Servicio externo (Ollama, OpenAlex, Crossref) caído o con error: 502, no es un fallo de RAGIS.
pub fn externo(m: impl Into<String>) -> Fallo {
    Fallo(StatusCode::BAD_GATEWAY, m.into())
}

pub type Res<T> = Result<T, Fallo>;

/// Que solo su dueño lo lea (`0o600` un archivo, `0o700` una carpeta).
pub fn solo_dueno(p: &std::path::Path, modo: u32) {
    #[cfg(unix)]
    let _ = std::fs::set_permissions(p, std::os::unix::fs::PermissionsExt::from_mode(modo));
    #[cfg(not(unix))]
    let _ = (p, modo);
}

/// La ruta como la copian el Finder o la terminal: con comillas, con barras delante de los espacios, con «~» o como dirección.
pub fn ruta_escrita(r: &str) -> std::path::PathBuf {
    let r = r.trim();
    let suelta = r.trim_matches(['"', '\'']);
    let r = if suelta.len() == r.len() { r.replace("\\ ", " ") } else { suelta.to_string() };
    let r = r.strip_prefix("file://").map(percent).unwrap_or(r);
    match (r.strip_prefix('~').filter(|x| x.is_empty() || x.starts_with('/')), std::env::var_os("HOME")) {
        (Some(x), Some(h)) => std::path::PathBuf::from(h).join(x.trim_start_matches('/')),
        _ => r.into(),
    }
}

fn percent(t: &str) -> String {
    let (b, mut sal, mut i) = (t.as_bytes(), vec![], 0);
    while i < b.len() {
        match (b[i], t.get(i + 1..i + 3).and_then(|x| u8::from_str_radix(x, 16).ok())) {
            (b'%', Some(x)) => (sal.push(x), i += 3),
            (x, _) => (sal.push(x), i += 1),
        };
    }
    String::from_utf8_lossy(&sal).into_owned()
}

#[cfg(test)]
mod pruebas {
    use super::*;

    #[test]
    fn rutas_pegadas() {
        let de = |x: &str| ruta_escrita(x).to_string_lossy().into_owned();
        assert_eq!(de(" '/casa/x/Mi tesis.docx' "), "/casa/x/Mi tesis.docx");
        assert_eq!(de("/casa/x/Mi\\ tesis"), "/casa/x/Mi tesis");
        assert_eq!(de("file:///casa/x/Cap%C3%ADtulo%202.docx"), "/casa/x/Capítulo 2.docx");
        assert!(ruta_escrita("~/a.docx").is_absolute() && ruta_escrita("~").is_absolute());
        assert_eq!(de("~ana/a"), "~ana/a");
        assert_eq!(de("tesis"), "tesis");
    }

    #[test]
    fn fechas() {
        assert_eq!(fecha_hora(0), "1970-01-01 00:00:00");
        assert_eq!(fecha_hora(1_796_778_725), "2026-12-09 01:12:05");
        assert_eq!(fecha_hora(951_782_400), "2000-02-29 00:00:00");
        let d = desfase(951_782_400);
        assert!(d.abs() <= 14 * 3600 && d % 900 == 0, "{d}");
        assert_eq!(fecha(951_782_400 + 43_200 - d), "2000-02-29");
    }
}
