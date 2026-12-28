//! Presentaciones y pósteres de PowerPoint (.pptx), que también abren Keynote, LibreOffice y Google Slides. Los textos van en
//! los huecos del diseño: al cambiar el tema en PowerPoint, cambia todo. Las fuentes de cada lámina van en sus notas.
use crate::word::comprimir;

/// Lo que se ve en una lámina y, en `notas`, lo que solo ve quien habla.
#[derive(Debug, Clone, Default, PartialEq, serde::Serialize)]
pub struct Lamina {
    pub titulo: String,
    pub puntos: Vec<String>,
    /// La primera fila es la cabecera.
    pub tabla: Vec<Vec<String>>,
    pub notas: Vec<String>,
    pub portada: bool,
}

const ANCHO: i64 = 12_192_000;
const ALTO: i64 = 6_858_000;
/// Un centímetro, en las unidades de PowerPoint.
const CM: i64 = 360_000;
const NS: &str = "xmlns:a=\"http://schemas.openxmlformats.org/drawingml/2006/main\" xmlns:r=\"http://schemas.openxmlformats.org/officeDocument/2006/relationships\" xmlns:p=\"http://schemas.openxmlformats.org/presentationml/2006/main\"";
const REL: &str = "http://schemas.openxmlformats.org/officeDocument/2006/relationships";
const XML: &str = "<?xml version=\"1.0\" encoding=\"UTF-8\" standalone=\"yes\"?>\n";
const GRUPO: &str = "<p:nvGrpSpPr><p:cNvPr id=\"1\" name=\"\"/><p:cNvGrpSpPr/><p:nvPr/></p:nvGrpSpPr><p:grpSpPr><a:xfrm><a:off x=\"0\" y=\"0\"/><a:ext cx=\"0\" cy=\"0\"/><a:chOff x=\"0\" y=\"0\"/><a:chExt cx=\"0\" cy=\"0\"/></a:xfrm></p:grpSpPr>";

/// Sin los caracteres que XML no admite.
fn xml(t: &str) -> String {
    let limpio: String = t.chars().filter(|c| !c.is_control() || *c == '\n').collect();
    limpio.replace('&', "&amp;").replace('<', "&lt;").replace('>', "&gt;").replace('"', "&quot;")
}

fn sitio(x: i64, y: i64, cx: i64, cy: i64) -> String {
    format!("<a:xfrm><a:off x=\"{x}\" y=\"{y}\"/><a:ext cx=\"{cx}\" cy=\"{cy}\"/></a:xfrm>")
}

fn parrafos(v: &[String], idioma: &str) -> String {
    if v.is_empty() {
        return format!("<a:p><a:endParaRPr lang=\"{idioma}\"/></a:p>");
    }
    v.iter().map(|t| format!("<a:p><a:r><a:rPr lang=\"{idioma}\"/><a:t>{}</a:t></a:r></a:p>", xml(&t.replace('\n', " ")))).collect()
}

/// Un hueco del diseño: título, cuerpo o notas.
fn hueco(id: u32, nombre: &str, tipo: &str, donde: &str, cuerpo: &str) -> String {
    let donde = if donde.is_empty() { "<p:spPr/>".to_string() } else { format!("<p:spPr>{donde}</p:spPr>") };
    format!("<p:sp><p:nvSpPr><p:cNvPr id=\"{id}\" name=\"{nombre}\"/><p:cNvSpPr><a:spLocks noGrp=\"1\"/></p:cNvSpPr><p:nvPr><p:ph {tipo}/></p:nvPr></p:nvSpPr>{donde}<p:txBody><a:bodyPr><a:normAutofit/></a:bodyPr><a:lstStyle/>{cuerpo}</p:txBody></p:sp>")
}

/// Dónde va una tabla, lo que mide cada fila y su letra (en centésimas de punto).
struct Sitio {
    x: i64,
    y: i64,
    ancho: i64,
    fila: i64,
    letra: u32,
}

fn tabla(id: u32, l: &Lamina, s: Sitio, idioma: &str) -> String {
    let filas = &l.tabla;
    let n = filas.iter().map(Vec::len).max().unwrap_or(1).max(1);
    let (ancho, margen, y) = (s.ancho, s.x, s.y);
    // la primera columna lleva los nombres: el doble que las demás
    let parte = ancho / (n as i64 + 1);
    let anchos: String = (0..n).map(|i| format!("<a:gridCol w=\"{}\"/>", if i == 0 { ancho - parte * (n as i64 - 1) } else { parte })).collect();
    // la cabecera, en blanco también donde no se aplique el estilo de la tabla
    let blanco = " b=\"1\"><a:solidFill><a:schemeClr val=\"bg1\"/></a:solidFill></a:rPr>";
    let celda = |t: &str, cabeza: bool| format!("<a:tc><a:txBody><a:bodyPr/><a:lstStyle/><a:p><a:r><a:rPr lang=\"{idioma}\" sz=\"{}\"{}<a:t>{}</a:t></a:r></a:p></a:txBody><a:tcPr/></a:tc>", s.letra, if cabeza { blanco } else { "/>" }, xml(&t.replace('\n', " ")));
    let cuerpo: String = filas.iter().enumerate().map(|(j, f)| format!("<a:tr h=\"{}\">{}</a:tr>", s.fila, (0..n).map(|i| celda(f.get(i).map_or("", String::as_str), j == 0)).collect::<String>())).collect();
    // lo que oye quien no la ve antes de entrar en ella
    let en = idioma.starts_with("en");
    let alt = xml(&format!("{}: {} ({n} × {}). {}", if en { "Table" } else { "Tabla" }, l.titulo, filas.len(), filas.first().map(|f| f.iter().filter(|c| !c.is_empty()).cloned().collect::<Vec<_>>().join(", ")).unwrap_or_default()));
    format!(
        "<p:graphicFrame><p:nvGraphicFramePr><p:cNvPr id=\"{id}\" name=\"{}\" descr=\"{alt}\"/><p:cNvGraphicFramePr><a:graphicFrameLocks noGrp=\"1\"/></p:cNvGraphicFramePr><p:nvPr/></p:nvGraphicFramePr><p:xfrm><a:off x=\"{margen}\" y=\"{y}\"/><a:ext cx=\"{ancho}\" cy=\"{}\"/></p:xfrm><a:graphic><a:graphicData uri=\"http://schemas.openxmlformats.org/drawingml/2006/table\"><a:tbl><a:tblPr firstRow=\"1\" bandRow=\"1\"><a:tableStyleId>{{5C22544A-7EE6-4342-B048-85BDC9FD1C3A}}</a:tableStyleId></a:tblPr><a:tblGrid>{anchos}</a:tblGrid>{cuerpo}</a:tbl></a:graphicData></a:graphic></p:graphicFrame>",
        if en { "Table" } else { "Tabla" },
        s.fila * filas.len() as i64
    )
}

fn lamina(l: &Lamina, idioma: &str) -> String {
    let titulo = hueco(2, "Título", if l.portada { "type=\"ctrTitle\"" } else { "type=\"title\"" }, "", &parrafos(std::slice::from_ref(&l.titulo), idioma));
    let mut formas = titulo;
    let con_tabla = !l.tabla.is_empty();
    if l.portada || !l.puntos.is_empty() {
        // con tabla debajo, el texto se queda en la parte de arriba
        let donde = if con_tabla { sitio(838_200, 1_825_625, ANCHO - 2 * 838_200, 1_950_000) } else { String::new() };
        let mut texto = parrafos(&l.puntos, idioma);
        if con_tabla {
            // PowerPoint encoge el texto al editarlo, pero otros programas no: aquí ya sale a su medida
            let letra = if l.puntos.iter().map(|t| t.chars().count()).sum::<usize>() > 330 { 1600 } else { 1800 };
            texto = texto.replace(&format!("<a:rPr lang=\"{idioma}\"/>"), &format!("<a:rPr lang=\"{idioma}\" sz=\"{letra}\"/>"));
        }
        formas.push_str(&hueco(3, "Texto", if l.portada { "type=\"subTitle\" idx=\"1\"" } else { "idx=\"1\"" }, &donde, &texto));
    }
    if con_tabla {
        formas.push_str(&tabla(4, l, Sitio { x: 838_200, y: if l.puntos.is_empty() { 1_950_000 } else { 3_850_000 }, ancho: ANCHO - 2 * 838_200, fila: 340_000, letra: 1400 }, idioma));
    }
    format!("{XML}<p:sld {NS}><p:cSld><p:spTree>{GRUPO}{formas}</p:spTree></p:cSld><p:clrMapOvr><a:masterClrMapping/></p:clrMapOvr></p:sld>")
}

fn notas(l: &Lamina, idioma: &str) -> String {
    let imagen = "<p:sp><p:nvSpPr><p:cNvPr id=\"2\" name=\"Lámina\"/><p:cNvSpPr><a:spLocks noGrp=\"1\" noRot=\"1\" noChangeAspect=\"1\"/></p:cNvSpPr><p:nvPr><p:ph type=\"sldImg\"/></p:nvPr></p:nvSpPr><p:spPr/></p:sp>";
    format!("{XML}<p:notes {NS}><p:cSld><p:spTree>{GRUPO}{imagen}{}</p:spTree></p:cSld><p:clrMapOvr><a:masterClrMapping/></p:clrMapOvr></p:notes>", hueco(3, "Notas", "type=\"body\" idx=\"1\"", "", &parrafos(&l.notas, idioma)))
}

fn tema(nombre: &str) -> String {
    let color = |k: &str, c: &str| format!("<a:{k}><a:srgbClr val=\"{c}\"/></a:{k}>");
    let colores: String = [("dk1", "1B2333"), ("lt1", "FFFFFF"), ("dk2", "24324F"), ("lt2", "EEF1F8"), ("accent1", "3B5BDB"), ("accent2", "0F8A6A"), ("accent3", "B7791F"), ("accent4", "8E44AD"), ("accent5", "C0392B"), ("accent6", "4A6FA5"), ("hlink", "3B5BDB"), ("folHlink", "6B4FA0")].iter().map(|(k, c)| color(k, c)).collect();
    let letra = "<a:latin typeface=\"Arial\"/><a:ea typeface=\"\"/><a:cs typeface=\"\"/>";
    let relleno = "<a:solidFill><a:schemeClr val=\"phClr\"/></a:solidFill>".repeat(3);
    let linea: String = [6350, 12700, 19050].iter().map(|w| format!("<a:ln w=\"{w}\"><a:solidFill><a:schemeClr val=\"phClr\"/></a:solidFill></a:ln>")).collect();
    let efecto = "<a:effectStyle><a:effectLst/></a:effectStyle>".repeat(3);
    format!("{XML}<a:theme xmlns:a=\"http://schemas.openxmlformats.org/drawingml/2006/main\" name=\"{nombre}\"><a:themeElements><a:clrScheme name=\"RAGIS\">{colores}</a:clrScheme><a:fontScheme name=\"RAGIS\"><a:majorFont>{letra}</a:majorFont><a:minorFont>{letra}</a:minorFont></a:fontScheme><a:fmtScheme name=\"RAGIS\"><a:fillStyleLst>{relleno}</a:fillStyleLst><a:lnStyleLst>{linea}</a:lnStyleLst><a:effectStyleLst>{efecto}</a:effectStyleLst><a:bgFillStyleLst>{relleno}</a:bgFillStyleLst></a:fmtScheme></a:themeElements></a:theme>")
}

const MAPA: &str = "<p:clrMap bg1=\"lt1\" tx1=\"dk1\" bg2=\"lt2\" tx2=\"dk2\" accent1=\"accent1\" accent2=\"accent2\" accent3=\"accent3\" accent4=\"accent4\" accent5=\"accent5\" accent6=\"accent6\" hlink=\"hlink\" folHlink=\"folHlink\"/>";
const FONDO: &str = "<p:bg><p:bgRef idx=\"1001\"><a:schemeClr val=\"bg1\"/></p:bgRef></p:bg>";

/// Una franja de color del tema, que no es un hueco: se cambia en el patrón.
fn franja(id: u32, x: i64, y: i64, cx: i64, cy: i64) -> String {
    format!("<p:sp><p:nvSpPr><p:cNvPr id=\"{id}\" name=\"Franja\"/><p:cNvSpPr/><p:nvPr userDrawn=\"1\"/></p:nvSpPr><p:spPr>{}<a:prstGeom prst=\"rect\"><a:avLst/></a:prstGeom><a:solidFill><a:schemeClr val=\"accent1\"/></a:solidFill><a:ln><a:noFill/></a:ln></p:spPr></p:sp>", sitio(x, y, cx, cy))
}

fn patron() -> String {
    let nivel = |n: u32, sz: u32| format!("<a:lvl{n}pPr marL=\"{}\" indent=\"-228600\" algn=\"l\"><a:lnSpc><a:spcPct val=\"95000\"/></a:lnSpc><a:spcBef><a:spcPts val=\"1000\"/></a:spcBef><a:buFont typeface=\"Arial\"/><a:buChar char=\"•\"/><a:defRPr sz=\"{sz}\"><a:solidFill><a:schemeClr val=\"tx1\"/></a:solidFill><a:latin typeface=\"+mn-lt\"/></a:defRPr></a:lvl{n}pPr>", 228_600 + (n as i64 - 1) * 457_200);
    let formas = format!("{}{}{}", franja(4, 838_200 + 91_440, 1_690_688, 900_000, 45_720), hueco(2, "Título", "type=\"title\"", &format!("{}<a:prstGeom prst=\"rect\"><a:avLst/></a:prstGeom>", sitio(838_200, 365_125, ANCHO - 2 * 838_200, 1_250_000)), &parrafos(&[], "es")).replace("<a:bodyPr>", "<a:bodyPr anchor=\"b\">"), hueco(3, "Texto", "type=\"body\" idx=\"1\"", &format!("{}<a:prstGeom prst=\"rect\"><a:avLst/></a:prstGeom>", sitio(838_200, 1_825_625, ANCHO - 2 * 838_200, 4_351_338)), &parrafos(&[], "es")));
    format!("{XML}<p:sldMaster {NS}><p:cSld>{FONDO}<p:spTree>{GRUPO}{formas}</p:spTree></p:cSld>{MAPA}<p:sldLayoutIdLst><p:sldLayoutId id=\"2147483649\" r:id=\"rId1\"/><p:sldLayoutId id=\"2147483650\" r:id=\"rId2\"/><p:sldLayoutId id=\"2147483651\" r:id=\"rId3\"/></p:sldLayoutIdLst><p:txStyles><p:titleStyle><a:lvl1pPr algn=\"l\"><a:lnSpc><a:spcPct val=\"90000\"/></a:lnSpc><a:buNone/><a:defRPr sz=\"3600\" b=\"1\"><a:solidFill><a:schemeClr val=\"tx2\"/></a:solidFill><a:latin typeface=\"+mj-lt\"/></a:defRPr></a:lvl1pPr></p:titleStyle><p:bodyStyle>{}{}</p:bodyStyle><p:otherStyle/></p:txStyles></p:sldMaster>", nivel(1, 2400), nivel(2, 2000))
}

fn disenio(n: u32) -> String {
    let (tipo, nombre, formas) = match n {
        1 => (
            "title",
            "Portada",
            format!(
                "{}{}{}",
                franja(4, 0, 0, 420_000, ALTO),
                hueco(2, "Título", "type=\"ctrTitle\"", &sitio(1_000_000, 1_500_000, ANCHO - 2_000_000, 2_200_000), &parrafos(&[], "es")).replace("<a:bodyPr>", "<a:bodyPr anchor=\"b\">"),
                hueco(3, "Texto", "type=\"subTitle\" idx=\"1\"", &sitio(1_000_000, 3_850_000, ANCHO - 2_000_000, 1_600_000), &parrafos(&[], "es")).replace("<a:lstStyle/>", "<a:lstStyle><a:lvl1pPr marL=\"0\" indent=\"0\"><a:buNone/><a:defRPr sz=\"2200\"/></a:lvl1pPr></a:lstStyle>")
            ),
        ),
        2 => ("obj", "Título y texto", format!("{}{}", hueco(2, "Título", "type=\"title\"", "", &parrafos(&[], "es")), hueco(3, "Texto", "idx=\"1\"", "", &parrafos(&[], "es")))),
        _ => ("blank", "En blanco", String::new()),
    };
    // la portada y la hoja en blanco no llevan la franja del patrón
    let solo = if n == 2 { "" } else { " showMasterSp=\"0\"" };
    format!("{XML}<p:sldLayout {NS} type=\"{tipo}\" preserve=\"1\"{solo}><p:cSld name=\"{nombre}\"><p:spTree>{GRUPO}{formas}</p:spTree></p:cSld><p:clrMapOvr><a:masterClrMapping/></p:clrMapOvr></p:sldLayout>")
}

fn relaciones(v: &[(&str, String)]) -> String {
    let r: String = v.iter().enumerate().map(|(i, (tipo, a))| format!("<Relationship Id=\"rId{}\" Type=\"{REL}/{tipo}\" Target=\"{a}\"/>", i + 1)).collect();
    format!("{XML}<Relationships xmlns=\"http://schemas.openxmlformats.org/package/2006/relationships\">{r}</Relationships>")
}

/// El archivo entero a partir de las láminas ya escritas: (lámina, notas, diseño que usa).
fn archivo(titulo: &str, laminas: Vec<(String, Option<String>, u32)>, ancho: i64, alto: i64) -> Result<Vec<u8>, String> {
    let mut v: Vec<(String, String)> = vec![];
    let mut tipos = String::new();
    let mut poner = |v: &mut Vec<(String, String)>, ruta: String, tipo: &str, texto: String| {
        tipos.push_str(&format!("<Override PartName=\"/{ruta}\" ContentType=\"application/vnd.openxmlformats-officedocument.{tipo}+xml\"/>"));
        v.push((ruta, texto));
    };
    let n = laminas.len();
    let mut de_la_presentacion = vec![("slideMaster", "slideMasters/slideMaster1.xml".to_string())];
    de_la_presentacion.extend((1..=n).map(|i| ("slide", format!("slides/slide{i}.xml"))));
    de_la_presentacion.push(("notesMaster", "notesMasters/notesMaster1.xml".into()));
    de_la_presentacion.push(("theme", "theme/theme1.xml".into()));
    let ids: String = (0..n).map(|i| format!("<p:sldId id=\"{}\" r:id=\"rId{}\"/>", 256 + i, i + 2)).collect();
    poner(&mut v, "ppt/presentation.xml".into(), "presentationml.presentation.main", format!("{XML}<p:presentation {NS}><p:sldMasterIdLst><p:sldMasterId id=\"2147483648\" r:id=\"rId1\"/></p:sldMasterIdLst><p:notesMasterIdLst><p:notesMasterId r:id=\"rId{}\"/></p:notesMasterIdLst><p:sldIdLst>{ids}</p:sldIdLst><p:sldSz cx=\"{ancho}\" cy=\"{alto}\"/><p:notesSz cx=\"6858000\" cy=\"9144000\"/></p:presentation>", n + 2));
    poner(&mut v, "ppt/slideMasters/slideMaster1.xml".into(), "presentationml.slideMaster", patron());
    for i in 1..=3 {
        poner(&mut v, format!("ppt/slideLayouts/slideLayout{i}.xml"), "presentationml.slideLayout", disenio(i));
        v.push((format!("ppt/slideLayouts/_rels/slideLayout{i}.xml.rels"), relaciones(&[("slideMaster", "../slideMasters/slideMaster1.xml".into())])));
    }
    let imagen = format!("<p:sp><p:nvSpPr><p:cNvPr id=\"2\" name=\"Lámina\"/><p:cNvSpPr><a:spLocks noGrp=\"1\" noRot=\"1\" noChangeAspect=\"1\"/></p:cNvSpPr><p:nvPr><p:ph type=\"sldImg\" idx=\"2\"/></p:nvPr></p:nvSpPr><p:spPr>{}<a:prstGeom prst=\"rect\"><a:avLst/></a:prstGeom></p:spPr></p:sp>", sitio(685_800, 1_143_000, 5_486_400, 3_086_100));
    let texto = hueco(3, "Notas", "type=\"body\" sz=\"quarter\" idx=\"3\"", &format!("{}<a:prstGeom prst=\"rect\"><a:avLst/></a:prstGeom>", sitio(685_800, 4_400_550, 5_486_400, 3_600_450)), &parrafos(&[], "es"));
    poner(&mut v, "ppt/notesMasters/notesMaster1.xml".into(), "presentationml.notesMaster", format!("{XML}<p:notesMaster {NS}><p:cSld>{FONDO}<p:spTree>{GRUPO}{imagen}{texto}</p:spTree></p:cSld>{MAPA}</p:notesMaster>"));
    v.push(("ppt/notesMasters/_rels/notesMaster1.xml.rels".into(), relaciones(&[("theme", "../theme/theme2.xml".into())])));
    poner(&mut v, "ppt/theme/theme1.xml".into(), "theme", tema("RAGIS"));
    poner(&mut v, "ppt/theme/theme2.xml".into(), "theme", tema("Notas"));
    v.push(("ppt/slideMasters/_rels/slideMaster1.xml.rels".into(), relaciones(&[("slideLayout", "../slideLayouts/slideLayout1.xml".into()), ("slideLayout", "../slideLayouts/slideLayout2.xml".into()), ("slideLayout", "../slideLayouts/slideLayout3.xml".into()), ("theme", "../theme/theme1.xml".into())])));
    v.push(("ppt/_rels/presentation.xml.rels".into(), relaciones(&de_la_presentacion)));
    for (i, (l, notas, disenio)) in laminas.into_iter().enumerate() {
        let i = i + 1;
        poner(&mut v, format!("ppt/slides/slide{i}.xml"), "presentationml.slide", l);
        let mut suyas = vec![("slideLayout", format!("../slideLayouts/slideLayout{disenio}.xml"))];
        if let Some(t) = notas {
            suyas.push(("notesSlide", format!("../notesSlides/notesSlide{i}.xml")));
            poner(&mut v, format!("ppt/notesSlides/notesSlide{i}.xml"), "presentationml.notesSlide", t);
            v.push((format!("ppt/notesSlides/_rels/notesSlide{i}.xml.rels"), relaciones(&[("notesMaster", "../notesMasters/notesMaster1.xml".into()), ("slide", format!("../slides/slide{i}.xml"))])));
        }
        v.push((format!("ppt/slides/_rels/slide{i}.xml.rels"), relaciones(&suyas)));
    }
    v.push(("docProps/core.xml".into(), format!("{XML}<cp:coreProperties xmlns:cp=\"http://schemas.openxmlformats.org/package/2006/metadata/core-properties\" xmlns:dc=\"http://purl.org/dc/elements/1.1/\"><dc:title>{}</dc:title><dc:creator>RAGIS</dc:creator></cp:coreProperties>", xml(titulo))));
    v.push(("_rels/.rels".into(), format!("{XML}<Relationships xmlns=\"http://schemas.openxmlformats.org/package/2006/relationships\"><Relationship Id=\"rId1\" Type=\"{REL}/officeDocument\" Target=\"ppt/presentation.xml\"/><Relationship Id=\"rId2\" Type=\"http://schemas.openxmlformats.org/package/2006/relationships/metadata/core-properties\" Target=\"docProps/core.xml\"/></Relationships>")));
    v.insert(0, ("[Content_Types].xml".into(), format!("{XML}<Types xmlns=\"http://schemas.openxmlformats.org/package/2006/content-types\"><Default Extension=\"rels\" ContentType=\"application/vnd.openxmlformats-package.relationships+xml\"/><Default Extension=\"xml\" ContentType=\"application/xml\"/>{tipos}<Override PartName=\"/docProps/core.xml\" ContentType=\"application/vnd.openxmlformats-package.core-properties+xml\"/></Types>")));
    comprimir(&v)
}

pub fn pptx(titulo: &str, v: &[Lamina], ingles: bool) -> Result<Vec<u8>, String> {
    let idioma = if ingles { "en-US" } else { "es-ES" };
    archivo(titulo, v.iter().map(|l| (lamina(l, idioma), (!l.notas.is_empty()).then(|| notas(l, idioma)), if l.portada { 1 } else { 2 })).collect(), ANCHO, ALTO)
}

/// Un póster A0 vertical: arriba el título y quién firma; debajo, los apartados en dos columnas.
pub fn poster(titulo: &str, firma: &str, v: &[Lamina], ingles: bool) -> Result<Vec<u8>, String> {
    let idioma = if ingles { "en-US" } else { "es-ES" };
    let (ancho, alto) = (841 * CM / 10, 1189 * CM / 10);
    let (margen, hueco_col, cabecera) = (3 * CM, 2 * CM, 14 * CM);
    let columna = (ancho - 2 * margen - hueco_col) / 2;
    let letra = |v: &[String], sz: u32, extra: &str, color: &str, vineta: bool| -> String {
        v.iter()
            .map(|t| {
                let p = if vineta { "<a:pPr marL=\"700000\" indent=\"-420000\"><a:spcBef><a:spcPts val=\"900\"/></a:spcBef><a:buFont typeface=\"Arial\"/><a:buChar char=\"•\"/></a:pPr>" } else { "" };
                format!("<a:p>{p}<a:r><a:rPr lang=\"{idioma}\" sz=\"{sz}\"{extra}><a:solidFill><a:schemeClr val=\"{color}\"/></a:solidFill></a:rPr><a:t>{}</a:t></a:r></a:p>", xml(&t.replace('\n', " ")))
            })
            .collect()
    };
    let mut id = 1;
    let mut caja = |nombre: &str, x: i64, y: i64, cx: i64, cy: i64, fondo: &str, cuerpo: String| {
        id += 1;
        let fondo = if fondo.is_empty() { "<a:noFill/>".to_string() } else { format!("<a:solidFill><a:schemeClr val=\"{fondo}\"/></a:solidFill>") };
        format!("<p:sp><p:nvSpPr><p:cNvPr id=\"{id}\" name=\"{}\"/><p:cNvSpPr txBox=\"1\"/><p:nvPr/></p:nvSpPr><p:spPr>{}<a:prstGeom prst=\"rect\"><a:avLst/></a:prstGeom>{fondo}</p:spPr><p:txBody><a:bodyPr wrap=\"square\" lIns=\"360000\" tIns=\"240000\" rIns=\"360000\" bIns=\"240000\" anchor=\"{}\"><a:normAutofit/></a:bodyPr><a:lstStyle/>{cuerpo}</p:txBody></p:sp>", xml(nombre), sitio(x, y, cx, cy), if y == 0 { "ctr" } else { "t" })
    };
    let mut formas = caja("Título", 0, 0, ancho, cabecera, "tx2", format!("{}{}", letra(&[titulo.to_string()], 9600, " b=\"1\"", "bg1", false), letra(&[firma.to_string()], 4400, "", "bg2", false)));
    // lo que ocupa cada apartado con la letra a `k` veces 32 puntos, para llenar la hoja sin salirse: unas 58 letras por renglón
    let renglones = |t: &str, k: f64, letras: f64| (t.chars().count() as f64 * k / letras).ceil().max(1.0);
    let alto_de = |l: &Lamina, k: f64| -> i64 {
        let texto: f64 = l.puntos.iter().map(|t| renglones(t, k, 58.0) * 1.4 + 0.4).sum::<f64>() + renglones(&l.titulo, k, 34.0) * 2.1 + l.tabla.len() as f64 * 1.9 + if l.tabla.is_empty() { 0.0 } else { 0.8 };
        ((texto * k + 1.8) * CM as f64) as i64
    };
    let libre = alto - cabecera - 2 * CM - margen;
    // se cambia de columna donde las dos quedan más parejas
    let corte = |k: f64| -> (usize, i64) {
        let altos: Vec<i64> = v.iter().map(|l| alto_de(l, k) + CM).collect();
        (0..=v.len()).map(|c| (c, altos[..c].iter().sum::<i64>().max(altos[c..].iter().sum()))).min_by_key(|x| x.1).unwrap_or((0, 0))
    };
    let k = (0..=16).map(|i| 1.9 - f64::from(i) * 0.08).find(|k| corte(*k).1 <= libre).unwrap_or(0.6);
    let corte = corte(k).0;
    let pt = |n: f64| (n * k).round() as u32 * 100;
    let mut y = cabecera + 2 * CM;
    let mut tablas = vec![];
    for (i, l) in v.iter().enumerate() {
        if i == corte {
            y = cabecera + 2 * CM;
        }
        let x = margen + if i >= corte { columna + hueco_col } else { 0 };
        let h = alto_de(l, k);
        formas.push_str(&caja(&l.titulo, x, y, columna, h, "bg2", format!("{}{}", letra(std::slice::from_ref(&l.titulo), pt(48.0), " b=\"1\"", "tx2", false), letra(&l.puntos, pt(32.0), "", "tx1", true))));
        if !l.tabla.is_empty() {
            let alto_tabla = (l.tabla.len() as f64 * 1.9 * k * CM as f64) as i64;
            tablas.push(tabla(100 + i as u32, l, Sitio { x: x + CM, y: y + h - alto_tabla - CM, ancho: columna - 2 * CM, fila: alto_tabla / l.tabla.len() as i64, letra: pt(26.0) }, idioma));
        }
        y += h + CM;
    }
    formas.push_str(&tablas.concat());
    let texto = format!("{XML}<p:sld {NS}><p:cSld><p:spTree>{GRUPO}{formas}</p:spTree></p:cSld><p:clrMapOvr><a:masterClrMapping/></p:clrMapOvr></p:sld>");
    let todas = Lamina { notas: v.iter().flat_map(|l| l.notas.iter().map(move |n| format!("{}: {n}", l.titulo))).collect(), ..Default::default() };
    archivo(titulo, vec![(texto, Some(notas(&todas, idioma)), 3)], ancho, alto)
}

#[cfg(test)]
mod pruebas {
    use super::*;
    use std::io::Read;

    fn partes(b: Vec<u8>) -> std::collections::BTreeMap<String, String> {
        let mut z = zip::ZipArchive::new(std::io::Cursor::new(b)).unwrap();
        (0..z.len())
            .map(|i| {
                let mut f = z.by_index(i).unwrap();
                let mut t = String::new();
                f.read_to_string(&mut t).unwrap();
                (f.name().to_string(), t)
            })
            .collect()
    }

    #[test]
    fn cada_parte_esta_declarada_y_cada_enlace_llega() {
        let v = [
            Lamina { titulo: "Sentido & vejez".into(), puntos: vec!["Ana Pérez".into()], portada: true, ..Default::default() },
            Lamina { titulo: "Resultados".into(), puntos: vec!["r < .54\u{1}".into()], tabla: vec![vec!["Grupo".into(), "M".into()], vec!["Mujer".into(), "51.46".into()]], notas: vec!["Welch: p = .122".into()], ..Default::default() },
        ];
        for p in [partes(pptx("Mi charla", &v, false).unwrap()), partes(poster("Mi póster", "Ana Pérez", &v, true).unwrap())] {
            let tipos = &p["[Content_Types].xml"];
            for (n, t) in &p {
                assert!(n.ends_with(".rels") || n.starts_with('[') || tipos.contains(&format!("\"/{n}\"")), "{n} sin declarar");
                assert!(!t.contains('\u{1}'));
                if let Some((carpeta, _)) = n.split_once("_rels/") {
                    for a in t.split("Target=\"").skip(1).map(|x| x.split('"').next().unwrap()) {
                        let ruta = match a.strip_prefix("../") {
                            Some(x) => format!("ppt/{x}"),
                            None => format!("{carpeta}{a}"),
                        };
                        assert!(p.contains_key(&ruta), "{n} enlaza a {ruta}, que no está");
                    }
                }
            }
        }
        let p = partes(pptx("Mi charla", &v, false).unwrap());
        assert!(p["ppt/slides/slide1.xml"].contains("Sentido &amp; vejez") && p["ppt/slides/slide2.xml"].contains("51.46") && p["ppt/notesSlides/notesSlide2.xml"].contains("p = .122"));
        assert!(p["ppt/slides/slide2.xml"].contains("descr=\"Tabla: Resultados (2 × 2). Grupo, M\""));
        if let Ok(d) = std::env::var("RAGIS_VER_PPTX") {
            std::fs::write(d, pptx("Mi charla", &v, false).unwrap()).unwrap();
        }
        assert!(!p.contains_key("ppt/notesSlides/notesSlide1.xml"), "sin notas no hay página de notas");
    }
}
