use super::super::traer::{traer, Encargo, Traido};
use super::super::{codigos, guardar, memos, poner_por, propios, recortes, refi, Ficha, Filtro};
use super::super::refi::NIVELES;
use super::*;
use crate::util::Res;

fn crear(con: &Connection, nombre: &str) -> i64 {
    guardar(con, None, &Ficha { nombre: nombre.into(), ..Default::default() }).unwrap()
}

fn trae(con: &mut Connection, bytes: &[u8], quien: &str, elige: &[(usize, &str)]) -> Res<Traido> {
    traer(con, bytes, &Encargo { quien: quien.into(), elige: elige.iter().map(|(i, x)| (*i, x.to_string())).collect(), ..Default::default() })
}

fn marcar(con: &Connection, doc: i64, que: &str, nota: &str, codigos: &[i64], quien: &str) -> i64 {
    let t = Texto::de(con, doc).unwrap();
    let s = t.buscar(que).unwrap();
    con.execute("INSERT INTO recortes(doc_id,texto,nota,creado,desde,hasta) VALUES (?,?,?,0,?,?)", params![doc, t.trozo(s), nota, s.0, s.1]).unwrap();
    let r = con.last_insert_rowid();
    poner_por(con, r, codigos, quien).unwrap();
    r
}

/// Cada recorte: lo que dice, su nota y sus códigos con quién los puso.
fn hay(con: &Connection) -> Vec<(String, String, Vec<String>)> {
    let nombres: HashMap<i64, String> = codigos(con).unwrap().into_iter().map(|c| (c.id, c.nombre)).collect();
    let mut v: Vec<_> = recortes(con, &Filtro::default())
        .unwrap()
        .into_iter()
        .map(|r| {
            let mut c: Vec<String> = con.prepare("SELECT codigo_id, quien FROM recorte_codigos WHERE recorte_id=?").unwrap().query_map([r.id], |f| Ok(format!("{}·{}", nombres[&f.get::<_, i64>(0)?], f.get::<_, String>(1)?))).unwrap().map(Result::unwrap).collect();
            c.sort();
            (r.texto, r.nota, c)
        })
        .collect();
    v.sort();
    v
}

const P1: &str = "Ana: ¿Está sola?\nLuis: Sí, sola. Mi nieta es todo.\nAna: ¿Y los domingos?\nLuis: Sí, sola. Voy a misa con Carmen.";

/// Dos personas codifican la misma entrevista, cada una en su equipo: lo de las dos queda junto y cada código, de quien lo puso.
#[test]
fn lo_codificado_se_junta_con_lo_de_la_entrevista_que_ya_esta() {
    let codifica = |nombre: &str, texto: &str, que: &[(&str, &str, &str)]| {
        let mut con = crate::db::de_prueba(&format!("juntar_{nombre}"));
        let doc = propios::guardar(&mut con, "P1", texto, "").unwrap();
        for (trozo, nota, codigo) in que {
            let c = codigos(&con).unwrap().into_iter().find(|c| c.nombre == *codigo).map(|c| c.id).unwrap_or_else(|| crear(&con, codigo));
            marcar(&con, doc, trozo, nota, &[c], nombre);
        }
        con
    };
    let mut a = codifica("Ana", P1, &[("Mi nieta es todo.", "ojo", "Familia"), ("Voy a misa", "", "Fe")]);
    let b = codifica("Beto", P1, &[("Mi nieta es todo.", "la nieta", "Sostén"), ("Mi nieta es todo", "", "Familia"), ("¿Y los domingos?", "", "Fe")]);
    let de_b = refi::proyecto(&b, "B", "").unwrap().bytes;
    let h = trae(&mut a, &de_b, "Ana", &[]).unwrap();
    assert_eq!((h.entrevistas, h.ya_estaban, h.recortes, h.sumados, h.codigos), (0, 1, 2, 1, 1));
    assert_eq!((h.textos[0].como, h.textos[0].porque, h.textos[0].con.as_str(), h.textos[0].trozos), (UNIR, "igual", "P1", 3));
    let s = |t: &str| t.to_string();
    let todo = vec![(s("Mi nieta es todo"), s(""), vec![s("Familia·Beto")]), (s("Mi nieta es todo."), s("ojo\nla nieta"), vec![s("Familia·Ana"), s("Sostén·Beto")]), (s("Voy a misa"), s(""), vec![s("Fe·Ana")]), (s("¿Y los domingos?"), s(""), vec![s("Fe·Beto")])];
    assert_eq!(hay(&a), todo);
    // otra vez, no añade nada; y al revés, queda lo mismo en los dos equipos
    let h = trae(&mut a, &de_b, "Ana", &[]).unwrap();
    assert_eq!((h.recortes, h.sumados, h.codigos), (0, 0, 0));
    assert_eq!(hay(&a), todo);
    let mut b = b;
    trae(&mut b, &refi::proyecto(&a, "A", "").unwrap().bytes, "Beto", &[]).unwrap();
    let codigos_de = |con: &Connection| hay(con).into_iter().map(|x| (x.0, x.2)).collect::<Vec<_>>();
    assert_eq!(codigos_de(&b), codigos_de(&a));

    // la de aquí ya no lleva los nombres: lo codificado entra en su sitio, con las palabras de aquí
    let sin = P1.replace("Luis", "[Persona 1]").replace("Carmen", "[Persona 2]");
    let mut c = codifica("Zoe", &sin, &[("Mi nieta es todo.", "", "Familia")]);
    let otra = codifica("Dani", P1, &[("Voy a misa con Carmen.", "", "Fe"), ("Mi nieta es todo.", "", "Fe")]);
    let bytes = refi::proyecto(&otra, "D", "").unwrap().bytes;
    let h = trae(&mut c, &bytes, "", &[]).unwrap();
    assert_eq!((h.textos[0].como, h.textos[0].porque, h.recortes, h.sumados), (UNIR, "cambiado", 1, 1));
    assert_eq!(hay(&c), [(s("Mi nieta es todo."), s(""), vec![s("Familia·Zoe"), s("Fe·Dani")]), (s("Voy a misa con [Persona 2]."), s(""), vec![s("Fe·Dani")])]);
    let nombres: i64 = c.query_row("SELECT count(*) FROM pasajes WHERE texto LIKE '%Carmen%' OR texto LIKE '%Luis%'", [], |r| r.get(0)).unwrap();
    assert_eq!(nombres, 0, "el nombre que se quitó no vuelve");
    // si se pide, entra como otra; y lo que no se puede elegir, no
    assert_eq!(trae(&mut c, &bytes, "", &[(0, ENTREVISTA)]).unwrap().entrevistas, 1);
    assert!(trae(&mut a, &de_b, "", &[(0, ENTREVISTA)]).is_err());
    assert_eq!(trae(&mut a, &de_b, "", &[(0, NO)]).unwrap().ya_estaban, 0);
}

/// Lo que aún no se ha comparado a ciegas no se mezcla con lo de nadie más.
#[test]
fn a_ciegas_no_se_junta_nada() {
    let mut a = crate::db::de_prueba("juntar_ciegas");
    let doc = propios::guardar(&mut a, "P1", P1, "").unwrap();
    let c = crear(&a, "Fe");
    marcar(&a, doc, "Voy a misa", "", &[c], "Ana");
    let bytes = refi::proyecto(&a, "A", "").unwrap().bytes;
    a.execute("DELETE FROM recortes", []).unwrap();
    a.execute("INSERT INTO cod_segundas(doc_id, persona, unidad, unidades, creada) VALUES (?,'Beto','frase','[]',0)", [doc]).unwrap();
    let h = trae(&mut a, &bytes, "", &[]).unwrap();
    assert_eq!((h.textos[0].como, h.textos[0].porque, h.recortes, h.ya_estaban), (NO, "ciegas", 0, 0));
    assert!(trae(&mut a, &bytes, "", &[(0, UNIR)]).is_err());
    a.execute("UPDATE cod_segundas SET comparada=1", []).unwrap();
    assert_eq!(trae(&mut a, &bytes, "", &[]).unwrap().recortes, 1);
}

const ESTUDIO: &str = "Loneliness and faith in older adults living alone\nA. Smith, B. Jones\nhttps://doi.org/10.1234/abcd.5678\n\nAbstract\nWe studied 107 older adults who live alone and attend services every week in three towns.\n\nMethods\nParticipants answered a survey about faith and loneliness at home, with help when they asked for it.\n\nResults\nFaith was related to lower loneliness in every town that we visited during the year.\n\nReferences\nDoe, J. (2010). Being alone. Journal of Age, 1(1), 1-10.";

/// Un artículo no entra como entrevista: si está en la biblioteca, lo codificado va con él; si no, entra como artículo.
#[test]
fn los_articulos_van_con_los_articulos() {
    let xml = |texto: &str| {
        let esta = |que: &str| (texto[..texto.find(que).unwrap()].chars().count(), que.chars().count());
        let ((a, n), (b, m)) = (esta("Faith was related to lower loneliness"), esta("Participants answered a survey"));
        let qde = format!("<Project origin=\"Otro\"><CodeBook><Codes><Code guid=\"1\" name=\"Fe\"/></Codes></CodeBook><Sources><TextSource name=\"smith2019.pdf\" plainTextPath=\"internal://a.txt\"><PlainTextSelection startPosition=\"{a}\" endPosition=\"{}\"><Description>p. 9. importa</Description><Coding><CodeRef targetGUID=\"1\"/></Coding></PlainTextSelection><PlainTextSelection startPosition=\"{b}\" endPosition=\"{}\"/></TextSource><TextSource name=\"P1\" plainTextPath=\"internal://b.txt\"/></Sources></Project>", a + n, b + m);
        crate::word::comprimir(&[("project.qde".into(), qde), ("Sources/a.txt".into(), texto.into()), ("Sources/b.txt".into(), P1.into())]).unwrap()
    };
    // no está: se propone como artículo, y se puede cambiar
    let mut con = crate::db::de_prueba("traer_articulos");
    let h = trae(&mut con, &xml(ESTUDIO), "", &[]).unwrap();
    assert_eq!((h.articulos, h.entrevistas, h.recortes), (1, 1, 2));
    assert_eq!(h.textos.iter().map(|t| (t.como, t.porque)).collect::<Vec<_>>(), [(ARTICULO, "parece"), (ENTREVISTA, "")]);
    let (titulo, doi, propio): (String, String, bool) = con.query_row("SELECT titulo, doi, propio FROM documentos WHERE propio=0", [], |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?))).unwrap();
    assert_eq!((titulo.as_str(), doi.as_str(), propio), ("smith2019", "10.1234/abcd.5678", false));
    let mut otra = crate::db::de_prueba("traer_articulos_b");
    assert_eq!(trae(&mut otra, &xml(ESTUDIO), "", &[(0, ENTREVISTA)]).unwrap().entrevistas, 2);
    let sin = traer(&mut crate::db::de_prueba("traer_articulos_c"), &xml(ESTUDIO), &Encargo { sin_biblioteca: true, ..Default::default() }).unwrap();
    assert_eq!((sin.articulos, sin.textos[0].como), (0, NO), "quien no puede añadir artículos no los añade por aquí");

    // está, leído de otra manera y con sus páginas: lo codificado se busca en su texto
    let mut con = crate::db::de_prueba("traer_articulos_d");
    con.execute("INSERT INTO documentos(id, titulo, creado, modificado, hash, tipo) VALUES (7, 'Loneliness and faith in older adults living alone', 0, 0, 'h', 'texto')", []).unwrap();
    for (i, (pagina, t)) in [(1, "Loneliness and faith in older adults living alone"), (2, "Participants an-\nswered a survey about faith"), (3, "Faith was related  to lower lone-\nliness in every town")].iter().enumerate() {
        con.execute("INSERT INTO pasajes(doc_id, orden, pagina, seccion, texto) VALUES (7,?,?,'',?)", params![i as i64, pagina, t]).unwrap();
    }
    let h = trae(&mut con, &xml(ESTUDIO), "", &[]).unwrap();
    assert_eq!((h.articulos, h.ya_estaban, h.recortes), (0, 1, 2));
    let v: Vec<(i64, Option<i64>, String, String)> = con.prepare("SELECT doc_id, pagina, texto, nota FROM recortes ORDER BY pagina").unwrap().query_map([], |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?, r.get(3)?))).unwrap().map(Result::unwrap).collect();
    assert_eq!(v[0], (7, Some(2), "Participants an-\nswered a survey".into(), String::new()));
    assert_eq!((v[1].1, v[1].3.as_str()), (Some(3), "p. 9. importa"), "la nota de otro programa se queda como está");
    assert_eq!(trae(&mut con, &xml(ESTUDIO), "", &[]).unwrap().recortes, 0);
}

/// Lo que RAGIS exporta dice qué es un artículo: en otro equipo no entra como entrevista, y en el suyo no se duplica.
#[test]
fn un_articulo_vuelve_como_articulo() {
    let con = crate::db::de_prueba("vuelve_a");
    con.execute("INSERT INTO documentos(id, titulo, autores, anio, doi, creado, modificado, hash, tipo) VALUES (7, 'Fe y edad', 'Smith, A.', 2019, '10.1234/x.1', 0, 0, 'h', 'texto')", []).unwrap();
    con.execute("INSERT INTO pasajes(doc_id, orden, pagina, seccion, texto) VALUES (7,0,4,'','La fe de los mayores que viven solos se mantiene con los años, según dicen en las tres visitas que se les hicieron a lo largo del estudio.')", []).unwrap();
    let c = crear(&con, "Fe");
    con.execute("INSERT INTO recortes(doc_id,pagina,texto,nota,creado) VALUES (7,4,'se mantiene con los años','clave',0)", []).unwrap();
    poner_por(&con, con.last_insert_rowid(), &[c], "Ana").unwrap();
    con.execute("INSERT INTO memos(titulo,texto,doc_id,creado,modificado) VALUES ('Sobre Smith','Ojo.',7,0,0)", []).unwrap();
    let bytes = refi::proyecto(&con, "A", "").unwrap().bytes;
    let mut b = crate::db::de_prueba("vuelve_b");
    let h = trae(&mut b, &bytes, "", &[]).unwrap();
    assert_eq!((h.articulos, h.entrevistas, h.recortes, h.memos), (1, 0, 1, 1));
    let d: (String, String, i64, String, bool) = b.query_row("SELECT titulo, autores, anio, doi, propio FROM documentos", [], |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?, r.get(3)?, r.get(4)?))).unwrap();
    assert_eq!(d, ("Fe y edad".into(), "Smith, A.".into(), 2019, "10.1234/x.1".into(), false));
    let de = |con: &Connection| con.query_row("SELECT pagina, nota, desde FROM recortes", [], |r| Ok((r.get::<_, i64>(0)?, r.get::<_, String>(1)?, r.get::<_, Option<i64>>(2)?))).unwrap();
    assert_eq!(de(&b), (4, "clave".into(), None));
    let mut con = con;
    let h = trae(&mut con, &bytes, "", &[]).unwrap();
    assert_eq!((h.ya_estaban, h.recortes, h.sumados, h.memos, de(&con).1.as_str()), (1, 0, 0, 0, "clave"));
    assert_eq!(memos(&con).unwrap().len(), 1);
}

#[test]
fn que_parece_un_articulo() {
    assert!(parece_articulo(ESTUDIO));
    let sin_doi = ESTUDIO.replace("https://doi.org/10.1234/abcd.5678", "");
    assert!(parece_articulo(&sin_doi) && !parece_articulo(&sin_doi.replace("References", "Notas")));
    // una entrevista, aunque hable de un artículo y acabe con sus referencias
    let habla = format!("Ana: Resumen\nLuis: hola\n{}Referencias\nhttps://doi.org/10.1234/abcd", "Ana: ¿y?\nLuis: nada\n".repeat(4));
    assert!(!parece_articulo(P1) && !parece_articulo(&habla) && !parece_articulo(""));
    assert_eq!([sin_lugar("p. 12. ojo"), sin_lugar("min 1:02:03"), sin_lugar("min 0:20. a. b"), sin_lugar("p. ej. esto"), sin_lugar("minuto 3")], [(Some(12), "ojo"), (None, ""), (None, "a. b"), (None, "p. ej. esto"), (None, "minuto 3")]);
}

/// Lo que no cabe dice qué pasa y qué hacer, y no «no es un proyecto».
#[test]
fn demasiado_hondo_lo_dice() {
    let mut con = crate::db::de_prueba("traer_hondo");
    let zip = |n: usize| crate::word::comprimir(&[("project.qde".into(), format!("<Project><CodeBook><Codes>{}{}</Codes></CodeBook></Project>", (0..n).map(|i| format!("<Code guid=\"{i}\" name=\"c{i}\">")).collect::<String>(), "</Code>".repeat(n)))]).unwrap();
    let e = format!("{:?}", trae(&mut con, &zip(400), "", &[]).unwrap_err());
    assert!(e.contains("200 niveles") && e.contains("vuelve a exportarlo"), "{e}");
    assert_eq!(trae(&mut con, &zip(NIVELES), "", &[]).unwrap().codigos, NIVELES);
    // y lo que entra, sale entero
    let bytes = refi::proyecto(&con, "x", "").unwrap().bytes;
    let mut b = crate::db::de_prueba("traer_hondo_b");
    assert_eq!(trae(&mut b, &bytes, "", &[]).unwrap().codigos, NIVELES);
}
