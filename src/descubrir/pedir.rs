//! Lo que se pregunta a OpenAlex y a Crossref. Una obra suelta no gasta cupo en OpenAlex; una lista gasta 0,0001 $ (sin clave
//! hay 0,10 $ al día para toda la red). Por eso se pide de cien en cien y se guarda todo.
use super::tablas::Lista;
use super::Obra;
use crate::literatura::http::{codificar, ErrorFuente, Fuentes, Pet};
use crate::literatura::{crossref, id_final, openalex, Cred, Fuente};
use crate::texto::limpiar_doi;
use serde_json::Value;

/// Lo más que da OpenAlex de una vez, y lo más que admite en una alternativa «a|b|c».
pub const POR_PAGINA: usize = 100;
/// Copias de otras obras, avisos y portadas: citan lo mismo que el artículo al que acompañan y harían de puente falso.
pub const SIN_COPIAS: &str = "type:!peer-review,type:!paratext,type:!erratum,type:!retraction";
const CAMPOS: &str = "id,doi,title,display_name,publication_year,authorships,primary_location,cited_by_count,open_access,type,biblio,is_retracted,language,is_paratext,ids,best_oa_location,referenced_works";
pub const RECIENTES: &str = "publication_date:desc";

fn obra(w: &Value) -> Option<Obra> {
    let mut o = Obra::from(openalex::desde_json(w)?);
    o.clase = w["type"].as_str().unwrap_or("").to_string();
    o.refs = w["referenced_works"].as_array().into_iter().flatten().filter_map(|x| x.as_str()).map(id_final).collect();
    (!o.id.is_empty()).then_some(o)
}

fn pet(c: &Cred, url: String) -> Pet {
    Pet::nueva(Fuente::OpenAlex, url).secreto("api_key", &c.openalex_clave)
}

/// Una obra por «doi:10…», «pmid:…» o «W…». Nada si OpenAlex no la conoce.
pub async fn una(f: &Fuentes, c: &Cred, id: &str) -> Result<Option<Obra>, ErrorFuente> {
    match f.pedir(&pet(c, format!("{}/works/{}", f.urls.openalex, codificar(id, true).replacen("%3A", ":", 1))).param("select", CAMPOS)).await {
        Ok(r) => Ok(obra(&r.json()?)),
        Err(ErrorFuente::NoEncontrado) => Ok(None),
        Err(e) => Err(e),
    }
}

/// Las cien primeras obras de un filtro, y cuántas hay.
pub async fn lista(f: &Fuentes, c: &Cred, filtro: &str, orden: &str) -> Result<(i64, Vec<Obra>), ErrorFuente> {
    let v = f.pedir(&pet(c, format!("{}/works", f.urls.openalex)).param("filter", filtro).param("per-page", POR_PAGINA.to_string()).param("select", CAMPOS).param_si("sort", orden)).await?.json()?;
    let obras: Vec<Obra> = v["results"].as_array().into_iter().flatten().filter_map(obra).collect();
    Ok((v["meta"]["count"].as_i64().unwrap_or(obras.len() as i64), obras))
}

/// De todas las obras que citan a una, a cuáles otras citan más y cuántas veces: las doscientas primeras, contadas por
/// OpenAlex sobre el total. Una sola petición, aunque la citen miles.
pub async fn citadas_junto_a(f: &Fuentes, c: &Cred, id: &str) -> Result<Lista, ErrorFuente> {
    let v = f.pedir(&pet(c, format!("{}/works", f.urls.openalex)).param("filter", format!("cites:{id},{SIN_COPIAS}")).param("group_by", "referenced_works")).await?.json()?;
    let cuentas = v["group_by"].as_array().into_iter().flatten().map(|g| (id_final(g["key"].as_str().unwrap_or("")), g["count"].as_u64().unwrap_or(0) as u32)).filter(|(k, n)| k.starts_with('W') && *n > 0).collect();
    Ok(Lista { total: v["meta"]["count"].as_i64().unwrap_or(0), cuentas, ..Default::default() })
}

/// Los datos de unas obras de las que solo se tiene el identificador.
pub async fn fichas(f: &Fuentes, c: &Cred, ids: &[String]) -> Result<Vec<Obra>, ErrorFuente> {
    Ok(lista(f, c, &format!("openalex:{}", ids.join("|")), "").await?.1)
}

/// Lo que cita una obra según Crossref. Si OpenAlex responde, cada referencia con DOI pasa a su identificador; si no, se queda
/// con el DOI. Las que no llevan ni DOI ni título no se pueden reconocer. Devuelve las referencias y las obras nuevas.
pub async fn citadas_segun_crossref(f: &Fuentes, c: &Cred, doi: &str, con_openalex: bool) -> Result<(Vec<String>, Vec<Obra>), ErrorFuente> {
    let mut obras: Vec<Obra> = vec![];
    for r in crossref::lista_citada(f, c, doi).await?.unwrap_or_default() {
        let doi = if r.doi.contains([' ', '|']) { String::new() } else { limpiar_doi(&r.doi) };
        let titulo = if r.titulo.is_empty() { r.texto.clone() } else { r.titulo.clone() };
        if doi.is_empty() && r.titulo.split_whitespace().count() < 3 {
            continue;
        }
        let mut o = Obra { clase: String::new(), ..Default::default() };
        o.referencia.titulo = if titulo.is_empty() { doi.clone() } else { titulo };
        (o.referencia.autores, o.referencia.anio, o.referencia.revista, o.referencia.tipo) = (r.autor, r.anio, r.revista, "article".into());
        (o.referencia.doi, o.ids.doi) = (doi.clone(), doi.clone());
        o.id = if doi.is_empty() { crate::formatos::clave(&o.referencia.titulo, "", o.referencia.anio).replace(' ', "") } else { format!("doi:{doi}") };
        obras.push(o);
    }
    let dois: Vec<String> = obras.iter().map(|o| o.referencia.doi.clone()).filter(|d| !d.is_empty() && !d.contains(',')).collect();
    if con_openalex {
        for lote in dois.chunks(50) {
            // si esto falla queda lo que puso la editorial
            let Ok((_, v)) = lista(f, c, &format!("doi:{}", lote.join("|")), "").await else { break };
            for o in v {
                obras.iter_mut().filter(|x| x.referencia.doi == o.referencia.doi).for_each(|x| *x = o.clone());
            }
        }
    }
    let refs = super::tablas::sin_repetir(obras.iter().map(|o| o.id.clone()));
    Ok((refs, obras))
}
