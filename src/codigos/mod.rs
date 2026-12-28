//! Códigos y memos: etiquetas con jerarquía sobre los recortes, notas de análisis, tabla código × documento y
//! coincidencias. Los datos propios (entrevistas, diarios) van aparte de la literatura.
pub mod corregir;
pub mod destino;
pub mod historia;
pub mod nombres;
pub mod propios;
pub mod refi;
pub mod salida;
pub mod saturacion;
pub mod segunda;
pub mod sitio;
pub mod tablas;
pub mod traer;

use crate::entrevistas::tiempos;
use crate::formatos::csv;
use crate::mapa::citas::cita as cita_breve;
use crate::util::{ahora, malo, no_existe, Res};
use rusqlite::{params, Connection, OptionalExtension};
use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, BTreeSet, HashMap};

pub const COLORES: usize = 10;

#[derive(Serialize, Debug, Clone)]
pub struct Codigo {
    pub id: i64,
    pub nombre: String,
    pub descripcion: String,
    /// Del 0 al 9: los colores los pone la interfaz.
    pub color: String,
    pub padre_id: Option<i64>,
    pub recortes: i64,
    pub documentos: i64,
}

#[derive(Deserialize, Default, Clone)]
#[serde(default)]
pub struct Ficha {
    pub nombre: String,
    pub descripcion: String,
    pub color: String,
    pub padre_id: Option<i64>,
}

pub fn codigos(con: &Connection) -> rusqlite::Result<Vec<Codigo>> {
    con.prepare(
        "SELECT c.id, c.nombre, c.descripcion, c.color, c.padre_id, count(r.id), count(DISTINCT r.doc_id) FROM codigos c
         LEFT JOIN recorte_codigos k ON k.codigo_id=c.id LEFT JOIN recortes r ON r.id=k.recorte_id GROUP BY c.id ORDER BY c.nombre COLLATE ES",
    )?
    .query_map([], |r| Ok(Codigo { id: r.get(0)?, nombre: r.get(1)?, descripcion: r.get(2)?, color: r.get(3)?, padre_id: r.get(4)?, recortes: r.get(5)?, documentos: r.get(6)? }))?
    .collect()
}

/// Un código y los que cuelgan de él.
pub fn rama(con: &Connection, id: i64) -> rusqlite::Result<Vec<i64>> {
    con.prepare("WITH RECURSIVE r(id) AS (SELECT ?1 UNION SELECT c.id FROM codigos c JOIN r ON c.padre_id=r.id) SELECT id FROM r")?.query_map([id], |r| r.get(0))?.collect()
}

fn repetido(e: rusqlite::Error) -> crate::util::Fallo {
    match e {
        rusqlite::Error::SqliteFailure(x, _) if x.code == rusqlite::ErrorCode::ConstraintViolation => malo("Ya hay un código con ese nombre en ese sitio."),
        e => e.into(),
    }
}

/// Crea un código (`id` nulo) o cambia uno que ya está.
pub fn guardar(con: &Connection, id: Option<i64>, f: &Ficha) -> Res<i64> {
    let nombre = f.nombre.split_whitespace().collect::<Vec<_>>().join(" ");
    if nombre.is_empty() || nombre.chars().count() > 120 {
        return Err(malo("El código necesita un nombre de 1 a 120 caracteres."));
    }
    if let Some(p) = f.padre_id {
        if con.query_row("SELECT 1 FROM codigos WHERE id=?", [p], |_| Ok(())).optional()?.is_none() {
            return Err(no_existe("No existe el código del que cuelga."));
        }
        if id.is_some_and(|i| rama(con, i).is_ok_and(|r| r.contains(&p))) {
            return Err(malo("Un código no puede colgar de sí mismo."));
        }
    }
    let color = match f.color.parse::<usize>() {
        Ok(n) if n < COLORES => f.color.clone(),
        // el de su padre, o el que toque
        _ => match f.padre_id {
            Some(p) => con.query_row("SELECT color FROM codigos WHERE id=?", [p], |r| r.get(0))?,
            None => (con.query_row("SELECT count(*) FROM codigos WHERE padre_id IS NULL", [], |r| r.get::<_, i64>(0))? as usize % COLORES).to_string(),
        },
    };
    match id {
        None => {
            con.execute("INSERT INTO codigos(nombre, descripcion, color, padre_id, creado) VALUES (?,?,?,?,?)", params![nombre, f.descripcion.trim(), color, f.padre_id, ahora()]).map_err(repetido)?;
            Ok(con.last_insert_rowid())
        }
        Some(i) => match con.execute("UPDATE codigos SET nombre=?, descripcion=?, color=?, padre_id=? WHERE id=?", params![nombre, f.descripcion.trim(), color, f.padre_id, i]).map_err(repetido)? {
            0 => Err(no_existe("No existe ese código.")),
            _ => Ok(i),
        },
    }
}

/// Borra un código. Sus recortes se quedan (sin él) y lo que colgaba de él pasa a su padre.
pub fn borrar(con: &Connection, id: i64) -> Res<()> {
    let padre: Option<Option<i64>> = con.query_row("SELECT padre_id FROM codigos WHERE id=?", [id], |r| r.get(0)).optional()?;
    let padre = padre.ok_or_else(|| no_existe("No existe ese código."))?;
    con.execute("UPDATE codigos SET padre_id=? WHERE padre_id=?", params![padre, id]).map_err(repetido)?;
    con.execute("DELETE FROM codigos WHERE id=?", [id])?;
    Ok(())
}

/// Une dos códigos: lo que llevaba `de` pasa a llevar `a`, y lo que decía de él su descripción se añade a la del otro.
pub fn unir(con: &mut Connection, de: i64, a: i64) -> Res<()> {
    if de == a || rama(con, de)?.contains(&a) {
        return Err(malo("Elige otro código con el que unirlo, que no cuelgue de él."));
    }
    let tx = con.transaction()?;
    tx.execute("INSERT OR IGNORE INTO recorte_codigos(recorte_id, codigo_id, quien) SELECT recorte_id, ?, quien FROM recorte_codigos WHERE codigo_id=?", [a, de]).map_err(|_| no_existe("No existe ese código."))?;
    tx.execute("UPDATE memos SET codigo_id=? WHERE codigo_id=?", [a, de])?;
    let ficha = |id: i64| tx.query_row("SELECT nombre, descripcion FROM codigos WHERE id=?", [id], |r| Ok((r.get::<_, String>(0)?, r.get::<_, String>(1)?)));
    let ((nombre, decia), (_, dice)) = (ficha(de)?, ficha(a)?);
    if !decia.is_empty() && !dice.contains(&decia) {
        tx.execute("UPDATE codigos SET descripcion=? WHERE id=?", params![format!("{dice}\n{nombre}: {decia}").trim(), a])?;
    }
    segunda::al_cambiar(&tx, de, Some(a))?;
    borrar(&tx, de)?;
    tx.commit()?;
    Ok(())
}

/// Los códigos de un recorte: se quitan los que tenía y se ponen estos.
pub fn poner(con: &Connection, recorte: i64, codigos: &[i64]) -> Res<()> {
    poner_por(con, recorte, codigos, "")
}

/// Lo mismo, con el nombre de quien los pone. Los que ya estaban siguen siendo de quien los puso.
pub fn poner_por(con: &Connection, recorte: i64, codigos: &[i64], quien: &str) -> Res<()> {
    con.execute("DELETE FROM recorte_codigos WHERE recorte_id=? AND codigo_id NOT IN (SELECT value FROM json_each(?))", params![recorte, serde_json::json!(codigos).to_string()])?;
    for c in codigos.iter().collect::<BTreeSet<_>>() {
        con.execute("INSERT OR IGNORE INTO recorte_codigos(recorte_id, codigo_id, quien) VALUES (?,?,?)", params![recorte, *c, quien]).map_err(|_| no_existe("No existe ese recorte o ese código."))?;
    }
    Ok(())
}

#[derive(Serialize, Debug, Clone)]
pub struct Recorte {
    pub id: i64,
    pub doc_id: i64,
    pub pagina: Option<i64>,
    pub texto: String,
    pub nota: String,
    pub creado: i64,
    pub titulo: String,
    pub autores: String,
    pub anio: Option<i64>,
    pub propio: bool,
    pub codigos: Vec<i64>,
    /// En una entrevista con tiempos, de cuándo a cuándo se dice, en milésimas de segundo.
    pub cuando: Option<(i64, i64)>,
}

impl Recorte {
    /// «p. 12» o «min 12:34».
    pub fn lugar(&self) -> Option<String> {
        self.pagina.map(|p| format!("p. {p}")).or_else(|| tiempos::dicho(self.cuando))
    }
}

#[derive(Deserialize, Default, Clone)]
#[serde(default)]
pub struct Filtro {
    pub q: String,
    /// Con este código o con alguno de los que cuelgan de él.
    pub codigo: Option<i64>,
    pub doc: Option<i64>,
    /// "" todo | "literatura" | "propios" | "sin" (sin ningún código)
    pub ambito: String,
}

pub fn recortes(con: &Connection, f: &Filtro) -> Res<Vec<Recorte>> {
    let mut m: HashMap<i64, Vec<i64>> = HashMap::new();
    for x in con.prepare("SELECT recorte_id, codigo_id FROM recorte_codigos")?.query_map([], |r| Ok((r.get::<_, i64>(0)?, r.get::<_, i64>(1)?)))? {
        let (r, c) = x?;
        m.entry(r).or_default().push(c);
    }
    let de = f.codigo.map(|c| rama(con, c)).transpose()?;
    let q = crate::texto::normalizar(&f.q);
    let mut st = con.prepare(
        "SELECT r.id, r.doc_id, r.pagina, r.texto, r.nota, r.creado, d.titulo, firma(d.autores, d.clase, d.libro), d.anio, d.propio FROM recortes r JOIN documentos d ON d.id=r.doc_id
         ORDER BY d.titulo COLLATE ES, r.doc_id, r.pagina, r.id",
    )?;
    let v = st
        .query_map([], |r| {
            Ok(Recorte { id: r.get(0)?, doc_id: r.get(1)?, pagina: r.get(2)?, texto: r.get(3)?, nota: r.get(4)?, creado: r.get(5)?, titulo: r.get(6)?, autores: r.get(7)?, anio: r.get(8)?, propio: r.get(9)?, codigos: vec![], cuando: None })
        })?
        .filter_map(Result::ok)
        .map(|mut r| {
            r.codigos = m.remove(&r.id).unwrap_or_default();
            r
        })
        .filter(|r| match f.ambito.as_str() {
            "literatura" => !r.propio,
            "propios" => r.propio,
            "sin" => r.codigos.is_empty(),
            _ => true,
        })
        .filter(|r| f.doc.is_none_or(|d| r.doc_id == d) && de.as_ref().is_none_or(|v| r.codigos.iter().any(|c| v.contains(c))))
        .filter(|r| q.is_empty() || crate::texto::normalizar(&format!("{} {} {}", r.texto, r.nota, r.titulo)).contains(&q))
        .collect::<Vec<_>>();
    let mut minutos = tiempos::Minutos::default();
    v.into_iter()
        .map(|mut r| {
            r.cuando = if r.propio { minutos.de(con, r.doc_id, r.id)? } else { None };
            Ok(r)
        })
        .collect()
}

#[derive(Serialize)]
pub struct Tabla {
    pub codigos: Vec<Codigo>,
    pub documentos: Vec<(i64, String, String)>,
    /// (código, documento) → recortes
    pub casillas: Vec<(i64, i64, usize)>,
    /// (código, código) → recortes en los que coinciden
    pub juntos: Vec<(i64, i64, usize)>,
}

fn llano(t: &str) -> String {
    crate::texto::normalizar(t).chars().filter(|c| c.is_alphanumeric()).collect()
}

/// Tabla código × documento y códigos que coinciden: en el mismo recorte, en uno que está dentro de otro o, en una entrevista, en
/// dos que se pisan. En una entrevista se mira el sitio, porque las mismas palabras pueden estar dichas dos veces.
pub fn tabla(con: &Connection, ambito: &str) -> Res<Tabla> {
    let v = recortes(con, &Filtro { ambito: ambito.into(), ..Default::default() })?;
    let mut casillas: BTreeMap<(i64, i64), usize> = BTreeMap::new();
    let mut juntos: BTreeMap<(i64, i64), usize> = BTreeMap::new();
    let mut docs: Vec<(i64, String, String)> = vec![];
    let textos: Vec<String> = v.iter().map(|r| llano(&r.texto)).collect();
    let mut sitios: HashMap<i64, sitio::Tramo> = HashMap::new();
    for d in v.iter().filter(|r| r.propio).map(|r| r.doc_id).collect::<BTreeSet<_>>() {
        sitios.extend(sitio::de_documento(con, d, &sitio::Texto::de(con, d)?)?);
    }
    // el pequeño (`i`) cuenta los códigos del grande en el que cae; si son iguales, cuenta solo uno de los dos
    let cae = |i: usize, j: usize| match (sitios.get(&v[i].id), sitios.get(&v[j].id)) {
        (Some(x), Some(y)) => x.0.max(y.0) < x.1.min(y.1) && (y.1 - y.0, i) > (x.1 - x.0, j),
        _ => textos[j].contains(&textos[i]) && (textos[j].len() > textos[i].len() || j < i),
    };
    for (i, r) in v.iter().enumerate().filter(|(_, r)| !r.codigos.is_empty()) {
        if docs.last().is_none_or(|d| d.0 != r.doc_id) {
            docs.push((r.doc_id, r.titulo.clone(), if r.propio { r.titulo.clone() } else { cita_breve(&r.autores, r.anio, &r.titulo) }));
        }
        r.codigos.iter().for_each(|c| *casillas.entry((*c, r.doc_id)).or_default() += 1);
        let suyos: BTreeSet<i64> = r.codigos.iter().copied().collect();
        let mut todos = suyos.clone();
        for (j, o) in v.iter().enumerate().filter(|(j, o)| *j != i && o.doc_id == r.doc_id && !o.codigos.is_empty()) {
            if cae(i, j) {
                todos.extend(&o.codigos);
            }
        }
        for a in &todos {
            for b in todos.iter().filter(|b| *b > a && (suyos.contains(a) || suyos.contains(b))) {
                *juntos.entry((*a, *b)).or_default() += 1;
            }
        }
    }
    let mut juntos: Vec<(i64, i64, usize)> = juntos.into_iter().map(|((a, b), n)| (a, b, n)).collect();
    juntos.sort_by_key(|x| std::cmp::Reverse(x.2));
    Ok(Tabla { codigos: codigos(con)?, documentos: docs, casillas: casillas.into_iter().map(|((c, d), n)| (c, d, n)).collect(), juntos })
}

/// Nombre completo de cada código: «Padre › Hijo».
pub fn rutas(v: &[Codigo]) -> HashMap<i64, String> {
    let por: HashMap<i64, &Codigo> = v.iter().map(|c| (c.id, c)).collect();
    v.iter()
        .map(|c| {
            let (mut p, mut n) = (c.padre_id, c.nombre.clone());
            while let Some(x) = p.and_then(|p| por.get(&p)) {
                n = format!("{} › {n}", x.nombre);
                p = x.padre_id;
            }
            (c.id, n)
        })
        .collect()
}

pub fn a_csv(con: &Connection, f: &Filtro) -> Res<String> {
    let nombres = rutas(&codigos(con)?);
    let mut s = format!("\u{feff}{}\n", csv(&["codigos", "documento", "autores", "anio", "pagina", "empieza", "acaba", "texto", "nota"].map(String::from)));
    for r in recortes(con, f)? {
        let c: Vec<&str> = r.codigos.iter().filter_map(|c| nombres.get(c)).map(String::as_str).collect();
        let n = |x: Option<i64>| x.map(|x| x.to_string()).unwrap_or_default();
        let hora = |x: Option<i64>| x.map(|x| crate::entrevistas::subtitulos::escrito(x, '.')).unwrap_or_default();
        s.push_str(&csv(&[c.join("; "), r.titulo.clone(), r.autores.clone(), n(r.anio), n(r.pagina), hora(r.cuando.map(|c| c.0)), hora(r.cuando.map(|c| c.1)), r.texto.clone(), r.nota.clone()]));
        s.push('\n');
    }
    Ok(s)
}

pub fn tabla_csv(con: &Connection, ambito: &str) -> Res<String> {
    let t = tabla(con, ambito)?;
    let nombres = rutas(&t.codigos);
    let mut s = format!("\u{feff}{}\n", csv(&std::iter::once("codigo".to_string()).chain(t.documentos.iter().map(|d| d.2.clone())).collect::<Vec<_>>()));
    for c in &t.codigos {
        let n = |d: i64| t.casillas.iter().find(|x| x.0 == c.id && x.1 == d).map(|x| x.2).unwrap_or(0).to_string();
        s.push_str(&csv(&std::iter::once(nombres[&c.id].clone()).chain(t.documentos.iter().map(|d| n(d.0))).collect::<Vec<_>>()));
        s.push('\n');
    }
    Ok(s)
}

// ---------------------------------------------------------------- memos

#[derive(Serialize, Deserialize, Debug, Clone, Default)]
#[serde(default)]
pub struct Memo {
    pub id: i64,
    pub titulo: String,
    pub texto: String,
    pub doc_id: Option<i64>,
    pub codigo_id: Option<i64>,
    pub creado: i64,
    pub modificado: i64,
    pub documento: String,
    /// De un participante: su documento es una entrevista, o lo era antes de borrarla.
    #[serde(skip_deserializing)]
    pub propio: bool,
}

pub fn memos(con: &Connection) -> rusqlite::Result<Vec<Memo>> {
    con.prepare("SELECT m.id, m.titulo, m.texto, m.doc_id, m.codigo_id, m.creado, m.modificado, coalesce(d.titulo,''), m.propio FROM memos m LEFT JOIN documentos d ON d.id=m.doc_id ORDER BY m.modificado DESC, m.id DESC")?
        .query_map([], |r| Ok(Memo { id: r.get(0)?, titulo: r.get(1)?, texto: r.get(2)?, doc_id: r.get(3)?, codigo_id: r.get(4)?, creado: r.get(5)?, modificado: r.get(6)?, documento: r.get(7)?, propio: r.get(8)? }))?
        .collect()
}

pub fn guardar_memo(con: &Connection, id: Option<i64>, m: &Memo) -> Res<i64> {
    let titulo = m.titulo.trim();
    if titulo.is_empty() || m.texto.chars().count() > 100_000 {
        return Err(malo("El memo necesita un título, y como mucho 100 000 caracteres."));
    }
    // sobre una entrevista, es de los datos del estudio; y lo sigue siendo cuando la entrevista se borra o se le quita
    let propio: Option<bool> = m.doc_id.map(|d| con.query_row("SELECT propio FROM documentos WHERE id=?", [d], |r| r.get(0)).optional()).transpose()?.flatten();
    match id {
        None => {
            con.execute("INSERT INTO memos(titulo, texto, doc_id, codigo_id, creado, modificado, propio) VALUES (?,?,?,?,?,?,?)", params![titulo, m.texto.trim(), m.doc_id, m.codigo_id, ahora(), ahora(), propio.unwrap_or(false)])?;
            Ok(con.last_insert_rowid())
        }
        Some(i) => match con.execute("UPDATE memos SET titulo=?, texto=?, doc_id=?, codigo_id=?, modificado=?, propio=coalesce(?, propio) WHERE id=?", params![titulo, m.texto.trim(), m.doc_id, m.codigo_id, ahora(), propio, i])? {
            0 => Err(no_existe("No existe ese memo.")),
            _ => Ok(i),
        },
    }
}

#[cfg(test)]
mod pruebas;
