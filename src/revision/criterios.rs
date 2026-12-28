//! La pregunta y los criterios de una revisión pueden cambiar, pero no en silencio: si ya se ha cribado con ellos, se dice por qué y
//! queda lo que decían antes. PRISMA 2020 lo pide en los puntos 5 y 24c.
use super::Revision;
use crate::util::{ahora, fecha, malo, Res};
use crate::word::{exacto, Bloque};
use rusqlite::Connection;
use serde::{Deserialize, Serialize};

/// Lo que valía hasta `fecha`, y por qué dejó de valer.
#[derive(Serialize, Deserialize, Default, Clone, Debug, PartialEq)]
#[serde(default)]
pub struct Anteriores {
    pub fecha: i64,
    pub pregunta: String,
    pub incluir: String,
    pub excluir: String,
    pub motivo: String,
    /// Registros que ya tenían una decisión, de alguna persona, con estos criterios.
    pub decididos: i64,
    /// En un servidor de equipos.
    pub quien: String,
}

/// Lo que hay que guardar al pasar de `antes` a `nueva`. Nada si no cambian, o si nadie ha decidido todavía ni hay un protocolo congelado.
pub(super) fn al_cambiar(con: &Connection, antes: &Revision, nueva: &Revision) -> Res<Option<Anteriores>> {
    let igual = |a: &str, b: &str| a.lines().map(str::trim).filter(|l| !l.is_empty()).eq(b.lines().map(str::trim).filter(|l| !l.is_empty()));
    let mismos = igual(&antes.incluir, &nueva.incluir) && igual(&antes.excluir, &nueva.excluir);
    if mismos && igual(&antes.pregunta, &nueva.pregunta) {
        return Ok(None);
    }
    // de cualquiera, aunque aún no toque ver qué decidió
    let decididos: i64 = con.query_row("SELECT count(*) FROM main.registros r WHERE revision_id=? AND duplicado_de IS NULL AND (decision_ta<>'' OR EXISTS(SELECT 1 FROM main.decisiones s WHERE s.registro_id=r.id))", [antes.id], |r| r.get(0))?;
    // escribirlos por primera vez no es cambiarlos; y si una versión del protocolo no se puede leer, existe igual
    let vacios = [&antes.pregunta, &antes.incluir, &antes.excluir].iter().all(|x| x.trim().is_empty());
    if decididos == 0 && (vacios || matches!(super::diferencias::congelado(con), Ok(None))) {
        return Ok(None);
    }
    // lo que se decide sale de los criterios; retocar solo la pregunta se apunta, y la razón es cosa de quien la escribe
    let motivo = nueva.motivo.trim();
    if motivo.is_empty() && !mismos {
        if decididos == 0 {
            return Err(malo("El protocolo ya está congelado: escribe por qué cambian los criterios. Sale en «Diferencias con el protocolo»."));
        }
        return Err(malo(format!("Ya hay registros decididos con estos criterios ({decididos}): escribe por qué los cambias.")));
    }
    Ok(Some(Anteriores { fecha: ahora(), pregunta: antes.pregunta.clone(), incluir: antes.incluir.clone(), excluir: antes.excluir.clone(), motivo: motivo.into(), decididos, quien: nueva.quien.clone() }))
}

/// Para el anexo: con qué criterios se decidió, y qué cambió por el camino.
pub fn documento(r: &Revision, en: bool) -> Vec<Bloque> {
    let tr = |es: &str, ing: &str| if en { ing.to_string() } else { es.to_string() };
    let lista = |b: &mut Vec<Bloque>, titulo: String, t: &str| {
        let v: Vec<&str> = t.lines().map(str::trim).filter(|l| !l.is_empty()).collect();
        if !v.is_empty() {
            b.push(Bloque::Parrafo(format!("**{titulo}**")));
            b.extend(v.into_iter().map(|l| Bloque::Punto(exacto(l))));
        }
    };
    let todo = |b: &mut Vec<Bloque>, pregunta: &str, incluir: &str, excluir: &str| {
        if !pregunta.trim().is_empty() {
            b.push(Bloque::Parrafo(exacto(pregunta.trim())));
        }
        lista(b, tr("Se incluye", "Included"), incluir);
        lista(b, tr("Se excluye", "Excluded"), excluir);
    };
    let mut b = vec![Bloque::Titulo(2, tr("Pregunta y criterios", "Question and criteria"))];
    todo(&mut b, &r.pregunta, &r.incluir, &r.excluir);
    if b.len() == 1 {
        return vec![];
    }
    for (i, a) in r.criterios_antes.iter().enumerate().rev() {
        b.push(Bloque::Titulo(3, format!("{} {}", tr("Hasta el", "Until"), fecha(a.fecha))));
        let quien = if a.quien.is_empty() { String::new() } else { format!(" ({})", a.quien) };
        let motivo = if a.motivo.is_empty() { tr("no se dijo por qué", "no reason was given") } else { a.motivo.trim_end_matches('.').to_string() };
        b.push(Bloque::Parrafo(exacto(&format!("{} {motivo}{quien}. {} {}.", tr("Por qué cambiaron:", "Why they changed:"), tr("Registros que ya tenían decisión:", "Records already decided:"), a.decididos))));
        let sigue = r.criterios_antes.get(i + 1).map_or((&r.pregunta, &r.incluir, &r.excluir), |x| (&x.pregunta, &x.incluir, &x.excluir));
        // solo lo que era distinto
        let cambio = |viejo: &str, nuevo: &str| if viejo == nuevo { String::new() } else if viejo.is_empty() { "—".into() } else { viejo.to_string() };
        todo(&mut b, &cambio(&a.pregunta, sigue.0), &cambio(&a.incluir, sigue.1), &cambio(&a.excluir, sigue.2));
    }
    b
}
