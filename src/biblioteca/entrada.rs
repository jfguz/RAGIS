//! Guardar referencias: de una en una o una lista larga, reconociendo las que ya están.
use super::*;
use std::collections::{HashMap, HashSet};

/// Lo que hay en la biblioteca, para reconocer las repetidas de una lista sin repasarla entera con cada una.
#[derive(Default)]
pub struct Lote {
    /// Por el título y el año: (documento, título, autores).
    titulos: HashMap<String, Vec<(i64, String, String)>>,
    /// Por el ISBN, el PMID, el número de arXiv o la dirección.
    otros: HashMap<String, (i64, String)>,
    claves: HashSet<String>,
}

impl Lote {
    pub fn leer(con: &Connection) -> Res<Lote> {
        let mut l = Lote::default();
        let mut st = con.prepare("SELECT id, titulo, anio, autores, otro_id, clase, clave, propio FROM documentos ORDER BY id")?;
        let mut filas = st.query([])?;
        while let Some(f) = filas.next()? {
            let (id, titulo, otro, clave): (i64, String, String, String) = (f.get(0)?, f.get(1)?, f.get(4)?, f.get(6)?);
            if !clave.is_empty() {
                l.claves.insert(clave);
            }
            // una entrevista que se llama igual que un artículo no es ese artículo
            if f.get(7)? {
                continue;
            }
            // un capítulo lleva el ISBN de su libro: ahí no dice que sea la misma obra
            if !otro.is_empty() && f.get::<_, String>(5)? != "chapter" {
                l.otros.entry(otro).or_insert((id, titulo.clone()));
            }
            l.titulos.entry(formatos::clave(&titulo, "", f.get(2)?)).or_default().push((id, titulo, f.get(3)?));
        }
        Ok(l)
    }

    /// La clave que ya traía la referencia (de un BibTeX o de Zotero), si es válida y está libre.
    fn clave_propia(&self, clave: &str) -> String {
        let k = clave.trim();
        let valida = !k.is_empty() && k.chars().count() <= 80 && k.chars().all(|c| c.is_alphanumeric() || "-_:.+".contains(c));
        if valida && !self.claves.contains(k) { k.to_string() } else { String::new() }
    }

    /// El identificador que no es un DOI, si es lo único que tiene.
    fn otro(r: &Referencia) -> String {
        if texto::limpiar_doi(&r.doi).is_empty() && !r.otro_id.is_empty() { crate::identificar::leer(&r.otro_id).unwrap_or_default() } else { String::new() }
    }

    /// La misma obra, si ya está: (documento, título).
    pub fn misma(&self, con: &Connection, r: &Referencia) -> Res<Option<(i64, String)>> {
        if let Some((id, _, t)) = por_doi(con, &texto::limpiar_doi(&r.doi))? {
            return Ok(Some((id, t)));
        }
        let otro = Self::otro(r);
        if let Some(x) = self.otros.get(&otro).filter(|_| !(r.tipo == "chapter" && otro.starts_with("isbn:"))) {
            return Ok(Some(x.clone()));
        }
        let mismos = self.titulos.get(&formatos::clave(r.titulo.trim(), "", r.anio)).into_iter().flatten();
        Ok(mismos.into_iter().find(|(_, _, autores)| !de_otros(autores, &r.autores)).map(|(id, t, _)| (*id, t.clone())))
    }

    /// Guarda una referencia (solo metadatos). Duplicados: mismo DOI u otro identificador, o mismo título y año.
    pub fn guardar(&mut self, con: &Connection, r: &Referencia, origen: &str) -> Res<Resultado> {
        let titulo = r.titulo.trim();
        if titulo.is_empty() {
            return Err(malo("La referencia no tiene título."));
        }
        if let Some((id, t)) = self.misma(con, r)? {
            // puede ganar aquí el año que le faltaba
            let v = self.titulos.entry(formatos::clave(&t, "", r.anio)).or_default();
            if !v.iter().any(|x| x.0 == id) {
                v.push((id, t.clone(), r.autores.clone()));
            }
            return completar_vacios(con, id, t, r);
        }
        let (doi, otro, clave) = (texto::limpiar_doi(&r.doi), Self::otro(r), formatos::clave(titulo, "", r.anio));
        let propia = self.clave_propia(&r.clave);
        con.execute(
            "INSERT INTO documentos(tipo, titulo, autores, anio, doi, revista, resumen, volumen, numero, paginas, clase, origen, clave, otro_id, creado, modificado, libro)
             VALUES ('referencia',?,?,?,?,?,?,?,?,?,?,?,?,?,?,?,?)",
            params![titulo, r.autores.trim(), r.anio, doi, r.revista.trim(), r.resumen.trim(), r.volumen.trim(), r.numero.trim(), r.paginas.trim(),
                    clase_valida(&r.tipo), origen, propia, otro, ahora(), ahora(), r.libro.a_texto()],
        )?;
        let id = con.last_insert_rowid();
        self.titulos.entry(clave).or_default().push((id, titulo.to_string(), r.autores.clone()));
        if !otro.is_empty() && r.tipo != "chapter" {
            self.otros.insert(otro, (id, titulo.to_string()));
        }
        self.claves.insert(propia);
        Ok(Resultado::Nuevo { id, titulo: titulo.to_string(), pasajes: 0 })
    }
}

/// Una sola. Para una lista, un `Lote` leído una vez.
pub fn guardar_referencia(con: &Connection, r: &Referencia, origen: &str) -> Res<Resultado> {
    Lote::leer(con)?.guardar(con, r, origen)
}
