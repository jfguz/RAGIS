//! Escritura de documentos: los mismos bloques salen en Word (Times New Roman 12, APA 7) o en Markdown.
use std::io::Write;

/// Un bloque de texto. En los párrafos, `**negrita**` y `*cursiva*`.
#[derive(Debug, Clone, PartialEq)]
pub enum Bloque {
    Titulo(u8, String),
    Parrafo(String),
    Punto(String),
    Cita(String),
    Referencia(String),
    /// Tal cual, carácter a carácter: una cadena de búsqueda que alguien tiene que poder copiar y repetir.
    Codigo(String),
    /// Con la primera fila de cabecera.
    Tabla(Vec<Vec<String>>),
    Salto,
}

pub use Bloque::*;

/// Un asterisco que es del texto y no una marca de formato: cada formato lo escribe a su manera.
pub const ASTERISCO: char = '\u{FDD0}';

/// El texto de una persona o de un artículo, para que nada suyo cambie el formato: «depress*» y «p < .001***» salen tal cual.
pub fn literal(t: &str) -> String {
    t.replace('*', "\u{FDD0}")
}

/// Lo mismo, dicho donde importa: el asterisco que trunca una búsqueda tiene que seguir siéndolo al copiarlo.
pub fn exacto(t: &str) -> String {
    literal(t)
}

pub fn markdown(v: &[Bloque]) -> String {
    let mut s = String::new();
    for (i, b) in v.iter().enumerate() {
        let pegado = matches!((b, i.checked_sub(1).map(|i| &v[i])), (Punto(_), Some(Punto(_))));
        if i > 0 && !pegado {
            s.push('\n');
        }
        match b {
            Titulo(n, t) => s.push_str(&format!("{} {}\n", "#".repeat(*n as usize), sin_etiquetas(t))),
            Parrafo(t) | Referencia(t) => s.push_str(&format!("{}\n", sin_etiquetas(t))),
            Punto(t) => s.push_str(&format!("- {}\n", sin_etiquetas(t).replace('\n', "\n  "))),
            Cita(t) => s.push_str(&sin_etiquetas(t).lines().map(|l| format!("> {l}\n")).collect::<String>()),
            Tabla(f) => {
                for (k, fila) in f.iter().enumerate() {
                    s.push_str(&format!("| {} |\n", fila.iter().map(|c| sin_etiquetas(c).replace('|', "\\|").replace('\n', "<br>")).collect::<Vec<_>>().join(" | ")));
                    if k == 0 {
                        s.push_str(&format!("|{}\n", " --- |".repeat(fila.len())));
                    }
                }
            }
            Codigo(t) => s.push_str(&format!("```\n{t}\n```\n")),
            Salto => {}
        }
    }
    s.replace(ASTERISCO, "\\*")
}

/// En Markdown, «<risas>» sería una etiqueta y no se vería, y «![x](dirección)» iría a buscar una imagen fuera.
fn sin_etiquetas(t: &str) -> String {
    let mut s = String::with_capacity(t.len());
    let mut cs = t.chars().peekable();
    while let Some(c) = cs.next() {
        let sigue = cs.peek().copied();
        if (c == '<' && sigue.is_some_and(|x| x.is_ascii_alphabetic() || matches!(x, '/' | '!' | '?'))) || (c == ']' && matches!(sigue, Some('(' | '['))) {
            s.push('\\');
        }
        s.push(c);
    }
    s
}

pub(crate) fn xml(t: &str) -> String {
    crate::formatos::esc(&t.chars().filter(|c| !c.is_control() || matches!(c, '\n' | '\t')).map(|c| if c == ASTERISCO { '*' } else { c }).collect::<String>())
}

/// Trozos de una línea con su formato: (texto, negrita, cursiva).
fn trozos(t: &str) -> Vec<(String, bool, bool)> {
    let (mut v, mut actual, mut negrita, mut cursiva) = (vec![], String::new(), false, false);
    let mut cs = t.chars().peekable();
    while let Some(c) = cs.next() {
        if c != '*' {
            actual.push(if c == ASTERISCO { '*' } else { c });
            continue;
        }
        if !actual.is_empty() {
            v.push((std::mem::take(&mut actual), negrita, cursiva));
        }
        if cs.peek() == Some(&'*') {
            cs.next();
            negrita = !negrita;
        } else {
            cursiva = !cursiva;
        }
    }
    if !actual.is_empty() {
        v.push((actual, negrita, cursiva));
    }
    v
}

/// Un texto por líneas, cada una en trozos con su formato.
pub(crate) fn lineas(t: &str) -> Vec<Vec<(String, bool, bool)>> {
    t.lines().map(trozos).collect()
}

/// Un texto partido por sus direcciones: `true` en las que se pueden pulsar. El punto o el paréntesis de detrás no son suyos; los
/// «<» de un DOI antiguo, «10.1002/(SICI)…55:3<243::AID-JCLP2>3.0.CO;2-N», sí.
pub(crate) fn con_enlaces(t: &str) -> Vec<(&str, bool)> {
    let (mut v, mut desde) = (vec![], 0);
    while let Some(i) = ["https://", "http://"].iter().filter_map(|x| t[desde..].find(x)).min().map(|i| desde + i) {
        let doi = t[i..].split_once("://").is_some_and(|x| ["doi.org/", "dx.doi.org/"].iter().any(|d| x.1.starts_with(d)));
        let mut u = t[i..].split(|c: char| c.is_whitespace() || "\"«»“”|".contains(c) || (!doi && "<>".contains(c))).next().unwrap_or("");
        while let Some(c) = u.chars().next_back().filter(|c| match c {
            ')' => u.matches(')').count() > u.matches('(').count(),
            ']' => u.matches(']').count() > u.matches('[').count(),
            '>' => u.matches('>').count() > u.matches('<').count(),
            _ => ".,;:!?'’*…".contains(*c),
        }) {
            u = &u[..u.len() - c.len_utf8()];
        }
        let vale = u.split_once("://").is_some_and(|x| !x.1.is_empty());
        if vale {
            v.push((&t[desde..i], false));
        }
        v.push(if vale { (u, true) } else { (&t[desde..i + u.len()], false) });
        desde = i + u.len();
    }
    v.push((&t[desde..], false));
    v.retain(|x| !x.0.is_empty());
    v
}

/// A dónde lleva: con lo que una dirección no admite escrito como `%3C`. Word da por estropeado el documento si no.
pub(crate) fn destino(u: &str) -> String {
    let b = u.as_bytes();
    let casa = u.find("://").and_then(|i| u[i + 3..].find('/').map(|j| i + 3 + j)).unwrap_or(u.len());
    let mut s = String::with_capacity(u.len());
    for (i, c) in b.iter().enumerate() {
        let vale = match c {
            b'%' => b.get(i + 1..i + 3).is_some_and(|x| x.iter().all(u8::is_ascii_hexdigit)),
            b'[' | b']' => i < casa,
            _ => c.is_ascii_alphanumeric() || b"-._~:/?#@!$&'()*+,;=".contains(c),
        };
        if vale { s.push(*c as char) } else { s.push_str(&format!("%{c:02X}")) }
    }
    s
}

/// Lo que pesa cada columna de una tabla, según lo que lleva, entre un mínimo y un máximo; y siempre lo bastante para no partir su
/// palabra más larga.
pub(crate) fn pesos(filas: &[Vec<String>]) -> Vec<f64> {
    /// Las letras que caben, más o menos, a lo ancho de la hoja con la letra de las tablas.
    const CABEN: f64 = 105.0;
    let columnas = filas.iter().map(Vec::len).max().unwrap_or(1).max(1);
    let mut v: Vec<f64> = (0..columnas).map(|c| filas.iter().map(|f| f.get(c).map(|x| x.chars().count()).unwrap_or(0) as f64).sum::<f64>().sqrt().clamp(3.0, 40.0)).collect();
    let total: f64 = v.iter().sum();
    for (c, p) in v.iter_mut().enumerate() {
        let palabra = filas.iter().filter_map(|f| f.get(c)).flat_map(|x| x.split(' ')).map(|w| w.chars().count()).max().unwrap_or(0).min(16);
        *p = p.max((palabra as f64 + 3.0) / CABEN * total);
    }
    v
}

/// Así se escribe una dirección hasta que `enlazar` le da su número.
const ENLACE: &str = "r:id=\"enlace:";

/// Word guarda las direcciones aparte: las numera, las cambia por su número y devuelve la relación de todas.
fn enlazar(cuerpo: &str) -> (String, String) {
    let (mut s, mut relaciones, mut vistas) = (String::new(), String::new(), std::collections::HashMap::new());
    let mut trozos = cuerpo.split(ENLACE);
    s.push_str(trozos.next().unwrap_or(""));
    for x in trozos {
        let (url, resto) = x.split_once('"').unwrap_or((x, ""));
        let n = vistas.len() + 1;
        let n = *vistas.entry(url).or_insert_with(|| {
            relaciones.push_str(&format!("<Relationship Id=\"enlace{n}\" Type=\"http://schemas.openxmlformats.org/officeDocument/2006/relationships/hyperlink\" Target=\"{url}\" TargetMode=\"External\"/>"));
            n
        });
        s.push_str(&format!("r:id=\"enlace{n}\"{resto}"));
    }
    (s, relaciones)
}

/// Una o varias líneas dentro del mismo párrafo. La letra y el tamaño los pone el estilo.
fn letras(texto: &str) -> String {
    let mut s = String::new();
    for (i, linea) in texto.lines().enumerate() {
        if i > 0 {
            s.push_str("<w:r><w:br/></w:r>");
        }
        for (t, b, c) in trozos(linea) {
            for (t, enlace) in con_enlaces(&t) {
                let formato = [if enlace { "<w:rStyle w:val=\"Hyperlink\"/>" } else { "" }, if b { "<w:b/>" } else { "" }, if c { "<w:i/>" } else { "" }].concat();
                let formato = if formato.is_empty() { formato } else { format!("<w:rPr>{formato}</w:rPr>") };
                let r = format!("<w:r>{formato}<w:t xml:space=\"preserve\">{}</w:t></w:r>", xml(t));
                s.push_str(&if enlace { format!("<w:hyperlink {ENLACE}{}\">{r}</w:hyperlink>", xml(&destino(t))) } else { r });
            }
        }
    }
    s
}

fn parrafo(estilo: &str, t: &str) -> String {
    // la lista va también en el párrafo: hay programas que no la buscan en el estilo
    let punto = if estilo == "ListBullet" { "<w:numPr><w:ilvl w:val=\"0\"/><w:numId w:val=\"1\"/></w:numPr>" } else { "" };
    format!("<w:p><w:pPr><w:pStyle w:val=\"{estilo}\"/>{punto}</w:pPr>{}</w:p>", letras(t))
}

fn tabla(filas: &[Vec<String>], ancho: u32) -> String {
    let peso = pesos(filas);
    let total: f64 = peso.iter().sum();
    let anchos: Vec<u32> = peso.iter().map(|p| (p / total * ancho as f64) as u32).collect();
    // los bordes van también aquí: la vista previa del Mac y otros programas no miran el estilo
    let mut s = format!(
        "<w:tbl><w:tblPr><w:tblStyle w:val=\"Tabla\"/><w:tblW w:w=\"{ancho}\" w:type=\"dxa\"/>{}<w:tblLayout w:type=\"fixed\"/><w:tblLook w:val=\"0020\" w:firstRow=\"1\" w:lastRow=\"0\" w:firstColumn=\"0\" w:lastColumn=\"0\" w:noHBand=\"1\" w:noVBand=\"1\"/></w:tblPr><w:tblGrid>{}</w:tblGrid>",
        bordes(),
        anchos.iter().map(|a| format!("<w:gridCol w:w=\"{a}\"/>")).collect::<String>()
    );
    for (i, f) in filas.iter().enumerate() {
        s.push_str(if i == 0 { "<w:tr><w:trPr><w:cantSplit/><w:tblHeader/></w:trPr>" } else { "<w:tr>" });
        for (c, a) in anchos.iter().enumerate() {
            s.push_str(&format!("<w:tc><w:tcPr><w:tcW w:w=\"{a}\" w:type=\"dxa\"/></w:tcPr>{}</w:tc>", parrafo(if i == 0 { "CabeceraTabla" } else { "TextoTabla" }, f.get(c).map_or("", String::as_str))));
        }
        s.push_str("</w:tr>");
    }
    s + "</w:tbl>" + &parrafo("BodyText", "")
}

/// La hoja: apaisada para las tablas anchas; A4, o carta donde se usa.
#[derive(Clone, Copy, Default)]
pub struct Hoja {
    pub apaisado: bool,
    pub carta: bool,
}

impl Hoja {
    /// Ancho y alto en veinteavos de punto, ya girados.
    fn medidas(self) -> (u32, u32) {
        let (corto, largo) = if self.carta { (12240, 15840) } else { (11906, 16838) };
        if self.apaisado { (largo, corto) } else { (corto, largo) }
    }
    /// Lo mismo en centímetros.
    pub fn cm(self) -> (&'static str, &'static str) {
        let (corto, largo) = if self.carta { ("21.59cm", "27.94cm") } else { ("21cm", "29.7cm") };
        if self.apaisado { (largo, corto) } else { (corto, largo) }
    }
}

fn bordes() -> String {
    format!("<w:tblBorders>{}</w:tblBorders>", ["top", "bottom", "insideH"].map(|l| format!("<w:{l} w:val=\"single\" w:sz=\"6\" w:space=\"0\" w:color=\"444444\"/>")).concat())
}

/// Los estilos: cambiar uno en Word cambia todo lo que lo usa. (nombre en Word, clave, párrafo, letra)
fn estilos(idioma: &str) -> String {
    let doble = "w:line=\"480\" w:lineRule=\"auto\"/>";
    let titulo = |n: u8, p: &str, l: &str| (format!("heading {n}"), format!("Heading{n}"), format!("<w:keepNext/>{p}<w:outlineLvl w:val=\"{}\"/>", n - 1), format!("<w:b/>{l}"));
    let otro = |n: &str, k: &str, p: String, l: &str| (n.to_string(), k.to_string(), p, l.to_string());
    let v = [
        titulo(1, &format!("<w:spacing w:before=\"240\" w:after=\"240\" {doble}<w:jc w:val=\"center\"/>"), "<w:sz w:val=\"28\"/><w:szCs w:val=\"28\"/>"),
        titulo(2, "<w:spacing w:before=\"240\" w:after=\"60\"/>", ""),
        titulo(3, "<w:spacing w:before=\"240\" w:after=\"60\"/>", "<w:i/>"),
        otro("Body Text", "BodyText", "<w:spacing w:after=\"120\" w:line=\"360\" w:lineRule=\"auto\"/>".into(), ""),
        otro("List Bullet", "ListBullet", "<w:numPr><w:numId w:val=\"1\"/></w:numPr><w:spacing w:after=\"60\" w:line=\"300\" w:lineRule=\"auto\"/>".into(), ""),
        otro("Quote", "Quote", "<w:spacing w:after=\"120\" w:line=\"300\" w:lineRule=\"auto\"/><w:ind w:left=\"720\" w:right=\"360\"/>".into(), "<w:sz w:val=\"22\"/><w:szCs w:val=\"22\"/>"),
        otro("Bibliography", "Bibliography", format!("<w:spacing w:after=\"0\" {doble}<w:ind w:left=\"720\" w:hanging=\"720\"/>"), ""),
        otro("Search String", "Codigo", "<w:spacing w:after=\"120\"/><w:ind w:left=\"425\"/>".into(), "<w:rFonts w:ascii=\"Courier New\" w:hAnsi=\"Courier New\" w:cs=\"Courier New\"/><w:sz w:val=\"20\"/><w:szCs w:val=\"20\"/>"),
        otro("Table Text", "TextoTabla", "<w:spacing w:before=\"40\" w:after=\"40\"/>".into(), "<w:sz w:val=\"18\"/><w:szCs w:val=\"18\"/>"),
        otro("Table Heading", "CabeceraTabla", "<w:keepNext/><w:spacing w:before=\"40\" w:after=\"40\"/>".into(), "<w:b/><w:sz w:val=\"18\"/><w:szCs w:val=\"18\"/>"),
        otro("header", "Header", "<w:jc w:val=\"right\"/>".into(), ""),
    ];
    let v: String = v.iter().map(|(nombre, clave, p, l)| format!("<w:style w:type=\"paragraph\" w:styleId=\"{clave}\"><w:name w:val=\"{nombre}\"/><w:basedOn w:val=\"Normal\"/>{}<w:qFormat/><w:pPr>{p}</w:pPr><w:rPr>{l}</w:rPr></w:style>", if clave.starts_with("Heading") { "<w:next w:val=\"BodyText\"/>" } else { "" })).collect();
    format!(
        "{XML}<w:styles {W}><w:docDefaults><w:rPrDefault><w:rPr><w:rFonts w:ascii=\"Times New Roman\" w:hAnsi=\"Times New Roman\" w:eastAsia=\"Times New Roman\" w:cs=\"Times New Roman\"/><w:sz w:val=\"24\"/><w:szCs w:val=\"24\"/><w:lang w:val=\"{idioma}\" w:eastAsia=\"{idioma}\" w:bidi=\"ar-SA\"/></w:rPr></w:rPrDefault><w:pPrDefault/></w:docDefaults>\
<w:style w:type=\"paragraph\" w:default=\"1\" w:styleId=\"Normal\"><w:name w:val=\"Normal\"/><w:qFormat/></w:style><w:style w:type=\"table\" w:default=\"1\" w:styleId=\"TableNormal\"><w:name w:val=\"Normal Table\"/><w:tblPr><w:tblInd w:w=\"0\" w:type=\"dxa\"/></w:tblPr></w:style>{v}\
<w:style w:type=\"character\" w:styleId=\"Hyperlink\"><w:name w:val=\"Hyperlink\"/><w:rPr><w:color w:val=\"0563C1\"/><w:u w:val=\"single\"/></w:rPr></w:style>\
<w:style w:type=\"table\" w:customStyle=\"1\" w:styleId=\"Tabla\"><w:name w:val=\"RAGIS\"/><w:basedOn w:val=\"TableNormal\"/><w:tblPr>{}<w:tblCellMar><w:left w:w=\"80\" w:type=\"dxa\"/><w:right w:w=\"80\" w:type=\"dxa\"/></w:tblCellMar></w:tblPr></w:style></w:styles>",
        bordes()
    )
}

const XML: &str = "<?xml version=\"1.0\" encoding=\"UTF-8\" standalone=\"yes\"?>";
const W: &str = "xmlns:w=\"http://schemas.openxmlformats.org/wordprocessingml/2006/main\"";

/// Documento Word: con su idioma, el número de página arriba a la derecha (APA 7, 2.18) y todo con estilos.
pub fn docx(titulo: &str, bloques: &[Bloque], hoja: Hoja, en: bool) -> Result<Vec<u8>, String> {
    let idioma = if en { "en-US" } else { "es-ES" };
    let (an, al) = hoja.medidas();
    let margen = if hoja.apaisado { 1080 } else { 1440 };
    let cuerpo: String = bloques
        .iter()
        .map(|b| match b {
            Titulo(n, t) => parrafo(&format!("Heading{}", (*n).clamp(1, 3)), t),
            Parrafo(t) => parrafo("BodyText", t),
            Punto(t) => parrafo("ListBullet", t),
            Cita(t) => parrafo("Quote", t),
            Referencia(t) => parrafo("Bibliography", t),
            Codigo(t) => parrafo("Codigo", &literal(t)),
            Tabla(f) if !f.is_empty() => tabla(f, an - 2 * margen),
            Tabla(_) => String::new(),
            Salto => "<w:p><w:r><w:br w:type=\"page\"/></w:r></w:p>".into(),
        })
        .collect();
    let (cuerpo, enlaces) = enlazar(&cuerpo);
    let rel = "http://schemas.openxmlformats.org/officeDocument/2006/relationships";
    let documento = format!(
        "{XML}<w:document {W} xmlns:r=\"{rel}\"><w:body>{cuerpo}<w:sectPr><w:headerReference w:type=\"default\" r:id=\"rId2\"/><w:pgSz w:w=\"{an}\" w:h=\"{al}\"{}/><w:pgMar w:top=\"{margen}\" w:right=\"{margen}\" w:bottom=\"{margen}\" w:left=\"{margen}\" w:header=\"720\" w:footer=\"720\" w:gutter=\"0\"/></w:sectPr></w:body></w:document>",
        if hoja.apaisado { " w:orient=\"landscape\"" } else { "" }
    );
    let encabezado = format!("{XML}<w:hdr {W}><w:p><w:pPr><w:pStyle w:val=\"Header\"/><w:jc w:val=\"right\"/></w:pPr><w:fldSimple w:instr=\" PAGE \"><w:r><w:t>1</w:t></w:r></w:fldSimple></w:p></w:hdr>");
    let puntos = format!("{XML}<w:numbering {W}><w:abstractNum w:abstractNumId=\"0\"><w:multiLevelType w:val=\"singleLevel\"/><w:lvl w:ilvl=\"0\"><w:start w:val=\"1\"/><w:numFmt w:val=\"bullet\"/><w:pStyle w:val=\"ListBullet\"/><w:lvlText w:val=\"•\"/><w:lvlJc w:val=\"left\"/><w:pPr><w:ind w:left=\"425\" w:hanging=\"283\"/></w:pPr></w:lvl></w:abstractNum><w:num w:numId=\"1\"><w:abstractNumId w:val=\"0\"/></w:num></w:numbering>");
    // sin esto Word lo abre en «modo de compatibilidad»
    let ajustes = format!("{XML}<w:settings {W}><w:compat><w:compatSetting w:name=\"compatibilityMode\" w:uri=\"http://schemas.microsoft.com/office/word\" w:val=\"15\"/></w:compat><w:themeFontLang w:val=\"{idioma}\"/></w:settings>");
    let partes = [("styles", estilos(idioma), "rId1"), ("header", encabezado, "rId2"), ("numbering", puntos, "rId3"), ("settings", ajustes, "rId4")];
    let tipos = format!(
        "{XML}<Types xmlns=\"http://schemas.openxmlformats.org/package/2006/content-types\"><Default Extension=\"rels\" ContentType=\"application/vnd.openxmlformats-package.relationships+xml\"/><Default Extension=\"xml\" ContentType=\"application/xml\"/><Override PartName=\"/word/document.xml\" ContentType=\"application/vnd.openxmlformats-officedocument.wordprocessingml.document.main+xml\"/>{}<Override PartName=\"/docProps/core.xml\" ContentType=\"application/vnd.openxmlformats-package.core-properties+xml\"/></Types>",
        partes.iter().map(|p| format!("<Override PartName=\"/word/{0}.xml\" ContentType=\"application/vnd.openxmlformats-officedocument.wordprocessingml.{0}+xml\"/>", p.0)).collect::<String>()
    );
    let relaciones = |v: String| format!("{XML}<Relationships xmlns=\"http://schemas.openxmlformats.org/package/2006/relationships\">{v}</Relationships>");
    let rels = relaciones(format!("<Relationship Id=\"rId1\" Type=\"{rel}/officeDocument\" Target=\"word/document.xml\"/><Relationship Id=\"rId2\" Type=\"http://schemas.openxmlformats.org/package/2006/relationships/metadata/core-properties\" Target=\"docProps/core.xml\"/>"));
    let rels_doc = relaciones(partes.iter().map(|p| format!("<Relationship Id=\"{}\" Type=\"{rel}/{1}\" Target=\"{1}.xml\"/>", p.2, p.0)).chain([enlaces]).collect());
    let core = format!("{XML}<cp:coreProperties xmlns:cp=\"http://schemas.openxmlformats.org/package/2006/metadata/core-properties\" xmlns:dc=\"http://purl.org/dc/elements/1.1/\"><dc:title>{}</dc:title><dc:creator>RAGIS</dc:creator><dc:language>{idioma}</dc:language></cp:coreProperties>", xml(titulo));
    let mut v = vec![("[Content_Types].xml".to_string(), tipos), ("_rels/.rels".into(), rels), ("docProps/core.xml".into(), core), ("word/document.xml".into(), documento), ("word/_rels/document.xml.rels".into(), rels_doc)];
    v.extend(partes.into_iter().map(|p| (format!("word/{}.xml", p.0), p.1)));
    comprimir(&v)
}

/// Archivos de texto en un ZIP.
pub fn comprimir(archivos: &[(String, String)]) -> Result<Vec<u8>, String> {
    comprimir_bytes(archivos.iter().map(|(n, c)| (n.as_str(), c.as_bytes())))
}

pub fn comprimir_bytes<'a>(archivos: impl Iterator<Item = (&'a str, &'a [u8])>) -> Result<Vec<u8>, String> {
    let mut buf = std::io::Cursor::new(Vec::new());
    let mut z = zip::ZipWriter::new(&mut buf);
    for (nombre, contenido) in archivos {
        // el tipo de un ODT o un EPUB va sin comprimir
        let como = if nombre == "mimetype" { zip::CompressionMethod::Stored } else { zip::CompressionMethod::Deflated };
        z.start_file(nombre, zip::write::SimpleFileOptions::default().compression_method(como)).map_err(|e| e.to_string())?;
        z.write_all(contenido).map_err(|e| e.to_string())?;
    }
    z.finish().map_err(|e| e.to_string())?;
    Ok(buf.into_inner())
}

#[cfg(test)]
mod pruebas {
    use super::*;

    #[test]
    fn word_y_markdown() {
        let v = [
            Titulo(1, "Mi tesis & yo".into()),
            Parrafo("Un *texto* con **peso**\ny otra línea <b>".into()),
            Punto("uno".into()),
            Punto("dos".into()),
            Tabla(vec![vec!["A".into(), "B".into()], vec!["1|2".into(), "x\ny".into()]]),
            Cita("«Una cita»".into()),
            Referencia("Soto, A. (2020). *Libro*.".into()),
        ];
        assert_eq!(markdown(&v), "# Mi tesis & yo\n\nUn *texto* con **peso**\ny otra línea \\<b>\n\n- uno\n- dos\n\n| A | B |\n| --- | --- |\n| 1\\|2 | x<br>y |\n\n> «Una cita»\n\nSoto, A. (2020). *Libro*.\n");
        let b = docx("Mi tesis & yo", &v, Hoja { apaisado: true, carta: false }, false).unwrap();
        assert_eq!([(false, false), (true, true)].map(|(apaisado, carta)| Hoja { apaisado, carta }.medidas()), [(11906, 16838), (15840, 12240)]);
        // el mismo lector que usa RAGIS para los Word lo entiende
        let t = crate::extraer::a_texto("x.docx", &b).unwrap();
        assert!(t.contains("Mi tesis & yo") && t.contains("Un texto con peso\ny otra línea <b>") && t.contains("| 1\\|2 |") && t.contains("Soto, A. (2020). Libro."), "{t}");
        assert!(t.contains("- uno\n- dos"), "{t}");
        for (parte, lleva) in [("word/styles.xml", "<w:lang w:val=\"es-ES\""), ("word/header.xml", " PAGE "), ("word/numbering.xml", "w:val=\"bullet\""), ("word/document.xml", "<w:tblStyle w:val=\"Tabla\"/>"), ("word/settings.xml", "compatibilityMode")] {
            assert!(crate::convertir::de_zip(&mut crate::convertir::abrir_zip(&b).unwrap(), parte).unwrap().contains(lleva), "{parte}");
        }
        // en Markdown lo que alguien dijo no puede ser una etiqueta, ni ir a buscar una imagen fuera
        assert_eq!(markdown(&[Cita("<risas> p < .05 y a<3 ![x](http://f/i.png) [l](u)".into())]), "> \\<risas> p < .05 y a<3 ![x\\](http://f/i.png) [l\\](u)\n");
        // un asterisco del texto sigue siendo un asterisco: «depress*» se vuelve a buscar, «***» se lee
        let suyo = [Parrafo(format!("*Cadena:* {}", literal("depress* AND (*itis)"))), Tabla(vec![vec!["r".into()], vec![literal(".45***")]])];
        assert_eq!(markdown(&suyo), "*Cadena:* depress\\* AND (\\*itis)\n\n| r |\n| --- |\n| .45\\*\\*\\* |\n");
        for b in [docx("x", &suyo, Hoja::default(), true).unwrap(), crate::odt::odt("x", &suyo, Hoja::default(), true).unwrap()] {
            let mut z = crate::convertir::abrir_zip(&b).unwrap();
            let dentro = ["word/document.xml", "content.xml"].iter().find_map(|p| crate::convertir::de_zip(&mut z, p)).unwrap();
            assert!(dentro.contains("depress* AND (*itis)") && dentro.contains(">.45***<"), "{dentro}");
        }
        if let Ok(d) = std::env::var("RAGIS_VER_WORD") {
            std::fs::write(d, b).unwrap();
        }
    }

    /// Los DOI y las direcciones se pueden pulsar, en Word y en OpenDocument, y se siguen leyendo igual.
    #[test]
    fn las_direcciones_se_pueden_pulsar() {
        assert_eq!(con_enlaces("Ver https://doi.org/10.1016/S0140-6736(20)30183-5. (O https://e.org/a?b=1&c=2), fin"), [("Ver ", false), ("https://doi.org/10.1016/S0140-6736(20)30183-5", true), (". (O ", false), ("https://e.org/a?b=1&c=2", true), ("), fin", false)]);
        // los DOI de Wiley de los noventa llevan «<» y «>»
        let sici = "https://doi.org/10.1002/(SICI)1097-4679(199903)55:3<243::AID-JCLP2>3.0.CO;2-N";
        assert_eq!(con_enlaces(&format!("<{sici}>, <https://e.org/a>")), [("<", false), (sici, true), (">, <", false), ("https://e.org/a", true), (">", false)]);
        assert_eq!(destino(sici), "https://doi.org/10.1002/(SICI)1097-4679(199903)55:3%3C243::AID-JCLP2%3E3.0.CO;2-N");
        assert_eq!(destino("https://e.org/año%20x%zz[1]"), "https://e.org/a%C3%B1o%20x%25zz%5B1%5D");
        assert_eq!(con_enlaces("http:// y nada"), [("http://", false), (" y nada", false)]);
        let v = [Referencia("Soto, A. (2020). *Libro*. https://e.org/a?b=1&c=2".into()), Tabla(vec![vec!["DOI".into()], vec!["https://doi.org/10.5555/x".into()], vec!["https://doi.org/10.5555/x".into()]])];
        let b = docx("t", &v, Hoja::default(), false).unwrap();
        let parte = |b: &[u8], p: &str| crate::convertir::de_zip(&mut crate::convertir::abrir_zip(b).unwrap(), p).unwrap();
        let (d, r) = (parte(&b, "word/document.xml"), parte(&b, "word/_rels/document.xml.rels"));
        assert_eq!((d.matches("<w:hyperlink r:id=\"enlace2\">").count(), r.matches("TargetMode=\"External\"").count()), (2, 2), "{d}");
        assert!(r.contains("Id=\"enlace1\"") && r.contains("Target=\"https://e.org/a?b=1&amp;c=2\"") && !d.contains("enlace:"), "{r}");
        let o = crate::odt::odt("t", &v, Hoja::default(), false).unwrap();
        assert!(parte(&o, "content.xml").contains("<text:a xlink:type=\"simple\" xlink:href=\"https://e.org/a?b=1&amp;c=2\">https://e.org/a?b=1&amp;c=2</text:a>"));
        for (n, b) in [("x.docx", b), ("x.odt", o)] {
            let t = crate::extraer::a_texto(n, &b).unwrap();
            assert!(t.contains("https://e.org/a?b=1&c=2") && t.matches("https://doi.org/10.5555/x").count() == 2, "{n}: {t}");
        }
    }

    /// `depress*` tiene que poder copiarse del documento y pegarse en la base: «∗» (U+2217) no trunca.
    #[test]
    fn una_busqueda_sale_caracter_a_caracter() {
        let q = "TITLE-ABS-KEY(\"meaning in life\" AND depress* AND (elder* OR \"old* adult*\"))";
        let v = [Codigo(q.into()), Parrafo(format!("**Búsqueda:** {}", exacto(q)))];
        for (nombre, b) in [("x.docx", docx("t", &v, Hoja::default(), false).unwrap()), ("x.odt", crate::odt::odt("t", &v, Hoja::default(), false).unwrap())] {
            let t = crate::extraer::a_texto(nombre, &b).unwrap();
            assert_eq!(t.matches(q).count(), 2, "{nombre}: {t}");
        }
        let md = markdown(&v);
        assert!(md.starts_with(&format!("```\n{q}\n```\n")) && md.contains("depress\\* AND"), "{md}");
        assert!(crate::latex::tex("t", &v, Hoja::default(), &[], false).matches("depress* AND").count() == 2);
    }
}
