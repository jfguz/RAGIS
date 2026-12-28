//! Formatos bibliográficos: RIS y BibTeX (leer y escribir), APA 7, CSV y clave para detectar duplicados.
use crate::{identificar, texto};
use serde::{Deserialize, Serialize};

mod apa;
mod apuntes;
mod bibtex;
mod dos_apellidos;
mod endnote;
mod etiquetas;
mod figura;
mod lectores;
mod libro;
mod personas;
#[cfg(test)]
mod pruebas_fechas;
mod ris;
mod sueltas;
mod tabla;
mod tex;
pub mod titulos;
pub use apa::*;
pub use apuntes::*;
pub use bibtex::*;
pub use dos_apellidos::invertir_con_dos_apellidos;
pub use figura::figura;
pub use lectores::*;
pub use libro::*;
pub use personas::*;
pub use ris::*;
pub use sueltas::*;
pub use tabla::sin_apostrofo;
pub use tex::escapar as escapar_bibtex;

#[derive(Serialize, Deserialize, Default, Debug, Clone, PartialEq)]
#[serde(default)]
pub struct Referencia {
    pub titulo: String,
    pub autores: String, // «Apellido, Nombre; Apellido, Nombre»
    pub anio: Option<i64>,
    pub doi: String,
    pub revista: String,
    pub resumen: String,
    pub volumen: String,
    pub numero: String,
    pub paginas: String,
    pub tipo: String, // article, book, chapter…
    /// Clave de cita (steger2006), si ya la tiene.
    #[serde(skip_serializing_if = "String::is_empty")]
    pub clave: String,
    /// Sin DOI: «isbn:978…», «pmid:…», «arxiv:…», «url:https://…» (ver `identificar`).
    #[serde(skip_serializing_if = "String::is_empty")]
    pub otro_id: String,
    /// Las que se le pusieron aquí, para llevárselas a otro programa. Al leer una lista no se traen: las bases ponen decenas.
    #[serde(skip_serializing_if = "String::is_empty")]
    pub etiquetas: String,
    /// Notas, subrayados y estado de lectura. Solo van cuando se piden.
    #[serde(skip)]
    pub apuntes: Apuntes,
    #[serde(flatten)]
    pub libro: Libro,
}

/// Clave para duplicados: el DOI o, sin DOI, el título normalizado y el año.
pub fn clave(titulo: &str, doi: &str, anio: Option<i64>) -> String {
    let d = texto::limpiar_doi(doi);
    if !d.is_empty() {
        return format!("doi:{d}");
    }
    let t: String = texto::normalizar(titulo).chars().filter(|c| c.is_alphanumeric()).take(90).collect();
    format!("t:{t}:{}", anio.map(|a| a.to_string()).unwrap_or_default())
}

/// 0 → a, 25 → z, 26 → aa, 27 → ab …
fn sufijo_clave(mut n: usize) -> String {
    let mut s = vec![];
    loop {
        s.push(b'a' + (n % 26) as u8);
        if n < 26 {
            break;
        }
        n = n / 26 - 1;
    }
    s.reverse();
    String::from_utf8(s).unwrap_or_default()
}

/// steger2006: el primer apellido y el año.
pub fn clave_de_cita(autores: &str, anio: Option<i64>) -> String {
    let primero = autores.split(';').next().unwrap_or("");
    let institucion = if es_institucion(primero) { sin_marca(primero) } else { String::new() };
    let apellido = if institucion.is_empty() { primero.split(',').next().unwrap_or("") } else { &institucion };
    let base: String = texto::normalizar(apellido).chars().filter(|c| c.is_ascii_alphanumeric()).collect();
    format!("{}{}", if base.is_empty() { "anon".into() } else { base }, anio.map(|a| a.to_string()).unwrap_or_default())
}

/// La clave, o la primera libre con sufijo; queda apuntada como usada.
pub fn clave_libre(base: &str, usadas: &mut std::collections::HashSet<String>) -> String {
    let mut clave = base.to_string();
    let mut n = 0usize;
    while !usadas.insert(clave.clone()) {
        clave = format!("{base}{}", sufijo_clave(n));
        n += 1;
    }
    clave
}

pub fn esc(s: &str) -> String {
    s.replace('&', "&amp;").replace('<', "&lt;").replace('>', "&gt;").replace('"', "&quot;")
}

/// La línea «sep=;» que Excel pone delante para decir con qué signo se parte: el signo y lo que sigue.
fn con_sep(t: &str) -> (Option<char>, &str) {
    let t = t.trim_start_matches('\u{feff}');
    let (linea, resto) = t.split_once('\n').unwrap_or((t, ""));
    let mut signo = linea.trim_end_matches('\r').trim_matches('"').strip_prefix("sep=").unwrap_or("").chars();
    match (signo.next(), signo.next()) {
        (Some(c), None) => (Some(c), resto),
        _ => (None, t),
    }
}

/// El signo que parte las celdas de un CSV: el que más sale en la primera línea, fuera de las comillas.
pub fn separador(t: &str) -> char {
    let (dicho, t) = con_sep(t);
    let (mut dentro, mut n) = (false, [0usize; 3]);
    const SIGNOS: [char; 3] = [',', ';', '\t'];
    for c in t.chars().take_while(|c| !matches!(c, '\n' | '\r')) {
        dentro ^= c == '"';
        if let Some(i) = SIGNOS.iter().position(|s| *s == c && !dentro) {
            n[i] += 1;
        }
    }
    dicho.unwrap_or_else(|| (0..3).max_by_key(|i| n[*i]).map_or(',', |i| SIGNOS[i]))
}

/// Las filas de un CSV (separado por comas, puntos y coma o tabuladores; con comillas y saltos de línea dentro), sin las
/// que están en blanco.
pub fn filas_csv(t: &str) -> Vec<Vec<String>> {
    csv_revisado(t).0
}

/// Las filas y, si unas comillas sin cerrar se tragaron varias líneas, la línea donde se abren: lo que sigue no es de fiar.
pub fn csv_revisado(t: &str) -> (Vec<Vec<String>>, Option<usize>) {
    let sep = separador(t);
    let (dicho, t) = con_sep(t);
    let mut filas: Vec<Vec<String>> = vec![];
    let (mut fila, mut celda, mut comillas) = (vec![], String::new(), false);
    // la línea por la que va, aquella donde se abrieron las comillas y la primera que está mal
    let (mut linea, mut abierta, mut mal) = (1 + usize::from(dicho.is_some()), 0, None);
    let mut cs = t.chars().peekable();
    while let Some(c) = cs.next() {
        linea += usize::from(c == '\n' || (c == '\r' && cs.peek() != Some(&'\n')));
        match c {
            '"' if comillas && cs.peek() == Some(&'"') => {
                celda.push('"');
                cs.next();
            }
            '"' if comillas || celda.is_empty() => {
                comillas = !comillas;
                if comillas {
                    abierta = linea;
                } else if linea > abierta && !cs.peek().is_none_or(|c| *c == sep || matches!(c, '\n' | '\r' | ' ')) {
                    mal = mal.or(Some(abierta));
                }
            }
            // «\r\n» es un solo salto; un «\r» suelto es el de los Mac antiguos
            '\r' if !comillas && cs.peek() == Some(&'\n') => {}
            '\n' | '\r' if !comillas => {
                fila.push(std::mem::take(&mut celda));
                filas.push(std::mem::take(&mut fila));
            }
            c if c == sep && !comillas => fila.push(std::mem::take(&mut celda)),
            c => celda.push(c),
        }
    }
    if comillas {
        mal = mal.or(Some(abierta));
    }
    if !celda.is_empty() || !fila.is_empty() {
        fila.push(celda);
        filas.push(fila);
    }
    filas.retain(|f| f.iter().any(|c| !c.trim().is_empty()));
    (filas, mal)
}

/// Lee un CSV. La primera fila es la cabecera, en minúsculas.
pub fn leer_csv(t: &str) -> (Vec<String>, Vec<Vec<String>>) {
    let mut filas = filas_csv(t);
    if filas.is_empty() {
        return (vec![], vec![]);
    }
    let cabecera = filas.remove(0).into_iter().map(|c| c.trim().to_lowercase()).collect();
    (cabecera, filas)
}

/// ¿Lo ejecutaría una hoja de cálculo? Un número con su signo (−0.45) no es una fórmula.
pub fn es_formula(c: &str) -> bool {
    let Some(p) = c.chars().next().filter(|p| "=+-@\t\r\n＝＋－＠".contains(*p)) else { return false };
    let resto = &c[p.len_utf8()..];
    let numero = resto.trim_end_matches('%').replace(',', ".");
    !(matches!(p, '+' | '-') && (resto.is_empty() || numero.starts_with(|x: char| x.is_ascii_digit() || x == '.') && numero.parse::<f64>().is_ok()))
}

pub fn csv(celdas: &[String]) -> String {
    celdas
        .iter()
        .map(|c| {
            let c = if es_formula(c) { format!("'{c}") } else { c.clone() };
            if c.contains([',', '"', '\n', '\r', '\t', ';']) {
                format!("\"{}\"", c.replace('"', "\"\""))
            } else {
                c
            }
        })
        .collect::<Vec<_>>()
        .join(",")
}

#[cfg(test)]
mod pruebas;
