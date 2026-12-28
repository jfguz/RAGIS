//! Whisper (OpenAI) en la GPU del Mac, con `candle-transformers`.
use super::reglas::{self, Fichas};
use super::{espectro, Oido, Oye, PARADA};
use candle_core::{DType, Device, IndexOp, Tensor};
use candle_nn::VarBuilder;
use candle_transformers::models::whisper::{model::Whisper, Config};
use std::path::Path;
use tokenizers::Tokenizer;

pub struct Motor {
    modelo: Whisper,
    simbolos: Tokenizer,
    fichas: Fichas,
    bandas: Vec<f32>,
    gpu: Device,
    azar: u64,
}

/// Lo que escribió, lo seguro que estaba (logaritmo medio) y la probabilidad de que nadie hablara.
struct Dicho {
    fichas: Vec<u32>,
    seguro: f32,
    sin_voz: f32,
}

fn texto(e: impl std::fmt::Display) -> String {
    e.to_string()
}

fn leer_json(r: &Path) -> Result<serde_json::Value, String> {
    serde_json::from_slice(&std::fs::read(r).map_err(texto)?).map_err(|e| format!("{}: {e}", r.display()))
}

impl Motor {
    pub fn abrir(carpeta: &Path) -> Result<Motor, String> {
        let gpu = if cfg!(test) { Device::Cpu } else { Device::new_metal(0).map_err(texto)? };
        let config: Config = serde_json::from_value(leer_json(&carpeta.join("config.json"))?).map_err(texto)?;
        // SAFETY: el archivo se comprobó con su huella al bajarlo y no se cambia mientras se usa; aquí solo se lee
        let vb = unsafe { VarBuilder::from_mmaped_safetensors(&[carpeta.join("model.safetensors")], DType::F32, &gpu) }.map_err(texto)?;
        let simbolos = Tokenizer::from_file(carpeta.join("tokenizer.json")).map_err(texto)?;
        let de = leer_json(&carpeta.join("generation_config.json")).unwrap_or_default();
        Self::nuevo(vb, config, simbolos, &de, gpu)
    }

    pub fn nuevo(vb: VarBuilder, config: Config, simbolos: Tokenizer, de: &serde_json::Value, gpu: Device) -> Result<Motor, String> {
        let ficha = |n: &str| simbolos.token_to_id(n).ok_or_else(|| format!("al modelo le falta «{n}»"));
        let lista = |k: &str| de[k].as_array().into_iter().flatten().filter_map(|x| x.as_u64()).map(|x| x as u32).collect::<Vec<_>>();
        let mut callar = lista("suppress_tokens");
        callar.extend(&config.suppress_tokens);
        let sin_tiempos = ficha("<|notimestamps|>")?;
        let idiomas = simbolos.get_vocab(true).into_iter().filter_map(|(k, v)| {
            let i = k.strip_prefix("<|")?.strip_suffix("|>")?;
            ((2..=3).contains(&i.len()) && i.chars().all(|c| c.is_ascii_lowercase())).then(|| (i.to_string(), v))
        });
        let fichas = Fichas {
            inicio: ficha("<|startoftranscript|>")?,
            fin: ficha("<|endoftext|>")?,
            escribir: ficha("<|transcribe|>")?,
            sin_tiempos,
            sin_voz: ficha("<|nospeech|>").or_else(|_| ficha("<|nocaptions|>"))?,
            tiempo: sin_tiempos + 1,
            idiomas: idiomas.collect(),
            callar,
            callar_inicio: lista("begin_suppress_tokens"),
        };
        if config.vocab_size <= fichas.tiempo as usize || fichas.idiomas.is_empty() {
            return Err("ese modelo no sabe de tiempos o de idiomas".into());
        }
        let bandas = espectro::bandas(config.num_mel_bins);
        Ok(Motor { modelo: Whisper::load(&vb, config).map_err(texto)?, simbolos, fichas, bandas, gpu, azar: 20270115 })
    }

    fn oir(&mut self, x: &[f32]) -> Result<Tensor, String> {
        let n = self.modelo.config.num_mel_bins;
        let e = Tensor::from_vec(espectro::espectro(x, &self.bandas), (1, n, espectro::CUADROS), &self.gpu).map_err(texto)?;
        self.modelo.encoder.forward(&e, true).map_err(texto)
    }

    /// Lo que puede venir detrás de `fichas`, y lo que venía detrás de la primera.
    fn sigue(&mut self, fichas: &[u32], oido: &Tensor, primera: bool) -> Result<(Vec<f32>, Vec<f32>), String> {
        let r = (|| {
            let t = Tensor::new(fichas, &self.gpu)?.unsqueeze(0)?;
            let y = self.modelo.decoder.forward(&t, oido, primera)?;
            let en = |i: usize| self.modelo.decoder.final_linear(&y.i((..1, i..i + 1))?)?.i(0)?.i(0)?.to_dtype(DType::F32)?.to_vec1::<f32>();
            Ok((en(fichas.len() - 1)?, if primera { en(0)? } else { vec![] }))
        })();
        r.map_err(|e: candle_core::Error| texto(e))
    }

    fn que_idioma(&mut self, oido: &Tensor) -> Result<String, String> {
        let (l, _) = self.sigue(&[self.fichas.inicio], oido, true)?;
        let mejor = self.fichas.idiomas.iter().filter(|x| l.get(x.1 as usize).is_some_and(|v| v.is_finite())).max_by(|a, b| l[a.1 as usize].total_cmp(&l[b.1 as usize]));
        mejor.map(|x| x.0.clone()).ok_or_else(|| "el modelo no reconoce el idioma".into())
    }

    fn al_azar(&mut self) -> f32 {
        self.azar = self.azar.wrapping_mul(6364136223846793005).wrapping_add(1442695040888963407);
        (self.azar >> 40) as f32 / (1u64 << 24) as f32
    }

    /// `calor` 0: siempre lo más probable. Con más, elige según su probabilidad: así sale de un atasco.
    fn decir(&mut self, oido: &Tensor, idioma: u32, calor: f32, parar: &dyn Fn() -> bool) -> Result<Dicho, String> {
        let guia = [self.fichas.inicio, idioma, self.fichas.escribir];
        let mut dichas: Vec<u32> = vec![];
        let (mut suma, mut sin_voz) = (0f32, 0f32);
        for i in 0..self.modelo.config.max_target_positions / 2 {
            if parar() {
                return Err(PARADA.into());
            }
            let (mut l, primera) = self.sigue(&[&guia[..], &dichas].concat(), oido, i == 0)?;
            if i == 0 {
                sin_voz = reglas::en_logaritmo(&primera).get(self.fichas.sin_voz as usize).map_or(0.0, |x| x.exp());
            }
            reglas::aplicar(&mut l, &dichas, &self.fichas);
            let p = reglas::en_logaritmo(&l);
            let cual = if calor == 0.0 {
                (0..l.len()).max_by(|a, b| l[*a].total_cmp(&l[*b])).unwrap_or(self.fichas.fin as usize)
            } else {
                let q = reglas::en_logaritmo(&l.iter().map(|x| x / calor).collect::<Vec<_>>());
                let mut queda = self.al_azar();
                q.iter().position(|x| { queda -= x.exp(); queda <= 0.0 }).unwrap_or(self.fichas.fin as usize)
            };
            if !p[cual].is_finite() {
                break; // nada puede seguir
            }
            suma += p[cual];
            if cual as u32 == self.fichas.fin {
                break;
            }
            dichas.push(cual as u32);
        }
        Ok(Dicho { seguro: suma / (dichas.len() + 1) as f32, fichas: dichas, sin_voz })
    }

    fn escrito(&self, v: &[u32]) -> String {
        self.simbolos.decode(v, true).unwrap_or_default().trim().to_string()
    }

    fn entender(&mut self, x: &[f32], idioma: &mut String, parar: &dyn Fn() -> bool) -> Result<Oido, String> {
        let dura = (x.len() / 16) as i64;
        let oido = self.oir(x)?;
        if idioma.is_empty() {
            *idioma = self.que_idioma(&oido)?;
        }
        let ficha = self.fichas.idiomas.iter().find(|i| i.0 == *idioma).map(|i| i.1).ok_or_else(|| format!("Ese modelo no conoce el idioma «{idioma}»."))?;
        let mut mejor: Option<Dicho> = None;
        for calor in [0.0, 0.4, 0.8] {
            let d = self.decir(&oido, ficha, calor, parar)?;
            let palabras: Vec<u32> = d.fichas.iter().copied().filter(|f| *f < self.fichas.fin).collect();
            let atascada = reglas::atascada(&self.escrito(&palabras));
            // nadie habla: por mucho que insista, no hay más que oír
            let vale = (d.seguro > -1.0 && !atascada) || (d.sin_voz > 0.6 && d.seguro < -1.0);
            if vale || mejor.as_ref().is_none_or(|m| d.seguro > m.seguro) {
                mejor = Some(d);
            }
            if vale {
                break;
            }
        }
        let d = mejor.ok_or("el modelo no respondió")?;
        if d.sin_voz > 0.6 && d.seguro < -1.0 {
            return Ok(Oido { avance: dura, sin_voz: true, ..Default::default() });
        }
        let (frases, avance) = reglas::partir(&d.fichas, &self.fichas, dura);
        Ok(Oido { frases: frases.into_iter().map(|(a, b, v)| (a, b, self.escrito(&v))).collect(), avance, dudosa: d.seguro < -1.0, sin_voz: d.sin_voz > 0.5 })
    }
}

impl Oye for Motor {
    fn ventana(&mut self, x: &[f32], idioma: &mut String, parar: &dyn Fn() -> bool) -> Result<Oido, String> {
        // cada ventana suelta la memoria que usó en la GPU
        objc2::rc::autoreleasepool(|_| self.entender(x, idioma, parar))
    }
}

#[cfg(test)]
#[path = "motor_pruebas.rs"]
pub mod pruebas;
