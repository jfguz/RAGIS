//! Pruebas EN VIVO contra las bases reales. Solo se ejecutan con `RAGIS_PRUEBAS_RED=1` (sin eso se omiten):
//!   RAGIS_PRUEBAS_RED=1 cargo test --test red -- --test-threads=1
//! No guardan resúmenes ni textos: solo comprueban que cada servicio responde y que RAGIS entiende lo que devuelve.
use rust_ragis::literatura::{self, crossref, http::*, verificar, Cred, EstadoDoi, Fuente, Peticion};

fn activa() -> bool {
    if std::env::var("RAGIS_PRUEBAS_RED").ok().as_deref() != Some("1") {
        eprintln!("omitida: sin RAGIS_PRUEBAS_RED=1");
        return false;
    }
    true
}

fn fuentes() -> Fuentes {
    Fuentes::nuevo(Urls::desde_entorno(), literatura::cache::Cache::en_memoria(), 1.0).unwrap()
}

fn peticion(q: &str) -> Peticion {
    Peticion { q: q.into(), por_fuente: 10, sin_cache: true, ..Default::default() }
}

async fn buscar_en(fu: Fuente) {
    let f = fuentes();
    let (e, obras) = literatura::consultar(&f, &Cred::default(), &peticion("meaning in life"), fu, None).await;
    // un 429 o una caída del servicio no es un fallo de RAGIS: se repite una vez tras una pausa
    let (e, obras) = if e.estado != "ok" {
        tokio::time::sleep(std::time::Duration::from_secs(8)).await;
        literatura::consultar(&f, &Cred::default(), &peticion("meaning in life"), fu, None).await
    } else {
        (e, obras)
    };
    if fu == Fuente::Arxiv && e.estado != "ok" {
        // arXiv limita o tarda de más con frecuencia (1 petición cada 3 s y caídas): se anota y no se da por fallo de RAGIS
        eprintln!("arXiv no disponible ahora: {} ({})", e.estado, e.mensaje);
        return;
    }
    assert_eq!(e.estado, "ok", "{}: {}", fu.nombre(), e.mensaje);
    assert!(e.total > 100, "{}: total {}", fu.nombre(), e.total);
    assert!(!obras.is_empty(), "{} no devolvió obras", fu.nombre());
    for o in &obras {
        assert!(!o.referencia.titulo.is_empty());
        assert!(o.puesto >= 1);
        assert!(o.referencia.doi.is_empty() || o.referencia.doi.starts_with("10."), "DOI raro: {}", o.referencia.doi);
    }
    assert!(obras.iter().any(|o| !o.referencia.autores.is_empty()), "{}: ninguna obra con autores", fu.nombre());
    eprintln!("{}: {} resultados en total, {} recibidos en {} ms", fu.nombre(), e.total, obras.len(), e.ms);
}

#[tokio::test]
async fn openalex() {
    if activa() {
        buscar_en(Fuente::OpenAlex).await;
    }
}

#[tokio::test]
async fn crossref_busqueda() {
    if activa() {
        buscar_en(Fuente::Crossref).await;
    }
}

#[tokio::test]
async fn pubmed() {
    if activa() {
        buscar_en(Fuente::PubMed).await;
        let f = fuentes();
        let (e, obras) = literatura::consultar(&f, &Cred::default(), &peticion("meaning in life older adults"), Fuente::PubMed, None).await;
        assert!(e.consulta_traducida.contains("MeSH"), "PubMed debe devolver su traducción MeSH: {}", e.consulta_traducida);
        assert!(obras.iter().any(|o| !o.referencia.resumen.is_empty()), "efetch debe traer resúmenes");
    }
}

#[tokio::test]
async fn europepmc() {
    if activa() {
        buscar_en(Fuente::EuropePmc).await;
    }
}

#[tokio::test]
async fn doaj() {
    if activa() {
        buscar_en(Fuente::Doaj).await;
    }
}

#[tokio::test]
async fn arxiv() {
    if activa() {
        buscar_en(Fuente::Arxiv).await;
    }
}

#[tokio::test]
async fn datacite() {
    if activa() {
        buscar_en(Fuente::DataCite).await;
    }
}

#[tokio::test]
async fn doi_org_real_e_inventado() {
    if activa() {
        let f = fuentes();
        let falso = format!("10.5555/ragis-no-existe-{}", rust_ragis::util::unico());
        let r = verificar::existen(&f, &["10.1037/0022-0167.53.1.80".to_string(), falso.clone(), "10.83197/3163".to_string(), "10.99999/prefijo-inexistente".to_string()]).await;
        assert_eq!(r["10.1037/0022-0167.53.1.80"], Ok(verificar::Existe::Si("Crossref".into())));
        assert_eq!(r[&falso], Ok(verificar::Existe::No));
        assert_eq!(r["10.83197/3163"], Ok(verificar::Existe::Si("DataCite".into())));
        assert_eq!(r["10.99999/prefijo-inexistente"], Ok(verificar::Existe::No));
    }
}

#[tokio::test]
async fn verificacion_completa_de_un_doi_real() {
    if activa() {
        let f = fuentes();
        let ref_ok = rust_ragis::formatos::Referencia { titulo: "The Meaning in Life Questionnaire: Assessing the presence of and search for meaning in life".into(), autores: "Steger, M. F.".into(), anio: Some(2006), doi: "10.1037/0022-0167.53.1.80".into(), ..Default::default() };
        let mut otra = ref_ok.clone();
        otra.titulo = "Aprendizaje automático aplicado a la predicción del clima regional".into();
        let r = verificar::verificar(&f, &Cred::default(), &[verificar::Entrada { doi: ref_ok.doi.clone(), referencia: Some(ref_ok) }, verificar::Entrada { doi: otra.doi.clone(), referencia: Some(otra) }], &|_, _| {}).await;
        assert_eq!(r[0].estado, EstadoDoi::Verificado, "{:?}", r[0]);
        assert_eq!(r[1].estado, EstadoDoi::Discrepante, "{:?}", r[1]);
    }
}

#[tokio::test]
async fn retractacion_por_crossref_y_openalex() {
    if activa() {
        let f = fuentes();
        let doi = "10.1016/s0140-6736(97)11096-0"; // artículo retractado (caso muy conocido)
        let o = crossref::obra(&f, &Cred::default(), doi).await.unwrap();
        assert!(o.retractado, "Crossref debe marcarlo: {:?}", o.avisos);
        assert!(o.avisos.iter().any(|a| a.tipo == "retraction"));
        let oa = literatura::openalex::retractada(&f, &Cred::default(), doi).await.unwrap();
        assert_eq!(oa.map(|x| x.0), Some(true), "OpenAlex debe marcarlo");
        let r = verificar::verificar(&f, &Cred::default(), &[verificar::Entrada { doi: doi.into(), referencia: None }], &|_, _| {}).await;
        assert!(r[0].retractado && r[0].estado == EstadoDoi::Verificado);
    }
}

#[tokio::test]
async fn busqueda_fusionada_en_todas_las_bases() {
    if activa() {
        let f = fuentes();
        let mut p = peticion("meaning in life older adults");
        p.fuentes = Fuente::TODAS.iter().copied().filter(|f| f.por_defecto()).collect();
        let s = literatura::buscar_en_todas(&f, &Cred::default(), &p, literatura::Con::nada()).await;
        let ok = s.estados.iter().filter(|e| e.estado == "ok").count();
        assert!(ok >= 2, "responden pocas bases: {:?}", s.estados.iter().map(|e| (e.nombre, &e.estado, &e.mensaje)).collect::<Vec<_>>());
        let dois: Vec<&str> = s.obras.iter().map(|o| o.referencia.doi.as_str()).filter(|d| !d.is_empty()).collect();
        let mut u = dois.clone();
        u.sort();
        u.dedup();
        assert_eq!(dois.len(), u.len(), "DOI repetidos tras la fusión");
        let suma: usize = s.estados.iter().map(|e| e.recibidos).sum();
        assert!(s.obras.len() < suma, "debe haber duplicados entre bases: {} obras de {suma} recibidas", s.obras.len());
        assert!(s.obras.iter().any(|o| o.fuentes.len() >= 2));
    }
}
