//! Lo que aporta cada base a la ficha de una obra.
use super::*;

// ---------------------------------------------------------------- lo que aporta cada base

pub(super) fn s(v: &Value) -> String {
    v.as_str().unwrap_or("").trim().to_string()
}

pub(super) fn lista(v: &Value) -> Vec<String> {
    v.as_array().map(|a| a.iter().map(s).filter(|x| !x.is_empty()).collect()).unwrap_or_default()
}

pub(super) fn fecha_partes(v: &Value) -> String {
    let p: Vec<i64> = v["date-parts"][0].as_array().map(|a| a.iter().filter_map(|x| x.as_i64()).collect()).unwrap_or_default();
    match p.as_slice() {
        [a] => format!("{a}"),
        [a, m] => format!("{a}-{m:02}"),
        [a, m, d, ..] => format!("{a}-{m:02}-{d:02}"),
        _ => String::new(),
    }
}

pub(super) fn orcid(u: &str) -> String {
    let id = id_final(u);
    if id.len() == 19 && id.matches('-').count() == 3 { id } else { String::new() }
}

/// «http://creativecommons.org/licenses/by-nc/4.0/» → «CC BY-NC 4.0»; «cc-by» → «CC BY». Lo demás, tal cual.
pub fn licencia_legible(l: &str) -> String {
    let b = l.trim().to_lowercase();
    if let Some(r) = b.split("creativecommons.org/licenses/").nth(1) {
        let mut p = r.split('/').filter(|x| !x.is_empty());
        let tipo = p.next().unwrap_or("").to_uppercase();
        let version = p.next().filter(|v| v.starts_with(|c: char| c.is_ascii_digit())).unwrap_or("");
        return format!("CC {tipo} {version}").trim().to_string();
    }
    if b.contains("creativecommons.org/publicdomain/zero") || b == "cc0" {
        return "CC0".into();
    }
    if let Some(r) = b.strip_prefix("cc-").or_else(|| b.strip_prefix("cc ")) {
        return format!("CC {}", r.replace(' ', "-").to_uppercase());
    }
    match b.as_str() {
        "other-oa" | "publisher-specific-oa" | "publisher-specific, author manuscript" => "propia de la editorial".into(),
        _ => l.trim().to_string(),
    }
}

pub fn de_crossref(m: &Value) -> Option<Ficha> {
    let r = crate::literatura::referencia_crossref(m);
    if r.titulo.is_empty() {
        return None;
    }
    let mut o = ObraFuente::nueva(Fuente::Crossref, r);
    o.citas = m["is-referenced-by-count"].as_i64().unwrap_or(0);
    o.avisos = crossref::avisos_de(m);
    o.retractado = o.avisos.iter().any(|a| a.tipo == "retraction" || a.tipo == "withdrawal");
    o.preprint = m["type"].as_str() == Some("posted-content");
    o.idioma = s(&m["language"]).chars().take(2).collect();
    o.url = s(&m["resource"]["primary"]["URL"]);
    let mut f = Ficha::de(o);
    f.issn = lista(&m["ISSN"]);
    f.isbn = lista(&m["ISBN"]);
    f.n_referencias = m["references-count"].as_i64().or(m["reference-count"].as_i64()).unwrap_or(0);
    f.fecha = ["published-online", "published-print", "published", "issued"].iter().map(|k| fecha_partes(&m[*k])).max_by_key(|x| x.len()).unwrap_or_default();
    f.temas = lista(&m["subject"]);
    f.clase_publicacion = s(&m["type"]);
    // la licencia de la versión publicada manda sobre la de minería de texto
    let licencias = m["license"].as_array().cloned().unwrap_or_default();
    let elegida = licencias.iter().find(|l| l["content-version"] == "vor").or(licencias.iter().find(|l| l["content-version"] != "tdm"));
    f.licencia = elegida.map(|l| licencia_legible(&s(&l["URL"]))).unwrap_or_default();
    if f.referencia.paginas.is_empty() {
        f.referencia.paginas = s(&m["article-number"]);
    }
    for a in crate::literatura::firmantes(&m["author"]) {
        let nombre = match (s(&a["family"]), s(&a["given"])) {
            (f, g) if !f.is_empty() && !g.is_empty() => format!("{f}, {g}"),
            (f, _) if !f.is_empty() => f,
            _ => s(&a["name"]),
        };
        if !nombre.is_empty() {
            f.autores_detalle.push(Autor { nombre, orcid: orcid(&s(&a["ORCID"])), afiliaciones: a["affiliation"].as_array().map(|x| x.iter().map(|y| s(&y["name"])).filter(|y| !y.is_empty()).collect()).unwrap_or_default() });
        }
    }
    for x in m["funder"].as_array().into_iter().flatten() {
        f.financiadores.push(Financiador { nombre: s(&x["name"]), ayudas: lista(&x["award"]) });
    }
    // enlaces de la editorial al PDF: se prueban los últimos (muchos piden suscripción)
    for l in m["link"].as_array().into_iter().flatten() {
        if l["content-type"] == "application/pdf" {
            f.pdfs.push(Enlace { url: s(&l["URL"]), origen: "editorial".into() });
        }
    }
    Some(f)
}

pub fn de_openalex(w: &Value) -> Option<Ficha> {
    let o = openalex::desde_json(w)?;
    let mut f = Ficha::de(o);
    f.fecha = s(&w["publication_date"]);
    f.n_referencias = w["referenced_works_count"].as_i64().unwrap_or(0);
    f.via_abierta = s(&w["open_access"]["oa_status"]);
    f.clase_publicacion = s(&w["type"]);
    let sitio = if w["best_oa_location"].is_object() { &w["best_oa_location"] } else { &w["primary_location"] };
    f.licencia = licencia_legible(&s(&sitio["license"]));
    f.referencia.libro.editorial = s(&w["primary_location"]["source"]["host_organization_name"]);
    f.issn = lista(&w["primary_location"]["source"]["issn"]);
    f.palabras_clave = w["keywords"].as_array().map(|a| a.iter().map(|k| s(&k["display_name"])).filter(|x| !x.is_empty()).collect()).unwrap_or_default();
    f.temas = w["topics"].as_array().map(|a| a.iter().filter(|t| t["score"].as_f64().unwrap_or(1.0) > 0.3).map(|t| s(&t["display_name"])).filter(|x| !x.is_empty()).collect()).unwrap_or_default();
    f.mesh = w["mesh"].as_array().map(|a| a.iter().map(|t| s(&t["descriptor_name"])).collect()).unwrap_or_default();
    f.mesh.dedup();
    f.url = s(&w["primary_location"]["landing_page_url"]);
    for a in w["authorships"].as_array().into_iter().flatten() {
        let nombre = crate::literatura::por_doi::firma_openalex(a, &w["language"]);
        if !nombre.is_empty() {
            let mut afiliaciones: Vec<String> = a["institutions"].as_array().map(|x| x.iter().map(|y| s(&y["display_name"])).filter(|y| !y.is_empty()).collect()).unwrap_or_default();
            if afiliaciones.is_empty() {
                afiliaciones = lista(&a["raw_affiliation_strings"]);
            }
            f.autores_detalle.push(Autor { nombre, orcid: orcid(&s(&a["author"]["orcid"])), afiliaciones });
        }
    }
    for x in w["funders"].as_array().into_iter().flatten() {
        let nombre = s(&x["display_name"]);
        let ayudas = w["awards"].as_array().into_iter().flatten().filter(|a| s(&a["funder_display_name"]) == nombre).map(|a| s(&a["funder_award_id"])).filter(|x| !x.is_empty()).collect();
        f.financiadores.push(Financiador { nombre, ayudas });
    }
    f.pdfs = abierto::pdfs_de_openalex(w).into_iter().map(|(url, origen)| Enlace { url, origen: origen.into() }).collect();
    Some(f)
}

pub fn de_europepmc(r: &Value) -> Option<Ficha> {
    let o = europepmc::desde_json(r)?;
    let pmcid = o.ids.pmcid.clone();
    let mut f = Ficha::de(o);
    f.fecha = s(&r["firstPublicationDate"]);
    f.issn = [s(&r["journalInfo"]["journal"]["issn"]), s(&r["journalInfo"]["journal"]["essn"])].into_iter().filter(|x| !x.is_empty()).collect();
    f.licencia = licencia_legible(&s(&r["license"]));
    f.palabras_clave = lista(&r["keywordList"]["keyword"]);
    f.mesh = r["meshHeadingList"]["meshHeading"].as_array().map(|a| a.iter().map(|x| s(&x["descriptorName"])).filter(|x| !x.is_empty()).collect()).unwrap_or_default();
    f.clase_publicacion = lista(&r["pubTypeList"]["pubType"]).join("; ");
    for a in r["authorList"]["author"].as_array().into_iter().flatten() {
        let (ap, nom) = (s(&a["lastName"]), s(&a["firstName"]));
        let nombre = if !ap.is_empty() && !nom.is_empty() { format!("{ap}, {nom}") } else { crate::literatura::autor_apellido_iniciales(&[s(&a["fullName"]), s(&a["collectiveName"])].into_iter().find(|x| !x.is_empty()).unwrap_or_default()) };
        if !nombre.is_empty() {
            let afiliaciones = a["authorAffiliationDetailsList"]["authorAffiliation"].as_array().map(|x| x.iter().map(|y| s(&y["affiliation"])).filter(|y| !y.is_empty()).collect()).unwrap_or_default();
            f.autores_detalle.push(Autor { nombre, orcid: if a["authorId"]["type"] == "ORCID" { s(&a["authorId"]["value"]) } else { String::new() }, afiliaciones });
        }
    }
    for g in r["grantsList"]["grant"].as_array().into_iter().flatten() {
        let (nombre, ayuda) = (s(&g["agency"]), s(&g["grantId"]));
        sumar_financiador(&mut f.financiadores, &nombre, &ayuda);
    }
    f.pdfs = europepmc::pdfs_de(r).into_iter().map(|url| Enlace { url, origen: "Europe PMC".into() }).collect();
    if !pmcid.is_empty() && f.abierto {
        f.via_abierta = String::new();
    }
    Some(f)
}

pub(super) fn sumar_financiador(v: &mut Vec<Financiador>, nombre: &str, ayuda: &str) {
    if nombre.is_empty() {
        return;
    }
    let i = v.iter().position(|x| x.nombre.eq_ignore_ascii_case(nombre)).unwrap_or_else(|| {
        v.push(Financiador { nombre: nombre.into(), ayudas: vec![] });
        v.len() - 1
    });
    if !ayuda.is_empty() && !v[i].ayudas.iter().any(|a| a == ayuda) {
        v[i].ayudas.push(ayuda.into());
    }
}

/// Ficha de un `<PubmedArticle>`: lo que añade PubMed son los términos MeSH, el tipo de estudio y el resumen por secciones.
pub fn de_pubmed(x: &str) -> Option<Ficha> {
    let (_, art) = xml::bloques(x, "PubmedArticle").into_iter().next()?;
    let t = |b: &str, e: &str| xml::bloques(b, e).first().map(|(_, c)| xml::sin_etiquetas(c)).unwrap_or_default();
    let titulo = crate::literatura::titulo_limpio(&t(art, "ArticleTitle"));
    if titulo.is_empty() {
        return None;
    }
    let pmid = t(art, "PMID");
    let cabecera = xml::bloques(art, "Article").first().map(|b| b.1).unwrap_or(art);
    let mut ids = Ids { pmid: pmid.clone(), ..Default::default() };
    for (a, v) in xml::bloques(xml::bloques(art, "PubmedData").first().map(|b| b.1).unwrap_or(""), "ArticleId") {
        match xml::atributo(a, "IdType").as_str() {
            "doi" if ids.doi.is_empty() => ids.doi = texto::limpiar_doi(&xml::sin_etiquetas(v)),
            "pmc" if ids.pmcid.is_empty() => ids.pmcid = xml::sin_etiquetas(v),
            _ => {}
        }
    }
    for (a, v) in xml::bloques(cabecera, "ELocationID") {
        if xml::atributo(a, "EIdType") == "doi" {
            ids.doi = texto::limpiar_doi(&xml::sin_etiquetas(v));
        }
    }
    let autores_xml = xml::bloques(cabecera, "AuthorList").first().map(|b| b.1).unwrap_or("");
    let autores_detalle: Vec<Autor> = xml::bloques(autores_xml, "Author")
        .into_iter()
        .filter_map(|(_, a)| {
            let (ap, nom, grupo) = (t(a, "LastName"), t(a, "ForeName"), t(a, "CollectiveName"));
            let nombre = if !ap.is_empty() && !nom.is_empty() { format!("{ap}, {nom}") } else if !ap.is_empty() { ap } else { grupo };
            let id = xml::bloques(a, "Identifier").into_iter().find(|(at, _)| xml::atributo(at, "Source") == "ORCID").map(|(_, v)| orcid(&xml::sin_etiquetas(v))).unwrap_or_default();
            (!nombre.is_empty()).then(|| Autor { nombre, orcid: id, afiliaciones: xml::bloques(a, "Affiliation").iter().map(|(_, c)| xml::sin_etiquetas(c)).collect() })
        })
        .collect();
    let fecha = {
        let d = xml::bloques(cabecera, "ArticleDate").first().map(|b| b.1).or(xml::bloques(cabecera, "PubDate").first().map(|b| b.1)).unwrap_or("");
        let (a, m, dia) = (t(d, "Year"), mes(&t(d, "Month")), t(d, "Day"));
        match (a.is_empty(), m, dia.parse::<u32>().ok()) {
            (false, Some(m), Some(x)) => format!("{a}-{m:02}-{x:02}"),
            (false, Some(m), None) => format!("{a}-{m:02}"),
            _ => a,
        }
    };
    let revista = xml::bloques(cabecera, "Journal").first().map(|b| b.1).unwrap_or("");
    let referencia = Referencia {
        titulo,
        autores: autores_detalle.iter().map(|a| a.nombre.clone()).collect::<Vec<_>>().join("; "),
        anio: texto::primer_anio(&t(revista, "PubDate")).or_else(|| texto::primer_anio(&fecha)),
        doi: ids.doi.clone(),
        revista: t(revista, "Title"),
        resumen: pubmed::leer_resumenes_xml(x).remove(&pmid).unwrap_or_default(),
        volumen: t(revista, "Volume"),
        numero: t(revista, "Issue"),
        paginas: crate::literatura::expandir_paginas(&t(cabecera, "MedlinePgn")),
        tipo: "article".into(),
        ..Default::default()
    };
    let mut o = ObraFuente::nueva(Fuente::PubMed, referencia);
    o.abierto = !ids.pmcid.is_empty();
    o.idioma = idioma_dos(&t(cabecera, "Language"));
    o.url = format!("https://pubmed.ncbi.nlm.nih.gov/{pmid}/");
    let clases: Vec<String> = xml::bloques(cabecera, "PublicationType").iter().map(|(_, c)| xml::sin_etiquetas(c)).collect();
    o.retractado = clases.iter().any(|c| c == "Retracted Publication");
    o.ids = ids;
    let mut f = Ficha::de(o);
    f.fecha = fecha;
    f.clase_publicacion = clases.join("; ");
    f.issn = xml::bloques(revista, "ISSN").iter().map(|(_, c)| xml::sin_etiquetas(c)).collect();
    f.mesh = xml::bloques(art, "DescriptorName").iter().map(|(_, c)| xml::sin_etiquetas(c)).collect();
    f.palabras_clave = xml::bloques(art, "Keyword").iter().map(|(_, c)| xml::sin_etiquetas(c).trim_end_matches('.').to_string()).filter(|x| !x.is_empty()).collect();
    for (_, g) in xml::bloques(art, "Grant") {
        sumar_financiador(&mut f.financiadores, &t(g, "Agency"), &t(g, "GrantID"));
    }
    f.n_referencias = xml::bloques(art, "ReferenceList").first().map(|(_, r)| xml::bloques(r, "Reference").len() as i64).unwrap_or(0);
    f.autores_detalle = autores_detalle;
    Some(f)
}

pub(super) fn mes(m: &str) -> Option<u32> {
    const M: [&str; 12] = ["jan", "feb", "mar", "apr", "may", "jun", "jul", "aug", "sep", "oct", "nov", "dec"];
    m.parse().ok().or_else(|| M.iter().position(|x| m.to_lowercase().starts_with(x)).map(|i| i as u32 + 1))
}

pub fn idioma_dos(i: &str) -> String {
    match i {
        "spa" => "es",
        "por" => "pt",
        "eng" => "en",
        "fre" | "fra" => "fr",
        "ger" | "deu" => "de",
        "ita" => "it",
        otro => otro,
    }
    .to_string()
}
