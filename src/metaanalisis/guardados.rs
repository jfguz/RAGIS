//! Metaanálisis guardados: se empiezan con los datos de una matriz y la persona completa y corrige cada cifra.
use super::*;
use crate::matriz;
use crate::util::{ahora, no_existe};
use rusqlite::{params, Connection, OptionalExtension};

mod r;
pub use r::{guion, guion_r};

pub const MEDIDAS: &[&str] = &["r", "smd", "md", "or", "rr", "hr", "generico"];

pub fn listar(con: &Connection) -> Res<Vec<Value>> {
    Ok(con
        .prepare("SELECT id, nombre, medida, estudios, modificado FROM metaanalisis ORDER BY modificado DESC, id DESC")?
        .query_map([], |r| {
            let n = serde_json::from_str::<Vec<Value>>(&r.get::<_, String>(3)?).map(|v| v.len()).unwrap_or(0);
            Ok(json!({"id": r.get::<_, i64>(0)?, "nombre": r.get::<_, String>(1)?, "medida": r.get::<_, String>(2)?, "estudios": n, "modificado": r.get::<_, i64>(4)?}))
        })?
        .collect::<Result<_, _>>()?)
}

pub fn leer(con: &Connection, id: i64) -> Res<Entrada> {
    let [titulo, medida, e, m, grupo, moderador]: [String; 6] =
        con.query_row("SELECT nombre, medida, estudios, metodo, grupo, moderador FROM metaanalisis WHERE id=?", [id], |r| Ok([r.get(0)?, r.get(1)?, r.get(2)?, r.get(3)?, r.get(4)?, r.get(5)?])).optional()?.ok_or_else(|| no_existe("Ese metaanálisis ya no existe."))?;
    Ok(Entrada { medida, titulo, estudios: serde_json::from_str(&e).unwrap_or_default(), metodo: Metodo::desde_id(&m), grupo, moderador })
}

pub fn guardar(con: &Connection, id: Option<i64>, e: &Entrada) -> Res<i64> {
    let nombre = e.titulo.trim();
    if nombre.is_empty() || nombre.chars().count() > 200 {
        return Err(malo("Ponle un nombre (200 caracteres como mucho)."));
    }
    if !MEDIDAS.contains(&e.medida.as_str()) {
        return Err(malo("Elige qué medida se combina."));
    }
    if e.estudios.len() > 500 {
        return Err(malo("Como mucho 500 estudios."));
    }
    let (grupo, moderador) = (e.grupo.trim(), e.moderador.trim());
    if [grupo, moderador].iter().any(|x| x.chars().count() > 80) {
        return Err(malo("El nombre de lo que se compara es demasiado largo (80 caracteres como mucho)."));
    }
    let v = serde_json::to_string(&e.estudios).unwrap_or_default();
    Ok(match id {
        Some(i) => {
            if con.execute("UPDATE metaanalisis SET nombre=?, medida=?, estudios=?, metodo=?, grupo=?, moderador=?, modificado=? WHERE id=?", params![nombre, e.medida, v, e.metodo.id(), grupo, moderador, ahora(), i])? == 0 {
                return Err(no_existe("Ese metaanálisis ya no existe."));
            }
            i
        }
        None => {
            con.execute("INSERT INTO metaanalisis(nombre, medida, estudios, metodo, grupo, moderador, creado, modificado) VALUES (?1,?2,?3,?4,?5,?6,?7,?7)", params![nombre, e.medida, v, e.metodo.id(), grupo, moderador, ahora()])?;
            con.last_insert_rowid()
        }
    })
}

/// Un título para comparar: sin mayúsculas, tildes ni signos.
fn sin_signos(t: &str) -> String {
    crate::texto::normalizar(t).chars().filter(|c| c.is_alphanumeric()).collect()
}

/// Las publicaciones que en una revisión se unieron como un mismo estudio (el preprint y el artículo, dos entregas de los mismos
/// datos) y aquí entran por separado. El registro de la revisión y el documento se reconocen por el DOI o por el título.
pub fn mismo_estudio(con: &Connection, e: &Entrada) -> Res<Vec<String>> {
    let entran: Vec<(usize, i64)> = e.estudios.iter().enumerate().filter(|(_, s)| efecto(&e.medida, s).is_ok()).filter_map(|(i, s)| Some((i, s.doc_id?))).collect();
    if entran.len() < 2 {
        return Ok(vec![]);
    }
    let unidos: Vec<(String, String, i64)> = con
        .prepare("SELECT doi, titulo, coalesce(estudio_de, id) FROM registros WHERE duplicado_de IS NULL AND (estudio_de IS NOT NULL OR id IN (SELECT estudio_de FROM registros))")?
        .query_map([], |r| Ok((r.get::<_, String>(0)?.to_lowercase(), sin_signos(&r.get::<_, String>(1)?), r.get(2)?)))?
        .collect::<Result<_, _>>()?;
    let mut por: std::collections::BTreeMap<i64, Vec<usize>> = Default::default();
    for (i, doc) in entran {
        let Some((doi, titulo)) = con.query_row("SELECT doi, titulo FROM documentos WHERE id=?", [doc], |r| Ok((r.get::<_, String>(0)?.to_lowercase(), sin_signos(&r.get::<_, String>(1)?)))).optional()? else { continue };
        if let Some(u) = unidos.iter().find(|u| (!doi.is_empty() && u.0 == doi) || (!titulo.is_empty() && u.1 == titulo)) {
            por.entry(u.2).or_default().push(i);
        }
    }
    let distintos = |v: &[usize]| v.iter().any(|&i| e.estudios[i].doc_id != e.estudios[v[0]].doc_id);
    Ok(por.values().filter(|v| distintos(v)).map(|v| format!("En tu revisión dijiste que son el mismo estudio: {}. Sus personas cuentan más de una vez: deja una publicación.", avisos::nombres(e, v))).collect())
}

/// La cifra de una celda, si es la única: con dos («45 de 50») no se sabe cuál vale y la pone la persona.
fn sola(t: &str) -> Option<f64> {
    let v = crate::juez::cifras(t, false);
    let [c] = v.as_slice() else { return None };
    let antes = t.split_once(c.escrita.as_str()).map_or("", |x| x.0);
    let resta = antes.strip_suffix(['-', '−', '–']).is_some_and(|x| x.is_empty() || x.ends_with([' ', '=']));
    c.valor().map(|x| if resta { -x } else { x })
}

/// Las cifras de cada grupo de un ensayo, si la matriz lleva sus columnas (plantilla «Ensayos»). Completas valen más que el efecto
/// suelto: se sabe de qué resultado son y se puede repetir la cuenta.
fn por_grupos(s: &mut Estudio, medida: &str, celda: impl Fn(&str) -> (String, String, Option<i64>)) {
    let cifra = |c: &str| sola(&celda(c).0);
    let (n1, n2) = (cifra("p_e_n1"), cifra("p_e_n2"));
    let completas = match medida {
        "smd" | "md" => {
            (s.n1, s.m1, s.de1) = (n1, cifra("p_e_m1"), cifra("p_e_de1"));
            (s.n2, s.m2, s.de2) = (n2, cifra("p_e_m2"), cifra("p_e_de2"));
            let todas = [s.n1, s.m1, s.de1, s.n2, s.m2, s.de2].iter().all(Option::is_some);
            if todas {
                (s.d, s.corregida) = (None, false);
            }
            todas.then_some("p_e_m1")
        }
        "or" | "rr" => {
            // con el suceso y sin él; si son más que el grupo, algo se leyó mal
            let tabla = |c: &str, n: Option<f64>| cifra(c).zip(n).filter(|(x, n)| x <= n).map(|(x, n)| (x, n - x));
            match (tabla("p_e_s1", n1), tabla("p_e_s2", n2)) {
                (Some((a, b)), Some((c, d))) => {
                    (s.a, s.b, s.c, s.d2) = (Some(a), Some(b), Some(c), Some(d));
                    (s.estimacion, s.li, s.ls) = (None, None, None);
                    Some("p_e_s1")
                }
                _ => None,
            }
        }
        _ => None,
    };
    if let Some(c) = completas {
        (_, s.cita, s.pagina) = celda(c);
    }
}

/// Un estudio por fila de la matriz, con lo que se pueda leer de su tamaño del efecto y su muestra. Lo que falta, falta:
/// se completa a mano mirando el artículo.
pub fn de_matriz(con: &Connection, id: i64, medida: &str, documentos: &[i64]) -> Res<Vec<Estudio>> {
    let m = matriz::completa(con, id)?;
    let mut v = vec![];
    for f in m["filas"].as_array().into_iter().flatten() {
        let doc = f["id"].as_i64().unwrap_or(0);
        if !documentos.is_empty() && !documentos.contains(&doc) {
            continue;
        }
        let celda = |c: &str| {
            let x = &f["celdas"][c];
            (x["valor"].as_str().unwrap_or("").to_string(), x["cita"].as_str().unwrap_or("").to_string(), x["pagina"].as_i64())
        };
        let (texto, cita, pagina) = celda("efecto");
        let e = matriz::efecto(&texto);
        let n = matriz::primer_numero(&celda("n").0);
        let mut s = Estudio { nombre: crate::mapa::citas::cita(f["autores"].as_str().unwrap_or(""), f["anio"].as_i64(), f["titulo"].as_str().unwrap_or("")), doc_id: Some(doc), pagina, cita, ..Default::default() };
        match (medida, e.medida.to_lowercase().as_str()) {
            ("r", "r") => (s.r, s.n) = (e.r, n),
            ("r", _) => s.n = n,
            ("smd", m @ ("d" | "g")) => (s.d, s.corregida) = (e.valor, m == "g"),
            (a @ ("or" | "rr" | "hr"), b) if a == b => {
                s.estimacion = e.valor;
                (s.li, s.ls) = (e.intervalo.map(|x| x.0), e.intervalo.map(|x| x.1));
            }
            ("generico", x) if !x.is_empty() => {
                s.estimacion = e.valor;
                (s.li, s.ls) = (e.intervalo.map(|x| x.0), e.intervalo.map(|x| x.1));
            }
            _ => {}
        }
        por_grupos(&mut s, medida, celda);
        v.push(s);
    }
    Ok(v)
}
