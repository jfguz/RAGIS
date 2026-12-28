//! Europe PMC: biomedicina y ciencias de la vida, con resúmenes, texto completo abierto y número de citas.
//! Se consulta siempre por IPv4 (por IPv6 el servicio falla o tarda mucho; a arXiv le pasa lo mismo).
use super::http::{ErrorFuente, Fuentes, Pet};
use super::consulta::Consulta;
use super::{autor_apellido_iniciales, titulo_limpio, Cred, EstadoFuente, Fuente, ObraFuente, Orden, Peticion, ResFuente};
use crate::formatos::Referencia;
use serde_json::Value;

fn codigo_idioma(i: &str) -> Option<&'static str> {
    match i {
        "es" => Some("spa"),
        "pt" => Some("por"),
        "en" => Some("eng"),
        "fr" => Some("fre"),
        "de" => Some("ger"),
        "it" => Some("ita"),
        _ => None,
    }
}

/// Consulta con la sintaxis de Europe PMC: filtros como `PUB_YEAR:[2015 TO 2024]` y `OPEN_ACCESS:y`.
pub fn consulta(p: &Peticion) -> String {
    let c = Consulta::leer(&p.q);
    let mut partes: Vec<String> = if c.solo_campos() { vec![] } else { vec![format!("({})", c.con_sintaxis())] };
    partes.extend(c.autor.iter().map(|a| format!("AUTH:\"{a}\"")));
    partes.extend(c.titulo.iter().map(|t| format!("TITLE:\"{t}\"")));
    partes.extend(c.revista.iter().map(|r| format!("JOURNAL:\"{r}\"")));
    let mut q = partes.join(" AND ");
    if p.desde.is_some() || p.hasta.is_some() {
        q.push_str(&format!(" AND PUB_YEAR:[{} TO {}]", p.desde.unwrap_or(1800), p.hasta.unwrap_or(3000)));
    }
    if p.abierto {
        q.push_str(" AND OPEN_ACCESS:y");
    }
    if p.tipo == "review" {
        q.push_str(" AND PUB_TYPE:\"review\"");
    }
    let langs: Vec<String> = p.idiomas.iter().filter_map(|i| codigo_idioma(i)).map(|c| format!("LANG:{c}")).collect();
    if !langs.is_empty() {
        q.push_str(&format!(" AND ({})", langs.join(" OR ")));
    }
    if !p.paises.is_empty() {
        let v: Vec<String> = super::regional::nombres(&p.paises).iter().map(|n| format!("AFF:\"{n}\"")).collect();
        q.push_str(&format!(" AND ({})", v.join(" OR ")));
    }
    if !p.preprints {
        q.push_str(" AND NOT SRC:PPR");
    }
    q
}

/// Resultados por página que se piden a Europe PMC (máximo 15, ver `pedido`).
fn tam_pagina(p: &Peticion) -> usize {
    p.por_fuente.clamp(1, 15)
}

pub fn pedido(f: &Fuentes, _c: &Cred, p: &Peticion) -> Pet {
    let mut pet = Pet::nueva(Fuente::EuropePmc, format!("{}/search", f.urls.europepmc))
        .param("query", consulta(p))
        .param("format", "json")
        .param("resultType", "core")
        // el servicio tarda mucho más con páginas grandes (25 resultados con resúmenes: 35–47 s; 10: unos 5 s)
        .param("pageSize", tam_pagina(p).to_string())
        .param("page", p.pagina.max(1).to_string())
        .vigencia(86_400);
    match p.orden {
        Orden::Citas => pet = pet.param("sort", "CITED desc"),
        Orden::Recientes => pet = pet.param("sort", "P_PDATE_D desc"),
        _ => {}
    }
    pet
}

fn lista_autores(r: &Value) -> String {
    let lista: Vec<String> = r["authorList"]["author"]
        .as_array()
        .map(|a| {
            a.iter()
                .filter_map(|x| {
                    let (ap, nom) = (x["lastName"].as_str().unwrap_or(""), x["firstName"].as_str().unwrap_or(""));
                    if !ap.is_empty() && !nom.is_empty() {
                        Some(format!("{ap}, {nom}"))
                    } else if !ap.is_empty() {
                        Some(match x["initials"].as_str() {
                            Some(i) if !i.is_empty() => format!("{ap}, {}", i.chars().map(|c| format!("{c}.")).collect::<Vec<_>>().join(" ")),
                            _ => ap.to_string(),
                        })
                    } else {
                        x["fullName"].as_str().or(x["collectiveName"].as_str()).map(autor_apellido_iniciales)
                    }
                })
                .collect()
        })
        .unwrap_or_default();
    if !lista.is_empty() {
        return lista.join("; ");
    }
    r["authorString"].as_str().unwrap_or("").trim_end_matches('.').split(", ").map(autor_apellido_iniciales).filter(|x| !x.is_empty()).collect::<Vec<_>>().join("; ")
}

pub fn desde_json(r: &Value) -> Option<ObraFuente> {
    let titulo = titulo_limpio(r["title"].as_str().unwrap_or(""));
    if titulo.is_empty() {
        return None;
    }
    let ji = &r["journalInfo"];
    let referencia = Referencia {
        titulo,
        autores: lista_autores(r),
        anio: r["pubYear"].as_str().and_then(|s| s.parse().ok()).or_else(|| ji["yearOfPublication"].as_i64()),
        doi: crate::texto::limpiar_doi(r["doi"].as_str().unwrap_or("")),
        revista: ji["journal"]["title"].as_str().or(r["bookOrReportDetails"]["publisher"].as_str()).unwrap_or("").to_string(),
        resumen: crate::literatura::xml::sin_etiquetas(r["abstractText"].as_str().unwrap_or("")),
        volumen: ji["volume"].as_str().unwrap_or("").to_string(),
        numero: ji["issue"].as_str().unwrap_or("").to_string(),
        paginas: super::expandir_paginas(r["pageInfo"].as_str().unwrap_or("")),
        tipo: "article".into(),
        ..Default::default()
    };
    let mut o = ObraFuente::nueva(Fuente::EuropePmc, referencia);
    let fuente = r["source"].as_str().unwrap_or("");
    o.ids.pmid = if fuente == "MED" { r["id"].as_str().unwrap_or("").to_string() } else { r["pmid"].as_str().unwrap_or("").to_string() };
    o.ids.pmcid = r["pmcid"].as_str().unwrap_or("").to_string();
    o.citas = r["citedByCount"].as_i64().unwrap_or(0);
    o.abierto = r["isOpenAccess"].as_str() == Some("Y");
    o.preprint = fuente == "PPR";
    o.idioma = match r["language"].as_str().unwrap_or("") {
        "spa" => "es",
        "por" => "pt",
        "eng" => "en",
        "fre" => "fr",
        "ger" => "de",
        "ita" => "it",
        otro => otro,
    }
    .to_string();
    // enlace al texto completo abierto en PDF, si lo hay
    for u in r["fullTextUrlList"]["fullTextUrl"].as_array().into_iter().flatten() {
        if u["documentStyle"].as_str() == Some("pdf") && u["availabilityCode"].as_str() == Some("OA") {
            o.pdf_url = u["url"].as_str().unwrap_or("").to_string();
            break;
        }
    }
    o.url = if !o.ids.pmid.is_empty() {
        format!("https://europepmc.org/article/MED/{}", o.ids.pmid)
    } else if !r["id"].as_str().unwrap_or("").is_empty() {
        format!("https://europepmc.org/article/{}/{}", fuente, r["id"].as_str().unwrap_or(""))
    } else {
        String::new()
    };
    Some(o)
}

pub fn convertir(v: &Value, desplazamiento: u32) -> (u64, Vec<ObraFuente>) {
    let total = v["hitCount"].as_u64().unwrap_or(0);
    let mut obras: Vec<ObraFuente> = v["resultList"]["result"].as_array().map(|a| a.iter().filter_map(desde_json).collect()).unwrap_or_default();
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
    let (total, obras) = convertir(&r.json()?, (p.pagina.max(1) - 1) * tam_pagina(p) as u32);
    let mut e = EstadoFuente::nuevo(Fuente::EuropePmc);
    e.total = total;
    e.recibidos = obras.len();
    e.consulta_enviada = pet.enviada();
    e.desde_cache = r.de_cache;
    Ok(ResFuente { estado: e, obras })
}

/// Direcciones de PDF abierto de un PMCID o de un DOI (para «Buscar PDF abiertos»).
pub async fn pdfs(f: &Fuentes, doi: &str) -> Result<Vec<String>, ErrorFuente> {
    let pet = Pet::nueva(Fuente::EuropePmc, format!("{}/search", f.urls.europepmc))
        .param("query", format!("DOI:\"{doi}\""))
        .param("format", "json")
        .param("resultType", "core")
        .param("pageSize", "1")
        .vigencia(7 * 86_400);
    let v = f.pedir(&pet).await?.json()?;
    Ok(v["resultList"]["result"].as_array().into_iter().flatten().flat_map(pdfs_de).collect())
}

/// Direcciones de PDF abierto de un registro de Europe PMC.
pub fn pdfs_de(r: &Value) -> Vec<String> {
    let mut urls: Vec<String> = vec![];
    for u in r["fullTextUrlList"]["fullTextUrl"].as_array().into_iter().flatten() {
        if u["documentStyle"].as_str() == Some("pdf") && matches!(u["availabilityCode"].as_str(), Some("OA") | Some("F")) {
            urls.push(u["url"].as_str().unwrap_or("").to_string());
        }
    }
    if let (Some(p), Some("Y")) = (r["pmcid"].as_str().filter(|p| !p.is_empty()), r["isOpenAccess"].as_str()) {
        urls.push(format!("https://europepmc.org/backend/ptpmcrender.fcgi?accid={p}&blobtype=pdf"));
    }
    urls
}

#[cfg(test)]
mod pruebas {
    use super::*;

    #[test]
    fn arma_la_consulta() {
        let p = Peticion { q: "meaning in life".into(), desde: Some(2015), hasta: Some(2024), abierto: true, idiomas: vec!["es".into()], ..Default::default() };
        assert_eq!(consulta(&p), "(meaning in life) AND PUB_YEAR:[2015 TO 2024] AND OPEN_ACCESS:y AND (LANG:spa) AND NOT SRC:PPR");
        let q = Peticion { q: "x".into(), preprints: true, ..Default::default() };
        assert_eq!(consulta(&q), "(x)");
    }

    #[test]
    fn convierte_la_muestra() {
        let v: Value = serde_json::from_str(include_str!("../../tests/datos/fuentes/europepmc.json")).unwrap();
        let (total, obras) = convertir(&v, 25);
        assert_eq!((total, obras.len()), (777, 2));
        let o = &obras[0];
        assert_eq!(o.referencia.titulo, "Estudio inventado de Europe PMC");
        assert_eq!(o.referencia.autores, "Ejemplar, Rosa M; Imaginario, Tomás");
        assert_eq!((o.referencia.anio, o.referencia.doi.as_str(), o.ids.pmid.as_str(), o.ids.pmcid.as_str()), (Some(2022), "10.5555/ragis.ep.1", "2000001", "PMC2000001"));
        assert_eq!((o.citas, o.abierto, o.idioma.as_str(), o.puesto, o.preprint), (12, true, "en", 26, false));
        assert_eq!(o.pdf_url, "https://ejemplo.invalid/ep/uno.pdf");
        assert_eq!((o.referencia.revista.as_str(), o.referencia.volumen.as_str(), o.referencia.paginas.as_str()), ("Revista Imaginaria de Prueba", "5", "100-108"));
        assert!(o.referencia.resumen.contains("Resumen inventado con cursiva.") && !o.referencia.resumen.contains('<'), "{}", o.referencia.resumen);
        assert!(obras[1].preprint && obras[1].referencia.autores == "Borrador, E.; Solo, J.", "{:?}", obras[1].referencia.autores);
    }
}
