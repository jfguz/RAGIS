//! En qué entrevista apareció cada código por primera vez y cuántos nuevos aporta cada una. Son cuentas: si ya basta lo decide la
//! persona, y depende del orden y del libro de códigos de hoy.
use crate::util::Res;
use rusqlite::Connection;
use serde_json::{json, Value};
use std::collections::{BTreeMap, BTreeSet};

/// «Entrevista 10» va detrás de «Entrevista 2».
fn natural(t: &str) -> Vec<(u64, String)> {
    let mut v: Vec<(u64, String)> = vec![(0, String::new())];
    let mut cifra = false;
    for c in crate::texto::normalizar(t).chars() {
        match c.to_digit(10) {
            Some(d) => {
                if !cifra {
                    v.push((0, String::new()));
                }
                let u = v.last_mut().unwrap();
                u.0 = u.0.saturating_mul(10).saturating_add(d as u64);
            }
            None => v.last_mut().unwrap().1.push(c),
        }
        cifra = c.is_ascii_digit();
    }
    v
}

/// `orden`: «titulo», por el número o el nombre; si no, como se añadieron.
pub fn calcular(con: &Connection, orden: &str) -> Res<Value> {
    let mut docs: Vec<(i64, String)> = con.prepare("SELECT id, titulo FROM documentos WHERE propio=1 ORDER BY creado, id")?.query_map([], |r| Ok((r.get(0)?, r.get(1)?)))?.collect::<Result<_, _>>()?;
    if orden == "titulo" {
        docs.sort_by_key(|d| natural(&d.1));
    }
    let mut suyos: BTreeMap<i64, BTreeSet<i64>> = BTreeMap::new();
    for x in con.prepare("SELECT DISTINCT r.doc_id, k.codigo_id FROM recortes r JOIN recorte_codigos k ON k.recorte_id=r.id")?.query_map([], |r| Ok((r.get::<_, i64>(0)?, r.get::<_, i64>(1)?)))? {
        let (d, c) = x?;
        suyos.entry(d).or_default().insert(c);
    }
    let rutas = super::rutas(&super::codigos(con)?);
    let mut vistos: BTreeSet<i64> = BTreeSet::new();
    let mut salen = vec![];
    let mut sin_codificar = vec![];
    for (id, titulo) in docs {
        let Some(c) = suyos.get(&id) else {
            // sin códigos no aporta cero: aún no se sabe
            sin_codificar.push(json!({"id": id, "titulo": titulo}));
            continue;
        };
        let mut nuevos: Vec<&str> = c.difference(&vistos).filter_map(|x| rutas.get(x)).map(String::as_str).collect();
        nuevos.sort_by_key(|x| x.to_lowercase());
        vistos.extend(c);
        salen.push(json!({"id": id, "titulo": titulo, "codigos": c.len(), "nuevos": nuevos, "acumulados": vistos.len()}));
    }
    Ok(json!({"entrevistas": salen, "sin_codificar": sin_codificar, "sin_usar": rutas.len() - vistos.len()}))
}
