//! Zotero y RAGIS, puestos al día en los dos sentidos: se compara, la persona decide campo por campo y solo entonces se escribe.
//! Nada se borra en ningún lado, y lo que cambió después de comparar se salta.
use super::comparar::{a_zotero, de_ragis, de_zotero, iguales, nuevo, quien, Lado, Suyo, CAMPOS};
use super::nube::{Cambio, Cuenta, Nube, POR_TANDA};
use crate::biblioteca::{self, normalizar_etiquetas, Cambios, Documento, Filtro, Lote, Resultado};
use crate::estado::App;
use crate::formatos::Referencia;
use crate::tareas::Tarea;
use crate::util::{ahora, malo, Res};
use rusqlite::{params, Connection, OptionalExtension};
use serde::Deserialize;
use serde_json::{json, Value};
use std::collections::{HashMap, HashSet};

/// `zotero_union`: qué elemento es cada documento y qué decían los dos la última vez que coincidieron: así se sabe quién cambió.
/// `zotero_diferencias`: el resultado de la última comparación.
pub fn preparar(con: &Connection) -> rusqlite::Result<()> {
    con.execute_batch(
        "CREATE TABLE IF NOT EXISTS zotero_union(doc_id INTEGER PRIMARY KEY REFERENCES documentos(id) ON DELETE CASCADE, clave TEXT NOT NULL UNIQUE, lado TEXT NOT NULL);
         CREATE TABLE IF NOT EXISTS zotero_diferencias(id INTEGER PRIMARY KEY, clase TEXT NOT NULL, doc_id INTEGER REFERENCES documentos(id) ON DELETE CASCADE, clave TEXT NOT NULL DEFAULT '', datos TEXT NOT NULL);
         CREATE TABLE IF NOT EXISTS zotero_cuenta(id INTEGER PRIMARY KEY CHECK(id=1), usuario INTEGER NOT NULL, nombre TEXT NOT NULL, escribe INTEGER NOT NULL, hecha INTEGER NOT NULL, elementos INTEGER NOT NULL, iguales INTEGER NOT NULL);",
    )
}

/// Las que se enseñan de una vez.
const A_LA_VISTA: usize = 500;

pub fn ver(con: &Connection) -> Res<Value> {
    let cuenta = con
        .query_row("SELECT nombre, escribe, hecha, elementos, iguales FROM zotero_cuenta", [], |r| {
            Ok(json!({"nombre": r.get::<_, String>(0)?, "escribe": r.get::<_, bool>(1)?, "hecha": r.get::<_, i64>(2)?, "elementos": r.get::<_, i64>(3)?, "iguales": r.get::<_, i64>(4)?}))
        })
        .optional()?;
    let cuantas: HashMap<String, i64> = con.prepare("SELECT clase, count(*) FROM zotero_diferencias GROUP BY clase")?.query_map([], |r| Ok((r.get(0)?, r.get(1)?)))?.collect::<Result<_, _>>()?;
    let lista = con
        .prepare("SELECT id, clase, doc_id, clave, datos FROM (SELECT *, row_number() OVER (PARTITION BY clase ORDER BY id) n FROM zotero_diferencias) WHERE n<=? ORDER BY id")?
        .query_map([A_LA_VISTA], |r| {
            let mut v: Value = serde_json::from_str(&r.get::<_, String>(4)?).unwrap_or_default();
            (v["id"], v["clase"], v["doc_id"], v["clave"]) = (json!(r.get::<_, i64>(0)?), json!(r.get::<_, String>(1)?), json!(r.get::<_, Option<i64>>(2)?), json!(r.get::<_, String>(3)?));
            v.as_object_mut().map(|o| o.remove("referencia"));
            Ok(v)
        })?
        .collect::<Result<Vec<_>, _>>()?;
    Ok(json!({"cuenta": cuenta, "cuantas": cuantas, "diferencias": lista}))
}

fn unir(con: &Connection, doc: i64, clave: &str, lado: &Lado) -> Res<()> {
    con.execute("DELETE FROM zotero_union WHERE clave=? AND doc_id<>?", params![clave, doc])?;
    con.execute("INSERT INTO zotero_union(doc_id, clave, lado) VALUES (?1,?2,?3) ON CONFLICT(doc_id) DO UPDATE SET clave=?2, lado=?3", params![doc, clave, json!(lado).to_string()])?;
    Ok(())
}

/// Compara lo que trajo Zotero con la biblioteca. Aquí no se toca ningún documento: solo se apunta la comparación.
pub fn comparar(con: &mut Connection, cuenta: &Cuenta, suyos: &[Suyo]) -> Res<Value> {
    let tx = con.transaction()?;
    let otra: bool = tx.query_row("SELECT usuario<>? FROM zotero_cuenta", [cuenta.usuario], |r| r.get(0)).optional()?.unwrap_or(false);
    if otra {
        tx.execute("DELETE FROM zotero_union", [])?;
    }
    tx.execute("DELETE FROM zotero_diferencias", [])?;
    // los datos de participantes no son bibliografía: ni se comparan ni salen
    let docs: HashMap<i64, Documento> = biblioteca::listar(&tx, &Filtro::default())?.into_iter().filter(|d| !d.propio).map(|d| (d.id, d)).collect();
    tx.execute("DELETE FROM zotero_union WHERE doc_id IN (SELECT id FROM documentos WHERE propio=1)", [])?;
    let mut unidos: HashMap<String, (i64, Lado)> = HashMap::new();
    for f in tx.prepare("SELECT clave, doc_id, lado FROM zotero_union")?.query_map([], |r| Ok((r.get::<_, String>(0)?, r.get::<_, i64>(1)?, r.get::<_, String>(2)?)))? {
        let (k, id, lado) = f?;
        unidos.insert(k, (id, serde_json::from_str(&lado).unwrap_or_default()));
    }
    let lote = Lote::leer(&tx)?;
    let mut vistos: HashSet<i64> = HashSet::new();
    let (mut n_iguales, mut repetidos) = (0, 0);
    let mete = |clase: &str, doc: Option<i64>, clave: &str, datos: Value| tx.execute("INSERT INTO zotero_diferencias(clase, doc_id, clave, datos) VALUES (?,?,?,?)", params![clase, doc, clave, datos.to_string()]);
    let ficha = |l: &Lado| json!({"titulo": l["titulo"], "autores": l["autores"], "anio": l["anio"]});
    // primero los que ya estaban unidos: nadie más puede quedarse con su documento
    let mut orden: Vec<&Suyo> = suyos.iter().collect();
    orden.sort_by_key(|z| !unidos.get(&z.clave).is_some_and(|u| docs.contains_key(&u.0)));
    for z in orden {
        let union = unidos.get(&z.clave).filter(|u| docs.contains_key(&u.0));
        let id = match union {
            Some(u) => Some(u.0),
            None => lote.misma(&tx, &z.referencia)?.map(|x| x.0).filter(|id| docs.contains_key(id)),
        };
        let Some(id) = id else {
            let mut v = ficha(&con_todo(&z.lado));
            (v["referencia"], v["etiquetas"]) = (json!(z.referencia), json!(z.lado["etiquetas"]));
            mete("solo_zotero", None, &z.clave, v)?;
            continue;
        };
        if !vistos.insert(id) {
            repetidos += 1; // dos veces en Zotero: se compara el primero
            continue;
        }
        let r = de_ragis(&docs[&id], &z.colecciones);
        let mut antes = union.map(|u| u.1.clone()).unwrap_or_default();
        let mut campos = vec![];
        for c in CAMPOS {
            let Some(suyo) = z.lado.get(c) else { continue };
            if iguales(c, suyo, &r[c]) {
                antes.insert(c.into(), suyo.clone());
            } else {
                campos.push(json!({"campo": c, "zotero": suyo, "ragis": r[c], "quien": quien(c, antes.get(c), suyo, &r[c])}));
            }
        }
        unir(&tx, id, &z.clave, &antes)?;
        if campos.is_empty() {
            n_iguales += 1;
        } else {
            let mut v = ficha(&r);
            (v["version"], v["campos"]) = (json!(z.version), json!(campos));
            mete("distinto", Some(id), &z.clave, v)?;
        }
    }
    let quitados: HashSet<i64> = unidos.values().map(|u| u.0).collect();
    let mut resto: Vec<&Documento> = docs.values().filter(|d| !vistos.contains(&d.id) && (!d.autores.is_empty() || !d.doi.is_empty())).collect();
    resto.sort_by_key(|d| d.id);
    for d in resto {
        // si estuvo y ya no está, se borró allí: se dice, y no se hace nada por su cuenta
        mete(if quitados.contains(&d.id) { "quitado" } else { "solo_ragis" }, Some(d.id), "", ficha(&de_ragis(d, &[])))?;
    }
    tx.execute("INSERT INTO zotero_cuenta VALUES (1,?1,?2,?3,?4,?5,?6) ON CONFLICT(id) DO UPDATE SET usuario=?1, nombre=?2, escribe=?3, hecha=?4, elementos=?5, iguales=?6", params![cuenta.usuario, cuenta.nombre, cuenta.escribe, ahora(), suyos.len() as i64, n_iguales])?;
    tx.commit()?;
    Ok(json!({"elementos": suyos.len(), "iguales": n_iguales, "repetidos": repetidos}))
}

/// Un lado con todos los campos, aunque el tipo no los tenga.
fn con_todo(l: &Lado) -> Lado {
    CAMPOS.iter().map(|c| (c.to_string(), l.get(*c).cloned().unwrap_or_default())).collect()
}

/// Lo que la persona aprobó de una diferencia. `campos`: campo → «zotero» (se trae), «ragis» (se lleva) o «los_dos» (etiquetas).
#[derive(Deserialize)]
pub struct Decision {
    pub id: i64,
    #[serde(default)]
    pub campos: HashMap<String, String>,
    /// En las que solo están en un lado: «traer» o «llevar».
    #[serde(default)]
    pub accion: String,
}

struct Fila {
    id: i64,
    clase: String,
    doc: Option<i64>,
    clave: String,
    datos: Value,
}

fn fila(con: &Connection, id: i64) -> Res<Option<Fila>> {
    Ok(con.query_row("SELECT id, clase, doc_id, clave, datos FROM zotero_diferencias WHERE id=?", [id], |r| Ok(Fila { id: r.get(0)?, clase: r.get(1)?, doc: r.get(2)?, clave: r.get(3)?, datos: serde_json::from_str(&r.get::<_, String>(4)?).unwrap_or_default() })).optional()?)
}

const CAMBIO_ALLI: &str = "Cambió en Zotero después de comparar. Vuelve a comparar.";
const CAMBIO_AQUI: &str = "Cambió en RAGIS después de comparar. Vuelve a comparar.";
const SOLO_LEE: &str = "Tu clave de Zotero solo deja leer. Para llevar cambios allí, crea una con «Allow write access».";

#[derive(Default)]
struct Cuentas {
    en_ragis: usize,
    en_zotero: usize,
    traidas: usize,
    llevadas: usize,
    saltadas: Vec<Value>,
}

/// Hace lo aprobado, de uno en uno. Un fallo se apunta y se sigue; si se para la tarea, queda hecho lo que se llegó a hacer.
pub async fn aplicar(app: &App, nube: &Nube, decisiones: Vec<Decision>, t: &Tarea) -> Res<Value> {
    let (usuario, escribe): (i64, bool) = app.conexion()?.query_row("SELECT usuario, escribe FROM zotero_cuenta", [], |r| Ok((r.get(0)?, r.get(1)?))).optional()?.ok_or_else(|| malo("Compara antes con Zotero."))?;
    let mut n = Cuentas::default();
    let (mut llevar, total) = (vec![], decisiones.len());
    for (i, d) in decisiones.iter().enumerate() {
        let Some(f) = fila(&*app.conexion()?, d.id)? else { continue };
        let titulo = f.datos["titulo"].as_str().unwrap_or("").to_string();
        t.avanzar(i, total, format!("{} de {total}: {titulo}", i + 1));
        if t.cancelada() {
            break;
        }
        let r = match (f.clase.as_str(), d.accion.as_str()) {
            ("distinto", _) if d.campos.values().any(|x| x != "zotero") && !escribe => Err(malo(SOLO_LEE)),
            ("distinto", _) => un_par(app, nube, usuario, &f, &d.campos, &mut n).await,
            ("solo_zotero", "traer") => traer(app, &f).map(|_| n.traidas += 1),
            ("solo_ragis" | "quitado", "llevar") if !escribe => Err(malo(SOLO_LEE)),
            ("solo_ragis" | "quitado", "llevar") => {
                llevar.push(f);
                Ok(())
            }
            _ => Ok(()),
        };
        if let Err(e) = r {
            n.saltadas.push(json!({"titulo": titulo, "causa": e.1}));
        }
    }
    for tanda in llevar.chunks(POR_TANDA) {
        if t.cancelada() {
            break;
        }
        t.avanzar(total, total, "Creando en Zotero los que faltan…");
        let docs: Vec<(&Fila, Documento)> = {
            let con = app.conexion()?;
            tanda.iter().filter_map(|f| Some((f, biblioteca::obtener(&con, f.doc?).ok().filter(|d| !d.propio)?))).collect()
        };
        let hechos = match nube.crear(usuario, &docs.iter().map(|(_, d)| nuevo(d)).collect::<Vec<_>>()).await {
            Ok(v) => v,
            Err(e) => vec![Err(e.1); docs.len()],
        };
        let con = app.conexion()?;
        for ((f, d), h) in docs.iter().zip(hechos) {
            match h {
                Ok((clave, _)) => {
                    unir(&con, d.id, &clave, &de_ragis(d, &[]))?;
                    con.execute("DELETE FROM zotero_diferencias WHERE id=?", [f.id])?;
                    n.llevadas += 1;
                }
                Err(m) => n.saltadas.push(json!({"titulo": d.titulo, "causa": m})),
            }
        }
    }
    Ok(json!({"en_ragis": n.en_ragis, "en_zotero": n.en_zotero, "traidas": n.traidas, "llevadas": n.llevadas, "saltadas": n.saltadas}))
}

/// Trae una obra que solo está en Zotero: su ficha y sus etiquetas. El PDF y las notas, con «Traer de Zotero».
fn traer(app: &App, f: &Fila) -> Res<()> {
    let r: Referencia = serde_json::from_value(f.datos["referencia"].clone()).map_err(|_| malo("Esa comparación ya no vale. Vuelve a comparar."))?;
    let con = app.conexion()?;
    let id = match Lote::leer(&con)?.guardar(&con, &r, "zotero")? {
        Resultado::Nuevo { id, .. } | Resultado::Repetido { id, .. } | Resultado::Completado { id, .. } => id,
    };
    let etiquetas = f.datos["etiquetas"].as_str().unwrap_or("");
    let d = biblioteca::obtener(&con, id)?;
    if !etiquetas.is_empty() {
        con.execute("UPDATE documentos SET etiquetas=? WHERE id=?", params![normalizar_etiquetas(&format!("{},{etiquetas}", d.etiquetas)), id])?;
    }
    // lo que decía Zotero es lo último en que coincidieron
    let mut lado: Lado = CAMPOS.iter().map(|c| (c.to_string(), String::new())).collect();
    lado.extend(de_ragis(&biblioteca::obtener(&con, id)?, &[]));
    unir(&con, id, &f.clave, &lado)?;
    con.execute("DELETE FROM zotero_diferencias WHERE id=?", [f.id])?;
    Ok(())
}

/// Un documento que está en los dos: primero Zotero, que puede decir que no, y después RAGIS.
async fn un_par(app: &App, nube: &Nube, usuario: i64, f: &Fila, elegidos: &HashMap<String, String>, n: &mut Cuentas) -> Res<()> {
    let id = f.doc.ok_or_else(|| malo(CAMBIO_AQUI))?;
    let vistos: Vec<Value> = f.datos["campos"].as_array().cloned().unwrap_or_default();
    let mios: Vec<(&str, &str, &str, &str)> = vistos.iter().filter_map(|c| {
        let k = c["campo"].as_str()?;
        Some((k, c["zotero"].as_str()?, c["ragis"].as_str()?, elegidos.get(k)?.as_str()))
    }).collect();
    if mios.is_empty() {
        return Ok(());
    }
    if mios.iter().any(|m| !matches!(m.3, "zotero" | "ragis") && !(m.3 == "los_dos" && m.0 == "etiquetas")) {
        return Err(malo("Decisión no válida."));
    }
    let actual = |con: &Connection| -> Res<Documento> { biblioteca::obtener(con, id) };
    let cambio_aqui = |d: &Documento| {
        let todas = de_ragis(d, &[]);
        // las etiquetas que vienen de una colección no estaban en la comparación
        mios.iter().any(|m| if m.0 == "etiquetas" { !m.2.split(", ").filter(|x| !x.is_empty()).all(|x| todas[m.0].split(", ").any(|y| y == x)) } else { todas[m.0] != m.2 })
    };
    let d = actual(&*app.conexion()?)?;
    if d.propio || cambio_aqui(&d) {
        return Err(malo(CAMBIO_AQUI));
    }
    let juntas = |m: &(&str, &str, &str, &str)| normalizar_etiquetas(&format!("{},{}", m.1, m.2));
    let a_llevar: Vec<_> = mios.iter().filter(|m| m.3 != "zotero").collect();
    let mut version = f.datos["version"].as_i64().unwrap_or(-1);
    if !a_llevar.is_empty() {
        let x = nube.elemento(usuario, &f.clave).await?.ok_or_else(|| malo("Ya no está en Zotero. Vuelve a comparar."))?;
        if x["version"].as_i64() != Some(version) {
            return Err(malo(CAMBIO_ALLI));
        }
        let mut campos = json!({});
        for m in &a_llevar {
            // el DOI y otros datos pueden compartir «Extra»: cada cambio parte del anterior
            let mut base = x["data"].clone();
            for (k, v) in campos.as_object().into_iter().flatten() {
                base[k] = v.clone();
            }
            let valor = if m.3 == "los_dos" { juntas(m) } else { m.2.to_string() };
            for (k, v) in a_zotero(m.0, &valor, &base, m.3 == "los_dos") {
                campos[k] = v;
            }
        }
        match nube.cambiar(usuario, &f.clave, version, &campos).await? {
            Cambio::Hecho(v) => {
                version = v;
                n.en_zotero += 1;
            }
            Cambio::YaEsOtro => return Err(malo(CAMBIO_ALLI)),
        }
    }
    let con = app.conexion()?;
    let mut c = Cambios::default();
    let mut trae = false;
    for m in mios.iter().filter(|m| m.3 != "ragis") {
        trae = true;
        let v = Some(m.1.to_string());
        match m.0 {
            "titulo" => c.titulo = v,
            "autores" => c.autores = v,
            "anio" => c.anio = Some(m.1.parse().ok()),
            "doi" => c.doi = v,
            "revista" => c.revista = v,
            "volumen" => c.volumen = v,
            "numero" => c.numero = v,
            "paginas" => c.paginas = v,
            "resumen" => c.resumen = v,
            // se quitan las que Zotero no tiene, pero no las que aquí vienen de una colección
            _ => {
                let suyas: Vec<&str> = if m.3 == "los_dos" { vec![] } else { m.2.split(", ").collect() };
                let quedan: Vec<&str> = d.etiquetas.split(',').map(str::trim).filter(|e| !suyas.contains(&e.to_lowercase().as_str())).collect();
                c.etiquetas = Some(normalizar_etiquetas(&format!("{},{}", quedan.join(","), m.1)));
            }
        }
    }
    if trae {
        // entre la respuesta de Zotero y ahora pudo cambiar aquí
        if cambio_aqui(&actual(&con)?) {
            return Err(malo(CAMBIO_AQUI));
        }
        biblioteca::actualizar(&con, id, &c)?;
        n.en_ragis += 1;
    }
    let mut lado: Lado = con.query_row("SELECT lado FROM zotero_union WHERE doc_id=?", [id], |r| r.get::<_, String>(0)).optional()?.and_then(|x| serde_json::from_str(&x).ok()).unwrap_or_default();
    for m in &mios {
        lado.insert(m.0.into(), match m.3 { "zotero" => m.1.into(), "ragis" => m.2.into(), _ => juntas(m) });
    }
    unir(&con, id, &f.clave, &lado)?;
    // lo que no se decidió sigue en la lista
    let quedan: Vec<&Value> = vistos.iter().filter(|c| !elegidos.contains_key(c["campo"].as_str().unwrap_or(""))).collect();
    if quedan.is_empty() {
        con.execute("DELETE FROM zotero_diferencias WHERE id=?", [f.id])?;
    } else {
        let mut datos = f.datos.clone();
        (datos["campos"], datos["version"]) = (json!(quedan), json!(version));
        con.execute("UPDATE zotero_diferencias SET datos=? WHERE id=?", params![datos.to_string(), f.id])?;
    }
    Ok(())
}

pub fn leer_suyos(elementos: &[Value], rutas: &HashMap<String, String>) -> Vec<Suyo> {
    elementos.iter().filter_map(|x| de_zotero(x, rutas)).collect()
}
