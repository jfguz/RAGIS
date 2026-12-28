//! El paso a la base: mientras se recupera una copia nadie lee ni escribe. Quien llega espera a que termine, y lo que guarda
//! queda en la base recuperada; lo que ya estaba dentro acaba antes, y queda en la copia de lo de ahora.
use rusqlite::ffi;
use std::cell::Cell;
use std::sync::{Condvar, Mutex, MutexGuard};
use std::time::{Duration, Instant};

pub const RECUPERANDO: &str = "Se está recuperando una copia de seguridad. Espera un momento y vuelve a intentarlo.";
const ESPERA: Duration = Duration::from_secs(120);

#[derive(Default)]
struct Cuenta {
    dentro: usize,
    cerrado: bool,
}

#[derive(Default)]
pub struct Paso {
    cuenta: Mutex<Cuenta>,
    cambio: Condvar,
}

thread_local! {
    /// Cuántas conexiones tiene ya este hilo: quien está dentro y pide otra no espera, o no saldría nunca.
    static MIAS: Cell<usize> = const { Cell::new(0) };
}

/// Alguien usa la base.
pub struct Dentro<'a>(&'a Paso);

/// Nadie la usa, hasta que se suelta.
pub struct Cerrado<'a>(&'a Paso);

impl Paso {
    fn mirar(&self) -> MutexGuard<'_, Cuenta> {
        self.cuenta.lock().unwrap_or_else(|x| x.into_inner())
    }

    pub fn entrar(&self) -> rusqlite::Result<Dentro<'_>> {
        self.entrar_en(ESPERA)
    }

    fn entrar_en(&self, espera: Duration) -> rusqlite::Result<Dentro<'_>> {
        let mut c = self.mirar();
        if MIAS.get() == 0 {
            c = self.cambio.wait_timeout_while(c, espera, |c| c.cerrado).unwrap_or_else(|x| x.into_inner()).0;
            if c.cerrado {
                return Err(rusqlite::Error::SqliteFailure(ffi::Error::new(ffi::SQLITE_BUSY), Some(RECUPERANDO.into())));
            }
        }
        c.dentro += 1;
        MIAS.set(MIAS.get() + 1);
        Ok(Dentro(self))
    }

    /// Cierra el paso cuando sale quien estaba. Si alguien tarda más que `espera`, se vuelve a abrir y no se hace nada.
    pub fn cerrar(&self, espera: Duration) -> Result<Cerrado<'_>, String> {
        let mut c = self.mirar();
        if c.cerrado {
            return Err(RECUPERANDO.into());
        }
        c.cerrado = true;
        let hasta = Instant::now() + espera;
        while c.dentro > 0 {
            let queda = hasta.saturating_duration_since(Instant::now());
            if queda.is_zero() {
                c.cerrado = false;
                self.cambio.notify_all();
                return Err("Hay algo guardándose ahora mismo, y se perdería. Espera a que termine y vuelve a intentarlo.".into());
            }
            c = self.cambio.wait_timeout(c, queda).unwrap_or_else(|x| x.into_inner()).0;
        }
        Ok(Cerrado(self))
    }
}

impl Drop for Dentro<'_> {
    fn drop(&mut self) {
        MIAS.set(MIAS.get().saturating_sub(1));
        self.0.mirar().dentro -= 1;
        self.0.cambio.notify_all();
    }
}

impl Drop for Cerrado<'_> {
    fn drop(&mut self) {
        self.0.mirar().cerrado = false;
        self.0.cambio.notify_all();
    }
}

#[cfg(test)]
mod pruebas {
    use super::*;
    use std::sync::Arc;

    #[test]
    fn quien_llega_espera_y_quien_esta_dentro_acaba() {
        let p = Arc::new(Paso::default());
        let uno = p.entrar().unwrap();
        let otra = p.entrar().unwrap();
        assert!(p.cerrar(Duration::from_millis(20)).is_err(), "hay alguien dentro");
        drop((uno, otra));
        let c = p.cerrar(Duration::from_millis(20)).unwrap();
        assert!(p.cerrar(Duration::from_millis(20)).is_err(), "ya está cerrado");
        let e = p.entrar_en(Duration::from_millis(20)).err().unwrap();
        assert_eq!(crate::util::Fallo::from(e).1, RECUPERANDO);
        let p2 = p.clone();
        let espera = std::thread::spawn(move || p2.entrar().is_ok());
        std::thread::sleep(Duration::from_millis(30));
        assert!(!espera.is_finished());
        drop(c);
        assert!(espera.join().unwrap());
        assert_eq!(p.mirar().dentro, 0);
    }
}
