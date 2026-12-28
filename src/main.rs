//! RAGIS en Rust · servidor web en 127.0.0.1:19991. Todo queda en la carpeta del programa:
//! `datos/` (base, originales, copias, configuración) y `registro/` (registro de actividad).
use rust_ragis::{equipos, estado::App, mcp, ordenes, ordenes::instalacion, util, web, VERSION};
use std::path::{Path, PathBuf};

fn carpeta_programa() -> PathBuf {
    if let Ok(d) = std::env::var("RAGIS_RAIZ") {
        return PathBuf::from(d);
    }
    // el binario vive en <raíz>/bin/rust-ragis o en <raíz>/target/release/rust-ragis
    let exe = std::env::current_exe().unwrap_or_default();
    exe.ancestors()
        .find(|p| p.join("Cargo.toml").is_file() || p.join("instalar.sh").is_file())
        .map(Path::to_path_buf)
        .unwrap_or_else(|| std::env::current_dir().unwrap_or_default())
}

async fn senal_de_parada() {
    let ctrl_c = tokio::signal::ctrl_c();
    #[cfg(unix)]
    {
        let mut term = tokio::signal::unix::signal(tokio::signal::unix::SignalKind::terminate()).expect("señal TERM");
        tokio::select! { _ = ctrl_c => {}, _ = term.recv() => {} }
    }
    #[cfg(not(unix))]
    let _ = ctrl_c.await;
}

/// «rust-ragis voz | head -1»: cuando quien lee cierra, se acaba sin más, como cualquier orden de consola. Rust daría un error largo.
/// El servidor y el de MCP no: para ellos una conexión cerrada no es motivo para acabar.
fn callar_si_nadie_lee() {
    #[cfg(unix)]
    if std::env::args().nth(1).is_some_and(|x| ["--help", "-h", "help", "--version", "-V", "version", "fuentes", "restaurar", "idioma", "configurar", "copiar", "componentes", "voz"].contains(&x.as_str())) {
        // SAFETY: se llama al empezar, y SIG_DFL es el tratamiento que da el sistema
        unsafe { libc::signal(libc::SIGPIPE, libc::SIG_DFL) };
    }
}

#[tokio::main]
async fn main() {
    rust_ragis::pdf::leer_si_es_lo_que_se_pide();
    callar_si_nadie_lee();
    // uno para todo el programa, también con varios proyectos
    rust_ragis::entrevistas::voz::bajar::guardar_en(carpeta_programa().join("datos").join("modelos-voz"));
    match std::env::args().nth(1).as_deref() {
        Some("--version" | "-V" | "version") => {
            println!("rust-ragis {VERSION}");
            return;
        }
        Some("--help" | "-h" | "help") => {
            println!(
                "rust-ragis {VERSION} · biblioteca de investigación local\n\n\
                 Uso:\n  rust-ragis                 servidor web en http://127.0.0.1:19991 (RAGIS_PUERTO cambia el puerto)\n  \
                 rust-ragis mcp             servidor MCP por stdio para Claude Code o Claude Desktop\n  \
                 rust-ragis fuentes         comprueba las bases de literatura (OpenAlex, Crossref, PubMed…) y doi.org; código 0 si todas responden\n  \
                 rust-ragis vincular <carpeta>   une los PDF de una carpeta con los documentos que ya están (recupera páginas y originales)\n  \
                 rust-ragis restaurar [copia]    vuelve a una copia de seguridad; sin nombre, las enumera\n  \
                 rust-ragis copiar          hace ahora una copia de seguridad y dice dónde quedó\n  \
                 rust-ragis idioma es|en    idioma de la interfaz · language of the interface (también en Ajustes)\n  \
                 rust-ragis configurar [opciones]   puerto, copias, modelos y sin internet (--ayuda las enumera; con RAGIS parado)\n  \
                 rust-ragis componentes     dice si PDFium y el OCR se pueden usar\n  \
                 rust-ragis voz             el modelo que pasa a texto la voz de una entrevista: cuál hay, bajarlo, probarlo\n  \
                 rust-ragis equipos         un servidor para varias personas y proyectos (ver docs/EQUIPOS.md)\n  \
                 rust-ragis eval [opciones] evaluación con el conjunto de referencia (ver docs/VALIDACION.md)\n      \
                 --oro <archivo> --particion ajuste|reservada|todas --etiqueta <nombre> --solo-busqueda\n      \
                 --modelo <ollama> --sistema <archivo> --comprobar-oro --sin-juez --juez <casos>\n      \
                 --calibrar <archivo> --exportar-calibracion <detalle> [--n N] [--salida <archivo>]\n  \
                 rust-ragis --version\n\n\
                 Datos: <carpeta>/datos (RAGIS_RAIZ cambia la carpeta)."
            );
            return;
        }
        Some(x) if !["mcp", "eval", "fuentes", "vincular", "restaurar", "idioma", "equipos", "configurar", "copiar", "componentes", "voz"].contains(&x) => {
            eprintln!("Orden desconocida: {x}. Usa «rust-ragis --help».");
            std::process::exit(2);
        }
        // antes de abrir la base: el instalador la llama cuando aún no hay nada
        Some("idioma") => std::process::exit(ordenes::idioma(&carpeta_programa().join("datos"), std::env::args().nth(2).as_deref())),
        Some("configurar") => {
            let args: Vec<String> = std::env::args().skip(2).collect();
            let ayuda = matches!(args.first().map(String::as_str), Some("--ayuda" | "--help"));
            let r = if ayuda { Ok(format!("{}\n", instalacion::AYUDA)) } else { instalacion::configurar(&carpeta_programa().join("datos"), &args) };
            std::process::exit(instalacion::decir(r));
        }
        Some("copiar") => std::process::exit(instalacion::decir(instalacion::copiar(&carpeta_programa().join("datos")))),
        Some("componentes") => std::process::exit(instalacion::decir(Ok(instalacion::componentes()))),
        Some("voz") => std::process::exit(ordenes::voz::ejecutar(&carpeta_programa().join("datos"), &std::env::args().skip(2).collect::<Vec<_>>()).await),
        // el modo de equipos tiene su propia carpeta: la biblioteca personal ni se abre
        Some("equipos") => std::process::exit(equipos::ordenes::ejecutar(&carpeta_programa(), &std::env::args().skip(2).collect::<Vec<_>>(), senal_de_parada()).await),
        _ => {}
    }
    let modo_mcp = std::env::args().nth(1).as_deref() == Some("mcp");
    let modo_eval = std::env::args().nth(1).as_deref() == Some("eval");
    if modo_mcp || modo_eval {
        // la salida estándar queda reservada al protocolo MCP
        util::A_STDERR.store(true, std::sync::atomic::Ordering::Relaxed);
    }
    let raiz = carpeta_programa();
    let app = match App::nueva(raiz.clone()) {
        Ok(a) => a,
        Err(e) => {
            eprintln!("RAGIS no pudo arrancar: {e}");
            std::process::exit(1);
        }
    };
    util::iniciar_registro(raiz.join("registro").join("rust-ragis.log"));
    if std::env::args().nth(1).as_deref() == Some("fuentes") {
        std::process::exit(ordenes::comprobar_fuentes(app).await);
    }
    if std::env::args().nth(1).as_deref() == Some("vincular") {
        std::process::exit(ordenes::vincular(app).await);
    }
    if std::env::args().nth(1).as_deref() == Some("restaurar") {
        std::process::exit(ordenes::restaurar(&app));
    }
    if modo_eval {
        std::process::exit(ordenes::evaluar(app, &raiz).await);
    }
    if modo_mcp {
        util::log("INFO", &format!("RAGIS (Rust) {VERSION}: servidor MCP por entrada y salida estándar"));
        mcp::servir(app).await;
        return;
    }
    let puerto = std::env::var("RAGIS_PUERTO").ok().and_then(|p| p.parse().ok()).unwrap_or(app.cfg().puerto);
    let direccion = format!("127.0.0.1:{puerto}");
    let escucha = match tokio::net::TcpListener::bind(&direccion).await {
        Ok(e) => e,
        Err(e) => {
            util::log("ERROR", &format!("No se pudo abrir {direccion}: {e} (¿ya hay otro RAGIS en ese puerto?)"));
            std::process::exit(1);
        }
    };
    rust_ragis::estado::en_segundo_plano(&app);
    if let Err(e) = rust_ragis::citar_word::servidor::arrancar(&app).await {
        util::log("ERROR", &format!("El panel de Word no pudo arrancar: {e}"));
    }
    util::log("INFO", &format!("RAGIS (Rust) {VERSION} en http://{direccion} · datos en {}", app.datos.display()));
    if let Err(e) = axum::serve(escucha, web::router(app)).with_graceful_shutdown(senal_de_parada()).await {
        util::log("ERROR", &format!("El servidor se detuvo con error: {e}"));
    }
    util::log("INFO", "RAGIS detenido");
}
