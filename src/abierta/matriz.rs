//! Llevar lo leído a una matriz de evidencia: una fila por estudio, con su frase como cita. Lo que salió de un resumen lo dice.
use super::{salida, tablas};
use crate::biblioteca::{self, Resultado};
use crate::matriz::{self, Celda, Columna};
use crate::util::{malo, Res};
use rusqlite::Connection;
use serde::Deserialize;
use serde_json::{json, Value};

#[derive(Deserialize)]
pub struct Llevar {
    #[serde(default)]
    nombre: String,
    /// Los números de los estudios; vacío, los que responden.
    #[serde(default)]
    estudios: Vec<usize>,
}

pub fn llevar(c: &mut Connection, id: i64, l: &Llevar) -> Res<Value> {
    let a = tablas::leer(c, id)?;
    let pregunta = a["pregunta"].as_str().unwrap_or("").to_string();
    let van: Vec<Value> = a["estudios"].as_array().into_iter().flatten().filter(|e| {
        let n = e["n"].as_u64().unwrap_or(0) as usize;
        if l.estudios.is_empty() { e["retractado"] != true && e["igual_que"].is_null() && !matches!(e["postura"].as_str(), Some("no_responde" | "") | None) } else { l.estudios.contains(&n) }
    }).cloned().collect();
    if van.is_empty() {
        return Err(malo("Elige al menos un estudio."));
    }
    let mut columnas: Vec<Columna> = matriz::columnas_de_serie().into_iter().filter(|x| ["diseno", "n"].contains(&x.id.as_str())).collect();
    columnas.push(Columna { id: String::new(), nombre: "Qué responde".into(), pregunta: format!("qué encontró el estudio sobre esta pregunta: {pregunta}").chars().take(400).collect(), tipo: "propia".into() });
    columnas.push(Columna { id: String::new(), nombre: "Qué se leyó".into(), pregunta: "si el dato sale del resumen o del texto del artículo".into(), tipo: "propia".into() });
    let columnas = matriz::limpiar_columnas(columnas)?;
    let nombre = if l.nombre.trim().is_empty() { pregunta.chars().take(120).collect::<String>() } else { l.nombre.clone() };
    let mid = matriz::crear(c, &nombre, &columnas, &[], None)?;
    let modelo = a["modelo"].as_str().unwrap_or("").to_string();
    let (mut nuevos, tx) = (0, c.transaction()?);
    for e in &van {
        let doc = match biblioteca::guardar_referencia(&tx, &serde_json::from_value(e.clone()).unwrap_or_default(), "literatura")? {
            Resultado::Nuevo { id, .. } => {
                nuevos += 1;
                id
            }
            Resultado::Completado { id, .. } | Resultado::Repetido { id, .. } => id,
        };
        // con solo la referencia no se pueden rellenar celdas nuevas, pero lo ya leído sí tiene su fila
        tx.execute("INSERT OR IGNORE INTO matriz_documentos(matriz_id, doc_id) VALUES (?,?)", [mid, doc])?;
        let t = |k: &str| e[k].as_str().unwrap_or("").to_string();
        let datos = [(t("diseno"), String::new()), (t("muestra"), t("muestra")), (salida::postura(&t("postura"), false), t("frase")), (salida::leido(&t("leido"), false), String::new())];
        for (col, (valor, cita)) in columnas.iter().zip(datos) {
            let estado = if valor.is_empty() { "no_consta" } else { "revisar" };
            matriz::guardar_celda(&tx, mid, doc, &col.id, &Celda { valor, cita, pagina: None, estado: estado.into() }, &modelo)?;
        }
    }
    tx.commit()?;
    Ok(json!({"matriz": mid, "filas": van.len(), "nuevos": nuevos}))
}
