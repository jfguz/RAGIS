//! Por qué difieren los estudios: por grupos (cada uno con su media, y la prueba de si las medias difieren) o según una cifra de
//! cada estudio (metarregresión con una variable). Son comparaciones entre estudios, no entre personas: orientan, no demuestran.
use super::modelo::{ajustar, comun, Metodo};
use super::{chi2_sup, combinado, mostrar, p_normal, t_bilateral, t_cuantil, Combinado, Z95};
use serde::Serialize;

#[derive(Serialize, Debug, Clone)]
pub struct Grupo {
    pub nombre: String,
    pub k: usize,
    pub efecto: Combinado,
    pub tau2: f64,
    /// Qué estudios son, por su puesto entre los que entran.
    pub cuales: Vec<usize>,
}

#[derive(Serialize, Debug, Clone)]
pub struct Subgrupos {
    pub grupos: Vec<Grupo>,
    /// Entran en el conjunto, pero no se dijo de qué grupo son.
    pub sin_grupo: Vec<usize>,
    pub q: f64,
    pub gl: f64,
    pub p: f64,
}

/// τ² propio en cada grupo, y las medias se comparan con su error típico sin ajustar: lo mismo que hace RevMan y que
/// recomienda metafor para comparar metaanálisis independientes.
pub fn por_grupos(medida: &str, metodo: Metodo, y: &[f64], v: &[f64], grupo: &[&str]) -> Option<Subgrupos> {
    let mut grupos: Vec<(String, &str, Vec<usize>)> = vec![];
    let mut sin_grupo = vec![];
    for (i, g) in grupo.iter().map(|g| g.trim()).enumerate() {
        let clave = crate::texto::normalizar(g);
        if g.is_empty() {
            sin_grupo.push(i);
        } else if let Some(x) = grupos.iter_mut().find(|x| x.0 == clave) {
            x.2.push(i);
        } else {
            grupos.push((clave, g, vec![i]));
        }
    }
    if grupos.len() < 2 {
        return None;
    }
    let (mut medias, mut varianzas, mut sal) = (vec![], vec![], vec![]);
    for (_, nombre, cuales) in grupos {
        let de = |t: &[f64]| cuales.iter().map(|&i| t[i]).collect::<Vec<f64>>();
        let (yg, vg) = (de(y), de(v));
        let a = if cuales.len() < 2 { comun(&yg, &vg) } else { ajustar(&yg, &vg, metodo) };
        medias.push(a.y);
        varianzas.push(a.ee_normal * a.ee_normal);
        sal.push(Grupo { nombre: nombre.into(), k: cuales.len(), efecto: combinado(medida, &a), tau2: a.tau2, cuales });
    }
    let (q, gl) = (comun(&medias, &varianzas).q, (sal.len() - 1) as f64);
    Some(Subgrupos { grupos: sal, sin_grupo, q, gl, p: chi2_sup(q, gl) })
}

#[derive(Serialize, Debug, Clone)]
pub struct Regresion {
    pub k: usize,
    /// Cuánto cambia el efecto por cada unidad más, en la escala de análisis (z de Fisher, logaritmo).
    pub b: f64,
    pub ee: f64,
    pub li: f64,
    pub ls: f64,
    pub gl: Option<f64>,
    pub p: f64,
    pub constante: f64,
    /// Lo que queda sin explicar, y qué parte de lo que variaban los estudios explica.
    pub tau2: f64,
    pub r2: Option<f64>,
    /// Los puntos de la recta y su intervalo: (valor, efecto, inferior, superior), en la escala de presentación.
    pub recta: Vec<(f64, f64, f64, f64)>,
    pub puntos: Vec<(f64, usize)>,
}

type M2 = [[f64; 2]; 2];

fn por(a: &M2, b: &M2) -> M2 {
    [0, 1].map(|i| [0, 1].map(|j| a[i][0] * b[0][j] + a[i][1] * b[1][j]))
}

fn traza(a: &M2) -> f64 {
    a[0][0] + a[1][1]
}

/// X'W^pX y la inversa de X'WX con X = [1, x].
fn momentos(x: &[f64], w: &[f64], p: i32) -> M2 {
    let s = |k: i32| w.iter().zip(x).map(|(w, x)| w.powi(p) * x.powi(k)).sum::<f64>();
    let (a, b, c) = (s(0), s(1), s(2));
    [[a, b], [b, c]]
}

fn inversa(m: &M2) -> M2 {
    let d = m[0][0] * m[1][1] - m[0][1] * m[1][0];
    [[m[1][1] / d, -m[0][1] / d], [-m[1][0] / d, m[0][0] / d]]
}

/// Con un τ² dado: los dos coeficientes, su covarianza sin ajustar y los pesos.
fn recta(y: &[f64], v: &[f64], x: &[f64], tau2: f64) -> ([f64; 2], M2, Vec<f64>) {
    let w: Vec<f64> = v.iter().map(|vi| 1.0 / (vi + tau2)).collect();
    let m = inversa(&momentos(x, &w, 1));
    let (a, b) = (w.iter().zip(y).map(|(w, y)| w * y).sum::<f64>(), w.iter().zip(y).zip(x).map(|((w, y), x)| w * y * x).sum::<f64>());
    ([m[0][0] * a + m[0][1] * b, m[1][0] * a + m[1][1] * b], m, w)
}

fn restos(y: &[f64], x: &[f64], b: &[f64; 2]) -> Vec<f64> {
    y.iter().zip(x).map(|(y, x)| y - b[0] - b[1] * x).collect()
}

fn tau2_de(y: &[f64], v: &[f64], x: &[f64], metodo: Metodo) -> f64 {
    let gl = y.len() as f64 - 2.0;
    let mv = v.iter().sum::<f64>() / v.len() as f64;
    // tr(P) y tr(PP), con P = W − WX(X'WX)⁻¹X'W
    let trazas = |m: &M2, w: &[f64]| {
        let (s2, s3) = (por(m, &momentos(x, w, 2)), por(m, &momentos(x, w, 3)));
        (w.iter().sum::<f64>() - traza(&s2), w.iter().map(|w| w * w).sum::<f64>() - 2.0 * traza(&s3) + traza(&por(&s2, &s2)))
    };
    if metodo == Metodo::Dl {
        let (b, m, w) = recta(y, v, x, 0.0);
        let q: f64 = restos(y, x, &b).iter().zip(&w).map(|(r, w)| w * r * r).sum();
        return ((q - gl) / trazas(&m, &w).0).max(0.0);
    }
    let (b, ..) = recta(y, &vec![1.0; y.len()], x, 0.0);
    let mut t = (restos(y, x, &b).iter().map(|r| r * r).sum::<f64>() / gl - mv).max(0.0);
    for _ in 0..1000 {
        let (b, m, w) = recta(y, v, x, t);
        let (p, pp) = trazas(&m, &w);
        let ypp: f64 = restos(y, x, &b).iter().zip(&w).map(|(r, w)| (w * r).powi(2)).sum();
        let mut paso = (ypp - p) / pp;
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

/// Metarregresión con una variable. Hacen falta al menos cuatro estudios con su cifra, y que no sea la misma en todos.
pub fn segun(medida: &str, metodo: Metodo, y: &[f64], v: &[f64], cifra: &[Option<f64>]) -> Option<Regresion> {
    let cuales: Vec<usize> = (0..y.len()).filter(|&i| cifra[i].is_some_and(f64::is_finite)).collect();
    let k = cuales.len();
    let de = |t: &[f64]| cuales.iter().map(|&i| t[i]).collect::<Vec<f64>>();
    let (y, v, xs): (Vec<f64>, Vec<f64>, Vec<f64>) = (de(y), de(v), cuales.iter().filter_map(|&i| cifra[i]).collect());
    let (lo, hi) = (xs.iter().copied().fold(f64::MAX, f64::min), xs.iter().copied().fold(f64::MIN, f64::max));
    if k < 4 || hi - lo < 1e-9 * hi.abs().max(1.0) {
        return None;
    }
    // centrada y en unidades de su recorrido: con años como 2015 la cuenta pierde cifras
    let (medio, ancho) = (xs.iter().sum::<f64>() / k as f64, hi - lo);
    let x: Vec<f64> = xs.iter().map(|x| (x - medio) / ancho).collect();
    let tau2 = tau2_de(&y, &v, &x, metodo);
    let (b, m, w) = recta(&y, &v, &x, tau2);
    let gl = k as f64 - 2.0;
    let s2 = restos(&y, &x, &b).iter().zip(&w).map(|(r, w)| w * r * r).sum::<f64>() / gl;
    let hartung = metodo == Metodo::Reml && s2 > 1e-14;
    let (escala, gl) = if hartung { (s2, Some(gl)) } else { (1.0, None) };
    let c = gl.map_or(Z95, |gl| t_cuantil(0.05, gl));
    let ee = (escala * m[1][1]).sqrt();
    let t = b[1] / ee;
    let recta = (0..=24)
        .map(|i| {
            let real = lo + ancho * i as f64 / 24.0;
            let x = (real - medio) / ancho;
            let (e, s) = (b[0] + b[1] * x, (escala * (m[0][0] + 2.0 * x * m[0][1] + x * x * m[1][1])).sqrt());
            (real, mostrar(medida, e), mostrar(medida, e - c * s), mostrar(medida, e + c * s))
        })
        .collect();
    let sin = ajustar(&y, &v, metodo).tau2;
    Some(Regresion {
        k,
        b: b[1] / ancho,
        ee: ee / ancho,
        li: (b[1] - c * ee) / ancho,
        ls: (b[1] + c * ee) / ancho,
        gl,
        p: gl.map_or_else(|| p_normal(t), |gl| t_bilateral(t, gl)),
        constante: b[0] - b[1] * medio / ancho,
        tau2,
        r2: (sin > 0.0).then(|| (100.0 * (sin - tau2) / sin).max(0.0)),
        recta,
        puntos: xs.into_iter().zip(cuales).collect(),
    })
}
