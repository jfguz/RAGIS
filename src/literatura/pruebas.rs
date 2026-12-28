use super::*;
use serde_json::json;

#[test]
fn openalex_a_obra() {
    let w = json!({"id": "https://openalex.org/W1", "doi": "https://doi.org/10.1037/0022-0167.53.1.80", "title": "The Meaning in Life Questionnaire",
        "publication_year": 2006, "type": "article", "cited_by_count": 5000,
        "authorships": [{"author": {"display_name": "Michael F. Steger"}}, {"author": {"display_name": "Patricia Frazier"}}],
        "primary_location": {"source": {"display_name": "Journal of Counseling Psychology"}},
        "open_access": {"is_oa": true, "oa_url": "https://x.org/a.pdf"},
        "biblio": {"volume": "53", "issue": "1", "first_page": "80", "last_page": "93"},
        "abstract_inverted_index": {"meaning": [1], "Measuring": [0], "life": [3], "in": [2]}});
    let o = obra_openalex(&w);
    assert_eq!(o.referencia.autores, "Steger, Michael F.; Frazier, Patricia");
    assert_eq!(o.referencia.doi, "10.1037/0022-0167.53.1.80");
    assert_eq!(o.referencia.resumen, "Measuring meaning in life");
    assert_eq!((o.referencia.paginas.as_str(), o.citas, o.abierto, o.url.as_str()), ("80-93", 5000, true, "https://x.org/a.pdf"));
}

#[test]
fn crossref_a_referencia() {
    let m = json!({"DOI": "10.22235/cp.v19i1.4063", "title": ["Sentido de vida en <i>mujeres</i>"], "type": "journal-article",
        "author": [{"given": "María José", "family": "Soler."}, {"name": "Grupo X"}], "container-title": ["Ciencias Psicológicas"],
        "published-online": {"date-parts": [[2025, 2, 14]]}, "abstract": "<jats:p>Objetivo: medir.</jats:p>", "volume": "19", "page": "1-15"});
    let r = referencia_crossref(&m);
    assert_eq!(r.titulo, "Sentido de vida en mujeres");
    assert_eq!(r.autores, "Soler, María José; Grupo X");
    // la revista registró la institución de cada persona como si firmara
    let p = |g: &str, f: &str| json!({"given": g, "family": f});
    let autores = |v: Value| referencia_crossref(&json!({"title": ["T"], "author": v})).autores;
    let casa = |n: &str| json!({"name": n});
    assert_eq!(autores(json!([casa("Consejo Nacional de Investigaciones"), p("María Elisa", "Di Marco"), casa("Argentina"), p("Andrés", "Gottfried"), casa("Pontificia Universidad Católica"), p("Hilda", "Difabio")])), "Di Marco, María Elisa; Gottfried, Andrés; Difabio, Hilda");
    assert_eq!(autores(json!([casa("Universidad de la República"), p("Ana", "Lamas")])), "Lamas, Ana");
    // un organismo que firma solo, o un grupo junto a varias personas, se quedan
    assert_eq!(autores(json!([casa("Universidad de la República")])), "Universidad de la República");
    assert_eq!(autores(json!([p("A", "Uno"), p("B", "Dos"), p("C", "Tres"), p("D", "Cuatro"), casa("Grupo A"), casa("Grupo B")])), "Uno, A; Dos, B; Tres, C; Cuatro, D; Grupo A; Grupo B");
    assert_eq!((r.anio, r.resumen.as_str(), r.revista.as_str()), (Some(2025), "Objetivo: medir.", "Ciencias Psicológicas"));
}
