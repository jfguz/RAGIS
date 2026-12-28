//! Bases bibliográficas simuladas para las pruebas (todas las obras son inventadas).
use super::*;

fn obra_oa(id: &str, doi: &str, titulo: &str, anio: i64, autor: &str, citas: i64, retractada: bool) -> Value {
    json!({"id": format!("https://openalex.org/{id}"), "doi": format!("https://doi.org/{doi}"), "title": titulo, "publication_year": anio,
           "authorships": [{"author": {"display_name": autor}}], "abstract_inverted_index": {"Meaning": [0], "matters": [1]}, "cited_by_count": citas,
           "open_access": {"is_oa": true}, "type": "article", "is_retracted": retractada, "language": "en", "ids": {}})
}

pub fn openalex_falso(dir: String) -> Router {
    Router::new()
        .route(
            "/works",
            get(|| async {
                Json(json!({"meta": {"count": 2}, "results": [
                    obra_oa("W9", "10.9/falso", "Meaning in life in older adults", 2020, "Ana Pérez", 3, false),
                    obra_oa("W10", "10.5555/retractado", "Estudio retractado inventado", 2015, "Luis Retractado", 50, true)]}))
            }),
        )
        .route(
            "/works/{*doi}",
            get(move |axum::extract::Path(doi): axum::extract::Path<String>| async move {
                let titulo = if doi.contains("cerrado") { "Closed paper" } else { "Meaning in life predicts wellbeing in older adults" };
                let mut v = json!({"id": "https://openalex.org/W9", "doi": format!("https://doi.org/{}", doi.trim_start_matches("doi:").trim_start_matches("https://doi.org/")), "title": titulo, "publication_year": 2021, "referenced_works": if doi.contains("sin-lista") { json!([]) } else { json!(["https://openalex.org/W10"]) }, "is_retracted": doi.contains("retractado"), "cited_by_count": 7,
                                   "open_access": {"is_oa": doi.contains("abierto")}, "best_oa_location": null, "locations": []});
                if doi.contains("abierto") {
                    v["best_oa_location"] = json!({"pdf_url": format!("{dir}/pdf/abierto.pdf")});
                }
                Json(v)
            }),
        )
}

pub fn crossref_falso() -> Router {
    let obra = |doi: &str, titulo: &str, anio: i64, autor: (&str, &str)| json!({"DOI": doi, "type": "journal-article", "title": [titulo], "issued": {"date-parts": [[anio]]},
        "author": [{"family": autor.0, "given": autor.1}], "container-title": ["Revista Imaginaria"], "is-referenced-by-count": 5});
    let lista = json!({"status": "ok", "message": {"total-results": 2, "items": [obra("10.9/FALSO", "Meaning in life in older adults", 2020, ("Pérez", "Ana")), obra("10.5555/solo-cr", "Solo en Crossref", 2019, ("Cruz", "Carla"))]}});
    Router::new().route("/works", get(move || async move { Json(lista.clone()) })).route(
        "/works/{*doi}",
        get(|axum::extract::Path(doi): axum::extract::Path<String>| async move {
            let doi = doi.to_lowercase();
            let (titulo, anio) = match doi.as_str() {
                "10.5555/real" => ("Obra real inventada sobre la resiliencia", 2018),
                "10.5555/retractado" => ("Estudio retractado inventado", 2015),
                "10.9/falso" => ("Meaning in life in older adults", 2020),
                "10.5555/sin-lista" => ("Obra cuyas referencias solo tiene Crossref", 2020),
                _ => return StatusCode::NOT_FOUND.into_response(),
            };
            let mut m = json!({"DOI": doi, "type": "journal-article", "title": [titulo], "issued": {"date-parts": [[anio]]}, "author": [{"family": "Real", "given": "Rosa"}], "container-title": ["Revista Imaginaria"]});
            if doi.contains("retractado") {
                m["updated-by"] = json!([{"DOI": "10.5555/aviso", "type": "retraction", "source": "retraction-watch", "updated": {"date-parts": [[2020, 1, 2]]}}]);
            }
            if doi.contains("sin-lista") {
                m["reference"] = json!([{"key": "1", "DOI": "10.5555/SOLO-CR"}, {"key": "2", "unstructured": "Ejemplo, A. (2010). Un libro inventado sobre la vida. Editorial Imaginaria."}, {"key": "3"}]);
            }
            Json(json!({"status": "ok", "message": m})).into_response()
        }),
    )
}

pub fn pubmed_falso() -> Router {
    Router::new()
        .route("/esearch.fcgi", get(|| async { Json(json!({"esearchresult": {"count": "2", "idlist": ["11", "12"], "querytranslation": "(\"meaning\"[All Fields])"}})) }))
        .route(
            "/esummary.fcgi",
            get(|| async {
                Json(json!({"result": {"uids": ["11", "12"],
                    "11": {"title": "Meaning in life in older adults.", "pubdate": "2020", "fulljournalname": "Revista Imaginaria", "authors": [{"name": "Pérez A", "authtype": "Author"}], "lang": ["eng"],
                           "articleids": [{"idtype": "doi", "value": "10.9/falso"}, {"idtype": "pmc", "value": "PMC11"}]},
                    "12": {"title": "Solo en PubMed.", "pubdate": "2021", "fulljournalname": "Revista Imaginaria", "authors": [{"name": "Gómez B", "authtype": "Author"}], "lang": ["spa"],
                           "articleids": [{"idtype": "doi", "value": "10.5555/solo-pm"}]}}}))
            }),
        )
        .route("/efetch.fcgi", get(|| async { "<PubmedArticleSet><PubmedArticle><PMID>11</PMID><AbstractText>Resumen inventado de PubMed.</AbstractText></PubmedArticle></PubmedArticleSet>" }))
}

pub fn europepmc_falso(dir: String) -> Router {
    Router::new().route(
        "/search",
        get(move |Query(q): Query<std::collections::HashMap<String, String>>| {
            let dir = dir.clone();
            async move {
                let consulta = q.get("query").cloned().unwrap_or_default();
                if consulta.contains("DOI:") {
                    if consulta.contains("epmc-libre") {
                        return Json(json!({"hitCount": 1, "resultList": {"result": [{"id": "5", "source": "MED", "pmid": "5", "pmcid": "PMC5", "title": "Meaning in life predicts wellbeing in older adults", "isOpenAccess": "Y",
                            "fullTextUrlList": {"fullTextUrl": [{"documentStyle": "pdf", "availabilityCode": "OA", "url": format!("{dir}/pdf/abierto.pdf")}]}}]}}));
                    }
                    return Json(json!({"hitCount": 0, "resultList": {"result": []}}));
                }
                Json(json!({"hitCount": 2, "resultList": {"result": [
                    {"id": "11", "source": "MED", "pmid": "11", "doi": "10.9/falso", "title": "Meaning in life in older adults", "pubYear": "2020", "authorString": "Pérez A.", "isOpenAccess": "Y", "citedByCount": 9},
                    {"id": "13", "source": "MED", "pmid": "13", "doi": "10.5555/solo-ep", "title": "Solo en Europe PMC", "abstractText": "Se siguió durante diez años a una muestra inventada. Tener un propósito en la vida protege a las personas mayores frente a varios problemas de salud, según este resumen que nadie ha publicado y que solo existe para probar el programa con un texto de tamaño normal.", "pubYear": "2022", "authorString": "Díaz C.", "isOpenAccess": "N", "citedByCount": 1},
                    {"id": "14", "source": "MED", "pmid": "14", "doi": "10.5555/noexiste-ep", "title": "Obra con un DOI que no existe", "pubYear": "2021", "authorString": "Mora E.", "isOpenAccess": "N", "citedByCount": 0}]}}))
            }
        }),
    )
}

pub fn doaj_falso() -> Router {
    Router::new().route("/search/articles/{q}", get(|| async { Json(json!({"total": 1, "results": [{"bibjson": {"title": "Solo en DOAJ", "year": "2018", "author": [{"name": "Eva Mora"}], "identifier": [{"type": "doi", "id": "10.5555/solo-dj"}], "journal": {"title": "Revista Abierta"}}}]})) }))
}

/// Scopus y Web of Science: solo responden con su clave en la cabecera; nunca debe llegar en la dirección.
pub fn cerradas_falsas() -> Router {
    use axum::http::{HeaderMap, Uri};
    let con = |cabecera: &'static str, muestra: &'static str| {
        get(move |h: HeaderMap, u: Uri| async move {
            assert!(!u.to_string().contains("CLAVE"), "la clave iba en la dirección: {u}");
            match h.get(cabecera).and_then(|v| v.to_str().ok()) {
                Some("CLAVE-BUENA") => Json(serde_json::from_str::<Value>(muestra).unwrap()).into_response(),
                Some("CLAVE-SIN-PERMISO") => StatusCode::FORBIDDEN.into_response(),
                Some("CLAVE-SALTO") => (StatusCode::FOUND, [("location", "/robo")]).into_response(),
                _ => StatusCode::UNAUTHORIZED.into_response(),
            }
        })
    };
    Router::new()
        .route("/sc/content/search/scopus", con("x-els-apikey", include_str!("../datos/fuentes/scopus.json")))
        .route("/ws/documents", con("x-apikey", include_str!("../datos/fuentes/wos.json")))
}

/// Un solo libro: el de ISBN 9780807014295.
pub async fn openlibrary_falsa(axum::extract::Query(q): axum::extract::Query<std::collections::HashMap<String, String>>) -> Json<Value> {
    Json(if q["isbn"] == "9780807014295" {
        json!({"numFound": 1, "docs": [{"key": "/works/OL1W", "author_name": ["Vera Ejemplo"], "editions": {"docs": [{"key": "/books/OL1M", "title": "El libro inventado del sentido", "publisher": ["Editorial Inventada"], "publish_date": ["2007"], "isbn": ["9780807014295"], "language": ["spa"]}]}}]})
    } else {
        json!({"numFound": 0, "docs": []})
    })
}

pub fn datacite_falso() -> Router {
    Router::new().route("/dois", get(|| async { Json(json!({"meta": {"total": 0}, "data": []})) })).route(
        "/dois/{*doi}",
        get(|axum::extract::Path(doi): axum::extract::Path<String>| async move {
            if doi.contains("dc") {
                Json(json!({"data": {"attributes": {"doi": doi, "titles": [{"title": "Tesis inventada en DataCite"}], "creators": [{"name": "Zoe Tesis"}], "publicationYear": 2012, "types": {"resourceTypeGeneral": "Dissertation"}}}})).into_response()
            } else {
                StatusCode::NOT_FOUND.into_response()
            }
        }),
    )
}

pub fn doiorg_falso() -> Router {
    Router::new()
        .route(
            "/ra/{*lista}",
            get(|axum::extract::Path(lista): axum::extract::Path<String>| async move {
                let v: Vec<Value> = lista
                    .split(',')
                    .map(|d| {
                        let d = d.to_string();
                        if d.contains("noexiste") || d.contains("no-existe") || d.contains("sinforma") {
                            json!({"DOI": d, "status": "DOI does not exist"})
                        } else if d.contains("-dc") {
                            json!({"DOI": d, "RA": "DataCite"})
                        } else if d.contains("-otra") {
                            json!({"DOI": d, "RA": "mEDRA"})
                        } else {
                            json!({"DOI": d, "RA": "Crossref"})
                        }
                    })
                    .collect();
                Json(v)
            }),
        )
        .route(
            "/api/handles/{*doi}",
            get(|axum::extract::Path(doi): axum::extract::Path<String>| async move {
                if doi.contains("noexiste") || doi.contains("no-existe") { (StatusCode::NOT_FOUND, Json(json!({"responseCode": 100}))).into_response() } else { Json(json!({"responseCode": 1})).into_response() }
            }),
        )
}

