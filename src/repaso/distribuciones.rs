//! Lo justo de estadística para volver a calcular un valor p: beta y gamma incompletas, y con ellas t, F, χ² y z.

/// Logaritmo de la función gamma (Lanczos).
fn ln_gamma(x: f64) -> f64 {
    const C: [f64; 8] = [676.520_368_121_885_1, -1_259.139_216_722_402_8, 771.323_428_777_653_1, -176.615_029_162_140_6, 12.507_343_278_686_905, -0.138_571_095_265_720_12, 9.984_369_578_019_572e-6, 1.505_632_735_149_311_6e-7];
    if x < 0.5 {
        return (std::f64::consts::PI / (std::f64::consts::PI * x).sin()).ln() - ln_gamma(1.0 - x);
    }
    let x = x - 1.0;
    let t = x + 7.5;
    let s = C.iter().enumerate().fold(0.999_999_999_999_809_9, |s, (i, c)| s + c / (x + i as f64 + 1.0));
    0.5 * (2.0 * std::f64::consts::PI).ln() + (x + 0.5) * t.ln() - t + s.ln()
}

/// Beta incompleta regularizada, por fracción continua (Lentz).
fn beta(a: f64, b: f64, x: f64) -> f64 {
    if x <= 0.0 {
        return 0.0;
    }
    if x >= 1.0 {
        return 1.0;
    }
    if x > (a + 1.0) / (a + b + 2.0) {
        return 1.0 - beta(b, a, 1.0 - x);
    }
    let frente = (ln_gamma(a + b) - ln_gamma(a) - ln_gamma(b) + a * x.ln() + b * (1.0 - x).ln()).exp() / a;
    let no_cero = |v: f64| if v.abs() < 1e-300 { 1e-300 } else { v };
    let (mut c, mut d) = (1.0, 1.0 / no_cero(1.0 - (a + b) * x / (a + 1.0)));
    let mut f = d;
    for m in 1..500 {
        let m = f64::from(m);
        for n in [m * (b - m) * x / ((a + 2.0 * m - 1.0) * (a + 2.0 * m)), -(a + m) * (a + b + m) * x / ((a + 2.0 * m) * (a + 2.0 * m + 1.0))] {
            d = 1.0 / no_cero(1.0 + n * d);
            c = no_cero(1.0 + n / c);
            f *= c * d;
        }
        if (c * d - 1.0).abs() < 1e-14 {
            break;
        }
    }
    frente * f
}

/// Cola superior de la gamma incompleta regularizada.
fn gamma_sup(a: f64, x: f64) -> f64 {
    if x <= 0.0 {
        return 1.0;
    }
    let frente = (a * x.ln() - x - ln_gamma(a)).exp();
    if x < a + 1.0 {
        let (mut s, mut t) = (1.0 / a, 1.0 / a);
        for n in 1..2000 {
            t *= x / (a + f64::from(n));
            s += t;
            if t < s * 1e-15 {
                break;
            }
        }
        return 1.0 - s * frente;
    }
    let (mut b, mut c) = (x + 1.0 - a, 1e300);
    let mut d = 1.0 / b;
    let mut h = d;
    for i in 1..2000 {
        let i = f64::from(i);
        let n = -i * (i - a);
        b += 2.0;
        d = 1.0 / (n * d + b);
        c = b + n / c;
        h *= c * d;
        if (c * d - 1.0).abs() < 1e-15 {
            break;
        }
    }
    frente * h
}

/// Valor p de dos colas de una t.
pub fn p_t(t: f64, gl: f64) -> f64 {
    beta(gl / 2.0, 0.5, gl / (gl + t * t))
}

pub fn p_f(f: f64, a: f64, b: f64) -> f64 {
    if f <= 0.0 { 1.0 } else { beta(b / 2.0, a / 2.0, b / (b + a * f)) }
}

pub fn p_chi(x: f64, gl: f64) -> f64 {
    gamma_sup(gl / 2.0, x / 2.0)
}

/// Valor p de dos colas de una normal.
pub fn p_z(z: f64) -> f64 {
    gamma_sup(0.5, z * z / 2.0)
}

/// Valor p de dos colas de una correlación con `gl` grados de libertad (n − 2).
pub fn p_r(r: f64, gl: f64) -> f64 {
    if r.abs() >= 1.0 { 0.0 } else { p_t(r * (gl / (1.0 - r * r)).sqrt(), gl) }
}

#[cfg(test)]
mod pruebas {
    use super::*;

    /// Los mismos números que da SciPy 1.18.
    #[test]
    fn como_scipy() {
        for (sale, debe) in VALORES {
            assert!((sale() - debe).abs() <= 1e-9 * debe.max(1e-3), "{} en vez de {debe}", sale());
        }
    }

    type Caso = (fn() -> f64, f64);
    const VALORES: &[Caso] = &[
        (|| p_t(2.0, 10.0), 0.073_388_034_770_740_37),
        (|| p_t(-0.31, 3.5), 0.774_124_140_443_962_7),
        (|| p_t(1.55, 235.9), 0.122_482_032_781_566_05),
        (|| p_t(5.2, 8349.0), 2.040_150_763_161_234_2e-07),
        (|| p_f(4.1, 1.0, 45.0), 0.048_841_052_748_955_61),
        (|| p_f(0.7, 3.0, 12.0), 0.569_901_963_645_224_2),
        (|| p_f(2.61, 7.0, 1200.0), 0.011_226_007_598_419_834),
        (|| p_f(3.3, 1.7, 60.2), 0.051_199_812_465_687_03),
        (|| p_chi(3.84, 1.0), 0.050_043_521_248_705_085),
        (|| p_chi(62.2, 3.0), 1.991_122_644_896_511_8e-13),
        (|| p_chi(12.0, 18.0), 0.847_237_493_984_561_2),
        (|| p_chi(210.0, 190.0), 0.152_455_840_373_764_6),
        (|| p_z(1.96), 0.049_995_790_296_440_87),
        (|| p_z(-0.88), 0.378_859_309_553_424_3),
        (|| p_z(3.4), 0.000_673_858_531_353_761_7),
        (|| p_r(0.293, 120.0), 0.001_056_010_980_423_950_8),
        (|| p_r(-0.05, 30.0), 0.785_806_981_582_064_5),
    ];
}
