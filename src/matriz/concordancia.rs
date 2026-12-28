//! Cuánto coinciden dos personas que sacan los mismos datos: qué es lo mismo, y el coeficiente que toca a cada columna. En cifras,
//! la correlación intraclase; en categorías, la kappa de Cohen; en texto libre, solo el porcentaje.
use crate::metaanalisis::distribuciones::f_cuantil;
use crate::segundo::kappa_de;
use crate::{juez, texto};

/// Con menos parejas, un coeficiente no dice nada: solo se da el porcentaje.
pub const POCAS: usize = 10;
/// Más categorías que estas son texto libre.
const CATEGORIAS: usize = 6;

/// La única cifra de un valor y lo que la acompaña («82 participantes» → 82, «participantes»). Con varias cifras, o entre mucho
/// texto, no es una columna de números.
fn cifra(t: &str) -> Option<(juez::Cifra, bool, String)> {
    let mut v = juez::cifras(t, false);
    let c = if v.len() == 1 { v.remove(0) } else { return None };
    let escrita = c.escrita.trim_end_matches(" %").to_string();
    let i = t.find(&escrita)?;
    let antes = t[..i].trim_end();
    let menos = antes.ends_with(['-', '−', '–']);
    let resto = texto::normalizar(&format!("{} {}", antes.trim_end_matches(['-', '−', '–']), &t[i + escrita.len()..]));
    let resto = resto.split(|c: char| !c.is_alphanumeric() && !"%<>≤≥".contains(c)).filter(|x| !["", "n"].contains(x)).collect::<Vec<_>>().join(" ");
    (resto.chars().count() <= 20).then_some((c, menos, resto))
}

/// Las dos cifras de una pareja, leídas igual: «1.240» y «1240» son la misma.
fn numeros(a: &str, b: &str) -> Option<(f64, f64)> {
    let ((x, mx, _), (y, my, _)) = (cifra(a)?, cifra(b)?);
    let (vx, vy) = if x.igual(&y) { (x.valor()?, x.valor()?) } else { (x.valor()?, y.valor()?) };
    Some((if mx { -vx } else { vx }, if my { -vy } else { vy }))
}

/// ¿Son dos cifras? Entonces, si no coinciden, no pueden «decir lo mismo con otras palabras».
pub fn dos_cifras(a: &str, b: &str) -> bool {
    numeros(a, b).is_some()
}

fn llano(t: &str) -> String {
    texto::normalizar(t).split(|c: char| !c.is_alphanumeric() && !"%<>=+".contains(c)).filter(|x| !x.is_empty()).collect::<Vec<_>>().join(" ")
}

/// ¿Dicen lo mismo, letra por letra o cifra por cifra? «82» y «82 participantes», sí; «3 meses» y «3 semanas», no.
pub fn igual(a: &str, b: &str) -> bool {
    if let (Some((_, _, ra)), Some((_, _, rb)), Some((x, y))) = (cifra(a), cifra(b), numeros(a, b)) {
        return (x - y).abs() < 1e-9 && (ra == rb || ra.is_empty() || rb.is_empty());
    }
    // el signo de una cifra se pierde al quitar la puntuación
    let menos = |t: &str| t.replace(['−', '–'], "-").matches("-").count();
    llano(a) == llano(b) && (cifra(a).is_none() || menos(a) == menos(b))
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Coeficiente {
    /// «cci» o «kappa»
    pub que: &'static str,
    pub valor: f64,
    /// Sin intervalo cuando el error típico sale cero.
    pub intervalo: Option<(f64, f64)>,
}

/// El que toca a esas parejas, si toca alguno. `lo_mismo`: las que alguien dijo que eran iguales con otras palabras.
pub fn coeficiente(parejas: &[(String, String, bool)]) -> Option<Coeficiente> {
    if parejas.len() < POCAS {
        return None;
    }
    let v: Option<Vec<(f64, f64)>> = parejas.iter().map(|(a, b, _)| numeros(a, b)).collect();
    if let Some(v) = v {
        return cci(&v).map(|(valor, li, ls)| Coeficiente { que: "cci", valor, intervalo: (ls - li > 1e-9).then_some((li, ls)) });
    }
    let v: Vec<(String, String)> = parejas.iter().map(|(a, b, mismo)| (llano(a), llano(if *mismo { a } else { b }))).collect();
    let mut cat: Vec<&String> = v.iter().flat_map(|(a, b)| [a, b]).collect();
    cat.sort();
    cat.dedup();
    if cat.len() > CATEGORIAS || v.len() < 2 * cat.len() {
        return None;
    }
    let mut cuadro = vec![vec![0.0; cat.len()]; cat.len()];
    for (a, b) in &v {
        cuadro[cat.binary_search(&a).ok()?][cat.binary_search(&b).ok()?] += 1.0;
    }
    kappa_de(&cuadro).map(|(valor, li, ls)| Coeficiente { que: "kappa", valor, intervalo: (ls - li > 1e-9).then_some((li, ls)) })
}

/// Correlación intraclase de dos medidas del mismo dato, de acuerdo absoluto y para una sola persona: ICC(2,1) de Shrout y Fleiss
/// (1979), con el intervalo del 95 % de McGraw y Wong (1996). Si nada varía, no hay.
pub fn cci(v: &[(f64, f64)]) -> Option<(f64, f64, f64)> {
    let n = v.len() as f64;
    if v.len() < 3 {
        return None;
    }
    let media = v.iter().map(|x| x.0 + x.1).sum::<f64>() / (2.0 * n);
    let (ma, mb) = (v.iter().map(|x| x.0).sum::<f64>() / n, v.iter().map(|x| x.1).sum::<f64>() / n);
    let filas = 2.0 * v.iter().map(|x| ((x.0 + x.1) / 2.0 - media).powi(2)).sum::<f64>();
    let columnas = n * ((ma - media).powi(2) + (mb - media).powi(2));
    let total: f64 = v.iter().map(|x| (x.0 - media).powi(2) + (x.1 - media).powi(2)).sum();
    if total < 1e-12 {
        return None;
    }
    let (r, c, e) = (filas / (n - 1.0), columnas, ((total - filas - columnas) / (n - 1.0)).max(0.0));
    let cci = (r - e) / (r + e + 2.0 * (c - e) / n);
    if e < 1e-12 * total && c < 1e-12 * total {
        return Some((1.0, 1.0, 1.0));
    }
    let (a, b) = (2.0 * cci / (n * (1.0 - cci)), 1.0 + 2.0 * cci * (n - 1.0) / (n * (1.0 - cci)));
    let gl = (a * c + b * e).powi(2) / ((a * c).powi(2) + (b * e).powi(2) / (n - 1.0));
    let (fs, fi) = (f_cuantil(0.975, n - 1.0, gl), f_cuantil(0.975, gl, n - 1.0));
    let li = n * (r - fs * e) / (fs * (2.0 * c + (n - 2.0) * e) + n * r);
    let ls = n * (fi * r - e) / (2.0 * c + (n - 2.0) * e + n * fi * r);
    Some((cci, li.max(-1.0), ls.min(1.0)))
}

#[cfg(test)]
mod pruebas {
    use super::*;

    #[test]
    fn que_es_lo_mismo() {
        for (a, b) in [("82", "82 participantes"), ("N = 82", "82 participantes"), ("1.240", "1240"), ("0,45", ".45"), ("Transversal", "transversal."), ("", ""), ("OR = 0,71 [0,58; 0,87]", "OR = 0,71 [0,58; 0,87]"), ("−3,2", "-3.2")] {
            assert!(igual(a, b), "{a} · {b}");
        }
        for (a, b) in [("82", "80"), ("3 meses", "3 semanas"), ("−3,2", "3,2"), ("", "82"), ("transversal", "longitudinal"), ("p < ,05", "p > ,05"), ("82", "82 (41 mujeres)")] {
            assert!(!igual(a, b), "{a} · {b}");
        }
    }

    #[test]
    fn la_correlacion_intraclase_coincide_con_otro_calculo() {
        let cerca = |v: Option<(f64, f64, f64)>, d: (f64, f64, f64)| v.is_some_and(|v| (v.0 - d.0).abs() < 1e-6 && (v.1 - d.1).abs() < 1e-4 && (v.2 - d.2).abs() < 1e-4);
        // los jueces 1 y 4 de Shrout y Fleiss (1979), calculado aparte con scipy
        assert!(cerca(cci(&[(9.0, 8.0), (6.0, 2.0), (8.0, 8.0), (7.0, 6.0), (10.0, 9.0), (6.0, 7.0)]), (0.647887, -0.060069, 0.939149)));
        let v = [(80, 82), (120, 120), (45, 45), (210, 208), (66, 66), (98, 89), (150, 150), (33, 35), (71, 71), (140, 140), (55, 58), (102, 102)];
        assert!(cerca(cci(&v.map(|(a, b)| (f64::from(a), f64::from(b)))), (0.998330, 0.994284, 0.999517)));
        assert_eq!(cci(&[(3.0, 3.0), (3.0, 3.0), (3.0, 3.0)]), None);
        let p = |a: &str, b: &str| (a.to_string(), b.to_string(), false);
        let c = coeficiente(&v.map(|(a, b)| p(&a.to_string(), &format!("{b} personas")))).unwrap();
        assert_eq!((c.que, c.intervalo.is_some()), ("cci", true));
        // en categorías, kappa; en texto libre o con pocas parejas, nada
        let mut si: Vec<_> = (0..12).map(|i| if i % 3 == 0 { p("sí", "Sí.") } else { p("no", "no") }).collect();
        assert_eq!(coeficiente(&si).map(|c| (c.que, c.valor, c.intervalo)), Some(("kappa", 1.0, None)));
        si[0].1 = "no".into();
        assert!(coeficiente(&si).is_some_and(|c| c.valor < 1.0 && c.intervalo.is_some()));
        si[0].2 = true;
        assert_eq!(coeficiente(&si).map(|c| c.valor), Some(1.0));
        assert_eq!(coeficiente(&si[..9]), None);
        assert_eq!(coeficiente(&(0..12).map(|i| p(&format!("texto {}", ["a", "b", "c", "d", "e", "f", "g"][i % 7]), "otro")).collect::<Vec<_>>()), None);
    }
}
