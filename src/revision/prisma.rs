//! El diagrama de flujo PRISMA 2020: los números y el dibujo, con la columna de «otros métodos» si hace falta.
use crate::equipos::ciegas;
use crate::formatos::{esc, figura};
use crate::texto;
use crate::util::{malo, no_existe, Res};
use rusqlite::{params, Connection, OptionalExtension};
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;

/// Los números de una de las dos vías del diagrama, o de las dos juntas.
#[derive(Serialize, Debug, Default, PartialEq, Clone)]
pub struct Via {
    pub identificados: i64,
    pub por_fuente: Vec<(String, i64)>,
    pub duplicados: i64,
    pub cribados: i64,
    pub excluidos_ta: i64,
    pub pendientes_ta: i64,
    /// Publicaciones que pasaron a texto completo.
    pub a_texto_completo: i64,
    pub no_recuperados: i64,
    pub evaluados_ft: i64,
    pub excluidos_ft: i64,
    pub razones_ft: Vec<(String, i64)>,
    pub pendientes_ft: i64,
    pub incluidos: i64,
}

#[derive(Serialize, Debug, Default, PartialEq)]
pub struct Prisma {
    #[serde(flatten)]
    pub total: Via,
    pub bases: Via,
    pub otros: Via,
    /// Un estudio puede estar contado en varias publicaciones.
    pub estudios: i64,
    /// Desacuerdos entre las dos personas que nadie ha resuelto: mientras tanto manda la primera.
    pub sin_acordar: i64,
    /// Los que aún no ha decidido nadie, en cada fase.
    pub sin_decidir_ta: i64,
    pub sin_decidir_ft: i64,
    /// Los números son solo de quien mira: criba a ciegas y no ha terminado.
    pub solo_mios: bool,
    pub fuera: Fuera,
}

/// Registros que salieron de las bases y se quitaron antes de traerlos a RAGIS: el diagrama los cuenta como identificados y como
/// eliminados antes del cribado. Los escribe la persona: RAGIS no los ha visto. `total` y `bases` no los llevan.
#[derive(Serialize, Deserialize, Debug, Default, PartialEq, Clone)]
#[serde(default)]
pub struct Fuera {
    /// Los que una herramienta marcó como no elegibles.
    pub automaticas: i64,
    pub otras: i64,
    /// Con qué herramienta y por qué razones.
    pub nota: String,
}

impl Fuera {
    pub fn cuantos(&self) -> i64 {
        self.automaticas + self.otras
    }
}

pub fn poner_fuera(con: &Connection, rev: i64, f: &Fuera) -> Res<()> {
    if [f.automaticas, f.otras].iter().any(|n| !(0..=10_000_000).contains(n)) {
        return Err(malo("Escribe cuántos registros fueron: un número entero, sin signo."));
    }
    if f.nota.chars().count() > 1000 {
        return Err(malo("La nota admite hasta 1000 caracteres."));
    }
    let f = Fuera { nota: f.nota.trim().into(), ..f.clone() };
    match con.execute("UPDATE revisiones SET fuera_antes=? WHERE id=?", params![serde_json::to_string(&f).unwrap_or_default(), rev])? {
        0 => Err(no_existe("No existe esa revisión.")),
        _ => Ok(()),
    }
}

/// Une las razones que solo cambian en mayúsculas, acentos o puntuación; se queda la forma más usada.
fn juntar(razones: Vec<(String, i64)>) -> Vec<(String, i64)> {
    let mut m: BTreeMap<String, (String, i64, i64)> = BTreeMap::new();
    for (r, n) in razones {
        let k = texto::normalizar(&r).split(|c: char| !c.is_alphanumeric()).filter(|x| !x.is_empty()).collect::<Vec<_>>().join(" ");
        let x = m.entry(k).or_insert_with(|| (r.clone(), n, 0));
        if n > x.1 {
            (x.0, x.1) = (r, n);
        }
        x.2 += n;
    }
    let mut v: Vec<(String, i64)> = m.into_values().map(|(r, _, n)| (r, n)).collect();
    v.sort_by(|a, b| b.1.cmp(&a.1).then(a.0.cmp(&b.0)));
    v
}

/// De qué decisiones salen los números. A quien criba a ciegas se le dan las suyas: con los de todos, mirando el total entre una
/// decisión de la otra persona y la siguiente, se sabía cuál había sido.
struct De {
    revision: i64,
    /// Quién mira, si aún no puede ver lo de los demás.
    yo: Option<String>,
    registros: String,
}

impl De {
    fn todos(revision: i64) -> De {
        De { revision, yo: None, registros: "main.registros".into() }
    }

    fn segun_quien_mira(con: &Connection, revision: i64) -> Res<De> {
        let hay: bool = con.prepare_cached("SELECT 1 FROM sqlite_temp_master WHERE name='yo'")?.exists([])?;
        let yo: String = if hay { con.query_row("SELECT nombre FROM temp.yo", [], |r| r.get(0)).optional()?.unwrap_or_default() } else { String::new() };
        De::para(con, revision, &yo)
    }

    fn para(con: &Connection, revision: i64, yo: &str) -> Res<De> {
        if yo.is_empty() || !ciegas::tapado(con, revision, yo, "ft")? {
            return Ok(De::todos(revision));
        }
        let suya = |f: &str| format!("CASE WHEN t.quien_{f}=?2 THEN t.decision_{f} ELSE coalesce((SELECT d.decision FROM main.decisiones d WHERE d.registro_id=t.id AND d.fase='{f}' AND d.revisor=?2), '') END");
        let ta = if ciegas::tapado(con, revision, yo, "ta")? { suya("ta") } else { "t.decision_ta".into() };
        let registros = format!(
            "(SELECT t.id, t.revision_id, t.duplicado_de, t.importacion_id, t.estudio_de, {ta} AS decision_ta, {} AS decision_ft,
                CASE WHEN t.quien_ft=?2 THEN t.razon_ft ELSE coalesce((SELECT d.razon FROM main.decisiones d WHERE d.registro_id=t.id AND d.fase='ft' AND d.revisor=?2), '') END AS razon_ft
              FROM main.registros t WHERE t.revision_id=?1 LIMIT -1)",
            suya("ft")
        );
        Ok(De { revision, yo: Some(yo.into()), registros })
    }

    fn valores(&self) -> Vec<rusqlite::types::Value> {
        std::iter::once(self.revision.into()).chain(self.yo.clone().map(Into::into)).collect()
    }
}

/// Se piden varias cuentas tras cada decisión: `registros_conteo` (src/db.rs) lleva todas las columnas que aparecen aquí.
fn sql(de: &str, via: &str, que: &str, cond: &str) -> String {
    let suyos = match via {
        "" => "1=1",
        "otros" => "importacion_id IN (SELECT id FROM importaciones WHERE via='otros')",
        _ => "(importacion_id IS NULL OR importacion_id NOT IN (SELECT id FROM importaciones WHERE via='otros'))",
    };
    format!("SELECT {que} FROM {de} WHERE revision_id=?1 AND {suyos} AND {cond}")
}

fn contar(con: &Connection, de: &De, via: &str) -> Res<Via> {
    let grupos = |tabla: &str, col: &str, cond: &str, valores: Vec<rusqlite::types::Value>| -> rusqlite::Result<Vec<(String, i64)>> {
        con.prepare(&(sql(tabla, via, &format!("{col}, count(*)"), cond) + " GROUP BY 1 ORDER BY 2 DESC, 1"))?.query_map(rusqlite::params_from_iter(valores), |r| Ok((r.get(0)?, r.get(1)?)))?.collect()
    };
    // todas de una pasada
    let si = |cond: &str| format!("count(*) FILTER (WHERE duplicado_de IS NULL AND {cond})");
    let cuentas = [
        "count(*)".to_string(),
        "count(*) FILTER (WHERE duplicado_de IS NOT NULL)".into(),
        si("1=1"),
        si("decision_ta='excluir'"),
        si("decision_ta=''"),
        si("decision_ta='incluir'"),
        si("decision_ta='incluir' AND decision_ft='sin_acceso'"),
        si("decision_ta='incluir' AND decision_ft IN ('incluir','excluir')"),
        si("decision_ta='incluir' AND decision_ft='excluir'"),
        si("decision_ta='incluir' AND decision_ft=''"),
        si("decision_ta='incluir' AND decision_ft='incluir'"),
    ];
    let mut v = con.query_row(&sql(&de.registros, via, &cuentas.join(", "), "1=1"), rusqlite::params_from_iter(de.valores()), |r| {
        Ok(Via {
            identificados: r.get(0)?,
            duplicados: r.get(1)?,
            cribados: r.get(2)?,
            excluidos_ta: r.get(3)?,
            pendientes_ta: r.get(4)?,
            a_texto_completo: r.get(5)?,
            no_recuperados: r.get(6)?,
            evaluados_ft: r.get(7)?,
            excluidos_ft: r.get(8)?,
            pendientes_ft: r.get(9)?,
            incluidos: r.get(10)?,
            ..Default::default()
        })
    })?;
    v.por_fuente = grupos("main.registros", "CASE fuente WHEN '' THEN 'sin fuente' ELSE fuente END", "1=1", vec![de.revision.into()])?;
    v.razones_ft = juntar(grupos(&de.registros, "razon_ft", "duplicado_de IS NULL AND decision_ta='incluir' AND decision_ft='excluir'", de.valores())?);
    Ok(v)
}

/// Los números que le toca ver a quien mira: los de todos, o los suyos si criba a ciegas y no ha terminado.
pub fn prisma(con: &Connection, rev: i64) -> Res<Prisma> {
    con_cuentas_de(con, De::segun_quien_mira(con, rev)?)
}

/// Lo mismo, para quien no lee con su propia conexión: al guardar algo se ve todo.
pub fn prisma_para(con: &Connection, rev: i64, quien: Option<&str>) -> Res<Prisma> {
    con_cuentas_de(con, De::para(con, rev, quien.unwrap_or(""))?)
}

fn con_cuentas_de(con: &Connection, de: De) -> Res<Prisma> {
    let rev = de.revision;
    let total = contar(con, &de, "")?;
    let otros = contar(con, &de, "otros")?;
    let bases = if otros.identificados == 0 { total.clone() } else { contar(con, &de, "bases")? };
    let fuera: Option<String> = con.query_row("SELECT fuera_antes FROM main.revisiones WHERE id=?", [rev], |r| r.get(0)).optional()?;
    let libres = |cond: &str| -> rusqlite::Result<i64> { con.query_row(&sql("main.registros", "", "count(*)", &format!("duplicado_de IS NULL AND {cond}")), [rev], |r| r.get(0)) };
    let titulos_tapados = match &de.yo {
        Some(yo) => ciegas::tapado(con, rev, yo, "ta")?,
        None => false,
    };
    Ok(Prisma {
        fuera: fuera.and_then(|t| serde_json::from_str(&t).ok()).unwrap_or_default(),
        estudios: con.query_row(&sql(&de.registros, "", "count(DISTINCT coalesce(estudio_de, id))", "duplicado_de IS NULL AND decision_ta='incluir' AND decision_ft='incluir'"), rusqlite::params_from_iter(de.valores()), |r| r.get(0))?,
        // cuántas veces no coinciden también dice qué puso la otra persona
        sin_acordar: if de.yo.is_some() { 0 } else { con.query_row(
            "SELECT count(DISTINCT r.id) FROM main.registros r JOIN main.decisiones d ON d.registro_id=r.id AND d.revisor NOT IN ('','=')
             WHERE r.revision_id=? AND r.duplicado_de IS NULL
               AND ((d.fase='ta' AND r.decision_ta<>'' AND d.decision<>r.decision_ta) OR (d.fase='ft' AND r.decision_ft IN ('incluir','excluir') AND d.decision<>r.decision_ft))
               AND NOT EXISTS(SELECT 1 FROM main.decisiones p WHERE p.registro_id=r.id AND p.fase=d.fase AND p.revisor='=')",
            [rev],
            |r| r.get(0),
        )? },
        sin_decidir_ta: libres("decision_ta=''")?,
        // cuántos esperan a texto completo dice cuántos se incluyeron por título
        sin_decidir_ft: if titulos_tapados { 0 } else { libres("decision_ta='incluir' AND decision_ft=''")? },
        solo_mios: de.yo.is_some(),
        total,
        bases,
        otros,
    })
}

/// Parte un texto en renglones de `n` letras como mucho, sin cortar palabras ni los espacios duros.
fn partir(t: &str, n: usize) -> Vec<String> {
    let mut v: Vec<String> = vec![];
    for p in t.split([' ', '\n']).filter(|p| !p.is_empty()) {
        match v.last_mut().filter(|l| l.chars().count() + 1 + p.chars().count() <= n) {
            Some(l) => *l = format!("{l} {p}"),
            None => v.push(p.into()),
        }
    }
    v
}

#[derive(Default)]
struct Caja {
    /// (texto, en negrita, sangría)
    lineas: Vec<(String, bool, bool)>,
    ancho: i32,
}

const RENGLON: i32 = 17;

impl Caja {
    fn nueva(ancho: i32) -> Caja {
        Caja { lineas: vec![], ancho }
    }
    fn letras(&self) -> usize {
        (self.ancho - 20) as usize * 10 / 66
    }
    fn titulo(mut self, t: &str, n: Option<i64>) -> Caja {
        let t = n.map(|n| format!("{t} (n\u{a0}=\u{a0}{n})")).unwrap_or_else(|| t.into());
        self.lineas.extend(partir(&t, self.letras()).into_iter().map(|l| (l, true, false)));
        self
    }
    fn dato(mut self, t: &str, n: i64) -> Caja {
        self.lineas.extend(partir(&format!("{t} (n\u{a0}=\u{a0}{n})"), self.letras() - 2).into_iter().map(|l| (l, false, true)));
        self
    }
    fn si(self, t: &str, n: i64) -> Caja {
        if n > 0 { self.dato(t, n) } else { self }
    }
    /// «Registros identificados (n = 50); PubMed (n = 30)»
    fn dice(&self) -> String {
        let t = self.lineas.iter().map(|l| l.0.as_str()).collect::<Vec<_>>().join(" ").replace('\u{a0}', " ");
        regex::Regex::new(r"(\(n = \d+\)) ").expect("expresión fija").replace_all(&t, "$1; ").into_owned()
    }
    fn alto(&self) -> i32 {
        16 + RENGLON * self.lineas.len() as i32
    }
}

/// Diagrama de flujo PRISMA 2020 (SVG autónomo).
pub fn prisma_svg(p: &Prisma, titulo: &str, en: bool) -> String {
    let tr = |es: &'static str, ing: &'static str| if en { ing } else { es };
    let vias: Vec<(&Via, &str)> = [
        (&p.bases, tr("Identificación en bases de datos y registros", "Identification via databases and registers")),
        (&p.otros, tr("Identificación por otros métodos", "Identification via other methods")),
    ]
    .into_iter()
    .filter(|(v, _)| v.identificados > 0)
    .collect();
    let vias = if vias.is_empty() { vec![(&p.bases, tr("Identificación en bases de datos y registros", "Identification via databases and registers"))] } else { vias };
    let (wi, wd, hueco) = (300, 250, 30);
    let paso = wi + wd + hueco * 2;
    // cada vía: cuatro filas con su caja principal y la de lo que se queda fuera
    let columnas: Vec<Vec<(Caja, Option<Caja>)>> = vias
        .iter()
        .enumerate()
        .map(|(i, (v, _))| {
            let pend = tr("pendientes", "pending");
            // lo quitado antes de llegar a RAGIS salió de las bases: va en la primera vía
            let fuera = if i == 0 { p.fuera.clone() } else { Fuera::default() };
            let identificados = v
                .por_fuente
                .iter()
                .fold(Caja::nueva(wi).titulo(tr("Registros identificados", "Records identified"), Some(v.identificados + fuera.cuantos())), |c, (f, n)| c.dato(f, *n))
                .si(tr("quitados antes de importarlos, sin repartir por base", "removed before import, not split by database"), fuera.cuantos());
            let excluidos = v.razones_ft.iter().fold(Caja::nueva(wd).titulo(tr("Publicaciones excluidas", "Reports excluded"), Some(v.excluidos_ft)), |c, (r, n)| c.dato(r, *n));
            vec![
                (
                    identificados,
                    Some(Caja::nueva(wd).titulo(tr("Eliminados antes del cribado", "Removed before screening"), None)
                        .dato(tr("Registros duplicados", "Duplicate records"), v.duplicados)
                        .si(tr("Marcados como no elegibles por herramientas automáticas", "Records marked as ineligible by automation tools"), fuera.automaticas)
                        .si(tr("Eliminados por otras razones", "Records removed for other reasons"), fuera.otras)),
                ),
                (
                    Caja::nueva(wi).titulo(tr("Registros cribados", "Records screened"), Some(v.cribados - v.pendientes_ta)).si(pend, v.pendientes_ta),
                    Some(Caja::nueva(wd).titulo(tr("Registros excluidos", "Records excluded"), Some(v.excluidos_ta))),
                ),
                (
                    Caja::nueva(wi).titulo(tr("Publicaciones buscadas para leerlas enteras", "Reports sought for retrieval"), Some(v.a_texto_completo)),
                    Some(Caja::nueva(wd).titulo(tr("Publicaciones no recuperadas", "Reports not retrieved"), Some(v.no_recuperados))),
                ),
                (
                    Caja::nueva(wi).titulo(tr("Publicaciones evaluadas a texto completo", "Reports assessed for eligibility"), Some(v.evaluados_ft)).si(pend, v.pendientes_ft),
                    Some(excluidos),
                ),
            ]
        })
        .collect();
    let x0 = 60;
    let ancho = x0 + paso * vias.len() as i32 - hueco + 10;
    let mut y = 92;
    let mut filas = vec![]; // (y, alto)
    for f in 0..4 {
        let alto = columnas.iter().flat_map(|c| [Some(c[f].0.alto()), c[f].1.as_ref().map(Caja::alto)]).flatten().max().unwrap_or(0);
        filas.push((y, alto));
        y += alto + 34;
    }
    let mut fin = Caja::nueva(wi).titulo(tr("Estudios incluidos en la revisión", "Studies included in the review"), Some(p.estudios));
    if p.estudios != p.total.incluidos {
        fin = fin.titulo(tr("Publicaciones de esos estudios", "Reports of included studies"), Some(p.total.incluidos));
    }
    let y_fin = y;
    let mut notas = vec![];
    if p.total.pendientes_ta + p.total.pendientes_ft > 0 {
        notas.push(format!("{} {}", p.total.pendientes_ta + p.total.pendientes_ft, tr("decisiones pendientes", "decisions pending")));
    }
    if p.solo_mios {
        notas.push(tr("solo cuenta las decisiones de quien lo descarga, que criba a ciegas y no ha terminado", "it only counts the decisions of the person downloading it, who is screening blinded and has not finished").into());
    }
    if p.sin_acordar > 0 {
        notas.push(format!("{} {}", p.sin_acordar, if p.sin_acordar == 1 { tr("desacuerdo entre las dos personas sin resolver: se cuenta lo que decidió la primera", "unresolved disagreement between the two reviewers: the first one's decision is counted") } else { tr("desacuerdos entre las dos personas sin resolver: se cuenta lo que decidió la primera", "unresolved disagreements between the two reviewers: the first one's decision is counted") }));
    }
    let nota = if notas.is_empty() { vec![] } else { partir(&format!("{}: {}.", tr("Provisional", "Provisional"), notas.join("; ")), (ancho - x0) as usize * 10 / 62) };
    let total = y_fin + fin.alto() + 34 + 16 * nota.len() as i32 + if nota.is_empty() { 0 } else { 8 };
    let mut s = format!(
        "<svg xmlns=\"http://www.w3.org/2000/svg\" width=\"{ancho}\" height=\"{total}\" viewBox=\"0 0 {ancho} {total}\" font-family=\"-apple-system, Helvetica, Arial, sans-serif\" font-size=\"12.5\" fill=\"#1b2233\">\
         <rect width=\"{ancho}\" height=\"{total}\" fill=\"#fff\"/>\
         <defs><marker id=\"f\" markerWidth=\"8\" markerHeight=\"8\" refX=\"7\" refY=\"4\" orient=\"auto\"><path d=\"M0,0 L8,4 L0,8 z\" fill=\"#555\"/></marker></defs>\
         <text x=\"{x0}\" y=\"30\" font-size=\"15\" font-weight=\"bold\">{}</text>",
        esc(&format!("PRISMA 2020 — {titulo}"))
    );
    let caja = |s: &mut String, c: &Caja, x: i32, y: i32, fondo: &str| {
        s.push_str(&format!("<rect x=\"{x}\" y=\"{y}\" width=\"{}\" height=\"{}\" rx=\"6\" fill=\"{fondo}\" stroke=\"#4a5a78\"/>", c.ancho, c.alto()));
        for (k, (l, negrita, sangria)) in c.lineas.iter().enumerate() {
            let peso = if *negrita { " font-weight=\"600\"" } else { "" };
            s.push_str(&format!("<text x=\"{}\" y=\"{}\"{peso}>{}</text>", x + 10 + if *sangria { 10 } else { 0 }, y + 21 + RENGLON * k as i32, esc(&l.replace('\u{a0}', " "))));
        }
    };
    let flecha = |s: &mut String, d: String| s.push_str(&format!("<path d=\"{d}\" fill=\"none\" stroke=\"#555\" marker-end=\"url(#f)\"/>"));
    // las tres fases, a la izquierda
    for (t, a, b) in [
        (tr("Identificación", "Identification"), 48, filas[0].0 + filas[0].1),
        (tr("Cribado", "Screening"), filas[1].0, filas[3].0 + filas[3].1),
        (tr("Inclusión", "Included"), y_fin - 12, y_fin + fin.alto() + 12),
    ] {
        let m = (a + b) / 2;
        s.push_str(&format!("<rect x=\"14\" y=\"{a}\" width=\"26\" height=\"{}\" rx=\"6\" fill=\"#dfe7f5\"/>", b - a));
        let menor = if (b - a) < 90 { " font-size=\"10\"" } else { "" };
        s.push_str(&format!("<text x=\"27\" y=\"{m}\" transform=\"rotate(-90 27 {m})\" text-anchor=\"middle\" dominant-baseline=\"central\" font-weight=\"600\"{menor}>{t}</text>"));
    }
    for (i, (col, (_, nombre))) in columnas.iter().zip(&vias).enumerate() {
        let xi = x0 + paso * i as i32;
        let xd = xi + wi + hueco;
        s.push_str(&format!("<rect x=\"{xi}\" y=\"48\" width=\"{}\" height=\"28\" rx=\"6\" fill=\"#fff3cf\" stroke=\"#c9a227\"/><text x=\"{}\" y=\"66\" text-anchor=\"middle\" font-weight=\"600\">{}</text>", wi + hueco + wd, xi + (wi + hueco + wd) / 2, esc(nombre)));
        for (f, (izq, der)) in col.iter().enumerate() {
            let (yf, _) = filas[f];
            caja(&mut s, izq, xi, yf, "#f5f7fb");
            if let Some(d) = der {
                caja(&mut s, d, xd, yf, "#fff");
                let ym = yf + izq.alto().min(d.alto()) / 2;
                flecha(&mut s, format!("M{},{ym} H{}", xi + wi, xd - 2));
            }
            let xm = xi + wi / 2;
            let abajo = yf + izq.alto();
            match filas.get(f + 1) {
                Some((y2, _)) => flecha(&mut s, format!("M{xm},{abajo} V{}", y2 - 2)),
                None if i == 0 => flecha(&mut s, format!("M{xm},{abajo} V{}", y_fin - 2)),
                // la segunda vía llega al mismo cuadro final, por debajo de lo excluido
                None => flecha(&mut s, format!("M{xm},{abajo} V{} H{}", y_fin + fin.alto() / 2, x0 + wi + 2)),
            }
        }
    }
    caja(&mut s, &fin, x0, y_fin, "#e6f4ea");
    for (k, l) in nota.iter().enumerate() {
        s.push_str(&format!("<text x=\"{x0}\" y=\"{}\" font-size=\"11.5\" fill=\"#8a4b00\">{}</text>", y_fin + fin.alto() + 34 + 16 * k as i32, esc(l)));
    }
    s.push_str("</svg>");
    let mut dice: Vec<String> = columnas.iter().zip(&vias).map(|(col, (_, nombre))| format!("{nombre}: {}.", col.iter().flat_map(|(a, b)| [Some(a), b.as_ref()]).flatten().map(Caja::dice).collect::<Vec<_>>().join(". "))).collect();
    dice.push(format!("{}. {}", fin.dice(), nota.join(" ")));
    figura(s, &format!("PRISMA 2020 — {titulo}"), &dice.join(" "))
}

#[cfg(test)]
mod pruebas {
    use super::super::*;
    use super::*;

    /// Con 20 000 registros, leer las filas enteras para cada cuenta hacía esperar medio segundo tras cada decisión.
    #[test]
    fn las_cuentas_no_leen_los_registros_enteros() {
        let con = crate::db::de_prueba("prisma-indice");
        for via in ["", "otros", "bases"] {
            for (que, cond) in [("count(*)", "1=1"), ("count(*)", "duplicado_de IS NULL AND decision_ta='incluir' AND decision_ft IN ('incluir','excluir')"), ("fuente, count(*)", "1=1"), ("razon_ft, count(*)", "duplicado_de IS NULL AND decision_ft='excluir'")] {
                let plan: Vec<String> = con.prepare(&format!("EXPLAIN QUERY PLAN {}", sql("main.registros", via, que, cond))).unwrap().query_map([1], |r| r.get(3)).unwrap().map(Result::unwrap).collect();
                assert!(plan.iter().any(|x| x.contains("registros USING COVERING INDEX")), "{via} {que} {cond}: {plan:?}");
            }
        }
        // las listas leen la fila entera: por ese índice irían saltando por toda la tabla
        let lista: String = con.query_row("EXPLAIN QUERY PLAN SELECT * FROM registros WHERE revision_id=1 AND duplicado_de IS NULL AND decision_ta='' ORDER BY id", [], |r| r.get(3)).unwrap();
        assert!(!lista.contains("registros_conteo"), "{lista}");
    }

    #[test]
    fn las_dos_vias_y_lo_que_no_se_pudo_leer() {
        let mut con = crate::db::de_prueba("prisma");
        let rev = guardar(&con, &Revision { nombre: "R".into(), ..Default::default() }).unwrap().id;
        let r = |t: &str| Referencia { titulo: t.into(), anio: Some(2020), ..Default::default() };
        importar(&mut con, rev, &["Un estudio sobre propósito", "Otro estudio sobre propósito", "Un tercer estudio más"].map(r), "Scopus").unwrap();
        importar_de(&mut con, rev, &["Un estudio sobre propósito", "Hallado en una lista de referencias"].map(r), &Importacion { via: "otros".into(), ..Importacion::de("Listas de referencias") }).unwrap();
        let ids: Vec<i64> = registros(&con, rev, "todos").unwrap().iter().map(|x| x.id).collect();
        for i in &ids {
            decidir(&con, *i, "ta", "incluir", "").unwrap();
        }
        decidir(&con, ids[0], "ft", "sin_acceso", "").unwrap();
        decidir(&con, ids[1], "ft", "excluir", "Otra población").unwrap();
        decidir(&con, ids[2], "ft", "excluir", "otra poblacion.").unwrap();
        decidir(&con, ids[3], "ft", "incluir", "").unwrap();
        con.execute("INSERT INTO decisiones(registro_id, revisor, fase, decision, fecha) VALUES (?, 'Leo', 'ta', 'excluir', 0)", [ids[1]]).unwrap();
        let p = prisma(&con, rev).unwrap();
        assert_eq!((p.total.identificados, p.bases.identificados, p.otros.identificados, p.otros.duplicados), (5, 3, 2, 1));
        assert_eq!((p.total.a_texto_completo, p.total.no_recuperados, p.total.evaluados_ft, p.total.excluidos_ft, p.total.incluidos), (4, 1, 3, 2, 1));
        assert_eq!(p.total.razones_ft.len(), 1, "la misma razón escrita de dos maneras cuenta junta");
        assert_eq!((p.sin_acordar, p.estudios), (1, 1));
        // lo que entra menos lo que sale es lo que sigue, en cada vía
        for v in [&p.bases, &p.otros, &p.total] {
            assert_eq!(v.identificados - v.duplicados, v.cribados);
            assert_eq!(v.cribados - v.excluidos_ta - v.pendientes_ta, v.a_texto_completo);
            assert_eq!(v.a_texto_completo - v.no_recuperados - v.pendientes_ft, v.evaluados_ft);
            assert_eq!(v.evaluados_ft - v.excluidos_ft, v.incluidos);
        }
        // lo que se quitó antes de importarlo entra y sale en la primera vía, y las cuentas de la revisión no se mueven
        assert!(!prisma_svg(&p, "R", true).contains("automation tools"));
        assert!(poner_fuera(&con, rev, &Fuera { otras: -1, ..Default::default() }).is_err());
        poner_fuera(&con, rev, &Fuera { automaticas: 40, otras: 7, nota: " filtro de la base ".into() }).unwrap();
        let p = prisma(&con, rev).unwrap();
        assert_eq!((p.total.identificados, p.fuera.nota.as_str()), (5, "filtro de la base"));
        let s = prisma_svg(&p, "R", true);
        let llano = regex::Regex::new("<[^>]+>").unwrap().replace_all(&s, " ").split_whitespace().collect::<Vec<_>>().join(" ");
        for x in ["Records identified (n = 50)", "not split by database (n = 47)", "ineligible by automation tools (n = 40)", "removed for other reasons (n = 7)", "Records identified (n = 2)"] {
            assert!(llano.contains(x), "{x}: {llano}");
        }
        // y se oye con las mismas cifras
        let desc = s.split_once("<desc>").and_then(|x| x.1.split_once("</desc>")).unwrap().0;
        assert!(s.contains(" role=\"img\"><title>PRISMA 2020 — R</title><desc>Identification via databases and registers: Records identified (n = 50);") && desc.contains("Reports not retrieved (n = 1)") && desc.contains("Studies included in the review (n = 1)") && desc.contains("Provisional"), "{desc}");
        if let Ok(d) = std::env::var("RAGIS_DIBUJOS") {
            std::fs::write(format!("{d}/prisma-dos.svg"), prisma_svg(&p, "Propósito en la vida y mortalidad", false)).unwrap();
        }
        assert!(s.contains("Reports not retrieved (n = 1)") && s.contains("via other methods") && s.contains("Provisional"), "{s}");
        assert!(!prisma_svg(&Prisma { bases: p.bases.clone(), total: p.bases.clone(), estudios: 0, ..Default::default() }, "R", false).contains("otros métodos"));
    }

    #[test]
    fn los_renglones_no_cortan_palabras() {
        assert_eq!(partir("Sin datos de sentido de vida en personas mayores", 20), ["Sin datos de sentido", "de vida en personas", "mayores"]);
        assert_eq!(partir("supercalifragilísticoespialidoso", 10).len(), 1);
    }
}
