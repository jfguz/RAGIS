//! Mapa de la biblioteca: por temas (qué artículos se parecen), por citas (quién cita a quién y qué falta) y huecos
//! (combinaciones que nadie ha estudiado entre los artículos que tienes).
pub mod categorias;
pub mod citas;
pub mod dibujo;
pub mod grupos;
pub mod historia;
pub mod huecos;
pub mod temas;

/// Un documento en el mapa.
#[derive(Debug, Clone, Default, serde::Serialize)]
pub struct Nodo {
    pub id: i64,
    pub titulo: String,
    /// «Steger et al., 2006»
    pub cita: String,
    pub anio: Option<i64>,
    pub grupo: usize,
    pub x: f64,
    pub y: f64,
    /// Radio del punto: crece con las citas recibidas o con los vecinos.
    pub r: f64,
    pub con_texto: bool,
}

#[derive(Debug, Clone, serde::Serialize)]
pub struct Arista {
    /// En el mapa de citas, `a` cita a `b`.
    pub a: i64,
    pub b: i64,
    pub peso: f64,
}

pub const ANCHO: f64 = 1200.0;
pub const ALTO: f64 = 800.0;

/// Coloca los puntos por fuerzas (Fruchterman-Reingold), siempre igual para los mismos datos. Con `fijar_x`, cada punto
/// se queda en su altura horizontal (el año) y solo se mueve en vertical.
pub fn colocar(nodos: &mut [Nodo], aristas: &[(usize, usize, f64)], fijar_x: bool) {
    let n = nodos.len();
    if n == 0 {
        return;
    }
    let mut pos: Vec<(f64, f64)> = nodos
        .iter()
        .enumerate()
        .map(|(i, p)| {
            // cada grupo empieza en su sector, y dentro de él en espiral
            let (a, r) = (p.grupo as f64 * 2.399963, (p.grupo as f64 + 1.0).sqrt() * 110.0);
            let (b, s) = (i as f64 * 2.399963, 12.0 + (i % 17) as f64 * 5.0);
            let x = if fijar_x { p.x } else { ANCHO / 2.0 + r * a.cos() + s * b.cos() };
            (x, ALTO / 2.0 + r * a.sin() + s * b.sin())
        })
        .collect();
    let k = (ANCHO * ALTO / n as f64).sqrt() * 0.62;
    let mut temp = ANCHO / 9.0;
    let vueltas = if n > 700 { 140 } else { 320 };
    for _ in 0..vueltas {
        let mut d = vec![(0.0f64, 0.0f64); n];
        for i in 0..n {
            for j in (i + 1)..n {
                let (dx, dy) = (pos[i].0 - pos[j].0, pos[i].1 - pos[j].1);
                let q = (dx * dx + dy * dy).max(0.01);
                // empuje entre puntos: k²/distancia, algo mayor entre grupos distintos
                let f = k * k / q * if nodos[i].grupo == nodos[j].grupo { 1.0 } else { 1.7 };
                d[i].0 += dx * f;
                d[i].1 += dy * f;
                d[j].0 -= dx * f;
                d[j].1 -= dy * f;
            }
        }
        for &(a, b, peso) in aristas {
            let (dx, dy) = (pos[a].0 - pos[b].0, pos[a].1 - pos[b].1);
            let f = (dx * dx + dy * dy).sqrt() / k * peso * if nodos[a].grupo == nodos[b].grupo { 1.0 } else { 0.35 };
            d[a].0 -= dx * f;
            d[a].1 -= dy * f;
            d[b].0 += dx * f;
            d[b].1 += dy * f;
        }
        for i in 0..n {
            let l = (d[i].0 * d[i].0 + d[i].1 * d[i].1).sqrt().max(0.01);
            if !fijar_x {
                pos[i].0 += d[i].0 / l * l.min(temp);
                pos[i].0 += (ANCHO / 2.0 - pos[i].0) * 0.012;
            }
            pos[i].1 += d[i].1 / l * l.min(temp);
            pos[i].1 += (ALTO / 2.0 - pos[i].1) * 0.012;
        }
        temp = (temp * 0.982).max(1.0);
    }
    let extremo = |v: &dyn Fn(&(f64, f64)) -> f64| pos.iter().fold((f64::MAX, f64::MIN), |(a, b), p| (a.min(v(p)), b.max(v(p))));
    let ((x0, x1), (y0, y1)) = (extremo(&|p| p.0), extremo(&|p| p.1));
    let encajar = |v: f64, a: f64, b: f64, tam: f64| if b - a < 1e-6 { tam / 2.0 } else { 50.0 + (v - a) / (b - a) * (tam - 100.0) };
    for (p, (x, y)) in nodos.iter_mut().zip(&pos) {
        if !fijar_x {
            p.x = encajar(*x, x0, x1, ANCHO);
        }
        p.y = encajar(*y, y0, y1, ALTO);
    }
    separar(nodos, fijar_x);
    for p in nodos.iter_mut() {
        p.x = (p.x * 10.0).round() / 10.0;
        p.y = (p.y * 10.0).round() / 10.0;
    }
}

/// Aparta los puntos que se pisan, para poder pulsar cada uno.
fn separar(nodos: &mut [Nodo], solo_y: bool) {
    for _ in 0..60 {
        let mut movido = false;
        for i in 0..nodos.len() {
            for j in (i + 1)..nodos.len() {
                let minimo = nodos[i].r + nodos[j].r + 4.0;
                let (mut dx, mut dy) = (nodos[j].x - nodos[i].x, nodos[j].y - nodos[i].y);
                let dist = (dx * dx + dy * dy).sqrt();
                if dist >= minimo {
                    continue;
                }
                movido = true;
                if dist < 0.01 {
                    (dx, dy) = (0.0, 1.0);
                } else {
                    (dx, dy) = (dx / dist, dy / dist);
                }
                let m = (minimo - dist) / 2.0 + 0.1;
                if solo_y {
                    let s = if dy < 0.0 { -1.0 } else { 1.0 };
                    nodos[i].y -= s * m;
                    nodos[j].y += s * m;
                } else {
                    nodos[i].x -= dx * m;
                    nodos[i].y -= dy * m;
                    nodos[j].x += dx * m;
                    nodos[j].y += dy * m;
                }
            }
        }
        for p in nodos.iter_mut() {
            p.x = p.x.clamp(p.r + 4.0, ANCHO - p.r - 4.0);
            p.y = p.y.clamp(p.r + 4.0, ALTO - p.r - 4.0);
        }
        if !movido {
            break;
        }
    }
}

#[cfg(test)]
mod pruebas {
    use super::*;

    #[test]
    fn colocacion_estable_y_sin_pisarse() {
        let n = |i: usize| Nodo { id: i as i64, grupo: i % 3, r: 8.0, x: 100.0 + i as f64 * 30.0, ..Default::default() };
        let aristas: Vec<(usize, usize, f64)> = (0..27).map(|i| (i, i + 3, 1.0)).collect();
        let mut a: Vec<Nodo> = (0..30).map(n).collect();
        let mut b = a.clone();
        colocar(&mut a, &aristas, false);
        colocar(&mut b, &aristas, false);
        assert!(a.iter().zip(&b).all(|(x, y)| (x.x, x.y) == (y.x, y.y)));
        for i in 0..30 {
            assert!(a[i].x > 0.0 && a[i].x < ANCHO && a[i].y > 0.0 && a[i].y < ALTO);
            for j in 0..i {
                assert!(((a[i].x - a[j].x).powi(2) + (a[i].y - a[j].y).powi(2)).sqrt() > 15.0);
            }
        }
        // los de un mismo grupo quedan más cerca entre sí que de los demás
        let media = |igual: bool| { let v: Vec<f64> = (0..30).flat_map(|i| (0..i).map(move |j| (i, j))).filter(|(i, j)| (a[*i].grupo == a[*j].grupo) == igual).map(|(i, j)| ((a[i].x - a[j].x).powi(2) + (a[i].y - a[j].y).powi(2)).sqrt()).collect(); v.iter().sum::<f64>() / v.len() as f64 };
        assert!(media(true) < media(false) * 0.8);
        let mut c: Vec<Nodo> = (0..30).map(n).collect();
        colocar(&mut c, &aristas, true);
        assert!(c.iter().enumerate().all(|(i, p)| (p.x - (100.0 + i as f64 * 30.0)).abs() < 0.2));
    }
}
