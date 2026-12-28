//! Las colecciones de semillas están en la base; lo consultado, en `indice.sqlite`, porque se puede volver a pedir.
use super::Obra;
use crate::util::{ahora, Res};
use rusqlite::{params, Connection, OptionalExtension};
use std::collections::{BTreeSet, HashMap};

const TABLAS: &str = "
CREATE TABLE IF NOT EXISTS descubrir_colecciones(    -- unos artículos semilla con nombre
    id INTEGER PRIMARY KEY AUTOINCREMENT, nombre TEXT NOT NULL, creada INTEGER NOT NULL,
    consultada INTEGER,                              -- cuándo se preguntó por última vez a OpenAlex
    pendiente INTEGER NOT NULL DEFAULT 1,            -- 1: hay semillas por las que aún no se ha preguntado
    aviso TEXT NOT NULL DEFAULT '',                  -- lo que no se pudo consultar la última vez
    vigilancia_id INTEGER REFERENCES vigilancias(id) ON DELETE SET NULL);
CREATE TABLE IF NOT EXISTS descubrir_semillas(
    id INTEGER PRIMARY KEY AUTOINCREMENT, coleccion_id INTEGER NOT NULL REFERENCES descubrir_colecciones(id) ON DELETE CASCADE,
    clave TEXT NOT NULL,                             -- «doi:10…», «pmid:…», «W123» o «doc:12» si no tiene con qué preguntar
    doc_id INTEGER REFERENCES documentos(id) ON DELETE SET NULL,
    titulo TEXT NOT NULL DEFAULT '', autores TEXT NOT NULL DEFAULT '', anio INTEGER, doi TEXT NOT NULL DEFAULT '',
    obra TEXT NOT NULL DEFAULT '',                   -- su identificador en la red de citas, cuando se sabe
    estado TEXT NOT NULL DEFAULT '',                 -- '' (por preguntar) | ok | crossref | sin_id | no_esta | error
    creada INTEGER NOT NULL, UNIQUE(coleccion_id, clave));
CREATE TABLE IF NOT EXISTS descubrir_descartes(      -- no vuelven a salir en esa colección
    coleccion_id INTEGER NOT NULL REFERENCES descubrir_colecciones(id) ON DELETE CASCADE, obra TEXT NOT NULL,
    datos TEXT NOT NULL DEFAULT '{}', creado INTEGER NOT NULL, PRIMARY KEY(coleccion_id, obra));
CREATE TABLE IF NOT EXISTS ind.descubrir_obras(      -- cada obra consultada, con lo que cita
    id TEXT PRIMARY KEY, datos TEXT NOT NULL, refs TEXT NOT NULL, fecha INTEGER NOT NULL) WITHOUT ROWID;
CREATE TABLE IF NOT EXISTS ind.descubrir_listas(     -- cada pregunta contestada: qué obras son y cuántas hay en total
    clave TEXT PRIMARY KEY, total INTEGER NOT NULL, ids TEXT NOT NULL, cuentas TEXT NOT NULL DEFAULT '', fecha INTEGER NOT NULL) WITHOUT ROWID;
";

pub fn preparar(con: &Connection) -> rusqlite::Result<()> {
    con.execute_batch(TABLAS)
}

/// Lo que contestó OpenAlex a una pregunta.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Lista {
    pub total: i64,
    pub ids: Vec<String>,
    /// Cuántas veces sale cada obra, si se preguntó por eso.
    pub cuentas: Vec<(String, u32)>,
    pub fecha: i64,
}

fn partir(s: &str) -> Vec<String> {
    s.split(' ').filter(|x| !x.is_empty()).map(String::from).collect()
}

pub fn guardar_obras(con: &mut Connection, obras: &[Obra]) -> Res<()> {
    let tx = con.transaction()?;
    {
        let mut st = tx.prepare("INSERT OR REPLACE INTO ind.descubrir_obras(id, datos, refs, fecha) VALUES (?,?,?,?)")?;
        for o in obras.iter().filter(|o| !o.id.is_empty()) {
            st.execute(params![o.id, serde_json::to_string(o).unwrap_or_default(), o.refs.join(" "), ahora()])?;
        }
    }
    Ok(tx.commit()?)
}

pub fn leer_obras<'a>(con: &Connection, ids: impl IntoIterator<Item = &'a String>) -> Res<HashMap<String, Obra>> {
    let mut st = con.prepare_cached("SELECT datos, refs FROM ind.descubrir_obras WHERE id=?")?;
    let mut m = HashMap::new();
    for id in ids {
        if m.contains_key(id) {
            continue;
        }
        if let Some((d, r)) = st.query_row([id], |r| Ok((r.get::<_, String>(0)?, r.get::<_, String>(1)?))).optional()? {
            let mut o: Obra = serde_json::from_str(&d).unwrap_or_default();
            (o.id, o.refs) = (id.clone(), partir(&r));
            m.insert(id.clone(), o);
        }
    }
    Ok(m)
}

/// Las que aún no están guardadas, en el mismo orden.
pub fn sin_guardar(con: &Connection, ids: &[String]) -> Res<Vec<String>> {
    let mut st = con.prepare_cached("SELECT 1 FROM ind.descubrir_obras WHERE id=?")?;
    let mut v = vec![];
    for id in ids {
        if st.query_row([id], |_| Ok(())).optional()?.is_none() {
            v.push(id.clone());
        }
    }
    Ok(v)
}

pub fn guardar_lista(con: &Connection, clave: &str, l: &Lista) -> Res<()> {
    let cuentas = l.cuentas.iter().map(|(k, n)| format!("{k}:{n}")).collect::<Vec<_>>().join(" ");
    con.execute("INSERT OR REPLACE INTO ind.descubrir_listas(clave, total, ids, cuentas, fecha) VALUES (?,?,?,?,?)", params![clave, l.total, l.ids.join(" "), cuentas, ahora()])?;
    Ok(())
}

pub fn leer_lista(con: &Connection, clave: &str) -> Res<Option<Lista>> {
    let fila = con
        .prepare_cached("SELECT total, ids, cuentas, fecha FROM ind.descubrir_listas WHERE clave=?")?
        .query_row([clave], |r| Ok((r.get::<_, i64>(0)?, r.get::<_, String>(1)?, r.get::<_, String>(2)?, r.get::<_, i64>(3)?)))
        .optional()?;
    Ok(fila.map(|(total, ids, cuentas, fecha)| Lista { total, ids: partir(&ids), cuentas: partir(&cuentas).iter().filter_map(|x| x.rsplit_once(':').and_then(|(k, n)| Some((k.to_string(), n.parse().ok()?)))).collect(), fecha }))
}

/// Las preguntas propias de una colección (dependen de qué semillas tiene).
pub fn olvidar_lista(con: &Connection, coleccion: i64) -> Res<()> {
    con.execute("DELETE FROM ind.descubrir_listas WHERE clave GLOB ?", [format!("*:{coleccion}:*")])?;
    Ok(())
}

/// Las obras que ya se tienen, por DOI y, sin él, por título y año.
pub struct Biblioteca {
    doi: HashMap<String, i64>,
    titulo: HashMap<String, i64>,
}

impl Biblioteca {
    pub fn leer(con: &Connection) -> Res<Biblioteca> {
        let mut b = Biblioteca { doi: HashMap::new(), titulo: HashMap::new() };
        let mut st = con.prepare("SELECT id, lower(doi), titulo, anio FROM documentos WHERE propio=0")?;
        let filas = st.query_map([], |r| Ok((r.get::<_, i64>(0)?, r.get::<_, String>(1)?, r.get::<_, String>(2)?, r.get::<_, Option<i64>>(3)?)))?;
        for f in filas {
            let (id, doi, titulo, anio) = f?;
            if !doi.is_empty() {
                b.doi.insert(doi, id);
            }
            b.titulo.insert(por_titulo(&titulo, anio), id);
        }
        Ok(b)
    }
    pub fn tiene(&self, o: &Obra) -> Option<i64> {
        self.doi.get(&o.referencia.doi).or_else(|| self.titulo.get(&por_titulo(&o.referencia.titulo, o.referencia.anio))).copied()
    }
}

pub fn por_titulo(titulo: &str, anio: Option<i64>) -> String {
    crate::formatos::clave(titulo, "", anio)
}

/// Los identificadores de una lista de obras, sin repetir y en orden.
pub fn sin_repetir(v: impl IntoIterator<Item = String>) -> Vec<String> {
    let mut vistos = BTreeSet::new();
    v.into_iter().filter(|x| vistos.insert(x.clone())).collect()
}
