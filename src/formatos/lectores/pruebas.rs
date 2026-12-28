//! Los mismos datos en cada formato. Las líneas de PubMed son las de su servidor (`efetch`, rettype=medline).
use super::*;

fn una(nombre: &str, t: &str) -> (Referencia, &'static str) {
    let l = leer_lista(nombre, t).unwrap_or_else(|| panic!("no reconoce {nombre}"));
    assert_eq!((l.refs.len(), l.avisos.len()), (1, 0), "{nombre}: {:?}", l.avisos);
    (l.refs.into_iter().next().unwrap(), l.formato)
}

const NBIB: &str = "\nPMID- 33332779\nOWN - NLM\nDP  - 2021 Jan 7\nTI  - Tocilizumab in Patients Hospitalized with\n      Covid-19 Pneumonia.\nPG  - 20-30\nLID - 10.1056/NEJMoa2030340 [doi]\nLID - NEJMoa2030340\nAB  - BACKGROUND: uno - dos.\n      Sigue aquí: TI  - no es un campo.\nCN  - Acme Salud\nFAU - Salama, Carlos\nAU  - Salama C\nFAU - Reiss, William G\nAU  - Reiss WG\nLA  - eng\nPT  - Journal Article\nPL  - United States\nTA  - N Engl J Med\nJT  - The New England journal of medicine\nVI  - 384\nIP  - 1\nAID - NJ202012173840101 [pii]\nAID - 10.1056/NEJMoa2030340 [doi]\n\nPMID- 20301295\nDP  - 1993\nBTI - GeneReviews((R))\nPB  - University of Washington, Seattle\nFED - Adam, Margaret P\nED  - Adam MP\nPT  - Review\nPT  - Book\nPL  - Seattle (WA)\nAID - NBK1116 [bookaccession]\n\nPMID- 7\nDP  - 2009\nTI  - [Meaning in old age].\nTT  - El sentido en la vejez.\nPG  - 1186-92\nAU  - de la Cruz J\nJT  - Revista médica de Chile\n";

#[test]
fn pubmed() {
    let l = leer_lista("pubmed.txt", NBIB).unwrap();
    assert_eq!((l.formato, l.refs.len(), l.avisos.len()), ("PubMed", 3, 0));
    let r = &l.refs[0];
    assert_eq!(apa(r).0, "Salama, C., Reiss, W. G., & Acme Salud. (2021). Tocilizumab in Patients Hospitalized with Covid-19 Pneumonia. The New England journal of medicine, 384(1), 20–30. https://doi.org/10.1056/nejmoa2030340");
    assert_eq!((r.autores.as_str(), r.resumen.as_str()), ("Salama, Carlos; Reiss, William G; Acme Salud,", "BACKGROUND: uno - dos. Sigue aquí: TI  - no es un campo."));
    let r = &l.refs[1];
    assert_eq!((r.tipo.as_str(), r.titulo.as_str(), r.revista.as_str(), r.libro.editores.as_str(), r.otro_id.as_str()), ("book", "GeneReviews((R))", "University of Washington, Seattle", "Adam, Margaret P", "pmid:20301295"));
    let r = &l.refs[2];
    assert_eq!((r.titulo.as_str(), r.paginas.as_str(), r.autores.as_str()), ("El sentido en la vejez", "1186-1192", "de la Cruz, J."));
}

#[test]
fn endnote_en_sus_dos_formatos() {
    let enw = "%0 Book Section\n%T Sentido y vejez\n%A Lukas, Elisabeth\n%A Acme Salud,\n%E Batthyány, Alexander\n%B Manual de psicología\n%I Springer\n%C Nueva York\n%D 2014\n%P 45-62\n%7 2nd\n%@ 978-84-254-3203-3\n%X Un resumen\nque sigue en otra línea.\n%K vejez\n";
    let xml = r#"<?xml version="1.0" encoding="UTF-8" ?><xml><records><record><database name="x.enl">x.enl</database><rec-number>1</rec-number><ref-type name="Book Section">5</ref-type><contributors><authors><author><style face="normal" size="100%">Lukas, Elisabeth</style></author><author><style>Acme Salud,</style></author></authors><secondary-authors><author><style>Batthyány, Alexander</style></author></secondary-authors></contributors><titles><title><style face="normal">Sentido </style><style face="italic">y vejez</style></title><secondary-title><style>Manual de psicología</style></secondary-title></titles><pages><style>45-62</style></pages><edition><style>2nd</style></edition><dates><year><style>2014</style></year></dates><pub-location><style>Nueva York</style></pub-location><publisher><style>Springer</style></publisher><isbn><style>978-84-254-3203-3</style></isbn><abstract><style>Un resumen
que sigue en otra línea.</style></abstract><urls></urls></record></records></xml>"#;
    let (a, f) = una("x.enw", enw);
    assert_eq!(f, "EndNote");
    assert_eq!(a, una("x.xml", xml).0);
    assert_eq!(apa(&a).0, "Lukas, E., & Acme Salud. (2014). Sentido y vejez. En A. Batthyány (Ed.), Manual de psicología (2.ª ed., pp. 45–62). Springer.");
    assert_eq!((a.libro.isbn.as_str(), a.libro.lugar.as_str(), a.resumen.as_str()), ("9788425432033", "Nueva York", "Un resumen que sigue en otra línea."));
    let l = leer_lista("dos.enw", "%0 Journal Article\n%T Uno\n%A Vega, Ana\n%J Rev\n%D 2020\n%R 10.9999/e1\n\n%0 Edited Book\n%T Dos\n%A Vega, Ana\n%I Casa\n%D 2021\n").unwrap();
    assert_eq!((l.refs[0].revista.as_str(), l.refs[0].doi.as_str(), l.refs[1].autores.as_str(), l.refs[1].libro.editores.as_str()), ("Rev", "10.9999/e1", "", "Vega, Ana"));
}

#[test]
fn web_of_science() {
    let t = "\u{feff}FN Clarivate Analytics Web of Science\nVR 1.0\nPT J\nAU Vega, A\n   Soler, MJ\nAF Vega, Ana\n   Soler, Maria Jose\nCA Acme Salud\nTI Meaning in life\n   and aging\nSO JOURNAL OF AGING AND HEALTH\nDT Article\nAB Aims: one.\n   Two.\nPY 2020\nVL 32\nIS 3-4\nBP 211\nEP 220\nDI 10.9999/w1\nER\n\nPT J\nAU Vega, A\nTI Otra\nSO PLOS ONE\nPY 2021\nAR e0229999\nER\n\nEF\n";
    let l = leer_lista("savedrecs.txt", t).unwrap();
    assert_eq!((l.formato, l.refs.len(), l.avisos.len()), ("Web of Science", 2, 0));
    let r = &l.refs[0];
    assert_eq!((r.titulo.as_str(), r.autores.as_str(), r.revista.as_str(), r.paginas.as_str(), r.numero.as_str(), r.resumen.as_str()), ("Meaning in life and aging", "Vega, Ana; Soler, Maria Jose; Acme Salud,", "Journal of Aging and Health", "211-220", "3-4", "Aims: one. Two."));
    assert_eq!((l.refs[1].paginas.as_str(), l.refs[1].revista.as_str()), ("e0229999", "PLOS ONE"));
    let (r, _) = una("savedrecs.txt", "PT\tAU\tAF\tTI\tSO\tPY\tVL\tBP\tEP\tDI\nJ\tVega, A\tVega, Ana\tMeaning\tAGING & MENTAL HEALTH\t2020\t3\t1\t9\t10.9999/w2");
    assert_eq!((r.autores.as_str(), r.revista.as_str(), r.paginas.as_str()), ("Vega, Ana", "Aging & Mental Health", "1-9"));
}

#[test]
fn tablas_de_cada_programa() {
    let (r, f) = una("scopus.csv", "\u{feff}\"Authors\",\"Author full names\",\"Author(s) ID\",\"Title\",\"Year\",\"Source title\",\"Volume\",\"Issue\",\"Art. No.\",\"Page start\",\"Page end\",\"DOI\",\"Link\",\"Abstract\",\"Document Type\"\n\"Vega A.; Soler M.J.\",\"Vega, Ana (7003297325); Soler, María José (57200000000)\",\"1; 2\",\"Un título, con coma\",\"2020\",\"Aging and Mental Health\",\"24\",\"3\",\"\",\"101\",\"118\",\"10.9999/s1\",\"https://www.scopus.com/inward/record.uri?eid=1\",\"[No abstract available]\",\"Article\"\n");
    assert_eq!(f, "CSV");
    assert_eq!((r.autores.as_str(), r.titulo.as_str(), r.paginas.as_str(), r.anio, r.doi.as_str(), r.resumen.as_str()), ("Vega, Ana; Soler, María José", "Un título, con coma", "101-118", Some(2020), "10.9999/s1", ""));
    let (r, _) = una("pubmed.csv", "PMID,Title,Authors,Citation,First Author,Journal/Book,Publication Year,Create Date,PMCID,NIHMS ID,DOI\n16313163,\"Un título.\",\"Steger MF, Frazier P.\",\"Natl. 1999\",\"Steger MF\",Natl Netw,1999,1999/07/01,,,");
    assert_eq!((r.autores.as_str(), r.revista.as_str(), r.otro_id.as_str(), r.titulo.as_str()), ("Steger, M. F.; Frazier, P.", "Natl Netw", "pmid:16313163", "Un título"));
    let (r, _) = una("zotero.csv", "\"Key\",\"Item Type\",\"Publication Year\",\"Author\",\"Title\",\"Publication Title\",\"ISBN\",\"DOI\",\"Url\",\"Date\",\"Pages\",\"Publisher\",\"Place\"\n\"ABCD\",\"bookSection\",\"2014\",\"Lukas, Elisabeth; Acme Salud\",\"Sentido\",\"Manual\",\"978-84-254-3203-3\",\"\",\"\",\"2014\",\"45-62\",\"Springer\",\"Berlín\"");
    assert_eq!((r.tipo.as_str(), r.revista.as_str(), r.libro.editorial.as_str(), r.libro.lugar.as_str()), ("chapter", "Manual", "Springer", "Berlín"));
    let (r, _) = una("mia.csv", "Título;Autores;Año;Revista\n'=Raro;Pérez, A., Gómez, L. y Soto, E.;2020;Casa");
    assert_eq!((r.titulo.as_str(), r.autores.as_str(), r.anio), ("=Raro", "Pérez, A.; Gómez, L.; Soto, E.", Some(2020)));
    let l = leer_lista("a.csv", "title,year\nUno,2020\n,2021\n").unwrap();
    assert_eq!((l.refs.len(), l.avisos), (1, vec![("Fila 3".to_string(), "No tiene título.".to_string())]));
    assert!(leer_lista("datos.csv", "edad,sexo\n1,2\n").is_none() && leer_lista("x.txt", "Una carta cualquiera, con comas.").is_none());
}

#[test]
fn csl_json() {
    let t = r#"[{"id":"a","type":"article-journal","title":"Un <i>título</i> CSL","container-title":"Rev","author":[{"family":"Cruz","given":"Juan","non-dropping-particle":"de la"},{"literal":"Acme Salud"},{"family":"King","given":"Martin Luther","suffix":"Jr."}],"issued":{"date-parts":[["2020",3]]},"page":"1–9","DOI":"10.9999/C1","citation-key":"cruz2020"}]"#;
    let (r, f) = una("x.json", t);
    assert_eq!((f, r.titulo.as_str(), r.autores.as_str(), r.anio, r.paginas.as_str(), r.doi.as_str(), r.clave.as_str()), ("CSL-JSON", "Un título CSL", "de la Cruz, Juan; Acme Salud,; King, Martin Luther, Jr.", Some(2020), "1-9", "10.9999/c1", "cruz2020"));
}

#[test]
fn ris_de_todas_las_procedencias() {
    let t = "TY  - JOUR\nT1  - Uno\nA1  - Núñez, José\nY1  - 2019/03/01/\nJF  - Revista\nSP  - 1\nEP  - 9\nDO  - 10.9999/r1\nKW  - vejez\nER  - \nTY  - JOUR\nTI  - Dos {con} {llaves}\nAU  - Acme Salud,\nA2  - Editora, Eva\nPY  - 2020\nER  - \n";
    let l = leer_lista("a.ris", t).unwrap();
    assert_eq!((l.refs.len(), l.avisos.len()), (2, 0));
    assert_eq!((l.refs[1].titulo.as_str(), l.refs[1].autores.as_str()), ("Dos {con} {llaves}", "Acme Salud,"));
    // saltos de línea de otros sistemas, un solo espacio delante del guion y el final sin «ER»
    for x in [t.replace('\n', "\r\n"), t.replace('\n', "\r"), t.replace("  -", " -")] {
        assert_eq!(leer_lista("a.txt", &x).unwrap().refs, l.refs);
    }
    let cortado = leer_lista("a.ris", &t.replace("ER  - \n", "")).unwrap();
    assert_eq!(cortado.refs, l.refs);
    assert_eq!(cortado.avisos.len(), 2);
    let sin = leer_lista("a.ris", "TY  - JOUR\nAU  - Vega, Ana\nER  - \nTY  - JOUR\nTI  - Uno\nER  - \n").unwrap();
    assert_eq!((sin.refs.len(), sin.avisos.len()), (1, 1));
}

/// Lo que una tabla no puede traer bien, se dice.
#[test]
fn la_tabla_avisa_de_lo_que_pierde() {
    let t = "sep=,\n\"Item Type\",\"Title\",\"Author\",\"Publication Year\",\"Manual Tags\"\n\"journalArticle\",\"Vejez y sentido\",\"Soler, Ana\",\"20200\",\"vejez; sentido\"\n\"attachment\",\"texto.pdf\",\"\",\"\",\"\"\n";
    let l = leer_lista("zotero.csv", t).unwrap();
    assert_eq!((l.refs.len(), l.refs[0].anio), (1, None));
    let a = format!("{:?}", l.avisos);
    assert!(l.avisos.len() == 3 && a.contains("20200") && a.contains("adjunto") && a.contains("etiquetas"), "{a}");
    let l = leer_lista("x.csv", "title,author,year\nUno,\"Soler, Ana,2020\nDos,Paz,2021\n").unwrap();
    assert!(l.avisos[0].0 == "Línea 2", "{:?}", l.avisos);
}
