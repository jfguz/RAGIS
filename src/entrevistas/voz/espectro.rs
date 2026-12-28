//! Lo que oye Whisper: cuánta fuerza hay en cada tono, cada centésima de segundo (Stevens, Volkmann y Newman, 1937, para la escala de
//! los tonos). Se calcula como en el original de OpenAI: con otras cuentas el modelo entiende peor, sin que se note por qué.
use super::VENTANA;
use rustfft::{num_complex::Complex, FftPlanner};

const CUADRO: usize = 400;
const PASO: usize = 160;
/// Tonos que salen de cada cuadro.
const TONOS: usize = CUADRO / 2 + 1;
pub const CUADROS: usize = VENTANA / PASO;

fn a_mel(hz: f64) -> f64 {
    if hz < 1000.0 { hz * 3.0 / 200.0 } else { 15.0 + (hz / 1000.0).ln() * 27.0 / 6.4f64.ln() }
}

fn a_hz(mel: f64) -> f64 {
    if mel < 15.0 { mel * 200.0 / 3.0 } else { 1000.0 * ((mel - 15.0) * 6.4f64.ln() / 27.0).exp() }
}

/// Cuánto cuenta cada tono en cada una de las `n` bandas: triángulos de la misma área.
pub fn bandas(n: usize) -> Vec<f32> {
    let hz: Vec<f64> = (0..n + 2).map(|i| a_hz(a_mel(8000.0) * i as f64 / (n + 1) as f64)).collect();
    let mut v = Vec::with_capacity(n * TONOS);
    for t in hz.windows(3) {
        for k in 0..TONOS {
            let f = k as f64 * 8000.0 / (TONOS - 1) as f64;
            let sube = (f - t[0]) / (t[1] - t[0]);
            let baja = (t[2] - f) / (t[2] - t[1]);
            v.push((sube.min(baja).max(0.0) * 2.0 / (t[2] - t[0])) as f32);
        }
    }
    v
}

/// `bandas` filas de 3 000 cuadros. Lo que falta hasta los 30 segundos es silencio.
pub fn espectro(x: &[f32], bandas: &[f32]) -> Vec<f32> {
    let n = bandas.len() / TONOS;
    let mut lleno = x[..x.len().min(VENTANA)].to_vec();
    lleno.resize(VENTANA, 0.0);
    // cada cuadro va centrado en su momento: por los bordes, el sonido se refleja
    let medio = CUADRO / 2;
    let en = |i: isize| -> f32 {
        let u = VENTANA as isize - 1;
        lleno[if i < 0 { -i } else if i > u { 2 * u - i } else { i } as usize]
    };
    let ventana: Vec<f32> = (0..CUADRO).map(|i| (0.5 - 0.5 * (2.0 * std::f64::consts::PI * i as f64 / CUADRO as f64).cos()) as f32).collect();
    let fft = FftPlanner::<f32>::new().plan_fft_forward(CUADRO);
    let mut borrador = vec![Complex::default(); fft.get_inplace_scratch_len()];
    let mut sale = vec![0f32; n * CUADROS];
    let mut c = vec![Complex::default(); CUADRO];
    for q in 0..CUADROS {
        for (i, z) in c.iter_mut().enumerate() {
            *z = Complex::new(en((q * PASO + i) as isize - medio as isize) * ventana[i], 0.0);
        }
        fft.process_with_scratch(&mut c, &mut borrador);
        let fuerza: Vec<f32> = c[..TONOS].iter().map(|z| z.norm_sqr()).collect();
        for b in 0..n {
            sale[b * CUADROS + q] = bandas[b * TONOS..(b + 1) * TONOS].iter().zip(&fuerza).map(|(p, f)| p * f).sum::<f32>().max(1e-10).log10();
        }
    }
    let alto = sale.iter().copied().fold(f32::MIN, f32::max) - 8.0;
    sale.iter_mut().for_each(|v| *v = (v.max(alto) + 4.0) / 4.0);
    sale
}
