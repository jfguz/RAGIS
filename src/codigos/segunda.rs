//! La misma entrevista codificada a ciegas por otra persona. El texto se parte en unidades (frases o intervenciones) que no cambian, y
//! en cada una se compara si cada persona puso cada código. Al comparar se guarda lo que puso cada una: lo que se cambie después,
//! ya vistos los desacuerdos, no mueve el acuerdo medido.
use super::sitio::{self, Texto, Tramo};
use crate::segundo::{kappa, lectura, nombre_valido};
use crate::util::{ahora, malo, no_existe, Res};
use rusqlite::{params, Connection, OptionalExtension, Row};
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};
use std::collections::{BTreeMap, BTreeSet, HashMap};

pub const TABLAS: &str = "
CREATE TABLE IF NOT EXISTS cod_segundas(            -- una entrevista codificada a ciegas por otra persona
    id INTEGER PRIMARY KEY AUTOINCREMENT, doc_id INTEGER NOT NULL REFERENCES documentos(id) ON DELETE CASCADE,
    persona TEXT NOT NULL, unidad TEXT NOT NULL,    -- frase | parrafo
    fuera TEXT NOT NULL DEFAULT '',                 -- quién pregunta: lo que dice no se codifica
    unidades TEXT NOT NULL,                         -- [[desde, hasta], …] en el texto de la entrevista
    creada INTEGER NOT NULL, terminada INTEGER, comparada INTEGER,
    primera TEXT NOT NULL DEFAULT '',               -- quién la codificó antes, si se sabe
    libro TEXT NOT NULL DEFAULT '[]',               -- los códigos que había al comparar
    apartada TEXT NOT NULL DEFAULT '');             -- por qué ya no cuenta para el acuerdo
CREATE INDEX IF NOT EXISTS cod_segundas_doc ON cod_segundas(doc_id);
CREATE TABLE IF NOT EXISTS cod_marcas(              -- quien: 1, la primera persona (al comparar); 2, la segunda
    segunda_id INTEGER NOT NULL REFERENCES cod_segundas(id) ON DELETE CASCADE, quien INTEGER NOT NULL,
    unidad INTEGER NOT NULL, codigo_id INTEGER NOT NULL, PRIMARY KEY(segunda_id, quien, unidad, codigo_id)) WITHOUT ROWID;
CREATE TABLE IF NOT EXISTS cod_acuerdos(            -- cómo se resolvió cada desacuerdo
    segunda_id INTEGER NOT NULL REFERENCES cod_segundas(id) ON DELETE CASCADE, unidad INTEGER NOT NULL, codigo_id INTEGER NOT NULL,
    decision TEXT NOT NULL, razon TEXT NOT NULL DEFAULT '', como TEXT NOT NULL DEFAULT '', quien TEXT NOT NULL DEFAULT '',
    hecho TEXT NOT NULL DEFAULT '{}', fecha INTEGER NOT NULL, PRIMARY KEY(segunda_id, unidad, codigo_id));
";

#[derive(Serialize, Deserialize, Clone)]
struct DelLibro {
    id: i64,
    ruta: String,
    padre: Option<i64>,
    /// Se creó cuando la segunda persona ya había terminado: no pudo ponerlo, y no se compara.
    tarde: bool,
}

pub struct Segunda {
    pub id: i64,
    pub doc: i64,
    pub titulo: String,
    pub persona: String,
    unidad: String,
    fuera: String,
    unidades: Vec<Tramo>,
    terminada: Option<i64>,
    pub comparada: Option<i64>,
    primera: String,
    libro: Vec<DelLibro>,
    apartada: String,
}

/// Las que alguien quitó antes de comparar no se enseñan: solo consta quién fue, que ya vio lo de la otra persona.
const QUEDAN: &str = "(s.comparada IS NOT NULL OR s.apartada='')";
const CAMPOS: &str = "SELECT s.id, s.doc_id, d.titulo, s.persona, s.unidad, s.fuera, s.unidades, s.terminada, s.comparada, s.primera, s.libro, s.apartada FROM cod_segundas s JOIN documentos d ON d.id=s.doc_id";

fn leer(r: &Row) -> rusqlite::Result<Segunda> {
    let j = |i: usize| r.get::<_, String>(i);
    Ok(Segunda { id: r.get(0)?, doc: r.get(1)?, titulo: j(2)?, persona: j(3)?, unidad: j(4)?, fuera: j(5)?, unidades: serde_json::from_str(&j(6)?).unwrap_or_default(), terminada: r.get(7)?, comparada: r.get(8)?, primera: j(9)?, libro: serde_json::from_str(&j(10)?).unwrap_or_default(), apartada: j(11)? })
}

pub fn obtener(con: &Connection, id: i64) -> Res<Segunda> {
    con.query_row(&format!("{CAMPOS} WHERE s.id=? AND {QUEDAN}"), [id], leer).optional()?.ok_or_else(|| no_existe("No existe esa segunda codificación."))
}

fn todas(con: &Connection) -> rusqlite::Result<Vec<Segunda>> {
    con.prepare(&format!("{CAMPOS} WHERE {QUEDAN} ORDER BY d.titulo COLLATE ES, s.id"))?.query_map([], leer)?.collect()
}

// ---------------------------------------------------------------- las unidades

/// Los renglones con algo escrito, sin los espacios de los bordes.
fn renglones(t: &[char]) -> Vec<Tramo> {
    let mut v = vec![];
    let mut a = 0;
    for i in 0..=t.len() {
        if i == t.len() || t[i] == '\n' {
            v.extend(recortar(t, (a, i)));
            a = i + 1;
        }
    }
    v
}

fn recortar(t: &[char], (mut a, mut b): Tramo) -> Option<Tramo> {
    while a < b && t[a].is_whitespace() {
        a += 1;
    }
    while a < b && t[b - 1].is_whitespace() {
        b -= 1;
    }
    t[a..b].iter().any(|c| c.is_alphanumeric()).then_some((a, b))
}

/// «Entrevistadora: …», «[Persona 2]: …»: quién habla en ese renglón.
fn voz(t: &[char], (a, b): Tramo) -> Option<String> {
    let i = t[a..b].iter().take(41).position(|c| *c == ':')?;
    (i > 0 && t.get(a + i + 1).is_none_or(|c| c.is_whitespace())).then(|| t[a..a + i].iter().collect())
}

/// Quién habla en la entrevista, y cuántas veces. Con menos de dos no es un turno, sino una frase con dos puntos.
pub fn voces(t: &[char]) -> Vec<(String, usize)> {
    let mut m: BTreeMap<String, usize> = BTreeMap::new();
    renglones(t).into_iter().filter_map(|r| voz(t, r)).for_each(|v| *m.entry(v).or_default() += 1);
    let mut v: Vec<_> = m.into_iter().filter(|x| x.1 > 1).collect();
    v.sort_by_key(|x| std::cmp::Reverse(x.1));
    v
}

fn frases(t: &[char], (a, b): Tramo) -> Vec<Tramo> {
    let mut v: Vec<Tramo> = vec![];
    let (mut desde, mut i) = (a, a);
    while i < b {
        let c = t[i];
        i += 1;
        if !matches!(c, '.' | '?' | '!' | '…') {
            continue;
        }
        while i < b && matches!(t[i], '.' | '?' | '!' | '…' | '»' | '”' | '"' | ')' | ']') {
            i += 1;
        }
        let sigue = t[i..b].iter().find(|c| !c.is_whitespace());
        // «A veces… no sé» es una frase; «Dr. Lamas», también
        let corta = i < b && t[i].is_whitespace() && !sigue.is_some_and(|c| c.is_lowercase()) && !(c == '.' && crate::texto::abreviatura(&t[desde..i].iter().collect::<String>()));
        if corta {
            v.extend(recortar(t, (desde, i)));
            desde = i;
        }
    }
    v.extend(recortar(t, (desde, b)));
    v
}

/// El texto en frases o en intervenciones, sin lo que dice `fuera` (quien pregunta).
pub fn unidades(t: &[char], unidad: &str, fuera: &str) -> Vec<Tramo> {
    let mut habla = None;
    let mut v = vec![];
    for r in renglones(t) {
        habla = voz(t, r).or(habla); // un renglón sin nombre sigue siendo de quien hablaba
        if fuera.is_empty() || habla.as_deref() != Some(fuera) {
            if unidad == "frase" { v.extend(frases(t, r)) } else { v.push(r) }
        }
    }
    v
}

/// ¿Lleva la unidad el código de ese recorte? Si el recorte coge al menos media unidad, o cae en ella al menos la mitad de él.
fn toca(r: Tramo, u: Tramo) -> bool {
    let c = r.1.min(u.1).saturating_sub(r.0.max(u.0));
    c > 0 && (2 * c >= u.1 - u.0 || 2 * c >= r.1 - r.0)
}

// ---------------------------------------------------------------- codificar

pub fn empezar(con: &Connection, doc: i64, persona: &str, unidad: &str, fuera: &str) -> Res<i64> {
    let persona = nombre_valido(persona)?;
    if !["frase", "parrafo"].contains(&unidad) {
        return Err(malo("La unidad es la frase o la intervención."));
    }
    if !con.query_row("SELECT propio FROM documentos WHERE id=?", [doc], |r| r.get::<_, bool>(0)).optional()?.unwrap_or(false) {
        return Err(malo("Elige una entrevista u otro dato tuyo."));
    }
    let abierta: Option<String> = con.query_row("SELECT persona FROM cod_segundas WHERE doc_id=? AND apartada=''", [doc], |r| r.get(0)).optional()?;
    if let Some(p) = abierta {
        return Err(malo(format!("Esa entrevista ya tiene una segunda codificación, de {p}.")));
    }
    let ya: bool = con.prepare("SELECT 1 FROM cod_segundas WHERE doc_id=?1 AND persona=?2 COLLATE NOCASE UNION SELECT 1 FROM recorte_codigos k JOIN recortes r ON r.id=k.recorte_id WHERE r.doc_id=?1 AND k.quien=?2 COLLATE NOCASE")?.exists(params![doc, persona])?;
    if ya {
        return Err(malo("Esa persona ya codificó esta entrevista: la segunda codificación tiene que ser de otra, que no la haya visto codificada."));
    }
    if con.query_row("SELECT count(*) FROM codigos", [], |r| r.get::<_, i64>(0))? == 0 {
        return Err(malo("Las dos personas usan los mismos códigos, y aún no hay ninguno."));
    }
    let v = unidades(&Texto::de(con, doc)?.letras, unidad, fuera);
    if v.is_empty() {
        return Err(malo("No queda nada que codificar en esa entrevista."));
    }
    con.execute("INSERT INTO cod_segundas(doc_id, persona, unidad, fuera, unidades, creada) VALUES (?,?,?,?,?,?)", params![doc, persona, unidad, fuera, json!(v).to_string(), ahora()])?;
    Ok(con.last_insert_rowid())
}

/// ¿Está `persona` codificando a ciegas esa entrevista?
pub fn a_ciegas(con: &Connection, doc: i64, persona: &str) -> rusqlite::Result<bool> {
    con.prepare("SELECT 1 FROM cod_segundas WHERE doc_id=? AND persona=? AND comparada IS NULL AND apartada=''")?.exists(params![doc, persona])
}

fn marcas(con: &Connection, id: i64, quien: i64) -> rusqlite::Result<BTreeMap<usize, BTreeSet<i64>>> {
    let mut m: BTreeMap<usize, BTreeSet<i64>> = BTreeMap::new();
    for x in con.prepare_cached("SELECT unidad, codigo_id FROM cod_marcas WHERE segunda_id=? AND quien=?")?.query_map([id, quien], |r| Ok((r.get::<_, usize>(0)?, r.get(1)?)))? {
        let (u, c) = x?;
        m.entry(u).or_default().insert(c);
    }
    Ok(m)
}

/// Lo que ve quien codifica: el texto por unidades y lo que ha puesto en cada una. Nada de la primera persona.
pub fn suya(con: &Connection, s: &Segunda) -> Res<Value> {
    let (t, m) = (Texto::de(con, s.doc)?, marcas(con, s.id, 2)?);
    let v: Vec<Value> = s.unidades.iter().enumerate().map(|(i, u)| json!({"texto": t.trozo(*u), "codigos": m.get(&i).cloned().unwrap_or_default()})).collect();
    Ok(json!({"id": s.id, "doc": s.doc, "titulo": s.titulo, "persona": s.persona, "unidad": s.unidad, "terminada": s.terminada.is_some(), "unidades": v}))
}

pub fn marcar(con: &Connection, s: &Segunda, unidad: usize, codigos: &[i64]) -> Res<()> {
    if s.comparada.is_some() || s.terminada.is_some() {
        return Err(malo("Esa codificación está terminada."));
    }
    if unidad >= s.unidades.len() {
        return Err(no_existe("Esa parte de la entrevista no existe."));
    }
    con.execute("DELETE FROM cod_marcas WHERE segunda_id=? AND quien=2 AND unidad=?", params![s.id, unidad])?;
    for c in codigos.iter().collect::<BTreeSet<_>>() {
        if con.execute("INSERT INTO cod_marcas(segunda_id, quien, unidad, codigo_id) SELECT ?,2,?,id FROM codigos WHERE id=?", params![s.id, unidad, c])? == 0 {
            return Err(no_existe("No existe ese código."));
        }
    }
    Ok(())
}

/// Terminada, o abierta otra vez para seguir: mientras no se compare, corregirse es corregirse.
pub fn terminar(con: &Connection, s: &Segunda, si: bool) -> Res<()> {
    if s.comparada.is_some() {
        return Err(malo("Ya se comparó con la de la primera persona: a partir de ahí no se cambia."));
    }
    if si && marcas(con, s.id, 2)?.is_empty() {
        return Err(malo("Aún no hay ningún código puesto."));
    }
    con.execute("UPDATE cod_segundas SET terminada=? WHERE id=?", params![si.then(ahora), s.id])?;
    Ok(())
}

/// Guarda lo que puso cada persona y el libro de códigos, y desde aquí se ven los desacuerdos.
pub fn comparar(con: &mut Connection, s: &Segunda) -> Res<()> {
    let Some(fin) = s.terminada else { return Err(malo("La segunda persona aún no ha terminado.")) };
    if s.comparada.is_some() {
        return Err(malo("Ya se compararon."));
    }
    let tx = con.transaction()?;
    let sitios = sitio::de_documento(&tx, s.doc, &Texto::de(&tx, s.doc)?)?;
    let puestos: Vec<(i64, i64, String)> = tx.prepare("SELECT r.id, k.codigo_id, k.quien FROM recortes r JOIN recorte_codigos k ON k.recorte_id=r.id WHERE r.doc_id=? AND k.quien<>? COLLATE NOCASE")?.query_map(params![s.doc, s.persona], |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?)))?.collect::<Result<_, _>>()?;
    if puestos.is_empty() {
        return Err(malo("La primera persona aún no ha codificado esa entrevista."));
    }
    for (r, c, _) in &puestos {
        let Some(sitio) = sitios.get(r) else { continue };
        for (i, _) in s.unidades.iter().enumerate().filter(|(_, u)| toca(*sitio, **u)) {
            tx.execute("INSERT OR IGNORE INTO cod_marcas(segunda_id, quien, unidad, codigo_id) VALUES (?,1,?,?)", params![s.id, i, c])?;
        }
    }
    let todos = super::codigos(&tx)?;
    let rutas = super::rutas(&todos);
    let creados: HashMap<i64, i64> = tx.prepare("SELECT id, creado FROM codigos")?.query_map([], |r| Ok((r.get(0)?, r.get(1)?)))?.collect::<Result<_, _>>()?;
    let libro: Vec<DelLibro> = todos.iter().map(|c| DelLibro { id: c.id, ruta: rutas[&c.id].clone(), padre: c.padre_id, tarde: creados[&c.id] > fin }).collect();
    let primera: BTreeSet<&str> = puestos.iter().map(|p| p.2.as_str()).filter(|n| !n.is_empty()).collect();
    tx.execute("UPDATE cod_segundas SET comparada=?, primera=?, libro=? WHERE id=?", params![ahora(), primera.into_iter().collect::<Vec<_>>().join(", "), json!(libro).to_string(), s.id])?;
    tx.commit()?;
    Ok(())
}

/// Comparada no se borra: se aparta, diciendo por qué, y se cuenta en el método. Con la razón vacía, vuelve a contar.
pub fn apartar(con: &Connection, s: &Segunda, razon: &str) -> Res<()> {
    if s.comparada.is_none() {
        return Err(malo("Aún no se ha comparado: se puede quitar."));
    }
    if razon.trim().is_empty() && con.prepare("SELECT 1 FROM cod_segundas WHERE doc_id=? AND id<>? AND apartada=''")?.exists([s.doc, s.id])? {
        return Err(malo("Esa entrevista ya tiene otra segunda codificación."));
    }
    con.execute("UPDATE cod_segundas SET apartada=? WHERE id=?", params![razon.trim().chars().take(500).collect::<String>(), s.id])?;
    Ok(())
}

/// Al quitarla, quien codificaba a ciegas ve lo de la primera persona. `cuentas`: en un servidor queda apuntado que ya empezó una, y no puede
/// mirar y volver a codificarla «a ciegas».
pub fn quitar(con: &Connection, s: &Segunda, cuentas: bool) -> Res<()> {
    if s.comparada.is_some() {
        return Err(malo("Ya se comparó: el acuerdo que salió no se borra. Puedes apartarla diciendo por qué, y se dirá en el método."));
    }
    if cuentas {
        con.execute("DELETE FROM cod_marcas WHERE segunda_id=?", [s.id])?;
        con.execute("UPDATE cod_segundas SET apartada='Quitada antes de comparar' WHERE id=?", [s.id])?;
    } else {
        con.execute("DELETE FROM cod_segundas WHERE id=?", [s.id])?;
    }
    Ok(())
}

// ---------------------------------------------------------------- el acuerdo

/// Un código y los que cuelgan de él, en el libro que se guardó.
fn rama(libro: &[DelLibro], id: i64) -> BTreeSet<i64> {
    let mut v = BTreeSet::from([id]);
    while let Some(c) = libro.iter().find(|c| !v.contains(&c.id) && c.padre.is_some_and(|p| v.contains(&p))) {
        v.insert(c.id);
    }
    v
}

/// Por código, en todas las entrevistas comparadas con la misma unidad: [las dos, solo la primera, solo la segunda, ninguna].
fn medir(con: &Connection, v: &[&Segunda]) -> Res<Value> {
    let mut m: BTreeMap<i64, (String, [f64; 4])> = BTreeMap::new();
    for s in v {
        let (una, otra) = (marcas(con, s.id, 1)?, marcas(con, s.id, 2)?);
        for c in s.libro.iter().filter(|c| !c.tarde) {
            let rama = rama(&s.libro, c.id);
            let lleva = |m: &BTreeMap<usize, BTreeSet<i64>>, i: usize| m.get(&i).is_some_and(|x| !x.is_disjoint(&rama));
            let x = m.entry(c.id).or_insert_with(|| (c.ruta.clone(), [0.0; 4]));
            for i in 0..s.unidades.len() {
                x.1[match (lleva(&una, i), lleva(&otra, i)) { (true, true) => 0, (true, false) => 1, (false, true) => 2, _ => 3 }] += 1.0;
            }
        }
    }
    let mut codigos: Vec<Value> = vec![];
    let mut ks: Vec<f64> = vec![];
    m.retain(|_, x| x.1[0] + x.1[1] + x.1[2] > 0.0); // el que no puso nadie no dice nada del acuerdo
    let mut orden: Vec<_> = m.into_iter().collect();
    orden.sort_by_key(|x| x.1 .0.to_lowercase());
    for (id, (ruta, t)) in orden {
        let k = kappa(t);
        // con pocas unidades el intervalo no vale; coincidir en todo, o que una de las dos no lo pusiera nunca, lo dejaría sin anchura
        let ic = k.filter(|k| t.iter().sum::<f64>() >= 20.0 && t[1] + t[2] > 0.0 && k.2 - k.1 > 1e-9);
        ks.extend(k.map(|k| k.0));
        codigos.push(json!({"id": id, "nombre": ruta, "tabla": t, "kappa": k.map(|k| k.0), "li": ic.map(|k| k.1), "ls": ic.map(|k| k.2), "lectura": lectura(t)}));
    }
    ks.sort_by(f64::total_cmp);
    let mediana = (!ks.is_empty()).then(|| (ks[(ks.len() - 1) / 2] + ks[ks.len() / 2]) / 2.0);
    Ok(json!({"entrevistas": v.len(), "unidades": v.iter().map(|s| s.unidades.len()).sum::<usize>(), "codigos": codigos, "menor": ks.first(), "mayor": ks.last(), "mediana": mediana}))
}

/// Las segundas codificaciones y, de las comparadas que cuentan, el acuerdo por código (aparte si la unidad no es la misma).
pub fn resumen(con: &Connection) -> Res<Value> {
    let v = todas(con)?;
    let mut salen = vec![];
    for s in &v {
        let puestas: i64 = con.query_row("SELECT count(DISTINCT unidad) FROM cod_marcas WHERE segunda_id=? AND quien=2", [s.id], |r| r.get(0))?;
        let (distintos, resueltos) = if s.comparada.is_some() { (desacuerdos(con, s)?.len(), con.query_row("SELECT count(*) FROM cod_acuerdos WHERE segunda_id=?", [s.id], |r| r.get::<_, usize>(0))?) } else { (0, 0) };
        salen.push(json!({"id": s.id, "doc": s.doc, "titulo": s.titulo, "persona": s.persona, "primera": s.primera, "unidad": s.unidad, "fuera": s.fuera, "unidades": s.unidades.len(), "puestas": puestas,
            "estado": if s.comparada.is_some() { "comparada" } else if s.terminada.is_some() { "terminada" } else { "abierta" }, "apartada": s.apartada, "desacuerdos": distintos, "resueltos": resueltos}));
    }
    let mut medidas = serde_json::Map::new();
    for u in ["frase", "parrafo"] {
        let suyas: Vec<&Segunda> = v.iter().filter(|s| s.unidad == u && s.comparada.is_some() && s.apartada.is_empty()).collect();
        if !suyas.is_empty() {
            medidas.insert(u.into(), medir(con, &suyas)?);
        }
    }
    let modos: BTreeMap<String, i64> = con.prepare("SELECT a.como, count(*) FROM cod_acuerdos a JOIN cod_segundas s ON s.id=a.segunda_id WHERE s.apartada='' GROUP BY 1")?.query_map([], |r| Ok((r.get(0)?, r.get(1)?)))?.collect::<Result<_, _>>()?;
    let entrevistas: Vec<Value> = con
        .prepare("SELECT d.id, d.titulo, EXISTS(SELECT 1 FROM recortes r JOIN recorte_codigos k ON k.recorte_id=r.id WHERE r.doc_id=d.id) FROM documentos d WHERE d.propio=1 ORDER BY d.titulo COLLATE ES")?
        .query_map([], |r| Ok(json!({"id": r.get::<_, i64>(0)?, "titulo": r.get::<_, String>(1)?, "codificada": r.get::<_, bool>(2)?})))?
        .collect::<Result<_, _>>()?;
    Ok(json!({"segundas": salen, "medidas": medidas, "resueltos": modos, "entrevistas": entrevistas}))
}

/// (unidad, código, quién lo puso: 1 o 2). Solo códigos que las dos personas pudieron poner.
fn desacuerdos(con: &Connection, s: &Segunda) -> Res<Vec<(usize, i64, i64)>> {
    let (una, otra) = (marcas(con, s.id, 1)?, marcas(con, s.id, 2)?);
    let tarde: BTreeSet<i64> = s.libro.iter().filter(|c| c.tarde).map(|c| c.id).collect();
    let nada = BTreeSet::new();
    Ok((0..s.unidades.len())
        .flat_map(|i| {
            let (a, b) = (una.get(&i).unwrap_or(&nada), otra.get(&i).unwrap_or(&nada));
            a.symmetric_difference(b).filter(|c| !tarde.contains(c)).map(|c| (i, *c, if a.contains(c) { 1 } else { 2 })).collect::<Vec<_>>()
        })
        .collect())
}

/// Lo que puso cada persona donde no coinciden, y cómo se resolvió.
pub fn comparada(con: &Connection, s: &Segunda) -> Res<Value> {
    let (t, una, otra) = (Texto::de(con, s.doc)?, marcas(con, s.id, 1)?, marcas(con, s.id, 2)?);
    type Hecho = (String, String, String, String, String);
    let hechos: HashMap<(usize, i64), Hecho> =
        con.prepare("SELECT unidad, codigo_id, decision, razon, como, quien, hecho FROM cod_acuerdos WHERE segunda_id=?")?.query_map([s.id], |r| Ok(((r.get(0)?, r.get(1)?), (r.get(2)?, r.get(3)?, r.get(4)?, r.get(5)?, r.get(6)?))))?.collect::<Result<_, _>>()?;
    let mut v: Vec<Value> = vec![];
    for (i, c, de) in desacuerdos(con, s)? {
        if v.last().is_none_or(|u| u["unidad"] != i) {
            v.push(json!({"unidad": i, "texto": t.trozo(s.unidades[i]), "primera": una.get(&i), "segunda": otra.get(&i), "casos": []}));
        }
        let h = hechos.get(&(i, c)).cloned().unwrap_or_default();
        let caso = json!({"codigo": c, "de": de, "decision": h.0, "razon": h.1, "como": h.2, "quien": h.3, "a_mano": h.4.contains("\"a_mano\":true")});
        if let Some(x) = v.last_mut().and_then(|u| u["casos"].as_array_mut()) {
            x.push(caso);
        }
    }
    let nombres: BTreeMap<i64, &str> = s.libro.iter().map(|c| (c.id, c.ruta.as_str())).collect();
    let tarde: Vec<&str> = s.libro.iter().filter(|c| c.tarde && una.values().any(|x| x.contains(&c.id))).map(|c| c.ruta.as_str()).collect();
    Ok(json!({"id": s.id, "doc": s.doc, "titulo": s.titulo, "persona": s.persona, "primera": s.primera, "unidad": s.unidad, "apartada": s.apartada, "nombres": nombres, "tarde": tarde, "medida": medir(con, &[s])?, "desacuerdos": v}))
}

#[derive(Deserialize, Default)]
#[serde(default)]
pub struct Decide {
    pub unidad: usize,
    pub codigo: i64,
    /// si: la unidad lleva el código; no: no lo lleva; vacía, se deshace.
    pub decision: String,
    pub razon: String,
    pub como: String,
    pub quien: String,
}

/// Decide un desacuerdo, y lo deja hecho en los recortes. Lo que puso cada persona no se toca.
pub fn resolver(con: &mut Connection, s: &Segunda, d: &Decide) -> Res<()> {
    let caso = desacuerdos(con, s)?.into_iter().find(|x| s.comparada.is_some() && x.0 == d.unidad && x.1 == d.codigo).ok_or_else(|| no_existe("Ahí no hay ningún desacuerdo."))?;
    if !["si", "no", ""].contains(&d.decision.as_str()) || (!d.decision.is_empty() && !["consenso", "tercera", "una"].contains(&d.como.as_str())) || d.quien.chars().count() > 80 {
        return Err(malo("Di quién resuelve el desacuerdo: las dos personas, una tercera o una de las dos (el nombre, de 80 caracteres como mucho)."));
    }
    let tx = con.transaction()?;
    let u = s.unidades[d.unidad];
    let clave = params![s.id, d.unidad, d.codigo];
    let antes: Option<String> = tx.query_row("SELECT hecho FROM cod_acuerdos WHERE segunda_id=? AND unidad=? AND codigo_id=?", clave, |r| r.get(0)).optional()?;
    // lo que se hizo la vez anterior se deshace primero
    if let Some(h) = antes.and_then(|h| serde_json::from_str::<Value>(&h).ok()) {
        if let Some(r) = h["puesto"].as_i64() {
            tx.execute("DELETE FROM recorte_codigos WHERE recorte_id=? AND codigo_id=?", [r, d.codigo])?;
            if h["creado"] == true {
                tx.execute("DELETE FROM recortes WHERE id=?1 AND nota='' AND NOT EXISTS(SELECT 1 FROM recorte_codigos WHERE recorte_id=?1)", [r])?;
            }
        }
        for (r, quien) in h["quitado"].as_array().into_iter().flatten().filter_map(|x| Some((x.as_i64().or_else(|| x[0].as_i64())?, x[1].as_str().unwrap_or("")))) {
            tx.execute("INSERT OR IGNORE INTO recorte_codigos(recorte_id, codigo_id, quien) SELECT r.id, c.id, ? FROM recortes r, codigos c WHERE r.id=? AND c.id=?", params![quien, r, d.codigo])?;
        }
        tx.execute("DELETE FROM cod_acuerdos WHERE segunda_id=? AND unidad=? AND codigo_id=?", clave)?;
    }
    if !d.decision.is_empty() {
        let texto = Texto::de(&tx, s.doc)?;
        let sitios = sitio::de_documento(&tx, s.doc, &texto)?;
        let vive = tx.prepare("SELECT 1 FROM codigos WHERE id=?")?.exists([d.codigo])?;
        let mut hecho = json!({});
        if d.decision == "si" && caso.2 == 2 && vive {
            let mismo = sitios.iter().filter(|x| *x.1 == u).map(|x| *x.0).min();
            let r = match mismo {
                Some(r) => r,
                None => {
                    tx.execute("INSERT INTO recortes(doc_id, texto, creado, desde, hasta) VALUES (?,?,?,?,?)", params![s.doc, texto.trozo(u), ahora(), u.0, u.1])?;
                    tx.last_insert_rowid()
                }
            };
            if tx.execute("INSERT OR IGNORE INTO recorte_codigos(recorte_id, codigo_id, quien) VALUES (?,?,?)", params![r, d.codigo, s.persona])? > 0 {
                hecho = json!({"puesto": r, "creado": mismo.is_none()});
            }
        } else if d.decision == "no" && caso.2 == 1 {
            // si el recorte coge más de una unidad, quitarle el código cambiaría las otras: eso lo hace la persona
            let con_el: BTreeSet<i64> = tx.prepare("SELECT r.id FROM recortes r JOIN recorte_codigos k ON k.recorte_id=r.id WHERE r.doc_id=? AND k.codigo_id=?")?.query_map([s.doc, d.codigo], |r| r.get(0))?.collect::<Result<_, _>>()?;
            let (solos, largos): (Vec<i64>, Vec<i64>) = con_el.into_iter().filter(|r| sitios.get(r).is_some_and(|x| toca(*x, u))).partition(|r| s.unidades.iter().filter(|u| toca(sitios[r], **u)).count() == 1);
            // con quién lo puso, por si se deshace
            let quitado = solos.iter().map(|r| Ok(json!([r, tx.query_row("DELETE FROM recorte_codigos WHERE recorte_id=? AND codigo_id=? RETURNING quien", [*r, d.codigo], |x| x.get::<_, String>(0))?]))).collect::<Res<Vec<_>>>()?;
            hecho = json!({"quitado": quitado, "a_mano": !largos.is_empty()});
        }
        let razon: String = d.razon.trim().chars().take(1000).collect();
        tx.execute("INSERT INTO cod_acuerdos(segunda_id, unidad, codigo_id, decision, razon, como, quien, hecho, fecha) VALUES (?,?,?,?,?,?,?,?,?)", params![s.id, d.unidad, d.codigo, d.decision, razon, d.como, d.quien.trim(), hecho.to_string(), ahora()])?;
    }
    tx.commit()?;
    Ok(())
}

/// Al unir o borrar un código, lo que la segunda persona ha puesto y aún no se ha comparado va con él.
pub fn al_cambiar(con: &Connection, de: i64, a: Option<i64>) -> rusqlite::Result<()> {
    const ABIERTAS: &str = "segunda_id IN (SELECT id FROM cod_segundas WHERE comparada IS NULL AND apartada='')";
    if let Some(a) = a {
        con.execute(&format!("UPDATE OR IGNORE cod_marcas SET codigo_id=? WHERE codigo_id=? AND {ABIERTAS}"), [a, de])?;
    }
    con.execute(&format!("DELETE FROM cod_marcas WHERE codigo_id=? AND {ABIERTAS}"), [de])?;
    Ok(())
}

#[cfg(test)]
#[path = "segunda_pruebas.rs"]
mod pruebas;
