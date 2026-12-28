//! Quién entra: personas, invitaciones de un solo uso, sesiones y el freno a quien prueba contraseñas.
use super::{freno, Miembro};
use crate::auth::{hash, token, verificar};
use crate::util::{ahora, malo, no_existe, sha256, Res};
use rusqlite::{params, Connection, OptionalExtension};
use serde_json::{json, Value};

/// Una sesión se cierra a las 12 horas sin usarla y, en todo caso, a los 7 días.
pub const SIN_USAR: i64 = 12 * 3600;
pub const DURACION: i64 = 7 * 86_400;
pub const INVITACION: i64 = 7 * 86_400;
const MINIMO: usize = 12;

#[derive(Clone, Debug, PartialEq)]
pub struct Persona {
    pub id: i64,
    pub nombre: String,
    pub correo: String,
    pub admin: bool,
}

fn correo_valido(c: &str) -> Res<String> {
    let c = c.trim().to_lowercase();
    let bien = c.len() <= 254 && !c.contains(char::is_whitespace) && c.split_once('@').is_some_and(|(a, b)| !a.is_empty() && b.contains('.') && !b.contains('@') && !b.starts_with('.') && !b.ends_with('.'));
    if bien { Ok(c) } else { Err(malo("Escribe un correo válido.")) }
}

/// Un nombre que se lee igual que otro sin serlo: con letras latinas mezcladas con cirílicas o griegas, o con signos invisibles.
fn enganoso(nombre: &str) -> bool {
    let hay = |f: fn(u32) -> bool| nombre.chars().any(|c| f(c as u32));
    let latina = nombre.chars().any(|c| c.is_ascii_alphabetic() || matches!(c as u32, 0xC0..=0x24F | 0x1E00..=0x1EFF));
    hay(|c| matches!(c, 0xAD | 0x180E | 0x200B | 0x200E..=0x200F | 0x202A..=0x202E | 0x2060..=0x206F | 0xFEFF | 0xE0000..=0xE007F)) || latina && hay(|c| matches!(c, 0x370..=0x52F))
}

/// Da de alta a una persona, sin contraseña: la pone ella con su invitación.
pub fn crear(con: &Connection, nombre: &str, correo: &str, admin: bool) -> Res<i64> {
    let (nombre, correo) = (nombre.split_whitespace().collect::<Vec<_>>().join(" "), correo_valido(correo)?);
    let nombre = nombre.as_str();
    if !nombre.contains(char::is_alphabetic) || nombre.chars().count() > 80 || nombre.contains(char::is_control) {
        return Err(malo("Escribe el nombre de la persona (80 caracteres como mucho)."));
    }
    if enganoso(nombre) {
        return Err(malo("Ese nombre lleva letras de otro alfabeto o signos que no se ven, y se confundiría con otro. Escríbelo con el teclado, sin pegarlo."));
    }
    // las decisiones de una revisión y la auditoría llevan el nombre: dos iguales se confundirían
    let llano = |n: &str| crate::texto::normalizar(n).chars().filter(|c| c.is_alphanumeric()).collect::<String>();
    let igual = |n: String| llano(&n) == llano(nombre);
    if con.prepare("SELECT nombre FROM personas")?.query_map([], |r| r.get::<_, String>(0))?.collect::<Result<Vec<_>, _>>()?.into_iter().any(igual) {
        return Err(malo("Ya hay alguien con ese nombre. Añade otro apellido o algo que las distinga: sus decisiones llevan el nombre."));
    }
    if con.query_row("SELECT EXISTS(SELECT 1 FROM personas WHERE correo=?)", [&correo], |r| r.get(0))? {
        return Err(malo("Ya hay una persona con ese correo."));
    }
    con.execute("INSERT INTO personas(nombre, correo, admin, creada) VALUES (?,?,?,?)", params![nombre, correo, admin, ahora()])?;
    Ok(con.last_insert_rowid())
}

/// Un código de un solo uso para poner la contraseña. El anterior deja de valer.
pub fn invitar(con: &Connection, persona: i64) -> Res<String> {
    if !con.query_row("SELECT EXISTS(SELECT 1 FROM personas WHERE id=? AND activa=1)", [persona], |r| r.get(0))? {
        return Err(no_existe("No existe esa persona."));
    }
    let t = token();
    con.execute("DELETE FROM invitaciones WHERE persona_id=? OR expira<?", params![persona, ahora()])?;
    con.execute("INSERT INTO invitaciones(huella, persona_id, expira) VALUES (?,?,?)", params![sha256(t.as_bytes()), persona, ahora() + INVITACION])?;
    Ok(t)
}

/// La persona pone su contraseña con la invitación. Se cierran las sesiones que tuviera.
pub fn aceptar(con: &mut Connection, codigo: &str, clave: &str) -> Res<(Persona, String)> {
    let tx = con.transaction()?;
    let quien: Option<i64> = tx.query_row("SELECT i.persona_id FROM invitaciones i JOIN personas p ON p.id=i.persona_id WHERE i.huella=? AND i.expira>? AND p.activa=1", params![sha256(codigo.as_bytes()), ahora()], |r| r.get(0)).optional()?;
    let id = quien.ok_or_else(|| malo("Esta invitación ya se usó o caducó. Pide otra a quien administra el servidor."))?;
    poner_clave(&tx, id, clave)?;
    tx.execute("DELETE FROM invitaciones WHERE persona_id=?", [id])?;
    let p = una(&tx, id)?;
    freno::olvidar(&tx, &p.correo)?;
    let t = abrir_sesion(&tx, id)?;
    tx.commit()?;
    Ok((p, t))
}

fn poner_clave(con: &Connection, id: i64, clave: &str) -> Res<()> {
    let p = una(con, id)?;
    let n = clave.chars().count();
    if n < MINIMO {
        return Err(malo(format!("La contraseña debe tener al menos {MINIMO} caracteres.")));
    }
    if n > 200 {
        return Err(malo("La contraseña es demasiado larga."));
    }
    let c = clave.to_lowercase();
    let distintas = clave.chars().collect::<std::collections::HashSet<_>>().len();
    if distintas < 5 || c.contains(p.correo.split('@').next().unwrap_or("\0")) && c.chars().count() < p.correo.len() + 6 {
        return Err(malo("Esa contraseña es fácil de adivinar. Prueba con cuatro palabras que no tengan que ver entre sí."));
    }
    con.execute("UPDATE personas SET hash=? WHERE id=?", params![hash(clave).map_err(malo)?, id])?;
    con.execute("DELETE FROM sesiones WHERE persona_id=?", [id])?;
    Ok(())
}

/// Con el mismo freno que al entrar: una sesión abierta en un equipo ajeno no sirve para adivinar la contraseña.
pub fn cambiar_clave(con: &Connection, id: i64, actual: &str, nueva: &str, direccion: &str) -> Res<String> {
    let correo = una(con, id)?.correo.to_lowercase();
    freno::frenado(con, &correo, direccion)?;
    let h: String = con.query_row("SELECT hash FROM personas WHERE id=? AND activa=1", [id], |r| r.get(0))?;
    if !verificar(actual, &h) {
        freno::fallo(con, &correo, direccion)?;
        return Err(malo("La contraseña actual no es correcta."));
    }
    freno::acierto(con, &correo, direccion)?;
    poner_clave(con, id, nueva)?;
    abrir_sesion(con, id)
}

pub fn una(con: &Connection, id: i64) -> Res<Persona> {
    con.query_row("SELECT id, nombre, correo, admin FROM personas WHERE id=?", [id], |r| Ok(Persona { id: r.get(0)?, nombre: r.get(1)?, correo: r.get(2)?, admin: r.get(3)? })).optional()?.ok_or_else(|| no_existe("No existe esa persona."))
}

fn abrir_sesion(con: &Connection, persona: i64) -> Res<String> {
    let (t, a) = (token(), ahora());
    con.execute("DELETE FROM sesiones WHERE expira<? OR vista<?", params![a, a - SIN_USAR])?;
    con.execute("INSERT INTO sesiones(huella, persona_id, expira, vista) VALUES (?,?,?,?)", params![sha256(t.as_bytes()), persona, a + DURACION, a])?;
    Ok(t)
}

/// De quién es la sesión, si sigue abierta y la persona sigue activa.
pub fn de_sesion(con: &Connection, token: &str) -> Res<Option<Persona>> {
    if token.len() != 64 {
        return Ok(None);
    }
    let (h, a) = (sha256(token.as_bytes()), ahora());
    let p: Option<(i64, i64)> = con.query_row("SELECT s.persona_id, s.vista FROM sesiones s JOIN personas p ON p.id=s.persona_id WHERE s.huella=? AND s.expira>? AND s.vista>? AND p.activa=1", params![h, a, a - SIN_USAR], |r| Ok((r.get(0)?, r.get(1)?))).optional()?;
    let Some((id, vista)) = p else { return Ok(None) };
    // no hace falta escribir en cada petición
    if a - vista > 300 {
        con.execute("UPDATE sesiones SET vista=? WHERE huella=?", params![a, h])?;
    }
    Ok(Some(una(con, id)?))
}

/// La persona, si sigue activa.
pub fn activa(con: &Connection, id: i64) -> Res<Option<Persona>> {
    let si = con.query_row("SELECT activa FROM personas WHERE id=?", [id], |r| r.get::<_, bool>(0)).optional()?.unwrap_or(false);
    if si { una(con, id).map(Some) } else { Ok(None) }
}

pub fn salir(con: &Connection, token: &str) -> Res<()> {
    con.execute("DELETE FROM sesiones WHERE huella=?", [sha256(token.as_bytes())])?;
    Ok(())
}

/// `Ok(Err(()))`: no coinciden el correo y la contraseña. `direccion`: desde dónde se entra (véase `freno`).
pub fn entrar(con: &Connection, correo: &str, clave: &str, direccion: &str) -> Res<Result<(Persona, String), ()>> {
    let correo: String = correo.trim().to_lowercase().chars().take(254).collect();
    freno::frenado(con, &correo, direccion)?;
    let quien: Option<(i64, String)> = con.query_row("SELECT id, hash FROM personas WHERE correo=? AND activa=1 AND hash<>''", [&correo], |r| Ok((r.get(0)?, r.get(1)?))).optional()?;
    // sin nadie con ese correo se comprueba igual contra otra huella: así tarda lo mismo
    static NADIE: std::sync::OnceLock<String> = std::sync::OnceLock::new();
    let h = quien.as_ref().map(|q| q.1.clone()).unwrap_or_else(|| NADIE.get_or_init(|| hash("nadie-tiene-esta-clave").unwrap_or_default()).clone());
    let bien = verificar(&clave.chars().take(200).collect::<String>(), &h);
    match quien {
        Some((id, _)) if bien => {
            freno::acierto(con, &correo, direccion)?;
            Ok(Ok((una(con, id)?, abrir_sesion(con, id)?)))
        }
        _ => {
            freno::fallo(con, &correo, direccion)?;
            Ok(Err(()))
        }
    }
}

/// Da de baja (o vuelve a dar de alta) a una persona. Su nombre sigue en lo que hizo.
pub fn activar(con: &Connection, id: i64, activa: bool) -> Res<()> {
    let p = una(con, id)?;
    if p.admin && !activa {
        ultimo_admin(con, id)?;
    }
    con.execute("UPDATE personas SET activa=? WHERE id=?", params![activa, id])?;
    if !activa {
        con.execute("DELETE FROM sesiones WHERE persona_id=?", [id])?;
        con.execute("DELETE FROM invitaciones WHERE persona_id=?", [id])?;
    }
    Ok(())
}

pub fn hacer_admin(con: &Connection, id: i64, admin: bool) -> Res<()> {
    una(con, id)?;
    if !admin {
        ultimo_admin(con, id)?;
    }
    con.execute("UPDATE personas SET admin=? WHERE id=?", params![admin, id])?;
    Ok(())
}

/// Siempre queda alguien que pueda administrar el servidor.
fn ultimo_admin(con: &Connection, sin: i64) -> Res<()> {
    let otros: i64 = con.query_row("SELECT count(*) FROM personas WHERE admin=1 AND activa=1 AND id<>? AND hash<>''", [sin], |r| r.get(0))?;
    if otros == 0 { Err(malo("Tiene que quedar al menos una persona que administre el servidor.")) } else { Ok(()) }
}

pub fn todas(con: &Connection) -> Res<Vec<Value>> {
    let v = con
        .prepare("SELECT p.id, p.nombre, p.correo, p.admin, p.activa, p.hash<>'', EXISTS(SELECT 1 FROM invitaciones i WHERE i.persona_id=p.id AND i.expira>?1), (SELECT max(vista) FROM sesiones s WHERE s.persona_id=p.id) FROM personas p ORDER BY p.activa DESC, p.nombre COLLATE ES")?
        .query_map([ahora()], |r| Ok(json!({"id": r.get::<_, i64>(0)?, "nombre": r.get::<_, String>(1)?, "correo": r.get::<_, String>(2)?, "admin": r.get::<_, bool>(3)?, "activa": r.get::<_, bool>(4)?, "con_clave": r.get::<_, bool>(5)?, "invitada": r.get::<_, bool>(6)?, "vista": r.get::<_, Option<i64>>(7)?})))?
        .collect::<Result<_, _>>()?;
    Ok(v)
}

/// Quién hace la petición y qué puede hacer en este proyecto. Lo pone el servidor de equipos; nunca viene de fuera.
#[derive(Clone, Debug)]
pub struct Quien {
    pub persona: Persona,
    pub miembro: Miembro,
}

impl Quien {
    pub fn puede(&self, p: &str) -> bool {
        self.miembro.permisos.contains(&p)
    }
}
