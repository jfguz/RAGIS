//! PubMed (E-utilities de NCBI): `esearch` para encontrar, `esummary` para los datos y `efetch` para los resúmenes.
//! PubMed traduce la consulta a términos MeSH y la devuelve: se muestra al usuario («cómo entendió PubMed tu búsqueda»).
use super::http::{ErrorFuente, Fuentes, Pet};
use super::consulta::Consulta;
use super::xml;
use super::{autor_apellido_iniciales, expandir_paginas, titulo_limpio, Cred, EstadoFuente, Fuente, ObraFuente, Orden, Peticion, ResFuente};
use serde_json::Value;
use std::collections::HashMap;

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

/// Consulta que se envía: la del usuario más los filtros de PubMed (`[sb]`, `[pt]`, `[lang]`).
pub fn termino(p: &Peticion) -> String {
    let c = Consulta::leer(&p.q);
    let mut partes: Vec<String> = if c.solo_campos() { vec![] } else { vec![format!("({})", c.con_sintaxis())] };
    partes.extend(c.autor.iter().map(|a| format!("{a}[au]")));
    partes.extend(c.titulo.iter().map(|t| if t.contains(' ') { format!("\"{t}\"[ti]") } else { format!("{t}[ti]") }));
    partes.extend(c.revista.iter().map(|r| format!("\"{r}\"[ta]")));
    let mut t = partes.join(" AND ");
    if p.abierto {
        t.push_str(" AND free full text[sb]");
    }
    if p.tipo == "review" {
        t.push_str(" AND review[pt]");
    }
    let langs: Vec<String> = p.idiomas.iter().filter_map(|i| codigo_idioma(i)).map(|c| format!("{c}[lang]")).collect();
    if !langs.is_empty() {
        t.push_str(&format!(" AND ({})", langs.join(" OR ")));
    }
    if !p.paises.is_empty() {
        // de dónde firma alguien, o dónde se publica la revista
        let v: Vec<String> = super::regional::nombres(&p.paises).iter().map(|n| format!("\"{n}\"[ad] OR \"{n}\"[pl]")).collect();
        t.push_str(&format!(" AND ({})", v.join(" OR ")));
    }
    t
}

pub fn pedido_busqueda(f: &Fuentes, c: &Cred, p: &Peticion) -> Pet {
    let n = p.por_fuente.clamp(1, 100);
    let mut pet = Pet::nueva(Fuente::PubMed, format!("{}/esearch.fcgi", f.urls.pubmed))
        .param("db", "pubmed")
        .param("term", termino(p))
        .param("retmax", n.to_string())
        .param("retstart", ((p.pagina.max(1) - 1) as usize * n).to_string())
        .param("retmode", "json")
        .param("sort", if p.orden == Orden::Recientes { "pub_date" } else { "relevance" })
        .param("tool", "ragis")
        .secreto("email", &c.correo)
        .secreto("api_key", &c.ncbi_clave)
        .vigencia(86_400);
    if p.desde.is_some() || p.hasta.is_some() {
        pet = pet.param("datetype", "pdat").param("mindate", p.desde.unwrap_or(1800).to_string()).param("maxdate", p.hasta.unwrap_or(3000).to_string());
    }
    if !c.ncbi_clave.is_empty() {
        pet.intervalo_ms = 110;
    }
    pet
}

/// (total, PMID en orden, traducción de la consulta)
pub fn leer_busqueda(v: &Value) -> (u64, Vec<String>, String) {
    let r = &v["esearchresult"];
    let total = r["count"].as_str().and_then(|s| s.parse().ok()).unwrap_or(0);
    let ids = r["idlist"].as_array().map(|a| a.iter().filter_map(|x| x.as_str()).map(String::from).collect()).unwrap_or_default();
    (total, ids, r["querytranslation"].as_str().unwrap_or("").to_string())
}

/// Obras a partir de la respuesta de `esummary` (en el orden de `ids`).
pub fn leer_resumenes(v: &Value, ids: &[String]) -> Vec<ObraFuente> {
    let mut obras = vec![];
    for (i, id) in ids.iter().enumerate() {
        let r = &v["result"][id.as_str()];
        if !r.is_object() {
            continue;
        }
        let titulo = titulo_limpio(r["title"].as_str().unwrap_or(""));
        if titulo.is_empty() {
            continue;
        }
        let autores = r["authors"].as_array().map(|a| a.iter().filter(|x| x["authtype"].as_str().unwrap_or("Author") == "Author").filter_map(|x| x["name"].as_str()).map(autor_apellido_iniciales).collect::<Vec<_>>().join("; ")).unwrap_or_default();
        let mut doi = String::new();
        let mut pmcid = String::new();
        for a in r["articleids"].as_array().into_iter().flatten() {
            let valor = a["value"].as_str().unwrap_or("");
            match a["idtype"].as_str().unwrap_or("") {
                "doi" => doi = crate::texto::limpiar_doi(valor),
                "pmc" => pmcid = valor.to_string(),
                _ => {}
            }
        }
        let revista = [r["fulljournalname"].as_str().unwrap_or(""), r["source"].as_str().unwrap_or("")].into_iter().find(|s| !s.is_empty()).unwrap_or("").to_string();
        let referencia = crate::formatos::Referencia {
            titulo,
            autores,
            anio: crate::texto::primer_anio(r["pubdate"].as_str().unwrap_or("")).or_else(|| crate::texto::primer_anio(r["epubdate"].as_str().unwrap_or(""))),
            doi,
            revista,
            resumen: String::new(),
            volumen: r["volume"].as_str().unwrap_or("").to_string(),
            numero: r["issue"].as_str().unwrap_or("").to_string(),
            paginas: expandir_paginas(r["pages"].as_str().unwrap_or("")),
            tipo: "article".into(),
            ..Default::default()
        };
        let mut o = ObraFuente::nueva(Fuente::PubMed, referencia);
        o.ids.pmid = id.clone();
        o.ids.pmcid = pmcid;
        o.puesto = i as u32 + 1;
        o.abierto = !o.ids.pmcid.is_empty();
        o.url = format!("https://pubmed.ncbi.nlm.nih.gov/{id}/");
        o.idioma = match r["lang"][0].as_str().unwrap_or("") {
            "spa" => "es",
            "por" => "pt",
            "eng" => "en",
            "fre" => "fr",
            "ger" => "de",
            "ita" => "it",
            otro => otro,
        }
        .to_string();
        obras.push(o);
    }
    obras
}

/// Resúmenes de `efetch` (XML): PMID → texto, con las secciones rotuladas («BACKGROUND: …»).
pub fn leer_resumenes_xml(x: &str) -> HashMap<String, String> {
    let mut m = HashMap::new();
    for (_, art) in xml::bloques(x, "PubmedArticle") {
        let Some((_, pmid)) = xml::bloques(art, "PMID").into_iter().next() else { continue };
        let secciones: Vec<String> = xml::bloques(art, "AbstractText")
            .into_iter()
            .map(|(a, t)| {
                let rotulo = xml::atributo(a, "Label");
                let t = xml::sin_etiquetas(t);
                if rotulo.is_empty() || rotulo.eq_ignore_ascii_case("UNLABELLED") {
                    t
                } else {
                    format!("{rotulo}: {t}")
                }
            })
            .filter(|t| !t.is_empty())
            .collect();
        if !secciones.is_empty() {
            m.insert(xml::sin_etiquetas(pmid), secciones.join(" "));
        }
    }
    m
}

pub async fn buscar(f: &Fuentes, c: &Cred, p: &Peticion) -> Result<ResFuente, ErrorFuente> {
    let mut pet = pedido_busqueda(f, c, p);
    if p.sin_cache {
        pet.vigencia = 0;
    }
    let r = f.pedir(&pet).await?;
    let (total, ids, traduccion) = leer_busqueda(&r.json()?);
    let mut e = EstadoFuente::nuevo(Fuente::PubMed);
    e.total = total;
    e.consulta_traducida = traduccion;
    e.consulta_enviada = pet.enviada();
    e.desde_cache = r.de_cache;
    if ids.is_empty() {
        return Ok(ResFuente { estado: e, obras: vec![] });
    }
    let lista = ids.join(",");
    let res = Pet::nueva(Fuente::PubMed, format!("{}/esummary.fcgi", f.urls.pubmed))
        .param("db", "pubmed")
        .param("id", lista.clone())
        .param("retmode", "json")
        .param("tool", "ragis")
        .secreto("email", &c.correo)
        .secreto("api_key", &c.ncbi_clave)
        .vigencia(30 * 86_400);
    let mut obras = leer_resumenes(&f.pedir(&res).await?.json()?, &ids);
    let desplazamiento = (p.pagina.max(1) - 1) * p.por_fuente as u32;
    for o in obras.iter_mut() {
        o.puesto += desplazamiento;
    }
    // los resúmenes son un extra: si falla, se devuelven las obras sin ellos
    let abs = Pet::nueva(Fuente::PubMed, format!("{}/efetch.fcgi", f.urls.pubmed))
        .param("db", "pubmed")
        .param("id", lista)
        .param("retmode", "xml")
        .param("rettype", "abstract")
        .param("tool", "ragis")
        .secreto("email", &c.correo)
        .secreto("api_key", &c.ncbi_clave)
        .aceptar("application/xml")
        .vigencia(30 * 86_400);
    if let Ok(x) = f.pedir(&abs).await {
        let m = leer_resumenes_xml(&x.texto());
        for o in obras.iter_mut() {
            if let Some(t) = m.get(&o.ids.pmid) {
                o.referencia.resumen = t.clone();
            }
        }
    }
    e.recibidos = obras.len();
    Ok(ResFuente { estado: e, obras })
}

#[cfg(test)]
mod pruebas {
    use super::*;

    #[test]
    fn arma_el_termino() {
        let p = Peticion { q: "meaning  in life".into(), abierto: true, tipo: "review".into(), idiomas: vec!["es".into(), "pt".into(), "zz".into()], ..Default::default() };
        assert_eq!(termino(&p), "(meaning in life) AND free full text[sb] AND review[pt] AND (spa[lang] OR por[lang])");
    }

    #[test]
    fn convierte_la_busqueda_y_los_resumenes() {
        let b: Value = serde_json::from_str(include_str!("../../tests/datos/fuentes/pubmed-esearch.json")).unwrap();
        let (total, ids, tr) = leer_busqueda(&b);
        assert_eq!((total, ids.len()), (20965, 3));
        assert!(tr.contains("\"aged\"[MeSH Terms]"));
        let s: Value = serde_json::from_str(include_str!("../../tests/datos/fuentes/pubmed-esummary.json")).unwrap();
        let obras = leer_resumenes(&s, &ids);
        assert_eq!(obras.len(), 2, "el PMID sin ficha se omite");
        let o = &obras[0];
        assert_eq!(o.referencia.titulo, "Un estudio inventado sobre el sentido de la vida");
        assert_eq!(o.referencia.autores, "Ficticia, A. B.; Van der Prueba, L.; Grupo Inventado");
        assert_eq!((o.referencia.anio, o.referencia.doi.as_str(), o.ids.pmcid.as_str(), o.referencia.paginas.as_str()), (Some(2026), "10.5555/ragis.pm.1", "PMC1111111", "123-130"));
        assert_eq!((o.referencia.revista.as_str(), o.idioma.as_str(), o.abierto, o.puesto), ("Revista Imaginaria de Prueba", "es", true, 1));
        assert!(!obras[1].abierto && obras[1].referencia.doi.is_empty());
        let x = include_str!("../../tests/datos/fuentes/pubmed-efetch.xml");
        let m = leer_resumenes_xml(x);
        assert_eq!(m["1001"], "ANTECEDENTES: Texto inventado uno. MÉTODOS: Texto inventado dos & tres.");
        assert_eq!(m["1002"], "Un resumen sin secciones, con cursiva.");
        assert!(!m.contains_key("1003"));
    }
}
