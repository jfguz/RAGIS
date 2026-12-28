use super::*;

fn pasaje(pagina: Option<i64>, seccion: &str, texto: &str) -> Pasaje {
    Pasaje { id: 1, doc_id: 1, titulo: "x".into(), autores: String::new(), anio: None, pagina, seccion: seccion.into(), texto: texto.into(), saltos: vec![] }
}

/// Lo que se avisa de un artículo con ese resumen y ese método: la clase y las dos cifras, o la cifra y lo que sale.
fn avisos(resumen: &str, metodo: &str) -> Vec<String> {
    de_pasajes(&[pasaje(Some(1), "", resumen), pasaje(Some(3), "Método", metodo)]).iter().map(|c| format!("{} {}{}", c.clase, c.valores.join("/"), if c.sale.is_empty() { String::new() } else { format!(" → {}", c.sale) })).collect()
}

#[test]
fn la_misma_medida_con_dos_cifras() {
    for (resumen, metodo, sale) in [
        // el del encargo, con frases inventadas
        ("Participaron 107 personas (M = 34,33 años; DE = 10,64) de tres gimnasios.", "La muestra fue de 107 participantes, con una edad media de 35,90 años (DE = 4,90).", vec!["edad 34,33/35,90", "desviacion 10,64/4,90"]),
        ("We surveyed 574 students (N = 574; mean age = 31.54, 46.7% female).", "The sample had 574 students. The mean age was 31.50 years. Women (47.3%) and men took part.", vec!["edad 31.54/31.50", "mujeres 46.7/47.3"]),
        ("Data came from a national study (N = 8351; range: 50–101 years of age).", "It included 8351 adults (range = 28–101 years of age).", vec!["rango 50–101/28–101"]),
        // el número de personas, en letras
        ("Sixty-one nurses took part (mean age = 40.2).", "We recruited 61 nurses with a mean age of 42.0 years.", vec!["edad 40.2/42.0"]),
        ("Participaron ciento siete docentes, con una edad media de 40,2 años.", "La muestra tuvo 107 docentes; la edad media fue de 41,9 años.", vec!["edad 40,2/41,9"]),
        // sin decir cuántos, solo si la del resumen no vuelve a salir
        ("Older adults took part (mean age = 71.4).", "The mean age was 73.9 years.", vec!["edad 71.4/73.9"]),
        // esa cifra sale en otro sitio, pero no es una edad
        ("Older adults took part (mean age = 71.4).", "The mean age was 73.9 years. Scores were computed. The scale explained 71.4 of the variance.", vec!["edad 71.4/73.9"]),
        // la misma desviación con dos decimales: es el mismo grupo aunque no se diga de cuántos, o se digan varios
        ("We surveyed adults (mean age = 39.17, SD = 10.93).", "Of the 3,529 individuals assessed, we kept 3,504 adults. Their mean age was 36.87 years (SD = 10.93).", vec!["edad 39.17/36.87"]),
        // «self-control» no es un grupo de control
        ("We measured self-control in 200 students (mean age = 16.3).", "The 200 students had a mean age of 14.0 years.", vec!["edad 16.3/14.0"]),
        ("The mean age of the participants was 68.9 years.", "The mean (SD) age of the participants was 66.6 ± 6.1 years.", vec!["edad 68.9/66.6"]),
        ("We surveyed 673 adults (mean age = 38.4).", "The age of participants ranged from 18 to 76 years (M = 36.1; SD = 11.4).", vec!["edad 38.4/36.1"]),
    ] {
        assert_eq!(avisos(resumen, metodo), sale, "{resumen}");
    }
    let v = de_pasajes(&[pasaje(Some(1), "", "We surveyed 200 adults (N = 200; mean age = 31.54)."), pasaje(Some(4), "Método", "The 200 adults had a mean age of 36.2 years. More text.")]);
    assert_eq!((v.len(), v[0].n), (1, Some(200)));
    assert_eq!(v[0].lados.iter().map(|l| (l.pagina, l.texto.as_str())).collect::<Vec<_>>(), [(Some(1), "mean age = 31.54"), (Some(4), "mean age of 36.2")]);
    assert_eq!(v[0].lados[1].frase, "The 200 adults had a mean age of 36.2 years.");
}

/// Un aviso falso es peor que callar: todo esto se parece a una contradicción y no lo es.
#[test]
fn lo_que_no_se_contradice_se_calla() {
    for (resumen, metodo) in [
        // redondeado y cortado
        ("N = 300 adults (mean age = 45.7).", "The 300 adults had a mean age of 45.68 years."),
        ("N = 300 adults (mean age = 45).", "The 300 adults had a mean age of 45.68 years."),
        ("300 personas (edad media de 45,7 años).", "La edad media de los participantes fue 45.7 años (N = 300)."),
        // dos grupos del mismo tamaño, dos muestras, dos estudios, dos momentos
        ("Two groups took part. The mean age was 45.7 (N = 100).", "The control group had 100 adults with a mean age of 47.1 years. The yoga group had 100 adults with a mean age of 44.3 years."),
        ("We studied 100 adults (mean age = 45.7).", "In the control group, 100 adults had a mean age of 47.1 years."),
        ("In Study 1, 200 adults took part (mean age = 45.7).", "In Study 2, 200 adults took part (mean age = 38.2)."),
        ("Older adults took part (mean age = 71.4).", "A second sample was added. The mean age was 73.9 years."),
        ("At baseline, 200 adults had a mean age of 45.7.", "At follow-up, 200 adults had a mean age of 47.9."),
        // los que empezaron y los que quedaron
        ("Sixty-one students (mean age = 19.26) participated, and data from 56 participants were analyzed.", "The final sample had 56 participants (mean age = 19.34)."),
        ("We recruited 120 adults (mean age = 45.7).", "The final sample had 98 adults (mean age = 44.9)."),
        // la del resumen es la de un grupo, y sale en su tabla
        ("Older adults took part (mean age = 71.4).", "The mean age was 73.9 years. For men, the mean age was 71.4 years."),
        // una desviación con un decimal coincide por casualidad
        ("We recruited 120 adults (mean age = 45.7, SD = 9.1).", "The final sample had 98 adults (mean age = 44.9, SD = 9.1)."),
        // de otros
        ("We studied 100 adults (mean age = 45.7).", "Smith et al. studied 100 adults with a mean age of 51.2 years."),
        ("We studied 100 adults (mean age = 45.7).", "Prior studies had 100 adults with a mean age of 51.2 years (Smith, 2019)."),
        // solo ellas, o solo ellos
        ("We studied 100 adults (mean age = 45.7).", "The 100 participants who were women had a mean age of 44.2 years."),
        // el rango que se pedía y el que salió
        ("We studied 100 adults aged 18 to 65.", "The 100 adults were aged 21 to 63 years."),
        ("We studied 100 adults aged 18 to 65.", "Inclusion criteria: 100 adults aged 21 to 70 years."),
        // quien no contesta
        ("We studied 100 adults (60 women and 38 men).", "Two did not report their gender."),
        ("", "We studied 100 adults (60 women and 38 men). Two did not report their gender."),
        ("", "We studied 100 adults; of them, 60 women and 38 men came back."),
    ] {
        assert_eq!(avisos(resumen, metodo), Vec::<String>::new(), "{resumen} | {metodo}");
    }
    // en la introducción y en la discusión se habla de otros
    let v = [pasaje(Some(1), "", "We studied 100 adults (mean age = 45.7)."), pasaje(Some(9), "Discusión", "The 100 adults had a mean age of 51.2 years.")];
    assert_eq!(de_pasajes(&v), []);
}

#[test]
fn las_partes_suman_el_total() {
    assert_eq!(avisos("", "Participaron 279 estudiantes (180 mujeres y 126 hombres)."), ["suma 180/126 → 306"]);
    assert_eq!(avisos("", "We studied 107 adults (60 women and 43 men)."), ["suma 60/43 → 103"]);
    assert_eq!(avisos("", "We studied 200 adults: 120 women (65%) and 80 men (35%)."), ["reparto 120/65 % → 60.0 %"]);
    assert_eq!(avisos("", "We studied 200 adults: 120 women (60%) and 80 men (40%)."), Vec::<String>::new());
}

#[test]
fn el_porcentaje_de_una_tabla_sale_de_su_base() {
    let tabla = |mal: &str, nota: &str| {
        format!("Table 1. Characteristics. {nota}\n\n| | Total (n = 200) |\n|---|---|\n| Sex | |\n| Female | 120 (60.0) |\n| Male | 80 (40.0) |\n| Education | |\n| School | 50 (25.0) |\n| College | 150 ({mal}) |\n| Faith | |\n| Yes | 130 (65.0) |\n| No | 70 (35.0) |")
    };
    let mira = |t: &str| de_pasajes(&[pasaje(Some(5), "Tablas", t)]);
    let v = mira(&tabla("57.0", ""));
    assert_eq!(v.iter().map(|c| (c.clase, c.valores.clone(), c.sale.as_str(), c.lados[0].texto.as_str(), c.lados[0].pagina)).collect::<Vec<_>>(), [("base", vec!["150".to_string(), "57.0 %".into()], "75.0 %", "150 (57.0)", Some(5))]);
    assert!(v[0].lados[0].frase.contains("Education · College"));
    // bien, o con una explicación: redondeo, pesos, casos que faltan, otra base
    for t in [tabla("75.0", ""), tabla("75.1", ""), tabla("57.0", "Percentages are weighted."), tabla("57.0", "").replace("| School | 50 (25.0) |", "| School | 40 (20.0) |"), tabla("57.0", "").replace("(60.0)", "(55.0)").replace("(40.0)", "(45.0)").replace("(65.0)", "(61.0)")] {
        assert_eq!(mira(&t), [], "{t}");
    }
}

#[test]
fn los_numeros_en_letras() {
    for (t, n) in [("sixty-one", 61), ("one hundred and seven", 107), ("Two hundred twenty-three", 223), ("one thousand two hundred", 1200), ("ciento siete", 107), ("sesenta y uno", 61), ("mil doscientas", 1200), ("doscientos cuarenta y dos", 242), ("cien", 100)] {
        assert_eq!(de_letras(t), n, "{t}");
    }
    assert_eq!(gentes("Sixty-one university students took part, and 56 participants stayed.").into_iter().collect::<Vec<_>>(), [56, 61]);
}

/// Lo que se avisa en cada artículo, para mirar a mano si es verdad. `RAGIS_BD` es una biblioteca; `RAGIS_TEXTOS`, un archivo con un
/// artículo por línea ({id, titulo, pasajes: [{pagina, seccion, texto}]}). `RAGIS_VER=1` enseña además todo lo que se lee.
/// `RAGIS_BD=…/ragis.sqlite cargo test --lib avisos_de_una_biblioteca -- --ignored --nocapture`
#[test]
#[ignore = "lee una biblioteca de verdad"]
fn avisos_de_una_biblioteca() {
    let mut todos: Vec<(String, String, Vec<Pasaje>)> = vec![];
    if let Ok(bd) = std::env::var("RAGIS_BD") {
        let con = crate::db::abrir(std::path::Path::new(&bd)).unwrap();
        let ids: Vec<(i64, String)> = con.prepare("SELECT id, titulo FROM documentos WHERE propio=0 AND id IN (SELECT doc_id FROM pasajes)").unwrap().query_map([], |r| Ok((r.get(0)?, r.get(1)?))).unwrap().map(|x| x.unwrap()).collect();
        todos.extend(ids.into_iter().map(|(id, t)| (id.to_string(), t, crate::biblioteca::pasajes_de(&con, id).unwrap())));
    }
    if let Ok(f) = std::env::var("RAGIS_TEXTOS") {
        for l in std::fs::read_to_string(f).unwrap().lines() {
            let x: serde_json::Value = serde_json::from_str(l).unwrap();
            let ps = x["pasajes"].as_array().unwrap().iter().map(|p| pasaje(p["pagina"].as_i64(), p["seccion"].as_str().unwrap(), p["texto"].as_str().unwrap())).collect();
            todos.push((x["id"].as_str().unwrap().into(), x["titulo"].as_str().unwrap().into(), ps));
        }
    }
    let ver = std::env::var("RAGIS_VER").is_ok();
    let (mut con_aviso, mut con_dos, t) = (0, 0, std::time::Instant::now());
    for (id, titulo, ps) in &todos {
        let v = de_pasajes(ps);
        con_aviso += usize::from(!v.is_empty());
        for c in &v {
            println!("[{id}] {} · {} n={:?} {:?} → {}", titulo.chars().take(50).collect::<String>(), c.clase, c.n, c.valores, c.sale);
            c.lados.iter().for_each(|l| println!("      p. {:?} «{}»  ({})", l.pagina, l.texto, l.frase));
        }
        let leidos: Vec<Dato> = ps.iter().zip(zonas(ps)).filter_map(|(p, z)| Some((p, z?))).flat_map(|(pas, z)| if pas.texto.contains("|---") { tablas::edades(pas, z) } else { datos(&limpio(&pas.texto), pas, z) }).collect();
        // en cuántos había algo que comparar: sin eso, callar no tiene mérito
        con_dos += usize::from(leidos.iter().any(|a| a.zona == Zona::Cabeza && leidos.iter().any(|b| b.zona == Zona::Cuerpo && a.medida == b.medida)));
        if ver {
            leidos.iter().for_each(|d| println!("  [{id}] {:?} {} {} n={:?} {:?} p. {:?} {} «{}»", d.zona, d.medida, d.escrito, d.n, d.marcas, d.lado.pagina, if d.varios { "varios" } else { "" }, d.lado.texto));
        }
    }
    println!("{} artículos, {con_dos} con la misma medida en el resumen y en el método, {con_aviso} con aviso, {:?}", todos.len(), t.elapsed());
}
