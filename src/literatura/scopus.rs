//! Scopus, con la clave de cada persona. Se pide la vista básica (STANDARD): los datos de la referencia y las citas, sin
//! resumen ni la lista completa de autores, que completan las demás bases. Condiciones: uso académico no comercial,
//! guardar solo lo necesario y nombrar a Scopus como fuente (dev.elsevier.com/policy.html, leído el 23-12-2026).
use super::consulta::Consulta;
use super::http::{ErrorFuente, Fuentes, Pet};
use super::{Cred, EstadoFuente, Fuente, ObraFuente, Orden, Peticion, ResFuente};
use crate::formatos::Referencia;
use serde_json::Value;

fn idioma(i: &str) -> Option<&'static str> {
    Some(match i {
        "es" => "spanish",
        "en" => "english",
        "pt" => "portuguese",
        "fr" => "french",
        "de" => "german",
        "it" => "italian",
        _ => return None,
    })
}

/// La búsqueda con los códigos de campo de Scopus. Cada AND y cada paréntesis van escritos: así no depende de cuál
/// se aplica antes, que Scopus anunció que cambia en 2026.
pub fn consulta(p: &Peticion) -> String {
    let c = Consulta::leer(&p.q);
    let mut v: Vec<String> = vec![];
    let temas = c.explicita("AND NOT");
    if !temas.is_empty() {
        v.push(format!("TITLE-ABS-KEY({temas})"));
    }
    let limpio = |s: &str| s.replace(['(', ')', '{', '}', '"'], " ").split_whitespace().collect::<Vec<_>>().join(" ");
    v.extend(c.autor.iter().map(|x| format!("AUTH({})", limpio(x))));
    v.extend(c.titulo.iter().map(|x| format!("TITLE(\"{}\")", limpio(x))));
    v.extend(c.revista.iter().map(|x| format!("SRCTITLE(\"{}\")", limpio(x))));
    if v.is_empty() {
        return String::new();
    }
    v.extend(p.desde.map(|a| format!("PUBYEAR > {}", a - 1)));
    v.extend(p.hasta.map(|a| format!("PUBYEAR < {}", a + 1)));
    let lenguas: Vec<String> = p.idiomas.iter().filter_map(|i| idioma(i)).map(|x| format!("LANGUAGE({x})")).collect();
    if !lenguas.is_empty() {
        v.push(format!("({})", lenguas.join(" OR ")));
    }
    match p.tipo.as_str() {
        "article" => v.push("DOCTYPE(ar)".into()),
        "review" => v.push("DOCTYPE(re)".into()),
        _ => {}
    }
    if !p.paises.is_empty() {
        v.push(format!("AFFILCOUNTRY({})", super::regional::nombres(&p.paises).iter().map(|n| format!("\"{n}\"")).collect::<Vec<_>>().join(" OR ")));
    }
    if p.abierto {
        v.push("OPENACCESS(1)".into());
    }
    v.join(" AND ")
}

pub fn pedido(f: &Fuentes, c: &Cred, p: &Peticion) -> Pet {
    let cuantas = p.por_fuente.clamp(1, 100);
    Pet::nueva(Fuente::Scopus, format!("{}/content/search/scopus", f.urls.scopus))
        .param("query", consulta(p))
        .param("view", "STANDARD")
        .param("count", cuantas.to_string())
        .param("start", ((p.pagina.max(1) as usize - 1) * cuantas).to_string())
        .param("sort", match p.orden {
            Orden::Citas => "-citedby-count",
            Orden::Recientes => "-coverDate",
            _ => "relevancy",
        })
        .cabecera("X-ELS-APIKey", &c.scopus_clave)
        .cabecera("X-ELS-Insttoken", &c.scopus_institucion)
        .vigencia(86_400)
}

/// «Steger M.F.» → «Steger, M. F.»
fn primer_autor(n: &str) -> String {
    match n.trim().rsplit_once(' ') {
        Some((ap, ini)) if ini.ends_with('.') && !ap.ends_with(',') => format!("{ap}, {}", ini.split_inclusive('.').collect::<Vec<_>>().join(" ")),
        _ => n.trim().to_string(),
    }
}

pub fn desde_json(e: &Value) -> Option<ObraFuente> {
    let t = |k: &str| e[k].as_str().unwrap_or("").trim().to_string();
    let titulo = super::titulo_limpio(&t("dc:title"));
    if titulo.is_empty() {
        return None; // también la entrada única que dice que no hay resultados
    }
    let tipo = match t("subtype").as_str() {
        "re" => "review",
        "bk" => "book",
        "ch" => "chapter",
        "cp" => "conference",
        _ => "article",
    };
    let r = Referencia {
        titulo,
        autores: primer_autor(&t("dc:creator")),
        anio: t("prism:coverDate").get(..4).and_then(|a| a.parse().ok()),
        doi: crate::texto::limpiar_doi(&t("prism:doi")),
        revista: t("prism:publicationName"),
        volumen: t("prism:volume"),
        numero: t("prism:issueIdentifier"),
        paginas: t("prism:pageRange"),
        tipo: tipo.into(),
        ..Default::default()
    };
    let mut o = ObraFuente::nueva(Fuente::Scopus, r);
    o.citas = t("citedby-count").parse().or_else(|_| e["citedby-count"].as_i64().ok_or(())).unwrap_or(0);
    o.abierto = e["openaccessFlag"] == true || t("openaccess") == "1";
    o.ids.pmid = t("pubmed-id");
    o.url = e["link"].as_array().into_iter().flatten().find(|l| l["@ref"] == "scopus").and_then(|l| l["@href"].as_str()).unwrap_or("").to_string();
    Some(o)
}

pub fn convertir(v: &Value, desplazamiento: u32) -> (u64, Vec<ObraFuente>) {
    let r = &v["search-results"];
    let total = r["opensearch:totalResults"].as_str().and_then(|x| x.parse().ok()).or(r["opensearch:totalResults"].as_u64()).unwrap_or(0);
    let mut obras: Vec<ObraFuente> = r["entry"].as_array().into_iter().flatten().filter_map(desde_json).collect();
    obras.iter_mut().enumerate().for_each(|(i, o)| o.puesto = desplazamiento + i as u32 + 1);
    (total, obras)
}

pub async fn buscar(f: &Fuentes, c: &Cred, p: &Peticion) -> Result<ResFuente, ErrorFuente> {
    if c.scopus_clave.is_empty() {
        return Err(ErrorFuente::SinClave);
    }
    let mut pet = pedido(f, c, p);
    if pet.params[0].1.is_empty() {
        return Err(ErrorFuente::Respuesta("la consulta no tiene palabras que buscar".into()));
    }
    if p.sin_cache {
        pet.vigencia = 0;
    }
    let r = f.pedir(&pet).await?;
    let (total, obras) = convertir(&r.json()?, (p.pagina.max(1) - 1) * p.por_fuente as u32);
    let mut e = EstadoFuente::nuevo(Fuente::Scopus);
    (e.total, e.recibidos, e.consulta_enviada, e.desde_cache) = (total, obras.len(), pet.enviada(), r.de_cache);
    Ok(ResFuente { estado: e, obras })
}

#[cfg(test)]
mod pruebas {
    use super::*;

    #[test]
    fn arma_la_consulta() {
        let p = |q: &str| Peticion { q: q.into(), ..Default::default() };
        assert_eq!(consulta(&p("sentido de vida")), "TITLE-ABS-KEY(sentido AND vida)");
        assert_eq!(consulta(&p("\"meaning in life\" (loneliness OR depression) NOT children")), "TITLE-ABS-KEY(\"meaning in life\" AND (loneliness OR depression) AND NOT children)");
        let q = Peticion { desde: Some(2015), hasta: Some(2020), idiomas: vec!["es".into(), "en".into()], tipo: "review".into(), abierto: true, ..p("purpose autor:Steger revista:\"Journal of Aging\"") };
        assert_eq!(consulta(&q), "TITLE-ABS-KEY(purpose) AND AUTH(Steger) AND SRCTITLE(\"Journal of Aging\") AND PUBYEAR > 2014 AND PUBYEAR < 2021 AND (LANGUAGE(spanish) OR LANGUAGE(english)) AND DOCTYPE(re) AND OPENACCESS(1)");
        assert_eq!(consulta(&p("NOT x")), "");
    }

    #[test]
    fn convierte_la_muestra_y_el_vacio() {
        let v: Value = serde_json::from_str(include_str!("../../tests/datos/fuentes/scopus.json")).unwrap();
        let (total, o) = convertir(&v, 25);
        assert_eq!((total, o.len(), o[0].puesto), (412, 2, 26));
        let r = &o[0].referencia;
        assert_eq!((r.autores.as_str(), r.anio, r.doi.as_str(), r.revista.as_str(), r.paginas.as_str()), ("Ejemplo, M. F.", Some(2019), "10.5555/ragis.sc.1", "Revista Inventada", "10-21"));
        assert_eq!((o[0].citas, o[0].abierto, o[0].url.as_str()), (37, true, "https://ejemplo.invalid/scopus/1"));
        assert_eq!(o[1].referencia.tipo, "review");
        let vacio = serde_json::json!({"search-results": {"opensearch:totalResults": "0", "entry": [{"error": "Result set was empty"}]}});
        assert_eq!(convertir(&vacio, 0).1.len(), 0);
    }
}
