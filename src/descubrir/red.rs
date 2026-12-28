//! El dibujo de una colección: las semillas y las sugerencias más cercanas, unidas por quién cita a quién. Una que ni cita ni es
//! citada por las del dibujo se une a la semilla junto a la que más se cita, para que se vea de dónde sale.
use super::coleccion::{self, Red};
use super::Obra;
use crate::mapa::citas::{cita, Escala};
use crate::mapa::{colocar, grupos, Arista, Nodo};
use crate::util::Res;
use rusqlite::Connection;
use serde_json::{json, Value};
use std::collections::HashMap;

/// Con más puntos los nombres ya no caben.
const PUNTOS: usize = 60;

/// `por_anio`: de izquierda a derecha, de la más antigua a la más reciente. `solo`: las sugerencias que pasan los filtros de la vista.
pub fn dibujo(con: &Connection, id: i64, por_anio: bool, solo: Option<Vec<String>>) -> Res<Value> {
    Ok(dibujar(&coleccion::red(con, id)?, por_anio, solo))
}

fn dibujar(r: &Red, por_anio: bool, solo: Option<Vec<String>>) -> Value {
    let mut sugeridas = r.sugerencias();
    if let Some(v) = solo {
        sugeridas.retain(|s| v.contains(&s.id));
    }
    let sugeridas = &sugeridas[..sugeridas.len().min(PUNTOS)];
    let obras: Vec<&Obra> = r.semillas.iter().map(|s| &r.obras[&s.id]).chain(sugeridas.iter().map(|s| &r.obras[&s.id])).collect();
    let n = r.semillas.len();
    let puesto: HashMap<&str, usize> = obras.iter().enumerate().map(|(i, o)| (o.id.as_str(), i)).collect();
    let mut enlaces: Vec<(usize, usize, f64)> = obras.iter().enumerate().flat_map(|(i, o)| o.refs.iter().filter_map(|x| puesto.get(x.as_str()).copied()).filter(move |j| *j != i).map(move |j| (i, j, 1.0)).collect::<Vec<_>>()).collect();
    for (i, s) in sugeridas.iter().enumerate().map(|(i, s)| (i + n, s)) {
        if enlaces.iter().any(|(a, b, _)| *a == i || *b == i) {
            continue;
        }
        let m = &s.motivos;
        if let Some((con, _)) = m.junto_a.iter().chain(&m.comparte_con).max_by_key(|(k, v)| (*v, std::cmp::Reverse(*k))) {
            enlaces.push((i, *con, 0.5));
        }
    }
    let mut grupo = grupos::comunidades(obras.len(), &enlaces, 0.8);
    grupos::unir_pequenos(&mut grupo, &enlaces, 3);
    let escala = Escala::nueva(&obras.iter().filter_map(|o| o.referencia.anio).collect::<Vec<_>>());
    let mayor = sugeridas.first().map_or(1.0, |s| s.puntos);
    let mut nodos: Vec<Nodo> = obras
        .iter()
        .enumerate()
        .map(|(i, o)| {
            let (r, suyo) = (&o.referencia, i < n);
            // el tamaño es la cercanía; las semillas, todas iguales y mayores
            let radio = if suyo { 13.0 } else { 5.0 + 7.0 * (sugeridas[i - n].puntos / mayor).sqrt() };
            Nodo { id: i as i64, titulo: r.titulo.clone(), cita: cita(&r.autores, r.anio, &r.titulo), anio: r.anio, grupo: grupo[i], x: escala.x(r.anio), r: radio, con_texto: suyo, ..Default::default() }
        })
        .collect();
    colocar(&mut nodos, &enlaces, por_anio);
    let aristas: Vec<Arista> = enlaces.iter().map(|(a, b, p)| Arista { a: *a as i64, b: *b as i64, peso: *p }).collect();
    json!({"nodos": nodos, "aristas": aristas, "anios": por_anio.then(|| escala.marcas()), "obras": obras.iter().map(|o| &o.id).collect::<Vec<_>>(), "semillas": n})
}
