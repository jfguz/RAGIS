//! `rust-ragis equipos …`: activar el modo de equipos, arrancar el servidor, invitar y traer una biblioteca personal.
use super::{personas, servidor, tls, Equipos};
use crate::auditoria;
use crate::util::log;
use serde_json::json;
use std::future::Future;
use std::path::{Path, PathBuf};
use std::sync::Arc;

mod preparar;

const AYUDA: &str = "Uso:\n  \
    rust-ragis equipos activar <correo> \"<nombre>\"            prepara el servidor y da de alta a quien lo administra\n  \
    rust-ragis equipos servir                                 arranca el servidor (equipos/servidor.json dice dónde escucha)\n  \
    rust-ragis equipos invitar <correo>                       otra invitación para poner la contraseña\n  \
    rust-ragis equipos traer <carpeta> \"<proyecto>\" <correo>  copia una biblioteca personal a un proyecto nuevo\n  \
    rust-ragis equipos comprobar                              cifrado, permisos de archivos y registro\n  \
    rust-ragis equipos configurar [opciones]                  puerto, nombre, certificado y copias (--ayuda las enumera)\n  \
    rust-ragis equipos copiar                                 una copia de la base de personas y de cada proyecto\n\n\
    Todo queda en <carpeta de RAGIS>/equipos. Guía: docs/EQUIPOS.md";

pub async fn ejecutar(raiz: &Path, args: &[String], parar: impl Future<Output = ()> + Send + 'static) -> i32 {
    let a: Vec<&str> = args.iter().map(String::as_str).collect();
    let r = match a.as_slice() {
        ["activar", correo, nombre] => activar(raiz, correo, nombre),
        ["invitar", correo] => Equipos::abrir(raiz).and_then(|e| invitar(&e, correo)),
        ["traer", carpeta, nombre, correo] => traer(raiz, Path::new(carpeta), nombre, correo),
        ["comprobar"] => Equipos::abrir(raiz).map(|e| {
            let v = comprobar(&e);
            v.iter().for_each(|(n, estado, d)| println!("{} {}: {}", if *estado == "ok" { "✓" } else { "!" }, preparar::en_su_idioma(&e, n), preparar::en_su_idioma(&e, d)));
        }),
        ["servir"] => servir(raiz, parar).await,
        ["configurar", "--ayuda"] => {
            println!("{}", preparar::AYUDA);
            Ok(())
        }
        ["configurar", ..] => preparar::configurar(raiz, &args[1..]).map(|t| print!("{t}")),
        ["copiar"] => preparar::copiar(raiz).map(|t| print!("{t}")),
        _ => {
            println!("{AYUDA}");
            return if a.is_empty() { 0 } else { 2 };
        }
    };
    match r {
        Ok(()) => 0,
        Err(e) => {
            eprintln!("{e}");
            1
        }
    }
}

/// La dirección para poner la contraseña. El código va detrás de «#»: el navegador no lo manda en la dirección.
fn enlace(e: &Equipos, codigo: &str) -> String {
    let (esquema, puerto) = if e.ajustes.con_tls() || !e.ajustes.nombres.is_empty() { ("https", 443) } else { ("http", 0) };
    let nombre = e.ajustes.nombres.first().cloned().unwrap_or_else(|| "127.0.0.1".into());
    let p = if e.ajustes.puerto == puerto || (!e.ajustes.nombres.is_empty() && !e.ajustes.con_tls()) { String::new() } else { format!(":{}", e.ajustes.puerto) };
    format!("{esquema}://{nombre}{p}/#invitacion/{codigo}")
}

/// La misma, por este equipo, mientras el proxy que va delante no esté listo. Vacía si no hace falta.
fn por_aqui(e: &Equipos, codigo: &str) -> String {
    if e.ajustes.con_tls() || e.ajustes.nombres.is_empty() {
        return String::new();
    }
    format!("   O, mientras no esté el proxy, desde este mismo equipo:\n   http://127.0.0.1:{}/#invitacion/{codigo}\n", e.ajustes.puerto)
}

fn activar(raiz: &Path, correo: &str, nombre: &str) -> Result<(), String> {
    let e = Equipos::crear(raiz)?;
    let mut con = e.conexion().map_err(|x| x.to_string())?;
    if con.query_row("SELECT EXISTS(SELECT 1 FROM personas WHERE admin=1)", [], |r| r.get(0)).map_err(|x| x.to_string())? {
        return Err("El modo de equipos ya está activado. Para otra invitación: rust-ragis equipos invitar <correo>".into());
    }
    let id = personas::crear(&con, nombre, correo, true).map_err(|x| x.1)?;
    let codigo = personas::invitar(&con, id).map_err(|x| x.1)?;
    auditoria::anotar(&mut con, "", "Activar el modo de equipos", "", &json!({"administra": nombre}).to_string()).map_err(|x| x.to_string())?;
    println!("Listo. Carpeta: {}\n\n1. Mira {} (con qué nombre se entra, puerto y certificado).\n2. Arranca: rust-ragis equipos servir\n3. Pon tu contraseña aquí (vale 7 días y una sola vez):\n\n   {}\n{}", e.carpeta.display(), e.carpeta.join("servidor.json").display(), enlace(&e, &codigo), por_aqui(&e, &codigo));
    Ok(())
}

fn invitar(e: &Equipos, correo: &str) -> Result<(), String> {
    let mut con = e.conexion().map_err(|x| x.to_string())?;
    let id: i64 = con.query_row("SELECT id FROM personas WHERE correo=? AND activa=1", [correo.trim().to_lowercase()], |r| r.get(0)).map_err(|_| "Nadie está dado de alta con ese correo.".to_string())?;
    let codigo = personas::invitar(&con, id).map_err(|x| x.1)?;
    auditoria::anotar(&mut con, "", "Crear otra invitación para una persona", &format!("persona {id}"), "").map_err(|x| x.to_string())?;
    println!("Vale 7 días y una sola vez:\n\n   {}\n{}", enlace(e, &codigo), por_aqui(e, &codigo));
    Ok(())
}

async fn servir(raiz: &Path, parar: impl Future<Output = ()> + Send + 'static) -> Result<(), String> {
    let e = Arc::new(Equipos::abrir(raiz)?);
    std::fs::create_dir_all(e.carpeta.join("registro")).map_err(|x| x.to_string())?;
    crate::util::iniciar_registro(e.carpeta.join("registro").join("equipos.log"));
    let direccion = e.ajustes.direccion()?;
    let cifrado = if e.ajustes.con_tls() { Some(tls::configurar(Path::new(&e.ajustes.certificado), Path::new(&e.ajustes.llave))?) } else { None };
    let ids = e.bd(|c| super::activos(c)).await.map_err(|x| x.1)?;
    for id in ids {
        // un proyecto dañado no deja fuera a los demás
        if let Err(x) = e.abrir_proyecto(id) {
            log("ERROR", &format!("No se pudo abrir el proyecto {id}: {x}"));
        }
    }
    let copias = e.clone();
    tokio::spawn(async move {
        loop {
            let c = copias.clone();
            if let Ok(Err(x)) = tokio::task::spawn_blocking(move || if c.toca_copia() { c.respaldar().and_then(|r| preparar::repetir(&c, &r)) } else { Ok(()) }).await {
                log("ERROR", &format!("Copia de la base de personas fallida: {x}"));
            }
            tokio::time::sleep(std::time::Duration::from_secs(3600)).await;
        }
    });
    let escucha = tokio::net::TcpListener::bind(&direccion).await.map_err(|x| format!("No se pudo abrir {direccion}: {x}"))?;
    log("INFO", &format!("RAGIS {} · equipos en {}://{direccion}", crate::VERSION, if cifrado.is_some() { "https" } else { "http" }));
    let r = servidor::router(e).into_make_service_with_connect_info::<super::freno::DeDonde>();
    let fin = match cifrado {
        Some(c) => axum::serve(tls::ConTls::nuevo(escucha, c).map_err(|x| x.to_string())?, r).with_graceful_shutdown(parar).await,
        None => axum::serve(escucha, r).with_graceful_shutdown(parar).await,
    };
    log("INFO", "Servidor de equipos detenido");
    fin.map_err(|x| x.to_string())
}

/// Copia una biblioteca personal (o la de otro servidor) a un proyecto nuevo. La original no se toca.
pub fn traer(raiz: &Path, origen: &Path, nombre: &str, correo: &str) -> Result<(), String> {
    let e = Equipos::abrir(raiz)?;
    let origen = [origen.join("datos"), origen.to_path_buf()].into_iter().find(|p| p.join("ragis.sqlite").is_file()).ok_or("En esa carpeta no hay una biblioteca de RAGIS (falta datos/ragis.sqlite).")?;
    let mut con = e.conexion().map_err(|x| x.to_string())?;
    let direccion: i64 = con.query_row("SELECT id FROM personas WHERE correo=? AND activa=1", [correo.trim().to_lowercase()], |r| r.get(0)).map_err(|_| "Nadie está dado de alta con ese correo.".to_string())?;
    let tx = con.transaction().map_err(|x| x.to_string())?;
    let id = super::crear_proyecto(&tx, nombre).map_err(|x| x.1)?;
    super::poner_miembro(&tx, id, direccion, "direccion", None, None).map_err(|x| x.1)?;
    let destino = e.raiz_de(id).join("datos");
    std::fs::create_dir_all(&destino).map_err(|x| x.to_string())?;
    super::solo_dueno(&e.raiz_de(id), 0o700);
    let sin_original = copiar(&origen, &destino, e.ajustes.crear_segunda_copia(&format!("proyecto-{id}")))?;
    // lo que ya se decidió es de quien trae la biblioteca
    let suyo = |x: rusqlite::Error| x.to_string();
    let quien: String = tx.query_row("SELECT nombre FROM personas WHERE id=?", [direccion], |r| r.get(0)).map_err(suyo)?;
    super::ciegas::firmar_todo(&crate::db::abrir(&destino.join("ragis.sqlite")).map_err(suyo)?, &quien).map_err(suyo)?;
    tx.commit().map_err(|x| x.to_string())?;
    auditoria::anotar(&mut con, "", "Traer una biblioteca a un proyecto nuevo", &format!("proyecto {id}"), &json!({"nombre": nombre}).to_string()).map_err(|x| x.to_string())?;
    if sin_original > 0 {
        println!("{sin_original} documentos tenían su archivo original en otra carpeta: aquí queda su texto. Puedes volver a unir cada PDF desde su ficha.");
    }
    println!("Proyecto {id} creado: «{nombre}». Si el servidor está en marcha, reinícialo para abrirlo.");
    Ok(())
}

fn copiar_carpeta(de: &Path, a: &Path) -> std::io::Result<()> {
    let Ok(lista) = std::fs::read_dir(de) else { return Ok(()) };
    std::fs::create_dir_all(a)?;
    for f in lista.flatten() {
        let tipo = f.file_type()?;
        // un enlace simbólico podría sacar de la carpeta: no se sigue
        if tipo.is_dir() {
            copiar_carpeta(&f.path(), &a.join(f.file_name()))?;
        } else if tipo.is_file() {
            std::fs::copy(f.path(), a.join(f.file_name()))?;
        }
    }
    Ok(())
}

/// Devuelve cuántos documentos se quedan sin su archivo original.
fn copiar(origen: &Path, destino: &Path, copias: String) -> Result<usize, String> {
    let error = |x: &dyn std::fmt::Display| format!("No se pudo copiar la biblioteca: {x}");
    // antes de copiar nada: con los ajustes dañados se perdería, por ejemplo, el modo sin red
    let c = crate::config::leer_o_nada(origen)?;
    // el índice va también: sin él habría que volver a leer toda la biblioteca con el modelo
    for base in ["ragis.sqlite", "indice.sqlite"].into_iter().filter(|b| origen.join(b).is_file()) {
        let de = rusqlite::Connection::open_with_flags(origen.join(base), rusqlite::OpenFlags::SQLITE_OPEN_READ_ONLY).map_err(|x| error(&x))?;
        let mut a = rusqlite::Connection::open(destino.join(base)).map_err(|x| error(&x))?;
        rusqlite::backup::Backup::new(&de, &mut a).and_then(|b| b.run_to_completion(500, std::time::Duration::from_millis(5), None)).map_err(|x| error(&x))?;
    }
    for sub in ["originales", "manuscritos", "estilos"] {
        copiar_carpeta(&origen.join(sub), &destino.join(sub)).map_err(|x| error(&x))?;
    }
    if origen.join("modelo-vectores.json").is_file() {
        std::fs::copy(origen.join("modelo-vectores.json"), destino.join("modelo-vectores.json")).map_err(|x| error(&x))?;
    }
    crate::db::preparar(&destino.join("ragis.sqlite")).map_err(|x| error(&x))?;
    let con = crate::db::abrir(&destino.join("ragis.sqlite")).map_err(|x| error(&x))?;
    // los que estén fuera de la carpeta de datos se quedan sin original: aquí no se llega a ellos
    let docs: Vec<(i64, String)> = con.prepare("SELECT id, original(archivo) FROM documentos WHERE archivo<>''").and_then(|mut s| s.query_map([], |r| Ok((r.get(0)?, r.get(1)?)))?.collect()).map_err(|x| error(&x))?;
    let mut sin_original = 0;
    for (id, ruta) in docs {
        let nueva = PathBuf::from(&ruta).file_name().map(|n| destino.join("originales").join(n)).filter(|p| p.is_file());
        sin_original += nueva.is_none() as usize;
        con.execute("UPDATE documentos SET archivo=? WHERE id=?", rusqlite::params![nueva.map(|p| crate::db::apuntar(&con, &p.to_string_lossy())).unwrap_or_default(), id]).map_err(|x| error(&x))?;
    }
    // los ajustes, sin claves ni carpetas de la otra instalación
    let limpia = crate::config::Config { openalex_clave: String::new(), ncbi_clave: String::new(), scopus_clave: String::new(), scopus_institucion_clave: String::new(), wos_clave: String::new(), zotero_clave: String::new(), respaldo_carpeta: copias, obsidian_carpeta: String::new(), hosts_extra: vec![], ia_proveedor: "ollama".into(), ia_claves: Default::default(), ia_direcciones: Default::default(), ia_aceptados: Default::default(), ..c };
    crate::config::guardar(destino, &limpia).map_err(|x| error(&x))?;
    Ok(sin_original)
}

/// Lo que conviene mirar antes de invitar a nadie: (nombre, «ok» o «aviso», qué pasa).
pub fn comprobar(e: &Equipos) -> Vec<(&'static str, &'static str, String)> {
    let mut v = vec![];
    let mut punto = |n, bien: bool, si: String, no: String| v.push(if bien { (n, "ok", si) } else { (n, "aviso", no) });
    let fuera = !e.ajustes.nombres.is_empty();
    punto("Conexión", e.ajustes.con_tls() || !fuera, if e.ajustes.con_tls() { "Cifrada con tu certificado.".into() } else { "Solo se entra desde este equipo.".into() }, "Se entra desde fuera por otro programa: comprueba que ese programa solo acepta HTTPS.".into());
    punto("Contraseñas equivocadas", e.ajustes.con_tls() || !fuera || !e.ajustes.proxy.trim().is_empty(), "Se cuentan por correo y por dirección.".into(), "Todas las personas llegan con la dirección del programa que va delante, así que quien falle cinco veces con un correo lo cierra diez minutos para todas. Escribe la dirección de ese programa en «proxy», en servidor.json.".into());
    match crate::disco::cifrado(&e.carpeta) {
        Some(bien) => punto("Disco", bien, "El disco donde está esta carpeta está cifrado.".into(), "El disco donde está esta carpeta no está cifrado: quien se lo lleve podría leerlo todo.".into()),
        None => punto("Disco", false, String::new(), "No se pudo saber si el disco está cifrado. Compruébalo antes de guardar datos de personas.".into()),
    }
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        let abierta = std::fs::metadata(&e.carpeta).map(|m| m.permissions().mode() & 0o077 != 0).unwrap_or(true);
        punto("Archivos", !abierta, "Solo los lee la cuenta que arranca RAGIS.".into(), format!("Otras cuentas de este equipo pueden leer {}. Ciérralo con: chmod 700", e.carpeta.display()));
    }
    let cadena = e.conexion().and_then(|c| { let r = auditoria::comprobar(&c); e.devolver(c); r });
    match cadena {
        Ok(a) => punto("Registro", a.rota_en.is_none(), format!("{} anotaciones, sin cambios.", a.total), format!("Alguien cambió el registro: deja de cuadrar en la anotación {}.", a.rota_en.unwrap_or(0))),
        Err(x) => punto("Registro", false, String::new(), x.to_string()),
    }
    v
}
