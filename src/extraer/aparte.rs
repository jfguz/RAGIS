//! Los programas del OCR: en una carpeta propia, que nadie más puede mirar y que se borra pase lo que pase, y con un
//! tiempo máximo.
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::time::{Duration, Instant};

/// Lo que tarda como mucho el OCR de un PDF entero.
pub(super) const TOPE_OCR: Duration = Duration::from_secs(45 * 60);

pub(super) struct Taller(PathBuf);

impl Taller {
    pub(super) fn nuevo() -> Result<Self, String> {
        let dir = std::env::temp_dir().join(format!("ragis-{}", crate::util::unico()));
        let mut c = std::fs::DirBuilder::new();
        #[cfg(unix)]
        std::os::unix::fs::DirBuilderExt::mode(&mut c, 0o700);
        // si ya hay algo con ese nombre, no es de RAGIS: falla en vez de usarlo
        c.create(&dir).map_err(|e| format!("No se pudo preparar una carpeta temporal: {e}"))?;
        Ok(Self(dir))
    }

    pub(super) fn ruta(&self) -> &Path {
        &self.0
    }

    pub(super) fn guardar(&self, nombre: &str, b: &[u8]) -> Result<PathBuf, String> {
        let r = self.0.join(nombre);
        std::fs::write(&r, b).map_err(|e| format!("No se pudo preparar una carpeta temporal: {e}"))?;
        Ok(r)
    }

    /// Lo que escribe el programa. El error dice qué pasó, para añadirlo al nombre de quien falló.
    pub(super) fn correr(&self, c: &mut Command, hasta: Instant) -> Result<String, String> {
        let (s, e) = (self.0.join("salida"), self.0.join("error"));
        let crear = |r: &Path| std::fs::File::create(r).map_err(|e| e.to_string());
        let mut hijo = c.stdin(Stdio::null()).stdout(crear(&s)?).stderr(crear(&e)?).spawn().map_err(|e| e.to_string())?;
        let estado = loop {
            match hijo.try_wait().map_err(|e| e.to_string())? {
                Some(x) => break x,
                None if Instant::now() > hasta => {
                    let _ = hijo.kill();
                    let _ = hijo.wait();
                    return Err("tardó demasiado y se detuvo. Divide el PDF en partes.".into());
                }
                None => std::thread::sleep(Duration::from_millis(20)),
            }
        };
        let leer = |r: &Path, tope: u64| {
            let mut b = vec![];
            let _ = std::fs::File::open(r).and_then(|f| std::io::Read::read_to_end(&mut std::io::Read::take(f, tope), &mut b));
            String::from_utf8_lossy(&b).into_owned()
        };
        if estado.success() { Ok(leer(&s, 4 * super::convertir::TOPE_TEXTO as u64)) } else { Err(leer(&e, 2000).trim().to_string()) }
    }
}

impl Drop for Taller {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.0);
    }
}
