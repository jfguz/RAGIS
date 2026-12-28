//! DOAJ: revistas de acceso abierto revisadas, con buena cobertura iberoamericana. Todo lo que devuelve es abierto.
use super::http::{codificar, ErrorFuente, Fuentes, Pet};
use super::consulta::Consulta;
use super::{Cred, EstadoFuente, Fuente, ObraFuente, Peticion, ResFuente};
use crate::formatos::{invertir_nombre, Referencia};
use serde_json::Value;

/// La búsqueda de DOAJ usa la sintaxis de Elasticsearch: del texto del usuario se quitan los signos con significado
/// especial (se cambian por espacios) para que nunca rompan la consulta.
pub fn texto_seguro(q: &str) -> String {
    let limpio: String = q.chars().map(|c| if "+-=&|><!(){}[]^\"~*?:\\/".contains(c) { ' ' } else { c }).collect();
    limpio.split_whitespace().filter(|w| !matches!(*w, "AND" | "OR" | "NOT")).collect::<Vec<_>>().join(" ")
}

pub fn consulta(p: &Peticion) -> String {
    let c = Consulta::leer(&p.q);
    let mut partes = vec![texto_seguro(&c.plana())];
    partes.extend(c.autor.iter().map(|a| format!("bibjson.author.name:({})", texto_seguro(a))));
    partes.extend(c.titulo.iter().map(|t| format!("bibjson.title:({})", texto_seguro(t))));
    partes.extend(c.revista.iter().map(|r| format!("bibjson.journal.title:({})", texto_seguro(r))));
    partes.retain(|x| !x.is_empty());
    let mut q = partes.join(" AND ");
    if p.desde.is_some() || p.hasta.is_some() {
        q.push_str(&format!(" AND bibjson.year:[{} TO {}]", p.desde.unwrap_or(1800), p.hasta.unwrap_or(3000)));
    }
    if !p.paises.is_empty() {
        q.push_str(&format!(" AND bibjson.journal.country:({})", p.paises.join(" OR ").to_uppercase()));
    }
    if !p.idiomas.is_empty() {
        // el idioma es el de la revista; el de la obra se mira al recibirla
        q.push_str(&format!(" AND bibjson.journal.language:({})", p.idiomas.join(" OR ").to_uppercase()));
    }
    q
}

pub fn pedido(f: &Fuentes, _c: &Cred, p: &Peticion) -> Pet {
    Pet::nueva(Fuente::Doaj, format!("{}/search/articles/{}", f.urls.doaj, codificar(&consulta(p), false)))
        .param("page", p.pagina.max(1).to_string())
        .param("pageSize", p.por_fuente.clamp(1, 100).to_string())
        .vigencia(86_400)
}

pub fn desde_json(r: &Value) -> Option<ObraFuente> {
    let b = &r["bibjson"];
    let titulo = super::titulo_limpio(b["title"].as_str().unwrap_or(""));
    if titulo.is_empty() {
        return None;
    }
    let mut doi = String::new();
    for i in b["identifier"].as_array().into_iter().flatten() {
        if i["type"].as_str() == Some("doi") {
            doi = crate::texto::limpiar_doi(i["id"].as_str().unwrap_or(""));
        }
    }
    let paginas = match (b["start_page"].as_str().unwrap_or(""), b["end_page"].as_str().unwrap_or("")) {
        (a, z) if !a.is_empty() && !z.is_empty() => format!("{a}-{z}"),
        (a, _) => a.to_string(),
    };
    let referencia = Referencia {
        titulo,
        autores: b["author"].as_array().map(|a| a.iter().filter_map(|x| x["name"].as_str()).map(|n| if n.contains(',') { n.to_string() } else { invertir_nombre(n) }).collect::<Vec<_>>().join("; ")).unwrap_or_default(),
        anio: b["year"].as_str().and_then(|s| s.parse().ok()).or_else(|| b["year"].as_i64()),
        doi,
        revista: b["journal"]["title"].as_str().unwrap_or("").to_string(),
        resumen: b["abstract"].as_str().unwrap_or("").trim().to_string(),
        volumen: b["journal"]["volume"].as_str().unwrap_or("").to_string(),
        numero: b["journal"]["number"].as_str().unwrap_or("").to_string(),
        paginas,
        tipo: "article".into(),
        ..Default::default()
    };
    let mut o = ObraFuente::nueva(Fuente::Doaj, referencia);
    o.abierto = true;
    o.url = b["link"].as_array().and_then(|l| l.iter().find_map(|x| x["url"].as_str())).map(String::from).unwrap_or_else(|| if o.referencia.doi.is_empty() { String::new() } else { format!("https://doi.org/{}", o.referencia.doi) });
    Some(o)
}

pub fn convertir(v: &Value, desplazamiento: u32) -> (u64, Vec<ObraFuente>) {
    let total = v["total"].as_u64().unwrap_or(0);
    let mut obras: Vec<ObraFuente> = v["results"].as_array().map(|a| a.iter().filter_map(desde_json).collect()).unwrap_or_default();
    for (i, o) in obras.iter_mut().enumerate() {
        o.puesto = desplazamiento + i as u32 + 1;
    }
    (total, obras)
}

pub async fn buscar(f: &Fuentes, c: &Cred, p: &Peticion) -> Result<ResFuente, ErrorFuente> {
    if texto_seguro(&p.q).is_empty() {
        return Err(ErrorFuente::Respuesta("la consulta no tiene palabras que buscar".into()));
    }
    let mut pet = pedido(f, c, p);
    if p.sin_cache {
        pet.vigencia = 0;
    }
    let r = f.pedir(&pet).await?;
    let (total, obras) = convertir(&r.json()?, (p.pagina.max(1) - 1) * p.por_fuente as u32);
    let mut e = EstadoFuente::nuevo(Fuente::Doaj);
    e.total = total;
    e.recibidos = obras.len();
    e.consulta_enviada = pet.enviada();
    e.desde_cache = r.de_cache;
    Ok(ResFuente { estado: e, obras })
}

#[cfg(test)]
mod pruebas {
    use super::*;

    #[test]
    fn escapa_la_sintaxis() {
        assert_eq!(texto_seguro("sentido: de/vida (adultos) AND \"mayores\" NOT x*"), "sentido de vida adultos mayores x");
        assert_eq!(texto_seguro("???"), "");
        let p = Peticion { q: "a:b".into(), desde: Some(2015), ..Default::default() };
        assert_eq!(consulta(&p), "a b AND bibjson.year:[2015 TO 3000]");
    }

    #[test]
    fn convierte_la_muestra() {
        let v: Value = serde_json::from_str(include_str!("../../tests/datos/fuentes/doaj.json")).unwrap();
        let (total, obras) = convertir(&v, 0);
        assert_eq!((total, obras.len()), (15355, 1));
        let o = &obras[0];
        assert_eq!(o.referencia.titulo, "Resiliencia inventada de una comunidad");
        assert_eq!(o.referencia.autores, "Ejemplo, Marta; Prueba, Juan Carlos");
        assert_eq!((o.referencia.anio, o.referencia.doi.as_str(), o.referencia.paginas.as_str(), o.abierto), (Some(2017), "10.5555/ragis.dj.1", "96-110", true));
        assert_eq!(o.url, "https://ejemplo.invalid/dj/uno");
    }
}
