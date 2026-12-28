//! Lo que falta por hacer en la biblioteca. Es lo que enseña Inicio: cada punto lleva a la vista donde se resuelve.

use crate::util::{no_existe, Res};
use crate::formatos::Referencia;
use crate::{biblioteca, matriz, revision};
use rusqlite::{params, Connection, Row};
use serde_json::{json, Value};

/// Datos propios que no coinciden con los que la agencia registró para ese DOI. Queda anotado hasta que se decide.
pub fn anotar_diferencias(con: &Connection, id: i64, diferencias: &[String], oficial: Option<&Referencia>) -> rusqlite::Result<()> {
    // un subtítulo de más o de menos no merece un aviso; el año o el primer autor sí
    let serias = diferencias.iter().any(|d| d.starts_with("año") || d.starts_with("primer autor"));
    let v = match oficial {
        Some(o) if serias => json!({"diferencias": diferencias, "oficial": o}).to_string(),
        _ => String::new(),
    };
    con.execute("UPDATE documentos SET diferencias=? WHERE id=?", params![v, id])?;
    Ok(())
}

/// Los autores de una ficha, si los da una base que registra el apellido aparte: las que dan el nombre entero no sirven para
/// decir que los de aquí están mal.
pub fn autores_seguros(ficha: &Value) -> Option<&str> {
    let base = ficha["procedencia"]["autores"].as_str().or(ficha["fuentes"][0].as_str())?;
    ficha["autores"].as_str().filter(|a| !a.trim().is_empty() && matches!(base, "Crossref" | "PubMed" | "Europe PMC" | "DataCite"))
}

/// El año, el DOI y los autores que da la ficha traída de las bases, si no son los de aquí y es la misma obra. Son los que
/// salen en la cita.
/// Vacío si la persona ya dijo que se queda con los suyos.
pub fn otra_cita(d: &biblioteca::Documento, ficha: &Value, diferencias: &Value) -> Option<Value> {
    if crate::literatura::fusion::similitud(&d.titulo, ficha["titulo"].as_str().unwrap_or("")) < 0.85 {
        return None;
    }
    let anio = ficha["anio"].as_i64().filter(|a| Some(*a) != d.anio);
    let doi = ficha["doi"].as_str().filter(|x| d.doi.is_empty() && !x.is_empty());
    let autores = autores_seguros(ficha).filter(|a| crate::literatura::verificar::otros_apellidos(&d.autores, a));
    // lo que ya se decidió antes de mirar también los autores trae solo dos datos
    let dejado = |v: &Vec<Value>| v.first() == Some(&json!(anio)) && v.get(1) == Some(&json!(doi)) && v.get(2).unwrap_or(&Value::Null) == &json!(autores);
    if (anio.is_none() && doi.is_none() && autores.is_none()) || diferencias["dejado"].as_array().is_some_and(dejado) {
        return None;
    }
    let base = |campo: &str| ficha["procedencia"][campo].as_str().or(ficha["fuentes"][0].as_str()).unwrap_or("Crossref").to_string();
    Some(json!({"anio": anio, "doi": doi, "autores": autores, "base": base(if anio.is_some() { "anio" } else if doi.is_some() { "doi" } else { "autores" })}))
}

/// Las obras que saldrían en una lista de referencias con un año, un DOI o unos autores distintos de los de su registro.
pub fn al_citar(con: &Connection, ids: Option<&[i64]>) -> Res<Vec<Value>> {
    let mut v = vec![];
    for d in biblioteca::listar(con, &Default::default())?.into_iter().filter(|d| ids.is_none_or(|i| i.contains(&d.id))) {
        let (f, x): (String, String) = con.query_row("SELECT ficha, diferencias FROM documentos WHERE id=?", [d.id], |r| Ok((r.get(0)?, r.get(1)?)))?;
        let de = |t: &str| serde_json::from_str::<Value>(t).unwrap_or(Value::Null);
        let (f, x) = (de(&f), de(&x));
        // lo que ya se avisó al comprobar su DOI y sigue sin decidir también cuenta
        let anio = x["oficial"]["anio"].as_i64().filter(|a| Some(*a) != d.anio);
        let autores = x["oficial"]["autores"].as_str().filter(|a| crate::literatura::verificar::otros_apellidos(&d.autores, a));
        let sin_decidir = (anio.is_some() || autores.is_some()).then(|| json!({"anio": anio, "doi": null, "autores": autores, "base": "Crossref"}));
        if let Some(mut o) = sin_decidir.or_else(|| otra_cita(&d, &f, &x)) {
            (o["id"], o["cita"]) = (json!(d.id), json!(crate::mapa::citas::cita(d.firma(), d.anio, &d.titulo)));
            v.push(o);
        }
    }
    Ok(v)
}

/// Lo que le falta a una obra para que su referencia salga completa. La interfaz le pone palabras.
fn le_falta(d: &biblioteca::Documento) -> Vec<&'static str> {
    let r = biblioteca::a_referencia(d);
    let vacio = |t: &str| t.trim().is_empty();
    let mut v = vec![];
    let mut mirar = |falta: bool, que: &'static str| if falta { v.push(que) };
    mirar(vacio(r.firma()), "autor");
    mirar(r.anio.is_none() && !r.en_prensa(), "anio");
    match r.tipo.as_str() {
        "chapter" => {
            mirar(vacio(&r.revista), "libro");
            mirar(vacio(&r.libro.editores), "editores");
            mirar(vacio(r.casa()), "editorial");
            mirar(vacio(&r.paginas), "paginas");
        }
        "conference" => mirar(vacio(&r.revista), "congreso"),
        "book" | "report" => mirar(vacio(r.casa()), "editorial"),
        "thesis" => mirar(vacio(&r.revista), "universidad"),
        _ => mirar(vacio(&r.revista), "revista"),
    }
    v
}

/// Lo que conviene mirar antes de entregar una lista de referencias: lo de `al_citar` y lo que falta en cada obra.
pub fn al_exportar(con: &Connection, ids: Option<&[i64]>) -> Res<Vec<Value>> {
    let mut v = al_citar(con, ids)?;
    for d in biblioteca::listar(con, &Default::default())?.into_iter().filter(|d| ids.is_none_or(|i| i.contains(&d.id))) {
        let falta = le_falta(&d);
        if falta.is_empty() {
            continue;
        }
        match v.iter_mut().find(|x| x["id"] == d.id) {
            Some(x) => x["falta"] = json!(falta),
            None => v.push(json!({"id": d.id, "cita": crate::mapa::citas::cita(d.firma(), d.anio, &d.titulo), "falta": falta})),
        }
    }
    Ok(v)
}

/// Los documentos en los que se apoya «Mi investigación».
pub fn de_la_tesis(con: &Connection) -> rusqlite::Result<Vec<i64>> {
    con.prepare(
        "SELECT CAST(ref AS INTEGER) FROM tesis_evidencia WHERE tipo='documento'
         UNION SELECT r.doc_id FROM tesis_evidencia e JOIN recortes r ON r.id=CAST(e.ref AS INTEGER) WHERE e.tipo='recorte'
         UNION SELECT i.doc_id FROM tesis_evidencia e JOIN ideas i ON i.id=CAST(e.ref AS INTEGER) WHERE e.tipo='idea'
         UNION SELECT j.value FROM tesis_evidencia e JOIN preguntas p ON p.id=e.ref, json_tree(p.fuentes) j WHERE e.tipo='pregunta' AND j.key='doc_id'",
    )?
    .query_map([], |r| r.get(0))?
    .collect()
}

/// Resuelve las diferencias: copia los datos oficiales o deja los propios. En los dos casos el aviso desaparece.
pub fn resolver_diferencias(con: &Connection, id: i64, usar: bool) -> Res<biblioteca::Documento> {
    let (txt, f): (String, String) = con.query_row("SELECT diferencias, ficha FROM documentos WHERE id=?", [id], |r| Ok((r.get(0)?, r.get(1)?))).map_err(|_| no_existe("No existe ese documento."))?;
    let v: Value = serde_json::from_str(&txt).unwrap_or(Value::Null);
    if let (true, Ok(o)) = (usar, serde_json::from_value::<Referencia>(v["oficial"].clone())) {
        let si = |t: String| Some(t).filter(|x| !x.trim().is_empty());
        let c = biblioteca::Cambios {
            titulo: si(o.titulo), autores: si(o.autores), anio: o.anio.map(Some), revista: si(o.revista),
            volumen: si(o.volumen), numero: si(o.numero), paginas: si(o.paginas),
            editores: si(o.libro.editores), editorial: si(o.libro.editorial), edicion: si(o.libro.edicion), lugar: si(o.libro.lugar), genero: si(o.libro.genero), traductores: si(o.libro.traductores), anio_original: si(o.libro.anio_original), ..Default::default()
        };
        biblioteca::actualizar(con, id, &c)?;
    }
    con.execute("UPDATE documentos SET diferencias='' WHERE id=?", [id])?;
    // lo que diga su ficha: se copia, o se apunta que se prefirió lo propio
    let d = biblioteca::obtener(con, id)?;
    if let Some(o) = otra_cita(&d, &serde_json::from_str(&f).unwrap_or(Value::Null), &Value::Null) {
        if usar {
            biblioteca::actualizar(con, id, &biblioteca::Cambios { anio: o["anio"].as_i64().map(Some), doi: o["doi"].as_str().map(String::from), autores: o["autores"].as_str().map(String::from), ..Default::default() })?;
        } else {
            con.execute("UPDATE documentos SET diferencias=? WHERE id=?", params![json!({"dejado": [o["anio"], o["doi"], o["autores"]]}).to_string(), id])?;
        }
    }
    if usar {
        // los datos que se acaban de copiar son los del registro de ese DOI: queda comprobado
        con.execute("UPDATE documentos SET doi_estado='verificado', doi_comprobado=? WHERE id=? AND doi<>''", params![crate::util::ahora(), id])?;
    }
    biblioteca::obtener(con, id)
}

fn ficha(r: &Row) -> rusqlite::Result<Value> {
    Ok(json!({"id": r.get::<_, i64>(0)?, "titulo": r.get::<_, String>(1)?, "autores": r.get::<_, String>(2)?, "anio": r.get::<_, Option<i64>>(3)?}))
}

/// Referencias cuyo año o cuyo primer autor no son los del registro oficial, con lo que dice cada uno.
pub fn distintos(con: &Connection) -> rusqlite::Result<Vec<Value>> {
    con.prepare("SELECT id, titulo, autores, anio, diferencias FROM documentos WHERE diferencias LIKE '%\"oficial\"%' ORDER BY titulo")?
        .query_map([], |r| {
            let mut v = ficha(r)?;
            let d: Value = serde_json::from_str(&r.get::<_, String>(4)?).unwrap_or(Value::Null);
            v["diferencias"] = d["diferencias"].clone();
            v["oficial"] = d["oficial"].clone();
            Ok(v)
        })?
        .collect()
}

pub fn todo(con: &Connection) -> Res<Value> {
    let lista = |cond: &str| -> rusqlite::Result<Vec<Value>> {
        let mut st = con.prepare(&format!("SELECT id, titulo, autores, anio FROM documentos WHERE propio=0 AND {cond} ORDER BY titulo"))?;
        let v = st.query_map([], ficha)?.collect();
        v
    };
    let n = |sql: &str| con.query_row(sql, [], |r| r.get::<_, i64>(0));
    let sin_original: usize = con
        .prepare("SELECT original(archivo) FROM documentos WHERE tipo='texto' AND propio=0")?
        .query_map([], |r| r.get::<_, String>(0))?
        .filter_map(Result::ok)
        .filter(|a| a.is_empty() || !std::path::Path::new(a).is_file())
        .count();
    let mut revisiones = vec![];
    for r in revision::listar(con)? {
        let (ta, ft) = (&r["prisma"]["pendientes_ta"], &r["prisma"]["pendientes_ft"]);
        if ta.as_i64() > Some(0) || ft.as_i64() > Some(0) {
            revisiones.push(json!({"id": r["revision"]["id"], "nombre": r["revision"]["nombre"], "pendientes_ta": ta, "pendientes_ft": ft}));
        }
    }
    let matrices: Vec<Value> = matriz::listar(con)?
        .into_iter()
        .filter(|m| m["hechas"].as_i64() < m["celdas"].as_i64() || m["por_revisar"].as_i64() > Some(0))
        .collect();
    Ok(json!({
        "retractados": lista("retractado<>0")?,
        "doi_mal": lista("doi_estado IN ('no_existe','discrepante')")?,
        "distintos": distintos(con)?,
        "por_revisar": lista("meta_estado='revisar'")?,
        "sin_identificador": n("SELECT count(*) FROM documentos WHERE propio=0 AND doi='' AND otro_id=''")?,
        "doi_sin_comprobar": n("SELECT count(*) FROM documentos WHERE doi<>'' AND doi_estado IN ('','sin_comprobar')")?,
        "sin_texto": n("SELECT count(*) FROM documentos WHERE tipo='referencia'")?,
        "sin_texto_con_doi": n("SELECT count(*) FROM documentos WHERE tipo='referencia' AND doi<>''")?,
        "sin_original": sin_original,
        "revisiones": revisiones,
        "matrices": matrices,
    }))
}

#[cfg(test)]
mod pruebas {
    use super::*;
    use std::collections::BTreeSet;

    #[test]
    fn diferencias_y_pendientes() {
        let con = crate::db::de_prueba("pendientes");
        let r = |t: &str, a: i64, doi: &str| Referencia { titulo: t.into(), autores: "Frankl, V.".into(), anio: Some(a), doi: doi.into(), ..Default::default() };
        let id = match biblioteca::guardar_referencia(&con, &r("El hombre en busca de sentido", 2023, "10.1/a"), "manual").unwrap() {
            biblioteca::Resultado::Nuevo { id, .. } => id,
            x => panic!("{x:?}"),
        };
        let oficial = Referencia { revista: "Logos".into(), ..r("El hombre en busca de sentido", 2026, "10.1/a") };
        anotar_diferencias(&con, id, &["título: casi igual".into()], Some(&oficial)).unwrap();
        assert_eq!(todo(&con).unwrap()["distintos"], json!([]), "un título casi igual no es un pendiente");
        anotar_diferencias(&con, id, &["año: 2023 en tu referencia, 2026 en el registro".into()], Some(&oficial)).unwrap();
        let p = todo(&con).unwrap();
        assert_eq!((p["distintos"][0]["oficial"]["anio"].as_i64(), p["sin_texto_con_doi"].as_i64(), p["doi_sin_comprobar"].as_i64()), (Some(2026), Some(1), Some(1)));
        let d = resolver_diferencias(&con, id, true).unwrap();
        assert_eq!((d.anio, d.revista.as_str()), (Some(2026), "Logos"));
        assert_eq!(todo(&con).unwrap()["distintos"], json!([]));
    }

    #[test]
    fn a_un_capitulo_sin_editores_se_le_echan_en_falta() {
        let con = crate::db::de_prueba("falta");
        let cap = Referencia { titulo: "Un capítulo".into(), autores: "Uno, Ana".into(), anio: Some(2014), revista: "El libro".into(), paginas: "4-9".into(), tipo: "chapter".into(), ..Default::default() };
        let libro = crate::formatos::Libro { editores: "Dos, Eva".into(), editorial: "Casa".into(), ..Default::default() };
        biblioteca::guardar_referencia(&con, &cap, "x").unwrap();
        assert_eq!(al_exportar(&con, None).unwrap()[0]["falta"], json!(["editores", "editorial"]));
        // la misma obra con más datos completa lo que faltaba
        biblioteca::guardar_referencia(&con, &Referencia { libro, ..cap }, "x").unwrap();
        assert!(al_exportar(&con, None).unwrap().is_empty());
        let d = biblioteca::listar(&con, &Default::default()).unwrap().remove(0);
        assert_eq!((d.libro.editores.as_str(), d.libro.editorial.as_str()), ("Dos, Eva", "Casa"));
        let d = biblioteca::actualizar(&con, d.id, &biblioteca::Cambios { clase: Some("report".into()), edicion: Some(" 3 ".into()), ..Default::default() }).unwrap();
        let era = |a: &str| biblioteca::actualizar(&con, d.id, &biblioteca::Cambios { anio_original: Some(a.into()), ..Default::default() });
        assert!(era("-0398").is_err(), "un año con signo no dice cuál es");
        assert_eq!(era("398 a. C.").unwrap().libro.anio_original, "398 a. C.");
        era("").unwrap();
        assert_eq!((d.clase.as_str(), d.libro.edicion.as_str(), d.libro.editores.as_str()), ("report", "3", "Dos, Eva"));
    }

    /// El año que sale en la cita y el DOI que falta se dicen hasta que se decide, también al exportar.
    #[test]
    fn la_cita_no_sale_con_otro_anio_sin_avisar() {
        let con = crate::db::de_prueba("otra-cita");
        let guardar = |t: &str| match biblioteca::guardar_referencia(&con, &Referencia { titulo: t.into(), autores: "Sias, R.; Turtle, H.".into(), anio: Some(2016), ..Default::default() }, "x").unwrap() {
            biblioteca::Resultado::Nuevo { id, .. } => id,
            x => panic!("{x:?}"),
        };
        let (a, b, c) = (guardar("Life purpose and health"), guardar("Meaning and work"), guardar("Otra obra distinta"));
        let ficha = json!({"titulo": "Life purpose and health.", "anio": 2025, "doi": "10.1/x", "fuentes": ["Crossref"]}).to_string();
        con.execute("UPDATE documentos SET ficha=? WHERE id IN (?,?)", params![ficha, a, c]).unwrap();
        con.execute("UPDATE documentos SET ficha=? WHERE id=?", params![json!({"titulo": "Meaning and work", "anio": 2020, "fuentes": ["PubMed"]}).to_string(), b]).unwrap();
        let v = al_citar(&con, None).unwrap();
        assert_eq!(v.iter().map(|x| x["id"].as_i64().unwrap()).collect::<BTreeSet<_>>(), BTreeSet::from([a, b]), "la ficha de otra obra no cuenta: {v:?}");
        assert_eq!(al_citar(&con, Some(&[b])).unwrap()[0]["cita"], "Sias & Turtle, 2016");
        // con los de la base: año y DOI; con los míos: no se vuelve a preguntar
        let d = resolver_diferencias(&con, a, true).unwrap();
        assert_eq!((d.anio, d.doi.as_str(), d.doi_estado.as_str()), (Some(2025), "10.1/x", "verificado"));
        assert_eq!(resolver_diferencias(&con, b, false).unwrap().anio, Some(2016));
        assert!(al_citar(&con, None).unwrap().is_empty());
        // el apellido que da quien registra el DOI; el de una base que da el nombre entero no cuenta
        let firma = |base: &str, a: &str| json!({"titulo": "Otra obra distinta", "anio": 2016, "autores": a, "fuentes": ["OpenAlex", base], "procedencia": {"autores": base}}).to_string();
        let poner = |f: String| con.execute("UPDATE documentos SET ficha=?, diferencias='' WHERE id=?", params![f, c]).unwrap();
        for (base, a, avisa) in [("OpenAlex", "Hermoso Sias, R.; Turtle, H.", false), ("Crossref", "Sias, Rosa; Turtle, H. J.", false), ("Crossref", "Sias, R.", false), ("Crossref", "Sias, R.; van Turtle, H.", false), ("Crossref", "Sias, R.; Paz Turtle, H.", true)] {
            poner(firma(base, a));
            assert_eq!(al_citar(&con, None).unwrap().len(), avisa as usize, "{base}: {a}");
        }
        assert_eq!(resolver_diferencias(&con, c, true).unwrap().autores, "Sias, R.; Paz Turtle, H.");
        poner(firma("PubMed", "Turtle, S."));
        assert_eq!(al_citar(&con, None).unwrap()[0]["autores"], "Turtle, S.");
        resolver_diferencias(&con, c, false).unwrap();
        assert!(al_citar(&con, None).unwrap().is_empty());
        assert_eq!(todo(&con).unwrap()["distintos"], json!([]));
    }
}
