//! Repasar las cuentas de un texto: volver a calcular los valores p con el estadístico y sus grados de libertad, los
//! porcentajes con sus cantidades y las medias que no pueden salir de números enteros. No usa ningún modelo.
//!
//! La idea es de statcheck (Nuijten y Epskamp, GPL-3) y de scrutiny (Jung, MIT); el código es propio.
mod coherencia;
pub mod distribuciones;
pub mod interna;
mod interna_tablas;
mod patrones;
pub mod transparencia;

use distribuciones as d;
use patrones::patrones;
use regex::{Captures, Regex};
use serde::Serialize;
use std::sync::OnceLock;

#[derive(Serialize, Debug, Clone, PartialEq)]
pub struct Cuenta {
    /// t | F | chi2 | z | r | H | Q | porcentaje | media, y lo que se contradice: intervalo | p_intervalo | coeficiente | r2
    pub clase: String,
    /// Las palabras del texto.
    pub texto: String,
    pub pagina: Option<i64>,
    /// ok | una_cola (solo cuadra con una cola) | no_cuadra | cambia (y pasa de significativo a no serlo, o al revés) | cero («p = .000»)
    pub estado: String,
    /// Lo que sale al calcularlo.
    pub sale: String,
}

/// Un número escrito, con su redondeo: «.45», «0,45», «1,240» (que puede ser mil doscientos cuarenta).
struct Num {
    lecturas: Vec<(f64, f64)>,
}

fn num(s: &str) -> Option<Num> {
    let s = s.trim().trim_end_matches(['.', ',']).replace(['−', '–', '‐', '—'], "-").replace(' ', "");
    let signo = if s.starts_with('-') { -1.0 } else { 1.0 };
    let s = s.trim_start_matches(['-', '+']);
    let mut lecturas = vec![];
    let partes: Vec<&str> = s.split(['.', ',']).collect();
    let miles = partes.len() > 1 && !partes[0].is_empty() && partes[0].len() <= 3 && !partes[0].starts_with('0') && partes[1..].iter().all(|p| p.len() == 3);
    if miles {
        lecturas.push((signo * partes.concat().parse::<f64>().ok()?, 0.5));
    }
    match partes.len() {
        1 => lecturas.push((signo * s.parse::<f64>().ok()?, 0.5)),
        2 => lecturas.push((signo * format!("0{}.{}", partes[0], partes[1]).parse::<f64>().ok()?, 0.5 * 10f64.powi(-(partes[1].len() as i32)))),
        _ if !miles => {
            let (e, x) = partes.split_at(partes.len() - 1);
            lecturas.push((signo * format!("{}.{}", e.concat(), x[0]).parse::<f64>().ok()?, 0.5 * 10f64.powi(-(x[0].len() as i32))));
        }
        _ => {}
    }
    Some(Num { lecturas })
}

fn calcular(clase: &str, x: f64, g: f64, h: f64) -> f64 {
    match clase {
        "t" => d::p_t(x, g),
        "F" => d::p_f(x, g, h),
        "z" => d::p_z(x),
        "r" => d::p_r(x, g),
        _ => d::p_chi(x, g),
    }
}

/// ¿Puede el valor p de verdad, que está entre `a` y `b`, escribirse como dice el texto?
fn cabe(op: &str, dicho: f64, medio: f64, a: f64, b: f64, cortado: bool) -> bool {
    match op {
        "<" => a < dicho + 1e-12,
        "≤" => a <= dicho + 1e-12,
        ">" => b > dicho - 1e-12,
        "≥" => b >= dicho - 1e-12,
        // al redondear y, si se dice, también al cortar los decimales
        _ => a <= dicho + if cortado { 2.0 } else { 1.0 } * medio + 1e-12 && b >= dicho - medio - 1e-12,
    }
}

/// El valor p escrito, con su signo y su redondeo. «n.s.» dice que pasa de 0,05.
fn leer_p<'a>(c: &Captures<'a>) -> Option<(&'a str, f64, f64)> {
    if c.name("ns").is_some() {
        return Some((">", 0.05, 0.0));
    }
    let op = match c.name("op")?.as_str() {
        "&lt;" => "<",
        "&gt;" => ">",
        ":" | "de" | "of" => "=",
        o => o,
    };
    let t = c.name("p")?.as_str();
    // «2.2e-02» y «1 × 10-5»
    let corte = t.find(['e', 'E', '×', 'x', 'X', '·', '*', ' ']).unwrap_or(t.len());
    let exp = t[corte..].rsplit(['-', '−', '–']).next().and_then(|e| e.trim().parse::<i32>().ok()).unwrap_or(0);
    let (dicho, medio) = *num(&t[..corte])?.lecturas.last()?;
    let k = 10f64.powi(-exp);
    (dicho * k <= 1.0).then_some((op, dicho * k, medio * k))
}

/// Lo que la frase dice de sus pruebas.
struct Dicho {
    una_cola: bool,
    corregida: bool,
    parcial: bool,
}

fn valor_p(clase: &str, c: &Captures, f: &Dicho) -> Option<(String, String)> {
    let de = |k: &[&str]| k.iter().find_map(|k| c.name(k)).and_then(|m| num(m.as_str()));
    let x = de(&["x1", "x2", "x3", "x4", "x5"])?;
    let uno = || Num { lecturas: vec![(1.0, 0.0)] };
    let menos_dos = |n: Num| Num { lecturas: n.lecturas.into_iter().map(|(a, b)| (a - 2.0, b)).collect() };
    let con_n = de(&["n1", "n2"]);
    let de_n = con_n.is_some();
    let g = if clase == "z" { uno() } else { con_n.map(menos_dos).or_else(|| de(&["g1", "g2", "g3", "g4", "g5"]))? };
    let h = de(&["h1", "h2", "h3"]).unwrap_or_else(uno);
    let (op, dicho, medio) = leer_p(c)?;
    let (mut mejor, mut sale): (Option<&str>, f64) = (None, f64::NAN);
    let rango = |e: &str| ["ok", "una_cola", "no_cuadra", "cambia"].iter().position(|x| *x == e).unwrap_or(9);
    for (vx, r) in &x.lecturas {
        for (vg, _) in &g.lecturas {
            for (vh, _) in &h.lecturas {
                if *vg <= 0.0 || *vh <= 0.0 || (clase == "r" && vx.abs() > 1.0) || (matches!(clase, "F" | "chi2" | "H" | "Q") && *vx < 0.0) {
                    continue;
                }
                let (x, r) = (vx.abs(), r.min(vx.abs()));
                let alto = calcular(clase, x - r, *vg, *vh);
                let bajo = calcular(clase, if clase == "r" { (x + r).min(1.0) } else { x + r }, *vg, *vh);
                let e = if (op == "=" && dicho == 0.0 && bajo < 0.0005) || cabe(op, dicho, medio, bajo, alto, true) {
                    "ok"
                } else if matches!(clase, "t" | "z" | "r") && cabe(op, dicho, medio, bajo / 2.0, alto / 2.0, false) {
                    if f.una_cola { "ok" } else { "una_cola" }
                } else {
                    let (si, no) = ((op == "=" && dicho < 0.05) || (matches!(op, "<" | "≤") && dicho <= 0.05), (op == "=" && dicho > 0.05) || (matches!(op, ">" | "≥") && dicho >= 0.05));
                    if (si && bajo > 0.05) || (no && alto < 0.05) { "cambia" } else { "no_cuadra" }
                };
                if mejor.is_none_or(|m| rango(e) < rango(m)) {
                    (mejor, sale) = (Some(e), calcular(clase, x, *vg, *vh));
                }
            }
        }
    }
    let mut e = mejor?;
    // corregida por varias comparaciones no se puede rehacer, y a una correlación parcial le faltan sus covariables
    if matches!(e, "no_cuadra" | "cambia") && ((f.corregida && dicho > sale) || (de_n && f.parcial)) {
        return None;
    }
    if e == "ok" && op == "=" && dicho == 0.0 {
        e = "cero";
    }
    Some((e.into(), escrito(sale)))
}

/// «p = .021», como se escribe en APA.
fn escrito(p: f64) -> String {
    if p < 0.001 { "p < .001".into() } else { format!("p = {}", format!("{p:.3}").trim_start_matches('0')) }
}

fn repartos() -> &'static [Regex; 3] {
    static P: OnceLock<[Regex; 3]> = OnceLock::new();
    P.get_or_init(|| {
        let n = r"\d{1,3}(?:[.,]\d{3})+|\d+";
        let de = r"\s*(?:of the|out of|of|de los|de las|de un total de|de|/)\s*";
        [
            // «23 de 51 personas (45,1 %)»
            Regex::new(&format!(r"\b(?P<a>{n}){de}(?P<b>{n})\b[^()%\d]{{0,40}}[\[(]\s*(?P<x>\d+(?:[.,]\d+)?)\s*%\s*[\]),;]")).expect("patrón"),
            // «45,1 % (23 de 51)»
            Regex::new(&format!(r"\b(?P<x>\d+(?:[.,]\d+)?)\s*%\s*[\[(]\s*(?:n\s*=\s*)?(?P<a>{n}){de}(?P<b>{n})\s*[\])]")).expect("patrón"),
            // «De los 40 participantes del taller, 13 abandonaron (45 %)»
            Regex::new(&format!(r"(?i)\b(?:de|of)\s+(?:los|las|the|un total de|a total of|entre)?\s*(?P<b>{n})\s+\p{{L}}[^().;:%\d]{{0,70}},\s*(?P<a>{n})\b[^().;:%\d]{{0,40}}[\[(]\s*(?P<x>\d+(?:[.,]\d+)?)\s*%\s*[\]),;]")).expect("patrón"),
        ]
    })
}

fn porcentaje(c: &Captures) -> Option<(String, String)> {
    let entero = |k: &str| c.name(k)?.as_str().replace(['.', ','], "").parse::<f64>().ok();
    let (a, b) = (entero("a")?, entero("b")?);
    let (x, medio) = *num(c.name("x")?.as_str())?.lecturas.last()?;
    if b <= 0.0 || a > b || x > 100.0 {
        return None;
    }
    let sale = 100.0 * a / b;
    let decimales = if medio >= 0.5 { 0 } else { (0.5 / medio).log10().round() as usize };
    // se acepta redondear y también cortar los decimales
    let bien = sale >= x - medio - 1e-9 && sale <= x + 2.0 * medio + 1e-9;
    // «5 de 2020 (3 %)» es una fecha
    if !bien && (1900.0..2100.0).contains(&b) {
        return None;
    }
    Some((if bien { "ok" } else { "no_cuadra" }.into(), format!("{:.*} %", decimales.max(1), sale)))
}

fn medias() -> &'static [Regex; 2] {
    static P: OnceLock<[Regex; 2]> = OnceLock::new();
    P.get_or_init(|| {
        let otra = r"(?:\s*[,;]\s*(?:SD|DE|DT|DS|s)\s*[=:]\s*\d*[.,]?\d+)?";
        [
            Regex::new(&format!(r"\bM\s*[=:]\s*(?P<x>\d+[.,]\d{{1,2}}){otra}\s*[,;]\s*[nN]\s*=\s*(?P<n>\d{{1,3}})\b")).expect("patrón"),
            Regex::new(r"\b[nN]\s*=\s*(?P<n>\d{1,3})\s*[,;]\s*M\s*[=:]\s*(?P<x>\d+[.,]\d{1,2})\b").expect("patrón"),
        ]
    })
}

/// La prueba GRIM (Brown y Heathers, 2017): con `n` respuestas enteras, no toda media es posible. Si cada persona da la media de
/// varios ítems, las respuestas son `n` por los ítems.
fn media(c: &Captures, items: Option<f64>) -> Option<(String, String)> {
    let n = c.name("n")?.as_str().parse::<f64>().ok()? * items.unwrap_or(1.0);
    let (x, medio) = *num(c.name("x")?.as_str())?.lecturas.last()?;
    // con más gente que decimales caben, cualquier media es posible: no dice nada
    if n < 2.0 || n * 2.0 * medio >= 1.0 {
        return None;
    }
    let cerca = (x * n).round() / n;
    let posible = [(x * n).floor() / n, (x * n).ceil() / n].iter().any(|m| (m - x).abs() <= medio + 1e-9);
    Some((if posible { "ok" } else { "no_cuadra" }.into(), format!("{cerca:.3}")))
}

/// Las cuentas de un texto, en el orden en que salen.
pub fn repasar(texto: &str, pagina: Option<i64>) -> Vec<Cuenta> {
    rehacer(texto, pagina, patrones::todas_de_una_cola(texto))
}

fn rehacer(texto: &str, pagina: Option<i64>, todas_de_una_cola: bool) -> Vec<Cuenta> {
    let escrito = crate::analisis::sin_enfasis(texto).replace(['\u{a0}', '\u{202f}', '\u{2009}', '\n'], " ");
    let limpio = patrones::a_su_altura(&escrito);
    // las palabras del texto, con sus subíndices
    let tal_cual = |a: usize, b: usize| escrito.chars().skip(limpio[..a].chars().count()).take(limpio[a..b].chars().count()).collect::<String>().split_whitespace().collect::<Vec<_>>().join(" ").trim_end_matches([',', ';']).to_string();
    let frase = |m: &regex::Match| patrones::frase(&limpio, m.start(), m.end());
    let mut v: Vec<(usize, usize, Cuenta)> = vec![];
    let mut anota = |m: regex::Match, clase: &str, r: Option<(String, String)>| {
        if let Some((estado, sale)) = r {
            if !v.iter().any(|(a, b, _)| m.start() < *b && *a < m.end()) {
                v.push((m.start(), m.end(), Cuenta { clase: clase.into(), texto: tal_cual(m.start(), m.end()), pagina, estado, sale }));
            }
        }
    };
    for (clase, re) in patrones() {
        for c in re.captures_iter(&limpio) {
            let m = c.get(0).expect("todo");
            let f = frase(&m);
            let bajo = f.to_lowercase();
            let dicho = Dicho { una_cola: todas_de_una_cola || patrones::una_cola(f), corregida: patrones::corregida(f), parcial: bajo.contains("parcial") || bajo.contains("partial") };
            anota(m, clase, valor_p(clase, &c, &dicho));
        }
    }
    for re in repartos() {
        for c in re.captures_iter(&limpio) {
            anota(c.get(0).expect("todo"), "porcentaje", porcentaje(&c));
        }
    }
    for re in medias() {
        for c in re.captures_iter(&limpio) {
            let m = c.get(0).expect("todo");
            anota(m, "media", media(&c, patrones::items(frase(&m))));
        }
    }
    // estas pueden compartir palabras con una cuenta de arriba: «R² = .45, F(3, 96) = 8.00, p < .001»
    v.extend(coherencia::mirar(&limpio).into_iter().map(|(a, b, clase, estado, sale)| (a, b, Cuenta { clase: clase.into(), texto: tal_cual(a, b), pagina, estado: estado.into(), sale })));
    v.sort_by_key(|x| x.0);
    v.into_iter().map(|x| x.2).collect()
}

/// Las de un documento, pasaje a pasaje y sin repetir las que caen en dos.
pub fn de_pasajes(pasajes: &[crate::biblioteca::Pasaje]) -> Vec<Cuenta> {
    let mut vistas = std::collections::HashSet::new();
    let todas = pasajes.iter().any(|p| patrones::todas_de_una_cola(&p.texto));
    pasajes.iter().flat_map(|p| rehacer(&p.texto, p.pagina, todas).into_iter().map(|c| Cuenta { pagina: p.pagina_de(&c.texto), ..c })).filter(|c| vistas.insert((c.texto.clone(), c.pagina))).collect()
}

#[cfg(test)]
mod dificiles;
#[cfg(test)]
mod pruebas {
    use super::*;

    fn uno(t: &str) -> (String, String, String) {
        let v = repasar(t, None);
        assert_eq!(v.len(), 1, "{t}: {v:?}");
        (v[0].clase.clone(), v[0].estado.clone(), v[0].sale.clone())
    }
    fn es(t: &str, clase: &str, estado: &str) {
        let (c, e, s) = uno(t);
        assert_eq!((c.as_str(), e.as_str()), (clase, estado), "{t} → {s}");
    }

    #[test]
    fn valores_p() {
        // formas de escribirlo que salen en artículos de verdad
        es("older (t = − 30.24, df = 8349, p < .001, d = − 0.95), more", "t", "ok");
        es("supported (χ2 (18) = 426.42, p < .001). We", "chi2", "ok");
        es("esfericidad de Bartlett (χ2(190) = 4497.68; p < .001). Los", "chi2", "ok");
        es("sentido de vida (H = 62.2 (3), p < .001), en", "H", "ok");
        es("adversity [t =−33.88(572), p <0.001; d =1.31]. The", "t", "ok");
        es("F(1, 45) = 4.10, η² = .08, p = .049", "F", "ok");
        es("t(235,9) = 1,55; p = 0,122", "t", "ok");
        es("χ2(4, N = 1,234) = 9.5, p = .05", "chi2", "ok");
        es("z = 1.96, p = .05", "z", "ok");
        es("r(120) = .29, p = .001", "r", "ok");
        es("χ²(1, N = 90) = 3.84, valor p = 0,05", "chi2", "ok");
    }

    #[test]
    fn lo_que_no_cuadra() {
        es("t(28) = 2.20, p = .01", "t", "no_cuadra");
        es("t(28) = 1.20, p < .05", "t", "cambia");
        es("F(2, 60) = 5.40, p = .12", "F", "cambia");
        es("t(28) = 1.80, p = .041", "t", "una_cola");
        es("Con una prueba unilateral, t(28) = 1.80, p = .041", "t", "ok");
        es("t(100) = 6.1, p = .000", "t", "cero");
        assert_eq!(uno("t(28) = 2.20, p = .01").2, "p = .036");
    }

    #[test]
    fn porcentajes_y_medias() {
        es("23 de 51 personas (45,1 %)", "porcentaje", "ok");
        es("Respondieron 23 de las 51 (54,1 %).", "porcentaje", "no_cuadra");
        es("45.1% (23/51)", "porcentaje", "ok");
        es("De los 40 participantes del grupo de taller, 13 (45 %) abandonaron.", "porcentaje", "no_cuadra");
        es("Of the 1,240 people invited, 310 responded (25%).", "porcentaje", "ok");
        es("De las 40 mujeres, 13 dejaron el programa (32,5 %).", "porcentaje", "ok");
        es("66 % (2 of 3)", "porcentaje", "ok");
        es("(M = 5.19, SD = 1.2, n = 28)", "media", "no_cuadra");
        es("(n = 28; M = 5,18)", "media", "ok");
    }

    #[test]
    fn lo_que_no_es_una_cuenta() {
        for t in ["(M = 5.19, SD = 1.2, n = 280)", "p < .05 en todos los casos", "α = .87 (n = 300)", "el 5 de 2020 (3 %)", "De los 40 participantes, la edad media fue 13 años y 45 % eran mujeres", "De 2015 a 2019, 13 estudios (45 %)", "Table 2 (b = −.030, SE = .034, p = .374)", "CFI = .95, RMSEA = .06, p = .03", "t = 2.1, p = .04"] {
            assert!(repasar(t, None).is_empty(), "{t}: {:?}", repasar(t, None));
        }
    }
}
