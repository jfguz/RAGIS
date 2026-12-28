//! Estado compartido de la aplicación: configuración, conexiones a la base, índice de vectores y tareas.
use crate::paso::{Dentro, Paso};
use crate::busqueda::Indice;
use crate::config::{self, Config};
use crate::equipos::{mirada::{self, Mirada}, participantes};
use crate::util::{Fallo, Res};
use crate::{db, ia, tareas};
use axum::http::StatusCode;
use rusqlite::Connection;
use std::collections::HashMap;
use std::ops::{Deref, DerefMut};
use std::path::PathBuf;
use std::sync::{Arc, Mutex, RwLock};
use tokio::sync::Notify;

/// La aplicación, tal como la ve quien la tiene en la mano: todo, o sin lo que dicen los participantes.
pub struct App {
    comun: Arc<Comun>,
    /// Sin los participantes: las únicas tablas suyas en las que escribe (`participantes`). `None`: lo ve todo.
    apartada: Option<Escribe>,
    /// Quien codifica una entrevista a ciegas, cuando escribe o pregunta: no ve lo que otra persona puso en ella, salvo en
    /// las tablas en las que esa ruta escribe (`mirada::escribe_a_ciegas`).
    ciega: Option<(Arc<str>, Escribe)>,
}

/// Unas tablas de las que tienen algo de los participantes.
pub type Escribe = &'static [&'static str];

impl Deref for App {
    type Target = Comun;
    fn deref(&self) -> &Comun {
        &self.comun
    }
}

/// Qué ve una conexión. No se mezclan nunca: cada una se prepara al abrirla y vuelve a su sitio.
#[derive(Clone, Copy, PartialEq, Eq, Hash)]
enum Ojos {
    Todo,
    /// Una lectura en un servidor de equipos (`equipos::mirada`): con o sin los participantes.
    Mirada(bool),
    Apartada(Escribe),
    Ciega(Escribe),
}

/// Lo que comparten todas las peticiones de un proyecto.
pub struct Comun {
    pub raiz: PathBuf,
    pub datos: PathBuf,
    pub ruta_db: PathBuf,
    config: RwLock<Config>,
    conexiones: Mutex<HashMap<Ojos, Vec<Connection>>>,
    pub indice: RwLock<Option<Arc<Indice>>>,
    pub tareas: tareas::Tareas,
    pub hay_vectores_pendientes: Notify,
    pub estado_vectores: Mutex<String>,
    pub http: reqwest::Client,
    pub fuentes: crate::literatura::http::Fuentes,
    /// La declaración del proyecto, a mano: se mira antes de cada petición a un modelo.
    pub proyecto: RwLock<crate::proyecto::Proyecto>,
    /// Cerrado mientras se recupera una copia.
    pub paso: Arc<Paso>,
    pub libro: ia::registro::Libro,
    /// Último sondeo de las bases externas (hora, resultados), para Salud.
    pub sondeo: Mutex<Option<(i64, Vec<crate::literatura::sondeo::Sondeo>)>>,
    /// ¿Hay un sondeo en marcha? (para no lanzar dos)
    pub sondeando: std::sync::atomic::AtomicBool,
    /// Lo que está escribiendo cada persona (0 en el modo personal).
    escribir: Mutex<HashMap<i64, Arc<crate::manuscrito::escribir::Taller>>>,
    /// Matrices que se están rellenando (para no lanzar dos veces la misma).
    pub rellenando: Mutex<std::collections::HashSet<i64>>,
    /// Intentos fallidos con la contraseña: (fallos, hasta cuándo está bloqueado).
    pub intentos: tokio::sync::Mutex<(u32, i64)>,
    /// Los de quien está dentro y quiere cambiarla: aparte, para que un ataque desde fuera no se lo impida.
    pub intentos_dentro: tokio::sync::Mutex<(u32, i64)>,
    /// ¿Hay contraseña puesta? Se recuerda para no consultar la base en cada petición.
    pub protegido: std::sync::atomic::AtomicBool,
    /// Es un proyecto de un servidor de equipos: cada petición tiene que venir con la persona que la hace.
    pub equipo: bool,
    /// Solo para pruebas: permite descargar PDF desde 127.0.0.1.
    pub descargas_locales: bool,
}

impl App {
    pub fn nueva(raiz: PathBuf) -> Result<Arc<App>, String> {
        Self::con_modo(raiz, false)
    }

    /// Un proyecto de un servidor de equipos.
    pub fn en_equipo(raiz: PathBuf) -> Result<Arc<App>, String> {
        Self::con_modo(raiz, true)
    }

    fn con_modo(raiz: PathBuf, equipo: bool) -> Result<Arc<App>, String> {
        let datos = raiz.join("datos");
        for d in [datos.clone(), datos.join("originales"), datos.join("previas"), datos.join("respaldos"), raiz.join("registro")] {
            std::fs::create_dir_all(&d).map_err(|e| format!("No se pudo crear {}: {e}", d.display()))?;
        }
        // antes de tocar la base: con los ajustes dañados no se arranca
        let cfg = config::leer(&datos)?;
        // aquí están las entrevistas y los datos del estudio: en un equipo compartido, solo para su dueño
        crate::util::solo_dueno(&datos, 0o700);
        let ruta_db = datos.join("ragis.sqlite");
        db::preparar(&ruta_db).map_err(|e| format!("No se pudo preparar la base {}: {e}", ruta_db.display()))?;
        crate::util::solo_dueno(&ruta_db, 0o600);
        crate::vectores::recordar_en(datos.join("modelo-vectores.json"));
        crate::asistente::destino::recordar_en(datos.join("asistente.vec"));
        let protegido = db::abrir(&ruta_db).and_then(|c| crate::auth::hay_clave(&c)).map_err(|e| e.to_string())?;
        let http = reqwest::Client::builder()
            .user_agent(concat!("RAGIS-Rust/", env!("CARGO_PKG_VERSION")))
            .connect_timeout(std::time::Duration::from_secs(10))
            // solo habla con el modelo: si su dirección mandara a otra, los textos y la clave irían a donde nadie aceptó
            .redirect(reqwest::redirect::Policy::none())
            .build()
            .map_err(|e| e.to_string())?;
        let cache = crate::literatura::cache::Cache::abrir(&db::ruta_indice(&ruta_db)).map_err(|e| format!("No se pudo abrir la caché de fuentes: {e}"))?;
        // RAGIS_RITMO=0 quita las esperas entre peticiones (solo para pruebas)
        let ritmo = std::env::var("RAGIS_RITMO").ok().and_then(|v| v.parse().ok()).unwrap_or(1.0);
        let fuentes = crate::literatura::http::Fuentes::nuevo(crate::literatura::http::Urls::desde_entorno(), cache, ritmo)?;
        fuentes.fijar_sin_red(cfg.modo_sin_red);
        fuentes.cache.limpiar(crate::util::ahora(), 30 * 86_400, crate::literatura::cache::MAX_BYTES);
        let proyecto = db::abrir(&ruta_db).and_then(|c| crate::proyecto::leer(&c)).map_err(|e| e.to_string())?;
        let paso = Arc::new(Paso::default());
        let libro = ia::registro::Libro::abrir(ruta_db.clone(), paso.clone());
        let tareas = tareas::Tareas::con_apunte(datos.join("tareas-en-marcha.json"));
        let comun = Comun {
            raiz,
            datos,
            ruta_db,
            proyecto: RwLock::new(proyecto),
            paso,
            libro,
            config: RwLock::new(cfg),
            conexiones: Mutex::default(),
            indice: RwLock::new(None),
            tareas,
            hay_vectores_pendientes: Notify::new(),
            estado_vectores: Mutex::new("iniciando".into()),
            http,
            fuentes,
            sondeo: Mutex::new(None),
            sondeando: std::sync::atomic::AtomicBool::new(false),
            escribir: Default::default(),
            equipo,
            rellenando: Mutex::default(),
            intentos: Default::default(),
            intentos_dentro: Default::default(),
            protegido: std::sync::atomic::AtomicBool::new(protegido),
            descargas_locales: std::env::var("RAGIS_DESCARGAS_LOCALES").map(|v| v == "1").unwrap_or(false),
        };
        Ok(Arc::new(App { comun: Arc::new(comun), apartada: None, ciega: None }))
    }

    /// La misma aplicación para quien no puede leer lo de los participantes: ni lo ve ni lo cambia, tampoco en lo que deje
    /// trabajando después. Solo escribe en las tablas `escribe`.
    pub fn sin_participantes(&self, escribe: Escribe) -> Arc<App> {
        Arc::new(App { comun: self.comun.clone(), apartada: Some(escribe), ciega: None })
    }

    /// La misma aplicación para quien codifica a ciegas, también en lo que deje trabajando después.
    pub fn a_ciegas(&self, nombre: &str, escribe: Escribe) -> Arc<App> {
        Arc::new(App { comun: self.comun.clone(), apartada: None, ciega: Some((nombre.into(), escribe)) })
    }

    pub fn cfg(&self) -> Config {
        self.config.read().map(|c| c.clone()).unwrap_or_default()
    }

    pub fn guardar_cfg(&self, nueva: Config) -> Res<()> {
        config::guardar(&self.datos, &nueva)?;
        self.fuentes.fijar_sin_red(nueva.modo_sin_red);
        if let Ok(mut c) = self.config.write() {
            *c = nueva;
        }
        Ok(())
    }

    /// Claves y correo del usuario para las bases de literatura.
    pub fn cred(&self) -> crate::literatura::Cred {
        let c = self.cfg();
        crate::literatura::Cred { openalex_clave: c.openalex_clave, ncbi_clave: c.ncbi_clave, scopus_clave: c.scopus_clave, scopus_institucion: c.scopus_institucion_clave, wos_clave: c.wos_clave, correo: c.correo_contacto }
    }

    /// El modelo que responde, para `tarea`: con lo que permite el proyecto y anotando cada llamada.
    pub fn ia(&self, tarea: &str) -> ia::Ia {
        debug_assert!(tarea.is_empty() || crate::usos::TAREAS.iter().any(|x| x.0 == tarea), "tarea sin nombre en inglés: {tarea}");
        self.ia_con(&self.cfg(), tarea)
    }

    pub fn ia_con(&self, c: &Config, tarea: &str) -> ia::Ia {
        let (destino, modelo) = c.destino();
        let p = self.proyecto.read().map(|p| p.clone()).unwrap_or_default();
        ia::Ia::nuevo(self.http.clone(), &c.ollama, &c.modelo_chat, &c.modelo_vectores)
            .con_destino(destino, &modelo)
            .con_permiso(|d| crate::proyecto::veto(&p, c, d))
            .anotando(self.libro.clone(), tarea)
            .sin_textos(!p.guarda_textos())
    }

    /// La mesa de «Mientras escribes» de una persona: la de otra ni se para ni se ve.
    pub fn taller(&self, persona: i64) -> Arc<crate::manuscrito::escribir::Taller> {
        self.escribir.lock().unwrap_or_else(|x| x.into_inner()).entry(persona).or_default().clone()
    }

    /// Conexión prestada: vuelve a la reserva al soltarla (hasta 8 abiertas).
    pub fn conexion(&self) -> rusqlite::Result<Prestada<'_>> {
        let Some((nombre, escribe)) = &self.ciega else { return self.prestar(self.apartada.map_or(Ojos::Todo, Ojos::Apartada)) };
        let c = self.prestar(Ojos::Ciega(escribe))?;
        mirada::poner(&c, nombre)?;
        Ok(c)
    }

    fn prestar(&self, ojos: Ojos) -> rusqlite::Result<Prestada<'_>> {
        let dentro = self.comun.paso.entrar()?;
        let hay = self.conexiones.lock().ok().and_then(|mut m| m.get_mut(&ojos)?.pop());
        let con = match hay {
            Some(c) => c,
            None => {
                let c = db::abrir(&self.ruta_db)?;
                match ojos {
                    Ojos::Todo => {}
                    Ojos::Mirada(datos) => mirada::preparar(&c, datos)?,
                    Ojos::Apartada(escribe) => participantes::apartar(&c, escribe)?,
                    Ojos::Ciega(escribe) => mirada::preparar_a_ciegas(&c, escribe)?,
                }
                c
            }
        };
        Ok(Prestada { reserva: &self.comun.conexiones, ojos, con: Some(con), _dentro: dentro })
    }

    /// Ejecuta trabajo de SQLite fuera de los hilos asíncronos.
    pub async fn bd<T: Send + 'static>(self: &Arc<Self>, f: impl FnOnce(&mut Connection) -> Res<T> + Send + 'static) -> Res<T> {
        let app = self.clone();
        let lee = mirada::actual().map(|m| Mirada { datos: m.datos && app.apartada.is_none(), ..m });
        tokio::task::spawn_blocking(move || {
            let mut c = match &lee {
                None => app.conexion()?,
                Some(m) => {
                    let c = app.prestar(Ojos::Mirada(m.datos))?;
                    mirada::poner(&c, &m.nombre)?;
                    c
                }
            };
            // otro hilo no hereda de quién es la petición: se le dice
            let quien = lee.or_else(|| app.apartada.map(|_| Mirada { nombre: "".into(), datos: false }));
            let r = mirada::dentro(quien, || f(&mut c));
            r.map_err(|e| {
                if e.1.contains(participantes::SOLO_DATOS) {
                    Fallo(StatusCode::FORBIDDEN, participantes::SOLO_DATOS.into())
                } else if e.1.contains(mirada::A_CIEGAS) || app.ciega.is_some() && e.1.contains("because it is a view") {
                    Fallo(StatusCode::FORBIDDEN, mirada::A_CIEGAS.into())
                } else {
                    e
                }
            })
        })
        .await
        .map_err(|e| Fallo(StatusCode::INTERNAL_SERVER_ERROR, format!("Tarea interna interrumpida: {e}")))?
    }

    pub fn invalidar_indice(&self) {
        if let Ok(mut i) = self.indice.write() {
            *i = None;
        }
    }

    pub fn fijar_estado_vectores(&self, s: impl Into<String>) {
        if let Ok(mut x) = self.estado_vectores.lock() {
            *x = s.into();
        }
    }
}

pub struct Prestada<'a> {
    reserva: &'a Mutex<HashMap<Ojos, Vec<Connection>>>,
    ojos: Ojos,
    con: Option<Connection>,
    /// Va la última: se sale cuando la conexión ya volvió a la reserva.
    _dentro: Dentro<'a>,
}

impl Deref for Prestada<'_> {
    type Target = Connection;
    fn deref(&self) -> &Connection {
        self.con.as_ref().expect("conexión")
    }
}

impl DerefMut for Prestada<'_> {
    fn deref_mut(&mut self) -> &mut Connection {
        self.con.as_mut().expect("conexión")
    }
}

impl Drop for Prestada<'_> {
    fn drop(&mut self) {
        if let (Some(c), Ok(mut m)) = (self.con.take(), self.reserva.lock()) {
            let v = m.entry(self.ojos).or_default();
            // una conexión que quedó dentro de una transacción no se reutiliza
            if c.is_autocommit() && v.len() < 8 {
                v.push(c);
            }
        }
    }
}

/// Lo que trabaja solo mientras RAGIS está abierto: vectores, copias, relecturas y limpieza de la caché.
pub fn en_segundo_plano(app: &Arc<App>) -> Vec<tokio::task::JoinHandle<()>> {
    let limpiar = app.clone();
    crate::entrevistas::grabacion::limpiar(&app.datos);
    vec![
        tokio::spawn(crate::busqueda::trabajador_vectores(app.clone())),
        tokio::spawn(crate::respaldo::automaticas(app.clone())),
        tokio::spawn(crate::importar::releer_antiguos(app.clone())),
        // la caché de las bases externas se limpia cada 24 h (lo caducado y, si pasa de 200 MB, lo más viejo)
        tokio::spawn(async move {
            loop {
                tokio::time::sleep(std::time::Duration::from_secs(86_400)).await;
                let n = limpiar.fuentes.cache.limpiar(crate::util::ahora(), 30 * 86_400, crate::literatura::cache::MAX_BYTES);
                crate::util::log("INFO", &format!("Caché de fuentes externas limpiada ({n} respuestas borradas)"));
            }
        }),
    ]
}
