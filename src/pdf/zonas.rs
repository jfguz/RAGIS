//! Dónde está un texto en la página, y el texto de la página renglón a renglón.
use super::aparte::{pedir, Pide};
use super::{abrir, letras, limpiar_letra, Letra};
use serde::{Deserialize, Serialize};
use std::collections::HashMap;

/// Rectángulo de un texto en la página, en fracciones (0 a 1) del ancho y el alto.
#[derive(Serialize, Deserialize, Debug, Clone, PartialEq)]
pub struct Zona {
    pub x: f32,
    pub y: f32,
    pub ancho: f32,
    pub alto: f32,
}

fn plano(c: char) -> Option<char> {
    use unicode_normalization::UnicodeNormalization;
    let x = std::iter::once(c).nfkd().next()?;
    x.is_alphanumeric().then(|| x.to_lowercase().next().unwrap_or(x))
}

/// Dónde está un pasaje en la página: se busca por trozos de texto (sin signos ni espacios), así que una cabecera
/// en medio o un guion de fin de línea no lo impiden.
pub fn zonas(bytes: &[u8], pagina: usize, texto: &str) -> Result<Vec<Zona>, String> {
    Ok(varias(bytes, &[(pagina, texto.to_string())])?.pop().unwrap_or_default())
}

/// Como `zonas`, para varios textos a la vez: abre el PDF y lee cada página una sola vez.
pub fn varias(bytes: &[u8], pedidos: &[(usize, String)]) -> Result<Vec<Vec<Zona>>, String> {
    pedir(Pide::Zonas(pedidos.to_vec()), bytes)
}

pub(super) fn varias_aqui(bytes: &[u8], pedidos: &[(usize, String)]) -> Result<Vec<Vec<Zona>>, String> {
    let doc = abrir(bytes)?;
    let mut hojas: HashMap<usize, Option<(f32, f32, Vec<Letra>)>> = HashMap::new();
    Ok(pedidos
        .iter()
        .map(|(pagina, texto)| {
            let n = (*pagina).max(1);
            let hoja = hojas.entry(n).or_insert_with(|| doc.pages().get((n - 1) as _).ok().map(|p| (p.width().value.max(1.0), p.height().value.max(1.0), letras(&p))));
            hoja.as_ref().map(|(w, h, ls)| en_hoja(ls, *w, *h, texto)).unwrap_or_default()
        })
        .collect())
}

fn en_hoja(ls: &[Letra], w: f32, h: f32, texto: &str) -> Vec<Zona> {
    let (mut llano, mut indices) = (vec![], vec![]);
    for (i, l) in ls.iter().enumerate() {
        let mut s = String::new();
        limpiar_letra(l.c, &mut s);
        for c in s.chars().filter_map(plano) {
            llano.push(c);
            indices.push(i);
        }
    }
    let buscado: Vec<char> = texto.chars().filter_map(plano).collect();
    const TROZO: usize = 24;
    let mut marcadas = vec![false; ls.len()];
    let mut desde = 0;
    for t in buscado.chunks(TROZO) {
        let hallar = |ini: usize| (ini..llano.len().saturating_sub(t.len() - 1)).find(|&i| llano[i..i + t.len()] == *t);
        // un resto corto saldría en cualquier parte: solo vale justo detrás de lo anterior
        let corto = t.len() < 8 && buscado.len() >= 8;
        let sitio = if corto { hallar(desde).filter(|i| desde > 0 && i - desde < 40) } else { hallar(desde).or_else(|| hallar(0)) };
        if let Some(i) = sitio {
            (i..i + t.len()).for_each(|k| marcadas[indices[k]] = true);
            desde = i + t.len();
        }
    }
    // letras marcadas de la misma línea → un rectángulo
    let mut sal: Vec<(f32, f32, f32, f32)> = vec![];
    for (l, _) in ls.iter().zip(&marcadas).filter(|(l, m)| **m && l.der > l.izq) {
        match sal.last_mut() {
            Some(r) if (l.arriba - r.1).abs() < (r.3 - r.1) * 0.6 && l.izq >= r.0 - 1.0 && l.izq - r.2 < (r.3 - r.1) * 2.0 => {
                r.2 = r.2.max(l.der);
                r.1 = r.1.min(l.arriba);
                r.3 = r.3.max(l.abajo);
            }
            _ => sal.push((l.izq, l.arriba, l.der, l.abajo)),
        }
    }
    sal.into_iter().map(|(a, b, c, d)| Zona { x: a / w, y: b / h, ancho: (c - a) / w, alto: (d - b) / h }).collect()
}

/// Un trozo de renglón, para poder elegir texto con el ratón encima del dibujo de la página.
#[derive(Serialize, Deserialize, Debug, Clone)]
pub struct Renglon {
    pub t: String,
    #[serde(flatten)]
    pub zona: Zona,
}

/// El texto de una página en el orden en que se lee, renglón a renglón, cada uno con su sitio.
pub fn renglones(bytes: &[u8], pagina: usize) -> Result<Vec<Renglon>, String> {
    pedir(Pide::Renglones(pagina), bytes)
}

pub(super) fn renglones_aqui(bytes: &[u8], pagina: usize) -> Result<Vec<Renglon>, String> {
    let doc = abrir(bytes)?;
    let Ok(p) = doc.pages().get((pagina.max(1) - 1) as _) else { return Ok(vec![]) };
    let (w, h) = (p.width().value.max(1.0), p.height().value.max(1.0));
    let mut v: Vec<(String, f32, f32, f32, f32)> = vec![];
    // de la letra anterior, su borde izquierdo: las dos mitades de una ligadura («ﬁ») comparten el mismo sitio
    let mut antes = 0.0;
    for l in letras(&p).iter().filter(|l| !l.c.is_control() && !l.girada) {
        if l.c.is_whitespace() {
            if let Some(u) = v.last_mut().filter(|u| !u.0.ends_with(' ')) {
                u.0.push(' ');
            }
            continue;
        }
        let alto = (l.abajo - l.arriba).max(1.0);
        // el signo menos suele traer una caja el doble de alta que el renglón: cuenta su centro y no agranda la zona
        let (grande, centro) = (|u: f32| alto > u * 1.5, (l.abajo + l.arriba) / 2.0);
        match v.last_mut() {
            Some(u)
                if ((l.abajo - u.4).abs() < alto * 0.6 || (alto >= (u.4 - u.2) * 0.8 && centro > u.2 && centro < u.4))
                    && (l.izq >= u.3 - alto * 0.5 || (l.izq - antes).abs() < 0.5)
                    && l.izq - u.3 < alto * 1.8 =>
            {
                limpiar_letra(l.c, &mut u.0);
                if !grande(u.4 - u.2) {
                    u.2 = u.2.min(l.arriba);
                    u.4 = u.4.max(l.abajo);
                }
                u.3 = u.3.max(l.der);
            }
            _ => {
                let mut t = String::new();
                limpiar_letra(l.c, &mut t);
                v.push((t, l.izq, l.arriba, l.der, l.abajo));
            }
        }
        antes = l.izq;
    }
    let n = |x: f32| (x * 1e5).round() / 1e5;
    Ok(v.into_iter().filter(|x| !x.0.trim().is_empty()).map(|(t, a, b, c, d)| Renglon { t: t.trim_end().into(), zona: Zona { x: n(a / w), y: n(b / h), ancho: n((c - a) / w), alto: n((d - b) / h) } }).collect())
}
