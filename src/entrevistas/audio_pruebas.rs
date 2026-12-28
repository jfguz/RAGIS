use super::*;
use std::f32::consts::PI;

fn tono(ritmo: usize, hz: f32, segundos: f32) -> Vec<f32> {
    (0..(ritmo as f32 * segundos) as usize).map(|i| 0.5 * (2.0 * PI * hz * i as f32 / ritmo as f32).sin()).collect()
}

/// Un .wav de 16 bits.
pub fn wav(ritmo: usize, canales: usize, x: &[f32]) -> Vec<u8> {
    let datos: Vec<u8> = x.iter().flat_map(|v| vec![(v.clamp(-1.0, 1.0) * 32767.0) as i16; canales]).flat_map(i16::to_le_bytes).collect();
    let mut b = b"RIFF".to_vec();
    b.extend((36 + datos.len() as u32).to_le_bytes());
    b.extend(b"WAVEfmt ");
    b.extend(16u32.to_le_bytes());
    for v in [1u16, canales as u16] {
        b.extend(v.to_le_bytes());
    }
    b.extend((ritmo as u32).to_le_bytes());
    b.extend(((ritmo * canales * 2) as u32).to_le_bytes());
    b.extend(((canales * 2) as u16).to_le_bytes());
    b.extend(16u16.to_le_bytes());
    b.extend(b"data");
    b.extend((datos.len() as u32).to_le_bytes());
    b.extend(datos);
    b
}

fn en_disco(nombre: &str, b: &[u8]) -> std::path::PathBuf {
    let d = std::env::temp_dir().join(format!("ragis-audio-{}", std::process::id()));
    std::fs::create_dir_all(&d).unwrap();
    let r = d.join(nombre);
    std::fs::write(&r, b).unwrap();
    r
}

/// Cuánto hay de esa frecuencia (Goertzel).
fn cuanto(x: &[f32], hz: f32) -> f32 {
    let (mut re, mut im) = (0.0f64, 0.0f64);
    for (i, v) in x.iter().enumerate() {
        let a = 2.0 * std::f64::consts::PI * hz as f64 * i as f64 / RITMO as f64;
        re += *v as f64 * a.cos();
        im += *v as f64 * a.sin();
    }
    (2.0 * (re * re + im * im).sqrt() / x.len() as f64) as f32
}

#[test]
fn el_remuestreo_deja_la_voz_y_quita_lo_que_no_cabe() {
    for ritmo in [8000, 11025, 16000, 22050, 32000, 44100, 48000, 96000] {
        let mut sale = vec![];
        let mut p = Paso::nuevo(ritmo);
        // en trozos desiguales: no se nota dónde se cortan
        for x in tono(ritmo, 1000.0, 2.0).chunks(997) {
            p.pasar(x, &mut sale);
        }
        p.acabar(&mut sale);
        assert!(sale.len().abs_diff(2 * RITMO) <= 1, "{ritmo}: {}", sale.len());
        let medio = &sale[1600..30400];
        assert!((cuanto(medio, 1000.0) - 0.5).abs() < 0.005, "{ritmo}: {}", cuanto(medio, 1000.0));
        let esperado: Vec<f32> = tono(RITMO, 1000.0, 2.0);
        let peor = medio.iter().zip(&esperado[1600..]).map(|(a, b)| (a - b).abs()).fold(0.0, f32::max);
        assert!(peor < 0.01, "{ritmo}: se separa {peor}");
    }
    // 10 000 Hz no cabe en 16 000 muestras: sin filtro sonaría como 6 000
    let mut sale = vec![];
    Paso::nuevo(44100).pasar(&tono(44100, 10_000.0, 1.0), &mut sale);
    assert!(volumen(&sale[1000..15000]) < 0.001, "{}", volumen(&sale[1000..15000]));
}

#[test]
fn se_lee_por_trozos_y_se_mide() {
    let x: Vec<f32> = [vec![0.0; 22050], tono(22050, 440.0, 1.5)].concat();
    let r = en_disco("tono.wav", &wav(22050, 2, &x));
    let m = medir(&r, |_| true).unwrap();
    assert!((m.ms - 2500).abs() <= 1 && (m.fuerte - 0.3535).abs() < 0.01 && m.rotos == 0, "{m:?}");
    let mut a = Audio::abrir(&r).unwrap();
    let (uno, dos, tres) = (a.leer(16000).unwrap(), a.leer(16000).unwrap(), a.leer(16000).unwrap());
    assert_eq!((uno.len(), dos.len(), tres.len().abs_diff(8000) <= 1), (16000, 16000, true));
    assert!(volumen(&uno[..15000]) < 0.001 && volumen(&dos) > 0.3);
    assert_eq!(medir(&r, |_| false).unwrap_err(), crate::entrevistas::voz::PARADA);
}

#[test]
fn lo_que_no_es_audio_se_dice() {
    let dice = |n: &str, b: &[u8]| medir(&en_disco(n, b), |_| true).unwrap_err();
    assert!(dice("vacio.mp3", b"").contains("vacío"));
    for n in ["texto.mp3", "texto.wav", "texto.m4a", "texto.ogg"] {
        assert!(dice(n, "Esto es un texto y no un audio. ".repeat(400).as_bytes()).contains("no es un audio"), "{n}");
    }
    // una nota de voz de WhatsApp: se dice qué es
    let pagina = |marca: u8, n: u32, granos: u64, que: &[u8]| {
        let mut b = [b"OggS\0".as_slice(), &[marca], &granos.to_le_bytes(), &7u32.to_le_bytes(), &n.to_le_bytes(), &[0; 4], &[1, que.len() as u8], que].concat();
        let suma = b.iter().fold(0u32, |c, x| (0..8).fold(c ^ (*x as u32) << 24, |c, _| if c >> 31 == 1 { c << 1 ^ 0x04c1_1db7 } else { c << 1 }));
        b[22..26].copy_from_slice(&suma.to_le_bytes());
        b
    };
    let cabeza = [b"OpusHead\x01\x01\0\0".as_slice(), &48000u32.to_le_bytes(), &[0; 3]].concat();
    let nota = [pagina(2, 0, 0, &cabeza), pagina(0, 1, 0, b"OpusTags\x01\0\0\0x\0\0\0\0"), pagina(4, 2, 960, &[0xf8, 0xff, 0xfe])].concat();
    assert!(dice("nota.ogg", &nota).contains("WhatsApp"), "{}", dice("nota.ogg", &nota));
    // cortado: vale lo que hay; y con basura por dentro no se rompe
    let b = wav(16000, 1, &tono(16000, 300.0, 3.0));
    assert!((medir(&en_disco("corto.wav", &b[..b.len() / 2]), |_| true).unwrap().ms - 1500).abs() < 20);
    let mut x = 7u64;
    for k in 0..40 {
        let mut c = b.clone();
        for _ in 0..200 {
            x = x.wrapping_mul(6364136223846793005).wrapping_add(1442695040888963407);
            let i = (x >> 33) as usize % c.len().min(if k % 2 == 0 { 60 } else { usize::MAX });
            c[i] = (x >> 20) as u8;
        }
        let _ = medir(&en_disco("basura.wav", &c), |ms| ms < 60_000);
    }
}

/// macOS no escribe .mp3: marcos hechos a mano, en silencio (128 kb/s, 44 100 Hz; 417 octetos y 1 152 muestras cada uno).
#[test]
fn mp3() {
    let marco = [vec![0xff, 0xfb, 0x90, 0xc0], vec![0; 413]].concat();
    let voz = marco.repeat(200);
    let etiqueta = [b"ID3\x03\0\0\0\0\0\x15TIT2\0\0\0\x0b\0\0\0Entrevista".as_slice()].concat();
    for (n, b) in [("solo.mp3", voz.clone()), ("etiqueta.mp3", [etiqueta, voz.clone()].concat()), ("cortado.mp3", voz[100..voz.len() - 100].to_vec())] {
        let m = medir(&en_disco(n, &b), |_| true).unwrap();
        assert!((m.ms - 5224).abs() < 120 && m.fuerte < 0.001, "{n}: {m:?}");
    }
}

/// Con los archivos que fabrica macOS (`say` y `afconvert`): mp3 no, que macOS no lo escribe.
#[cfg(target_os = "macos")]
#[test]
fn m4a_y_lo_que_fabrica_macos() {
    let x: Vec<f32> = [tono(44100, 500.0, 2.0), vec![0.0; 44100], tono(44100, 900.0, 2.0)].concat();
    let de = en_disco("para-convertir.wav", &wav(44100, 1, &x));
    for (n, orden) in [("aac.m4a", ["-f", "m4af", "-d", "aac"]), ("alac.m4a", ["-f", "m4af", "-d", "alac"]), ("flac.flac", ["-f", "flac", "-d", "flac"])] {
        let a = de.with_file_name(n);
        if !std::process::Command::new("/usr/bin/afconvert").args(orden).args([&de, &a]).status().is_ok_and(|s| s.success()) {
            continue;
        }
        let m = medir(&a, |_| true).unwrap();
        assert!((m.ms - 5000).abs() < 120 && m.rotos == 0, "{n}: {m:?}");
        let mut a = Audio::abrir(&a).unwrap();
        let x = a.leer(RITMO * 6).unwrap();
        assert!(cuanto(&x[4800..28800], 500.0) > 0.45 && volumen(&x[36800..44800]) < 0.01 && cuanto(&x[52800..76800], 900.0) > 0.45, "{n}");
    }
}
