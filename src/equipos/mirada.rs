//! Con qué ojos lee cada persona de un servidor de equipos. Al leer, unas tablas se cambian por vistas: quien no tiene «Datos
//! del estudio» no ve a los participantes (`participantes`), y quien criba a ciegas ve que otra persona ya decidió, pero no
//! qué. Como lo hace la base, ninguna pantalla ni archivo, ni los que se escriban mañana, puede enseñarlo por descuido.
use super::participantes;
use crate::estado::Escribe;
use rusqlite::Connection;
use std::future::Future;
use std::sync::Arc;

/// Lo que se ve en lugar de una decisión de otra persona.
pub const TAPADO: &str = "?";

#[derive(Clone)]
pub struct Mirada {
    pub nombre: Arc<str>,
    /// ¿Puede leer lo de los participantes?
    pub datos: bool,
}

tokio::task_local! { static MIRA: Mirada }

/// Atiende una lectura con los ojos de esa persona.
pub async fn con<F: Future>(m: Mirada, f: F) -> F::Output {
    MIRA.scope(m, f).await
}

/// Lo mismo para lo que se hace de una vez, sin esperas: la base trabaja en otro hilo.
pub fn dentro<T>(m: Option<Mirada>, f: impl FnOnce() -> T) -> T {
    match m {
        Some(m) => MIRA.sync_scope(m, f),
        None => f(),
    }
}

/// De quién es la lectura de ahora. Nada en el modo personal, ni al escribir.
pub fn actual() -> Option<Mirada> {
    MIRA.try_with(Mirada::clone).ok()
}

fn yo(con: &Connection) -> rusqlite::Result<()> {
    con.execute_batch("CREATE TEMP TABLE yo(nombre TEXT NOT NULL); INSERT INTO yo VALUES ('');")?;
    con.execute_batch(&format!("CREATE TEMP VIEW codifico_a_ciegas AS SELECT doc_id FROM main.cod_segundas WHERE persona={YO} AND comparada IS NULL AND apartada='';"))
}

/// Las vistas van en la base temporal de la conexión, que SQLite mira antes que la principal.
pub fn preparar(con: &Connection, datos: bool) -> rusqlite::Result<()> {
    yo(con)?;
    ciegas(con)?;
    extraccion(con, datos)?;
    // las dos de las celdas ya van sin los participantes: una tabla solo admite una vista
    // cuántos recortes tenía un código que se unió o se borró es algo que se sabe de las entrevistas
    let cuantos = if datos { "CASE WHEN EXISTS(SELECT 1 FROM temp.codifico_a_ciegas) THEN 0 ELSE t.recortes END" } else { "0" };
    let v = columnas(con, "codigos_historia", &[("recortes", cuantos.into())])?;
    con.execute_batch(&format!("CREATE TEMP VIEW codigos_historia AS SELECT {v} FROM main.codigos_historia t;"))?;
    if datos { codificacion(con, &["celdas", "celdas_segundas"]) } else { participantes::apartar(con, &["celdas", "celdas_segundas"]) }
}

/// Lo que se le contesta a quien codifica a ciegas y toca, sin verlo, lo de la otra persona.
pub const A_CIEGAS: &str = "Estás codificando esa entrevista a ciegas: sus recortes, memos, ideas y celdas se cambian cuando se comparen las dos codificaciones.";

/// La conexión con la que escribe o pregunta quien codifica a ciegas. SQLite no deja escribir en una vista: las tablas de
/// `escribe` se quedan sin ella, y unos disparadores cuidan las filas que no ve.
pub fn preparar_a_ciegas(con: &Connection, escribe: Escribe) -> rusqlite::Result<()> {
    yo(con)?;
    codificacion(con, escribe)?;
    let no = format!("BEGIN SELECT RAISE(ABORT, '{A_CIEGAS}'); END;");
    let suya = "old.doc_id IN (SELECT doc_id FROM temp.codifico_a_ciegas)";
    let evidencia = DE_EVIDENCIA.replace("t.", "old.");
    // borrar la entrevista se lleva antes esta fila, y con ella lo que diría que las demás son suyas
    con.execute_batch(&format!("CREATE TEMP TRIGGER no_borra_segunda BEFORE DELETE ON main.cod_segundas WHEN old.id IN (SELECT id FROM main.cod_segundas WHERE persona={YO} AND comparada IS NULL AND apartada='') {no}"))?;
    con.execute_batch(
        &[("recortes", "", suya), ("memos", " OF titulo, texto, doc_id", suya), ("ideas", "", suya), ("celdas", "", suya), ("tesis_evidencia", " OF nota", &evidencia)]
            .iter()
            .map(|(t, columnas, cual)| format!("CREATE TEMP TRIGGER no_cambia_{t} BEFORE UPDATE{columnas} ON main.{t} WHEN {cual} {no}\nCREATE TEMP TRIGGER no_borra_{t} BEFORE DELETE ON main.{t} WHEN {cual} {no}\n"))
            .collect::<String>(),
    )
}

/// En cuáles de las tapadas escribe cada parte de la API. La que no está aquí las ve todas tapadas y no escribe en ninguna.
/// `ruta`: la dirección, con «/api/».
pub fn escribe_a_ciegas(ruta: &str) -> Escribe {
    let r = ruta.strip_prefix("/api/").unwrap_or("");
    match r.split('/').next().unwrap_or("") {
        "tesis" => &["tesis_evidencia"],
        "propios" => TAPADAS,
        // leen las celdas y no las cambian
        "matrices" if r.ends_with("/sintesis") || r.ends_with("/contradicciones") => &[],
        _ => match participantes::escribe(ruta) {
            v if v.contains(&"documentos") => TAPADAS,
            v => v,
        },
    }
}

pub fn poner(con: &Connection, nombre: &str) -> rusqlite::Result<()> {
    con.execute("UPDATE temp.yo SET nombre=?", [nombre])?;
    Ok(())
}

const YO: &str = "(SELECT nombre FROM temp.yo)";

/// ¿Ha decidido `yo` todos los registros de la revisión `v` en esa fase, como primera o como segunda persona?
fn termino(fase: &str, yo: &str) -> String {
    let solo = if fase == "ft" { "AND r.decision_ta='incluir'" } else { "" };
    format!(
        "NOT EXISTS(SELECT 1 FROM main.registros r WHERE r.revision_id=v.id AND r.duplicado_de IS NULL {solo} AND NOT (r.decision_{fase}<>'' AND r.quien_{fase}={yo})
           AND NOT EXISTS(SELECT 1 FROM main.decisiones d WHERE d.registro_id=r.id AND d.fase='{fase}' AND d.revisor={yo}))"
    )
}

/// Cuándo ve `yo` las decisiones de los demás en esa fase: si están abiertas o ya ha terminado. A texto completo hace falta ver
/// además las de título, porque solo llega ahí lo que se incluyó.
fn a_la_vista(fase: &str, yo: &str) -> String {
    let ta = termino("ta", yo);
    if fase == "ta" { format!("(v.a_ciegas=0 OR {ta})") } else { format!("(v.a_ciegas=0 OR ({ta} AND {}))", termino("ft", yo)) }
}

/// En el riesgo de sesgo se va estudio a estudio: se ve lo de los demás cuando se han valorado las mismas casillas que ellos.
fn estudio_a_la_vista(registro: &str, instrumento: &str, yo: &str) -> String {
    let todas = format!("(SELECT dominio, quien FROM main.sesgo_juicios WHERE registro_id={registro} AND instrumento={instrumento} UNION ALL SELECT dominio, revisor FROM main.sesgo_segundos WHERE registro_id={registro} AND instrumento={instrumento} AND revisor NOT IN ('','='))");
    format!(
        "(EXISTS(SELECT 1 FROM main.registros r JOIN main.revisiones v ON v.id=r.revision_id WHERE r.id={registro} AND v.sesgo_a_ciegas=0)
          OR (EXISTS(SELECT 1 FROM {todas} WHERE quien={yo})
              AND NOT EXISTS(SELECT 1 FROM {todas} o WHERE o.dominio>=0 AND o.quien<>{yo} AND NOT EXISTS(SELECT 1 FROM {todas} m WHERE m.quien={yo} AND m.dominio=o.dominio))))"
    )
}

/// Las columnas de una tabla, con las de `cambian` puestas de otra forma.
fn columnas(con: &Connection, tabla: &str, cambian: &[(&str, String)]) -> rusqlite::Result<String> {
    let v: Vec<String> = con.prepare(&format!("SELECT name FROM pragma_table_info('{tabla}', 'main')"))?.query_map([], |r| r.get(0))?.collect::<Result<_, _>>()?;
    Ok(v.iter().map(|c| cambian.iter().find(|x| x.0 == c).map_or_else(|| format!("t.{c}"), |x| format!("{} AS {c}", x.1))).collect::<Vec<_>>().join(", "))
}

fn ciegas(con: &Connection) -> rusqlite::Result<()> {
    // sin depender de la fila, SQLite las calcula una vez por consulta
    let abiertas = |fase: &str| format!("t.revision_id IN (SELECT id FROM temp.a_la_vista_{fase})");
    let ta = format!("(t.decision_ta='' OR t.quien_ta={YO} OR {})", abiertas("ta"));
    let ft = format!("(t.decision_ft='' OR t.quien_ft={YO} OR {})", abiertas("ft"));
    let registros = columnas(
        con,
        "registros",
        &[
            ("decision_ta", format!("CASE WHEN {ta} THEN t.decision_ta ELSE '{TAPADO}' END")),
            ("razon_ta", format!("CASE WHEN {ta} THEN t.razon_ta ELSE '' END")),
            // que haya decisión a texto completo ya dice que se incluyó por título
            ("decision_ft", format!("CASE WHEN NOT {ta} THEN '' WHEN {ft} THEN t.decision_ft ELSE '{TAPADO}' END")),
            ("razon_ft", format!("CASE WHEN {ta} AND {ft} THEN t.razon_ft ELSE '' END")),
        ],
    )?;
    let ve = estudio_a_la_vista("t.registro_id", "t.instrumento", YO);
    let si = |c: &str, si_no: &str| (format!("CASE WHEN t.quien={YO} OR {ve} THEN t.{c} ELSE {si_no} END"), c.to_string());
    let tapadas: Vec<(String, String)> = vec![si("juicio", &format!("'{TAPADO}'")), si("razon", "''"), si("cita", "''"), si("pagina", "NULL"), si("respuestas", "'[]'")];
    let juicios = columnas(con, "sesgo_juicios", &tapadas.iter().map(|(x, c)| (c.as_str(), x.clone())).collect::<Vec<_>>())?;
    con.execute_batch(&format!(
        "CREATE TEMP VIEW a_la_vista_ta AS SELECT v.id FROM main.revisiones v WHERE {};
         CREATE TEMP VIEW a_la_vista_ft AS SELECT v.id FROM main.revisiones v WHERE {};
         CREATE TEMP VIEW registros AS SELECT {registros} FROM main.registros t;
         CREATE TEMP VIEW decisiones AS SELECT t.* FROM main.decisiones t WHERE t.revisor={YO}
             OR (t.fase='ta' AND (SELECT revision_id FROM main.registros r WHERE r.id=t.registro_id) IN (SELECT id FROM temp.a_la_vista_ta))
             OR (t.fase='ft' AND (SELECT revision_id FROM main.registros r WHERE r.id=t.registro_id) IN (SELECT id FROM temp.a_la_vista_ft));
         CREATE TEMP VIEW sesgo_juicios AS SELECT {juicios} FROM main.sesgo_juicios t;
         CREATE TEMP VIEW sesgo_segundos AS SELECT t.* FROM main.sesgo_segundos t WHERE t.revisor={YO} OR {ve};
         CREATE TEMP VIEW matrices AS SELECT t.* FROM main.matrices t WHERE t.revision_id IS NULL OR t.revision_id IN (SELECT id FROM temp.a_la_vista_ta);",
        a_la_vista("ta", YO),
        a_la_vista("ft", YO),
    ))
}

/// ¿Ve `yo` la celda `t` de una matriz? Quien se apunta a extraer a ciegas, la suya; y la de otra persona, cuando ha sacado del
/// mismo estudio todo lo que sacaron las demás. Quien no se ha apuntado las ve como siempre.
pub fn celda_a_la_vista(yo: &str) -> String {
    format!(
        "(t.quien={yo} OR NOT EXISTS(SELECT 1 FROM main.matriz_extractores e WHERE e.matriz_id=t.matriz_id AND e.revisor={yo} AND e.a_ciegas=1)
          OR NOT EXISTS(SELECT 1 FROM main.celdas o WHERE o.matriz_id=t.matriz_id AND o.doc_id=t.doc_id AND o.quien<>{yo}
              AND NOT EXISTS(SELECT 1 FROM main.celdas_segundas m WHERE m.matriz_id=o.matriz_id AND m.doc_id=o.doc_id AND m.columna=o.columna AND m.revisor={yo})))"
    )
}

/// La extracción por dos personas. De la segunda solo se ve lo que la primera ya dio por hecho: si no, le daría la respuesta.
fn extraccion(con: &Connection, datos: bool) -> rusqlite::Result<()> {
    let ve = celda_a_la_vista(YO);
    let si = |c: &str, si_no: &str| format!("CASE WHEN {ve} THEN t.{c} ELSE {si_no} END");
    let celdas = columnas(con, "celdas", &[("valor", si("valor", "''")), ("cita", si("cita", "''")), ("pagina", si("pagina", "NULL")), ("estado", si("estado", "'tapada'")), ("antes", si("antes", "'[]'"))])?;
    let suyas = if datos { "t.doc_id NOT IN (SELECT doc_id FROM temp.codifico_a_ciegas)".to_string() } else { format!("NOT {}", participantes::DE_LISTA) };
    con.execute_batch(&format!(
        "CREATE TEMP VIEW celdas AS SELECT {celdas} FROM main.celdas t WHERE {suyas};
         CREATE TEMP VIEW celdas_segundas AS SELECT t.* FROM main.celdas_segundas t WHERE {suyas} AND (t.revisor={YO}
             OR (EXISTS(SELECT 1 FROM main.celdas c WHERE c.matriz_id=t.matriz_id AND c.doc_id=t.doc_id AND c.columna=t.columna AND c.estado<>'revisar') AND {}));",
        ve.replace("t.quien=", "0=")
    ))
}

/// ¿Es de una entrevista que `yo` codifica a ciegas?
const DE_CIEGAS: &str = "t.doc_id IN (SELECT doc_id FROM temp.codifico_a_ciegas)";
const DE_EVIDENCIA: &str = "coalesce(CASE t.tipo
             WHEN 'recorte' THEN (SELECT doc_id FROM main.recortes WHERE id=t.ref) WHEN 'memo' THEN (SELECT doc_id FROM main.memos WHERE id=t.ref)
             WHEN 'idea' THEN (SELECT doc_id FROM main.ideas WHERE id=t.ref) WHEN 'documento' THEN CAST(t.ref AS INTEGER)
             WHEN 'fila' THEN CAST(substr(t.ref, instr(t.ref, ':')+1) AS INTEGER) END, 0) IN (SELECT doc_id FROM temp.codifico_a_ciegas)";
/// Una respuesta que se sacó contando celdas de esa entrevista las enseña; la que solo cita su texto, no.
const DE_PREGUNTA: &str = "EXISTS(SELECT 1 FROM temp.codifico_a_ciegas) AND t.con_propios=1 AND EXISTS(SELECT 1 FROM main.preguntas p, json_tree(CASE WHEN json_valid(p.detalle) THEN p.detalle ELSE '[]' END) j
             WHERE coalesce(p.hilo, p.id)=coalesce(t.hilo, t.id) AND j.key='doc_id' AND j.value IN (SELECT doc_id FROM temp.codifico_a_ciegas))";
const TAPADAS: Escribe = &["recortes", "memos", "ideas", "tesis_evidencia", "celdas", "celdas_segundas", "cod_marcas", "preguntas"];

/// Quien codifica a ciegas una entrevista no ve cómo la codificó la primera persona ni lo que escribió sobre ella (memos, ideas,
/// su fila en las matrices, notas de la tesis), y nadie ve lo suyo, hasta que se comparan. (Quien no tiene «Datos del estudio»
/// no ve ninguna de estas tablas.) `sin`: las que se quedan como están.
fn codificacion(con: &Connection, sin: &[&str]) -> rusqlite::Result<()> {
    let suyas = format!("t.segunda_id NOT IN (SELECT id FROM main.cod_segundas WHERE comparada IS NOT NULL OR persona={YO})");
    for tabla in TAPADAS.iter().filter(|t| !sin.contains(t)) {
        let tapa = match *tabla {
            "memos" => format!("t.doc_id IS NOT NULL AND {DE_CIEGAS}"),
            "tesis_evidencia" => DE_EVIDENCIA.into(),
            "preguntas" => DE_PREGUNTA.into(),
            "cod_marcas" => suyas.clone(),
            _ => DE_CIEGAS.into(),
        };
        con.execute_batch(&format!("CREATE TEMP VIEW {tabla} AS SELECT t.* FROM main.{tabla} t WHERE NOT ({tapa});"))?;
    }
    Ok(())
}

/// ¿Es la matriz de elegibilidad de una revisión que `quien` aún criba a ciegas? Sus filas son lo que incluyó otra persona.
pub fn elegibilidad_tapada(con: &Connection, matriz: i64, quien: &str) -> rusqlite::Result<bool> {
    con.prepare_cached(&format!("SELECT 1 FROM main.matrices m JOIN main.revisiones v ON v.id=m.revision_id WHERE m.id=?1 AND NOT {}", a_la_vista("ta", "?2")))?.exists(rusqlite::params![matriz, quien])
}

/// ¿Tiene `quien` algo a ciegas en este proyecto: una entrevista, o el cribado de una revisión con su matriz de elegibilidad?
pub fn algo_a_ciegas(con: &Connection, quien: &str) -> rusqlite::Result<bool> {
    Ok(codifica(con, quien)? || con.prepare_cached("SELECT 1 FROM main.matrices m JOIN main.revisiones v ON v.id=m.revision_id WHERE v.a_ciegas=1")?.exists([])?)
}

/// ¿Codifica `quien` alguna entrevista a ciegas ahora?
pub fn codifica(con: &Connection, quien: &str) -> rusqlite::Result<bool> {
    con.prepare_cached("SELECT 1 FROM main.cod_segundas WHERE persona=? AND comparada IS NULL AND apartada=''")?.exists([quien])
}

/// ¿Ve ya `quien` lo que decidieron los demás en esa fase? Para lo que escribe, que no pasa por las vistas.
pub fn ve_fase(con: &Connection, revision: i64, quien: &str, fase: &str) -> rusqlite::Result<bool> {
    con.prepare_cached(&format!("SELECT 1 FROM main.revisiones v WHERE v.id=?1 AND {}", a_la_vista(if fase == "ft" { "ft" } else { "ta" }, "?2")))?.exists(rusqlite::params![revision, quien])
}

/// ¿Ve ya `quien` cómo valoraron los demás ese estudio?
pub fn ve_estudio(con: &Connection, registro: i64, instrumento: &str, quien: &str) -> rusqlite::Result<bool> {
    con.prepare_cached(&format!("SELECT 1 WHERE {}", estudio_a_la_vista("?1", "?2", "?3")))?.exists(rusqlite::params![registro, instrumento, quien])
}

#[cfg(test)]
mod pruebas {
    use super::*;

    fn base() -> (std::path::PathBuf, Connection) {
        let con = crate::db::de_prueba("mirada");
        con.execute_batch(
            "INSERT INTO revisiones(id,nombre,creada,a_ciegas,sesgo_a_ciegas) VALUES (1,'R',0,1,1);
             INSERT INTO registros(id,revision_id,titulo,clave,creado,decision_ta,razon_ta,quien_ta) VALUES (1,1,'A','a',0,'incluir','','Ana'),(2,1,'B','b',0,'excluir','otra población','Ana'),(3,1,'C','c',0,'','','');
             INSERT INTO decisiones(registro_id,revisor,fase,decision,razon,fecha) VALUES (1,'Beto','ta','excluir','no mide',0);",
        )
        .unwrap();
        (std::path::PathBuf::from(con.path().unwrap()), con)
    }

    fn ojos(ruta: &std::path::Path, quien: &str) -> Connection {
        let c = crate::db::abrir(ruta).unwrap();
        preparar(&c, true).unwrap();
        poner(&c, quien).unwrap();
        c
    }

    fn lista(c: &Connection, sql: &str) -> Vec<String> {
        c.prepare(sql).unwrap().query_map([], |r| r.get(0)).unwrap().map(Result::unwrap).collect()
    }

    const TA: &str = "SELECT decision_ta || '·' || razon_ta FROM registros ORDER BY id";

    #[test]
    fn cada_quien_ve_lo_suyo_hasta_que_termina() {
        let (ruta, con) = base();
        let (ana, beto, eva) = (ojos(&ruta, "Ana"), ojos(&ruta, "Beto"), ojos(&ruta, "Eva"));
        assert_eq!(lista(&ana, TA), ["incluir·", "excluir·otra población", "·"]);
        assert_eq!(lista(&beto, TA), ["?·", "?·", "·"]);
        assert_eq!(lista(&ana, "SELECT revisor FROM decisiones"), Vec::<String>::new());
        assert_eq!(lista(&beto, "SELECT decision FROM decisiones"), ["excluir"]);
        assert!(!ve_fase(&con, 1, "Ana", "ta").unwrap());
        // Beto decide lo que falta: el 2 como segunda persona y el 3 como primera
        con.execute_batch("INSERT INTO decisiones(registro_id,revisor,fase,decision,razon,fecha) VALUES (2,'Beto','ta','excluir','',0); UPDATE registros SET decision_ta='incluir', quien_ta='Beto' WHERE id=3;").unwrap();
        assert_eq!(lista(&beto, TA), ["incluir·", "excluir·otra población", "incluir·"], "ya terminó");
        assert_eq!(lista(&ana, TA)[2], "?·", "a Ana le falta el 3");
        assert_eq!(lista(&eva, TA), ["?·", "?·", "?·"]);
        assert!(ve_fase(&con, 1, "Beto", "ta").unwrap() && !ve_fase(&con, 1, "Beto", "ft").unwrap() && !ve_fase(&con, 1, "Eva", "ta").unwrap());
        // un registro repetido no hay que cribarlo
        con.execute_batch("INSERT INTO registros(id,revision_id,titulo,clave,creado,duplicado_de) VALUES (4,1,'A','a',0,1)").unwrap();
        assert!(ve_fase(&con, 1, "Beto", "ta").unwrap());
        // y abrirlas las enseña a todo el mundo
        con.execute_batch("UPDATE revisiones SET a_ciegas=0").unwrap();
        assert_eq!(lista(&eva, TA)[..3], ["incluir·", "excluir·otra población", "incluir·"]);
    }

    #[test]
    fn a_texto_completo_no_se_adivina_lo_incluido() {
        let (ruta, con) = base();
        con.execute_batch("UPDATE registros SET decision_ft='excluir', razon_ft='otro diseño', quien_ft='Ana' WHERE id=1; INSERT INTO matrices(id,nombre,columnas,creada,revision_id) VALUES (1,'Elegibilidad','[]',0,1),(2,'Otra','[]',0,NULL);").unwrap();
        let beto = ojos(&ruta, "Beto");
        let ft = "SELECT decision_ta || '·' || decision_ft || '·' || razon_ft FROM registros WHERE id=1";
        assert_eq!(lista(&beto, ft), ["?··"], "un «?» a texto completo diría que se incluyó por título");
        assert_eq!(lista(&beto, "SELECT nombre FROM matrices"), ["Otra"]);
        con.execute_batch("INSERT INTO decisiones(registro_id,revisor,fase,decision,razon,fecha) VALUES (2,'Beto','ta','excluir','',0),(3,'Beto','ta','excluir','',0)").unwrap();
        assert_eq!(lista(&beto, ft), ["incluir·?·"]);
        assert_eq!(lista(&beto, "SELECT nombre FROM matrices").len(), 2);
        con.execute_batch("INSERT INTO decisiones(registro_id,revisor,fase,decision,razon,fecha) VALUES (1,'Beto','ft','incluir','',0)").unwrap();
        assert_eq!(lista(&beto, ft), ["incluir·excluir·otro diseño"]);
    }

    #[test]
    fn el_riesgo_de_sesgo_estudio_a_estudio() {
        let (ruta, con) = base();
        con.execute_batch(
            "INSERT INTO sesgo_juicios(registro_id,instrumento,dominio,juicio,razon,fecha,quien) VALUES (1,'rob2',0,'alto','sin cegar',0,'Ana'),(1,'rob2',1,'bajo','',0,'Ana'),(2,'rob2',0,'bajo','',0,'Ana');
             INSERT INTO sesgo_segundos(registro_id,instrumento,dominio,revisor,juicio,fecha) VALUES (1,'rob2',0,'Beto','bajo',0);",
        )
        .unwrap();
        let (ana, beto) = (ojos(&ruta, "Ana"), ojos(&ruta, "Beto"));
        let j = "SELECT juicio || '·' || razon FROM sesgo_juicios ORDER BY registro_id, dominio";
        assert_eq!(lista(&beto, j), ["?·", "?·", "?·"], "le falta una casilla del primero");
        assert_eq!(lista(&ana, j), ["alto·sin cegar", "bajo·", "bajo·"]);
        assert_eq!(lista(&ana, "SELECT juicio FROM sesgo_segundos"), ["bajo"], "Ana ya lo había valorado");
        con.execute_batch("INSERT INTO sesgo_segundos(registro_id,instrumento,dominio,revisor,juicio,fecha) VALUES (1,'rob2',1,'Beto','bajo',0)").unwrap();
        assert_eq!(lista(&beto, j), ["alto·sin cegar", "bajo·", "?·"]);
        assert!(ve_estudio(&con, 1, "rob2", "Beto").unwrap() && !ve_estudio(&con, 2, "rob2", "Beto").unwrap());
        con.execute_batch("UPDATE revisiones SET sesgo_a_ciegas=0").unwrap();
        assert_eq!(lista(&beto, j), ["alto·sin cegar", "bajo·", "bajo·"]);
    }
}
