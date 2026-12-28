use super::*;

fn pasaje(id: i64, t: &str) -> Pasaje {
    Pasaje { id, texto: t.into(), seccion: "**Resultados**".into(), pagina: Some(4), ..Default::default() }
}

#[test]
fn se_encuentran_las_limitaciones() {
    let f = |t: &str, s: &str| Frase { texto: t.into(), seccion: s.into(), ..Default::default() };
    let v = [f("El puntaje aumentó con la edad.", "Discusión"), f("Entre las limitaciones de esta investigación se encuentran el muestreo no probabilístico.", "Discusión"), f("Tampoco hubo hombres.", "Discusión")];
    assert_eq!(limites(&v).iter().map(|x| x.texto.as_str()).collect::<Vec<_>>(), [v[1].texto.as_str(), v[2].texto.as_str()]);
    assert!(limites(&v[..1]).is_empty());
    assert!(limites(&[f("Physical limitations were measured with the SF-36.", "Método")]).is_empty());
}

#[test]
fn sin_frase_no_hay_idea() {
    let f = |t: &str| Frase { texto: t.into(), pagina: Some(4), seccion: "Resultados".into(), ..Default::default() };
    let fs = [f("La muestra fue de 950 mujeres residentes en la capital."), f("Se hallaron dos factores que explican el 50 % de la varianza.")];
    let v = json!({"ideas": [
        {"frase": 2, "tipo": "hallazgo", "idea": "La escala tiene dos factores que explican el 50 % de la varianza."},
        // una cifra que la frase no trae
        {"frase": 1, "tipo": "metodo", "idea": "Participaron 950 mujeres de 18 a 82 años."},
        // repetida, frase que no existe y tipo que no existe
        {"frase": 2, "tipo": "hallazgo", "idea": "Dos factores explican la mitad de la varianza."},
        {"frase": 9, "tipo": "hallazgo", "idea": "Predice menos mortalidad en todas las edades."},
        {"frase": 0, "tipo": "limite", "idea": "El muestreo no fue probabilístico."},
        {"frase": 1, "tipo": "otro", "idea": "Un tipo que no existe en la lista."}]});
    let r: Vec<(String, String, String)> = comprobar(&v, &fs).into_iter().map(|x| (x.tipo, x.estado, x.cita)).collect();
    assert_eq!(r.len(), 2);
    assert_eq!((r[0].0.as_str(), r[0].1.as_str(), r[0].2.as_str()), ("hallazgo", "propuesta", fs[1].texto.as_str()));
    assert_eq!((r[1].0.as_str(), r[1].1.as_str()), ("metodo", "revisar"));
}

#[test]
fn las_cifras_se_comparan_por_su_valor() {
    assert!(!inventa_cifras("La correlación fue de -0,31 con 42 personas.", "r = -.31 (p = .046), n = 42"));
    assert!(inventa_cifras("El 73 % lo dijo.", "La mayoría lo dijo."));
}

#[test]
fn lo_de_otros_no_es_hallazgo_propio() {
    let f = |s: &str, t: &str| Frase { texto: t.into(), seccion: s.into(), ..Default::default() };
    let en = |tipo: &str, s: &str, t: &str| tipo_real(tipo, &f(s, t));
    assert_eq!(en("hallazgo", "Introducción", "La evidencia empírica ha revelado asociaciones con la salud."), "antecedente");
    assert_eq!(en("hallazgo", "", "A meta-analysis concluded that depression was associated with suicide (Franklin et al., 2017)."), "antecedente");
    assert_eq!(en("hallazgo", "Discussion", "Layrón-Folgado et al. (2022) found that higher levels were typical."), "antecedente");
    assert_eq!(en("hallazgo", "Discusión", "Los resultados difieren del estudio original de Crumbaugh y Maholick (1964)."), "hallazgo");
    assert_eq!(en("hallazgo", "Discussion", "In line with Hill (2014), our results show lower mortality."), "hallazgo");
    assert_eq!(en("hallazgo", "Reliability", "Cronbach's alpha was .82, above the threshold of .70 (Nunnally, 1978)."), "hallazgo");
    assert_eq!(en("metodo", "Método", "Se utilizó la versión de Noblejas de la Flor (1994)."), "metodo");
    assert_eq!(en("concepto", "Introducción", "Se plantea la hipótesis de dos o más factores."), "objetivo");
    assert_eq!(en("concepto", "Introducción", "El sentido es la importancia percibida de la vida (Steger, 2009)."), "concepto");
}

#[test]
fn los_trozos_no_llevan_referencias_ni_tablas() {
    let frase = "El propósito en la vida se asocia con menos soledad en personas mayores. ";
    let mut ps: Vec<Pasaje> = (1..=4).map(|i| pasaje(i, &frase.repeat(50))).collect();
    ps.push(Pasaje { seccion: "Referencias".into(), ..pasaje(5, frase) });
    ps.push(pasaje(6, "| Edad | n |\n|---|---|\n| 60 | 12 |"));
    let t = trozos(&ps);
    assert_eq!(t.iter().map(Vec::len).collect::<Vec<_>>(), [50, 50, 50, 50]);
    assert_eq!((t[0][0].seccion.as_str(), t[0][0].pagina), ("Resultados", Some(4)));
    assert!(trozos(&[]).is_empty());
}

#[test]
fn se_guardan_se_corrigen_y_se_respetan() {
    let c = crate::db::de_prueba("ideas");
    c.execute("INSERT INTO documentos(id,tipo,titulo,autores,anio,creado,modificado) VALUES (1,'texto','Uno','Paz, L.',2019,0,0)", []).unwrap();
    c.execute("INSERT INTO pasajes(doc_id, orden, pagina, seccion, texto) VALUES (1,0,3,'Discusión','El propósito se asocia con menos soledad en personas mayores.')", []).unwrap();
    assert!(anadir(&c, 1, "hallazgo", "Se asocia", "Esta frase no está en ninguna parte").is_err());
    let id = anadir(&c, 1, "hallazgo", "El propósito va con menos soledad.", "El propósito se asocia con menos soledad en personas mayores.").unwrap();
    let v = listar(&c, Some(1), false).unwrap();
    assert_eq!((v[0].pagina, v[0].fuente.as_str(), v[0].estado.as_str()), (Some(3), "Paz, 2019", "aceptada"));
    assert_eq!(editar(&c, id, &json!({"estado": "descartada"})).unwrap().estado, "descartada");
    assert!(listar(&c, None, false).unwrap().is_empty() && listar(&c, None, true).unwrap().len() == 1);
    assert!(editar(&c, id, &json!({"tipo": "x"})).is_err() && editar(&c, 99, &json!({})).is_err());
    assert_eq!(resumen(&c).unwrap()["sin_leer"], 0);
}

#[test]
fn lo_dudoso_no_se_da_por_seguro() {
    for (idea, cita) in [
        ("La asociación no se debió a causalidad inversa.", "The association was also unlikely to be due to reverse causality."),
        ("Centrarse solo en el acceso no será suficiente; se recomienda acompañarlo.", "Interventions that focus only on access are unlikely to be adequate on their own."),
        ("El muestreo por conveniencia reduce la generalización.", "The use of convenience sampling may limit the generalizability of the findings."),
        ("El propósito protege la memoria.", "El propósito podría proteger la memoria."),
    ] {
        assert_eq!(estado_de(idea, cita), "revisar", "{idea}");
    }
    for (idea, cita) in [
        ("Es improbable que se deba a causalidad inversa.", "The association was unlikely to be due to reverse causality."),
        ("El propósito puede proteger la memoria.", "Purpose may protect memory."),
        ("En mayo participaron 40 personas.", "Forty (40) people took part in the spring."),
    ] {
        assert_eq!(estado_de(idea, cita), "propuesta", "{idea}");
    }
}
