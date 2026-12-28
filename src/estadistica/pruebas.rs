use super::{crear::Receta, *};
use std::io::Write;

fn zip_de(v: &[(&str, &str)]) -> Vec<u8> {
    let mut z = zip::ZipWriter::new(std::io::Cursor::new(vec![]));
    for (n, t) in v {
        z.start_file(*n, zip::write::SimpleFileOptions::default()).unwrap();
        z.write_all(t.as_bytes()).unwrap();
    }
    z.finish().unwrap().into_inner()
}

fn tabla(csv: &str) -> Tabla {
    let l = leer::leer("x.csv", csv.as_bytes(), "").unwrap();
    Tabla { id: 0, nombre: "x".into(), archivo: "x.csv".into(), variables: l.variables, filas: l.filas, huella: String::new(), casos: Casos::default() }
}

fn tipos(l: &leer::Leida) -> Vec<Tipo> {
    l.variables.iter().map(Variable::tipo).collect()
}

#[test]
fn lee_csv_de_formulario_con_coma_decimal() {
    let l = leer::leer("e.csv", "\u{feff}Edad;¿Con qué frecuencia sientes que tu vida tiene sentido?;Edad;País;nota;libre\n18;1;2,5;UY;NA;a\n30;3;-0,5;AR;4;b\n45;5;3;UY;5;c\n50;2;10;AR;6;d\n".as_bytes(), "").unwrap();
    let n: Vec<&str> = l.variables.iter().map(|v| v.nombre.as_str()).collect();
    assert_eq!(n, ["Edad", "v2", "Edad_2", "País", "nota", "libre"]);
    assert_eq!(l.variables[1].etiqueta, "¿Con qué frecuencia sientes que tu vida tiene sentido?");
    assert_eq!(l.filas[1], ["30", "3", "-0.5", "AR", "4", "b"]);
    assert_eq!(l.filas[0][4], "");
    use Tipo::*;
    assert_eq!(tipos(&l), [Ordinal, Ordinal, Numerica, Nominal, Ordinal, Texto]);
    // Windows-1252 y UTF-16
    assert_eq!(leer::leer("e.csv", b"a\xf1o,x\n1,\x93s\xed\x94\n", "").unwrap().variables[0].nombre, "año");
    let u: Vec<u8> = [0xFF, 0xFE].into_iter().chain("año\tb\n1\t2\n".encode_utf16().flat_map(u16::to_le_bytes)).collect();
    assert_eq!(leer::leer("e.txt", &u, "").unwrap().variables[0].nombre, "año");
    assert!(leer::leer("e.csv", b"a,b\n", "").unwrap_err().contains("no tiene filas"));
    // una coma de más en una fila crea una columna: se dice
    assert_eq!(leer::leer("e.csv", b"a,b\n1,2\n3,4,5\n", "").unwrap().sin_nombre, ["v3"]);
    assert!(leer::leer("e.csv", b"a,b,\n1,2,\n3,4,\n", "").unwrap().sin_nombre.is_empty());
    assert!(leer::leer("e.xls", b"", "").unwrap_err().contains(".xlsx"));
}

#[test]
fn lee_excel_con_fechas_huecos_y_hojas() {
    let b = zip_de(&[
        ("xl/workbook.xml", r#"<workbook xmlns:r="x"><sheets><sheet name="Portada" sheetId="1" r:id="rId1"/><sheet name="Datos &amp; más" sheetId="2" r:id="rId2"/></sheets></workbook>"#),
        ("xl/_rels/workbook.xml.rels", r#"<Relationships><Relationship Id="rId2" Target="worksheets/sheet2.xml"/><Relationship Id="rId1" Target="/xl/worksheets/sheet1.xml"/></Relationships>"#),
        ("xl/sharedStrings.xml", "<sst><si><t>caso</t></si><si><r><t>pun</t></r><r><t xml:space=\"preserve\">tos</t></r></si><si><t>fecha</t></si><si/><si><t>uno</t></si></sst>"),
        ("xl/styles.xml", r##"<styleSheet><numFmts><numFmt numFmtId="164" formatCode="dd/mm/yyyy"/><numFmt numFmtId="165" formatCode="0.0&quot; días&quot;"/></numFmts><cellStyleXfs><xf numFmtId="14"/></cellStyleXfs><cellXfs><xf numFmtId="0"/><xf numFmtId="164"/><xf numFmtId="165"/><xf numFmtId="22"/></cellXfs></styleSheet>"##),
        ("xl/worksheets/sheet1.xml", "<worksheet><sheetData/></worksheet>"),
        (
            "xl/worksheets/sheet2.xml",
            r#"<worksheet><sheetData><row r="1"><c r="A1" t="s"><v>0</v></c><c r="B1" t="s"><v>1</v></c><c r="D1" t="s"><v>2</v></c><c r="E1" t="inlineStr"><is><t>dura</t></is></c></row>
            <row r="2"><c r="A2" t="s"><v>4</v></c><c r="B2"><f>0.1+0.2</f><v>0.30000000000000004</v></c><c r="C2" s="1"/><c r="D2" s="1"><v>46379</v></c><c r="E2" s="2"><v>3.5</v></c></row>
            <row r="4"><c r="A4" t="str"><v>dos</v></c><c r="B4" t="e"><v>#DIV/0!</v></c><c r="D4" s="3"><v>46379.5</v></c><c r="E4" s="2"><v>-7</v></c></row></sheetData></worksheet>"#,
        ),
    ]);
    let l = leer::leer("x.xlsx", &b, "").unwrap();
    assert_eq!((l.hoja.as_str(), l.hojas.len()), ("Datos & más", 2));
    assert_eq!(l.variables.iter().map(|v| v.nombre.as_str()).collect::<Vec<_>>(), ["caso", "puntos", "fecha", "dura"]);
    assert_eq!(l.filas, [["uno", "0.3", "2026-12-23", "3.5"], ["dos", "", "2026-12-23 12:00:00", "-7"]]);
    assert!(leer::leer("x.xlsx", &b, "Portada").is_err());
    assert!(leer::leer("x.xlsx", &b, "Otra").unwrap_err().contains("no está"));
}

#[test]
fn lee_opendocument_con_celdas_repetidas() {
    let b = zip_de(&[(
        "content.xml",
        r#"<office:document-content><table:table table:name="H1"><table:table-row><table:table-cell office:value-type="string"><text:p>a</text:p></table:table-cell><table:table-cell><text:p>b</text:p></table:table-cell><table:table-cell><text:p>c</text:p></table:table-cell><table:table-cell table:number-columns-repeated="1000"/></table:table-row>
        <table:table-row table:number-rows-repeated="2"><table:table-cell office:value-type="float" office:value="1.5"><text:p>1,5</text:p></table:table-cell><table:table-cell table:number-columns-repeated="2" office:value-type="float" office:value="2"><office:annotation><text:p>ojo</text:p></office:annotation><text:p>2</text:p></table:table-cell></table:table-row>
        <table:table-row table:number-rows-repeated="1048000"><table:table-cell table:number-columns-repeated="1003"/></table:table-row></table:table></office:document-content>"#,
    )]);
    let l = leer::leer("x.ods", &b, "").unwrap();
    assert_eq!(l.filas, [["1.5", "2", "2"], ["1.5", "2", "2"]]);
    assert_eq!(l.variables.len(), 3);
}

/// Un archivo de medio kilobyte que dice repetir filas y columnas hasta ocupar gigas.
#[test]
fn las_celdas_repetidas_tienen_tope() {
    let ods = |t: &str| zip_de(&[("content.xml", &format!("<office:document-content><table:table table:name=\"H\">{t}</table:table></office:document-content>"))]);
    let fila = |veces: usize, celdas: &str| format!("<table:table-row table:number-rows-repeated=\"{veces}\">{celdas}</table:table-row>");
    let celda = |veces: usize, t: &str| format!("<table:table-cell table:number-columns-repeated=\"{veces}\"><text:p>{t}</text:p></table:table-cell>");
    for t in [
        fila(200_000, &celda(2000, "a")),
        fila(20, &celda(2000, "a")).repeat(1000),
        fila(1, &celda(2000, &"a".repeat(1_000_000))),
        // una fila muy ancha y muchas de una celda: al completarlas ocuparían lo mismo
        format!("{}{}", fila(1, &celda(2000, "a")), fila(100_000, &celda(1, "b"))),
    ] {
        let b = ods(&t);
        assert!(b.len() < 20_000);
        assert!(leer::leer("x.ods", &b, "").unwrap_err().contains("5 millones de celdas"));
    }
    // un hueco ancho no es una tabla ancha
    let l = leer::leer("x.ods", &ods(&format!("{}{}", fila(1, &format!("{}<table:table-cell table:number-columns-repeated=\"9000\"/>{}", celda(1, "a"), celda(1, "b"))), fila(3, &celda(1, "1")))), "").unwrap();
    assert_eq!((l.variables.len(), l.filas.len()), (2, 3));
}

/// Un .sav hecho según la especificación de PSPP: dos números, un texto, etiquetas, perdidos, fecha y nombres largos.
fn sav(compresion: i32, grande: bool) -> Vec<u8> {
    let i = |x: i32| if grande { x.to_be_bytes() } else { x.to_le_bytes() };
    let r = |x: f64| if grande { x.to_be_bytes() } else { x.to_le_bytes() };
    let l = |x: i64| if grande { x.to_be_bytes() } else { x.to_le_bytes() };
    let mut b: Vec<u8> = if compresion == 2 { b"$FL3".to_vec() } else { b"$FL2".to_vec() };
    b.extend([b' '; 60]);
    [2, 5, compresion, 0, 3].iter().for_each(|x| b.extend(i(*x)));
    b.extend(r(100.0));
    b.extend([b' '; 84]);
    assert_eq!(b.len(), 176);
    let var = |b: &mut Vec<u8>, ancho: i32, nombre: &str, etiqueta: &str, perdidos: (i32, &[f64]), formato: i32| {
        [2, ancho, i32::from(!etiqueta.is_empty()), perdidos.0, formato << 16 | 8 << 8, formato << 16 | 8 << 8].iter().for_each(|x| b.extend(i(*x)));
        b.extend(format!("{nombre:<8}").as_bytes());
        if !etiqueta.is_empty() {
            b.extend(i(etiqueta.len() as i32));
            b.extend(etiqueta.as_bytes());
            b.extend(vec![0; (4 - etiqueta.len() % 4) % 4]);
        }
        perdidos.1.iter().for_each(|x| b.extend(r(*x)));
    };
    var(&mut b, 0, "SEXO", "Sexo registrado", (0, &[]), 5);
    var(&mut b, 0, "PUNTAJE", "", (-3, &[97.0, 98.0, 99.0]), 5);
    var(&mut b, 10, "CIUDAD", "¿Dónde vives?", (0, &[]), 1);
    var(&mut b, -1, "", "", (0, &[]), 1);
    var(&mut b, 0, "FECHA", "", (0, &[]), 20);
    b.extend(i(3));
    b.extend(i(2));
    for (v, e) in [(1.0, "Mujer"), (2.0, "Varón")] {
        b.extend(r(v));
        b.push(e.len() as u8);
        b.extend(e.as_bytes());
        b.extend(vec![b' '; (8 - (e.len() + 1) % 8) % 8]);
    }
    [4, 1, 1].iter().for_each(|x| b.extend(i(*x)));
    let largos = "SEXO=sexo_registrado\tCIUDAD=Ciudad";
    [7, 13, 1, largos.len() as i32].iter().for_each(|x| b.extend(i(*x)));
    b.extend(largos.as_bytes());
    [7, 11, 4, 12, 1, 8, 0, 3, 8, 0, 1, 8, 0, 3, 8, 0].iter().for_each(|x| b.extend(i(*x)));
    [7, 20, 1, 5].iter().for_each(|x| b.extend(i(*x)));
    b.extend(b"UTF-8");
    [999, 0].iter().for_each(|x| b.extend(i(*x)));
    let fecha = (20_810.0 + 141_428.0) * 86_400.0; // 23-12-2026
    let nada = -f64::MAX;
    if compresion == 0 {
        for (s, p, c, f) in [(1.0, 12.5, "Montevideo", fecha), (2.0, 98.0, "Rocha     ", nada), (1.0, nada, "          ", fecha)] {
            b.extend(r(s));
            b.extend(r(p));
            b.extend(format!("{c:<16}").as_bytes());
            b.extend(r(f));
        }
        return b;
    }
    let mut d: Vec<u8> = vec![101, 253, 253, 253, 253, 102, 198, 253];
    d.extend(r(12.5));
    d.extend(b"Montevideo      ");
    d.extend(r(fecha));
    d.extend(b"Rocha   ");
    d.extend([254, 255, 101, 255, 254, 254, 253, 252]);
    d.extend(r(fecha));
    if compresion == 1 {
        b.extend(d);
        return b;
    }
    // .zsav: cabecera, dos bloques y el índice
    let cabeza = b.len() as i64;
    let mut trozos = vec![];
    for t in d.chunks(40) {
        let mut z = flate2::write::ZlibEncoder::new(vec![], flate2::Compression::default());
        z.write_all(t).unwrap();
        trozos.push((t.len(), z.finish().unwrap()));
    }
    let indice = cabeza + 24 + trozos.iter().map(|t| t.1.len() as i64).sum::<i64>();
    [cabeza, indice, 24 + 24 * trozos.len() as i64].iter().for_each(|x| b.extend(l(*x)));
    trozos.iter().for_each(|t| b.extend(&t.1));
    [-100, 0].iter().for_each(|x| b.extend(l(*x)));
    [40, trozos.len() as i32].iter().for_each(|x| b.extend(i(*x)));
    let (mut u, mut c) = (cabeza, cabeza + 24);
    for t in &trozos {
        [u, c].iter().for_each(|x| b.extend(l(*x)));
        [t.0 as i32, t.1.len() as i32].iter().for_each(|x| b.extend(i(*x)));
        u += t.0 as i64;
        c += t.1.len() as i64;
    }
    b
}

#[test]
fn lee_spss_con_etiquetas_perdidos_y_fechas() {
    for (compresion, grande) in [(0, false), (1, false), (2, false), (0, true), (1, true)] {
        let l = leer::leer("x.sav", &sav(compresion, grande), "").unwrap();
        let de = format!("compresión {compresion}, big-endian {grande}");
        assert_eq!(l.variables.iter().map(|v| v.nombre.as_str()).collect::<Vec<_>>(), ["sexo_registrado", "PUNTAJE", "Ciudad", "FECHA"], "{de}");
        assert_eq!(l.filas, [["1", "12.5", "Montevideo", "2026-12-23"], ["2", "98", "Rocha", ""], ["1", "", "", "2026-12-23"]], "{de}");
        assert_eq!(l.variables[0].valores, BTreeMap::from([("1".into(), "Mujer".into()), ("2".into(), "Varón".into())]), "{de}");
        assert_eq!((l.variables[0].etiqueta.as_str(), l.variables[2].etiqueta.as_str()), ("Sexo registrado", "¿Dónde vives?"));
        assert_eq!(l.variables[1].perdidos, ["98", "99"], "{de}");
        assert_eq!(l.variables[1].tipo(), Tipo::Numerica);
        // a medias, dañado o de otra cosa: se dice, no se cae
        let b = sav(compresion, grande);
        (0..b.len()).step_by(7).for_each(|n| assert!(leer::leer("x.sav", &b[..n], "").is_err(), "{de}: con {n} bytes de {}", b.len()));
        // si la cabecera no dice cuántos casos hay, se nota en el que queda a medias
        if compresion < 2 {
            let mut b = b;
            b[80..84].fill(0xFF);
            assert_eq!(leer::leer("x.sav", &b, "").unwrap().filas.len(), 3, "{de}");
            assert!(leer::leer("x.sav", &b[..b.len() - 8], "").is_err(), "{de}");
        }
    }
    let b = sav(0, false);
    let e = leer::leer("x.sav", &b[..b.len() - 40], "").unwrap_err();
    assert!(e.contains("3 casos y solo se leen 2"), "{e}");
}

#[test]
fn una_tabla_para_la_hoja_de_calculo() {
    let l = leer::leer("x.csv", "nota,puntaje\n\"=cmd|' /C calc'!A0\",-0.45\n'@algo,3\n'normal,\n".as_bytes(), "").unwrap();
    assert_eq!(l.filas, [["=cmd|' /C calc'!A0", "-0.45"], ["@algo", "3"], ["'normal", ""]]);
    let t = Tabla { id: 1, nombre: "x".into(), archivo: "x.csv".into(), variables: l.variables.clone(), filas: l.filas.clone(), huella: String::new(), casos: Default::default() };
    // al bajarla, lo que Excel ejecutaría va protegido; los números, no. Y al volver a traerla es la misma
    assert_eq!(t.para_hoja(), "nota,puntaje\n'=cmd|' /C calc'!A0,-0.45\n'@algo,3\n'normal,\n");
    assert_eq!(leer::leer("x.csv", t.para_hoja().as_bytes(), "").unwrap().filas, l.filas);
    // lo que leen los guiones va tal cual
    assert!(t.a_csv(None).contains("\n=cmd|"));
}

#[test]
fn variables_nuevas() {
    let mut t = tabla("i1,i2,i3,edad,zona\n1,5,2,17,a\n5,1,4,18,b\n3,99,3,45,c\n4,2,99,30,a\n2,2,2,60,b\n1,1,1,61,b\n");
    for v in ["i1", "i2", "i3"] {
        cambiar(&mut t, v, Cambio { perdidos: Some(vec!["99".into()]), ..Default::default() }).unwrap();
    }
    let r = |como: &str| Receta { como: como.into(), de: ["i1", "i2", "i3"].map(String::from).to_vec(), invertidos: vec!["i2".into()], minimo: Some(1.0), maximo: Some(5.0), ..Default::default() };
    let columna = |t: &Tabla, n: &str| t.filas.iter().map(|f| f[t.posicion(n).unwrap()].clone()).collect::<Vec<_>>();
    crear::crear(&mut t, "media", "", r("media")).unwrap();
    assert_eq!(columna(&t, "media"), ["1.33333333333333", "4.66666666666667", "", "", "2.66666666666667", "2.33333333333333"]);
    let n = crear::crear(&mut t, "Media", "", Receta { faltan: 1, ..r("suma") }).unwrap();
    assert_eq!((n.as_str(), columna(&t, &n)[2].as_str()), ("Media_2", "9"));
    assert!(crear::crear(&mut t, "x", "", Receta { maximo: Some(4.0), ..r("media") }).unwrap_err().1.contains("la escala va de 1 a 4"));
    assert!(crear::crear(&mut t, "x", "", Receta { minimo: None, ..r("media") }).is_err());
    crear::crear(&mut t, "etapa", "Etapa", Receta { como: "grupos".into(), de: vec!["edad".into()], cortes: vec![18.0, 60.0], ..Default::default() }).unwrap();
    assert_eq!(columna(&t, "etapa"), ["1", "2", "2", "2", "3", "3"]);
    assert_eq!(t.variable("etapa").unwrap().valores["2"], "18 – < 60");
    crear::crear(&mut t, "zona2", "", Receta { como: "recodificar".into(), de: vec!["zona".into()], mapa: BTreeMap::from([("c".into(), "b".into()), ("a".into(), String::new())]), ..Default::default() }).unwrap();
    assert_eq!(columna(&t, "zona2"), ["", "b", "b", "", "b", "b"]);
    // cambiar un nombre cambia la receta; un texto no se puede declarar numérico
    cambiar(&mut t, "i2", Cambio { nombre: Some("item 2".into()), ..Default::default() }).unwrap();
    assert_eq!(t.variable("media").unwrap().receta.as_ref().unwrap().invertidos, ["item 2"]);
    assert!(cambiar(&mut t, "zona", Cambio { tipo: Some(Tipo::Numerica), ..Default::default() }).is_err());
    assert!(cambiar(&mut t, "zona", Cambio { nombre: Some("EDAD".into()), ..Default::default() }).is_err());
    quitar(&mut t, "zona").unwrap();
    assert!(t.filas.iter().all(|f| f.len() == t.variables.len()));
}

/// Archivos de kilobytes que al abrirse ocuparían cientos de megas: se dice que son demasiado grandes, no que estén mal.
#[test]
fn los_que_se_hinchan_tienen_tope() {
    // el principio de un .zsav de verdad, con un bloque de 121 MB de ceros
    let bueno = sav(2, false);
    let cabeza = (0..bueno.len() - 8).find(|&p| bueno[p..p + 8] == (p as i64).to_le_bytes()).unwrap();
    let hinchado = |megas: usize, dice: i32| {
        let mut z = flate2::write::ZlibEncoder::new(vec![], flate2::Compression::best());
        (0..megas).for_each(|_| z.write_all(&vec![0; 1 << 20]).unwrap());
        let z = z.finish().unwrap();
        let mut b = bueno[..cabeza].to_vec();
        [cabeza as i64, (cabeza + 24 + z.len()) as i64, 48].iter().for_each(|x| b.extend(x.to_le_bytes()));
        b.extend(&z);
        [-100i64, 0].iter().for_each(|x| b.extend(x.to_le_bytes()));
        [40i32, 1].iter().for_each(|x| b.extend(x.to_le_bytes()));
        [cabeza as i64, cabeza as i64 + 24].iter().for_each(|x| b.extend(x.to_le_bytes()));
        [dice, z.len() as i32].iter().for_each(|x| b.extend(x.to_le_bytes()));
        b
    };
    let b = hinchado(121, 121 << 20);
    assert!(b.len() < 200_000);
    assert!(leer::leer("x.zsav", &b, "").unwrap_err().contains("ocupa demasiado"));
    // si miente en lo que ocupa, no se saca más de lo que dijo
    assert!(!leer::leer("x.zsav", &hinchado(121, 1000), "").unwrap_err().contains("ocupa demasiado"));

    let hoja = format!("<sheetData>{}</sheetData>", " ".repeat(81 << 20));
    let b = zip_de(&[("xl/workbook.xml", "<sheets><sheet name=\"H\" r:id=\"r1\"/></sheets>"), ("xl/worksheets/sheet1.xml", &hoja)]);
    assert!(b.len() < 200_000);
    assert_eq!(leer::leer("x.xlsx", &b, "").unwrap_err(), crate::convertir::MUY_GRANDE);
    assert_eq!(leer::leer("x.xlsx", b"PK no es un libro", "").unwrap_err(), "El archivo de Excel no es válido.");
}

#[test]
fn avisa_de_lo_que_identifica() {
    let t = tabla("Nombre completo,contacto,edad,principal\nAna,a@b.uy,20,x\nEva,e@b.uy,31,y\nIvo,i@b.uy,44,z\n");
    let f = ficha(&t);
    assert_eq!(f["variables"].as_array().unwrap().iter().map(|v| v["identifica"] == true).collect::<Vec<_>>(), [true, true, false, false]);
}

#[test]
fn comprueba_lo_que_se_pide() {
    let t = tabla("y,g,z\n1.5,a,1\n2.5,b,2\n3.5,a,3\n4.5,b,4\n");
    let pide = |j: Value| catalogo::preparar(Some(&t), &j, false).map(|p| p.usadas).map_err(|e| e.1);
    assert_eq!(pide(json!({"tipo": "dos_grupos", "roles": {"dependiente": "y", "grupo": "g"}})).unwrap(), ["y", "g"]);
    assert!(pide(json!({"tipo": "dos_grupos", "roles": {"dependiente": "g", "grupo": "y"}})).unwrap_err().contains("no es numérica"));
    assert!(pide(json!({"tipo": "dos_grupos", "roles": {"dependiente": "y"}})).unwrap_err().contains("Los grupos"));
    assert!(pide(json!({"tipo": "pareado", "roles": {"vars": ["y", "y"]}})).unwrap_err().contains("dos veces"));
    assert!(pide(json!({"tipo": "correlaciones", "roles": {"vars": ["y", "z"]}, "opciones": {"metodo": "'; import os"}})).is_err());
    assert!(pide(json!({"tipo": "otro"})).is_err());
    // un nombre con comillas o barras no sale de los datos del guion
    let mut raro = tabla("a,b\n1,2\n2,1\n3,5\n4,4\n");
    raro.variables[0].etiqueta = "\"\"\" + __import__('os').system('x') #\\".into();
    let p = catalogo::preparar(Some(&raro), &json!({"tipo": "pareado", "roles": {"vars": ["a", "b"]}}), false).unwrap();
    assert_eq!(p.python().matches("\"\"\"").count(), 2 + include_str!("py/comun.py").matches("\"\"\"").count() + include_str!("py/pareado.py").matches("\"\"\"").count());
}

#[test]
fn los_guiones_de_r_nombran_bien_las_variables() {
    let mut t = tabla("ítem 1,2º,g\n1.5,1,a\n2.5,2,b\n3.5,3,a\n4.5,9,b\n");
    t.variables[1].perdidos = vec!["9".into()];
    let g = r::guion(&catalogo::preparar(Some(&t), &json!({"tipo": "pareado", "roles": {"vars": ["ítem 1", "2º"]}}), false).unwrap());
    assert!(g.contains(r#"names(d) <- c("v_tem_1", "v2_")"#), "{g}");
    assert!(g.contains(r#"d$v2_[d$v2_ %in% c("9")] <- NA"#) && g.contains("t.test(d$v2_, d$v_tem_1, paired = TRUE)"), "{g}");
    for a in catalogo::ANALISIS {
        assert!(!a.nombre.is_empty() && a.roles.iter().all(|r| r.min <= r.max));
    }
}

/// Un archivo roto no entra a medias: se dice qué le pasa.
#[test]
fn lo_danado_no_entra_a_medias() {
    let mal = |n: &str, b: &[u8]| leer::leer(n, b, "").unwrap_err();
    assert!(mal("e.csv", b"a,b\n1,2\n\"3,4\n5,6\n").contains("línea 3"));
    assert!(mal("e.csv", b"a,b\n1,\"dos\n3,4\n5,\"seis\"\n").contains("línea 2"));
    assert!(mal("foto.csv", b"\x89PNG\r\n\x1a\n\0\0\0\rIHDR\0\0\0\x01\0\0\0\x01").contains("no es de texto"));
    // unas comillas bien puestas, con saltos y con otras dentro
    assert_eq!(leer::leer("e.csv", b"a,b\n\"uno\ndos\",\"5\"\" de alto\"\n", "").unwrap().filas, [["uno\ndos", "5\" de alto"]]);
    // «sep=;» y un nombre con comas entre comillas
    let l = leer::leer("e.csv", "sep=;\r\n\"Edad, en años, al empezar\";Sexo\r\n70;M\r\n".as_bytes(), "").unwrap();
    assert_eq!((l.variables[0].nombre.as_str(), l.variables.len(), l.filas.len()), ("Edad, en años, al empezar", 2, 1));
    // Qualtrics: la pregunta y sus claves no son casos
    let l = leer::leer("q.csv", "Q1,Q2\n¿Qué edad tienes?,¿Vives con alguien?\n\"{\"\"ImportId\"\":\"\"QID1\"\"}\",\"{\"\"ImportId\"\":\"\"QID2\"\"}\"\n70,1\n81,2\n".as_bytes(), "").unwrap();
    assert_eq!((l.filas.len(), l.variables[0].nombre.as_str(), l.variables[0].etiqueta.as_str()), (2, "Q1", "¿Qué edad tienes?"));
    // Excel: la hoja cortada, los textos que faltan y las columnas de más
    let libro = |hoja: &str, textos: &str| {
        zip_de(&[
            ("xl/workbook.xml", r#"<x:workbook xmlns:r="x"><x:sheets><x:sheet name="Uno" sheetId="1" r:id="rId1"/><x:sheet name="Dos" sheetId="2" r:id="rId2"/></x:sheets></x:workbook>"#),
            ("xl/_rels/workbook.xml.rels", r#"<Relationships><Relationship Id="rId1" Target="worksheets/sheet1.xml"/><Relationship Id="rId2" Target="worksheets/sheet2.xml"/></Relationships>"#),
            ("xl/sharedStrings.xml", textos),
            ("xl/worksheets/sheet1.xml", hoja),
            ("xl/worksheets/sheet2.xml", "<worksheet><sheetData><row><c><v>1</v></c></row><row><c><v>2</v></c></row></sheetData></worksheet>"),
        ])
    };
    let hoja = r#"<x:worksheet><x:sheetData><x:row r="1"><x:c r="A1" t="s"><x:v>0</x:v></x:c></x:row><x:row r="2"><x:c r="A2" t="s"><x:v>1</x:v></x:c></x:row></x:sheetData></x:worksheet>"#;
    assert_eq!(leer::leer("x.xlsx", &libro(hoja, "<sst><si><t>sexo</t></si><si><t>M</t></si></sst>"), "").unwrap().filas, [["M"]]);
    assert!(mal("x.xlsx", &libro(hoja, "<sst><si><t>sexo</t></si><si><t>M")).contains("faltan textos"));
    assert!(mal("x.xlsx", &libro(&hoja[..hoja.len() - 40], "<sst/>")).contains("«Uno»"));
    let ancha = "<worksheet><sheetData><row r=\"1\"><c r=\"A1\"><v>1</v></c><c r=\"CZZ1\"><v>2</v></c></row></sheetData></worksheet>";
    assert!(mal("x.xlsx", &libro(ancha, "<sst/>")).contains("demasiado grande"));
}

/// Con su diccionario, los datos van y vuelven enteros: etiquetas, tipo, lo que significa cada código y los perdidos.
#[test]
fn los_datos_con_su_diccionario_van_y_vuelven() {
    let largo = "Pregunta número uno, escrita entera en el nombre de la columna";
    let v = |nombre: &str, etiqueta: &str, tipo: Tipo, valores: &[(&str, &str)], perdidos: &[&str]| Variable {
        nombre: nombre.into(), etiqueta: etiqueta.into(), tipo: Some(tipo), perdidos: perdidos.iter().map(|x| x.to_string()).collect(),
        valores: valores.iter().map(|(a, b)| (a.to_string(), b.to_string())).collect(), receta: None,
    };
    let variables = vec![
        v("sexo", "Sexo; según «el DNI»", Tipo::Nominal, &[("1", "Mujer"), ("2", "Varón"), ("9", "No contesta")], &["9"]),
        v("edad", "Edad en años", Tipo::Numerica, &[], &["-99", "999"]),
        v("bien", "", Tipo::Ordinal, &[("1", "=Nada, \"nada\""), ("5", "Mucho")], &[]),
        v("renta", "", Tipo::Texto, &[], &[]),
        v(largo, "", Tipo::Nominal, &[("1", "Sí")], &["8"]),
    ];
    let filas: Vec<Vec<String>> = [["1", "71", "1", "1.200", "1"], ["9", "999", "5", "=1+1", "8"], ["2", "-99", "3", "1.300", ""]].iter().map(|f| f.iter().map(|x| x.to_string()).collect()).collect();
    let t = Tabla { id: 0, nombre: "Encuesta".into(), archivo: String::new(), variables: variables.clone(), filas: filas.clone(), huella: String::new(), casos: Default::default() };
    let a = diccionario::archivos(&t, "Encuesta");
    assert_eq!(a.iter().map(|x| x.0.as_str()).collect::<Vec<_>>(), ["Encuesta.csv", "Encuesta-diccionario.csv"]);
    let z = crate::word::comprimir(&a).unwrap();
    let l = leer::leer("Encuesta.zip", &z, "").unwrap();
    assert_eq!((l.variables, l.filas), (variables, filas));
    // solo el CSV, como siempre; y un .zip que no es eso lo dice
    assert!(leer::leer("x.zip", &zip_de(&[("a.csv", "x\n1\n"), ("b.csv", "x\n1\n")]), "").unwrap_err().contains("un solo .csv"));
    assert_eq!(leer::leer("x.zip", &zip_de(&[("a.csv", "x\n1\n2\n")]), "").unwrap().filas.len(), 2);
    // un diccionario que llama número a un texto no estropea la tabla
    let l = leer::leer("x.zip", &zip_de(&[("a.csv", "x\nuno\ndos\n"), ("a-diccionario.csv", "variable,tipo\nx,numerica\nno_esta,texto\n")]), "").unwrap();
    assert_eq!(l.variables[0].tipo, Some(Tipo::Nominal));
}
