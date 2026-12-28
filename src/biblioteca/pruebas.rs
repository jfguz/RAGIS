use super::*;

pub fn base() -> Connection {
    let dir = std::env::temp_dir().join(format!("rr-bib-{}", crate::util::unico()));
    std::fs::create_dir_all(&dir).unwrap();
    let ruta = dir.join("ragis.sqlite");
    crate::db::preparar(&ruta).unwrap();
    crate::db::abrir(&ruta).unwrap()
}

const DOC: &str = "---\ntitle: \"Sentido de vida\"\ndoi: 10.1/ABC\ntags: [Tesis, fuente]\n---\n\n# Resultados\n\nEl sentído de la vida se asocia con mayor bienestar en adultos mayores jubilados de la región.\n\n# Referencias\n\nKrause, N. (2009). Meaning in life and mortality en adultos mayores de varias regiones.";

#[test]
fn texto_referencias_y_duplicados() {
    let mut con = base();
    // primero la referencia (por DOI), después llega el texto: se completa en lugar de duplicarse
    let r = Referencia { titulo: "Sentido de vida".into(), doi: "10.1/abc".into(), autores: "Soler, M.".into(), anio: Some(2025), ..Default::default() };
    let Resultado::Nuevo { id, .. } = guardar_referencia(&con, &r, "doi").unwrap() else { panic!() };
    assert!(matches!(guardar_referencia(&con, &r, "doi").unwrap(), Resultado::Repetido { .. }));
    // lo que falta se completa al volver a traerla; lo que hay no se toca
    let mas = Referencia { revista: "Clínica".into(), autores: "Otra, A.".into(), paginas: "7–7".into(), ..r.clone() };
    assert!(matches!(guardar_referencia(&con, &mas, "ris").unwrap(), Resultado::Completado { pasajes: 0, .. }));
    let d = obtener(&con, id).unwrap();
    assert_eq!((d.autores.as_str(), d.revista.as_str(), d.paginas.as_str()), ("Soler, M.", "Clínica", "7"));
    // mismo título y año, de otras personas: es otra obra
    let otra = Referencia { titulo: "Sentido de vida".into(), autores: "Paz, Ana".into(), anio: Some(2025), ..Default::default() };
    let Resultado::Nuevo { id: aparte, .. } = guardar_referencia(&con, &otra, "x").unwrap() else { panic!() };
    borrar(&con, aparte).unwrap();
    let sin_doi = Referencia { titulo: "Sentído de VIDA!".into(), anio: Some(2025), ..Default::default() };
    assert!(matches!(guardar_referencia(&con, &sin_doi, "x").unwrap(), Resultado::Repetido { .. }));
    // una entrevista con el mismo título no es ese artículo
    con.execute("INSERT INTO documentos(tipo,titulo,propio,creado,modificado) VALUES ('texto','La vida de Rosa',1,0,0)", []).unwrap();
    assert!(matches!(guardar_referencia(&con, &Referencia { titulo: "La vida de Rosa".into(), ..Default::default() }, "x").unwrap(), Resultado::Nuevo { .. }));
    let res = guardar_texto(&mut con, "a.md", DOC, "subida").unwrap();
    assert_eq!(res, Resultado::Completado { id, titulo: "Sentido de vida".into(), pasajes: 1 });
    assert!(matches!(guardar_texto(&mut con, "b.md", DOC, "subida").unwrap(), Resultado::Repetido { .. }));
    let d = obtener(&con, id).unwrap();
    assert_eq!((d.tipo.as_str(), d.autores.as_str(), d.etiquetas.as_str(), d.pasajes), ("texto", "Soler, M.", "fuente, tesis", 1));
    let p = pasajes_de(&con, id).unwrap();
    assert!(!p[0].texto.contains("Krause")); // las referencias no son pasajes
    assert_eq!(listar(&con, &Filtro { etiqueta: "tesis".into(), ..Default::default() }).unwrap().len(), 1);
    assert_eq!(listar(&con, &Filtro { q: "sentido".into(), tipo: "referencia".into(), ..Default::default() }).unwrap().len(), 0);
    let c = Cambios { favorito: Some(true), anio: Some(None), etiquetas: Some("b, A, a".into()), ..Default::default() };
    let d = actualizar(&con, id, &c).unwrap();
    assert!(d.favorito && d.anio.is_none() && d.etiquetas == "a, b");
    assert!(actualizar(&con, id, &Cambios { titulo: Some("  ".into()), ..Default::default() }).is_err());
    borrar(&con, id).unwrap();
    assert_eq!(con.query_row("SELECT count(*) FROM pasajes", [], |r| r.get::<_, i64>(0)).unwrap(), 0);
    assert!(borrar(&con, id).is_err());
}

/// Al saberse que dos fichas son la misma obra, lo que estaba unido a la que desaparece sigue con la otra.
#[test]
fn al_fundir_dos_fichas_no_se_pierde_nada() {
    let c = crate::db::de_prueba("fundir");
    c.execute_batch(
        r#"INSERT INTO documentos(id,titulo,creado,modificado) VALUES (1,'La que se queda',0,0), (2,'La que se va',0,0);
         INSERT INTO recortes(doc_id,texto,creado) VALUES (2,'algo',0);
         INSERT INTO memos(titulo,doc_id,creado,modificado) VALUES ('m',2,0,0);
         INSERT INTO matrices(id,nombre,columnas,creada) VALUES (5,'x','[]',0), (6,'y','[]',0);
         INSERT INTO matriz_documentos VALUES (5,2), (6,1), (6,2);
         INSERT INTO celdas(matriz_id,doc_id,columna,valor,modificada) VALUES (5,2,'a','v',0);
         INSERT INTO tesis_nodos(id,tipo,titulo,creado,modificado) VALUES (1,'pregunta','¿?',0,0);
         INSERT INTO tesis_evidencia(nodo_id,tipo,ref,creado) VALUES (1,'documento','2',0), (1,'fila','5:2',0);
         INSERT INTO datos_tablas(nombre,filas,columnas,variables,contenido,huella,casos,creado,modificado) VALUES ('t',0,0,'[]','[]','','{"variable":"id","de":{"2":"7"}}',0,0);
         INSERT INTO preguntas(fecha,pregunta,respuesta,fuentes,segundos,modelo) VALUES (0,'¿q?','r','[{"doc_id":2},{"doc_id":25}]',1,'m');"#,
    )
    .unwrap();
    fundir(&c, 2, 1).unwrap();
    let s = |sql: &str| c.query_row(sql, [], |r| r.get::<_, String>(0)).unwrap();
    assert_eq!(s("SELECT group_concat(id) FROM documentos"), "1");
    assert_eq!(s("SELECT (SELECT doc_id FROM recortes)||','||(SELECT doc_id FROM memos)||','||(SELECT group_concat(matriz_id||':'||doc_id) FROM matriz_documentos)||','||(SELECT doc_id FROM celdas)"), "1,1,5:1,6:1,1");
    assert_eq!(s("SELECT group_concat(ref) FROM tesis_evidencia"), "1,5:1");
    assert_eq!((s("SELECT fuentes FROM preguntas").as_str(), s("SELECT casos FROM datos_tablas").contains(r#""1":"7""#)), (r#"[{"doc_id":1},{"doc_id":25}]"#, true));
}

/// Un recorte escrito a mano se busca en el texto, también si la frase pasa de un pasaje a otro.
#[test]
fn una_frase_esta_o_no_esta() {
    let c = crate::db::de_prueba("donde-lo-dice");
    c.execute_batch(
        "INSERT INTO documentos(id,titulo,creado,modificado) VALUES (1,'Suelo',0,0);
         INSERT INTO pasajes(doc_id,orden,pagina,texto) VALUES (1,0,2,'La erosión bajó un 73 % en las parcelas con veza. La uva'),(1,1,3,'no cambió. En las parcelas con veza hubo más lombrices.');",
    )
    .unwrap();
    let en = |t: &str| donde_lo_dice(&c, 1, t).unwrap();
    assert_eq!(en("la erosion bajo un 73% en las parcelas con veza"), Some(vec![2]));
    assert_eq!(en("La uva no cambió"), Some(vec![2]));
    assert_eq!(en("en las parcelas con veza"), Some(vec![2, 3]));
    assert_eq!(en("La erosión bajó un 98 % en las parcelas con veza"), None);
}

/// La clave que se puso sin saber quién firmaba cambia al saberse; la que eligió la persona, no.
#[test]
fn la_clave_sin_autor_no_se_queda() {
    let c = crate::db::de_prueba("clave-anon");
    c.execute_batch("INSERT INTO documentos(id,titulo,creado,modificado) VALUES (1,'Uno',0,0),(2,'Dos',0,0),(3,'Tres',0,0);").unwrap();
    let clave = |id| obtener(&c, id).unwrap().clave;
    poner_claves(&c).unwrap();
    assert_eq!([clave(1), clave(2), clave(3)], ["anon", "anona", "anonb"]);
    let pon = |id, k: Option<&str>, a: Option<&str>| actualizar(&c, id, &Cambios { clave: k.map(String::from), autores: a.map(String::from), ..Default::default() });
    pon(2, None, Some("Olmedo, Clara; Prat, Julián")).unwrap();
    pon(3, Some("@prat-2019"), Some("Prat, Julián")).unwrap();
    poner_claves(&c).unwrap();
    assert_eq!([clave(1), clave(2), clave(3)], ["anon", "olmedo", "prat-2019"]);
    for mala in ["con espacio", "-guion", "año", "OLMEDO"] {
        assert!(pon(3, Some(mala), None).is_err(), "{mala}");
    }
    assert_eq!(clave(3), "prat-2019");
    // al mirar una persona quién la firma, deja de estar por revisar
    c.execute("UPDATE documentos SET meta_estado='revisar'", []).unwrap();
    pon(2, None, Some("Olmedo, Clara")).unwrap();
    assert_eq!(obtener(&c, 2).unwrap().meta_estado, "revisar", "aún le falta el año");
    actualizar(&c, 2, &Cambios { autores: Some("Olmedo, Clara".into()), anio: Some(Some(2019)), ..Default::default() }).unwrap();
    assert_eq!((obtener(&c, 2).unwrap().meta_estado, obtener(&c, 3).unwrap().meta_estado), ("propio".into(), "revisar".into()));
}
