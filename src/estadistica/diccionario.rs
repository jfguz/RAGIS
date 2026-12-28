//! Los datos en CSV con su diccionario al lado. Un CSV solo guarda los valores: las etiquetas, el tipo, lo que significa cada
//! código y cuáles quieren decir «sin dato» van en una segunda tabla, y los dos en un .zip que se puede volver a traer.
use super::leer::{self, Leida};
use super::{linea, Tabla, Tipo};
use crate::convertir::{abrir_zip_de, de_zip};
use crate::formatos::{es_formula, sin_apostrofo};

const COLUMNAS: [&str; 6] = ["variable", "etiqueta", "tipo", "codigo", "significado", "sin_dato"];
const FINAL: &str = "-diccionario.csv";

fn tipo(t: Tipo) -> &'static str {
    match t {
        Tipo::Numerica => "numerica",
        Tipo::Ordinal => "ordinal",
        Tipo::Nominal => "nominal",
        Tipo::Texto => "texto",
    }
}

/// Una fila por código; la variable que no tiene ninguno, una sola.
pub fn escribir(t: &Tabla) -> String {
    let mut s = linea(COLUMNAS.into_iter());
    for v in &t.variables {
        let sueltos = v.perdidos.iter().filter(|p| !v.valores.contains_key(*p)).map(|p| (p.as_str(), ""));
        let mut codigos: Vec<(&str, &str)> = v.valores.iter().map(|(a, b)| (a.as_str(), b.as_str())).chain(sueltos).collect();
        if codigos.is_empty() {
            codigos.push(("", ""));
        }
        for (c, que) in codigos {
            let falta = !c.is_empty() && v.perdidos.iter().any(|p| p == c);
            let fila = [v.nombre.as_str(), &v.etiqueta, tipo(v.tipo()), c, que, if falta { "sí" } else { "" }].map(|x| if es_formula(x) { format!("'{x}") } else { x.to_string() });
            s += &linea(fila.iter().map(String::as_str));
        }
    }
    s
}

/// (nombre dentro del .zip, contenido)
pub fn archivos(t: &Tabla, nombre: &str) -> Vec<(String, String)> {
    vec![(format!("{nombre}.csv"), format!("\u{feff}{}", t.para_hoja())), (format!("{nombre}{FINAL}"), format!("\u{feff}{}", escribir(t)))]
}

pub fn leer(bytes: &[u8]) -> Result<Leida, String> {
    const MAL: &str = "El .zip no se puede abrir. Descárgalo otra vez o sube solo el .csv.";
    let mut z = abrir_zip_de(bytes, MAL)?;
    let nombres: Vec<String> = z.file_names().filter(|n| n.to_lowercase().ends_with(".csv") && !n.starts_with("__MACOSX")).map(String::from).collect();
    let (dic, datos): (Vec<&String>, Vec<&String>) = nombres.iter().partition(|n| n.ends_with(FINAL));
    let [datos] = datos[..] else { return Err("El .zip tiene que llevar un solo .csv con los datos y, si lo tienes, su diccionario (el que termina en «-diccionario.csv»).".into()) };
    let mut l = leer::de_csv(de_zip(&mut z, datos).ok_or(MAL)?.as_bytes())?;
    leer::inferir(&mut l);
    if let Some(t) = dic.first().and_then(|n| de_zip(&mut z, n)) {
        aplicar(&mut l, &t);
    }
    Ok(l)
}

fn aplicar(l: &mut Leida, t: &str) {
    let mut filas = crate::formatos::filas_csv(t).into_iter();
    let cabecera: Vec<String> = filas.next().unwrap_or_default().iter().map(|c| c.trim_start_matches('\u{feff}').trim().to_lowercase()).collect();
    let sitio = COLUMNAS.map(|c| cabecera.iter().position(|x| x == c));
    let mut vistas = std::collections::BTreeSet::new();
    for f in filas {
        let [nombre, etiqueta, de_tipo, codigo, que, falta] = sitio.map(|i| i.and_then(|i| f.get(i)).map(|x| sin_apostrofo(x.trim()).to_string()).unwrap_or_default());
        // un nombre muy largo se leyó como etiqueta
        let Some(i) = l.variables.iter().position(|v| v.nombre == nombre).or_else(|| l.variables.iter().position(|v| v.etiqueta == nombre)).filter(|_| !nombre.is_empty()) else { continue };
        if vistas.insert(i) {
            l.variables[i].nombre = nombre;
            l.variables[i].etiqueta = etiqueta;
            l.variables[i].tipo = [Tipo::Numerica, Tipo::Ordinal, Tipo::Nominal, Tipo::Texto].into_iter().find(|t| tipo(*t) == de_tipo).or(l.variables[i].tipo);
        }
        let v = &mut l.variables[i];
        if codigo.is_empty() {
            continue;
        }
        if matches!(falta.to_lowercase().as_str(), "sí" | "si" | "yes" | "1" | "x") && !v.perdidos.contains(&codigo) {
            v.perdidos.push(codigo.clone());
        }
        if !que.is_empty() {
            v.valores.insert(codigo, que);
        }
    }
    // lo que diga el diccionario no puede llamar número a lo que no lo es
    for i in 0..l.variables.len() {
        let v = &l.variables[i];
        if v.tipo().es_numero() && l.filas.iter().filter_map(|f| v.dato(&f[i])).any(|x| x.parse::<f64>().is_err()) {
            l.variables[i].tipo = Some(Tipo::Nominal);
        }
    }
}
