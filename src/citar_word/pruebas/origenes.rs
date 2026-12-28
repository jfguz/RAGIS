//! Documentos de once orígenes: salen intactos salvo las citas. Se compara el XML con el de partida, cambiando a mano en
//! los dos cada cita por la misma señal.
use super::formas::{de_zotero, docx, docx_con, p, texto, ITEM};
use super::*;
use regex::Regex;

/// Lo que quedaría si en vez de la cita se hubiera escrito una señal en el mismo texto.
fn sin_campos(xml: &str) -> String {
    let m = mirar(xml);
    let mut quitar: Vec<(usize, usize, &str)> = m.campos.iter().map(|c| (c.desde, c.hasta, if es_lista(&c.codigo) { "¶LISTA¶" } else { "¶" })).collect();
    quitar.extend(m.marcadores.iter().map(|k| (k.desde, k.hasta, "")));
    quitar.sort();
    let (mut s, mut i) = (String::new(), 0);
    for (a, z, x) in quitar {
        s.push_str(&xml[i..a]);
        s.push_str(x);
        i = z;
    }
    s.push_str(&xml[i..]);
    // al meter un campo se cierra el tramo de texto y se abre otro igual
    let r = Regex::new(r#"</w:t></w:r>¶<w:r>(?:<w:rPr>.*?</w:rPr>)?<w:t>"#).unwrap();
    let mut s = s.replace("<w:t xml:space=\"preserve\">", "<w:t>");
    while r.is_match(&s) {
        s = r.replace(&s, "¶").into_owned();
    }
    s
}

/// El de partida con la misma señal en lugar de cada cita escrita con clave.
fn con_senal(xml: &str) -> String {
    let r = Regex::new(r"\[[^\[\]<>]*@obra[^\]<>]*\]|@obra\d+(?: \[p\. \d+\])?").unwrap();
    r.replace_all(&sin_campos(xml), "¶").into_owned()
}

/// La lista nueva va al final o en su marca; con su título, si no lo tenía.
fn sin_lista(xml: &str, con_titulo: bool) -> String {
    let Some(i) = xml.find("¶LISTA¶") else { return xml.into() };
    let mut ini = xml[..i].rfind("<w:p>").unwrap();
    let antes = xml[..ini].rfind("<w:p>").unwrap_or(0);
    if con_titulo {
        assert!(xml[antes..ini].contains("<w:t>Referencias</w:t>"));
        ini = antes;
    }
    let fin = i + xml[i..].find("</w:p>").unwrap() + 6;
    format!("{}{}", &xml[..ini], &xml[fin..])
}

fn origenes() -> Vec<(&'static str, Vec<u8>)> {
    use crate::word::Bloque::*;
    let hoja = crate::word::Hoja { apaisado: false, carta: false };
    let de_ragis = crate::word::docx("Informe", &[Titulo(1, "Uno".into()), Parrafo("Con *cursiva* [@obra1, p. 3] y https://example.org/a.".into()), Punto("Punto @obra2".into()), Tabla(vec![vec!["A".into(), "B [@obra3]".into()], vec!["1".into(), "2".into()]]), Cita("Una cita larga [@obra4]".into())], hoja, false).unwrap();
    let e = crate::word::xml;
    let mendeley = r#"{"citationItems":[{"id":"ITEM-1","itemData":{"type":"book","title":"Libro lejano","publisher":"Editorial","author":[{"family":"Remota","given":"R."}],"issued":{"date-parts":[["1980"]]}},"uris":["http://www.mendeley.com/documents/?uuid=1"]}],"mendeley":{"formattedCitation":"(Remota, 1980)","plainTextFormattedCitation":"(Remota, 1980)","previouslyFormattedCitation":"(Remota, 1980)"},"properties":{"noteIndex":0},"schema":"x"}"#;
    let con_mendeley = format!("<w:p><w:r><w:t xml:space=\"preserve\">De Mendeley </w:t></w:r><w:r><w:fldChar w:fldCharType=\"begin\" w:fldLock=\"1\"/></w:r><w:r><w:instrText>ADDIN CSL_CITATION {}</w:instrText></w:r><w:r><w:fldChar w:fldCharType=\"separate\"/></w:r><w:r><w:t>(Remota, 1980)</w:t></w:r><w:r><w:fldChar w:fldCharType=\"end\"/></w:r><w:r><w:t>.</w:t></w:r></w:p>", e(mendeley));
    let cambios = "<w:p><w:pPr><w:rPr><w:ins w:id=\"1\" w:author=\"A\"/></w:rPr></w:pPr><w:moveFrom w:id=\"2\" w:author=\"A\"><w:r><w:t>se fue [@obra9]</w:t></w:r></w:moveFrom><w:moveTo w:id=\"3\" w:author=\"A\"><w:r><w:t xml:space=\"preserve\">movido [@obra9] </w:t></w:r></w:moveTo><w:del w:id=\"4\" w:author=\"A\"><w:r><w:rPr><w:rPrChange w:id=\"5\" w:author=\"A\"><w:rPr><w:b/></w:rPr></w:rPrChange></w:rPr><w:delText>quitado</w:delText></w:r></w:del><w:commentRangeStart w:id=\"0\"/><w:r><w:rPr><w:i/><w:rPrChange w:id=\"6\" w:author=\"A\"><w:rPr><w:u/></w:rPr></w:rPrChange></w:rPr><w:t>comentado [@obra1]</w:t></w:r><w:commentRangeEnd w:id=\"0\"/><w:r><w:commentReference w:id=\"0\"/></w:r></w:p>".to_string();
    let cosas = format!("<w:sdt><w:sdtPr><w:alias w:val=\"Resumen\"/></w:sdtPr><w:sdtContent>{}</w:sdtContent></w:sdt><w:p><m:oMath xmlns:m=\"http://schemas.openxmlformats.org/officeDocument/2006/math\"><m:r><m:t>x=1</m:t></m:r></m:oMath><w:smartTag w:element=\"x\"><w:r><w:t>listo [@obra5]</w:t></w:r></w:smartTag><w:r><w:br/><w:sym w:font=\"Wingdings\" w:char=\"F0E0\"/><w:t>tras salto @obra6 [p. 2]</w:t><w:cr/></w:r></w:p><w:p/>", p("En un control [@obra4]"));
    let con_cuadro = format!("<w:p>{}</w:p>{}", cuadro("Dentro [@obra7]"), p("Fuera [@obra8]"));
    let crudo = "<w:p w:rsidR='00B1' w:rsidRDefault='00B1'>\r\n  <w:r w:rsidRPr='00C2'><w:rPr><w:lang w:val='es-AR'/></w:rPr>\r\n    <w:lastRenderedPageBreak/><w:t>Comillas simples [@obra2]</w:t>\r\n  </w:r>\r\n  <!-- un comentario <w:p> -->\r\n  <w:hyperlink w:anchor='x'><w:r><w:t>enlace [@obra3]</w:t></w:r></w:hyperlink></w:p>";
    let notas = format!("<w:endnotes {RAIZ}><w:endnote w:id=\"4\"><w:p><w:r><w:endnoteRef/></w:r><w:r><w:t>Nota final [@obra5, p. 1]; ya.</w:t></w:r></w:p></w:endnote></w:endnotes>");
    let con_notas = format!("{}<w:p><w:r><w:t>Con nota</w:t></w:r><w:r><w:endnoteReference w:id=\"4\"/></w:r></w:p>", p("Antes [@obra4]"));
    let lista = "<w:p><w:pPr><w:numPr><w:numId w:val=\"3\"/></w:numPr><w:tabs><w:tab w:val=\"left\" w:pos=\"9\"/></w:tabs><w:outlineLvl w:val=\"1\"/></w:pPr><w:r><w:t>Numerado [@obra1]</w:t></w:r></w:p><w:p><w:pPr><w:pStyle w:val=\"T1\"/></w:pPr><w:r><w:t>Bibliografía</w:t></w:r></w:p><w:p><w:r><w:t>[@bibliografia]</w:t></w:r></w:p>";
    let antiguo = crate::citar::citar("x.docx", &docx(&p("Ya puesta [@obra1].")), &refs(), &estilo("apa"), "es").unwrap().archivo;
    let antiguo = crate::citar::rehacer(&antiguo, &HashMap::from([(CUERPO, parte(&antiguo, CUERPO).replacen("Ya puesta", "Ya puesta y una nueva [@obra2]", 1))])).unwrap();
    vec![
        ("un informe de RAGIS", de_ragis),
        ("RAGIS con las citas como texto", antiguo),
        ("Apple, desde una página web", include_bytes!("../../../tests/datos/word/cocoa-html.docx").to_vec()),
        ("Apple, desde un RTF", include_bytes!("../../../tests/datos/word/cocoa-rtf.docx").to_vec()),
        ("Zotero", docx(&format!("<w:p><w:r><w:t xml:space=\"preserve\">Lo dijo </w:t></w:r>{}<w:r><w:t>. Y [@obra2].</w:t></w:r></w:p>", de_zotero(ITEM, "(Lejana, 1999, p. 4)")))),
        ("Mendeley", docx(&con_mendeley)),
        ("con control de cambios y comentarios", docx_con(&cambios, &[("word/comments.xml", "<w:comments><w:comment w:id=\"0\"/></w:comments>")])),
        ("con controles, fórmulas y etiquetas", docx(&cosas)),
        ("con cuadros de texto", docx(&con_cuadro)),
        ("escrito con comillas simples y saltos", docx(crudo)),
        ("con notas finales", docx_con(&con_notas, &[(FINALES, &notas)])),
        ("con listas numeradas y marca", docx(lista)),
    ]
}

#[test]
fn de_cada_origen_salen_intactos_salvo_las_citas() {
    for (nombre, b) in origenes() {
        let mut a = b.clone();
        for id in ["apa-y", "ieee", "apa-y"] {
            let c = pasar(&a, id);
            for r in [CUERPO, PIES, FINALES] {
                // lo que se movió a otro sitio no es una cita: se queda como estaba
                let (antes, ahora) = (parte(&b, r).replace("se fue [@obra", "se fue [@0bra"), parte(&c.archivo, r).replace("se fue [@obra", "se fue [@0bra"));
                bien_formado(&ahora, &format!("{nombre} {r}"));
                let (x, y) = (con_senal(&antes).replace("<w:p><w:r><w:t>¶</w:t></w:r></w:p>", "¶"), sin_lista(&sin_campos(&ahora), r == CUERPO && !antes.contains(">Referencias<") && !antes.contains(">Bibliografía<")));
                let x = x.replace("<w:p><w:r><w:t>[@bibliografia]</w:t></w:r></w:p>", "");
                assert!(x == y, "{nombre}, {id}, {r}: {}", diferencia(&x, &y));
            }
            assert!(!texto(&c.archivo).replace("se fue [@obra", "").contains("[@obra") && c.informe["citas"].as_array().unwrap().iter().all(|x| x["estado"] == "viva"), "{nombre}: {}\n{}", texto(&c.archivo), c.informe);
            // lo que no es texto se copia sin tocar
            let mut z = crate::convertir::abrir_zip(&b).unwrap();
            for n in (0..z.len()).map(|i| z.by_index_raw(i).unwrap().name().to_string()).collect::<Vec<_>>() {
                if ![CUERPO, PIES, FINALES, "[Content_Types].xml", "_rels/.rels", paquete::RUTA].contains(&n.as_str()) {
                    assert_eq!(parte(&b, &n), parte(&c.archivo, &n), "{nombre}: {n}");
                }
            }
            a = c.archivo;
        }
    }
}
