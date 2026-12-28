//! Riesgo de sesgo de los estudios incluidos en una revisión: un juicio por dominio, con su razón, su cita y lo que se contestó
//! a las preguntas de ayuda, y las dos figuras de siempre. PRISMA 2020 lo pide en los puntos 11 y 18. Una segunda persona puede
//! valorar por su cuenta (ver `segunda`).
pub mod instrumentos;
mod rob2;
pub mod salida;
pub mod segunda;

use crate::equipos::mirada::TAPADO;
use crate::revision;
use crate::util::{ahora, malo, no_existe, Res};
use instrumentos::{instrumento, por_resultado, propuesta, Instrumento, INSTRUMENTOS, RESPUESTAS};
use rusqlite::{params, Connection, OptionalExtension};
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};
use std::collections::{HashMap, HashSet};

#[derive(Serialize, Deserialize, Debug, Clone, Default, PartialEq)]
pub struct Juicio {
    pub juicio: String,
    #[serde(default)]
    pub razon: String,
    #[serde(default)]
    pub cita: String,
    #[serde(default)]
    pub pagina: Option<i64>,
    /// A las preguntas de ayuda del dominio, en su orden. Vacío si no se usaron.
    #[serde(default)]
    pub respuestas: Vec<String>,
}

#[derive(Debug)]
pub struct Estudio {
    pub registro: i64,
    pub doc: Option<i64>,
    /// Todos los suyos en la biblioteca: el de arriba y los de sus otras publicaciones.
    pub docs: Vec<i64>,
    pub cita: String,
    pub titulo: String,
    /// Uno por dominio.
    pub juicios: Vec<Option<Juicio>>,
    /// Si sirve para la pregunta de la revisión, en los dominios donde se pregunta.
    pub aplica: Vec<Option<Juicio>>,
    /// El que puso la persona, si lo puso.
    pub global: Option<Juicio>,
}

impl Estudio {
    /// El juicio del estudio entero que sale de sus dominios: el peor. Es una propuesta.
    pub fn propuesto(&self) -> Option<&'static str> {
        let v: Vec<&str> = self.juicios.iter().map(|j| j.as_ref().map(|j| j.juicio.as_str()).filter(|x| *x != TAPADO)).collect::<Option<_>>()?;
        ["critico", "serio", "alto", "sin_info", "incierto", "moderado", "dudas", "bajo"].into_iter().find(|x| v.contains(x))
    }
    pub fn final_(&self) -> Option<&str> {
        self.global.as_ref().map(|g| g.juicio.as_str()).filter(|x| *x != TAPADO).or(self.propuesto())
    }
    /// En RoB 2, «algunas dudas» en varios dominios pueden sumar «alto», si juntas quitan mucha confianza en el resultado. Eso no
    /// sale de contar: mientras nadie ponga el total, se avisa.
    pub fn varias_dudas(&self, ins: &Instrumento) -> bool {
        ins.id == "rob2" && self.global.is_none() && self.propuesto() == Some("dudas") && self.juicios.iter().flatten().filter(|j| j.juicio == "dudas").count() > 1
    }
}

pub struct Tabla {
    pub instrumento: Option<&'static Instrumento>,
    /// Sobre qué resultado se juzga, en los instrumentos que lo piden (`por_resultado`).
    pub resultado: String,
    /// Publicaciones incluidas que no tienen fila: son de un estudio que ya la tiene.
    pub otras: usize,
    pub estudios: Vec<Estudio>,
    /// Si valoró otra persona: en qué coincidieron.
    pub acuerdo: Option<segunda::Acuerdo>,
}

impl Tabla {
    fn id(&self) -> &'static str {
        self.instrumento.map_or("", |i| i.id)
    }
}

/// El estudio entero, y desde dónde se numeran las casillas de «¿sirve para mi pregunta?».
pub const GLOBAL: i64 = -1;
pub const APLICA: i64 = 10;

/// Los juicios de otro instrumento se conservan.
pub fn elegir(con: &Connection, rev: i64, id: &str) -> Res<()> {
    revision::obtener(con, rev)?;
    if instrumento(id).is_none() {
        return Err(malo("No conozco ese instrumento."));
    }
    con.execute("INSERT INTO sesgo_tablas(revision_id, instrumento) VALUES (?1,?2) ON CONFLICT(revision_id) DO UPDATE SET instrumento=?2", params![rev, id])?;
    Ok(())
}

/// De qué resultado son los juicios de la tabla.
pub fn poner_resultado(con: &Connection, rev: i64, resultado: &str) -> Res<()> {
    if con.execute("UPDATE sesgo_tablas SET resultado=? WHERE revision_id=?", params![resultado.trim(), rev])? == 0 {
        return Err(no_existe("Elige antes el instrumento de la revisión."));
    }
    Ok(())
}

pub fn tabla(con: &Connection, rev: i64) -> Res<Tabla> {
    let mut t = tabla_de(con, rev, "")?;
    t.acuerdo = segunda::el_mas_completo(con, rev, &t)?;
    Ok(t)
}

/// La tabla con los juicios de una persona. `revisor` vacío: los de la revisión.
pub fn tabla_de(con: &Connection, rev: i64, revisor: &str) -> Res<Tabla> {
    revision::obtener(con, rev)?;
    let (id, resultado): (String, String) = con.query_row("SELECT instrumento, resultado FROM sesgo_tablas WHERE revision_id=?", [rev], |r| Ok((r.get(0)?, r.get(1)?))).optional()?.unwrap_or_default();
    let ins = instrumento(&id);
    let mut st = if revisor.is_empty() {
        con.prepare("SELECT dominio, juicio, razon, cita, pagina, respuestas FROM sesgo_juicios WHERE registro_id=? AND instrumento=? AND ?=''")?
    } else {
        con.prepare("SELECT dominio, juicio, razon, cita, pagina, respuestas FROM sesgo_segundos WHERE registro_id=? AND instrumento=? AND revisor=?")?
    };
    let docs = crate::biblioteca::listar(con, &Default::default())?;
    let mut estudios = vec![];
    let incluidos = revision::registros(con, rev, "incluidos")?;
    let citas = crate::formatos::citas_distintas(&incluidos.iter().map(revision::a_referencia).collect::<Vec<_>>());
    // se valoran estudios, no publicaciones: las demás de un estudio van con la principal, salvo que alguien las haya valorado aparte
    let ids: HashSet<i64> = incluidos.iter().map(|r| r.id).collect();
    let mut valorada = con.prepare("SELECT 1 FROM main.sesgo_juicios WHERE registro_id=?1 UNION ALL SELECT 1 FROM main.sesgo_segundos WHERE registro_id=?1")?;
    let (mut otras, mut otro_doc) = (0, HashMap::<i64, Vec<i64>>::new());
    for (r, cita) in incluidos.into_iter().zip(citas) {
        if let Some(principal) = r.estudio_de.filter(|p| ids.contains(p)) {
            if let Some(d) = crate::cribado::documento_de(&docs, &r) {
                otro_doc.entry(principal).or_default().push(d);
            }
            if !valorada.exists([r.id])? {
                otras += 1;
                continue;
            }
        }
        let mut e = Estudio {
            registro: r.id,
            doc: crate::cribado::documento_de(&docs, &r),
            docs: vec![],
            cita,
            titulo: r.titulo,
            juicios: vec![None; ins.map_or(0, |i| i.dominios.len())],
            aplica: vec![None; ins.map_or(0, |i| i.aplica.len())],
            global: None,
        };
        let puestos = st.query_map(params![r.id, id, revisor], |f| Ok((f.get(0)?, leido(f, 1, &id, f.get(0)?)?)))?;
        for x in puestos {
            let (d, j): (i64, Juicio) = x?;
            if d == GLOBAL {
                e.global = Some(j);
            } else if let Some(hueco) = if d >= APLICA { e.aplica.get_mut((d - APLICA) as usize) } else { e.juicios.get_mut(d as usize) } {
                *hueco = Some(j);
            }
        }
        estudios.push(e);
    }
    // el texto puede estar en otra publicación del mismo estudio
    for e in &mut estudios {
        e.docs = e.doc.into_iter().chain(otro_doc.remove(&e.registro).unwrap_or_default()).collect();
        e.doc = e.docs.first().copied();
    }
    Ok(Tabla { instrumento: ins, resultado, otras, estudios, acuerdo: None })
}

/// juicio, razón, cita, página y respuestas, desde la columna `i`.
fn leido(f: &rusqlite::Row<'_>, i: usize, ins: &str, dominio: i64) -> rusqlite::Result<Juicio> {
    Ok(Juicio { juicio: f.get(i)?, razon: f.get(i + 1)?, cita: f.get(i + 2)?, pagina: f.get(i + 3)?, respuestas: rob2::en_su_sitio(ins, dominio, serde_json::from_str(&f.get::<_, String>(i + 4)?).unwrap_or_default()) })
}

/// Las respuestas como se guardan: o ninguna, o una por pregunta (en blanco las que no se contestaron).
fn contestadas(ins: &Instrumento, dominio: i64, r: &[String]) -> String {
    let n = usize::try_from(dominio).ok().and_then(|d| ins.dominios.get(d)).map_or(0, |d| d.preguntas.len());
    if r.iter().all(String::is_empty) { json!([]).to_string() } else { json!((0..n).map(|i| r.get(i).map_or("", String::as_str)).collect::<Vec<_>>()).to_string() }
}

/// El instrumento de la revisión de ese registro, si la casilla y el juicio son suyos.
fn casilla(con: &Connection, registro: i64, dominio: i64, j: &Juicio) -> Res<&'static Instrumento> {
    let id: Option<String> = con.query_row("SELECT s.instrumento FROM registros r JOIN sesgo_tablas s ON s.revision_id=r.revision_id WHERE r.id=?", [registro], |r| r.get(0)).optional()?;
    let ins = id.as_deref().and_then(instrumento).ok_or_else(|| no_existe("Elige antes el instrumento de la revisión."))?;
    let (n, a) = (ins.dominios.len() as i64, APLICA + ins.aplica.len() as i64);
    if dominio != GLOBAL && !(0..n).contains(&dominio) && !(APLICA..a).contains(&dominio) {
        return Err(malo("Ese dominio no es del instrumento."));
    }
    if !j.juicio.is_empty() && !ins.juicios.contains(&j.juicio.as_str()) {
        return Err(malo("Ese juicio no es del instrumento."));
    }
    let preguntas = if (0..n).contains(&dominio) { ins.dominios[dominio as usize].preguntas.len() } else { 0 };
    if j.respuestas.len() > preguntas || j.respuestas.iter().any(|r| !r.is_empty() && !RESPUESTAS.iter().any(|x| x.0 == r)) {
        return Err(malo("Las respuestas no son de las preguntas de ese dominio."));
    }
    Ok(ins)
}

/// `dominio` -1 es el estudio entero, y de 10 en adelante, si sirve para la pregunta. Sin juicio, se quita.
pub fn juzgar(con: &Connection, registro: i64, dominio: i64, j: &Juicio) -> Res<()> {
    let ins = casilla(con, registro, dominio, j)?;
    if j.juicio.is_empty() {
        con.execute("DELETE FROM sesgo_juicios WHERE registro_id=? AND instrumento=? AND dominio=?", params![registro, ins.id, dominio])?;
        return Ok(());
    }
    con.execute(
        "INSERT INTO sesgo_juicios(registro_id, instrumento, dominio, juicio, razon, cita, pagina, respuestas, fecha) VALUES (?1,?2,?3,?4,?5,?6,?7,?8,?9)
         ON CONFLICT(registro_id, instrumento, dominio) DO UPDATE SET juicio=?4, razon=?5, cita=?6, pagina=?7, respuestas=?8, fecha=?9",
        params![registro, ins.id, dominio, j.juicio, j.razon.trim(), j.cita.trim(), j.pagina, contestadas(ins, dominio, &j.respuestas), ahora()],
    )?;
    Ok(())
}

/// Lo que se propone con unas respuestas, para enseñarlo mientras se contesta.
pub fn proponer(id: &str, dominio: usize, respuestas: &str) -> Res<Value> {
    let ins = instrumento(id).ok_or_else(|| malo("No conozco ese instrumento."))?;
    let v: Vec<String> = respuestas.split(',').map(String::from).collect();
    Ok(json!({"juicio": propuesta(ins, dominio, &v)}))
}

pub fn en_json(t: &Tabla) -> Value {
    json!({
        "instrumentos": INSTRUMENTOS.iter().map(|i| json!({"id": i.id, "nombre": i.nombre, "para": i.para, "enlace": i.enlace})).collect::<Vec<_>>(),
        "respuestas": RESPUESTAS.iter().map(|r| json!({"id": r.0, "nombre": r.1})).collect::<Vec<_>>(),
        "resultado": t.resultado, "otras": t.otras,
        "instrumento": t.instrumento.map(|i| json!({"id": i.id, "por_resultado": por_resultado(i), "nombre": i.nombre, "para": i.para, "enlace": i.enlace, "juicios": i.juicios,
            "dominios": i.dominios.iter().map(|d| json!({"nombre": d.nombre, "mirar": d.mirar, "buscar": d.buscar, "preguntas": d.preguntas.iter().map(|p| p.0).collect::<Vec<_>>()})).collect::<Vec<_>>(),
            "aplica": i.aplica.iter().zip(i.dominios).map(|(a, d)| json!({"nombre": d.nombre, "mirar": a.0, "buscar": d.buscar})).collect::<Vec<_>>()})),
        "estudios": t.estudios.iter().map(|e| json!({"registro": e.registro, "doc_id": e.doc, "cita": e.cita, "titulo": e.titulo, "juicios": e.juicios, "aplica": e.aplica, "global": e.global, "propuesto": e.propuesto(), "varias_dudas": t.instrumento.is_some_and(|i| e.varias_dudas(i))})).collect::<Vec<_>>(),
    })
}
