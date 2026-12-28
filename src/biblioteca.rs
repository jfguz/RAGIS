//! Biblioteca: documentos con texto (troceados en pasajes) y referencias (solo metadatos).
use crate::extraer::Leido;
use crate::formatos::{self, Libro, Referencia};
use crate::texto;
use crate::util::{ahora, malo, no_existe, sha256, Res};
use rusqlite::{params, Connection, OptionalExtension, Row};
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};

mod cambios;
mod claves;
pub mod apuntes;
mod entrada;
pub mod varios;
pub use cambios::*;
pub use claves::*;
pub use entrada::*;

fn solo_el_nombre<S: serde::Serializer>(ruta: &str, s: S) -> Result<S::Ok, S::Error> {
    s.serialize_str(&std::path::Path::new(ruta).file_name().unwrap_or_default().to_string_lossy())
}

#[derive(Serialize, Debug, Clone, Default)]
pub struct Documento {
    pub id: i64,
    pub tipo: String,
    pub titulo: String,
    pub autores: String,
    pub anio: Option<i64>,
    pub doi: String,
    pub revista: String,
    pub resumen: String,
    pub volumen: String,
    pub numero: String,
    pub paginas: String,
    pub clase: String,
    pub etiquetas: String,
    pub notas: String,
    pub favorito: bool,
    /// Dónde está el original. Fuera del programa solo sale su nombre: la ruta dice la cuenta del equipo o la carpeta del servidor.
    #[serde(serialize_with = "solo_el_nombre")]
    pub archivo: String,
    pub origen: String,
    pub caracteres: i64,
    pub creado: i64,
    pub modificado: i64,
    pub pasajes: i64,
    pub con_vector: i64,
    /// verificado | discrepante | no_existe | sin_metadatos | '': del DOI o, si no hay, de `otro_id`.
    pub doi_estado: String,
    pub doi_comprobado: Option<i64>,
    pub retractado: bool,
    pub avisos: String,
    /// completo | revisar | pendiente | propio | ''
    pub meta_estado: String,
    /// por_leer | leyendo | leido | citado | ''
    pub lectura: String,
    /// Datos de la persona (entrevistas, diarios de campo): no se mezclan con la literatura.
    pub propio: bool,
    /// Clave de cita: se pone una vez y no cambia, aunque se corrija el autor o el año.
    pub clave: String,
    /// Con qué se reconoce si no tiene DOI: «isbn:978…», «pmid:…», «url:https://…».
    pub otro_id: String,
    #[serde(flatten)]
    pub libro: Libro,
}

impl Documento {
    /// Los autores o, en un libro que solo los tiene, los editores.
    pub fn firma(&self) -> &str {
        formatos::firma(&self.autores, &self.clase, &self.libro)
    }
}

const COLUMNAS: &str = "d.id, d.tipo, d.titulo, d.autores, d.anio, d.doi, d.revista, d.resumen, d.etiquetas, d.notas, d.favorito,
    original(d.archivo), d.origen, d.caracteres, d.creado, d.modificado,
    (SELECT count(*) FROM pasajes p WHERE p.doc_id=d.id),
    (SELECT count(*) FROM pasajes p JOIN vectores v ON v.pasaje_id=p.id WHERE p.doc_id=d.id),
    d.volumen, d.numero, d.paginas, d.clase, d.doi_estado, d.doi_comprobado, d.retractado, d.avisos, d.meta_estado, d.lectura, d.propio, d.clave, d.otro_id, d.libro";

fn fila(r: &Row) -> rusqlite::Result<Documento> {
    Ok(Documento {
        id: r.get(0)?,
        tipo: r.get(1)?,
        titulo: r.get(2)?,
        autores: r.get(3)?,
        anio: r.get(4)?,
        doi: r.get(5)?,
        revista: r.get(6)?,
        resumen: r.get(7)?,
        etiquetas: r.get(8)?,
        notas: r.get(9)?,
        favorito: r.get::<_, i64>(10)? != 0,
        archivo: r.get(11)?,
        origen: r.get(12)?,
        caracteres: r.get(13)?,
        creado: r.get(14)?,
        modificado: r.get(15)?,
        pasajes: r.get(16)?,
        con_vector: r.get(17)?,
        volumen: r.get(18)?,
        numero: r.get(19)?,
        paginas: formatos::titulos::paginas(&r.get::<_, String>(20)?),
        clase: r.get(21)?,
        doi_estado: r.get(22)?,
        doi_comprobado: r.get(23)?,
        retractado: r.get::<_, i64>(24)? != 0,
        avisos: r.get(25)?,
        meta_estado: r.get(26)?,
        lectura: r.get(27)?,
        propio: r.get::<_, i64>(28)? != 0,
        clave: r.get(29)?,
        otro_id: r.get(30)?,
        libro: Libro::de_texto(&r.get::<_, String>(31)?),
    })
}

#[derive(Deserialize, Default)]
#[serde(default)]
pub struct Filtro {
    pub q: String,
    pub tipo: String,
    pub etiqueta: String,
    pub favoritos: bool,
    pub orden: String,
    /// "retractados" | "doi_sin_verificar" | "doi_problema"
    pub aviso: String,
    /// "por_leer" | "leyendo" | "leido" | "citado" | "sin_marcar"
    pub lectura: String,
}

pub const LECTURAS: &[&str] = &["", "por_leer", "leyendo", "leido", "citado"];

pub fn listar(con: &Connection, f: &Filtro) -> rusqlite::Result<Vec<Documento>> {
    let mut sql = format!("SELECT {COLUMNAS} FROM documentos d WHERE 1=1");
    let mut valores: Vec<String> = Vec::new();
    if !f.q.trim().is_empty() {
        sql.push_str(" AND (d.titulo LIKE ? OR d.autores LIKE ? OR d.doi LIKE ? OR d.otro_id LIKE ? OR d.revista LIKE ?)");
        let patron = format!("%{}%", f.q.trim());
        valores.extend(std::iter::repeat_n(patron, 5));
    }
    match f.tipo.as_str() {
        "texto" | "referencia" => {
            sql.push_str(" AND d.tipo=? AND d.propio=0");
            valores.push(f.tipo.clone());
        }
        "propio" => sql.push_str(" AND d.propio=1"),
        _ => sql.push_str(" AND d.propio=0"), // los datos propios no son bibliografía
    }
    if LECTURAS.contains(&f.lectura.as_str()) && !f.lectura.is_empty() || f.lectura == "sin_marcar" {
        sql.push_str(" AND d.lectura=?");
        valores.push(if f.lectura == "sin_marcar" { String::new() } else { f.lectura.clone() });
    }
    if !f.etiqueta.is_empty() {
        sql.push_str(" AND (',' || replace(d.etiquetas, ', ', ',') || ',') LIKE ?");
        valores.push(format!("%,{},%", f.etiqueta));
    }
    if f.favoritos {
        sql.push_str(" AND d.favorito=1");
    }
    match f.aviso.as_str() {
        "retractados" => sql.push_str(" AND d.retractado=1"),
        "doi_sin_verificar" => sql.push_str(" AND d.doi<>'' AND d.doi_estado=''"),
        "revisar" => sql.push_str(" AND (d.meta_estado IN ('revisar','pendiente') OR d.autores='' OR (d.anio IS NULL AND d.libro NOT LIKE '%\"en_prensa\":true%'))"),
        "sin_identificador" => sql.push_str(" AND d.doi='' AND d.otro_id=''"),
        "doi_problema" => sql.push_str(" AND d.doi_estado IN ('discrepante','no_existe')"),
        _ => {}
    }
    sql.push_str(match f.orden.as_str() {
        "reciente" => " ORDER BY d.creado DESC, d.id DESC",
        "anio" => " ORDER BY d.anio IS NULL, d.anio DESC, d.titulo COLLATE ES",
        "autor" => " ORDER BY d.autores='' , d.autores COLLATE ES",
        _ => " ORDER BY d.titulo COLLATE ES",
    });
    let mut st = con.prepare(&sql)?;
    let filas = st.query_map(rusqlite::params_from_iter(valores.iter()), fila)?;
    filas.collect()
}

/// Los documentos de la bibliografía, si hay además datos propios que dejar fuera; si no los hay, nada (sin filtro).
pub fn solo_literatura(con: &Connection) -> rusqlite::Result<Option<std::collections::HashSet<i64>>> {
    if con.query_row("SELECT count(*) FROM main.documentos WHERE propio=1", [], |r| r.get::<_, i64>(0))? == 0 {
        return Ok(None);
    }
    con.prepare("SELECT id FROM documentos WHERE propio=0")?.query_map([], |r| r.get(0))?.collect::<Result<_, _>>().map(Some)
}

pub fn obtener(con: &Connection, id: i64) -> Res<Documento> {
    con.query_row(&format!("SELECT {COLUMNAS} FROM documentos d WHERE d.id=?"), [id], fila)
        .optional()?
        .ok_or_else(|| no_existe("No existe ese documento."))
}

#[derive(Serialize, Clone, Debug, Default)]
pub struct Pasaje {
    pub id: i64,
    pub doc_id: i64,
    pub titulo: String,
    pub autores: String,
    pub anio: Option<i64>,
    pub pagina: Option<i64>,
    pub seccion: String,
    pub texto: String,
    /// Dónde pasa de página: desde qué carácter y a cuál.
    #[serde(skip)]
    pub saltos: Vec<(usize, i64)>,
}

impl Pasaje {
    /// La página de una frase del pasaje: la que empieza en una hoja y sigue en la otra es de la primera.
    pub fn pagina_de(&self, frase: &str) -> Option<i64> {
        if self.saltos.is_empty() {
            return self.pagina;
        }
        let junto = |t: &str| -> Vec<(usize, char)> { t.chars().enumerate().filter(|(_, c)| c.is_alphanumeric()).collect() };
        let (t, f) = (junto(&self.texto), junto(frase));
        let n = f.len().min(40);
        if n < 4 {
            return self.pagina;
        }
        let Some(k) = t.windows(n).position(|v| v.iter().zip(&f).all(|(a, b)| a.1 == b.1)) else { return self.pagina };
        self.saltos.iter().rev().find(|s| s.0 <= t[k].0).map(|s| s.1).or(self.pagina)
    }
}

fn leer_saltos(t: &str) -> Vec<(usize, i64)> {
    t.split(' ').filter_map(|x| x.split_once(':')).filter_map(|(a, b)| Some((a.parse().ok()?, b.parse().ok()?))).collect()
}

/// Con quien firma: en un libro sin autores, sus editores.
const COL_PASAJE: &str = "p.id, p.doc_id, d.titulo, firma(d.autores, d.clase, d.libro), d.anio, p.pagina, p.seccion, p.texto, p.saltos";

fn fila_pasaje(r: &Row) -> rusqlite::Result<Pasaje> {
    Ok(Pasaje { id: r.get(0)?, doc_id: r.get(1)?, titulo: r.get(2)?, autores: r.get(3)?, anio: r.get(4)?, pagina: r.get(5)?, seccion: r.get(6)?, texto: r.get(7)?, saltos: leer_saltos(&r.get::<_, String>(8)?) })
}

pub fn pasajes_de(con: &Connection, doc_id: i64) -> rusqlite::Result<Vec<Pasaje>> {
    let mut st = con.prepare(&format!("SELECT {COL_PASAJE} FROM pasajes p JOIN documentos d ON d.id=p.doc_id WHERE p.doc_id=? ORDER BY p.orden"))?;
    let filas = st.query_map([doc_id], fila_pasaje)?;
    filas.collect()
}

/// Pasajes en el orden de `ids` (los que ya no existen se omiten).
pub fn pasajes_por_id(con: &Connection, ids: &[i64]) -> rusqlite::Result<Vec<Pasaje>> {
    let mut st = con.prepare_cached(&format!("SELECT {COL_PASAJE} FROM pasajes p JOIN documentos d ON d.id=p.doc_id WHERE p.id=?"))?;
    let mut sal = Vec::with_capacity(ids.len());
    for id in ids {
        if let Some(p) = st.query_row([id], fila_pasaje).optional()? {
            sal.push(p);
        }
    }
    Ok(sal)
}

pub fn normalizar_etiquetas(s: &str) -> String {
    let mut v: Vec<String> = s.split(',').map(|x| x.trim().to_lowercase()).filter(|x| !x.is_empty()).collect();
    v.sort();
    v.dedup();
    v.join(", ")
}

pub fn etiquetas(con: &Connection) -> rusqlite::Result<Vec<(String, i64)>> {
    let mut cuenta = std::collections::BTreeMap::<String, i64>::new();
    let mut st = con.prepare("SELECT etiquetas FROM documentos WHERE etiquetas<>'' AND propio=0")?;
    for e in st.query_map([], |r| r.get::<_, String>(0))? {
        for t in e?.split(',').map(str::trim).filter(|x| !x.is_empty()) {
            *cuenta.entry(t.to_string()).or_default() += 1;
        }
    }
    Ok(cuenta.into_iter().collect())
}

pub fn borrar(con: &Connection, id: i64) -> Res<()> {
    if con.execute("DELETE FROM documentos WHERE id=?", [id])? == 0 {
        return Err(no_existe("No existe ese documento."));
    }
    Ok(())
}

#[derive(Serialize, Debug, PartialEq)]
#[serde(tag = "estado", rename_all = "lowercase")]
pub enum Resultado {
    Nuevo { id: i64, titulo: String, pasajes: usize },
    Completado { id: i64, titulo: String, pasajes: usize },
    Repetido { id: i64, titulo: String },
}

fn por_doi(con: &Connection, doi: &str) -> rusqlite::Result<Option<(i64, String, String)>> {
    if doi.is_empty() {
        return Ok(None);
    }
    con.query_row("SELECT id, tipo, titulo FROM documentos WHERE lower(doi)=? AND doi<>''", [doi.to_lowercase()], |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?))).optional()
}

fn insertar_pasajes(con: &Connection, id: i64, pasajes: &[texto::Pasaje]) -> rusqlite::Result<()> {
    let mut st = con.prepare_cached("INSERT INTO pasajes(doc_id, orden, pagina, seccion, texto, saltos) VALUES (?,?,?,?,?,?)")?;
    for (i, p) in pasajes.iter().enumerate() {
        let saltos: Vec<String> = p.saltos.iter().map(|(a, b)| format!("{a}:{b}")).collect();
        st.execute(params![id, i as i64, p.pagina, p.seccion, p.texto, saltos.join(" ")])?;
    }
    Ok(())
}

/// Con qué se reconoce un texto que ya está. Si es igual a una entrevista y quien lo trae no puede verlas, entra como si no estuviera.
pub fn huella_de(con: &Connection, contenido: &str) -> rusqlite::Result<String> {
    let h = sha256(contenido.as_bytes());
    let tapada = crate::equipos::participantes::no_los_ve(con)? && con.prepare_cached("SELECT 1 FROM main.documentos WHERE hash=? AND propio=1")?.exists([&h])?;
    Ok(if tapada { sha256(format!("{h} aparte").as_bytes()) } else { h })
}

/// Como `guardar_leido`, con solo el texto.
pub fn guardar_texto(con: &mut Connection, archivo: &str, contenido: &str, origen: &str) -> Res<Resultado> {
    guardar_leido(con, archivo, &Leido { texto: contenido.to_string(), ..Default::default() }, origen)
}

/// Guarda un documento con texto. El mismo contenido no entra dos veces; si ya había una referencia con el mismo
/// DOI, se le añade el texto (pasa de «referencia» a «texto» y conserva sus metadatos).
pub fn guardar_leido(con: &mut Connection, archivo: &str, leido: &Leido, origen: &str) -> Res<Resultado> {
    let tx = con.transaction()?;
    let r = guardar_leido_en(&tx, archivo, leido, origen)?;
    tx.commit()?;
    Ok(r)
}

/// Lo mismo, dentro de algo más grande que se guarda entero o no se guarda.
pub fn guardar_leido_en(con: &Connection, archivo: &str, leido: &Leido, origen: &str) -> Res<Resultado> {
    let contenido = leido.texto.as_str();
    let hash = huella_de(con, contenido)?;
    if let Some((id, titulo)) = con.query_row("SELECT id, titulo FROM documentos WHERE hash=?", [&hash], |r| Ok((r.get(0)?, r.get(1)?))).optional()? {
        return Ok(Resultado::Repetido { id, titulo });
    }
    let (mut m, cuerpo) = texto::separar_frontmatter(contenido);
    if m.doi.is_empty() {
        let inicio: String = if leido.inicio.is_empty() { cuerpo.chars().take(8000).collect() } else { leido.inicio.clone() };
        m.doi = texto::buscar_doi(&inicio).unwrap_or_default();
    }
    leido.ficha.completar(&mut m);
    let otro = if m.doi.is_empty() { crate::identificar::de_archivo(leido) } else { String::new() };
    let titulo = if m.titulo.is_empty() && !leido.titulo.is_empty() { leido.titulo.clone() } else { texto::titulo(&m, &cuerpo, archivo) };
    let pasajes = texto::trocear(&cuerpo, 900);
    if pasajes.is_empty() {
        return Err(malo("El documento no tiene texto suficiente para buscar en él."));
    }
    let archivo = &crate::db::apuntar(con, archivo);
    let existente = por_doi(con, &m.doi)?;
    Ok(match existente {
        Some((id, tipo, titulo_ref)) if tipo == "referencia" => {
            con.execute(
                "UPDATE documentos SET tipo='texto', lector=?, archivo=?, hash=?, caracteres=?, modificado=?, etiquetas=CASE WHEN etiquetas='' THEN ? ELSE etiquetas END WHERE id=?",
                params![crate::pdf::LECTOR, archivo, hash, cuerpo.chars().count() as i64, ahora(), normalizar_etiquetas(&m.etiquetas), id],
            )?;
            insertar_pasajes(con, id, &pasajes)?;
            Resultado::Completado { id, titulo: titulo_ref, pasajes: pasajes.len() }
        }
        Some((id, _, titulo_doc)) => return Ok(Resultado::Repetido { id, titulo: titulo_doc }),
        None => {
            con.execute(
                "INSERT INTO documentos(tipo, titulo, autores, anio, doi, revista, resumen, etiquetas, archivo, hash, origen, caracteres, creado, modificado, lector, clase, otro_id)
                 VALUES ('texto',?,?,?,?,?,?,?,?,?,?,?,?,?,?,?,?)",
                params![titulo, m.autores, m.anio, m.doi, m.revista, leido.resumen, normalizar_etiquetas(&m.etiquetas), archivo, hash, origen,
                        cuerpo.chars().count() as i64, ahora(), ahora(), crate::pdf::LECTOR, clase_valida(leido.ficha.clase), otro],
            )?;
            let id = con.last_insert_rowid();
            insertar_pasajes(con, id, &pasajes)?;
            Resultado::Nuevo { id, titulo, pasajes: pasajes.len() }
        }
    })
}

/// Añade el texto de un archivo (PDF de acceso abierto o adjuntado a mano) a una referencia: pasa a «texto» y
/// conserva sus metadatos.
pub fn completar_texto(con: &mut Connection, id: i64, archivo: &str, leido: &Leido) -> Res<Resultado> {
    let contenido = leido.texto.as_str();
    let d = obtener(con, id)?;
    if d.tipo != "referencia" {
        return Err(malo("Ese documento ya tiene texto."));
    }
    let hash = huella_de(con, contenido)?;
    if let Some((otro, titulo)) = con.query_row("SELECT id, titulo FROM documentos WHERE hash=?", [&hash], |r| Ok((r.get::<_, i64>(0)?, r.get::<_, String>(1)?))).optional()? {
        return Err(malo(format!("Ese archivo ya está en la biblioteca como «{titulo}» (n.º {otro}).")));
    }
    let (_, cuerpo) = texto::separar_frontmatter(contenido);
    let pasajes = texto::trocear(&cuerpo, 900);
    if pasajes.is_empty() {
        return Err(malo("El archivo no tiene texto suficiente para buscar en él."));
    }
    let archivo = crate::db::apuntar(con, archivo);
    let tx = con.transaction()?;
    tx.execute(
        "UPDATE documentos SET tipo='texto', lector=?, archivo=?, hash=?, caracteres=?, modificado=? WHERE id=?",
        params![crate::pdf::LECTOR, archivo, hash, cuerpo.chars().count() as i64, ahora(), id],
    )?;
    insertar_pasajes(&tx, id, &pasajes)?;
    tx.commit()?;
    Ok(Resultado::Completado { id, titulo: d.titulo, pasajes: pasajes.len() })
}

/// Cambia los pasajes de un documento por los de una lectura nueva. Los recortes guardan su propio texto, así que no se
/// pierden. Devuelve cuántos pasajes quedan.
pub fn sustituir_texto(con: &mut Connection, id: i64, leido: &Leido) -> Res<usize> {
    let (_, cuerpo) = texto::separar_frontmatter(&leido.texto);
    let pasajes = texto::trocear(&cuerpo, 900);
    if pasajes.is_empty() {
        return Err(malo("El archivo no tiene texto suficiente para buscar en él."));
    }
    let hash = huella_de(con, &leido.texto)?;
    let tx = con.transaction()?;
    tx.execute("DELETE FROM pasajes WHERE doc_id=?", [id])?;
    tx.execute("UPDATE OR IGNORE documentos SET hash=? WHERE id=?", params![hash, id])?;
    tx.execute(
        "UPDATE documentos SET tipo='texto', lector=?, caracteres=?, resumen=CASE WHEN resumen='' THEN ? ELSE resumen END, modificado=?,
         otro_id=CASE WHEN doi='' AND otro_id='' THEN ? ELSE otro_id END WHERE id=?",
        params![crate::pdf::LECTOR, cuerpo.chars().count() as i64, leido.resumen, ahora(), crate::identificar::de_archivo(leido), id],
    )?;
    insertar_pasajes(&tx, id, &pasajes)?;
    tx.commit()?;
    Ok(pasajes.len())
}

pub fn a_referencia(d: &Documento) -> Referencia {
    Referencia {
        titulo: d.titulo.clone(),
        autores: d.autores.clone(),
        anio: d.anio,
        doi: d.doi.clone(),
        revista: d.revista.clone(),
        resumen: d.resumen.clone(),
        volumen: d.volumen.clone(),
        numero: d.numero.clone(),
        paginas: d.paginas.clone(),
        tipo: d.clase.clone(),
        clave: d.clave.clone(),
        otro_id: d.otro_id.clone(),
        etiquetas: d.etiquetas.clone(),
        apuntes: Default::default(),
        libro: d.libro.clone(),
    }
}

/// Dos «Editorial» de 2021 firmadas por personas distintas no son la misma obra.
fn de_otros(a: &str, b: &str) -> bool {
    let apellidos = |t: &str| t.split(';').map(|x| texto::normalizar(&formatos::apellido_cita(x))).filter(|x| !x.is_empty()).collect::<Vec<_>>();
    let (a, b) = (apellidos(a), apellidos(b));
    !a.is_empty() && !b.is_empty() && !a.iter().any(|x| b.contains(x))
}

/// La referencia ya estaba: lo que aquí falta y ella trae, se añade. Lo que ya había no se toca.
fn completar_vacios(con: &Connection, id: i64, titulo: String, r: &Referencia) -> Res<Resultado> {
    let mut n = 0;
    for (campo, valor) in [("autores", &r.autores), ("revista", &r.revista), ("resumen", &r.resumen), ("volumen", &r.volumen), ("numero", &r.numero), ("paginas", &r.paginas), ("doi", &texto::limpiar_doi(&r.doi))] {
        if !valor.trim().is_empty() {
            n += con.execute(&format!("UPDATE documentos SET {campo}=? WHERE id=? AND trim({campo})='' AND propio=0"), params![valor.trim(), id])?;
        }
    }
    if let Some(a) = r.anio {
        n += con.execute("UPDATE documentos SET anio=? WHERE id=? AND anio IS NULL AND propio=0", params![a, id])?;
    }
    n += completar_libro(con, id, &r.libro)?;
    if n == 0 {
        return Ok(Resultado::Repetido { id, titulo });
    }
    con.execute("UPDATE documentos SET modificado=? WHERE id=?", params![ahora(), id])?;
    Ok(Resultado::Completado { id, titulo, pasajes: 0 })
}

/// Editores, editorial, edición…: lo que falte se toma de `nuevo`. Devuelve si cambió algo.
pub fn completar_libro(con: &Connection, id: i64, nuevo: &Libro) -> rusqlite::Result<usize> {
    let antes = Libro::de_texto(&con.query_row("SELECT libro FROM documentos WHERE id=?", [id], |r| r.get::<_, String>(0))?);
    let todo = antes.completado(nuevo);
    if todo == antes { Ok(0) } else { con.execute("UPDATE documentos SET libro=? WHERE id=? AND propio=0", params![todo.a_texto(), id]) }
}

/// Resumen de un lote de resultados para la interfaz.
pub fn resumen(r: &[Value]) -> Value {
    let cuenta = |e: &str| r.iter().filter(|x| x["estado"] == e).count();
    json!({"nuevos": cuenta("nuevo"), "completados": cuenta("completado"), "repetidos": cuenta("repetido"), "errores": cuenta("error")})
}

#[cfg(test)]
mod pruebas;
