//! Lo que dicen los participantes (entrevistas, diarios: documentos «propios») solo lo lee quien tiene «Datos del estudio».
//! Al leer, las tablas se cambian por vistas que no los tienen: ninguna consulta, ni las que se escriban mañana, los ve.
//! Al escribir, se niega lo que nombre uno de esos documentos; y si algo se escapara, la conexión tampoco lo deja: no ve esas
//! filas en ninguna tabla que esa ruta no escriba, y no puede cambiarlas ni borrarlas en ninguna.
use super::mirada;
use crate::estado::Escribe;
use crate::util::{Fallo, Res};
use axum::http::StatusCode;
use rusqlite::Connection;
use serde_json::Value;

/// ¿La petición de ahora es de alguien que no puede leerlos?
pub fn apartados() -> bool {
    super::mirada::actual().is_some_and(|m| !m.datos)
}

pub const SOLO_DATOS: &str = "Eso es de un participante: hace falta el permiso «Datos del estudio».";

/// Las que tienen algo de los participantes: qué filas son suyas (en la vista «t»), qué columnas no se les pueden cambiar
/// («»: ninguna) y si se les puede borrar. Lo que solo enlaza se deja, o no se podría fundir ni quitar un artículo.
const TABLAS: [(&str, &str, &str, bool); 21] = [
    ("documentos", "t.propio=1", "", false),
    ("pasajes", DE_DOC, "", false),
    ("recortes", DE_DOC, "", false),
    ("celdas", DE_DOC, "", false),
    ("celdas_segundas", DE_DOC, "", false),
    ("matriz_documentos", DE_DOC, "", false),
    ("ideas", DE_DOC, "", false),
    ("escala_usos", DE_DOC, "", false),
    ("diferencias_antes", DE_DOC, "", false),
    ("cambios_fichas", DE_DOC, "", false),
    ("memos", MEMO, "titulo, texto, doc_id, propio", false),
    ("cod_segundas", DE_DOC, "", false),
    ("zotero_union", DE_DOC, "", true),
    ("zotero_diferencias", DE_DOC, "", true),
    ("cod_marcas", DE_SEGUNDA, "segunda_id, quien, unidad", true), // al unir o borrar un código, van con él
    ("cod_acuerdos", DE_SEGUNDA, "", false),
    ("entrevista_tiempos", "1", "", false), // solo las hay de entrevistas
    ("entrevista_audios", "1", "", false),
    ("descubrir_semillas", DE_DOC, "", true),
    ("contradicciones", "EXISTS(SELECT 1 FROM main.documentos d WHERE d.id IN (t.doc_a, t.doc_b) AND d.propio=1)", "estado, detalle", true),
    ("preguntas", "(t.con_propios=1 OR EXISTS(SELECT 1 FROM main.preguntas p WHERE p.con_propios=1 AND coalesce(p.hilo, p.id)=coalesce(t.hilo, t.id)))", "pregunta, respuesta, con_propios", false),
];
const DE_DOC: &str = "EXISTS(SELECT 1 FROM main.documentos d WHERE d.id=t.doc_id AND d.propio=1)";
/// Solo las entrevistas las codifica una segunda persona.
const DE_SEGUNDA: &str = "EXISTS(SELECT 1 FROM main.cod_segundas s WHERE s.id=t.segunda_id)";
/// Un memo sobre una entrevista sigue siendo suyo cuando la entrevista se borra.
const MEMO: &str = "(t.propio=1 OR EXISTS(SELECT 1 FROM main.documentos d WHERE d.id=t.doc_id AND d.propio=1))";
/// Lo mismo al recorrer una tabla entera: SQLite saca la lista una vez y no mira cada fila.
pub(super) const DE_LISTA: &str = "coalesce(t.doc_id IN (SELECT id FROM main.documentos WHERE propio=1), 0)";
const TODAS: Escribe = &["documentos", "pasajes", "recortes", "celdas", "celdas_segundas", "matriz_documentos", "ideas", "escala_usos", "diferencias_antes", "cambios_fichas", "memos", "cod_segundas", "zotero_union", "zotero_diferencias", "cod_marcas", "cod_acuerdos", "entrevista_tiempos", "entrevista_audios", "descubrir_semillas", "contradicciones", "preguntas"];

/// En cuáles escribe cada parte de la API. La que no está aquí las ve todas sin los participantes, y no escribe en ninguna:
/// una ruta nueva empieza cerrada. `ruta`: la dirección, con «/api/».
pub fn escribe(ruta: &str) -> Escribe {
    let r = ruta.strip_prefix("/api/").unwrap_or("");
    match r.split('/').next().unwrap_or("") {
        "subir" | "titulos" | "referencias" | "importar" | "acceso-abierto" | "biblioteca" | "bibliografia" | "literatura" | "novedades" | "doi" | "documentos" | "primeros-pasos" | "navegador" => TODAS,
        "revisiones" if r.ends_with("/a-biblioteca") => TODAS,
        "revisiones" => &["celdas", "celdas_segundas", "matriz_documentos"],
        "matrices" => &["celdas", "celdas_segundas", "matriz_documentos", "contradicciones"],
        "contradicciones" => &["contradicciones"],
        "recortes" => &["recortes"],
        "codigos" => &["memos", "cod_marcas"],
        "memos" => &["memos"],
        "ideas" => &["ideas"],
        "descubrir" => &["descubrir_semillas"],
        "escalas" => &["escala_usos"],
        "abierta" if r.ends_with("/matriz") => TODAS,
        "preguntar" | "preguntas" | "abierta" => &["preguntas"],
        _ => &[],
    }
}

/// Las vistas y los disparadores van en la base temporal de la conexión, que SQLite mira antes que la principal. SQLite no
/// deja escribir en una vista: las tablas de `escribe` se quedan sin ella.
pub fn apartar(con: &Connection, escribe: &[&str]) -> rusqlite::Result<()> {
    let mut sql = String::new();
    for (tabla, suya, columnas, borra) in TABLAS {
        let (vieja, nueva) = (suya.replace("t.", "old."), suya.replace("t.", "new."));
        let de = if columnas.is_empty() { String::new() } else { format!(" OF {columnas}") };
        let no = format!("BEGIN SELECT RAISE(ABORT, '{SOLO_DATOS}'); END;");
        sql += &format!("CREATE TEMP TRIGGER no_poner_{tabla} BEFORE INSERT ON main.{tabla} WHEN {nueva} {no}\nCREATE TEMP TRIGGER no_cambiar_{tabla} BEFORE UPDATE{de} ON main.{tabla} WHEN {vieja} OR {nueva} {no}\n");
        if !borra {
            sql += &format!("CREATE TEMP TRIGGER no_borrar_{tabla} BEFORE DELETE ON main.{tabla} WHEN {vieja} {no}\n");
        }
        if !escribe.contains(&tabla) {
            sql += &format!("CREATE TEMP VIEW {tabla} AS SELECT * FROM main.{tabla} t WHERE NOT {};\n", suya.replace(DE_DOC, DE_LISTA));
        }
    }
    // lo que alguien unió a la tesis de una entrevista no se ve, y tampoco se suelta
    let suya = |que: &str, tabla: &str| format!("WHEN '{que}' THEN EXISTS(SELECT 1 FROM main.{tabla} x LEFT JOIN main.documentos d ON d.id=x.doc_id WHERE x.id=old.ref AND ({} d.propio=1))", if tabla == "memos" { "x.propio=1 OR" } else { "" });
    sql += &format!(
        "CREATE TEMP TRIGGER no_borrar_tesis_evidencia BEFORE DELETE ON main.tesis_evidencia WHEN CASE old.tipo {} {} {}
           WHEN 'pregunta' THEN EXISTS(SELECT 1 FROM main.preguntas WHERE id=old.ref AND con_propios=1)
           WHEN 'documento' THEN EXISTS(SELECT 1 FROM main.documentos WHERE id=CAST(old.ref AS INTEGER) AND propio=1)
           WHEN 'fila' THEN EXISTS(SELECT 1 FROM main.documentos WHERE id=CAST(substr(old.ref, instr(old.ref, ':')+1) AS INTEGER) AND propio=1)
           ELSE 0 END BEGIN SELECT RAISE(ABORT, '{SOLO_DATOS}'); END;",
        suya("recorte", "recortes"),
        suya("memo", "memos"),
        suya("idea", "ideas"),
    );
    con.execute_batch(&sql)
}

/// ¿Esta conexión es la de quien no puede verlos?
pub fn no_los_ve(con: &Connection) -> rusqlite::Result<bool> {
    con.prepare_cached("SELECT 1 FROM temp.sqlite_master WHERE name='no_poner_documentos'")?.exists([])
}

/// ¿Es de un participante, o lleva algo suyo? Se mira en la base de verdad, no en las vistas.
fn es_suyo(con: &Connection, que: &str, id: i64) -> rusqlite::Result<bool> {
    let sql = match que {
        "documentos" => "SELECT 1 FROM main.documentos WHERE id=?1 AND propio=1",
        "recortes" => "SELECT 1 FROM main.recortes x JOIN main.documentos d ON d.id=x.doc_id WHERE x.id=?1 AND d.propio=1",
        "memos" => "SELECT 1 FROM main.memos x LEFT JOIN main.documentos d ON d.id=x.doc_id WHERE x.id=?1 AND (x.propio=1 OR d.propio=1)",
        "segundas" => "SELECT 1 FROM main.cod_segundas WHERE id=?1",
        "ideas" => "SELECT 1 FROM main.ideas x JOIN main.documentos d ON d.id=x.doc_id WHERE x.id=?1 AND d.propio=1",
        "contradicciones" => "SELECT 1 FROM main.contradicciones x JOIN main.documentos d ON d.id IN (x.doc_a, x.doc_b) WHERE x.id=?1 AND d.propio=1",
        "matrices" => "SELECT 1 FROM main.matriz_documentos x JOIN main.documentos d ON d.id=x.doc_id WHERE x.matriz_id=?1 AND d.propio=1",
        "preguntas" => "SELECT 1 FROM main.preguntas WHERE con_propios=1 AND coalesce(hilo, id)=(SELECT coalesce(hilo, id) FROM main.preguntas WHERE id=?1)",
        "analisis" => return Ok(true), // los análisis de los datos del estudio
        _ => return Ok(false),
    };
    con.prepare_cached(sql)?.exists([id])
}

/// ¿Esa pieza de evidencia lleva palabras de un participante? Los análisis no: son cifras de todo el grupo.
pub fn es_material(con: &Connection, tipo: &str, referencia: &str) -> rusqlite::Result<bool> {
    match (cual(&PIEZAS, tipo), referencia.split(':').next_back().and_then(|x| x.parse().ok())) {
        (Some("analisis") | None, _) | (_, None) => Ok(false),
        // «matriz:documento»
        (Some("matrices"), Some(doc)) => es_suyo(con, "documentos", doc),
        (Some(que), Some(id)) => es_suyo(con, que, id),
    }
}

/// Con qué nombre se pide cada cosa en las direcciones y en los cuerpos.
const CLAVES: [(&str, &str); 10] = [
    ("doc", "documentos"),
    ("docs", "documentos"),
    ("doc_id", "documentos"),
    ("documento", "documentos"),
    ("documentos", "documentos"),
    ("ids", "documentos"),
    ("cambios", "documentos"), // «titulos»: una lista de {id, titulo}
    ("recortes", "recortes"), // «dividir» un código
    ("sigue", "preguntas"),
    ("matriz", "matrices"),
];

/// Un trozo de la dirección que no se llama como lo que lleva detrás: «escalas/3/estudios/8» es el documento 8.
const TROZOS: [(&str, &str); 1] = [("estudios", "documentos")];

/// Lo que se une a un apartado de la tesis: su tipo y su número.
const PIEZAS: [(&str, &str); 7] = [("documento", "documentos"), ("recorte", "recortes"), ("memo", "memos"), ("idea", "ideas"), ("pregunta", "preguntas"), ("fila", "matrices"), ("analisis", "analisis")];

fn cual(tabla: &[(&str, &'static str)], clave: &str) -> Option<&'static str> {
    tabla.iter().find(|x| x.0 == clave).map(|x| x.1)
}

/// ¿Lo que se quiere cambiar o preguntar nombra algo de un participante? `camino`: la dirección ya sin «/api/». Dirección y
/// consulta, ya decodificadas: tal como las lee la ruta.
pub fn los_nombra(con: &Connection, camino: &str, consulta: &[(String, String)], cuerpo: Option<&Value>) -> rusqlite::Result<bool> {
    for (que, id) in que_nombra(camino, consulta, cuerpo) {
        if es_suyo(con, que, id)? {
            return Ok(true);
        }
    }
    Ok(false)
}

/// Lo mismo para lo que es de un participante y para lo que no existe: si respondieran distinto, se sabría qué entrevistas hay.
pub const NO_ESTA: &str = "No existe, o es de un participante. Si es lo segundo, hace falta el permiso «Datos del estudio»: pídeselo a quien dirige el proyecto.";

/// ¿Nombra algo que esta persona no puede ver, porque es de un participante o porque no existe?
pub fn nombra_lo_que_no_ve(con: &Connection, camino: &str, consulta: &[(String, String)], cuerpo: Option<&Value>) -> rusqlite::Result<bool> {
    for (que, id) in que_nombra(camino, consulta, cuerpo).into_iter().filter(|x| x.1 > 0) {
        let esta = match que {
            "documentos" | "recortes" | "memos" | "ideas" | "contradicciones" | "matrices" | "preguntas" => con.prepare_cached(&format!("SELECT 1 FROM main.{que} WHERE id=?"))?.exists([id])?,
            _ => true,
        };
        if !esta || es_suyo(con, que, id)? {
            return Ok(true);
        }
    }
    Ok(false)
}

/// Lo que lleva dentro lo que puso cada persona no sale para quien aún codifica a ciegas.
pub const ENTERO: &str = "Estás codificando una entrevista a ciegas y esto lleva lo que puso en ella la otra persona. Termina la tuya y comparad las dos antes.";
pub const LIBRO: &str = "Estás codificando una entrevista a ciegas: hasta que comparéis no borres ni unas códigos, porque cambiaría lo que puso la otra persona.";

pub fn exige_comparar(con: &Connection, persona: &str, porque: &str) -> Res<()> {
    if !mirada::codifica(con, persona)? {
        return Ok(());
    }
    Err(Fallo(StatusCode::CONFLICT, porque.into()))
}

/// Y la matriz de elegibilidad de una revisión dice qué incluyó otra persona a quien aún la criba.
pub fn exige_elegibilidad(con: &Connection, persona: &str, camino: &str, consulta: &[(String, String)], cuerpo: Option<&Value>) -> Res<()> {
    for (_, id) in que_nombra(camino, consulta, cuerpo).into_iter().filter(|x| x.0 == "matrices") {
        if mirada::elegibilidad_tapada(con, id, persona)? {
            return Err(Fallo(StatusCode::CONFLICT, super::ciegas::VA_A_CIEGAS.into()));
        }
    }
    Ok(())
}

/// ¿Cambia recortes, memos, ideas o celdas de una entrevista que `persona` codifica a ciegas? No los ve, y cambiarlos movería el acuerdo.
pub fn toca_a_ciegas(con: &Connection, persona: &str, camino: &str, consulta: &[(String, String)], cuerpo: Option<&Value>) -> rusqlite::Result<bool> {
    let de = |sql: &str, id: i64| con.prepare_cached(&format!("SELECT 1 FROM main.cod_segundas s WHERE s.persona=?2 AND s.comparada IS NULL AND s.apartada='' AND s.doc_id=({sql})"))?.exists(rusqlite::params![id, persona]);
    if camino.starts_with("codigos/segundas") || !mirada::codifica(con, persona)? {
        return Ok(false);
    }
    let sobre_el = camino == "memos" || camino.starts_with("memos/") || (camino.starts_with("matrices/") && camino.ends_with("/celda")) || (camino.starts_with("documentos/") && (camino.ends_with("/recortes") || camino.ends_with("/ideas")));
    for (que, id) in que_nombra(camino, consulta, cuerpo) {
        let toca = match que {
            "recortes" => de("SELECT doc_id FROM main.recortes WHERE id=?1", id)?,
            "memos" => de("SELECT doc_id FROM main.memos WHERE id=?1", id)?,
            "ideas" => de("SELECT doc_id FROM main.ideas WHERE id=?1", id)?,
            "documentos" if sobre_el => de("?1", id)?,
            _ => false,
        };
        if toca {
            return Ok(true);
        }
    }
    Ok(false)
}

fn que_nombra<'a>(camino: &'a str, consulta: &[(String, String)], cuerpo: Option<&Value>) -> Vec<(&'a str, i64)> {
    let mut v: Vec<(&str, i64)> = vec![];
    let trozos: Vec<&str> = camino.split('/').collect();
    for x in trozos.windows(2) {
        v.extend(x[1].parse().ok().map(|id| (cual(&TROZOS, x[0]).unwrap_or(x[0]), id)));
    }
    for (k, x) in consulta {
        if let Some(que) = cual(&CLAVES, k) {
            v.extend(x.split(|c: char| !c.is_ascii_digit()).filter_map(|n| n.parse().ok()).map(|n| (que, n)));
        }
    }
    if let Some(c) = cuerpo {
        en_json(c, None, &mut v);
    }
    v
}

fn en_json(v: &Value, que: Option<&'static str>, salen: &mut Vec<(&str, i64)>) {
    match (v, que) {
        (Value::Object(m), _) => {
            if let (Some(que), Some(r)) = (v["tipo"].as_str().and_then(|t| cual(&PIEZAS, t)), v.get("ref")) {
                let r = r.as_str().map_or_else(|| r.to_string(), str::to_string);
                salen.extend(r.split(':').next().and_then(|n| n.trim().parse().ok()).map(|n| (que, n)));
            }
            m.iter().for_each(|(k, x)| en_json(x, cual(&CLAVES, k).or(que.filter(|_| k == "id")), salen));
        }
        (Value::Array(a), _) => a.iter().for_each(|x| en_json(x, que, salen)),
        (Value::Number(n), Some(q)) => salen.extend(n.as_i64().map(|n| (q, n))),
        (Value::String(s), Some(q)) => salen.extend(s.split(',').filter_map(|n| n.trim().parse().ok()).map(|n| (q, n))),
        _ => {}
    }
}

#[cfg(test)]
mod pruebas {
    use super::*;
    use serde_json::json;

    fn base() -> (std::path::PathBuf, Connection) {
        let con = crate::db::de_prueba("participantes");
        con.execute_batch(
            "INSERT INTO documentos(id,titulo,propio,creado,modificado) VALUES (1,'Artículo',0,0,0),(2,'Entrevista',1,0,0);
             INSERT INTO pasajes(id,doc_id,orden,texto) VALUES (1,1,0,'del artículo'),(2,2,0,'de Marta');
             INSERT INTO recortes(id,doc_id,texto,creado) VALUES (1,1,'a',0),(2,2,'b',0);
             INSERT INTO memos(id,titulo,doc_id,creado,modificado) VALUES (1,'libre',NULL,0,0),(2,'de Marta',2,0,0);
             INSERT INTO preguntas(id,fecha,pregunta,respuesta,fuentes,segundos,modelo,con_propios,hilo) VALUES (1,0,'p','r','[]',0,'',0,NULL),(2,0,'p','r','[]',0,'',1,NULL),(3,0,'¿y ella?','r','[]',0,'',0,2);
             INSERT INTO matrices(id,nombre,columnas,creada) VALUES (1,'m','[]',0),(2,'n','[]',0);
             INSERT INTO matriz_documentos(matriz_id,doc_id) VALUES (1,1),(2,1),(2,2);",
        )
        .unwrap();
        (std::path::PathBuf::from(con.path().unwrap()), con)
    }

    /// Una tabla nueva con lo que dice un documento tiene que estar aquí.
    #[test]
    fn ninguna_tabla_con_documentos_se_queda_sin_vista() {
        let (_, con) = base();
        // no tiene nada del documento: solo si una frase del borrador es de ese artículo
        const SIN_TEXTO: [&str; 1] = ["frases_decisiones"];
        let tablas: Vec<String> = con.prepare("SELECT DISTINCT m.name FROM sqlite_master m, pragma_table_info(m.name) c WHERE m.type='table' AND c.name IN ('doc_id','doc_a','propio')").unwrap().query_map([], |r| r.get(0)).unwrap().map(Result::unwrap).collect();
        apartar(&con, &[]).unwrap();
        let vistas: Vec<String> = con.prepare("SELECT name FROM sqlite_temp_master WHERE type='view'").unwrap().query_map([], |r| r.get(0)).unwrap().map(Result::unwrap).collect();
        let faltan: Vec<_> = tablas.iter().filter(|t| !vistas.contains(t) && !SIN_TEXTO.contains(&t.as_str())).collect();
        assert!(faltan.is_empty(), "{faltan:?}");
    }

    #[test]
    fn al_leer_no_estan_y_al_escribir_se_reconocen() {
        let (ruta, con) = base();
        let otra = crate::db::abrir(&ruta).unwrap();
        apartar(&otra, &[]).unwrap();
        let n = |t: &str| otra.query_row(&format!("SELECT count(*) FROM {t}"), [], |r| r.get::<_, i64>(0)).unwrap();
        assert_eq!([n("documentos"), n("pasajes"), n("recortes"), n("memos"), n("preguntas"), n("matriz_documentos")], [1, 1, 1, 1, 1, 2]);
        // lo único que se escribe al leer: la clave de cita de un documento que aún no la tenía
        crate::biblioteca::poner_claves(&otra).unwrap();
        assert!(con.query_row("SELECT clave<>'' FROM documentos WHERE id=1", [], |r| r.get::<_, bool>(0)).unwrap());
        let si = |camino: &str, q: &str, v: Value| los_nombra(&con, camino, &q.split_once('=').map(|(k, x)| (k.into(), x.into())).into_iter().collect::<Vec<_>>(), Some(&v)).unwrap();
        for (camino, q, v) in [("documentos/2/recortes", "", json!({})), ("recortes/2", "", json!({})), ("memos/2", "", json!({})), ("matrices/2/rellenar", "", json!({})), ("preguntas/2", "", json!({})), ("preguntar", "", json!({"docs": [1, 2]})), ("preguntar", "", json!({"filtro": {"documentos": ["2"]}})), ("x", "docs=1,2", json!({})), ("preguntar", "", json!({"sigue": 3})), ("metaanalisis", "", json!({"matriz": 2})), ("tesis/1/evidencia", "", json!({"tipo": "recorte", "ref": "2"})), ("tesis/1/evidencia", "", json!({"tipo": "fila", "ref": "2:1"})), ("escalas/1/estudios/2", "", json!({})), ("titulos", "", json!({"cambios": [{"id": 1, "titulo": "a"}, {"id": 2, "titulo": "b"}]}))] {
            assert!(si(camino, q, v.clone()), "{camino} {q} {v}");
        }
        for (camino, q, v) in [("documentos/1/recortes", "", json!({})), ("matrices/1/rellenar", "", json!({"nota": 2})), ("preguntar", "k=2", json!({"docs": [1], "pregunta": "2"})), ("memos/1", "", json!({})), ("preguntar", "", json!({"sigue": 1})), ("tesis/1/evidencia", "", json!({"tipo": "recorte", "ref": "1"})), ("escalas/2/estudios/1", "", json!({})), ("titulos", "", json!({"cambios": [{"id": 1, "titulo": "2"}]}))] {
            assert!(!si(camino, q, v.clone()), "{camino} {q} {v}");
        }
    }

    /// Quien no tiene el permiso puede trabajar con los artículos, y ninguna orden suya toca lo de un participante.
    #[test]
    fn aunque_se_nombre_por_descuido_no_se_cambia() {
        let (ruta, con) = base();
        con.execute_batch("INSERT INTO codigos(id,nombre,color,creado) VALUES (1,'c','1',0); INSERT INTO contradicciones(matriz_id,tema,doc_a,doc_b,relacion,fecha) VALUES (2,'t',1,2,'opuestas',0);").unwrap();
        con.execute_batch("INSERT INTO tesis_nodos(id,titulo,tipo,creado,modificado) VALUES (1,'t','objetivo',0,0); INSERT INTO tesis_evidencia(nodo_id,tipo,ref,creado) VALUES (1,'recorte','1',0),(1,'recorte','2',0),(1,'memo','2',0),(1,'fila','2:2',0),(1,'documento','2',0);").unwrap();
        let otra = crate::db::abrir(&ruta).unwrap();
        apartar(&otra, TODAS).unwrap();
        for sql in [
            "DELETE FROM tesis_evidencia WHERE tipo='recorte' AND ref='2'",
            "DELETE FROM tesis_evidencia WHERE tipo='memo'",
            "DELETE FROM tesis_evidencia WHERE tipo='fila'",
            "DELETE FROM tesis_evidencia WHERE tipo='documento'",
            "DELETE FROM tesis_nodos",
            "UPDATE documentos SET titulo='x' WHERE id=2",
            "UPDATE documentos SET propio=0",
            "INSERT INTO documentos(titulo,propio,creado,modificado) VALUES ('x',1,0,0)",
            "DELETE FROM documentos",
            "DELETE FROM pasajes WHERE doc_id=2",
            "INSERT INTO recortes(doc_id,texto,creado) VALUES (2,'x',0)",
            "UPDATE recortes SET nota='x' WHERE id=2",
            "UPDATE recortes SET doc_id=2 WHERE id=1",
            "UPDATE memos SET texto='x' WHERE id=2",
            "DELETE FROM memos",
            "DELETE FROM matriz_documentos",
            "UPDATE contradicciones SET detalle='x'",
            "UPDATE preguntas SET respuesta='x' WHERE id=3",
            "DELETE FROM preguntas WHERE id=2",
            "INSERT INTO preguntas(fecha,pregunta,respuesta,fuentes,segundos,modelo,hilo) VALUES (0,'p','r','[]',0,'',2)",
        ] {
            assert!(otra.execute(sql, []).is_err_and(|e| e.to_string().contains(SOLO_DATOS)), "{sql}");
        }
        for sql in ["DELETE FROM tesis_evidencia WHERE tipo='recorte' AND ref='1'", "UPDATE memos SET codigo_id=1", "UPDATE recortes SET nota='x' WHERE id=1", "INSERT INTO memos(titulo,creado,modificado) VALUES ('x',0,0)", "DELETE FROM documentos WHERE id=1"] {
            otra.execute(sql, []).unwrap_or_else(|e| panic!("{sql}: {e}"));
        }
        // y donde no escribe, no las ve
        let otra = crate::db::abrir(&ruta).unwrap();
        apartar(&otra, escribe("/api/preguntar/flujo")).unwrap();
        assert!(otra.execute("UPDATE documentos SET titulo='x'", []).is_err());
        assert_eq!(otra.query_row("SELECT count(*) FROM pasajes", [], |r| r.get::<_, i64>(0)).unwrap(), 0);
    }

    #[test]
    fn una_ruta_nueva_empieza_cerrada() {
        assert_eq!(TABLAS.map(|t| t.0), TODAS);
        assert!(escribe("/api/lo-que-sea").is_empty() && escribe("").is_empty() && escribe("/api/%64ocumentos/2").is_empty());
        for (_, r) in crate::auditoria::rutas_del_programa() {
            assert!(escribe(&r).iter().all(|t| TODAS.contains(t)));
        }
    }
}
