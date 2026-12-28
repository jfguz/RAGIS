//! Modo de equipos: un servidor para varias personas y varios proyectos. Cada proyecto es un RAGIS entero en su propia
//! carpeta, con su propia base; aquí solo se guarda quién es cada persona, a qué proyectos pertenece y qué puede hacer.
//! Quien administra el servidor no ve por eso los proyectos: para entrar en uno tiene que añadirse, y queda anotado.
pub mod choques;
pub mod ciegas;
pub mod freno;
mod miembros;
pub mod mirada;
pub mod ordenes;
pub mod participantes;
pub mod permisos;
pub mod personas;
pub mod puerta;
mod rechazos;
pub mod servidor;
pub mod tls;

use crate::estado::{App, Escribe};
use crate::util::{ahora, malo, no_existe, Fallo, Res};
use axum::http::StatusCode;
use axum::Router;
use rusqlite::{params, Connection, OptionalExtension};
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};
use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex, RwLock};
use tokio::task::JoinHandle;

const ESQUEMA: &str = "
CREATE TABLE IF NOT EXISTS personas(
    id INTEGER PRIMARY KEY, nombre TEXT NOT NULL, correo TEXT NOT NULL UNIQUE, hash TEXT NOT NULL DEFAULT '',
    admin INTEGER NOT NULL DEFAULT 0, activa INTEGER NOT NULL DEFAULT 1, creada INTEGER NOT NULL);
CREATE TABLE IF NOT EXISTS invitaciones(huella TEXT PRIMARY KEY, persona_id INTEGER NOT NULL REFERENCES personas(id) ON DELETE CASCADE, expira INTEGER NOT NULL);
CREATE TABLE IF NOT EXISTS sesiones(huella TEXT PRIMARY KEY, persona_id INTEGER NOT NULL REFERENCES personas(id) ON DELETE CASCADE, expira INTEGER NOT NULL, vista INTEGER NOT NULL);
CREATE TABLE IF NOT EXISTS intentos(                -- contraseñas equivocadas del último día (antes, `fallos`: en las bases de entonces se queda sin usar)
    correo TEXT NOT NULL, direccion TEXT NOT NULL, fecha INTEGER NOT NULL);
CREATE INDEX IF NOT EXISTS intentos_correo ON intentos(correo, fecha);
CREATE TABLE IF NOT EXISTS proyectos(id INTEGER PRIMARY KEY AUTOINCREMENT, nombre TEXT NOT NULL, archivado INTEGER NOT NULL DEFAULT 0, creado INTEGER NOT NULL);
CREATE TABLE IF NOT EXISTS miembros(
    proyecto_id INTEGER NOT NULL REFERENCES proyectos(id) ON DELETE CASCADE, persona_id INTEGER NOT NULL REFERENCES personas(id) ON DELETE CASCADE,
    rol TEXT NOT NULL, permisos TEXT NOT NULL DEFAULT '', desde INTEGER NOT NULL, PRIMARY KEY(proyecto_id, persona_id));
CREATE TABLE IF NOT EXISTS auditoria(               -- encadenada, como la de cada proyecto
    id INTEGER PRIMARY KEY, fecha INTEGER NOT NULL, persona TEXT NOT NULL DEFAULT '', accion TEXT NOT NULL,
    ruta TEXT NOT NULL DEFAULT '', detalle TEXT NOT NULL DEFAULT '', huella TEXT NOT NULL);
";

/// El papel de una persona en un proyecto y lo que puede hacer en él.
#[derive(Clone, Debug, PartialEq)]
pub struct Miembro {
    pub rol: String,
    pub permisos: Vec<&'static str>,
}

/// Cómo se publica el servidor (`equipos/servidor.json`). Solo lo cambia quien tiene acceso al equipo.
#[derive(Serialize, Deserialize, Clone, Debug)]
#[serde(default)]
pub struct Ajustes {
    /// Fuera de este equipo solo se escucha con certificado.
    pub escucha: String,
    pub puerto: u16,
    /// Con qué nombres se entra («ragis.miuniversidad.edu»). Los demás se rechazan.
    pub nombres: Vec<String>,
    pub certificado: String,
    pub llave: String,
    /// La dirección IP del proxy que va delante, si lo hay: solo entonces se cree quién dice que llama.
    pub proxy: String,
    /// El modelo con el que empieza cada proyecto nuevo.
    pub ollama: String,
    pub modelo_chat: String,
    pub modelo_vectores: String,
    /// Con qué empieza cada proyecto nuevo: idioma, copias y si se consultan bases de internet.
    pub idioma: String,
    pub respaldo_cada_horas: u64,
    /// Otra carpeta donde repetir las copias; dentro, una para cada proyecto. Vacía = no se repiten.
    pub respaldo_carpeta: String,
    pub modo_sin_red: bool,
}

impl Default for Ajustes {
    fn default() -> Self {
        let c = crate::config::Config::default();
        Ajustes { escucha: "127.0.0.1".into(), puerto: 19990, nombres: vec![], certificado: String::new(), llave: String::new(), proxy: String::new(), ollama: c.ollama, modelo_chat: c.modelo_chat, modelo_vectores: c.modelo_vectores, idioma: String::new(), respaldo_cada_horas: c.respaldo_cada_horas, respaldo_carpeta: String::new(), modo_sin_red: false }
    }
}

impl Ajustes {
    /// Dónde se repiten las copias de una parte del servidor (`proyecto-3`). Vacío si no se repiten.
    pub(crate) fn segunda_copia(&self, parte: &str) -> String {
        if self.respaldo_carpeta.is_empty() { String::new() } else { Path::new(&self.respaldo_carpeta).join(parte).to_string_lossy().into_owned() }
    }

    /// Lo mismo, con la carpeta ya hecha. Si el disco no está puesto no es un error aquí: cada copia avisa cuando no puede.
    pub(crate) fn crear_segunda_copia(&self, parte: &str) -> String {
        let d = self.segunda_copia(parte);
        if !d.is_empty() && std::fs::create_dir_all(&d).is_ok() {
            solo_dueno(Path::new(&d), 0o700);
        }
        d
    }

    pub fn con_tls(&self) -> bool {
        !self.certificado.is_empty() && !self.llave.is_empty()
    }

    /// Sin cifrar, las contraseñas viajarían a la vista: fuera de este equipo no se escucha.
    pub fn direccion(&self) -> Result<String, String> {
        if !self.proxy.trim().is_empty() && self.proxy.trim().parse::<std::net::IpAddr>().is_err() {
            return Err(format!("«proxy» no es una dirección IP: {}", self.proxy));
        }
        let local = self.escucha.parse::<std::net::IpAddr>().map_err(|_| format!("«escucha» no es una dirección: {}", self.escucha))?.is_loopback();
        if !local && !self.con_tls() {
            return Err(format!("Para escuchar en {} hace falta un certificado («certificado» y «llave» en servidor.json), o poner delante un proxy con HTTPS y dejar «escucha» en 127.0.0.1.", self.escucha));
        }
        Ok(if self.escucha.contains(':') { format!("[{}]:{}", self.escucha, self.puerto) } else { format!("{}:{}", self.escucha, self.puerto) })
    }
}

struct Abierto {
    rutas: Router,
    /// Las de quien no tiene «Datos del estudio», según en qué tablas escriben.
    apartadas: Mutex<HashMap<(String, Escribe), Router>>,
    app: Arc<App>,
    tareas: Vec<JoinHandle<()>>,
}

pub struct Equipos {
    pub carpeta: PathBuf,
    pub ajustes: Ajustes,
    conexiones: Mutex<Vec<Connection>>,
    abiertos: RwLock<HashMap<i64, Abierto>>,
    /// Comprobar una contraseña cuesta a propósito; de dos en dos, nadie puede dejar el servidor sin memoria.
    pub(crate) turnos: tokio::sync::Semaphore,
    choques: Arc<choques::Choques>,
    rechazos: rechazos::Rechazos,
}

pub fn carpeta_de(raiz: &Path) -> PathBuf {
    raiz.join("equipos")
}

use crate::util::solo_dueno;

fn abrir_base(carpeta: &Path) -> rusqlite::Result<Connection> {
    let mut con = Connection::open(carpeta.join("equipos.sqlite"))?;
    con.busy_timeout(std::time::Duration::from_secs(30))?;
    // como en `db::abrir`: la que lee y luego escribe no espera su turno si no lo pide al empezar
    con.set_transaction_behavior(rusqlite::TransactionBehavior::Immediate);
    con.create_collation("ES", crate::texto::comparar)?;
    con.execute_batch("PRAGMA journal_mode=WAL; PRAGMA foreign_keys=ON; PRAGMA synchronous=NORMAL;")?;
    Ok(con)
}

impl Equipos {
    /// Prepara la carpeta y la base la primera vez.
    pub fn crear(raiz: &Path) -> Result<Equipos, String> {
        let c = carpeta_de(raiz);
        std::fs::create_dir_all(c.join("proyectos")).map_err(|e| format!("No se pudo crear {}: {e}", c.display()))?;
        solo_dueno(&c, 0o700);
        let con = abrir_base(&c).map_err(|e| e.to_string())?;
        con.execute_batch(ESQUEMA).map_err(|e| e.to_string())?;
        solo_dueno(&c.join("equipos.sqlite"), 0o600);
        let ruta = c.join("servidor.json");
        let ajustes = match std::fs::read_to_string(&ruta) {
            Ok(t) => serde_json::from_str(&t).map_err(|e| format!("{} no se entiende: {e}", ruta.display()))?,
            Err(_) => {
                let a = Ajustes::default();
                crate::config::escribir_atomico(&ruta, serde_json::to_string_pretty(&a).unwrap_or_default().as_bytes()).map_err(|e| e.to_string())?;
                solo_dueno(&ruta, 0o600);
                a
            }
        };
        Ok(Equipos { carpeta: c, ajustes, conexiones: Mutex::new(vec![con]), abiertos: RwLock::default(), turnos: tokio::sync::Semaphore::new(2), choques: Arc::default(), rechazos: Default::default() })
    }

    pub fn abrir(raiz: &Path) -> Result<Equipos, String> {
        if !carpeta_de(raiz).join("equipos.sqlite").is_file() {
            return Err("El modo de equipos no está activado. Empieza con: rust-ragis equipos activar <correo> \"<nombre>\"".into());
        }
        Self::crear(raiz)
    }

    pub fn conexion(&self) -> rusqlite::Result<Connection> {
        match self.conexiones.lock().ok().and_then(|mut v| v.pop()) {
            Some(c) => Ok(c),
            None => abrir_base(&self.carpeta),
        }
    }

    pub fn devolver(&self, c: Connection) {
        if let Ok(mut v) = self.conexiones.lock() {
            if c.is_autocommit() && v.len() < 4 {
                v.push(c);
            }
        }
    }

    pub async fn bd<T: Send + 'static>(self: &Arc<Self>, f: impl FnOnce(&mut Connection) -> Res<T> + Send + 'static) -> Res<T> {
        let e = self.clone();
        tokio::task::spawn_blocking(move || {
            let mut c = e.conexion()?;
            let r = f(&mut c);
            e.devolver(c);
            r
        })
        .await
        .map_err(|e| Fallo(StatusCode::INTERNAL_SERVER_ERROR, format!("Tarea interna interrumpida: {e}")))?
    }

    pub fn raiz_de(&self, proyecto: i64) -> PathBuf {
        self.carpeta.join("proyectos").join(proyecto.to_string())
    }

    /// Abre la base de un proyecto y arranca lo que trabaja en segundo plano.
    pub fn abrir_proyecto(&self, id: i64) -> Result<(), String> {
        if self.abiertos.read().map(|a| a.contains_key(&id)).unwrap_or(false) {
            return Ok(());
        }
        let raiz = self.raiz_de(id);
        let nuevo = !raiz.join("datos").join("config.json").is_file();
        std::fs::create_dir_all(&raiz).map_err(|e| e.to_string())?;
        solo_dueno(&raiz, 0o700);
        let app = App::en_equipo(raiz)?;
        if nuevo {
            let mut c = app.cfg();
            let a = &self.ajustes;
            (c.ollama, c.modelo_chat, c.modelo_vectores) = (a.ollama.clone(), a.modelo_chat.clone(), a.modelo_vectores.clone());
            (c.idioma, c.respaldo_cada_horas, c.modo_sin_red) = (a.idioma.clone(), a.respaldo_cada_horas, a.modo_sin_red);
            c.respaldo_carpeta = a.crear_segunda_copia(&format!("proyecto-{id}"));
            app.guardar_cfg(c).map_err(|e| e.1)?;
        }
        let tareas = crate::estado::en_segundo_plano(&app);
        let rutas = crate::web::router(app.clone());
        self.abiertos.write().map_err(|e| e.to_string())?.insert(id, Abierto { rutas, apartadas: Mutex::default(), app, tareas });
        Ok(())
    }

    fn cerrar_proyecto(&self, id: i64) {
        if let Some(a) = self.abiertos.write().ok().and_then(|mut m| m.remove(&id)) {
            a.tareas.iter().for_each(JoinHandle::abort);
        }
    }

    /// Las rutas de un proyecto. `apartadas`: las de quien no lo ve todo, con las tablas en las que escribe. Con nombre, las de
    /// quien codifica a ciegas; sin él, las de quien no tiene «Datos del estudio».
    pub(crate) fn rutas(&self, id: i64, apartadas: Option<(&str, Escribe)>) -> Option<Router> {
        let abiertos = self.abiertos.read().ok()?;
        let a = abiertos.get(&id)?;
        let Some((ciega, escribe)) = apartadas else { return Some(a.rutas.clone()) };
        let mut hechas = a.apartadas.lock().ok()?;
        let suya = || crate::web::router(if ciega.is_empty() { a.app.sin_participantes(escribe) } else { a.app.a_ciegas(ciega, escribe) });
        Some(hechas.entry((ciega.to_string(), escribe)).or_insert_with(suya).clone())
    }

    pub(crate) fn app(&self, id: i64) -> Option<Arc<App>> {
        self.abiertos.read().ok()?.get(&id).map(|a| a.app.clone())
    }

    /// Anula las claves de la extensión que tenga esa persona en cada proyecto, también en los archivados: con la contraseña
    /// nueva, o tras una baja, no vuelve a valer ninguna de antes.
    pub async fn sin_claves(self: &Arc<Self>, persona: i64) {
        let ids: Vec<i64> = self.bd(|c| Ok(c.prepare("SELECT id FROM proyectos")?.query_map([], |r| r.get(0))?.collect::<Result<_, _>>()?)).await.unwrap_or_default();
        for id in ids {
            let r = match self.app(id) {
                Some(app) => app.bd(move |c| Ok(crate::navegador::claves::anular_todas(c, persona)?)).await,
                None => {
                    let ruta = self.raiz_de(id).join("datos").join("ragis.sqlite");
                    let borrar = move || if ruta.is_file() { crate::db::abrir(&ruta).and_then(|c| crate::navegador::claves::preparar(&c).and_then(|_| crate::navegador::claves::anular_todas(&c, persona))) } else { Ok(0) };
                    tokio::task::spawn_blocking(borrar).await.map_err(|x| Fallo(StatusCode::INTERNAL_SERVER_ERROR, x.to_string())).and_then(|r| r.map_err(Fallo::from))
                }
            };
            if let Err(x) = r {
                crate::util::log("AVISO", &format!("No se pudieron anular las claves de la extensión en el proyecto {id}: {}", x.1));
            }
        }
    }

    /// ¿Hace ya un día de la última copia? Al arrancar no se hace otra sin más: con un servicio que se reinicia solo, las 14 que
    /// se guardan serían todas del mismo rato.
    pub fn toca_copia(&self) -> bool {
        let fechas = std::fs::read_dir(self.carpeta.join("respaldos")).into_iter().flatten().flatten().filter(|x| x.file_name().to_string_lossy().starts_with("equipos-")).filter_map(|x| x.metadata().ok()?.modified().ok());
        fechas.max().is_none_or(|t| t.elapsed().map_or(true, |d| d.as_secs() >= 86_400))
    }

    /// Copia la base de personas una vez al día (los proyectos hacen las suyas) y guarda las 14 últimas.
    pub fn respaldar(&self) -> Result<PathBuf, String> {
        let d = self.carpeta.join("respaldos");
        std::fs::create_dir_all(&d).map_err(|e| e.to_string())?;
        solo_dueno(&d, 0o700);
        let ruta = d.join(format!("equipos-{}.sqlite", crate::util::fecha_hora(ahora()).replace([' ', ':'], "-")));
        let _ = std::fs::remove_file(&ruta);
        let con = self.conexion().map_err(|e| e.to_string())?;
        freno::limpiar(&con).map_err(|e| e.to_string())?;
        con.execute("VACUUM INTO ?", [ruta.to_string_lossy()]).map_err(|e| e.to_string())?;
        self.devolver(con);
        solo_dueno(&ruta, 0o600);
        let mut v: Vec<PathBuf> = std::fs::read_dir(&d).map_err(|e| e.to_string())?.filter_map(|x| x.ok()).map(|x| x.path()).filter(|p| p.file_name().is_some_and(|n| n.to_string_lossy().starts_with("equipos-"))).collect();
        v.sort();
        for p in v.iter().rev().skip(14) {
            let _ = std::fs::remove_file(p);
        }
        Ok(ruta)
    }
}

// ------------------------------------------------------------------ proyectos y quién está en cada uno

fn nombre_valido(n: &str) -> Res<String> {
    let n = n.trim();
    if n.is_empty() || n.chars().count() > 160 || n.contains(char::is_control) {
        return Err(malo("Escribe el nombre del proyecto."));
    }
    Ok(n.into())
}

pub fn crear_proyecto(con: &Connection, nombre: &str) -> Res<i64> {
    con.execute("INSERT INTO proyectos(nombre, creado) VALUES (?,?)", params![nombre_valido(nombre)?, ahora()])?;
    Ok(con.last_insert_rowid())
}

pub fn proyecto(con: &Connection, id: i64) -> Res<(String, bool)> {
    con.query_row("SELECT nombre, archivado FROM proyectos WHERE id=?", [id], |r| Ok((r.get(0)?, r.get(1)?))).optional()?.ok_or_else(|| no_existe("No existe ese proyecto."))
}

pub fn activos(con: &Connection) -> Res<Vec<i64>> {
    Ok(con.prepare("SELECT id FROM proyectos WHERE archivado=0 ORDER BY id")?.query_map([], |r| r.get(0))?.collect::<Result<_, _>>()?)
}

fn permisos_de(texto: &str) -> Vec<&'static str> {
    permisos::limpios(&texto.split(',').map(String::from).collect::<Vec<_>>())
}

/// El papel de una persona en un proyecto abierto. Se mira en cada petición: quitarlo vale al momento.
pub fn miembro(con: &Connection, proyecto: i64, persona: i64) -> Res<Option<Miembro>> {
    Ok(con.query_row("SELECT m.rol, m.permisos FROM miembros m JOIN proyectos p ON p.id=m.proyecto_id WHERE m.proyecto_id=? AND m.persona_id=? AND p.archivado=0", [proyecto, persona], |r| Ok(Miembro { rol: r.get(0)?, permisos: permisos_de(&r.get::<_, String>(1)?) })).optional()?)
}

/// Añade a una persona o cambia su papel. `quien` es el permiso de quien lo hace: nadie da lo que no tiene.
pub fn poner_miembro(con: &Connection, proyecto: i64, persona: i64, rol: &str, permisos_pedidos: Option<&[String]>, quien: Option<&[&str]>) -> Res<Miembro> {
    self::proyecto(con, proyecto)?;
    personas::una(con, persona)?;
    let base = permisos::de_rol(rol).ok_or_else(|| malo("Ese papel no existe."))?;
    let p = permisos_pedidos.map(permisos::limpios).unwrap_or_else(|| base.to_vec());
    if let Some(tiene) = quien {
        let antes = miembro(con, proyecto, persona)?.map(|m| m.permisos).unwrap_or_default();
        if let Some(x) = p.iter().chain(&antes).find(|x| p.contains(x) != antes.contains(x) && !tiene.contains(x)) {
            let nombre = permisos::PERMISOS.iter().find(|y| y.0 == *x).map_or("", |y| y.1);
            return Err(Fallo(StatusCode::FORBIDDEN, format!("No puedes dar ni quitar un permiso que no tienes: «{nombre}».")));
        }
    }
    con.execute(
        "INSERT INTO miembros(proyecto_id, persona_id, rol, permisos, desde) VALUES (?1,?2,?3,?4,?5) ON CONFLICT(proyecto_id, persona_id) DO UPDATE SET rol=?3, permisos=?4",
        params![proyecto, persona, rol, p.join(","), ahora()],
    )?;
    Ok(Miembro { rol: rol.into(), permisos: p })
}

pub fn quitar_miembro(con: &Connection, proyecto: i64, persona: i64) -> Res<()> {
    if con.execute("DELETE FROM miembros WHERE proyecto_id=? AND persona_id=?", [proyecto, persona])? == 0 {
        return Err(no_existe("Esa persona no está en el proyecto."));
    }
    Ok(())
}

pub fn miembros(con: &Connection, proyecto: i64) -> Res<Vec<Value>> {
    let v = con
        .prepare("SELECT p.id, p.nombre, p.correo, p.activa, m.rol, m.permisos, m.desde FROM miembros m JOIN personas p ON p.id=m.persona_id WHERE m.proyecto_id=? ORDER BY m.desde, p.nombre")?
        .query_map([proyecto], |r| Ok(json!({"id": r.get::<_, i64>(0)?, "nombre": r.get::<_, String>(1)?, "correo": r.get::<_, String>(2)?, "activa": r.get::<_, bool>(3)?, "rol": r.get::<_, String>(4)?, "permisos": permisos_de(&r.get::<_, String>(5)?), "desde": r.get::<_, i64>(6)?})))?
        .collect::<Result<_, _>>()?;
    Ok(v)
}

/// Los proyectos de una persona, con lo que puede hacer en cada uno.
pub fn de_persona(con: &Connection, persona: i64) -> Res<Vec<Value>> {
    let v = con
        .prepare("SELECT p.id, p.nombre, m.rol, m.permisos FROM miembros m JOIN proyectos p ON p.id=m.proyecto_id WHERE m.persona_id=? AND p.archivado=0 ORDER BY p.nombre COLLATE ES")?
        .query_map([persona], |r| Ok(json!({"id": r.get::<_, i64>(0)?, "nombre": r.get::<_, String>(1)?, "rol": r.get::<_, String>(2)?, "permisos": permisos_de(&r.get::<_, String>(3)?)})))?
        .collect::<Result<_, _>>()?;
    Ok(v)
}

/// Todos, para quien administra: el nombre y cuántas personas hay, nada de lo que llevan dentro.
pub fn todos(con: &Connection) -> Res<Vec<Value>> {
    let v = con
        .prepare("SELECT p.id, p.nombre, p.archivado, p.creado, (SELECT count(*) FROM miembros m WHERE m.proyecto_id=p.id) FROM proyectos p ORDER BY p.archivado, p.nombre COLLATE ES")?
        .query_map([], |r| Ok(json!({"id": r.get::<_, i64>(0)?, "nombre": r.get::<_, String>(1)?, "archivado": r.get::<_, bool>(2)?, "creado": r.get::<_, i64>(3)?, "personas": r.get::<_, i64>(4)?})))?
        .collect::<Result<_, _>>()?;
    Ok(v)
}

pub fn cambiar_proyecto(con: &Connection, id: i64, nombre: &str, archivado: bool) -> Res<()> {
    if con.execute("UPDATE proyectos SET nombre=?, archivado=? WHERE id=?", params![nombre_valido(nombre)?, archivado, id])? == 0 {
        return Err(no_existe("No existe ese proyecto."));
    }
    Ok(())
}
