//! De dónde salió cada registro: qué base, qué se buscó, qué día y cuántos resultados había. Es lo que pide PRISMA-S.
use crate::util::{ahora, malo, no_existe, Res};
use crate::word::Bloque;
use rusqlite::{params, Connection};
use serde::{Deserialize, Serialize};

#[derive(Serialize, Deserialize, Clone, Default, Debug)]
#[serde(default)]
pub struct Importacion {
    pub id: i64,
    /// Scopus, PubMed, «Listas de referencias»…
    pub base: String,
    /// «bases» (bases de datos y registros de estudios) | «otros» (listas de referencias, webs, contactos, colección propia)
    pub via: String,
    pub archivo: String,
    /// La cadena tal como se escribió o se envió.
    pub consulta: String,
    pub filtros: String,
    /// Día de la búsqueda (AAAA-MM-DD).
    pub fecha: String,
    /// Cuántos resultados daba la base, aunque no se trajeran todos.
    pub resultados: Option<i64>,
    pub creada: i64,
    #[serde(skip_deserializing)]
    pub traidos: i64,
    #[serde(skip_deserializing)]
    pub duplicados: i64,
}

impl Importacion {
    pub fn de(base: &str) -> Importacion {
        Importacion { base: base.into(), via: if base == "Biblioteca" { "otros" } else { "bases" }.into(), ..Default::default() }
    }

    fn limpia(&self) -> Res<Importacion> {
        let corto = |s: &str, n: usize| s.trim().chars().take(n).collect::<String>();
        let base = corto(&self.base, 80);
        if base.is_empty() {
            return Err(malo("Di de qué base o de dónde salen los registros."));
        }
        let fecha = self.fecha.trim();
        if !fecha.is_empty() && !(fecha.len() == 10 && fecha.chars().enumerate().all(|(i, c)| if i == 4 || i == 7 { c == '-' } else { c.is_ascii_digit() })) {
            return Err(malo("La fecha de la búsqueda no es válida."));
        }
        Ok(Importacion {
            base,
            via: if self.via == "otros" { "otros" } else { "bases" }.into(),
            archivo: corto(&self.archivo, 200),
            consulta: corto(&cadena(&self.consulta), 20_000),
            filtros: corto(&self.filtros, 1000),
            fecha: fecha.into(),
            resultados: self.resultados.filter(|n| *n >= 0),
            ..self.clone()
        })
    }
}

pub fn crear(con: &Connection, rev: i64, i: &Importacion) -> Res<i64> {
    let i = i.limpia()?;
    con.execute(
        "INSERT INTO importaciones(revision_id, base, via, archivo, consulta, filtros, fecha, resultados, creada) VALUES (?,?,?,?,?,?,?,?,?)",
        params![rev, i.base, i.via, i.archivo, i.consulta, i.filtros, i.fecha, i.resultados, ahora()],
    )?;
    Ok(con.last_insert_rowid())
}

pub fn listar(con: &Connection, rev: i64) -> Res<Vec<Importacion>> {
    Ok(con
        .prepare(
            "SELECT i.id, base, via, archivo, consulta, filtros, fecha, resultados, creada, count(r.id), count(r.duplicado_de)
             FROM importaciones i LEFT JOIN registros r ON r.importacion_id=i.id WHERE i.revision_id=? GROUP BY i.id ORDER BY i.id",
        )?
        .query_map([rev], |r| {
            Ok(Importacion {
                id: r.get(0)?,
                base: r.get(1)?,
                via: r.get(2)?,
                archivo: r.get(3)?,
                consulta: r.get(4)?,
                filtros: r.get(5)?,
                fecha: r.get(6)?,
                resultados: r.get(7)?,
                creada: r.get(8)?,
                traidos: r.get(9)?,
                duplicados: r.get(10)?,
            })
        })?
        .collect::<Result<_, _>>()?)
}

pub fn cambiar(con: &mut Connection, id: i64, i: &Importacion) -> Res<()> {
    let i = i.limpia()?;
    let tx = con.transaction()?;
    let n = tx.execute(
        "UPDATE importaciones SET base=?, via=?, consulta=?, filtros=?, fecha=?, resultados=? WHERE id=?",
        params![i.base, i.via, i.consulta, i.filtros, i.fecha, i.resultados, id],
    )?;
    if n == 0 {
        return Err(no_existe("No existe esa importación."));
    }
    tx.execute("UPDATE registros SET fuente=? WHERE importacion_id=?", params![i.base, id])?;
    tx.commit()?;
    Ok(())
}

/// Quita lo que se trajo de una vez. Si algo de otra base era duplicado de un registro que se va, pasa a contar él, con las
/// decisiones que tuviera el que se va. Devuelve cuántos se quitan.
pub fn deshacer(con: &mut Connection, id: i64) -> Res<usize> {
    let tx = con.transaction()?;
    if tx.query_row("SELECT count(*) FROM importaciones WHERE id=?", [id], |r| r.get::<_, i64>(0))? == 0 {
        return Err(no_existe("No existe esa importación."));
    }
    let herederos: Vec<(i64, i64)> = tx
        .prepare(
            "SELECT o.id, min(d.id) FROM registros o JOIN registros d ON d.duplicado_de=o.id
             WHERE o.importacion_id=?1 AND (d.importacion_id IS NULL OR d.importacion_id<>?1) GROUP BY o.id",
        )?
        .query_map([id], |r| Ok((r.get(0)?, r.get(1)?)))?
        .collect::<Result<_, _>>()?;
    for (viejo, nuevo) in herederos {
        tx.execute(
            "UPDATE registros SET (decision_ta, razon_ta, quien_ta, decision_ft, razon_ft, quien_ft, estudio_de)=(SELECT decision_ta, razon_ta, quien_ta, decision_ft, razon_ft, quien_ft, estudio_de FROM registros WHERE id=?1), duplicado_de=NULL WHERE id=?2",
            [viejo, nuevo],
        )?;
        tx.execute("UPDATE registros SET duplicado_de=?2 WHERE duplicado_de=?1", [viejo, nuevo])?;
        tx.execute("UPDATE registros SET estudio_de=?2 WHERE estudio_de=?1", [viejo, nuevo])?;
        tx.execute("UPDATE OR IGNORE decisiones SET registro_id=?2 WHERE registro_id=?1", [viejo, nuevo])?;
        tx.execute("UPDATE OR IGNORE sesgo_juicios SET registro_id=?2 WHERE registro_id=?1", [viejo, nuevo])?;
        tx.execute("UPDATE OR IGNORE sesgo_segundos SET registro_id=?2 WHERE registro_id=?1", [viejo, nuevo])?;
    }
    tx.execute("UPDATE registros SET estudio_de=NULL WHERE estudio_de IN (SELECT id FROM registros WHERE importacion_id=?)", [id])?;
    let n = tx.execute("DELETE FROM registros WHERE importacion_id=?", [id])?;
    tx.execute("DELETE FROM importaciones WHERE id=?", [id])?;
    tx.commit()?;
    Ok(n)
}

/// Las revisiones de antes: una importación por cada base, y cada obra hallada en varias pasa a contar en todas.
pub fn migrar(con: &Connection) -> rusqlite::Result<()> {
    let tx = con.unchecked_transaction()?;
    pasar(&tx)?;
    tx.commit()
}

fn pasar(con: &Connection) -> rusqlite::Result<()> {
    let varias: Vec<(i64, String)> =
        con.prepare("SELECT id, fuente FROM registros WHERE importacion_id IS NULL AND fuente LIKE '% + %'")?.query_map([], |r| Ok((r.get(0)?, r.get(1)?)))?.collect::<Result<_, _>>()?;
    for (id, fuente) in varias {
        for (i, base) in fuente.split(" + ").map(str::trim).enumerate() {
            if i == 0 {
                con.execute("UPDATE registros SET fuente=? WHERE id=?", params![base, id])?;
            } else {
                con.execute(
                    "INSERT INTO registros(revision_id, titulo, autores, anio, doi, revista, resumen, fuente, clave, duplicado_de, creado, mas)
                     SELECT revision_id, titulo, autores, anio, doi, revista, resumen, ?2, clave, coalesce(duplicado_de, id), creado, mas FROM registros WHERE id=?1",
                    params![id, base],
                )?;
            }
        }
    }
    let grupos: Vec<(i64, String, i64)> = con
        .prepare("SELECT revision_id, fuente, min(creado) FROM registros WHERE importacion_id IS NULL GROUP BY 1, 2 ORDER BY 1, 3")?
        .query_map([], |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?)))?
        .collect::<Result<_, _>>()?;
    for (rev, fuente, creada) in grupos {
        // «RIS: archivo.ris»: no se sabe la base; se deja el formato, y se puede corregir
        let (base, archivo) = fuente.split_once(": ").filter(|(f, _)| ["RIS", "BibTeX"].contains(f)).unwrap_or((if fuente.is_empty() { "Sin fuente" } else { &fuente }, ""));
        let i = Importacion::de(base);
        // la búsqueda con la que se trajo, si se guardó
        let busqueda = con
            .prepare("SELECT fuentes, filtros, creada FROM estrategias WHERE revision_id=? ORDER BY id DESC")?
            .query_map([rev], |r| Ok((r.get::<_, String>(0)?, r.get::<_, String>(1)?, r.get::<_, i64>(2)?)))?
            .filter_map(Result::ok)
            .find_map(|(f, filtros, dia)| {
                let v: serde_json::Value = serde_json::from_str(&f).ok()?;
                let x = v.as_array()?.iter().find(|x| x["nombre"] == base)?.clone();
                Some((cadena(x["consulta_enviada"].as_str().unwrap_or("")), filtros_texto(&serde_json::from_str(&filtros).unwrap_or_default()), crate::util::fecha(dia), x["total"].as_i64()))
            })
            .unwrap_or_default();
        con.execute(
            "INSERT INTO importaciones(revision_id, base, via, archivo, consulta, filtros, fecha, resultados, creada) VALUES (?,?,?,?,?,?,?,?,?)",
            params![rev, i.base, i.via, archivo, busqueda.0, busqueda.1, busqueda.2, busqueda.3, creada],
        )?;
        let id = con.last_insert_rowid();
        con.execute("UPDATE registros SET importacion_id=?, fuente=? WHERE revision_id=? AND fuente=? AND importacion_id IS NULL", params![id, base, rev, fuente])?;
    }
    Ok(())
}

/// El anexo de la búsqueda (PRISMA-S): cada base con su fecha, su cadena, sus filtros, cuánto daba y cuánto se trajo.
pub fn documento(v: &[Importacion], revision: &str, en: bool) -> Vec<Bloque> {
    let tr = |es: &str, ing: &str| if en { ing.to_string() } else { es.to_string() };
    let l = |s: &str| crate::word::literal(s);
    let n = |x: Option<i64>| x.map_or("—".into(), |x| x.to_string());
    let filtros = |s: &str| if en { [("desde ", "from "), ("hasta ", "to "), ("solo acceso abierto", "open access only"), ("idiomas:", "languages:"), ("tipo:", "type:"), ("sin filtros", "no filters")].iter().fold(s.to_string(), |s, (a, b)| s.replace(a, b)) } else { s.to_string() };
    let mut sal = vec![Bloque::Titulo(1, l(&format!("{} · {revision}", tr("Búsqueda", "Search"))))];
    for (via, titulo) in [("bases", tr("Bases de datos y registros", "Databases and registers")), ("otros", tr("Otros métodos", "Other methods"))] {
        let de: Vec<&Importacion> = v.iter().filter(|i| i.via == via).collect();
        if de.is_empty() {
            continue;
        }
        let mut filas = vec![vec![tr("Fuente", "Source"), tr("Fecha", "Date"), tr("Resultados", "Results"), tr("Traídos", "Retrieved"), tr("Duplicados", "Duplicates"), tr("Filtros", "Filters")]];
        filas.extend(de.iter().map(|i| vec![l(&i.base), if i.fecha.is_empty() { "—".into() } else { i.fecha.clone() }, n(i.resultados), i.traidos.to_string(), i.duplicados.to_string(), if i.filtros.is_empty() { "—".into() } else { l(&filtros(&i.filtros)) }]));
        sal.extend([Bloque::Titulo(2, titulo), Bloque::Tabla(filas)]);
        for i in de {
            let falta = if i.consulta.is_empty() { tr("Falta la cadena de búsqueda.", "The search string is missing.") } else { String::new() };
            sal.push(Bloque::Parrafo(format!("**{}{}.** {falta}", l(&i.base), if i.fecha.is_empty() { String::new() } else { format!(", {}", i.fecha) }).trim_end().to_string()));
            if !i.consulta.is_empty() {
                sal.push(Bloque::Codigo(i.consulta.clone()));
            }
        }
    }
    sal
}

/// Los filtros de una búsqueda, en palabras.
pub fn filtros_texto(f: &serde_json::Value) -> String {
    let mut p = vec![];
    if let Some(d) = f["desde"].as_i64() {
        p.push(format!("desde {d}"));
    }
    if let Some(h) = f["hasta"].as_i64() {
        p.push(format!("hasta {h}"));
    }
    if f["abierto"].as_bool() == Some(true) {
        p.push("solo acceso abierto".into());
    }
    if let Some(i) = f["idiomas"].as_array().filter(|a| !a.is_empty()) {
        p.push(format!("idiomas: {}", i.iter().filter_map(|x| x.as_str()).collect::<Vec<_>>().join(", ")));
    }
    if let Some(v) = f["paises"].as_array().filter(|a| !a.is_empty()) {
        let region = v.len() == crate::literatura::regional::REGION.len();
        p.push(format!("países: {}", if region { "América Latina y el Caribe".into() } else { v.iter().filter_map(|x| x.as_str()).map(|x| crate::etica::informe::pais(x, false)).collect::<Vec<_>>().join(", ") }));
    }
    if let Some(t) = f["tipo"].as_str().filter(|t| !t.is_empty()) {
        p.push(format!("tipo: {t}"));
    }
    if p.is_empty() { "sin filtros".into() } else { p.join("; ") }
}

/// La búsqueda tal como la recibió la base, sin la dirección ni lo que no es buscar (páginas, orden, formato).
/// Lo que no es una dirección se deja igual: ya es una cadena escrita por una persona.
pub fn cadena(enviada: &str) -> String {
    let uno = |x: &str| -> String {
        let Ok(u) = reqwest::Url::parse(x.trim()) else { return x.trim().to_string() };
        let v: Vec<(String, String)> = u.query_pairs().filter(|(k, _)| matches!(k.split('.').next(), Some("term" | "query" | "search" | "search_query" | "q" | "filter" | "title" | "author"))).map(|(k, v)| (k.into_owned(), v.into_owned())).collect();
        match v.as_slice() {
            // DOAJ lleva la búsqueda en el camino
            [] => {
                let fin = u.path().rsplit('/').next().unwrap_or("").replace('+', "%2B");
                reqwest::Url::parse(&format!("http://x/?q={fin}")).ok().and_then(|u| u.query_pairs().next().map(|(_, v)| v.into_owned())).unwrap_or_default()
            }
            [(_, v)] => v.clone(),
            l => l.iter().map(|(k, v)| format!("{k}: {v}")).collect::<Vec<_>>().join("; "),
        }
    };
    let mut l: Vec<String> = enviada.split(" | ").map(uno).filter(|x| !x.is_empty()).collect();
    l.dedup();
    l.join(" | ")
}

#[cfg(test)]
mod pruebas {
    use super::super::*;
    use super::{cadena, cambiar, deshacer, documento, listar, migrar};

    #[test]
    fn la_cadena_y_no_la_direccion() {
        assert_eq!(cadena("https://eutils.ncbi.nlm.nih.gov/entrez/eutils/esearch.fcgi?db=pubmed&term=%22purpose%20in%20life%22%5Bti%5D%20AND%20mortality%5Bti%5D&retmax=50&sort=relevance"), "\"purpose in life\"[ti] AND mortality[ti]");
        assert_eq!(cadena("https://api.openalex.org/works?search=meaning%20in%20life&filter=from_publication_date:2020-01-01&page=2"), "search: meaning in life; filter: from_publication_date:2020-01-01");
        assert_eq!(cadena("https://doaj.org/api/search/articles/%22purpose%20in%20life%22%20AND%20age?page=1&pageSize=50"), "\"purpose in life\" AND age");
        assert_eq!(cadena("https://a.org/x?query=vida | https://a.org/x?query=life"), "vida | life");
        assert_eq!(cadena("TITLE-ABS-KEY(purpose) AND PUBYEAR > 2010"), "TITLE-ABS-KEY(purpose) AND PUBYEAR > 2010");
    }

    #[test]
    fn cada_base_cuenta_y_se_puede_deshacer() {
        let mut con = crate::db::de_prueba("imp");
        let rev = guardar(&con, &Revision { nombre: "R".into(), ..Default::default() }).unwrap().id;
        let r = |t: &str, doi: &str| Referencia { titulo: t.into(), doi: doi.into(), anio: Some(2020), ..Default::default() };
        let scopus = Importacion { resultados: Some(300), consulta: "TITLE(purpose)".into(), fecha: "2026-12-01".into(), ..Importacion::de("Scopus") };
        assert!(importar_de(&mut con, rev, &[r("Uno", "10.1/a")], &Importacion { fecha: "ayer".into(), ..scopus.clone() }).is_err());
        assert!(importar_de(&mut con, rev, &[r("Uno", "10.1/a")], &Importacion { base: " ".into(), ..scopus.clone() }).is_err());
        let uno = importar_de(&mut con, rev, &[r("Uno", "10.1/a"), r("Dos", "10.1/b")], &scopus).unwrap()["importacion"].as_i64().unwrap();
        importar(&mut con, rev, &[r("Uno", "10.1/a"), r("Tres", "10.1/c")], "PubMed").unwrap();
        let ids = registros(&con, rev, "todos").unwrap();
        decidir(&con, ids[0].id, "ta", "incluir", "").unwrap();
        con.execute("INSERT INTO sesgo_segundos(registro_id, instrumento, dominio, revisor, juicio, fecha) VALUES (?, 'rob2', 'd1', 'Ana', 'bajo', 0)", [ids[0].id]).unwrap();
        let v = listar(&con, rev).unwrap();
        assert_eq!((v[0].traidos, v[0].duplicados, v[1].traidos, v[1].duplicados), (2, 0, 2, 1));
        // al quitar Scopus, «Uno» pasa a ser el de PubMed y conserva la decisión
        assert_eq!(deshacer(&mut con, uno).unwrap(), 2);
        let quedan = registros(&con, rev, "todos").unwrap();
        assert_eq!(quedan.iter().map(|x| (x.titulo.as_str(), x.decision_ta.as_str(), x.fuente.as_str())).collect::<Vec<_>>(), [("Uno", "incluir", "PubMed"), ("Tres", "", "PubMed")]);
        assert_eq!(con.query_row("SELECT registro_id FROM sesgo_segundos", [], |r| r.get::<_, i64>(0)).ok(), Some(quedan[0].id), "y el juicio de la segunda persona");
        assert!(deshacer(&mut con, uno).is_err());
        let pubmed = listar(&con, rev).unwrap()[0].id;
        cambiar(&mut con, pubmed, &Importacion { base: "Embase".into(), ..Default::default() }).unwrap();
        assert!(registros(&con, rev, "todos").unwrap().iter().all(|x| x.fuente == "Embase"));
    }

    #[test]
    fn las_revisiones_de_antes_cuentan_bien() {
        let con = crate::db::de_prueba("imp-migrar");
        let rev = guardar(&con, &Revision { nombre: "R".into(), ..Default::default() }).unwrap().id;
        for (t, f) in [("Uno", "Crossref + OpenAlex + PubMed"), ("Dos", "RIS: a.ris")] {
            con.execute("INSERT INTO registros(revision_id, titulo, fuente, clave, creado) VALUES (?,?,?,'k',1)", params![rev, t, f]).unwrap();
        }
        con.execute("INSERT INTO estrategias(revision_id, consulta, fuentes, creada) VALUES (?, 'q', '[{\"nombre\":\"PubMed\",\"consulta_enviada\":\"term=q\",\"total\":40}]', 86400)", [rev]).unwrap();
        migrar(&con).unwrap();
        migrar(&con).unwrap(); // otra vez no cambia nada
        let p = prisma(&con, rev).unwrap();
        assert_eq!((p.total.identificados, p.total.duplicados, p.total.cribados), (4, 2, 2));
        let v = listar(&con, rev).unwrap();
        assert_eq!(v.len(), 4);
        let pm = v.iter().find(|x| x.base == "PubMed").unwrap();
        assert_eq!((pm.consulta.as_str(), pm.resultados, pm.fecha.as_str()), ("term=q", Some(40), crate::util::fecha(86_400).as_str()));
        assert!(v.iter().any(|x| x.base == "RIS" && x.archivo == "a.ris"));
        let md = crate::word::markdown(&documento(&v, "R", true));
        assert!(md.contains(&format!("| PubMed | {} | 40 | 1 | 1 | no filters |", crate::util::fecha(86_400))) && md.contains("The search string is missing."), "{md}");
    }
}
