use super::*;

fn base() -> Connection {
    let con = crate::db::de_prueba("agente");
    con.execute_batch(
        r#"INSERT INTO documentos(id,titulo,creado,modificado,propio) VALUES (1,'Uno',0,0,0),(2,'Dos',0,0,0),(3,'Tres',0,0,0);
           INSERT INTO matrices(id,nombre,columnas,creada) VALUES (7,'Estudios','[{"id":"d","nombre":"Diseño","pregunta":"tipo de estudio"},{"id":"i","nombre":"Instrumentos","pregunta":"escalas usadas, p. ej. para medir ansiedad o mortalidad"},{"id":"p","nombre":"Población","pregunta":""}]',0);
           INSERT INTO matriz_documentos VALUES (7,1),(7,2),(7,3);
           INSERT INTO celdas(matriz_id,doc_id,columna,valor,estado,modificada) VALUES
             (7,1,'d','Longitudinal','comprobada',0),(7,1,'i','PIL-10 y MLQ','comprobada',0),(7,1,'p','Adolescentes','comprobada',0),
             (7,2,'d','Transversal','comprobada',0),(7,2,'i','PIL','revisar',0),(7,2,'p','Personas mayores','comprobada',0),
             (7,3,'d','Estudio longitudinal','corregida',0),(7,3,'i','Pilates','comprobada',0),(7,3,'p','PIL','no_consta',0);
           INSERT INTO datos_analisis(tabla_id,tipo,titulo,pedido,guion,salida,creado) VALUES
             (1,'correlaciones','Correlaciones','{"variables":["sentido_total","soledad"]}','','{"apa":"r(238) = -.41, p < .001.","lectura":["A más soledad, menos sentido."]}',0),
             (1,'t','Diferencias por sexo en ansiedad','{}','','{"apa":"t(98) = 1.2, p = .23."}',0);"#,
    )
    .unwrap();
    con
}

/// Cuántos dice que lo nombran, cuántos dudosos, cuántos sin dato y de cuántos.
fn cuenta(con: &Connection, p: &str) -> Option<[u64; 4]> {
    en_matrices(con, 0, p, &[]).unwrap().map(|h| ["casan", "dudosos", "sin_dato", "total"].map(|k| h.datos[k].as_u64().unwrap()))
}

#[test]
fn cuenta_en_la_matriz_sin_preguntar_al_modelo() {
    let con = base();
    let casan = |p: &str| en_matrices(&con, 0, p, &[]).unwrap().map(|h| (h.datos["casan"].as_u64().unwrap(), h.datos["total"].as_u64().unwrap(), h.enlace));
    assert_eq!(casan("¿Cuántos estudios usan el PIL?"), Some((2, 3, "#matriz/7".into())), "«Pilates» y lo que no consta no cuentan");
    assert_eq!(casan("¿Qué artículos son longitudinales?"), Some((2, 3, "#matriz/7".into())));
    assert_eq!(casan("¿Cuántos estudios con adolescentes usan el PIL?"), Some((1, 3, "#matriz/7".into())));
    assert_eq!(casan("¿Cuántos estudios usan el instrumento PIL?"), Some((2, 3, "#matriz/7".into())), "«instrumento» es la columna");
    assert_eq!(casan("¿Cuántos estudios usan resonancia magnética?"), None, "si no está en la matriz, la matriz no lo sabe");
    assert_eq!(casan("¿Cuántos estudios hay?"), None);
    // solo entre los documentos elegidos
    let h = en_matrices(&con, 0, "¿Cuántos estudios usan el PIL?", &[1, 3]).unwrap().unwrap();
    assert_eq!((&h.datos["casan"], &h.datos["total"], &h.datos["palabras"], &h.datos["columnas"]), (&json!(1), &json!(2), &json!(["PIL"]), &json!(["Instrumentos"])));
}

/// Una matriz con lo que se encuentra de verdad: negaciones, listas, casillas vacías y palabras que se parecen.
fn dificil() -> Connection {
    let con = crate::db::de_prueba("agente-dificil");
    con.execute_batch(
        r#"INSERT INTO documentos(id,titulo,creado,modificado) VALUES (1,'A',0,0),(2,'B',0,0),(3,'C',0,0),(4,'D',0,0),(5,'E',0,0),(6,'F',0,0);
           INSERT INTO matrices(id,nombre,columnas,creada) VALUES (1,'M','[{"id":"d","nombre":"Diseño"},{"id":"i","nombre":"Instrumentos","pregunta":"p. ej. ansiedad o mortalidad"},{"id":"p","nombre":"Población"},{"id":"n","nombre":"Muestra"},{"id":"r","nombre":"Resultado principal"},{"id":"l","nombre":"Limitaciones"}]',0);
           INSERT INTO matriz_documentos VALUES (1,1),(1,2),(1,3),(1,4),(1,5),(1,6);"#,
    )
    .unwrap();
    let filas = [
        ["Longitudinal", "PIL-10; MLQ", "Adolescentes", "N = 200", "El propósito se asoció con menos estrés", "No se midió la depresión"],
        ["Transversal", "PIL", "Personas mayores", "1200 participantes", "Estructura de dos factores", "Muestra de un solo país; no es generalizable a España"],
        ["No longitudinal: transversal", "MLQ (no se usó el PIL)", "Older adults", "95", "Mayor sentimiento de soledad", "Sin grupo de control"],
        ["Ensayo con grupo de control", "PWB", "Mujeres jóvenes", "n=310", "Mejoró el sentido", "Versión en español"],
        ["Longitudinal", "BDI-II", "Una mujer (caso único)", "1", "Contrastes no significativos", ""],
    ];
    for (doc, fila) in filas.iter().enumerate() {
        for (col, valor) in ["d", "i", "p", "n", "r", "l"].iter().zip(fila) {
            con.execute("INSERT INTO celdas(matriz_id,doc_id,columna,valor,estado,modificada) VALUES (1,?,?,?,'comprobada',0)", rusqlite::params![doc as i64 + 1, col, valor]).unwrap();
        }
    }
    con
}

#[test]
fn ningun_recuento_falso_dicho_con_seguridad() {
    let con = dificil();
    // lo que no se puede contar mirando dónde sale una palabra, no se cuenta
    for p in [
        "¿Cuántos estudios no usan el PIL?", "¿Cuántos estudios sin grupo de control hay?", "¿Cuántos estudios usan el PIL o el MLQ?", "¿Cuántos estudios tienen más de 200 participantes?", "¿Cuántos estudios tienen 200 participantes?",
        "¿Cuántos estudios tienen una muestra menor de 100?", "¿Qué estudios excepto los longitudinales usan el MLQ?", "¿Cuántos estudios solo usan el PIL?", "How many studies did not use the PIL?", "How many studies used the PIL or the MLQ?",
        "Quantos estudos não usaram o PIL?",
        // ninguna casilla lo nombra: «mortalidad» solo sale en la explicación de una columna, y «español» no es «España»
        "¿Cuántos estudios miden la mortalidad en adolescentes?", "¿Cuántos estudios miden la ansiedad?", "¿Cuántos estudios se hicieron en Uruguay?",
    ] {
        assert_eq!(cuenta(&con, p), None, "{p}");
    }
    // [lo nombran, en una frase con «no» o «sin», sin ese dato, de cuántos]
    for (p, bien) in [
        ("¿Cuántos estudios usan el PIL?", [2, 1, 1, 6]),
        ("¿Cuántos estudios son longitudinales?", [2, 1, 1, 6]),
        ("¿Cuántos estudios son transversales?", [2, 0, 1, 6]),
        ("¿Cuántos estudios con grupo de control hay?", [1, 1, 2, 6]),
        ("¿Cuántos estudios miden el estrés?", [1, 0, 1, 6]),
        ("¿Cuántos estudios se hicieron en España?", [0, 1, 2, 6]),
        ("¿Cuántos estudios son con mujeres?", [2, 0, 1, 6]),
        ("¿Cuántos estudios miden el sentido?", [1, 0, 1, 6]),
        ("¿Cuántos estudios longitudinales usan el PIL?", [1, 1, 1, 6]),
        ("How many studies used the PIL?", [2, 1, 1, 6]),
        ("Quantos estudos usaram o PIL?", [2, 1, 1, 6]),
    ] {
        assert_eq!(cuenta(&con, p), Some(bien), "{p}");
    }
    let h = en_matrices(&con, 0, "¿Cuántos estudios se hicieron en España?", &[]).unwrap().unwrap();
    assert_eq!((&h.datos["palabras"], &h.datos["columnas"], &h.datos["obras"][0]["dudosa"]), (&json!(["España"]), &json!(["Limitaciones"]), &json!(true)));
}

#[test]
fn se_dice_que_hay_otras_matrices_y_cuantas_celdas_no_se_ven() {
    let con = dificil();
    con.execute_batch(
        "INSERT INTO matrices(id,nombre,columnas,creada) VALUES (2,'Otra','[{\"id\":\"i\",\"nombre\":\"Instrumentos\"}]',0);
         INSERT INTO matriz_documentos VALUES (2,1); INSERT INTO celdas(matriz_id,doc_id,columna,valor,estado,modificada) VALUES (2,1,'i','PIL','comprobada',0);
         INSERT INTO matrices(id,nombre,columnas,creada) VALUES (3,'Grande','[{\"id\":\"i\",\"nombre\":\"Instrumentos\"}]',0);
         WITH RECURSIVE n(x) AS (SELECT 100 UNION ALL SELECT x+1 FROM n WHERE x<169) INSERT INTO documentos(id,titulo,creado,modificado) SELECT x,'T'||x,0,0 FROM n;
         INSERT INTO matriz_documentos SELECT 3,id FROM documentos WHERE id>=100;
         INSERT INTO celdas(matriz_id,doc_id,columna,valor,estado,modificada) SELECT 3,id,'i','WHO-5','comprobada',0 FROM documentos WHERE id>=100;",
    )
    .unwrap();
    let h = en_matrices(&con, 0, "¿Cuántos estudios usan el PIL?", &[]).unwrap().unwrap();
    assert_eq!((&h.datos["matriz"], &h.datos["otras"]), (&json!("M"), &json!(["Otra"])));
    let h = en_matrices(&con, 0, "¿Qué estudios usan el WHO-5?", &[]).unwrap().unwrap();
    assert_eq!((&h.datos["casan"], h.datos["obras"].as_array().unwrap().len(), &h.datos["mas"]), (&json!(70), 60, &json!(10)));
}

#[test]
fn los_analisis_solo_si_pregunta_por_sus_datos() {
    let con = base();
    let v = en_analisis(&con, 0, "¿Qué relación hay en mis datos entre la soledad y el sentido?").unwrap();
    // con la coma y el cero, como en Análisis
    assert_eq!(v.iter().map(|h| (h.datos["apa"].as_str().unwrap(), h.enlace.as_str())).collect::<Vec<_>>(), vec![("r(238) = -0,41, p < 0,001.", "#analisis/r/1")]);
    assert!(en_analisis(&con, 0, "¿Qué relación hay entre la soledad y el sentido?").unwrap().is_empty(), "pregunta por la literatura");
    let sin = crate::equipos::mirada::Mirada { nombre: "Ana".into(), datos: false };
    assert!(crate::equipos::mirada::dentro(Some(sin), || en_analisis(&con, 0, "¿Qué dicen mis datos de la soledad?")).unwrap().is_empty(), "sin permiso, nada");
}

/// La cifra que se enseña es la de lo que se pregunta, o ninguna.
#[test]
fn el_analisis_es_el_que_se_pregunta() {
    let con = crate::db::de_prueba("agente-analisis");
    con.execute_batch(
        r#"INSERT INTO datos_tablas(id,nombre,filas,columnas,variables,contenido,huella,creado,modificado) VALUES (1,'t',0,0,'[{"nombre":"presencia","etiqueta":"Presencia de sentido (media)"}]','[]','h2',0,0);
           INSERT INTO datos_analisis(id,tabla_id,tipo,titulo,pedido,guion,salida,huella,creado) VALUES
             (1,1,'dos_grupos','Bienestar por sexo','{"roles":{"dependiente":["bienestar"],"grupo":["sexo"]},"tipo":"dos_grupos"}','','{"apa":"t(235.9) = 1.55"}','h2',0),
             (5,1,'lineal','Regresión','{"roles":{"dependiente":"bienestar","vars":["presencia","soledad","sexo"]},"tipo":"lineal"}','','{"apa":"R² = .31"}','h1',0),
             (7,1,'correlaciones','Correlaciones','{"roles":{"vars":["edad","bienestar"]},"tipo":"correlaciones"}','','{"apa":"rs(238) = .07"}','h2',0),
             (8,1,'correlaciones','Correlaciones','{"roles":{"vars":["edad","bienestar","sentido1"]},"tipo":"correlaciones"}','','{"apa":"r(236) = .49"}','h2',0),
             (9,1,'fiabilidad','Fiabilidad','{"roles":{"vars":["sentido1","sentido2"]},"tipo":"fiabilidad"}','','{"apa":"α = .89"}','h2',0);"#,
    )
    .unwrap();
    let ve = |p: &str| en_analisis(&con, 0, p).unwrap().iter().map(|h| (h.datos["id"].as_i64().unwrap(), h.datos["apa"].as_str().unwrap().to_string())).collect::<Vec<_>>();
    assert_eq!(ve("¿Qué relación hay en mis datos entre la edad y el bienestar?"), [(7, "rs(238) = 0,07".into())], "no la de bienestar con sentido, que es otra");
    assert_eq!(ve("¿Qué diferencias de bienestar hay por sexo en mi muestra?"), [(1, "t(235,9) = 1,55".into())]);
    assert_eq!(ve("¿Qué relación hay en mis datos entre la soledad y el bienestar?"), [(5, String::new())], "usa las dos, y más: se señala, sin cifras");
    assert_eq!(ve("¿Qué relación hay en mis datos entre la ansiedad y el bienestar?"), [], "la ansiedad no está en ningún análisis");
    assert_eq!(ve("¿Qué resultados tengo en mi estudio sobre los participantes?"), []);
    assert_eq!(ve("¿Qué fiabilidad tiene mi escala de sentido en mi estudio?"), [(9, "α = 0,89".into())]);
    let h = &en_analisis(&con, 0, "¿Qué dicen mis datos de la presencia de sentido y la soledad?").unwrap()[0];
    assert_eq!((&h.datos["cambiados"], &h.datos["variables"][1]), (&json!(true), &json!("Presencia de sentido (media)")), "los datos cambiaron después");
}
