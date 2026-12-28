//! El modelo de efectos aleatorios: cuánto varían los estudios entre sí (τ²) y con qué intervalo se da la media.
use super::{chi2_sup, t_cuantil, Z95};
use serde::{Deserialize, Serialize};

#[derive(Deserialize, Serialize, Debug, Clone, Copy, PartialEq, Eq, Default)]
#[serde(rename_all = "lowercase")]
pub enum Metodo {
    /// τ² por máxima verosimilitud restringida e intervalo de Knapp-Hartung (t con k − 1 grados de libertad).
    #[default]
    Reml,
    /// τ² de DerSimonian y Laird e intervalo normal: el de muchas revisiones publicadas; con pocos estudios sale corto.
    Dl,
}

impl Metodo {
    pub fn otro(self) -> Metodo {
        if self == Metodo::Reml { Metodo::Dl } else { Metodo::Reml }
    }

    pub fn id(self) -> &'static str {
        if self == Metodo::Reml { "reml" } else { "dl" }
    }

    pub fn desde_id(x: &str) -> Metodo {
        if x == "dl" { Metodo::Dl } else { Metodo::Reml }
    }

    pub fn nombre(self) -> &'static str {
        if self == Metodo::Reml { "REML, Knapp-Hartung" } else { "DerSimonian-Laird" }
    }
}

pub struct Ajuste {
    pub y: f64,
    pub ee: f64,
    /// El error típico sin el ajuste de Knapp-Hartung.
    pub ee_normal: f64,
    pub gl: Option<f64>,
    pub tau2: f64,
    pub q: f64,
}

impl Ajuste {
    pub fn critico(&self) -> f64 {
        self.gl.map_or(Z95, |gl| t_cuantil(0.05, gl))
    }
}

/// Media ponderada con una varianza entre estudios dada: (media, suma de pesos, suma de cuadrados ponderada).
fn media(y: &[f64], v: &[f64], tau2: f64) -> (f64, f64, f64) {
    let w: Vec<f64> = v.iter().map(|vi| 1.0 / (vi + tau2)).collect();
    let sw: f64 = w.iter().sum();
    let m = w.iter().zip(y).map(|(wi, yi)| wi * yi).sum::<f64>() / sw;
    (m, sw, w.iter().zip(y).map(|(wi, yi)| wi * (yi - m).powi(2)).sum())
}

pub fn comun(y: &[f64], v: &[f64]) -> Ajuste {
    let (m, sw, q) = media(y, v, 0.0);
    let ee = (1.0 / sw).sqrt();
    Ajuste { y: m, ee, ee_normal: ee, gl: None, tau2: 0.0, q }
}

/// La misma media con un error típico que no supone independientes las filas de un mismo estudio (Hedges, Tipton y Johnson, 2010):
/// los residuos se suman por estudio, con la corrección m/(m − 1) y una t con m − 1 grados de libertad, como `robust()` de metafor.
/// Devuelve también cuántos estudios distintos hay. Nada si todas las filas son de estudios distintos o todas del mismo.
pub fn robusto(y: &[f64], v: &[f64], a: &Ajuste, estudio: &[usize]) -> Option<(usize, Ajuste)> {
    let mut suma = std::collections::BTreeMap::new();
    let mut sw = 0.0;
    for i in 0..y.len() {
        let w = 1.0 / (v[i] + a.tau2);
        sw += w;
        *suma.entry(estudio[i]).or_insert(0.0) += w * (y[i] - a.y);
    }
    let m = suma.len();
    if m < 2 || m == y.len() {
        return None;
    }
    let gl = m as f64 - 1.0;
    let ee = (suma.values().map(|u: &f64| u * u).sum::<f64>() * m as f64 / gl).sqrt() / sw;
    // con efectos idénticos saldría un intervalo de anchura cero
    (ee > 1e-7 * a.ee_normal).then_some((m, Ajuste { y: a.y, ee, ee_normal: a.ee_normal, gl: Some(gl), tau2: a.tau2, q: a.q }))
}

/// Entre qué valores puede estar τ² (95 %): los que hacen que la Q de los estudios sea la esperable (Viechtbauer, 2007), como
/// `confint()` de metafor.
pub fn perfil_q(y: &[f64], v: &[f64]) -> (f64, f64) {
    let gl = y.len() as f64 - 1.0;
    let limite = |cola: f64| {
        // chi2_sup(Q) crece con τ²: se busca dónde vale `cola`
        let p = |t: f64| chi2_sup(media(y, v, t).2, gl);
        if p(0.0) >= cola {
            return 0.0;
        }
        let mut hi = v.iter().sum::<f64>() / v.len() as f64;
        for _ in 0..200 {
            if p(hi) >= cola {
                break;
            }
            hi *= 2.0;
        }
        let mut lo = 0.0;
        for _ in 0..200 {
            let m = (lo + hi) / 2.0;
            if p(m) < cola { lo = m } else { hi = m }
        }
        hi
    };
    (limite(0.025), limite(0.975))
}

/// τ² por REML con las puntuaciones de Fisher, empezando por el estimador de Hedges, como hace metafor.
fn reml(y: &[f64], v: &[f64]) -> f64 {
    let k = y.len() as f64;
    let my = y.iter().sum::<f64>() / k;
    let mv = v.iter().sum::<f64>() / k;
    let mut t = (y.iter().map(|x| (x - my).powi(2)).sum::<f64>() / (k - 1.0) - mv).max(0.0);
    for _ in 0..1000 {
        let w: Vec<f64> = v.iter().map(|vi| 1.0 / (vi + t)).collect();
        let suma = |p: i32| w.iter().map(|x| x.powi(p)).sum::<f64>();
        let (s1, s2, s3) = (suma(1), suma(2), suma(3));
        let m = w.iter().zip(y).map(|(wi, yi)| wi * yi).sum::<f64>() / s1;
        // y'PPy, tr(P) y tr(PP) cuando solo se estima la media
        let ypp = w.iter().zip(y).map(|(wi, yi)| (wi * (yi - m)).powi(2)).sum::<f64>();
        let mut paso = (ypp - (s1 - s2 / s1)) / (s2 - 2.0 * s3 / s1 + (s2 / s1).powi(2));
        while t + paso < 0.0 {
            paso /= 2.0;
        }
        t += paso;
        if paso.abs() < 1e-12 * mv.max(1e-12) {
            break;
        }
    }
    if t < 1e-8 * mv { 0.0 } else { t }
}

pub fn ajustar(y: &[f64], v: &[f64], metodo: Metodo) -> Ajuste {
    let gl = y.len() as f64 - 1.0;
    let c = comun(y, v);
    let tau2 = match metodo {
        Metodo::Reml => reml(y, v),
        Metodo::Dl => {
            let sw: f64 = v.iter().map(|vi| 1.0 / vi).sum();
            ((c.q - gl) / (sw - v.iter().map(|vi| 1.0 / (vi * vi)).sum::<f64>() / sw)).max(0.0)
        }
    };
    let (m, sw, resto) = media(y, v, tau2);
    let ee_normal = (1.0 / sw).sqrt();
    // con efectos idénticos el ajuste daría un intervalo de anchura cero: se deja el normal
    let ajuste = (resto / gl).sqrt();
    if metodo == Metodo::Reml && ajuste > 1e-7 {
        return Ajuste { y: m, ee: ee_normal * ajuste, ee_normal, gl: Some(gl), tau2, q: c.q };
    }
    Ajuste { y: m, ee: ee_normal, ee_normal, gl: None, tau2, q: c.q }
}
