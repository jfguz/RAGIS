//! En qué orden cribar: primero lo que más se parece a lo que ya se incluyó. Aprende solo de las palabras del título y del
//! resumen y de las decisiones de quien criba; no decide ni quita nada, y no usa ningún modelo de lenguaje.
//!
//! La idea es de ASReview (Universidad de Utrecht, Apache-2.0); el código es propio.
use crate::revision::{Registro, Revision};
use crate::texto;
use std::collections::HashMap;

type Vector = Vec<(u32, f32)>;

/// Palabras con su raíz a ojo (las siete primeras letras): junta «suicidal» con «suicide» y «adulto» con «adultos».
fn palabras(t: &str) -> Vec<String> {
    texto::normalizar(t).split(|c: char| !c.is_alphanumeric()).filter(|p| p.chars().count() >= 3 && !texto::es_vacia(p)).map(|p| p.chars().take(7).collect()).collect()
}

/// tf-idf de cada texto, con longitud 1. El título cuenta doble.
fn vectores(textos: &[(String, String)]) -> Vec<Vector> {
    let mut indice: HashMap<String, u32> = HashMap::new();
    let mut en_cuantos: Vec<f32> = vec![];
    let cuentas: Vec<HashMap<u32, f32>> = textos
        .iter()
        .map(|(titulo, resto)| {
            let mut m: HashMap<u32, f32> = HashMap::new();
            for (t, peso) in [(titulo, 2.0), (resto, 1.0)] {
                for p in palabras(t) {
                    let i = *indice.entry(p).or_insert_with(|| {
                        en_cuantos.push(0.0);
                        en_cuantos.len() as u32 - 1
                    });
                    *m.entry(i).or_default() += peso;
                }
            }
            for i in m.keys() {
                en_cuantos[*i as usize] += 1.0;
            }
            m
        })
        .collect();
    let n = textos.len() as f32;
    cuentas
        .into_iter()
        .map(|m| {
            let mut v: Vector = m.into_iter().map(|(i, c)| (i, (1.0 + c.ln()) * ((1.0 + n) / (1.0 + en_cuantos[i as usize])).ln())).collect();
            v.sort_unstable_by_key(|x| x.0);
            let largo = v.iter().map(|x| x.1 * x.1).sum::<f32>().sqrt().max(1e-9);
            v.iter_mut().for_each(|x| x.1 /= largo);
            v
        })
        .collect()
}

/// Regresión logística: `casos` son (vector, incluido, peso). Devuelve los pesos de cada palabra y la constante.
fn aprender(casos: &[(&Vector, bool, f32)], palabras: usize) -> (Vec<f32>, f32) {
    let (mut w, mut b) = (vec![0.0f32; palabras], 0.0f32);
    let total: f32 = casos.iter().map(|c| c.2).sum();
    for vuelta in 0..120 {
        let paso = 8.0 / (1.0 + vuelta as f32 / 40.0);
        let mut g: HashMap<u32, f32> = HashMap::new();
        let mut gb = 0.0;
        for (v, si, peso) in casos {
            let z = b + v.iter().map(|(i, x)| w[*i as usize] * x).sum::<f32>();
            let e = (1.0 / (1.0 + (-z).exp()) - f32::from(u8::from(*si))) * peso / total;
            gb += e;
            for (i, x) in v.iter() {
                *g.entry(*i).or_default() += e * x;
            }
        }
        for (i, x) in g {
            w[i as usize] -= paso * (x + 0.002 * w[i as usize]);
        }
        b -= paso * gb;
    }
    (w, b)
}

/// Lo parecido que es cada texto por cribar a lo incluido. `decididos`: índice y si se incluyó. `guia`: la pregunta y los
/// criterios de inclusión, que orientan mientras hay pocas decisiones.
pub fn puntuar(textos: &[(String, String)], decididos: &[(usize, bool)], guia: &str) -> Vec<f32> {
    let mut todos = textos.to_vec();
    todos.push((String::new(), guia.to_string()));
    let v = vectores(&todos);
    let guia = v.last().expect("la guía");
    let dicc = v.iter().flatten().map(|x| x.0 as usize + 1).max().unwrap_or(0);
    let si = decididos.iter().filter(|d| d.1).count();
    let parecido = |x: &Vector| -> f32 {
        let mut g = vec![0.0f32; dicc];
        guia.iter().for_each(|(i, p)| g[*i as usize] = *p);
        x.iter().map(|(i, p)| g[*i as usize] * p).sum()
    };
    if si == 0 || si == decididos.len() {
        // aún no hay de las dos: manda la pregunta, y restan los que se parecen a lo excluido
        let mut fuera = vec![0.0f32; dicc];
        for (d, _) in decididos.iter().filter(|d| !d.1) {
            v[*d].iter().for_each(|(i, p)| fuera[*i as usize] += p / decididos.len() as f32);
        }
        let mut dentro = vec![0.0f32; dicc];
        for (d, _) in decididos.iter().filter(|d| d.1) {
            v[*d].iter().for_each(|(i, p)| dentro[*i as usize] += p / decididos.len() as f32);
        }
        return v[..textos.len()].iter().map(|x| parecido(x) + x.iter().map(|(i, p)| (dentro[*i as usize] - 0.5 * fuera[*i as usize]) * p).sum::<f32>()).collect();
    }
    // las dos clases pesan lo mismo, aunque lo excluido sea casi todo; la guía cuenta como un incluido más
    let no = decididos.len() - si;
    let mut casos: Vec<(&Vector, bool, f32)> = decididos.iter().map(|(i, d)| (&v[*i], *d, if *d { 1.0 / si as f32 } else { 1.0 / no as f32 })).collect();
    if !guia.is_empty() {
        casos.push((guia, true, 1.0 / (si as f32 + 1.0)));
    }
    let (w, b) = aprender(&casos, dicc);
    v[..textos.len()].iter().map(|x| b + x.iter().map(|(i, p)| w[*i as usize] * p).sum::<f32>()).collect()
}

/// Los registros por cribar, primero los más parecidos a lo que se incluye. `todos`: los de la revisión, sin duplicados.
pub fn ordenar(rev: &Revision, todos: Vec<Registro>) -> Vec<Registro> {
    let textos: Vec<(String, String)> = todos.iter().map(|r| (r.titulo.clone(), r.resumen.clone())).collect();
    let decididos: Vec<(usize, bool)> = todos.iter().enumerate().filter(|(_, r)| ["incluir", "excluir"].contains(&r.decision_ta.as_str())).map(|(i, r)| (i, r.decision_ta == "incluir")).collect();
    let p = puntuar(&textos, &decididos, &format!("{} {}", rev.pregunta, rev.incluir));
    let mut v: Vec<(f32, Registro)> = p.into_iter().zip(todos).filter(|(_, r)| r.decision_ta.is_empty()).collect();
    v.sort_by(|a, b| b.0.total_cmp(&a.0).then(a.1.id.cmp(&b.1.id)));
    v.into_iter().map(|x| x.1).collect()
}

/// Simula un cribado con registros ya etiquetados: cuántos hay que leer para encontrar la parte `meta` de los pertinentes.
/// Vuelve a aprender cada `lote` decisiones.
pub fn simular(textos: &[(String, String)], buenos: &[bool], guia: &str, lote: usize) -> Vec<usize> {
    let mut decididos: Vec<(usize, bool)> = vec![];
    let mut hecho = vec![false; textos.len()];
    while decididos.len() < textos.len() {
        let p = puntuar(textos, &decididos, guia);
        let mut faltan: Vec<usize> = (0..textos.len()).filter(|i| !hecho[*i]).collect();
        faltan.sort_by(|a, b| p[*b].total_cmp(&p[*a]).then(a.cmp(b)));
        for i in faltan.into_iter().take(lote) {
            hecho[i] = true;
            decididos.push((i, buenos[i]));
        }
    }
    // en qué puesto salió cada pertinente
    decididos.iter().enumerate().filter(|(_, d)| d.1).map(|(k, _)| k + 1).collect()
}

#[cfg(test)]
mod pruebas {
    use super::*;

    fn textos() -> (Vec<(String, String)>, Vec<bool>) {
        let (mut t, mut b) = (vec![], vec![]);
        for i in 0..120 {
            let si = i % 15 == 7;
            t.push(if si { (format!("Purpose in life and dementia, cohort {i}"), "Older adults with cognitive decline were followed.".into()) } else { (format!("Soil quality of community gardens {i}"), "Vegetables, compost and rainfall in urban plots.".to_string()) });
            b.push(si);
        }
        (t, b)
    }

    #[test]
    fn lo_parecido_sale_antes() {
        let (t, b) = textos();
        let puestos = simular(&t, &b, "purpose in life and dementia", 5);
        assert_eq!(puestos.len(), 8);
        assert!(puestos[7] <= 10, "{puestos:?}");
        // sin guía, en cuanto se incluye uno los demás suben
        let p = puntuar(&t, &[(7, true), (0, false)], "");
        let mejor = (0..t.len()).filter(|i| *i != 7).max_by(|a, c| p[*a].total_cmp(&p[*c])).unwrap();
        assert!(b[mejor]);
    }

    #[test]
    fn no_se_pierde_ninguno() {
        let (t, b) = textos();
        assert_eq!(simular(&t, &b, "", 7).len(), b.iter().filter(|x| **x).count());
        assert!(puntuar(&[], &[], "").is_empty());
    }
}
