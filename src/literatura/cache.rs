//! Caché de respuestas de las bases externas (tabla `cache_externo` de `indice.sqlite`).
//! Así una misma búsqueda o un mismo DOI no gastan cupo ni tiempo dos veces. Los errores no se guardan.
use rusqlite::{params, Connection};
use std::path::Path;
use std::sync::Mutex;

/// Tamaño máximo de la caché: pasado esto se borran las entradas más viejas.
pub const MAX_BYTES: i64 = 200 * 1024 * 1024;

pub struct Cache {
    con: Mutex<Connection>,
}

impl Cache {
    pub fn abrir(ruta: &Path) -> rusqlite::Result<Cache> {
        let con = Connection::open(ruta)?;
        con.busy_timeout(std::time::Duration::from_secs(30))?;
        con.execute_batch("PRAGMA journal_mode=WAL; PRAGMA synchronous=NORMAL;")?;
        Self::preparar(&con)?;
        Ok(Cache { con: Mutex::new(con) })
    }

    /// Para pruebas: caché en memoria.
    pub fn en_memoria() -> Cache {
        let con = Connection::open_in_memory().expect("memoria");
        Self::preparar(&con).expect("tabla");
        Cache { con: Mutex::new(con) }
    }

    fn preparar(con: &Connection) -> rusqlite::Result<()> {
        con.execute_batch(
            "CREATE TABLE IF NOT EXISTS cache_externo(clave TEXT PRIMARY KEY, fuente TEXT NOT NULL, cuerpo BLOB NOT NULL, creado INTEGER NOT NULL);
             CREATE INDEX IF NOT EXISTS cache_externo_creado ON cache_externo(creado);",
        )
    }

    /// Cuerpo guardado si tiene menos de `vigencia` segundos a la hora `ahora`.
    pub fn leer(&self, clave: &str, vigencia: i64, ahora: i64) -> Option<Vec<u8>> {
        if vigencia <= 0 {
            return None;
        }
        let c = self.con.lock().ok()?;
        c.query_row("SELECT cuerpo FROM cache_externo WHERE clave=?1 AND creado > ?2", params![clave, ahora - vigencia], |r| r.get::<_, Vec<u8>>(0)).ok()
    }

    pub fn guardar(&self, clave: &str, fuente: &str, cuerpo: &[u8], ahora: i64) {
        if let Ok(c) = self.con.lock() {
            let _ = c.execute("INSERT OR REPLACE INTO cache_externo(clave, fuente, cuerpo, creado) VALUES (?1, ?2, ?3, ?4)", params![clave, fuente, cuerpo, ahora]);
        }
    }

    /// Borra lo anterior a `ahora - maxima_edad` y, si aún pasa de `max_bytes`, lo más viejo. Devuelve cuántas entradas borró.
    pub fn limpiar(&self, ahora: i64, maxima_edad: i64, max_bytes: i64) -> usize {
        let Ok(c) = self.con.lock() else { return 0 };
        let mut n = c.execute("DELETE FROM cache_externo WHERE creado <= ?1", [ahora - maxima_edad]).unwrap_or(0);
        loop {
            let bytes: i64 = c.query_row("SELECT COALESCE(SUM(LENGTH(cuerpo)), 0) FROM cache_externo", [], |r| r.get(0)).unwrap_or(0);
            if bytes <= max_bytes {
                break;
            }
            let b = c.execute("DELETE FROM cache_externo WHERE clave IN (SELECT clave FROM cache_externo ORDER BY creado LIMIT 50)", []).unwrap_or(0);
            n += b;
            if b == 0 {
                break;
            }
        }
        n
    }

    pub fn vaciar(&self) -> usize {
        self.con.lock().ok().and_then(|c| c.execute("DELETE FROM cache_externo", []).ok()).unwrap_or(0)
    }

    /// (entradas, bytes)
    pub fn tamano(&self) -> (i64, i64) {
        self.con
            .lock()
            .ok()
            .and_then(|c| c.query_row("SELECT COUNT(*), COALESCE(SUM(LENGTH(cuerpo)), 0) FROM cache_externo", [], |r| Ok((r.get(0)?, r.get(1)?))).ok())
            .unwrap_or((0, 0))
    }
}

#[cfg(test)]
mod pruebas {
    use super::*;

    #[test]
    fn guarda_y_caduca() {
        let c = Cache::en_memoria();
        c.guardar("k", "crossref", b"hola", 1000);
        assert_eq!(c.leer("k", 100, 1050).as_deref(), Some(&b"hola"[..]));
        assert_eq!(c.leer("k", 100, 1100), None, "caduca justo a la vigencia");
        assert_eq!(c.leer("k", 0, 1001), None, "vigencia 0 = sin caché");
        assert_eq!(c.leer("otra", 100, 1001), None);
    }

    #[test]
    fn limpia_por_edad_y_por_tamano() {
        let c = Cache::en_memoria();
        for i in 0..10 {
            c.guardar(&format!("k{i}"), "x", &[0u8; 100], 1000 + i);
        }
        assert_eq!(c.tamano(), (10, 1000));
        assert_eq!(c.limpiar(2000, 995, i64::MAX), 6, "borra las de 1000..=1005 (edad ≥ 995)");
        assert_eq!(c.tamano().0, 4);
        c.limpiar(2000, 10_000, 250);
        assert!(c.tamano().1 <= 250 || c.tamano().0 == 0, "{:?}", c.tamano());
        c.guardar("z", "x", b"1", 5000);
        assert_eq!(c.vaciar(), c.tamano().0 as usize + 1);
        assert_eq!(c.tamano().0, 0);
    }
}
