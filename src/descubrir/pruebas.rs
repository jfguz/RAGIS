use super::coleccion::{self, Nuevas};
use super::puntuar::*;
use super::tablas::*;
use super::Obra;
use std::collections::{HashMap, HashSet};

fn obra(id: &str, citas: i64, refs: &[&str]) -> Obra {
    let mut o = Obra { id: id.into(), citas, refs: refs.iter().map(|x| x.to_string()).collect(), ..Default::default() };
    (o.referencia.titulo, o.referencia.anio) = (format!("Obra {id}"), Some(2020));
    o
}
fn mapa(v: Vec<Obra>) -> HashMap<String, Obra> {
    v.into_iter().map(|o| (o.id.clone(), o)).collect()
}
fn semilla(id: &str, refs: &[&str]) -> Semilla {
    Semilla { id: id.into(), refs: refs.iter().map(|x| x.to_string()).collect(), citan: Lista::default(), junto: None }
}
fn de<'a>(v: &'a [Sugerencia], id: &str) -> &'a Sugerencia {
    v.iter().find(|s| s.id == id).unwrap_or_else(|| panic!("falta {id}"))
}

/// A y B son las semillas. X se cita con las dos en C1 y con A en C2; Y solo con A en C2; Z comparte R1 y R2 con ellas.
fn ejemplo() -> (Vec<Semilla>, HashMap<String, Obra>) {
    let obras = mapa(vec![obra("C1", 1, &["A", "B", "X"]), obra("C2", 1, &["A", "X", "Y"]), obra("X", 10, &["R1"]), obra("Y", 10, &[]), obra("Z", 0, &["R1", "R2"]), obra("R1", 50, &[]), obra("R2", 50, &[])]);
    (vec![semilla("A", &["R1", "R2"]), semilla("B", &["R1"])], obras)
}

#[test]
fn cada_motivo_lleva_sus_cuentas() {
    let (s, o) = ejemplo();
    let v = ordenar(&s, &o, &HashSet::new());
    let x = &de(&v, "X").motivos;
    assert_eq!((&x.junto_a, &x.comparte_con, x.compartidas), (&vec![(0, 2), (1, 1)], &vec![(0, 1), (1, 1)], 1), "X: con A en C1 y C2, con B en C1; y comparte R1 con las dos");
    assert_eq!(de(&v, "C1").motivos.cita_a, [0, 1]);
    assert_eq!(de(&v, "R1").motivos.la_citan, [0, 1]);
    assert_eq!((de(&v, "Z").motivos.comparte_con.as_slice(), de(&v, "Z").motivos.compartidas), (&[(0, 2), (1, 1)][..], 2));
    assert!(!v.iter().any(|s| s.id == "A" || s.id == "B"), "una semilla no se sugiere");
    assert!(de(&v, "X").puntos > de(&v, "Y").puntos, "lo cercano a las dos va delante");
    let otra: Vec<String> = ordenar(&s, &o, &HashSet::new()).into_iter().map(|s| s.id).collect();
    assert_eq!(v.iter().map(|s| s.id.clone()).collect::<Vec<_>>(), otra, "siempre el mismo orden");
}

#[test]
fn lo_descartado_ni_sale_ni_une() {
    let (s, o) = ejemplo();
    let v = ordenar(&s, &o, &HashSet::from(["C1".to_string()]));
    assert!(!v.iter().any(|s| s.id == "C1"));
    assert_eq!(de(&v, "X").motivos.junto_a, [(0, 1)], "sin C1, X ya no se cita junto a B");
}

#[test]
fn con_muchas_citas_valen_las_cuentas_de_openalex() {
    let (mut s, mut o) = ejemplo();
    s[0].citan = Lista { total: 900, ids: vec!["C1".into(), "C2".into()], ..Default::default() };
    s[0].junto = Some(Lista { total: 900, cuentas: vec![("X".into(), 300), ("Y".into(), 1)], ..Default::default() });
    let v = ordenar(&s, &o, &HashSet::new());
    assert_eq!(de(&v, "X").motivos.junto_a, [(0, 300), (1, 1)]);
    // lo que aportaba un descartado se resta
    let v = ordenar(&s, &o, &HashSet::from(["C2".to_string()]));
    assert_eq!(de(&v, "X").motivos.junto_a, [(0, 299), (1, 1)]);
    assert!(!v.iter().any(|s| s.id == "Y"), "Y solo se citaba con A en C2");
    // el total de citas pesa, pero poco: cien veces más citas no llegan a dividir por tres
    o.get_mut("X").unwrap().citas = 1000;
    let mucho = de(&ordenar(&s, &o, &HashSet::new()), "X").puntos;
    o.get_mut("X").unwrap().citas = 10;
    let poco = de(&ordenar(&s, &o, &HashSet::new()), "X").puntos;
    assert!(poco > mucho && poco < mucho * 3.0, "{poco} {mucho}");
}

#[test]
fn no_se_repite_la_misma_obra() {
    let con = |id: &str, doi: &str, titulo: &str| { let mut o = obra(id, 0, &["A"]); (o.referencia.doi, o.referencia.titulo) = (doi.into(), titulo.into()); o };
    let o = mapa(vec![con("W1", "10.1/a", "El mismo título"), con("W2", "10.1/a", "Otro título"), con("W3", "", "El  mismo TÍTULO"), con("W4", "10.1/b", "El mismo título"), con("W5", "", "La semilla"), con("W6", "10.1/s", "x")]);
    let v = ordenar(&[semilla("A", &[])], &o, &HashSet::new());
    let q: Vec<String> = sin_repetidas(v, &o, &[("10.1/s".into(), por_titulo("La semilla", Some(2020)))]).into_iter().map(|s| s.id).collect();
    assert_eq!(q, ["W1", "W4"], "el mismo DOI, el mismo título sin DOI y las semillas sobran; dos DOI distintos son dos obras");
}

fn base() -> rusqlite::Connection {
    let con = crate::db::de_prueba("descubrir");
    for (id, t, doi, otro, propio) in [(1, "Con DOI", "10.5/uno", "", 0), (2, "Con PMID", "", "pmid:77", 0), (3, "Un libro", "", "isbn:978", 0), (4, "Entrevista de Ana", "", "", 1), (5, "Un arXiv", "", "arxiv:2101.00001", 0)] {
        con.execute("INSERT INTO documentos(id,tipo,titulo,autores,anio,doi,otro_id,propio,creado,modificado) VALUES (?,'texto',?,'Uno, A.',2020,?,?,?,0,0)", rusqlite::params![id, t, doi, otro, propio]).unwrap();
    }
    con
}

#[test]
fn semillas_de_la_biblioteca_y_por_doi() {
    let con = base();
    let id = coleccion::crear(&con, " Mi tema ").unwrap();
    let n = coleccion::sembrar(&con, id, &Nuevas { documentos: vec![1, 2, 3, 4, 5, 99], ..Default::default() }).unwrap();
    assert_eq!(n, 4, "una entrevista no es una semilla");
    let f = coleccion::semillas(&con, id).unwrap();
    assert_eq!(f.iter().map(|x| (x.clave.as_str(), x.estado.as_str())).collect::<Vec<_>>(), [("doi:10.5/uno", ""), ("pmid:77", ""), ("doc:3", "sin_id"), ("doi:10.48550/arxiv.2101.00001", "")]);
    // el mismo por su DOI no se repite, y uno nuevo que está en la biblioteca trae su título
    assert_eq!(coleccion::sembrar(&con, id, &Nuevas { dois: "https://doi.org/10.5/UNO, 10.1234/otro".into(), ..Default::default() }).unwrap(), 1);
    assert!(coleccion::sembrar(&con, id, &Nuevas { dois: "nada".into(), ..Default::default() }).is_err());
    assert!(coleccion::sembrar(&con, 999, &Nuevas::default()).is_err());
    let muchos: String = (0..101).map(|i| format!("10.1234/x{i} ")).collect();
    assert!(coleccion::sembrar(&con, id, &Nuevas { dois: muchos, ..Default::default() }).is_err());
    assert!(coleccion::crear(&con, " ").is_err());
    coleccion::renombrar(&con, id, "Otro nombre").unwrap();
    assert_eq!(coleccion::listar(&con).unwrap()[0]["nombre"], "Otro nombre");
    coleccion::quitar_semilla(&con, id, f[0].id).unwrap();
    assert!(coleccion::quitar_semilla(&con, id, f[0].id).is_err());
    coleccion::borrar(&con, id).unwrap();
    assert!(coleccion::borrar(&con, id).is_err() && coleccion::ver(&con, id).is_err());
    assert_eq!(con.query_row("SELECT count(*) FROM descubrir_semillas", [], |r| r.get::<_, i64>(0)).unwrap(), 0);
}

#[test]
fn las_de_crossref_se_reconocen_en_openalex() {
    let mut con = base();
    let id = coleccion::crear(&con, "x").unwrap();
    coleccion::sembrar(&con, id, &Nuevas { documentos: vec![1], dois: "10.5555/dos".into(), ..Default::default() }).unwrap();
    let f = coleccion::semillas(&con, id).unwrap();
    // una semilla se conoce por Crossref (cita un DOI) y la otra por OpenAlex (cita la misma obra con su identificador)
    let mut comun = obra("W9", 3, &[]);
    comun.referencia.doi = "10.5/comun".into();
    let mut misma = obra("doi:10.5/comun", 0, &[]);
    misma.referencia.doi = "10.5/comun".into();
    guardar_obras(&mut con, &[comun, misma]).unwrap();
    coleccion::anotar_semilla(&mut con, id, &f[0], Some(&obra("doi:10.5/uno", 0, &["doi:10.5/comun"])), "crossref").unwrap();
    coleccion::anotar_semilla(&mut con, id, &f[1], Some(&obra("W2", 0, &["W9"])), "ok").unwrap();
    let v = coleccion::ver(&con, id).unwrap();
    assert_eq!(v["obras"].as_array().unwrap().len(), 1, "{v}");
    assert_eq!((v["obras"][0]["obra"].as_str(), &v["obras"][0]["motivos"]["la_citan"]), (Some("W9"), &serde_json::json!([0, 1])));
    // lo descartado se ve, y vuelve
    let o = leer_obras(&con, [&"W9".to_string()]).unwrap().remove("W9").unwrap();
    coleccion::descartar(&con, id, &o).unwrap();
    let v = coleccion::ver(&con, id).unwrap();
    assert_eq!((v["obras"].as_array().unwrap().len(), v["descartadas"].as_i64()), (0, Some(1)));
    assert_eq!(coleccion::descartadas(&con, id).unwrap()[0].1.referencia.titulo, "Obra W9");
    coleccion::recuperar(&con, id, "W9").unwrap();
    assert!(coleccion::recuperar(&con, id, "W9").is_err());
    assert_eq!(coleccion::ver(&con, id).unwrap()["obras"].as_array().unwrap().len(), 1);
}

#[test]
fn guarda_y_lee_lo_consultado() {
    let mut con = base();
    let mut o = obra("W1", 4, &["W2", "W3"]);
    (o.idioma, o.abierto, o.clase) = ("es".into(), true, "review".into());
    guardar_obras(&mut con, &[o.clone(), Obra::default()]).unwrap();
    let l = leer_obras(&con, [&"W1".to_string(), &"W8".to_string()]).unwrap();
    assert_eq!((l.len(), l["W1"].refs.len(), l["W1"].idioma.as_str(), l["W1"].referencia.titulo.as_str(), l["W1"].clase.as_str()), (1, 2, "es", "Obra W1", "review"));
    assert_eq!(sin_guardar(&con, &["W1".into(), "W8".into()]).unwrap(), ["W8"]);
    let lista = Lista { total: 7, ids: vec!["W1".into()], cuentas: vec![("W2".into(), 5), ("doi:10.1/a:b".into(), 2)], fecha: 0 };
    guardar_lista(&con, "puente:3:W1", &lista).unwrap();
    let leida = leer_lista(&con, "puente:3:W1").unwrap().unwrap();
    assert_eq!((leida.total, &leida.ids, &leida.cuentas), (7, &lista.ids, &lista.cuentas));
    olvidar_lista(&con, 33).unwrap();
    assert!(leer_lista(&con, "puente:3:W1").unwrap().is_some());
    olvidar_lista(&con, 3).unwrap();
    assert!(leer_lista(&con, "puente:3:W1").unwrap().is_none());
}
