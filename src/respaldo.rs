//! Copias de seguridad: la base (copia en caliente con la API de SQLite, comprobada antes de darla por buena) y los
//! archivos originales, que se guardan una sola vez aunque haya muchas copias. Y su vuelta atrás: `restaurar`.
use crate::db;
use crate::util::{ahora, al_escribir, espacio_libre, fecha_hora, log, solo_dueno, SIN_SITIO};
use rusqlite::{Connection, OpenFlags, MAIN_DB as Main};
use serde::Serialize;
use std::path::{Path, PathBuf};
use std::sync::{Mutex, MutexGuard};

#[derive(Serialize, Debug)]
pub struct Copia {
    pub nombre: String,
    pub bytes: u64,
    pub fecha: i64,
    /// La hizo RAGIS por su cuenta («ragis-…») o antes de un cambio importante («antes-…»).
    pub clase: &'static str,
}

/// Copias «antes-…» que se conservan (las hace una actualización o una restauración).
const ANTES: usize = 5;

pub fn carpeta(datos: &Path) -> PathBuf {
    datos.join("respaldos")
}

fn originales(dir: &Path) -> PathBuf {
    dir.join("originales")
}

fn sello() -> String {
    fecha_hora(ahora()).replace(['-', ':'], "").replace(' ', "-")
}

/// Una copia cada vez: dos a la vez elegirían el mismo nombre, y la limpieza de restos podría llevarse la que se está haciendo.
fn turno() -> MutexGuard<'static, ()> {
    static UNA: Mutex<()> = Mutex::new(());
    UNA.lock().unwrap_or_else(|x| x.into_inner())
}

fn solo_leer(ruta: &Path) -> rusqlite::Result<Connection> {
    Connection::open_with_flags(ruta, OpenFlags::SQLITE_OPEN_READ_ONLY)
}

fn integra(ruta: &Path) -> Result<(), String> {
    let mal = |que: String| format!("La copia está dañada o no es de RAGIS, y no se puede usar ({}).", que.split('\n').next().unwrap_or("").trim());
    let c = solo_leer(ruta).map_err(|e| mal(e.to_string()))?;
    let ok: String = c.query_row("PRAGMA integrity_check(1)", [], |r| r.get(0)).map_err(|e| mal(e.to_string()))?;
    if ok != "ok" {
        return Err(mal(ok));
    }
    Ok(())
}

/// Antes de escribir `bytes` en `dir`: quedarse sin sitio a mitad da errores que no se entienden, y estorba a todo lo demás.
fn cabe(dir: &Path, bytes: u64) -> Result<(), String> {
    let mb = |b: u64| b.div_ceil(1_000_000);
    match espacio_libre(dir) {
        Some(libre) if libre < bytes + 5_000_000 => Err(format!("No hay sitio para la copia: necesita {} MB y en el disco quedan {}. Libera espacio y vuelve a intentarlo.", mb(bytes), mb(libre))),
        _ => Ok(()),
    }
}

/// Bytes de la base con lo que aún no ha pasado a ella.
pub fn ocupa(base: &Path) -> u64 {
    ["", "-wal"].iter().filter_map(|x| std::fs::metadata(format!("{}{x}", base.display())).ok()).map(|m| m.len()).sum()
}

/// SQLite escribe al lado de la copia sus propios archivos de paso.
fn quitar_provisional(p: &Path) {
    for x in ["", "-journal", "-wal", "-shm"] {
        let _ = std::fs::remove_file(format!("{}{x}", p.display()));
    }
}

fn volcar(de: &Connection, a: &Path) -> Result<(), String> {
    de.backup(Main, a, None::<fn(rusqlite::backup::Progress)>).map_err(|e| match espacio_libre(a.parent().unwrap_or(a)) {
        Some(libre) if libre < 1_000_000 => SIN_SITIO.to_string(),
        _ => format!("No se pudo copiar la base: {e}"),
    })?;
    solo_dueno(a, 0o600);
    Ok(())
}

/// Copia la base a `final_` pasando por un nombre provisional: una copia a medias nunca parece buena.
fn copiar_base(ruta_db: &Path, final_: &Path) -> Result<(), String> {
    cabe(final_.parent().unwrap_or(final_), ocupa(ruta_db))?;
    let parcial = final_.with_extension("sqlite.parcial");
    let r = (|| {
        volcar(&db::abrir(ruta_db).map_err(|e| e.to_string())?, &parcial)?;
        // sin registro WAL: la copia es un solo archivo
        if let Ok(c) = Connection::open(&parcial) {
            let _ = c.query_row("PRAGMA journal_mode=DELETE", [], |r| r.get::<_, String>(0));
        }
        integra(&parcial)?;
        std::fs::rename(&parcial, final_).map_err(|e| e.to_string())
    })();
    if r.is_err() {
        quitar_provisional(&parcial);
    }
    r
}

/// Un archivo copiado con un nombre provisional, y solo para su dueño.
fn copiar_archivo(de: &Path, a: &Path) -> Result<(), String> {
    let tmp = PathBuf::from(format!("{}.parcial", a.display()));
    let r = std::fs::copy(de, &tmp).and_then(|_| {
        solo_dueno(&tmp, 0o600);
        std::fs::rename(&tmp, a)
    });
    r.map_err(|e| {
        let _ = std::fs::remove_file(&tmp);
        al_escribir(&format!("No se pudo copiar {}", de.display()), &e)
    })
}

/// Copia los archivos que falten (sus nombres empiezan por la huella del contenido: el mismo nombre es el mismo archivo).
/// En los discos APFS la copia comparte el espacio con el original hasta que uno cambie.
fn copiar_originales(de: &Path, a: &Path) -> Result<usize, String> {
    let Ok(lista) = std::fs::read_dir(de) else { return Ok(0) };
    std::fs::create_dir_all(a).map_err(|e| al_escribir(&format!("No se pudo crear {}", a.display()), &e))?;
    // hasta los nombres dicen algo: «entrevista-Ana.docx»
    solo_dueno(a, 0o700);
    let mut n = 0;
    for e in lista.flatten() {
        let destino = a.join(e.file_name());
        if !e.path().is_file() || destino.is_file() || e.file_name().to_string_lossy().ends_with(".parcial") {
            continue;
        }
        copiar_archivo(&e.path(), &destino)?;
        n += 1;
    }
    Ok(n)
}

/// Lo que dejó a medias una copia o una importación que se cortó. Lo que aún se está escribiendo es más nuevo.
fn limpiar_restos(dir: &Path, es: impl Fn(&str) -> bool) {
    for e in std::fs::read_dir(dir).into_iter().flatten().flatten() {
        let nombre = e.file_name().to_string_lossy().into_owned();
        let resto = ["", "-journal", "-wal", "-shm"].iter().any(|x| nombre.ends_with(&format!(".parcial{x}")));
        let viejo = || e.metadata().ok().and_then(|m| m.modified().ok()).and_then(|t| t.elapsed().ok()).is_some_and(|d| d.as_secs() > 600);
        if resto && es(&nombre) && viejo() && std::fs::remove_file(e.path()).is_ok() {
            log("AVISO", &format!("Quedó a medias al cortarse RAGIS y se ha borrado: {}", e.path().display()));
        }
    }
}

fn limpiar(datos: &Path) {
    for d in [carpeta(datos), originales(&carpeta(datos)), datos.join("originales")] {
        limpiar_restos(&d, |_| true);
    }
}

pub fn crear(datos: &Path, ruta_db: &Path, retener: usize) -> Result<Copia, String> {
    let _uno = turno();
    let dir = carpeta(datos);
    std::fs::create_dir_all(&dir).map_err(|e| e.to_string())?;
    limpiar(datos);
    // el contador fijo de dos cifras mantiene el orden alfabético igual al cronológico
    let (s, mut n) = (sello(), 1);
    let mut nombre = format!("ragis-{s}-{n:02}.sqlite");
    while dir.join(&nombre).exists() || dir.join(format!("{nombre}.parcial")).exists() {
        n += 1;
        nombre = format!("ragis-{s}-{n:02}.sqlite");
    }
    copiar_base(ruta_db, &dir.join(&nombre))?;
    copiar_originales(&datos.join("originales"), &originales(&dir))?;
    podar(datos, retener);
    let bytes = std::fs::metadata(dir.join(&nombre)).map(|m| m.len()).unwrap_or(0);
    Ok(Copia { nombre, bytes, fecha: ahora(), clase: "ragis" })
}

/// La base tal como está, antes de que una versión nueva del programa la cambie. Si no se puede guardar, no se cambia nada.
pub(crate) fn antes_de_actualizar(ruta_db: &Path, esquema: i64) -> Result<String, String> {
    let dir = carpeta(ruta_db.parent().unwrap_or(Path::new("")));
    let nombre = format!("antes-de-actualizar-{esquema}-a-{}-{}.sqlite", db::VERSION_ESQUEMA, sello());
    std::fs::create_dir_all(&dir)
        .map_err(|e| e.to_string())
        .and_then(|_| copiar_base(ruta_db, &dir.join(&nombre)))
        .map_err(|e| format!("Esta versión cambia la base de datos y antes hay que guardar una copia en {}, pero no se pudo: {e}. No se ha cambiado nada.", dir.display()))?;
    log("INFO", &format!("La base se actualiza del esquema {esquema} al {}. La anterior quedó en respaldos/{nombre}", db::VERSION_ESQUEMA));
    Ok(nombre)
}

/// Repite la copia en otra carpeta (otro disco, una carpeta sincronizada): si este disco falla, la de `datos` también.
/// Lo que RAGIS guarda allí es solo para su dueño. La carpeta la eligió la persona: solo se cierra si no hay nada más en ella.
pub fn repetir_en(datos: &Path, nombre: &str, destino: &Path, retener: usize) -> Result<(), String> {
    if !destino.is_dir() {
        return Err(format!("La carpeta para la segunda copia no está disponible: {}", destino.display()));
    }
    let _uno = turno();
    let suyo = |n: &str| valido(n.split(".parcial").next().unwrap_or(n)) || n == "originales" || n == ".DS_Store";
    if std::fs::read_dir(destino).is_ok_and(|mut l| l.all(|e| e.is_ok_and(|e| suyo(&e.file_name().to_string_lossy())))) {
        solo_dueno(destino, 0o700);
    }
    limpiar_restos(destino, suyo);
    limpiar_restos(&originales(destino), |_| true);
    let de = carpeta(datos).join(nombre);
    let aparte = |e: String| format!("Segunda copia: {e}");
    cabe(destino, ocupa(&de)).and_then(|_| copiar_archivo(&de, &destino.join(nombre))).map_err(aparte)?;
    copiar_originales(&datos.join("originales"), &originales(destino)).map_err(aparte)?;
    for (i, c) in en(destino).into_iter().filter(|c| c.clase == "ragis").enumerate() {
        if i < retener.max(1) {
            solo_dueno(&destino.join(c.nombre), 0o600); // las de versiones anteriores quedaron a la vista
        } else {
            let _ = std::fs::remove_file(destino.join(c.nombre));
        }
    }
    Ok(())
}

fn en(dir: &Path) -> Vec<Copia> {
    let mut v: Vec<Copia> = std::fs::read_dir(dir)
        .into_iter()
        .flatten()
        .flatten()
        .filter_map(|e| {
            let nombre = e.file_name().to_string_lossy().into_owned();
            if !valido(&nombre) {
                return None;
            }
            let m = e.metadata().ok()?;
            let fecha = m.modified().ok()?.duration_since(std::time::UNIX_EPOCH).ok()?.as_secs() as i64;
            let clase = if nombre.starts_with("antes-") { "antes" } else { "ragis" };
            Some(Copia { nombre, bytes: m.len(), fecha, clase })
        })
        .collect();
    v.sort_by(|a, b| b.fecha.cmp(&a.fecha).then(b.nombre.cmp(&a.nombre)));
    v
}

/// Copias disponibles, de la más nueva a la más vieja.
pub fn listar(datos: &Path) -> Vec<Copia> {
    en(&carpeta(datos))
}

/// Solo nombres que crea RAGIS (evita leer otros archivos con «../»).
pub fn valido(nombre: &str) -> bool {
    (nombre.starts_with("ragis-") || nombre.starts_with("antes-")) && nombre.ends_with(".sqlite") && nombre.chars().all(|c| c.is_ascii_alphanumeric() || c == '-' || c == '.')
        && !nombre.contains("..")
}

fn podar(datos: &Path, retener: usize) {
    let dir = carpeta(datos);
    let copias = listar(datos);
    let sobran = |clase: &'static str, n: usize| copias.iter().filter(move |c| c.clase == clase).skip(n.max(1)).map(|c| c.nombre.clone()).collect::<Vec<_>>();
    for nombre in sobran("ragis", retener).into_iter().chain(sobran("antes", ANTES)) {
        for fin in ["", "-shm", "-wal"] {
            let _ = std::fs::remove_file(dir.join(format!("{nombre}{fin}")));
        }
    }
}

/// Quien usa RAGIS ahora sigue entrando igual: la contraseña y las sesiones no se toman de la copia. Con las de entonces, una
/// copia sin contraseña abriría RAGIS a cualquiera, y una con otra dejaría fuera a su dueño.
fn acceso_de_ahora(con: &Connection, ahora: &Path) -> Result<(), String> {
    let r = crate::navegador::claves::preparar(con).and_then(|_| con.execute("ATTACH ? AS ahora", [ahora.to_string_lossy()])).and_then(|_| {
        con.execute_batch(
            "BEGIN IMMEDIATE; DELETE FROM main.acceso; DELETE FROM main.sesiones; DELETE FROM main.navegador_claves;
             INSERT INTO main.acceso(id, hash, creado) SELECT id, hash, creado FROM ahora.acceso;
             INSERT INTO main.sesiones(huella, expira) SELECT huella, expira FROM ahora.sesiones;
             INSERT INTO main.navegador_claves SELECT * FROM ahora.navegador_claves; -- las anuladas no vuelven
             COMMIT; DETACH ahora;",
        )
    });
    r.map_err(|e| format!("No se pudo conservar la contraseña de ahora: {e}"))
}

/// El primer esquema que guarda la contraseña y las sesiones como ahora.
const CON_ACCESO: i64 = 5;

/// Vuelve a una copia: la comprueba, guarda la base actual («antes-de-restaurar-…»), pone la de la copia en su sitio,
/// la lleva al esquema de esta versión y repone los originales que falten. Funciona con el servidor en marcha: `parar` cierra
/// el paso a la base desde que se guarda la actual hasta el final. Lo que se escribiera entre medias no quedaría en ninguna.
pub fn restaurar<C>(datos: &Path, ruta_db: &Path, copia: &Path, parar: impl FnOnce() -> Result<C, String>) -> Result<String, String> {
    if !copia.is_file() {
        return Err(format!("No existe la copia {}.", copia.display()));
    }
    let _uno = turno();
    integra(copia)?;
    let de = solo_leer(copia).map_err(|e| e.to_string())?;
    let esquema: i64 = de.query_row("PRAGMA user_version", [], |r| r.get(0)).map_err(|e| e.to_string())?;
    if de.query_row("SELECT count(*) FROM sqlite_master WHERE name IN ('documentos','pasajes')", [], |r| r.get::<_, i64>(0)).unwrap_or(0) != 2 {
        return Err("Ese archivo no es una copia de RAGIS.".into());
    }
    if esquema > db::VERSION_ESQUEMA {
        return Err(format!("La copia es de una versión más nueva de RAGIS (esquema {esquema}): actualiza el programa antes de restaurarla."));
    }
    let dir = carpeta(datos);
    std::fs::create_dir_all(&dir).map_err(|e| e.to_string())?;
    // primero los originales, que viven junto a la copia (en la carpeta de copias o donde esté el archivo elegido): si no caben, la base sigue igual
    for origen in [copia.parent().map(originales), Some(originales(&dir))].into_iter().flatten() {
        copiar_originales(&origen, &datos.join("originales"))?;
    }
    let antes = format!("antes-de-restaurar-{}.sqlite", sello());
    let _cerrado = parar()?;
    copiar_base(ruta_db, &dir.join(&antes))?;
    // la copia no se toca: se prepara otra con la contraseña de ahora y se vuelca de una vez
    let lista = dir.join(format!("restaurando-{}.sqlite.parcial", crate::util::unico()));
    let r = cabe(&dir, ocupa(copia)).and_then(|_| volcar(&de, &lista)).and_then(|_| {
        if esquema >= CON_ACCESO {
            acceso_de_ahora(&Connection::open(&lista).map_err(|e| e.to_string())?, &dir.join(&antes))?;
        }
        let mut con = Connection::open(ruta_db).map_err(|e| e.to_string())?;
        con.busy_timeout(std::time::Duration::from_secs(20)).map_err(|e| e.to_string())?;
        con.restore(Main, &lista, None::<fn(rusqlite::backup::Progress)>).map_err(|e| format!("No se pudo restaurar: {e}. La base actual no ha cambiado."))
    });
    quitar_provisional(&lista);
    r?;
    db::poner_al_dia(ruta_db)?;
    if esquema < CON_ACCESO {
        acceso_de_ahora(&db::abrir(ruta_db).map_err(|e| e.to_string())?, &dir.join(&antes))?;
    }
    log("INFO", &format!("Copia restaurada: {} (la base anterior quedó en {antes})", copia.display()));
    Ok(antes)
}

/// Copia automática: comprueba cada hora si la última es más vieja que lo indicado en Ajustes.
pub async fn automaticas(app: std::sync::Arc<crate::estado::App>) {
    tokio::time::sleep(std::time::Duration::from_secs(120)).await;
    loop {
        let c = app.cfg();
        let datos = app.datos.clone();
        let _ = tokio::task::spawn_blocking(move || {
            let _uno = turno();
            limpiar(&datos)
        })
        .await;
        if c.respaldo_cada_horas > 0 {
            let ultima = listar(&app.datos).iter().find(|x| x.clase == "ragis").map(|x| x.fecha).unwrap_or(0);
            if ahora() - ultima >= c.respaldo_cada_horas as i64 * 3600 {
                match hacer(&app).await {
                    Ok((c, None)) => log("INFO", &format!("Copia automática: {} ({} KB)", c.nombre, c.bytes / 1024)),
                    Ok((c, Some(e))) => log("AVISO", &format!("Copia automática: {} ({} KB). {e}", c.nombre, c.bytes / 1024)),
                    Err(e) => log("ERROR", &format!("Copia automática fallida: {e}")),
                }
            }
        }
        tokio::time::sleep(std::time::Duration::from_secs(3600)).await;
    }
}

/// Hace una copia y, si hay una segunda carpeta en Ajustes, la repite allí. Devuelve el aviso si eso falla.
pub async fn hacer(app: &std::sync::Arc<crate::estado::App>) -> Result<(Copia, Option<String>), String> {
    let (d, r, cfg) = (app.datos.clone(), app.ruta_db.clone(), app.cfg());
    tokio::task::spawn_blocking(move || {
        let c = crear(&d, &r, cfg.respaldo_retener)?;
        let segunda = cfg.respaldo_carpeta.trim();
        let aviso = if segunda.is_empty() { None } else { repetir_en(&d, &c.nombre, Path::new(segunda), cfg.respaldo_retener).err() };
        Ok((c, aviso))
    })
    .await
    .map_err(|e| e.to_string())?
}

#[cfg(test)]
mod pruebas {
    use super::*;

    fn montar() -> (PathBuf, PathBuf) {
        let dir = std::env::temp_dir().join(format!("rr-resp-{}", crate::util::unico()));
        std::fs::create_dir_all(dir.join("originales")).unwrap();
        let db = dir.join("ragis.sqlite");
        db::preparar(&db).unwrap();
        db::abrir(&db).unwrap().execute("INSERT INTO documentos(titulo,creado,modificado) VALUES ('x',0,0)", []).unwrap();
        (dir, db)
    }

    #[test]
    fn copias_y_poda() {
        let (dir, db) = montar();
        for i in 0..7 {
            std::fs::write(carpeta(&dir).join(format!("antes-prueba-{i}.sqlite")), "x").or_else(|_| { std::fs::create_dir_all(carpeta(&dir))?; std::fs::write(carpeta(&dir).join(format!("antes-prueba-{i}.sqlite")), "x") }).unwrap();
        }
        for _ in 0..4 {
            crear(&dir, &db, 3).unwrap();
        }
        let l = listar(&dir);
        let propias: Vec<&Copia> = l.iter().filter(|c| c.clase == "ragis").collect();
        assert_eq!((propias.len(), l.len() - propias.len()), (3, ANTES));
        assert!(propias[0].nombre > propias[1].nombre && propias[1].nombre > propias[2].nombre);
        assert!(!valido("../ragis.sqlite") && !valido("ragis-..sqlite") && valido("ragis-20261211-101010-01.sqlite"));
        std::fs::remove_dir_all(&dir).unwrap();
    }

    #[test]
    fn ida_y_vuelta() {
        let (dir, db) = montar();
        std::fs::write(dir.join("originales/abc-articulo.pdf"), "contenido").unwrap();
        let c = crear(&dir, &db, 3).unwrap();
        // se pierde todo lo que importa
        let viva = db::abrir(&db).unwrap();
        viva.execute("DELETE FROM documentos", []).unwrap();
        std::fs::remove_file(dir.join("originales/abc-articulo.pdf")).unwrap();
        let antes = restaurar(&dir, &db, &carpeta(&dir).join(&c.nombre), || Ok(())).unwrap();
        // la conexión que ya estaba abierta ve la base restaurada
        assert_eq!(viva.query_row("SELECT titulo FROM documentos", [], |r| r.get::<_, String>(0)).unwrap(), "x");
        assert_eq!(std::fs::read_to_string(dir.join("originales/abc-articulo.pdf")).unwrap(), "contenido");
        assert!(listar(&dir).iter().any(|c| c.nombre == antes));
        // un archivo cualquiera no se restaura
        std::fs::write(dir.join("otro.sqlite"), "no es una base").unwrap();
        assert!(restaurar(&dir, &db, &dir.join("otro.sqlite"), || Ok(())).is_err());
        assert_eq!(viva.query_row("SELECT count(*) FROM documentos", [], |r| r.get::<_, i64>(0)).unwrap(), 1);
        // segunda copia en otra carpeta
        let otra = dir.join("otro-disco");
        std::fs::create_dir_all(&otra).unwrap();
        repetir_en(&dir, &c.nombre, &otra, 3).unwrap();
        assert!(otra.join(&c.nombre).is_file() && otra.join("originales/abc-articulo.pdf").is_file());
        std::fs::remove_dir_all(&dir).unwrap();
    }

    #[cfg(unix)]
    fn modo(p: &Path) -> u32 {
        std::os::unix::fs::PermissionsExt::mode(&std::fs::metadata(p).unwrap().permissions()) & 0o777
    }

    #[cfg(unix)]
    #[test]
    fn la_segunda_copia_solo_la_lee_su_dueno() {
        let (dir, db) = montar();
        std::fs::write(dir.join("originales/abc-entrevista.docx"), "lo que contó").unwrap();
        solo_dueno(&dir.join("originales/abc-entrevista.docx"), 0o644);
        let c = crear(&dir, &db, 3).unwrap();
        let (vacia, con_cosas) = (dir.join("vacia"), dir.join("con-cosas"));
        for d in [&vacia, &con_cosas] {
            std::fs::create_dir_all(d).unwrap();
            solo_dueno(d, 0o755);
        }
        std::fs::write(con_cosas.join("fotos.zip"), "de otro").unwrap();
        // de una versión anterior: a la vista de todos
        std::fs::write(vacia.join("ragis-20250101-000000-01.sqlite"), "x").unwrap();
        solo_dueno(&vacia.join("ragis-20250101-000000-01.sqlite"), 0o644);
        for d in [&vacia, &con_cosas] {
            solo_dueno(&carpeta(&dir).join(&c.nombre), 0o644);
            repetir_en(&dir, &c.nombre, d, 3).unwrap();
            assert_eq!((modo(&d.join(&c.nombre)), modo(&d.join("originales")), modo(&d.join("originales/abc-entrevista.docx"))), (0o600, 0o700, 0o600));
        }
        assert_eq!(modo(&vacia.join("ragis-20250101-000000-01.sqlite")), 0o600);
        // si en la carpeta hay cosas de la persona, sus permisos son asunto suyo
        assert_eq!((modo(&vacia), modo(&con_cosas), modo(&con_cosas.join("fotos.zip"))), (0o700, 0o755, 0o644));
        std::fs::remove_dir_all(&dir).unwrap();
    }

    #[test]
    fn los_restos_de_un_corte_se_van_y_lo_que_se_escribe_no() {
        let (dir, db) = montar();
        let otra = dir.join("otra");
        for d in [carpeta(&dir).join("originales"), otra.join("originales")] {
            std::fs::create_dir_all(d).unwrap();
        }
        let hace = |p: PathBuf, minutos: u64| {
            let f = std::fs::File::create(&p).unwrap();
            f.set_modified(std::time::SystemTime::now() - std::time::Duration::from_secs(minutos * 60)).unwrap();
            p
        };
        let r = "ragis-20250101-000000-01.sqlite.parcial";
        let viejos = [
            hace(carpeta(&dir).join(r), 30), hace(carpeta(&dir).join(format!("{r}-journal")), 30), hace(carpeta(&dir).join("originales/abc-a.pdf.parcial"), 30),
            hace(dir.join("originales/abc-a.pdf.parcial"), 30), hace(otra.join(r), 30), hace(otra.join("originales/abc-a.pdf.parcial"), 30),
        ];
        let quedan = [hace(carpeta(&dir).join("ragis-20250101-000000-02.sqlite.parcial"), 1), hace(dir.join("originales/abc-b.pdf.parcial"), 1), hace(otra.join("pelicula.parcial"), 30)];
        let c = crear(&dir, &db, 3).unwrap();
        repetir_en(&dir, &c.nombre, &otra, 3).unwrap();
        for p in &viejos {
            assert!(!p.exists(), "{}", p.display());
        }
        for p in &quedan {
            assert!(p.exists(), "{}", p.display());
        }
        std::fs::remove_dir_all(&dir).unwrap();
    }

    #[test]
    fn una_copia_danada_se_dice_y_no_cambia_nada() {
        let (dir, db) = montar();
        let c = crear(&dir, &db, 3).unwrap();
        let mut b = std::fs::read(carpeta(&dir).join(&c.nombre)).unwrap();
        let medio = b.len() / 2;
        b[medio..].fill(0x5a);
        std::fs::write(dir.join("rota.sqlite"), b).unwrap();
        let e = restaurar(&dir, &db, &dir.join("rota.sqlite"), || Ok(())).unwrap_err();
        assert!(e.starts_with("La copia está dañada") && !e.contains('\n'), "{e}");
        assert_eq!(db::abrir(&db).unwrap().query_row("SELECT count(*) FROM documentos", [], |r| r.get::<_, i64>(0)).unwrap(), 1);
        assert!(!std::fs::read_dir(carpeta(&dir)).unwrap().flatten().any(|e| e.file_name().to_string_lossy().contains("parcial")));
        std::fs::remove_dir_all(&dir).unwrap();
    }

    #[test]
    fn sin_sitio_no_se_empieza() {
        let e = cabe(&std::env::temp_dir(), u64::MAX / 2).unwrap_err();
        assert!(e.starts_with("No hay sitio para la copia: necesita ") && e.contains(" MB y en el disco quedan "), "{e}");
        assert!(cabe(&std::env::temp_dir(), 0).is_ok());
    }
}
