//! Registro de lo que hizo la IA en esta biblioteca, para poder declararlo en la tesis o en un artículo.
use crate::estado::App;
use crate::util::{ahora, fecha};
use rusqlite::{params, Connection};
use serde_json::{json, Value};
use std::sync::Arc;

/// Anota un uso de la IA. Si falla, no interrumpe el trabajo.
pub async fn anotar(app: &Arc<App>, tarea: &str, detalle: &str) {
    anotar_con(app, tarea, &app.cfg().destino().1, detalle).await;
}

/// Lo mismo, con un modelo que no es el que responde.
pub async fn anotar_con(app: &Arc<App>, tarea: &str, modelo: &str, detalle: &str) {
    debug_assert!(TAREAS.iter().any(|x| x.0 == tarea), "tarea sin nombre en inglés: {tarea}");
    let (t, d, m) = (tarea.to_string(), detalle.to_string(), modelo.to_string());
    let _ = app.bd(move |c| Ok(c.execute("INSERT INTO usos_ia(fecha, tarea, modelo, detalle) VALUES (?,?,?,?)", params![ahora(), t, m, d])?)).await;
}

/// Lo hecho con IA, por tarea y modelo: cuántas veces, desde cuándo y hasta cuándo. Las preguntas y las celdas de las
/// matrices ya llevan su modelo y su fecha en su propia tabla. Las búsquedas se traducen solas, sin que nadie lo pida: constan en
/// el libro de llamadas.
pub fn resumen(con: &Connection) -> rusqlite::Result<Vec<Value>> {
    let mut st = con.prepare(
        "SELECT tarea, modelo, count(*), min(fecha), max(fecha), 0 FROM usos_ia GROUP BY tarea, modelo
         UNION ALL SELECT 'Responder preguntas con los artículos de la biblioteca', modelo, count(*), min(fecha), max(fecha), 0 FROM preguntas WHERE detalle='' OR detalle LIKE '{_agente_:%' GROUP BY modelo
         UNION ALL SELECT 'Extraer datos de los artículos a una matriz de evidencia', modelo, count(*), min(modificada), max(modificada),
                          sum(estado='corregida') FROM celdas WHERE modelo<>'' GROUP BY modelo
         UNION ALL SELECT tarea, modelo, count(*), min(fecha), max(fecha), 0 FROM ia_llamadas WHERE error='' AND tarea='Traducir una búsqueda' GROUP BY tarea, modelo",
    )?;
    let v = st
        .query_map([], |r| {
            Ok(json!({"tarea": r.get::<_, String>(0)?, "modelo": r.get::<_, String>(1)?, "veces": r.get::<_, i64>(2)?, "desde": fecha(r.get(3)?), "hasta": fecha(r.get(4)?), "corregidas": r.get::<_, i64>(5)?}))
        })?
        .collect();
    v
}

/// Texto de la declaración de uso de IA, hecho con el registro: solo dice lo que consta.
pub fn declaracion(con: &Connection, ingles: bool) -> rusqlite::Result<String> {
    let usos = resumen(con)?;
    let v = crate::VERSION;
    if usos.is_empty() {
        return Ok(if ingles { "RAGIS has no record of any use of artificial intelligence in this library.".into() } else { "En RAGIS no consta ningún uso de inteligencia artificial en esta biblioteca.".into() });
    }
    let mut modelos: Vec<&str> = usos.iter().filter_map(|u| u["modelo"].as_str()).filter(|m| !m.is_empty()).collect();
    modelos.sort();
    modelos.dedup();
    let (desde, hasta) = (usos.iter().filter_map(|u| u["desde"].as_str()).min().unwrap_or(""), usos.iter().filter_map(|u| u["hasta"].as_str()).max().unwrap_or(""));
    // lo que salió del equipo consta en el libro de la IA; antes de que existiera, RAGIS solo sabía usar modelos locales
    let fuera: Vec<String> = con
        .prepare("SELECT DISTINCT proveedor, modelo FROM ia_llamadas WHERE externo=1 AND error='' ORDER BY 1, 2")?
        .query_map([], |r| Ok(format!("{} ({})", crate::ia::proveedores::nombre(&r.get::<_, String>(0)?), r.get::<_, String>(1)?)))?
        .collect::<Result<_, _>>()?;
    let donde = match (fuera.is_empty(), ingles) {
        (true, true) => "running on the author's own computer: no manuscript, article or participant data was sent to external artificial intelligence services".to_string(),
        (true, false) => "que funcionan en el propio equipo: no se envió ningún manuscrito, artículo ni dato de participantes a servicios externos de inteligencia artificial".to_string(),
        (false, true) => format!("some of them external services, which received the text of the corresponding requests over the internet: {}", fuera.join(", ")),
        (false, false) => format!("algunos de ellos servicios externos, que recibieron por internet el texto de las consultas correspondientes: {}", fuera.join(", ")),
    };
    let igual = desde == hasta;
    let (desde, hasta) = (crate::util::dia(desde, ingles), crate::util::dia(hasta, ingles));
    let cuando = match (igual, ingles) {
        (true, true) => format!("On {desde}"),
        (true, false) => format!("El {desde}"),
        (false, true) => format!("Between {desde} and {hasta}"),
        (false, false) => format!("Entre el {desde} y el {hasta}"),
    };
    let lista = |sep: [&str; 2]| {
        usos.iter()
            .map(|u| {
                let t = u["tarea"].as_str().unwrap_or("");
                let t = if ingles { en_ingles(t) } else { t };
                let c = u["corregidas"].as_i64().unwrap_or(0);
                let c = match (c, ingles) {
                    (0, _) => String::new(),
                    (n, true) => format!("; {n} corrected by hand"),
                    (1, false) => "; 1 corregida a mano".into(),
                    (n, false) => format!("; {n} corregidas a mano"),
                };
                format!("- {t}: {} {} ({}{c}).", u["veces"], sep[usize::from(u["veces"] != 1)], u["modelo"].as_str().unwrap_or(""))
            })
            .collect::<Vec<_>>()
            .join("\n")
    };
    Ok(if ingles {
        format!(
            "Statement on the use of artificial intelligence\n\n{cuando}, the RAGIS tool (version {v}) was used with language models ({}) {donde}. It was used for:\n\n{}\n\nRAGIS links every generated statement to the passage it comes from; statements without support are marked as such. The author reviewed the results, checked them against the original sources and takes full responsibility for the content.\n\n[Review this text before using it: only you can confirm the last sentence, and whether you used other tools.]",
            modelos.join(", "),
            lista(["time", "times"])
        )
    } else {
        format!(
            "Declaración de uso de inteligencia artificial\n\n{cuando} se usó la herramienta RAGIS (versión {v}) con modelos de lenguaje ({}) {donde}. Se usó para:\n\n{}\n\nRAGIS enlaza cada afirmación generada con el pasaje del que sale y marca las que no tienen respaldo. La persona autora revisó los resultados, los contrastó con las fuentes originales y asume toda la responsabilidad sobre el contenido.\n\n[Revisa este texto antes de usarlo: solo tú puedes confirmar la última frase, y si usaste otras herramientas.]",
            modelos.join(", "),
            lista(["vez", "veces"])
        )
    })
}

/// Todo lo que RAGIS le pide a la IA, con su nombre en inglés. No se anota nada que no esté aquí.
pub const TAREAS: &[(&str, &str)] = &[
    ("Proponer cómo decir una frase sin afirmar más que su fuente", "Suggest how to word a sentence without claiming more than its source"),
    ("Responder preguntas con los artículos de la biblioteca", "Answering questions with the articles in the library"),
    ("Leer estudios de las bases abiertas para una pregunta", "Reading studies from the open databases for a question"),
    ("Responder a fondo una pregunta con los artículos de la biblioteca", "Answering a question in depth, article by article, with the library"),
    ("Extraer datos de los artículos a una matriz de evidencia", "Extracting data from articles into an evidence matrix"),
    ("Poner nombre a los temas del mapa", "Naming the topics of the literature map"),
    ("Comprobar si las citas de un manuscrito respaldan sus frases", "Checking whether the citations of a manuscript support its sentences"),
    ("Buscar en la biblioteca respaldo o contradicción para una frase", "Finding support or contradiction for a sentence in the library"),
    ("Proponer artículos de las bases para una frase del borrador", "Suggesting articles from the databases for a sentence of a draft"),
    (crate::entrevistas::grabacion::TAREA, "Transcribing the recording of an interview"),
    ("Señalar datos personales en datos propios antes de guardarlos", "Flagging personal data in own data before saving it"),
    ("Proponer contradicciones entre estudios", "Suggesting contradictions between studies"),
    ("Localizar en un manuscrito lo que pide una guía de reporte", "Locating in a manuscript the items of a reporting guideline"),
    ("Proponer preguntas de tribunal sobre un texto", "Suggesting examiner questions about a text"),
    ("Proponer preguntas de tribunal sobre un capítulo", "Suggesting examiner questions about a chapter"), // así lo anotaba la 0.4.0
    ("Proponer los datos de una escala en cada estudio", "Suggesting the data of a scale in each study"),
    ("Sacar las ideas de cada artículo con su frase", "Extracting the ideas of each article with their supporting sentence"),
    ("Resumir una matriz de evidencia", "Summarising an evidence matrix"),
    ("Redactar un borrador de la respuesta a un comentario de revisión", "Drafting a reply to a reviewer comment"),
    ("Traducir una búsqueda", "Translating a search"),
    ("Ayudar a usar RAGIS y explicar lo que hay en una pantalla", "Helping to use RAGIS and explaining what is on a screen"),
    ("Probar la conexión con un modelo", "Testing the connection to a model"),
];

fn en_ingles(t: &str) -> &str {
    TAREAS.iter().find(|x| x.0 == t).map_or(t, |x| x.1)
}

#[cfg(test)]
mod pruebas {
    use super::*;

    #[test]
    fn declara_solo_lo_que_consta() {
        let con = crate::db::de_prueba("usos");
        assert!(declaracion(&con, false).unwrap().contains("no consta ningún uso"));
        // las búsquedas se traducen solas: también es un uso
        con.execute_batch("INSERT INTO ia_llamadas(fecha,tarea,modelo) VALUES (1767225600,'Traducir una búsqueda','m0'),(1767225600,'Traducir una búsqueda','m0'),(1767225600,'Probar la conexión con un modelo','m0');
            INSERT INTO ia_llamadas(fecha,tarea,modelo,error) VALUES (1767225600,'Traducir una búsqueda','m0','no respondió');").unwrap();
        let t = declaracion(&con, false).unwrap();
        assert!(t.contains("- Traducir una búsqueda: 2 veces (m0).") && !t.contains("Probar"), "{t}");
        con.execute("DELETE FROM ia_llamadas", []).unwrap();
        con.execute_batch("INSERT INTO usos_ia(fecha,tarea,modelo) VALUES (1767225600,'Poner nombre a los temas del mapa','m1');
            INSERT INTO documentos(id,titulo,creado,modificado) VALUES (1,'a',0,0); INSERT INTO matrices VALUES (1,'M','[]',0,NULL);
            INSERT INTO celdas(matriz_id,doc_id,columna,valor,cita,pagina,estado,modelo,modificada) VALUES (1,1,'n','30','',1,'corregida','m2',1769904000),(1,1,'pais','UY','',1,'comprobada','m2',1769904000),(1,1,'x','a mano','',1,'corregida','',1769904000);").unwrap();
        let t = declaracion(&con, false).unwrap();
        assert!(t.contains("(m1, m2)") && t.contains("matriz de evidencia: 2 veces (m2; 1 corregida a mano)"), "{t}");
        assert!(t.contains("[Revisa este texto antes de usarlo"));
        assert!(declaracion(&con, true).unwrap().contains("Naming the topics of the literature map: 1 time (m1)"));
        assert!(t.contains("no se envió ningún manuscrito"));
        // en cuanto algo sale del equipo, la declaración lo dice
        con.execute("INSERT INTO ia_llamadas(fecha,tarea,proveedor,modelo,externo) VALUES (1769904000,'Traducir una búsqueda','openai','gpt-x',1)", []).unwrap();
        for (ingles, frase) in [(false, "el texto de las consultas correspondientes: OpenAI (gpt-x)"), (true, "requests over the internet: OpenAI (gpt-x)")] {
            let t = declaracion(&con, ingles).unwrap();
            assert!(t.contains(frase) && !t.contains("no se envió") && !t.contains("no manuscript"), "{t}");
        }
    }
}
