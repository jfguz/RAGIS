//! Los mismos bloques que `word`, en OpenDocument (.odt): el formato abierto que leen LibreOffice, Word y Google Docs.
use crate::word::{comprimir, con_enlaces, destino, lineas, xml, Bloque, Bloque::*};

const NS: &str = "xmlns:office=\"urn:oasis:names:tc:opendocument:xmlns:office:1.0\" xmlns:style=\"urn:oasis:names:tc:opendocument:xmlns:style:1.0\" xmlns:text=\"urn:oasis:names:tc:opendocument:xmlns:text:1.0\" xmlns:table=\"urn:oasis:names:tc:opendocument:xmlns:table:1.0\" xmlns:fo=\"urn:oasis:names:tc:opendocument:xmlns:xsl-fo-compatible:1.0\" xmlns:svg=\"urn:oasis:names:tc:opendocument:xmlns:svg-compatible:1.0\" xmlns:dc=\"http://purl.org/dc/elements/1.1/\" xmlns:xlink=\"http://www.w3.org/1999/xlink\" xmlns:meta=\"urn:oasis:names:tc:opendocument:xmlns:meta:1.0\"";
const XML: &str = "<?xml version=\"1.0\" encoding=\"UTF-8\"?>";

/// Los formatos de letra que usan los textos, con su nombre.
pub const LETRAS: &str = "<style:style style:name=\"RagisN\" style:family=\"text\"><style:text-properties fo:font-weight=\"bold\"/></style:style><style:style style:name=\"RagisC\" style:family=\"text\"><style:text-properties fo:font-style=\"italic\"/></style:style><style:style style:name=\"RagisNC\" style:family=\"text\"><style:text-properties fo:font-weight=\"bold\" fo:font-style=\"italic\"/></style:style><style:style style:name=\"RagisV\" style:family=\"text\"><style:text-properties style:text-position=\"super 58%\"/></style:style>";

fn letras(t: &str) -> String {
    let mut s = String::new();
    for (i, linea) in lineas(t).into_iter().enumerate() {
        if i > 0 {
            s.push_str("<text:line-break/>");
        }
        for (x, negrita, cursiva) in linea {
            // dos espacios seguidos se escriben aparte en ODF
            let x: String = con_enlaces(&x).into_iter().map(|(x, enlace)| {
                let y = xml(x).replace("  ", " <text:s/>");
                if enlace { format!("<text:a xlink:type=\"simple\" xlink:href=\"{}\">{y}</text:a>", xml(&destino(x))) } else { y }
            }).collect();
            s.push_str(&match (negrita, cursiva) {
                (false, false) => x,
                (n, c) => format!("<text:span text:style-name=\"Ragis{}{}\">{x}</text:span>", if n { "N" } else { "" }, if c { "C" } else { "" }),
            });
        }
    }
    s
}

pub fn odt(titulo: &str, bloques: &[Bloque], hoja: crate::word::Hoja, en: bool) -> Result<Vec<u8>, String> {
    let p = |estilo: &str, t: &str| format!("<text:p text:style-name=\"{estilo}\">{}</text:p>", letras(t));
    let (mut cuerpo, mut tablas, mut n) = (String::new(), String::new(), 0);
    let mut puntos = false;
    for b in bloques {
        let punto = matches!(b, Punto(_));
        if puntos != punto {
            cuerpo.push_str(if punto { "<text:list text:style-name=\"Puntos\">" } else { "</text:list>" });
            puntos = punto;
        }
        cuerpo.push_str(&match b {
            Titulo(k, t) => format!("<text:h text:style-name=\"Titulo{0}\" text:outline-level=\"{0}\">{1}</text:h>", (*k).clamp(1, 3), letras(t)),
            Parrafo(t) => p("Cuerpo", t),
            Punto(t) => format!("<text:list-item>{}</text:list-item>", p("Punto", t)),
            Cita(t) => p("Cita", t),
            Referencia(t) => p("Referencia", t),
            Codigo(t) => p("Codigo", &crate::word::exacto(t)),
            Salto => "<text:p text:style-name=\"Salto\"/>".into(),
            Tabla(f) if !f.is_empty() => {
                n += 1;
                let (t, anchos) = tabla(f, n);
                tablas.push_str(&anchos);
                t
            }
            Tabla(_) => String::new(),
        });
    }
    if puntos {
        cuerpo.push_str("</text:list>");
    }
    let contenido = format!("{XML}<office:document-content {NS} office:version=\"1.3\"><office:automatic-styles>{LETRAS}{tablas}<style:style style:name=\"Salto\" style:family=\"paragraph\"><style:paragraph-properties fo:break-before=\"page\"/></style:style><style:style style:name=\"Celda\" style:family=\"table-cell\"><style:table-cell-properties fo:padding=\"0.1cm\" fo:border-top=\"0.5pt solid #444444\" fo:border-bottom=\"0.5pt solid #444444\"/></style:style><text:list-style style:name=\"Puntos\"><text:list-level-style-bullet text:level=\"1\" text:bullet-char=\"•\"><style:list-level-properties text:list-level-position-and-space-mode=\"label-alignment\"><style:list-level-label-alignment text:label-followed-by=\"listtab\" fo:text-indent=\"-0.5cm\" fo:margin-left=\"0.75cm\"/></style:list-level-properties></text:list-level-style-bullet></text:list-style></office:automatic-styles><office:body><office:text>{cuerpo}</office:text></office:body></office:document-content>");
    let estilo = |nombre: &str, ver: &str, parrafo: &str, texto: &str| format!("<style:style style:name=\"{nombre}\" style:display-name=\"{ver}\" style:family=\"paragraph\" style:parent-style-name=\"Standard\"><style:paragraph-properties {parrafo}/><style:text-properties {texto}/></style:style>");
    let nivel = |k: u8, parrafo: &str, texto: &str| format!("<style:style style:name=\"Titulo{k}\" style:display-name=\"Heading {k}\" style:family=\"paragraph\" style:parent-style-name=\"Standard\" style:next-style-name=\"Cuerpo\" style:default-outline-level=\"{k}\"><style:paragraph-properties fo:margin-top=\"0.42cm\" fo:keep-with-next=\"always\" {parrafo}/><style:text-properties fo:font-weight=\"bold\" {texto}/></style:style>");
    let (idioma, pais) = if en { ("en", "US") } else { ("es", "ES") };
    let (ancho, alto) = hoja.cm();
    let margen = if hoja.apaisado { "1.9cm" } else { "2.54cm" };
    let estilos = format!(
        "{XML}<office:document-styles {NS} office:version=\"1.3\"><office:font-face-decls><style:font-face style:name=\"Times New Roman\" svg:font-family=\"'Times New Roman'\" style:font-family-generic=\"roman\"/></office:font-face-decls><office:styles><style:default-style style:family=\"paragraph\"><style:text-properties style:font-name=\"Times New Roman\" fo:font-size=\"12pt\" fo:language=\"{idioma}\" fo:country=\"{pais}\"/></style:default-style><style:style style:name=\"Standard\" style:family=\"paragraph\"><style:text-properties style:font-name=\"Times New Roman\" fo:font-size=\"12pt\"/></style:style>{}{}{}{}{}{}{}{}{}{}{}</office:styles><office:automatic-styles><style:page-layout style:name=\"Hoja\"><style:page-layout-properties fo:page-width=\"{ancho}\" fo:page-height=\"{alto}\" style:print-orientation=\"{}\" fo:margin=\"{margen}\" fo:margin-top=\"1.27cm\"/><style:header-style><style:header-footer-properties fo:min-height=\"1cm\" fo:margin-bottom=\"0.27cm\"/></style:header-style></style:page-layout></office:automatic-styles><office:master-styles><style:master-page style:name=\"Standard\" style:page-layout-name=\"Hoja\"><style:header><text:p text:style-name=\"Pagina\"><text:page-number text:select-page=\"current\">1</text:page-number></text:p></style:header></style:master-page></office:master-styles></office:document-styles>",
        nivel(1, "fo:text-align=\"center\" fo:margin-bottom=\"0.42cm\"", "fo:font-size=\"14pt\""),
        nivel(2, "fo:margin-bottom=\"0.1cm\"", ""),
        nivel(3, "fo:margin-bottom=\"0.1cm\"", "fo:font-style=\"italic\""),
        estilo("Cuerpo", "Cuerpo", "fo:margin-bottom=\"0.21cm\" fo:line-height=\"150%\"", ""),
        estilo("Punto", "Punto", "fo:margin-bottom=\"0.1cm\" fo:line-height=\"125%\"", ""),
        estilo("Cita", "Cita", "fo:margin-left=\"1.27cm\" fo:margin-right=\"0.63cm\" fo:margin-bottom=\"0.21cm\" fo:line-height=\"125%\"", "fo:font-size=\"11pt\""),
        estilo("Referencia", "Referencia", "fo:margin-left=\"1.27cm\" fo:text-indent=\"-1.27cm\" fo:line-height=\"200%\"", ""),
        estilo("Codigo", "Código", "fo:margin-left=\"0.75cm\" fo:margin-bottom=\"0.21cm\"", "fo:font-family=\"'Courier New'\" fo:font-size=\"10pt\""),
        estilo("EnTabla", "En tabla", "", "fo:font-size=\"9pt\""),
        estilo("Pagina", "Número de página", "fo:text-align=\"end\"", ""),
        estilo("Cabecera", "Cabecera de tabla", "", "fo:font-size=\"9pt\" fo:font-weight=\"bold\""),
        if hoja.apaisado { "landscape" } else { "portrait" }
    );
    let meta = format!("{XML}<office:document-meta {NS} office:version=\"1.3\"><office:meta><dc:title>{}</dc:title><dc:language>{idioma}-{pais}</dc:language><meta:generator>RAGIS</meta:generator></office:meta></office:document-meta>", xml(titulo));
    let tipo = "application/vnd.oasis.opendocument.text";
    let manifiesto = format!("{XML}<manifest:manifest xmlns:manifest=\"urn:oasis:names:tc:opendocument:xmlns:manifest:1.0\" manifest:version=\"1.3\"><manifest:file-entry manifest:full-path=\"/\" manifest:version=\"1.3\" manifest:media-type=\"{tipo}\"/>{}</manifest:manifest>", ["content.xml", "styles.xml", "meta.xml"].map(|f| format!("<manifest:file-entry manifest:full-path=\"{f}\" manifest:media-type=\"text/xml\"/>")).concat());
    // el tipo va primero y sin comprimir: así lo reconocen los programas
    comprimir(&[("mimetype".into(), tipo.into()), ("META-INF/manifest.xml".into(), manifiesto), ("content.xml".into(), contenido), ("styles.xml".into(), estilos), ("meta.xml".into(), meta)])
}

/// La tabla y los estilos con el ancho de sus columnas.
fn tabla(f: &[Vec<String>], n: usize) -> (String, String) {
    let peso = crate::word::pesos(f);
    let anchos: String = peso.iter().enumerate().map(|(i, p)| format!("<style:style style:name=\"T{n}C{i}\" style:family=\"table-column\"><style:table-column-properties style:rel-column-width=\"{}*\"/></style:style>", (p * 1000.0) as u32)).collect();
    let fila = |v: &Vec<String>, estilo: &str| {
        let celdas: String = (0..peso.len()).map(|c| format!("<table:table-cell table:style-name=\"Celda\" office:value-type=\"string\"><text:p text:style-name=\"{estilo}\">{}</text:p></table:table-cell>", letras(v.get(c).map_or("", String::as_str)))).collect();
        format!("<table:table-row>{celdas}</table:table-row>")
    };
    let columnas: String = (0..peso.len()).map(|i| format!("<table:table-column table:style-name=\"T{n}C{i}\"/>")).collect();
    let t = format!(
        "<table:table table:name=\"Tabla{n}\">{columnas}<table:table-header-rows>{}</table:table-header-rows>{}</table:table><text:p text:style-name=\"Cuerpo\"/>",
        fila(&f[0], "Cabecera"),
        f[1..].iter().map(|x| fila(x, "EnTabla")).collect::<String>()
    );
    (t, anchos)
}

#[cfg(test)]
mod pruebas {
    use super::*;

    #[test]
    fn odt_de_todos_los_bloques() {
        let v = [
            Titulo(1, "Mi tesis & yo".into()),
            Parrafo("Un *texto* con **peso**\ny otra línea <b>".into()),
            Punto("uno".into()),
            Punto("dos".into()),
            Tabla(vec![vec!["A".into(), "B".into()], vec!["1|2".into()]]),
            Cita("«Una cita»".into()),
            Salto,
            Referencia("Soto, A. (2020). *Libro*.".into()),
            Punto("último".into()),
        ];
        let b = odt("Mi tesis & yo", &v, crate::word::Hoja { apaisado: true, carta: false }, false).unwrap();
        // el tipo, primero y tal cual: byte 38 del ZIP
        assert_eq!(&b[30..77], b"mimetypeapplication/vnd.oasis.opendocument.text");
        let t = crate::extraer::a_texto("x.odt", &b).unwrap();
        assert!(t.contains("# Mi tesis & yo") && t.contains("Un texto con peso") && t.contains("- dos") && t.contains("| 1\\|2 |") && t.contains("Soto, A. (2020). Libro."), "{t}");
        let estilos = crate::convertir::de_zip(&mut crate::convertir::abrir_zip(&b).unwrap(), "styles.xml").unwrap();
        assert!(estilos.contains("fo:language=\"es\" fo:country=\"ES\"") && estilos.contains("<text:page-number"));
        if let Ok(d) = std::env::var("RAGIS_VER") {
            std::fs::write(d, b).unwrap();
        }
    }
}
