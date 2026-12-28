//! Las colecciones de semillas: crearlas, cambiarlas y leer sus sugerencias de lo que ya está guardado.
use super::puntuar::{ordenar, sin_repetidas, Semilla, Sugerencia};
use super::tablas::{guardar_obras, leer_lista, leer_obras, por_titulo, sin_repetir, Biblioteca, Lista};
use super::{Obra, MAX_SEMILLAS};
use crate::util::{ahora, malo, no_existe, Res};
use rusqlite::{params, Connection, OptionalExtension};
use serde_json::{json, Value};
use std::collections::{BTreeSet, HashMap, HashSet};

/// Lo que se enseña de una vez.
pub const MAX_SUGERENCIAS: usize = 400;

#[derive(Clone, Debug)]
pub struct Fila {
    pub id: i64,
    pub clave: String,
    pub doc_id: Option<i64>,
    pub titulo: String,
    pub autores: String,
    pub anio: Option<i64>,
    pub doi: String,
    pub obra: String,
    pub estado: String,
}

fn nombre_valido(n: &str) -> Res<&str> {
    let n = n.trim();
    if n.is_empty() || n.chars().count() > 200 { Err(malo("Ponle un nombre (200 caracteres como mucho).")) } else { Ok(n) }
}

pub fn listar(con: &Connection) -> Res<Vec<Value>> {
    let mut st = con.prepare(
        "SELECT c.id, c.nombre, c.creada, c.consultada, c.pendiente, (SELECT count(*) FROM descubrir_semillas s WHERE s.coleccion_id=c.id), c.vigilancia_id,
                (SELECT count(*) FROM vigiladas v WHERE v.vigilancia_id=c.vigilancia_id AND v.estado='nueva') FROM descubrir_colecciones c ORDER BY c.nombre COLLATE ES, c.id",
    )?;
    let v = st
        .query_map([], |r| {
            Ok(json!({"id": r.get::<_, i64>(0)?, "nombre": r.get::<_, String>(1)?, "creada": r.get::<_, i64>(2)?, "consultada": r.get::<_, Option<i64>>(3)?, "pendiente": r.get::<_, i64>(4)? != 0,
                      "semillas": r.get::<_, i64>(5)?, "vigilancia": r.get::<_, Option<i64>>(6)?, "nuevas": r.get::<_, i64>(7)?}))
        })?
        .collect::<Result<_, _>>()?;
    Ok(v)
}

pub fn crear(con: &Connection, nombre: &str) -> Res<i64> {
    con.execute("INSERT INTO descubrir_colecciones(nombre, creada) VALUES (?,?)", params![nombre_valido(nombre)?, ahora()])?;
    Ok(con.last_insert_rowid())
}

fn existe(n: usize) -> Res<()> {
    if n == 0 { Err(no_existe("Esa colección ya no existe.")) } else { Ok(()) }
}

pub fn renombrar(con: &Connection, id: i64, nombre: &str) -> Res<()> {
    let nombre = nombre_valido(nombre)?;
    existe(con.execute("UPDATE descubrir_colecciones SET nombre=? WHERE id=?", params![nombre, id])?)?;
    con.execute("UPDATE vigilancias SET nombre=? WHERE id=(SELECT vigilancia_id FROM descubrir_colecciones WHERE id=?)", params![nombre, id])?;
    Ok(())
}

pub fn borrar(con: &Connection, id: i64) -> Res<()> {
    con.execute("DELETE FROM vigilancias WHERE id=(SELECT vigilancia_id FROM descubrir_colecciones WHERE id=?)", [id])?;
    super::tablas::olvidar_lista(con, id)?;
    existe(con.execute("DELETE FROM descubrir_colecciones WHERE id=?", [id])?)
}

pub fn semillas(con: &Connection, id: i64) -> Res<Vec<Fila>> {
    Ok(con
        .prepare("SELECT id, clave, doc_id, titulo, autores, anio, doi, obra, estado FROM descubrir_semillas WHERE coleccion_id=? ORDER BY id")?
        .query_map([id], |r| Ok(Fila { id: r.get(0)?, clave: r.get(1)?, doc_id: r.get(2)?, titulo: r.get(3)?, autores: r.get(4)?, anio: r.get(5)?, doi: r.get(6)?, obra: r.get(7)?, estado: r.get(8)? }))?
        .collect::<Result<_, _>>()?)
}

/// De dónde sale una semilla nueva.
#[derive(Default, serde::Deserialize)]
#[serde(default)]
pub struct Nuevas {
    /// Documentos de la biblioteca.
    pub documentos: Vec<i64>,
    /// Texto con uno o varios DOI.
    pub dois: String,
    /// Sugerencias de la propia colección, para seguir desde ellas.
    pub obras: Vec<String>,
}

/// Con qué se pregunta por un documento: su DOI, su PMID o su número de arXiv.
fn clave_de(id: i64, doi: &str, otro: &str) -> String {
    let doi = crate::texto::limpiar_doi(doi);
    match otro.split_once(':') {
        _ if !doi.is_empty() => format!("doi:{doi}"),
        Some(("pmid", n)) => format!("pmid:{n}"),
        Some(("arxiv", n)) => format!("doi:10.48550/arxiv.{}", n.to_lowercase()),
        _ => format!("doc:{id}"),
    }
}

/// Añade semillas. Devuelve cuántas son nuevas.
pub fn sembrar(con: &Connection, id: i64, n: &Nuevas) -> Res<usize> {
    existe(con.query_row("SELECT count(*) FROM descubrir_colecciones WHERE id=?", [id], |r| r.get(0))?)?;
    let mut filas: Vec<Fila> = vec![];
    let vacia = |clave: String, doi: &str| Fila { id: 0, clave, doc_id: None, titulo: String::new(), autores: String::new(), anio: None, doi: doi.into(), obra: String::new(), estado: String::new() };
    let mut st = con.prepare("SELECT id, titulo, autores, anio, lower(doi), otro_id FROM documentos WHERE id=? AND propio=0")?;
    for d in &n.documentos {
        let f = st.query_row([d], |r| {
            let (doc, doi, otro) = (r.get::<_, i64>(0)?, r.get::<_, String>(4)?, r.get::<_, String>(5)?);
            Ok(Fila { doc_id: Some(doc), titulo: r.get(1)?, autores: r.get(2)?, anio: r.get(3)?, ..vacia(clave_de(doc, &doi, &otro), &doi) })
        });
        filas.extend(f.optional()?);
    }
    let dois = crate::literatura::verificar::extraer_dois(&n.dois);
    if !n.dois.trim().is_empty() && dois.is_empty() {
        return Err(malo("Ahí no hay ningún DOI: empiezan por «10.»."));
    }
    let mut por_doi = con.prepare("SELECT id, titulo, autores, anio FROM documentos WHERE lower(doi)=? AND propio=0")?;
    for doi in dois {
        let f = vacia(format!("doi:{doi}"), &doi);
        let suyo = por_doi.query_row([&doi], |r| Ok(Fila { doc_id: r.get(0)?, titulo: r.get(1)?, autores: r.get(2)?, anio: r.get(3)?, ..f.clone() })).optional()?;
        filas.push(suyo.unwrap_or(f));
    }
    for (x, o) in leer_obras(con, &n.obras)? {
        let r = &o.referencia;
        filas.push(Fila { titulo: r.titulo.clone(), autores: r.autores.clone(), anio: r.anio, ..vacia(if r.doi.is_empty() { x } else { format!("doi:{}", r.doi) }, &r.doi) });
    }
    let habia: usize = con.query_row("SELECT count(*) FROM descubrir_semillas WHERE coleccion_id=?", [id], |r| r.get(0))?;
    if habia + filas.len() > MAX_SEMILLAS {
        return Err(malo(format!("Una colección puede tener {MAX_SEMILLAS} semillas como mucho. Elige las que mejor representan tu tema.")));
    }
    let mut nuevas = 0;
    for f in filas {
        let estado = if f.clave.starts_with("doc:") { "sin_id" } else { "" };
        nuevas += con.execute("INSERT OR IGNORE INTO descubrir_semillas(coleccion_id, clave, doc_id, titulo, autores, anio, doi, estado, creada) VALUES (?,?,?,?,?,?,?,?,?)", params![id, f.clave, f.doc_id, f.titulo, f.autores, f.anio, f.doi, estado, ahora()])?;
    }
    if nuevas > 0 {
        con.execute("UPDATE descubrir_colecciones SET pendiente=1 WHERE id=?", [id])?;
    }
    Ok(nuevas)
}

pub fn quitar_semilla(con: &Connection, id: i64, semilla: i64) -> Res<()> {
    if con.execute("DELETE FROM descubrir_semillas WHERE id=? AND coleccion_id=?", [semilla, id])? == 0 {
        return Err(no_existe("Esa semilla ya no está en la colección."));
    }
    Ok(())
}

/// No vuelve a salir en esta colección, ni sirve de puente para relacionar otras dos.
pub fn descartar(con: &Connection, id: i64, o: &Obra) -> Res<()> {
    existe(con.query_row("SELECT count(*) FROM descubrir_colecciones WHERE id=?", [id], |r| r.get(0))?)?;
    con.execute("INSERT OR REPLACE INTO descubrir_descartes(coleccion_id, obra, datos, creado) VALUES (?,?,?,?)", params![id, o.id, serde_json::to_string(o).unwrap_or_default(), ahora()])?;
    Ok(())
}

pub fn recuperar(con: &Connection, id: i64, obra: &str) -> Res<()> {
    if con.execute("DELETE FROM descubrir_descartes WHERE coleccion_id=? AND obra=?", params![id, obra])? == 0 {
        return Err(no_existe("Esa obra no está entre las descartadas."));
    }
    Ok(())
}

pub fn descartadas(con: &Connection, id: i64) -> Res<Vec<(String, Obra)>> {
    Ok(con
        .prepare("SELECT obra, datos FROM descubrir_descartes WHERE coleccion_id=? ORDER BY creado DESC, obra")?
        .query_map([id], |r| Ok((r.get::<_, String>(0)?, r.get::<_, String>(1)?)))?
        .map(|x| x.map(|(id, d)| (id.clone(), Obra { id, ..serde_json::from_str(&d).unwrap_or_default() })))
        .collect::<Result<_, _>>()?)
}

pub fn clave_puente(id: i64, obra: &str) -> String {
    format!("puente:{id}:{obra}")
}
pub fn clave_comparten(id: i64, n: usize) -> String {
    format!("comparten:{id}:{n}")
}

/// Lo guardado de una colección, listo para ordenar.
pub struct Red {
    pub filas: Vec<Fila>,
    pub semillas: Vec<Semilla>,
    pub obras: HashMap<String, Obra>,
    pub fuera: HashSet<String>,
}

pub fn red(con: &Connection, id: i64) -> Res<Red> {
    let filas = semillas(con, id)?;
    let fuera: HashSet<String> = descartadas(con, id)?.into_iter().map(|x| x.0).collect();
    let suyas = leer_obras(con, filas.iter().map(|f| &f.obra))?;
    let mut ids: BTreeSet<String> = fuera.iter().cloned().collect();
    let mut v: Vec<Semilla> = vec![];
    for f in &filas {
        let Some(o) = suyas.get(&f.obra).filter(|_| !v.iter().any(|s| s.id == f.obra)) else { continue };
        let citan = leer_lista(con, &format!("citan:{}", o.id))?.unwrap_or_default();
        let junto = leer_lista(con, &format!("junto:{}", o.id))?;
        let puente = leer_lista(con, &clave_puente(id, &o.id))?.unwrap_or_default();
        ids.extend(citan.ids.iter().chain(&puente.ids).chain(&o.refs).cloned());
        ids.extend(junto.iter().flat_map(|l: &Lista| l.cuentas.iter().map(|c| c.0.clone())));
        v.push(Semilla { id: o.id.clone(), refs: o.refs.iter().filter(|r| **r != o.id).cloned().collect(), citan, junto });
    }
    for n in 0..2 {
        ids.extend(leer_lista(con, &clave_comparten(id, n))?.unwrap_or_default().ids);
    }
    let mut obras = leer_obras(con, &ids)?;
    // lo que se cita junto a una semilla está en las referencias de quienes la citan
    let vecinas: BTreeSet<String> = obras.values().filter(|o| o.refs.iter().any(|r| suyas.contains_key(r))).flat_map(|o| &o.refs).filter(|r| !obras.contains_key(*r)).cloned().collect();
    obras.extend(leer_obras(con, &vecinas)?);
    obras.extend(suyas);
    let mut filas = filas;
    unir_nombres(&mut filas, &mut v, &mut obras);
    Ok(Red { filas, semillas: v, obras, fuera })
}

/// La misma obra puede estar con su DOI (de Crossref) y con su identificador de OpenAlex: se queda el segundo en todas partes.
fn unir_nombres(filas: &mut [Fila], semillas: &mut [Semilla], obras: &mut HashMap<String, Obra>) {
    let bueno: HashMap<String, String> = obras.values().filter(|o| o.id.starts_with('W') && !o.referencia.doi.is_empty()).map(|o| (format!("doi:{}", o.referencia.doi), o.id.clone())).collect();
    let cambia = |x: &String| bueno.get(x).unwrap_or(x).clone();
    if !obras.keys().any(|k| bueno.contains_key(k)) && !semillas.iter().any(|s| s.refs.iter().any(|r| bueno.contains_key(r))) {
        return;
    }
    obras.retain(|k, _| !bueno.contains_key(k));
    obras.values_mut().filter(|o| o.refs.iter().any(|r| r.starts_with("doi:"))).for_each(|o| o.refs = sin_repetir(o.refs.iter().map(cambia)));
    filas.iter_mut().for_each(|f| f.obra = cambia(&f.obra));
    for s in semillas {
        s.id = cambia(&s.id);
        s.refs = s.refs.iter().map(cambia).collect();
    }
}

impl Red {
    /// Las sugerencias que se pueden enseñar: con sus datos y sin repetir.
    pub fn sugerencias(&self) -> Vec<Sugerencia> {
        let ya: Vec<(String, String)> = self
            .filas
            .iter()
            .map(|f| (f.doi.clone(), por_titulo(&f.titulo, f.anio)))
            .chain(self.semillas.iter().filter_map(|s| self.obras.get(&s.id)).chain(self.fuera.iter().filter_map(|x| self.obras.get(x))).map(|o| (o.referencia.doi.clone(), por_titulo(&o.referencia.titulo, o.referencia.anio))))
            .collect();
        let v = ordenar(&self.semillas, &self.obras, &self.fuera).into_iter().filter(|s| self.obras.get(&s.id).is_some_and(mostrable)).collect();
        let mut v = sin_repetidas(v, &self.obras, &ya);
        v.truncate(MAX_SUGERENCIAS);
        v
    }
}

/// Las copias de una revisión por pares, las portadas y los avisos no son lecturas.
fn mostrable(o: &Obra) -> bool {
    !matches!(o.clase.as_str(), "peer-review" | "paratext" | "erratum" | "retraction" | "supplementary-materials" | "libguides")
}

fn motivos(s: &Sugerencia) -> Value {
    let m = &s.motivos;
    let pares = |v: &[(usize, u32)]| v.iter().map(|(i, n)| json!([i, n])).collect::<Vec<_>>();
    json!({"la_citan": m.la_citan, "cita_a": m.cita_a, "junto_a": pares(&m.junto_a), "comparte_con": pares(&m.comparte_con), "compartidas": m.compartidas})
}

pub fn a_json(o: &Obra, b: &Biblioteca) -> Value {
    let mut v = serde_json::to_value(o).unwrap_or_default();
    v["obra"] = json!(o.id);
    v["en_biblioteca"] = json!(b.tiene(o));
    v
}

/// Todo lo que enseña la vista: la colección, sus semillas, las sugerencias con sus motivos y cuántas hay descartadas.
pub fn ver(con: &Connection, id: i64) -> Res<Value> {
    let (nombre, consultada, pendiente, aviso, vigilancia) = con
        .query_row("SELECT nombre, consultada, pendiente, aviso, vigilancia_id FROM descubrir_colecciones WHERE id=?", [id], |r| Ok((r.get::<_, String>(0)?, r.get::<_, Option<i64>>(1)?, r.get::<_, i64>(2)?, r.get::<_, String>(3)?, r.get::<_, Option<i64>>(4)?)))
        .optional()?
        .ok_or_else(|| no_existe("Esa colección ya no existe."))?;
    let (red, b) = (red(con, id)?, Biblioteca::leer(con)?);
    let puesto: HashMap<&str, usize> = red.semillas.iter().enumerate().map(|(i, s)| (s.id.as_str(), i)).collect();
    let filas: Vec<Value> = red
        .filas
        .iter()
        .map(|f| {
            let o = red.obras.get(&f.obra);
            let s = puesto.get(f.obra.as_str()).map(|i| &red.semillas[*i]);
            // está en OpenAlex, pero sin una sola cita en ninguna dirección
            let estado = if f.estado == "ok" && s.is_some_and(|s| s.refs.is_empty() && s.citan.total == 0) { "sin_citas" } else { &f.estado };
            json!({"id": f.id, "titulo": if f.titulo.is_empty() { &f.doi } else { &f.titulo }, "autores": f.autores, "anio": f.anio, "doi": f.doi, "documento": f.doc_id.or_else(|| o.and_then(|o| b.tiene(o))), "obra": f.obra, "estado": estado,
                   "puesto": puesto.get(f.obra.as_str()), "referencias": s.map(|s| s.refs.len()), "citada": s.map(|s| s.citan.total), "retractado": o.is_some_and(|o| o.retractado)})
        })
        .collect();
    let obras: Vec<Value> = red
        .sugerencias()
        .iter()
        .map(|s| {
            let mut v = a_json(&red.obras[&s.id], &b);
            v["motivos"] = motivos(s);
            v
        })
        .collect();
    Ok(json!({"id": id, "nombre": nombre, "consultada": consultada, "pendiente": pendiente != 0, "aviso": aviso, "vigilancia": vigilancia, "semillas": filas, "obras": obras, "descartadas": red.fuera.len()}))
}

/// Los datos de una semilla cuando ya se sabe cuál es. Si resulta ser otra que ya estaba, sobra.
pub fn anotar_semilla(con: &mut Connection, id: i64, f: &Fila, o: Option<&Obra>, estado: &str) -> Res<()> {
    let Some(o) = o else {
        con.execute("UPDATE descubrir_semillas SET estado=? WHERE id=?", params![estado, f.id])?;
        return Ok(());
    };
    guardar_obras(con, std::slice::from_ref(o))?;
    if con.query_row("SELECT count(*) FROM descubrir_semillas WHERE coleccion_id=? AND obra=? AND id<>?", params![id, o.id, f.id], |r| r.get::<_, i64>(0))? > 0 {
        con.execute("DELETE FROM descubrir_semillas WHERE id=?", [f.id])?;
        return Ok(());
    }
    let r = &o.referencia;
    con.execute(
        "UPDATE descubrir_semillas SET obra=?1, estado=?2, titulo=CASE WHEN titulo='' THEN ?3 ELSE titulo END, autores=CASE WHEN autores='' THEN ?4 ELSE autores END, anio=coalesce(anio, ?5), doi=CASE WHEN doi='' THEN ?6 ELSE doi END WHERE id=?7",
        params![o.id, estado, r.titulo, r.autores, r.anio, r.doi, f.id],
    )?;
    Ok(())
}
