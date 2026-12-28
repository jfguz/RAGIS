//! El motor entero con un modelo de mentira: los mismos pasos que el de verdad, con pesos al azar y nueve palabras. No dice nada con
//! sentido; prueba que se abre, que cumple sus reglas, que se para y que no se rompe.
use super::*;
use crate::entrevistas::voz::Oye;
use candle_nn::{VarBuilder, VarMap};
use std::collections::HashMap;
use std::path::PathBuf;

const PALABRAS: [&str; 9] = ["hola", "casa", "tarde", "sola", "barrio", "luego", "mesa", "calle", "pan"];

fn config(d: usize, vocab: usize) -> serde_json::Value {
    serde_json::json!({"num_mel_bins": 80, "max_source_positions": 1500, "d_model": d, "encoder_attention_heads": 2, "encoder_layers": 1, "vocab_size": vocab, "max_target_positions": 24, "decoder_attention_heads": 2, "decoder_layers": 1})
}

/// La carpeta de un modelo completo, como queda al bajarlo.
pub fn de_mentira(en: &Path) -> PathBuf {
    std::fs::create_dir_all(en).unwrap();
    let ordenes = ["<|endoftext|>", "<|startoftranscript|>", "<|en|>", "<|es|>", "<|transcribe|>", "<|nospeech|>", "<|notimestamps|>"].map(String::from);
    let todas: Vec<String> = PALABRAS.iter().map(|p| p.to_string()).chain(ordenes.clone()).chain((0..=1500).map(|i| format!("<|{:.2}|>", i as f64 * 0.02))).collect();
    let vocab: HashMap<&str, usize> = todas.iter().enumerate().map(|(i, t)| (t.as_str(), i)).collect();
    let anadidas: Vec<serde_json::Value> = todas.iter().enumerate().skip(PALABRAS.len()).map(|(i, t)| serde_json::json!({"id": i, "content": t, "single_word": false, "lstrip": false, "rstrip": false, "normalized": false, "special": true})).collect();
    let t = serde_json::json!({"version": "1.0", "truncation": null, "padding": null, "added_tokens": anadidas, "normalizer": null, "pre_tokenizer": {"type": "Whitespace"}, "post_processor": null, "decoder": null,
        "model": {"type": "WordLevel", "vocab": vocab, "unk_token": "pan"}});
    std::fs::write(en.join("tokenizer.json"), t.to_string()).unwrap();
    std::fs::write(en.join("config.json"), config(16, todas.len()).to_string()).unwrap();
    std::fs::write(en.join("generation_config.json"), r#"{"suppress_tokens": [8], "begin_suppress_tokens": [9]}"#).unwrap();
    let mapa = VarMap::new();
    Whisper::load(&VarBuilder::from_varmap(&mapa, DType::F32, &Device::Cpu), serde_json::from_value(config(16, todas.len())).unwrap()).unwrap();
    // pesos al azar, siempre los mismos; las palabras van de dos en dos, opuestas y más fuertes que los tiempos: así siempre escribe algo
    let mut pesos: Vec<(String, candle_core::Var)> = mapa.data().lock().unwrap().iter().map(|(k, v)| (k.clone(), v.clone())).collect();
    pesos.sort_by(|a, b| a.0.cmp(&b.0));
    let mut n = 7u64;
    for (k, v) in pesos {
        let d = *v.dims().last().unwrap();
        let mut x: Vec<f32> = (0..v.elem_count()).map(|_| { n = n.wrapping_mul(6364136223846793005).wrapping_add(1442695040888963407); (n >> 40) as f32 / (1u64 << 23) as f32 - 1.0 }).collect();
        if k.contains("embed_tokens") {
            for (i, w) in x.iter_mut().enumerate() {
                *w *= if i / d < 8 { 0.9 } else { 0.35 };
            }
            for i in 0..4 * d {
                x[4 * d + i] = -x[i];
            }
        }
        v.set(&Tensor::from_vec(x, v.dims(), &Device::Cpu).unwrap()).unwrap();
    }
    mapa.save(en.join("model.safetensors")).unwrap();
    en.to_path_buf()
}

#[test]
fn el_motor_entero_con_un_modelo_de_mentira() {
    let d = de_mentira(&std::env::temp_dir().join(format!("ragis-whisper-{}", std::process::id())));
    let mut m = Motor::abrir(&d).unwrap();
    assert_eq!((m.fichas.fin, m.fichas.tiempo, m.fichas.idiomas.len(), m.fichas.callar.as_slice()), (9, 16, 2, &[8][..]));
    let x: Vec<f32> = (0..16_000 * 7).map(|i| 0.2 * (i as f32 * 0.31).sin() * (i as f32 * 0.0007).sin()).collect();
    let mut idioma = String::new();
    let o = m.ventana(&x, &mut idioma, &|| false).unwrap();
    assert!(["es", "en"].contains(&idioma.as_str()) && o.avance > 0 && o.avance <= 7000);
    assert!(!o.frases.is_empty() && o.frases.iter().all(|(a, b, t)| a <= b && *b <= 7000 && t.split(' ').all(|p| PALABRAS.contains(&p))), "{:?}", o.frases);
    assert_eq!(m.ventana(&x, &mut idioma, &|| true).unwrap_err(), PARADA);
    assert!(m.ventana(&x, &mut "zz".to_string(), &|| false).unwrap_err().contains("idioma"));
    // si le falta algo, se dice qué
    std::fs::write(d.join("tokenizer.json"), "{}").unwrap();
    assert!(Motor::abrir(&d).is_err());
    std::fs::remove_file(d.join("model.safetensors")).unwrap();
    assert!(Motor::abrir(&d).is_err());
}

/// Cuánto tarda en este equipo un modelo del tamaño del de verdad, con pesos al azar: no hace falta tenerlo. A mano:
/// `cargo test --lib cuanto_tarda -- --ignored --nocapture` (con RAGIS_MEDIR=small, el pequeño).
#[test]
#[ignore]
fn cuanto_tarda() {
    let small = std::env::var("RAGIS_MEDIR").is_ok_and(|x| x == "small");
    let (bandas, d, cabezas, oye, dice, vocab) = if small { (80, 768, 12, 12, 12, 51865) } else { (128, 1280, 20, 32, 4, 51866) };
    let gpu = Device::new_metal(0).unwrap();
    let c: Config = serde_json::from_value(serde_json::json!({"num_mel_bins": bandas, "max_source_positions": 1500, "d_model": d, "encoder_attention_heads": cabezas, "encoder_layers": oye, "vocab_size": vocab, "max_target_positions": 448, "decoder_attention_heads": cabezas, "decoder_layers": dice})).unwrap();
    let mut w = Whisper::load(&VarBuilder::zeros(DType::F32, &gpu), c).unwrap();
    let e = Tensor::zeros((1, bandas, 3000), DType::F32, &gpu).unwrap();
    let salida = Tensor::zeros((d, vocab), DType::F32, &gpu).unwrap();
    for vuelta in 0..3 {
        let t = std::time::Instant::now();
        let oido = w.encoder.forward(&e, true).unwrap();
        oido.i((0, 0, 0)).unwrap().to_scalar::<f32>().unwrap();
        let de_oir = t.elapsed().as_secs_f32();
        let t = std::time::Instant::now();
        // unas 100 palabras en medio minuto de conversación: 150 símbolos
        for n in 3..153u32 {
            let y = w.decoder.forward(&Tensor::arange(0, n, &gpu).unwrap().unsqueeze(0).unwrap(), &oido, n == 3).unwrap();
            y.i((0, n as usize - 1..)).unwrap().matmul(&salida).unwrap().i(0).unwrap().to_vec1::<f32>().unwrap();
        }
        println!("vuelta {vuelta}: oír 30 s, {de_oir:.2} s; escribir 150 símbolos, {:.2} s", t.elapsed().as_secs_f32());
    }
}

/// Deja en RAGIS_DEJAR un modelo de mentira y su lista, para probar la pantalla y la bajada sin el de verdad:
/// `RAGIS_DEJAR=/carpeta cargo test --lib deja_uno -- --ignored`; después, RAGIS_VOZ_MODELOS=/carpeta/lista.json (y RAGIS_VOZ_URL).
#[test]
#[ignore]
fn deja_uno() {
    use sha2::{Digest, Sha256};
    let en = PathBuf::from(std::env::var("RAGIS_DEJAR").unwrap());
    let d = de_mentira(&en.join("prueba/whisper-de-mentira/resolve/1"));
    let archivos: Vec<_> = ["config.json", "generation_config.json", "tokenizer.json", "model.safetensors"]
        .iter()
        .map(|n| {
            let b = std::fs::read(d.join(n)).unwrap();
            let sha: String = if n.ends_with(".json") { String::new() } else { Sha256::digest(&b).iter().map(|x| format!("{x:02x}")).collect() };
            serde_json::json!({"nombre": n, "bytes": b.len(), "sha256": sha})
        })
        .collect();
    let m = serde_json::json!([{"id": "mentira", "nombre": "Whisper de mentira", "para": "Solo para probar RAGIS: escribe palabras al azar.", "licencia": "MIT", "repo": "prueba/whisper-de-mentira", "version": "1", "archivos": archivos}]);
    std::fs::write(en.join("lista.json"), m.to_string()).unwrap();
}
