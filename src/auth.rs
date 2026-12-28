//! Contraseña única y opcional: protege RAGIS cuando el equipo se comparte o se publica con un túnel. Se guarda con
//! Argon2id; las sesiones duran 30 días y solo se guarda su huella SHA-256.
use crate::util::{ahora, malo, sha256, Res};
use argon2::password_hash::{PasswordHash, PasswordHasher, PasswordVerifier, SaltString};
use argon2::Argon2;
use rand_core::{OsRng, RngCore};
use rusqlite::{params, Connection, OptionalExtension};

pub const COOKIE: &str = "ragis_rs_sesion";
pub const DURACION: i64 = 30 * 86_400;
pub const MAX_FALLOS: u32 = 5;
pub const BLOQUEO_SEG: i64 = 10 * 60;

pub fn hash(clave: &str) -> Result<String, String> {
    let sal = SaltString::generate(&mut OsRng);
    Argon2::default().hash_password(clave.as_bytes(), &sal).map(|h| h.to_string()).map_err(|e| e.to_string())
}

pub fn verificar(clave: &str, hash: &str) -> bool {
    PasswordHash::new(hash).map(|h| Argon2::default().verify_password(clave.as_bytes(), &h).is_ok()).unwrap_or(false)
}

pub fn token() -> String {
    let mut b = [0u8; 32];
    OsRng.fill_bytes(&mut b);
    b.iter().map(|x| format!("{x:02x}")).collect()
}

/// ¿Hay contraseña puesta? Entonces toda la API pide sesión.
pub fn hay_clave(con: &Connection) -> rusqlite::Result<bool> {
    con.query_row("SELECT EXISTS(SELECT 1 FROM acceso)", [], |r| r.get(0))
}

pub fn es_la_clave(con: &Connection, clave: &str) -> rusqlite::Result<bool> {
    let h: Option<String> = con.query_row("SELECT hash FROM acceso WHERE id=1", [], |r| r.get(0)).optional()?;
    Ok(h.is_some_and(|h| verificar(clave, &h)))
}

/// Abre una sesión si la contraseña es correcta.
pub fn entrar(con: &Connection, clave: &str) -> rusqlite::Result<Option<String>> {
    if !es_la_clave(con, clave)? {
        return Ok(None);
    }
    Ok(Some(abrir_sesion(con)?))
}

fn abrir_sesion(con: &Connection) -> rusqlite::Result<String> {
    let t = token();
    con.execute("DELETE FROM sesiones WHERE expira < ?", [ahora()])?;
    con.execute("INSERT INTO sesiones(huella, expira) VALUES (?,?)", params![sha256(t.as_bytes()), ahora() + DURACION])?;
    Ok(t)
}

pub fn sesion_valida(con: &Connection, token: &str) -> rusqlite::Result<bool> {
    if token.len() != 64 {
        return Ok(false);
    }
    con.query_row("SELECT EXISTS(SELECT 1 FROM sesiones WHERE huella=? AND expira>?)", params![sha256(token.as_bytes()), ahora()], |r| r.get(0))
}

pub fn salir(con: &Connection, token: &str) -> rusqlite::Result<()> {
    con.execute("DELETE FROM sesiones WHERE huella=?", [sha256(token.as_bytes())])?;
    Ok(())
}

/// Pone, cambia («nueva» con la actual correcta) o quita («nueva» vacía) la contraseña. Cierra todas las sesiones y
/// devuelve una nueva, o `None` si se quitó.
pub fn cambiar(con: &Connection, actual: &str, nueva: &str) -> Res<Option<String>> {
    let h: Option<String> = con.query_row("SELECT hash FROM acceso WHERE id=1", [], |r| r.get(0)).optional()?;
    if let Some(h) = &h {
        if !verificar(actual, h) {
            return Err(malo("La contraseña actual no es correcta."));
        }
    }
    if nueva.is_empty() {
        if h.is_none() {
            return Err(malo("No hay ninguna contraseña puesta."));
        }
        con.execute("DELETE FROM acceso", [])?;
        con.execute("DELETE FROM sesiones", [])?;
        return Ok(None);
    }
    if nueva.chars().count() < 10 {
        return Err(malo("La contraseña debe tener al menos 10 caracteres."));
    }
    con.execute(
        "INSERT INTO acceso(id, hash, creado) VALUES (1,?1,?2) ON CONFLICT(id) DO UPDATE SET hash=?1, creado=?2",
        params![hash(nueva).map_err(malo)?, ahora()],
    )?;
    con.execute("DELETE FROM sesiones", [])?;
    Ok(Some(abrir_sesion(con)?))
}

#[cfg(test)]
mod pruebas {
    use super::*;

    #[test]
    fn poner_cambiar_y_quitar() {
        let con = crate::db::de_prueba("auth");
        assert!(!hay_clave(&con).unwrap() && entrar(&con, "").unwrap().is_none());
        assert!(cambiar(&con, "", "corta").is_err() && cambiar(&con, "", "").is_err());
        let t = cambiar(&con, "", "clave-larga-1").unwrap().unwrap();
        assert!(hay_clave(&con).unwrap() && sesion_valida(&con, &t).unwrap());
        assert_ne!(con.query_row("SELECT huella FROM sesiones", [], |r| r.get::<_, String>(0)).unwrap(), t, "el token no se guarda tal cual");
        assert!(entrar(&con, "otra-clave-xx").unwrap().is_none());
        let t2 = entrar(&con, "clave-larga-1").unwrap().unwrap();
        salir(&con, &t2).unwrap();
        assert!(!sesion_valida(&con, &t2).unwrap());
        assert!(cambiar(&con, "mala-mala-mala", "clave-nueva-22").is_err());
        let t3 = cambiar(&con, "clave-larga-1", "clave-nueva-22").unwrap().unwrap();
        assert!(!sesion_valida(&con, &t).unwrap() && sesion_valida(&con, &t3).unwrap(), "se cierran las demás sesiones");
        assert!(cambiar(&con, "clave-nueva-22", "").unwrap().is_none());
        assert!(!hay_clave(&con).unwrap());
    }
}
