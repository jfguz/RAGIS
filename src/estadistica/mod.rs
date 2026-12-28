//! Los datos del estudio: tablas con sus variables, análisis con guiones revisados y lo que salió de cada uno.
//! El cálculo lo hace Python en este equipo (`motor`); el mismo análisis se puede llevar a R (`r`).
use crate::util::{ahora, malo, no_existe, sha256, Res};
pub use riesgo::{quien_es, unicos};
use rusqlite::{params, Connection, OptionalExtension};
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};
use std::collections::{BTreeMap, BTreeSet};

pub mod catalogo;
mod cifras;
pub mod crear;
pub mod decimales;
pub mod ecuaciones;
pub mod informe;
pub mod leer;
pub mod mixto;
pub mod motor;
mod pedido;
pub mod r;
mod riesgo;
pub mod diccionario;
mod sav;
#[cfg(test)]
mod pruebas;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Tipo {
    Numerica,
    Ordinal,
    Nominal,
    Texto,
}

impl Tipo {
    pub fn es_numero(self) -> bool {
        matches!(self, Tipo::Numerica | Tipo::Ordinal)
    }
}

#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Variable {
    pub nombre: String,
    pub etiqueta: String,
    pub tipo: Option<Tipo>,
    /// Código → lo que significa.
    pub valores: BTreeMap<String, String>,
    /// Códigos que quieren decir «sin dato».
    pub perdidos: Vec<String>,
    /// De dónde sale, si la calculó RAGIS.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub receta: Option<crear::Receta>,
}

impl Variable {
    pub fn tipo(&self) -> Tipo {
        self.tipo.unwrap_or(Tipo::Texto)
    }
    pub fn titulo(&self) -> &str {
        if self.etiqueta.is_empty() { &self.nombre } else { &self.etiqueta }
    }
    /// El dato, o nada si falta o si su código quiere decir «sin dato».
    pub fn dato<'a>(&self, x: &'a str) -> Option<&'a str> {
        let x = x.trim();
        (!x.is_empty() && !self.perdidos.iter().any(|p| p == x)).then_some(x)
    }
}

/// Un nombre que no esté ya, sin distinguir mayúsculas.
pub fn nombre_libre(n: &str, usados: &mut BTreeSet<String>) -> String {
    let n = n.trim();
    let base = if n.is_empty() { "v" } else { n };
    let mut x = base.to_string();
    let mut i = 2;
    while !usados.insert(x.to_lowercase()) {
        x = format!("{base}_{i}");
        i += 1;
    }
    x
}

#[derive(Debug, Clone)]
pub struct Tabla {
    pub id: i64,
    pub nombre: String,
    pub archivo: String,
    pub variables: Vec<Variable>,
    pub filas: Vec<Vec<String>>,
    pub huella: String,
    /// Qué documento es cada caso: la variable que los identifica y, por documento, su valor.
    pub casos: Casos,
}

#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Casos {
    pub variable: String,
    pub de: BTreeMap<i64, String>,
}

impl Tabla {
    pub fn posicion(&self, nombre: &str) -> Res<usize> {
        self.variables.iter().position(|v| v.nombre == nombre).ok_or_else(|| malo(format!("La variable «{nombre}» no está en la tabla.")))
    }
    pub fn variable(&self, nombre: &str) -> Res<&Variable> {
        Ok(&self.variables[self.posicion(nombre)?])
    }
    /// Los datos de una variable, sin los perdidos.
    pub fn datos<'a>(&'a self, i: usize) -> impl Iterator<Item = Option<&'a str>> + 'a {
        self.filas.iter().map(move |f| self.variables[i].dato(&f[i]))
    }
    /// Para abrirla en una hoja de cálculo: un texto que empieza como una fórmula lleva delante un apóstrofo.
    pub fn para_hoja(&self) -> String {
        let segura = |c: &String| if crate::formatos::es_formula(c) { format!("'{c}") } else { c.clone() };
        let mut t = self.clone();
        t.variables.iter_mut().for_each(|v| v.nombre = segura(&v.nombre));
        t.filas.iter_mut().flatten().for_each(|c| *c = segura(c));
        t.a_csv(None)
    }
    pub fn a_csv(&self, cuales: Option<&[&str]>) -> String {
        let is: Vec<usize> = (0..self.variables.len()).filter(|&i| cuales.is_none_or(|c| c.contains(&self.variables[i].nombre.as_str()))).collect();
        let mut s = linea(is.iter().map(|&i| self.variables[i].nombre.as_str()));
        for f in &self.filas {
            s += &linea(is.iter().map(|&i| f[i].as_str()));
        }
        s
    }
}

/// Una línea de CSV tal cual: aquí los negativos no se tocan, porque la lee un programa y no una hoja de cálculo.
fn linea<'a>(v: impl Iterator<Item = &'a str>) -> String {
    let mut s = v.map(|c| if c.contains([',', '"', '\n', '\r', ';', '\t']) { format!("\"{}\"", c.replace('"', "\"\"")) } else { c.to_string() }).collect::<Vec<_>>().join(",");
    // una sola columna vacía sería una línea en blanco, y se perdería el caso
    if s.is_empty() {
        s = "\"\"".into();
    }
    s + "\n"
}

pub fn listar(con: &Connection) -> rusqlite::Result<Vec<Value>> {
    con.prepare("SELECT t.id,t.nombre,t.archivo,t.filas,t.columnas,t.creado,t.modificado,(SELECT count(*) FROM datos_analisis a WHERE a.tabla_id=t.id) FROM datos_tablas t ORDER BY t.modificado DESC,t.id DESC")?
        .query_map([], |r| {
            Ok(json!({"id": r.get::<_, i64>(0)?, "nombre": r.get::<_, String>(1)?, "archivo": r.get::<_, String>(2)?, "filas": r.get::<_, i64>(3)?, "columnas": r.get::<_, i64>(4)?,
                      "creado": r.get::<_, i64>(5)?, "modificado": r.get::<_, i64>(6)?, "analisis": r.get::<_, i64>(7)?}))
        })?
        .collect()
}

/// La tabla como la ve quien la pide: ver `mixto::tapar`.
pub fn obtener(con: &Connection, id: i64) -> Res<Tabla> {
    let mut t = obtener_entera(con, id)?;
    mixto::tapar(con, &mut t)?;
    Ok(t)
}

/// Para cambiarla y volver a guardarla.
pub fn obtener_entera(con: &Connection, id: i64) -> Res<Tabla> {
    let f = con
        .query_row("SELECT nombre,archivo,variables,contenido,huella,casos FROM datos_tablas WHERE id=?1", [id], |r| {
            Ok((r.get::<_, String>(0)?, r.get::<_, String>(1)?, r.get::<_, String>(2)?, r.get::<_, String>(3)?, r.get::<_, String>(4)?, r.get::<_, String>(5)?))
        })
        .optional()?
        .ok_or_else(|| no_existe("Esa tabla de datos ya no existe."))?;
    let variables: Vec<Variable> = serde_json::from_str(&f.2).map_err(|_| malo("No se pueden leer las variables de esta tabla."))?;
    let filas = serde_json::from_str(&f.3).map_err(|_| malo("No se pueden leer los datos de esta tabla."))?;
    Ok(Tabla { id, nombre: f.0, archivo: f.1, variables, filas, huella: f.4, casos: serde_json::from_str(&f.5).unwrap_or_default() })
}

/// Guarda la tabla (nueva si `id` es 0) y devuelve su número. La huella es la del CSV que se descarga.
pub fn guardar(con: &Connection, t: &Tabla) -> Res<i64> {
    let nombre = t.nombre.trim();
    if nombre.is_empty() {
        return Err(malo("Ponle un nombre a la tabla."));
    }
    let (variables, filas) = (serde_json::to_string(&t.variables).unwrap_or_default(), serde_json::to_string(&t.filas).unwrap_or_default());
    let casos = serde_json::to_string(&t.casos).unwrap_or_default();
    let huella = sha256(t.a_csv(None).as_bytes());
    let (n, k, h) = (t.filas.len() as i64, t.variables.len() as i64, ahora());
    if t.id == 0 {
        con.execute(
            "INSERT INTO datos_tablas(nombre,archivo,filas,columnas,variables,contenido,huella,casos,creado,modificado) VALUES(?1,?2,?3,?4,?5,?6,?7,?8,?9,?9)",
            params![nombre, t.archivo, n, k, variables, filas, huella, casos, h],
        )?;
        return Ok(con.last_insert_rowid());
    }
    con.execute(
        "UPDATE datos_tablas SET nombre=?2,filas=?3,columnas=?4,variables=?5,contenido=?6,huella=?7,casos=?8,modificado=?9 WHERE id=?1",
        params![t.id, nombre, n, k, variables, filas, huella, casos, h],
    )?;
    Ok(t.id)
}

pub fn borrar(con: &Connection, id: i64) -> Res<()> {
    con.execute("DELETE FROM datos_analisis WHERE tabla_id=?1", [id])?;
    if con.execute("DELETE FROM datos_tablas WHERE id=?1", [id])? == 0 {
        return Err(no_existe("Esa tabla de datos ya no existe."));
    }
    Ok(())
}

/// Lo que se cambia de una variable desde la pantalla.
#[derive(Debug, Default, Deserialize)]
#[serde(default)]
pub struct Cambio {
    pub nombre: Option<String>,
    pub etiqueta: Option<String>,
    pub tipo: Option<Tipo>,
    pub valores: Option<BTreeMap<String, String>>,
    pub perdidos: Option<Vec<String>>,
}

pub fn cambiar(t: &mut Tabla, variable: &str, c: Cambio) -> Res<()> {
    let i = t.posicion(variable)?;
    if let Some(n) = c.nombre.map(|n| n.trim().to_string()).filter(|n| n != variable) {
        if n.is_empty() || n.chars().count() > 80 {
            return Err(malo("El nombre de la variable debe tener entre 1 y 80 letras."));
        }
        if t.variables.iter().enumerate().any(|(j, v)| j != i && v.nombre.to_lowercase() == n.to_lowercase()) {
            return Err(malo(format!("Ya hay una variable que se llama «{n}».")));
        }
        for v in t.variables.iter_mut().filter_map(|v| v.receta.as_mut()) {
            v.renombrar(variable, &n);
        }
        if t.casos.variable == variable {
            t.casos.variable = n.clone();
        }
        t.variables[i].nombre = n;
    }
    if let Some(p) = c.perdidos {
        t.variables[i].perdidos = p.into_iter().map(|x| x.trim().to_string()).filter(|x| !x.is_empty()).collect::<BTreeSet<_>>().into_iter().collect();
    }
    if let Some(tipo) = c.tipo {
        if tipo.es_numero() {
            if let Some(malo_) = t.datos(i).flatten().find(|x| x.parse::<f64>().is_err()) {
                return Err(malo(format!("«{}» no puede ser numérica: tiene valores como «{}». Decláralo como dato perdido o recodifícalo.", t.variables[i].nombre, malo_.chars().take(40).collect::<String>())));
            }
        }
        t.variables[i].tipo = Some(tipo);
    }
    if let Some(e) = c.etiqueta {
        t.variables[i].etiqueta = e.split_whitespace().collect::<Vec<_>>().join(" ");
    }
    if let Some(v) = c.valores {
        t.variables[i].valores = v.into_iter().map(|(a, b)| (a.trim().to_string(), b.trim().to_string())).filter(|(a, b)| !a.is_empty() && !b.is_empty()).collect();
    }
    Ok(())
}

pub fn quitar(t: &mut Tabla, variable: &str) -> Res<()> {
    let i = t.posicion(variable)?;
    if t.variables.len() == 1 {
        return Err(malo("Es la única variable que queda."));
    }
    t.variables.remove(i);
    t.filas.iter_mut().for_each(|f| {
        f.remove(i);
    });
    if t.casos.variable == variable {
        t.casos = Casos::default();
    }
    Ok(())
}

/// Lo que se ve de cada variable: cuántos datos tiene, sus valores y si parece identificar a alguien.
pub fn ficha(t: &Tabla) -> Value {
    // en Excel, OpenDocument y SPSS los números ya vienen como números
    let de_texto = [".csv", ".tsv", ".txt", ".tab"].iter().any(|x| t.archivo.to_lowercase().ends_with(x));
    let vs: Vec<Value> = t
        .variables
        .iter()
        .enumerate()
        .map(|(i, v)| {
            let mut cuentas: BTreeMap<&str, usize> = BTreeMap::new();
            t.datos(i).flatten().for_each(|x| *cuentas.entry(x).or_default() += 1);
            let validos: usize = cuentas.values().sum();
            let distintos = cuentas.len();
            let numeros: Vec<f64> = if v.tipo().es_numero() { t.datos(i).flatten().filter_map(|x| x.parse().ok()).collect() } else { vec![] };
            let media = (!numeros.is_empty()).then(|| numeros.iter().sum::<f64>() / numeros.len() as f64);
            let mut frec: Vec<(&str, usize)> = cuentas.into_iter().collect();
            if v.tipo().es_numero() {
                frec.sort_by(|a, b| a.0.parse::<f64>().unwrap_or(0.0).total_cmp(&b.0.parse::<f64>().unwrap_or(0.0)));
            }
            let mut x = serde_json::to_value(v).unwrap_or_default();
            x["tipo"] = json!(v.tipo());
            x["validos"] = json!(validos);
            x["faltan"] = json!(t.filas.len() - validos);
            x["distintos"] = json!(distintos);
            x["frecuencias"] = if distintos <= 30 && v.tipo() != Tipo::Texto { json!(frec) } else { json!([]) };
            x["ejemplos"] = json!(frec.iter().take(3).map(|f| f.0.chars().take(60).collect::<String>()).collect::<Vec<_>>());
            x["media"] = json!(media);
            x["minimo"] = json!(numeros.iter().copied().reduce(f64::min));
            x["maximo"] = json!(numeros.iter().copied().reduce(f64::max));
            x["identifica"] = json!(riesgo::identifica(v, t, i));
            x["miles"] = json!(de_texto && v.receta.is_none() && v.tipo().es_numero() && cifras::en_duda(&t.datos(i).flatten().collect::<Vec<_>>()));
            x
        })
        .collect();
    json!({"id": t.id, "nombre": t.nombre, "archivo": t.archivo, "filas": t.filas.len(), "huella": t.huella, "variables": vs, "casos": t.casos})
}

/// Un análisis hecho: lo que se pidió, el guion y lo que salió.
pub fn anotar(con: &Connection, tabla: i64, pedido: &Value, titulo: &str, guion: &str, salida: &Value, huella: &str) -> Res<i64> {
    con.execute(
        "INSERT INTO datos_analisis(tabla_id,tipo,titulo,pedido,guion,salida,huella,creado) VALUES(?1,?2,?3,?4,?5,?6,?7,?8)",
        params![tabla, pedido["tipo"].as_str().unwrap_or(""), titulo, pedido.to_string(), guion, salida.to_string(), huella, ahora()],
    )?;
    Ok(con.last_insert_rowid())
}

pub fn hechos(con: &Connection, tabla: i64) -> rusqlite::Result<Vec<Value>> {
    con.prepare("SELECT id,tipo,titulo,nota,creado,huella,json_extract(salida,'$.apa'),guion FROM datos_analisis WHERE tabla_id=?1 ORDER BY id DESC")?
        .query_map([tabla], |r| {
            Ok(json!({"id": r.get::<_, i64>(0)?, "tipo": r.get::<_, String>(1)?, "titulo": r.get::<_, String>(2)?, "nota": r.get::<_, String>(3)?, "creado": r.get::<_, i64>(4)?, "huella": r.get::<_, String>(5)?,
                      "apa": r.get::<_, Option<String>>(6)?.map(|a| if decimales::en_ingles(&r.get::<_, String>(7).unwrap_or_default()) { a } else { decimales::con_coma(&a) })}))
        })?
        .collect()
}

pub struct Hecho {
    pub id: i64,
    pub tabla: i64,
    pub titulo: String,
    pub pedido: Value,
    pub guion: String,
    pub salida: Value,
    /// La de los datos con los que se calculó.
    pub huella: String,
    pub nota: String,
    pub creado: i64,
}

pub fn hecho(con: &Connection, id: i64) -> Res<Hecho> {
    con.query_row("SELECT id,tabla_id,titulo,pedido,guion,salida,huella,nota,creado FROM datos_analisis WHERE id=?1", [id], |r| {
        let leer = |s: String| serde_json::from_str(&s).unwrap_or_default();
        Ok(Hecho { id: r.get(0)?, tabla: r.get(1)?, titulo: r.get(2)?, pedido: leer(r.get(3)?), guion: r.get(4)?, salida: leer(r.get(5)?), huella: r.get(6)?, nota: r.get(7)?, creado: r.get(8)? })
    })
    .optional()?
    .ok_or_else(|| no_existe("Ese análisis ya no existe."))
}
