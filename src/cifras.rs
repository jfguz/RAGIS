//! La biblioteca en cifras: de qué años, revistas y autores es lo que se está leyendo. Para describir el corpus en un trabajo
//! y para ver sus sesgos (todo reciente, todo de una revista, casi nada leído).
use crate::texto;
use crate::util::{ahora, fecha, Res};
use rusqlite::Connection;
use serde_json::{json, Value};
use std::collections::HashMap;

struct Doc {
    tipo: String,
    autores: String,
    anio: Option<i64>,
    revista: String,
    clase: String,
    etiquetas: String,
    lectura: String,
    doi_estado: String,
    doi: String,
    retractado: bool,
}

/// Cuenta por clave normalizada y devuelve los `n` primeros con la forma en que más se escriben.
fn ranking(cosas: impl Iterator<Item = (String, String)>, n: usize) -> Vec<Value> {
    let mut m: HashMap<String, HashMap<String, usize>> = HashMap::new();
    for (clave, forma) in cosas {
        *m.entry(clave).or_default().entry(forma).or_default() += 1;
    }
    let mut v: Vec<(usize, String)> = m.into_values().map(|formas| (formas.values().sum(), formas.into_iter().max_by(|a, b| a.1.cmp(&b.1).then(a.0.len().cmp(&b.0.len())).then(b.0.cmp(&a.0))).map(|x| x.0).unwrap_or_default())).collect();
    v.sort_by(|a, b| b.0.cmp(&a.0).then(a.1.cmp(&b.1)));
    v.into_iter().take(n).map(|(n, nombre)| json!({"nombre": nombre, "n": n})).collect()
}

/// «Steger, Michael F.» y «Steger, M.» son la misma persona: apellido e inicial.
fn clave_autor(a: &str) -> Option<String> {
    let (apellido, nombre) = a.split_once(',').unwrap_or((a, ""));
    let ap = texto::normalizar(apellido.trim());
    (!ap.is_empty()).then(|| format!("{ap}|{}", texto::normalizar(nombre.trim()).chars().next().map(String::from).unwrap_or_default()))
}

pub fn calcular(con: &Connection, etiqueta: &str, tipo: &str) -> Res<Value> {
    let buscada = texto::normalizar(etiqueta);
    let ds: Vec<Doc> = con
        .prepare("SELECT tipo, autores, anio, revista, clase, etiquetas, lectura, doi_estado, doi, retractado FROM documentos WHERE propio=0")?
        .query_map([], |r| Ok(Doc { tipo: r.get(0)?, autores: r.get(1)?, anio: r.get(2)?, revista: r.get(3)?, clase: r.get(4)?, etiquetas: r.get(5)?, lectura: r.get(6)?, doi_estado: r.get(7)?, doi: r.get(8)?, retractado: r.get(9)? }))?
        .collect::<Result<Vec<_>, _>>()?
        .into_iter()
        .filter(|d| (tipo.is_empty() || d.tipo == tipo) && (buscada.is_empty() || d.etiquetas.split(',').any(|e| texto::normalizar(e.trim()) == buscada)))
        .collect();
    let mut anios: Vec<i64> = ds.iter().filter_map(|d| d.anio).collect();
    anios.sort();
    let este: i64 = fecha(ahora())[..4].parse().unwrap_or(2026);
    let desde = |n: i64| anios.iter().filter(|a| **a > este - n).count();
    let mut por_anio: Vec<Value> = vec![];
    if let (Some(a), Some(b)) = (anios.first(), anios.last()) {
        por_anio = (*a..=*b).map(|y| json!({"anio": y, "n": anios.iter().filter(|x| **x == y).count()})).collect();
    }
    let cuenta = |f: &dyn Fn(&Doc) -> bool| ds.iter().filter(|d| f(d)).count();
    let repartir = |f: &dyn Fn(&Doc) -> String| ranking(ds.iter().map(|d| (f(d), f(d))), 20);
    // mediana con un número par: la media de los dos del centro, sin decimales
    let mediana = anios.get(anios.len() / 2).map(|b| (anios[(anios.len() - 1) / 2] + b) / 2);
    Ok(json!({
        "total": ds.len(), "con_texto": cuenta(&|d| d.tipo == "texto"), "con_anio": anios.len(),
        "primero": anios.first(), "ultimo": anios.last(), "mediana": mediana, "este": este,
        "cinco": desde(5), "diez": desde(10), "por_anio": por_anio,
        "con_doi": cuenta(&|d| !d.doi.is_empty()), "doi_comprobado": cuenta(&|d| d.doi_estado == "verificado"), "retractados": cuenta(&|d| d.retractado),
        "leidos": cuenta(&|d| d.lectura == "leido" || d.lectura == "citado"),
        "lectura": repartir(&|d| d.lectura.clone()), "clases": repartir(&|d| d.clase.clone()),
        "revistas": ranking(ds.iter().filter(|d| !d.revista.trim().is_empty()).map(|d| (texto::normalizar(d.revista.trim()).replace(" & ", " and "), d.revista.trim().to_string())), 12),
        "autores": ranking(ds.iter().flat_map(|d| d.autores.split(';').filter_map(|a| Some((clave_autor(a)?, a.trim().to_string())))), 12),
        "etiquetas": ranking(ds.iter().flat_map(|d| d.etiquetas.split(',').map(str::trim).filter(|e| !e.is_empty()).map(|e| (texto::normalizar(e), e.to_string()))), 20),
        "sin_revista": cuenta(&|d| d.revista.trim().is_empty()),
    }))
}

#[cfg(test)]
mod pruebas {
    use super::*;

    #[test]
    fn describe_la_biblioteca() {
        let con = crate::db::de_prueba("cifras");
        let y: i64 = fecha(ahora())[..4].parse().unwrap();
        con.execute_batch(&format!(
            "INSERT INTO documentos(tipo,titulo,autores,anio,revista,etiquetas,lectura,propio,creado,modificado) VALUES
             ('texto','A','Steger, Michael F.; Oishi, S.',2006,'Personality & Individual Differences','sentido','leido',0,0,0),
             ('texto','B','Steger, M.',{y},'personality and individual differences','Sentido, vejez','',0,0,0),
             ('referencia','C','Frankl, V. E.',{},'','','citado',0,0,0),
             ('texto','Mío','Yo',2026,'','','',1,0,0);",
            y - 5
        ))
        .unwrap();
        let c = calcular(&con, "", "").unwrap();
        assert_eq!((c["total"].as_u64(), c["cinco"].as_u64(), c["diez"].as_u64(), c["leidos"].as_u64(), c["mediana"].as_i64()), (Some(3), Some(1), Some(2), Some(2), Some(y - 5)));
        assert_eq!(c["autores"][0], json!({"nombre": "Steger, Michael F.", "n": 2}));
        assert_eq!((c["revistas"].as_array().unwrap().len(), c["revistas"][0]["n"].as_u64()), (1, Some(2)));
        assert_eq!(c["por_anio"].as_array().unwrap().len() as i64, y - 2006 + 1);
        assert_eq!(calcular(&con, "sentido", "").unwrap()["total"], 2);
        assert_eq!(calcular(&con, "nada", "").unwrap()["mediana"], Value::Null);
    }
}
