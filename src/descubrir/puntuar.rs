//! Cuánto se acerca cada obra a las semillas, contando citas. Es una función de lo guardado: con los mismos datos da siempre el
//! mismo orden. Los pesos se ajustaron con cinco temas y se midieron una vez con otros cinco (`scripts/eval_descubrir.py`).
use super::tablas::{por_titulo, Lista};
use super::Obra;
use std::collections::{BTreeMap, BTreeSet, HashMap, HashSet};

/// Cuánto baja a las muy citadas: con 0, un manual que cita todo el mundo sale el primero; con 1, solo salen rarezas.
const POPULARIDAD: f64 = 0.2;
/// Una coincidencia entre dos trabajos no vale lo que veinte entre cuarenta: se suman estos al total.
const POCOS: f64 = 3.0;
/// Lo que pesa citarse junto a una semilla en un trabajo que además cita a otra.
const PUENTE: f64 = 0.5;
const DIRECTA: f64 = 0.1;

/// Una semilla con datos: su obra y quién la cita.
pub struct Semilla {
    pub id: String,
    pub refs: BTreeSet<String>,
    /// Los que la citan: cuántos son y los que se han leído.
    pub citan: Lista,
    /// Junto a qué se cita, contado por OpenAlex, cuando la citan más de los que se leen.
    pub junto: Option<Lista>,
}

/// Por qué sale una obra. Las semillas van por su puesto en la colección.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Motivos {
    /// Semillas que la citan.
    pub la_citan: Vec<usize>,
    /// Semillas a las que cita.
    pub cita_a: Vec<usize>,
    /// Semillas junto a las que se cita, y en cuántos trabajos.
    pub junto_a: Vec<(usize, u32)>,
    /// Semillas con las que comparte referencias, y cuántas.
    pub comparte_con: Vec<(usize, u32)>,
    /// Referencias distintas que comparte con alguna.
    pub compartidas: u32,
}

#[derive(Clone, Debug)]
pub struct Sugerencia {
    pub id: String,
    pub puntos: f64,
    pub motivos: Motivos,
}

/// Lo que se cita junto a una semilla: en cuántos trabajos, de cuántos.
struct Junto {
    de: f64,
    veces: HashMap<String, u32>,
}

impl Junto {
    fn contar<'a>(trabajos: impl Iterator<Item = &'a Obra>, semilla: &str) -> Junto {
        let mut j = Junto { de: 0.0, veces: HashMap::new() };
        for o in trabajos.filter(|o| o.refs.iter().any(|r| r == semilla)) {
            j.de += 1.0;
            o.refs.iter().for_each(|r| *j.veces.entry(r.clone()).or_default() += 1);
        }
        j
    }
    fn vale(&self, id: &str) -> f64 {
        self.veces.get(id).map_or(0.0, |v| (*v as f64 / (self.de + POCOS)).sqrt())
    }
}

/// Todas las obras cerca de las semillas, de más a menos. `obras` son las leídas; las `fuera` (descartadas) ni salen ni sirven de
/// puente entre otras dos. De las que solo se sabe el identificador, el orden es provisional.
pub fn ordenar(semillas: &[Semilla], obras: &HashMap<String, Obra>, fuera: &HashSet<String>) -> Vec<Sugerencia> {
    let suyas: HashSet<&str> = semillas.iter().map(|s| s.id.as_str()).collect();
    let mut ids: Vec<&String> = obras.keys().collect();
    ids.sort(); // el orden de un HashMap cambia cada vez
    let leidas: Vec<&Obra> = ids.iter().filter(|i| !fuera.contains(**i)).map(|i| &obras[*i]).collect();
    let puentes: Vec<&Obra> = leidas.iter().filter(|o| o.refs.iter().filter(|r| suyas.contains(r.as_str())).count() > 1).copied().collect();
    let junto: Vec<Junto> = semillas.iter().map(|s| todos_los_que_citan(s, &leidas, obras, fuera)).collect();
    let por_puente: Vec<Junto> = semillas.iter().map(|s| Junto::contar(puentes.iter().copied(), &s.id)).collect();
    let citadas: HashSet<&String> = semillas.iter().flat_map(|s| &s.refs).collect();

    let mut candidatas: BTreeSet<&String> = junto.iter().flat_map(|j| j.veces.keys()).collect();
    candidatas.extend(semillas.iter().flat_map(|s| &s.refs));
    candidatas.extend(leidas.iter().map(|o| &o.id));
    let mut v: Vec<Sugerencia> = candidatas
        .into_iter()
        .filter(|x| !suyas.contains(x.as_str()) && !fuera.contains(*x))
        .filter_map(|x| {
            let o = obras.get(x);
            let refs: HashSet<&String> = o.iter().flat_map(|o| &o.refs).collect();
            let mut m = Motivos { compartidas: refs.iter().filter(|r| citadas.contains(**r)).count() as u32, ..Default::default() };
            let (mut cerca, mut parecido) = (0.0, 0.0);
            for (i, s) in semillas.iter().enumerate() {
                if s.refs.contains(x) {
                    m.la_citan.push(i);
                }
                if refs.contains(&s.id) {
                    m.cita_a.push(i);
                }
                if let Some(n) = junto[i].veces.get(x) {
                    m.junto_a.push((i, *n));
                }
                let n = refs.iter().filter(|r| s.refs.contains(**r)).count();
                if n > 0 {
                    m.comparte_con.push((i, n as u32));
                    parecido += n as f64 / (refs.len() as f64 * s.refs.len() as f64).sqrt();
                }
                cerca += junto[i].vale(x) + PUENTE * por_puente[i].vale(x);
            }
            // de las que no se han leído no se sabe cuánto se citan: se les supone lo corriente
            let popular = (o.map_or(300, |o| o.citas) as f64 + 5.0).powf(POPULARIDAD);
            let puntos = (5.0 * cerca / popular + DIRECTA * (m.la_citan.len() + m.cita_a.len()) as f64 + parecido) * (m.junto_a.len().max(1) as f64).sqrt();
            (puntos > 0.0).then(|| Sugerencia { id: x.clone(), puntos, motivos: m })
        })
        .collect();
    v.sort_by(|a, b| b.puntos.total_cmp(&a.puntos).then_with(|| a.id.cmp(&b.id)));
    v
}

/// Con pocas citas se han leído todos los que la citan y se cuentan aquí. Con muchas valen las cuentas de OpenAlex, y se les
/// resta lo que aportaban los descartados.
fn todos_los_que_citan(s: &Semilla, leidas: &[&Obra], obras: &HashMap<String, Obra>, fuera: &HashSet<String>) -> Junto {
    let Some(l) = s.junto.as_ref().filter(|_| s.citan.total > s.citan.ids.len() as i64) else { return Junto::contar(leidas.iter().copied(), &s.id) };
    let mut j = Junto { de: l.total as f64, veces: l.cuentas.iter().cloned().collect() };
    for o in fuera.iter().filter_map(|x| obras.get(x)).filter(|o| o.refs.contains(&s.id)) {
        j.de -= 1.0;
        o.refs.iter().for_each(|r| {
            if let Some(n) = j.veces.get_mut(r) {
                *n = n.saturating_sub(1);
            }
        });
    }
    j.veces.retain(|_, n| *n > 0);
    j
}

/// Quita las repetidas (mismo DOI, o mismo título y año si a una le falta el DOI) y las que son una semilla con otro
/// identificador. Queda la que iba delante.
pub fn sin_repetidas(v: Vec<Sugerencia>, obras: &HashMap<String, Obra>, ya: &[(String, String)]) -> Vec<Sugerencia> {
    let mut dois: HashSet<String> = ya.iter().map(|x| x.0.clone()).filter(|d| !d.is_empty()).collect();
    let mut titulos: BTreeMap<String, bool> = ya.iter().map(|(d, t)| (t.clone(), d.is_empty())).collect();
    v.into_iter()
        .filter(|s| {
            let Some(o) = obras.get(&s.id) else { return false };
            let (doi, titulo) = (&o.referencia.doi, por_titulo(&o.referencia.titulo, o.referencia.anio));
            if !doi.is_empty() && !dois.insert(doi.clone()) {
                return false;
            }
            match titulos.get(&titulo) {
                Some(sin_doi) if *sin_doi || doi.is_empty() => false,
                _ => {
                    titulos.insert(titulo, doi.is_empty());
                    true
                }
            }
        })
        .collect()
}
