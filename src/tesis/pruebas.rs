use super::*;
use crate::word::markdown;

fn base() -> Connection {
    let con = crate::db::de_prueba("tesis");
    con.execute_batch(
        r#"INSERT INTO documentos(id,tipo,titulo,autores,anio,revista,creado,modificado) VALUES (1,'texto','Sentido y jubilación','Soto, Ana; Paz, Luis',2020,'Revista X',0,0), (2,'texto','Otra','Paz, L.',2019,'',0,0);
         INSERT INTO recortes(id,doc_id,pagina,texto,creado) VALUES (7,1,3,'El sentido protege*',0);
         INSERT INTO preguntas(id,fecha,pregunta,respuesta,fuentes,segundos,modelo) VALUES (4,0,'¿Qué protege?','El sentido [1].','[]',1,'m');
         INSERT INTO memos(id,titulo,texto,creado,modificado) VALUES (2,'Idea','Contraste',0,0);
         INSERT INTO matrices(id,nombre,columnas,creada) VALUES (5,'Estudios','[{"id":"n","nombre":"Muestra","pregunta":"","tipo":"numero"},{"id":"p","nombre":"País","pregunta":"","tipo":"texto"}]',0);
         INSERT INTO matriz_documentos VALUES (5,1); INSERT INTO celdas(matriz_id,doc_id,columna,valor,estado,modificada) VALUES (5,1,'n','230','comprobada',0), (5,1,'p','','no_consta',0);"#,
    )
    .unwrap();
    con
}

fn nuevo(con: &mut Connection, tipo: &str, titulo: &str, padre: Option<i64>) -> i64 {
    guardar(con, None, &Nodo { tipo: tipo.into(), titulo: titulo.into(), padre_id: padre, ..Default::default() }).unwrap()
}

#[test]
fn un_objetivo_especifico_responde_a_su_pregunta() {
    let mut con = crate::db::de_prueba("tesis_objetivo");
    let mut n = |tipo: &str, titulo: &str, padre: Option<i64>, enlaces: Vec<i64>| guardar(&mut con, None, &Nodo { tipo: tipo.into(), titulo: titulo.into(), padre_id: padre, enlaces, ..Default::default() });
    let p = n("pregunta", "general", None, vec![]).unwrap();
    let p1 = n("pregunta", "específica", Some(p), vec![]).unwrap();
    let o = n("objetivo", "general", Some(p), vec![]).unwrap();
    let o1 = n("objetivo", "específico", Some(o), vec![p1]).unwrap();
    assert!(n("objetivo", "mal", Some(o), vec![o1]).is_err() && n("capitulo", "mal", None, vec![p1]).is_err());
    let v = nodos(&con).unwrap();
    assert!(!faltas(&v).iter().any(|f| f.que == "pregunta_sin_objetivo"));
    let f = super::informe::consistencia(&v);
    assert_eq!(f.iter().map(|x| (x.preguntas.clone(), x.objetivos.clone())).collect::<Vec<_>>(), vec![(vec![p], vec![o]), (vec![p1], vec![o1])]);
}

#[test]
fn plan_con_evidencia_y_avisos() {
    let mut con = base();
    assert_eq!(faltas(&nodos(&con).unwrap()), [Falta { nodo: None, que: "sin_pregunta" }]);
    let pg = nuevo(&mut con, "pregunta", "¿Se relacionan?", None);
    let p1 = nuevo(&mut con, "pregunta", "¿Cómo es el sentido?", Some(pg));
    let og = nuevo(&mut con, "objetivo", "Determinar la relación", Some(pg));
    let o1 = nuevo(&mut con, "objetivo", "Describir el sentido", Some(p1));
    let h = nuevo(&mut con, "hipotesis", "Hay relación", Some(og));
    let var = guardar(&mut con, None, &Nodo { tipo: "variable".into(), titulo: "Sentido de vida".into(), padre_id: Some(h), datos: [("instrumento".to_string(), "PIL".to_string()), ("raro".to_string(), "x".to_string())].into(), ..Default::default() }).unwrap();
    let c1 = guardar(&mut con, None, &Nodo { tipo: "capitulo".into(), titulo: "Marco teórico".into(), enlaces: vec![o1], ..Default::default() }).unwrap();
    let a1 = nuevo(&mut con, "apartado", "Logoterapia", Some(c1));
    let c2 = nuevo(&mut con, "capitulo", "Método", None);

    assert!(guardar(&mut con, None, &Nodo { tipo: "capitulo".into(), titulo: "x".into(), padre_id: Some(pg), ..Default::default() }).is_err());
    assert!(guardar(&mut con, Some(pg), &Nodo { tipo: "pregunta".into(), titulo: "x".into(), padre_id: Some(p1), ..Default::default() }).is_err(), "daría la vuelta");
    assert!(guardar(&mut con, None, &Nodo { tipo: "capitulo".into(), titulo: "x".into(), enlaces: vec![pg], ..Default::default() }).is_err());

    for (nodo, tipo, r) in [(a1, "recorte", "7"), (og, "pregunta", "4"), (og, "memo", "2"), (og, "fila", "5:1"), (og, "documento", "2")] {
        unir(&con, nodo, tipo, r, "").unwrap();
    }
    unir(&con, og, "documento", "2", "clave").unwrap(); // no se repite
    assert!(unir(&con, og, "fila", "5:2", "").is_err() && unir(&con, 999, "memo", "2", "").is_err() && unir(&con, og, "raro", "1", "").is_err());
    assert_eq!(candidatos(&con, "fila", "estudios jubilacion", false).unwrap()[0].referencia, "5:1");
    assert!(candidatos(&con, "recorte", "nada", false).unwrap().is_empty() && candidatos(&con, "x", "", false).is_err());
    let v = nodos(&con).unwrap();
    let n = |id| v.iter().find(|n| n.id == id).unwrap();
    assert_eq!(n(og).evidencia.len(), 4);
    assert_eq!(n(og).evidencia[2].texto, "Muestra: 230");
    assert_eq!((n(a1).evidencia[0].cita.as_str(), n(a1).evidencia[0].pagina), ("Soto & Paz, 2020", Some(3)));
    assert_eq!(n(var).datos.len(), 1);
    let mut f: Vec<_> = faltas(&v).into_iter().map(|f| (f.nodo.unwrap(), f.que)).collect();
    f.sort();
    assert_eq!(f, [(og, "objetivo_sin_capitulo"), (o1, "objetivo_sin_evidencia"), (var, "variable_sin_definicion"), (c2, "capitulo_sin_evidencia")]);

    let c = informe::consistencia(&v);
    assert_eq!(c.len(), 2);
    assert_eq!((c[0].general, &c[0].objetivos, &c[0].hipotesis, &c[0].variables), (true, &vec![og], &vec![h], &vec![var]));
    assert_eq!((&c[1].preguntas, &c[1].objetivos), (&vec![p1], &vec![o1]));
    let m = markdown(&informe::matriz_de_consistencia(&v, false));
    assert!(m.contains("| **General**<br>¿Se relacionan? | **General**<br>Determinar la relación | **General**<br>Hay relación | **Sentido de vida**<br>*Instrumento:* PIL |"), "{m}");
    let p = markdown(&informe::plan(&con, &v, false).unwrap());
    assert!(p.contains("## 1. Marco teórico\n\n*Objetivos que trata:* Describir el sentido\n\n### 1.1. Logoterapia\n\n- «El sentido protege\\*» (Soto & Paz, 2020, p. 3)"), "{p}");
    assert!(p.contains("# Referencias\n\nPaz, L. (2019). Otra.") && p.contains("Soto, A., & Paz, L. (2020)."), "{p}");

    mover(&con, c2, false).unwrap();
    mover(&con, c2, false).unwrap(); // ya es el primero
    let orden = |con: &Connection| nodos(con).unwrap().into_iter().filter(|n| n.tipo == "capitulo").map(|n| n.id).collect::<Vec<_>>();
    assert_eq!(orden(&con), [c2, c1]);
    // al quitar la pregunta específica, su objetivo pasa a la general
    borrar(&mut con, p1).unwrap();
    assert_eq!(nodos(&con).unwrap().iter().find(|n| n.id == o1).unwrap().padre_id, Some(pg));
    con.execute("DELETE FROM recortes", []).unwrap();
    assert!(faltas(&nodos(&con).unwrap()).contains(&Falta { nodo: Some(a1), que: "evidencia_perdida" }));
}

#[test]
fn la_ficha_de_la_pregunta() {
    let mut con = base();
    let id = nuevo(&mut con, "pregunta", "¿El propósito se asocia con la mortalidad?", None);
    let mut n = nodos(&con).unwrap().remove(0);
    n.datos = [("clase", "confirmar"), ("sabe", "Hay asociación en cohortes"), ("inventado", "x"), ("falta", " ")].map(|(k, x)| (k.to_string(), x.to_string())).into();
    guardar(&mut con, Some(id), &n).unwrap();
    let v = nodos(&con).unwrap();
    assert_eq!(v[0].datos.keys().collect::<Vec<_>>(), ["clase", "sabe"]);
    let falta = |v: &[Nodo]| faltas(v).iter().any(|f| f.que == "pregunta_sin_refutar");
    assert!(falta(&v), "una hipótesis que no se puede refutar no se pone a prueba");
    let t = crate::word::markdown(&informe::plan(&con, &v, false).unwrap());
    assert!(t.contains("*Para qué es:* Poner a prueba una hipótesis") && t.contains("*Qué se sabe ya:* Hay asociación en cohortes"), "{t}");
    n.datos.insert("refutaria".into(), "Un cociente de riesgo de 1 o más".into());
    guardar(&mut con, Some(id), &n).unwrap();
    assert!(!falta(&nodos(&con).unwrap()));
    n.datos.insert("clase".into(), "otra".into());
    assert!(guardar(&mut con, Some(id), &n).is_err());
}

#[test]
fn lo_suelto_no_se_pierde_en_la_matriz() {
    let mut con = base();
    let p = nuevo(&mut con, "pregunta", "General", None);
    let o = nuevo(&mut con, "objetivo", "General", Some(p));
    let e = nuevo(&mut con, "objetivo", "Específico sin pregunta", Some(o));
    let suelto = nuevo(&mut con, "hipotesis", "Suelta", None);
    let c = informe::consistencia(&nodos(&con).unwrap());
    assert_eq!(c.iter().map(|f| f.objetivos.clone()).collect::<Vec<_>>(), [vec![o], vec![e], vec![]]);
    assert_eq!(c[2].hipotesis, [suelto]);
}

/// El plan y la matriz salen enteros en inglés: todos los rótulos, no solo la portada.
#[test]
fn el_plan_en_ingles() {
    for x in DE_VARIABLE.iter().chain(DE_METODO).chain(DE_PREGUNTA).chain(CLASES) {
        assert!(informe::EN_INGLES.iter().any(|p| p.0 == x.1), "{} no tiene inglés", x.1);
    }
    let mut con = base();
    let p = nuevo(&mut con, "pregunta", "Is purpose related to mortality?", None);
    let h = nuevo(&mut con, "hipotesis", "It is", Some(p));
    let mut n = nodos(&con).unwrap().remove(0);
    n.datos = [("clase".to_string(), "confirmar".to_string()), ("refutaria".to_string(), "No association".to_string())].into();
    guardar(&mut con, Some(p), &n).unwrap();
    guardar(&mut con, None, &Nodo { tipo: "variable".into(), titulo: "Purpose".into(), padre_id: Some(h), datos: [("instrumento".to_string(), "PIL".to_string())].into(), ..Default::default() }).unwrap();
    guardar(&mut con, None, &Nodo { tipo: "metodo".into(), titulo: "Method".into(), datos: [("diseno".to_string(), "Cohort".to_string())].into(), ..Default::default() }).unwrap();
    unir(&con, p, "documento", "2", "").unwrap();
    let v = nodos_en(&con, true).unwrap();
    let t = markdown(&informe::plan(&con, &v, true).unwrap()) + &markdown(&informe::matriz_de_consistencia(&v, true));
    for x in ["Thesis plan", "Research questions", "Test a hypothesis", "Which result would refute it", "Hypotheses", "Conceptual definition", "## Method", "*Design.* Cohort", "# References", "Consistency matrix", "**General**"] {
        assert!(t.contains(x), "falta {x}: {t}");
    }
    for x in ["Plan de", "Pregunta", "Hipótesis", "Definición", "Método", "Referencias", "Diseño", "Instrumento:"] {
        assert!(!t.contains(x), "queda {x}: {t}");
    }
}

/// Una revisión, la certeza de un resultado y un metaanálisis también sostienen un objetivo.
#[test]
fn lo_que_calcula_ragis_es_evidencia() {
    let mut con = base();
    con.execute_batch(
        r#"INSERT INTO revisiones(id,nombre,pregunta,creada) VALUES (3,'Propósito y mortalidad','¿Se asocian?',0);
         INSERT INTO registros(id,revision_id,titulo,clave,decision_ta,decision_ft,creado) VALUES (1,3,'A','a','incluir','incluir',0), (2,3,'B','b','excluir','',0), (3,3,'C','c','','',0);
         INSERT INTO certezas(id,revision_id,orden,resultado,datos,creada,modificada) VALUES (9,3,1,'Mortalidad','{"diseno":"observacionales","estudios":5,"participantes":1200,"efecto":"HR = 0,83 [0,75; 0,91]","ajustes":{"sesgo":{},"inconsistencia":{},"indirecta":{},"imprecision":{},"publicacion":{}}}',0,0);
         INSERT INTO metaanalisis(id,nombre,medida,estudios,creado,modificado) VALUES (6,'Correlaciones','r','[{"nombre":"A","r":0.5,"n":100},{"nombre":"B","r":0.4,"n":150},{"nombre":"C","r":0.45,"n":90}]',0,0), (7,'Vacío','r','[]',0,0);"#,
    )
    .unwrap();
    let p = nuevo(&mut con, "pregunta", "¿?", None);
    for (t, r) in [("revision", "3"), ("certeza", "9"), ("metaanalisis", "6"), ("metaanalisis", "7")] {
        unir(&con, p, t, r, "").unwrap();
        assert!(candidatos(&con, t, "", false).unwrap().iter().any(|e| e.referencia == r && e.existe));
    }
    assert!(unir(&con, p, "revision", "99", "").is_err() && unir(&con, p, "certeza", "3", "").is_err());
    let e = nodos(&con).unwrap().remove(0).evidencia;
    assert_eq!(e[0].texto, "PRISMA: 3 registros identificados, 0 duplicados, 3 cribados, 1 leído a texto completo; incluidos: 1 estudio en 1 publicación. Por decidir: 1.");
    assert_eq!((e[1].texto.as_str(), e[1].revision), ("Certeza ⊕⊕◯◯ baja: 5 estudios, 1200 participantes; HR = 0,83 [0,75; 0,91].", Some(3)));
    assert!(e[2].texto.starts_with("r = 0,44 [IC 95\u{a0}% 0,31; 0,56]") && e[2].texto.contains("k = 3, p = 0,006, I² = 0\u{a0}%"), "{}", e[2].texto);
    assert!(e[3].texto.starts_with("Todavía no hay"));
    let e = nodos_en(&con, true).unwrap().remove(0).evidencia;
    assert!(e[1].texto.starts_with("Certainty ⊕⊕◯◯ low: 5 studies, 1200 participants; HR = 0.83 [0.75; 0.91]"), "{}", e[1].texto);
    assert!(e[2].texto.starts_with("r = 0.44 [95% CI 0.31, 0.56]") && e[2].texto.contains("p = .006"), "{}", e[2].texto);
    // si se borra, se dice
    con.execute("DELETE FROM revisiones", []).unwrap();
    let v = nodos(&con).unwrap();
    assert!(!v[0].evidencia[0].existe && !v[0].evidencia[1].existe && v[0].evidencia[2].existe);
    assert_eq!((v[0].evidencia[0].titulo.as_str(), v[0].evidencia[1].texto.starts_with("Certeza ⊕⊕◯◯ baja")), ("Propósito y mortalidad", true), "y qué decía al unirla");
}
