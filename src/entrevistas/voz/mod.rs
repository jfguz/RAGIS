//! Pasar la voz de una entrevista a texto en este equipo, con Whisper dentro del programa. Ni el audio ni el texto salen de aquí. El
//! modelo no viene con RAGIS: se baja solo si la persona lo pide, sabiendo qué es (`bajar`).
pub mod bajar;
pub mod espectro;
#[cfg(target_os = "macos")]
pub mod motor;
pub mod reglas;

use super::audio::{volumen, Audio, RITMO};
use super::subtitulos::Frase;
use serde::Serialize;

pub const PARADA: &str = "Parado.";
/// Lo que Whisper oye de una vez.
pub const VENTANA: usize = 30 * RITMO;
const DECIMA: usize = RITMO / 10;

/// Lo que se entendió en una ventana: cada frase con sus tiempos dentro de ella, en milésimas.
#[derive(Default, Debug, Clone, PartialEq)]
pub struct Oido {
    pub frases: Vec<(i64, i64, String)>,
    /// Dónde empieza la ventana siguiente: la última frase entera acaba ahí.
    pub avance: i64,
    /// El modelo no estaba seguro de lo que oía.
    pub dudosa: bool,
    /// Parecía que nadie hablaba.
    pub sin_voz: bool,
}

pub trait Oye {
    /// `idioma`: el elegido, o vacío para que lo averigüe en la primera ventana y lo deje escrito.
    fn ventana(&mut self, x: &[f32], idioma: &mut String, parar: &dyn Fn() -> bool) -> Result<Oido, String>;
}

#[derive(Serialize, Default, Debug, PartialEq)]
pub struct Hecho {
    pub frases: Vec<Frase>,
    pub idioma: String,
    /// Dónde dudó, en milésimas: lo primero que hay que escuchar.
    pub dudas: Vec<(i64, i64)>,
    /// Frases que el modelo repetía sin fin o que pone cuando nadie habla: se quitan, y se dice cuántas.
    pub quitadas: usize,
    /// Cuánto audio había sin voz, en milésimas.
    pub silencio: i64,
    pub rotos: usize,
}

/// Lo que Whisper escribe en los silencios, aprendido de los subtítulos con los que se entrenó.
fn inventada(t: &str) -> bool {
    let t = crate::texto::normalizar(t);
    ["amara.org", "gracias por ver el video", "suscribete al canal", "subtitulos realizados por", "thanks for watching", "subtitles by"].iter().any(|x| t.contains(x))
}

/// Recorre el audio ventana a ventana. `fuerte`: lo más alto que suena, para saber qué es silencio en esta grabación. `avanza`: por
/// dónde va, en milésimas; si devuelve `false`, se para.
pub fn a_texto(audio: &mut Audio, fuerte: f32, idioma: &str, oye: &mut dyn Oye, avanza: &mut dyn FnMut(i64) -> bool, parar: &dyn Fn() -> bool) -> Result<Hecho, String> {
    // 40 decibelios por debajo de lo más fuerte no hay voz que se entienda
    let callado = (fuerte * 0.01).max(0.0003);
    let mut h = Hecho { idioma: idioma.into(), ..Default::default() };
    let (mut x, mut base, mut acabo) = (Vec::<f32>::new(), 0usize, false);
    let ms = |muestras: usize| (muestras / (RITMO / 1000)) as i64;
    loop {
        if parar() || !avanza(ms(base)) {
            return Err(PARADA.into());
        }
        while !acabo && x.len() < VENTANA {
            let mas = audio.leer(VENTANA - x.len())?;
            acabo = mas.is_empty();
            x.extend(mas);
        }
        if x.len() < DECIMA {
            break;
        }
        // el silencio del principio se salta: ahí es donde inventa
        let suena = x.chunks(DECIMA).position(|d| volumen(d) > callado);
        let saltar = suena.map_or(x.len(), |i| if i > 10 { (i - 3) * DECIMA } else { 0 });
        if saltar > 0 {
            h.silencio += ms(saltar);
            base += saltar;
            x.drain(..saltar);
            continue;
        }
        let n = x.len().min(VENTANA);
        let o = oye.ventana(&x[..n], &mut h.idioma, parar)?;
        let dura = ms(n);
        for (a, b, texto) in o.frases {
            let (a, b) = (a.clamp(0, dura), b.clamp(0, dura));
            let texto = texto.trim().to_string();
            if texto.is_empty() {
                continue;
            }
            // la misma frase una y otra vez: se ha quedado atascado
            let repite = h.frases.iter().rev().take_while(|f| f.texto == texto).count();
            if repite >= 3 || (o.sin_voz && inventada(&texto)) {
                h.quitadas += 1;
                continue;
            }
            h.frases.push(Frase { inicio: ms(base) + a, fin: ms(base) + b.max(a), quien: String::new(), texto });
        }
        if o.dudosa {
            h.dudas.push((ms(base), ms(base) + dura));
        }
        // siempre hacia delante, aunque el modelo diga lo contrario
        let pasa = if o.avance < 1000 || o.avance > dura { n } else { o.avance as usize * (RITMO / 1000) };
        base += pasa.min(x.len());
        x.drain(..pasa.min(x.len()));
    }
    h.rotos = audio.rotos;
    Ok(h)
}

/// El modelo, listo para oír. Es lo único que depende del sistema.
#[cfg(target_os = "macos")]
fn abrir(carpeta: &std::path::Path) -> Result<Box<dyn Oye>, String> {
    Ok(Box::new(motor::Motor::abrir(carpeta).map_err(|e| format!("El modelo de voz no se pudo abrir: {e}. Bórralo en Ajustes y bájalo otra vez."))?))
}

#[cfg(not(target_os = "macos"))]
fn abrir(_: &std::path::Path) -> Result<Box<dyn Oye>, String> {
    Err(SOLO_MAC.into())
}

pub const HAY_MOTOR: bool = cfg!(target_os = "macos");
pub const SOLO_MAC: &str = "Pasar la voz a texto dentro de RAGIS solo funciona en un Mac. En otro sistema, hazlo con otro programa y trae aquí su archivo .srt o .vtt.";

/// Un archivo de audio entero. `avanza`: (por dónde va, cuánto dura), en milésimas; `false` para.
pub fn archivo(ruta: &std::path::Path, modelo: &std::path::Path, idioma: &str, mut avanza: impl FnMut(i64, i64) -> bool, parar: &dyn Fn() -> bool) -> Result<(Hecho, i64), String> {
    let m = super::audio::medir(ruta, |_| !parar())?;
    if m.ms < 500 || m.fuerte < 0.0003 {
        return Err("En ese archivo no se oye nada.".into());
    }
    let mut oye = abrir(modelo)?;
    let h = a_texto(&mut Audio::abrir(ruta)?, m.fuerte, idioma, oye.as_mut(), &mut |x| avanza(x, m.ms), parar)?;
    Ok((h, m.ms))
}

#[cfg(test)]
#[path = "pruebas.rs"]
mod pruebas;
