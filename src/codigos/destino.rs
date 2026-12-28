//! Qué se hace con cada texto de un proyecto que se trae: una entrevista nueva, un artículo, juntar lo codificado con lo que ya está
//! aquí, o nada. RAGIS propone y la persona lo cambia.
use super::sitio::{self, Texto, Tramo};
use crate::importar::titulo_en_texto;
use crate::util::{sha256, Res};
use crate::{biblioteca, texto};
use rusqlite::{params, Connection, OptionalExtension};
use serde::Serialize;
use std::collections::{BTreeMap, HashMap};

pub const ENTREVISTA: &str = "entrevista";
pub const ARTICULO: &str = "articulo";
pub const UNIR: &str = "unir";
pub const NO: &str = "no";

/// Lo que RAGIS escribe en un artículo al exportarlo, y lo que lo reconoce al volver: «RAGIS: artículo · autores · año · DOI».
pub const MARCA: &str = "RAGIS: artículo";

/// Un texto del proyecto y qué pasa con él.
#[derive(Serialize, Default, Debug, PartialEq)]
pub struct Fuente {
    pub nombre: String,
    pub como: &'static str,
    pub puede: Vec<&'static str>,
    /// El documento de aquí con el que se junta, y si es un artículo.
    pub con: String,
    pub de_articulo: bool,
    /// igual | cambiado | articulo | parece | ciegas; vacío: es nuevo
    pub porque: &'static str,
    pub trozos: usize,
    #[serde(skip)]
    pub doc: Option<i64>,
}

/// Lo que hay aquí con lo que se compara cada texto.
pub struct Aqui {
    /// La huella de las letras de cada entrevista, sin espacios → cuál es.
    propios: HashMap<String, i64>,
    titulos: Vec<(i64, String, bool)>,
}

pub fn junto(t: &str) -> String {
    t.chars().filter(|c| !c.is_whitespace()).collect()
}

fn huella(t: &str) -> String {
    sha256(junto(t).as_bytes())
}

fn igual(a: &str, b: &str) -> bool {
    let l = |t: &str| texto::normalizar(t).split_whitespace().collect::<Vec<_>>().join(" ");
    l(a) == l(b)
}

impl Aqui {
    pub fn leer(con: &Connection) -> Res<Aqui> {
        let titulos: Vec<(i64, String, bool)> = con.prepare("SELECT id, titulo, propio FROM documentos ORDER BY id")?.query_map([], |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?)))?.collect::<Result<_, _>>()?;
        let mut a = Aqui { propios: HashMap::new(), titulos: vec![] };
        for (id, titulo, propio) in titulos {
            a.anotar(con, id, titulo, propio)?;
        }
        Ok(a)
    }

    pub fn anotar(&mut self, con: &Connection, id: i64, titulo: String, propio: bool) -> Res<()> {
        if propio {
            self.propios.entry(huella(&Texto::de(con, id)?.letras.iter().collect::<String>())).or_insert(id);
        }
        self.titulos.push((id, titulo, propio));
        Ok(())
    }

    /// El artículo de la biblioteca que es ese texto: por su DOI, o porque su título entero está al principio.
    fn articulo(&self, con: &Connection, nombre: &str, nota: &str, contenido: &str, de_aqui: bool) -> Res<Option<i64>> {
        let inicio: String = contenido.chars().take(4000).collect();
        if let Some(doi) = texto::buscar_doi(nota).or_else(|| texto::buscar_doi(&inicio)) {
            let suyo = con.query_row("SELECT id FROM documentos WHERE propio=0 AND lower(doi)=? AND doi<>''", [doi.to_lowercase()], |r| r.get(0)).optional()?;
            if suyo.is_some() {
                return Ok(suyo);
            }
        }
        // que otro programa le llame igual no basta: también una entrevista puede llamarse «Diario»
        let largo = |t: &str| t.split_whitespace().count() >= 6;
        Ok(self.titulos.iter().filter(|t| !t.2).find(|(_, t, _)| (igual(t, nombre) && (de_aqui || largo(t))) || (largo(t) && titulo_en_texto(t, &inicio) >= 0.9)).map(|t| t.0))
    }

    /// Dónde va ese texto si nadie dice otra cosa, y qué se puede elegir.
    pub fn propone(&self, con: &Connection, nombre: &str, nota: &str, contenido: &str, de_aqui: bool) -> Res<Fuente> {
        let titulo = |id: i64| self.titulos.iter().find(|t| t.0 == id).map(|t| t.1.clone()).unwrap_or_default();
        let f = Fuente { nombre: nombre.trim().into(), ..Default::default() };
        let unir = |id: i64, porque, puede: &[&'static str]| Fuente { como: UNIR, puede: puede.into(), con: titulo(id), porque, doc: Some(id), ..Default::default() };
        let archivo = [contenido.to_string(), contenido.replace("\r\n", "\n")].map(|t| sha256(t.as_bytes()));
        let mismo: Option<i64> = con.query_row("SELECT id FROM documentos WHERE propio=0 AND hash IN (?,?)", params![archivo[0], archivo[1]], |r| r.get(0)).optional()?;
        let mut f = if let Some(id) = self.propios.get(&huella(contenido)) {
            Fuente { nombre: f.nombre, ..unir(*id, "igual", &[UNIR, NO]) }
        } else if let Some(id) = mismo {
            Fuente { nombre: f.nombre, de_articulo: true, ..unir(id, "igual", &[UNIR, NO]) }
        } else if let Some(id) = self.titulos.iter().filter(|t| t.2 && igual(&t.1, nombre)).map(|t| t.0).find(|id| Texto::de(con, *id).is_ok_and(|t| super::corregir::parecidos(contenido, &t.letras.iter().collect::<String>()))) {
            // la misma, con erratas corregidas o sin los nombres: entra con las palabras de la de aquí
            Fuente { nombre: f.nombre, ..unir(id, "cambiado", &[UNIR, ENTREVISTA, NO]) }
        } else if let Some(id) = self.articulo(con, nombre, nota, contenido, de_aqui)? {
            Fuente { nombre: f.nombre, de_articulo: true, ..unir(id, "articulo", &[UNIR, ARTICULO, ENTREVISTA, NO]) }
        } else {
            let parece = nota.starts_with(MARCA) || parece_articulo(contenido);
            Fuente { como: if parece { ARTICULO } else { ENTREVISTA }, puede: vec![ENTREVISTA, ARTICULO, NO], porque: if parece { "parece" } else { "" }, ..f }
        };
        // con otra persona codificándola a ciegas, lo que entrara contaría como de la primera
        if let Some(id) = f.doc.filter(|_| !f.de_articulo) {
            if con.prepare_cached("SELECT 1 FROM cod_segundas WHERE doc_id=? AND comparada IS NULL AND apartada=''")?.exists([id])? {
                f = Fuente { como: NO, puede: vec![NO], porque: "ciegas", ..f };
            }
        }
        Ok(f)
    }
}

/// Dos de estas tres: un DOI al principio, un resumen y una lista de referencias. Donde hablan dos personas, nunca.
fn parece_articulo(t: &str) -> bool {
    let letras: Vec<char> = t.chars().collect();
    if super::segunda::voces(&letras).iter().filter(|v| v.1 > 2).count() > 1 {
        return false;
    }
    let inicio: String = letras.iter().take(6000).collect();
    let final_: String = letras[letras.len() * 2 / 5..].iter().collect();
    let abre = |t: &str, con: &[&str]| t.lines().any(|l| {
        let l = texto::normalizar(l);
        let l = l.trim_start_matches(|c: char| !c.is_alphabetic());
        con.iter().any(|x| l.strip_prefix(x).is_some_and(|r| !r.starts_with(char::is_alphanumeric)))
    });
    let mira = [texto::buscar_doi(&inicio).is_some(), abre(&inicio, &["abstract", "resumen", "summary", "resumo"]), abre(&final_, &["references", "referencias", "bibliografia", "bibliography", "referencias bibliograficas", "literature cited"])];
    mira.iter().filter(|x| **x).count() > 1
}

/// Lo que la nota de RAGIS dice delante y aquí sobra: «p. 12» (que es la página del recorte) o «min 12:34».
pub fn sin_lugar(nota: &str) -> (Option<i64>, &str) {
    static LUGAR: std::sync::LazyLock<regex::Regex> = std::sync::LazyLock::new(|| regex::Regex::new(r"^(?:p\. (\d{1,5})|min [\d:]+)(?:\. |$)").unwrap());
    LUGAR.captures(nota).map_or((None, nota), |c| (c.get(1).and_then(|p| p.as_str().parse().ok()), &nota[c[0].len()..]))
}

/// Un trozo codificado, ya con los códigos de aquí.
pub struct Trozo {
    pub sitio: Option<Tramo>,
    pub texto: String,
    pub pagina: Option<i64>,
    /// Código → quién lo puso.
    pub codigos: BTreeMap<i64, String>,
    pub notas: Vec<String>,
}

/// Junta esos trozos con los recortes que ya tiene el documento: en el mismo sitio, sus códigos y sus notas se suman; en otro, es un
/// recorte nuevo. No quita ni cambia nada, y otra vez lo mismo no añade nada. Devuelve cuántos son nuevos y cuántos ganan algo.
pub fn juntar(con: &Connection, doc: i64, propio: bool, trozos: Vec<Trozo>) -> Res<(usize, usize)> {
    let texto = Texto::de(con, doc)?;
    let mut en: HashMap<Tramo, i64> = HashMap::new();
    let mut sitios: Vec<(i64, Tramo)> = sitio::de_documento(con, doc, &texto)?.into_iter().collect();
    sitios.sort_unstable();
    sitios.into_iter().for_each(|(id, s)| _ = en.entry(s).or_insert(id));
    // un recorte de un artículo puede no estar en el texto que se leyó: se reconoce por lo que dice
    let mut dicho: HashMap<String, i64> = con.prepare("SELECT id, texto FROM recortes WHERE doc_id=? ORDER BY id DESC")?.query_map([doc], |r| Ok((junto(&r.get::<_, String>(1)?), r.get(0)?)))?.collect::<Result<_, _>>()?;
    let pasajes = if propio { vec![] } else { biblioteca::pasajes_de(con, doc)? };
    let (mut nuevos, mut sumados) = (0, 0);
    for t in trozos {
        let sitio = t.sitio.or_else(|| texto.buscar(&t.texto));
        let dice = sitio.map_or_else(|| t.texto.trim().to_string(), |s| texto.trozo(s));
        let ya = sitio.map_or_else(|| dicho.get(&junto(&dice)), |s| en.get(&s)).copied();
        let recorte = match ya {
            Some(r) => r,
            None => {
                let pagina = t.pagina.or_else(|| pasajes.iter().find_map(|p| p.texto.contains(&dice).then(|| p.pagina_de(&dice)).flatten()));
                let (a, b) = sitio.filter(|_| propio).unzip();
                con.execute("INSERT INTO recortes(doc_id, pagina, texto, nota, creado, desde, hasta) VALUES (?,?,?,'',?,?,?)", params![doc, pagina, dice, crate::util::ahora(), a, b])?;
                let r = con.last_insert_rowid();
                sitio.map_or_else(|| dicho.insert(junto(&dice), r), |s| en.insert(s, r));
                r
            }
        };
        let mut gana = false;
        for (c, quien) in &t.codigos {
            gana |= con.execute("INSERT OR IGNORE INTO recorte_codigos(recorte_id, codigo_id, quien) VALUES (?,?,?)", params![recorte, c, quien])? > 0;
        }
        let mut nota: String = con.query_row("SELECT nota FROM recortes WHERE id=?", [recorte], |r| r.get(0))?;
        let antes = nota.len();
        for n in t.notas.iter().map(|n| n.trim()).filter(|n| !n.is_empty()) {
            if !format!("\n{nota}\n").contains(&format!("\n{n}\n")) {
                nota = if nota.is_empty() { n.into() } else { format!("{nota}\n{n}") };
            }
        }
        if nota.len() > antes {
            con.execute("UPDATE recortes SET nota=? WHERE id=?", params![nota, recorte])?;
            gana = true;
        }
        nuevos += ya.is_none() as usize;
        sumados += (ya.is_some() && gana) as usize;
    }
    Ok((nuevos, sumados))
}

#[cfg(test)]
#[path = "destino_pruebas.rs"]
mod pruebas;
