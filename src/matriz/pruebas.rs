use super::extraer::*;
use super::*;

fn pasaje(id: i64, pagina: i64, t: &str) -> Pasaje {
    Pasaje { id, doc_id: 1, titulo: String::new(), autores: String::new(), anio: None, pagina: Some(pagina), seccion: String::new(), texto: t.into(), saltos: vec![] }
}

#[test]
fn una_celda_solo_vale_con_su_cita_literal() {
    let ps = [pasaje(1, 2, "The final sample consisted of 1,023 adults aged 65 and over living in northern Spain."), pasaje(2, 5, "Meaning in life was associated with lower frailty (OR = 0.71, 95% CI 0.58–0.87).")];
    let r: Vec<&Pasaje> = ps.iter().collect();
    let col = |id: &str| columnas_de_serie().into_iter().find(|c| c.id == id).unwrap();
    // cita exacta, aunque se equivoque de número de pasaje
    let c = celda(&col("n"), &json!({"valor": 1023, "cita": "The final sample consisted of 1,023 adults", "pasaje": 2}), &r, &ps).unwrap();
    assert_eq!((c.estado.as_str(), c.pagina), ("comprobada", Some(2)));
    // cita inventada
    let c = celda(&col("pais"), &json!({"valor": "Francia", "cita": "The study took place in several French cities", "pasaje": 1}), &r, &ps).unwrap();
    assert_eq!((c.estado.as_str(), c.cita.as_str()), ("revisar", ""));
    // cita casi literal: se pone la del documento
    let c = celda(&col("efecto"), &json!({"valor": "OR = 0.71", "cita": "Meaning in life was associated with a lower level of frailty (OR = 0.71, 95% CI 0.58-0.87)", "pasaje": 2}), &r, &ps).unwrap();
    assert_eq!((c.estado.as_str(), c.pagina), ("comprobada", Some(5)));
    assert!(ps[1].texto.contains(&c.cita));
    // la cifra del valor no está en el texto
    let c = celda(&col("n"), &json!({"valor": "1032", "cita": "The final sample consisted of 1,023 adults", "pasaje": 1}), &r, &ps).unwrap();
    assert_eq!(c.estado, "revisar");
    assert!(celda(&col("pais"), &json!({"valor": null}), &r, &ps).is_none());
    assert!(celda(&col("pais"), &Value::Null, &r, &ps).is_none());
}

#[test]
fn distingue_un_tamano_del_efecto() {
    for t in ["r = .45, p < .001", "HR = .74 [CI: .68-.81]", "η²ₚ = 0.943, p < 0.001", "η2p = 0.983", "B = −0.51 y B = −0.60", "−0.21 [−0.25, −0.17]", "efecto indirecto = 0.108, p < .001", "OR: 0,71", "d de Cohen = 0.4", "−0.21", "88 % de la asociación entre soledad y mortalidad", "β = −0.0148 [−0.0149, −0.0006]"] {
        assert!(es_efecto(t), "{t}");
    }
    for t in [".89", "p < .001", "50% de la varianza explicada por dos factores; confiabilidad > .80", "menor carga alostática", "alfa = .90"] {
        assert!(!es_efecto(t), "{t}");
    }
}

#[test]
fn efectos() {
    assert_eq!(efecto("r = −.45, p < .001").r, Some(-0.45));
    let e = efecto("OR = 0.71, 95% CI [0.58, 0.87]");
    assert_eq!(e.medida, "OR");
    assert!((e.yi.unwrap() + 0.3425).abs() < 1e-3 && e.sei.is_some_and(|s| (s - 0.1034).abs() < 1e-3), "{e:?}");
    let e = efecto("HR = 0,83 (IC 95 % 0,75–0,91)");
    assert!(e.medida == "HR" && e.sei.is_some_and(|s| (s - 0.0493).abs() < 1e-3), "{e:?}");
    let e = efecto("RR 0,50 [0,30; 0,80]");
    assert_eq!((e.medida.as_str(), e.valor, e.intervalo), ("RR", Some(0.5), Some((0.3, 0.8))));
    assert_eq!(efecto("aOR 1.45 (95% CI 1.20 to 1.70)").intervalo, Some((1.2, 1.7)));
    assert_eq!((efecto("OR 2 grupos"), efecto("valor 0,50 [0,30; 0,80]")), (Efecto::default(), Efecto::default()));
    assert_eq!(efecto("la relación fue fuerte"), Efecto::default());
    assert_eq!((primer_numero("1.240 adultos"), primer_numero("N = 1,023"), primer_numero("sin datos")), (Some(1240.0), Some(1023.0), None));
}

#[test]
fn columnas_y_avance() {
    let c = |id: &str, n: &str, p: &str| Columna { id: id.into(), nombre: n.into(), pregunta: p.into(), tipo: propia() };
    let v = limpiar_columnas(vec![c("n", "", ""), c("n", "", ""), c("", "¿Controla la religiosidad?", ""), c("", "¿Controla la religiosidad?", "otra"), c("", "", "")]).unwrap();
    assert_eq!(v.iter().map(|c| c.id.as_str()).collect::<Vec<_>>(), vec!["n", "x_controla_la_religiosidad", "x_controla_la_religiosidad_2"]);
    assert!(limpiar_columnas(vec![]).is_err());
    let mut con = crate::db::de_prueba("matriz");
    con.execute("INSERT INTO documentos(id, titulo, creado, modificado) VALUES (1,'A',0,0),(2,'B',0,0)", []).unwrap();
    let id = crear(&mut con, "Tesis", &v, &[1, 2, 99], None).unwrap();
    assert_eq!(pendientes(&con, id).unwrap().len(), 2);
    guardar_celda(&con, id, 1, "n", &Celda { valor: "30".into(), estado: "corregida".into(), ..Default::default() }, "").unwrap();
    let p = pendientes(&con, id).unwrap();
    assert_eq!((p[0].2.len(), p[1].2.len()), (2, 3));
    let m = completa(&con, id).unwrap();
    assert_eq!((m["hechas"].as_i64(), m["total"].as_i64(), m["filas"][0]["celdas"]["n"]["valor"].as_str()), (Some(1), Some(6), Some("30")));
    assert_eq!(listar(&con).unwrap()[0]["celdas"], 6);
}

#[test]
fn las_plantillas_entran_como_columnas_y_llevan_el_concepto() {
    for p in plantillas() {
        let v = limpiar_columnas(p.columnas.clone()).unwrap();
        assert_eq!(v, p.columnas, "{}", p.id);
        assert!(p.serie.iter().all(|s| SERIE.iter().any(|x| x.0 == *s)) && p.columnas.len() <= 12);
        assert!(p.columnas.iter().all(|c| plantillas::consulta(c).is_some() && (p.id == "marco") == c.pregunta.contains("{concepto}")), "{}", p.id);
    }
    let c = Columna { id: "p_definicion".into(), nombre: "Definición".into(), pregunta: "cómo define este artículo «propósito en la vida»".into(), tipo: "propia".into() };
    assert_eq!(consulta_de(&c), "propósito en la vida is defined as, definition of propósito en la vida; se define como, se entiende por");
}

#[test]
fn contradicciones_entre_vecinos_y_su_decision() {
    // parecidos de dos en dos; el tercero no se parece a nadie
    let v = vec![vec![1.0, 0.0, 0.1], vec![0.9, 0.1, 0.1], vec![0.0, 0.0, 1.0], vec![0.95, 0.0, 0.0]];
    // primero las que más se parecen, y ninguna repetida
    assert_eq!(contradicciones::parejas(&v), [(0, 3), (0, 1), (1, 3)]);
    let mut con = crate::db::de_prueba("contradicciones");
    con.execute_batch("INSERT INTO documentos(id,tipo,titulo,autores,anio,creado,modificado) VALUES (1,'texto','Uno','Paz, L.',2019,0,0),(2,'texto','Dos','Soto, A.',2020,0,0);").unwrap();
    let id = crear(&mut con, "M", &columnas_de_serie(), &[1, 2], None).unwrap();
    let pon = |doc: i64, col: &str, valor: &str| guardar_celda(&con, id, doc, col, &Celda { valor: valor.into(), cita: "frase".into(), pagina: Some(3), estado: "comprobada".into() }, "m").unwrap();
    pon(1, "resultado", "Subió");
    pon(2, "resultado", "Bajó");
    pon(1, "poblacion", "jubilados");
    pon(2, "poblacion", "estudiantes");
    pon(1, "pais", "Uruguay");
    pon(2, "pais", "uruguay");
    con.execute("INSERT INTO contradicciones(matriz_id,tema,doc_a,doc_b,relacion,detalle,fecha) VALUES (?,'resultado',1,2,'opuestas','{\"pregunta\":\"¿sube?\"}',0)", [id]).unwrap();
    contradicciones::decidir(&con, 1, "aceptada", Some(" por la edad ")).unwrap();
    assert!(contradicciones::decidir(&con, 1, "otra", None).is_err() && contradicciones::decidir(&con, 9, "aceptada", None).is_err());
    let l = contradicciones::listar(&con, id).unwrap();
    assert_eq!((l[0]["pregunta"].as_str(), l[0]["nota"].as_str(), l[0]["estado"].as_str()), (Some("¿sube?"), Some("por la edad"), Some("aceptada")));
    // solo se enseña lo que cambia de un estudio a otro
    assert_eq!(l[0]["diferencias"], json!([{"que": "Población", "a": "jubilados", "b": "estudiantes"}]));
    assert_eq!(l[0]["b"]["celda"]["valor"], "Bajó");
}

#[test]
fn el_mismo_signo_no_es_una_contradiccion() {
    use contradicciones::mismo_sentido as m;
    assert!(m("La correlación fue pequeña. «(r = .18)»", "La correlación fue grande. «(r = .64)»"));
    assert!(m("Menor riesgo (HR = 0.72, 95% CI [0.60, 0.86])", "Menor riesgo (HR = 0.85, 95% CI [0.78, 0.93])"));
    // signo contrario, sin efecto u otra medida: que lo mire el modelo
    assert!(!m("Peor rendimiento (r = −.20)", "Mejor rendimiento (r = .26)"));
    assert!(!m("Más ansiedad (r = .22)", "No association was found (r = .01, p = .83)"));
    assert!(!m("Menor riesgo (HR = 0.72, 95% CI [0.60, 0.86])", "Purpose was not significantly associated (HR = 0.98, p = .71)"));
    assert!(!m("Más propósito (r = .30)", "Menor riesgo (OR = 0.65, 95% CI [0.51, 0.82])"));
    assert!(!m("Las mujeres puntuaron más", "Los hombres puntuaron más"));
}

#[test]
fn a_cuantos_se_invito_no_es_la_muestra() {
    for f in ["The sample we approached consisted of a total of 975 Spanish university students.", "Se invitó a 500 personas por correo.", "In total, 1,200 adults were screened."] {
        assert!(extraer::solo_invitados(f), "{f}");
    }
    for f in ["Participaron 950 mujeres de 18 a 82 años.", "The final sample comprised 718 students.", "The approach was applied to 200 patients."] {
        assert!(!extraer::solo_invitados(f), "{f}");
    }
}

#[test]
fn la_fiabilidad_de_otros_estudios_queda_por_revisar() {
    use extraer::de_otro_estudio as o;
    assert!(o("The Polish version has previously undergone psychometric evaluation, demonstrating acceptable internal consistency (α = 0.79)"));
    assert!(!o("In previous studies α was .88, and in our sample it was .90"));
    assert!(!o("In the present study, the overall Cronbach's α coefficient of the scale was 0.871."));
}

#[test]
fn el_ajuste_y_la_escala_de_la_plantilla() {
    let c = |id: &str| plantillas::plantillas().into_iter().flat_map(|p| p.columnas).find(|c| c.id == id).unwrap();
    let p = [Pasaje { id: 1, pagina: Some(7), texto: "CFA indicated a good fit for the model, CFI = .96, RMSEA = .05. Los tres modelos explicaron el 45,7 % de la varianza.".into(), ..Default::default() }];
    let r: Vec<&Pasaje> = p.iter().collect();
    let de = |v: &str| celda(&c("p_ajuste"), &json!({"valor": v, "cita": "CFA indicated a good fit for the model", "pasaje": 1}), &r, &p);
    assert_eq!(de("CFI = .96; RMSEA = .05").unwrap().estado, "comprobada");
    assert!(de("45,7 % de varianza explicada").is_none() && de("3 factores; no se reportan índices CFI ni RMSEA").is_none() && de("No se reportan índices").is_none());
    let idioma = |v: &str| celda(&c("p_idioma"), &json!({"valor": v, "cita": "CFA indicated a good fit for the model", "pasaje": 1}), &r, &p).unwrap().estado;
    assert_eq!((idioma("Inglés; Yemen"), idioma("Yemen")), ("revisar".into(), "comprobada".into()));
    let v = con_escala(vec![c("p_items"), c("p_escala"), c("p_definicion")], Some("PIL"));
    assert!(v[0].pregunta.contains("«PIL»") && !v[1].pregunta.contains("«PIL»") && !v[2].pregunta.contains("«PIL»"));
}

#[test]
fn corregir_conserva_el_modelo_y_lo_que_habia() {
    let con = crate::db::de_prueba("matriz-corregir");
    con.execute_batch("INSERT INTO documentos(id,titulo,creado,modificado) VALUES (1,'a',0,0); INSERT INTO matrices VALUES (1,'M','[]',0,NULL);").unwrap();
    let c = |valor: &str, cita: &str, estado: &str| Celda { valor: valor.into(), cita: cita.into(), pagina: Some(2), estado: estado.into() };
    guardar_celda(&con, 1, 1, "n", &c("80", "N = 80", "comprobada"), "m1").unwrap();
    corregir(&con, 1, 1, "n", &serde_json::json!(c("80", "N = 80", "comprobada")), &c("82", "", "corregida"), "Ana").unwrap();
    let (modelo, antes): (String, String) = con.query_row("SELECT modelo, antes FROM celdas", [], |r| Ok((r.get(0)?, r.get(1)?))).unwrap();
    assert_eq!(modelo, "m1", "la declaración de usos cuenta lo que propuso el modelo y alguien corrigió");
    let a: serde_json::Value = serde_json::from_str(&antes).unwrap();
    assert_eq!((a[0]["valor"].as_str(), a[0]["cita"].as_str(), a[0]["pagina"].as_i64(), a[0]["quien"].as_str()), (Some("80"), Some("N = 80"), Some(2), Some("Ana")));
}

/// Dos personas sacan los mismos datos por separado; se comparan, se acuerdan y queda dicho cómo.
#[test]
fn segunda_persona_que_extrae() {
    use segunda::*;
    let mut con = crate::db::de_prueba("matriz-dos");
    for i in 1..=12 {
        con.execute("INSERT INTO documentos(id,titulo,autores,anio,creado,modificado) VALUES (?1,'T'||?1,'Autor'||?1,2020,0,0)", [i]).unwrap();
    }
    let cols = vec![Columna { id: "n".into(), nombre: "Muestra".into(), pregunta: "¿Cuántos?".into(), tipo: "serie".into() }, Columna { id: "pais".into(), nombre: "País".into(), pregunta: "¿Dónde?".into(), tipo: "serie".into() }];
    let id = crear(&mut con, "M", &cols, &(1..=12).collect::<Vec<_>>(), None).unwrap();
    let c = |v: &str, estado: &str| Celda { valor: v.into(), cita: "frase".into(), pagina: Some(3), estado: estado.into() };
    for i in 1..=12 {
        guardar_celda(&con, id, i, "n", &c(&(i * 10).to_string(), if i == 12 { "revisar" } else if i > 8 { "comprobada" } else { "corregida" }), "").unwrap();
        guardar_celda(&con, id, i, "pais", &c(if i % 2 == 0 { "Uruguay" } else { "Chile" }, "corregida"), "").unwrap();
    }
    assert!(empezar(&con, id, "=", false).is_err(), "ese nombre lo usa RAGIS");
    empezar(&con, id, "Beto", false).unwrap();
    for i in 1..=12 {
        poner(&con, id, "Beto", i, "n", Some(&c(&format!("{} personas", if i == 2 { 25 } else { i * 10 }), "corregida")), false).unwrap();
        if i < 12 {
            poner(&con, id, "Beto", i, "pais", Some(&c(["Uruguay.", "Chile", "Perú"][if i == 3 { 2 } else { (i % 2) as usize }], "corregida")), false).unwrap();
        }
    }
    // mientras saca los datos no ve nada de la primera
    let f = ficha(&con, id, "Beto").unwrap();
    assert_eq!((f["hechas"].as_i64(), f["total"].as_i64(), f["filas"][0]["celdas"]["n"]["valor"].as_str()), (Some(23), Some(24), Some("10 personas")), "{f}");
    assert_eq!(f["filas"].as_array().unwrap().iter().filter(|f| f["celdas"]["pais"].is_null()).count(), 1);
    fijar(&con, id, "Beto", None).unwrap();
    let a = acuerdo(&con, id, "Beto").unwrap();
    let n = |a: &Value, k: &str| a[k].as_i64().unwrap();
    // la muestra del 12 está por revisar: no se compara ni se enseña
    assert_eq!([n(&a, "comparadas"), n(&a, "iguales"), n(&a, "sin_resolver"), n(&a, "falta_la_primera"), n(&a, "falta_la_segunda"), n(&a, "del_modelo")], [22, 20, 2, 1, 1, 3], "{a}");
    assert_eq!((a["columnas"][0]["que"].as_str(), a["columnas"][1]["que"].as_str()), (Some("cci"), Some("kappa")));
    assert!(!a["datos"].to_string().contains("120"));
    // después de verlo nadie cambia lo suyo a solas, y si la primera lo cambia el acuerdo no sube
    assert!(poner(&con, id, "Beto", 2, "n", Some(&c("20", "corregida")), false).unwrap_err().1.contains("ya se comparó"));
    assert!(poner(&con, id, "Beto", 2, "n", None, false).is_err());
    let hay = completa(&con, id).unwrap()["filas"].as_array().unwrap().iter().find(|f| f["id"] == 3).unwrap()["celdas"]["pais"].clone();
    corregir(&con, id, 3, "pais", &hay, &c("Perú", "corregida"), "").unwrap();
    let a = acuerdo(&con, id, "Beto").unwrap();
    assert_eq!((n(&a, "iguales"), n(&a, "sin_resolver"), n(&a["resueltos"], "una")), (20, 1, 1), "lo cambió una sola persona");
    // dos cifras distintas no «dicen lo mismo»
    let x = |valor: Option<&str>, como: &str| Acordado { documento: 2, columna: "n".into(), valor: valor.map(Into::into), como: como.into(), quien: "Caro".into(), razon: "tabla 1".into(), ..Default::default() };
    assert!(acordar(&mut con, id, &x(Some("20"), "igual")).unwrap_err().1.contains("Dos cifras"));
    acordar(&mut con, id, &x(Some("25"), "tercera")).unwrap();
    let a = acuerdo(&con, id, "Beto").unwrap();
    assert_eq!((n(&a, "iguales"), n(&a, "sin_resolver"), n(&a["resueltos"], "tercera")), (20, 0, 1));
    let m = completa(&con, id).unwrap();
    let de = |m: &Value| m["filas"].as_array().unwrap().iter().find(|f| f["id"] == 2).unwrap()["celdas"]["n"].clone();
    assert_eq!((de(&m)["valor"].as_str(), de(&m)["antes"][0]["valor"].as_str(), de(&m)["antes"][0]["quien"].as_str()), (Some("25"), Some("20"), Some("Caro")));
    let frase = salida::frase(&a, false);
    assert!(frase.starts_with("Dos personas extrajeron por separado 22 datos de 11 estudios y coincidieron en el 91 %. Por columna: Muestra, 91 % (CCI = ") && frase.contains("por una tercera persona, 1; por una de las dos, 1") && frase.contains("En 3 de los datos comparados el primer valor lo propuso un modelo"), "{frase}");
    assert!(salida::frase(&a, true).contains("agreed on 91%"));
    let csv = salida::csv(&a, false);
    assert!(csv.contains("una tercera persona") && !csv.contains("Caro"), "sin nombres: {csv}");
    let h = salida::hojas(&[a], false);
    assert!(h[1].filas.iter().any(|f| f.contains(&"Caro".to_string())) && h[0].filas.last().unwrap()[0] == frase);
    // deshacer devuelve lo que sacó la primera, y quitar a la segunda deja lo acordado
    acordar(&mut con, id, &x(None, "")).unwrap();
    assert_eq!(de(&completa(&con, id).unwrap())["valor"], "20");
    acordar(&mut con, id, &x(Some("25"), "consenso")).unwrap();
    assert_eq!(quitar(&mut con, id, "Beto", false).unwrap(), 23);
    assert_eq!(de(&completa(&con, id).unwrap())["valor"], "25");
    assert!(personas(&con, id).unwrap().is_empty() && todas(&con, id).unwrap().is_empty());
    // con cuentas, mientras a alguien le falte algo por sacar la IA no lee esa matriz: no sabe quién pregunta
    let a_medias = |con: &Connection| con.prepare(&format!("SELECT count(*) FROM matrices WHERE id IN ({})", a_medias())).unwrap().query_row([], |r| r.get::<_, i64>(0)).unwrap();
    assert_eq!(a_medias(&con), 0);
    empezar(&con, id, "Eva", true).unwrap();
    assert_eq!(a_medias(&con), 1);
    for i in 1..=12 {
        for col in ["n", "pais"] {
            poner(&con, id, "Eva", i, col, Some(&c("", "corregida")), true).unwrap();
        }
    }
    assert_eq!(a_medias(&con), 0);
    // lo del 12, que la primera aún tiene por revisar, ya lo vio: tampoco se cambia a solas
    assert!(poner(&con, id, "Eva", 12, "n", Some(&c("120", "corregida")), true).is_err());
}

/// La plantilla de ensayos: sus cifras llegan al metaanálisis, y lo que no está claro se deja en blanco.
#[test]
fn las_cifras_de_cada_grupo_pasan_al_metaanalisis() {
    let mut con = crate::db::de_prueba("ensayos");
    con.execute_batch("INSERT INTO documentos(id,tipo,titulo,autores,anio,creado,modificado) VALUES (1,'texto','Uno','Paz, L.',2019,0,0),(2,'texto','Dos','Soto, A.',2020,0,0);").unwrap();
    let mut cols = plantillas().into_iter().find(|p| p.id == "ensayos").unwrap().columnas;
    cols.extend(columnas_de_serie().into_iter().filter(|c| c.id == "efecto"));
    let id = crear(&mut con, "M", &cols, &[1, 2], None).unwrap();
    let pon = |doc: i64, v: &[(&str, &str)]| v.iter().for_each(|(c, x)| guardar_celda(&con, id, doc, &format!("p_e_{c}"), &Celda { valor: x.to_string(), cita: format!("de {c}"), pagina: Some(4), estado: "comprobada".into() }, "m").unwrap());
    pon(1, &[("n1", "n = 40"), ("m1", "−3,2"), ("de1", "2,1"), ("n2", "38"), ("m2", "-1.0"), ("de2", "2.4"), ("s1", "12"), ("s2", "6")]);
    pon(2, &[("n1", "45 de 50"), ("m1", "4,1"), ("n2", "20"), ("s1", "60"), ("s2", "3")]);
    guardar_celda(&con, id, 1, "efecto", &Celda { valor: "d = 0,30; OR = 2,00 [1,10; 3,60]".into(), cita: "otra".into(), pagina: Some(9), ..Default::default() }, "m").unwrap();
    let de = |medida: &str| crate::metaanalisis::guardados::de_matriz(&con, id, medida, &[]).unwrap();
    let v = de("smd");
    assert_eq!((v[0].n1, v[0].m1, v[0].de1, v[0].n2, v[0].m2, v[0].de2, v[0].d), (Some(40.0), Some(-3.2), Some(2.1), Some(38.0), Some(-1.0), Some(2.4), None));
    assert_eq!((v[0].cita.as_str(), v[0].pagina), ("de m1", Some(4)), "se abre el pasaje de donde salen");
    assert_eq!((v[1].n1, v[1].m1, v[1].n2), (None, Some(4.1), Some(20.0)), "dos cifras en una celda: la pone la persona");
    let v = de("or");
    assert_eq!((v[0].a, v[0].b, v[0].c, v[0].d2, v[0].estimacion), (Some(12.0), Some(28.0), Some(6.0), Some(32.0), None));
    assert_eq!((v[1].a, v[1].b), (None, None), "sin saber cuántas eran, no hay tabla");
    pon(2, &[("n1", "50")]);
    assert_eq!((de("or")[1].a, de("or")[1].b), (None, None), "60 sucesos en 50 personas no puede ser");
    assert_eq!(de("r")[0].n1, None);
}
