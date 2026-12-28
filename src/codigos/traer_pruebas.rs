use super::super::{codigos, guardar as crear, guardar_memo, memos, poner, propios, recortes, refi, rutas, Ficha, Filtro, Memo};
use super::{sitio, Encargo, Traido};
use crate::util::Res;
use rusqlite::{params, Connection};

fn traer(con: &mut Connection, bytes: &[u8], quien: &str, probar: bool) -> Res<Traido> {
    super::traer(con, bytes, &Encargo { quien: quien.into(), probar, ..Default::default() })
}

/// Las cuentas, sin la lista de textos.
fn cuentas(t: &Traido) -> Traido {
    Traido { textos: vec![], entrevistas: t.entrevistas, articulos: t.articulos, codigos: t.codigos, recortes: t.recortes, memos: t.memos, ya_estaban: t.ya_estaban, sumados: t.sumados, otras: t.otras, sin_sitio: t.sin_sitio, personas: t.personas, otra_definicion: t.otra_definicion, sin_codigo: t.sin_codigo }
}

/// Cada recorte: su documento, lo que dice, si su sitio dice eso, sus códigos con su ruta y su nota.
fn todo(con: &Connection) -> Vec<(String, String, Vec<String>, String)> {
    let nombres = rutas(&codigos(con).unwrap());
    let mut v: Vec<_> = recortes(con, &Filtro::default())
        .unwrap()
        .into_iter()
        .map(|r| {
            let (a, b): (usize, usize) = con.query_row("SELECT desde, hasta FROM recortes WHERE id=?", [r.id], |f| Ok((f.get(0)?, f.get(1)?))).unwrap();
            assert_eq!(sitio::Texto::de(con, r.doc_id).unwrap().trozo((a, b)), r.texto);
            let mut c: Vec<String> = r.codigos.iter().map(|c| nombres[c].clone()).collect();
            c.sort();
            c.extend(con.prepare("SELECT DISTINCT quien FROM recorte_codigos WHERE recorte_id=? AND quien NOT IN ('','Ana') ORDER BY 1").unwrap().query_map([r.id], |f| f.get::<_, String>(0)).unwrap().map(|q| format!("de {}", q.unwrap())));
            (r.titulo, r.texto, c, r.nota)
        })
        .collect();
    v.sort();
    v
}

fn cuantos(con: &Connection) -> (i64, i64, i64, i64, i64) {
    con.query_row("SELECT (SELECT count(*) FROM documentos), (SELECT count(*) FROM codigos), (SELECT count(*) FROM recortes), (SELECT count(*) FROM memos), (SELECT count(*) FROM codigos_historia)", [], |r| {
        Ok((r.get(0)?, r.get(1)?, r.get(2)?, r.get(3)?, r.get(4)?))
    })
    .unwrap()
}

#[test]
fn lo_que_sale_de_aqui_vuelve_igual() {
    let mut a = crate::db::de_prueba("traer_a");
    let doc = propios::guardar(&mut a, "P1", "E: ¿Está sola?\n\nP: Sí, sola. Mi nieta es todo 😊.\nE: ¿Y los domingos?\nP: Sí, sola. «Bravísimos» & <largos>.", "").unwrap();
    propios::guardar(&mut a, "P2, sin codificar", "P: Hola.", "").unwrap();
    let padre = crear(&a, None, &Ficha { nombre: "Pérdidas".into(), descripcion: "Lo que \"falta\" & duele".into(), color: "3".into(), ..Default::default() }).unwrap();
    let hijo = crear(&a, None, &Ficha { nombre: "Soledad".into(), padre_id: Some(padre), ..Default::default() }).unwrap();
    let t = sitio::Texto::de(&a, doc).unwrap();
    let texto: String = t.letras.iter().collect();
    let en = |que: &str, vez: usize| texto.match_indices(que).nth(vez).map(|(i, _)| (texto[..i].chars().count(), texto[..i].chars().count() + que.chars().count())).unwrap();
    for (s, c, nota) in [(en("Sí, sola.", 1), vec![hijo], "la segunda vez"), (en("Mi nieta es todo 😊.", 0), vec![], ""), (en("«Bravísimos» & <largos>.", 0), vec![padre, hijo], "")] {
        a.execute("INSERT INTO recortes(doc_id,texto,nota,creado,desde,hasta) VALUES (?,?,?,0,?,?)", params![doc, t.trozo(s), nota, s.0, s.1]).unwrap();
        poner(&a, a.last_insert_rowid(), &c).unwrap();
    }
    a.execute("UPDATE recorte_codigos SET quien='Zoe «Z» & Cía' WHERE codigo_id=? AND recorte_id=(SELECT max(id) FROM recortes)", [padre]).unwrap();
    guardar_memo(&a, None, &Memo { titulo: "De P1".into(), texto: "Habla bajo.".into(), doc_id: Some(doc), ..Default::default() }).unwrap();
    guardar_memo(&a, None, &Memo { titulo: "De un código".into(), texto: "¿Es lo mismo que\nestar solo?".into(), codigo_id: Some(hijo), ..Default::default() }).unwrap();
    let bytes = refi::proyecto(&a, "T", "").unwrap().bytes;

    let mut b = crate::db::de_prueba("traer_b");
    let antes = cuantos(&b);
    let hecho = traer(&mut b, &bytes, "Ana", true).unwrap();
    assert_eq!(cuantos(&b), antes, "mirar no guarda nada");
    assert_eq!(cuentas(&hecho), Traido { entrevistas: 2, codigos: 2, recortes: 3, memos: 2, personas: 2, ..Default::default() });
    assert_eq!(cuentas(&traer(&mut b, &bytes, "Ana", false).unwrap()), cuentas(&hecho));
    assert_eq!(todo(&b), todo(&a));
    assert!(todo(&b).iter().any(|x| x.2.contains(&"de Zoe «Z» & Cía".to_string())), "cada código, de quien lo puso");
    // y los memos no crecen con cada ida y vuelta
    let dicen = |con: &Connection| memos(con).unwrap().into_iter().map(|m| (m.titulo, m.texto)).collect::<std::collections::BTreeSet<_>>();
    assert_eq!(dicen(&b), dicen(&a));
    let ficha = |con: &Connection| codigos(con).unwrap().into_iter().map(|c| (c.nombre, c.descripcion, c.color)).collect::<Vec<_>>();
    assert_eq!(ficha(&b), ficha(&a));
    let m = memos(&b).unwrap();
    let de = |t: &str| m.iter().find(|m| m.titulo == t).unwrap();
    assert!(de("De P1").documento == "P1" && de("De P1").propio && de("De un código").codigo_id.is_some());

    // otra vez, y en el proyecto del que salió: no se repite nada
    for con in [&mut a, &mut b] {
        let antes = cuantos(con);
        let x = traer(con, &bytes, "Ana", false).unwrap();
        assert_eq!((x.ya_estaban, x.entrevistas, x.codigos, x.memos, x.recortes, x.sumados), (2, 0, 0, 0, 0, 0));
        assert_eq!(cuantos(con), antes);
    }
}

/// Como lo escriben otros programas: renglones de Windows, marca de orden al principio, un trozo por cada código, identificadores en
/// mayúsculas o entre llaves, un prefijo en las etiquetas, el texto dentro del XML, y fuentes que no son texto.
const AJENO: &str = r##"<?xml version="1.0"?><!DOCTYPE x [<!ENTITY fuera SYSTEM "file:///etc/hosts">]>
<q:Project xmlns:q="urn:QDA-XML:project:1.0" name="Otro"><q:Users><q:User guid="U1" name="Ana"/><q:User guid="U2" name="Beto"/></q:Users>
<q:CodeBook><q:Codes><q:Code guid="{AAAA-1}" name="Trabajo" isCodable="true" color="#d9480e"><q:Description>Lo del &quot;oficio&quot;</q:Description>
 <q:Code guid="aaaa-2" name=" Dejar  de trabajar " isCodable="true"/></q:Code><q:Code guid="AAAA-3" name="Fe" isCodable="true"/></q:Codes>
 <q:Sets><q:Set guid="s" name="Grupo"><q:MemberCode targetGUID="aaaa-2"/></q:Set></q:Sets></q:CodeBook>
<q:Cases><q:Case guid="k" name="P1"><q:CodeRef targetGUID="aaaa-3"/><q:SourceRef targetGUID="t1"/></q:Case></q:Cases>
<q:Sources>
<q:TextSource guid="T1" name="P1" plainTextPath="internal://uno.txt"><q:Description>no es el texto</q:Description>
 <q:PlainTextSelection guid="1" name="x" startPosition="12" endPosition="27"><q:Coding guid="c1" creatingUser="U1"><q:CodeRef targetGUID="AAAA-2"/></q:Coding></q:PlainTextSelection>
 <q:PlainTextSelection guid="2" name="x" startPosition="12" endPosition="27"><q:Description>duda</q:Description><q:Coding guid="c2" creatingUser="U2"><q:CodeRef targetGUID="aaaa-3"/></q:Coding><q:NoteRef targetGUID="N1"/></q:PlainTextSelection>
 <q:PlainTextSelection guid="3" name="x" startPosition="33" endPosition="41"/>
 <q:PlainTextSelection guid="4" name="x" startPosition="30" endPosition="999"><q:Coding guid="c4"><q:CodeRef targetGUID="aaaa-3"/></q:Coding></q:PlainTextSelection>
 <q:Coding guid="c5" creatingUser="U1"><q:CodeRef targetGUID="aaaa-3"/></q:Coding></q:TextSource>
<q:TextSource guid="T2" name="Diario"><q:PlainTextContent>Uno &amp; dos.</q:PlainTextContent><q:PlainTextSelection guid="5" name="" startPosition="4" endPosition="9"/><q:NoteRef targetGUID="N2"/></q:TextSource>
<q:TextSource guid="T3" name="Fuera" plainTextPath="file:///etc/hosts"/><q:TextSource guid="T4" name="Fuera 2" plainTextPath="internal://../project.qde"/>
<q:PDFSource guid="P" name="Un PDF"><q:Representation guid="R" name="r" plainTextPath="internal://uno.txt"><q:PlainTextSelection guid="6" name="x" startPosition="0" endPosition="5"/></q:Representation></q:PDFSource>
<q:AudioSource guid="A" name="Un audio"/></q:Sources>
<q:Notes><q:Note guid="N1" name="Nota"><q:PlainTextContent>volver a oírlo</q:PlainTextContent></q:Note><q:Note guid="N2" name="Sobre el diario"><q:PlainTextContent>Lo trajo él.</q:PlainTextContent></q:Note></q:Notes></q:Project>"##;

#[test]
fn un_proyecto_de_otro_programa() {
    // posiciones contadas a mano sobre: E:␣¿Y?␍␊␍␊P:␣Me␣jubilé␣🎣.␍␊␣␣E:␣¿Y␣luego?
    let uno = "\u{feff}E: ¿Y?\r\n\r\nP: Me jubilé 🎣. \r\n  E: ¿Y luego?";
    let sin_marca: Vec<char> = uno.chars().skip(1).collect();
    assert_eq!((sin_marca[12..27].iter().collect::<String>().as_str(), sin_marca[33..41].iter().collect::<String>().as_str()), (" Me jubilé 🎣. \r", "¿Y luego"));
    let zip = |qde: &str| crate::word::comprimir(&[("project.qde".into(), qde.into()), ("Sources/uno.txt".into(), uno.into())]).unwrap();
    let mut con = crate::db::de_prueba("traer_ajeno");
    // el código que ya está se aprovecha, con otra caja
    let fe = crear(&con, None, &Ficha { nombre: "fe".into(), descripcion: "la mía".into(), ..Default::default() }).unwrap();
    let hecho = traer(&mut con, &zip(AJENO), "Ana", false).unwrap();
    assert_eq!(cuentas(&hecho), Traido { entrevistas: 2, codigos: 2, recortes: 3, memos: 1, ya_estaban: 0, otras: 4, sin_sitio: 2, personas: 2, ..Default::default() });
    let s = |t: &str| t.to_string();
    assert_eq!(
        todo(&con),
        [
            (s("Diario"), s("& dos"), vec![], s("")),
            (s("P1"), s("Me jubilé 🎣."), vec![s("Trabajo › Dejar de trabajar"), s("fe"), s("de Beto")], s("duda\nvolver a oírlo")),
            (s("P1"), s("¿Y luego"), vec![], s("")),
        ]
    );
    let v = codigos(&con).unwrap();
    let trabajo = v.iter().find(|c| c.nombre == "Trabajo").unwrap();
    assert_eq!((trabajo.color.as_str(), trabajo.descripcion.as_str()), ("1", "Lo del \"oficio\""));
    assert_eq!(v.iter().find(|c| c.id == fe).unwrap().descripcion, "la mía");
    let m = memos(&con).unwrap();
    assert_eq!((m.len(), m[0].titulo.as_str(), m[0].documento.as_str(), m[0].texto.as_str()), (1, "Sobre el diario", "Diario", "Lo trajo él."));
    // ni un archivo de este equipo, ni otro de dentro
    let fuera: i64 = con.query_row("SELECT count(*) FROM pasajes WHERE texto LIKE '%localhost%' OR texto LIKE '%Project%'", [], |r| r.get(0)).unwrap();
    assert_eq!(fuera, 0);
}

#[test]
fn lo_que_no_vale_no_deja_nada_a_medias() {
    let mut con = crate::db::de_prueba("traer_mal");
    let antes = cuantos(&con);
    let zip = |qde: String| crate::word::comprimir(&[("project.qde".into(), qde)]).unwrap();
    let hondo = "<Code guid=\"a\" name=\"x\">".repeat(5000);
    // un memo que no cabe, después de haber creado un código y una entrevista
    let largo = format!("<Project><Code guid=\"a\" name=\"x\"/><TextSource name=\"P\"><PlainTextContent>hola</PlainTextContent></TextSource><Note name=\"n\"><PlainTextContent>{}</PlainTextContent></Note></Project>", "a".repeat(100_001));
    for malo in [b"hola".to_vec(), crate::word::comprimir(&[("otro.xml".into(), "<a/>".into())]).unwrap(), zip(hondo), zip("<Project/>".into()), zip(largo)] {
        assert!(traer(&mut con, &malo, "", false).is_err());
        assert_eq!(cuantos(&con), antes);
    }
}

/// Un archivo cortado no entra a medias, y dos códigos que aquí se llamarían igual no se funden en uno.
#[test]
fn ni_cortado_ni_fundido() {
    let mut con = crate::db::de_prueba("traer_cortado");
    let antes = cuantos(&con);
    let zip = |qde: &str| crate::word::comprimir(&[("project.qde".into(), qde.into())]).unwrap();
    let largo = "a".repeat(130);
    let entero = format!(
        "<Project><CodeBook><Codes><Code guid=\"1\" name=\"{largo}1\"/><Code guid=\"2\" name=\"{largo}2\"/><Code guid=\"3\" name=\"Fe\"/><Code guid=\"4\" name=\"fe\"/></Codes></CodeBook><Sources><TextSource name=\"P1\"><PlainTextContent>hola qué tal</PlainTextContent></TextSource><TextSource name=\"P2\"><PlainTextContent>adiós</PlainTextContent></TextSource></Sources></Project>"
    );
    for hasta in [entero.find("<TextSource name=\"P2\"").unwrap(), entero.len() - 12, entero.find("adiós").unwrap()] {
        let Err(e) = traer(&mut con, &zip(&entero[..hasta]), "", false) else { panic!("entró cortado en {hasta}") };
        assert!(format!("{e:?}").contains("cortado"), "{e:?}");
        assert_eq!(cuantos(&con), antes);
    }
    let hecho = traer(&mut con, &zip(&entero), "", false).unwrap();
    assert_eq!((hecho.codigos, hecho.entrevistas), (4, 2));
    let mut n: Vec<String> = codigos(&con).unwrap().into_iter().map(|c| c.nombre).filter(|n| n.len() < 20).collect();
    n.sort();
    assert_eq!(n, ["Fe", "fe (2)"]);
    // otra vez el mismo: lo que ya estaba se aprovecha
    traer(&mut con, &zip(&entero), "", false).unwrap();
    assert_eq!(codigos(&con).unwrap().len(), 4);
    let muchos = format!("<Project>{}</Project>", (0..3001).map(|i| format!("<Code guid=\"{i}\" name=\"c{i}\"/>")).collect::<String>());
    assert!(traer(&mut con, &zip(&muchos), "", true).is_err());
}

/// Un carácter de control en el nombre de un código dejaba un XML que ningún programa abre.
#[test]
fn un_nombre_con_basura_sale_en_un_xml_valido() {
    let con = crate::db::de_prueba("refi_control");
    crear(&con, None, &Ficha { nombre: "Fe\u{1} viva".into(), descripcion: "a\u{8}b".into(), ..Default::default() }).unwrap();
    let p = refi::proyecto(&con, "x", "").unwrap();
    assert!(!String::from_utf8_lossy(&p.bytes).is_empty());
    let mut b = crate::db::de_prueba("refi_control_b");
    traer(&mut b, &p.bytes, "", false).unwrap();
    let c = &codigos(&b).unwrap()[0];
    assert_eq!((c.nombre.as_str(), c.descripcion.as_str()), ("Fe viva", "ab"));
}

/// Lo que no llega como estaba, se dice; y un texto en UTF-16 se lee.
#[test]
fn lo_que_cambia_al_traer_se_cuenta() {
    let mut con = crate::db::de_prueba("traer_avisos");
    crear(&con, None, &Ficha { nombre: "Fe".into(), descripcion: "la mía".into(), ..Default::default() }).unwrap();
    con.execute("INSERT INTO documentos(titulo, creado, modificado, hash) VALUES ('Diario', 0, 0, 'h')", []).unwrap();
    let qde = "<Project origin=\"Otro\"><CodeBook><Codes><Code guid=\"1\" name=\"fe\"><Description>la suya</Description></Code></Codes></CodeBook><Sources><TextSource name=\"Diario\" plainTextPath=\"internal://d.txt\"><PlainTextSelection startPosition=\"0\" endPosition=\"5\"><Coding><CodeRef targetGUID=\"9\"/></Coding></PlainTextSelection></TextSource></Sources></Project>";
    let dos: Vec<u8> = [0xff, 0xfe].into_iter().chain("Añoró a los suyos".encode_utf16().flat_map(u16::to_le_bytes)).collect();
    let zip = |qde: &str| crate::word::comprimir_bytes([("project.qde", qde.as_bytes()), ("Sources/d.txt", dos.as_slice())].into_iter()).unwrap();
    let h = traer(&mut con, &zip(qde), "", false).unwrap();
    // un artículo que se llama igual no impide traer la entrevista de otro programa
    assert_eq!((h.entrevistas, h.ya_estaban, h.codigos, h.otra_definicion, h.sin_codigo, h.recortes), (1, 0, 0, 1, 1, 1));
    assert_eq!(todo(&con)[0].1, "Añoró");
    // el mismo proyecto escrito por RAGIS: es ese artículo, que no vuelve como entrevista
    assert_eq!(traer(&mut con, &zip(&qde.replace("Otro", "RAGIS 1")), "", true).unwrap().entrevistas, 0);
    let dobles = "<Project><Code guid=\"1\" name=\"a\"/><Code guid=\"1\" name=\"b\"/></Project>";
    assert!(format!("{:?}", traer(&mut con, &zip(dobles), "", false).unwrap_err()).contains("mismo identificador"));
}
