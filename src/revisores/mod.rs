//! Responder a los revisores: la carta partida en comentarios, qué se hizo con cada uno, dónde está el cambio en el
//! manuscrito nuevo, qué artículo lo apoya y la carta de respuesta. El recorrido (numerar cada comentario, decir qué se hizo,
//! no inventar cambios) sigue el de claude-scholar (Gaorui Zhang, MIT); el código es de RAGIS.
pub mod cambios;
pub mod carta;
pub mod partir;
pub mod redactar;
#[cfg(test)]
mod pruebas;

use crate::juez;
use crate::util::{ahora, malo, no_existe, Res};
use cambios::Cambio;
use rusqlite::{params, Connection, OptionalExtension, Row};
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};

/// Qué se hizo con el comentario: clave, cómo se dice y si supone un cambio en el manuscrito.
pub const ACCIONES: &[(&str, &str, bool)] = &[
    ("texto", "Cambié el texto", true),
    ("analisis", "Hice otro análisis", true),
    ("figura", "Cambié una tabla o una figura", true),
    ("cita", "Añadí bibliografía", true),
    ("suavizar", "Rebajé lo que afirmaba", true),
    ("parcial", "Lo hice en parte", true),
    ("aclarar", "Ya estaba: lo aclaro", false),
    ("no", "No estoy de acuerdo", false),
    ("fuera", "Queda fuera de este estudio", false),
];
pub const TIPOS: &[(&str, &str)] = &[("importante", "Importante"), ("menor", "Menor"), ("general", "General")];

#[derive(Serialize, Deserialize, Debug, Clone, Default, PartialEq)]
#[serde(default)]
pub struct Apoyo {
    pub doc_id: i64,
    pub pasaje_id: Option<i64>,
    pub pagina: Option<i64>,
    pub frase: String,
}

#[derive(Serialize, Deserialize, Debug, Clone, Default)]
#[serde(default)]
pub struct Comentario {
    pub id: i64,
    pub revisor: String,
    pub numero: i64,
    pub tipo: String,
    /// Tal como lo escribió quien revisa.
    pub texto: String,
    pub accion: String,
    /// Lo que la persona dice que hizo, con sus palabras.
    pub hecho: String,
    pub respuesta: String,
    /// Lo que redactó la IA; no sale en la carta hasta que se acepta.
    pub propuesta: String,
    pub cambios: Vec<Cambio>,
    pub apoyos: Vec<Apoyo>,
    pub lista: bool,
}

impl Comentario {
    /// E.1, R2.3…
    pub fn clave(&self) -> String {
        format!("{}.{}", self.revisor, self.numero)
    }
}

/// Lo que le falta a una respuesta para poder enviarse. Son comprobaciones, no juicios.
pub fn faltas(c: &Comentario, despues: &str) -> Vec<(&'static str, String)> {
    let mut v = vec![];
    let mut pon = |que: &'static str, detalle: String| v.push((que, detalle));
    if c.respuesta.trim().is_empty() {
        pon(if c.propuesta.is_empty() { "sin_respuesta" } else { "propuesta_sin_aceptar" }, String::new());
    }
    // a una opinión general basta contestarle
    if c.accion.is_empty() && c.tipo != "general" {
        pon("sin_accion", String::new());
    }
    if ACCIONES.iter().any(|a| a.0 == c.accion && a.2) && c.cambios.is_empty() {
        pon("cambio_sin_senalar", String::new());
    }
    if c.accion == "cita" && c.apoyos.is_empty() {
        pon("cita_sin_articulo", String::new());
    }
    if c.accion == "no" && c.apoyos.is_empty() && c.hecho.trim().chars().count() < 40 {
        pon("desacuerdo_sin_razon", String::new());
    }
    if !despues.is_empty() {
        for x in c.cambios.iter().filter(|x| !cambios::sigue(x, despues)) {
            pon("cambio_que_ya_no_esta", if x.despues.is_empty() { x.antes.clone() } else { x.despues.clone() });
        }
    }
    let fuentes = redactar::fuentes(c);
    let sueltas = juez::cifras_ausentes(&c.respuesta, &fuentes.iter().map(String::as_str).collect::<Vec<_>>());
    if !sueltas.is_empty() {
        pon("cifra_sin_origen", sueltas.join(", "));
    }
    v
}

pub fn faltas_json(c: &Comentario, despues: &str) -> Value {
    json!(faltas(c, despues).into_iter().map(|(que, detalle)| json!({"que": que, "detalle": detalle})).collect::<Vec<_>>())
}

const COLUMNAS: &str = "id, revisor, numero, tipo, texto, accion, hecho, respuesta, propuesta, cambios, apoyos, lista";

fn fila(r: &Row) -> rusqlite::Result<Comentario> {
    let de = |i: usize| -> rusqlite::Result<String> { r.get(i) };
    Ok(Comentario {
        id: r.get(0)?,
        revisor: de(1)?,
        numero: r.get(2)?,
        tipo: de(3)?,
        texto: de(4)?,
        accion: de(5)?,
        hecho: de(6)?,
        respuesta: de(7)?,
        propuesta: de(8)?,
        cambios: serde_json::from_str(&de(9)?).unwrap_or_default(),
        apoyos: serde_json::from_str(&de(10)?).unwrap_or_default(),
        lista: r.get(11)?,
    })
}

pub fn comentarios(con: &Connection, ronda: i64) -> rusqlite::Result<Vec<Comentario>> {
    con.prepare(&format!("SELECT {COLUMNAS} FROM revisores_comentarios WHERE ronda_id=? ORDER BY orden, id"))?.query_map([ronda], fila)?.collect()
}

pub fn comentario(con: &Connection, id: i64) -> Res<(i64, Comentario)> {
    con.query_row(&format!("SELECT {COLUMNAS}, ronda_id FROM revisores_comentarios WHERE id=?"), [id], |r| Ok((r.get(12)?, fila(r)?))).optional()?.ok_or_else(|| no_existe("Ese comentario ya no existe."))
}

/// E.1, E.2, R1.1…: por el orden en que están. Los números no saltan aunque se junte o se borre alguno.
fn numerar(con: &Connection, ronda: i64) -> rusqlite::Result<()> {
    let v: Vec<(i64, String)> = con.prepare("SELECT id, revisor FROM revisores_comentarios WHERE ronda_id=? ORDER BY orden, id")?.query_map([ronda], |r| Ok((r.get(0)?, r.get(1)?)))?.collect::<Result<_, _>>()?;
    let mut cuenta = std::collections::HashMap::new();
    for (i, (id, quien)) in v.into_iter().enumerate() {
        let n: &mut i64 = cuenta.entry(quien).or_insert(0);
        *n += 1;
        con.execute("UPDATE revisores_comentarios SET numero=?, orden=? WHERE id=?", params![*n, i as i64 * 10, id])?;
    }
    con.execute("UPDATE revisores_rondas SET modificada=? WHERE id=?", params![ahora(), ronda])?;
    Ok(())
}

/// Una ronda nueva con la carta ya partida.
pub fn crear(con: &mut Connection, titulo: &str, idioma: &str, carta: &str) -> Res<i64> {
    let p = partir::partir(carta);
    if p.comentarios.iter().map(|c| c.texto.chars().count()).sum::<usize>() < 20 {
        return Err(malo("Pega la carta de la revista con los comentarios."));
    }
    if carta.chars().count() > 400_000 {
        return Err(malo("La carta es demasiado larga."));
    }
    let tx = con.transaction()?;
    tx.execute("INSERT INTO revisores_rondas(titulo, idioma, carta, creada, modificada) VALUES(?,?,?,?,?)", params![titulo.trim(), if idioma == "es" { "es" } else { "en" }, carta, ahora(), ahora()])?;
    let id = tx.last_insert_rowid();
    for (i, c) in p.comentarios.iter().enumerate() {
        tx.execute("INSERT INTO revisores_comentarios(ronda_id, revisor, numero, orden, tipo, texto) VALUES(?,?,0,?,?,?)", params![id, c.revisor, i as i64 * 10, c.tipo, c.texto])?;
    }
    numerar(&tx, id)?;
    tx.commit()?;
    Ok(id)
}

pub fn guardar(con: &Connection, id: i64, c: &Comentario) -> Res<()> {
    if !c.accion.is_empty() && !ACCIONES.iter().any(|a| a.0 == c.accion) || !c.tipo.is_empty() && !TIPOS.iter().any(|t| t.0 == c.tipo) {
        return Err(malo("Elige una opción de la lista."));
    }
    if [&c.hecho, &c.respuesta, &c.propuesta].iter().any(|x| x.chars().count() > 50_000) {
        return Err(malo("El texto es demasiado largo."));
    }
    let n = con.execute(
        "UPDATE revisores_comentarios SET tipo=?, accion=?, hecho=?, respuesta=?, propuesta=?, cambios=?, apoyos=?, lista=? WHERE id=?",
        params![c.tipo, c.accion, c.hecho, c.respuesta, c.propuesta, json!(c.cambios).to_string(), json!(c.apoyos).to_string(), c.lista, id],
    )?;
    if n == 0 {
        return Err(no_existe("Ese comentario ya no existe."));
    }
    con.execute("UPDATE revisores_rondas SET modificada=? WHERE id=(SELECT ronda_id FROM revisores_comentarios WHERE id=?)", params![ahora(), id])?;
    Ok(())
}

/// Corrige cómo quedó partida la carta: `juntar` con el anterior, `partir` en un punto, `quitar`, o cambiar de `revisor`.
pub fn arreglar(con: &mut Connection, id: i64, que: &str, valor: &str) -> Res<()> {
    let (ronda, c) = comentario(con, id)?;
    let tx = con.transaction()?;
    match que {
        "juntar" => {
            let orden: i64 = tx.query_row("SELECT orden FROM revisores_comentarios WHERE id=?", [id], |r| r.get(0))?;
            let anterior: Option<(i64, String)> = tx.query_row("SELECT id, texto FROM revisores_comentarios WHERE ronda_id=? AND orden<? ORDER BY orden DESC LIMIT 1", [ronda, orden], |r| Ok((r.get(0)?, r.get(1)?))).optional()?;
            let Some((otro, texto)) = anterior else { return Err(malo("Es el primero: no hay con cuál juntarlo.")) };
            if [&c.hecho, &c.respuesta].iter().any(|x| !x.trim().is_empty()) {
                return Err(malo("Este comentario ya tiene respuesta. Pásala al otro y bórrala aquí antes de juntarlos."));
            }
            tx.execute("UPDATE revisores_comentarios SET texto=? WHERE id=?", params![format!("{texto}\n\n{}", c.texto), otro])?;
            tx.execute("DELETE FROM revisores_comentarios WHERE id=?", [id])?;
        }
        "partir" => {
            // `valor`: el trozo con el que empieza el comentario nuevo
            let v = valor.trim();
            let Some(i) = Some(v).filter(|v| !v.is_empty()).and_then(|v| c.texto.find(v)).filter(|i| *i > 0) else { return Err(malo("Selecciona dentro del comentario dónde empieza el siguiente.")) };
            let (a, b) = c.texto.split_at(i);
            tx.execute("UPDATE revisores_comentarios SET texto=? WHERE id=?", params![a.trim(), id])?;
            tx.execute("INSERT INTO revisores_comentarios(ronda_id, revisor, numero, orden, tipo, texto) SELECT ronda_id, revisor, 0, orden+5, tipo, ? FROM revisores_comentarios WHERE id=?", params![b.trim(), id])?;
        }
        "quitar" => {
            tx.execute("DELETE FROM revisores_comentarios WHERE id=?", [id])?;
        }
        "revisor" => {
            if !(valor == "E" || valor.strip_prefix('R').is_some_and(|n| n.parse::<u8>().is_ok_and(|n| (1..=20).contains(&n)))) {
                return Err(malo("Elige una opción de la lista."));
            }
            tx.execute("UPDATE revisores_comentarios SET revisor=? WHERE id=?", params![valor, id])?;
        }
        _ => return Err(malo("Elige una opción de la lista.")),
    }
    numerar(&tx, ronda)?;
    tx.commit()?;
    Ok(())
}

pub fn lista(con: &Connection) -> rusqlite::Result<Vec<Value>> {
    con.prepare("SELECT r.id, r.titulo, r.modificada, COUNT(c.id), COALESCE(SUM(c.lista), 0) FROM revisores_rondas r LEFT JOIN revisores_comentarios c ON c.ronda_id=r.id GROUP BY r.id ORDER BY r.modificada DESC")?
        .query_map([], |r| Ok(json!({"id": r.get::<_, i64>(0)?, "titulo": r.get::<_, String>(1)?, "modificada": r.get::<_, i64>(2)?, "comentarios": r.get::<_, i64>(3)?, "listos": r.get::<_, i64>(4)?})))?
        .collect()
}

pub struct Ronda {
    pub titulo: String,
    pub idioma: String,
    pub antes: String,
    pub despues: String,
    pub nombres: (String, String),
}

pub fn ronda(con: &Connection, id: i64) -> Res<Ronda> {
    con.query_row("SELECT titulo, idioma, antes, despues, nombre_antes, nombre_despues FROM revisores_rondas WHERE id=?", [id], |r| {
        Ok(Ronda { titulo: r.get(0)?, idioma: r.get(1)?, antes: r.get(2)?, despues: r.get(3)?, nombres: (r.get(4)?, r.get(5)?) })
    })
    .optional()?
    .ok_or_else(|| no_existe("Esa revisión ya no existe."))
}

/// Todo lo que enseña la pantalla: comentarios, lo que falta en cada uno y los cambios entre versiones.
pub fn ver(con: &Connection, id: i64) -> Res<Value> {
    let r = ronda(con, id)?;
    let v = comentarios(con, id)?;
    let cambios = if r.antes.is_empty() || r.despues.is_empty() { vec![] } else { cambios::comparar(&r.antes, &r.despues) };
    let senalados: Vec<&Cambio> = v.iter().flat_map(|c| &c.cambios).collect();
    let sin_senalar = cambios.iter().filter(|c| !senalados.contains(c)).count();
    let filas: Vec<Value> = v
        .iter()
        .map(|c| {
            let mut x = json!(c);
            x["clave"] = json!(c.clave());
            x["faltas"] = faltas_json(c, &r.despues);
            for a in x["apoyos"].as_array_mut().into_iter().flatten() {
                let d = crate::biblioteca::obtener(con, a["doc_id"].as_i64().unwrap_or(0)).ok();
                a["cita"] = json!(d.as_ref().map(|d| crate::mapa::citas::cita(d.firma(), d.anio, &d.titulo)));
                a["titulo"] = json!(d.map(|d| d.titulo));
            }
            x
        })
        .collect();
    Ok(json!({"id": id, "titulo": r.titulo, "idioma": r.idioma, "antes": r.nombres.0, "despues": r.nombres.1, "comentarios": filas, "cambios": cambios, "sin_senalar": sin_senalar, "acciones": ACCIONES, "tipos": TIPOS}))
}
