//! Historia de un concepto: qué obras lo tratan, en orden de año, con la frase donde mejor lo explican y cuánto las
//! citan las demás. Entran también las obras que la biblioteca cita y no tiene.
use super::citas;
use crate::texto;
use crate::util::{malo, Res};
use rusqlite::Connection;
use serde_json::{json, Value};
use std::collections::{BTreeMap, HashMap, HashSet};

/// Expresiones con que un texto define algo.
const DEFINE: &[&str] = &["se define como", "se defini", "definido como", "definida como", "se entiende por", "se entiende como", "se refiere a", "hace referencia a", "consiste en", "se concibe", "concepto de", "is defined as", "was defined as", "are defined as",
    "defined as", "refers to", "refer to", "conceptualized as", "conceptualised as", "is conceived", "has been described as", "can be understood as", "is understood as", "definition of", "the concept of", "construct of", "definen", "define como", "defines", "define "];

/// La frase que mejor explica el concepto: la que lo define; si no, la primera que lo menciona.
fn mejor_frase(t: &str, conceptos: &[String]) -> Option<(i32, String)> {
    texto::frases(t)
        .into_iter()
        .filter_map(|f| {
            let n = texto::normalizar(&f);
            let largo = f.chars().count();
            if !conceptos.iter().any(|c| n.contains(c.as_str())) || !(40..=700).contains(&largo) || f.contains('|') {
                return None;
            }
            let define = DEFINE.iter().find_map(|d| n.find(d).map(|i| (i, d)));
            // «X is defined as»: el concepto y la definición, cerca
            let cerca = define.is_some_and(|(i, d)| conceptos.iter().any(|c| n.match_indices(c.as_str()).any(|(j, _)| j.abs_diff(i) < 60 + d.len())));
            Some((if cerca { 3 } else if define.is_some() { 1 } else { 0 }, f))
        })
        .rev()
        .max_by_key(|x| x.0)
}

pub fn historia(con: &Connection, consulta: &str) -> Res<Value> {
    let conceptos: Vec<String> = consulta.split([',', ';', '\n']).map(|x| texto::normalizar(x).split_whitespace().collect::<Vec<_>>().join(" ")).filter(|x| x.chars().count() >= 3).take(8).collect();
    if conceptos.is_empty() {
        return Err(malo("Escribe un concepto. Puedes poner varias formas separadas por comas: «sentido de la vida, meaning in life»."));
    }
    let red = citas::red(con)?;
    let mut recibidas: HashMap<i64, usize> = HashMap::new();
    red.aristas.iter().for_each(|a| *recibidas.entry(a.b).or_default() += 1);
    // documentos que lo llevan en el título o el resumen, o que lo mencionan varias veces en el texto
    let fts = conceptos.iter().map(|c| format!("\"{}\"", c.replace('"', ""))).collect::<Vec<_>>().join(" OR ");
    let mut pasajes: BTreeMap<i64, Vec<(i64, i64, String, String)>> = BTreeMap::new();
    let mut st = con.prepare("SELECT p.doc_id, p.id, coalesce(p.pagina,0), p.seccion, p.texto FROM pasajes_fts f JOIN pasajes p ON p.id=f.rowid JOIN documentos d ON d.id=p.doc_id WHERE pasajes_fts MATCH ? AND d.propio=0 ORDER BY p.doc_id, p.orden")?;
    for f in st.query_map([fts], |r| Ok((r.get::<_, i64>(0)?, (r.get(1)?, r.get(2)?, r.get::<_, String>(3)?, r.get::<_, String>(4)?))))? {
        let (d, p) = f?;
        if p.2 != "Referencias" {
            pasajes.entry(d).or_default().push(p);
        }
    }
    let mut st = con.prepare("SELECT id, titulo, autores, anio, tipo='texto', resumen, revista FROM documentos WHERE propio=0")?;
    let mut hitos: Vec<Value> = vec![];
    let mut suyos: HashSet<i64> = HashSet::new();
    let filas = st.query_map([], |r| Ok((r.get::<_, i64>(0)?, r.get::<_, String>(1)?, r.get::<_, String>(2)?, r.get::<_, Option<i64>>(3)?, r.get::<_, bool>(4)?, r.get::<_, String>(5)?, r.get::<_, String>(6)?)))?;
    for f in filas {
        let (id, titulo, autores, anio, con_texto, resumen, revista) = f?;
        let menciona = |t: &str| { let n = texto::normalizar(t); conceptos.iter().any(|c| n.contains(c.as_str())) };
        let ps = pasajes.get(&id).map(Vec::as_slice).unwrap_or(&[]);
        let central = menciona(&titulo) || menciona(&resumen);
        if !central && ps.len() < 3 {
            continue;
        }
        suyos.insert(id);
        let mut frase: Option<(i32, String, i64)> = None;
        for (_, pagina, seccion, t) in ps {
            if let Some((p, f)) = mejor_frase(t, &conceptos) {
                // donde se explica un concepto es en la introducción o el marco teórico
                let p = p * 2 + i32::from(p > 0 && matches!(seccion.as_str(), "Introducción" | "Marco teórico" | "Resumen"));
                if frase.as_ref().is_none_or(|x| p > x.0) {
                    frase = Some((p, f, *pagina));
                }
            }
        }
        let frase = frase.or_else(|| mejor_frase(&resumen, &conceptos).map(|(p, f)| (p, f, 0)));
        hitos.push(json!({"id": id, "titulo": titulo, "cita": citas::cita(&autores, anio, &titulo), "anio": anio, "revista": revista, "con_texto": con_texto, "central": central, "menciones": ps.len(),
            "citada": recibidas.get(&id).copied().unwrap_or(0), "frase": frase.as_ref().map(|f| f.1.trim()), "pagina": frase.as_ref().map(|f| f.2).filter(|p| *p > 0), "define": frase.is_some_and(|f| f.0 >= 6)}));
    }
    // las que no se tienen: las que citan al menos dos de esos documentos y llevan el concepto en el título, o las cita la mayoría
    let muchas = 5.max(suyos.len() * 15 / 100);
    let mut faltan: Vec<Value> = red
        .faltan
        .iter()
        .filter_map(|f| {
            let n = f.citada_por.iter().filter(|d| suyos.contains(d)).count();
            let t = texto::normalizar(&f.titulo);
            (n >= 2 && conceptos.iter().any(|c| t.contains(c.as_str())) || n >= muchas).then(|| json!({"falta": true, "doi": f.doi, "titulo": f.titulo, "cita": format!("{}, {}", f.autor, f.anio.map(|a| a.to_string()).unwrap_or("s. f.".into())), "autor": f.autor, "anio": f.anio, "revista": f.revista, "citada": n}))
        })
        .take(40)
        .collect();
    let en_total = hitos.len();
    hitos.append(&mut faltan);
    hitos.sort_by_key(|h| (h["anio"].as_i64().unwrap_or(9999), std::cmp::Reverse(h["citada"].as_u64().unwrap_or(0))));
    Ok(json!({"conceptos": conceptos, "documentos": en_total, "hitos": hitos, "con_red": !red.aristas.is_empty()}))
}

#[cfg(test)]
mod pruebas {
    use super::*;
    use rusqlite::params;

    #[test]
    fn ordena_por_anio_y_elige_la_definicion() {
        let con = crate::db::de_prueba("historia");
        for (id, t, a) in [(1, "Meaning in life today", 2020), (2, "The will to meaning in life", 1969), (3, "Otra cosa", 2001)] {
            con.execute("INSERT INTO documentos(id,tipo,titulo,autores,anio,creado,modificado) VALUES (?,'texto',?,'Uno, A.',?,0,0)", params![id, t, a]).unwrap();
        }
        con.execute("INSERT INTO pasajes(doc_id,orden,pagina,seccion,texto) VALUES (1,0,2,'Introducción','Many people care about meaning in life across cultures. Meaning in life is defined as the sense made of one''s existence. It matters.')", []).unwrap();
        con.execute("INSERT INTO pasajes(doc_id,orden,pagina,seccion,texto) VALUES (3,0,2,'Discusión','Una mención suelta de meaning in life que no basta para entrar aquí.')", []).unwrap();
        let v = historia(&con, "sentido de la vida, Meaning in Life").unwrap();
        let h = v["hitos"].as_array().unwrap();
        assert_eq!(h.iter().map(|x| x["id"].as_i64().unwrap()).collect::<Vec<_>>(), [2, 1]);
        assert_eq!((h[1]["frase"].as_str().unwrap(), h[1]["pagina"].as_i64(), h[1]["define"].as_bool()), ("Meaning in life is defined as the sense made of one's existence.", Some(2), Some(true)));
        assert!(historia(&con, " , ").is_err());
    }
}
