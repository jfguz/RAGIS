use super::*;
use crate::word::comprimir;
use std::path::Path;

fn refs() -> Vec<Referencia> {
    let r = |t: &str, a: &str, n: i64, k: &str| Referencia { titulo: t.into(), autores: a.into(), anio: Some(n), revista: "Revista Imaginaria".into(), volumen: "3".into(), paginas: "1-9".into(), tipo: "article".into(), clave: k.into(), ..Default::default() };
    vec![r("Sentido inventado", "Prueba, Ana; Otra, Eva; Más, Luz", 2006, "prueba2006"), r("Hábito & costumbre", "Ejemplo, Luis", 2010, "ejemplo2010"), r("Sin citar", "Nadie, N.", 2011, "nadie2011")]
}

fn con(nombre: &str, b: &[u8], estilo: &str) -> Citado {
    citar(nombre, b, &refs(), &estilos::abrir(Path::new("/no-hay"), estilo).unwrap(), "es").unwrap()
}

fn parte(b: &[u8], ruta: &str) -> String {
    crate::convertir::de_zip(&mut crate::convertir::abrir_zip(b).unwrap(), ruta).unwrap()
}

fn docx() -> Vec<u8> {
    // la clave viene partida en trozos con distinto formato, como la deja el corrector de Word
    let xml = r#"<w:document><w:body>
      <w:p w:rsidR="1"><w:pPr><w:pStyle w:val="Cuerpo"/><w:jc w:val="both"/><w:rPr><w:b/></w:rPr></w:pPr><w:r w:rsidR="2"><w:rPr><w:rFonts w:ascii="Arial"/></w:rPr><w:t>El sentido protege [@prue</w:t></w:r><w:proofErr w:type="spellStart"/><w:r><w:rPr><w:rFonts w:ascii="Arial"/><w:color w:val="FF0000"/></w:rPr><w:t>ba2006, p. 5; véase @ejemplo2010</w:t></w:r><w:r><w:t>] &amp; ayuda.</w:t></w:r></w:p>
      <w:p><w:r><w:t>Según @ejemplo2010 [p. 7]</w:t></w:r><w:r><w:footnoteReference w:id="2"/></w:r><w:r><w:t xml:space="preserve">, sí. Y [@fantasma1999] o ana@ejemplo.org.</w:t></w:r></w:p>
      <w:p><w:pPr><w:pStyle w:val="Ttulo1"/></w:pPr><w:r><w:t>Referencias</w:t></w:r></w:p>
      <w:p><w:pPr><w:pStyle w:val="Lista"/><w:sectPr><w:pgSz/></w:sectPr></w:pPr><w:r><w:t>[@bibliografia]</w:t></w:r></w:p>
      <w:p><w:r><w:t>Anexo</w:t></w:r></w:p><w:sectPr><w:pgSz w:w="1"/></w:sectPr></w:body></w:document>"#;
    let notas = r#"<w:footnotes><w:footnote w:id="2"><w:p><w:r><w:t>Lo dice [@prueba2006].</w:t></w:r></w:p></w:footnote></w:footnotes>"#;
    comprimir(&[("[Content_Types].xml".into(), "<Types/>".into()), ("word/document.xml".into(), xml.into()), ("word/footnotes.xml".into(), notas.into()), ("word/media/x.bin".into(), "imagen".into())]).unwrap()
}

#[test]
fn word_en_apa() {
    let c = con("tesis.docx", &docx(), "apa");
    let x = parte(&c.archivo, "word/document.xml");
    let t = crate::extraer::a_texto("x.docx", &c.archivo).unwrap();
    assert!(t.starts_with("El sentido protege (véase Ejemplo, 2010; Prueba et al., 2006, p. 5) & ayuda."), "{t}");
    assert!(t.contains("Según Ejemplo (2010, p. 7)") && t.contains("[@fantasma1999] o ana@ejemplo.org"), "{t}");
    assert!(t.contains("Lo dice (Prueba et al., 2006)."), "{t}");
    // la lista ocupa el sitio de la marca, con el estilo de aquel párrafo, sangría francesa y el corte de sección al final
    assert!(t.contains("Referencias\n\nEjemplo, L. (2010). Hábito & costumbre. Revista Imaginaria, 3, 1–9.\n\nPrueba, A., Otra, E.") && t.trim_end().ends_with("Anexo"), "{t}");
    assert!(x.contains(r#"<w:pStyle w:val="Lista"/><w:ind w:left="720" w:hanging="720"/></w:pPr>"#) && x.contains(r#"<w:ind w:left="720" w:hanging="720"/><w:sectPr><w:pgSz/></w:sectPr></w:pPr>"#), "{x}");
    assert!(x.contains("<w:i/></w:rPr><w:t xml:space=\"preserve\">Revista Imaginaria"), "{x}");
    // lo demás sigue igual: formato del párrafo, letra, y los otros archivos del ZIP
    assert!(x.contains(r#"<w:p w:rsidR="1"><w:pPr><w:pStyle w:val="Cuerpo"/><w:jc w:val="both"/><w:rPr><w:b/></w:rPr></w:pPr><w:r w:rsidR="2"><w:rPr><w:rFonts w:ascii="Arial"/></w:rPr>"#) && x.contains("w:val=\"FF0000\""), "{x}");
    assert_eq!(parte(&c.archivo, "word/media/x.bin"), "imagen");
    let i = &c.informe;
    assert_eq!((i["citas"].as_array().unwrap().len(), i["lista"].as_array().unwrap().len(), i["desconocidas"][0]["clave"].as_str()), (3, 2, Some("fantasma1999")), "{i}");
    assert_eq!(i["citas"][0]["antes"], "[@prueba2006, p. 5; véase @ejemplo2010]");
}

/// En el documento de la persona el DOI va como campo de Word: se pulsa y no obliga a tocar otras partes del archivo.
#[test]
fn el_doi_se_puede_pulsar_en_su_documento() {
    let r = [Referencia { doi: "10.1002/(sici)1:3<243::aid>3.0.co;2-n".into(), ..refs().remove(1) }];
    let odt = comprimir(&[("content.xml".into(), "<office:document-content><office:body><office:text><text:p>Uno [@ejemplo2010].</text:p></office:text></office:body></office:document-content>".into())]).unwrap();
    let xml = "<w:document><w:body><w:p><w:r><w:t>Uno [@ejemplo2010].</w:t></w:r></w:p><w:sectPr/></w:body></w:document>";
    let docx = comprimir(&[("word/document.xml".into(), xml.into())]).unwrap();
    for (n, b, p, lleva) in [("x.docx", docx, "word/document.xml", "<w:fldSimple w:instr=\" HYPERLINK &quot;https://doi.org/10.1002/(sici)1:3%3C243::aid%3E3.0.co;2-n&quot; \"><w:r>"), ("x.odt", odt, "content.xml", "xlink:href=\"https://doi.org/10.1002/(sici)1:3%3C243::aid%3E3.0.co;2-n\">https://doi.org/10.1002/(sici)1:3&lt;243::aid&gt;3.0.co;2-n</text:a>")] {
        let c = citar(n, &b, &r, &estilos::abrir(Path::new("/no-hay"), "apa").unwrap(), "es").unwrap();
        let x = parte(&c.archivo, p);
        assert!(x.contains(lleva), "{x}");
        assert!(crate::extraer::a_texto(n, &c.archivo).unwrap().contains("https://doi.org/10.1002/(sici)1:3<243::aid>3.0.co;2-n"), "{n}");
    }
}

#[test]
fn numerados_y_voladitas() {
    let c = con("tesis.docx", &docx(), "ieee");
    let t = crate::extraer::a_texto("x.docx", &c.archivo).unwrap();
    // la nota se numera donde está su llamada; el orden es el de lectura
    assert!(t.contains("[1] A. Prueba") && t.contains("[2] L. Ejemplo") && t.contains("Lo dice [1]."), "{t}");
    assert!(t.contains("Según Ejemplo [2, p. 7]"), "{t}");
    let c = con("tesis.docx", &docx(), "nature");
    let x = parte(&c.archivo, "word/document.xml");
    assert!(x.contains("<w:vertAlign w:val=\"superscript\"/></w:rPr>"), "{x}");
    // etiquetas bien cerradas tras partir los trozos
    for e in ["w:p", "w:r", "w:t", "w:rPr", "w:pPr"] {
        let abre = x.matches(&format!("<{e}>")).count() + x.matches(&format!("<{e} ")).count();
        assert_eq!(abre, x.matches(&format!("</{e}>")).count(), "{e}\n{x}");
    }
}

#[test]
fn sin_marca_la_lista_va_al_final() {
    let xml = r#"<w:document><w:body><w:p><w:pPr><w:ind w:firstLine="567"/><w:jc w:val="both"/></w:pPr><w:r><w:rPr><w:sz w:val="22"/></w:rPr><w:t>Uno [@ejemplo2010].</w:t></w:r></w:p><w:sectPr/></w:body></w:document>"#;
    let c = con("x.docx", &comprimir(&[("word/document.xml".into(), xml.into())]).unwrap(), "apa");
    let x = parte(&c.archivo, "word/document.xml");
    assert!(x.ends_with("</w:p><w:sectPr/></w:body></w:document>") && x.contains(r#"<w:b/><w:sz w:val="22"/></w:rPr><w:t xml:space="preserve">Referencias"#), "{x}");
    assert!(x.contains(r#"<w:pPr><w:ind w:left="720" w:hanging="720"/><w:jc w:val="both"/></w:pPr>"#), "{x}");
    let nada = |t: &str| citar("x.md", t.as_bytes(), &refs(), &estilos::abrir(Path::new("/no-hay"), "apa").unwrap(), "es").err().unwrap();
    assert!(nada("Sin citas").contains("[@steger2006, p. 5]") && nada("Con [@otra1999]").contains("@otra1999"));
    // una errata en la clave: se dice cuál se le parece
    let c = con("x.md", b"[@prueba2006] y [@ejenplo2010]", "apa");
    assert_eq!(c.informe["desconocidas"][0]["parecidas"], json!(["ejemplo2010"]));
    assert_eq!((erratas("casa", "cosas"), erratas("", "ab")), (2, 2));
    let dos = Referencia { titulo: "Entre dos".into(), autores: "Ana, A.; Eva, E.".into(), anio: Some(2001), clave: "ana2001".into(), ..Default::default() };
    let r = citar("x.md", "Según @ana2001, sí [@ana2001].".as_bytes(), &[dos], &estilos::abrir(Path::new("/no-hay"), "apa").unwrap(), "es").unwrap().informe;
    assert_eq!((r["citas"][0]["despues"].as_str(), r["citas"][1]["despues"].as_str()), (Some("Ana y Eva (2001)"), Some("(Ana & Eva, 2001)")));
    assert!(citar("x.md", b"[@ejemplo2010]", &refs(), &estilos::abrir(Path::new("/no-hay"), "chicago-notas").unwrap(), "es").err().unwrap().contains("notas al pie"));
}

#[test]
fn odt_y_markdown() {
    let xml = r#"<office:document-content><office:automatic-styles><style:style style:name="P1" style:family="paragraph" style:parent-style-name="Text_20_body"/></office:automatic-styles><office:body><office:text><text:p text:style-name="P1">Protege <text:span text:style-name="T1">[@prueba</text:span>2006]<text:note><text:note-citation>1</text:note-citation><text:note-body><text:p>Ver [@ejemplo2010].</text:p></text:note-body></text:note>.</text:p><text:p text:style-name="P1">[@bibliografia]</text:p></office:text></office:body></office:document-content>"#;
    let b = comprimir(&[("mimetype".into(), "application/vnd.oasis.opendocument.text".into()), ("content.xml".into(), xml.into())]).unwrap();
    let c = con("x.odt", &b, "apa");
    let (x, t) = (parte(&c.archivo, "content.xml"), crate::extraer::a_texto("x.odt", &c.archivo).unwrap());
    assert!(t.starts_with("Protege (Prueba et al., 2006)[^1].\n\n[^1]: Ver (Ejemplo, 2010).\n\nEjemplo, L. (2010)."), "{t}");
    assert!(x.contains(r#"style:name="RagisR" style:family="paragraph" style:parent-style-name="Text_20_body""#) && x.contains(r#"<text:span text:style-name="RagisC">Revista Imaginaria"#), "{x}");
    assert_eq!(&c.archivo[30..38], b"mimetype");
    // el espacio que ODF escribe aparte cuenta: el número volado va pegado a la palabra
    let volada = comprimir(&[("content.xml".into(), xml.replace("Protege ", "Protege<text:s/>"))]).unwrap();
    let t = crate::extraer::a_texto("x.odt", &con("x.odt", &volada, "nature").archivo).unwrap();
    assert!(t.starts_with("Protege1[^1]."), "{t}");
    let md = "---\ntitle: \"[@prueba2006]\"\n---\n\nSí [@prueba2006, p. 5] y `[@prueba2006]`.\n\n```\n[@prueba2006]\n```\n\n## Referencias\n";
    let s = String::from_utf8(con("x.md", md.as_bytes(), "apa").archivo).unwrap();
    assert!(s.starts_with("---\ntitle: \"[@prueba2006]\"\n---\n\nSí (Prueba et al., 2006, p. 5) y `[@prueba2006]`.\n\n```\n[@prueba2006]\n```\n\n## Referencias\n\nPrueba, A., Otra, E., & Más, L. (2006). Sentido inventado. *Revista Imaginaria*") || s.contains("*Revista Imaginaria"), "{s}");
    assert_eq!(s.matches("Referencias").count(), 1, "{s}");
}

/// Para verlo: `RAGIS_VER=1 cargo test --lib -- citar::pruebas::ver --nocapture`
#[test]
fn ver_todos_los_estilos() {
    let t = "Uno [@prueba2006, p. 5; véase @ejemplo2010]. Según @prueba2006, sí. En @ejemplo2010 [cap. 3]. Solo año [-@prueba2006, p. 5]. Dos [@prueba2006; @prueba2012; @ejemplo2010].";
    for (id, nombre, _) in estilos::ESTILOS {
        let e = estilos::abrir(Path::new("/no-hay"), id).unwrap();
        let mut v = refs();
        v.push(Referencia { titulo: "Otra del mismo equipo".into(), anio: Some(2012), clave: "prueba2012".into(), ..v[0].clone() });
        let r = citar("x.md", t.as_bytes(), &v, &e, "es");
        if e.de_notas() {
            assert!(r.is_err());
            continue;
        }
        let s = String::from_utf8(r.unwrap().archivo).unwrap();
        let l = s.lines().next().unwrap().replace('\u{a0}', " ");
        // cada año, detrás de sus autores
        let dos = l.split("Dos").nth(1).unwrap();
        for (anio, de, otro) in [("2010", "Ejemplo", "Prueba"), ("2006", "Prueba", "Ejemplo"), ("2012", "Prueba", "Ejemplo")] {
            if let Some(i) = dos.find(anio) {
                assert!(dos[..i].rfind(de) > dos[..i].rfind(otro), "{nombre}: {dos}");
            }
        }
        assert!(!l.contains(['@', '\u{1}']) && l.contains("Según Prueba") && !l.contains("()"), "{nombre}: {l}");
        if *id == "apa" {
            assert_eq!(l, "Uno (véase Ejemplo, 2010; Prueba et al., 2006, p. 5). Según Prueba et al. (2006), sí. En Ejemplo (2010, Capítulo 3). Solo año (2006, p. 5). Dos (Ejemplo, 2010; Prueba et al., 2006, 2012).");
        }
        if std::env::var("RAGIS_VER").is_ok() {
            println!("{nombre}: {l}");
        }
    }
}
