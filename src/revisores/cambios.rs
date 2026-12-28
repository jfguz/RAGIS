//! Qué cambió entre la versión que se envió y la nueva, frase a frase. No interpreta nada: compara.
use crate::texto;
use serde::{Deserialize, Serialize};
use std::collections::HashSet;

#[derive(Serialize, Deserialize, Debug, Clone, PartialEq, Default)]
#[serde(default)]
pub struct Cambio {
    /// El título del apartado de la versión nueva donde está (o de la antigua, si solo se quitó).
    pub apartado: String,
    pub antes: String,
    pub despues: String,
}

/// Las frases del texto, cada una con el apartado en que está.
fn frases(t: &str) -> Vec<(String, String)> {
    let mut apartado = String::new();
    let mut v = vec![];
    for l in t.lines().map(str::trim).filter(|l| !l.is_empty()) {
        if l.starts_with('#') {
            apartado = l.trim_start_matches('#').trim().to_string();
            v.push((apartado.clone(), apartado.clone()));
            continue;
        }
        v.extend(texto::frases(l).into_iter().map(|f| (apartado.clone(), f)));
    }
    v
}

/// Los tramos que no están igual en las dos versiones.
pub fn comparar(antes: &str, despues: &str) -> Vec<Cambio> {
    let (a, b) = (frases(antes), frases(despues));
    let clave = |v: &[(String, String)]| v.iter().map(|x| texto::normalizar(&x.1)).collect::<Vec<_>>();
    let (ka, kb) = (clave(&a), clave(&b));
    // lo igual al principio y al final no hace falta compararlo: el resto cabe en una tabla
    let ini = ka.iter().zip(&kb).take_while(|(x, y)| x == y).count();
    let fin = ka[ini..].iter().rev().zip(kb[ini..].iter().rev()).take_while(|(x, y)| x == y).count();
    let (xa, xb) = (&ka[ini..ka.len() - fin], &kb[ini..kb.len() - fin]);
    let (n, m) = (xa.len(), xb.len());
    if n.saturating_mul(m) > 60_000_000 {
        // dos libros distintos: sin alinear, cada frase que no está en la otra versión
        let (ea, eb): (HashSet<&String>, HashSet<&String>) = (ka.iter().collect(), kb.iter().collect());
        let quitadas = a.iter().zip(&ka).filter(|(_, k)| !eb.contains(k)).map(|((ap, f), _)| Cambio { apartado: ap.clone(), antes: f.clone(), despues: String::new() });
        return b.iter().zip(&kb).filter(|(_, k)| !ea.contains(k)).map(|((ap, f), _)| Cambio { apartado: ap.clone(), antes: String::new(), despues: f.clone() }).chain(quitadas).collect();
    }
    let mut l = vec![0u32; (n + 1) * (m + 1)];
    let en = |i: usize, j: usize| i * (m + 1) + j;
    for i in (0..n).rev() {
        for j in (0..m).rev() {
            l[en(i, j)] = if xa[i] == xb[j] { l[en(i + 1, j + 1)] + 1 } else { l[en(i + 1, j)].max(l[en(i, j + 1)]) };
        }
    }
    let (mut i, mut j) = (0, 0);
    let mut sal: Vec<Cambio> = vec![];
    let mut actual: Option<Cambio> = None;
    let poner = |s: &mut String, x: &str| {
        if !s.is_empty() {
            s.push(' ');
        }
        s.push_str(x);
    };
    while i < n || j < m {
        if i < n && j < m && xa[i] == xb[j] {
            sal.extend(actual.take());
            (i, j) = (i + 1, j + 1);
        } else if j < m && (i == n || l[en(i, j + 1)] >= l[en(i + 1, j)]) {
            let (ap, f) = &b[ini + j];
            // un cambio no junta dos apartados
            if actual.as_ref().is_some_and(|c| !c.despues.is_empty() && c.apartado != *ap) {
                sal.extend(actual.take());
            }
            let c = actual.get_or_insert_with(Cambio::default);
            c.apartado = ap.clone();
            poner(&mut c.despues, f);
            j += 1;
        } else {
            let (ap, f) = &a[ini + i];
            let c = actual.get_or_insert_with(|| Cambio { apartado: ap.clone(), ..Default::default() });
            poner(&mut c.antes, f);
            i += 1;
        }
    }
    sal.extend(actual);
    sal
}

/// ¿El texto nuevo sigue diciendo lo que se señaló como cambio? Si solo se quitó algo, que siga sin estar.
pub fn sigue(c: &Cambio, despues: &str) -> bool {
    let t = texto::normalizar(despues);
    let esta = |x: &str| texto::frases(x).iter().all(|f| t.contains(&texto::normalizar(f)));
    if c.despues.is_empty() { !esta(&c.antes) } else { esta(&c.despues) }
}

#[cfg(test)]
mod pruebas {
    use super::*;

    #[test]
    fn solo_lo_que_cambia_y_donde() {
        let a = "# Método\nParticiparon 48 personas. Se usó el PIL.\n# Discusión\nEl propósito reduce la mortalidad. Hacen falta más estudios. Fin.";
        let b = "# Método\nParticiparon 48 personas. La potencia fue de 0,80. Se usó el PIL.\n# Discusión\nEl propósito se asoció con menor mortalidad. Hacen falta más estudios.";
        let v = comparar(a, b);
        assert_eq!(v, vec![
            Cambio { apartado: "Método".into(), antes: "".into(), despues: "La potencia fue de 0,80.".into() },
            Cambio { apartado: "Discusión".into(), antes: "El propósito reduce la mortalidad.".into(), despues: "El propósito se asoció con menor mortalidad.".into() },
            Cambio { apartado: "Discusión".into(), antes: "Fin.".into(), despues: "".into() },
        ]);
        assert!(v.iter().all(|c| sigue(c, b)) && v.iter().all(|c| !sigue(c, a)));
        assert!(comparar(a, a).is_empty());
    }
}
