//! Migraciones del esquema. La 5 (RAGIS 0.4) retira funciones: antes de quitar una tabla con datos se exportan a
//! `datos/exportado-0.3/` en CSV o Markdown, así que nunca se pierde nada.
pub mod numeros;

use crate::formatos;
use rusqlite::{types::ValueRef, Connection};
use std::path::Path;

fn columnas(con: &Connection, tabla: &str) -> rusqlite::Result<Vec<String>> {
    let mut st = con.prepare(&format!("SELECT name FROM pragma_table_info('{tabla}')"))?;
    let v = st.query_map([], |r| r.get(0))?.collect();
    v
}

pub fn anadir(con: &Connection, tabla: &str, nuevas: &[(&str, &str)]) -> rusqlite::Result<()> {
    let hay = columnas(con, tabla)?;
    if hay.is_empty() {
        return Ok(()); // la tabla no existe
    }
    for (c, def) in nuevas {
        if !hay.iter().any(|x| x == c) {
            con.execute_batch(&format!("ALTER TABLE {tabla} ADD COLUMN {c} {def}"))?;
        }
    }
    Ok(())
}

const TEXTO: &str = "TEXT NOT NULL DEFAULT ''";

pub fn migrar(con: &Connection, ruta: &Path, v: i64) -> Result<(), String> {
    let e = |x: rusqlite::Error| format!("migración de la base: {x}");
    if v < 2 {
        anadir(con, "documentos", &[("volumen", TEXTO), ("numero", TEXTO), ("paginas", TEXTO), ("clase", "TEXT NOT NULL DEFAULT 'article'")]).map_err(e)?;
    }
    if v < 3 {
        anadir(con, "preguntas", &[("modo", "TEXT NOT NULL DEFAULT 'responder'")]).map_err(e)?;
    }
    if v < 4 {
        anadir(con, "documentos", &[("doi_estado", TEXTO), ("doi_comprobado", "INTEGER"), ("retractado", "INTEGER NOT NULL DEFAULT 0"), ("avisos", TEXTO)]).map_err(e)?;
    }
    if v < 5 {
        anadir(con, "documentos", &[("meta_estado", TEXTO), ("ficha", TEXTO), ("diferencias", TEXTO)]).map_err(e)?;
        anadir(con, "preguntas", &[("hilo", "INTEGER")]).map_err(e)?;
        let destino = ruta.with_file_name("exportado-0.3");
        retirar(con, &destino)?;
        mudar_indice(con).map_err(e)?;
    }
    if v < 6 {
        anadir(con, "documentos", &[("lectura", TEXTO), ("lector", "INTEGER NOT NULL DEFAULT 0"), ("propio", "INTEGER NOT NULL DEFAULT 0")]).map_err(e)?;
    }
    if v < 7 {
        // la clave de cita se pone una vez y no cambia: con ella se llaman las notas de Obsidian y las citas de LaTeX
        anadir(con, "documentos", &[("clave", TEXTO)]).map_err(e)?;
    }
    if v < 11 {
        anadir(con, "documentos", &[("otro_id", TEXTO)]).map_err(e)?;
        crate::identificar::poner_los_que_se_ven(con).map_err(e)?;
    }
    if v < 13 {
        anadir(con, "preguntas", &[("detalle", TEXTO)]).map_err(e)?;
    }
    if v < 16 && existe(con, "documentos") {
        // los archivos sin título propio se quedaban con la huella de su copia delante
        con.execute_batch(&format!("UPDATE documentos SET titulo=substr(titulo, 14) WHERE titulo GLOB '{}-?*'", "[0-9a-f]".repeat(12))).map_err(e)?;
        // «p &lt; .05»: así venían los resúmenes de algunas editoriales
        for (tabla, campo) in [("documentos", "titulo"), ("documentos", "resumen"), ("registros", "titulo"), ("registros", "resumen")] {
            if existe(con, tabla) {
                con.execute_batch(&format!("UPDATE {tabla} SET {campo}=replace(replace(replace({campo}, '&amp;', '&'), '&lt;', '<'), '&gt;', '>') WHERE {campo} LIKE '%&%;%'")).map_err(e)?;
            }
        }
    }
    if v < 16 {
        anadir(con, "documentos", &[("libro", TEXTO)]).map_err(e)?;
        anadir(con, "pasajes", &[("saltos", TEXTO)]).map_err(e)?;
    }
    if v < 16 && existe(con, "preguntas") {
        anadir(con, "preguntas", &[("con_propios", "INTEGER NOT NULL DEFAULT 0")]).map_err(e)?;
        con.execute_batch(
            "UPDATE preguntas SET con_propios=1 WHERE EXISTS (SELECT 1 FROM json_tree(CASE WHEN json_valid(fuentes) THEN fuentes ELSE '[]' END) j
             WHERE j.key='doc_id' AND j.value IN (SELECT id FROM documentos WHERE propio=1))",
        )
        .map_err(e)?;
    }
    Ok(())
}

fn existe(con: &Connection, tabla: &str) -> bool {
    con.query_row("SELECT count(*) FROM main.sqlite_master WHERE type='table' AND name=?", [tabla], |r| r.get::<_, i64>(0)).unwrap_or(0) > 0
}

fn celda(v: ValueRef) -> String {
    match v {
        ValueRef::Null => String::new(),
        ValueRef::Integer(n) => n.to_string(),
        ValueRef::Real(x) => x.to_string(),
        ValueRef::Text(t) => String::from_utf8_lossy(t).into_owned(),
        ValueRef::Blob(b) => format!("({} bytes)", b.len()),
    }
}

/// Escribe una consulta como CSV. Devuelve cuántas filas tenía (0: no se crea archivo).
fn a_csv(con: &Connection, sql: &str, archivo: &Path) -> Result<usize, String> {
    let mut st = con.prepare(sql).map_err(|e| e.to_string())?;
    let nombres: Vec<String> = st.column_names().map(|s| s.to_string()).collect();
    let n_col = nombres.len();
    let filas: Vec<Vec<String>> = st
        .query_map([], |r| (0..n_col).map(|i| Ok(celda(r.get_ref(i)?))).collect())
        .and_then(|f| f.collect())
        .map_err(|e| e.to_string())?;
    if filas.is_empty() {
        return Ok(0);
    }
    let mut s = format!("\u{feff}{}\n", formatos::csv(&nombres));
    for f in &filas {
        s.push_str(&formatos::csv(f));
        s.push('\n');
    }
    guardar(archivo, &s)?;
    Ok(filas.len())
}

fn guardar(archivo: &Path, texto: &str) -> Result<(), String> {
    if let Some(d) = archivo.parent() {
        std::fs::create_dir_all(d).map_err(|e| format!("no se pudo crear {}: {e}", d.display()))?;
    }
    std::fs::write(archivo, texto).map_err(|e| format!("no se pudo exportar {}: {e}", archivo.display()))
}

/// Exporta y quita lo que 0.4 retira: escritura, análisis cualitativo, metaanálisis y usuarios con roles.
fn retirar(con: &Connection, destino: &Path) -> Result<(), String> {
    let e = |x: rusqlite::Error| format!("migración de la base: {x}");
    if existe(con, "borradores") {
        let mut st = con.prepare("SELECT id, titulo, texto FROM borradores").map_err(e)?;
        let filas: Vec<(i64, String, String)> = st.query_map([], |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?))).and_then(|f| f.collect()).map_err(e)?;
        for (id, titulo, texto) in filas {
            let nombre: String = titulo.chars().map(|c| if c.is_alphanumeric() { c } else { '-' }).take(60).collect();
            guardar(&destino.join("borradores").join(format!("{id}-{nombre}.md")), &texto)?;
        }
    }
    if existe(con, "metaanalisis") {
        a_csv(con, "SELECT id, nombre, medida, estudios, creado FROM metaanalisis", &destino.join("metaanalisis.csv"))?;
    }
    if existe(con, "codificaciones") && existe(con, "codigos") {
        a_csv(con, "SELECT id, nombre, descripcion FROM codigos", &destino.join("codigos.csv"))?;
        a_csv(
            con,
            "SELECT c.nombre AS codigo, d.titulo AS documento, d.autores, d.anio, p.pagina, p.texto AS pasaje, k.nota
             FROM codificaciones k JOIN codigos c ON c.id=k.codigo_id JOIN pasajes p ON p.id=k.pasaje_id JOIN documentos d ON d.id=p.doc_id ORDER BY c.nombre",
            &destino.join("codificaciones.csv"),
        )?;
        // lo codificado con nota o código se conserva también como recorte dentro de RAGIS
        con.execute_batch(
            "INSERT INTO recortes(doc_id, pagina, texto, nota, creado)
             SELECT p.doc_id, p.pagina, p.texto, trim(c.nombre || CASE WHEN k.nota='' THEN '' ELSE ': ' || k.nota END), k.creado
             FROM codificaciones k JOIN codigos c ON c.id=k.codigo_id JOIN pasajes p ON p.id=k.pasaje_id",
        )
        .map_err(e)?;
    }
    if existe(con, "usuarios") {
        let cols = columnas(con, "usuarios").map_err(e)?;
        let rol = if cols.iter().any(|c| c == "rol") { "rol" } else { "'admin'" };
        a_csv(con, &format!("SELECT usuario, {rol} AS rol, creado FROM usuarios"), &destino.join("usuarios.csv"))?;
        // quien tuviera usuario sigue entrando con su contraseña: la del primer administrador pasa a ser la única
        con.execute(&format!("INSERT OR IGNORE INTO acceso(id, hash, creado) SELECT 1, hash, creado FROM usuarios ORDER BY {rol}<>'admin', id LIMIT 1"), []).map_err(e)?;
    }
    con.execute_batch(
        "DROP TABLE IF EXISTS sesiones; DROP TABLE IF EXISTS usuarios; DROP TABLE IF EXISTS borradores; DROP TABLE IF EXISTS metaanalisis;
         DROP TABLE IF EXISTS codificaciones; DROP TABLE IF EXISTS codigos;",
    )
    .map_err(e)
}

/// Vectores y caché pasan a `indice.sqlite`. Los vectores se vuelven a generar (cambian los pasajes y la forma de
/// calcularlos); la caché de las bases externas se conserva.
fn mudar_indice(con: &Connection) -> rusqlite::Result<()> {
    if existe(con, "cache_externo") {
        con.execute_batch(
            "CREATE TABLE IF NOT EXISTS ind.cache_externo(clave TEXT PRIMARY KEY, fuente TEXT NOT NULL, cuerpo BLOB NOT NULL, creado INTEGER NOT NULL);
             INSERT OR IGNORE INTO ind.cache_externo SELECT clave, fuente, cuerpo, creado FROM main.cache_externo;
             DROP TABLE main.cache_externo;",
        )?;
    }
    if existe(con, "vectores") {
        con.execute_batch("DROP TABLE main.vectores; VACUUM main;")?;
    }
    Ok(())
}

#[cfg(test)]
mod pruebas {
    use rusqlite::Connection;

    /// Base con el esquema de 0.3.0 (reducido a lo que toca la migración) y datos en todo lo que se retira.
    const V4: &str = "
        CREATE TABLE documentos(id INTEGER PRIMARY KEY, tipo TEXT NOT NULL DEFAULT 'texto', titulo TEXT NOT NULL, autores TEXT NOT NULL DEFAULT '',
            anio INTEGER, doi TEXT NOT NULL DEFAULT '', revista TEXT NOT NULL DEFAULT '', resumen TEXT NOT NULL DEFAULT '', volumen TEXT NOT NULL DEFAULT '',
            numero TEXT NOT NULL DEFAULT '', paginas TEXT NOT NULL DEFAULT '', clase TEXT NOT NULL DEFAULT 'article', etiquetas TEXT NOT NULL DEFAULT '',
            notas TEXT NOT NULL DEFAULT '', favorito INTEGER NOT NULL DEFAULT 0, archivo TEXT NOT NULL DEFAULT '', hash TEXT UNIQUE, origen TEXT NOT NULL DEFAULT '',
            caracteres INTEGER NOT NULL DEFAULT 0, creado INTEGER NOT NULL, modificado INTEGER NOT NULL, doi_estado TEXT NOT NULL DEFAULT '', doi_comprobado INTEGER,
            retractado INTEGER NOT NULL DEFAULT 0, avisos TEXT NOT NULL DEFAULT '');
        CREATE TABLE pasajes(id INTEGER PRIMARY KEY, doc_id INTEGER NOT NULL, orden INTEGER NOT NULL, pagina INTEGER, seccion TEXT NOT NULL DEFAULT '', texto TEXT NOT NULL);
        CREATE TABLE vectores(pasaje_id INTEGER PRIMARY KEY, modelo TEXT NOT NULL, datos BLOB NOT NULL);
        CREATE TABLE preguntas(id INTEGER PRIMARY KEY, fecha INTEGER NOT NULL, pregunta TEXT NOT NULL, respuesta TEXT NOT NULL, fuentes TEXT NOT NULL,
            frases TEXT NOT NULL DEFAULT '[]', respaldo REAL NOT NULL DEFAULT 0, segundos REAL NOT NULL, modelo TEXT NOT NULL, modo TEXT NOT NULL DEFAULT 'responder');
        CREATE TABLE usuarios(id INTEGER PRIMARY KEY, usuario TEXT NOT NULL, hash TEXT NOT NULL, creado INTEGER NOT NULL, rol TEXT NOT NULL DEFAULT 'admin');
        CREATE TABLE sesiones(huella TEXT PRIMARY KEY, usuario_id INTEGER NOT NULL, expira INTEGER NOT NULL);
        CREATE TABLE borradores(id INTEGER PRIMARY KEY, titulo TEXT NOT NULL, texto TEXT NOT NULL, creado INTEGER NOT NULL, modificado INTEGER NOT NULL);
        CREATE TABLE metaanalisis(id INTEGER PRIMARY KEY, nombre TEXT NOT NULL, medida TEXT NOT NULL, estudios TEXT NOT NULL, creado INTEGER NOT NULL, modificado INTEGER NOT NULL);
        CREATE TABLE codigos(id INTEGER PRIMARY KEY, nombre TEXT NOT NULL, descripcion TEXT NOT NULL DEFAULT '', creado INTEGER NOT NULL);
        CREATE TABLE codificaciones(id INTEGER PRIMARY KEY, codigo_id INTEGER NOT NULL, pasaje_id INTEGER NOT NULL, nota TEXT NOT NULL DEFAULT '', creado INTEGER NOT NULL);
        CREATE TABLE cache_externo(clave TEXT PRIMARY KEY, fuente TEXT NOT NULL, cuerpo BLOB NOT NULL, creado INTEGER NOT NULL);
        INSERT INTO documentos(id, titulo, notas, creado, modificado) VALUES (7, 'viejo', 'mi nota', 0, 0);
        INSERT INTO pasajes VALUES (1, 7, 0, 3, '', 'Un pasaje codificado.');
        INSERT INTO vectores VALUES (1, 'm', x'00000000');
        INSERT INTO preguntas(fecha, pregunta, respuesta, fuentes, segundos, modelo) VALUES (1, '¿q?', 'r', '[]', 1, 'm');
        INSERT INTO borradores VALUES (1, 'Mi capítulo', '# Hola', 0, 0);
        INSERT INTO metaanalisis VALUES (1, 'MA', 'r', '[]', 0, 0);
        INSERT INTO codigos VALUES (1, 'Bienestar', '', 0);
        INSERT INTO codificaciones VALUES (1, 1, 1, 'clave', 5);
        INSERT INTO cache_externo VALUES ('k', 'x', x'00', 1);
        PRAGMA user_version=4;";

    #[test]
    fn la_migracion_exporta_antes_de_quitar() {
        let dir = std::env::temp_dir().join(format!("rr-mig5-{}", crate::util::unico()));
        std::fs::create_dir_all(&dir).unwrap();
        let ruta = dir.join("ragis.sqlite");
        let c = Connection::open(&ruta).unwrap();
        c.execute_batch(V4).unwrap();
        c.execute("INSERT INTO usuarios VALUES (1, 'luis', 'h-lector', 0, 'lector'), (2, 'ana', ?, 0, 'admin')", [crate::auth::hash("clave-larga-1").unwrap()]).unwrap();
        drop(c);
        crate::db::preparar(&ruta).unwrap();
        crate::db::preparar(&ruta).unwrap(); // dos veces: no falla
        let c = crate::db::abrir(&ruta).unwrap();
        for t in ["usuarios", "borradores", "codificaciones", "vectores", "cache_externo"] {
            assert!(!super::existe(&c, t), "{t} sigue en la base principal");
        }
        // estas dos vuelven en 0.5 con otra forma, y vacías: lo de 0.3 está exportado
        for t in ["metaanalisis", "codigos"] {
            assert_eq!(c.query_row(&format!("SELECT count(*) FROM {t}"), [], |r| r.get::<_, i64>(0)).unwrap(), 0);
        }
        let exp = dir.join("exportado-0.3");
        assert_eq!(std::fs::read_to_string(exp.join("borradores/1-Mi-capítulo.md")).unwrap(), "# Hola");
        assert!(std::fs::read_to_string(exp.join("codificaciones.csv")).unwrap().contains("Un pasaje codificado."));
        assert!(std::fs::read_to_string(exp.join("usuarios.csv")).unwrap().contains("luis,lector"));
        let (t, n): (String, String) = c.query_row("SELECT texto, nota FROM recortes WHERE doc_id=7", [], |r| Ok((r.get(0)?, r.get(1)?))).unwrap();
        assert_eq!((t.as_str(), n.as_str()), ("Un pasaje codificado.", "Bienestar: clave"));
        // quien tenía contraseña de administrador sigue entrando con ella
        assert!(crate::auth::entrar(&c, "clave-larga-1").unwrap().is_some());
        assert_eq!(c.query_row("SELECT count(*) FROM ind.cache_externo", [], |r| r.get::<_, i64>(0)).unwrap(), 1);
        assert_eq!(c.query_row("SELECT notas FROM documentos WHERE id=7", [], |r| r.get::<_, String>(0)).unwrap(), "mi nota");
        assert_eq!(c.query_row("SELECT count(*) FROM preguntas WHERE hilo IS NULL", [], |r| r.get::<_, i64>(0)).unwrap(), 1);
        let _ = std::fs::remove_dir_all(dir);
    }

    #[test]
    fn migra_desde_la_version_1_y_no_toca_una_mas_nueva() {
        let dir = std::env::temp_dir().join(format!("rr-mig1-{}", crate::util::unico()));
        std::fs::create_dir_all(&dir).unwrap();
        let ruta = dir.join("ragis.sqlite");
        let c = Connection::open(&ruta).unwrap();
        c.execute_batch("CREATE TABLE documentos(id INTEGER PRIMARY KEY, tipo TEXT NOT NULL DEFAULT 'texto', titulo TEXT NOT NULL, autores TEXT NOT NULL DEFAULT '',
            anio INTEGER, doi TEXT NOT NULL DEFAULT '', revista TEXT NOT NULL DEFAULT '', resumen TEXT NOT NULL DEFAULT '', etiquetas TEXT NOT NULL DEFAULT '',
            notas TEXT NOT NULL DEFAULT '', favorito INTEGER NOT NULL DEFAULT 0, archivo TEXT NOT NULL DEFAULT '', hash TEXT UNIQUE, origen TEXT NOT NULL DEFAULT '',
            caracteres INTEGER NOT NULL DEFAULT 0, creado INTEGER NOT NULL, modificado INTEGER NOT NULL);
            INSERT INTO documentos(titulo, creado, modificado) VALUES ('viejo', 0, 0); PRAGMA user_version=1;").unwrap();
        drop(c);
        crate::db::preparar(&ruta).unwrap();
        let c = crate::db::abrir(&ruta).unwrap();
        let (clase, e): (String, String) = c.query_row("SELECT clase, doi_estado FROM documentos", [], |r| Ok((r.get(0)?, r.get(1)?))).unwrap();
        assert_eq!((clase.as_str(), e.as_str()), ("article", ""));
        assert!(!dir.join("exportado-0.3").exists(), "sin datos que exportar no se crea la carpeta");
        // la base de antes quedó guardada, sin tocar, y una sola vez
        let copias = || crate::respaldo::listar(&dir).into_iter().filter(|c| c.clase == "antes").map(|c| c.nombre).collect::<Vec<_>>();
        assert_eq!(copias().len(), 1);
        assert!(copias()[0].starts_with(&format!("antes-de-actualizar-1-a-{}-", crate::db::VERSION_ESQUEMA)), "{:?}", copias());
        let vieja = Connection::open(crate::respaldo::carpeta(&dir).join(&copias()[0])).unwrap();
        assert_eq!(vieja.query_row("PRAGMA user_version", [], |r| r.get::<_, i64>(0)).unwrap(), 1);
        assert_eq!(vieja.query_row("SELECT titulo FROM documentos", [], |r| r.get::<_, String>(0)).unwrap(), "viejo");
        drop(vieja);
        crate::db::preparar(&ruta).unwrap();
        assert_eq!(copias().len(), 1);
        c.execute_batch("PRAGMA user_version=99").unwrap();
        drop(c);
        assert!(crate::db::preparar(&ruta).unwrap_err().contains("más nueva"));
        let _ = std::fs::remove_dir_all(dir);
    }
}
