//! Lo que RAGIS ha calculado o llevado la cuenta y sostiene un apartado de la tesis: una revisión con su PRISMA, la certeza
//! de un resultado y un metaanálisis. Se escribe cada vez con las cifras de ese momento.
use super::{Connection, Evidencia, OptionalExtension};
use crate::{certeza, metaanalisis as meta, revision};

/// «0,42» en español y «0.42» en inglés.
fn cifra(x: f64, en: bool) -> String {
    let t = format!("{x:.2}");
    if en { t } else { t.replace('.', ",") }
}

/// «1 estudio», «3 estudios»
fn cuantos(n: i64, uno: &str, varios: &str) -> String {
    format!("{n} {}", if n == 1 { uno } else { varios })
}

pub fn de_revision(con: &Connection, id: i64, en: bool) -> Option<Evidencia> {
    let (r, p) = (revision::obtener(con, id).ok()?, revision::prisma(con, id).ok()?);
    let v = &p.total;
    let (identificados, fuera) = (v.identificados + p.fuera.cuantos(), p.fuera.cuantos());
    let mut t = if en {
        format!("PRISMA: {} identified, {}, {} screened, {} read in full; included: {} in {}.", cuantos(identificados, "record", "records"), cuantos(v.duplicados, "duplicate", "duplicates"), v.cribados, v.evaluados_ft, cuantos(p.estudios, "study", "studies"), cuantos(v.incluidos, "publication", "publications"))
    } else {
        format!("PRISMA: {} identificados, {}, {}, {} a texto completo; incluidos: {} en {}.", cuantos(identificados, "registro", "registros"), cuantos(v.duplicados, "duplicado", "duplicados"), cuantos(v.cribados, "cribado", "cribados"), cuantos(v.evaluados_ft, "leído", "leídos"), cuantos(p.estudios, "estudio", "estudios"), cuantos(v.incluidos, "publicación", "publicaciones"))
    };
    if fuera > 0 {
        t += &if en { format!(" Removed before screening, besides duplicates: {fuera}.") } else { format!(" Eliminados antes del cribado, además de los duplicados: {fuera}.") };
    }
    if p.solo_mios {
        t += if en { " Only your own decisions: screening is blinded and you have not finished." } else { " Solo tus decisiones: el cribado va a ciegas y no has terminado." };
    }
    let faltan = v.pendientes_ta + v.pendientes_ft;
    if faltan > 0 {
        t += &if en { format!(" Still to decide: {faltan}.") } else { format!(" Por decidir: {faltan}.") };
    }
    Some(Evidencia { titulo: r.nombre, texto: t, revision: Some(id), existe: true, ..Default::default() })
}

pub fn de_certeza(con: &Connection, id: i64, en: bool) -> Option<Evidencia> {
    let rev: i64 = con.query_row("SELECT revision_id FROM certezas WHERE id=?", [id], |r| r.get(0)).optional().ok()??;
    let c = certeza::listar(con, rev).ok()?.into_iter().find(|c| c.id == id)?;
    Some(Evidencia { texto: c.en_una_linea(en), titulo: c.resultado, revision: Some(rev), existe: true, ..Default::default() })
}

pub fn de_meta(con: &Connection, id: i64, en: bool) -> Option<Evidencia> {
    let e = meta::guardados::leer(con, id).ok()?;
    let titulo = e.titulo.clone();
    let texto = match meta::calcular(&e) {
        Ok(r) => {
            let c = &r.aleatorio;
            let f = |x: f64| cifra(x, en);
            let sep = if en { ", " } else { "; " };
            let nombre = match (r.medida.as_str(), en) {
                ("smd", true) => "Hedges' g",
                ("generico", true) => "Effect",
                ("md", true) => "Mean difference",
                (m, _) => meta::nombre_medida(m),
            };
            let p = match c.p < 0.001 {
                _ if en => meta::p_texto(c.p),
                true => "< 0,001".into(),
                false => format!("= {}", format!("{:.3}", c.p).replace('.', ",")),
            };
            let mut t = format!("{nombre} = {} [{} {}{sep}{}], k = {}, p {}, I² = {}{}%", f(c.estimacion), if en { "95% CI" } else { "IC 95\u{a0}%" }, f(c.li), f(c.ls), r.k, p, r.i2.round(), if en { "" } else { "\u{a0}" });
            if let Some((a, b)) = r.prediccion {
                t += &format!("{sep}{} [{}{sep}{}]", if en { "prediction interval" } else { "intervalo de predicción" }, f(a), f(b));
            }
            t + "."
        }
        Err(_) if en => "Not enough studies with data yet.".into(),
        Err(_) => "Todavía no hay bastantes estudios con datos.".into(),
    };
    Some(Evidencia { titulo, texto, existe: true, ..Default::default() })
}
