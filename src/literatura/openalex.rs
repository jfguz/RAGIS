//! OpenAlex: búsqueda, obras relacionadas (referencias y citas) y aviso de retractación.
use super::http::{codificar, ErrorFuente, Fuentes, Pet};
use super::consulta::Consulta;
use super::{id_final, Cred, EstadoFuente, Fuente, Lista, ObraFuente, Orden, Peticion, ResFuente};
use serde_json::Value;

pub const SELECCION: &str = "id,doi,title,display_name,publication_year,authorships,primary_location,abstract_inverted_index,cited_by_count,open_access,type,biblio,is_retracted,language,is_paratext,ids,best_oa_location";

fn solo_digitos(s: &str) -> String {
    id_final(s).chars().filter(|c| c.is_ascii_digit()).collect()
}

/// Una obra de OpenAlex; `None` si no tiene título o es material accesorio (portadas, índices).
pub fn desde_json(w: &Value) -> Option<ObraFuente> {
    if w["is_paratext"].as_bool() == Some(true) {
        return None;
    }
    let o = super::obra_openalex(w);
    if o.referencia.titulo.is_empty() {
        return None;
    }
    let mut r = ObraFuente::nueva(Fuente::OpenAlex, o.referencia);
    r.ids.openalex = id_final(&o.openalex);
    r.ids.pmid = solo_digitos(w["ids"]["pmid"].as_str().unwrap_or(""));
    let pmc = w["ids"]["pmcid"].as_str().unwrap_or("");
    if !pmc.is_empty() {
        let n = solo_digitos(pmc);
        r.ids.pmcid = if n.is_empty() { String::new() } else { format!("PMC{n}") };
    }
    r.citas = o.citas;
    r.abierto = o.abierto;
    r.url = o.url;
    r.pdf_url = w["best_oa_location"]["pdf_url"].as_str().unwrap_or("").to_string();
    r.idioma = w["language"].as_str().unwrap_or("").to_string();
    r.retractado = w["is_retracted"].as_bool().unwrap_or(false);
    r.preprint = w["type"].as_str() == Some("preprint");
    Some(r)
}

/// Valor de un filtro de OpenAlex: la coma separa filtros y la barra alternativas.
fn valor(v: &str) -> String {
    v.replace([',', '|', '"'], " ").split_whitespace().collect::<Vec<_>>().join(" ")
}

fn filtros(p: &Peticion, c: &Consulta) -> Vec<String> {
    let mut f: Vec<String> = c.titulo.iter().map(|t| format!("title.search:{}", valor(t))).collect();
    f.extend(c.autor.iter().map(|a| format!("raw_author_name.search:{}", valor(a))));
    if let Some(d) = p.desde {
        f.push(format!("from_publication_date:{d}-01-01"));
    }
    if let Some(h) = p.hasta {
        f.push(format!("to_publication_date:{h}-12-31"));
    }
    if p.abierto {
        f.push("is_oa:true".into());
    }
    if !p.idiomas.is_empty() {
        f.push(format!("language:{}", p.idiomas.join("|")));
    }
    if !p.paises.is_empty() {
        f.push(super::regional::de_quien_firma(&p.paises));
    }
    match p.tipo.as_str() {
        "article" => f.push("type:article".into()),
        "review" => f.push("type:review".into()),
        _ => {}
    }
    f
}

pub fn pedido(f: &Fuentes, c: &Cred, p: &Peticion) -> Pet {
    let q = Consulta::leer(&p.q);
    let mut pet = Pet::nueva(Fuente::OpenAlex, format!("{}/works", f.urls.openalex))
        .param_si("search", &q.con_sintaxis())
        .param("per-page", p.por_fuente.clamp(1, 100).to_string())
        .param("page", p.pagina.clamp(1, 200).to_string())
        .param("select", SELECCION)
        .secreto("api_key", &c.openalex_clave)
        .vigencia(86_400);
    let fl = filtros(p, &q);
    if !fl.is_empty() {
        pet = pet.param("filter", fl.join(","));
    }
    match p.orden {
        Orden::Citas => pet = pet.param("sort", "cited_by_count:desc"),
        Orden::Recientes => pet = pet.param("sort", "publication_date:desc"),
        _ => {}
    }
    pet
}

/// Segunda lista para el orden «Mejores»: la misma búsqueda ordenada por citas. Solo se pide con clave propia de
/// OpenAlex (o con `RAGIS_OPENALEX_CITAS=1`): cada petición gasta cupo y sin clave el cupo diario es de unas 100 búsquedas.
pub fn pedir_lista_por_citas(c: &Cred) -> bool {
    !c.openalex_clave.is_empty() || std::env::var("RAGIS_OPENALEX_CITAS").map(|v| v == "1").unwrap_or(false)
}

pub fn pedido_citas(f: &Fuentes, c: &Cred, p: &Peticion) -> Pet {
    let mut pet = pedido(f, c, p);
    pet.params.retain(|(k, _)| k != "sort" && k != "page");
    pet.param("sort", "cited_by_count:desc")
}

/// La misma búsqueda solo entre las obras escritas en el idioma de la consulta (español o portugués), de la más citada
/// a la menos. OpenAlex es la única de las bases que sabe el idioma de cada obra: sin esta lista, los trabajos
/// fundamentales en español quedan tapados por los que solo coinciden en las palabras.
pub fn pedido_idioma(f: &Fuentes, c: &Cred, p: &Peticion, idioma: &str) -> Pet {
    let mut q = p.clone();
    q.idiomas = vec![idioma.to_string()];
    pedido_citas(f, c, &q)
}

pub async fn buscar_idioma(f: &Fuentes, c: &Cred, p: &Peticion, idioma: &str) -> Result<ResFuente, ErrorFuente> {
    pedir_lista(f, con_revista(f, c, p, pedido_idioma(f, c, p, idioma)).await?, p, 0, Lista::Idioma).await
}

/// `revista:` necesita el identificador de la revista en OpenAlex: se busca por su nombre (caché de 30 días).
async fn con_revista(f: &Fuentes, c: &Cred, p: &Peticion, pet: Pet) -> Result<Pet, ErrorFuente> {
    let q = Consulta::leer(&p.q);
    if q.revista.is_empty() {
        return Ok(pet);
    }
    let mut ids: Vec<String> = vec![];
    for nombre in &q.revista {
        let r = Pet::nueva(Fuente::OpenAlex, format!("{}/sources", f.urls.openalex)).param("search", valor(nombre)).param("per-page", "10").param("select", "id,display_name").secreto("api_key", &c.openalex_clave).vigencia(30 * 86_400);
        let v = f.pedir(&r).await?.json()?;
        let lista: Vec<(String, String)> = v["results"].as_array().into_iter().flatten().map(|x| (id_final(x["id"].as_str().unwrap_or("")), super::fusion::norm_titulo(x["display_name"].as_str().unwrap_or("")))).collect();
        let busco = super::fusion::norm_titulo(nombre);
        // si hay una que se llama exactamente así, solo esa
        let exactas: Vec<String> = lista.iter().filter(|(_, n)| *n == busco).map(|(i, _)| i.clone()).collect();
        ids.extend(if exactas.is_empty() { lista.into_iter().map(|(i, _)| i).collect() } else { exactas });
    }
    if ids.is_empty() {
        return Err(ErrorFuente::Respuesta(format!("no conoce la revista «{}»", q.revista.join("», «"))));
    }
    Ok(con_filtro(pet, &format!("primary_location.source.id:{}", ids.join("|"))))
}

fn con_filtro(mut pet: Pet, filtro: &str) -> Pet {
    match pet.params.iter_mut().find(|(k, _)| k == "filter") {
        Some((_, v)) => *v = format!("{v},{filtro}"),
        None => pet = pet.param("filter", filtro),
    }
    pet
}

/// La búsqueda con un filtro más (las colecciones de `regional`).
pub async fn buscar_con(f: &Fuentes, c: &Cred, p: &Peticion, filtro: &str) -> Result<ResFuente, ErrorFuente> {
    pedir_lista(f, con_filtro(con_revista(f, c, p, pedido(f, c, p)).await?, filtro), p, (p.pagina.max(1) - 1) * p.por_fuente as u32, Lista::Relevancia).await
}

/// Lo publicado en revistas de los países pedidos: muchas no dicen desde dónde firma cada quien.
pub async fn buscar_revistas_del_pais(f: &Fuentes, c: &Cred, p: &Peticion) -> Result<ResFuente, ErrorFuente> {
    let mut r = buscar_con(f, c, &Peticion { paises: vec![], ..p.clone() }, &super::regional::de_la_revista(&p.paises)).await?;
    r.obras.iter_mut().for_each(|o| o.lista = Lista::Pais);
    Ok(r)
}

async fn pedir_lista(f: &Fuentes, mut pet: Pet, p: &Peticion, desplazamiento: u32, lista: Lista) -> Result<ResFuente, ErrorFuente> {
    if p.sin_cache {
        pet.vigencia = 0;
    }
    let r = f.pedir(&pet).await?;
    let (total, mut obras) = convertir(&r.json()?, desplazamiento);
    obras.iter_mut().for_each(|o| o.lista = lista);
    let mut e = EstadoFuente::nuevo(Fuente::OpenAlex);
    e.total = total;
    e.recibidos = obras.len();
    e.consulta_enviada = pet.enviada();
    e.desde_cache = r.de_cache;
    Ok(ResFuente { estado: e, obras })
}

pub async fn buscar_citas(f: &Fuentes, c: &Cred, p: &Peticion) -> Result<ResFuente, ErrorFuente> {
    pedir_lista(f, con_revista(f, c, p, pedido_citas(f, c, p)).await?, p, super::crossref::DESPLAZAMIENTO_CITAS, Lista::Citas).await
}

pub fn convertir(v: &Value, desplazamiento: u32) -> (u64, Vec<ObraFuente>) {
    let total = v["meta"]["count"].as_u64().unwrap_or(0);
    let mut obras: Vec<ObraFuente> = v["results"].as_array().map(|a| a.iter().filter_map(desde_json).collect()).unwrap_or_default();
    for (i, o) in obras.iter_mut().enumerate() {
        o.puesto = desplazamiento + i as u32 + 1;
    }
    (total, obras)
}

pub async fn buscar(f: &Fuentes, c: &Cred, p: &Peticion) -> Result<ResFuente, ErrorFuente> {
    pedir_lista(f, con_revista(f, c, p, pedido(f, c, p)).await?, p, (p.pagina.max(1) - 1) * p.por_fuente as u32, Lista::Relevancia).await
}

/// Referencias de una obra (`citas = false`) o trabajos que la citan (`citas = true`).
/// Devuelve (total, obras de la página).
pub async fn relacionadas(f: &Fuentes, c: &Cred, doi: &str, citas: bool, pagina: u32) -> Result<(u64, Vec<ObraFuente>), ErrorFuente> {
    let ruta = format!("{}/works/doi:{}", f.urls.openalex, codificar(doi, true));
    let base = f.pedir(&Pet::nueva(Fuente::OpenAlex, ruta).param("select", "id,referenced_works").secreto("api_key", &c.openalex_clave).vigencia(7 * 86_400)).await?.json()?;
    let id = id_final(base["id"].as_str().unwrap_or(""));
    if id.is_empty() {
        return Err(ErrorFuente::NoEncontrado);
    }
    let lista = format!("{}/works", f.urls.openalex);
    if citas {
        let pet = Pet::nueva(Fuente::OpenAlex, lista)
            .param("filter", format!("cites:{id}"))
            .param("sort", "cited_by_count:desc")
            .param("per-page", "25")
            .param("page", pagina.clamp(1, 40).to_string())
            .param("select", SELECCION)
            .secreto("api_key", &c.openalex_clave)
            .vigencia(86_400);
        let v = f.pedir(&pet).await?.json()?;
        return Ok(convertir(&v, (pagina.max(1) - 1) * 25));
    }
    let ids: Vec<String> = base["referenced_works"].as_array().map(|a| a.iter().filter_map(|x| x.as_str()).map(id_final).collect()).unwrap_or_default();
    let total = ids.len() as u64;
    let desde = ((pagina.max(1) - 1) * 25) as usize;
    let trozo: Vec<&String> = ids.iter().skip(desde).take(25).collect();
    if trozo.is_empty() {
        return Ok((total, vec![]));
    }
    let pet = Pet::nueva(Fuente::OpenAlex, lista)
        .param("filter", format!("openalex:{}", trozo.iter().map(|s| s.as_str()).collect::<Vec<_>>().join("|")))
        .param("per-page", "25")
        .param("select", SELECCION)
        .secreto("api_key", &c.openalex_clave)
        .vigencia(7 * 86_400);
    let v = f.pedir(&pet).await?.json()?;
    let (_, mut obras) = convertir(&v, desde as u32);
    obras.sort_by_key(|o| std::cmp::Reverse(o.citas));
    Ok((total, obras))
}

/// ¿Está retractada según OpenAlex? `None` si OpenAlex no conoce el DOI.
pub async fn retractada(f: &Fuentes, c: &Cred, doi: &str) -> Result<Option<(bool, i64)>, ErrorFuente> {
    let ruta = format!("{}/works/doi:{}", f.urls.openalex, codificar(doi, true));
    match f.pedir(&Pet::nueva(Fuente::OpenAlex, ruta).param("select", "id,is_retracted,cited_by_count").secreto("api_key", &c.openalex_clave).vigencia(7 * 86_400)).await {
        Ok(r) => {
            let v = r.json()?;
            Ok(Some((v["is_retracted"].as_bool().unwrap_or(false), v["cited_by_count"].as_i64().unwrap_or(0))))
        }
        Err(ErrorFuente::NoEncontrado) => Ok(None),
        Err(e) => Err(e),
    }
}

#[cfg(test)]
mod pruebas {
    use super::*;
    use serde_json::json;

    pub fn muestra() -> Value {
        serde_json::from_str(include_str!("../../tests/datos/fuentes/openalex.json")).unwrap()
    }

    #[test]
    fn convierte_la_muestra() {
        let (total, obras) = convertir(&muestra(), 0);
        assert_eq!(total, 1234);
        assert_eq!(obras.len(), 2, "se descarta el material accesorio y el que no tiene título");
        let o = &obras[0];
        assert_eq!(o.referencia.titulo, "Sentido ficticio de la vida en la vejez");
        assert_eq!(o.referencia.autores, "Ejemplo, Ana; Muestra, Luis");
        assert_eq!((o.referencia.anio, o.referencia.doi.as_str(), o.referencia.revista.as_str()), (Some(2021), "10.5555/ragis.oa.1", "Revista Imaginaria de Prueba"));
        assert_eq!((o.ids.pmid.as_str(), o.ids.pmcid.as_str(), o.ids.openalex.as_str()), ("1234567", "PMC7654321", "W1001"));
        assert_eq!((o.citas, o.abierto, o.idioma.as_str(), o.retractado, o.puesto), (45, true, "es", false, 1));
        assert_eq!(o.pdf_url, "https://ejemplo.invalid/pdf/uno.pdf");
        assert!(obras[1].retractado, "is_retracted llega a la obra");
        assert_eq!(obras[1].puesto, 2);
        assert!(obras[0].referencia.resumen.starts_with("Texto inventado"));
    }

    #[test]
    fn la_lista_por_citas_solo_con_clave_o_por_orden_expreso() {
        assert!(!pedir_lista_por_citas(&Cred::default()) || std::env::var("RAGIS_OPENALEX_CITAS").is_ok());
        assert!(pedir_lista_por_citas(&Cred { openalex_clave: "k".into(), ..Default::default() }));
        let f = Fuentes::nuevo(super::super::http::Urls::desde_entorno(), super::super::cache::Cache::en_memoria(), 0.0).unwrap();
        let e = pedido_citas(&f, &Cred::default(), &Peticion { q: "a b".into(), pagina: 2, orden: Orden::Mejores, ..Default::default() }).enviada();
        assert!(e.contains("sort=cited_by_count%3Adesc") && !e.contains("&page="), "{e}");
    }

    #[test]
    fn arma_la_peticion_con_filtros_y_clave() {
        let f = Fuentes::nuevo(super::super::http::Urls::desde_entorno(), super::super::cache::Cache::en_memoria(), 0.0).unwrap();
        let c = Cred { openalex_clave: "CLAVE-SECRETA".into(), ..Default::default() };
        let p = Peticion { q: "meaning  in life".into(), desde: Some(2015), hasta: Some(2024), abierto: true, idiomas: vec!["es".into(), "pt".into()], tipo: "review".into(), orden: Orden::Citas, pagina: 2, ..Default::default() };
        let pet = pedido(&f, &c, &p);
        let e = pet.enviada();
        assert!(e.contains("search=meaning%20in%20life") && e.contains("page=2") && e.contains("sort=cited_by_count%3Adesc"), "{e}");
        assert!(e.contains("from_publication_date%3A2015-01-01") && e.contains("language%3Aes%7Cpt") && e.contains("type%3Areview") && e.contains("is_oa%3Atrue"), "{e}");
        assert!(!e.contains("CLAVE-SECRETA"), "la clave no entra en la cadena registrada");
        assert_eq!(pet.secretos, vec![("api_key".to_string(), "CLAVE-SECRETA".to_string())]);
        let _ = json!({});
    }
}
