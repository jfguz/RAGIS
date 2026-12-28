//! Segunda persona que valora el riesgo de sesgo: lo hace sin ver lo que puso la primera, se mide en qué coinciden y los
//! desacuerdos se resuelven de uno en uno. Igual que al cribar, lo que dijo cada una se conserva y el acuerdo se calcula con ello.
use super::instrumentos::{Instrumento, JUICIOS};
use super::{casilla, contestadas, leido, tabla_de, Estudio, Juicio, Tabla, APLICA};
use crate::segundo::{como_valido, kappa_de, nombre_valido, PACTADO, PRIMERA, VISTA};
use crate::util::{ahora, malo, Res};
use rusqlite::{params, Connection, OptionalExtension};
use serde::Serialize;
use serde_json::{json, Value};

#[derive(Serialize, Debug, Clone)]
pub struct Desacuerdo {
    pub registro: i64,
    pub cita: String,
    pub dominio: i64,
    pub primera: Juicio,
    pub segunda: Juicio,
    pub pactado: Option<String>,
    /// Quién lo resolvió: consenso, tercera, una o vacío, que es que no consta. Y su nombre, si se sabe.
    pub como: Option<String>,
    pub quien: Option<String>,
}

/// Cuántos desacuerdos resolvió cada quien.
#[derive(Serialize, Debug, Clone, Default)]
pub struct Resueltos {
    pub consenso: usize,
    pub tercera: usize,
    pub una: usize,
    pub no_consta: usize,
}

#[derive(Serialize, Debug, Clone)]
pub struct Acuerdo {
    pub revisor: String,
    /// Casillas (estudio × dominio) que valoraron las dos, y en cuántas coinciden.
    pub ambas: usize,
    pub iguales: usize,
    pub kappa: Option<f64>,
    pub li: Option<f64>,
    pub ls: Option<f64>,
    /// Las que le quedan a la segunda persona.
    pub por_valorar: usize,
    pub resueltos: Resueltos,
    pub desacuerdos: Vec<Desacuerdo>,
}

impl Acuerdo {
    pub fn sin_resolver(&self) -> usize {
        self.desacuerdos.iter().filter(|d| d.pactado.is_none()).count()
    }

    /// Para el método y el anexo.
    pub fn frase(&self, en: bool) -> String {
        // sin «−0,00»
        let c = |x: f64| { let x = format!("{:.2}", (x * 100.0).round() / 100.0 + 0.0); if en { x } else { x.replace('.', ",") } };
        let por = (100.0 * self.iguales as f64 / self.ambas.max(1) as f64).round();
        let k = match (self.kappa, self.li, self.ls) {
            (Some(k), Some(a), Some(b)) => format!(" (κ = {}, {} [{}{} {}])", c(k), if en { "95% CI" } else { "IC 95 %" }, c(a), if en { "," } else { ";" }, c(b)),
            // con acuerdo perfecto no hay intervalo que dar
            (Some(k), ..) => format!(" (κ = {})", c(k)),
            _ => String::new(),
        };
        let falta = self.sin_resolver();
        if en {
            let fin = if falta == 0 { self.como(true) } else { format!("Disagreements still to be resolved: {falta}.") };
            format!("Two people judged risk of bias independently; of {} judgements made by both, {por}% matched{k}. {fin}", self.ambas)
        } else {
            let fin = if falta == 0 { self.como(false) } else { format!("Desacuerdos por resolver: {falta}.") };
            format!("Dos personas valoraron el riesgo de sesgo por separado; de {} juicios que hicieron las dos, coincidieron en el {por} %{k}. {fin}", self.ambas)
        }
    }

    /// Quién resolvió los desacuerdos, tal como se anotó en cada uno: solo se dice «por consenso» si lo fue.
    fn como(&self, en: bool) -> String {
        let r = &self.resueltos;
        let mut hubo = vec![
            (r.consenso, "Los desacuerdos se resolvieron por consenso.", "Disagreements were resolved by consensus.", "por consenso", "by consensus"),
            (r.tercera, "Los desacuerdos los resolvió una tercera persona.", "Disagreements were resolved by a third person.", "por una tercera persona", "by a third person"),
            (r.una, "Los desacuerdos los resolvió una de las dos personas.", "Disagreements were resolved by one of the two reviewers.", "por una de las dos", "by one of the two reviewers"),
            (r.no_consta, "Los desacuerdos se resolvieron después de compararlos.", "Disagreements were resolved after comparing the judgements.", "sin anotar por quién", "not recorded"),
        ];
        hubo.retain(|x| x.0 > 0);
        match hubo[..] {
            [] => if en { "There were no disagreements." } else { "No hubo desacuerdos." }.into(),
            [x] => if en { x.2 } else { x.1 }.into(),
            _ => {
                let partes: Vec<String> = hubo.iter().map(|x| format!("{}, {}", if en { x.4 } else { x.3 }, x.0)).collect();
                format!("{} {}.", if en { "Disagreements were resolved as follows:" } else { "Los desacuerdos se resolvieron así:" }, partes.join("; "))
            }
        }
    }
}

pub fn revisores(con: &Connection, rev: i64) -> Res<Vec<String>> {
    Ok(con
        .prepare("SELECT s.revisor FROM main.sesgo_segundos s JOIN main.registros r ON r.id=s.registro_id WHERE r.revision_id=? AND s.revisor NOT IN ('','=') GROUP BY s.revisor ORDER BY min(s.fecha)")?
        .query_map([rev], |r| r.get(0))?
        .collect::<Result<_, _>>()?)
}

fn poner(con: &Connection, registro: i64, ins: &Instrumento, dominio: i64, revisor: &str, j: &Juicio) -> Res<()> {
    con.execute(
        "INSERT INTO sesgo_segundos(registro_id, instrumento, dominio, revisor, juicio, razon, cita, pagina, respuestas, fecha) VALUES (?1,?2,?3,?4,?5,?6,?7,?8,?9,?10)
         ON CONFLICT(registro_id, instrumento, dominio, revisor) DO UPDATE SET juicio=?5, razon=?6, cita=?7, pagina=?8, respuestas=?9, fecha=?10",
        params![registro, ins.id, dominio, revisor, j.juicio, j.razon.trim(), j.cita.trim(), j.pagina, contestadas(ins, dominio, &j.respuestas), ahora()],
    )?;
    Ok(())
}

pub fn juzgar(con: &Connection, registro: i64, dominio: i64, revisor: &str, j: &Juicio) -> Res<()> {
    let ins = casilla(con, registro, dominio, j)?;
    let quien = nombre_valido(revisor)?;
    if con.prepare_cached("SELECT 1 FROM sesgo_segundos WHERE registro_id=? AND instrumento=? AND dominio=? AND revisor=? AND como=? AND juicio<>?")?.exists(params![registro, ins.id, dominio, quien, VISTA, j.juicio])? {
        return Err(malo("Esa casilla ya se comparó con lo que puso la otra persona: el cambio se acuerda en «Segunda persona»."));
    }
    if j.juicio.is_empty() {
        con.execute("DELETE FROM sesgo_segundos WHERE registro_id=? AND instrumento=? AND dominio=? AND revisor=?", params![registro, ins.id, dominio, quien])?;
        return Ok(());
    }
    poner(con, registro, ins, dominio, &quien, j)
}

/// Al enseñar los desacuerdos se fija lo que puso cada persona, como al cribar (`segundo::fijar`): si no, bastaría con cambiar un
/// juicio después de verlos para que la kappa subiera. En un servidor de equipos lo impide `equipos::ciegas`.
pub fn fijar(con: &mut Connection, rev: i64, revisor: &str) -> Res<()> {
    let quien = nombre_valido(revisor)?;
    let tx = con.transaction()?;
    let ins: String = tx.query_row("SELECT instrumento FROM sesgo_tablas WHERE revision_id=?", [rev], |r| r.get(0)).optional()?.unwrap_or_default();
    // el total (dominio negativo) sale de los demás: no se compara
    tx.execute(
        "INSERT OR IGNORE INTO sesgo_segundos(registro_id, instrumento, dominio, revisor, juicio, razon, cita, pagina, respuestas, fecha)
         SELECT j.registro_id, j.instrumento, j.dominio, ?1, j.juicio, j.razon, j.cita, j.pagina, j.respuestas, ?2 FROM sesgo_juicios j
         JOIN sesgo_segundos s ON s.registro_id=j.registro_id AND s.instrumento=j.instrumento AND s.dominio=j.dominio AND s.revisor=?3
         JOIN registros r ON r.id=j.registro_id WHERE r.revision_id=?4 AND j.instrumento=?5 AND j.dominio>=0 AND j.juicio<>s.juicio",
        params![PRIMERA, ahora(), quien, rev, ins],
    )?;
    tx.execute(
        "UPDATE sesgo_segundos SET como=?1 WHERE revisor=?2 AND como='' AND instrumento=?3 AND dominio>=0 AND registro_id IN (SELECT id FROM registros WHERE revision_id=?4)
           AND EXISTS(SELECT 1 FROM sesgo_juicios j WHERE j.registro_id=sesgo_segundos.registro_id AND j.instrumento=sesgo_segundos.instrumento AND j.dominio=sesgo_segundos.dominio)",
        params![VISTA, quien, ins, rev],
    )?;
    Ok(tx.commit()?)
}

/// Las casillas de un estudio que se comparan: sus dominios y si sirve para la pregunta. El total sale de ellas.
fn casillas(e: &Estudio) -> impl Iterator<Item = (i64, Option<&Juicio>)> {
    e.juicios.iter().enumerate().map(|(i, j)| (i as i64, j.as_ref())).chain(e.aplica.iter().enumerate().map(|(i, j)| (APLICA + i as i64, j.as_ref())))
}

pub fn acuerdo(con: &Connection, rev: i64, revisor: &str) -> Res<Acuerdo> {
    comparar(con, rev, &nombre_valido(revisor)?, &tabla_de(con, rev, "")?)
}

fn comparar(con: &Connection, rev: i64, revisor: &str, primera: &Tabla) -> Res<Acuerdo> {
    let (segunda, antes, pactado) = (tabla_de(con, rev, revisor)?, de(con, rev, primera, PRIMERA)?, pactados(con, rev, primera.id())?);
    let suyos = que_puso_antes(con, rev, primera, revisor)?;
    let n = JUICIOS.len();
    let puesto = |j: &Juicio| JUICIOS.iter().position(|x| x.0 == j.juicio).unwrap_or(n - 1);
    let mut cuadro = vec![vec![0.0; n]; n];
    let mut a = Acuerdo { revisor: revisor.into(), ambas: 0, iguales: 0, kappa: None, li: None, ls: None, por_valorar: 0, resueltos: Resueltos::default(), desacuerdos: vec![] };
    for (e1, e2) in primera.estudios.iter().zip(&segunda.estudios) {
        for ((d, uno), (_, dos)) in casillas(e1).zip(casillas(e2)) {
            let clave = (e1.registro, d);
            let Some(dos) = dos else {
                a.por_valorar += usize::from(!suyos.contains_key(&clave));
                continue;
            };
            // sin valorar, o valorada por otra persona y aún no toca verlo
            let ahora = uno;
            let Some(uno) = antes.get(&clave).or(uno).filter(|j| j.juicio != crate::equipos::mirada::TAPADO) else { continue };
            a.ambas += 1;
            cuadro[puesto(uno)][puesto(dos)] += 1.0;
            if uno.juicio == dos.juicio {
                a.iguales += 1;
            } else {
                // sin acordar nada, la primera persona cambió el suyo después de ver el desacuerdo: lo decidió una sola
                let cambio = || ahora.filter(|x| x.juicio != uno.juicio && x.juicio != crate::equipos::mirada::TAPADO).map(|x| [x.juicio.clone(), "una".into(), String::new()]);
                let fin = pactado.get(&clave).cloned().or_else(cambio);
                match fin.as_ref().map(|x| x[1].as_str()) {
                    Some("consenso") => a.resueltos.consenso += 1,
                    Some("tercera") => a.resueltos.tercera += 1,
                    Some("una") => a.resueltos.una += 1,
                    Some(_) => a.resueltos.no_consta += 1,
                    None => {}
                }
                let [pactado, como, quien] = fin.map_or([None, None, None], |x| x.map(Some));
                a.desacuerdos.push(Desacuerdo { registro: e1.registro, cita: e1.cita.clone(), dominio: d, primera: uno.clone(), segunda: dos.clone(), pactado, como, quien });
            }
        }
    }
    a.desacuerdos.sort_by_key(|d| d.pactado.is_some());
    if let Some((k, li, ls)) = kappa_de(&cuadro) {
        a.kappa = Some(k);
        // con acuerdo perfecto el error típico sale 0: no es un intervalo
        if ls - li > 1e-9 {
            (a.li, a.ls) = (Some(li), Some(ls));
        }
    }
    Ok(a)
}

type Puestos = std::collections::HashMap<(i64, i64), Juicio>;

/// En un servidor de equipos dos personas se pueden repartir los estudios: lo que cada una valoró antes que la otra.
fn que_puso_antes(con: &Connection, rev: i64, t: &Tabla, quien: &str) -> Res<Puestos> {
    Ok(con
        .prepare("SELECT s.registro_id, s.dominio, s.juicio, s.razon, s.cita, s.pagina, s.respuestas FROM sesgo_juicios s JOIN registros r ON r.id=s.registro_id WHERE r.revision_id=? AND s.instrumento=? AND s.quien=?")?
        .query_map(params![rev, t.id(), quien], |f| Ok(((f.get(0)?, f.get(1)?), leido(f, 2, t.id(), f.get(1)?)?)))?
        .collect::<Result<_, _>>()?)
}

/// Todo lo que valoró esa persona, para que al seguir no se le pida otra vez.
pub fn suya(con: &Connection, rev: i64, quien: &str) -> Res<Tabla> {
    let mut t = tabla_de(con, rev, quien)?;
    for ((registro, d), j) in que_puso_antes(con, rev, &t, quien)? {
        let Some(e) = t.estudios.iter_mut().find(|e| e.registro == registro) else { continue };
        let hueco = if d < 0 { Some(&mut e.global) } else if d >= APLICA { e.aplica.get_mut((d - APLICA) as usize) } else { e.juicios.get_mut(d as usize) };
        if let Some(h) = hueco.filter(|h| h.is_none()) {
            *h = Some(j);
        }
    }
    Ok(t)
}

fn de(con: &Connection, rev: i64, t: &Tabla, revisor: &str) -> Res<Puestos> {
    Ok(con
        .prepare("SELECT s.registro_id, s.dominio, s.juicio, s.razon, s.cita, s.pagina, s.respuestas FROM sesgo_segundos s JOIN registros r ON r.id=s.registro_id WHERE r.revision_id=? AND s.instrumento=? AND s.revisor=?")?
        .query_map(params![rev, t.id(), revisor], |f| Ok(((f.get(0)?, f.get(1)?), leido(f, 2, t.id(), f.get(1)?)?)))?
        .collect::<Result<_, _>>()?)
}

/// De cada casilla acordada: el juicio, cómo se resolvió y quién lo hizo.
fn pactados(con: &Connection, rev: i64, ins: &str) -> Res<std::collections::HashMap<(i64, i64), [String; 3]>> {
    Ok(con
        .prepare("SELECT s.registro_id, s.dominio, s.juicio, s.como, s.quien FROM sesgo_segundos s JOIN registros r ON r.id=s.registro_id WHERE r.revision_id=? AND s.instrumento=? AND s.revisor=?")?
        .query_map(params![rev, ins, PACTADO], |f| Ok(((f.get(0)?, f.get(1)?), [f.get(2)?, f.get(3)?, f.get(4)?])))?
        .collect::<Result<_, _>>()?)
}

/// De quien más casillas valoró, para el anexo. Ninguna si solo valoró una persona.
pub(super) fn el_mas_completo(con: &Connection, rev: i64, t: &Tabla) -> Res<Option<Acuerdo>> {
    let mut mejor: Option<Acuerdo> = None;
    for r in revisores(con, rev)? {
        let a = comparar(con, rev, &r, t)?;
        if a.ambas > mejor.as_ref().map_or(0, |m| m.ambas) {
            mejor = Some(a);
        }
    }
    Ok(mejor)
}

pub fn en_json(a: &Acuerdo) -> Value {
    let mut v = json!(a);
    v["sin_resolver"] = json!(a.sin_resolver());
    v
}

/// El juicio acordado pasa a ser el de la revisión. Vacío, se vuelve a lo que puso la primera persona. `como` y `quien`: igual que en
/// `segundo::resolver`.
pub fn pactar(con: &mut Connection, registro: i64, dominio: i64, j: &Juicio, como: &str, quien: &str) -> Res<()> {
    como_valido(como, quien)?;
    let ins = casilla(con, registro, dominio, j)?;
    let tx = con.transaction()?;
    let una = |tabla: &str, filtro: &str| tx.query_row(&format!("SELECT juicio, razon, cita, pagina, respuestas FROM {tabla} WHERE registro_id=? AND instrumento=? AND dominio=?{filtro}"), params![registro, ins.id, dominio], |f| leido(f, 0, ins.id, dominio)).optional();
    let (antes, ahora) = (una("sesgo_segundos", " AND revisor=''")?, una("sesgo_juicios", "")?);
    if j.juicio.is_empty() {
        if let Some(a) = antes {
            super::juzgar(&tx, registro, dominio, &a)?;
        }
        tx.execute("DELETE FROM sesgo_segundos WHERE registro_id=? AND instrumento=? AND dominio=? AND revisor IN ('','=')", params![registro, ins.id, dominio])?;
    } else {
        let actual = ahora.ok_or_else(|| malo("La primera persona aún no ha valorado esa casilla."))?;
        if antes.is_none() {
            poner(&tx, registro, ins, dominio, PRIMERA, &actual)?;
        }
        // si gana el juicio de la segunda persona, vienen con él su razón y su cita
        super::juzgar(&tx, registro, dominio, j)?;
        poner(&tx, registro, ins, dominio, PACTADO, j)?;
        tx.execute("UPDATE sesgo_segundos SET como=?, quien=? WHERE registro_id=? AND instrumento=? AND dominio=? AND revisor=?", params![como, quien.trim(), registro, ins.id, dominio, PACTADO])?;
    }
    tx.commit()?;
    Ok(())
}

/// Quita lo que valoró. Lo ya pactado se queda: es el juicio de la revisión.
pub fn quitar(con: &Connection, rev: i64, revisor: &str) -> Res<usize> {
    let suyos = con.execute("DELETE FROM sesgo_segundos WHERE revisor=? AND registro_id IN (SELECT id FROM registros WHERE revision_id=?)", params![nombre_valido(revisor)?, rev])?;
    // lo que se fijó de la primera persona solo sirve para comparar: sin acuerdo ni nadie más que lo haya visto, sobra
    con.execute(
        "DELETE FROM sesgo_segundos WHERE revisor='' AND registro_id IN (SELECT id FROM registros WHERE revision_id=?1)
           AND NOT EXISTS(SELECT 1 FROM sesgo_segundos o WHERE o.registro_id=sesgo_segundos.registro_id AND o.instrumento=sesgo_segundos.instrumento AND o.dominio=sesgo_segundos.dominio AND (o.revisor='=' OR o.como=?2))",
        params![rev, VISTA],
    )?;
    Ok(suyos)
}
