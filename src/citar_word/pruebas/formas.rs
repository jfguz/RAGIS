//! Zotero, notas al pie, nombres en la frase, citas cambiadas a mano y documentos raros.
use super::*;

pub(super) fn docx(cuerpo: &str) -> Vec<u8> {
    docx_con(cuerpo, &[])
}

pub(super) fn docx_con(cuerpo: &str, mas: &[(&str, &str)]) -> Vec<u8> {
    let mut v = vec![
        ("[Content_Types].xml".to_string(), "<Types xmlns=\"http://schemas.openxmlformats.org/package/2006/content-types\"/>".replace("/>", "></Types>")),
        ("_rels/.rels".into(), "<Relationships xmlns=\"http://schemas.openxmlformats.org/package/2006/relationships\"></Relationships>".into()),
        ("word/_rels/document.xml.rels".into(), "<Relationships xmlns=\"http://schemas.openxmlformats.org/package/2006/relationships\"/>".into()),
        ("word/document.xml".into(), format!("<w:document {RAIZ}><w:body>{cuerpo}<w:sectPr/></w:body></w:document>")),
    ];
    v.extend(mas.iter().map(|(a, b)| (a.to_string(), b.to_string())));
    comprimir(&v).unwrap()
}

pub(super) fn p(t: &str) -> String {
    format!("<w:p><w:r><w:t xml:space=\"preserve\">{t}</w:t></w:r></w:p>")
}

pub(super) fn texto(b: &[u8]) -> String {
    crate::extraer::a_texto("x.docx", b).unwrap().replace('\u{a0}', " ")
}

fn primero(b: &[u8]) -> String {
    texto(b).lines().next().unwrap_or("").to_string()
}

/// Un campo como los escribe Zotero en Word, con el código partido en dos.
pub(super) fn de_zotero(items: &str, visible: &str) -> String {
    let codigo = format!("{{\"citationID\":\"a1B2c3D4\",\"properties\":{{\"formattedCitation\":\"{visible}\",\"plainCitation\":\"{visible}\",\"noteIndex\":0}},\"citationItems\":[{items}],\"schema\":\"https://github.com/citation-style-language/schema/raw/master/csl-citation.json\"}}");
    let (a, z) = codigo.split_at(codigo.len() / 2);
    let e = crate::word::xml;
    format!("<w:r><w:fldChar w:fldCharType=\"begin\"/></w:r><w:r w:rsidR=\"00AA\"><w:instrText xml:space=\"preserve\"> ADDIN ZOTERO_ITEM CSL_CITATION {}</w:instrText></w:r><w:r><w:instrText xml:space=\"preserve\">{} </w:instrText></w:r><w:r><w:fldChar w:fldCharType=\"separate\"/></w:r><w:r><w:rPr><w:noProof/></w:rPr><w:t>{}</w:t></w:r><w:r><w:fldChar w:fldCharType=\"end\"/></w:r>", e(a), e(z), e(visible))
}

pub(super) const ITEM: &str = r#"{"id":7,"uris":["http://zotero.org/users/1/items/ABCD1234"],"itemData":{"id":7,"type":"article-journal","title":"Obra de fuera","container-title":"Otra Revista","volume":"9","page":"1-3","author":[{"family":"Lejana","given":"Lía"}],"issued":{"date-parts":[["1999",3]]}},"locator":"4","label":"page","raro":{"x":1}}"#;

const PREFS: &str = r#"<Properties xmlns="http://schemas.openxmlformats.org/officeDocument/2006/custom-properties" xmlns:vt="http://schemas.openxmlformats.org/officeDocument/2006/docPropsVTypes"><property fmtid="{D5CDD505-2E9C-101B-9397-08002B2CF9AE}" pid="2" name="Mia"><vt:lpwstr>hola</vt:lpwstr></property><property fmtid="{D5CDD505-2E9C-101B-9397-08002B2CF9AE}" pid="3" name="ZOTERO_PREF_1"><vt:lpwstr>&lt;data data-version="3" zotero-version="7.0.9"&gt;&lt;session id="SeSioN01"/&gt;&lt;style id="http://www.zotero.org/styles/chicago-notes-bibliography" locale="es-ES" hasBibliography="1" bibliographyStyleHasBeenSet="1"/&gt;&lt;prefs&gt;&lt;pref name="fieldType" value="Field"/&gt;&lt;pref name="noteType" val</vt:lpwstr></property><property fmtid="{D5CDD505-2E9C-101B-9397-08002B2CF9AE}" pid="4" name="ZOTERO_PREF_2"><vt:lpwstr>ue="1"/&gt;&lt;pref name="automaticJournalAbbreviations" value="true"/&gt;&lt;/prefs&gt;&lt;/data&gt;</vt:lpwstr></property></Properties>"#;

#[test]
fn un_documento_de_zotero() {
    let b = docx(&format!("<w:p><w:r><w:t xml:space=\"preserve\">Lo dijo </w:t></w:r>{}<w:r><w:t>.</w:t></w:r></w:p>", de_zotero(ITEM, "(Lejana, 1999, p. 4)")));
    let v = leer(&b, &refs()).unwrap();
    assert_eq!((v["citas"][0]["estado"].as_str(), v["citas"][0]["antes"].as_str(), v["obras"][0]["en_biblioteca"].as_bool()), (Some("viva"), Some("(Lejana, 1999, p. 4)"), Some(false)), "{v}");
    let c = pasar(&b, "ieee");
    assert!(texto(&c.archivo).starts_with("Lo dijo [1, p. 4].") && texto(&c.archivo).contains("[1] L. Lejana, «Obra de fuera»"), "{}", texto(&c.archivo));
    // el código sigue siendo suyo, con todo lo que traía, y dice lo que se lee: Zotero no preguntará si se cambió
    let m = mirar(&parte(&c.archivo, CUERPO));
    let (delante, v) = codigo::leer(&m.campos[0].codigo).unwrap();
    assert_eq!((delante.as_str(), v["citationID"].as_str(), v["properties"]["plainCitation"].as_str()), (" ADDIN ZOTERO_ITEM CSL_CITATION ", Some("a1B2c3D4"), Some("[1, p. 4]")));
    let antes: Value = serde_json::from_str(ITEM).unwrap();
    assert_eq!(v["citationItems"][0], antes);
    let a = paquete::actual(Some(&parte(&c.archivo, paquete::RUTA)));
    assert_eq!((a.estilo.as_str(), a.zotero.as_str(), a.idioma.as_str(), a.en_notas), ("ieee", "http://www.zotero.org/styles/ieee", "es", false));
    // sin Zotero en marcha, las obras de otro equipo se siguen citando
    assert!(primero(&pasar(&c.archivo, "apa").archivo).starts_with("Lo dijo (Lejana, 1999, p. 4)."));
}

#[test]
fn las_notas_de_zotero_pasan_al_texto_y_vuelven() {
    let nota = format!("<w:footnotes {RAIZ}><w:footnote w:id=\"1\"><w:p><w:r><w:rPr><w:rStyle w:val=\"FR\"/></w:rPr><w:footnoteRef/></w:r><w:r><w:t xml:space=\"preserve\"> </w:t></w:r>{}</w:p></w:footnote><w:footnote w:id=\"2\"><w:p><w:r><w:footnoteRef/></w:r><w:r><w:t>Una nota mía.</w:t></w:r></w:p></w:footnote></w:footnotes>", de_zotero(ITEM, "Lía Lejana, «Obra de fuera», 4."));
    let llamada = |n: u8| format!("<w:r><w:rPr><w:b/><w:rStyle w:val=\"FR\"/></w:rPr><w:footnoteReference w:id=\"{n}\"/></w:r>");
    let cuerpo = format!("<w:p><w:r><w:t>Lo dijo.</w:t></w:r>{}<w:r><w:t xml:space=\"preserve\"> Más</w:t></w:r>{}</w:p>", llamada(1), llamada(2));
    let estilos_xml = "<w:styles><w:style w:type=\"character\" w:styleId=\"FR\"><w:name w:val=\"footnote reference\"/></w:style></w:styles>";
    let b = docx_con(&cuerpo, &[(PIES, &nota), (paquete::RUTA, PREFS), ("word/styles.xml", estilos_xml)]);
    let c = pasar(&b, "apa");
    let t = texto(&c.archivo);
    assert!(t.starts_with("Lo dijo. (Lejana, 1999, p. 4) Más[^1]") && t.contains("Una nota mía."), "{t}");
    let x = parte(&c.archivo, CUERPO);
    assert!(x.contains("<w:r><w:rPr><w:b/></w:rPr><w:fldChar w:fldCharType=\"begin\"/>") && !parte(&c.archivo, PIES).contains("w:id=\"1\""), "{x}");
    // lo que no es del estilo sigue en las propiedades
    let props = parte(&c.archivo, paquete::RUTA);
    assert!(props.contains("name=\"Mia\"><vt:lpwstr>hola<") && props.contains("SeSioN01") && props.contains("automaticJournalAbbreviations"), "{props}");
    let a = paquete::actual(Some(&props));
    assert_eq!((a.zotero.as_str(), a.en_notas, a.de_ragis), ("http://www.zotero.org/styles/apa", false, true));
    // y otra vez a notas: la de la cita vuelve a ser la primera
    let d = pasar(&c.archivo, "chicago-notas");
    let t = texto(&d.archivo);
    assert!(t.starts_with("Lo dijo.[^1] Más[^2]") && t.contains("[^1]: Lía Lejana, «Obra de fuera»"), "{t}");
    assert!(parte(&d.archivo, CUERPO).contains("<w:rPr><w:rStyle w:val=\"FR\"/><w:b/></w:rPr><w:footnoteReference"));
    assert_eq!(texto(&pasar(&d.archivo, "apa").archivo), texto(&c.archivo));
}

#[test]
fn un_documento_sin_notas_estrena_las_suyas() {
    let c = pasar(&docx(&p("Uno [@obra1]. Y @obra2, sí.")), "chicago-notas");
    let (cuerpo, pies) = (parte(&c.archivo, CUERPO), parte(&c.archivo, PIES));
    assert!(cuerpo.contains("<w:vertAlign w:val=\"superscript\"/></w:rPr><w:footnoteReference w:id=\"1\"/>") && pies.contains("w:type=\"separator\" w:id=\"-1\"") && pies.contains("xmlns:w="), "{pies}");
    assert!(parte(&c.archivo, "[Content_Types].xml").contains("PartName=\"/word/footnotes.xml\"") && parte(&c.archivo, "word/_rels/document.xml.rels").contains("Target=\"footnotes.xml\""));
    bien_formado(&parte(&c.archivo, "word/_rels/document.xml.rels"), "rels");
    let t = texto(&c.archivo);
    assert!(t.starts_with("Uno[^1]. Y Ficticia et al.[^2], sí."), "{t}");
    let v = pasar(&c.archivo, "apa-y");
    assert!(primero(&v.archivo) == "Uno (Ejemplo y Muestra, 2001). Y Ficticia et al. (2002), sí.", "{}", primero(&v.archivo));
    let directo = pasar(&docx(&p("Uno [@obra1]. Y @obra2, sí.")), "apa-y");
    assert_eq!(parte(&v.archivo, CUERPO), parte(&directo.archivo, CUERPO));
}

/// El espacio de delante puede estar solo en su tramo, y es la palabra de antes la que cuenta.
#[test]
fn un_espacio_solo_en_su_tramo() {
    let r = |t: &str| format!("<w:r><w:t xml:space=\"preserve\">{t}</w:t></w:r>");
    let c = pasar(&docx(&format!("<w:p>{}{}{}</w:p><w:p>{}<w:r><w:tab/></w:r>{}{}</w:p>", r("Uno"), r(" "), r("[@obra1]."), r("Dos"), r(" "), r("[@obra2]"))), "apa-y");
    for id in ["nature", "chicago-notas"] {
        let v = pasar(&c.archivo, id);
        let t = texto(&v.archivo);
        assert!(t.starts_with(if id == "nature" { "Uno1." } else { "Uno[^1]." }), "{t}");
        assert_eq!(parte(&pasar(&v.archivo, "apa-y").archivo, CUERPO), parte(&c.archivo, CUERPO), "{id}");
    }
}

#[test]
fn lo_que_cambio_la_persona_se_respeta() {
    let c = pasar(&docx(&p("Según @obra2, sí. Otra [@obra1].")), "apa-y");
    // cambió el nombre y, en la otra, lo que dice el paréntesis
    let xml = parte(&c.archivo, CUERPO).replace(">Ficticia et\u{a0}al. </w:t>", ">Ficticia y su equipo </w:t>").replace(">(Ejemplo y Muestra, 2001)</w:t>", ">(vuelvo a Ejemplo, 2001)</w:t>");
    let b = crate::citar::rehacer(&c.archivo, &HashMap::from([(CUERPO, xml)])).unwrap();
    let v = leer(&b, &refs()).unwrap();
    assert!(parte(&b, CUERPO).contains("y su equipo"), "{}", parte(&c.archivo, CUERPO));
    assert_eq!((v["citas"][0]["estado"].as_str(), v["citas"][1]["estado"].as_str()), (Some("viva"), Some("a_mano")), "{v}");
    let d = pasar(&b, "chicago");
    assert_eq!(primero(&d.archivo), "Según Ficticia y su equipo (2002), sí. Otra (vuelvo a Ejemplo, 2001).");
    assert_eq!(d.informe["lista"].as_array().unwrap().len(), 2);
    // si lo pide, se vuelve a escribir
    let d = rehacer(&b, &refs(), &estilo("chicago"), "es", &Opciones { a_mano: true, ..Default::default() }).unwrap();
    assert_eq!(primero(&d.archivo), "Según Ficticia y su equipo (2002), sí. Otra (Ejemplo y Muestra 2001).");
}

#[test]
fn las_escritas_a_mano_solo_si_no_hay_duda() {
    let mut r = refs();
    r.push(Referencia { titulo: "Otra más".into(), clave: "otra".into(), ..r[0].clone() });
    let t = "Uno (Ejemplo &amp; Muestra, 2001, p. 5; ver Íñiguez, 2003). Según Ficticia, Otra y Más (2002), no. Pero Ficticia et al. (2002) sí. Dudosa (Prueba, 2000). Ajena (Nadie, 2001) y (en 2001).";
    let c = rehacer(&docx(&p(t)), &r, &estilo("apa-y"), "es", &Opciones { escritas: true, lista: true, ..Default::default() }).unwrap();
    assert_eq!(primero(&c.archivo), "Uno (Ejemplo y Muestra, 2001, p. 5; ver Íñiguez, 2003). Según Ficticia, Otra y Más (2002), no. Pero Ficticia et al. (2002) sí. Dudosa (Prueba, 2000). Ajena (Nadie, 2001) y (en 2001).");
    assert_eq!((cuantas(&c.archivo), c.informe["avisos"].as_array().unwrap().len()), (2, 1), "{}", c.informe);
    assert!(c.informe["avisos"][0].as_str().unwrap().contains("(Prueba, 2000)"));
}

/// Con comentarios, marcadores o el principio y el final del campo pegados a otras cosas, no se pierde nada.
#[test]
fn rarezas_alrededor_de_una_cita() {
    let campo = de_zotero(ITEM, "(Lejana, 1999, p. 4)");
    let con = campo.replace("<w:r><w:rPr><w:noProof/>", "<w:commentRangeStart w:id=\"5\"/><w:bookmarkStart w:id=\"6\" w:name=\"mio\"/><w:r><w:rPr><w:noProof/>").replace("</w:t></w:r><w:r><w:fldChar w:fldCharType=\"end\"/></w:r>", "</w:t></w:r><w:bookmarkEnd w:id=\"6\"/><w:commentRangeEnd w:id=\"5\"/><w:r><w:commentReference w:id=\"5\"/></w:r><w:r><w:fldChar w:fldCharType=\"end\"/><w:t> pegado</w:t></w:r>");
    let con = con.replacen("<w:r><w:fldChar", "<w:r><w:rPr><w:i/></w:rPr><w:t>pegado </w:t><w:fldChar", 1);
    let c = pasar(&docx(&format!("<w:p>{con}</w:p>")), "ieee");
    let x = parte(&c.archivo, CUERPO);
    bien_formado(&x, "rarezas");
    for (a, n) in [("w:commentRangeStart", 1), ("w:commentRangeEnd", 1), ("w:commentReference", 1), ("w:name=\"mio\"", 1), ("w:bookmarkEnd", 1)] {
        assert_eq!(x.matches(a).count(), n, "{a}: {x}");
    }
    assert!(primero(&c.archivo).replace("[^5]", "").starts_with("pegado [1, p. 4]"), "{}", primero(&c.archivo));
    assert!(primero(&c.archivo).contains("pegado"), "{x}");
    // con cambios sin aceptar dentro no se toca, y se dice
    let con = campo.replace("<w:r><w:rPr><w:noProof/>", "<w:del w:id=\"3\"><w:r><w:delText>x</w:delText></w:r></w:del><w:r><w:rPr><w:noProof/>");
    let b = docx(&format!("<w:p>{con}</w:p>{}", p("Y [@obra1].")));
    let c = pasar(&b, "ieee");
    assert!(parte(&c.archivo, CUERPO).contains(&con) && c.informe["citas"][0]["motivo"] == "Tiene cambios sin aceptar.", "{}", c.informe);
    assert!(texto(&c.archivo).contains("Y [2]."), "sigue contando: {}", texto(&c.archivo));
}

/// Una lista de Zotero de varios párrafos, con el corte de sección en el último.
#[test]
fn la_lista_de_zotero_se_rehace_en_su_sitio() {
    let lista = "<w:p><w:pPr><w:pStyle w:val=\"Bib\"/></w:pPr><w:r><w:fldChar w:fldCharType=\"begin\"/></w:r><w:r><w:instrText xml:space=\"preserve\"> ADDIN ZOTERO_BIBL {\"uncited\":[[\"http://zotero.org/x\"]],\"omitted\":[],\"custom\":[]} CSL_BIBLIOGRAPHY </w:instrText></w:r><w:r><w:fldChar w:fldCharType=\"separate\"/></w:r><w:r><w:t>Vieja uno.</w:t></w:r></w:p><w:p><w:pPr><w:pStyle w:val=\"Bib\"/></w:pPr><w:r><w:t>Vieja dos.</w:t></w:r></w:p><w:p><w:pPr><w:pStyle w:val=\"Bib\"/><w:sectPr><w:pgSz w:w=\"7\"/></w:sectPr></w:pPr><w:r><w:t>Vieja tres.</w:t></w:r><w:r><w:fldChar w:fldCharType=\"end\"/></w:r></w:p>";
    for cuantas in [1, 4] {
        let citas: String = (0..cuantas).map(|i| p(&format!("Una [@obra{i}]."))).collect();
        let b = docx(&format!("{citas}{lista}{}", p("Detrás.")));
        let c = pasar(&b, "apa");
        let x = parte(&c.archivo, CUERPO);
        bien_formado(&x, "lista");
        assert!(!texto(&c.archivo).contains("Vieja") && texto(&c.archivo).trim_end().ends_with("Detrás."), "{}", texto(&c.archivo));
        assert_eq!((x.matches("<w:pgSz w:w=\"7\"/>").count(), x.matches("<w:pStyle w:val=\"Bib\"/>").count()), (1, cuantas), "{x}");
        // el corte, en el último párrafo de la lista
        let ultimo = x.rfind("<w:pStyle w:val=\"Bib\"/>").unwrap();
        assert!(x[ultimo..].starts_with("<w:pStyle w:val=\"Bib\"/><w:sectPr>"), "{}", &x[ultimo..ultimo + 200]);
        assert!(c.informe["avisos"].to_string().contains("sin citar"));
        assert_eq!(parte(&pasar(&c.archivo, "apa").archivo, CUERPO), x);
    }
}

#[test]
fn sin_citas_o_sin_ser_un_word() {
    let e = |b: &[u8]| rehacer(b, &refs(), &estilo("apa"), "es", &Opciones::default()).err().unwrap();
    assert!(e(&docx(&p("Nada."))).contains("No encontré ninguna cita"));
    assert!(e(&docx(&p("Una [@nadie1999]."))).contains("@nadie1999"));
    assert!(e(b"no es un zip").contains(".docx"));
}
