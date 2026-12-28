//! Bases SQLite. `ragis.sqlite` guarda tu trabajo; `indice.sqlite`, a su lado, lo que se puede volver a generar
//! (vectores y caché de las bases externas). Se abren juntas: la segunda va adjunta con el nombre `ind`.
use rusqlite::functions::FunctionFlags;
use rusqlite::Connection;
use std::path::{Path, PathBuf};

mod revision;

pub const VERSION_ESQUEMA: i64 = 16;

/// AUTOINCREMENT en todas: el número de algo borrado no se da a otra cosa, porque lo que apuntaba a él lo confundiría.
const ESQUEMA: &str = "
CREATE TABLE IF NOT EXISTS documentos(
    id INTEGER PRIMARY KEY AUTOINCREMENT,
    tipo TEXT NOT NULL DEFAULT 'texto',            -- texto (con pasajes) | referencia (solo metadatos)
    titulo TEXT NOT NULL,
    autores TEXT NOT NULL DEFAULT '',              -- «Apellido, Nombre; Apellido, Nombre»
    anio INTEGER,
    doi TEXT NOT NULL DEFAULT '',
    revista TEXT NOT NULL DEFAULT '',
    resumen TEXT NOT NULL DEFAULT '',
    volumen TEXT NOT NULL DEFAULT '',
    numero TEXT NOT NULL DEFAULT '',
    paginas TEXT NOT NULL DEFAULT '',
    clase TEXT NOT NULL DEFAULT 'article',         -- article | book | chapter | thesis | conference | report
    etiquetas TEXT NOT NULL DEFAULT '',            -- separadas por comas
    notas TEXT NOT NULL DEFAULT '',
    favorito INTEGER NOT NULL DEFAULT 0,
    archivo TEXT NOT NULL DEFAULT '',
    hash TEXT UNIQUE,
    origen TEXT NOT NULL DEFAULT '',
    caracteres INTEGER NOT NULL DEFAULT 0,
    creado INTEGER NOT NULL,
    modificado INTEGER NOT NULL,
    doi_estado TEXT NOT NULL DEFAULT '',           -- verificado | discrepante | no_existe | sin_metadatos | sin_comprobar | ''
    doi_comprobado INTEGER,                        -- cuándo se comprobó el DOI
    retractado INTEGER NOT NULL DEFAULT 0,
    avisos TEXT NOT NULL DEFAULT '',               -- avisos editoriales (JSON)
    meta_estado TEXT NOT NULL DEFAULT '',          -- completo | revisar | pendiente | propio | ''
    ficha TEXT NOT NULL DEFAULT '',                -- ficha completa de las bases externas (JSON)
    lectura TEXT NOT NULL DEFAULT '',              -- por_leer | leyendo | leido | citado | ''
    otro_id TEXT NOT NULL DEFAULT '',              -- sin DOI: «isbn:978…», «pmid:…», «url:https://…»; `doi_estado` habla entonces de él
    libro TEXT NOT NULL DEFAULT '',                -- editores, editorial, edición… (JSON de `formatos::Libro`)
    lector INTEGER NOT NULL DEFAULT 0,             -- versión del lector de PDF con que se sacó el texto
    propio INTEGER NOT NULL DEFAULT 0);            -- 1: datos de la persona (entrevistas…), no literatura
CREATE UNIQUE INDEX IF NOT EXISTS documentos_doi ON documentos(lower(doi)) WHERE doi <> '';

CREATE TABLE IF NOT EXISTS pasajes(
    id INTEGER PRIMARY KEY AUTOINCREMENT,
    doc_id INTEGER NOT NULL REFERENCES documentos(id) ON DELETE CASCADE,
    orden INTEGER NOT NULL,
    pagina INTEGER,
    seccion TEXT NOT NULL DEFAULT '',
    texto TEXT NOT NULL,
    saltos TEXT NOT NULL DEFAULT '');              -- dónde pasa de página: «carácter:página», separados por espacios
CREATE INDEX IF NOT EXISTS pasajes_doc ON pasajes(doc_id);
CREATE VIRTUAL TABLE IF NOT EXISTS pasajes_fts USING fts5(
    texto, content='pasajes', content_rowid='id', tokenize='unicode61 remove_diacritics 2');
CREATE TRIGGER IF NOT EXISTS pasajes_ai AFTER INSERT ON pasajes BEGIN
    INSERT INTO pasajes_fts(rowid, texto) VALUES (new.id, new.texto); END;
CREATE TRIGGER IF NOT EXISTS pasajes_ad AFTER DELETE ON pasajes BEGIN
    INSERT INTO pasajes_fts(pasajes_fts, rowid, texto) VALUES ('delete', old.id, old.texto); END;
CREATE TRIGGER IF NOT EXISTS pasajes_au AFTER UPDATE OF texto ON pasajes BEGIN
    INSERT INTO pasajes_fts(pasajes_fts, rowid, texto) VALUES ('delete', old.id, old.texto);
    INSERT INTO pasajes_fts(rowid, texto) VALUES (new.id, new.texto); END;

CREATE TABLE IF NOT EXISTS recortes(                -- trozos guardados al leer, con su página y una nota
    id INTEGER PRIMARY KEY AUTOINCREMENT,
    doc_id INTEGER NOT NULL REFERENCES documentos(id) ON DELETE CASCADE,
    pagina INTEGER, texto TEXT NOT NULL, nota TEXT NOT NULL DEFAULT '', creado INTEGER NOT NULL);
CREATE INDEX IF NOT EXISTS recortes_doc ON recortes(doc_id);

CREATE TABLE IF NOT EXISTS preguntas(
    id INTEGER PRIMARY KEY AUTOINCREMENT, fecha INTEGER NOT NULL, pregunta TEXT NOT NULL, respuesta TEXT NOT NULL,
    fuentes TEXT NOT NULL, frases TEXT NOT NULL DEFAULT '[]', respaldo REAL NOT NULL DEFAULT 0,
    segundos REAL NOT NULL, modelo TEXT NOT NULL, modo TEXT NOT NULL DEFAULT 'responder',
    hilo INTEGER,                                   -- primera pregunta del hilo (NULL si empieza uno)
    detalle TEXT NOT NULL DEFAULT '',               -- a fondo: lo que dice cada artículo (JSON)
    con_propios INTEGER NOT NULL DEFAULT 0);        -- 1 si se preguntó a entrevistas u otros datos propios

CREATE TABLE IF NOT EXISTS revisiones(
    id INTEGER PRIMARY KEY AUTOINCREMENT, nombre TEXT NOT NULL, pregunta TEXT NOT NULL DEFAULT '',
    incluir TEXT NOT NULL DEFAULT '', excluir TEXT NOT NULL DEFAULT '', creada INTEGER NOT NULL);
CREATE TABLE IF NOT EXISTS registros(
    id INTEGER PRIMARY KEY AUTOINCREMENT,
    revision_id INTEGER NOT NULL REFERENCES revisiones(id) ON DELETE CASCADE,
    titulo TEXT NOT NULL, autores TEXT NOT NULL DEFAULT '', anio INTEGER, doi TEXT NOT NULL DEFAULT '',
    revista TEXT NOT NULL DEFAULT '', resumen TEXT NOT NULL DEFAULT '', fuente TEXT NOT NULL DEFAULT '',
    clave TEXT NOT NULL, duplicado_de INTEGER,
    decision_ta TEXT NOT NULL DEFAULT '', razon_ta TEXT NOT NULL DEFAULT '',
    decision_ft TEXT NOT NULL DEFAULT '', razon_ft TEXT NOT NULL DEFAULT '',
    ia_decision TEXT NOT NULL DEFAULT '', ia_razon TEXT NOT NULL DEFAULT '',   -- de 0.3 y anteriores: ya no se escriben
    creado INTEGER NOT NULL);
CREATE INDEX IF NOT EXISTS registros_rev ON registros(revision_id, clave);

CREATE TABLE IF NOT EXISTS matrices(
    id INTEGER PRIMARY KEY AUTOINCREMENT, nombre TEXT NOT NULL, columnas TEXT NOT NULL, creada INTEGER NOT NULL,
    revision_id INTEGER REFERENCES revisiones(id) ON DELETE CASCADE);          -- elegibilidad a texto completo de una revisión
CREATE TABLE IF NOT EXISTS matriz_documentos(
    matriz_id INTEGER NOT NULL REFERENCES matrices(id) ON DELETE CASCADE,
    doc_id INTEGER NOT NULL REFERENCES documentos(id) ON DELETE CASCADE,
    PRIMARY KEY(matriz_id, doc_id));
CREATE TABLE IF NOT EXISTS celdas(
    matriz_id INTEGER NOT NULL REFERENCES matrices(id) ON DELETE CASCADE,
    doc_id INTEGER NOT NULL REFERENCES documentos(id) ON DELETE CASCADE,
    columna TEXT NOT NULL, valor TEXT NOT NULL DEFAULT '', cita TEXT NOT NULL DEFAULT '', pagina INTEGER,
    estado TEXT NOT NULL DEFAULT '',                -- comprobada | revisar | no_consta | corregida
    modelo TEXT NOT NULL DEFAULT '', modificada INTEGER NOT NULL,
    PRIMARY KEY(matriz_id, doc_id, columna));

CREATE TABLE IF NOT EXISTS estrategias(
    id INTEGER PRIMARY KEY AUTOINCREMENT, revision_id INTEGER REFERENCES revisiones(id) ON DELETE SET NULL,
    consulta TEXT NOT NULL, fuentes TEXT NOT NULL,          -- JSON: [{fuente, consulta_enviada, consulta_traducida, filtros, total, estado}]
    filtros TEXT NOT NULL DEFAULT '{}', creada INTEGER NOT NULL);

CREATE TABLE IF NOT EXISTS acceso(id INTEGER PRIMARY KEY CHECK(id=1), hash TEXT NOT NULL, creado INTEGER NOT NULL);
";

/// Lo que añade 0.5. Va aparte porque la migración desde 0.3 quita antes unas tablas con los mismos nombres.
const ESQUEMA_6: &str = "
CREATE TABLE IF NOT EXISTS codigos(                 -- etiquetas para lo que se subraya; pueden ir unas dentro de otras
    id INTEGER PRIMARY KEY AUTOINCREMENT, nombre TEXT NOT NULL, descripcion TEXT NOT NULL DEFAULT '', color TEXT NOT NULL DEFAULT '',
    padre_id INTEGER REFERENCES codigos(id) ON DELETE SET NULL, creado INTEGER NOT NULL);
CREATE UNIQUE INDEX IF NOT EXISTS codigos_nombre ON codigos(coalesce(padre_id, 0), nombre COLLATE NOCASE);
CREATE TABLE IF NOT EXISTS recorte_codigos(
    recorte_id INTEGER NOT NULL REFERENCES recortes(id) ON DELETE CASCADE,
    codigo_id INTEGER NOT NULL REFERENCES codigos(id) ON DELETE CASCADE,
    PRIMARY KEY(recorte_id, codigo_id));
CREATE INDEX IF NOT EXISTS recorte_codigos_codigo ON recorte_codigos(codigo_id);
CREATE TABLE IF NOT EXISTS memos(
    id INTEGER PRIMARY KEY AUTOINCREMENT, titulo TEXT NOT NULL, texto TEXT NOT NULL DEFAULT '',
    doc_id INTEGER REFERENCES documentos(id) ON DELETE SET NULL, codigo_id INTEGER REFERENCES codigos(id) ON DELETE SET NULL,
    creado INTEGER NOT NULL, modificado INTEGER NOT NULL);

CREATE TABLE IF NOT EXISTS tesis_nodos(             -- preguntas, objetivos, hipótesis, variables y capítulos
    id INTEGER PRIMARY KEY AUTOINCREMENT, tipo TEXT NOT NULL, padre_id INTEGER REFERENCES tesis_nodos(id) ON DELETE SET NULL,
    orden INTEGER NOT NULL DEFAULT 0, titulo TEXT NOT NULL, texto TEXT NOT NULL DEFAULT '', datos TEXT NOT NULL DEFAULT '{}',
    creado INTEGER NOT NULL, modificado INTEGER NOT NULL);
CREATE TABLE IF NOT EXISTS tesis_evidencia(
    id INTEGER PRIMARY KEY AUTOINCREMENT, nodo_id INTEGER NOT NULL REFERENCES tesis_nodos(id) ON DELETE CASCADE,
    tipo TEXT NOT NULL, ref TEXT NOT NULL,          -- recorte | pregunta | documento | celda | memo, y cuál
    nota TEXT NOT NULL DEFAULT '', creado INTEGER NOT NULL,
    copia TEXT NOT NULL DEFAULT '',                 -- qué decía al unirla, por si se borra (JSON)
    UNIQUE(nodo_id, tipo, ref));
CREATE TABLE IF NOT EXISTS tesis_enlaces(           -- qué objetivos trata cada capítulo
    desde INTEGER NOT NULL REFERENCES tesis_nodos(id) ON DELETE CASCADE,
    hasta INTEGER NOT NULL REFERENCES tesis_nodos(id) ON DELETE CASCADE, PRIMARY KEY(desde, hasta));

CREATE TABLE IF NOT EXISTS vigilancias(             -- búsquedas que se repiten para ver solo lo nuevo
    id INTEGER PRIMARY KEY AUTOINCREMENT, nombre TEXT NOT NULL, consulta TEXT NOT NULL, fuentes TEXT NOT NULL DEFAULT '[]',
    filtros TEXT NOT NULL DEFAULT '{}', creada INTEGER NOT NULL, ultima INTEGER);
CREATE TABLE IF NOT EXISTS vigiladas(
    vigilancia_id INTEGER NOT NULL REFERENCES vigilancias(id) ON DELETE CASCADE, clave TEXT NOT NULL,
    obra TEXT NOT NULL DEFAULT '{}', estado TEXT NOT NULL DEFAULT 'nueva',            -- conocida | nueva | vista
    fecha INTEGER NOT NULL, PRIMARY KEY(vigilancia_id, clave));

CREATE TABLE IF NOT EXISTS decisiones(              -- las de la segunda persona que criba; las de la primera, en registros
    registro_id INTEGER NOT NULL REFERENCES registros(id) ON DELETE CASCADE, revisor TEXT NOT NULL, fase TEXT NOT NULL,
    decision TEXT NOT NULL, razon TEXT NOT NULL DEFAULT '', fecha INTEGER NOT NULL,
    como TEXT NOT NULL DEFAULT '', quien TEXT NOT NULL DEFAULT '', PRIMARY KEY(registro_id, revisor, fase));

CREATE TABLE IF NOT EXISTS metaanalisis(
    id INTEGER PRIMARY KEY AUTOINCREMENT, nombre TEXT NOT NULL, medida TEXT NOT NULL, estudios TEXT NOT NULL DEFAULT '[]',
    creado INTEGER NOT NULL, modificado INTEGER NOT NULL);

CREATE TABLE IF NOT EXISTS contradicciones(         -- propuestas de la IA: cuentan solo si la persona las acepta
    id INTEGER PRIMARY KEY AUTOINCREMENT, matriz_id INTEGER NOT NULL REFERENCES matrices(id) ON DELETE CASCADE, tema TEXT NOT NULL,
    doc_a INTEGER NOT NULL REFERENCES documentos(id) ON DELETE CASCADE, doc_b INTEGER NOT NULL REFERENCES documentos(id) ON DELETE CASCADE,
    relacion TEXT NOT NULL, detalle TEXT NOT NULL DEFAULT '{}', estado TEXT NOT NULL DEFAULT 'propuesta', fecha INTEGER NOT NULL,
    UNIQUE(matriz_id, tema, doc_a, doc_b));

CREATE TABLE IF NOT EXISTS escalas(
    id INTEGER PRIMARY KEY AUTOINCREMENT, nombre TEXT NOT NULL, siglas TEXT NOT NULL DEFAULT '', nota TEXT NOT NULL DEFAULT '', creada INTEGER NOT NULL);
CREATE UNIQUE INDEX IF NOT EXISTS escalas_nombre ON escalas(nombre COLLATE NOCASE);
CREATE TABLE IF NOT EXISTS escala_usos(
    id INTEGER PRIMARY KEY AUTOINCREMENT, escala_id INTEGER NOT NULL REFERENCES escalas(id) ON DELETE CASCADE,
    doc_id INTEGER NOT NULL REFERENCES documentos(id) ON DELETE CASCADE,
    campos TEXT NOT NULL DEFAULT '{}',              -- {items|idioma|pais|muestra|fiabilidad|factores: {valor, cita, pagina}}
    estado TEXT NOT NULL DEFAULT 'propuesta', fecha INTEGER NOT NULL, UNIQUE(escala_id, doc_id));

CREATE TABLE IF NOT EXISTS informes(                -- guías de reporte, preguntas de tribunal y cuadernos ya hechos
    id INTEGER PRIMARY KEY AUTOINCREMENT, tipo TEXT NOT NULL, nombre TEXT NOT NULL, datos TEXT NOT NULL, creado INTEGER NOT NULL);
CREATE TABLE IF NOT EXISTS usos_ia(                 -- qué se le ha pedido a la IA, para poder declararlo
    id INTEGER PRIMARY KEY AUTOINCREMENT, fecha INTEGER NOT NULL, tarea TEXT NOT NULL, modelo TEXT NOT NULL, detalle TEXT NOT NULL DEFAULT '');
";

/// Lo que añade la 1.0. `persona` queda vacía en el modo personal: la usará el modo servidor.
const ESQUEMA_7: &str = "
CREATE TABLE IF NOT EXISTS ideas(                   -- lo que dice un artículo, con la frase literal que lo sostiene
    id INTEGER PRIMARY KEY AUTOINCREMENT, doc_id INTEGER NOT NULL REFERENCES documentos(id) ON DELETE CASCADE,
    tipo TEXT NOT NULL,                             -- objetivo | concepto | metodo | hallazgo | limite | implicacion
    idea TEXT NOT NULL, cita TEXT NOT NULL, pagina INTEGER, seccion TEXT NOT NULL DEFAULT '',
    estado TEXT NOT NULL DEFAULT 'propuesta',       -- propuesta | revisar | aceptada | descartada
    modelo TEXT NOT NULL DEFAULT '', creada INTEGER NOT NULL);
CREATE INDEX IF NOT EXISTS ideas_doc ON ideas(doc_id);
";

/// 9: ética y prerregistro. Lo que se escribe, campo a campo, y las versiones que ya no cambian.
const ESQUEMA_9: &str = "
CREATE TABLE IF NOT EXISTS planes(
    clase TEXT NOT NULL, grupo TEXT NOT NULL, clave TEXT NOT NULL, valor TEXT NOT NULL, modificado INTEGER NOT NULL,
    PRIMARY KEY(clase, grupo, clave)) WITHOUT ROWID;
CREATE TABLE IF NOT EXISTS planes_congelados(
    id INTEGER PRIMARY KEY AUTOINCREMENT, clase TEXT NOT NULL, datos TEXT NOT NULL, huella TEXT NOT NULL,   -- SHA-256 de `datos`
    nota TEXT NOT NULL DEFAULT '', enlace TEXT NOT NULL DEFAULT '', creado INTEGER NOT NULL);
";

/// 10: los datos del estudio y los análisis hechos con ellos.
const ESQUEMA_10: &str = "
CREATE TABLE IF NOT EXISTS datos_tablas(
    id INTEGER PRIMARY KEY AUTOINCREMENT, nombre TEXT NOT NULL, archivo TEXT NOT NULL DEFAULT '', filas INTEGER NOT NULL, columnas INTEGER NOT NULL,
    variables TEXT NOT NULL, contenido TEXT NOT NULL,   -- JSON
    huella TEXT NOT NULL,                               -- SHA-256 del CSV que se descarga
    casos TEXT NOT NULL DEFAULT '{}',                   -- qué documento es cada caso
    creado INTEGER NOT NULL, modificado INTEGER NOT NULL);
CREATE TABLE IF NOT EXISTS datos_analisis(
    id INTEGER PRIMARY KEY AUTOINCREMENT, tabla_id INTEGER NOT NULL,  -- 0: no usa datos (tamaño de la muestra)
    tipo TEXT NOT NULL, titulo TEXT NOT NULL, pedido TEXT NOT NULL, guion TEXT NOT NULL, salida TEXT NOT NULL,
    huella TEXT NOT NULL DEFAULT '',                    -- la de los datos con los que se calculó
    nota TEXT NOT NULL DEFAULT '', creado INTEGER NOT NULL);
CREATE INDEX IF NOT EXISTS datos_analisis_tabla ON datos_analisis(tabla_id);
";

/// 14: la carta de los revisores, comentario a comentario, y las dos versiones del manuscrito.
const ESQUEMA_14: &str = "
CREATE TABLE IF NOT EXISTS revisores_rondas(
    id INTEGER PRIMARY KEY AUTOINCREMENT, titulo TEXT NOT NULL, idioma TEXT NOT NULL, carta TEXT NOT NULL,
    antes TEXT NOT NULL DEFAULT '', nombre_antes TEXT NOT NULL DEFAULT '', despues TEXT NOT NULL DEFAULT '', nombre_despues TEXT NOT NULL DEFAULT '',
    creada INTEGER NOT NULL, modificada INTEGER NOT NULL);
CREATE TABLE IF NOT EXISTS revisores_comentarios(
    id INTEGER PRIMARY KEY AUTOINCREMENT, ronda_id INTEGER NOT NULL REFERENCES revisores_rondas(id) ON DELETE CASCADE,
    revisor TEXT NOT NULL, numero INTEGER NOT NULL, orden INTEGER NOT NULL, tipo TEXT NOT NULL DEFAULT '', texto TEXT NOT NULL,
    accion TEXT NOT NULL DEFAULT '', hecho TEXT NOT NULL DEFAULT '', respuesta TEXT NOT NULL DEFAULT '', propuesta TEXT NOT NULL DEFAULT '',
    cambios TEXT NOT NULL DEFAULT '[]', apoyos TEXT NOT NULL DEFAULT '[]',   -- JSON
    lista INTEGER NOT NULL DEFAULT 0);
CREATE INDEX IF NOT EXISTS revisores_ronda ON revisores_comentarios(ronda_id, orden);
";

/// 15: el riesgo de sesgo de los estudios de cada revisión.
const ESQUEMA_15: &str = "
CREATE TABLE IF NOT EXISTS sesgo_tablas(revision_id INTEGER PRIMARY KEY REFERENCES revisiones(id) ON DELETE CASCADE, instrumento TEXT NOT NULL);
CREATE TABLE IF NOT EXISTS sesgo_juicios(             -- dominio -1: el estudio entero. Los de otro instrumento se conservan
    registro_id INTEGER NOT NULL REFERENCES registros(id) ON DELETE CASCADE, instrumento TEXT NOT NULL, dominio INTEGER NOT NULL,
    juicio TEXT NOT NULL, razon TEXT NOT NULL DEFAULT '', cita TEXT NOT NULL DEFAULT '', pagina INTEGER, fecha INTEGER NOT NULL,
    PRIMARY KEY(registro_id, instrumento, dominio));
";

/// 16: de dónde salió cada registro de una revisión, y las parejas que se parecen pero son obras distintas.
const ESQUEMA_16: &str = "
CREATE TABLE IF NOT EXISTS importaciones(
    id INTEGER PRIMARY KEY AUTOINCREMENT, revision_id INTEGER NOT NULL REFERENCES revisiones(id) ON DELETE CASCADE,
    base TEXT NOT NULL, via TEXT NOT NULL DEFAULT 'bases',   -- bases | otros
    archivo TEXT NOT NULL DEFAULT '', consulta TEXT NOT NULL DEFAULT '', filtros TEXT NOT NULL DEFAULT '', fecha TEXT NOT NULL DEFAULT '',
    resultados INTEGER, creada INTEGER NOT NULL);
CREATE INDEX IF NOT EXISTS importaciones_rev ON importaciones(revision_id);
CREATE INDEX IF NOT EXISTS registros_dup ON registros(duplicado_de) WHERE duplicado_de IS NOT NULL;
CREATE INDEX IF NOT EXISTS registros_imp ON registros(importacion_id);
CREATE TABLE IF NOT EXISTS no_duplicados(
    a INTEGER NOT NULL REFERENCES registros(id) ON DELETE CASCADE, b INTEGER NOT NULL REFERENCES registros(id) ON DELETE CASCADE,
    PRIMARY KEY(a, b)) WITHOUT ROWID;
CREATE TABLE IF NOT EXISTS sesgo_segundos(            -- revisor '': lo que puso la primera antes de pactar; '=': lo pactado
    registro_id INTEGER NOT NULL REFERENCES registros(id) ON DELETE CASCADE, instrumento TEXT NOT NULL, dominio INTEGER NOT NULL, revisor TEXT NOT NULL,
    juicio TEXT NOT NULL, razon TEXT NOT NULL DEFAULT '', cita TEXT NOT NULL DEFAULT '', pagina INTEGER, respuestas TEXT NOT NULL DEFAULT '[]', fecha INTEGER NOT NULL,
    PRIMARY KEY(registro_id, instrumento, dominio, revisor));
-- cada instrumento con su propia escala
UPDATE sesgo_juicios SET juicio='moderado' WHERE instrumento='robins-i' AND juicio='dudas';
UPDATE sesgo_juicios SET juicio='serio' WHERE instrumento='robins-i' AND juicio='alto';
UPDATE sesgo_juicios SET juicio='incierto' WHERE instrumento='quadas-2' AND juicio='sin_info';
CREATE TABLE IF NOT EXISTS certezas(                  -- GRADE: la certeza de la evidencia sobre cada resultado
    id INTEGER PRIMARY KEY AUTOINCREMENT, revision_id INTEGER NOT NULL REFERENCES revisiones(id) ON DELETE CASCADE, orden INTEGER NOT NULL,
    resultado TEXT NOT NULL, datos TEXT NOT NULL DEFAULT '{}', creada INTEGER NOT NULL, modificada INTEGER NOT NULL);
CREATE INDEX IF NOT EXISTS certezas_rev ON certezas(revision_id, orden);
";

/// Se comprueban en cada arranque, porque usan columnas que en una base antigua pone la actualización.
/// `registros_conteo` lleva todo lo que cuenta el diagrama PRISMA: con 20 000 registros, de medio segundo por clic a 20 ms.
/// `fuente` va delante para que las listas, que leen la fila entera, sigan usando `registros_rev` y no salten por la tabla.
const INDICES: &str = "
CREATE INDEX IF NOT EXISTS registros_conteo ON registros(revision_id, fuente, duplicado_de, decision_ta, decision_ft, importacion_id, razon_ft, estudio_de);
";

/// Lo último que ganó la 16, que aún no se ha publicado: también para una base de pruebas que ya estaba en ella.
fn ultimo(con: &Connection) -> rusqlite::Result<()> {
    // cómo se resolvió un desacuerdo del cribado y quién lo hizo; en una segunda decisión, si ya se comparó
    crate::migrar::anadir(con, "decisiones", &[("como", "TEXT NOT NULL DEFAULT ''"), ("quien", "TEXT NOT NULL DEFAULT ''")])?;
    crate::migrar::anadir(con, "sesgo_segundos", &[("como", "TEXT NOT NULL DEFAULT ''"), ("quien", "TEXT NOT NULL DEFAULT ''")])?; // lo mismo, en el riesgo de sesgo
    crate::migrar::anadir(con, "sesgo_tablas", &[("resultado", "TEXT NOT NULL DEFAULT ''")])?;
    crate::migrar::anadir(con, "revisiones", &[("criterios_antes", "TEXT NOT NULL DEFAULT '[]'")])?; // JSON
    crate::migrar::anadir(con, "celdas", &[("antes", "TEXT NOT NULL DEFAULT '[]'")])?; // JSON: lo que decía cada vez que alguien la corrigió
    con.execute("INSERT INTO pasajes_fts(pasajes_fts, rank) VALUES('secure-delete', 1)", [])?; // que el índice tampoco guarde lo borrado
    revision::ampliar(con)?;
    crate::abierta::tablas::preparar(con)?;
    crate::decisiones::preparar(con)?;
    crate::navegador::claves::preparar(con)?;
    crate::zotero::sincro::preparar(con)?;
    crate::codigos::tablas::preparar(con)?;
    crate::descubrir::tablas::preparar(con)?;
    crate::biblioteca::varios::preparar(con)?;
    crate::entrevistas::tablas::preparar(con)
}

const ESQUEMA_8: &str = "
CREATE TABLE IF NOT EXISTS proyecto(                -- de qué investigación es esta biblioteca y qué datos maneja
    id INTEGER PRIMARY KEY AUTOINCREMENT, nombre TEXT NOT NULL DEFAULT '', pregunta TEXT NOT NULL DEFAULT '',
    tipo TEXT NOT NULL DEFAULT '', enfoque TEXT NOT NULL DEFAULT '', paises TEXT NOT NULL DEFAULT '[]',
    datos TEXT NOT NULL DEFAULT '',                 -- '' (sin declarar) | ninguno | anonimos | identificables
    externos INTEGER NOT NULL DEFAULT 0,            -- con datos identificables: ¿se permiten modelos de fuera?
    declarado INTEGER, extra TEXT NOT NULL DEFAULT '{}', creado INTEGER NOT NULL, modificado INTEGER NOT NULL);
CREATE TABLE IF NOT EXISTS frases_decisiones(       -- del borrador: «es mía» (doc_id 0), o ese artículo lo dice o no lo dice
    clave TEXT NOT NULL, doc_id INTEGER NOT NULL DEFAULT 0, decision TEXT NOT NULL, creado INTEGER NOT NULL, PRIMARY KEY(clave, doc_id));
CREATE TABLE IF NOT EXISTS ia_textos(huella TEXT PRIMARY KEY, datos BLOB NOT NULL) WITHOUT ROWID;
CREATE TABLE IF NOT EXISTS ia_llamadas(             -- cada petición a un modelo, con lo que recibió y lo que respondió
    id INTEGER PRIMARY KEY AUTOINCREMENT, fecha INTEGER NOT NULL, persona TEXT NOT NULL DEFAULT '', tarea TEXT NOT NULL DEFAULT '',
    proveedor TEXT NOT NULL DEFAULT '', modelo TEXT NOT NULL DEFAULT '', version TEXT NOT NULL DEFAULT '',
    externo INTEGER NOT NULL DEFAULT 0, parametros TEXT NOT NULL DEFAULT '',
    sistema TEXT NOT NULL DEFAULT '', entrada TEXT NOT NULL DEFAULT '', salida TEXT NOT NULL DEFAULT '', -- huellas de ia_textos
    tokens_entrada INTEGER NOT NULL DEFAULT 0, tokens_salida INTEGER NOT NULL DEFAULT 0, segundos REAL NOT NULL DEFAULT 0,
    error TEXT NOT NULL DEFAULT '');
CREATE INDEX IF NOT EXISTS ia_llamadas_fecha ON ia_llamadas(fecha);
CREATE TABLE IF NOT EXISTS auditoria(               -- cada cambio, encadenado con el anterior: si se toca uno, se nota
    id INTEGER PRIMARY KEY AUTOINCREMENT, fecha INTEGER NOT NULL, persona TEXT NOT NULL DEFAULT '', accion TEXT NOT NULL,
    ruta TEXT NOT NULL DEFAULT '', detalle TEXT NOT NULL DEFAULT '', huella TEXT NOT NULL);
";

const SESIONES: &str = "CREATE TABLE IF NOT EXISTS sesiones(huella TEXT PRIMARY KEY, expira INTEGER NOT NULL);";

const ESQUEMA_INDICE: &str = "
CREATE TABLE IF NOT EXISTS ind.vectores(
    pasaje_id INTEGER PRIMARY KEY, modelo TEXT NOT NULL,
    huella INTEGER NOT NULL,                        -- del texto vectorizado: si el pasaje cambia, el vector ya no vale
    datos BLOB NOT NULL);
CREATE TABLE IF NOT EXISTS ind.vectores_fichas(     -- de título y resumen, para el mapa por temas
    doc_id INTEGER PRIMARY KEY, modelo TEXT NOT NULL, huella INTEGER NOT NULL, datos BLOB NOT NULL);
CREATE TABLE IF NOT EXISTS ind.vectores_ideas(
    idea_id INTEGER PRIMARY KEY, modelo TEXT NOT NULL, huella INTEGER NOT NULL, datos BLOB NOT NULL);
CREATE TABLE IF NOT EXISTS ind.miradas(             -- lo que la biblioteca dice de cada frase del borrador; se puede rehacer
    id INTEGER PRIMARY KEY AUTOINCREMENT, clave TEXT NOT NULL UNIQUE, firma TEXT NOT NULL, candidatas TEXT NOT NULL,
    completa INTEGER NOT NULL, datos TEXT NOT NULL, creada INTEGER NOT NULL);
CREATE TABLE IF NOT EXISTS ind.referencias(         -- la lista de referencias de cada documento, según Crossref
    doc_id INTEGER NOT NULL, orden INTEGER NOT NULL, doi TEXT NOT NULL DEFAULT '', titulo TEXT NOT NULL DEFAULT '',
    autor TEXT NOT NULL DEFAULT '', anio INTEGER, revista TEXT NOT NULL DEFAULT '', texto TEXT NOT NULL DEFAULT '',
    PRIMARY KEY(doc_id, orden));
CREATE TABLE IF NOT EXISTS ind.referencias_estado(  -- `doi`: con cuál se pidió; si el documento cambia de DOI, ya no vale
    doc_id INTEGER PRIMARY KEY, doi TEXT NOT NULL, estado TEXT NOT NULL, total INTEGER NOT NULL DEFAULT 0, fecha INTEGER NOT NULL);
";

pub fn ruta_indice(ruta: &Path) -> PathBuf {
    ruta.with_file_name("indice.sqlite")
}

/// Conexión con los ajustes de RAGIS (WAL, claves foráneas, espera ante bloqueos) y el índice adjunto.
pub fn abrir(ruta: &Path) -> rusqlite::Result<Connection> {
    let mut con = Connection::open(ruta)?;
    con.busy_timeout(std::time::Duration::from_secs(30))?;
    // Las transacciones piden turno para escribir desde el principio. Con las de siempre, la que lee y luego escribe falla en el
    // acto («database is locked») si otra escribió en medio: ahí SQLite no espera, por mucho que se le diga cuánto.
    con.set_transaction_behavior(rusqlite::TransactionBehavior::Immediate);
    // lo que se borra o se corrige (el nombre de un participante) se sobrescribe con ceros, no se queda en un hueco del archivo
    con.execute_batch("PRAGMA journal_mode=WAL; PRAGMA foreign_keys=ON; PRAGMA synchronous=NORMAL; PRAGMA main.secure_delete=ON;")?;
    con.execute("ATTACH DATABASE ? AS ind", [ruta_indice(ruta).to_string_lossy()])?;
    con.execute_batch("PRAGMA ind.journal_mode=WAL; PRAGMA ind.synchronous=NORMAL; PRAGMA ind.secure_delete=ON;")?;
    con.create_scalar_function("huella", 3, FunctionFlags::SQLITE_UTF8 | FunctionFlags::SQLITE_DETERMINISTIC, |c| {
        Ok(huella(&[c.get_raw(0).as_str()?, c.get_raw(1).as_str()?, c.get_raw(2).as_str()?]))
    })?;
    let datos = ruta.parent().unwrap_or(Path::new("")).to_path_buf();
    con.create_scalar_function("firma", 3, FunctionFlags::SQLITE_UTF8 | FunctionFlags::SQLITE_DETERMINISTIC, |c| {
        Ok(crate::formatos::firma(c.get_raw(0).as_str()?, c.get_raw(1).as_str()?, &crate::formatos::Libro::de_texto(c.get_raw(2).as_str()?)).to_string())
    })?;
    con.create_collation("ES", crate::texto::comparar)?;
    con.create_scalar_function("original", 1, FunctionFlags::SQLITE_UTF8, move |c| Ok(original(&datos, c.get_raw(0).as_str()?)))?;
    Ok(con)
}

/// Dónde está un original. Los que guarda RAGIS se apuntan desde la carpeta de datos, para que copiarla o moverla no los pierda.
fn original(datos: &Path, guardado: &str) -> String {
    let p = Path::new(guardado);
    let aqui = match p.file_name() {
        _ if guardado.is_empty() => return String::new(),
        _ if p.is_relative() => datos.join(p),
        // apuntado con la ruta entera de otra carpeta de datos: vale el de aquí, que es el mismo (su nombre empieza por su huella)
        Some(n) if p.parent().is_some_and(|x| x.ends_with("originales")) && datos.join("originales").join(n).is_file() => datos.join("originales").join(n),
        _ => p.to_path_buf(),
    };
    aqui.to_string_lossy().into_owned()
}

/// Cómo se apunta un original: desde la carpeta de datos si está dentro; si no, la ruta entera.
pub fn apuntar(con: &Connection, ruta: &str) -> String {
    let (datos, p) = (con.path().and_then(|p| Path::new(p).parent()).unwrap_or(Path::new("")), Path::new(ruta));
    // SQLite da su ruta sin enlaces («/private/var» por «/var»)
    let de_verdad = || Some(p.parent()?.canonicalize().ok()?.join(p.file_name()?).strip_prefix(datos.canonicalize().ok()?).ok()?.to_path_buf());
    let dentro = if datos.as_os_str().is_empty() { None } else { p.strip_prefix(datos).ok().map(Path::to_path_buf).or_else(de_verdad) };
    dentro.map_or_else(|| ruta.to_string(), |r| r.to_string_lossy().into_owned())
}

/// Los que una versión anterior apuntó con la ruta entera.
fn apuntar_todos(con: &Connection) -> rusqlite::Result<()> {
    let v: Vec<(i64, String)> = con.prepare("SELECT id, original(archivo) FROM documentos WHERE archivo LIKE '/%'")?.query_map([], |r| Ok((r.get(0)?, r.get(1)?)))?.collect::<Result<_, _>>()?;
    for (id, ruta) in v {
        let corta = apuntar(con, &ruta);
        if corta != ruta {
            con.execute("UPDATE documentos SET archivo=? WHERE id=?", rusqlite::params![corta, id])?;
        }
    }
    Ok(())
}

/// Huella de 64 bits (FNV-1a) de lo que se vectoriza: el título, la sección y el texto del pasaje.
pub(crate) fn huella(partes: &[&str]) -> i64 {
    let mut h: u64 = 0xcbf2_9ce4_8422_2325;
    for p in partes {
        for b in p.bytes().chain([0]) {
            h = (h ^ b as u64).wrapping_mul(0x100_0000_01b3);
        }
    }
    h as i64
}

/// Crea o actualiza el esquema. Se llama una vez al arrancar. Una base con datos se copia antes de cambiarla: la versión
/// anterior del programa no podría abrirla después.
pub fn preparar(ruta: &Path) -> Result<(), String> {
    let v: i64 = if ruta.is_file() { abrir(ruta).and_then(|c| c.query_row("PRAGMA main.user_version", [], |r| r.get(0))).map_err(|e| e.to_string())? } else { 0 };
    if v > 0 && v < VERSION_ESQUEMA {
        crate::respaldo::antes_de_actualizar(ruta, v)?;
    }
    poner_al_dia(ruta)
}

/// Lo mismo sin copia previa, para cuando ya la hay (al restaurar).
pub(crate) fn poner_al_dia(ruta: &Path) -> Result<(), String> {
    let texto = |e: rusqlite::Error| e.to_string();
    let con = abrir(ruta).map_err(texto)?;
    let v: i64 = con.query_row("PRAGMA main.user_version", [], |r| r.get(0)).map_err(texto)?;
    if v > VERSION_ESQUEMA {
        return Err(format!("esta base es de una versión más nueva de RAGIS (esquema {v}); no se toca para no dañarla"));
    }
    con.execute_batch(ESQUEMA).map_err(texto)?;
    con.execute_batch(ESQUEMA_INDICE).map_err(texto)?;
    if v < VERSION_ESQUEMA {
        crate::migrar::migrar(&con, ruta, v)?;
        con.execute_batch(SESIONES).map_err(texto)?;
        con.execute_batch(ESQUEMA_6).map_err(texto)?;
        con.execute_batch(ESQUEMA_7).map_err(texto)?;
        con.execute_batch(ESQUEMA_8).map_err(texto)?;
        con.execute_batch(ESQUEMA_9).map_err(texto)?;
        con.execute_batch(ESQUEMA_10).map_err(texto)?;
        con.execute_batch(ESQUEMA_14).map_err(texto)?;
        con.execute_batch(ESQUEMA_15).map_err(texto)?;
        // quién decidió como primera persona, y si las demás tienen que esperar a decidir para verlo (solo en equipos)
        let nombre = "TEXT NOT NULL DEFAULT ''";
        crate::migrar::anadir(&con, "registros", &[("importacion_id", "INTEGER"), ("estudio_de", "INTEGER"), ("mas", nombre), ("quien_ta", nombre), ("quien_ft", nombre)]).map_err(texto)?;
        crate::migrar::anadir(&con, "revisiones", &[("a_ciegas", "INTEGER NOT NULL DEFAULT 0"), ("sesgo_a_ciegas", "INTEGER NOT NULL DEFAULT 0")]).map_err(texto)?;
        crate::migrar::anadir(&con, "metaanalisis", &[("metodo", "TEXT NOT NULL DEFAULT 'reml'"), ("grupo", "TEXT NOT NULL DEFAULT ''"), ("moderador", "TEXT NOT NULL DEFAULT ''")]).map_err(texto)?;
        crate::migrar::anadir(&con, "sesgo_juicios", &[("respuestas", "TEXT NOT NULL DEFAULT '[]'"), ("quien", nombre)]).map_err(texto)?;
        con.execute_batch(ESQUEMA_16).map_err(texto)?;
        crate::migrar::anadir(&con, "tesis_evidencia", &[("copia", "TEXT NOT NULL DEFAULT ''")]).map_err(texto)?;
        crate::revision::importaciones::migrar(&con).map_err(texto)?;
        crate::migrar::numeros::fijar(&con).map_err(|e| format!("migración de la base: {e}"))?;
        crate::tesis::copiar_lo_unido(&con).map_err(texto)?;
        apuntar_todos(&con).map_err(texto)?;
        con.execute_batch(&format!("PRAGMA main.user_version={VERSION_ESQUEMA}")).map_err(texto)?;
    }
    ultimo(&con).map_err(texto)?;
    con.execute_batch(INDICES).map_err(texto)
}

/// Base nueva y vacía en la carpeta temporal.
#[cfg(test)]
pub fn de_prueba(nombre: &str) -> Connection {
    let dir = std::env::temp_dir().join(format!("rr-{nombre}-{}", crate::util::unico()));
    std::fs::create_dir_all(&dir).unwrap();
    let ruta = dir.join("ragis.sqlite");
    preparar(&ruta).unwrap();
    abrir(&ruta).unwrap()
}

#[cfg(test)]
mod pruebas;
