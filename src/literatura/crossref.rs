//! Crossref: búsqueda por referencia y ficha de un DOI, con los avisos de retractación y corrección
//! (Crossref incorpora la base de Retraction Watch en el campo `updated-by`).
use super::http::{codificar, ErrorFuente, Fuentes, Pet};
use super::consulta::Consulta;
use super::{AvisoEditorial, Cred, EstadoFuente, Fuente, Lista, ObraFuente, Orden, Peticion, ResFuente};
use serde_json::Value;

pub const SELECCION: &str = "DOI,title,author,issued,published-print,published-online,container-title,type,volume,issue,page,is-referenced-by-count,abstract,link,license,updated-by,subtitle";

/// Tipos de Crossref que son trabajos que se citan (se descartan componentes, revisiones por pares, subvenciones…).
fn tipo_util(t: &str, preprints: bool) -> bool {
    matches!(t, "journal-article" | "book" | "book-chapter" | "monograph" | "edited-book" | "reference-book" | "proceedings-article" | "dissertation" | "report") || (preprints && t == "posted-content")
}

/// «retraction», «withdrawal», «expression_of_concern» o «correction» a partir de `updated-by` / `update-to`.
pub fn avisos_de(m: &Value) -> Vec<AvisoEditorial> {
    let mut v = vec![];
    for x in m["updated-by"].as_array().into_iter().flatten() {
        let tipo = x["type"].as_str().unwrap_or("").to_lowercase().replace([' ', '-'], "_");
        let tipo = match tipo.as_str() {
            "retraction" | "withdrawal" | "expression_of_concern" => tipo,
            _ => "correction".to_string(),
        };
        let fecha = x["updated"]["date-parts"][0].as_array().map(|p| p.iter().filter_map(|n| n.as_i64()).map(|n| n.to_string()).collect::<Vec<_>>().join("-")).unwrap_or_default();
        v.push(AvisoEditorial { tipo, doi_aviso: crate::texto::limpiar_doi(x["DOI"].as_str().unwrap_or("")), fecha, fuente: x["source"].as_str().unwrap_or("crossref").to_string() });
    }
    v
}

pub fn desde_json(m: &Value, preprints: bool) -> Option<ObraFuente> {
    if !tipo_util(m["type"].as_str().unwrap_or(""), preprints) {
        return None;
    }
    let r = super::referencia_crossref(m);
    if r.titulo.is_empty() {
        return None;
    }
    let mut o = ObraFuente::nueva(Fuente::Crossref, r);
    o.citas = m["is-referenced-by-count"].as_i64().unwrap_or(0);
    o.avisos = avisos_de(m);
    o.retractado = o.avisos.iter().any(|a| a.tipo == "retraction" || a.tipo == "withdrawal");
    o.preprint = m["type"].as_str() == Some("posted-content");
    if !o.referencia.doi.is_empty() {
        o.url = crate::formatos::enlace_doi(&o.referencia.doi);
    }
    Some(o)
}

pub fn pedido(f: &Fuentes, c: &Cred, p: &Peticion) -> Pet {
    let mut filtros = vec![];
    if let Some(d) = p.desde {
        filtros.push(format!("from-pub-date:{d}"));
    }
    if let Some(h) = p.hasta {
        filtros.push(format!("until-pub-date:{h}"));
    }
    if p.tipo == "article" {
        filtros.push("type:journal-article".into());
    }
    let n = p.por_fuente.clamp(1, 100);
    // Crossref no entiende comillas ni operadores: se le mandan las palabras y lo pedido se comprueba después
    let q = Consulta::leer(&p.q);
    let mut pet = Pet::nueva(Fuente::Crossref, format!("{}/works", f.urls.crossref))
        .param_si("query.bibliographic", &q.plana())
        .param_si("query.author", &q.autor.join(" "))
        .param_si("query.title", &q.titulo.join(" "))
        .param_si("query.container-title", &q.revista.join(" "))
        .param("rows", n.to_string())
        .param("offset", ((p.pagina.max(1) - 1) as usize * n).to_string())
        .param("select", SELECCION)
        .secreto("mailto", &c.correo)
        .vigencia(86_400);
    if !filtros.is_empty() {
        pet = pet.param("filter", filtros.join(","));
    }
    match p.orden {
        Orden::Citas => pet = pet.param("sort", "is-referenced-by-count").param("order", "desc"),
        Orden::Recientes => pet = pet.param("sort", "published").param("order", "desc"),
        _ => {}
    }
    // con correo de contacto Crossref da más peticiones por segundo
    if c.correo.is_empty() {
        pet.intervalo_ms = 1000;
    }
    pet
}

/// Segunda lista para el orden «Mejores»: la misma búsqueda ordenada por citas. Las obras fundamentales de un tema
/// rara vez están entre las 25 primeras por relevancia, pero sí entre las más citadas que encajan con la consulta.
pub fn pedido_citas(f: &Fuentes, c: &Cred, p: &Peticion) -> Pet {
    let mut pet = pedido(f, c, p).param("sort", "is-referenced-by-count").param("order", "desc");
    pet.params.retain(|(k, _)| k != "offset");
    pet
}

/// Posiciones de la lista por citas: empiezan en 31, para que pesen menos que las de la lista por relevancia.
pub const DESPLAZAMIENTO_CITAS: u32 = 30;

pub async fn buscar_citas(f: &Fuentes, c: &Cred, p: &Peticion) -> Result<ResFuente, ErrorFuente> {
    let mut pet = pedido_citas(f, c, p);
    if p.sin_cache {
        pet.vigencia = 0;
    }
    let r = f.pedir(&pet).await?;
    let (total, mut obras) = convertir(&r.json()?, p.preprints, DESPLAZAMIENTO_CITAS);
    obras.iter_mut().for_each(|o| o.lista = Lista::Citas);
    let mut e = EstadoFuente::nuevo(Fuente::Crossref);
    e.total = total;
    e.recibidos = obras.len();
    e.consulta_enviada = pet.enviada();
    e.desde_cache = r.de_cache;
    Ok(ResFuente { estado: e, obras })
}

pub fn convertir(v: &Value, preprints: bool, desplazamiento: u32) -> (u64, Vec<ObraFuente>) {
    let total = v["message"]["total-results"].as_u64().unwrap_or(0);
    let mut obras: Vec<ObraFuente> = v["message"]["items"].as_array().map(|a| a.iter().filter_map(|m| desde_json(m, preprints)).collect()).unwrap_or_default();
    for (i, o) in obras.iter_mut().enumerate() {
        o.puesto = desplazamiento + i as u32 + 1;
    }
    (total, obras)
}

pub async fn buscar(f: &Fuentes, c: &Cred, p: &Peticion) -> Result<ResFuente, ErrorFuente> {
    let mut pet = pedido(f, c, p);
    if p.sin_cache {
        pet.vigencia = 0;
    }
    let r = f.pedir(&pet).await?;
    let (total, obras) = convertir(&r.json()?, p.preprints, (p.pagina.max(1) - 1) * p.por_fuente as u32);
    let mut e = EstadoFuente::nuevo(Fuente::Crossref);
    e.total = total;
    e.recibidos = obras.len();
    e.consulta_enviada = pet.enviada();
    e.desde_cache = r.de_cache;
    Ok(ResFuente { estado: e, obras })
}

/// Ficha completa de un DOI de Crossref (con avisos editoriales).
pub async fn obra(f: &Fuentes, c: &Cred, doi: &str) -> Result<ObraFuente, ErrorFuente> {
    let url = format!("{}/works/{}", f.urls.crossref, codificar(doi, true));
    let v = f.pedir(&Pet::nueva(Fuente::Crossref, url).secreto("mailto", &c.correo).vigencia(30 * 86_400)).await?.json()?;
    let m = &v["message"];
    let r = super::referencia_crossref(m);
    if r.titulo.is_empty() {
        return Err(ErrorFuente::Respuesta("la ficha no trae título".into()));
    }
    let mut o = ObraFuente::nueva(Fuente::Crossref, r);
    o.citas = m["is-referenced-by-count"].as_i64().unwrap_or(0);
    o.avisos = avisos_de(m);
    o.retractado = o.avisos.iter().any(|a| a.tipo == "retraction" || a.tipo == "withdrawal");
    o.url = crate::formatos::enlace_doi(doi);
    Ok(o)
}

/// Lo que Crossref sabe de una obra que dio otra base.
pub struct DeCrossref {
    pub doi: String,
    pub avisos: Vec<AvisoEditorial>,
    pub citas: i64,
    pub titulo: String,
    /// Con el apellido aparte, como lo registró la revista.
    pub autores: String,
}

/// Avisos editoriales, citas y autores de hasta 40 DOI en una sola petición (los que Crossref no conoce no vuelven).
pub async fn completar(f: &Fuentes, c: &Cred, dois: &[String]) -> Result<Vec<DeCrossref>, ErrorFuente> {
    let dois: Vec<String> = dois.iter().filter(|d| !d.contains(',')).take(40).map(|d| format!("doi:{}", codificar(d, true))).collect();
    if dois.is_empty() {
        return Ok(vec![]);
    }
    let url = format!("{}/works?rows=40&filter={}", f.urls.crossref, dois.join(","));
    let v = f.pedir(&Pet::nueva(Fuente::Crossref, url).secreto("mailto", &c.correo).vigencia(7 * 86_400)).await?.json()?;
    let de = |m: &Value| {
        let r = super::referencia_crossref(m);
        DeCrossref { doi: r.doi, avisos: avisos_de(m), citas: m["is-referenced-by-count"].as_i64().unwrap_or(0), titulo: r.titulo, autores: r.autores }
    };
    Ok(v["message"]["items"].as_array().into_iter().flatten().map(de).collect())
}

/// Una entrada de la lista de referencias de Crossref: con campos sueltos o con la cita entera en un texto.
fn referencia_citada(r: &Value) -> Option<ObraFuente> {
    let s = |k: &str| r[k].as_str().unwrap_or("").trim().to_string();
    let doi = crate::texto::limpiar_doi(&s("DOI"));
    let suelta = s("unstructured");
    let titulo = [s("article-title"), s("volume-title"), super::verificar::titulo_apa(&suelta).unwrap_or_default(), suelta.chars().take(200).collect(), s("series-title"), s("journal-title")].into_iter().find(|t| !t.is_empty());
    if titulo.is_none() && doi.is_empty() {
        return None;
    }
    let referencia = super::Referencia {
        titulo: titulo.unwrap_or_default(),
        autores: s("author"),
        anio: s("year").chars().take(4).collect::<String>().parse().ok(),
        revista: s("journal-title"),
        volumen: s("volume"),
        paginas: s("first-page"),
        doi,
        tipo: "article".into(),
        ..Default::default()
    };
    let mut o = ObraFuente::nueva(Fuente::Crossref, referencia);
    if !o.referencia.doi.is_empty() {
        o.url = crate::formatos::enlace_doi(&o.referencia.doi);
    }
    Some(o)
}

/// La lista de referencias completa de una obra, tal como la depositó su editorial. Nada si Crossref no conoce el DOI.
pub async fn lista_citada(f: &Fuentes, c: &Cred, doi: &str) -> Result<Option<Vec<crate::mapa::citas::Citada>>, ErrorFuente> {
    let url = format!("{}/works/{}", f.urls.crossref, codificar(doi, true));
    let r = match f.pedir(&Pet::nueva(Fuente::Crossref, url).secreto("mailto", &c.correo).vigencia(30 * 86_400)).await {
        Ok(r) => r.json()?,
        Err(ErrorFuente::NoEncontrado) => return Ok(None),
        Err(e) => return Err(e),
    };
    let s = |r: &Value, k: &str| r[k].as_str().unwrap_or("").split_whitespace().collect::<Vec<_>>().join(" ");
    let v = r["message"]["reference"].as_array().into_iter().flatten().map(|r| {
        let texto = s(r, "unstructured");
        let titulo = [s(r, "article-title"), s(r, "volume-title"), super::verificar::titulo_apa(&texto).unwrap_or_default()].into_iter().find(|t| !t.is_empty()).unwrap_or_default();
        crate::mapa::citas::Citada {
            doi: crate::texto::limpiar_doi(&s(r, "DOI")).to_lowercase(),
            titulo,
            autor: s(r, "author"),
            anio: s(r, "year").chars().take(4).collect::<String>().parse().ok(),
            revista: s(r, "journal-title"),
            texto,
        }
    });
    Ok(Some(v.collect()))
}

/// Los datos de varias obras (hasta 25) en una sola petición.
pub async fn varios(f: &Fuentes, c: &Cred, dois: &[String]) -> Result<Vec<ObraFuente>, ErrorFuente> {
    let filtro: Vec<String> = dois.iter().take(25).map(|d| format!("doi:{}", codificar(d, true))).collect();
    let url = format!("{}/works?rows=25&filter={}", f.urls.crossref, filtro.join(","));
    let v = f.pedir(&Pet::nueva(Fuente::Crossref, url).param("select", SELECCION).secreto("mailto", &c.correo).vigencia(30 * 86_400)).await?.json()?;
    Ok(convertir(&v, true, 0).1)
}

/// Lo que cita una obra, según la lista que su editorial depositó en Crossref: (total, obras de la página). A las que
/// llevan DOI se les completan los datos con una sola petición más.
pub async fn referencias(f: &Fuentes, c: &Cred, doi: &str, pagina: u32) -> Result<(u64, Vec<ObraFuente>), ErrorFuente> {
    let url = format!("{}/works/{}", f.urls.crossref, codificar(doi, true));
    let v = f.pedir(&Pet::nueva(Fuente::Crossref, url).secreto("mailto", &c.correo).vigencia(30 * 86_400)).await?.json()?;
    let todas: Vec<ObraFuente> = v["message"]["reference"].as_array().into_iter().flatten().filter_map(referencia_citada).collect();
    let total = todas.len() as u64;
    let mut obras: Vec<ObraFuente> = todas.into_iter().skip((pagina.max(1) as usize - 1) * 25).take(25).collect();
    let dois: Vec<String> = obras.iter().map(|o| &o.referencia.doi).filter(|d| !d.is_empty() && !d.contains(',')).map(|d| format!("doi:{}", codificar(d, true))).collect();
    if !dois.is_empty() {
        let url = format!("{}/works?rows=25&filter={}", f.urls.crossref, dois.join(","));
        // si esta segunda petición falla, queda lo que puso la editorial
        if let Ok(Ok(v)) = f.pedir(&Pet::nueva(Fuente::Crossref, url).param("select", SELECCION).secreto("mailto", &c.correo).vigencia(30 * 86_400)).await.map(|r| r.json()) {
            let (_, completas) = convertir(&v, true, 0);
            for o in obras.iter_mut() {
                if let Some(x) = completas.iter().find(|x| !x.referencia.doi.is_empty() && x.referencia.doi == o.referencia.doi) {
                    *o = x.clone();
                }
            }
        }
    }
    obras.retain(|o| !o.referencia.titulo.is_empty());
    for (i, o) in obras.iter_mut().enumerate() {
        o.puesto = (pagina.max(1) - 1) * 25 + i as u32 + 1;
    }
    Ok((total, obras))
}

#[cfg(test)]
mod pruebas {
    use super::*;

    fn muestra() -> Value {
        serde_json::from_str(include_str!("../../tests/datos/fuentes/crossref.json")).unwrap()
    }

    #[test]
    fn convierte_y_descarta_ruido() {
        let (total, obras) = convertir(&muestra(), false, 0);
        assert_eq!(total, 5000);
        assert_eq!(obras.len(), 2, "se quitan el componente, el sin título y el preprint");
        let o = &obras[0];
        assert_eq!(o.referencia.titulo, "Estudio inventado sobre el sentido de la vida");
        assert_eq!(o.referencia.autores, "Ficticio, Pedro; Prueba, Marta");
        assert_eq!((o.referencia.anio, o.referencia.doi.as_str(), o.citas, o.puesto), (Some(2018), "10.5555/ragis.cr.1", 77, 1));
        assert_eq!(o.referencia.revista, "Revista Imaginaria de Prueba");
        assert!(o.referencia.resumen.starts_with("Resumen inventado") && !o.referencia.resumen.contains('<'));
        assert_eq!(o.url, "https://doi.org/10.5555/ragis.cr.1");
        assert!(!o.retractado);
        let (_, con_pre) = convertir(&muestra(), true, 0);
        assert_eq!(con_pre.len(), 3);
        assert!(con_pre[2].preprint);
    }

    #[test]
    fn avisos_editoriales() {
        let (_, obras) = convertir(&muestra(), false, 0);
        let r = &obras[1];
        assert!(r.retractado);
        assert_eq!(r.avisos.len(), 2);
        assert_eq!((r.avisos[0].tipo.as_str(), r.avisos[0].doi_aviso.as_str(), r.avisos[0].fecha.as_str(), r.avisos[0].fuente.as_str()), ("retraction", "10.5555/ragis.cr.aviso", "2020-2-6", "retraction-watch"));
        assert_eq!(r.avisos[1].tipo, "correction", "tipos desconocidos cuentan como corrección");
    }

    #[test]
    fn la_lista_por_citas_ordena_por_citas() {
        let f = Fuentes::nuevo(super::super::http::Urls::desde_entorno(), super::super::cache::Cache::en_memoria(), 0.0).unwrap();
        let pet = pedido_citas(&f, &Cred::default(), &Peticion { q: "a b".into(), pagina: 3, ..Default::default() });
        let e = pet.enviada();
        assert!(e.contains("sort=is-referenced-by-count") && e.contains("order=desc") && !e.contains("offset="), "{e}");
    }

    #[test]
    fn el_correo_va_como_secreto() {
        let f = Fuentes::nuevo(super::super::http::Urls::desde_entorno(), super::super::cache::Cache::en_memoria(), 0.0).unwrap();
        let con = pedido(&f, &Cred { correo: "yo@ejemplo.org".into(), ..Default::default() }, &Peticion { q: "a b".into(), desde: Some(2010), tipo: "article".into(), ..Default::default() });
        assert_eq!(con.secretos, vec![("mailto".to_string(), "yo@ejemplo.org".to_string())]);
        assert!(!con.enviada().contains("ejemplo.org") && con.enviada().contains("type%3Ajournal-article"));
        assert_eq!(con.intervalo_ms, 350);
        let sin = pedido(&f, &Cred::default(), &Peticion { q: "a".into(), ..Default::default() });
        assert_eq!(sin.intervalo_ms, 1000, "sin correo, más despacio");
    }

    #[test]
    fn lee_las_referencias_que_deposita_la_editorial() {
        let a = referencia_citada(&serde_json::json!({"DOI": "10.5555/Ragis.R1", "author": "Prueba", "year": "2006a", "article-title": "Un cuestionario inventado", "journal-title": "Revista X"})).unwrap();
        assert_eq!((a.referencia.titulo.as_str(), a.referencia.anio, a.referencia.doi.as_str()), ("Un cuestionario inventado", Some(2006), "10.5555/ragis.r1"));
        let b = referencia_citada(&serde_json::json!({"unstructured": "Ejemplo, A. (2010). Un libro inventado sobre la vida. Editorial Imaginaria."})).unwrap();
        assert_eq!(b.referencia.titulo, "Un libro inventado sobre la vida");
        assert!(referencia_citada(&serde_json::json!({"key": "1"})).is_none());
    }
}
