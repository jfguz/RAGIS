//! Quién firma cada cita. `hayagriva` 0.10 deja sin partícula el apellido en el texto («(Fuente, 2015)» por «de la Fuente»),
//! no distingue a dos personas del mismo apellido y, si dos firmas largas se acortan igual, les pone letra como si fueran de
//! las mismas personas. Aquí se le dan los nombres ya distinguidos.
use super::arreglos::UNIDO;
use super::{Citada, Estilo};
use crate::formatos::Referencia;
use crate::texto::normalizar;
use hayagriva::types::Person;
use hayagriva::Entry;
use std::collections::{BTreeMap, BTreeSet};

/// Marcas que no se ven, una por persona: con ellas la lista no pone la misma letra a dos García distintos. Van antes que
/// cualquier letra, para no cambiar el orden.
const MARCAS: std::ops::RangeInclusive<char> = '\u{2}'..='\u{8}';

/// Lo escrito, sin las marcas.
pub(super) fn a_la_vista(t: &str) -> String {
    t.replace(UNIDO, " ").replace(|c| MARCAS.contains(&c), "")
}

fn entero(p: &Person) -> String {
    p.prefix.as_deref().map_or_else(|| p.name.clone(), |x| format!("{} {}", x.trim(), p.name))
}

/// «María José» → «M. J.»; «Jean-Paul» → «J.-P.»
fn iniciales(p: &Person) -> String {
    let uno = |x: &str| x.split('-').filter_map(|y| y.chars().find(|c| c.is_alphabetic())).map(|c| format!("{}.", c.to_uppercase())).collect::<Vec<_>>().join("-");
    p.given_name.as_deref().unwrap_or("").split_whitespace().map(uno).filter(|x| !x.is_empty()).collect::<Vec<_>>().join(" ")
}

/// «M.» y «M. J.» pueden ser la misma persona; «M.» y «J.», no.
fn otra(a: &str, b: &str) -> bool {
    !a.is_empty() && !b.is_empty() && !a.starts_with(b) && !b.starts_with(a)
}

fn de(e: &Entry) -> &[Person] {
    e.authors().filter(|a| !a.is_empty()).or_else(|| e.editors()).unwrap_or(&[])
}

/// Cuántos nombres hacen falta para que la firma no se confunda con otra del mismo año (APA 7, 8.18). Nada: basta «et al.».
fn hasta(suya: &[String], otras: &[&Vec<String>]) -> Option<usize> {
    let n = suya.len();
    let k = (2..n).find(|&k| otras.iter().all(|o| o.len() < k || o[..k] != suya[..k])).unwrap_or(n);
    // «et al.» son varias personas: por una sola no se acorta
    (!otras.is_empty()).then_some(if k + 1 >= n { n } else { k })
}

/// Cambia las firmas de lo citado. `texto`: para las citas; si no, para la lista, donde solo se ponen las marcas. Dice si en el
/// texto cambiaría algo.
pub(super) fn distinguir(entradas: &mut [Option<Entry>], anios: &[Option<i64>], citadas: &BTreeSet<usize>, estilo: &str, texto: bool) -> bool {
    let apa = estilo.starts_with("apa") && estilo != "apsa";
    let mut firmas: BTreeMap<usize, Vec<Person>> = citadas.iter().filter_map(|&i| Some((i, de(entradas.get(i)?.as_ref()?).to_vec()))).filter(|x| !x.1.is_empty()).collect();
    let mut cambia = firmas.values().flatten().any(|p| p.prefix.is_some());
    // las primeras firmas con el mismo apellido, sin contar la partícula
    let mut mismas: BTreeMap<String, Vec<(usize, String, String)>> = BTreeMap::new();
    for (&i, v) in &firmas {
        mismas.entry(normalizar(&v[0].name.replace(UNIDO, " "))).or_default().push((i, normalizar(&entero(&v[0]).replace(UNIDO, " ")), iniciales(&v[0])));
    }
    // y las largas que se quedan en lo mismo
    let nombres: BTreeMap<usize, Vec<String>> = firmas.iter().map(|(&i, v)| (i, v.iter().map(|p| normalizar(&format!("{} {}", entero(p), iniciales(p)))).collect())).collect();
    let largas: Vec<(usize, usize)> = if apa {
        let largas = |i: &usize| nombres[i].len() > 2;
        nombres.keys().filter(|i| largas(i)).filter_map(|i| {
            let otras: Vec<&Vec<String>> = nombres.keys().filter(|j| largas(j) && anios[**j] == anios[*i] && nombres[*j][0] == nombres[i][0] && nombres[*j] != nombres[i]).map(|j| &nombres[j]).collect();
            Some((*i, hasta(&nombres[i], &otras)?))
        }).collect()
    } else {
        vec![]
    };
    cambia |= !largas.is_empty();
    for grupo in mismas.values().filter(|g| g.len() > 1) {
        let mut cuales: Vec<(&str, &str)> = grupo.iter().map(|x| (x.1.as_str(), x.2.as_str())).collect();
        cuales.sort();
        cuales.dedup();
        for (i, apellido, inicial) in grupo {
            let p = &mut firmas.get_mut(i).expect("de aquí salió")[0];
            if grupo.iter().any(|x| x.1 == *apellido && otra(&x.2, inicial)) {
                cambia = true;
                if texto {
                    let ap = entero(p);
                    p.prefix = None;
                    p.name = if estilo == "abnt" { format!("{ap}, {inicial}") } else { format!("{inicial} {ap}") }.replace(' ', UNIDO);
                }
            }
            if let (false, Some(m)) = (texto, MARCAS.clone().nth(cuales.iter().position(|x| *x == (apellido, inicial)).unwrap_or(0))) {
                p.name.push(m);
            }
        }
    }
    if texto {
        for p in firmas.values_mut().flatten().filter(|p| p.prefix.is_some()) {
            p.name = entero(p).replace(' ', UNIDO);
            p.prefix = None;
        }
        for (i, k) in largas {
            let v = &firmas[&i];
            let n: Vec<&str> = v.iter().take(k).map(|p| p.name.as_str()).collect();
            let junta = if k == v.len() { format!("{}, & {}", n[..k - 1].join(", "), n[k - 1]) } else { format!("{}, et al.", n.join(", ")) };
            firmas.insert(i, vec![Person { name: junta.replace(' ', UNIDO), given_name: None, prefix: None, suffix: None, comma_suffix: false, alias: None }]);
        }
    }
    for (i, v) in firmas {
        let Some(e) = entradas[i].as_mut() else { continue };
        if e.authors().is_some_and(|a| !a.is_empty()) { e.set_authors(v) } else { e.set_editors(v) }
    }
    cambia
}

impl Estilo {
    /// La letra que lleva en el texto cada obra: «b» en «(Soler, 2020b)».
    pub(super) fn letras(&self, refs: &[Referencia], citas: &[Vec<Citada>], idioma: &str) -> Vec<Option<String>> {
        let cuales: std::collections::BTreeSet<usize> = citas.iter().flatten().map(|c| c.obra).filter(|i| *i < refs.len()).collect();
        let solas: Vec<Vec<Citada>> = cuales.iter().map(|&obra| vec![Citada { obra, ..Default::default() }]).collect();
        let mut v = vec![None; refs.len()];
        for (i, c) in cuales.iter().zip(self.con_estilo(refs, &solas, idioma, true).0.citas) {
            let Some(a) = refs[*i].anio.map(|a| a.to_string()) else { continue };
            let t = super::plano(&c);
            v[*i] = t.rfind(&a).and_then(|p| t[p + a.len()..].chars().next()).filter(char::is_ascii_lowercase).map(String::from);
        }
        v
    }
}
