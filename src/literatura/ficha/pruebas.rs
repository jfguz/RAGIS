use super::*;
use serde_json::json;

#[test]
fn licencias_legibles() {
    assert_eq!(licencia_legible("http://creativecommons.org/licenses/by-nc/4.0/"), "CC BY-NC 4.0");
    assert_eq!(licencia_legible("cc-by"), "CC BY");
    assert_eq!(licencia_legible("cc by-nc-nd"), "CC BY-NC-ND");
    assert_eq!(licencia_legible("https://www.elsevier.com/tdm/userlicense/1.0/"), "https://www.elsevier.com/tdm/userlicense/1.0/");
    assert_eq!(licencia_legible(""), "");
}

#[test]
fn lee_la_ficha_de_pubmed() {
    let x = r#"<PubmedArticleSet><PubmedArticle><MedlineCitation><PMID Version="1">1001</PMID><Article PubModel="Print"><Journal><ISSN IssnType="Electronic">1111-2222</ISSN><JournalIssue><Volume>7</Volume><Issue>2</Issue><PubDate><Year>2020</Year><Month>Mar</Month></PubDate></JournalIssue><Title>Revista Imaginaria</Title></Journal><ArticleTitle>Un estudio <i>inventado</i>.</ArticleTitle><Pagination><MedlinePgn>123-30</MedlinePgn></Pagination><ELocationID EIdType="doi" ValidYN="Y">10.5555/PM.1</ELocationID><Abstract><AbstractText Label="MÉTODOS">Texto uno.</AbstractText></Abstract><AuthorList><Author><LastName>Ficticia</LastName><ForeName>Ana B</ForeName><Identifier Source="ORCID">https://orcid.org/0000-0001-2345-6789</Identifier><AffiliationInfo><Affiliation>Universidad Inventada</Affiliation></AffiliationInfo></Author><Author><CollectiveName>Grupo X</CollectiveName></Author></AuthorList><Language>spa</Language><GrantList><Grant><GrantID>G1</GrantID><Agency>Agencia A</Agency></Grant><Grant><GrantID>G2</GrantID><Agency>Agencia A</Agency></Grant></GrantList><PublicationTypeList><PublicationType UI="D1">Journal Article</PublicationType><PublicationType UI="D2">Randomized Controlled Trial</PublicationType></PublicationTypeList></Article><MeshHeadingList><MeshHeading><DescriptorName UI="D3">Aged</DescriptorName></MeshHeading><MeshHeading><DescriptorName UI="D4">Humans</DescriptorName></MeshHeading></MeshHeadingList><KeywordList><Keyword>sentido de vida.</Keyword></KeywordList></MedlineCitation><PubmedData><ArticleIdList><ArticleId IdType="pubmed">1001</ArticleId><ArticleId IdType="pmc">PMC77</ArticleId></ArticleIdList></PubmedData></PubmedArticle></PubmedArticleSet>"#;
    let f = de_pubmed(x).unwrap();
    assert_eq!((f.referencia.titulo.as_str(), f.referencia.autores.as_str(), f.referencia.anio), ("Un estudio inventado", "Ficticia, Ana B; Grupo X", Some(2020)));
    assert_eq!((f.referencia.paginas.as_str(), f.referencia.doi.as_str(), f.ids.pmcid.as_str(), f.fecha.as_str(), f.idioma.as_str()), ("123-130", "10.5555/pm.1", "PMC77", "2020-03", "es"));
    assert_eq!(f.mesh, vec!["Aged", "Humans"]);
    assert_eq!(f.palabras_clave, vec!["sentido de vida"]);
    assert_eq!(f.autores_detalle[0], Autor { nombre: "Ficticia, Ana B".into(), orcid: "0000-0001-2345-6789".into(), afiliaciones: vec!["Universidad Inventada".into()] });
    assert_eq!(f.financiadores, vec![Financiador { nombre: "Agencia A".into(), ayudas: vec!["G1".into(), "G2".into()] }]);
    assert_eq!(f.clase_publicacion, "Journal Article; Randomized Controlled Trial");
    assert_eq!(f.referencia.resumen, "MÉTODOS: Texto uno.");
}

#[test]
fn une_las_bases_y_dice_de_donde_salio_cada_dato() {
    let cr = de_crossref(&json!({"DOI": "10.5555/X", "title": ["Título oficial"], "type": "journal-article", "publisher": "Editorial Z", "ISSN": ["1111-2222"], "author": [{"family": "Uno", "given": "Ana"}, {"family": "Dos", "given": "Luis"}],
        "container-title": ["Revista Z"], "published-online": {"date-parts": [[2021, 5, 3]]}, "references-count": 40, "is-referenced-by-count": 5, "volume": "3",
        "license": [{"URL": "https://x.org/tdm", "content-version": "tdm"}, {"URL": "http://creativecommons.org/licenses/by/4.0/", "content-version": "vor"}],
        "funder": [{"name": "Agencia A", "award": ["1"]}], "link": [{"URL": "https://editorial.org/x.pdf", "content-type": "application/pdf"}]})).unwrap();
    let oa = de_openalex(&json!({"id": "https://openalex.org/W9", "title": "Título en OpenAlex", "publication_year": 2021, "publication_date": "2021-05-03", "type": "article", "language": "es", "cited_by_count": 9,
        "authorships": [{"author": {"display_name": "Ana Uno", "orcid": "https://orcid.org/0000-0001-2345-6789"}, "institutions": [{"display_name": "Universidad U"}]}, {"author": {"display_name": "Luis Dos"}}],
        "open_access": {"is_oa": true, "oa_status": "gold"}, "best_oa_location": {"pdf_url": "https://repo.org/x.pdf", "license": "cc-by"}, "ids": {"pmid": "https://pubmed.ncbi.nlm.nih.gov/77"},
        "keywords": [{"display_name": "Vejez"}], "topics": [{"display_name": "Gerontología", "score": 0.9}, {"display_name": "Otro", "score": 0.0}]})).unwrap();
    let f = unir(vec![oa, cr]).unwrap();
    assert_eq!((f.referencia.titulo.as_str(), f.referencia.libro.editorial.as_str(), f.licencia.as_str(), f.fecha.as_str()), ("Título oficial", "Editorial Z", "CC BY 4.0", "2021-05-03"));
    assert_eq!((f.citas, f.n_referencias, f.abierto, f.via_abierta.as_str(), f.ids.pmid.as_str(), f.ids.openalex.as_str()), (9, 40, true, "gold", "77", "W9"));
    assert_eq!(f.autores_detalle[0], Autor { nombre: "Uno, Ana".into(), orcid: "0000-0001-2345-6789".into(), afiliaciones: vec!["Universidad U".into()] });
    assert_eq!(f.pdfs.iter().map(|p| p.url.as_str()).collect::<Vec<_>>(), vec!["https://repo.org/x.pdf", "https://editorial.org/x.pdf"], "la editorial, al final");
    assert_eq!(f.temas, vec!["Gerontología"]);
    assert_eq!((f.procedencia["titulo"].as_str(), f.procedencia["palabras_clave"].as_str()), ("Crossref", "OpenAlex"));
    assert_eq!(f.fuentes, vec!["Crossref", "OpenAlex"]);
    // se guarda y se vuelve a leer igual
    let v = serde_json::to_string(&f).unwrap();
    let g: Ficha = serde_json::from_str(&v).unwrap();
    assert_eq!(g.referencia, f.referencia);
    assert!(unir(vec![]).is_none());
}
