//! Importación desde Zotero: lee `zotero.sqlite` en modo solo lectura e inmutable (no se toca la base de Zotero,
//! aunque Zotero esté abierto) y toma los PDF de `storage/` o los archivos enlazados.
use crate::formatos::Referencia;
use crate::util::{malo, Res};
use rusqlite::{Connection, OpenFlags};
use std::collections::HashMap;
use std::path::{Path, PathBuf};

pub mod comparar;
pub mod nube;
pub mod sincro;

pub struct Elemento {
    pub referencia: Referencia,
    /// Adjuntos con texto que existen en el disco, en orden de preferencia: primero el PDF principal (los
    /// materiales suplementarios van al final) y después instantáneas HTML u otros formatos legibles. Se importa
    /// el primero que dé texto.
    pub pdfs: Vec<PathBuf>,
    pub etiquetas: Vec<String>,
    /// Colecciones donde está, con su ruta («Tesis / Capítulo 2»).
    pub colecciones: Vec<String>,
    /// Lo que subrayaste y anotaste en el PDF dentro de Zotero.
    pub anotaciones: Vec<Anotacion>,
    /// Las notas sueltas del elemento, sin formato.
    pub notas: String,
    /// Adjuntos que Zotero conoce pero no están en el disco (solo en la nube, o enlazados en otra carpeta).
    pub faltan: Vec<String>,
}

#[derive(Debug, Clone, PartialEq)]
pub struct Anotacion {
    /// Página del PDF (la 1 es la primera), no la impresa.
    pub pagina: Option<i64>,
    pub texto: String,
    pub nota: String,
}

/// Subrayados y notas sobre los PDF de un elemento (Zotero 6 y posteriores).
fn anotaciones(con: &Connection, item: i64) -> rusqlite::Result<Vec<Anotacion>> {
    let mut st = con.prepare_cached(
        "SELECT COALESCE(n.text,''), COALESCE(n.comment,''), COALESCE(n.position,'') FROM itemAnnotations n JOIN itemAttachments a ON a.itemID=n.parentItemID
         WHERE a.parentItemID=? ORDER BY n.parentItemID, n.sortIndex",
    )?;
    let v = st.query_map([item], |r| Ok((r.get::<_, String>(0)?, r.get::<_, String>(1)?, r.get::<_, String>(2)?)))?;
    Ok(v.filter_map(Result::ok)
        .filter_map(|(texto, nota, posicion)| {
            let pagina = serde_json::from_str::<serde_json::Value>(&posicion).ok().and_then(|p| p["pageIndex"].as_i64()).map(|p| p + 1);
            let (texto, nota) = (texto.trim().to_string(), nota.trim().to_string());
            // una nota sin texto subrayado también vale: pasa a ser el texto. Una imagen o un dibujo sin comentario, no
            match (texto.is_empty(), nota.is_empty()) {
                (true, true) => None,
                (true, false) => Some(Anotacion { pagina, texto: nota, nota: String::new() }),
                _ => Some(Anotacion { pagina, texto, nota }),
            }
        })
        .collect())
}

/// ¿Parece material suplementario? (se deja para el final al elegir el texto principal)
fn suplementario(titulo: &str, ruta: &str) -> bool {
    let t = crate::texto::normalizar(&format!("{titulo} {ruta}"));
    ["supplement", "suplement", "appendix", "apendice", "anexo", "annex", "esm", "supporting information", "material adicional"].iter().any(|x| t.contains(x))
}

/// Rutas habituales de la base de Zotero en este equipo.
pub fn bases() -> Vec<String> {
    let mut v = vec![];
    if let Some(casa) = std::env::var_os("HOME") {
        let p = PathBuf::from(casa).join("Zotero").join("zotero.sqlite");
        if p.is_file() {
            v.push(p.to_string_lossy().into_owned());
        }
    }
    v
}

fn abrir(ruta: &Path) -> Res<Connection> {
    // immutable=1: SQLite no crea archivos -wal/-shm ni toma bloqueos; Zotero puede seguir abierto
    let uri = format!("file:{}?mode=ro&immutable=1", ruta.to_string_lossy().replace('?', "%3f").replace('#', "%23"));
    Connection::open_with_flags(uri, OpenFlags::SQLITE_OPEN_READ_ONLY | OpenFlags::SQLITE_OPEN_URI)
        .map_err(|e| malo(format!("No se pudo abrir la base de Zotero: {e}")))
}

fn clase(tipo: &str) -> &'static str {
    match tipo {
        "journalArticle" | "magazineArticle" | "newspaperArticle" | "preprint" => "article",
        "book" => "book",
        "bookSection" => "chapter",
        "thesis" => "thesis",
        "conferencePaper" => "conference",
        "report" => "report",
        "webpage" | "blogPost" => "web",
        _ => "other",
    }
}

/// Elementos bibliográficos de la base (sin notas, adjuntos sueltos, anotaciones ni elementos en la papelera).
pub fn leer(ruta: &Path) -> Res<Vec<Elemento>> {
    let con = abrir(ruta)?;
    let carpeta = ruta.parent().unwrap_or(Path::new(".")).to_path_buf();
    let campos = |id: i64| -> rusqlite::Result<HashMap<String, String>> {
        let mut st = con.prepare_cached(
            "SELECT f.fieldName, v.value FROM itemData d JOIN fields f ON f.fieldID=d.fieldID JOIN itemDataValues v ON v.valueID=d.valueID WHERE d.itemID=?",
        )?;
        let m = st.query_map([id], |r| Ok((r.get::<_, String>(0)?, r.get::<_, String>(1)?)))?.collect::<Result<_, _>>()?;
        Ok(m)
    };
    let hay_papelera: bool = con
        .query_row("SELECT count(*) FROM sqlite_master WHERE name='deletedItems'", [], |r| r.get::<_, i64>(0))
        .map(|n| n > 0)
        .unwrap_or(false);
    let sql = format!(
        "SELECT i.itemID, t.typeName FROM items i JOIN itemTypes t ON t.itemTypeID=i.itemTypeID
         WHERE t.typeName NOT IN ('attachment','note','annotation'){} ORDER BY i.itemID",
        if hay_papelera { " AND i.itemID NOT IN (SELECT itemID FROM deletedItems)" } else { "" }
    );
    let items: Vec<(i64, String)> = {
        let mut st = con.prepare(&sql).map_err(|e| malo(format!("No parece una base de Zotero: {e}")))?;
        let v = st.query_map([], |r| Ok((r.get(0)?, r.get(1)?)))?.collect::<Result<_, _>>()?;
        v
    };
    let existe = |tabla: &str| con.query_row("SELECT count(*) FROM sqlite_master WHERE name=?", [tabla], |r| r.get::<_, i64>(0)).map(|n| n > 0).unwrap_or(false);
    // colecciones con su ruta completa (las subcolecciones llevan delante la colección madre)
    let rutas_coleccion: HashMap<i64, String> = if existe("collections") && existe("collectionItems") {
        let filas: Vec<(i64, String, Option<i64>)> = {
            let mut st = con.prepare("SELECT collectionID, collectionName, parentCollectionID FROM collections")?;
            let v = st.query_map([], |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?)))?.filter_map(Result::ok).collect();
            v
        };
        let por_id: HashMap<i64, (String, Option<i64>)> = filas.iter().map(|(i, n, p)| (*i, (n.clone(), *p))).collect();
        rutas(&por_id)
    } else {
        HashMap::new()
    };
    let (hay_anotaciones, hay_notas, hay_papeles) = (existe("itemAnnotations"), existe("itemNotes"), existe("creatorTypes"));
    let mut salida = vec![];
    for (id, tipo) in items {
        let c = campos(id)?;
        let titulo = c.get("title").cloned().unwrap_or_default();
        if titulo.trim().is_empty() {
            continue;
        }
        let personas: Vec<(String, String)> = {
            let mut st = con.prepare_cached(&format!(
                "SELECT c.lastName, c.firstName, {} FROM itemCreators ic JOIN creators c ON c.creatorID=ic.creatorID
                 WHERE ic.itemID=? ORDER BY ic.orderIndex",
                if hay_papeles { "(SELECT creatorType FROM creatorTypes t WHERE t.creatorTypeID=ic.creatorTypeID)" } else { "NULL" }
            ))?;
            let t = |x: Option<String>| x.unwrap_or_default();
            let v = st
                .query_map([id], |r| Ok((t(r.get(0)?), t(r.get(1)?), t(r.get(2)?))))?
                .filter_map(Result::ok)
                .filter_map(|(a, n, papel)| nombre(&a, &n).map(|x| (papel, x)))
                .collect();
            v
        };
        let g = |k: &str| c.get(k).cloned().unwrap_or_default();
        let referencia = a_referencia(&tipo, &g, &personas);
        // adjuntos: PDF, instantáneas HTML y otros formatos que RAGIS sabe leer
        let (pdfs, faltan) = {
            let mut st = con.prepare_cached(
                "SELECT i.key, a.path, COALESCE(a.contentType,''),
                        COALESCE((SELECT v.value FROM itemData d JOIN fields f ON f.fieldID=d.fieldID JOIN itemDataValues v ON v.valueID=d.valueID
                                  WHERE d.itemID=a.itemID AND f.fieldName='title'), '')
                 FROM itemAttachments a JOIN items i ON i.itemID=a.itemID
                 WHERE a.parentItemID=? ORDER BY a.itemID",
            )?;
            let adjuntos: Vec<(String, String, String, String)> = st
                .query_map([id], |r| Ok((r.get(0)?, r.get::<_, Option<String>>(1)?.unwrap_or_default(), r.get(2)?, r.get(3)?)))?
                .filter_map(Result::ok)
                .collect();
            let mut encontrados: Vec<(u8, PathBuf)> = vec![];
            let mut faltan = vec![];
            for (clave, p, tipo_contenido, titulo_adjunto) in adjuntos {
                let bajo = p.to_lowercase();
                let es_pdf = tipo_contenido == "application/pdf" || bajo.ends_with(".pdf");
                let es_html = tipo_contenido == "text/html" || bajo.ends_with(".html") || bajo.ends_with(".htm");
                let otro_legible = crate::extraer::admitido(&bajo) && !es_pdf && !es_html;
                if !(es_pdf || es_html || otro_legible) {
                    continue;
                }
                let ruta = if let Some(nombre) = p.strip_prefix("storage:") {
                    Some(carpeta.join("storage").join(&clave).join(nombre))
                } else if p.starts_with('/') || (p.len() > 2 && p.as_bytes()[1] == b':') {
                    Some(PathBuf::from(&p))
                } else {
                    None // «attachments:…»: relativa al directorio base de adjuntos enlazados, que aquí no se conoce
                };
                match ruta.filter(|r| r.is_file()) {
                    Some(r) => {
                        // prioridad: PDF principal, otros formatos, HTML (instantánea web), PDF suplementario
                        let prioridad = if es_pdf && suplementario(&titulo_adjunto, &p) { 3 } else if es_pdf { 0 } else if otro_legible { 1 } else { 2 };
                        encontrados.push((prioridad, r));
                    }
                    None => faltan.push(if titulo_adjunto.is_empty() { p.trim_start_matches("storage:").to_string() } else { titulo_adjunto }),
                }
            }
            encontrados.sort_by_key(|x| x.0); // estable: a igual prioridad, el orden de Zotero
            (encontrados.into_iter().map(|x| x.1).collect::<Vec<_>>(), faltan)
        };
        let etiquetas = {
            let mut st = con.prepare_cached("SELECT t.name FROM itemTags it JOIN tags t ON t.tagID=it.tagID WHERE it.itemID=?");
            match st.as_mut() {
                Ok(st) => st.query_map([id], |r| r.get::<_, String>(0)).map(|f| f.filter_map(Result::ok).collect()).unwrap_or_default(),
                Err(_) => vec![],
            }
        };
        let colecciones: Vec<String> = if rutas_coleccion.is_empty() {
            vec![]
        } else {
            let mut st = con.prepare_cached("SELECT collectionID FROM collectionItems WHERE itemID=?")?;
            let mut v: Vec<String> = st.query_map([id], |r| r.get::<_, i64>(0))?.filter_map(Result::ok).filter_map(|c| rutas_coleccion.get(&c).cloned()).collect();
            v.sort();
            v
        };
        let anotaciones = if hay_anotaciones { anotaciones(&con, id)? } else { vec![] };
        let notas = if hay_notas {
            let mut st = con.prepare_cached("SELECT COALESCE(note,'') FROM itemNotes WHERE parentItemID=? ORDER BY itemID")?;
            let v: Vec<String> = st.query_map([id], |r| r.get::<_, String>(0))?.filter_map(Result::ok).filter_map(|n| crate::convertir::html::a_markdown(&n, false).ok()).filter(|n| !n.is_empty()).collect();
            v.join("\n\n")
        } else {
            String::new()
        };
        salida.push(Elemento { referencia, pdfs, etiquetas, colecciones, anotaciones, notas, faltan });
    }
    Ok(salida)
}

/// Una persona de Zotero. Sin nombre de pila es que se escribió en un solo campo: una institución.
fn nombre(apellido: &str, de_pila: &str) -> Option<String> {
    let n = if de_pila.trim().is_empty() { crate::formatos::institucion(apellido) } else { format!("{apellido}, {de_pila}") };
    Some(n).filter(|n| !apellido.trim().is_empty() && !n.trim().is_empty())
}

/// Quien traduce, prologa o dirige la colección no es autor.
fn es_autor(papel: &str) -> bool {
    !matches!(papel, "editor" | "seriesEditor" | "translator" | "contributor" | "bookAuthor" | "reviewedAuthor" | "commenter" | "recipient" | "wordsBy" | "castMember")
}

/// De los campos de un elemento de Zotero a una referencia. `personas`: (papel, nombre).
fn a_referencia(tipo: &str, g: &dyn Fn(&str) -> String, personas: &[(String, String)]) -> Referencia {
    let de = |si: &dyn Fn(&str) -> bool| personas.iter().filter(|p| si(&p.0)).map(|p| p.1.as_str()).collect::<Vec<_>>().join("; ");
    let digitos: Vec<char> = g("date").chars().collect();
    let anio = digitos.windows(4).find(|w| w.iter().all(|x| x.is_ascii_digit())).and_then(|w| w.iter().collect::<String>().parse().ok());
    let revista = [g("publicationTitle"), g("bookTitle"), g("proceedingsTitle"), g("university"), g("institution"), g("publisher"), g("websiteTitle"), g("blogTitle"), g("repository")].into_iter().find(|x| !x.is_empty()).unwrap_or_default();
    let parte = matches!(clase(tipo), "chapter" | "conference");
    // Zotero no tiene campo para el año original: se escribe en «Extra», «Original Date: 1946»
    let extra = g("extra");
    let en_extra = |k: &str| extra.lines().find_map(|l| l.split_once(':').filter(|(n, _)| n.trim().eq_ignore_ascii_case(k)).map(|x| x.1.trim().to_string())).unwrap_or_default();
    let suelta = match tipo { "webpage" | "blogPost" => crate::formatos::WEB, "preprint" => crate::formatos::PREPRINT, _ => "" };
    let libro = if !suelta.is_empty() || clase(tipo) == "article" {
        crate::formatos::Libro { genero: suelta.into(), ..Default::default() }
    } else {
        crate::formatos::Libro {
            editores: de(&|p| p == "editor"),
            traductores: de(&|p| p == "translator"),
            anio_original: crate::formatos::anio_original(&[en_extra("original date"), en_extra("original-date")].into_iter().find(|x| !x.is_empty()).unwrap_or_default()),
            editorial: if parte { g("publisher") } else if clase(tipo) == "thesis" { [g("archive"), g("repository")].into_iter().find(|x| !x.is_empty()).unwrap_or_default() } else { String::new() },
            edicion: g("edition"),
            lugar: g("place"),
            genero: [g("thesisType"), g("reportType")].into_iter().find(|x| !x.is_empty()).unwrap_or_default(),
            isbn: g("ISBN").split_whitespace().find_map(crate::identificar::isbn).unwrap_or_default(),
            en_prensa: false,
        }
    };
    Referencia {
        apuntes: Default::default(),
        etiquetas: String::new(),
        titulo: g("title"),
        autores: de(&es_autor),
        anio,
        doi: crate::texto::limpiar_doi(&[g("DOI"), en_extra("DOI")].into_iter().find(|x| !x.is_empty()).unwrap_or_default()),
        revista,
        resumen: g("abstractNote"),
        volumen: g("volume"),
        numero: [g("issue"), g("reportNumber")].into_iter().find(|x| !x.is_empty()).unwrap_or_default(),
        libro,
        paginas: g("pages"),
        tipo: clase(tipo).into(),
        clave: clave_zotero(g),
        otro_id: crate::identificar::elegir(&g("DOI"), &[g("ISBN").split_whitespace().next().unwrap_or("").to_string(), g("extra").lines().find(|l| l.trim_start().to_uppercase().starts_with("PMID")).unwrap_or("").to_string(), g("url")]),
    }
    .con_prensa(&[&g("date")])
}

/// Cada colección con su ruta completa: «Tesis / Capítulo 2».
fn rutas<K: std::hash::Hash + Eq + Clone>(por_id: &HashMap<K, (String, Option<K>)>) -> HashMap<K, String> {
    let ruta = |id: &K| {
        let (mut partes, mut actual) = (vec![], Some(id.clone()));
        while let Some((n, madre)) = actual.and_then(|c| por_id.get(&c)) {
            partes.push(n.trim().to_string());
            actual = madre.clone();
            if partes.len() > 20 {
                break; // ciclo en una base dañada
            }
        }
        partes.reverse();
        partes.join(" / ")
    };
    por_id.keys().map(|id| (id.clone(), ruta(id))).collect()
}

/// La clave de cita: la de Zotero 8 o la que Better BibTeX deja escrita en «Extra».
fn clave_zotero(campo: &dyn Fn(&str) -> String) -> String {
    let propia = campo("citationKey");
    if !propia.is_empty() {
        return propia;
    }
    campo("extra").lines().find_map(|l| l.split_once(':').filter(|(k, _)| k.trim().eq_ignore_ascii_case("citation key")).map(|x| x.1.trim().to_string())).unwrap_or_default()
}

#[cfg(test)]
pub mod pruebas {
    use super::*;

    /// Base con el subconjunto del esquema de Zotero 7 que se lee.
    pub fn base_falsa(dir: &Path, pdf: Option<&[u8]>) -> PathBuf {
        let ruta = dir.join("zotero.sqlite");
        let c = Connection::open(&ruta).unwrap();
        c.execute_batch(
            "CREATE TABLE itemTypes(itemTypeID INTEGER PRIMARY KEY, typeName TEXT);
             CREATE TABLE items(itemID INTEGER PRIMARY KEY, itemTypeID INT, key TEXT, libraryID INT);
             CREATE TABLE fields(fieldID INTEGER PRIMARY KEY, fieldName TEXT);
             CREATE TABLE itemDataValues(valueID INTEGER PRIMARY KEY, value);
             CREATE TABLE itemData(itemID INT, fieldID INT, valueID INT);
             CREATE TABLE creators(creatorID INTEGER PRIMARY KEY, firstName TEXT, lastName TEXT, fieldMode INT);
             CREATE TABLE itemCreators(itemID INT, creatorID INT, creatorTypeID INT, orderIndex INT);
             CREATE TABLE itemAttachments(itemID INTEGER PRIMARY KEY, parentItemID INT, linkMode INT, contentType TEXT, path TEXT);
             CREATE TABLE deletedItems(itemID INTEGER PRIMARY KEY);
             CREATE TABLE tags(tagID INTEGER PRIMARY KEY, name TEXT);
             CREATE TABLE itemTags(itemID INT, tagID INT, type INT);
             CREATE TABLE collections(collectionID INTEGER PRIMARY KEY, collectionName TEXT, parentCollectionID INT, libraryID INT, key TEXT);
             CREATE TABLE collectionItems(collectionID INT, itemID INT, orderIndex INT);
             INSERT INTO itemTypes VALUES (1,'journalArticle'),(2,'attachment'),(3,'note'),(4,'book');
             INSERT INTO fields VALUES (1,'title'),(2,'date'),(3,'DOI'),(4,'publicationTitle'),(5,'abstractNote'),(6,'volume');
             INSERT INTO items VALUES (10,1,'AAAA1111',1),(11,2,'BBBB2222',1),(12,4,'CCCC3333',1),(13,3,'DDDD4444',1),(14,1,'EEEE5555',1);
             INSERT INTO itemDataValues VALUES (1,'Purpose in life and health'),(2,'2019-05-02'),(3,'10.1000/zot.1'),(4,'Journal of Tests'),
                 (5,'Resumen.'),(6,'12'),(7,'Libro de prueba'),(8,'2001'),(9,'Borrado');
             INSERT INTO itemData VALUES (10,1,1),(10,2,2),(10,3,3),(10,4,4),(10,5,5),(10,6,6),(12,1,7),(12,2,8),(14,1,9);
             INSERT INTO creators VALUES (1,'Ana','García',0),(2,'Luis','Pérez',0);
             INSERT INTO itemCreators VALUES (10,2,1,1),(10,1,1,0),(12,2,1,0);
             INSERT INTO itemAttachments VALUES (11,10,0,'application/pdf','storage:articulo.pdf');
             INSERT INTO deletedItems VALUES (14);
             INSERT INTO tags VALUES (1,'propósito');
             INSERT INTO itemTags VALUES (10,1,0);
             INSERT INTO collections VALUES (1,'Tesis',NULL,1,'COL1'),(2,'Capítulo 2',1,1,'COL2');
             INSERT INTO collectionItems VALUES (2,10,0),(1,12,0);",
        )
        .unwrap();
        if let Some(b) = pdf {
            let d = dir.join("storage").join("BBBB2222");
            std::fs::create_dir_all(&d).unwrap();
            std::fs::write(d.join("articulo.pdf"), b).unwrap();
        }
        ruta
    }

    #[test]
    fn lee_elementos_autores_y_adjuntos() {
        let dir = std::env::temp_dir().join(format!("ragis-zotero-{}", crate::util::ahora_ns()));
        std::fs::create_dir_all(&dir).unwrap();
        let ruta = base_falsa(&dir, Some(b"%PDF-1.4"));
        let antes = std::fs::read(&ruta).unwrap();
        let v = leer(&ruta).unwrap();
        assert_eq!(v.len(), 2, "sin notas, adjuntos ni papelera");
        let a = &v[0].referencia;
        assert_eq!(a.titulo, "Purpose in life and health");
        assert_eq!(a.autores, "García, Ana; Pérez, Luis");
        assert_eq!((a.anio, a.doi.as_str(), a.revista.as_str(), a.volumen.as_str(), a.tipo.as_str()), (Some(2019), "10.1000/zot.1", "Journal of Tests", "12", "article"));
        assert_eq!(v[0].pdfs, vec![dir.join("storage/BBBB2222/articulo.pdf")]);
        assert_eq!(v[0].etiquetas, vec!["propósito".to_string()]);
        assert_eq!((v[1].referencia.tipo.as_str(), v[1].referencia.anio, v[1].pdfs.len()), ("book", Some(2001), 0));
        assert_eq!(v[0].colecciones, vec!["Tesis / Capítulo 2".to_string()]);
        assert_eq!(v[1].colecciones, vec!["Tesis".to_string()]);
        // la base de Zotero no cambia y no aparecen archivos -wal/-shm
        assert_eq!(std::fs::read(&ruta).unwrap(), antes);
        assert!(!dir.join("zotero.sqlite-wal").exists() && !dir.join("zotero.sqlite-shm").exists());
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn lee_a_quien_tradujo_y_el_ano_original() {
        let dir = std::env::temp_dir().join(format!("ragis-zotero-t-{}", crate::util::ahora_ns()));
        std::fs::create_dir_all(&dir).unwrap();
        let ruta = base_falsa(&dir, None);
        Connection::open(&ruta)
            .unwrap()
            .execute_batch(
                "CREATE TABLE IF NOT EXISTS creatorTypes(creatorTypeID INTEGER PRIMARY KEY, creatorType TEXT);
                 INSERT OR IGNORE INTO creatorTypes VALUES (1,'author'),(3,'translator');
                 INSERT INTO fields VALUES (9,'extra');
                 INSERT INTO itemDataValues VALUES (20,'Citation Key: libro\nOriginal Date: 1946');
                 INSERT INTO itemData VALUES (12,9,20);
                 INSERT INTO itemCreators VALUES (12,1,3,1);",
            )
            .unwrap();
        let r = leer(&ruta).unwrap().remove(1).referencia;
        assert_eq!((r.autores.as_str(), r.libro.traductores.as_str(), r.libro.anio_original.as_str()), ("Pérez, Luis", "García, Ana", "1946"));
        let _ = std::fs::remove_dir_all(&dir);
    }

    /// Varios adjuntos: el PDF suplementario va detrás del principal aunque esté antes en Zotero; la instantánea
    /// HTML sirve si no hay PDF; los que no están en el disco se avisan.
    #[test]
    fn varios_adjuntos_y_sin_pdf() {
        let dir = std::env::temp_dir().join(format!("ragis-zotero2-{}", crate::util::ahora_ns()));
        std::fs::create_dir_all(&dir).unwrap();
        let ruta = base_falsa(&dir, Some(b"%PDF-1.4"));
        let c = Connection::open(&ruta).unwrap();
        c.execute_batch(
            "INSERT INTO items VALUES (20,2,'SUPL0001',1),(21,2,'HTML0001',1),(22,2,'NUBE0001',1),(23,2,'ENLA0001',1);
             INSERT INTO itemAttachments VALUES (20,10,0,'application/pdf','storage:mmc1.pdf'),
                 (21,12,0,'text/html','storage:snapshot.html'),(22,12,0,'application/pdf','storage:libro.pdf'),
                 (23,10,2,'application/pdf','attachments:Articulos/otro.pdf');
             INSERT INTO itemDataValues VALUES (20,'Supplementary Material');
             INSERT INTO itemData VALUES (20,1,20);
             UPDATE itemAttachments SET itemID=itemID WHERE 0;",
        ).unwrap();
        // el suplemento tiene un itemID menor que el principal en el orden de Zotero: se reordena igual
        c.execute("UPDATE itemAttachments SET itemID=9 WHERE itemID=20", []).unwrap();
        c.execute("UPDATE items SET itemID=9 WHERE itemID=20", []).unwrap();
        c.execute("UPDATE itemData SET itemID=9 WHERE itemID=20", []).unwrap();
        drop(c);
        for (clave, nombre, contenido) in [("SUPL0001", "mmc1.pdf", "%PDF-1.4 supl"), ("HTML0001", "snapshot.html", "<p>Instantánea</p>")] {
            let d = dir.join("storage").join(clave);
            std::fs::create_dir_all(&d).unwrap();
            std::fs::write(d.join(nombre), contenido).unwrap();
        }
        let v = leer(&ruta).unwrap();
        assert_eq!(v[0].pdfs, vec![dir.join("storage/BBBB2222/articulo.pdf"), dir.join("storage/SUPL0001/mmc1.pdf")]);
        assert_eq!(v[0].faltan, vec!["attachments:Articulos/otro.pdf".to_string()]);
        // el libro no tiene PDF en el disco (solo en la nube): se usa la instantánea HTML y se avisa del PDF
        assert_eq!(v[1].pdfs, vec![dir.join("storage/HTML0001/snapshot.html")]);
        assert_eq!(v[1].faltan, vec!["libro.pdf".to_string()]);
        let _ = std::fs::remove_dir_all(&dir);
    }
}
