//! Cada PDF se lee en otro proceso, con tope de tiempo y de memoria. Un archivo de 1 KB puede tener a PDFium dando vueltas
//! sin fin, uno de 400 KB ocupar 5 GB y uno mal hecho tirar el programa: así solo cae quien lo estaba leyendo.
//! El otro proceso es este mismo programa («rust-ragis leer-pdf»): recibe el PDF por su entrada y contesta en JSON.
use super::*;
use serde::{de::DeserializeOwned, Deserialize, Serialize};
use std::io::{Read, Write};
use std::process::{Command, Stdio};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Condvar, Mutex};
use std::time::{Duration, Instant};

/// Lo que se le puede pedir.
#[derive(Serialize, Deserialize)]
pub(super) enum Pide {
    Leer,
    /// Sin PDFium: solo el texto de cada página, con `pdf-extract`.
    SoloTexto,
    Paginas,
    Dibujar(usize, u32),
    Zonas(Vec<(usize, String)>),
    Renglones(usize),
}

impl Pide {
    fn tope(&self) -> Duration {
        // solo para pruebas
        if let Some(s) = std::env::var("RAGIS_TOPE_PDF").ok().and_then(|x| x.parse().ok()) {
            return Duration::from_secs(s);
        }
        Duration::from_secs(if self.entero() { 180 } else { 30 })
    }

    /// ¿Lee el documento entero, o solo mira una página?
    fn entero(&self) -> bool {
        matches!(self, Pide::Leer | Pide::SoloTexto)
    }

    fn hacer(&self, b: &[u8]) -> String {
        fn json<T: Serialize>(r: Result<T, String>) -> String {
            serde_json::to_string(&r).unwrap_or_default()
        }
        match self {
            Pide::Leer => json(leer_aqui(b)),
            Pide::SoloTexto => json(solo_texto_aqui(b)),
            Pide::Paginas => json(paginas_aqui(b)),
            Pide::Dibujar(n, ancho) => json(dibujar_aqui(b, *n, *ancho)),
            Pide::Zonas(v) => json(zonas::varias_aqui(b, v)),
            Pide::Renglones(n) => json(zonas::renglones_aqui(b, *n)),
        }
    }
}

/// ¿Es este el programa, y no una prueba que usa sus piezas? Entonces puede llamarse a sí mismo.
static PROGRAMA: AtomicBool = AtomicBool::new(false);
const MEMORIA: u64 = 2 << 30;
const SIN_MEMORIA: i32 = 9;
pub const MUY_PESADO: &str = "Leer ese PDF necesita demasiado tiempo o demasiada memoria. Divídelo en partes o vuelve a guardarlo como PDF.";

/// Lo primero que hace el programa al arrancar: si lo han llamado para leer un PDF, lo lee y termina.
pub fn leer_si_es_lo_que_se_pide() {
    PROGRAMA.store(true, Ordering::Relaxed);
    if std::env::args().nth(1).as_deref() != Some("leer-pdf") {
        return;
    }
    let Some(pide) = std::env::args().nth(2).and_then(|x| serde_json::from_str::<Pide>(&x).ok()) else { std::process::exit(2) };
    std::thread::spawn(vigilar_memoria);
    let mut b = vec![];
    let bien = std::io::stdin().read_to_end(&mut b).is_ok() && std::io::stdout().write_all(pide.hacer(&b).as_bytes()).is_ok();
    std::process::exit(i32::from(!bien));
}

fn vigilar_memoria() {
    while memoria() < MEMORIA {
        std::thread::sleep(Duration::from_millis(20));
    }
    std::process::exit(SIN_MEMORIA);
}

/// La que ocupa este proceso, contando la que el sistema haya comprimido o llevado al disco.
#[cfg(target_os = "macos")]
fn memoria() -> u64 {
    // SAFETY: `proc_pid_rusage` solo escribe en la estructura que se le da, y una llena de ceros es válida
    unsafe {
        let mut u: libc::rusage_info_v0 = std::mem::zeroed();
        libc::proc_pid_rusage(libc::getpid(), libc::RUSAGE_INFO_V0, (&raw mut u).cast());
        u.ri_phys_footprint
    }
}

#[cfg(target_os = "linux")]
fn memoria() -> u64 {
    // en páginas de 4 KB: la ocupada, sin la que solo está reservada
    let t = std::fs::read_to_string("/proc/self/statm").unwrap_or_default();
    t.split(' ').nth(1).and_then(|x| x.parse::<u64>().ok()).unwrap_or(0) * 4096
}

#[cfg(not(any(target_os = "macos", target_os = "linux")))]
fn memoria() -> u64 {
    0
}

/// Como mucho dos lecturas a la vez, que pueden ocupar bastante, y cuatro páginas a la vez. Van aparte para que ver una
/// página no espere a que termine una importación.
struct Turno(&'static (Mutex<usize>, Condvar));
static LECTURAS: (Mutex<usize>, Condvar) = (Mutex::new(2), Condvar::new());
static PAGINAS: (Mutex<usize>, Condvar) = (Mutex::new(4), Condvar::new());

impl Turno {
    fn esperar(pide: &Pide) -> Self {
        let cola = if pide.entero() { &LECTURAS } else { &PAGINAS };
        let n = cola.0.lock().unwrap_or_else(|e| e.into_inner());
        *cola.1.wait_while(n, |n| *n == 0).unwrap_or_else(|e| e.into_inner()) -= 1;
        Turno(cola)
    }
}

impl Drop for Turno {
    fn drop(&mut self) {
        *self.0 .0.lock().unwrap_or_else(|e| e.into_inner()) += 1;
        self.0 .1.notify_one();
    }
}

/// Pide algo de un PDF a otro proceso. En las pruebas que usan RAGIS como biblioteca, lo hace este mismo.
pub(super) fn pedir<T: Serialize + DeserializeOwned>(pide: Pide, bytes: &[u8]) -> Result<T, String> {
    let respuesta = if PROGRAMA.load(Ordering::Relaxed) { otro_proceso(&pide, bytes)? } else { pide.hacer(bytes).into_bytes() };
    serde_json::from_slice::<Result<T, String>>(&respuesta).unwrap_or_else(|_| Err(NO_SE_LEE.into()))
}

fn otro_proceso(pide: &Pide, bytes: &[u8]) -> Result<Vec<u8>, String> {
    let _turno = Turno::esperar(pide);
    let mal = |e: std::io::Error| format!("No se pudo leer el PDF: {e}");
    let orden = serde_json::to_string(pide).map_err(|e| e.to_string())?;
    let mut hijo = Command::new(std::env::current_exe().map_err(mal)?).arg("leer-pdf").arg(orden).stdin(Stdio::piped()).stdout(Stdio::piped()).stderr(Stdio::null()).spawn().map_err(mal)?;
    let (Some(mut entrada), Some(salida)) = (hijo.stdin.take(), hijo.stdout.take()) else { return Err(NO_SE_LEE.into()) };
    let hasta = Instant::now() + pide.tope();
    std::thread::scope(|s| {
        // si se cae a medias, escribirle falla: lo que cuenta es cómo terminó
        s.spawn(move || entrada.write_all(bytes));
        let leida = s.spawn(move || {
            let mut v = vec![];
            salida.take(512 << 20).read_to_end(&mut v).map(|_| v)
        });
        let mut pausa = 1;
        let estado = loop {
            match hijo.try_wait().map_err(mal)? {
                Some(x) => break Some(x),
                None if Instant::now() > hasta => {
                    let _ = hijo.kill();
                    let _ = hijo.wait();
                    break None;
                }
                None => std::thread::sleep(Duration::from_millis(pausa)),
            }
            pausa = (pausa * 2).min(20);
        };
        match estado.map(|x| x.code()) {
            Some(Some(0)) => leida.join().ok().and_then(Result::ok).ok_or_else(|| NO_SE_LEE.into()),
            None | Some(Some(SIN_MEMORIA)) => Err(MUY_PESADO.into()),
            _ => Err(NO_SE_LEE.into()),
        }
    })
}

/// Sin PDFium: el texto de cada página, sin estructura ni vista previa.
pub fn solo_texto(bytes: &[u8]) -> Result<Vec<String>, String> {
    pedir(Pide::SoloTexto, bytes)
}

fn solo_texto_aqui(bytes: &[u8]) -> Result<Vec<String>, String> {
    // pdf-extract puede entrar en pánico con PDF dañados
    match std::panic::catch_unwind(|| pdf_extract::extract_text_from_mem_by_pages(bytes)) {
        Ok(Ok(t)) => Ok(t),
        _ => Err(NO_SE_LEE.into()),
    }
}
