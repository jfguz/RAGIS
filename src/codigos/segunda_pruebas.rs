use super::super::{guardar as crear, historia, poner_por, propios, saturacion, Ficha};
use super::*;

const TEXTO: &str = "Entrevistadora: ¿Vive sola?\nP1: Sí, sola. A veces… me pesa. El Dr. Lamas dice que salga.\nEntrevistadora: ¿Y el coro?\nP1: El coro me salvó.\nCanto los jueves.";

fn base() -> (Connection, i64, [i64; 3]) {
    let mut con = crate::db::de_prueba("segunda");
    let doc = propios::guardar(&mut con, "P1", TEXTO, "").unwrap();
    let c = ["Soledad", "Grupo", "Salud"].map(|n| crear(&con, None, &Ficha { nombre: n.into(), ..Default::default() }).unwrap());
    (con, doc, c)
}

fn subrayar(con: &Connection, doc: i64, que: &str, codigos: &[i64], quien: &str) -> i64 {
    let a = TEXTO[..TEXTO.find(que).unwrap()].chars().count();
    con.execute("INSERT INTO recortes(doc_id,texto,creado,desde,hasta) VALUES (?,?,0,?,?)", params![doc, que, a, a + que.chars().count()]).unwrap();
    let r = con.last_insert_rowid();
    poner_por(con, r, codigos, quien).unwrap();
    r
}

fn compara(con: &mut Connection, id: i64) -> Res<()> {
    let s = obtener(con, id)?;
    comparar(con, &s)
}

#[test]
fn el_texto_se_parte_en_frases_o_en_intervenciones() {
    let t: Vec<char> = TEXTO.chars().collect();
    let de = |u: &str, f: &str| unidades(&t, u, f).into_iter().map(|(a, b)| t[a..b].iter().collect::<String>()).collect::<Vec<_>>();
    assert_eq!(de("frase", "Entrevistadora"), ["P1: Sí, sola.", "A veces… me pesa.", "El Dr. Lamas dice que salga.", "P1: El coro me salvó.", "Canto los jueves."]);
    assert_eq!(de("parrafo", "Entrevistadora"), ["P1: Sí, sola. A veces… me pesa. El Dr. Lamas dice que salga.", "P1: El coro me salvó.", "Canto los jueves."]);
    assert_eq!(de("parrafo", "").len(), 5);
    assert_eq!(voces(&t), [("Entrevistadora".to_string(), 2), ("P1".to_string(), 2)]);
}

/// Lo que se cambia después de ver los desacuerdos no mueve el acuerdo, y nadie se compara consigo mismo.
#[test]
fn el_acuerdo_se_mide_una_vez() {
    let (mut con, doc, [soledad, grupo, salud]) = base();
    let largo = subrayar(&con, doc, "Sí, sola. A veces… me pesa.", &[soledad], "Ana");
    let coro = subrayar(&con, doc, "El coro me salvó.", &[grupo], "Ana");
    assert!(empezar(&con, doc, "ana", "frase", "").is_err(), "Ana ya la codificó");
    let id = empezar(&con, doc, " Beto ", "frase", "Entrevistadora").unwrap();
    assert!(empezar(&con, doc, "Eva", "frase", "").is_err(), "una segunda por entrevista");
    let s = |c: &Connection| obtener(c, id).unwrap();
    // Beto: soledad en las dos primeras, salud en la tercera, y grupo donde Ana no lo puso
    for (u, c) in [(0, vec![soledad]), (1, vec![soledad]), (2, vec![salud]), (4, vec![grupo])] {
        marcar(&con, &s(&con), u, &c).unwrap();
    }
    assert!(!suya(&con, &s(&con)).unwrap().to_string().contains("Ana"));
    assert!(compara(&mut con, id).is_err(), "aún no ha terminado");
    terminar(&con, &s(&con), true).unwrap();
    assert!(marcar(&con, &s(&con), 0, &[]).is_err());
    con.execute("UPDATE cod_segundas SET terminada=terminada-10", []).unwrap();
    con.execute("UPDATE codigos SET creado=creado-20", []).unwrap();
    let tarde = crear(&con, None, &Ficha { nombre: "Tarde".into(), ..Default::default() }).unwrap();
    subrayar(&con, doc, "Canto los jueves.", &[tarde], "Ana");
    compara(&mut con, id).unwrap();
    let r = resumen(&con).unwrap();
    let m = r["medidas"]["frase"].clone();
    let tablas: Vec<_> = m["codigos"].as_array().unwrap().iter().map(|c| (c["nombre"].as_str().unwrap().to_string(), c["tabla"].clone())).collect();
    assert_eq!(tablas, [("Grupo".to_string(), json!([0.0, 1.0, 1.0, 3.0])), ("Salud".into(), json!([0.0, 0.0, 1.0, 4.0])), ("Soledad".into(), json!([2.0, 0.0, 0.0, 3.0]))]);
    // (3/5 − 0,68) / 0,32 = −0,25, hecha a mano; Soledad, 1; Salud, 0
    assert!((m["codigos"][0]["kappa"].as_f64().unwrap() + 0.25).abs() < 1e-9 && m["mayor"] == 1.0 && m["mediana"] == 0.0);
    let v = comparada(&con, &s(&con)).unwrap();
    assert_eq!((v["primera"].as_str().unwrap(), v["tarde"].clone()), ("Ana", json!(["Tarde"])));
    let casos: Vec<_> = v["desacuerdos"].as_array().unwrap().iter().map(|d| (d["unidad"].clone(), d["casos"][0]["codigo"].as_i64().unwrap(), d["casos"][0]["de"].clone())).collect();
    assert_eq!(casos, [(json!(2), salud, json!(2)), (json!(3), grupo, json!(1)), (json!(4), grupo, json!(2))]);
    // resolver cambia los recortes, y no la medida
    let decide = |u, c, d: &str| Decide { unidad: u, codigo: c, decision: d.into(), razon: "porque sí".into(), como: "consenso".into(), quien: "Ana y Beto".into() };
    let resuelve = |con: &mut Connection, d: &Decide| {
        let s = obtener(con, id).unwrap();
        resolver(con, &s, d)
    };
    let de = |con: &Connection, r: i64| con.query_row("SELECT count(*) FROM recorte_codigos WHERE recorte_id=?", [r], |x| x.get::<_, i64>(0)).unwrap();
    let cuantos = |con: &Connection, c: i64| con.query_row("SELECT count(*) FROM recorte_codigos WHERE codigo_id=?", [c], |x| x.get::<_, i64>(0)).unwrap();
    let quien = |con: &Connection| con.query_row("SELECT quien FROM recorte_codigos WHERE recorte_id=?", [coro], |x| x.get::<_, String>(0)).unwrap();
    con.execute("UPDATE recorte_codigos SET quien='Ana' WHERE recorte_id=?", [coro]).unwrap();
    resuelve(&mut con, &decide(3, grupo, "no")).unwrap();
    assert_eq!(de(&con, coro), 0);
    resuelve(&mut con, &decide(3, grupo, "")).unwrap();
    assert_eq!((de(&con, coro), quien(&con)), (1, "Ana".into()), "se deshace, con quién lo puso");
    let n: i64 = con.query_row("SELECT count(*) FROM recortes", [], |r| r.get(0)).unwrap();
    resuelve(&mut con, &decide(2, salud, "si")).unwrap();
    assert_eq!(cuantos(&con, salud), 1);
    resuelve(&mut con, &decide(2, salud, "no")).unwrap();
    assert_eq!((cuantos(&con, salud), con.query_row("SELECT count(*) FROM recortes", [], |r| r.get::<_, i64>(0)).unwrap()), (0, n));
    assert!(resuelve(&mut con, &decide(0, soledad, "no")).is_err(), "ahí coinciden");
    poner_por(&con, largo, &[], "Ana").unwrap();
    assert_eq!(resumen(&con).unwrap()["medidas"]["frase"]["codigos"], m["codigos"]);
    // ni se borra ni se repite: se aparta, con su razón
    assert!(compara(&mut con, id).is_err() && terminar(&con, &s(&con), false).is_err() && quitar(&con, &s(&con), false).is_err());
    apartar(&con, &s(&con), "no había leído el libro de códigos").unwrap();
    assert!(empezar(&con, doc, "Beto", "frase", "").is_err());
    assert_eq!(resumen(&con).unwrap()["medidas"], json!({}));
    empezar(&con, doc, "Eva", "frase", "").unwrap();
    assert!(apartar(&con, &s(&con), "").is_err());
}

/// Lo de dentro cuenta para el código que lo contiene: si uno puso «Viudez» y otra «Pérdidas», en «Pérdidas» coinciden.
#[test]
fn un_codigo_lleva_lo_de_los_que_cuelgan_de_el() {
    let (mut con, doc, [soledad, ..]) = base();
    let viudez = crear(&con, None, &Ficha { nombre: "Viudez".into(), padre_id: Some(soledad), ..Default::default() }).unwrap();
    subrayar(&con, doc, "El coro me salvó.", &[viudez], "");
    let id = empezar(&con, doc, "Beto", "parrafo", "").unwrap();
    marcar(&con, &obtener(&con, id).unwrap(), 3, &[soledad]).unwrap();
    terminar(&con, &obtener(&con, id).unwrap(), true).unwrap();
    compara(&mut con, id).unwrap();
    let r = resumen(&con).unwrap();
    let c = &r["medidas"]["parrafo"]["codigos"];
    assert_eq!((c[0]["nombre"].clone(), c[0]["tabla"].clone()), (json!("Soledad"), json!([1.0, 0.0, 0.0, 4.0])));
    assert_eq!((c[1]["nombre"].clone(), c[1]["tabla"].clone()), (json!("Soledad › Viudez"), json!([0.0, 1.0, 0.0, 4.0])));
}

#[test]
fn la_historia_del_libro_de_codigos() {
    let (mut con, doc, [soledad, grupo, salud]) = base();
    let q = |p: &str| historia::Quien { persona: "Ana".into(), porque: p.into() };
    let f = |n: &str, d: &str, padre| Ficha { nombre: n.into(), descripcion: d.into(), padre_id: padre, ..Default::default() };
    let coro = historia::guardar(&mut con, None, &f("Coro", "Cantar", None), &q("")).unwrap();
    historia::guardar(&mut con, Some(coro), &f("Cantar", "Cantar con otros", Some(grupo)), &q("era más que el coro")).unwrap();
    historia::guardar(&mut con, Some(coro), &f("Cantar", "Cantar con otros", Some(grupo)), &q("nada")).unwrap();
    let r = subrayar(&con, doc, "El coro me salvó.", &[grupo], "Ana");
    subrayar(&con, doc, "Canto los jueves.", &[grupo], "Ana");
    assert!(historia::dividir(&mut con, grupo, &f("Vacío", "", None), &[], &q("")).is_err());
    let jueves = historia::dividir(&mut con, grupo, &f("Salvarse", "", None), &[r], &q("dos cosas distintas")).unwrap();
    historia::unir(&mut con, salud, soledad, &q("")).unwrap();
    historia::borrar(&mut con, jueves, &q("al final no")).unwrap();
    let v: Vec<_> = historia::listar(&con).unwrap().into_iter().map(|x| format!("{}|{}|{}|{}|{}|{}", x["codigo"].as_str().unwrap(), x["que"].as_str().unwrap(), x["antes"].as_str().unwrap(), x["despues"].as_str().unwrap(), x["recortes"], x["porque"].as_str().unwrap())).collect();
    assert_eq!(
        v[..8],
        ["Salvarse|borrado|||1|al final no", "Salud|unido||Soledad|0|", "Grupo|dividido||Salvarse|1|dos cosas distintas", "Grupo › Cantar|definicion|Cantar|Cantar con otros|0|era más que el coro", "Grupo › Cantar|sitio||Grupo|0|era más que el coro", "Grupo › Cantar|nombre|Coro|Cantar|0|era más que el coro", "Coro|creado||Cantar|0|", "Grupo|creado|||0|"]
    );
    assert_eq!(v.len(), 9, "los de antes de que hubiera historia salen con su fecha: {v:?}");
}

#[test]
fn cuantos_codigos_nuevos_aporta_cada_entrevista() {
    let (mut con, uno, [soledad, grupo, salud]) = base();
    let diez = propios::guardar(&mut con, "P10", &format!("{TEXTO}\nP10"), "").unwrap();
    let dos = propios::guardar(&mut con, "P2", &format!("{TEXTO}\nP2"), "").unwrap();
    propios::guardar(&mut con, "P3", &format!("{TEXTO}\nP3"), "").unwrap();
    subrayar(&con, uno, "El coro me salvó.", &[grupo], "");
    subrayar(&con, diez, "El coro me salvó.", &[grupo, soledad], "");
    subrayar(&con, dos, "Sí, sola.", &[soledad], "");
    let de = |o: &str| {
        let v = saturacion::calcular(&con, o).unwrap();
        assert_eq!((v["sin_codificar"][0]["titulo"].clone(), v["sin_usar"].clone()), (json!("P3"), json!(1)), "{salud} no está en ninguna");
        v["entrevistas"].as_array().unwrap().iter().map(|e| (e["titulo"].as_str().unwrap().to_string(), e["nuevos"].clone(), e["acumulados"].as_i64().unwrap())).collect::<Vec<_>>()
    };
    assert_eq!(de(""), [("P1".to_string(), json!(["Grupo"]), 1), ("P10".into(), json!(["Soledad"]), 2), ("P2".into(), json!([]), 2)]);
    assert_eq!(de("titulo"), [("P1".to_string(), json!(["Grupo"]), 1), ("P2".into(), json!(["Soledad"]), 2), ("P10".into(), json!([]), 2)]);
}

/// Cuarenta intervenciones y tres códigos, de los recortes a la kappa. Lo esperado se calculó aparte, con statsmodels 0.15 (kappa e
/// intervalo) y scikit-learn (kappa), desde estas mismas marcas.
#[test]
fn el_acuerdo_es_el_que_da_otro_programa() {
    let mut con = crate::db::de_prueba("kappa");
    let texto: String = (0..40).map(|i| format!("P1: Dijo la cosa número {i} — así 🙂.\n")).collect();
    let doc = propios::guardar(&mut con, "P1", &texto, "").unwrap();
    let nuevo = |n: &str, padre| crear(&con, None, &Ficha { nombre: n.into(), padre_id: padre, ..Default::default() }).unwrap();
    let padre = nuevo("Pérdidas", None);
    let (hijo, otro) = (nuevo("Viudez", Some(padre)), nuevo("Trabajo", None));
    let marcas = [
        (padre, "0000100010010100010001011100001100000000", "0000111100010100000011011100001100000000"),
        (hijo, "1101001000100000000100000000001000000000", "1101101000101000000110010000101100000100"),
        (otro, "0011001001101010110100111001010010100001", "1011111010101010100100111000101011100111"),
    ];
    let puso = |de: usize, i: usize| marcas.iter().filter(|m| [m.1, m.2][de].as_bytes()[i] == b'1').map(|m| m.0).collect::<Vec<_>>();
    let t = Texto::de(&con, doc).unwrap();
    let u = unidades(&t.letras, "parrafo", "");
    assert_eq!(u.len(), 40);
    for (i, (a, b)) in u.iter().enumerate().filter(|x| !puso(0, x.0).is_empty()) {
        con.execute("INSERT INTO recortes(doc_id,texto,creado,desde,hasta) VALUES (?,?,0,?,?)", params![doc, t.trozo((*a, *b)), a, b]).unwrap();
        poner_por(&con, con.last_insert_rowid(), &puso(0, i), "").unwrap();
    }
    let id = empezar(&con, doc, "Beto", "parrafo", "").unwrap();
    let s = obtener(&con, id).unwrap();
    (0..40).for_each(|i| marcar(&con, &s, i, &puso(1, i)).unwrap());
    terminar(&con, &s, true).unwrap();
    compara(&mut con, id).unwrap();
    let m = resumen(&con).unwrap()["medidas"]["parrafo"].clone();
    let sale: Vec<_> = m["codigos"].as_array().unwrap().iter().map(|c| (c["nombre"].as_str().unwrap().to_string(), c["tabla"].clone(), [&c["kappa"], &c["li"], &c["ls"]].map(|x| x.as_f64().unwrap()))).collect();
    let debe = [
        ("Pérdidas", json!([15.0, 2.0, 6.0, 17.0]), [0.6029776675, 0.3616632850, 0.8442920500]),
        ("Pérdidas › Viudez", json!([7.0, 0.0, 7.0, 26.0]), [0.5652173913, 0.3017668940, 0.8286678886]),
        ("Trabajo", json!([14.0, 4.0, 9.0, 13.0]), [0.3596059113, 0.0812674045, 0.6379444182]),
    ];
    assert_eq!(sale.len(), 3);
    for (s, d) in sale.iter().zip(&debe) {
        assert!(s.0 == d.0 && s.1 == d.1 && s.2.iter().zip(d.2).all(|(x, y)| (x - y).abs() < 1e-9), "{s:?} no es {d:?}");
    }
    assert!((m["mediana"].as_f64().unwrap() - 0.5652173913).abs() < 1e-9 && m["entrevistas"] == 1 && m["unidades"] == 40);
}
