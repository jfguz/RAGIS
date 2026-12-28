//! Las tablas de un artículo que no cuadran consigo mismas: porcentajes que no salen de su base. Y la edad que dan, para compararla
//! con la del texto.
use super::interna::{decimal, entero, Contradiccion, Dato, Lado, Zona};
use crate::analisis::tablas::{celdas, separador};
use crate::biblioteca::Pasaje;
use regex::Regex;
use std::sync::OnceLock;

struct Patrones {
    base: Regex,
    celda: Regex,
    media: Regex,
    pesada: Regex,
    edad: Regex,
}

fn p() -> &'static Patrones {
    static P: OnceLock<Patrones> = OnceLock::new();
    P.get_or_init(|| {
        let re = |r: &str| Regex::new(r).expect("patrón");
        Patrones {
            base: re(r"\b[nN]\s*=\s*(\d{1,3}(?:[., ]\d{3})+|\d+)\b"),
            celda: re(r"^(?P<n>\d{1,3}(?:[., ]\d{3})+|\d+)\s*[(\[]\s*(?P<p>\d{1,3}(?:[.,]\d+)?)\s*%?\s*[)\]]$"),
            media: re(r"^(?P<m>\d{1,2}(?:[.,]\d+)?)\s*(?:years|años)?\s*(?:[(\[]|±)\s*(?P<s>\d{1,2}[.,]\d+)\s*[)\]]?$"),
            pesada: re(r"(?i)weight(?:ed|s)\b|ponderad|imput"),
            edad: re(r"(?i)^(?:mean |average )?(?:age|edad)\b(?:[^|]*)$"),
        }
    })
}

/// ¿Sale ese número en el texto, y no dentro de otro?
pub(super) fn esta(t: &str, x: &str) -> bool {
    t.match_indices(x).any(|(i, _)| {
        let otro = |c: Option<char>| c.is_some_and(|c| c.is_ascii_digit());
        !otro(t[..i].chars().next_back()) && !otro(t[i + x.len()..].chars().next())
    })
}

/// ¿Está el porcentaje escrito más lejos del que sale de lo que explican redondear y ajustar para que sumen cien?
pub(super) fn lejos(real: f64, (dicho, d): (f64, i32)) -> bool {
    (real - dicho).abs() > (1.6 * 10f64.powi(-d)).max(0.15)
}

struct Tabla<'a> {
    rotulos: Vec<&'a str>,
    titulo: String,
    filas: Vec<Vec<&'a str>>,
}

fn leer(t: &str) -> Option<Tabla<'_>> {
    let l: Vec<&str> = t.lines().map(str::trim).filter(|l| !l.is_empty()).collect();
    let s = l.iter().position(|l| separador(l)).filter(|i| *i > 0)?;
    Some(Tabla { rotulos: celdas(l[s - 1]), titulo: l[..s - 1].join(" "), filas: l[s + 1..].iter().take_while(|l| l.starts_with('|')).map(|l| celdas(l)).collect() })
}

/// La base de una columna: «Total (N = 6620)» en su rótulo o una fila «n» con las de todas.
fn base(t: &Tabla, i: usize) -> Option<i64> {
    let en = |x: &str| {
        let mut v = p().base.captures_iter(x).filter_map(|c| entero(&c[1]));
        v.next().filter(|_| v.next().is_none())
    };
    let fila = || t.filas.iter().take(2).find(|f| matches!(f[0].trim(), "n" | "N")).and_then(|f| entero(f.get(i)?));
    en(t.rotulos.get(i)?).or_else(fila).filter(|n| *n >= 10)
}

/// Una casilla «cantidad (porcentaje)»: su fila, la cantidad y el porcentaje con sus decimales.
type Casilla = (usize, i64, (f64, i32));

/// Un porcentaje que no sale de su base. Solo se dice cuando no hay otra explicación: las cantidades de ese apartado suman justo la
/// base de la columna, así que no falta nadie, y al menos tres casillas de otros apartados sí salen de ella, así que no están
/// ponderados ni cuentan por filas.
pub(super) fn bases(pas: &Pasaje) -> Vec<Contradiccion> {
    let Some(t) = leer(&pas.texto) else { return vec![] };
    if p().pesada.is_match(&pas.texto) {
        return vec![];
    }
    let mut v = vec![];
    for i in 1..t.rotulos.len() {
        let Some(n) = base(&t, i) else { continue };
        // los apartados: seguidas las filas con «cantidad (porcentaje)», cortadas por las que no lo son
        let mut apartados: Vec<Vec<Casilla>> = vec![vec![]];
        for (k, f) in t.filas.iter().enumerate() {
            let leida = f.get(i).and_then(|c| p().celda.captures(c)).and_then(|c| Some((k, entero(&c["n"])?, decimal(&c["p"])?)));
            match leida {
                Some(x) if x.1 <= n => apartados.last_mut().expect("hay uno").push(x),
                _ => apartados.push(vec![]),
            }
        }
        let real = |a: i64| 100.0 * a as f64 / n as f64;
        let bien = |a: &[Casilla]| a.iter().filter(|x| !lejos(real(x.1), x.2)).count();
        for (j, a) in apartados.iter().enumerate() {
            let otros: usize = apartados.iter().enumerate().filter(|(k, _)| *k != j).map(|(_, a)| bien(a)).sum();
            if a.len() < 2 || a.iter().map(|x| x.1).sum::<i64>() != n || bien(a) == a.len() || otros < 3 {
                continue;
            }
            let peor = a.iter().max_by(|x, y| (real(x.1) - x.2 .0).abs().total_cmp(&(real(y.1) - y.2 .0).abs())).expect("no está vacío");
            let (f, de) = (&t.filas[peor.0], t.filas[..a[0].0].last().filter(|f| f.iter().skip(1).all(|c| c.is_empty())).map(|f| f[0]).unwrap_or(""));
            let celda = f[i].to_string();
            v.push(Contradiccion {
                clase: "base",
                n: Some(n),
                valores: vec![peor.1.to_string(), format!("{} %", celda.rsplit(['(', '[']).next().unwrap_or("").trim_matches([')', ']', '%', ' ']))],
                sale: format!("{:.1} %", real(peor.1)),
                lados: vec![Lado { frase: format!("{} — {}: {celda}", [de, f[0]].iter().filter(|x| !x.is_empty()).copied().collect::<Vec<_>>().join(" · "), t.rotulos[i]), pagina: pas.pagina, texto: celda }],
            });
        }
    }
    v
}

/// «Edad | 49,22 ± 21,15», si la tabla habla de todos: con una sola columna de cifras, o en la del total.
pub(super) fn edades(pas: &Pasaje, zona: Zona) -> Vec<Dato> {
    let Some(t) = leer(&pas.texto) else { return vec![] };
    let total = |r: &str| ["total", "overall", "all participants", "full sample", "todos", "muestra total"].iter().any(|k| r.to_lowercase().contains(k));
    let i = match t.rotulos.len() {
        2 => 1,
        _ => match t.rotulos.iter().position(|r| total(r)) {
            Some(i) if i > 0 => i,
            _ => return vec![],
        },
    };
    let Some(f) = t.filas.iter().find(|f| p().edad.is_match(f[0]) && !f[0].to_lowercase().contains("median")) else { return vec![] };
    let Some(c) = f.get(i).and_then(|c| p().media.captures(c)) else { return vec![] };
    let unico = |x: &str| { let v: std::collections::BTreeSet<i64> = p().base.captures_iter(x).filter_map(|c| entero(&c[1])).collect(); v.first().copied().filter(|_| v.len() == 1) };
    let n = base(&t, i).or_else(|| unico(&t.titulo));
    let lado = Lado { frase: format!("{} — {}: {}", t.titulo.chars().take(90).collect::<String>(), f[0], f[i]), pagina: pas.pagina, texto: f[i].to_string() };
    ["edad", "desviacion"].into_iter().zip(["m", "s"]).filter_map(|(medida, k)| {
        let x = decimal(&c[k])?;
        let con = c[if k == "m" { "s" } else { "m" }].replace(',', ".");
        (k == "s" || (8.0..100.0).contains(&x.0)).then(|| Dato { medida, x, y: 0.0, con, escrito: c[k].to_string(), n, marcas: Default::default(), zona, varios: false, ingles: false, firme: true, lado: lado.clone() })
    }).collect()
}
