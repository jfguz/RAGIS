//! Gráficos en SVG, con fondo blanco para pegarlos en el manuscrito.
use super::*;
use crate::formatos::{esc, figura};

pub(super) fn en<'a>(ingles: bool, es: &'a str, en: &'a str) -> &'a str {
    if ingles { en } else { es }
}

/// Con coma en español y punto en inglés, y el signo menos de verdad.
pub(super) fn cifra(x: f64, decimales: usize, ingles: bool) -> String {
    let s = format!("{x:.decimales$}");
    let s = if s.trim_start_matches('-').chars().all(|c| c == '0' || c == '.') { s.trim_start_matches('-').to_string() } else { s.replace('-', "−") };
    if ingles { s } else { s.replace('.', ",") }
}

/// Valores redondos entre `a` y `b` (el paso más ancho que deja al menos cuatro), y con cuántos decimales se escriben.
fn redondos(a: f64, b: f64) -> (Vec<f64>, usize) {
    let base = 10f64.powf(((b - a) / 3.0).log10().floor());
    for paso in [5.0, 2.5, 2.0, 1.0, 0.5].map(|k| k * base) {
        let (i, f) = ((a / paso - 1e-9).ceil() as i64, (b / paso + 1e-9).floor() as i64);
        if f - i >= 3 {
            let decimales = (0..6usize).find(|d| { let x = paso * 10f64.powi(*d as i32); (x - x.round()).abs() < 1e-6 }).unwrap_or(6);
            return ((i..=f).map(|k| k as f64 * paso).collect(), decimales);
        }
    }
    (vec![], 0)
}

/// Dónde van las marcas del eje, en la escala de análisis, y qué se escribe en cada una.
pub(super) fn marcas(medida: &str, lo: f64, hi: f64, ingles: bool) -> Vec<(f64, String)> {
    let (a, b) = (mostrar(medida, lo), mostrar(medida, hi));
    if matches!(medida, "or" | "rr" | "hr") {
        // 0,5 · 1 · 2 · 5: en escala logarítmica, iguales distancias son iguales proporciones
        let v: Vec<f64> = (-4..5).flat_map(|k| [1.0, 2.0, 5.0].map(|m| m * 10f64.powi(k))).filter(|x| *x >= a && *x <= b).collect();
        if v.len() >= 3 {
            let v: Vec<f64> = if v.len() > 8 { v.into_iter().filter(|x| { let l = x.log10(); (l - l.round()).abs() < 1e-9 }).collect() } else { v };
            return v.into_iter().map(|x| (inv(medida, x), cifra(x, if x < 1.0 { (-x.log10()).ceil() as usize } else { 0 }, ingles))).collect();
        }
    }
    let (v, d) = redondos(a, b);
    v.into_iter().filter(|x| medida != "r" || x.abs() < 1.0).map(|x| (inv(medida, x), cifra(x, d, ingles))).collect()
}

pub(super) fn por_ciento(x: f64, decimales: usize, ingles: bool) -> String {
    format!("{}{}", cifra(x, decimales, ingles), en(ingles, " %", "%"))
}

pub(super) fn nombre(medida: &str, ingles: bool) -> &'static str {
    match (medida, ingles) {
        ("smd", true) => "Hedges' g",
        ("md", true) => "Mean difference",
        ("generico", true) => "Effect",
        _ => nombre_medida(medida),
    }
}

pub(super) fn inv(medida: &str, x: f64) -> f64 {
    match medida {
        "r" => x.atanh(),
        "or" | "rr" | "hr" => x.ln(),
        _ => x,
    }
}

/// Gráfico de embudo (efecto frente a error estándar) en SVG.
pub fn embudo_svg(r: &Resultado, ingles: bool) -> String {
    let (ancho, alto, m) = (540.0, 400.0, 64.0);
    let ees: Vec<f64> = r.estudios.iter().map(|e| e["v"].as_f64().unwrap_or(0.0).sqrt()).collect();
    let ys: Vec<f64> = r.estudios.iter().map(|e| e["y"].as_f64().unwrap_or(0.0)).collect();
    let ee_max = ees.iter().cloned().fold(0.0, f64::max) * 1.1 + 1e-9;
    let centro = inv(&r.medida, r.fijo.estimacion);
    let rango = (ys.iter().map(|y| (y - centro).abs()).fold(0.0, f64::max)).max(Z95 * ee_max) * 1.1;
    let x = |v: f64| m + (v - (centro - rango)) / (2.0 * rango) * (ancho - 2.0 * m);
    let y = |ee: f64| m + ee / ee_max * (alto - 2.0 * m);
    let mut s = format!(
        "<svg xmlns=\"http://www.w3.org/2000/svg\" viewBox=\"0 0 {ancho} {alto}\" width=\"{ancho}\" height=\"{alto}\" font-family=\"Helvetica, Arial, sans-serif\" font-size=\"12\">\
         <rect width=\"100%\" height=\"100%\" fill=\"#fff\"/><text x=\"{m}\" y=\"24\" font-size=\"14\" font-weight=\"bold\">{}</text>\
         <polygon points=\"{},{} {},{} {},{}\" fill=\"#eef2f8\" stroke=\"#9ab\"/>\
         <line x1=\"{c}\" y1=\"{m}\" x2=\"{c}\" y2=\"{}\" stroke=\"#c0392b\" stroke-dasharray=\"4 3\"/>",
        en(ingles, "Gráfico de embudo", "Funnel plot"),
        x(centro),
        y(0.0),
        x(centro - Z95 * ee_max),
        y(ee_max),
        x(centro + Z95 * ee_max),
        y(ee_max),
        alto - m,
        c = x(centro)
    );
    for (yi, ee) in ys.iter().zip(&ees) {
        s.push_str(&format!("<circle cx=\"{}\" cy=\"{}\" r=\"5\" fill=\"#2b5fab\" fill-opacity=\".8\"/>", x(*yi), y(*ee)));
    }
    s.push_str(&format!(
        "<line x1=\"{m}\" y1=\"{0}\" x2=\"{1}\" y2=\"{0}\" stroke=\"#222\"/><line x1=\"{m}\" y1=\"{m}\" x2=\"{m}\" y2=\"{0}\" stroke=\"#222\"/>\
         <text x=\"{2}\" y=\"{3}\" text-anchor=\"middle\">{4}</text><text x=\"14\" y=\"{5}\" transform=\"rotate(-90 14 {5})\" text-anchor=\"middle\">{6}</text>",
        alto - m,
        ancho - m,
        ancho / 2.0,
        alto - 14.0,
        esc(&match r.medida.as_str() {
            "or" | "rr" | "hr" => format!("{} ({})", nombre(&r.medida, ingles), en(ingles, "escala logarítmica", "log scale")),
            "r" => format!("{} ({})", nombre(&r.medida, ingles), en(ingles, "escala z de Fisher", "Fisher's z scale")),
            _ => nombre(&r.medida, ingles).to_string(),
        }),
        alto / 2.0,
        en(ingles, "Error estándar", "Standard error")
    ));
    for (v, texto) in marcas(&r.medida, centro - rango, centro + rango, ingles) {
        s.push_str(&format!("<line x1=\"{0}\" y1=\"{1}\" x2=\"{0}\" y2=\"{2}\" stroke=\"#222\"/><text x=\"{0}\" y=\"{3}\" text-anchor=\"middle\">{texto}</text>", x(v), alto - m, alto - m + 5.0, alto - m + 18.0));
    }
    let (errores, d) = redondos(0.0, ee_max);
    for e in errores {
        s.push_str(&format!("<line x1=\"{0}\" y1=\"{1}\" x2=\"{m}\" y2=\"{1}\" stroke=\"#222\"/><text x=\"{2}\" y=\"{3}\" text-anchor=\"end\">{4}</text>", m - 5.0, y(e), m - 8.0, y(e) + 4.0, cifra(e, d, ingles)));
    }
    s.push_str("</svg>");
    let fuera = ys.iter().zip(&ees).filter(|(y, ee)| (*y - centro).abs() > Z95 * *ee).count();
    let menos = ys.iter().filter(|y| **y < centro).count();
    let mut dice = format!("{}: {} {}, {} {}, {} {}. ", en(ingles, "Estudios", "Studies"), menos, en(ingles, "a la izquierda del efecto común", "to the left of the common effect"), ys.len() - menos, en(ingles, "a la derecha", "to the right"), fuera, en(ingles, "fuera del embudo", "outside the funnel"));
    dice += &format!("{}: {}. ", en(ingles, "Efecto común", "Common effect"), cifra(r.fijo.estimacion, 2, ingles));
    for (e, ee) in r.estudios.iter().zip(&ees) {
        dice += &format!("{}: {}, {} {}. ", e["nombre"].as_str().unwrap_or(""), cifra(e["estimacion"].as_f64().unwrap_or(0.0), 2, ingles), en(ingles, "error estándar", "standard error"), cifra(*ee, 3, ingles));
    }
    figura(s, en(ingles, "Gráfico de embudo", "Funnel plot"), &dice)
}

/// Metarregresión: cada estudio es un círculo, mayor cuanto más pesa, con la recta y su intervalo.
pub fn burbujas_svg(r: &Resultado, eje: &str, ingles: bool) -> String {
    let (ancho, alto, m) = (600.0, 420.0, 64.0);
    let marco = format!("<svg xmlns=\"http://www.w3.org/2000/svg\" viewBox=\"0 0 {ancho} {alto}\" width=\"{ancho}\" height=\"{alto}\" font-family=\"Helvetica, Arial, sans-serif\" font-size=\"12\"><rect width=\"100%\" height=\"100%\" fill=\"#fff\"/>");
    let Some(g) = &r.regresion else { return format!("{marco}</svg>") };
    let e = |x: f64| inv(&r.medida, x);
    let de = |i: usize, k: &str| r.estudios[i][k].as_f64().unwrap_or(0.0);
    let ys: Vec<f64> = g.puntos.iter().map(|p| de(p.1, "y")).chain(g.recta.iter().map(|p| e(p.1))).collect();
    let (abajo, arriba) = (ys.iter().copied().fold(f64::MAX, f64::min), ys.iter().copied().fold(f64::MIN, f64::max));
    let aire = (arriba - abajo) * 0.18 + 1e-9;
    let (abajo, arriba) = (abajo - aire, arriba + aire);
    let (x0, x1) = (g.recta[0].0, g.recta[g.recta.len() - 1].0);
    let (x0, x1) = (x0 - (x1 - x0) * 0.05, x1 + (x1 - x0) * 0.05);
    let x = |v: f64| m + (v - x0) / (x1 - x0) * (ancho - 1.5 * m);
    let y = |v: f64| alto - m - (v.clamp(abajo, arriba) - abajo) / (arriba - abajo) * (alto - 1.7 * m);
    let linea = |puntos: Vec<(f64, f64)>| puntos.iter().map(|(a, b)| format!("{:.1},{:.1}", x(*a), y(*b))).collect::<Vec<_>>().join(" ");
    let banda: Vec<(f64, f64)> = g.recta.iter().map(|p| (p.0, e(p.2))).chain(g.recta.iter().rev().map(|p| (p.0, e(p.3)))).collect();
    let mut s = format!(
        "{marco}<polygon points=\"{}\" fill=\"#c0392b\" fill-opacity=\".13\"/><polyline points=\"{}\" fill=\"none\" stroke=\"#c0392b\" stroke-width=\"2\"/>",
        linea(banda),
        linea(g.recta.iter().map(|p| (p.0, e(p.1))).collect())
    );
    let pmax = g.puntos.iter().map(|p| de(p.1, "peso_aleatorio")).fold(1e-9, f64::max);
    for (v, i) in &g.puntos {
        let radio = 4.0 + 10.0 * (de(*i, "peso_aleatorio") / pmax).sqrt();
        s.push_str(&format!("<circle cx=\"{:.1}\" cy=\"{:.1}\" r=\"{radio:.1}\" fill=\"#2b5fab\" fill-opacity=\".55\" stroke=\"#2b5fab\"><title>{}</title></circle>", x(*v), y(de(*i, "y")), esc(r.estudios[*i]["nombre"].as_str().unwrap_or(""))));
    }
    s.push_str(&format!(
        "<line x1=\"{m}\" y1=\"{0}\" x2=\"{1}\" y2=\"{0}\" stroke=\"#222\"/><line x1=\"{m}\" y1=\"{2}\" x2=\"{m}\" y2=\"{0}\" stroke=\"#222\"/><text x=\"{3}\" y=\"{4}\" text-anchor=\"middle\">{5}</text><text x=\"14\" y=\"{6}\" transform=\"rotate(-90 14 {6})\" text-anchor=\"middle\">{7}</text>",
        alto - m,
        ancho - m / 2.0,
        m * 0.7,
        (m + ancho - m / 2.0) / 2.0,
        alto - 18.0,
        esc(eje),
        alto / 2.0,
        nombre(&r.medida, ingles)
    ));
    // un año no lleva separador de miles ni decimales: la cifra va tal cual
    let (v, d) = redondos(x0, x1);
    for a in v {
        s.push_str(&format!("<line x1=\"{0:.1}\" y1=\"{1}\" x2=\"{0:.1}\" y2=\"{2}\" stroke=\"#222\"/><text x=\"{0:.1}\" y=\"{3}\" text-anchor=\"middle\">{4}</text>", x(a), alto - m, alto - m + 5.0, alto - m + 18.0, cifra(a, d, ingles)));
    }
    for (a, texto) in marcas(&r.medida, abajo, arriba, ingles) {
        s.push_str(&format!("<line x1=\"{0}\" y1=\"{1:.1}\" x2=\"{m}\" y2=\"{1:.1}\" stroke=\"#222\"/><text x=\"{2}\" y=\"{3:.1}\" text-anchor=\"end\">{texto}</text>", m - 5.0, y(a), m - 8.0, y(a) + 4.0));
    }
    s.push_str("</svg>");
    let (a, b) = (g.recta[0], g.recta[g.recta.len() - 1]);
    let d = redondos(x0, x1).1;
    let mut dice = format!("{} {}. {eje}: {} → {}; {}: {} → {}. ", g.puntos.len(), en(ingles, "estudios", "studies"), cifra(a.0, d, ingles), cifra(b.0, d, ingles), en(ingles, "la recta va de", "the line goes from"), cifra(a.1, 2, ingles), cifra(b.1, 2, ingles));
    for (v, i) in &g.puntos {
        let e = &r.estudios[*i];
        dice += &format!("{}: {} → {}. ", e["nombre"].as_str().unwrap_or(""), cifra(*v, d, ingles), cifra(e["estimacion"].as_f64().unwrap_or(0.0), 2, ingles));
    }
    figura(s, &format!("{}: {eje}", en(ingles, "Metarregresión", "Meta-regression")), &dice)
}

#[cfg(test)]
mod pruebas {
    use super::*;

    #[test]
    fn el_eje_lleva_valores_redondos() {
        let textos = |m: &str, a: f64, b: f64, en: bool| marcas(m, a, b, en).into_iter().map(|x| x.1).collect::<Vec<_>>().join(" ");
        assert_eq!(textos("smd", -0.33, 1.21, false), "−0,25 0,00 0,25 0,50 0,75 1,00");
        assert_eq!(textos("smd", -0.33, 1.21, true), "−0.25 0.00 0.25 0.50 0.75 1.00");
        assert_eq!(textos("generico", 3.0, 48.0, true), "10 20 30 40");
        // en la escala de Fisher, pero escritas como correlaciones
        assert_eq!(textos("r", -0.2, 0.9, true), "0.0 0.2 0.4 0.6");
        // razones: proporciones iguales a distancias iguales
        assert_eq!(textos("or", 0.3f64.ln(), 6f64.ln(), false), "0,5 1 2 5");
        assert_eq!(textos("rr", 0.82f64.ln(), 1.3f64.ln(), true), "0.9 1.0 1.1 1.2 1.3");
        assert_eq!(textos("or", 0.002f64.ln(), 300f64.ln(), true), "0.01 0.1 1 10 100");
        for (m, lo, hi) in [("smd", -0.01, 0.02), ("md", -130.0, 20.0), ("hr", -0.9, 0.1), ("r", -1.9, 1.9)] {
            let v = marcas(m, lo, hi, true);
            assert!((3..=9).contains(&v.len()) && v.iter().all(|x| x.0 >= lo - 1e-6 && x.0 <= hi + 1e-6), "{m}: {v:?}");
        }
    }
}
