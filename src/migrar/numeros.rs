//! Un número no se usa dos veces. SQLite da a la fila nueva el siguiente al más alto que quede: al borrar lo último y añadir
//! otra cosa, lo que apuntaba a lo borrado (una evidencia de la tesis, las fuentes de una respuesta) pasaba a señalar a lo
//! nuevo sin avisar. Aquí se pone remedio en las bases que ya existían.
use regex::Regex;
use rusqlite::{params, Connection, OptionalExtension};
use serde_json::Value;
use std::collections::HashMap;

/// Qué guarda cada tipo de evidencia de la tesis: su tabla y la columna con la fecha en que se creó.
const EVIDENCIA: [(&str, &str, &str); 10] = [
    ("documento", "documentos", "creado"),
    ("recorte", "recortes", "creado"),
    ("idea", "ideas", "creada"),
    ("pregunta", "preguntas", "fecha"),
    ("memo", "memos", "creado"),
    ("fila", "matrices", "creada"),
    ("analisis", "datos_analisis", "creado"),
    ("revision", "revisiones", "creada"),
    ("certeza", "certezas", "creada"),
    ("metaanalisis", "metaanalisis", "creado"),
];

pub fn fijar(con: &Connection) -> rusqlite::Result<()> {
    // así lo pide SQLite para rehacer una tabla de la que cuelgan otras (lang_altertable, apartado 7)
    con.execute_batch("PRAGMA foreign_keys=OFF")?;
    let r = rehacer(con);
    con.execute_batch("PRAGMA foreign_keys=ON")?;
    r
}

fn rehacer(con: &Connection) -> rusqlite::Result<()> {
    let clave = Regex::new(r"([\s(])id INTEGER PRIMARY KEY,").unwrap();
    let tx = con.unchecked_transaction()?;
    let tablas: Vec<(String, String)> = tx.prepare("SELECT name, sql FROM main.sqlite_master WHERE type='table' AND sql LIKE 'CREATE TABLE%' AND name NOT LIKE 'pasajes_fts%'")?.query_map([], |r| Ok((r.get(0)?, r.get(1)?)))?.collect::<Result<_, _>>()?;
    for (t, sql) in tablas.iter().filter(|x| clave.is_match(&x.1)) {
        let cuerpo = clave.replace(&sql[sql.find('(').unwrap_or(0)..], "${1}id INTEGER PRIMARY KEY AUTOINCREMENT,").into_owned();
        let suyos: Vec<String> = tx.prepare("SELECT sql FROM main.sqlite_master WHERE tbl_name=? AND type IN ('index','trigger') AND sql IS NOT NULL")?.query_map([t], |r| r.get(0))?.collect::<Result<_, _>>()?;
        tx.execute_batch(&format!("CREATE TABLE main.ragis_nueva{cuerpo}; INSERT INTO main.ragis_nueva SELECT * FROM main.{t}; DROP TABLE main.{t}; ALTER TABLE main.ragis_nueva RENAME TO {t};"))?;
        for s in suyos {
            tx.execute_batch(&s)?;
        }
    }
    soltar(&tx)?;
    tx.commit()
}

/// El último número dado en una tabla. Nunca baja.
fn ultimo(con: &Connection, tabla: &str) -> rusqlite::Result<i64> {
    Ok(con.query_row("SELECT seq FROM main.sqlite_sequence WHERE name=?", [tabla], |r| r.get(0)).optional()?.unwrap_or(0))
}

fn poner_ultimo(con: &Connection, tabla: &str, n: i64) -> rusqlite::Result<()> {
    if con.execute("UPDATE main.sqlite_sequence SET seq=max(seq, ?) WHERE name=?", params![n, tabla])? == 0 {
        con.execute("INSERT INTO main.sqlite_sequence(name, seq) VALUES (?,?)", params![tabla, n])?;
    }
    Ok(())
}

/// Un número que ya no se dará a nadie.
fn quemar(con: &Connection, tabla: &str) -> rusqlite::Result<i64> {
    let n = ultimo(con, tabla)? + 1;
    poner_ultimo(con, tabla, n)?;
    Ok(n)
}

/// Lo que ya se había confundido: algo no puede apoyarse en lo que se creó después. Se le da un número que no es de nadie, y
/// los que apuntan a algo borrado quedan reservados.
fn soltar(con: &Connection) -> rusqlite::Result<()> {
    for (tipo, tabla, fecha) in EVIDENCIA {
        let primero = "CAST(e.ref AS INTEGER)"; // «3:12», de una matriz, es el 3
        let mayor: i64 = con.query_row(&format!("SELECT coalesce(max({primero}),0) FROM tesis_evidencia e WHERE e.tipo=?"), [tipo], |r| r.get(0))?;
        poner_ultimo(con, tabla, mayor)?;
        let v: Vec<(i64, String)> =
            con.prepare(&format!("SELECT e.id, e.ref FROM tesis_evidencia e JOIN main.{tabla} x ON x.id={primero} WHERE e.tipo=? AND x.{fecha}>e.creado"))?.query_map([tipo], |r| Ok((r.get(0)?, r.get(1)?)))?.collect::<Result<_, _>>()?;
        for (id, antes) in v {
            let resto = antes.find(':').map_or("", |i| &antes[i..]);
            con.execute("UPDATE tesis_evidencia SET ref=? WHERE id=?", params![format!("{}{resto}", quemar(con, tabla)?), id])?;
        }
    }
    let docs: HashMap<i64, (String, i64)> = con.prepare("SELECT id, autores, creado FROM main.documentos")?.query_map([], |r| Ok((r.get(0)?, (r.get(1)?, r.get(2)?))))?.collect::<Result<_, _>>()?;
    let v: Vec<(i64, i64, String, String)> = con.prepare("SELECT id, fecha, fuentes, detalle FROM main.preguntas")?.query_map([], |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?, r.get(3)?)))?.collect::<Result<_, _>>()?;
    for (id, fecha, fuentes, detalle) in v {
        let mut nuevos = HashMap::new();
        let mut cambiar = |t: String| -> rusqlite::Result<(String, bool)> {
            let Ok(mut j) = serde_json::from_str::<Value>(&t) else { return Ok((t, false)) };
            Ok(if en_fuentes(con, &mut j, &docs, fecha, &mut nuevos)? { (j.to_string(), true) } else { (t, false) })
        };
        let ((f, a), (d, b)) = (cambiar(fuentes)?, cambiar(detalle)?);
        if a || b {
            con.execute("UPDATE main.preguntas SET fuentes=?, detalle=? WHERE id=?", params![f, d, id])?;
        }
    }
    Ok(())
}

/// Las fuentes de una respuesta llevan los autores de cada documento: si son otros y el documento llegó después, no es él.
fn en_fuentes(con: &Connection, j: &mut Value, docs: &HashMap<i64, (String, i64)>, fecha: i64, nuevos: &mut HashMap<i64, i64>) -> rusqlite::Result<bool> {
    let mut cambio = false;
    if let (Some(id), Some(autores)) = (j["doc_id"].as_i64(), j["autores"].as_str().map(str::to_string)) {
        match docs.get(&id) {
            None => poner_ultimo(con, "documentos", id)?,
            Some((a, creado)) if *creado > fecha && *a != autores => {
                let n = match nuevos.get(&id) {
                    Some(n) => *n,
                    None => quemar(con, "documentos")?,
                };
                nuevos.insert(id, n);
                j["doc_id"] = n.into();
                cambio = true;
            }
            _ => {}
        }
    }
    let hijos: Vec<&mut Value> = match j {
        Value::Array(v) => v.iter_mut().collect(),
        Value::Object(m) => m.values_mut().collect(),
        _ => vec![],
    };
    for h in hijos {
        cambio |= en_fuentes(con, h, docs, fecha, nuevos)?;
    }
    Ok(cambio)
}

#[cfg(test)]
mod pruebas {
    use crate::db;
    use rusqlite::Connection;

    fn n(c: &Connection, sql: &str) -> i64 {
        c.query_row(sql, [], |r| r.get(0)).unwrap()
    }

    #[test]
    fn ningun_numero_se_usa_dos_veces() {
        let c = db::de_prueba("numeros");
        let sueltas: Vec<String> = c.prepare("SELECT name FROM main.sqlite_master WHERE type='table' AND sql LIKE '% id INTEGER PRIMARY KEY%' AND sql NOT LIKE '%AUTOINCREMENT%' AND name<>'acceso' AND name NOT LIKE 'pasajes_fts%'").unwrap().query_map([], |r| r.get(0)).unwrap().map(Result::unwrap).collect();
        assert_eq!(sueltas, Vec::<String>::new());
        c.execute_batch("INSERT INTO documentos(titulo, creado, modificado) VALUES ('Uno',0,0); DELETE FROM documentos; INSERT INTO documentos(titulo, creado, modificado) VALUES ('Dos',0,0);").unwrap();
        assert_eq!(n(&c, "SELECT id FROM documentos"), 2);
    }

    /// Una base de antes, con sus índices, su búsqueda y dos referencias que ya señalaban a otra cosa.
    #[test]
    fn las_bases_de_antes_se_arreglan() {
        let dir = std::env::temp_dir().join(format!("rr-numeros-{}", crate::util::unico()));
        std::fs::create_dir_all(&dir).unwrap();
        let ruta = dir.join("ragis.sqlite");
        db::preparar(&ruta).unwrap();
        // como estaba antes: las mismas tablas, sin memoria de los números dados
        let c = Connection::open(&ruta).unwrap();
        c.execute_batch("PRAGMA writable_schema=ON; UPDATE sqlite_master SET sql=replace(sql, 'PRIMARY KEY AUTOINCREMENT', 'PRIMARY KEY') WHERE type='table'; PRAGMA writable_schema=OFF; PRAGMA user_version=15;").unwrap();
        drop(c);
        let c = db::abrir(&ruta).unwrap();
        c.execute_batch(
            r#"INSERT INTO documentos(id,titulo,autores,creado,modificado) VALUES (3,'El que estaba','Uno, Ana',10,10), (4,'El que llegó luego','Dos, Eva',50,50);
             INSERT INTO pasajes(id,doc_id,orden,texto) VALUES (8,3,0,'propósito vital');
             INSERT INTO tesis_nodos(id,tipo,titulo,creado,modificado) VALUES (1,'pregunta','¿?',0,0);
             INSERT INTO tesis_evidencia(id,nodo_id,tipo,ref,creado) VALUES (1,1,'documento','3',20), (2,1,'documento','4',20), (3,1,'analisis','9',20);
             INSERT INTO preguntas(id,fecha,pregunta,respuesta,fuentes,segundos,modelo) VALUES (1,20,'¿q?','r','[{"doc_id":3,"autores":"Uno, Ana"},{"doc_id":4,"autores":"Tres, Luz"},{"doc_id":4,"autores":"Tres, Luz"},{"doc_id":30,"autores":"Borrado"}]',1,'m');"#,
        )
        .unwrap();
        drop(c);
        db::preparar(&ruta).unwrap();
        db::preparar(&ruta).unwrap();
        let c = db::abrir(&ruta).unwrap();
        let refs: Vec<String> = c.prepare("SELECT ref FROM tesis_evidencia ORDER BY id").unwrap().query_map([], |r| r.get(0)).unwrap().map(Result::unwrap).collect();
        assert_eq!(refs, ["3", "5", "9"], "la segunda se unió antes de que existiera el 4");
        let f: serde_json::Value = serde_json::from_str(&c.query_row("SELECT fuentes FROM preguntas", [], |r| r.get::<_, String>(0)).unwrap()).unwrap();
        assert_eq!((0..4).map(|i| f[i]["doc_id"].as_i64().unwrap()).collect::<Vec<_>>(), [3, 6, 6, 30]);
        c.execute_batch("INSERT INTO documentos(titulo,creado,modificado) VALUES ('Nuevo',60,60); INSERT INTO datos_analisis(tabla_id,tipo,titulo,pedido,guion,salida,creado) VALUES (0,'x','x','{}','','{}',0);").unwrap();
        assert_eq!((n(&c, "SELECT max(id) FROM documentos"), n(&c, "SELECT max(id) FROM datos_analisis")), (31, 10));
        // lo demás sigue entero: índices, búsqueda por palabras y lo que cuelga de cada cosa
        assert_eq!(n(&c, "SELECT rowid FROM pasajes_fts WHERE pasajes_fts MATCH 'proposito'"), 8);
        assert_eq!(n(&c, "SELECT count(*) FROM main.sqlite_master WHERE name IN ('documentos_doi','pasajes_doc','pasajes_ai','pasajes_ad','pasajes_au','codigos_nombre')"), 6);
        assert_eq!(n(&c, "SELECT count(*) FROM pragma_foreign_key_check"), 0);
        c.execute("DELETE FROM documentos WHERE id=3", []).unwrap();
        assert_eq!((n(&c, "SELECT count(*) FROM pasajes"), n(&c, "SELECT count(*) FROM pasajes_fts WHERE pasajes_fts MATCH 'proposito'")), (0, 0));
        let _ = std::fs::remove_dir_all(dir);
    }
}
