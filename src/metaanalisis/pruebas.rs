use super::*;

fn cerca(a: f64, b: f64, tol: f64) -> bool {
    (a - b).abs() < tol
}

#[test]
fn distribuciones() {
    assert!(cerca(chi2_sup(4.5, 2.0), (-2.25f64).exp(), 1e-9));
    assert!(cerca(chi2_sup(3.841_458_8, 1.0), 0.05, 1e-6));
    assert!(cerca(normal_cdf(1.959_964), 0.975, 1e-6));
    assert!(cerca(t_bilateral(2.228_138_85, 10.0), 0.05, 1e-6));
    assert!(cerca(t_cuantil(0.05, 10.0), 2.228_138_85, 1e-5));
    assert!(cerca(ln_gamma(5.0), 24f64.ln(), 1e-10));
}

#[test]
fn efectos_fijos_y_aleatorios() {
    // tres estudios con la misma varianza (0,04): cuentas comprobadas a mano
    let est = |y: f64| Estudio { estimacion: Some(y), ee: Some(0.2), ..Default::default() };
    let r = calcular(&Entrada { medida: "generico".into(), estudios: vec![est(0.2), est(0.5), est(0.8)], titulo: String::new(), metodo: Metodo::Dl, ..Default::default() }).unwrap();
    assert!(cerca(r.fijo.estimacion, 0.5, 1e-12));
    assert!(cerca(r.fijo.ee, (0.04f64 / 3.0).sqrt(), 1e-12));
    assert!(cerca(r.q, 4.5, 1e-9));
    assert!(cerca(r.i2, 2.5 / 4.5 * 100.0, 1e-9));
    assert!(cerca(r.tau2, 0.05, 1e-9));
    assert!(cerca(r.aleatorio.ee, (0.09f64 / 3.0).sqrt(), 1e-12));
    assert!(cerca(r.p_q, (-2.25f64).exp(), 1e-9));
    assert!(r.egger.is_none()); // misma precisión: la regresión no está definida
    let svg = bosque_svg(&r, "Prueba <b>", false);
    assert!(svg.starts_with("<svg") && svg.contains("Prueba &lt;b&gt;") && svg.contains("Efectos aleatorios"));
    assert!(bosque_svg(&r, "", true).contains("Forest plot"));
    // y dicho con palabras, para quien no lo ve
    assert!(svg.contains(" role=\"img\"><title>Prueba &lt;b&gt;</title><desc>3 estudios · ") && svg.contains("I² = 56 %; τ² = 0,050.</desc>"), "{svg}");
    let e = embudo_svg(&r, true);
    assert!(e.contains(" role=\"img\"><title>Funnel plot</title><desc>Studies: ") && e.contains("Common effect: 0.50."), "{e}");
    assert_eq!(r.sin_uno.len(), 3);
    assert!(cerca(r.sin_uno[0]["estimacion"].as_f64().unwrap(), 0.65, 1e-9));
    assert!(embudo_svg(&r, true).contains("<circle"));
}

#[test]
fn medidas_y_conversiones() {
    let (z, v) = efecto("r", &Estudio { r: Some(0.5), n: Some(103.0), ..Default::default() }).unwrap();
    assert!(cerca(z, 0.5f64.atanh(), 1e-12) && cerca(v, 0.01, 1e-12));
    let (g, _) = efecto("smd", &Estudio { m1: Some(12.0), de1: Some(4.0), m2: Some(10.0), de2: Some(4.0), n1: Some(20.0), n2: Some(20.0), ..Default::default() }).unwrap();
    assert!(cerca(g, 0.5 * (1.0 - 3.0 / 151.0), 1e-4)); // la aproximación clásica, casi igual a la exacta
    let (l, v) = efecto("or", &Estudio { estimacion: Some(2.0), li: Some(1.0), ls: Some(4.0), ..Default::default() }).unwrap();
    assert!(cerca(l, 2f64.ln(), 1e-12) && cerca(v.sqrt(), 4f64.ln() / (2.0 * Z95), 1e-12));
    let (l2, _) = efecto("or", &Estudio { a: Some(10.0), b: Some(20.0), c: Some(5.0), d2: Some(25.0), ..Default::default() }).unwrap();
    assert!(cerca(l2, 2.5f64.ln(), 1e-12));
    let (rr, vrr) = efecto("rr", &Estudio { a: Some(10.0), b: Some(90.0), c: Some(20.0), d2: Some(80.0), ..Default::default() }).unwrap();
    assert!(cerca(rr, 0.5f64.ln(), 1e-12) && cerca(vrr, 0.13, 1e-12));
    assert!(efecto("rr", &Estudio { a: Some(-1.0), b: Some(90.0), c: Some(20.0), d2: Some(80.0), ..Default::default() }).is_err());
    assert!(efecto("r", &Estudio { r: Some(1.2), n: Some(50.0), ..Default::default() }).is_err());
    let c = convertir("r", 0.3).unwrap();
    assert!(cerca(c["d"].as_f64().unwrap(), 0.6 / 0.91f64.sqrt(), 1e-9));
    assert!(cerca(convertir("d", c["d"].as_f64().unwrap()).unwrap()["r"].as_f64().unwrap(), 0.3, 1e-9));
    let mal = calcular(&Entrada { medida: "r".into(), estudios: vec![Estudio { r: Some(0.3), n: Some(50.0), ..Default::default() }, Estudio::default()], titulo: String::new(), metodo: Metodo::Reml, ..Default::default() });
    assert!(mal.is_err());
    // con datos variados hay prueba de Egger
    let est: Vec<Estudio> = [(0.30, 40.0), (0.25, 120.0), (0.45, 30.0), (0.10, 400.0), (0.35, 60.0)]
        .iter()
        .map(|&(r, n)| Estudio { r: Some(r), n: Some(n), ..Default::default() })
        .collect();
    let r = calcular(&Entrada { medida: "r".into(), estudios: est, titulo: String::new(), metodo: Metodo::Reml, ..Default::default() }).unwrap();
    assert!(r.egger.is_some() && r.prediccion.is_some());
    assert!(r.aleatorio.estimacion > 0.1 && r.aleatorio.estimacion < 0.45);
}

#[test]
fn empieza_con_las_filas_de_la_matriz() {
    use crate::matriz::{self, Celda};
    let mut con = crate::db::de_prueba("meta_matriz");
    con.execute_batch("INSERT INTO documentos(id,tipo,titulo,autores,anio,creado,modificado) VALUES (1,'texto','Uno','Paz, L.',2019,0,0),(2,'texto','Dos','Soto, A.',2020,0,0),(3,'texto','Tres','Gil, M.',2021,0,0);").unwrap();
    let m = matriz::crear(&mut con, "M", &matriz::columnas_de_serie(), &[1, 2, 3], None).unwrap();
    for (doc, n, efecto) in [(1, "103 adultos", "r = .50, p < .001"), (2, "1.240", "r = −0,30"), (3, "80", "OR = 0.71, 95% CI [0.58, 0.87]")] {
        for (c, v) in [("n", n), ("efecto", efecto)] {
            matriz::guardar_celda(&con, m, doc, c, &Celda { valor: v.into(), cita: "frase".into(), pagina: Some(4), estado: "comprobada".into() }, "x").unwrap();
        }
    }
    let r = guardados::de_matriz(&con, m, "r", &[]).unwrap();
    let datos: Vec<_> = r.iter().map(|s| (s.doc_id.unwrap(), s.r, s.n)).collect();
    assert!(datos.contains(&(1, Some(0.5), Some(103.0))) && datos.contains(&(2, Some(-0.3), Some(1240.0))) && datos.contains(&(3, None, Some(80.0))), "{datos:?}");
    let o = guardados::de_matriz(&con, m, "or", &[3]).unwrap();
    assert_eq!((o.len(), o[0].estimacion, o[0].li, o[0].ls, o[0].pagina), (1, Some(0.71), Some(0.58), Some(0.87), Some(4)));
    let id = guardados::guardar(&con, None, &Entrada { medida: "r".into(), titulo: "Mío".into(), estudios: r, metodo: Metodo::Dl, ..Default::default() }).unwrap();
    assert!(guardados::guardar(&con, None, &Entrada { medida: "x".into(), titulo: "a".into(), estudios: vec![], metodo: Metodo::Reml, ..Default::default() }).is_err());
    let e = guardados::leer(&con, id).unwrap();
    let c = calcular(&e).unwrap();
    assert_eq!((c.k, c.descartados.len()), (2, 1));
    assert_eq!(c.metodo, Metodo::Dl);
    let g = guardados::guion_r(&e);
    assert!(g.contains("method = \"DL\"") && !g.contains("knha") && guardados::guion_r(&Entrada { metodo: Metodo::Reml, ..e.clone() }).contains("method = \"REML\", test = \"knha\""), "{g}");
    assert!(g.contains("escalc(measure = \"ZCOR\"") && g.contains("NA") && g.contains("transf = transf.ztor") && !g.contains("Prueba"), "{g}");
    assert_eq!(guardados::listar(&con).unwrap()[0]["estudios"], 3);
    // con lo que se compara, el guion lleva las dos columnas y las dos comparaciones
    let mut e = Entrada { grupo: "Población".into(), moderador: "Edad \"media\"".into(), metodo: Metodo::Reml, ..e };
    (e.estudios[0].grupo, e.estudios[0].moderador) = ("Mayores".into(), Some(71.5));
    guardados::guardar(&con, Some(id), &e).unwrap();
    let e = guardados::leer(&con, id).unwrap();
    let g = guardados::guion_r(&e);
    for x in ["grupo = c(\"Mayores\", NA, NA)", "moderador = c(71.5, NA, NA)", "mods = ~ grupo, data = comp, method = \"FE\"", "mods = ~ moderador, data = d, method = \"REML\", test = \"knha\"", "xlab = \"Edad  media \""] {
        assert!(g.contains(x), "{x}\n{g}");
    }
    assert!(burbujas_svg(&calcular(&e).unwrap(), "Edad", false).ends_with("</svg>"));
}

/// El preprint y el artículo que en la revisión se unieron como un mismo estudio, y la g que trae la matriz.
#[test]
fn dos_publicaciones_del_mismo_estudio() {
    use crate::matriz::{self, Celda};
    let mut con = crate::db::de_prueba("meta_mismo");
    con.execute_batch("INSERT INTO documentos(id,tipo,titulo,autores,anio,doi,creado,modificado) VALUES (1,'texto','Sentido y vejez (preprint)','Paz, L.',2019,'10.1/PRE',0,0),(2,'texto','Sentido y vejez','Paz, L.',2020,'',0,0),(3,'texto','Otro','Gil, M.',2021,'10.1/otro',0,0);
        INSERT INTO revisiones(id,nombre,creada) VALUES (1,'R',0);
        INSERT INTO registros(id,revision_id,titulo,doi,clave,creado,estudio_de) VALUES (1,1,'Meaning and age','10.1/pre','a',0,NULL),(2,1,'Sentido y vejez.','','b',0,1),(3,1,'Otro','10.1/otro','c',0,NULL);").unwrap();
    let s = |doc, r| Estudio { nombre: format!("E{doc}"), doc_id: Some(doc), r: Some(r), n: Some(80.0), ..Default::default() };
    let mut e = Entrada { medida: "r".into(), estudios: vec![s(1, 0.3), s(2, 0.35), s(3, 0.1)], ..Default::default() };
    let v = guardados::mismo_estudio(&con, &e).unwrap();
    assert!(v.len() == 1 && v[0].contains("son el mismo estudio: 1. «E1»; 2. «E2»."), "{v:?}");
    e.estudios.remove(1);
    assert!(guardados::mismo_estudio(&con, &e).unwrap().is_empty());

    // lo que se avisa llega con el resultado
    e.estudios.push(s(1, 0.3));
    assert!(calcular(&e).unwrap().avisos.concat().contains("mismas cifras"));

    let m = matriz::crear(&mut con, "M", &matriz::columnas_de_serie(), &[1, 2], None).unwrap();
    for (doc, v) in [(1, "g = 0.52"), (2, "d = 0.52")] {
        matriz::guardar_celda(&con, m, doc, "efecto", &Celda { valor: v.into(), cita: String::new(), pagina: None, estado: "comprobada".into() }, "x").unwrap();
    }
    let mut v = guardados::de_matriz(&con, m, "smd", &[]).unwrap();
    v.sort_by_key(|s| s.doc_id);
    assert_eq!(v.iter().map(|s| (s.d, s.corregida)).collect::<Vec<_>>(), [(Some(0.52), true), (Some(0.52), false)]);
}

#[test]
fn como_se_escribe_y_se_dibuja() {
    assert_eq!([p_escrita(0.028, false), p_escrita(0.028, true), p_escrita(0.0004, false), p_escrita(0.0004, true), p_escrita(1.0, false)], ["= 0,028", "= .028", "< 0,001", "< .001", "= 1,000"]);
    let s = |d| Estudio { d: Some(d), n1: Some(30.0), n2: Some(30.0), ..Default::default() };
    let r = calcular(&Entrada { medida: "smd".into(), estudios: vec![s(0.2), s(0.5)], ..Default::default() }).unwrap();
    assert!(bosque_svg(&r, "", false).contains("← más alto en el grupo 2") && bosque_svg(&r, "", true).contains("higher in group 1 →"));
}

/// Dos filas de un estudio y una de otro, con la misma varianza: la media es (0,2 + 0,4 + 0,9)/3 = 0,5; los residuos sumados por
/// estudio, −0,4 y 0,4; y el error típico robusto, √(2 · (0,16 + 0,16))/3 = 0,8/3.
#[test]
fn varias_filas_de_un_mismo_estudio() {
    let s = |doc, y| Estudio { nombre: format!("Fila {y}"), doc_id: Some(doc), estimacion: Some(y), ee: Some(0.5), ..Default::default() };
    let de = |v: Vec<Estudio>| calcular(&Entrada { medida: "generico".into(), metodo: Metodo::Dl, estudios: v, ..Default::default() }).unwrap().robusto;
    let (m, r) = de(vec![s(1, 0.2), s(1, 0.4), s(2, 0.9)]).unwrap();
    assert_eq!((m, r.gl), (2, Some(1.0)));
    assert!((r.estimacion - 0.5).abs() < 1e-12 && (r.ee - 0.8 / 3.0).abs() < 1e-12 && (r.ls - r.estimacion - 12.7062047 * r.ee).abs() < 1e-6, "{r:?}");
    // ni con todas las filas de estudios distintos, ni con todas del mismo, ni con efectos idénticos
    assert!(de(vec![s(1, 0.2), s(2, 0.4), s(3, 0.9)]).is_none() && de(vec![s(1, 0.2), s(1, 0.9)]).is_none() && de(vec![s(1, 0.2), s(1, 0.2), s(2, 0.2)]).is_none());
    // sin artículo, por el nombre
    let n = |nombre: &str, y| Estudio { nombre: nombre.into(), doc_id: None, ..s(0, y) };
    assert_eq!(de(vec![n("Lee, 2010", 0.2), n("lee, 2010 ", 0.4), n("", 0.9), n("", 0.1)]).unwrap().0, 3);
}
