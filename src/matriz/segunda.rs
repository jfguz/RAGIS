//! Segunda persona que extrae: rellena las mismas celdas sin ver las de la primera, se mide en cuánto coinciden y lo que no se
//! resuelve dato a dato, diciendo quién y cómo. Lo que sacó cada una se conserva: el acuerdo se calcula siempre con eso.
use super::concordancia::{coeficiente, dos_cifras, igual, Coeficiente};
use super::tablas::con_cita;
use super::{columnas, completa, corregir, Celda, Columna};
use crate::equipos::mirada::celda_a_la_vista;
use crate::segundo::nombre_valido;
use crate::util::{ahora, malo, no_existe, Fallo, Res};
use axum::http::StatusCode;
use rusqlite::{params, Connection, OptionalExtension};
use serde::Deserialize;
use serde_json::{json, Value};
use std::collections::{BTreeMap, HashMap};

pub mod salida;

/// Filas de `celdas_segundas` que no son de la segunda persona: lo que decía la primera al compararse, y lo acordado.
const PRIMERA: &str = "";
const ACORDADO: &str = "=";
/// En `como`, un dato de la segunda persona que ya se ha enseñado al lado del de la primera.
const VISTA: &str = "vista";

fn no(t: &str) -> Fallo {
    Fallo(StatusCode::CONFLICT, t.into())
}

// ---------------------------------------------------------------- quién extrae

/// Quiénes han extraído además de la primera persona, y cuánto.
pub fn personas(con: &Connection, id: i64) -> Res<Vec<Value>> {
    Ok(con
        .prepare("SELECT e.revisor, e.habia, e.a_ciegas, (SELECT count(*) FROM main.celdas_segundas s WHERE s.matriz_id=e.matriz_id AND s.revisor=e.revisor) FROM main.matriz_extractores e WHERE e.matriz_id=? ORDER BY e.desde, e.revisor")?
        .query_map([id], |r| Ok((r.get::<_, String>(0)?, r.get::<_, i64>(1)?, r.get::<_, bool>(2)?, r.get::<_, i64>(3)?)))?
        .collect::<Result<Vec<_>, _>>()?
        .into_iter()
        .filter(|(_, _, sigue, n)| *sigue || *n > 0)
        .map(|(nombre, habia, sigue, n)| json!({"nombre": nombre, "celdas": n, "habia": habia, "sigue": sigue}))
        .collect())
}

/// Desde aquí, en un servidor de equipos, deja de ver las celdas de las demás hasta que saca las mismas.
pub fn empezar(con: &Connection, id: i64, quien: &str, equipo: bool) -> Res<()> {
    let quien = nombre_valido(quien)?;
    columnas(con, id)?;
    if equipo && con.prepare("SELECT 1 FROM matriz_extractores WHERE matriz_id=? AND revisor=? AND a_ciegas=0")?.exists(params![id, quien])? {
        return Err(malo("Dejaste la segunda extracción de esta matriz y desde entonces ves lo que sacaron las demás personas: ya no sería independiente."));
    }
    con.execute(
        "INSERT OR IGNORE INTO matriz_extractores(matriz_id, revisor, desde, a_ciegas, habia) VALUES (?1,?2,?3,?4,(SELECT count(*) FROM main.celdas WHERE matriz_id=?1 AND quien<>?2))",
        params![id, quien, ahora(), equipo],
    )?;
    Ok(())
}

/// Quita lo que extrajo. Lo ya acordado se queda: es el dato de la matriz. `equipo`: se recuerda que lo dejó.
pub fn quitar(con: &mut Connection, id: i64, quien: &str, equipo: bool) -> Res<usize> {
    let (quien, tx) = (nombre_valido(quien)?, con.transaction()?);
    let n = tx.execute("DELETE FROM celdas_segundas WHERE matriz_id=? AND revisor=?", params![id, quien])?;
    // lo que se fijó de la primera solo sirve para comparar: sin acuerdo ni nadie más que lo haya visto, sobra
    tx.execute(
        "DELETE FROM celdas_segundas WHERE matriz_id=?1 AND revisor='' AND NOT EXISTS(SELECT 1 FROM celdas_segundas o
           WHERE o.matriz_id=?1 AND o.doc_id=celdas_segundas.doc_id AND o.columna=celdas_segundas.columna AND (o.revisor='=' OR (o.revisor<>'' AND o.como=?2)))",
        params![id, VISTA],
    )?;
    if equipo {
        tx.execute("UPDATE matriz_extractores SET a_ciegas=0 WHERE matriz_id=? AND revisor=?", params![id, quien])?;
    } else {
        tx.execute("DELETE FROM matriz_extractores WHERE matriz_id=? AND revisor=?", params![id, quien])?;
    }
    tx.commit()?;
    Ok(n)
}

// ---------------------------------------------------------------- a ciegas (servidor de equipos)

/// ¿Hay en esa matriz algo de otra persona que a `quien` aún no le toca ver?
pub fn tapada(con: &Connection, id: i64, quien: &str) -> Res<bool> {
    Ok(con.prepare_cached(&format!("SELECT 1 FROM main.celdas t WHERE t.matriz_id=?1 AND NOT {}", celda_a_la_vista("?2")))?.exists(params![id, quien])?)
}

/// Las matrices que alguien está sacando aún a ciegas: la IA no las lee para responder, porque no sabe quién pregunta.
pub fn a_medias() -> String {
    format!("SELECT t.matriz_id FROM main.celdas t JOIN main.matriz_extractores x ON x.matriz_id=t.matriz_id AND x.a_ciegas=1 WHERE NOT {}", celda_a_la_vista("x.revisor"))
}

/// Lo que usa las celdas de todos (sacar archivos, resumir, acordar) espera a que se vean.
pub fn exige(con: &Connection, id: i64, quien: Option<&str>) -> Res<()> {
    match quien {
        Some(q) if tapada(con, id, q)? => Err(no("Estás sacando los datos de esta matriz a ciegas y esto enseña lo que sacaron las demás personas. Termina lo tuyo y compáralo antes.")),
        _ => Ok(()),
    }
}

/// Antes de sacar el paquete con todas las matrices.
pub fn exige_todas(con: &Connection, quien: Option<&str>) -> Res<()> {
    let v: Vec<i64> = con.prepare("SELECT id FROM main.matrices")?.query_map([], |r| r.get(0))?.collect::<Result<_, _>>()?;
    v.into_iter().try_for_each(|id| exige(con, id, quien))
}

/// Quien extrae a ciegas no cambia una celda de otra persona: pone la suya aparte.
pub fn puede_tocar(con: &Connection, id: i64, doc: i64, columna: &str, quien: Option<&str>) -> Res<()> {
    let Some(q) = quien else { return Ok(()) };
    let suya_no: bool = con.prepare_cached(&format!("SELECT 1 FROM main.celdas t WHERE t.matriz_id=?1 AND t.doc_id=?3 AND t.columna=?4 AND NOT {}", celda_a_la_vista("?2")))?.exists(params![id, q, doc, columna])?;
    if suya_no { Err(no("Esa celda ya la rellenó otra persona. Saca tú el dato en «Segunda persona» y después se comparan los dos.")) } else { Ok(()) }
}

/// La matriz que se devuelve después de escribir, que no pasa por las vistas, como la ve esa persona.
pub fn como_la_ve(con: &Connection, id: i64, quien: Option<&str>) -> Res<Value> {
    let mut m = completa(con, id)?;
    let Some(q) = quien else { return Ok(m) };
    let tapadas: Vec<(i64, String)> = con
        .prepare(&format!("SELECT t.doc_id, t.columna FROM main.celdas t WHERE t.matriz_id=?1 AND NOT {}", celda_a_la_vista("?2")))?
        .query_map(params![id, q], |r| Ok((r.get(0)?, r.get(1)?)))?
        .collect::<Result<_, _>>()?;
    let a_ciegas: Vec<i64> = con.prepare("SELECT doc_id FROM main.cod_segundas WHERE persona=? AND comparada IS NULL AND apartada=''")?.query_map([q], |r| r.get(0))?.collect::<Result<_, _>>()?;
    for f in m["filas"].as_array_mut().into_iter().flatten() {
        let doc = f["id"].as_i64();
        if doc.is_some_and(|d| a_ciegas.contains(&d)) {
            f["celdas"] = json!({});
            continue;
        }
        for (_, c) in tapadas.iter().filter(|(d, _)| Some(*d) == doc) {
            if let Some(x) = f["celdas"].get_mut(c) {
                *x = json!({"valor": "", "cita": "", "pagina": null, "estado": "tapada"});
            }
        }
    }
    Ok(m)
}

// ---------------------------------------------------------------- extraer

/// La matriz con lo que lleva esa persona y sin nada de lo de las demás: solo si la celda es suya como primera.
pub fn ficha(con: &Connection, id: i64, quien: &str) -> Res<Value> {
    let quien = nombre_valido(quien)?;
    let mut m = completa(con, id)?;
    let mut suyas: HashMap<(i64, String), Value> = HashMap::new();
    let mut st = con.prepare("SELECT doc_id, columna, valor, cita, pagina, como FROM main.celdas_segundas WHERE matriz_id=? AND revisor=?")?;
    let mut filas = st.query(params![id, quien])?;
    while let Some(r) = filas.next()? {
        let valor: String = r.get(2)?;
        let estado = if valor.is_empty() { "no_consta" } else { "corregida" };
        suyas.insert((r.get(0)?, r.get(1)?), json!({"valor": valor, "cita": r.get::<_, String>(3)?, "pagina": r.get::<_, Option<i64>>(4)?, "estado": estado, "vista": r.get::<_, String>(5)? == VISTA}));
    }
    let primeras: Vec<(i64, String)> = con.prepare("SELECT doc_id, columna FROM main.celdas WHERE matriz_id=? AND quien=?")?.query_map(params![id, quien], |r| Ok((r.get(0)?, r.get(1)?)))?.collect::<Result<_, _>>()?;
    let ids: Vec<String> = m["columnas"].as_array().into_iter().flatten().filter_map(|c| c["id"].as_str().map(String::from)).collect();
    let (mut hechas, mut total) = (0, 0);
    for f in m["filas"].as_array_mut().into_iter().flatten() {
        let doc = f["id"].as_i64().unwrap_or(0);
        let mut c = serde_json::Map::new();
        for col in &ids {
            let k = (doc, col.clone());
            if primeras.contains(&k) {
                c.insert(col.clone(), json!({"valor": "", "cita": "", "pagina": null, "estado": "primera"}));
                continue;
            }
            total += 1;
            if let Some(x) = suyas.remove(&k) {
                hechas += 1;
                c.insert(col.clone(), x);
            }
        }
        f["celdas"] = Value::Object(c);
    }
    m["segunda"] = json!(quien);
    m["hechas"] = json!(hechas);
    m["total"] = json!(total);
    Ok(m)
}

/// `nueva` vacía de valor: el artículo no lo dice. None: se quita lo que puso. `equipo`: al acabar un estudio se le enseña lo de
/// las demás, y desde ahí nada de eso se cambia a solas.
pub fn poner(con: &Connection, id: i64, quien: &str, doc: i64, columna: &str, nueva: Option<&Celda>, equipo: bool) -> Res<()> {
    let quien = nombre_valido(quien)?;
    if !columnas(con, id)?.iter().any(|c| c.id == columna) {
        return Err(no_existe("No existe esa columna."));
    }
    if !con.prepare("SELECT 1 FROM matriz_documentos WHERE matriz_id=? AND doc_id=?")?.exists([id, doc])? {
        return Err(no_existe("Ese documento no está en la matriz."));
    }
    if con.prepare("SELECT 1 FROM main.celdas WHERE matriz_id=? AND doc_id=? AND columna=? AND quien=?")?.exists(params![id, doc, columna, quien])? {
        return Err(malo("Esa celda ya la rellenaste como primera persona."));
    }
    let hay: Option<(String, String)> = con.query_row("SELECT valor, como FROM main.celdas_segundas WHERE matriz_id=? AND doc_id=? AND columna=? AND revisor=?", params![id, doc, columna, quien], |r| Ok((r.get(0)?, r.get(1)?))).optional()?;
    if hay.is_some_and(|(v, como)| como == VISTA && nueva.is_none_or(|n| n.valor != v)) {
        return Err(malo("Ese dato ya se comparó con el de la otra persona: el cambio se acuerda en «Segunda persona»."));
    }
    let Some(n) = nueva else {
        con.execute("DELETE FROM celdas_segundas WHERE matriz_id=? AND doc_id=? AND columna=? AND revisor=?", params![id, doc, columna, quien])?;
        return Ok(());
    };
    con.execute(
        "INSERT INTO celdas_segundas(matriz_id, doc_id, columna, revisor, valor, cita, pagina, fecha) VALUES (?,?,?,?,?,?,?,?)
         ON CONFLICT(matriz_id, doc_id, columna, revisor) DO UPDATE SET valor=excluded.valor, cita=excluded.cita, pagina=excluded.pagina, fecha=excluded.fecha",
        params![id, doc, columna, quien, n.valor, n.cita, n.pagina, ahora()],
    )?;
    if equipo && !con.prepare_cached(&format!("SELECT 1 FROM main.celdas t WHERE t.matriz_id=?1 AND t.doc_id=?3 AND NOT {}", celda_a_la_vista("?2")))?.exists(params![id, quien, doc])? {
        fijar(con, id, &quien, Some(doc))?;
    }
    Ok(())
}

/// Al enseñar la comparación se fija lo que sacó cada una: si no, bastaría con cambiar un dato después de verla para que el
/// acuerdo subiera. De la primera persona, nunca lo que aún tiene por revisar. En el modo personal eso tampoco se enseña.
pub fn fijar(con: &Connection, id: i64, quien: &str, doc: Option<i64>) -> Res<()> {
    let quien = nombre_valido(quien)?;
    const ES: &str = "c.matriz_id=s.matriz_id AND c.doc_id=s.doc_id AND c.columna=s.columna";
    con.execute(
        &format!("INSERT OR IGNORE INTO main.celdas_segundas(matriz_id, doc_id, columna, revisor, valor, cita, pagina, fecha, como, quien)
                  SELECT c.matriz_id, c.doc_id, c.columna, '', c.valor, c.cita, c.pagina, ?3, c.estado, c.quien FROM main.celdas c JOIN main.celdas_segundas s ON {ES}
                  WHERE s.matriz_id=?1 AND s.revisor=?2 AND c.estado<>'revisar' AND (?4 IS NULL OR c.doc_id=?4)"),
        params![id, quien, ahora(), doc],
    )?;
    con.execute(
        &format!("UPDATE main.celdas_segundas AS s SET como=?3 WHERE s.matriz_id=?1 AND s.revisor=?2 AND s.como='' AND (?4 IS NULL OR s.doc_id=?4) AND EXISTS(SELECT 1 FROM main.celdas c WHERE {ES} AND (?4 IS NOT NULL OR c.estado<>'revisar'))"),
        params![id, quien, VISTA, doc],
    )?;
    Ok(())
}

/// En un servidor de equipos se ve, dato a dato, lo que va sacando la segunda persona: si la primera cambia o vacía una celda que
/// ya sacó la otra, antes se guarda lo que decía.
pub fn conservar(con: &Connection, id: i64, doc: i64, columna: &str) -> rusqlite::Result<()> {
    con.execute(
        "INSERT OR IGNORE INTO celdas_segundas(matriz_id, doc_id, columna, revisor, valor, cita, pagina, fecha, como, quien) SELECT c.matriz_id, c.doc_id, c.columna, '', c.valor, c.cita, c.pagina, ?4, c.estado, c.quien FROM celdas c
         WHERE c.matriz_id=?1 AND c.doc_id=?2 AND c.columna=?3 AND c.estado<>'revisar' AND EXISTS(SELECT 1 FROM celdas_segundas s WHERE s.matriz_id=?1 AND s.doc_id=?2 AND s.columna=?3 AND s.revisor NOT IN ('','='))",
        params![id, doc, columna, ahora()],
    )?;
    Ok(())
}

/// Quién rellenó la celda como primera persona. Quien ya la había sacado como segunda no pasa a ser la primera por cambiarla.
pub fn firmar(con: &Connection, id: i64, doc: i64, columna: &str, quien: &str) -> rusqlite::Result<()> {
    con.execute(
        "UPDATE celdas SET quien=?4 WHERE matriz_id=?1 AND doc_id=?2 AND columna=?3 AND ?4<>'' AND NOT EXISTS(SELECT 1 FROM celdas_segundas s WHERE s.matriz_id=?1 AND s.doc_id=?2 AND s.columna=?3 AND s.revisor=?4)",
        params![id, doc, columna, quien],
    )?;
    Ok(())
}

// ---------------------------------------------------------------- comparar

type Lados = HashMap<(i64, String), Value>;

fn lado(con: &Connection, id: i64, revisor: &str) -> Res<Lados> {
    let mut st = con.prepare("SELECT doc_id, columna, valor, cita, pagina, como, quien, razon FROM celdas_segundas WHERE matriz_id=? AND revisor=?")?;
    let v = st.query_map(params![id, revisor], |r| {
        Ok(((r.get(0)?, r.get(1)?), json!({"valor": r.get::<_, String>(2)?, "cita": r.get::<_, String>(3)?, "pagina": r.get::<_, Option<i64>>(4)?, "como": r.get::<_, String>(5)?, "quien": r.get::<_, String>(6)?, "razon": r.get::<_, String>(7)?})))
    })?;
    Ok(v.collect::<Result<_, _>>()?)
}

/// En cuánto coinciden las dos personas, columna a columna, y lo que no, con lo que sacó cada una.
pub fn acuerdo(con: &Connection, id: i64, quien: &str) -> Res<Value> {
    let quien = nombre_valido(quien)?;
    let (m, cols) = (completa(con, id)?, columnas(con, id)?);
    let (segunda, primera, acordado) = (lado(con, id, &quien)?, lado(con, id, PRIMERA)?, lado(con, id, ACORDADO)?);
    let mut parejas: BTreeMap<usize, Vec<(String, String, bool)>> = BTreeMap::new();
    let (mut iguales, mut otras_palabras, mut del_modelo, mut falta_la_primera, mut falta_la_segunda) = (0, 0, 0, 0, 0);
    let (mut datos, mut estudios) = (vec![], std::collections::BTreeSet::new());
    for (corta, f) in con_cita(&m) {
        let doc = f["id"].as_i64().unwrap_or(0);
        for (i, Columna { id: col, nombre, .. }) in cols.iter().enumerate() {
            let k = (doc, col.clone());
            let ahora = &f["celdas"][col];
            let Some(b) = segunda.get(&k) else {
                falta_la_segunda += usize::from(ahora.is_object());
                continue;
            };
            let a = match primera.get(&k) {
                Some(a) => a.clone(),
                // por revisar o a ciegas todavía: no hay con qué comparar
                None if !ahora.is_object() || ["revisar", "tapada"].iter().any(|e| ahora["estado"] == *e) => {
                    falta_la_primera += 1;
                    continue;
                }
                None => json!({"valor": ahora["valor"], "cita": ahora["cita"], "pagina": ahora["pagina"], "como": ahora["estado"]}),
            };
            let t = |x: &Value| x["valor"].as_str().unwrap_or("").to_string();
            let (va, vb, fin) = (t(&a), t(b), acordado.get(&k));
            let mismo = fin.is_some_and(|x| x["como"] == "igual");
            let coinciden = igual(&va, &vb);
            iguales += usize::from(coinciden || mismo);
            otras_palabras += usize::from(mismo && !coinciden);
            let modelo = a["como"] != "corregida";
            del_modelo += usize::from(modelo);
            estudios.insert(doc);
            parejas.entry(i).or_default().push((va.clone(), vb.clone(), mismo || coinciden));
            // sin acordar nada, alguien cambió la celda después de verlo: lo decidió una sola persona
            let cambio = || (ahora.is_object() && !igual(&t(ahora), &va)).then(|| json!({"valor": ahora["valor"], "cita": ahora["cita"], "pagina": ahora["pagina"], "como": "una", "quien": ahora["antes"].as_array().and_then(|v| v.last()).map(|x| x["quien"].clone()), "razon": ""}));
            let fin = fin.cloned().or_else(|| if coinciden { None } else { cambio() });
            datos.push(json!({"documento": doc, "estudio": corta, "titulo": f["titulo"], "columna": col, "nombre": nombre, "primera": a, "modelo": modelo, "segunda": b, "coinciden": coinciden, "cifras": dos_cifras(&va, &vb), "acordado": fin}));
        }
    }
    let por_columna: Vec<Value> = parejas
        .iter()
        .map(|(i, v)| {
            let c = coeficiente(v);
            let de = |f: fn(&Coeficiente) -> Option<f64>| c.as_ref().and_then(f);
            json!({"id": cols[*i].id, "nombre": cols[*i].nombre, "comparadas": v.len(), "iguales": v.iter().filter(|x| x.2).count(), "que": c.as_ref().map(|c| c.que), "coeficiente": c.as_ref().map(|c| c.valor), "li": de(|c| c.intervalo.map(|x| x.0)), "ls": de(|c| c.intervalo.map(|x| x.1))})
        })
        .collect();
    let desacuerdos = || datos.iter().filter(|d| d["coinciden"] == false && d["acordado"]["como"] != "igual");
    let como = |c: &str| desacuerdos().filter(|d| d["acordado"]["como"] == c).count();
    let sin_resolver = desacuerdos().filter(|d| d["acordado"].is_null()).count();
    let mut a = json!({"revisor": quien, "comparadas": datos.len(), "estudios": estudios.len(), "iguales": iguales, "otras_palabras": otras_palabras, "del_modelo": del_modelo, "columnas": por_columna,
        "falta_la_primera": falta_la_primera, "falta_la_segunda": falta_la_segunda, "desacuerdos": desacuerdos().count(), "sin_resolver": sin_resolver,
        "resueltos": {"consenso": como("consenso"), "tercera": como("tercera"), "una": como("una"), "no_consta": como("")}});
    datos.sort_by_key(|d| if d["coinciden"] == true { 2 } else { i32::from(!d["acordado"].is_null()) });
    a["datos"] = json!(datos);
    Ok(a)
}

#[derive(Deserialize, Default)]
#[serde(default)]
pub struct Acordado {
    pub documento: i64,
    pub columna: String,
    /// Sin él, se deshace: vuelve lo que sacó la primera persona.
    pub valor: Option<String>,
    pub cita: String,
    pub pagina: Option<i64>,
    /// consenso | tercera | una, o «igual»: dicen lo mismo con otras palabras.
    pub como: String,
    pub quien: String,
    pub razon: String,
}

/// Cómo queda un dato en el que no coincidieron: pasa a ser el de la matriz.
pub fn acordar(con: &mut Connection, id: i64, x: &Acordado) -> Res<()> {
    if !["", "consenso", "tercera", "una", "igual"].contains(&x.como.as_str()) || x.quien.chars().count() > 80 {
        return Err(malo("Di quién resuelve el desacuerdo: las dos personas, una tercera o una de las dos (el nombre, de 80 caracteres como mucho)."));
    }
    if x.pagina.is_some_and(|p| p < 1) {
        return Err(malo("La página tiene que ser un número mayor que cero."));
    }
    let tx = con.transaction()?;
    let k = params![id, x.documento, x.columna];
    let hoy: Option<Value> = tx
        .query_row("SELECT valor, cita, pagina, estado FROM main.celdas WHERE matriz_id=? AND doc_id=? AND columna=?", k, |r| Ok(json!({"valor": r.get::<_, String>(0)?, "cita": r.get::<_, String>(1)?, "pagina": r.get::<_, Option<i64>>(2)?, "estado": r.get::<_, String>(3)?})))
        .optional()?;
    let segundas: Vec<String> = tx.prepare("SELECT valor FROM main.celdas_segundas WHERE matriz_id=? AND doc_id=? AND columna=? AND revisor NOT IN ('','=')")?.query_map(k, |r| r.get(0))?.collect::<Result<_, _>>()?;
    if hoy.is_none() || segundas.is_empty() {
        return Err(malo("Ese dato aún no lo han sacado las dos personas."));
    }
    tx.execute("INSERT OR IGNORE INTO celdas_segundas(matriz_id, doc_id, columna, revisor, valor, cita, pagina, fecha, como, quien) SELECT matriz_id, doc_id, columna, '', valor, cita, pagina, ?4, estado, quien FROM main.celdas WHERE matriz_id=?1 AND doc_id=?2 AND columna=?3", params![id, x.documento, x.columna, ahora()])?;
    let primera = tx.query_row("SELECT valor, cita, pagina, como FROM main.celdas_segundas WHERE matriz_id=? AND doc_id=? AND columna=? AND revisor=''", k, |r| Ok(Celda { valor: r.get(0)?, cita: r.get(1)?, pagina: r.get(2)?, estado: r.get(3)? }))?;
    if x.como == "igual" && segundas.iter().all(|s| dos_cifras(s, &primera.valor)) {
        return Err(malo("Dos cifras distintas no dicen lo mismo: decide cuál es la buena."));
    }
    let queda = match &x.valor {
        None => primera.clone(),
        Some(_) if x.como == "igual" => primera.clone(),
        Some(v) => Celda { valor: v.trim().into(), cita: x.cita.trim().into(), pagina: x.pagina, estado: "corregida".into() },
    };
    corregir(&tx, id, x.documento, &x.columna, &hoy.unwrap_or_default(), &queda, x.quien.trim())?;
    if x.valor.is_none() {
        tx.execute("DELETE FROM celdas_segundas WHERE matriz_id=? AND doc_id=? AND columna=? AND revisor='='", k)?;
    } else {
        tx.execute(
            "INSERT OR REPLACE INTO celdas_segundas(matriz_id, doc_id, columna, revisor, valor, cita, pagina, fecha, como, quien, razon) VALUES (?,?,?,'=',?,?,?,?,?,?,?)",
            params![id, x.documento, x.columna, queda.valor, queda.cita, queda.pagina, ahora(), x.como, x.quien.trim(), x.razon.trim()],
        )?;
    }
    Ok(tx.commit()?)
}

/// Lo que cuelga de unas celdas que dejan de valer: la columna pregunta otra cosa, o el estudio sale de la matriz.
pub fn olvidar(con: &Connection, id: i64, doc: Option<i64>, columna: Option<&str>) -> rusqlite::Result<usize> {
    con.execute("DELETE FROM celdas_segundas WHERE matriz_id=?1 AND (?2 IS NULL OR doc_id=?2) AND (?3 IS NULL OR columna=?3)", params![id, doc, columna])
}

/// La comparación con cada segunda persona que haya sacado algo que comparar.
pub fn todas(con: &Connection, id: i64) -> Res<Vec<Value>> {
    let v = personas(con, id)?;
    Ok(v.iter().filter_map(|p| p["nombre"].as_str()).map(|n| acuerdo(con, id, n)).collect::<Res<Vec<_>>>()?.into_iter().filter(|a| a["comparadas"].as_i64() > Some(0)).collect())
}
