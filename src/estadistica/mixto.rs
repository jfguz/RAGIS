//! Lo cualitativo y lo cuantitativo juntos: cada entrevista es un caso de la tabla, los códigos se cruzan con las
//! variables y, si hace falta, pasan a ser variables.
use super::{crear, Casos, Tabla, Tipo};
use crate::codigos::{self, Filtro};
use crate::texto::normalizar;
use crate::util::{malo, Res};
use rusqlite::Connection;
use serde_json::{json, Value};
use std::collections::{BTreeMap, BTreeSet, HashMap};

/// Los documentos propios (entrevistas, diarios…), por título.
pub fn propios(con: &Connection) -> rusqlite::Result<Vec<(i64, String)>> {
    con.prepare("SELECT id,titulo FROM documentos WHERE propio=1 ORDER BY titulo COLLATE ES")?.query_map([], |r| Ok((r.get(0)?, r.get(1)?)))?.collect()
}

/// Une cada documento con el caso cuyo identificador aparece en su título, si solo hay uno que encaje.
pub fn emparejar(con: &Connection, t: &Tabla, variable: &str) -> Res<Casos> {
    let i = t.posicion(variable)?;
    let ids: Vec<&str> = t.datos(i).flatten().collect();
    if ids.iter().collect::<BTreeSet<_>>().len() != ids.len() || ids.is_empty() {
        return Err(malo(format!("«{variable}» no sirve para identificar los casos: tiene valores repetidos o está vacía.")));
    }
    // «Entrevista 03», «E3» y «P-003» son el caso 3
    let cifras = |s: &str| {
        let d = s.trim_start_matches(|c: char| c.is_alphabetic());
        (!d.is_empty() && d.bytes().all(|b| b.is_ascii_digit())).then(|| d.trim_start_matches('0').to_string())
    };
    let mut de = BTreeMap::new();
    for (doc, titulo) in propios(con)? {
        let titulo = normalizar(&titulo);
        let palabras: Vec<&str> = titulo.split(|c: char| !c.is_alphanumeric()).filter(|p| !p.is_empty()).collect();
        let exactos: Vec<&&str> = ids.iter().filter(|id| normalizar(id) == titulo || palabras.contains(&normalizar(id).as_str())).collect();
        let cerca: Vec<&&str> = if exactos.is_empty() { ids.iter().filter(|id| cifras(&normalizar(id)).is_some_and(|c| palabras.iter().any(|p| cifras(p).as_ref() == Some(&c)))).collect() } else { exactos };
        if let [uno] = cerca[..] {
            de.insert(doc, uno.to_string());
        }
    }
    Ok(Casos { variable: variable.into(), de })
}

/// Documento → su fila en la tabla.
fn filas_de(t: &Tabla) -> Res<HashMap<i64, usize>> {
    if t.casos.variable.is_empty() {
        return Err(malo("Di primero qué caso es cada entrevista."));
    }
    let i = t.posicion(&t.casos.variable)?;
    let donde: HashMap<&str, usize> = t.datos(i).enumerate().filter_map(|(f, x)| Some((x?, f))).collect();
    Ok(t.casos.de.iter().filter_map(|(d, id)| Some((*d, *donde.get(id.as_str())?))).collect())
}

/// Las entrevistas que ya llevan algún código.
fn codificadas(recortes: &[codigos::Recorte]) -> BTreeSet<i64> {
    recortes.iter().filter(|r| !r.codigos.is_empty()).map(|r| r.doc_id).collect()
}

/// La tabla conjunta: para cada código, en cuántas entrevistas de cada grupo aparece (o la media de la variable en las
/// que lo tienen y en las que no) y qué se dijo.
pub fn conjunta(con: &Connection, t: &Tabla, por: &str) -> Res<Value> {
    let (filas, v) = (filas_de(t)?, t.posicion(por)?);
    let variable = &t.variables[v];
    let recortes = codigos::recortes(con, &Filtro { ambito: "propios".into(), ..Default::default() })?;
    let dato = |doc: i64| filas.get(&doc).and_then(|&f| variable.dato(&t.filas[f][v]));
    // una entrevista sin ningún código aún no se ha codificado: no dice que un código falte
    let codificadas = codificadas(&recortes);
    let con_dato: BTreeSet<i64> = filas.keys().copied().filter(|d| dato(*d).is_some()).collect();
    let docs: BTreeSet<i64> = con_dato.intersection(&codificadas).copied().collect();
    let por_numero = variable.tipo() == Tipo::Numerica;
    let mut grupos: BTreeMap<&str, usize> = BTreeMap::new();
    if !por_numero {
        docs.iter().filter_map(|d| dato(*d)).for_each(|g| *grupos.entry(g).or_default() += 1);
    }
    let media = |d: &BTreeSet<i64>| {
        let x: Vec<f64> = d.iter().filter_map(|d| dato(*d)?.parse().ok()).collect();
        (!x.is_empty()).then(|| json!({"n": x.len(), "media": x.iter().sum::<f64>() / x.len() as f64}))
    };
    let mut salen = vec![];
    for c in codigos::codigos(con)? {
        let rama = codigos::rama(con, c.id)?;
        let suyos: Vec<&codigos::Recorte> = recortes.iter().filter(|r| docs.contains(&r.doc_id) && r.codigos.iter().any(|x| rama.contains(x))).collect();
        if suyos.is_empty() {
            continue;
        }
        let con_el: BTreeSet<i64> = suyos.iter().map(|r| r.doc_id).collect();
        let cita = |r: &codigos::Recorte| json!({"doc": r.doc_id, "caso": t.casos.de.get(&r.doc_id), "titulo": r.titulo, "pagina": r.pagina, "texto": r.texto.chars().take(400).collect::<String>()});
        let mut x = json!({"id": c.id, "nombre": c.nombre, "color": c.color, "padre": c.padre_id, "documentos": con_el.len(), "recortes": suyos.len()});
        if por_numero {
            x["con"] = json!(media(&con_el));
            x["sin"] = json!(media(&docs.difference(&con_el).copied().collect()));
            x["citas"] = json!(suyos.iter().take(3).map(|r| cita(r)).collect::<Vec<_>>());
        } else {
            x["grupos"] = grupos
                .iter()
                .map(|(g, n)| {
                    let aqui: Vec<_> = suyos.iter().filter(|r| dato(r.doc_id) == Some(g)).collect();
                    let d: BTreeSet<i64> = aqui.iter().map(|r| r.doc_id).collect();
                    json!({"valor": g, "de": n, "documentos": d.len(), "recortes": aqui.len(), "citas": aqui.iter().take(2).map(|r| cita(r)).collect::<Vec<_>>()})
                })
                .collect();
        }
        salen.push(x);
    }
    Ok(json!({"por": por, "titulo": variable.titulo(), "numerica": por_numero, "documentos": docs.len(), "sin_caso": propios(con)?.len() - con_dato.len(), "sin_codificar": con_dato.len() - docs.len(),
              "grupos": grupos.iter().map(|(g, n)| json!({"valor": g, "nombre": variable.valores.get(*g).map_or(*g, String::as_str), "documentos": n})).collect::<Vec<_>>(), "codigos": salen}))
}

/// Las variables sacadas de los códigos, y las calculadas con ellas: dicen qué puso cada cual en cada entrevista.
fn de_codigos(t: &Tabla) -> Vec<usize> {
    let mut v: Vec<usize> = (0..t.variables.len()).filter(|&i| t.variables[i].receta.as_ref().is_some_and(|r| r.como == "codigo")).collect();
    loop {
        let sale = |i: usize| t.variables[i].receta.as_ref().is_some_and(|r| r.como != "codigo" && r.de.iter().any(|d| v.iter().any(|&j| t.variables[j].nombre == *d)));
        let Some(i) = (0..t.variables.len()).find(|i| !v.contains(i) && sale(*i)) else { return v };
        v.push(i);
    }
}

/// ¿Mira la tabla alguien que codifica una entrevista a ciegas? Solo lo saben las conexiones de `equipos::mirada`.
fn a_ciegas(con: &Connection) -> rusqlite::Result<bool> {
    Ok(con.prepare_cached("SELECT 1 FROM sqlite_temp_master WHERE name='codifico_a_ciegas'")?.exists([])? && con.prepare_cached("SELECT 1 FROM temp.codifico_a_ciegas")?.exists([])?)
}

/// A quien codifica una entrevista a ciegas, esas variables le llegan vacías. Enteras, y no solo su fila: qué caso es cada
/// entrevista lo puede cambiar cualquiera.
pub fn tapar(con: &Connection, t: &mut Tabla) -> rusqlite::Result<()> {
    if a_ciegas(con)? {
        for i in de_codigos(t) {
            t.filas.iter_mut().for_each(|f| f[i].clear());
        }
    }
    Ok(())
}

/// Un análisis hecho con esas variables vacías quedaría mal para todo el equipo.
pub fn exige_verlas(con: &Connection, t: &Tabla, usadas: &[String]) -> Res<()> {
    if a_ciegas(con)? && de_codigos(t).iter().any(|&i| usadas.contains(&t.variables[i].nombre)) {
        return Err(malo("Estás codificando una entrevista a ciegas: las variables sacadas de los códigos se ven cuando comparéis las dos codificaciones."));
    }
    Ok(())
}

/// Cada código pasa a ser una variable: 1 si la entrevista de esa persona lo tiene, 0 si no, y vacío si no hay entrevista o
/// todavía no se ha codificado.
pub fn a_variables(con: &Connection, t: &mut Tabla, codigos: &[i64]) -> Res<Vec<String>> {
    let filas = filas_de(t)?;
    if codigos.is_empty() || filas.is_empty() {
        return Err(malo("Elige algún código y une al menos una entrevista con su caso."));
    }
    let recortes = codigos::recortes(con, &Filtro { ambito: "propios".into(), ..Default::default() })?;
    let codificadas = codificadas(&recortes);
    if !filas.keys().any(|d| codificadas.contains(d)) {
        return Err(malo("Ninguna de las entrevistas unidas a un caso está codificada todavía."));
    }
    let todos = codigos::codigos(con)?;
    let mut nuevas = vec![];
    for c in todos.iter().filter(|c| codigos.contains(&c.id)) {
        let rama = codigos::rama(con, c.id)?;
        let mut columna = vec![String::new(); t.filas.len()];
        for (doc, &f) in filas.iter().filter(|(d, _)| codificadas.contains(d)) {
            let si = recortes.iter().any(|r| r.doc_id == *doc && r.codigos.iter().any(|x| rama.contains(x)));
            // dos entrevistas de la misma persona: basta con que esté en una
            columna[f] = if si || columna[f] == "1" { "1" } else { "0" }.into();
        }
        let valores = BTreeMap::from([("0".into(), "No aparece".into()), ("1".into(), "Aparece".into())]);
        let receta = crear::Receta { como: "codigo".into(), de: vec![c.nombre.clone()], ..Default::default() };
        nuevas.push(crear::poner(t, &format!("cod_{}", c.nombre), &format!("Código: {}", c.nombre), Tipo::Nominal, valores, receta, columna)?);
    }
    Ok(nuevas)
}
