//! Segunda persona que criba: decide sin ver lo que decidió la primera, se mide el acuerdo (kappa de Cohen) y los
//! desacuerdos se resuelven de uno en uno. Las decisiones de cada quien se conservan: el acuerdo se calcula siempre con
//! ellas, no con lo que se pactó después.
use crate::cribado;
use crate::revision::{self, Registro};
use crate::util::{ahora, malo, no_existe, Res};
use rusqlite::{params, Connection, OptionalExtension};
use serde_json::{json, Value};
use std::collections::{HashMap, HashSet};

/// Filas de `decisiones` que no son de la segunda persona: lo que decidió la primera antes de pactar, y lo pactado.
pub(crate) const PRIMERA: &str = "";
pub(crate) const PACTADO: &str = "=";
/// En `como`, una segunda decisión que ya se ha enseñado al lado de la primera.
pub(crate) const VISTA: &str = "vista";

fn fase_valida(fase: &str) -> Res<()> {
    if ["ta", "ft"].contains(&fase) {
        Ok(())
    } else {
        Err(malo("La fase debe ser «ta» o «ft»."))
    }
}

pub(crate) fn nombre_valido(n: &str) -> Res<String> {
    let n = n.trim();
    if n.is_empty() || n == PACTADO || n.chars().count() > 80 {
        return Err(malo("Escribe el nombre de la segunda persona (80 caracteres como mucho)."));
    }
    Ok(n.to_string())
}

/// Quién resuelve un desacuerdo: las dos personas por consenso, una tercera o una de las dos. Vacío, no consta.
pub(crate) fn como_valido(como: &str, quien: &str) -> Res<()> {
    if ["", "consenso", "tercera", "una"].contains(&como) && quien.chars().count() <= 80 {
        return Ok(());
    }
    Err(malo("Di quién resuelve el desacuerdo: las dos personas, una tercera o una de las dos (el nombre, de 80 caracteres como mucho)."))
}

/// Quiénes han cribado además de la primera persona, y cuánto.
pub fn revisores(con: &Connection, rev: i64) -> Res<Vec<Value>> {
    Ok(con
        .prepare("SELECT d.revisor, sum(d.fase='ta'), sum(d.fase='ft') FROM main.decisiones d JOIN main.registros r ON r.id=d.registro_id WHERE r.revision_id=? AND d.revisor NOT IN ('','=') GROUP BY d.revisor ORDER BY min(d.fecha)")?
        .query_map([rev], |r| Ok(json!({"nombre": r.get::<_, String>(0)?, "ta": r.get::<_, i64>(1)?, "ft": r.get::<_, i64>(2)?})))?
        .collect::<Result<_, _>>()?)
}

pub fn decidir(con: &Connection, reg: i64, revisor: &str, fase: &str, decision: &str, razon: &str) -> Res<()> {
    fase_valida(fase)?;
    let quien = nombre_valido(revisor)?;
    let duplicado: Option<i64> = con.query_row("SELECT duplicado_de FROM registros WHERE id=?", [reg], |r| r.get(0)).optional()?.ok_or_else(|| no_existe("No existe ese registro."))?;
    if duplicado.is_some() {
        return Err(malo("Ese registro es un duplicado: no se criba."));
    }
    if con.query_row(&format!("SELECT quien_{fase} FROM registros WHERE id=?"), [reg], |r| r.get::<_, String>(0))? == quien {
        return Err(malo("Ese registro ya lo decidiste como primera persona."));
    }
    if comparada(con, reg, &quien, fase, decision)? {
        return Err(malo("Ese registro ya se comparó con lo que decidió la otra persona: el cambio se acuerda en «Segunda persona»."));
    }
    match decision {
        "" => {
            con.execute("DELETE FROM decisiones WHERE registro_id=? AND revisor=? AND fase=?", params![reg, quien, fase])?;
        }
        "incluir" | "excluir" => {
            if fase == "ft" && decision == "excluir" && razon.trim().is_empty() {
                return Err(malo("Indica la razón de exclusión (PRISMA la pide para el texto completo)."));
            }
            con.execute(
                "INSERT INTO decisiones(registro_id, revisor, fase, decision, razon, fecha) VALUES (?1,?2,?3,?4,?5,?6)
                 ON CONFLICT(registro_id, revisor, fase) DO UPDATE SET decision=?4, razon=?5, fecha=?6",
                params![reg, quien, fase, decision, razon.trim(), ahora()],
            )?;
        }
        _ => return Err(malo("La decisión debe ser «incluir», «excluir» o vacía.")),
    }
    Ok(())
}

/// ¿Cambiaría con esto una segunda decisión que ya se ha visto al lado de la primera?
fn comparada(con: &Connection, reg: i64, quien: &str, fase: &str, decision: &str) -> Res<bool> {
    Ok(con.prepare_cached("SELECT 1 FROM decisiones WHERE registro_id=? AND revisor=? AND fase=? AND como=? AND decision<>?")?.exists(params![reg, quien, fase, VISTA, decision])?)
}

/// Lo que se resolvió entre las dos personas no se cambia por otro lado: ni esa decisión, ni la del título de un artículo cuyo
/// texto completo ya se acordó.
pub fn exige_sin_acordar(con: &Connection, reg: i64, fase: &str, decision: &str) -> Res<()> {
    let pactada = |f: &str| -> Res<Option<String>> {
        Ok(con.prepare_cached("SELECT decision FROM main.decisiones WHERE registro_id=? AND revisor=? AND fase=?")?.query_row(params![reg, PACTADO, f], |r| r.get(0)).optional()?)
    };
    if pactada(fase)?.is_some_and(|d| d != decision) || (fase == "ta" && decision != "incluir" && pactada("ft")?.is_some()) {
        return Err(malo("Esa decisión se acordó con la otra persona: para cambiarla, ve a «Segunda persona»."));
    }
    Ok(())
}

/// Al enseñar los desacuerdos se fija lo que dijo cada persona. Si no, bastaría con cambiar una decisión después de verlos para que
/// la kappa subiera. En un servidor de equipos lo guarda `equipos::ciegas`, que no deja cambiarla.
pub fn fijar(con: &mut Connection, rev: i64, revisor: &str, fase: &str) -> Res<()> {
    fase_valida(fase)?;
    let quien = nombre_valido(revisor)?;
    let tx = con.transaction()?;
    tx.execute(
        &format!("INSERT OR IGNORE INTO decisiones(registro_id, revisor, fase, decision, razon, fecha)
                  SELECT r.id, ?1, ?2, r.decision_{fase}, r.razon_{fase}, ?3 FROM registros r JOIN decisiones d ON d.registro_id=r.id AND d.revisor=?4 AND d.fase=?2
                  WHERE r.revision_id=?5 AND r.duplicado_de IS NULL AND r.decision_{fase} IN ('incluir','excluir') AND r.decision_{fase}<>d.decision"),
        params![PRIMERA, fase, ahora(), quien, rev],
    )?;
    tx.execute(
        &format!("UPDATE decisiones SET como=?1 WHERE revisor=?2 AND fase=?3 AND como='' AND registro_id IN (SELECT id FROM registros WHERE revision_id=?4 AND decision_{fase} IN ('incluir','excluir'))"),
        params![VISTA, quien, fase, rev],
    )?;
    Ok(tx.commit()?)
}

type Decisiones = HashMap<i64, (String, String)>;

fn de(con: &Connection, rev: i64, revisor: &str, fase: &str) -> Res<Decisiones> {
    Ok(con
        .prepare("SELECT d.registro_id, d.decision, d.razon FROM decisiones d JOIN registros r ON r.id=d.registro_id WHERE r.revision_id=? AND d.revisor=? AND d.fase=?")?
        .query_map(params![rev, revisor, fase], |r| Ok((r.get(0)?, (r.get(1)?, r.get(2)?))))?
        .collect::<Result<_, _>>()?)
}

/// Cómo quedó un desacuerdo: la decisión, por qué, de qué forma se resolvió y quién lo hizo.
struct Resuelto {
    decision: String,
    razon: String,
    como: String,
    quien: String,
}

fn pactadas(con: &Connection, rev: i64, fase: &str) -> Res<HashMap<i64, Resuelto>> {
    Ok(con
        .prepare("SELECT d.registro_id, d.decision, d.razon, d.como, d.quien FROM decisiones d JOIN registros r ON r.id=d.registro_id WHERE r.revision_id=? AND d.revisor=? AND d.fase=?")?
        .query_map(params![rev, PACTADO, fase], |r| Ok((r.get(0)?, Resuelto { decision: r.get(1)?, razon: r.get(2)?, como: r.get(3)?, quien: r.get(4)? })))?
        .collect::<Result<_, _>>()?)
}

/// Los registros que ya decidió, como segunda persona o, en un servidor de equipos, como primera.
fn hechas(con: &Connection, rev: i64, revisor: &str, fase: &str) -> Res<HashSet<i64>> {
    Ok(con
        .prepare(&format!("SELECT r.id FROM main.registros r WHERE r.revision_id=?1 AND ((r.decision_{fase}<>'' AND r.quien_{fase}=?2) OR EXISTS(SELECT 1 FROM main.decisiones d WHERE d.registro_id=r.id AND d.revisor=?2 AND d.fase=?3))"))?
        .query_map(params![rev, revisor, fase], |r| r.get(0))?
        .collect::<Result<_, _>>()?)
}

/// Lo que le queda por cribar, sin enseñar lo que decidió la primera persona.
pub fn pendientes(con: &Connection, rev: i64, revisor: &str, fase: &str) -> Res<Vec<Registro>> {
    fase_valida(fase)?;
    let hechas = hechas(con, rev, &nombre_valido(revisor)?, fase)?;
    let v = revision::registros(con, rev, if fase == "ta" { "todos" } else { "incluidos_ta" })?;
    let limpio = |r: Registro| Registro { decision_ta: String::new(), razon_ta: String::new(), decision_ft: String::new(), razon_ft: String::new(), quien: String::new(), ..r };
    Ok(v.into_iter().filter(|r| !hechas.contains(&r.id)).map(limpio).collect())
}

/// Kappa de Cohen con su intervalo del 95 % (error típico de Fleiss, Cohen y Everitt, 1969). `cuadro[i][j]`: cuántas veces la
/// primera persona dijo `i` y la segunda `j`. Sin variación no hay kappa.
pub fn kappa_de(cuadro: &[Vec<f64>]) -> Option<(f64, f64, f64)> {
    let m = cuadro.len();
    let n: f64 = cuadro.iter().flatten().sum();
    if n < 1.0 {
        return None;
    }
    let p = |i: usize, j: usize| cuadro[i][j] / n;
    let filas: Vec<f64> = (0..m).map(|i| (0..m).map(|j| p(i, j)).sum()).collect();
    let columnas: Vec<f64> = (0..m).map(|j| (0..m).map(|i| p(i, j)).sum()).collect();
    let po: f64 = (0..m).map(|i| p(i, i)).sum();
    let pe: f64 = (0..m).map(|i| filas[i] * columnas[i]).sum();
    if 1.0 - pe < 1e-12 {
        return None;
    }
    // sin el ruido de la coma flotante: 0,40 no puede salir 0,3999999999999999 y leerse como pobre
    let k = ((po - pe) / (1.0 - pe) * 1e12).round() / 1e12;
    let q = 1.0 - k;
    let iguales: f64 = (0..m).map(|i| p(i, i) * (1.0 - (filas[i] + columnas[i]) * q).powi(2)).sum();
    let distintas: f64 = (0..m).flat_map(|i| (0..m).map(move |j| (i, j))).filter(|(i, j)| i != j).map(|(i, j)| p(i, j) * (columnas[i] + filas[j]).powi(2)).sum::<f64>() * q * q;
    let ee = ((iguales + distintas - (k - pe * q).powi(2)).max(0.0) / n).sqrt() / (1.0 - pe);
    Some((k, (k - 1.959964 * ee).max(-1.0), (k + 1.959964 * ee).min(1.0)))
}

/// La de incluir o excluir. La tabla es [los dos incluyen, solo la primera, solo la segunda, ninguna].
pub fn kappa(t: [f64; 4]) -> Option<(f64, f64, f64)> {
    kappa_de(&[vec![t[0], t[1]], vec![t[2], t[3]]])
}

/// Cómo se lee, con lo que orienta Cochrane (por debajo de 0,40, pobre; de 0,60 en adelante, bueno). Cuando casi todo es de un solo
/// tipo, la kappa sale baja aunque se coincida en casi todo (Feinstein y Cicchetti, 1990): se dice, en vez de llamarlo pobre.
pub(crate) fn lectura(t: [f64; 4]) -> &'static str {
    let n: f64 = t.iter().sum();
    let raro = (2.0 * t[0] + t[1] + t[2]).min(2.0 * t[3] + t[1] + t[2]) / (2.0 * n);
    match kappa(t).map(|k| k.0) {
        _ if n < 20.0 => "pocos",
        None => "sin_variacion",
        Some(k) if k < 0.6 && (t[0] + t[3]) / n >= 0.85 && raro <= 0.15 => "desigual",
        Some(k) if k < 0.4 => "pobre",
        Some(k) if k < 0.6 => "regular",
        Some(k) if k < 0.75 => "bueno",
        _ => "excelente",
    }
}

/// El acuerdo entre las dos personas en lo que las dos decidieron, y los desacuerdos con lo que dijo cada una.
pub fn acuerdo(con: &Connection, rev: i64, revisor: &str, fase: &str) -> Res<Value> {
    fase_valida(fase)?;
    let revisor = nombre_valido(revisor)?;
    let (segunda, antes, mut pactado) = (de(con, rev, &revisor, fase)?, de(con, rev, PRIMERA, fase)?, pactadas(con, rev, fase)?);
    let mut tabla = [0.0f64; 4];
    let mut desacuerdos = vec![];
    let mut solo_una = 0;
    for r in revision::registros(con, rev, "todos")? {
        let ahora = if fase == "ta" { (r.decision_ta.clone(), r.razon_ta.clone()) } else { (r.decision_ft.clone(), r.razon_ft.clone()) };
        let a = antes.get(&r.id).cloned().unwrap_or_else(|| ahora.clone());
        let Some(b) = segunda.get(&r.id) else { continue };
        // aún no toca ver lo que decidió la otra persona
        if a.0 == crate::equipos::mirada::TAPADO {
            continue;
        }
        // lo que no se pudo leer no es una decisión que comparar
        if a.0.is_empty() || a.0 == "sin_acceso" {
            solo_una += 1;
            continue;
        }
        let (si_a, si_b) = (a.0 == "incluir", b.0 == "incluir");
        tabla[match (si_a, si_b) {
            (true, true) => 0,
            (true, false) => 1,
            (false, true) => 2,
            _ => 3,
        }] += 1.0;
        if si_a != si_b {
            // sin acordar nada, la primera persona cambió la suya después de ver el desacuerdo: lo decidió una sola
            let cambio = || (ahora.0 != a.0 && ["incluir", "excluir"].contains(&ahora.0.as_str())).then(|| Resuelto { decision: ahora.0.clone(), razon: ahora.1.clone(), como: "una".into(), quien: r.quien.clone() });
            let fin = pactado.remove(&r.id).or_else(cambio);
            desacuerdos.push(json!({"id": r.id, "titulo": r.titulo, "autores": r.autores, "anio": r.anio, "doi": r.doi, "resumen": r.resumen, "primera": a.0, "razon_primera": a.1,
                "segunda": b.0, "razon_segunda": b.1,
                "pactado": fin.as_ref().map(|x| &x.decision), "razon_pactado": fin.as_ref().map(|x| &x.razon), "como": fin.as_ref().map(|x| &x.como), "quien": fin.as_ref().map(|x| &x.quien)}));
        }
    }
    let ambas: f64 = tabla.iter().sum();
    let sin_resolver = desacuerdos.iter().filter(|d| d["pactado"].is_null()).count();
    desacuerdos.sort_by_key(|d| !d["pactado"].is_null());
    // para la frase del método: cuántos resolvió cada quien; vacío, no consta
    let como = |c: &str| desacuerdos.iter().filter(|d| d["como"] == c).count();
    let resueltos = json!({"consenso": como("consenso"), "tercera": como("tercera"), "una": como("una"), "no_consta": como("")});
    let k = kappa(tabla);
    // con acuerdo perfecto, o si una persona dio siempre la misma respuesta, el error típico sale 0: no es un intervalo
    let ic = k.filter(|k| k.2 - k.1 > 1e-9);
    // lo menos frecuente, incluir o excluir: cuántos registros lo recibieron de alguien y en cuántos coinciden
    let escaso = if tabla[0] <= tabla[3] { ("incluir", tabla[0]) } else { ("excluir", tabla[3]) };
    Ok(json!({"revisor": revisor, "fase": fase, "ambas": ambas, "iguales": tabla[0] + tabla[3], "tabla": tabla, "kappa": k.map(|x| x.0), "li": ic.map(|x| x.1), "ls": ic.map(|x| x.2),
        "lectura": lectura(tabla), "pabak": 2.0 * (tabla[0] + tabla[3]) / ambas.max(1.0) - 1.0, "escaso": {"cual": escaso.0, "ambas": escaso.1, "alguna": escaso.1 + tabla[1] + tabla[2]},
        "por_cribar": pendientes(con, rev, &revisor, fase)?.len(), "falta_la_primera": solo_una, "sin_resolver": sin_resolver, "resueltos": resueltos, "desacuerdos": desacuerdos}))
}

/// Sin decir quién lo resolvió.
pub fn pactar(con: &mut Connection, reg: i64, fase: &str, decision: &str, razon: &str) -> Res<()> {
    resolver(con, reg, fase, decision, razon, "", "")
}

/// Decisión final de un desacuerdo: pasa a ser la de la revisión. Vacía, se vuelve a lo que decidió la primera persona.
/// `como`: las dos personas por consenso, una tercera o una de las dos. `quien`: el nombre, si se sabe.
pub fn resolver(con: &mut Connection, reg: i64, fase: &str, decision: &str, razon: &str, como: &str, quien: &str) -> Res<()> {
    fase_valida(fase)?;
    como_valido(como, quien)?;
    let tx = con.transaction()?;
    let r = tx
        .query_row(&format!("SELECT decision_{fase}, razon_{fase} FROM registros WHERE id=?"), [reg], |r| Ok((r.get::<_, String>(0)?, r.get::<_, String>(1)?)))
        .optional()?
        .ok_or_else(|| no_existe("No existe ese registro."))?;
    let antes: Option<(String, String)> = tx.query_row("SELECT decision, razon FROM decisiones WHERE registro_id=? AND revisor=? AND fase=?", params![reg, PRIMERA, fase], |r| Ok((r.get(0)?, r.get(1)?))).optional()?;
    if decision.is_empty() {
        if let Some((d, z)) = antes {
            revision::decidir(&tx, reg, fase, &d, &z)?;
        }
        tx.execute("DELETE FROM decisiones WHERE registro_id=? AND fase=? AND revisor IN ('','=')", params![reg, fase])?;
    } else {
        if antes.is_none() {
            if r.0.is_empty() {
                return Err(malo("La primera persona aún no ha decidido ese registro."));
            }
            tx.execute("INSERT INTO decisiones(registro_id, revisor, fase, decision, razon, fecha) VALUES (?,?,?,?,?,?)", params![reg, PRIMERA, fase, r.0, r.1, ahora()])?;
        }
        revision::decidir(&tx, reg, fase, decision, razon)?;
        tx.execute(
            "INSERT OR REPLACE INTO decisiones(registro_id, revisor, fase, decision, razon, fecha, como, quien) VALUES (?,?,?,?,?,?,?,?)",
            params![reg, PACTADO, fase, decision, razon.trim(), ahora(), como, quien.trim()],
        )?;
    }
    tx.commit()?;
    Ok(())
}

/// Las decisiones que la segunda persona tomó en ASReview, Rayyan u otro RAGIS.
pub fn importar(con: &mut Connection, rev: i64, revisor: &str, nombre: &str, contenido: &str) -> Res<Value> {
    revision::obtener(con, rev)?;
    let quien = nombre_valido(revisor)?;
    let (parejas, sin_decision, sin_pareja) = cribado::emparejar(con, rev, nombre, contenido)?;
    let suyos: HashSet<i64> = con.prepare("SELECT id FROM registros WHERE revision_id=? AND decision_ta<>'' AND quien_ta=?")?.query_map(params![rev, quien], |r| r.get(0))?.collect::<Result<_, _>>()?;
    let tx = con.transaction()?;
    let (mut incluidos, mut excluidos, mut ya_comparados) = (0, 0, 0);
    // lo que ya decidió como primera persona no se compara consigo misma
    for (r, si, razon) in parejas.into_iter().filter(|p| !suyos.contains(&p.0.id)) {
        let decision = if si { "incluir" } else { "excluir" };
        if comparada(&tx, r.id, &quien, "ta", decision)? {
            ya_comparados += 1;
            continue;
        }
        decidir(&tx, r.id, &quien, "ta", decision, &razon)?;
        *(if si { &mut incluidos } else { &mut excluidos }) += 1;
    }
    tx.commit()?;
    Ok(json!({"incluidos": incluidos, "excluidos": excluidos, "ya_comparados": ya_comparados, "sin_decision": sin_decision, "sin_pareja": sin_pareja}))
}

/// Quita a la segunda persona. Lo ya pactado se queda: es la decisión de la revisión.
pub fn quitar(con: &Connection, rev: i64, revisor: &str) -> Res<usize> {
    let suyas = con.execute("DELETE FROM decisiones WHERE revisor=? AND registro_id IN (SELECT id FROM registros WHERE revision_id=?)", params![nombre_valido(revisor)?, rev])?;
    // lo que se fijó de la primera persona solo sirve para comparar: sin acuerdo ni nadie más que lo haya visto, sobra
    con.execute(
        "DELETE FROM decisiones WHERE revisor='' AND registro_id IN (SELECT id FROM registros WHERE revision_id=?1)
           AND NOT EXISTS(SELECT 1 FROM decisiones o WHERE o.registro_id=decisiones.registro_id AND o.fase=decisiones.fase AND (o.revisor='=' OR o.como=?2))",
        params![rev, VISTA],
    )?;
    Ok(suyas)
}

#[cfg(test)]
mod pruebas {
    use super::*;
    use crate::formatos::Referencia;

    #[test]
    fn kappa_conocida() {
        // ejemplo de manual: 20, 5, 10, 15 → po = 0,70, pe = 0,50, κ = 0,40; error típico √0,016128
        let (k, li, ls) = kappa([20.0, 5.0, 10.0, 15.0]).unwrap();
        assert!((k - 0.4).abs() < 1e-9 && (li - (0.4 - 1.959964 * 0.016128f64.sqrt())).abs() < 1e-9 && ls > k);
        // tres categorías, de manual (Fleiss, Cohen y Everitt, 1969): κ = 0,429
        let (k, li, ls) = kappa_de(&[vec![53.0, 5.0, 2.0], vec![11.0, 14.0, 5.0], vec![1.0, 6.0, 3.0]]).unwrap();
        assert!((k - 0.429).abs() < 5e-4 && li < k && ls > k, "{k}");
        assert_eq!(kappa([10.0, 0.0, 0.0, 0.0]), None);
        assert_eq!(kappa([0.0; 4]), None);
        assert!((kappa([5.0, 0.0, 0.0, 5.0]).unwrap().0 - 1.0).abs() < 1e-12);
    }

    #[test]
    fn como_se_lee() {
        // κ = 0,40 justa: (0,70 − 0,50) / 0,50. En coma flotante salía 0,3999999999999999
        assert_eq!(kappa([20.0, 5.0, 10.0, 15.0]).unwrap().0, 0.4);
        assert_eq!(lectura([20.0, 5.0, 10.0, 15.0]), "regular");
        assert_eq!(lectura([20.0, 10.0, 10.0, 15.0]), "pobre");
        // 95 de 100 iguales y κ = −0,024: po = 0,95 y pe = 0,9512. No es un acuerdo pobre
        assert!((kappa([0.0, 3.0, 2.0, 95.0]).unwrap().0 - (0.95 - 0.9512) / (1.0 - 0.9512)).abs() < 1e-9);
        for t in [[0.0, 3.0, 2.0, 95.0], [95.0, 2.0, 3.0, 0.0], [0.0, 5.0, 0.0, 95.0], [2.0, 3.0, 4.0, 91.0]] {
            assert_eq!(lectura(t), "desigual", "{t:?}");
        }
        assert_eq!((lectura([30.0, 0.0, 0.0, 70.0]), lectura([10.0, 2.0, 3.0, 85.0]), lectura([50.0, 0.0, 0.0, 0.0]), lectura([5.0, 0.0, 0.0, 5.0])), ("excelente", "excelente", "sin_variacion", "pocos"));
    }

    #[test]
    fn dos_personas_y_un_desacuerdo() {
        let mut con = crate::db::de_prueba("segundo");
        let rev = revision::guardar(&con, &revision::Revision { nombre: "R".into(), ..Default::default() }).unwrap().id;
        let refs: Vec<Referencia> = (1..=4).map(|i| Referencia { titulo: format!("Estudio número {i}"), anio: Some(2000 + i), ..Default::default() }).collect();
        revision::importar(&mut con, rev, &refs, "x").unwrap();
        let ids: Vec<i64> = revision::registros(&con, rev, "todos").unwrap().iter().map(|r| r.id).collect();
        for (i, d) in ["incluir", "excluir", "excluir"].iter().enumerate() {
            revision::decidir(&con, ids[i], "ta", d, "").unwrap();
        }
        // la segunda persona no ve lo decidido
        assert!(pendientes(&con, rev, "Ana", "ta").unwrap().iter().all(|r| r.decision_ta.is_empty()));
        for (i, d) in ["incluir", "incluir", "excluir", "incluir"].iter().enumerate() {
            decidir(&con, ids[i], "Ana", "ta", d, "").unwrap();
        }
        assert!(decidir(&con, ids[0], "=", "ta", "incluir", "").is_err() && decidir(&con, ids[0], " ", "ta", "incluir", "").is_err());
        let a = acuerdo(&con, rev, "Ana", "ta").unwrap();
        assert_eq!((a["ambas"].as_f64(), a["iguales"].as_f64(), a["falta_la_primera"].as_i64(), a["sin_resolver"].as_i64()), (Some(3.0), Some(2.0), Some(1), Some(1)));
        assert_eq!(a["desacuerdos"][0]["id"], ids[1]);
        assert_eq!((&a["lectura"], &a["escaso"]), (&json!("pocos"), &json!({"cual": "incluir", "ambas": 1.0, "alguna": 2.0})));
        assert!((a["pabak"].as_f64().unwrap() - 1.0 / 3.0).abs() < 1e-12 && a["li"].is_number());
        let k = a["kappa"].as_f64().unwrap();
        // al pactar cambia la revisión, pero no el acuerdo medido
        pactar(&mut con, ids[1], "ta", "incluir", "").unwrap();
        let b = acuerdo(&con, rev, "Ana", "ta").unwrap();
        assert_eq!((b["kappa"].as_f64(), b["sin_resolver"].as_i64(), b["desacuerdos"][0]["pactado"].as_str(), b["desacuerdos"][0]["primera"].as_str()), (Some(k), Some(0), Some("incluir"), Some("excluir")));
        assert_eq!(revision::registros(&con, rev, "incluidos_ta").unwrap().len(), 2);
        // por otro lado no se cambia: solo donde se acordó
        assert!(exige_sin_acordar(&con, ids[1], "ta", "").is_err() && exige_sin_acordar(&con, ids[1], "ta", "excluir").is_err());
        assert!(exige_sin_acordar(&con, ids[1], "ta", "incluir").is_ok() && exige_sin_acordar(&con, ids[0], "ta", "excluir").is_ok());
        // y se puede deshacer
        pactar(&mut con, ids[1], "ta", "", "").unwrap();
        assert_eq!(revision::registros(&con, rev, "incluidos_ta").unwrap().len(), 1);
        assert_eq!(acuerdo(&con, rev, "Ana", "ta").unwrap()["sin_resolver"], 1);
        // coincidir en todo no da un intervalo de anchura cero
        revision::decidir(&con, ids[1], "ta", "incluir", "").unwrap();
        for i in ids.iter().take(3) {
            let suya = revision::registros(&con, rev, "todos").unwrap().into_iter().find(|r| r.id == *i).unwrap().decision_ta;
            decidir(&con, *i, "Luz", "ta", &suya, "").unwrap();
        }
        let l = acuerdo(&con, rev, "Luz", "ta").unwrap();
        assert_eq!((l["kappa"].as_f64(), l["li"].is_null(), l["ls"].is_null()), (Some(1.0), true, true));
        assert_eq!(quitar(&con, rev, "Luz").unwrap(), 3);
        revision::decidir(&con, ids[1], "ta", "excluir", "").unwrap();
        assert_eq!(revisores(&con, rev).unwrap(), vec![json!({"nombre": "Ana", "ta": 4, "ft": 0})]);
        // sus decisiones también pueden venir de un archivo
        let csv = "title,year,included\nEstudio número 1,2001,0\nEstudio número 2,2002,1\nOtro,1990,1\n";
        let r = importar(&mut con, rev, "Eva", "x.csv", csv).unwrap();
        assert_eq!((r["incluidos"].as_i64(), r["excluidos"].as_i64(), r["sin_pareja"][0].as_str()), (Some(1), Some(1), Some("Otro")));
        assert_eq!(quitar(&con, rev, "Eva").unwrap(), 2);
    }

    /// Cambiar una decisión después de ver los desacuerdos no sube la kappa: es una persona resolviéndolos sola.
    #[test]
    fn el_acuerdo_no_sube_despues_de_verlo() {
        let mut con = crate::db::de_prueba("segundo_visto");
        let rev = revision::guardar(&con, &revision::Revision { nombre: "R".into(), ..Default::default() }).unwrap().id;
        let refs: Vec<Referencia> = (1..=6).map(|i| Referencia { titulo: format!("Estudio número {i}"), anio: Some(2000 + i), ..Default::default() }).collect();
        revision::importar(&mut con, rev, &refs, "x").unwrap();
        let ids: Vec<i64> = revision::registros(&con, rev, "todos").unwrap().iter().map(|r| r.id).collect();
        for (i, (a, b)) in [("incluir", "incluir"), ("excluir", "incluir"), ("incluir", "excluir"), ("excluir", "excluir"), ("excluir", "incluir")].iter().enumerate() {
            revision::decidir(&con, ids[i], "ta", a, "").unwrap();
            decidir(&con, ids[i], "Ana", "ta", b, "").unwrap();
        }
        // antes de verlo, corregirse es corregirse
        decidir(&con, ids[4], "Ana", "ta", "excluir", "").unwrap();
        let ver = |con: &mut Connection| {
            fijar(con, rev, "Ana", "ta").unwrap();
            acuerdo(con, rev, "Ana", "ta").unwrap()
        };
        // tabla 1, 1, 1, 2: po = 3/5, pe = (2·2 + 3·3)/25, κ = (0,60 − 0,52)/0,48
        let k = |a: &Value| (a["kappa"].as_f64().unwrap() * 1e6).round() / 1e6;
        let a = ver(&mut con);
        assert_eq!((k(&a), a["sin_resolver"].as_i64(), &a["resueltos"]), (0.166667, Some(2), &json!({"consenso": 0, "tercera": 0, "una": 0, "no_consta": 0})));
        // la primera persona cambia la suya sin acordar nada
        revision::decidir(&con, ids[1], "ta", "incluir", "").unwrap();
        let a = ver(&mut con);
        assert_eq!((k(&a), a["sin_resolver"].as_i64(), a["desacuerdos"].as_array().unwrap().len(), a["resueltos"]["una"].as_i64()), (0.166667, Some(1), 2, Some(1)));
        assert_eq!((a["desacuerdos"][1]["primera"].as_str(), a["desacuerdos"][1]["pactado"].as_str()), (Some("excluir"), Some("incluir")));
        // la segunda tampoco, ni trayendo otra vez su archivo; lo que aún no se ha comparado, sí
        assert!(decidir(&con, ids[2], "Ana", "ta", "incluir", "").unwrap_err().1.contains("ya se comparó"));
        assert!(decidir(&con, ids[2], "Ana", "ta", "", "").is_err());
        let r = importar(&mut con, rev, "Ana", "x.csv", "title,year,included\nEstudio número 3,2003,1\nEstudio número 6,2006,1\n").unwrap();
        assert_eq!((r["ya_comparados"].as_i64(), r["incluidos"].as_i64()), (Some(1), Some(1)));
        decidir(&con, ids[5], "Ana", "ta", "excluir", "").unwrap();
        // cada desacuerdo dice cómo se resolvió, quién y por qué
        assert!(resolver(&mut con, ids[2], "ta", "excluir", "", "a suertes", "").is_err());
        resolver(&mut con, ids[2], "ta", "excluir", "no mide propósito", "tercera", " Eva ").unwrap();
        let a = ver(&mut con);
        let d = a["desacuerdos"].as_array().unwrap().iter().find(|d| d["id"] == ids[2]).unwrap();
        assert_eq!((k(&a), a["sin_resolver"].as_i64(), &a["resueltos"]), (0.166667, Some(0), &json!({"consenso": 0, "tercera": 1, "una": 1, "no_consta": 0})));
        assert_eq!((d["como"].as_str(), d["quien"].as_str(), d["razon_pactado"].as_str()), (Some("tercera"), Some("Eva"), Some("no mide propósito")));
        // deshacer devuelve cada decisión a como estaba, y sigue sin resolver
        pactar(&mut con, ids[1], "ta", "", "").unwrap();
        assert_eq!(revision::registros(&con, rev, "todos").unwrap().iter().find(|r| r.id == ids[1]).unwrap().decision_ta, "excluir");
        assert_eq!(ver(&mut con)["sin_resolver"], 1);
        // al quitarla, lo que se fijó para compararla no se queda; lo acordado, sí
        quitar(&con, rev, "Ana").unwrap();
        let quedan: Vec<(i64, String)> = con.prepare("SELECT registro_id, revisor FROM decisiones ORDER BY 1, 2").unwrap().query_map([], |r| Ok((r.get(0)?, r.get(1)?))).unwrap().map(Result::unwrap).collect();
        assert_eq!(quedan, [(ids[2], String::new()), (ids[2], "=".to_string())]);
    }
}
