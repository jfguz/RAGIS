//! Lo que se puede comprobar sin rehacer la prueba: que la estimación caiga en su intervalo, y que el intervalo, el error típico o
//! la R² digan lo mismo que el valor p o la F que llevan al lado. Solo se anota lo que se contradice.
use super::patrones::{PE, X};
use super::{distribuciones as d, escrito, leer_p, num};
use regex::{Captures, Regex};
use std::sync::OnceLock;

const N: &str = r"[-−–]?\s?\d*[.,]?\d+";

fn uno(c: &Captures, k: &str) -> Option<(f64, f64)> {
    num(c.name(k)?.as_str())?.lecturas.last().copied()
}

fn patrones() -> &'static [Regex; 3] {
    static P: OnceLock<[Regex; 3]> = OnceLock::new();
    P.get_or_init(|| {
        let razon = r"(?P<razon>\ba?OR|\bRR|\bHR|\bIRR|\b(?:odds|risk|hazard|rate) ratio|\braz[oó]n de (?:momios|ventajas|probabilidades|riesgos|tasas)|\briesgo relativo)";
        let otra = r"\b(?:b|B|β|d|g|r|M|dif|diferencia(?: de medias)?|(?:mean )?difference)|\bβ|\bΔM?";
        let ic = r"(?:(?:IC|CI)\s*(?:del?\s*|al\s*)?(?P<n1>90|95|99)\s*%|(?P<n2>90|95|99)\s*%\s*(?:IC|CI|confidence interval)|intervalo de confianza (?:del?|al) (?P<n3>90|95|99)\s*%)";
        [
            format!(r"(?:{razon}|{otra})\s*(?:=|:|\bwas\b|\bof\b|\bfue(?: de)?\b|\bde\b)\s*(?P<x>{N})\s*[,;]?\s*[(\[]?\s*{ic}\s*[=:,]?\s*(?:\bde\b|\bfrom\b)?\s*[(\[]?\s*(?P<a>{N})\s*(?:[,;]|\ba\b|\bto\b|[-–—])\s*(?P<b>{N})\s*[\])]{{0,2}}(?:\s*[,;(]?\s*{PE})?"),
            format!(r"\b(?:b|B)\s*=\s*(?P<x>{N})\s*[,;]\s*(?:SE|ET|EE|S\.E\.|E\.T\.|E\.E\.)\s*=\s*(?P<e>\d*[.,]?\d+)\s*[,;]\s*{PE}"),
            format!(r"(?:^|[^Δ∆\p{{L}}])(?P<todo>R\s?[²2]\s*=\s*(?P<x>\d*[.,]?\d+)\s*[,;]\s*F\s*\(\s*(?P<g>\d+)\s*[,;]\s*(?P<h>\d+)\s*\)\s*=\s*(?P<f>{X}))"),
        ]
        .map(|r| Regex::new(&r).expect("patrón"))
    })
}

/// (desde, hasta, clase, estado, lo que sale)
pub(super) type Hallazgo = (usize, usize, &'static str, &'static str, String);

fn intervalo(c: &Captures) -> Option<(&'static str, &'static str, String)> {
    let ((x, mx), (a, ma), (b, mb)) = (uno(c, "x")?, uno(c, "a")?, uno(c, "b")?);
    if a >= b {
        return None;
    }
    if x + mx < a - ma || x - mx > b + mb {
        return Some(("intervalo", "no_cuadra", c.name("x")?.as_str().trim().into()));
    }
    let al_95 = ["n1", "n2", "n3"].iter().any(|k| c.name(k).is_some_and(|m| m.as_str() == "95"));
    if c.name("razon").is_none() || !al_95 || a <= 0.0 || x <= 0.0 {
        return None;
    }
    let (op, p, mp) = leer_p(c)?;
    let (sin_uno, con_uno) = (a - ma > 1.0 || b + mb < 1.0, a + ma < 1.0 && b - mb > 1.0);
    let (no, si) = (matches!(op, "=" | ">" | "≥") && p - mp >= 0.05, matches!(op, "=" | "<" | "≤") && p + mp <= 0.05);
    ((sin_uno && no) || (con_uno && si)).then(|| ("p_intervalo", "cambia", escrito(d::p_z(x.ln() / ((b.ln() - a.ln()) / 3.919_928)))))
}

/// b entre su error típico es una t cuyos grados de libertad no se dicen: vale cualquier p entre la de la normal y la de una t con 5.
fn coeficiente(c: &Captures) -> Option<(&'static str, &'static str, String)> {
    let ((x, mx), (e, me)) = (uno(c, "x")?, uno(c, "e")?);
    let (op, p, mp) = leer_p(c)?;
    if e - me <= 0.0 || op == ">" || op == "≥" {
        return None;
    }
    let (alta, baja) = ((x.abs() + mx) / (e - me), (x.abs() - mx).max(0.0) / (e + me));
    let (menor, mayor) = (d::p_z(alta), d::p_t(baja, 5.0));
    let cambia = (p + mp <= 0.05 && menor > 0.05) || (op == "=" && p - mp >= 0.05 && mayor < 0.05);
    cambia.then(|| ("coeficiente", "cambia", escrito(d::p_z(x / e))))
}

/// Con el modelo entero, R² sale de su F: F·gl₁ / (F·gl₁ + gl₂).
fn erre2(c: &Captures) -> Option<(&'static str, &'static str, String)> {
    let ((x, mx), (g, _), (h, _), (f, mf)) = (uno(c, "x")?, uno(c, "g")?, uno(c, "h")?, uno(c, "f")?);
    let de = |f: f64| f * g / (f * g + h);
    (x <= 1.0 && f > 0.0 && (x + 2.0 * mx < de((f - mf).max(0.0)) || x - 2.0 * mx > de(f + mf))).then(|| ("r2", "no_cuadra", format!("{:.2}", de(f)).trim_start_matches('0').to_string()))
}

pub(super) fn mirar(t: &str) -> Vec<Hallazgo> {
    let [ic, coef, r2] = patrones();
    let mut v = vec![];
    let mut anota = |m: Option<regex::Match>, r: Option<(&'static str, &'static str, String)>| {
        if let (Some(m), Some((clase, estado, sale))) = (m, r) {
            v.push((m.start(), m.end(), clase, estado, sale));
        }
    };
    ic.captures_iter(t).for_each(|c| anota(c.get(0), intervalo(&c)));
    coef.captures_iter(t).for_each(|c| anota(c.get(0), coeficiente(&c)));
    r2.captures_iter(t).for_each(|c| anota(c.name("todo"), erre2(&c)));
    v
}
