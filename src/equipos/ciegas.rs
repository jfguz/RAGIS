//! Cribar y valorar a ciegas en un servidor de equipos. Lo que se lee lo tapa `mirada`; aquí está lo que se escribe: nadie decide
//! por encima de otra persona, y quien ya ha visto lo de las demás no cambia lo suyo a solas, sino que se acuerda (también en una
//! revisión abierta, donde se ve desde el principio: si no, la kappa subiría mirando).
use super::mirada::{ve_estudio, ve_fase};
use super::personas::Quien;
use crate::util::{malo, no_existe, Fallo, Res};
use axum::http::StatusCode;
use rusqlite::{params, Connection, OptionalExtension};
use serde_json::{json, Value};

const YA_COMPARADO: &str = "Ya has visto lo que decidieron las demás personas: este cambio se acuerda en «Segunda persona».";

const ANTES_POR_TITULO: &str = "Termina antes el cribado por título y resumen.";

pub const VA_A_CIEGAS: &str = "El cribado va a ciegas y esto enseña lo que decidieron las demás personas. Termina el tuyo, o pide a quien lleva los ajustes del proyecto que abra las decisiones.";

/// No es falta de permiso (eso se anota como intento): es que aún no toca.
fn no(t: &str) -> Fallo {
    Fallo(StatusCode::CONFLICT, t.into())
}

/// Las dos son a ciegas en una revisión nueva de un servidor de equipos.
pub fn poner(con: &Connection, revision: i64, que: &str, a_ciegas: bool) -> Res<()> {
    let columna = match que {
        "cribado" => "a_ciegas",
        "sesgo" => "sesgo_a_ciegas",
        _ => return Err(malo("Di qué se abre: el cribado o el riesgo de sesgo.")),
    };
    if con.execute(&format!("UPDATE revisiones SET {columna}=? WHERE id=?"), params![a_ciegas, revision])? == 0 {
        return Err(no_existe("No existe esa revisión."));
    }
    Ok(())
}

/// Para la pantalla, con la conexión de quien lee: qué va a ciegas y cuánto le queda tapado.
pub fn estado(con: &Connection, revision: i64, quien: &str) -> Res<Value> {
    let (cribado, sesgo): (bool, bool) = con.query_row("SELECT a_ciegas, sesgo_a_ciegas FROM revisiones WHERE id=?", [revision], |r| Ok((r.get(0)?, r.get(1)?)))?;
    let (ta, ft): (i64, i64) = con.query_row("SELECT count(*) FILTER (WHERE decision_ta='?'), count(*) FILTER (WHERE decision_ft='?') FROM registros WHERE revision_id=? AND duplicado_de IS NULL", [revision], |r| Ok((r.get(0)?, r.get(1)?)))?;
    Ok(json!({"cribado": cribado, "sesgo": sesgo, "tapadas_ta": ta, "tapadas_ft": ft, "ve_ta": !tapado(con, revision, quien, "ta")?, "ve_ft": !tapado(con, revision, quien, "ft")?}))
}

/// ¿Hay en esa fase algo decidido por otra persona que aún no le toca ver? Quien criba en solitario no espera a nadie.
pub fn tapado(con: &Connection, revision: i64, quien: &str, fase: &str) -> Res<bool> {
    if ve_fase(con, revision, quien, fase)? {
        return Ok(false);
    }
    let ft = if fase == "ft" { "OR (r.decision_ft<>'' AND r.quien_ft<>?2)" } else { "" };
    Ok(con
        .prepare(&format!(
            "SELECT 1 FROM main.registros r WHERE r.revision_id=?1 AND r.duplicado_de IS NULL AND ((r.decision_ta<>'' AND r.quien_ta<>?2) {ft}
               OR EXISTS(SELECT 1 FROM main.decisiones d WHERE d.registro_id=r.id AND d.revisor NOT IN ('','=',?2) AND d.fase IN ('ta','{}')))",
            if fase == "ft" { "ft" } else { "ta" }
        ))?
        .exists(params![revision, quien])?)
}

/// Lo que usa las decisiones de todos (sacar archivos, acordar, llevar los incluidos a la biblioteca) espera a que se vean.
pub fn exige(con: &Connection, revision: i64, quien: Option<&str>, fase: &str) -> Res<()> {
    match quien {
        Some(q) if tapado(con, revision, q, fase)? => Err(no(VA_A_CIEGAS)),
        _ => Ok(()),
    }
}

/// Quiénes han empezado a cribar y no han terminado, sin contar a quien pregunta: lo que se lleve ahora a la biblioteca les dirá
/// qué se incluyó.
pub fn les_falta(con: &Connection, revision: i64, quien: &str) -> Res<Vec<String>> {
    let v: Vec<String> = con
        .prepare(
            "SELECT quien_ta FROM main.registros WHERE revision_id=?1 AND decision_ta<>'' UNION SELECT quien_ft FROM main.registros WHERE revision_id=?1 AND decision_ft<>''
             UNION SELECT d.revisor FROM main.decisiones d JOIN main.registros r ON r.id=d.registro_id WHERE r.revision_id=?1 ORDER BY 1",
        )?
        .query_map([revision], |r| r.get(0))?
        .collect::<Result<_, _>>()?;
    let mut faltan = vec![];
    for q in v.into_iter().filter(|q| !["", "=", quien].contains(&q.as_str())) {
        if !ve_fase(con, revision, &q, "ta")? {
            faltan.push(q);
        }
    }
    Ok(faltan)
}

pub fn exige_sesgo(con: &Connection, revision: i64, quien: Option<&str>) -> Res<()> {
    let Some(q) = quien else { return Ok(()) };
    let v: Vec<(i64, String)> = con
        .prepare("SELECT DISTINCT j.registro_id, j.instrumento FROM main.sesgo_juicios j JOIN main.registros r ON r.id=j.registro_id JOIN main.sesgo_tablas t ON t.revision_id=r.revision_id AND t.instrumento=j.instrumento WHERE r.revision_id=?")?
        .query_map([revision], |r| Ok((r.get(0)?, r.get(1)?)))?
        .collect::<Result<_, _>>()?;
    for (registro, instrumento) in v {
        if !ve_estudio(con, registro, &instrumento, q)? {
            return Err(no("El riesgo de sesgo se valora a ciegas y esto enseña lo que pusieron las demás personas. Termina lo tuyo, o pide a quien lleva los ajustes del proyecto que abra los juicios."));
        }
    }
    Ok(())
}

/// Antes de sacar el paquete con todas las revisiones.
pub fn exige_todas(con: &Connection, quien: Option<&str>) -> Res<()> {
    let v: Vec<i64> = con.prepare("SELECT id FROM main.revisiones")?.query_map([], |r| r.get(0))?.collect::<Result<_, _>>()?;
    for id in v {
        exige(con, id, quien, "ft")?;
        exige_sesgo(con, id, quien)?;
    }
    Ok(())
}

struct Registro {
    revision: i64,
    a_ciegas: bool,
    decision: String,
    quien: String,
}

fn registro(con: &Connection, reg: i64, fase: &str) -> Res<Registro> {
    let f = if fase == "ft" { "ft" } else { "ta" };
    con.query_row(&format!("SELECT r.revision_id, v.a_ciegas, r.decision_{f}, r.quien_{f} FROM main.registros r JOIN main.revisiones v ON v.id=r.revision_id WHERE r.id=?"), [reg], |r| Ok(Registro { revision: r.get(0)?, a_ciegas: r.get(1)?, decision: r.get(2)?, quien: r.get(3)? }))
        .optional()?
        .ok_or_else(|| no_existe("No existe ese registro."))
}

fn la_suya(con: &Connection, reg: i64, fase: &str, quien: &str) -> Res<Option<String>> {
    Ok(con.query_row("SELECT decision FROM main.decisiones WHERE registro_id=? AND fase=? AND revisor=?", params![reg, fase, quien], |r| r.get(0)).optional()?)
}

/// Dos personas criban a la vez y la otra se adelantó: lo que decide esta, sin haber visto nada, vale como segunda opinión.
pub fn llega_despues(con: &Connection, reg: i64, fase: &str, quien: &str) -> Res<bool> {
    let r = registro(con, reg, fase)?;
    Ok(la_suya(con, reg, fase, quien)?.is_some() || (r.a_ciegas && !r.decision.is_empty() && r.quien != quien && !ve_fase(con, r.revision, quien, fase)?))
}

/// ¿Puede decidir ese registro como primera persona?
pub fn como_primera(con: &Connection, reg: i64, fase: &str, decision: &str, q: &Quien) -> Res<()> {
    let (r, yo) = (registro(con, reg, fase)?, q.persona.nombre.as_str());
    // antes que nada: que se pueda o no evaluar a texto completo ya dice si la otra persona lo incluyó por título
    if fase == "ft" && tapado(con, r.revision, yo, "ta")? {
        return Err(malo(ANTES_POR_TITULO));
    }
    if la_suya(con, reg, fase, yo)?.is_some() {
        return Err(malo("Ese registro ya lo decidiste como segunda persona."));
    }
    if r.decision.is_empty() || r.decision == decision && r.quien == yo {
        return Ok(());
    }
    let ve = ve_fase(con, r.revision, yo, fase)?;
    if r.quien != yo {
        // lo decidido antes de entrar en el servidor no lleva nombre
        let libre = r.quien.is_empty() && !r.a_ciegas;
        return if libre || (ve && q.puede("ajustes")) { Ok(()) } else { Err(no("Ese registro ya lo decidió otra persona. Decídelo tú en «Segunda persona» y después se comparan las dos.")) };
    }
    let hay_otra: bool = con.prepare_cached("SELECT 1 FROM main.decisiones WHERE registro_id=? AND fase=? AND revisor NOT IN ('','=')")?.exists(params![reg, fase])?;
    if ve && hay_otra { Err(malo(YA_COMPARADO)) } else { Ok(()) }
}

/// ¿Y como segunda? Quien ya lo decidió como primera no puede compararse consigo misma: eso lo mira `segundo::decidir`.
pub fn como_segunda(con: &Connection, reg: i64, fase: &str, decision: &str, q: &Quien) -> Res<()> {
    let (r, yo) = (registro(con, reg, fase)?, q.persona.nombre.as_str());
    if fase == "ft" && !ve_fase(con, r.revision, yo, "ta")? {
        return Err(malo(ANTES_POR_TITULO));
    }
    let suya = la_suya(con, reg, fase, yo)?;
    if !r.decision.is_empty() && suya.is_some_and(|s| s != decision) && ve_fase(con, r.revision, yo, fase)? {
        return Err(malo(YA_COMPARADO));
    }
    Ok(())
}

/// Traer un archivo o quitar de golpe lo suyo, cuando ya ha visto lo de las demás.
pub fn de_golpe(con: &Connection, revision: i64, q: &Quien) -> Res<()> {
    let yo = q.persona.nombre.as_str();
    let hay: bool = con.prepare("SELECT 1 FROM main.decisiones d JOIN main.registros r ON r.id=d.registro_id JOIN main.revisiones v ON v.id=r.revision_id WHERE v.id=? AND v.a_ciegas=1 AND d.revisor=?")?.exists(params![revision, yo])?;
    if hay && !q.puede("ajustes") && ve_fase(con, revision, yo, "ta")? { Err(malo(YA_COMPARADO)) } else { Ok(()) }
}

/// Quién tomó la decisión de la primera persona. Lo pactado conserva el nombre de quien decidió antes.
pub fn firmar(con: &Connection, reg: i64, fase: &str, quien: &str) -> Res<()> {
    let f = if fase == "ft" { "ft" } else { "ta" };
    con.execute(&format!("UPDATE registros SET quien_{f}=CASE decision_{f} WHEN '' THEN '' ELSE ?1 END WHERE id=?2"), params![quien, reg])?;
    Ok(())
}

/// En una biblioteca que viene del modo personal, las decisiones no llevan nombre, ni los códigos quién los puso.
pub fn firmar_todo(con: &Connection, quien: &str) -> rusqlite::Result<()> {
    for (tabla, columna, hay) in [("registros", "quien_ta", "decision_ta<>''"), ("registros", "quien_ft", "decision_ft<>''"), ("sesgo_juicios", "quien", "1"), ("recorte_codigos", "quien", "1")] {
        con.execute(&format!("UPDATE {tabla} SET {columna}=? WHERE {columna}='' AND {hay}"), [quien])?;
    }
    Ok(())
}

/// Una casilla del riesgo de sesgo. `segunda`: la valora por su cuenta para compararla.
pub fn casilla(con: &Connection, reg: i64, dominio: i64, juicio: &str, segunda: bool, q: &Quien) -> Res<()> {
    let yo = q.persona.nombre.as_str();
    let Some((instrumento, a_ciegas)) = con
        .query_row("SELECT t.instrumento, v.sesgo_a_ciegas FROM main.registros r JOIN main.sesgo_tablas t ON t.revision_id=r.revision_id JOIN main.revisiones v ON v.id=r.revision_id WHERE r.id=?", [reg], |r| Ok((r.get::<_, String>(0)?, r.get::<_, bool>(1)?)))
        .optional()?
    else {
        return Ok(()); // sin instrumento, lo dice quien guarda
    };
    let primera: Option<(String, String)> = con.query_row("SELECT juicio, quien FROM main.sesgo_juicios WHERE registro_id=? AND instrumento=? AND dominio=?", params![reg, instrumento, dominio], |r| Ok((r.get(0)?, r.get(1)?))).optional()?;
    let suya: Option<String> = con.query_row("SELECT juicio FROM main.sesgo_segundos WHERE registro_id=? AND instrumento=? AND dominio=? AND revisor=?", params![reg, instrumento, dominio, yo], |r| r.get(0)).optional()?;
    let ve = ve_estudio(con, reg, &instrumento, yo)?;
    if segunda {
        return match (primera, suya) {
            (Some((_, quien)), _) if quien == yo => Err(malo("Esa casilla ya la valoraste como primera persona.")),
            (Some(_), Some(s)) if ve && s != juicio => Err(malo(YA_COMPARADO)),
            _ => Ok(()),
        };
    }
    if suya.is_some() {
        return Err(malo("Esa casilla ya la valoraste como segunda persona."));
    }
    match primera {
        None => Ok(()),
        Some((_, quien)) if quien != yo => {
            let libre = quien.is_empty() && !a_ciegas;
            if libre || (ve && q.puede("ajustes")) { Ok(()) } else { Err(no("Esa casilla ya la valoró otra persona. Valórala tú en «Segunda persona» y después se comparan las dos.")) }
        }
        Some((antes, _)) => {
            let hay_otra: bool = con.prepare_cached("SELECT 1 FROM main.sesgo_segundos WHERE registro_id=? AND instrumento=? AND dominio=? AND revisor NOT IN ('','=')")?.exists(params![reg, instrumento, dominio])?;
            if ve && hay_otra && antes != juicio { Err(malo(YA_COMPARADO)) } else { Ok(()) }
        }
    }
}

pub fn firmar_casilla(con: &Connection, reg: i64, dominio: i64, quien: &str) -> Res<()> {
    con.execute("UPDATE sesgo_juicios SET quien=?1 WHERE registro_id=?2 AND dominio=?3 AND instrumento=(SELECT t.instrumento FROM registros r JOIN sesgo_tablas t ON t.revision_id=r.revision_id WHERE r.id=?2)", params![quien, reg, dominio])?;
    Ok(())
}

/// Acordar un juicio pide haber visto los dos.
pub fn exige_estudio(con: &Connection, reg: i64, quien: Option<&str>) -> Res<()> {
    let Some(q) = quien else { return Ok(()) };
    let ins: Option<String> = con.query_row("SELECT t.instrumento FROM main.registros r JOIN main.sesgo_tablas t ON t.revision_id=r.revision_id WHERE r.id=?", [reg], |r| r.get(0)).optional()?;
    match ins {
        Some(i) if !ve_estudio(con, reg, &i, q)? => Err(no("Valora antes ese estudio por tu cuenta: después se comparan los juicios y se acuerdan.")),
        _ => Ok(()),
    }
}
