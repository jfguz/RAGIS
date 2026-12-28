//! Lo que conviene mirar antes de fiarse del resultado: estudios que entran dos veces, cifras que no cuadran o que parecen de
//! otra cosa. Son avisos y no filtros: el análisis se hace igual, y la persona decide.
use super::{efecto, Entrada, Estudio, Z95};
use crate::texto::normalizar;

fn quien(e: &Entrada, i: usize) -> String {
    let n = e.estudios[i].nombre.trim();
    format!("{}. «{}»", i + 1, if n.is_empty() { "—" } else { n })
}

pub(super) fn nombres(e: &Entrada, m: &[usize]) -> String {
    m.iter().map(|&i| quien(e, i)).collect::<Vec<_>>().join("; ")
}

/// Las filas que comparten algo, de dos en adelante. `igual` se compara con la primera de cada montón.
fn montones(cuales: &[usize], igual: impl Fn(usize, usize) -> bool) -> Vec<Vec<usize>> {
    let mut v: Vec<Vec<usize>> = vec![];
    for &i in cuales {
        match v.iter_mut().find(|m| igual(m[0], i)) {
            Some(m) => m.push(i),
            None => v.push(vec![i]),
        }
    }
    v.retain(|m| m.len() > 1);
    v
}

/// ¿Son del mismo estudio? Por su artículo o, si alguna no lo tiene, por su nombre.
fn uno_mismo(a: &Estudio, b: &Estudio) -> bool {
    match (a.doc_id, b.doc_id) {
        (Some(x), Some(y)) => x == y,
        _ => !a.nombre.trim().is_empty() && normalizar(a.nombre.trim()) == normalizar(b.nombre.trim()),
    }
}

/// De qué estudio es cada fila: las que son del mismo llevan el mismo número.
pub(super) fn de_que_estudio(e: &Entrada) -> Vec<usize> {
    let mut v: Vec<usize> = (0..e.estudios.len()).collect();
    for m in montones(&v.clone(), |a, b| uno_mismo(&e.estudios[a], &e.estudios[b])) {
        m.iter().for_each(|&i| v[i] = m[0]);
    }
    v
}

/// Los dos grupos de un estudio, con lo que se sepa de ellos.
fn grupos(medida: &str, s: &Estudio) -> [Option<[f64; 3]>; 2] {
    match medida {
        "smd" | "md" => [(s.m1, s.de1, s.n1), (s.m2, s.de2, s.n2)].map(|(m, de, n)| Some([m?, de?, n?])),
        // con ningún caso, que dos grupos coincidan no dice nada
        "or" | "rr" => [(s.a, s.b), (s.c, s.d2)].map(|(si, no)| Some([si.filter(|x| *x > 0.0)?, no?, 0.0])),
        _ => [None, None],
    }
}

/// Cuántos decimales trae la cifra que más tiene: al redondear se pudo mover media unidad del último.
fn redondeo(v: &[f64]) -> f64 {
    let d = v.iter().map(|x| x.to_string().split_once('.').map_or(0, |p| p.1.len())).max().unwrap_or(0);
    0.5 * 10f64.powi(-(d as i32))
}

/// ¿Está el intervalo claramente descentrado, más de lo que explica el redondeo?
fn descentrado(est: f64, li: f64, ls: f64, log: bool) -> bool {
    let u = redondeo(&[est, li, ls]);
    let (y, a, b, margen) = if log { (est.ln(), li.ln(), ls.ln(), u * (1.0 / est + 0.5 / li + 0.5 / ls)) } else { (est, li, ls, 2.0 * u) };
    (y - (a + b) / 2.0).abs() > 0.1 * (b - a) + margen
}

pub fn avisos(e: &Entrada) -> Vec<String> {
    let mut v = vec![];
    let (medida, log) = (e.medida.as_str(), matches!(e.medida.as_str(), "or" | "rr" | "hr"));
    let entran: Vec<(usize, f64, f64)> = e.estudios.iter().enumerate().filter_map(|(i, s)| efecto(medida, s).ok().map(|(y, v)| (i, y, v))).filter(|x| x.1.is_finite() && x.2.is_finite() && x.2 > 0.0).collect();
    let cuales: Vec<usize> = entran.iter().map(|x| x.0).collect();
    let nombres = |m: &[usize]| nombres(e, m);
    let de = |i: usize| entran.iter().find(|x| x.0 == i).map_or((0.0, 0.0), |x| (x.1, x.2));

    let mismas = |a: usize, b: usize| de(a) == de(b);
    let iguales = montones(&cuales, mismas);
    for m in &iguales {
        v.push(format!("Hay filas con las mismas cifras: {}. Si es el mismo estudio, deja una sola: repetido cuenta de más y estrecha el intervalo sin motivo.", nombres(m)));
    }
    let s = |i: usize| &e.estudios[i];
    for m in montones(&cuales, |a, b| uno_mismo(s(a), s(b))) {
        if !m.iter().all(|&i| mismas(m[0], i)) {
            v.push(format!("El mismo estudio está varias veces: {}. Si son resultados de las mismas personas no son independientes, y el intervalo sale más estrecho de lo debido: deja uno por estudio.", nombres(&m)));
        }
    }
    // el grupo de comparación repetido: el primero o el segundo, igual en dos filas y con el otro distinto
    for lado in [1, 0] {
        let g = |i: usize| grupos(medida, s(i));
        for m in montones(&cuales, |a, b| g(a)[lado].is_some() && g(a)[lado] == g(b)[lado] && g(a)[1 - lado] != g(b)[1 - lado]) {
            v.push(format!("Hay un grupo idéntico en varias filas: {}. Si es el mismo grupo de comparación, sus personas cuentan más de una vez: une los otros grupos en uno o reparte entre las filas las personas del común.", nombres(&m)));
        }
    }
    for &(i, y, var) in &entran {
        let x = s(i);
        let tabla = [x.a, x.b, x.c, x.d2];
        let con_tabla = matches!(medida, "or" | "rr") && tabla.iter().all(Option::is_some);
        if con_tabla && ((x.a, x.c) == (Some(0.0), Some(0.0)) || (x.b, x.d2) == (Some(0.0), Some(0.0))) {
            v.push(format!("{}: en los dos grupos el resultado le pasó a todos o a nadie, y eso no dice nada de la razón entre ellos. Lo habitual es no combinarlo; aquí entra con 0,5 en cada casilla.", quien(e, i)));
        }
        if let (false, true, Some(est), Some(li), Some(ls)) = (con_tabla, log || (medida == "generico" && x.ee.is_none()), x.estimacion, x.li, x.ls) {
            if descentrado(est, li, ls, log) {
                v.push(if log {
                    format!("{}: la estimación no cae en el centro de su intervalo (en logaritmos), como suele pasar en una razón. Comprueba las tres cifras.", quien(e, i))
                } else {
                    format!("{}: la estimación no cae en el centro de su intervalo. Si es una razón (OR, RR o HR), elige esa medida, que se combina en logaritmos; si no, comprueba las tres cifras.", quien(e, i))
                });
            }
        }
        // la g, también cuando se combinan los puntos de la escala
        let g = if medida == "md" { efecto("smd", x).map_or(0.0, |g| g.0) } else if medida == "smd" { y } else { 0.0 };
        if g.abs() > 3.0 {
            v.push(format!("{}: los grupos se separan más de tres desviaciones típicas, algo muy raro. Comprueba que no se haya puesto el error típico como desviación típica (la desviación es el error por la raíz de n).", quien(e, i)));
        }
        // con todos los demás claros hacia un lado, uno claro hacia el otro
        let lado = |y: f64, var: f64| if y.abs() > Z95 * var.sqrt() { y.signum() } else { 0.0 };
        let (mio, al_otro) = (lado(y, var), entran.iter().filter(|o| lado(o.1, o.2) == -lado(y, var)).count());
        if mio != 0.0 && al_otro >= 2 && entran.iter().filter(|o| lado(o.1, o.2) == mio).count() == 1 && 3 * al_otro >= 2 * (entran.len() - 1) {
            v.push(format!("{}: va claramente al revés que los demás. Comprueba que su escala no puntúe al contrario y que los grupos no estén cambiados.", quien(e, i)));
        }
    }
    v
}

#[cfg(test)]
mod pruebas {
    use super::*;

    fn aviso(medida: &str, estudios: Vec<Estudio>) -> String {
        avisos(&Entrada { medida: medida.into(), estudios, ..Default::default() }).join("\n")
    }

    fn r(nombre: &str, r: f64, n: f64) -> Estudio {
        Estudio { nombre: nombre.into(), r: Some(r), n: Some(n), ..Default::default() }
    }

    #[test]
    fn el_mismo_estudio_varias_veces() {
        let a = aviso("r", vec![r("Paz (2019)", 0.45, 80.0), r("Paz (2019)", 0.45, 80.0), r("Otro nombre", 0.45, 80.0), r("Gil (2020)", 0.10, 90.0)]);
        assert!(a.contains("mismas cifras: 1. «Paz (2019)»; 2. «Paz (2019)»; 3. «Otro nombre».") && !a.contains("varias veces"), "{a}");
        let a = aviso("r", vec![r("Paz (2019)", 0.45, 80.0), r("paz (2019) ", 0.30, 80.0), r("Gil (2020)", 0.10, 90.0)]);
        assert!(a.contains("El mismo estudio está varias veces: 1. «Paz (2019)»; 2. «paz (2019)».") && !a.contains("mismas cifras"), "{a}");
        // dos artículos distintos del mismo año no son el mismo
        let doc = |i, x: Estudio| Estudio { doc_id: Some(i), ..x };
        assert_eq!(aviso("r", vec![doc(1, r("Paz (2019)", 0.45, 80.0)), doc(2, r("Paz (2019)", 0.30, 60.0)), doc(3, r("Gil (2020)", 0.10, 90.0))]), "");
        assert!(aviso("r", vec![doc(1, r("Paz (2019), a", 0.45, 80.0)), doc(1, r("Paz (2019), b", 0.30, 80.0))]).contains("varias veces"));
    }

    #[test]
    fn el_mismo_grupo_de_comparacion() {
        let m = |m1: f64, m2: f64, de2: f64| Estudio { nombre: "E".to_string() + &m1.to_string(), m1: Some(m1), de1: Some(4.0), n1: Some(30.0), m2: Some(m2), de2: Some(de2), n2: Some(30.0), ..Default::default() };
        for medida in ["smd", "md"] {
            assert!(aviso(medida, vec![m(24.1, 22.0, 3.9), m(23.0, 22.0, 3.9), m(21.0, 20.0, 5.0)]).contains("idéntico en varias filas: 1. «E24.1»; 2. «E23»."));
            assert_eq!(aviso(medida, vec![m(24.1, 22.0, 3.9), m(23.0, 22.0, 3.8), m(21.0, 20.0, 5.0)]), "");
        }
        let t = |a: f64, b: f64, c: f64, d: f64| Estudio { nombre: format!("T{a}"), a: Some(a), b: Some(b), c: Some(c), d2: Some(d), ..Default::default() };
        assert!(aviso("or", vec![t(10.0, 20.0, 5.0, 25.0), t(12.0, 18.0, 5.0, 25.0)]).contains("grupo idéntico"));
        assert_eq!(aviso("or", vec![t(1.0, 20.0, 0.0, 25.0), t(2.0, 18.0, 0.0, 25.0)]), "", "sin casos, coincidir es fácil");
        let a = aviso("rr", vec![t(0.0, 20.0, 0.0, 22.0), t(12.0, 18.0, 5.0, 25.0), t(3.0, 0.0, 4.0, 0.0)]);
        assert!(a.contains("1. «T0»: en los dos grupos") && a.contains("3. «T3»: en los dos grupos") && a.lines().count() == 2, "{a}");
    }

    #[test]
    fn cifras_que_no_cuadran() {
        let i = |est: f64, li: f64, ls: f64| Estudio { nombre: est.to_string(), estimacion: Some(est), li: Some(li), ls: Some(ls), ..Default::default() };
        assert!(aviso("or", vec![i(2.0, 1.9, 9.0), i(0.71, 0.58, 0.87)]).contains("1. «2»: la estimación no cae en el centro"));
        // publicadas con uno o dos decimales
        assert_eq!(aviso("or", vec![i(0.71, 0.58, 0.87), i(1.8, 1.2, 2.7), i(0.1, 0.0498, 0.2008), i(1.03, 1.01, 1.05), i(3.0, 1.0, 9.0), i(0.02, 0.01, 0.05)]), "");
        assert!(aviso("generico", vec![i(2.04, 1.02, 4.08), i(0.3, 0.1, 0.5)]).contains("1. «2.04»: la estimación no cae en el centro de su intervalo. Si es una razón"));
        assert_eq!(aviso("generico", vec![i(0.2, 0.05, 0.35), i(0.3, 0.1, 0.5), i(0.12, 0.03, 0.22)]), "");
        // errores típicos en vez de desviaciones: 4,2/√30 = 0,77
        let m = |de: f64| Estudio { nombre: de.to_string(), m1: Some(24.1), de1: Some(de), n1: Some(30.0), m2: Some(20.0), de2: Some(de), n2: Some(28.0), ..Default::default() };
        for medida in ["smd", "md"] {
            assert!(aviso(medida, vec![m(0.77), m(4.2)]).starts_with("1. «0.77»: los grupos se separan"));
        }
        let a = aviso("r", vec![r("A", 0.4, 100.0), r("B", 0.5, 90.0), r("C", -0.45, 120.0), r("D", 0.35, 200.0), r("E", 0.05, 60.0)]);
        assert!(a.contains("3. «C»: va claramente al revés") && a.lines().count() == 1, "{a}");
        assert_eq!(aviso("r", vec![r("A", 0.4, 100.0), r("B", -0.5, 90.0), r("C", -0.45, 120.0), r("D", 0.35, 200.0)]), "", "divididos no es uno al revés");
    }
}
