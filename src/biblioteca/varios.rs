//! Cambiar varias fichas a la vez: primero se ve qué cambia en cada una, y después se puede deshacer aunque haya pasado tiempo.
//! De cada ficha se guarda lo que decía y lo que se le puso, solo en los campos que cambiaron.
use super::{normalizar_etiquetas, CLASES, LECTURAS};
use crate::formatos::{dice_en_prensa, Libro};
use crate::util::{ahora, malo, no_existe, sha256, Fallo, Res};
use rusqlite::{params, Connection, OptionalExtension};
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};
use std::collections::{BTreeMap, BTreeSet};

/// Cuántos cambios se recuerdan. Los más viejos se olvidan: ya no se pueden deshacer.
const RECORDADOS: i64 = 100;
const EN_PRENSA: &str = "en prensa";

pub fn preparar(con: &Connection) -> rusqlite::Result<()> {
    con.execute_batch(
        "CREATE TABLE IF NOT EXISTS cambios_varios(          -- un cambio hecho a varias fichas a la vez
            id INTEGER PRIMARY KEY AUTOINCREMENT, fecha INTEGER NOT NULL, persona TEXT NOT NULL DEFAULT '',
            que TEXT NOT NULL,                              -- JSON: lo que se pidió
            fichas INTEGER NOT NULL, deshecho INTEGER);
        CREATE TABLE IF NOT EXISTS cambios_fichas(          -- lo que falta por devolver en cada ficha
            cambio_id INTEGER NOT NULL REFERENCES cambios_varios(id) ON DELETE CASCADE,
            doc_id INTEGER NOT NULL REFERENCES documentos(id) ON DELETE CASCADE,
            antes TEXT NOT NULL, despues TEXT NOT NULL,     -- JSON: {campo: valor}
            modificado_antes INTEGER NOT NULL, modificado INTEGER NOT NULL, PRIMARY KEY(cambio_id, doc_id)) WITHOUT ROWID;
        CREATE INDEX IF NOT EXISTS i_cambios_fichas ON cambios_fichas(doc_id);",
    )
}

/// Lo que se pide. Lo que no viene se queda como está; una cadena vacía lo borra.
#[derive(Deserialize, Serialize, Default, Clone, Debug)]
#[serde(default, deny_unknown_fields)]
pub struct Cambio {
    /// Etiquetas que se añaden y que se quitan, separadas por comas.
    #[serde(skip_serializing_if = "String::is_empty")]
    pub poner: String,
    #[serde(skip_serializing_if = "String::is_empty")]
    pub quitar: String,
    /// Con cifras, o «en prensa».
    #[serde(skip_serializing_if = "Option::is_none")]
    pub anio: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub revista: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub clase: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub lectura: Option<String>,
}

/// Campo de la ficha y lo que dice: «etiquetas», «anio», «revista», «clase» y «lectura».
type Valores = BTreeMap<String, String>;

/// Qué campos se escribieron en cada ficha.
pub type Tocadas = Vec<(i64, Vec<String>)>;

struct Ficha {
    id: i64,
    titulo: String,
    autores: String,
    modificado: i64,
    valores: Valores,
}

#[derive(Serialize)]
pub struct Cambia {
    pub id: i64,
    pub titulo: String,
    pub autores: String,
    pub clase: String,
    pub antes: Valores,
    pub despues: Valores,
    #[serde(skip)]
    modificado: i64,
}

#[derive(Serialize)]
pub struct Vista {
    pub cambian: Vec<Cambia>,
    /// Las que ya estaban así.
    pub iguales: usize,
    /// Lo que se vio: si algo cambia antes de aplicarlo, no se aplica.
    pub huella: String,
}

/// Las fichas de `ids` que siguen en la biblioteca. Las entrevistas no son bibliografía: no entran.
fn leer(con: &Connection, ids: &[i64]) -> rusqlite::Result<Vec<Ficha>> {
    con.prepare_cached("SELECT id, titulo, autores, modificado, etiquetas, anio, libro, revista, clase, lectura FROM documentos WHERE propio=0 AND id IN (SELECT value FROM json_each(?)) ORDER BY id")?
        .query_map([json!(ids).to_string()], |r| {
            let prensa = Libro::de_texto(&r.get::<_, String>(6)?).en_prensa;
            let anio = [r.get::<_, Option<i64>>(5)?.map(|a| a.to_string()), prensa.then(|| EN_PRENSA.to_string())];
            let v = [("etiquetas", r.get(4)?), ("anio", anio.into_iter().flatten().collect::<Vec<_>>().join(" ")), ("revista", r.get(7)?), ("clase", r.get(8)?), ("lectura", r.get(9)?)];
            Ok(Ficha { id: r.get(0)?, titulo: r.get(1)?, autores: r.get(2)?, modificado: r.get(3)?, valores: v.into_iter().map(|(k, x)| (k.to_string(), x)).collect() })
        })?
        .collect()
}

fn partes(s: &str) -> BTreeSet<String> {
    normalizar_etiquetas(s).split(", ").filter(|x| !x.is_empty()).map(String::from).collect()
}

fn juntas(v: BTreeSet<String>) -> String {
    v.into_iter().collect::<Vec<_>>().join(", ")
}

impl Cambio {
    fn revisar(mut self) -> Res<Self> {
        for x in [&mut self.anio, &mut self.revista].into_iter().flatten() {
            *x = x.split_whitespace().collect::<Vec<_>>().join(" ");
        }
        if let Some(a) = &mut self.anio {
            if dice_en_prensa(a) {
                *a = EN_PRENSA.into();
            } else if !a.is_empty() && !matches!(a.parse::<u16>(), Ok(1..=9999)) {
                return Err(malo("Escribe el año con cifras, o «en prensa» si aún no se ha publicado."));
            }
        }
        if self.clase.as_ref().is_some_and(|c| !CLASES.contains(&c.as_str())) {
            return Err(malo(format!("Tipo de obra no válido (usa: {}).", CLASES.join(", "))));
        }
        if self.lectura.as_ref().is_some_and(|l| !LECTURAS.contains(&l.as_str())) {
            return Err(malo("Estado de lectura no válido."));
        }
        if let Some(x) = partes(&self.poner).intersection(&partes(&self.quitar)).next() {
            return Err(malo(format!("La etiqueta «{x}» está en las que se añaden y en las que se quitan: déjala en un solo sitio.")));
        }
        if partes(&self.poner).is_empty() && partes(&self.quitar).is_empty() && self.anio.is_none() && self.revista.is_none() && self.clase.is_none() && self.lectura.is_none() {
            return Err(malo("Elige qué quieres cambiar."));
        }
        Ok(self)
    }

    fn en(&self, v: &Valores) -> Valores {
        let mut n = v.clone();
        let (poner, quitar) = (partes(&self.poner), partes(&self.quitar));
        let hay = partes(&v["etiquetas"]);
        let quedan: BTreeSet<String> = hay.union(&poner).filter(|x| !quitar.contains(*x)).cloned().collect();
        if quedan != hay {
            n.insert("etiquetas".into(), juntas(quedan)); // si solo cambiaría el orden, no se toca
        }
        for (campo, x) in [("anio", &self.anio), ("revista", &self.revista), ("clase", &self.clase), ("lectura", &self.lectura)] {
            if let Some(x) = x {
                n.insert(campo.into(), x.clone());
            }
        }
        n
    }
}

/// Qué cambiaría en cada ficha, sin tocar nada.
pub fn vista(con: &Connection, ids: &[i64], cambio: Cambio) -> Res<Vista> {
    let cambio = cambio.revisar()?;
    let fichas = leer(con, ids)?;
    if fichas.is_empty() {
        return Err(malo("Ninguna de esas fichas está ya en la biblioteca."));
    }
    let total = fichas.len();
    let mut cambian = vec![];
    for f in fichas {
        let nuevos = cambio.en(&f.valores);
        let distintos: Vec<&String> = nuevos.iter().filter(|(k, x)| f.valores[*k] != **x).map(|(k, _)| k).collect();
        if !distintos.is_empty() {
            let solo = |v: &Valores| distintos.iter().map(|k| ((*k).clone(), v[*k].clone())).collect::<Valores>();
            cambian.push(Cambia { id: f.id, antes: solo(&f.valores), despues: solo(&nuevos), clase: nuevos["clase"].clone(), titulo: f.titulo, autores: f.autores, modificado: f.modificado });
        }
    }
    let huella = sha256(json!(cambian.iter().map(|c| (c.id, &c.antes, &c.despues)).collect::<Vec<_>>()).to_string().as_bytes());
    Ok(Vista { iguales: total - cambian.len(), cambian, huella })
}

/// Escribe en una ficha solo los campos de `v`.
fn escribir(con: &Connection, id: i64, v: &Valores, modificado: i64) -> rusqlite::Result<()> {
    for (campo, x) in v {
        match campo.as_str() {
            "anio" => {
                let anio: Option<i64> = x.split(' ').next().and_then(|a| a.parse().ok());
                let guardado: String = con.prepare_cached("SELECT libro FROM documentos WHERE id=?")?.query_row([id], |r| r.get(0))?;
                let mut libro = Libro::de_texto(&guardado);
                let prensa = x.ends_with(EN_PRENSA);
                let libro = if libro.en_prensa == prensa { guardado } else { libro.en_prensa = prensa; libro.a_texto() };
                con.prepare_cached("UPDATE documentos SET anio=?, libro=? WHERE id=?")?.execute(params![anio, libro, id])?;
            }
            "etiquetas" => { con.prepare_cached("UPDATE documentos SET etiquetas=? WHERE id=?")?.execute(params![x, id])?; }
            "revista" => { con.prepare_cached("UPDATE documentos SET revista=? WHERE id=?")?.execute(params![x, id])?; }
            "clase" => { con.prepare_cached("UPDATE documentos SET clase=? WHERE id=?")?.execute(params![x, id])?; }
            "lectura" => { con.prepare_cached("UPDATE documentos SET lectura=? WHERE id=?")?.execute(params![x, id])?; }
            _ => {}
        }
    }
    con.prepare_cached("UPDATE documentos SET modificado=? WHERE id=?")?.execute(params![modificado, id])?;
    Ok(())
}

/// Todas o ninguna. `huella`: la de la vista previa, si la hubo. Da el número con el que se deshace y las que cambiaron.
pub fn aplicar(con: &Connection, ids: &[i64], cambio: Cambio, huella: Option<&str>, persona: &str) -> Res<(Option<i64>, Tocadas)> {
    let tx = con.unchecked_transaction()?;
    let v = vista(&tx, ids, cambio.clone())?;
    if huella.is_some_and(|h| h != v.huella) {
        return Err(Fallo(axum::http::StatusCode::CONFLICT, "Alguna de esas fichas cambió después de la vista previa y no se ha tocado nada. Mírala otra vez.".into()));
    }
    if v.cambian.is_empty() {
        return Ok((None, vec![]));
    }
    let t = ahora();
    tx.execute("INSERT INTO cambios_varios(fecha, persona, que, fichas) VALUES (?,?,?,?)", params![t, persona, serde_json::to_string(&cambio.revisar()?).unwrap_or_default(), v.cambian.len() as i64])?;
    let lote = tx.last_insert_rowid();
    for c in &v.cambian {
        escribir(&tx, c.id, &c.despues, t)?;
        tx.prepare_cached("INSERT INTO cambios_fichas(cambio_id, doc_id, antes, despues, modificado_antes, modificado) VALUES (?,?,?,?,?,?)")?
            .execute(params![lote, c.id, json!(c.antes).to_string(), json!(c.despues).to_string(), c.modificado, t])?;
    }
    tx.execute("DELETE FROM cambios_varios WHERE id<=?", [lote - RECORDADOS])?;
    tx.commit()?;
    Ok((Some(lote), v.cambian.into_iter().map(|c| (c.id, c.despues.into_keys().collect())).collect()))
}

/// Devuelve cada ficha a como estaba. Lo que alguien cambió después no se pisa: se dice cuál es y, con `todas`, también vuelve.
/// Las etiquetas se devuelven de una en una: las que se añadieron después se quedan.
pub fn deshacer(con: &Connection, lote: i64, todas: bool) -> Res<(Value, Tocadas)> {
    let tx = con.unchecked_transaction()?;
    let fichas: i64 = tx.query_row("SELECT fichas FROM cambios_varios WHERE id=?", [lote], |r| r.get(0)).optional()?.ok_or_else(|| no_existe("Ese cambio ya no se puede deshacer: solo se recuerdan los últimos."))?;
    type Guardada = (i64, String, String, i64, i64);
    let guardadas: Vec<Guardada> = tx.prepare("SELECT doc_id, antes, despues, modificado_antes, modificado FROM cambios_fichas WHERE cambio_id=? ORDER BY doc_id")?.query_map([lote], |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?, r.get(3)?, r.get(4)?)))?.collect::<Result<_, _>>()?;
    if guardadas.is_empty() {
        return Err(malo("Ese cambio ya está deshecho."));
    }
    let primera = tx.query_row("SELECT deshecho IS NULL FROM cambios_varios WHERE id=?", [lote], |r| r.get::<_, bool>(0))?;
    let ids: Vec<i64> = guardadas.iter().map(|g| g.0).collect();
    let hoy: BTreeMap<i64, Ficha> = leer(&tx, &ids)?.into_iter().map(|f| (f.id, f)).collect();
    let (mut devueltas, mut quedan, mut tocadas) = (0, vec![], vec![]);
    for (id, antes, despues, modificado_antes, modificado) in guardadas {
        let Some(f) = hoy.get(&id) else { continue };
        let de = |t: &str| serde_json::from_str::<Valores>(t).unwrap_or_default();
        let (antes, despues) = (de(&antes), de(&despues));
        let (mut vuelve, mut sigue) = (Valores::new(), Valores::new());
        for (k, era) in &antes {
            let dice = &f.valores[k];
            if dice == &despues[k] || todas {
                vuelve.insert(k.clone(), era.clone());
            } else if k == "etiquetas" {
                let (a, b) = (partes(era), partes(&despues[k]));
                let quedarian = partes(dice).into_iter().filter(|x| a.contains(x) || !b.contains(x)).chain(a.difference(&b).cloned()).collect();
                vuelve.insert(k.clone(), juntas(quedarian));
            } else if dice != era {
                sigue.insert(k.clone(), era.clone());
            }
        }
        if !vuelve.is_empty() {
            // si nadie la tocó desde entonces, también vuelve la fecha del último cambio
            escribir(&tx, id, &vuelve, if f.modificado == modificado && sigue.is_empty() { modificado_antes } else { ahora() })?;
            tocadas.push((id, vuelve.into_keys().collect()));
        }
        if sigue.is_empty() {
            devueltas += 1;
            tx.prepare_cached("DELETE FROM cambios_fichas WHERE cambio_id=? AND doc_id=?")?.execute([lote, id])?;
        } else {
            tx.prepare_cached("UPDATE cambios_fichas SET antes=? WHERE cambio_id=? AND doc_id=?")?.execute(params![json!(sigue).to_string(), lote, id])?;
            quedan.push(json!({"id": id, "titulo": f.titulo, "clase": f.valores["clase"], "dice": sigue.keys().map(|k| (k, &f.valores[k])).collect::<BTreeMap<_, _>>(), "antes": sigue}));
        }
    }
    tx.execute("UPDATE cambios_varios SET deshecho=? WHERE id=?", params![ahora(), lote])?;
    tx.commit()?;
    let borradas = if primera { fichas - ids.len() as i64 } else { 0 };
    Ok((json!({"devueltas": devueltas, "quedan": quedan, "borradas": borradas}), tocadas))
}

/// Los últimos cambios, para poder deshacerlos otro día.
pub fn ultimos(con: &Connection) -> rusqlite::Result<Vec<Value>> {
    con.prepare("SELECT id, fecha, persona, que, fichas, deshecho, (SELECT count(*) FROM cambios_fichas f WHERE f.cambio_id=c.id) FROM cambios_varios c ORDER BY id DESC LIMIT 20")?
        .query_map([], |r| {
            let que = serde_json::from_str::<Value>(&r.get::<_, String>(3)?).unwrap_or(Value::Null);
            Ok(json!({"id": r.get::<_, i64>(0)?, "fecha": r.get::<_, i64>(1)?, "persona": r.get::<_, String>(2)?, "que": que, "fichas": r.get::<_, i64>(4)?, "deshecho": r.get::<_, Option<i64>>(5)?, "quedan": r.get::<_, i64>(6)?}))
        })?
        .collect()
}
