//! `rust-ragis voz`: los modelos que pasan la voz a texto, sin abrir la biblioteca. En un servidor de equipos los baja quien lo lleva.
use crate::entrevistas::voz::{self, bajar};
use std::io::Write;
use std::path::Path;

pub const AYUDA: &str = "rust-ragis voz                          qué modelos hay, cuánto ocupan y cuáles están
rust-ragis voz descargar turbo|small    baja uno de Hugging Face (sigue por donde iba si se corta)
rust-ragis voz quitar turbo|small       lo borra
rust-ragis voz probar <audio> [idioma] [modelo]   lo pasa a texto y lo escribe aquí, sin guardar nada";

fn decir(x: &str) {
    print!("\r{x:<60}");
    let _ = std::io::stdout().flush();
}

pub async fn ejecutar(datos: &Path, args: &[String]) -> i32 {
    match hacer(datos, &args.iter().map(String::as_str).collect::<Vec<_>>()).await {
        Ok(()) => 0,
        Err(e) => {
            eprintln!("\n{e}");
            1
        }
    }
}

async fn hacer(datos: &Path, args: &[&str]) -> Result<(), String> {
    let d = bajar::carpeta(datos);
    match args {
        [] => {
            for m in bajar::modelos() {
                println!("{} {:<6} {} · {:.2} GB · licencia {} · huggingface.co/{}\n         {}", if bajar::puesto(&d, &m) { "✓" } else { "·" }, m.id, m.nombre, m.bytes() as f64 / 1e9, m.licencia, m.repo, m.para);
            }
            println!("\nCarpeta: {}\n\n{AYUDA}", d.display());
            if !voz::HAY_MOTOR {
                println!("\n{}", voz::SOLO_MAC);
            }
            Ok(())
        }
        ["descargar", id] => {
            if crate::config::leer(datos)?.modo_sin_red {
                return Err("Está puesto el modo sin red: quítalo en Ajustes para bajar el modelo de voz.".into());
            }
            let m = bajar::modelos().into_iter().find(|m| m.id == *id).ok_or("No existe ese modelo.")?;
            println!("{} · {:.2} GB · licencia {} · https://huggingface.co/{}", m.nombre, m.bytes() as f64 / 1e9, m.licencia, m.repo);
            let tareas = crate::tareas::Tareas::default();
            let t = tareas.nueva("");
            let baja = bajar::bajar(&d, &m, &t);
            let mut baja = std::pin::pin!(baja);
            loop {
                tokio::select! {
                    r = &mut baja => { r?; break }
                    _ = tokio::time::sleep(std::time::Duration::from_secs(1)) => decir(t.json()["mensaje"].as_str().unwrap_or("")),
                }
            }
            println!("\nListo: {}", d.join(&m.id).display());
            Ok(())
        }
        ["quitar", id] => bajar::quitar(&d, id).map(|_| println!("Borrado.")),
        ["probar", audio, resto @ ..] => {
            let m = bajar::elegido(&d, resto.get(1).unwrap_or(&"")).ok_or("Falta el modelo: rust-ragis voz descargar turbo")?;
            let (ruta, dir, idioma) = (Path::new(audio).to_path_buf(), d.join(&m.id), resto.first().unwrap_or(&"").to_string());
            let antes = std::time::Instant::now();
            let minuto = crate::entrevistas::subtitulos::minuto;
            let hecho = tokio::task::spawn_blocking(move || voz::archivo(&ruta, &dir, &idioma, |va, dura| { decir(&format!("{} de {}", minuto(va), minuto(dura))); true }, &|| false));
            let (h, dura) = hecho.await.map_err(|e| e.to_string())??;
            println!("\n");
            for f in &h.frases {
                println!("[{}] {}", minuto(f.inicio), f.texto);
            }
            let s = antes.elapsed().as_secs_f64();
            println!("\n{} · idioma {} · {} de audio en {s:.0} s ({:.1} veces más rápido) · dudas: {} · frases quitadas: {} · silencio: {}", m.nombre, h.idioma, minuto(dura), dura as f64 / 1000.0 / s, h.dudas.len(), h.quitadas, minuto(h.silencio));
            Ok(())
        }
        _ => Err(AYUDA.into()),
    }
}
