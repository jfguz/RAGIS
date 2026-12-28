//! Notas para Obsidian: una por artículo, una por tema y una por código, con sus propiedades (YAML) y enlazadas entre sí.
//! Se llevan en un zip o se escriben en la carpeta de Obsidian. Al renovarlas solo cambia lo que va entre las marcas de
//! RAGIS: lo que la persona escribe fuera, y sus propiedades, se quedan como están. Nunca se borra un archivo.
pub(crate) mod contenido;
mod lienzo;
pub use contenido::notas;

use crate::util::{malo, Res};
use serde::Serialize;
use std::collections::BTreeSet;
use std::path::Path;

/// Todo lo de RAGIS va en esta carpeta, dentro de la de Obsidian.
pub const CARPETA: &str = "RAGIS";
const INICIO: &str = "%% RAGIS:inicio";
const FIN: &str = "%% RAGIS:fin %%";

#[derive(Debug, Clone, PartialEq)]
pub enum Valor {
    Texto(String),
    Numero(i64),
    Si(bool),
    Lista(Vec<String>),
}

#[derive(Debug, Clone, Default)]
pub struct Nota {
    /// Dentro de la carpeta de RAGIS: «Artículos/steger2006.md».
    pub ruta: String,
    pub propiedades: Vec<(&'static str, Valor)>,
    /// Lo que escribe RAGIS; se renueva cada vez.
    pub cuerpo: String,
    /// Lo que se deja preparado para la persona, solo al crear la nota.
    pub al_final: String,
    /// Un archivo que solo se crea: si ya existe, no se toca (la vista de tabla). A un lienzo se le añade lo que le falte,
    /// en un marco que se llama como diga `al_final`.
    pub solo_crear: bool,
}

fn huella(t: &str) -> String {
    format!("{:016x}", crate::db::huella(&[t.trim()]) as u64)
}

/// El texto entre comillas dobles, como lo entienden JSON y YAML.
fn entre_comillas(t: &str) -> String {
    serde_json::to_string(t).unwrap_or_default()
}

fn yaml(k: &str, v: &Valor) -> String {
    match v {
        Valor::Texto(t) => format!("{k}: {}\n", entre_comillas(t)),
        Valor::Numero(n) => format!("{k}: {n}\n"),
        Valor::Si(b) => format!("{k}: {b}\n"),
        Valor::Lista(l) if l.is_empty() => format!("{k}: []\n"),
        Valor::Lista(l) => format!("{k}:\n{}", l.iter().map(|x| format!("  - {}\n", entre_comillas(x))).collect::<String>()),
    }
}

/// Los datos de una obra, para poner delante de su texto en Markdown. RAGIS los vuelve a leer si se importa.
pub fn cabecera(d: &crate::biblioteca::Documento) -> String {
    let autores: Vec<String> = d.autores.split(';').map(|a| a.trim().to_string()).filter(|a| !a.is_empty()).collect();
    let v = [("title", Valor::Texto(d.titulo.clone())), ("authors", Valor::Lista(autores)), ("year", d.anio.map_or(Valor::Texto(String::new()), Valor::Numero)), ("journal", Valor::Texto(d.revista.clone())), ("doi", Valor::Texto(d.doi.clone())), ("citekey", Valor::Texto(d.clave.clone()))];
    let y: String = v.iter().filter(|(_, x)| *x != Valor::Texto(String::new())).map(|(k, x)| yaml(k, x)).collect();
    format!("---\n{y}---\n\n")
}

fn bloque(cuerpo: &str) -> String {
    let c = cuerpo.trim();
    format!("{INICIO} {} · esta parte se renueva sola; escribe fuera de ella %%\n{c}\n{FIN}", huella(c))
}

/// La nota entera, como se crea la primera vez.
pub fn nueva(n: &Nota) -> String {
    if n.solo_crear {
        return n.cuerpo.clone();
    }
    let y: String = n.propiedades.iter().map(|(k, v)| yaml(k, v)).collect();
    let y = if y.is_empty() { y } else { format!("---\n{y}---\n\n") };
    let fin = if n.al_final.is_empty() { String::new() } else { format!("\n\n{}", n.al_final.trim_end()) };
    format!("{y}{}{fin}\n", bloque(&n.cuerpo))
}

/// Las propiedades de una nota que ya existe: cada clave con sus líneas, y dónde empieza el resto.
fn partir_yaml(t: &str) -> (Vec<(String, String)>, &str) {
    let Some(resto) = t.strip_prefix("---\n") else { return (vec![], t) };
    let Some(fin) = resto.find("\n---\n").map(|i| i + 1).or_else(|| resto.starts_with("---\n").then_some(0)) else { return (vec![], t) };
    let mut v: Vec<(String, String)> = vec![];
    for l in resto[..fin].lines() {
        let sigue = l.is_empty() || l.starts_with([' ', '\t', '-', '#']);
        match (sigue, l.split_once(':')) {
            (false, Some((k, _))) => v.push((k.trim().trim_matches(['"', '\'']).to_string(), format!("{l}\n"))),
            _ => match v.last_mut() {
                Some(u) => u.1.push_str(&format!("{l}\n")),
                None => v.push((String::new(), format!("{l}\n"))),
            },
        }
    }
    (v, &resto[fin + 4..])
}

/// Los valores de una lista YAML, escrita en una línea o en varias.
fn valores(bloque: &str) -> Vec<String> {
    let limpio = |x: &str| x.trim().trim_matches(['"', '\'']).trim().trim_start_matches('#').to_string();
    let primera = bloque.lines().next().and_then(|l| l.split_once(':')).map(|x| x.1.trim()).unwrap_or("");
    let en_linea = primera.trim_start_matches('[').trim_end_matches(']').split(',').map(limpio);
    let en_lista = bloque.lines().skip(1).filter_map(|l| l.trim().strip_prefix("- ")).map(limpio);
    en_linea.chain(en_lista).filter(|x| !x.is_empty()).collect()
}

/// Renueva la parte de RAGIS. `Err`: no es una nota de RAGIS (o alguien quitó las marcas) y no se toca.
pub fn renovar(actual: &str, n: &Nota, fecha: &str) -> Result<String, &'static str> {
    let actual = actual.replace("\r\n", "\n");
    let (suyas, resto) = partir_yaml(&actual);
    let i = resto.find(INICIO).ok_or("no tiene las marcas de RAGIS")?;
    let f = resto[i..].find(FIN).map(|x| x + i).ok_or("le falta la marca del final")?;
    if resto[f + FIN.len()..].contains(INICIO) {
        return Err("tiene las marcas repetidas");
    }
    let (cabeza, viejo) = resto[i..f].split_once('\n').unwrap_or((&resto[i..f], ""));
    let apuntada = cabeza.trim_start_matches(INICIO).split_whitespace().next().unwrap_or("");
    // si la persona escribió dentro, su versión se guarda debajo antes de renovar
    let rescate = if apuntada == huella(viejo) || viejo.trim().is_empty() {
        String::new()
    } else {
        format!("\n\n## Lo que cambiaste dentro de la parte de RAGIS ({fecha})\n\n{}\n", viejo.trim())
    };
    let mut y = String::new();
    for (k, v) in &n.propiedades {
        let antes = suyas.iter().find(|s| s.0 == *k);
        y.push_str(&match (v, antes) {
            // las etiquetas y los alias que añadió la persona se conservan
            (Valor::Lista(l), Some(a)) if ["tags", "aliases"].contains(k) => {
                let mut todas = l.clone();
                valores(&a.1).into_iter().for_each(|x| if !todas.contains(&x) { todas.push(x) });
                yaml(k, &Valor::Lista(todas))
            }
            _ => yaml(k, v),
        });
    }
    suyas.iter().filter(|s| !n.propiedades.iter().any(|p| p.0 == s.0)).for_each(|s| y.push_str(&s.1));
    let y = if y.is_empty() { y } else { format!("---\n{y}---\n") };
    Ok(format!("{y}{}{}{rescate}{}", &resto[..i], bloque(&n.cuerpo), &resto[f + FIN.len()..]))
}

#[derive(Serialize, Debug, Default, PartialEq)]
pub struct Informe {
    pub nuevas: usize,
    pub renovadas: usize,
    pub iguales: usize,
    /// Las que no se tocaron, y por qué.
    pub saltadas: Vec<(String, String)>,
    /// Notas de RAGIS que ya no salen de la biblioteca (se quitó el artículo o cambió el tema). Se dejan.
    pub sobran: Vec<String>,
}

/// Escribe las notas dentro de `raiz` (la carpeta de Obsidian).
pub fn a_carpeta(raiz: &Path, notas: &[Nota], fecha: &str) -> Res<Informe> {
    if !raiz.is_absolute() || !raiz.is_dir() {
        return Err(malo(format!("No encuentro la carpeta {}", raiz.display())));
    }
    let base = raiz.join(CARPETA);
    let fallo = |que: &Path, e: std::io::Error| malo(format!("No se pudo escribir en {}: {e}", que.display()));
    let mut inf = Informe::default();
    for n in notas {
        let destino = base.join(&n.ruta);
        if let Some(d) = destino.parent() {
            std::fs::create_dir_all(d).map_err(|e| fallo(d, e))?;
            // un enlace podría llevar fuera de la carpeta elegida
            let (real, dentro) = (d.canonicalize().map_err(|e| fallo(d, e))?, raiz.canonicalize().map_err(|e| fallo(raiz, e))?);
            if !real.starts_with(&dentro) {
                inf.saltadas.push((n.ruta.clone(), "su carpeta es un enlace a otro sitio".into()));
                continue;
            }
        }
        if !destino.exists() {
            crate::config::escribir_atomico(&destino, nueva(n).as_bytes()).map_err(|e| fallo(&destino, e))?;
            inf.nuevas += 1;
            continue;
        }
        if n.solo_crear && !n.ruta.ends_with(".canvas") {
            inf.iguales += 1;
            continue;
        }
        let actual = std::fs::read_to_string(&destino).map_err(|e| fallo(&destino, e))?;
        if n.ruta.ends_with(".canvas") {
            match lienzo::renovar(&actual, &n.cuerpo, &n.al_final) {
                Ok(Some(t)) => {
                    crate::config::escribir_atomico(&destino, t.as_bytes()).map_err(|e| fallo(&destino, e))?;
                    inf.renovadas += 1;
                }
                Ok(None) => inf.iguales += 1,
                Err(m) => inf.saltadas.push((n.ruta.clone(), m.into())),
            }
            continue;
        }
        match renovar(&actual, n, fecha) {
            Ok(t) if t == actual => inf.iguales += 1,
            Ok(t) => {
                crate::config::escribir_atomico(&destino, t.as_bytes()).map_err(|e| fallo(&destino, e))?;
                inf.renovadas += 1;
            }
            Err(m) => inf.saltadas.push((n.ruta.clone(), m.into())),
        }
    }
    let hechas: BTreeSet<&str> = notas.iter().map(|n| n.ruta.as_str()).collect();
    for sub in notas.iter().filter_map(|n| n.ruta.split_once('/').map(|x| x.0)).collect::<BTreeSet<_>>() {
        for x in std::fs::read_dir(base.join(sub)).into_iter().flatten().flatten() {
            let nombre = format!("{sub}/{}", x.file_name().to_string_lossy());
            if nombre.ends_with(".md") && !hechas.contains(nombre.as_str()) && std::fs::read_to_string(x.path()).is_ok_and(|t| t.contains(INICIO)) {
                inf.sobran.push(nombre);
            }
        }
    }
    inf.sobran.sort();
    Ok(inf)
}

pub fn a_zip(notas: &[Nota]) -> Result<Vec<u8>, String> {
    crate::word::comprimir(&notas.iter().map(|n| (format!("{CARPETA}/{}", n.ruta), nueva(n))).collect::<Vec<_>>())
}

#[cfg(test)]
mod pruebas;
