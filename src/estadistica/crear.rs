//! Variables nuevas a partir de las que hay: la puntuación de una escala, grupos por cortes y valores recodificados.
use super::{leer::numero, nombre_libre, Tabla, Tipo, Variable};
use crate::util::{malo, Res};
use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, BTreeSet};

#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Receta {
    /// media | suma | grupos | recodificar | codigo
    pub como: String,
    pub de: Vec<String>,
    pub invertidos: Vec<String>,
    pub minimo: Option<f64>,
    pub maximo: Option<f64>,
    /// Cuántos ítems pueden faltar.
    pub faltan: usize,
    /// Cada corte abre un grupo: con 18 y 30, hasta 17.99, de 18 a 29.99 y de 30 en adelante.
    pub cortes: Vec<f64>,
    pub mapa: BTreeMap<String, String>,
}

impl Receta {
    pub fn renombrar(&mut self, de: &str, a: &str) {
        self.de.iter_mut().chain(&mut self.invertidos).filter(|x| *x == de).for_each(|x| *x = a.to_string());
    }
}

pub fn crear(t: &mut Tabla, nombre: &str, etiqueta: &str, r: Receta) -> Res<String> {
    let nombre = nombre.trim();
    if nombre.is_empty() || nombre.chars().count() > 80 {
        return Err(malo("El nombre de la variable debe tener entre 1 y 80 letras."));
    }
    let de: Vec<usize> = r.de.iter().map(|n| t.posicion(n)).collect::<Res<_>>()?;
    if de.is_empty() || de.len() != de.iter().collect::<BTreeSet<_>>().len() {
        return Err(malo("Elige de qué variables sale, sin repetir ninguna."));
    }
    let (columna, tipo, valores) = match r.como.as_str() {
        "media" | "suma" => (puntuar(t, &r, &de)?, Tipo::Numerica, BTreeMap::new()),
        "grupos" => agrupar(t, &r, de[0])?,
        "recodificar" => recodificar(t, &r, de[0])?,
        _ => return Err(malo("Esa manera de crear una variable no existe.")),
    };
    poner(t, nombre, etiqueta, tipo, valores, r, columna)
}

pub(super) fn poner(t: &mut Tabla, nombre: &str, etiqueta: &str, tipo: Tipo, valores: BTreeMap<String, String>, receta: Receta, columna: Vec<String>) -> Res<String> {
    if t.variables.len() >= super::leer::COLUMNAS {
        return Err(malo("La tabla ya no admite más variables."));
    }
    let mut usados: BTreeSet<String> = t.variables.iter().map(|v| v.nombre.to_lowercase()).collect();
    let nombre = nombre_libre(nombre, &mut usados);
    t.variables.push(Variable { nombre: nombre.clone(), etiqueta: etiqueta.trim().to_string(), tipo: Some(tipo), valores, receta: Some(receta), ..Default::default() });
    t.filas.iter_mut().zip(columna).for_each(|(f, x)| f.push(x));
    Ok(nombre)
}

fn numericas(t: &Tabla, de: &[usize]) -> Res<()> {
    match de.iter().find(|&&i| !t.variables[i].tipo().es_numero()) {
        Some(&i) => Err(malo(format!("«{}» no es una variable numérica.", t.variables[i].nombre))),
        None => Ok(()),
    }
}

fn puntuar(t: &Tabla, r: &Receta, de: &[usize]) -> Res<Vec<String>> {
    numericas(t, de)?;
    if de.len() < 2 {
        return Err(malo("Elige al menos dos ítems."));
    }
    let del_reves: Vec<bool> = r.de.iter().map(|n| r.invertidos.contains(n)).collect();
    let extremos = r.minimo.zip(r.maximo);
    if del_reves.contains(&true) && extremos.is_none_or(|(a, b)| a >= b) {
        return Err(malo("Para invertir ítems hace falta el mínimo y el máximo de la escala de respuesta."));
    }
    if r.faltan >= de.len() {
        return Err(malo("No pueden faltar todos los ítems."));
    }
    let (lo, hi) = extremos.unwrap_or_default();
    let mut v = Vec::with_capacity(t.filas.len());
    for f in &t.filas {
        let mut xs = vec![];
        for (&i, &reves) in de.iter().zip(&del_reves) {
            let Some(x) = t.variables[i].dato(&f[i]).and_then(|x| x.parse::<f64>().ok()) else { continue };
            if extremos.is_some_and(|(a, b)| x < a || x > b) {
                return Err(malo(format!("«{}» tiene un {} y la escala va de {} a {}. Corrige los extremos o declara ese valor como perdido.", t.variables[i].nombre, numero(x), numero(lo), numero(hi))));
            }
            xs.push(if reves { lo + hi - x } else { x });
        }
        v.push(if xs.is_empty() || de.len() - xs.len() > r.faltan {
            String::new()
        } else {
            let media = xs.iter().sum::<f64>() / xs.len() as f64;
            // si falta algún ítem, la suma se estima con la media de los que hay
            numero(if r.como == "suma" { media * de.len() as f64 } else { media })
        });
    }
    Ok(v)
}

type Nueva = (Vec<String>, Tipo, BTreeMap<String, String>);

fn agrupar(t: &Tabla, r: &Receta, i: usize) -> Res<Nueva> {
    numericas(t, &[i])?;
    let c = &r.cortes;
    if c.is_empty() || c.windows(2).any(|w| w[0] >= w[1]) || c.iter().any(|x| !x.is_finite()) {
        return Err(malo("Escribe los cortes de menor a mayor."));
    }
    let columna = t.datos(i).map(|x| x.and_then(|x| x.parse::<f64>().ok()).map(|x| (c.iter().filter(|&&k| x >= k).count() + 1).to_string()).unwrap_or_default()).collect();
    let valores = (0..=c.len())
        .map(|k| {
            let que = if k == 0 { format!("< {}", numero(c[0])) } else if k == c.len() { format!("≥ {}", numero(c[k - 1])) } else { format!("{} – < {}", numero(c[k - 1]), numero(c[k])) };
            ((k + 1).to_string(), que)
        })
        .collect();
    Ok((columna, if c.len() > 1 { Tipo::Ordinal } else { Tipo::Nominal }, valores))
}

/// Cada valor pasa a ser el que se diga; los que no se nombran, se quedan como están, y los que van a nada, faltan.
fn recodificar(t: &Tabla, r: &Receta, i: usize) -> Res<Nueva> {
    if r.mapa.is_empty() {
        return Err(malo("Di qué valores cambian."));
    }
    let columna: Vec<String> = t.datos(i).map(|x| x.map(|x| r.mapa.get(x).map_or(x, |y| y.trim()).to_string()).unwrap_or_default()).collect();
    let quedan: BTreeSet<&str> = columna.iter().map(String::as_str).filter(|x| !x.is_empty()).collect();
    let v = &t.variables[i];
    let numeros = quedan.iter().all(|x| x.parse::<f64>().is_ok());
    let valores = v.valores.iter().filter(|(k, _)| quedan.contains(k.as_str())).map(|(a, b)| (a.clone(), b.clone())).collect();
    let tipo = match v.tipo() {
        x if x.es_numero() && numeros && quedan.len() > 2 => x,
        Tipo::Texto if quedan.len() > 30 => Tipo::Texto,
        _ => Tipo::Nominal,
    };
    Ok((columna, tipo, valores))
}
