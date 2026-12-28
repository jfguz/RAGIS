//! Lo latinoamericano. SciELO, Redalyc y LILACS no dejan buscar en ellas por programa (mirado el 26 de diciembre de 2026):
//! - SciELO: el `robots.txt` de su buscador solo admite a los grandes buscadores; su API abierta (ArticleMeta) entrega registros
//!   por ISSN o por número, pero no busca.
//! - Redalyc: su OAI-PMH entrega registros por revista y por fecha, pero no busca.
//! - LILACS: el buscador rechaza a los programas (403), y su API pide una clave que ya no tiene dónde pedirse.
//!
//! Se llega a sus revistas por OpenAlex, que sí lo permite, y se dice así: contar en un artículo que se buscó en LILACS sería
//! falso. Aquí está también el país, que cada base escribe a su manera.
use super::http::{ErrorFuente, Fuentes};
use super::{openalex, Cred, Fuente, Peticion, ResFuente};

/// América Latina y el Caribe, por su código de país.
pub const REGION: &[&str] = &["AR", "BO", "BR", "BZ", "CL", "CO", "CR", "CU", "DO", "EC", "GT", "GY", "HN", "HT", "JM", "MX", "NI", "PA", "PE", "PR", "PY", "SR", "SV", "TT", "UY", "VE"];

/// Los dos repositorios donde OpenAlex guarda lo que cosecha de Redalyc.
const REDALYC: &str = "S4377196100|S4306402163";

/// Lo que se le pide a OpenAlex para quedarse solo con esas revistas.
fn filtro(f: Fuente, paises: &[String]) -> String {
    let mut v: Vec<String> = match f {
        Fuente::Scielo => vec!["primary_location.source.listed_in:scielo".into()],
        Fuente::Redalyc => vec![format!("locations.source.id:{REDALYC}")],
        // el dominio 4 de OpenAlex son las ciencias de la salud
        _ => vec!["primary_topic.domain.id:4".into()],
    };
    if !paises.is_empty() {
        v.push(de_la_revista(paises));
    } else if f == Fuente::SaludRegional {
        v.push(de_la_revista(&REGION.iter().map(|x| x.to_string()).collect::<Vec<_>>()));
    }
    v.join(",")
}

/// Qué se consulta de verdad: se enseña al elegir la base y se guarda con la búsqueda.
pub fn nota(f: Fuente) -> &'static str {
    match f {
        Fuente::Scielo => "SciELO no deja que un programa busque en ella: RAGIS busca en sus revistas a través de OpenAlex.",
        Fuente::Redalyc => "Redalyc no tiene búsqueda para programas: RAGIS busca, a través de OpenAlex, en la parte de Redalyc que OpenAlex guarda.",
        Fuente::SaludRegional => "LILACS no deja que un programa busque en ella: en su lugar, RAGIS busca en las revistas de salud de América Latina y el Caribe a través de OpenAlex. No es lo mismo que buscar en LILACS.",
        _ => "",
    }
}

fn codigos(paises: &[String]) -> String {
    paises.iter().map(|p| p.to_lowercase()).collect::<Vec<_>>().join("|")
}

/// Publicado en una revista de esos países.
pub fn de_la_revista(paises: &[String]) -> String {
    format!("primary_location.source.country_code:{}", codigos(paises))
}

/// Firmado desde alguno de esos países.
pub fn de_quien_firma(paises: &[String]) -> String {
    format!("authorships.countries:{}", codigos(paises))
}

/// Los nombres en inglés, para las bases que buscan el país por su nombre en la dirección de quien firma.
pub fn nombres(paises: &[String]) -> Vec<String> {
    paises.iter().map(|p| crate::etica::informe::pais(p, true)).collect()
}

/// ¿Sabe esa base de qué país es una obra?
pub fn sabe_el_pais(f: Fuente) -> bool {
    !matches!(f, Fuente::Crossref | Fuente::Arxiv | Fuente::Wos)
}

pub async fn buscar(f: &Fuentes, c: &Cred, p: &Peticion, fu: Fuente) -> Result<ResFuente, ErrorFuente> {
    // el país de estas es el de la revista: así están hechas las colecciones de SciELO
    let sin_pais = Peticion { paises: vec![], ..p.clone() };
    let mut r = openalex::buscar_con(f, c, &sin_pais, &filtro(fu, &p.paises)).await?;
    r.estado.fuente = fu;
    r.estado.nombre = fu.nombre();
    r.obras.iter_mut().for_each(|o| o.fuente = fu);
    Ok(r)
}

#[cfg(test)]
mod pruebas {
    use super::*;

    #[test]
    fn cada_una_con_su_filtro_y_su_aviso() {
        let uy = vec!["UY".to_string(), "AR".to_string()];
        assert_eq!(filtro(Fuente::Scielo, &[]), "primary_location.source.listed_in:scielo");
        assert_eq!(filtro(Fuente::Redalyc, &uy), "locations.source.id:S4377196100|S4306402163,primary_location.source.country_code:uy|ar");
        assert!(filtro(Fuente::SaludRegional, &[]).starts_with("primary_topic.domain.id:4,primary_location.source.country_code:ar|bo|br"));
        assert_eq!(filtro(Fuente::SaludRegional, &uy), "primary_topic.domain.id:4,primary_location.source.country_code:uy|ar");
        for f in Fuente::TODAS {
            assert_eq!(f.por_openalex() && f != Fuente::OpenAlex, !nota(f).is_empty(), "{f:?}");
            // nadie puede acabar contando que buscó en LILACS
            assert!(!f.nombre().contains("LILACS"));
        }
        assert_eq!(nombres(&["DO".into()]), ["Dominican Republic"]);
    }
}
