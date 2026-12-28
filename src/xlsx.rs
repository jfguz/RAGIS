//! Un libro de Excel sencillo: varias hojas, con la cabecera y la primera columna fijas y filtro en cada columna.
use crate::word::{comprimir, xml};

pub struct Hoja {
    pub nombre: String,
    /// Con la primera fila de cabecera.
    pub filas: Vec<Vec<String>>,
    /// Las columnas que van como número si lo son (el año, la página).
    pub numeros: Vec<usize>,
    /// Ancho de cada columna, en letras.
    pub anchos: Vec<u32>,
}

/// 0 → A, 27 → AB.
fn letra(mut i: usize) -> String {
    let mut s = String::new();
    loop {
        s.insert(0, (b'A' + (i % 26) as u8) as char);
        if i < 26 {
            return s;
        }
        i = i / 26 - 1;
    }
}

fn hoja(h: &Hoja) -> String {
    let columnas = h.filas.first().map_or(1, Vec::len).max(1);
    let anchos: String = (0..columnas).map(|i| format!("<col min=\"{0}\" max=\"{0}\" width=\"{1}\" customWidth=\"1\"/>", i + 1, h.anchos.get(i).or(h.anchos.last()).unwrap_or(&20))).collect();
    let mut filas = String::new();
    for (n, f) in h.filas.iter().enumerate() {
        filas += &format!("<row r=\"{}\">", n + 1);
        for (i, t) in f.iter().enumerate().filter(|(_, t)| !t.is_empty()) {
            let donde = format!("{}{}", letra(i), n + 1);
            // Excel admite 32.767 caracteres en una celda
            filas += &if n > 0 && h.numeros.contains(&i) && t.parse::<f64>().is_ok_and(f64::is_finite) {
                format!("<c r=\"{donde}\" s=\"2\"><v>{t}</v></c>")
            } else {
                format!("<c r=\"{donde}\" s=\"{}\" t=\"inlineStr\"><is><t xml:space=\"preserve\">{}</t></is></c>", if n == 0 { 1 } else { 2 }, xml(&t.chars().take(32_000).collect::<String>()))
            };
        }
        filas += "</row>";
    }
    format!(
        "<?xml version=\"1.0\" encoding=\"UTF-8\" standalone=\"yes\"?><worksheet xmlns=\"http://schemas.openxmlformats.org/spreadsheetml/2006/main\"><sheetViews><sheetView workbookViewId=\"0\"><pane xSplit=\"1\" ySplit=\"1\" topLeftCell=\"B2\" activePane=\"bottomRight\" state=\"frozen\"/></sheetView></sheetViews><cols>{anchos}</cols><sheetData>{filas}</sheetData><autoFilter ref=\"A1:{}{}\"/></worksheet>",
        letra(columnas - 1),
        h.filas.len().max(1)
    )
}

/// El nombre de una hoja no admite algunos signos ni más de 31 letras.
fn nombre(t: &str) -> String {
    t.chars().filter(|c| !"[]:*?/\\".contains(*c)).take(31).collect()
}

pub fn libro(titulo: &str, hojas: &[Hoja]) -> Result<Vec<u8>, String> {
    const CAB: &str = "<?xml version=\"1.0\" encoding=\"UTF-8\" standalone=\"yes\"?>";
    const REL: &str = "http://schemas.openxmlformats.org/officeDocument/2006/relationships";
    const PAQ: &str = "http://schemas.openxmlformats.org/package/2006";
    const TIPO: &str = "application/vnd.openxmlformats-officedocument.spreadsheetml";
    let cada = |f: &dyn Fn(usize, &Hoja) -> String| hojas.iter().enumerate().map(|(i, h)| f(i + 1, h)).collect::<String>();
    // cada filtro necesita su nombre propio para que LibreOffice lo respete
    let mut v = vec![
        ("[Content_Types].xml".to_string(), format!("{CAB}<Types xmlns=\"{PAQ}/content-types\"><Default Extension=\"rels\" ContentType=\"application/vnd.openxmlformats-package.relationships+xml\"/><Default Extension=\"xml\" ContentType=\"application/xml\"/><Override PartName=\"/xl/workbook.xml\" ContentType=\"{TIPO}.sheet.main+xml\"/><Override PartName=\"/xl/styles.xml\" ContentType=\"{TIPO}.styles+xml\"/><Override PartName=\"/docProps/core.xml\" ContentType=\"application/vnd.openxmlformats-package.core-properties+xml\"/>{}</Types>", cada(&|i, _| format!("<Override PartName=\"/xl/worksheets/sheet{i}.xml\" ContentType=\"{TIPO}.worksheet+xml\"/>")))),
        ("_rels/.rels".into(), format!("{CAB}<Relationships xmlns=\"{PAQ}/relationships\"><Relationship Id=\"rId1\" Type=\"{REL}/officeDocument\" Target=\"xl/workbook.xml\"/><Relationship Id=\"rId2\" Type=\"{PAQ}/relationships/metadata/core-properties\" Target=\"docProps/core.xml\"/></Relationships>")),
        ("docProps/core.xml".into(), format!("{CAB}<cp:coreProperties xmlns:cp=\"{PAQ}/metadata/core-properties\" xmlns:dc=\"http://purl.org/dc/elements/1.1/\"><dc:title>{}</dc:title><dc:creator>RAGIS</dc:creator></cp:coreProperties>", xml(titulo))),
        ("xl/workbook.xml".into(), format!("{CAB}<workbook xmlns=\"http://schemas.openxmlformats.org/spreadsheetml/2006/main\" xmlns:r=\"{REL}\"><sheets>{}</sheets><definedNames>{}</definedNames></workbook>",
            cada(&|i, h| format!("<sheet name=\"{}\" sheetId=\"{i}\" r:id=\"rId{i}\"/>", xml(&nombre(&h.nombre)))),
            cada(&|i, h| format!("<definedName name=\"_xlnm._FilterDatabase\" localSheetId=\"{}\" hidden=\"1\">'{}'!$A$1:${}${}</definedName>", i - 1, xml(&nombre(&h.nombre).replace('\'', "''")), letra(h.filas.first().map_or(1, Vec::len).max(1) - 1), h.filas.len().max(1))),
        )),
        ("xl/_rels/workbook.xml.rels".into(), format!("{CAB}<Relationships xmlns=\"{PAQ}/relationships\">{}<Relationship Id=\"rId{}\" Type=\"{REL}/styles\" Target=\"styles.xml\"/></Relationships>", cada(&|i, _| format!("<Relationship Id=\"rId{i}\" Type=\"{REL}/worksheet\" Target=\"worksheets/sheet{i}.xml\"/>")), hojas.len() + 1)),
        ("xl/styles.xml".into(), format!("{CAB}<styleSheet xmlns=\"http://schemas.openxmlformats.org/spreadsheetml/2006/main\"><fonts count=\"2\"><font><sz val=\"11\"/><name val=\"Calibri\"/><family val=\"2\"/></font><font><b/><sz val=\"11\"/><name val=\"Calibri\"/><family val=\"2\"/></font></fonts><fills count=\"3\"><fill><patternFill patternType=\"none\"/></fill><fill><patternFill patternType=\"gray125\"/></fill><fill><patternFill patternType=\"solid\"><fgColor rgb=\"FFE8ECF4\"/></patternFill></fill></fills><borders count=\"1\"><border/></borders><cellStyleXfs count=\"1\"><xf/></cellStyleXfs><cellXfs count=\"3\"><xf/><xf fontId=\"1\" fillId=\"2\" applyFont=\"1\" applyFill=\"1\" applyAlignment=\"1\"><alignment vertical=\"top\" wrapText=\"1\"/></xf><xf applyAlignment=\"1\"><alignment vertical=\"top\" wrapText=\"1\"/></xf></cellXfs></styleSheet>")),
    ];
    v.extend(hojas.iter().enumerate().map(|(i, h)| (format!("xl/worksheets/sheet{}.xml", i + 1), hoja(h))));
    comprimir(&v)
}

#[cfg(test)]
mod pruebas {
    use super::*;

    #[test]
    fn se_lee_igual_que_se_escribe() {
        assert_eq!([0, 25, 26, 27, 701, 702].map(letra), ["A", "Z", "AA", "AB", "ZZ", "AAA"].map(String::from));
        let filas = vec![vec!["Estudio".into(), "Año".into(), "Efecto & más".into()], vec!["Uno\u{1}, 2006".into(), "2006".into(), "=1+1 <b>".into()], vec!["Dos".into(), "".into(), "r = −.45".into()]];
        let b = libro("Mi matriz", &[Hoja { nombre: "Matriz: [1]".into(), filas, numeros: vec![1], anchos: vec![30, 8] }, Hoja { nombre: "Citas".into(), filas: vec![vec!["a".into()]], numeros: vec![], anchos: vec![] }]).unwrap();
        // el mismo lector que usa RAGIS para los datos
        let l = crate::estadistica::leer::leer("x.xlsx", &b, "").unwrap();
        assert_eq!(l.hojas, ["Matriz 1", "Citas"]);
        let w = crate::convertir::de_zip(&mut crate::convertir::abrir_zip(&b).unwrap(), "xl/workbook.xml").unwrap();
        assert!(w.contains("localSheetId=\"0\" hidden=\"1\">'Matriz 1'!$A$1:$C$3<") && w.contains("localSheetId=\"1\" hidden=\"1\">'Citas'!$A$1:$A$1<"), "{w}");
        if let Ok(d) = std::env::var("RAGIS_VER_XLSX") {
            std::fs::write(d, b).unwrap();
        }
        assert_eq!(l.variables.iter().map(|v| v.nombre.as_str()).collect::<Vec<_>>(), ["Estudio", "Año", "Efecto & más"]);
        assert_eq!((l.filas[0][0].as_str(), l.filas[0][1].as_str(), l.filas[0][2].as_str(), l.filas[1][1].as_str()), ("Uno, 2006", "2006", "=1+1 <b>", ""));
    }
}
