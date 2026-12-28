use super::reglas::{aplicar, atascada, en_logaritmo, partir, Fichas};
use super::*;
use crate::entrevistas::audio;

/// 0-9 palabras; 10 fin; 11 inicio; 12-13 idiomas; 14 escribir; 15 nadie habla; 16 sin tiempos; 17… los tiempos.
fn fichas() -> Fichas {
    Fichas { fin: 10, inicio: 11, idiomas: vec![("es".into(), 12), ("en".into(), 13)], escribir: 14, sin_voz: 15, sin_tiempos: 16, tiempo: 17, callar: vec![3], callar_inicio: vec![4] }
}

/// Qué puede seguir, si todas las palabras son igual de probables y los tiempos muy improbables.
fn puede(dichas: &[u32], tiempos: f32) -> Vec<u32> {
    let mut l = vec![0.0f32; 17 + 1501];
    l[17..].fill(tiempos);
    aplicar(&mut l, dichas, &fichas());
    (0..l.len() as u32).filter(|i| l[*i as usize].is_finite()).collect()
}

#[test]
fn las_reglas_de_los_tiempos() {
    // se empieza por un tiempo del primer segundo
    assert_eq!(puede(&[], -20.0), (17..=67).collect::<Vec<_>>());
    // tras el primero, palabras; nunca las calladas ni las órdenes
    assert_eq!(puede(&[17], -20.0), [0, 1, 2, 4, 5, 6, 7, 8, 9, 10]);
    // tras las palabras, más palabras o un tiempo posterior
    let v = puede(&[27, 1, 2], -20.0);
    assert!(v.contains(&0) && v.contains(&10) && !v.contains(&27) && v.contains(&28) && !v.contains(&3));
    // tras el tiempo que cierra, otro tiempo desde ese mismo, o el fin
    assert_eq!(puede(&[17, 1, 57], -20.0)[..3], [10, 57, 58]);
    assert_eq!(puede(&[17, 1, 57, 57], -20.0), [0, 1, 2, 4, 5, 6, 7, 8, 9, 10]);
    // si los tiempos suman más que la mejor palabra, toca tiempo
    assert_eq!(puede(&[17, 1, 2], -1.0)[0], 18);
    let p = en_logaritmo(&[0.0, 0.0, f32::NEG_INFINITY]);
    assert!((p[0] + std::f32::consts::LN_2).abs() < 1e-6 && p[2] == f32::NEG_INFINITY);
}

#[test]
fn las_frases_de_una_ventana() {
    let f = fichas();
    // dos frases cerradas y una a medias: la ventana siguiente empieza donde acabó la segunda
    assert_eq!(partir(&[17, 1, 2, 67, 67, 4, 117, 117, 5, 6], &f, 30_000), (vec![(0, 1000, vec![1, 2]), (1000, 2000, vec![4])], 2000));
    // cerrada del todo: detrás no habla nadie
    assert_eq!(partir(&[17, 1, 67, 72, 2, 117], &f, 30_000), (vec![(0, 1000, vec![1]), (1100, 2000, vec![2])], 30_000));
    // una sola frase, con su final y sin él
    assert_eq!(partir(&[27, 1, 2, 117], &f, 8000), (vec![(200, 2000, vec![1, 2])], 8000));
    assert_eq!(partir(&[17, 1, 2], &f, 8000), (vec![(0, 8000, vec![1, 2])], 8000));
    assert_eq!((partir(&[], &f, 8000), partir(&[17, 17], &f, 8000).0), ((vec![], 8000), vec![]));
    assert!(atascada(&"y entonces me dijo ".repeat(9)) && !atascada("Pues mira, yo creo que lo que más echo de menos es el ruido de la fábrica por la mañana."));
}

/// Los valores de los filtros que publica OpenAI (`mel_80`), y un tono en su banda.
#[test]
fn el_espectro_es_el_de_whisper() {
    let b = espectro::bandas(80);
    assert_eq!(b.len(), 80 * 201);
    assert!((b[1] - 0.024_862_59).abs() < 1e-6, "{}", b[1]);
    let tono: Vec<f32> = (0..RITMO * 5).map(|i| 0.4 * (2.0 * std::f32::consts::PI * 1000.0 * i as f32 / RITMO as f32).sin()).collect();
    let e = espectro::espectro(&tono, &b);
    assert_eq!(e.len(), 80 * 3000);
    let alta = |q: usize| (0..80).max_by(|x, y| e[x * 3000 + q].total_cmp(&e[y * 3000 + q])).unwrap();
    // 1 000 Hz son 15 en esa escala, de 45,2: la banda 26
    let mejor = (0..80).max_by(|x, y| b[x * 201 + 25].total_cmp(&b[y * 201 + 25])).unwrap();
    assert_eq!((alta(100), alta(400)), (mejor, mejor));
    let (alto, bajo) = (e.iter().copied().fold(f32::MIN, f32::max), e.iter().copied().fold(f32::MAX, f32::min));
    // ocho órdenes de magnitud como mucho entre lo más alto y lo más bajo, y ahí está el silencio del final
    assert!((alto - bajo - 2.0).abs() < 1e-3 && (e[40 * 3000 + 2000] - bajo).abs() < 1e-6, "{alto} {bajo}");
}

/// Uno que «oye» un pitido en cada segundo en que suena algo.
struct DeMentira {
    ventanas: Vec<usize>,
    atascado: bool,
}

impl Oye for DeMentira {
    fn ventana(&mut self, x: &[f32], idioma: &mut String, parar: &dyn Fn() -> bool) -> Result<Oido, String> {
        if parar() {
            return Err(PARADA.into());
        }
        self.ventanas.push(x.len());
        *idioma = "es".into();
        if self.atascado {
            return Ok(Oido { frases: (0..10).map(|i| (i * 1000, i * 1000 + 900, "Eso es.".into())).collect(), avance: 0, dudosa: true, sin_voz: false });
        }
        let suena: Vec<i64> = x.chunks(RITMO).enumerate().filter(|(_, s)| volumen(s) > 0.05).map(|(i, _)| i as i64).collect();
        let mut frases: Vec<(i64, i64, String)> = suena.iter().map(|i| (i * 1000, i * 1000 + 1000, format!("pitido {i}"))).collect();
        if suena.is_empty() {
            frases.push((0, 99_000, "¡Gracias por ver el video!".into()));
        }
        Ok(Oido { avance: suena.last().map_or(0, |i| (i + 1) * 1000), sin_voz: suena.is_empty(), frases, dudosa: false })
    }
}

fn archivo(nombre: &str, segundos: &[(f32, bool)]) -> std::path::PathBuf {
    let x: Vec<f32> = segundos.iter().flat_map(|(s, suena)| (0..(s * 16000.0) as usize).map(|i| if *suena { 0.3 * (i as f32 * 0.2).sin() } else { 0.0 }).collect::<Vec<_>>()).collect();
    let r = std::env::temp_dir().join(format!("ragis-voz-{}-{nombre}.wav", std::process::id()));
    std::fs::write(&r, audio::pruebas::wav(16000, 1, &x)).unwrap();
    r
}

#[test]
fn recorre_el_audio_sin_saltarse_voz_ni_perder_la_cuenta() {
    // 5 s de silencio, 2 de voz, 70 de silencio, 40 de voz, 3 de silencio
    let r = archivo("largo", &[(5.0, false), (2.0, true), (70.0, false), (40.0, true), (3.0, false)]);
    let m = audio::medir(&r, |_| true).unwrap();
    assert_eq!(m.ms, 120_000);
    let (mut oye, mut va) = (DeMentira { ventanas: vec![], atascado: false }, vec![]);
    let h = a_texto(&mut Audio::abrir(&r).unwrap(), m.fuerte, "", &mut oye, &mut |x| { va.push(x); true }, &|| false).unwrap();
    assert_eq!((h.idioma.as_str(), h.quitadas, h.rotos), ("es", 0, 0));
    // la voz está entre 5 y 7 s y entre 77 y 117 s: ninguna frase fuera, y ningún segundo sin la suya
    let dentro = |t: i64| (4700..7000).contains(&t) || (76_600..117_000).contains(&t);
    assert!(h.frases.iter().all(|f| dentro(f.inicio) && f.fin <= 118_000), "{:?}", h.frases);
    assert!((78..117).all(|s| h.frases.iter().any(|f| f.inicio <= s * 1000 && f.fin >= s * 1000)));
    assert!(h.frases.windows(2).all(|p| p[1].inicio >= p[0].inicio) && h.silencio > 70_000 && oye.ventanas.len() <= 4, "{} {:?}", h.silencio, oye.ventanas);
    assert!(va.windows(2).all(|p| p[1] >= p[0]));
    // parar: antes de empezar y a mitad
    let para = |n: usize| { let mut k = 0; a_texto(&mut Audio::abrir(&r).unwrap(), m.fuerte, "es", &mut DeMentira { ventanas: vec![], atascado: false }, &mut |_| { k += 1; k <= n }, &|| false) };
    assert_eq!((para(0), para(2)), (Err(PARADA.into()), Err(PARADA.into())));
    assert_eq!(a_texto(&mut Audio::abrir(&r).unwrap(), m.fuerte, "es", &mut oye, &mut |_| true, &|| true), Err(PARADA.into()));
}

#[test]
fn ni_se_atasca_ni_inventa() {
    let r = archivo("atasco", &[(65.0, true)]);
    let h = a_texto(&mut Audio::abrir(&r).unwrap(), 0.2, "es", &mut DeMentira { ventanas: vec![], atascado: true }, &mut |_| true, &|| false).unwrap();
    assert_eq!((h.frases.len(), h.quitadas, h.dudas.len()), (3, 27, 3));
    // suena algo que no es voz: no hay frases
    let r = archivo("zumbido", &[(3.0, true)]);
    let bajo = a_texto(&mut Audio::abrir(&r).unwrap(), 90.0, "es", &mut DeMentira { ventanas: vec![], atascado: false }, &mut |_| true, &|| false).unwrap();
    assert_eq!((bajo.frases.len(), bajo.silencio), (0, 3000));
}
