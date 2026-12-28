use super::*;
use crate::word::comprimir;

fn md(h: &str) -> String {
    html::a_markdown(h, false).unwrap()
}

#[test]
fn html_con_todo() {
    assert_eq!(md("<html><head><title>x</title></head><body><script>if (a<b) alert(1)</script><h1>Título &amp; más</h1><p>Primer <b>párrafo</b>.</p><p>Segundo<br>línea</p></body></html>"), "# Título & más\n\nPrimer párrafo.\n\nSegundo\nlínea");
    // listas dentro de listas, numeradas con comienzo, y un punto con su párrafo
    assert_eq!(md("<ul><li>uno<ul><li>dentro</li></ul></li><li><p>dos</p></li></ul><ol start=3><li>tres<li>cuatro</ol><p>fin"), "- uno\n  - dentro\n- dos\n\n3. tres\n4. cuatro\n\nfin");
    // tablas con celdas anchas; las que solo colocan texto no son tablas
    assert_eq!(md("<table><tr><th>Grupo<th colspan=2>Media</tr><tr><td>A|B<td>1,2<td><p>3</p><p>4</p></table>"), "| Grupo |  | Media |\n| --- | --- | --- |\n| A\\|B | 1,2 | 3 4 |");
    assert_eq!(md("<table><tr><td>Solo <i>texto</i></td></tr></table><blockquote><p>Cita</p></blockquote><pre>a  b\n c</pre>"), "Solo texto\n\n> Cita\n\n```\na  b\n c\n```");
    assert_eq!(html::a_markdown("<h2>T</h2><p>Con <em>énfasis</em> y <strong>fuerza</strong></p>", true).unwrap(), "## T\n\nCon *énfasis* y **fuerza**");
    // atributos con «>», comentarios, menús y botones
    assert_eq!(md("<nav><a href='#'>Menú</a></nav><p data-x=\"a>b\">Sí<!-- <p>no</p> --></p><button>Comprar</button><aside>Anuncio</aside>"), "Sí");
    assert_eq!(entidades("&aacute;&#233;&#xED; &chi;&sup2; &le; .05 &desconocida; AT&T &amp;lt;"), "áéí χ² ≤ .05 &desconocida; AT&T &lt;");
}

#[test]
fn html_de_una_revista() {
    let c = html::leer(r#"<html><head><meta name="citation_title" content="Sentido inventado y bienestar"><meta content="Prueba, Ana" name="citation_author"><meta name="citation_author" content="Ejemplo, Luis">
        <meta name="citation_publication_date" content="2021/03/04"><meta name="citation_doi" content="doi:10.5555/Ragis.7"><meta name="citation_journal_title" content="Revista Imaginaria"><title>Sentido… | Editorial</title></head>
        <body><header>Entrar · Suscribirse</header><main><h1>Sentido inventado y bienestar</h1><p>Un texto bastante más largo que la cabecera de la página, para que cuente como lo principal.</p></main><div>Artículos relacionados</div></body></html>"#, false).unwrap();
    assert_eq!((c.titulo.as_str(), c.autores.as_str(), c.anio, c.doi.as_str(), c.revista.as_str()), ("Sentido inventado y bienestar", "Prueba, Ana; Ejemplo, Luis", Some(2021), "10.5555/ragis.7", "Revista Imaginaria"));
    assert!(c.markdown.starts_with("# Sentido") && !c.markdown.contains("Suscribirse") && !c.markdown.contains("relacionados"), "{}", c.markdown);
}

fn docx(documento: &str) -> Vec<u8> {
    let estilos = r#"<w:styles><w:style w:styleId="Ttulo2"><w:name w:val="heading 2"/><w:pPr><w:outlineLvl w:val="1"/></w:pPr></w:style><w:style w:styleId="Propio"><w:name w:val="Apartado raro"/><w:pPr><w:outlineLvl w:val="2"/></w:pPr></w:style></w:styles>"#;
    let notas = r#"<w:footnotes><w:footnote w:type="separator" w:id="-1"><w:p/></w:footnote><w:footnote w:id="2"><w:p><w:r><w:t xml:space="preserve"> Una nota &amp; más.</w:t></w:r></w:p></w:footnote></w:footnotes>"#;
    comprimir(&[("word/document.xml".into(), documento.into()), ("word/styles.xml".into(), estilos.into()), ("word/footnotes.xml".into(), notas.into())]).unwrap()
}

#[test]
fn word_con_titulos_listas_tablas_y_notas() {
    let b = docx(r#"<w:document><w:body>
      <w:p><w:pPr><w:pStyle w:val="Heading1"/></w:pPr><w:r><w:t>Resultados</w:t></w:r></w:p>
      <w:p><w:pPr><w:pStyle w:val="Ttulo2"/></w:pPr><w:r><w:t>Muestra</w:t></w:r></w:p><w:p><w:pPr><w:pStyle w:val="Propio"/></w:pPr><w:r><w:t>Detalle</w:t></w:r></w:p>
      <w:p><w:r><w:t>El sentido</w:t></w:r><w:r><w:tab/><w:t xml:space="preserve">de </w:t></w:r><w:r><w:rPr><w:i/></w:rPr><w:t>vida</w:t></w:r><w:r><w:footnoteReference w:id="2"/></w:r><w:del><w:r><w:delText>borrado</w:delText></w:r></w:del><w:ins><w:r><w:rPr><w:b/></w:rPr><w:t xml:space="preserve"> &amp; bien</w:t></w:r><w:r><w:rPr><w:b/></w:rPr><w:t>estar</w:t></w:r></w:ins><w:r><w:rPr><w:b w:val="0"/></w:rPr><w:t>.</w:t></w:r></w:p>
      <w:p><w:pPr><w:numPr><w:ilvl w:val="0"/><w:numId w:val="1"/></w:numPr></w:pPr><w:r><w:t>uno</w:t></w:r></w:p><w:p><w:pPr><w:numPr><w:ilvl w:val="1"/><w:numId w:val="1"/></w:numPr></w:pPr><w:r><w:t>dentro</w:t></w:r></w:p>
      <w:tbl><w:tr><w:tc><w:p><w:r><w:t>Grupo</w:t></w:r></w:p></w:tc><w:tc><w:p><w:r><w:t>M</w:t></w:r></w:p></w:tc></w:tr><w:tr><w:tc><w:p><w:r><w:t>A</w:t></w:r></w:p><w:p><w:r><w:t>(n = 3)</w:t></w:r></w:p></w:tc><w:tc><w:p><w:r><w:t>1,2</w:t></w:r></w:p></w:tc></w:tr></w:tbl>
      <w:p><mc:AlternateContent><mc:Choice><w:r><w:t>Cuadro</w:t></w:r></mc:Choice><mc:Fallback><w:r><w:t>Cuadro</w:t></w:r></mc:Fallback></mc:AlternateContent></w:p>
    </w:body></w:document>"#);
    let esperado = "# Resultados\n\n## Muestra\n\n### Detalle\n\nEl sentido de vida[^1] & bienestar.\n\n[^1]: Una nota & más.\n\n- uno\n  - dentro\n\n| Grupo | M |\n| --- | --- |\n| A (n = 3) | 1,2 |\n\nCuadro";
    assert_eq!(word::leer(&b, false).unwrap().markdown, esperado);
    let con = word::leer(&b, true).unwrap().markdown;
    assert!(con.contains("El sentido de *vida*[^1] **& bienestar**."), "{con}");
    assert!(word::leer(b"x", false).is_err());
}

#[test]
fn odt_con_notas_y_letras() {
    let xml = r#"<office:document-content><office:automatic-styles><style:style style:name="T1" style:family="text"><style:text-properties fo:font-style="italic"/></style:style></office:automatic-styles><office:body><office:text>
      <text:tracked-changes><text:deletion><text:p>borrado</text:p></text:deletion></text:tracked-changes>
      <text:h text:outline-level="2">Método</text:h><text:p>Un<text:s/><text:span text:style-name="T1">texto</text:span><text:note><text:note-citation>1</text:note-citation><text:note-body><text:p>La nota.</text:p></text:note-body></text:note> sigue.</text:p>
      <text:list><text:list-item><text:p>uno</text:p><text:list><text:list-item><text:p>dentro</text:p></text:list-item></text:list></text:list-item></text:list>
      </office:text></office:body></office:document-content>"#;
    let b = comprimir(&[("mimetype".into(), "application/vnd.oasis.opendocument.text".into()), ("content.xml".into(), xml.into())]).unwrap();
    assert_eq!(odt::leer(&b, false).unwrap().markdown, "## Método\n\nUn texto[^1] sigue.\n\n[^1]: La nota.\n\n- uno\n  - dentro");
    assert!(odt::leer(&b, true).unwrap().markdown.contains("Un *texto*[^1]"));
}

#[test]
fn epub_con_paginas_y_datos() {
    let opf = r#"<package xmlns:dc="x"><metadata><dc:title>Un libro inventado</dc:title><dc:creator>Autora, Ana</dc:creator><dc:date>2015-02-01</dc:date><dc:identifier>urn:isbn:978-84-254-3202-0</dc:identifier><dc:publisher>Editorial Imaginaria</dc:publisher></metadata>
      <manifest><item id="nav" href="nav.xhtml" media-type="application/xhtml+xml" properties="nav"/><item id="b" href="texto/cap%202.xhtml" media-type="application/xhtml+xml"/><item id="a" href="./texto/cap1.xhtml" media-type="application/xhtml+xml"/><item id="i" href="f.png" media-type="image/png"/></manifest>
      <spine><itemref idref="nav"/><itemref idref="a"/><itemref idref="b"/></spine></package>"#;
    let b = comprimir(&[
        ("META-INF/container.xml".into(), r#"<container><rootfiles><rootfile full-path="OEBPS/libro.opf"/></rootfiles></container>"#.into()),
        ("OEBPS/libro.opf".into(), opf.into()),
        ("OEBPS/nav.xhtml".into(), "<body><ol><li>Índice</li></ol></body>".into()),
        ("OEBPS/texto/cap1.xhtml".into(), r#"<html><body><span epub:type="pagebreak" title="11"/><h1>Uno</h1><p>Empieza en la once<span epub:type="pagebreak" id="p12" title="12"></span> y acaba en la doce.</p><p>Ya en la doce.</p></body></html>"#.into()),
        ("OEBPS/texto/cap 2.xhtml".into(), "<?xml version=\"1.0\"?>\n<!DOCTYPE html PUBLIC \"x\" \"y\" [\n<!ENTITY nbsp \"&#160;\">\n<!ENTITY raya '—'>\n]>\n<html><body><h1>Dos</h1><p>Final.</p></body></html>".into()),
    ])
    .unwrap();
    let c = epub::leer(&b, false).unwrap();
    assert_eq!((c.titulo.as_str(), c.autores.as_str(), c.anio, c.isbn.as_str(), c.revista.as_str()), ("Un libro inventado", "Autora, Ana", Some(2015), "9788425432020", "Editorial Imaginaria"));
    assert_eq!(c.markdown, "<!-- página 11 -->\n\n# Uno\n\nEmpieza en la once y acaba en la doce.\n\n<!-- página 12 -->\n\nYa en la doce.\n\n# Dos\n\nFinal.");
}

/// Archivos dañados a propósito: puede salir cualquier texto, pero nunca un fallo del programa.
#[test]
fn nada_lo_hace_caer() {
    let base = "<html><p a='«x»' epub:type=\"pagebreak\" title=»>¿Sí?</p><table><tr><td colspan=9999>ñ<table><td>–</table></td><ol><li>•<ul></ol><!-- «--><![CDATA[é]]><pre>x</pre>&#xD800;&#9999999999;&é;</html>\
                <w:p><w:t>«a»</w:t><w:rPr><w:b/></w:rPr></w:p><w:tbl><w:tc><text:note><text:h text:outline-level='99'>ü</text:h></text:note><office:text><text:span>€";
    let c: Vec<char> = base.chars().collect();
    let mut n = 12345u64;
    let mut azar = |m: usize| {
        n = n.wrapping_mul(6364136223846793005).wrapping_add(1442695040888963407);
        (n >> 33) as usize % m
    };
    for _ in 0..3000 {
        let mut v = c.clone();
        for _ in 0..1 + azar(6) {
            let (i, j) = (azar(v.len()), azar(c.len()));
            match azar(3) {
                0 => v[i] = c[j],
                1 => v.truncate(i.max(1)),
                _ => v.insert(i, c[j]),
            }
        }
        let s: String = v.into_iter().collect();
        let _ = html::leer(&s, true).unwrap();
        let _ = word::a_markdown(&s, &Default::default(), &Default::default(), true);
        let _ = odt::a_markdown(&s, true);
        epub::leer(s.as_bytes(), true).unwrap_err();
    }
}

/// Archivos de pocos kilobytes hechos para ocupar gigas: se paran pronto y se dice por qué.
#[test]
fn lo_que_crece_al_abrirse_se_para() {
    // cada fila se rellena hasta la más ancha
    let filas = "<tr><td>a<td>b</tr>".repeat(40_000);
    let ancha = format!("<table>{filas}<tr>{}</tr></table>", "<td colspan=50>x".repeat(200));
    assert_eq!(html::a_markdown(&ancha, false).unwrap_err(), DEMASIADO);
    assert_eq!(html::a_markdown(&format!("<table><tr>{}", "<td colspan=50>".repeat(100_000)), false).unwrap_err(), DEMASIADO);
    // tablas dentro de tablas: lo de dentro se copia en cada una
    let dentro = format!("{}{}{}", "<table><tr><td>a<td>".repeat(3000), "palabra ".repeat(20_000), "</table>".repeat(3000));
    assert_eq!(html::a_markdown(&dentro, false).unwrap_err(), DEMASIADO);
    // una nota larga llamada mil veces
    let notas = std::collections::HashMap::from([("f1".to_string(), "n".repeat(100_000))]);
    assert_eq!(word::a_markdown(&"<w:p><w:footnoteReference w:id=\"1\"/></w:p>".repeat(1000), &Default::default(), &notas, false).unwrap_err(), DEMASIADO);
    // el nivel de una lista lo dice el archivo
    let hondo = word::a_markdown(&format!("<w:p><w:pPr><w:ilvl w:val=\"{}\"/></w:pPr><w:t>punto</w:t></w:p>", usize::MAX - 1), &Default::default(), &Default::default(), false).unwrap();
    assert!(hondo.trim() == "- punto" && hondo.len() < 60, "{hondo:?}");
    // y una tabla grande de verdad se lee
    let normal = format!("<table>{}</table>", "<tr><td>1<td>2<td>3<td>4<td>5<td>6<td>7<td>8</tr>".repeat(20_000));
    assert_eq!(html::a_markdown(&normal, false).unwrap().lines().count(), 20_001);
}

#[test]
fn un_zip_que_se_expande_se_dice_y_no_se_recorta() {
    let documento = format!("<w:document><w:body><w:p><w:t>{}</w:t></w:p></w:body></w:document>", " a".repeat(41 << 20));
    let b = comprimir(&[("word/document.xml".into(), documento)]).unwrap();
    assert!(b.len() < 200_000);
    assert_eq!(word::leer(&b, false).unwrap_err(), MUY_GRANDE);
    assert_eq!(crate::extraer::leer("a.docx", &b).unwrap_err(), MUY_GRANDE);
    assert!(crate::extraer::referencias_docx(&b).is_empty());
    // aunque mienta en lo que dice que ocupa
    let mut b = b;
    let i = b.windows(4).rposition(|x| x == b"PK\x01\x02").unwrap();
    b[i + 24..i + 28].copy_from_slice(&[10, 0, 0, 0]);
    assert!(word::leer(&b, false).is_err());
    // un texto suelto, también con tope
    assert_eq!(crate::extraer::leer("a.txt", &vec![b'a'; TOPE_TEXTO + 1]).unwrap_err(), DEMASIADO);
}

/// Marcas repetidas millones de veces: lo que tarda crece con el tamaño, no con su cuadrado.
#[test]
fn las_marcas_repetidas_no_lo_cuelgan() {
    let antes = std::time::Instant::now();
    for m in ["&", "&#", "&amp", "<", "<!--", "<p ", "<p a=\"", "<script>", "<![CDATA[", "<main>", "<title>", "<meta name=", "</main>", "<svg></svg>"] {
        let s = m.repeat(2_000_000 / m.len());
        let _ = html::leer(&format!("<p>a</p>{s}"), true);
        let _ = word::a_markdown(&format!("<w:p><w:t>{s}</w:t></w:p>"), &Default::default(), &Default::default(), true);
        let _ = odt::a_markdown(&s, true);
        assert!(antes.elapsed().as_secs() < 60, "{m}");
    }
}

#[test]
fn un_capitulo_repetido_se_lee_una_vez() {
    let cuerpo = "<p>El coro del barrio ensaya los martes por la tarde.</p>".repeat(200);
    let b = comprimir(&[
        ("META-INF/container.xml".into(), "<container><rootfiles><rootfile full-path=\"a.opf\"/></rootfiles></container>".to_string()),
        ("a.opf".into(), format!("<package><manifest><item id=\"c\" href=\"c.xhtml\" media-type=\"application/xhtml+xml\"/></manifest><spine>{}</spine></package>", "<itemref idref=\"c\"/>".repeat(500))),
        ("c.xhtml".into(), cuerpo),
    ])
    .unwrap();
    assert_eq!(epub::leer(&b, false).unwrap().markdown.matches("El coro").count(), 200);
}
