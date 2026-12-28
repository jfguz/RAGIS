//! Metaanálisis para explorar: efecto común y efectos aleatorios, heterogeneidad (Q, I², τ²), intervalo de predicción,
//! prueba de Egger, sensibilidad quitando cada estudio y gráficos de bosque y de embudo. Los efectos aleatorios se estiman
//! como en el guion de R que se exporta: τ² por REML e intervalo de Knapp-Hartung. DerSimonian-Laird con intervalo normal
//! queda como opción, para repetir revisiones que lo usaron. Las cuentas están comprobadas contra metafor
//! (tests/metafor.rs). Lo que se publica sale de R.
use crate::util::{malo, Res};
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};

mod avisos;
mod bosque;
mod comparar;
pub mod distribuciones;
mod modelo;
pub mod guardados;
mod graficos;
pub use comparar::{Regresion, Subgrupos};
pub use distribuciones::*;
pub use bosque::bosque_svg;
pub use graficos::{burbujas_svg, embudo_svg};
pub use modelo::Metodo;
use modelo::{ajustar, Ajuste};

/// Un estudio. Según `medida`:
/// - "r": `r` y `n` (se usa z de Fisher).
/// - "smd": `d` (d de Cohen) y `n1`, `n2` (se corrige a g de Hedges); o medias, DE y n de dos grupos.
///   Con `corregida`, `d` ya es una g y no se vuelve a corregir.
/// - "md": medias, DE y n de dos grupos; la diferencia queda en los puntos de la escala.
/// - "or" / "rr" / "hr": `estimacion` con `li` y `ls` del IC 95 % (se usa el logaritmo); o tabla 2×2 (`a`,`b`,`c`,`d2`) para OR.
/// - "generico": `estimacion` y `ee` (error estándar), o `li`/`ls`.
#[derive(Deserialize, Serialize, Default, Debug, Clone)]
#[serde(default)]
pub struct Estudio {
    pub nombre: String,
    pub r: Option<f64>,
    pub n: Option<f64>,
    pub d: Option<f64>,
    pub n1: Option<f64>,
    pub n2: Option<f64>,
    pub m1: Option<f64>,
    pub de1: Option<f64>,
    pub m2: Option<f64>,
    pub de2: Option<f64>,
    pub estimacion: Option<f64>,
    pub li: Option<f64>,
    pub ls: Option<f64>,
    pub ee: Option<f64>,
    pub a: Option<f64>,
    pub b: Option<f64>,
    pub c: Option<f64>,
    pub d2: Option<f64>,
    /// El artículo da la g de Hedges: `d` ya lleva la corrección para muestras pequeñas.
    pub corregida: bool,
    /// De qué grupo es, y la cifra con la que se compara (edad media, año…), si se busca por qué difieren.
    pub grupo: String,
    pub moderador: Option<f64>,
    /// De dónde salen los datos, para poder abrir su pasaje.
    pub doc_id: Option<i64>,
    pub pagina: Option<i64>,
    pub cita: String,
}

#[derive(Deserialize, Serialize, Debug, Clone, Default)]
pub struct Entrada {
    pub medida: String,
    pub estudios: Vec<Estudio>,
    #[serde(default)]
    pub titulo: String,
    #[serde(default)]
    pub metodo: Metodo,
    /// Cómo se llama lo que distingue a los grupos («Población») y la cifra («Edad media»). Vacío: no se compara.
    #[serde(default)]
    pub grupo: String,
    #[serde(default)]
    pub moderador: String,
}

/// Efecto en la escala de análisis (yi) y su varianza (vi).
pub fn efecto(medida: &str, e: &Estudio) -> Result<(f64, f64), String> {
    let pos = |x: Option<f64>, que: &str| x.filter(|v| v.is_finite() && *v > 0.0).ok_or_else(|| format!("falta {que} (mayor que 0)"));
    let tamanos = || match (pos(e.n1, "n1")?, pos(e.n2, "n2")?) {
        (a, b) if a < 2.0 || b < 2.0 => Err("cada grupo debe tener 2 personas o más".to_string()),
        x => Ok(x),
    };
    let medias = || Ok::<_, String>(((e.m1.ok_or("falta la media 1")?, pos(e.de1, "DE 1")?), (e.m2.ok_or("falta la media 2")?, pos(e.de2, "DE 2")?)));
    match medida {
        "r" => {
            let r = e.r.filter(|r| r.abs() < 1.0).ok_or("falta r (entre −1 y 1)")?;
            let n = pos(e.n, "n")?;
            if n <= 3.0 {
                return Err("n debe ser mayor que 3".into());
            }
            Ok((r.atanh(), 1.0 / (n - 3.0)))
        }
        "smd" => {
            let (n1, n2) = tamanos()?;
            let d = match e.d {
                Some(d) => d,
                None => {
                    e.m1.ok_or("falta d o las medias")?;
                    let ((m1, s1), (m2, s2)) = medias()?;
                    let sp = (((n1 - 1.0) * s1 * s1 + (n2 - 1.0) * s2 * s2) / (n1 + n2 - 2.0)).sqrt();
                    (m1 - m2) / sp
                }
            };
            let gl = n1 + n2 - 2.0;
            // corrección de Hedges exacta (la misma que metafor): Γ(gl/2) / (√(gl/2) · Γ((gl−1)/2))
            let j = (ln_gamma(gl / 2.0) - (gl / 2.0).ln() / 2.0 - ln_gamma((gl - 1.0) / 2.0)).exp();
            let g = if e.corregida && e.d.is_some() { d } else { j * d };
            let v = (n1 + n2) / (n1 * n2) + g * g / (2.0 * (n1 + n2));
            Ok((g, v))
        }
        "md" => {
            let ((n1, n2), ((m1, s1), (m2, s2))) = (tamanos()?, medias()?);
            Ok((m1 - m2, s1 * s1 / n1 + s2 * s2 / n2))
        }
        "or" | "rr" | "hr" => {
            if let (Some(a), Some(b), Some(c), Some(d)) = (e.a, e.b, e.c, e.d2) {
                if [a, b, c, d].iter().any(|x| !x.is_finite() || *x < 0.0) {
                    return Err("las celdas de la tabla 2×2 no pueden ser negativas".into());
                }
                // corrección de 0,5 si hay celdas en cero
                let k = if a == 0.0 || b == 0.0 || c == 0.0 || d == 0.0 { 0.5 } else { 0.0 };
                let (a, b, c, d) = (a + k, b + k, c + k, d + k);
                if medida == "or" {
                    return Ok(((a * d / (b * c)).ln(), 1.0 / a + 1.0 / b + 1.0 / c + 1.0 / d));
                }
                if medida == "rr" {
                    // riesgo relativo: (a/(a+b)) / (c/(c+d))
                    return Ok((((a / (a + b)) / (c / (c + d))).ln(), 1.0 / a - 1.0 / (a + b) + 1.0 / c - 1.0 / (c + d)));
                }
            }
            let est = pos(e.estimacion, "la estimación")?;
            let (li, ls) = (pos(e.li, "el límite inferior")?, pos(e.ls, "el límite superior")?);
            if li >= ls || est < li || est > ls {
                return Err("el intervalo no contiene la estimación".into());
            }
            let ee = (ls.ln() - li.ln()) / (2.0 * Z95);
            Ok((est.ln(), ee * ee))
        }
        "generico" => {
            let est = e.estimacion.ok_or("falta la estimación")?;
            let ee = match (e.ee, e.li, e.ls) {
                (Some(ee), _, _) if ee > 0.0 => ee,
                (Some(0.0), _, _) => return Err("el error estándar es 0 (varianza cero): no se puede ponderar; metafor también lo rechaza".into()),
                (_, Some(li), Some(ls)) if est < li || est > ls => return Err("el intervalo no contiene la estimación".into()),
                (_, Some(li), Some(ls)) if ls > li => (ls - li) / (2.0 * Z95),
                _ => return Err("falta el error estándar o el intervalo".into()),
            };
            Ok((est, ee * ee))
        }
        _ => Err(format!("medida desconocida: {medida}")),
    }
}

/// De la escala de análisis a la de presentación (r desde z; OR/RR/HR desde el logaritmo).
pub fn mostrar(medida: &str, y: f64) -> f64 {
    match medida {
        "r" => y.tanh(),
        "or" | "rr" | "hr" => y.exp(),
        _ => y,
    }
}

pub fn nombre_medida(medida: &str) -> &'static str {
    match medida {
        "r" => "r",
        "smd" => "g de Hedges",
        "md" => "Diferencia de medias",
        "or" => "OR",
        "rr" => "RR",
        "hr" => "HR",
        _ => "Efecto",
    }
}

#[derive(Serialize, Debug, Clone)]
pub struct Combinado {
    pub estimacion: f64,
    pub li: f64,
    pub ls: f64,
    pub ee: f64,
    /// z, o t si el intervalo es el de Knapp-Hartung (entonces `gl` trae sus grados de libertad).
    pub z: f64,
    pub gl: Option<f64>,
    pub p: f64,
}

#[derive(Serialize, Debug, Clone)]
pub struct Resultado {
    pub medida: String,
    pub metodo: Metodo,
    pub k: usize,
    pub fijo: Combinado,
    pub aleatorio: Combinado,
    /// El mismo análisis con el otro método, para ver si la conclusión depende de él.
    pub otro: Combinado,
    /// Si hay varias filas de un mismo estudio: de cuántos distintos son, y la media con la varianza robusta por estudio.
    pub robusto: Option<(usize, Combinado)>,
    /// Knapp-Hartung da un intervalo más estrecho que el normal: pasa cuando los estudios se parecen más de lo esperable.
    pub mas_estrecho: bool,
    pub q: f64,
    pub gl: f64,
    pub p_q: f64,
    pub i2: f64,
    /// Entre qué valores puede estar I² (95 %, por el perfil de Q): con pocos estudios, casi cualquiera. Nada si los estudios se
    /// parecen más de lo que cabe esperar: el intervalo sale vacío.
    pub i2_ic: Option<(f64, f64)>,
    pub tau2: f64,
    pub prediccion: Option<(f64, f64)>,
    pub egger: Option<Value>,
    pub estudios: Vec<Value>,
    pub descartados: Vec<Value>,
    pub sin_uno: Vec<Value>,
    pub subgrupos: Option<Subgrupos>,
    pub regresion: Option<Regresion>,
    /// Lo que conviene mirar antes de fiarse: estudios repetidos, cifras que no cuadran.
    pub avisos: Vec<String>,
}

fn combinado(medida: &str, a: &Ajuste) -> Combinado {
    let (y, ee, z, c) = (a.y, a.ee, a.y / a.ee, a.critico());
    Combinado { estimacion: mostrar(medida, y), li: mostrar(medida, y - c * ee), ls: mostrar(medida, y + c * ee), ee, z, gl: a.gl, p: a.gl.map_or_else(|| p_normal(z), |gl| t_bilateral(z, gl)) }
}

/// Prueba de Egger: regresión de y/ee sobre 1/ee; el intercepto mide la asimetría del embudo.
fn egger(y: &[f64], v: &[f64]) -> Option<Value> {
    let k = y.len();
    if k < 3 {
        return None;
    }
    let xs: Vec<f64> = v.iter().map(|vi| 1.0 / vi.sqrt()).collect();
    let ys: Vec<f64> = y.iter().zip(v).map(|(yi, vi)| yi / vi.sqrt()).collect();
    let mx = xs.iter().sum::<f64>() / k as f64;
    let my = ys.iter().sum::<f64>() / k as f64;
    let sxx: f64 = xs.iter().map(|x| (x - mx).powi(2)).sum();
    // con la misma precisión no hay recta; con el mismo efecto no hay asimetría que medir, solo ruido del cálculo
    if sxx < 1e-12 || y.iter().all(|x| (x - y[0]).abs() < 1e-9) {
        return None;
    }
    let sxy: f64 = xs.iter().zip(&ys).map(|(x, y)| (x - mx) * (y - my)).sum();
    let b1 = sxy / sxx;
    let b0 = my - b1 * mx;
    let gl = k as f64 - 2.0;
    if gl < 1.0 {
        return None;
    }
    let rss: f64 = xs.iter().zip(&ys).map(|(x, y)| (y - b0 - b1 * x).powi(2)).sum();
    let s2 = rss / gl;
    let ee0 = (s2 * (1.0 / k as f64 + mx * mx / sxx)).sqrt();
    if ee0 <= 0.0 {
        return None;
    }
    let t = b0 / ee0;
    Some(json!({"intercepto": b0, "ee": ee0, "t": t, "gl": gl, "p": t_bilateral(t, gl)}))
}

pub fn calcular(e: &Entrada) -> Res<Resultado> {
    let medida = e.medida.as_str();
    let mut y = vec![];
    let mut v = vec![];
    let mut nombres = vec![];
    let (mut grupo, mut cifra): (Vec<&str>, Vec<Option<f64>>) = (vec![], vec![]);
    let (de_que_estudio, mut estudio) = (avisos::de_que_estudio(e), vec![]);
    let mut descartados = vec![];
    for (i, s) in e.estudios.iter().enumerate() {
        let nombre = if s.nombre.trim().is_empty() { format!("Estudio {}", i + 1) } else { s.nombre.trim().to_string() };
        match efecto(medida, s) {
            Ok((yi, vi)) if yi.is_finite() && vi.is_finite() && vi > 0.0 => {
                y.push(yi);
                v.push(vi);
                nombres.push(nombre);
                grupo.push(&s.grupo);
                cifra.push(s.moderador);
                estudio.push(de_que_estudio[i]);
            }
            Ok(_) => descartados.push(json!({"nombre": nombre, "motivo": "valores no válidos"})),
            Err(m) => descartados.push(json!({"nombre": nombre, "motivo": m})),
        }
    }
    let k = y.len();
    if k < 2 {
        return Err(malo(format!(
            "Hacen falta al menos 2 estudios con datos completos (hay {k}).{}",
            descartados.first().map(|d| format!(" Por ejemplo, «{}»: {}.", d["nombre"].as_str().unwrap_or(""), d["motivo"].as_str().unwrap_or(""))).unwrap_or_default()
        )));
    }
    let fijo = modelo::comun(&y, &v);
    let (alea, otro) = (ajustar(&y, &v, e.metodo), ajustar(&y, &v, e.metodo.otro()));
    let (q, tau2, gl) = (fijo.q, alea.tau2, (k - 1) as f64);
    let sw: f64 = v.iter().map(|vi| 1.0 / vi).sum();
    let swr: f64 = v.iter().map(|vi| 1.0 / (vi + tau2)).sum();
    // con la varianza típica dentro de los estudios (Higgins y Thompson), como metafor
    let en_i2 = |t: f64| 100.0 * t / (t + gl / (sw - v.iter().map(|vi| 1.0 / (vi * vi)).sum::<f64>() / sw));
    let i2 = match e.metodo {
        Metodo::Dl => (100.0 * (q - gl) / q).max(0.0),
        Metodo::Reml => en_i2(tau2),
    };
    let entre = modelo::perfil_q(&y, &v);
    let i2_ic = (entre.1 > 0.0).then(|| (en_i2(entre.0), en_i2(entre.1)));
    let i2 = if i2.is_finite() { i2 } else { 0.0 };
    let prediccion = (k >= 3).then(|| {
        let t = t_cuantil(0.05, alea.gl.unwrap_or(k as f64 - 2.0));
        let s = (tau2 + alea.ee * alea.ee).sqrt();
        (mostrar(medida, alea.y - t * s), mostrar(medida, alea.y + t * s))
    });
    let estudios: Vec<Value> = (0..k)
        .map(|i| {
            let ee = v[i].sqrt();
            json!({"nombre": nombres[i], "y": y[i], "v": v[i], "estimacion": mostrar(medida, y[i]), "li": mostrar(medida, y[i] - Z95 * ee),
                   "ls": mostrar(medida, y[i] + Z95 * ee), "peso_fijo": 1.0 / v[i] / sw * 100.0, "peso_aleatorio": 1.0 / (v[i] + tau2) / swr * 100.0})
        })
        .collect();
    let eg = egger(&y, &v);
    // cuánto cambia el resultado si falta cada estudio
    let sin_uno = if k < 3 {
        vec![]
    } else {
        (0..k)
            .map(|x| {
                let quita = |t: &[f64]| t.iter().enumerate().filter(|(i, _)| *i != x).map(|(_, a)| *a).collect::<Vec<f64>>();
                let c = combinado(medida, &ajustar(&quita(&y), &quita(&v), e.metodo));
                json!({"nombre": nombres[x], "estimacion": c.estimacion, "li": c.li, "ls": c.ls})
            })
            .collect()
    };
    let robusto = modelo::robusto(&y, &v, &alea, &estudio).map(|(m, a)| (m, combinado(medida, &a)));
    let mas_estrecho = alea.gl.is_some() && alea.critico() * alea.ee < Z95 * alea.ee_normal;
    let subgrupos = if e.grupo.trim().is_empty() { None } else { comparar::por_grupos(medida, e.metodo, &y, &v, &grupo) };
    let regresion = if e.moderador.trim().is_empty() { None } else { comparar::segun(medida, e.metodo, &y, &v, &cifra) };
    let (fijo, aleatorio, otro) = (combinado(medida, &fijo), combinado(medida, &alea), combinado(medida, &otro));
    Ok(Resultado { medida: medida.into(), metodo: e.metodo, k, fijo, aleatorio, otro, robusto, mas_estrecho, q, gl, p_q: chi2_sup(q, gl), i2, i2_ic, tau2, prediccion, egger: eg, estudios, descartados, sin_uno, subgrupos, regresion, avisos: avisos::avisos(e) })
}

pub fn p_texto(p: f64) -> String {
    if p < 0.001 {
        "< .001".into()
    } else {
        format!("= {}", format!("{p:.3}").trim_start_matches('0'))
    }
}

/// La p como se escribe en cada idioma: «= 0,028» en español y «= .028» en inglés, y «< 0,001» o «< .001».
pub fn p_escrita(p: f64, ingles: bool) -> String {
    let t = p_texto(p);
    if ingles { t } else { t.replace("= .", "= 0,").replace("< .", "< 0,").replace('.', ",") }
}

/// Conversión entre tamaños del efecto (Borenstein et al., 2009).
pub fn convertir(de: &str, valor: f64) -> Res<Value> {
    let d = match de {
        "d" => valor,
        "r" => {
            if valor.abs() >= 1.0 {
                return Err(malo("r debe estar entre −1 y 1."));
            }
            2.0 * valor / (1.0 - valor * valor).sqrt()
        }
        "or" => {
            if valor <= 0.0 {
                return Err(malo("OR debe ser mayor que 0."));
            }
            valor.ln() * 3f64.sqrt() / std::f64::consts::PI
        }
        "eta2" => {
            if !(0.0..1.0).contains(&valor) {
                return Err(malo("η² debe estar entre 0 y 1."));
            }
            2.0 * (valor / (1.0 - valor)).sqrt()
        }
        _ => return Err(malo("Convierte desde d, r, OR o η².")),
    };
    let r = d / (d * d + 4.0).sqrt();
    Ok(json!({"d": d, "r": r, "or": (d * std::f64::consts::PI / 3f64.sqrt()).exp(), "eta2": r * r, "r2": r * r}))
}

#[cfg(test)]
mod pruebas;
