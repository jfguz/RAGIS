//! Órdenes de la línea de comandos: comprobar las bases, evaluar, vincular originales y restaurar una copia.
use crate::estado::App;
use crate::{eval, respaldo, vincular};
use std::path::{Path, PathBuf};

pub mod instalacion;
pub mod voz;

/// `rust-ragis fuentes`: una consulta mínima a cada base activa y la comprobación de doi.org.
pub async fn comprobar_fuentes(app: std::sync::Arc<App>) -> i32 {
    let cfg = app.cfg();
    let mut activas: Vec<crate::literatura::Fuente> = cfg.fuentes_activas.iter().filter_map(|i| crate::literatura::Fuente::desde_id(i)).collect();
    if activas.is_empty() {
        activas = crate::literatura::Fuente::TODAS.iter().copied().filter(|f| f.por_defecto()).collect();
    }
    println!("Comprobando {} bases…", activas.len() + 1);
    let v = crate::literatura::sondeo::sondear(&app.fuentes, &app.cred(), &activas).await;
    let mut mal = 0;
    for s in &v {
        let marca = if s.estado == "ok" { "✓" } else { "✗" };
        println!("{marca} {:<18} {:>6} ms   {}", s.nombre, s.ms, s.detalle);
        if s.estado != "ok" {
            mal += 1;
        }
    }
    if cfg.openalex_clave.is_empty() {
        println!("⚠ OpenAlex va sin clave: el cupo gratuito se comparte entre todas las búsquedas de tu red (añade la tuya en Ajustes → Bases científicas).");
    }
    if let Some(c) = app.fuentes.cupo_openalex.lock().ok().and_then(|c| c.clone()) {
        println!("Cupo de OpenAlex: {:?} USD de {:?} USD", c.restante_usd, c.limite_usd);
    }
    if mal == 0 {
        println!("Todas responden.");
        0
    } else {
        println!("{mal} no responden.");
        1
    }
}

/// `rust-ragis idioma es|en`: el idioma con el que se abre la interfaz.
pub fn idioma(datos: &Path, cual: Option<&str>) -> i32 {
    let Some(i) = cual.filter(|i| !i.is_empty() && crate::config::idioma_valido(i)) else {
        eprintln!("rust-ragis idioma es|en");
        return 2;
    };
    let mut c = match crate::config::leer_o_nada(datos) {
        Ok(c) => c,
        Err(e) => {
            eprintln!("{e}");
            return 1;
        }
    };
    c.idioma = i.into();
    match std::fs::create_dir_all(datos).and_then(|_| crate::config::guardar(datos, &c)) {
        Ok(()) => {
            println!("{}", if i == "en" { "RAGIS will open in English." } else { "RAGIS se abrirá en español." });
            0
        }
        Err(e) => {
            eprintln!("No se pudo guardar · Could not save: {e}");
            1
        }
    }
}

fn argumento(args: &[String], nombre: &str) -> Option<String> {
    args.iter().position(|a| a == nombre).and_then(|i| args.get(i + 1)).cloned()
}

/// `rust-ragis eval …`: ver la documentación del módulo `eval`.
pub async fn evaluar(app: std::sync::Arc<App>, raiz: &Path) -> i32 {
    let args: Vec<String> = std::env::args().skip(2).collect();
    let escribir = |ruta: &Path, texto: String| {
        if let Some(d) = ruta.parent() {
            let _ = std::fs::create_dir_all(d);
        }
        std::fs::write(ruta, texto).map_err(|e| format!("No se pudo escribir {}: {e}", ruta.display()))
    };
    let r: Result<(), String> = async {
        if let Some(a) = argumento(&args, "--calibrar") {
            let c = eval::calibrar(Path::new(&a))?;
            println!("{}", serde_json::to_string_pretty(&c).unwrap_or_default());
            return Ok(());
        }
        if let Some(a) = argumento(&args, "--publicar-oro") {
            // copia sin texto de los artículos: `eval --oro privado.json --publicar-oro eval/oro-borrador.json`
            let oro: serde_json::Value = serde_json::from_str(&std::fs::read_to_string(argumento(&args, "--oro").unwrap_or("eval/oro-borrador.json".into())).map_err(|e| e.to_string())?).map_err(|e| e.to_string())?;
            escribir(Path::new(&a), serde_json::to_string_pretty(&eval::oro_con_huellas(&oro)).unwrap_or_default() + "\n")?;
            println!("Escrito {a} (fragmentos como huellas SHA-256).");
            return Ok(());
        }
        if let Some(a) = argumento(&args, "--contradicciones") {
            let d = eval::contradicciones(&app, Path::new(&a), &argumento(&args, "--particion").unwrap_or("todas".into())).await?;
            println!("{}", serde_json::to_string_pretty(&d).unwrap_or_default());
            return Ok(());
        }
        if let Some(a) = argumento(&args, "--cribado") {
            println!("{}", eval::cribado(Path::new(&a))?);
            return Ok(());
        }
        if let Some(a) = argumento(&args, "--juez") {
            let d = eval::juez(&app, Path::new(&a), &argumento(&args, "--particion").unwrap_or("ajuste".into()), argumento(&args, "--modelo")).await?;
            println!("{}", serde_json::to_string_pretty(&d).unwrap_or_default());
            return Ok(());
        }
        if let Some(a) = argumento(&args, "--exportar-calibracion") {
            let n = argumento(&args, "--n").and_then(|x| x.parse().ok()).unwrap_or(60);
            let (j, lectura) = eval::exportar_calibracion(&app, Path::new(&a), n).await?;
            let salida = PathBuf::from(argumento(&args, "--salida").unwrap_or("eval/calibracion-borrador.json".into()));
            escribir(&salida, serde_json::to_string_pretty(&j).unwrap_or_default())?;
            escribir(&salida.with_extension("txt"), lectura)?;
            println!("{} frases en {} (texto para leer en {})", j["frases"].as_array().map(Vec::len).unwrap_or(0), salida.display(), salida.with_extension("txt").display());
            return Ok(());
        }
        let op = eval::Opciones {
            oro: PathBuf::from(argumento(&args, "--oro").unwrap_or("eval/oro-borrador.json".into())),
            particion: argumento(&args, "--particion").unwrap_or("reservada".into()),
            solo_busqueda: args.iter().any(|a| a == "--solo-busqueda"),
            etiqueta: argumento(&args, "--etiqueta").unwrap_or("sin-etiqueta".into()),
            modelo: argumento(&args, "--modelo"),
            comprobar_oro: args.iter().any(|a| a == "--comprobar-oro"),
            sin_juez: args.iter().any(|a| a == "--sin-juez"),
            agente: args.iter().any(|a| a == "--agente"),
            sistema: match argumento(&args, "--sistema") {
                Some(r) => Some(std::fs::read_to_string(&r).map_err(|e| format!("No se pudo leer {r}: {e}"))?),
                None => None,
            },
        };
        if op.comprobar_oro {
            let oro: serde_json::Value = serde_json::from_str(&std::fs::read_to_string(&op.oro).map_err(|e| e.to_string())?).map_err(|e| e.to_string())?;
            let p = eval::comprobar_oro(&app, &oro).await?;
            println!("{}", serde_json::to_string_pretty(&p).unwrap_or_default());
            return Ok(());
        }
        let (detalle, resumen) = eval::ejecutar(&app, &op).await?;
        let dir = PathBuf::from(argumento(&args, "--resultados").unwrap_or("eval/resultados".into()));
        let nombre = format!("{}-{}", op.etiqueta, op.particion);
        escribir(&dir.join(format!("{nombre}.json")), serde_json::to_string_pretty(&resumen).unwrap_or_default())?;
        // el detalle lleva respuestas y textos de la biblioteca: va a datos/, fuera del repositorio
        escribir(&raiz.join("datos").join("eval").join(format!("{nombre}-detalle.json")), serde_json::to_string_pretty(&detalle).unwrap_or_default())?;
        eval::imprimir(&resumen);
        Ok(())
    }
    .await;
    match r {
        Ok(()) => 0,
        Err(e) => {
            eprintln!("Error: {e}");
            1
        }
    }
}

/// `rust-ragis vincular <carpeta>`: une los archivos de la carpeta con los documentos que ya están.
pub async fn vincular(app: std::sync::Arc<App>) -> i32 {
    let Some(ruta) = std::env::args().nth(2) else {
        eprintln!("Uso: rust-ragis vincular <carpeta con los PDF>");
        return 2;
    };
    let r = vincular::carpeta(&app, Path::new(&ruta), |i, n, nombre| {
        println!("{:>4}/{n}  {nombre}", i + 1);
        true
    })
    .await;
    match r {
        Ok(v) => {
            let n = |k: &str| v[k].as_array().map(Vec::len).unwrap_or(0);
            println!("\n{} unidos · {} ya estaban · {} sin pareja · {} con error", n("unidos"), v["ya_estaban"], n("sin_pareja"), n("errores"));
            for x in v["sin_pareja"].as_array().into_iter().flatten().chain(v["errores"].as_array().into_iter().flatten()) {
                println!("  - {} {}", x["archivo"].as_str().unwrap_or(""), x["error"].as_str().map(|e| format!("({e})")).unwrap_or("(no está en la biblioteca: impórtalo si lo quieres)".into()));
            }
            0
        }
        Err(e) => {
            eprintln!("Error: {e}");
            1
        }
    }
}

/// `rust-ragis restaurar [copia]`: vuelve a una copia; sin argumento, las enumera.
pub fn restaurar(app: &App) -> i32 {
    let Some(copia) = std::env::args().nth(2) else {
        let l = respaldo::listar(&app.datos);
        println!("Copias en {}:", respaldo::carpeta(&app.datos).display());
        for c in &l {
            println!("  {}  {:>7.1} MB  {}", crate::util::fecha_hora(c.fecha), c.bytes as f64 / 1e6, c.nombre);
        }
        println!("\nPara volver a una: rust-ragis restaurar <nombre o ruta>");
        return 0;
    };
    let ruta = if respaldo::valido(&copia) { respaldo::carpeta(&app.datos).join(&copia) } else { PathBuf::from(&copia) };
    match respaldo::restaurar(&app.datos, &app.ruta_db, &ruta, || Ok(())) {
        Ok(antes) => {
            println!("Hecho. La base que había quedó guardada como {antes}.");
            0
        }
        Err(e) => {
            eprintln!("Error: {e}");
            1
        }
    }
}
