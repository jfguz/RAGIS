//! Web of Science (Starter API), con la clave de cada persona. No devuelve resúmenes; las citas, solo con los planes de
//! institución. Descripción de la API: developer.clarivate.com/apis/wos-starter, leída el 23-12-2026.
use super::consulta::Consulta;
use super::http::{ErrorFuente, Fuentes, Pet};
use super::{Cred, EstadoFuente, Fuente, ObraFuente, Orden, Peticion, ResFuente};
use crate::formatos::{invertir_nombre, Referencia};
use serde_json::Value;

pub fn consulta(p: &Peticion) -> String {
    let c = Consulta::leer(&p.q);
    let mut v: Vec<String> = vec![];
    let temas = c.explicita("NOT");
    if !temas.is_empty() {
        v.push(format!("TS=({temas})"));
    }
    let limpio = |s: &str| s.replace(['(', ')', '=', '"'], " ").split_whitespace().collect::<Vec<_>>().join(" ");
    v.extend(c.autor.iter().map(|x| format!("AU=({})", limpio(x))));
    v.extend(c.titulo.iter().map(|x| format!("TI=(\"{}\")", limpio(x))));
    v.extend(c.revista.iter().map(|x| format!("SO=(\"{}\")", limpio(x))));
    if v.is_empty() {
        return String::new();
    }
    match p.tipo.as_str() {
        "article" => v.push("DT=(Article)".into()),
        "review" => v.push("DT=(Review)".into()),
        _ => {}
    }
    v.join(" AND ")
}

/// Lo más que da por página.
const TOPE: usize = 50;

pub fn pedido(f: &Fuentes, c: &Cred, p: &Peticion) -> Pet {
    let pet = Pet::nueva(Fuente::Wos, format!("{}/documents", f.urls.wos))
        .param("q", consulta(p))
        .param("db", "WOS")
        .param("limit", p.por_fuente.clamp(1, TOPE).to_string())
        .param("page", p.pagina.max(1).to_string())
        .param("sortField", match p.orden {
            Orden::Citas => "TC+D",
            Orden::Recientes => "PY+D",
            _ => "RS+D",
        })
        .cabecera("X-ApiKey", &c.wos_clave)
        .vigencia(86_400);
    if p.desde.is_none() && p.hasta.is_none() {
        return pet;
    }
    let este = crate::util::fecha(crate::util::ahora())[..4].parse().unwrap_or(2026);
    pet.param("publishTimeSpan", format!("{}-01-01+{}-12-31", p.desde.unwrap_or(1900), p.hasta.unwrap_or(este)))
}

pub fn desde_json(h: &Value) -> Option<ObraFuente> {
    let t = |v: &Value| v.as_str().unwrap_or("").trim().to_string();
    let titulo = super::titulo_limpio(&t(&h["title"]));
    if titulo.is_empty() {
        return None;
    }
    let s = &h["source"];
    let tipos: Vec<String> = h["types"].as_array().into_iter().flatten().map(|x| t(x).to_lowercase()).collect();
    let tipo = [("review", "review"), ("book chapter", "chapter"), ("book", "book"), ("proceedings", "conference")].iter().find(|(k, _)| tipos.iter().any(|x| x.starts_with(k) && *x != "book review")).map_or("article", |x| x.1);
    let r = Referencia {
        titulo,
        autores: h["names"]["authors"].as_array().into_iter().flatten().map(|a| t(&a["displayName"])).filter(|n| !n.is_empty()).map(|n| if n.contains(',') { n } else { invertir_nombre(&n) }).collect::<Vec<_>>().join("; "),
        anio: s["publishYear"].as_i64(),
        doi: crate::texto::limpiar_doi(&t(&h["identifiers"]["doi"])),
        revista: t(&s["sourceTitle"]),
        volumen: t(&s["volume"]),
        numero: t(&s["issue"]),
        paginas: t(&s["pages"]["range"]),
        tipo: tipo.into(),
        ..Default::default()
    };
    let mut o = ObraFuente::nueva(Fuente::Wos, r);
    o.ids.pmid = t(&h["identifiers"]["pmid"]).trim_start_matches("MEDLINE:").to_string();
    o.citas = h["citations"].as_array().into_iter().flatten().filter_map(|c| c["count"].as_i64()).max().unwrap_or(0);
    o.url = t(&h["links"]["record"]);
    Some(o)
}

pub fn convertir(v: &Value, desplazamiento: u32) -> (u64, Vec<ObraFuente>) {
    let mut obras: Vec<ObraFuente> = v["hits"].as_array().into_iter().flatten().filter_map(desde_json).collect();
    obras.iter_mut().enumerate().for_each(|(i, o)| o.puesto = desplazamiento + i as u32 + 1);
    (v["metadata"]["total"].as_u64().unwrap_or(0), obras)
}

pub async fn buscar(f: &Fuentes, c: &Cred, p: &Peticion) -> Result<ResFuente, ErrorFuente> {
    if c.wos_clave.is_empty() {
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
    let (total, obras) = convertir(&r.json()?, (p.pagina.max(1) - 1) * p.por_fuente.min(TOPE) as u32);
    let mut e = EstadoFuente::nuevo(Fuente::Wos);
    (e.total, e.recibidos, e.consulta_enviada, e.desde_cache) = (total, obras.len(), pet.enviada(), r.de_cache);
    Ok(ResFuente { estado: e, obras })
}

#[cfg(test)]
mod pruebas {
    use super::*;

    #[test]
    fn arma_la_consulta() {
        let p = Peticion { q: "\"meaning in life\" aging OR purpose autor:Steger".into(), tipo: "article".into(), ..Default::default() };
        assert_eq!(consulta(&p), "TS=((\"meaning in life\" AND aging) OR purpose) AND AU=(Steger) AND DT=(Article)");
    }

    #[test]
    fn convierte_la_muestra() {
        let v: Value = serde_json::from_str(include_str!("../../tests/datos/fuentes/wos.json")).unwrap();
        let (total, o) = convertir(&v, 0);
        assert_eq!((total, o.len()), (88, 1));
        let r = &o[0].referencia;
        assert_eq!((r.autores.as_str(), r.anio, r.doi.as_str(), r.revista.as_str(), r.paginas.as_str(), r.tipo.as_str()), ("Ejemplo, Marta; Prueba, Juan", Some(2021), "10.5555/ragis.ws.1", "REVISTA INVENTADA", "1-9", "review"));
        assert_eq!((o[0].citas, o[0].ids.pmid.as_str(), o[0].url.as_str()), (12, "31234567", "https://ejemplo.invalid/wos/1"));
    }
}
