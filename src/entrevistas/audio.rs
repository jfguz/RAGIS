//! Leer el audio de una entrevista por trozos, en un solo canal y a 16 000 muestras por segundo, que es como lo entiende Whisper. Dos
//! horas de voz no caben en memoria de una vez: se va leyendo del archivo.
use std::path::Path;
use symphonia::core::codecs::audio::{AudioDecoder, AudioDecoderOptions};
use symphonia::core::errors::Error;
use symphonia::core::formats::{probe::Hint, FormatOptions, FormatReader, TrackType};
use symphonia::core::io::MediaSourceStream;
use symphonia::core::meta::MetadataOptions;

/// Muestras por segundo de lo que se devuelve.
pub const RITMO: usize = 16_000;
/// Los que se leen. El vídeo de una videollamada también sirve: solo se lee su sonido.
pub const FORMATOS: [&str; 10] = ["wav", "mp3", "m4a", "mp4", "mov", "aac", "flac", "ogg", "oga", "opus"];

pub fn admitido(nombre: &str) -> bool {
    FORMATOS.contains(&extension(nombre).as_str())
}

pub fn extension(nombre: &str) -> String {
    nombre.rsplit_once('.').map(|x| x.1.to_ascii_lowercase()).unwrap_or_default()
}

/// Con qué tipo se le da al navegador para que lo haga sonar.
pub fn tipo(ext: &str) -> &'static str {
    match ext {
        "wav" => "audio/wav",
        "mp3" => "audio/mpeg",
        "m4a" | "mp4" | "mov" => "audio/mp4",
        "aac" => "audio/aac",
        "flac" => "audio/flac",
        "ogg" | "oga" | "opus" => "audio/ogg",
        _ => "application/octet-stream",
    }
}

pub struct Audio {
    formato: Box<dyn FormatReader>,
    descodifica: Box<dyn AudioDecoder>,
    pista: u32,
    trozo: Vec<f32>,
    paso: Option<Paso>,
    /// Lo ya convertido que nadie ha pedido aún.
    listo: Vec<f32>,
    acabo: bool,
    /// Trozos dañados: suenan como un silencio de la misma duración, para que el minuto siga siendo el suyo.
    pub rotos: usize,
}

const NO_ES: &str = "Ese archivo no es un audio, está dañado o está en un formato que RAGIS no lee. Guárdalo antes como .m4a, .mp3 o .wav.";

fn no_va(e: Error) -> String {
    match e {
        Error::IoError(e) if e.kind() != std::io::ErrorKind::UnexpectedEof => format!("No se pudo leer el archivo: {e}"),
        _ => NO_ES.into(),
    }
}

impl Audio {
    pub fn abrir(ruta: &Path) -> Result<Audio, String> {
        let ext = extension(&ruta.to_string_lossy());
        let f = std::fs::File::open(ruta).map_err(|e| format!("No se pudo leer el archivo: {e}"))?;
        if f.metadata().is_ok_and(|m| m.len() == 0) {
            return Err("El archivo está vacío.".into());
        }
        let mut pista = Hint::new();
        pista.with_extension(&ext);
        let formato = symphonia::default::get_probe().probe(&pista, MediaSourceStream::new(Box::new(f), Default::default()), FormatOptions::default(), MetadataOptions::default()).map_err(no_va)?;
        let t = formato.default_track(TrackType::Audio).ok_or("Ese archivo no tiene sonido.")?;
        let c = t.codec_params.as_ref().and_then(|p| p.audio()).ok_or("Ese archivo no tiene sonido.")?;
        let descodifica = symphonia::default::get_codecs().make_audio_decoder(c, &AudioDecoderOptions::default()).map_err(|e| match e {
            // las notas de voz de WhatsApp y Telegram
            Error::Unsupported(_) if matches!(ext.as_str(), "ogg" | "oga" | "opus") => "Ese audio está en Opus, el formato de las notas de voz de WhatsApp y Telegram, y RAGIS no lo lee. Guárdalo antes como .m4a, .mp3 o .wav.".into(),
            e => no_va(e),
        })?;
        Ok(Audio { pista: t.id, formato, descodifica, trozo: vec![], paso: None, listo: vec![], acabo: false, rotos: 0 })
    }

    /// Descodifica un trozo más. `false`: no queda nada.
    fn mas(&mut self) -> Result<bool, String> {
        if self.acabo {
            return Ok(false);
        }
        let p = match self.formato.next_packet() {
            Ok(Some(p)) => p,
            // cortado a la mitad: vale lo que se leyó
            Ok(None) | Err(_) => {
                self.acabo = true;
                if let Some(p) = &mut self.paso {
                    p.acabar(&mut self.listo);
                }
                return Ok(true);
            }
        };
        if p.track_id != self.pista {
            return Ok(true);
        }
        match self.descodifica.decode(&p) {
            Ok(b) => {
                let (ritmo, canales) = (b.spec().rate() as usize, b.spec().channels().count().max(1));
                if ritmo == 0 {
                    return Err(NO_ES.into());
                }
                self.trozo.resize(b.samples_interleaved(), 0.0);
                b.copy_to_slice_interleaved(&mut self.trozo);
                let uno: Vec<f32> = self.trozo.chunks_exact(canales).map(|x| x.iter().sum::<f32>() / canales as f32).map(|x| if x.is_finite() { x } else { 0.0 }).collect();
                self.pasar(ritmo, &uno);
            }
            Err(Error::IoError(_) | Error::DecodeError(_)) => {
                self.rotos += 1;
                if let Some(r) = self.paso.as_ref().map(|x| x.ritmo) {
                    let base = self.formato.tracks().iter().find(|t| t.id == self.pista).and_then(|t| t.time_base);
                    // lo que dura en su propia escala, que casi siempre es la de las muestras
                    let dura = base.and_then(|b| b.calc_duration(p.dur)).map_or(p.dur.get() as f64 / r as f64, |d| d.as_secs_f64());
                    self.pasar(r, &vec![0.0; (dura.clamp(0.0, 10.0) * r as f64) as usize]);
                }
            }
            Err(e) => return Err(no_va(e)),
        }
        Ok(true)
    }

    fn pasar(&mut self, ritmo: usize, x: &[f32]) {
        if self.paso.as_ref().is_none_or(|p| p.ritmo != ritmo) {
            if let Some(p) = &mut self.paso {
                p.acabar(&mut self.listo);
            }
            self.paso = Some(Paso::nuevo(ritmo));
        }
        if let Some(p) = &mut self.paso {
            p.pasar(x, &mut self.listo);
        }
    }

    /// Las `n` muestras siguientes, o menos si se acaba el archivo.
    pub fn leer(&mut self, n: usize) -> Result<Vec<f32>, String> {
        while self.listo.len() < n && self.mas()? {}
        let resto = self.listo.split_off(n.min(self.listo.len()));
        Ok(std::mem::replace(&mut self.listo, resto))
    }
}

/// Cuánto dura, y si se oye algo: se mira antes de poner a trabajar un modelo.
#[derive(Debug, PartialEq)]
pub struct Medida {
    pub ms: i64,
    /// La décima de segundo más fuerte, entre 0 y 1.
    pub fuerte: f32,
    pub rotos: usize,
}

pub fn medir(ruta: &Path, seguir: impl Fn(i64) -> bool) -> Result<Medida, String> {
    let mut a = Audio::abrir(ruta)?;
    let (mut n, mut fuerte) = (0usize, 0f32);
    loop {
        let x = a.leer(RITMO * 10)?;
        if x.is_empty() {
            break;
        }
        n += x.len();
        fuerte = x.chunks(RITMO / 10).map(volumen).fold(fuerte, f32::max);
        if !seguir((n / (RITMO / 1000)) as i64) {
            return Err(crate::entrevistas::voz::PARADA.into());
        }
    }
    if n < RITMO / 10 {
        return Err(NO_ES.into());
    }
    Ok(Medida { ms: (n / (RITMO / 1000)) as i64, fuerte, rotos: a.rotos })
}

pub fn volumen(x: &[f32]) -> f32 {
    (x.iter().map(|v| v * v).sum::<f32>() / x.len().max(1) as f32).sqrt()
}

/// Cambia las muestras por segundo sin que lo agudo que ya no cabe se oiga como ruido: un filtro por cada posición intermedia
/// (seno cardinal con ventana de Kaiser).
struct Paso {
    ritmo: usize,
    /// Por cada muestra que sale se avanzan `m`/`l` de las que entran.
    l: usize,
    m: usize,
    /// Los pesos de cada una de las `l` posiciones, uno detrás de otro.
    pesos: Vec<f32>,
    ancho: usize,
    entra: Vec<f32>,
    /// Dónde va la muestra que sale, en `l`-ésimas de las que entran, contando desde `entra[0]`.
    sitio: usize,
}

impl Paso {
    fn nuevo(ritmo: usize) -> Paso {
        let (mut a, mut b) = (ritmo, RITMO);
        while b != 0 {
            (a, b) = (b, a % b);
        }
        let (l, m) = (RITMO / a, ritmo / a);
        if l == m {
            return Paso { ritmo, l, m, pesos: vec![], ancho: 0, entra: vec![], sitio: 0 };
        }
        let corte = 0.95 * (RITMO as f64 / ritmo as f64).min(1.0);
        let medio = (20.0 / corte).ceil() as usize;
        let ancho = 2 * medio;
        // Bessel modificada de orden 0, para la ventana
        let i0 = |x: f64| (1..30).fold((1.0, 1.0), |(s, t), k| { let t = t * (x / 2.0 / k as f64).powi(2); (s + t, t) }).0;
        let peso = |x: f64| {
            let u = x / medio as f64;
            if u.abs() >= 1.0 {
                return 0.0;
            }
            let s = if x == 0.0 { 1.0 } else { (std::f64::consts::PI * corte * x).sin() / (std::f64::consts::PI * corte * x) };
            corte * s * i0(8.0 * (1.0 - u * u).sqrt()) / i0(8.0)
        };
        let mut pesos = Vec::with_capacity(l * ancho);
        for f in 0..l {
            let v: Vec<f64> = (0..ancho).map(|k| peso(k as f64 + 1.0 - medio as f64 - f as f64 / l as f64)).collect();
            let suma: f64 = v.iter().sum();
            pesos.extend(v.iter().map(|x| (x / suma) as f32));
        }
        // el primero que sale se calcula con silencio por delante
        Paso { ritmo, l, m, pesos, ancho, entra: vec![0.0; medio - 1], sitio: 0 }
    }

    fn pasar(&mut self, x: &[f32], sale: &mut Vec<f32>) {
        if self.ancho == 0 {
            sale.extend_from_slice(x);
            return;
        }
        self.entra.extend_from_slice(x);
        while self.sitio / self.l + self.ancho <= self.entra.len() {
            let (i, f) = (self.sitio / self.l, self.sitio % self.l);
            sale.push(self.entra[i..i + self.ancho].iter().zip(&self.pesos[f * self.ancho..(f + 1) * self.ancho]).map(|(a, b)| a * b).sum());
            self.sitio += self.m;
        }
        let sobra = (self.sitio / self.l).min(self.entra.len());
        self.entra.drain(..sobra);
        self.sitio -= sobra * self.l;
    }

    fn acabar(&mut self, sale: &mut Vec<f32>) {
        let cola = self.ancho / 2;
        self.pasar(&vec![0.0; cola], sale);
    }
}

#[cfg(test)]
#[path = "audio_pruebas.rs"]
pub mod pruebas;
