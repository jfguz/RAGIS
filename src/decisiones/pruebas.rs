use super::*;
use crate::formatos::Referencia;

fn clase_de(con: &Connection, cual: &str) -> Value {
    todo(con).unwrap()["clases"].as_array().unwrap().iter().find(|c| c["clase"] == cual).cloned().unwrap_or(Value::Null)
}

fn con_un_articulo(nombre: &str) -> (Connection, i64) {
    let con = crate::db::de_prueba(nombre);
    let r = Referencia { titulo: "El propósito en la vida".into(), autores: "Frankl, V.".into(), anio: Some(2023), doi: "10.1/a".into(), ..Default::default() };
    match biblioteca::guardar_referencia(&con, &r, "manual").unwrap() {
        biblioteca::Resultado::Nuevo { id, .. } => (con, id),
        x => panic!("{x:?}"),
    }
}

#[test]
fn elegir_los_datos_oficiales_se_deshace_entero() {
    let (mut con, id) = con_un_articulo("decisiones-referencia");
    assert_eq!(todo(&con).unwrap()["clases"], json!([]), "sin nada que decidir no hay clases");
    let oficial = Referencia { titulo: "El propósito en la vida".into(), autores: "Frankl, Viktor".into(), anio: Some(2026), doi: "10.1/a".into(), revista: "Logos".into(), ..Default::default() };
    pendientes::anotar_diferencias(&con, id, &["año: 2023 en tu referencia, 2026 en el registro".into()], Some(&oficial)).unwrap();
    let c = clase_de(&con, "referencia");
    assert_eq!((c["total"].as_i64(), c["lista"][0]["mia"]["anio"].as_i64(), c["lista"][0]["oficial"]["anio"].as_i64()), (Some(1), Some(2023), Some(2026)));
    for usar in [true, false] {
        diferencias(&mut con, id, usar).unwrap();
        assert!(clase_de(&con, "referencia").is_null());
        let d = deshacer_diferencias(&mut con, id).unwrap();
        assert_eq!((d.anio, d.autores.as_str(), d.revista.as_str(), d.doi.as_str(), d.doi_estado.as_str()), (Some(2023), "Frankl, V.", "", "10.1/a", ""));
        assert_eq!(clase_de(&con, "referencia"), c, "vuelve a esperar, con lo mismo delante");
        assert!(deshacer_diferencias(&mut con, id).is_err(), "no se deshace dos veces");
    }
    // editada después, deshacer se llevaría lo que se escribió
    diferencias(&mut con, id, true).unwrap();
    con.execute("UPDATE documentos SET revista='Otra', modificado=modificado+5 WHERE id=?", [id]).unwrap();
    assert!(deshacer_diferencias(&mut con, id).is_err());
}

#[test]
fn una_celda_decidida_vuelve_a_estar_por_revisar() {
    let (mut con, doc) = con_un_articulo("decisiones-celda");
    con.execute("INSERT INTO pasajes(doc_id, orden, pagina, texto) VALUES (?,0,4,'Participaron 120 personas jubiladas de Montevideo.')", [doc]).unwrap();
    let cols = matriz::limpiar_columnas(vec![matriz::columnas_de_serie().into_iter().find(|c| c.id == "n").unwrap()]).unwrap();
    let m = matriz::crear(&mut con, "Prueba", &cols, &[doc], None).unwrap();
    let ia = matriz::Celda { valor: "210".into(), cita: "Participaron 120 personas jubiladas".into(), pagina: Some(4), estado: "revisar".into() };
    matriz::guardar_celda(&con, m, doc, "n", &ia, "modelo").unwrap();
    let c = clase_de(&con, "celda");
    assert_eq!((c["total"].as_i64(), c["lista"][0]["se_ve"].as_bool(), c["lista"][0]["que"].as_str()), (Some(1), Some(true), Some(cols[0].nombre.as_str())));
    let hay = || json!({"valor": "210", "cita": "Participaron 120 personas jubiladas", "pagina": 4, "estado": "revisar"});
    // «Está bien así» no cambia nada de lo que dice; «No lo dice» la deja vacía. Las dos se deshacen
    for valor in ["210", ""] {
        let nueva = if valor.is_empty() { matriz::Celda { estado: "corregida".into(), ..Default::default() } } else { matriz::Celda { estado: "corregida".into(), ..ia.clone() } };
        matriz::corregir(&con, m, doc, "n", &hay(), &nueva, "Ana").unwrap();
        con.execute("UPDATE celdas SET quien='Ana'", []).unwrap();
        assert!(clase_de(&con, "celda").is_null());
        assert_eq!(deshacer_celda(&con, m, doc, "n").unwrap(), hay());
        assert_eq!(clase_de(&con, "celda"), c);
        assert_eq!(con.query_row("SELECT quien||antes FROM celdas", [], |r| r.get::<_, String>(0)).unwrap(), "[]");
        assert!(deshacer_celda(&con, m, doc, "n").is_err(), "por revisar no hay nada que deshacer");
    }
    // una frase que no está en el texto no basta para decidir
    con.execute("UPDATE celdas SET cita='Fueron doscientas diez personas de toda la región'", []).unwrap();
    assert_eq!(clase_de(&con, "celda")["lista"][0]["se_ve"], false);
}

#[test]
fn las_ideas_dudosas_van_delante_y_se_mandan_unas_pocas() {
    let (con, doc) = con_un_articulo("decisiones-ideas");
    for i in 0..12 {
        con.execute("INSERT INTO ideas(doc_id, tipo, idea, cita, pagina, estado, modelo, creada) VALUES (?,'hallazgo',?,'Una frase',1,?,'m',0)", params![doc, format!("Idea {i}"), if i == 9 { "revisar" } else { "propuesta" }]).unwrap();
    }
    let c = clase_de(&con, "idea");
    assert_eq!((c["total"].as_i64(), c["lista"].as_array().unwrap().len(), c["lista"][0]["idea"].as_str()), (Some(12), CUANTAS, Some("Idea 9")));
    // descartar y deshacer: vuelve a «revisar», no a «propuesta»
    let id = c["lista"][0]["id"].as_i64().unwrap();
    crate::ideas::editar(&con, id, &json!({"estado": "descartada"})).unwrap();
    assert_eq!(clase_de(&con, "idea")["total"], 11);
    assert_eq!(crate::ideas::editar(&con, id, &json!({"estado": "revisar"})).unwrap().estado, "revisar");
}
