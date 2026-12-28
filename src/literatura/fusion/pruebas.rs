use super::*;
use crate::formatos::Referencia;

fn o(f: Fuente, puesto: u32, titulo: &str, doi: &str, autores: &str, anio: i64) -> ObraFuente {
    let mut x = ObraFuente::nueva(f, Referencia { titulo: titulo.into(), doi: doi.into(), autores: autores.into(), anio: Some(anio), ..Default::default() });
    x.puesto = puesto;
    x
}

fn f(l: Vec<Vec<ObraFuente>>) -> Vec<ObraFusionada> {
    fusionar(l, Orden::Mejores, 2026)
}

#[test]
fn mismo_doi_con_mayusculas_y_prefijo() {
    let r = f(vec![vec![o(Fuente::OpenAlex, 1, "Meaning in Life", "10.5555/ABC", "Uno, A", 2020)], vec![o(Fuente::Crossref, 3, "Otro título muy distinto", "https://doi.org/10.5555/abc.", "Uno, A", 2020)]]);
    assert_eq!(r.len(), 1);
    assert_eq!(r[0].fuentes, vec![Fuente::Crossref, Fuente::OpenAlex]);
    assert_eq!(r[0].referencia.titulo, "Otro título muy distinto", "manda Crossref");
    assert_eq!(r[0].referencia.doi, "10.5555/abc");
}

#[test]
fn pmid_sin_doi_y_pmcid_y_arxiv() {
    let mut a = o(Fuente::PubMed, 1, "Un trabajo", "", "Ruiz, P", 2020);
    a.ids.pmid = "55".into();
    let mut b = o(Fuente::EuropePmc, 2, "Un trabajo con título bastante diferente", "10.5555/x", "Ruiz, P", 2020);
    b.ids.pmid = "55".into();
    let mut c = o(Fuente::OpenAlex, 3, "Título totalmente otro", "", "Otro, Q", 2001);
    c.ids.pmcid = "pmc9".into();
    let mut d = o(Fuente::Doaj, 4, "Título aún más otro", "", "Raro, R", 1999);
    d.ids.pmcid = "PMC9".into();
    let mut e = o(Fuente::Arxiv, 1, "Preprint uno", "", "Gil, G", 2024);
    e.ids.arxiv = "2401.00001".into();
    e.preprint = true;
    let mut g = o(Fuente::Doaj, 2, "Preprint uno, versión", "", "Gil, G", 2024);
    g.ids.arxiv = "arXiv:2401.00001v3".into();
    g.preprint = true;
    let r = f(vec![vec![a, b], vec![c, d], vec![e, g]]);
    assert_eq!(r.len(), 3, "{:?}", r.iter().map(|x| &x.referencia.titulo).collect::<Vec<_>>());
}

#[test]
fn titulos_con_tildes_y_signos_distintos() {
    let r = f(vec![
        vec![o(Fuente::Crossref, 1, "¿Qué es el sentido de la vida? Una revisión", "10.5555/a", "García, L", 2019)],
        vec![o(Fuente::PubMed, 1, "Que es el sentido de la vida: una revision.", "", "Garcia, L", 2019)],
    ]);
    assert_eq!(r.len(), 1);
    assert_eq!(r[0].referencia.doi, "10.5555/a");
}

#[test]
fn el_anio_decide() {
    let t = "Efectos de la meditación en adultos mayores";
    assert_eq!(f(vec![vec![o(Fuente::Crossref, 1, t, "10.5555/a", "Vega, J", 2019)], vec![o(Fuente::PubMed, 1, t, "", "Vega, J", 2020)]]).len(), 1);
    assert_eq!(f(vec![vec![o(Fuente::Crossref, 1, t, "10.5555/a", "Vega, J", 2019)], vec![o(Fuente::PubMed, 1, t, "", "Vega, J", 2022)]]).len(), 2);
}

#[test]
fn titulos_genericos_no_se_unen() {
    let r = f(vec![vec![o(Fuente::Crossref, 1, "Editorial", "10.5555/e1", "Ana, A", 2020)], vec![o(Fuente::PubMed, 1, "Editorial", "", "Beto, B", 2020)], vec![o(Fuente::OpenAlex, 1, "Introduction", "", "", 2020)], vec![o(Fuente::Doaj, 1, "Introduction", "", "", 2020)]]);
    assert_eq!(r.len(), 4);
    let r = f(vec![vec![o(Fuente::Crossref, 1, "Editorial", "10.5555/e1", "Ana, A", 2020)], vec![o(Fuente::PubMed, 1, "Editorial", "", "Ana, A", 2020)]]);
    assert_eq!(r.len(), 1, "con el mismo primer autor sí");
}

#[test]
fn dos_doi_distintos_no_se_unen_por_titulo() {
    let t = "Parte uno de un trabajo en dos partes sobre resiliencia";
    let r = f(vec![vec![o(Fuente::Crossref, 1, t, "10.5555/p1", "Sol, S", 2020), o(Fuente::Crossref, 2, t, "10.5555/p2", "Sol, S", 2020)]]);
    assert_eq!(r.len(), 2);
}

#[test]
fn transitividad() {
    let mut a = o(Fuente::PubMed, 1, "Primero", "", "Q, Q", 2020);
    a.ids.pmid = "7".into();
    let mut b = o(Fuente::EuropePmc, 1, "Segundo", "10.5555/t", "Q, Q", 2020);
    b.ids.pmid = "7".into();
    let c = o(Fuente::OpenAlex, 1, "Tercero", "10.5555/T", "Q, Q", 2020);
    let r = f(vec![vec![a], vec![b], vec![c]]);
    assert_eq!(r.len(), 1);
    assert_eq!(r[0].fuentes.len(), 3);
    assert_eq!(r[0].ids.pmid, "7");
}

#[test]
fn preprint_y_publicada_sin_id_comun_quedan_separados() {
    let t = "Un método nuevo para medir el sentido de la vida";
    let mut p = o(Fuente::Arxiv, 1, t, "", "Mar, M", 2023);
    p.preprint = true;
    p.ids.arxiv = "2301.00009".into();
    let r = f(vec![vec![p.clone()], vec![o(Fuente::Crossref, 1, t, "10.5555/pub", "Mar, M", 2023)]]);
    assert_eq!(r.len(), 2);
    let mut con_doi = p;
    con_doi.referencia.doi = "10.5555/PUB".into();
    con_doi.ids.doi = "10.5555/PUB".into();
    let r = f(vec![vec![con_doi], vec![o(Fuente::Crossref, 1, t, "10.5555/pub", "Mar, M", 2023)]]);
    assert_eq!(r.len(), 1, "con el arxiv:doi igual al DOI publicado se unen");
    assert!(!r[0].preprint);
}

#[test]
fn mezcla_de_campos_por_prioridad() {
    let mut oa = o(Fuente::OpenAlex, 1, "Título OA", "10.5555/m", "Uno, A", 2020);
    oa.referencia.resumen = "resumen OA".into();
    oa.citas = 100;
    oa.abierto = true;
    oa.pdf_url = "https://oa/pdf".into();
    let mut pm = o(Fuente::PubMed, 2, "Título PM", "10.5555/m", "Uno, A; Dos, B", 2020);
    pm.referencia.resumen = "resumen PM".into();
    pm.ids.pmid = "9".into();
    let mut ep = o(Fuente::EuropePmc, 3, "Título EP", "10.5555/m", "", 2020);
    ep.pdf_url = "https://ep/pdf".into();
    ep.citas = 80;
    let r = f(vec![vec![oa], vec![pm], vec![ep]]);
    assert_eq!(r.len(), 1);
    let x = &r[0];
    assert_eq!((x.referencia.titulo.as_str(), x.referencia.resumen.as_str(), x.referencia.autores.as_str()), ("Título PM", "resumen PM", "Uno, A; Dos, B"));
    assert_eq!((x.citas, x.abierto, x.pdf_url.as_str(), x.ids.pmid.as_str()), (100, true, "https://ep/pdf", "9"));
    assert_eq!(x.posiciones, vec![(Fuente::PubMed, 2), (Fuente::EuropePmc, 3), (Fuente::OpenAlex, 1)]);
    assert_eq!(x.estado_doi, EstadoDoi::SinComprobar, "ni Crossref ni DataCite la entregaron");
}

#[test]
fn orden_mejores_reproducible_y_retractada_al_final() {
    let mut malo = o(Fuente::OpenAlex, 1, "Retractada famosa", "10.5555/r", "A, A", 2000);
    malo.retractado = true;
    malo.citas = 5000;
    let en_dos = vec![o(Fuente::OpenAlex, 2, "En dos bases", "10.5555/d", "B, B", 2020), o(Fuente::Crossref, 1, "En dos bases", "10.5555/d", "B, B", 2020)];
    let sola = o(Fuente::Doaj, 1, "Solo en una base", "10.5555/s", "C, C", 2020);
    let a = f(vec![vec![malo.clone()], en_dos.clone(), vec![sola.clone()]]);
    let b = f(vec![vec![sola], en_dos, vec![malo]]);
    let titulos = |v: &Vec<ObraFusionada>| v.iter().map(|x| x.referencia.titulo.clone()).collect::<Vec<_>>();
    assert_eq!(titulos(&a), titulos(&b), "el orden no depende del orden de llegada");
    assert_eq!(titulos(&a), vec!["En dos bases", "Solo en una base", "Retractada famosa"]);
    let por_citas = fusionar(vec![vec![o(Fuente::OpenAlex, 1, "Poco citada", "10.5555/1", "A, A", 2020)], vec![{ let mut x = o(Fuente::OpenAlex, 2, "Muy citada", "10.5555/2", "B, B", 2010); x.citas = 900; x }]], Orden::Citas, 2026);
    assert_eq!(por_citas[0].referencia.titulo, "Muy citada");
}

#[test]
fn razon_legible() {
    let mut a = o(Fuente::OpenAlex, 1, "X", "10.5555/z", "A, A", 2021);
    a.citas = 228;
    a.abierto = true;
    let r = f(vec![vec![a], vec![o(Fuente::Crossref, 1, "X", "10.5555/z", "A, A", 2021)]]);
    assert_eq!(r[0].razon, "en 2 bases (Crossref, OpenAlex) · 38 citas/año · 2021 · acceso abierto");
    assert_eq!(r[0].estado_doi, EstadoDoi::Verificado, "Crossref la entregó");
}

#[test]
fn similitud_de_titulos() {
    assert!(similitud("Meaning in life: a review", "Meaning in life") >= 0.9, "el subtítulo no cuenta");
    assert!(similitud("Sentido de vida", "Sentído  de VIDA.") > 0.99);
    assert!(similitud("Efectos de la meditación", "Aprendizaje automático en finanzas") < 0.2);
    assert_eq!(similitud("", "algo"), 0.0);
}
