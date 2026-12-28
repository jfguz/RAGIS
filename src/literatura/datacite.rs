//! DataCite: registra los DOI de tesis, conjuntos de datos y preprints de repositorios. No se busca en ella (mucho ruido
//! en búsquedas temáticas): sirve para comprobar y completar los DOI de los que es la agencia.
use super::http::{codificar, ErrorFuente, Fuentes, Pet};
use super::{Fuente, ObraFuente};
use crate::formatos::Referencia;
use serde_json::Value;

pub fn desde_json(d: &Value) -> Option<ObraFuente> {
    let a = &d["attributes"];
    let titulo = super::titulo_limpio(a["titles"][0]["title"].as_str().unwrap_or(""));
    if titulo.is_empty() {
        return None;
    }
    let autores = a["creators"]
        .as_array()
        .map(|c| {
            c.iter()
                .filter_map(|x| {
                    let n = x["name"].as_str().unwrap_or("").trim();
                    if n.is_empty() {
                        None
                    } else if x["nameType"].as_str() == Some("Organizational") || n.contains(',') {
                        Some(n.to_string())
                    } else {
                        Some(crate::formatos::invertir_nombre(n))
                    }
                })
                .collect::<Vec<_>>()
                .join("; ")
        })
        .unwrap_or_default();
    let general = a["types"]["resourceTypeGeneral"].as_str().unwrap_or("");
    let tipo = match general {
        "Dissertation" => "thesis",
        "Book" => "book",
        "BookChapter" => "chapter",
        "ConferencePaper" | "ConferenceProceeding" => "conference",
        "Report" => "report",
        _ => "article",
    };
    let resumen = a["descriptions"].as_array().and_then(|l| l.iter().find(|x| x["descriptionType"].as_str() == Some("Abstract"))).and_then(|x| x["description"].as_str()).unwrap_or("").trim().to_string();
    let referencia = Referencia {
        titulo,
        autores,
        anio: a["publicationYear"].as_i64(),
        doi: crate::texto::limpiar_doi(a["doi"].as_str().unwrap_or("")),
        revista: a["container"]["title"].as_str().or(a["publisher"].as_str()).unwrap_or("").to_string(),
        resumen,
        volumen: String::new(),
        numero: String::new(),
        paginas: String::new(),
        tipo: tipo.into(),
        ..Default::default()
    };
    let mut o = ObraFuente::nueva(Fuente::DataCite, referencia);
    o.citas = a["citationCount"].as_i64().unwrap_or(0);
    o.idioma = a["language"].as_str().unwrap_or("").to_string();
    o.preprint = general == "Preprint";
    o.url = a["url"].as_str().map(String::from).unwrap_or_else(|| crate::formatos::enlace_doi(&o.referencia.doi));
    Some(o)
}

/// Ficha de un DOI registrado en DataCite.
pub async fn obra(f: &Fuentes, doi: &str) -> Result<ObraFuente, ErrorFuente> {
    let url = format!("{}/dois/{}", f.urls.datacite, codificar(doi, true));
    let v = f.pedir(&Pet::nueva(Fuente::DataCite, url).vigencia(30 * 86_400)).await?.json()?;
    desde_json(&v["data"]).ok_or_else(|| ErrorFuente::Respuesta("la ficha no trae título".into()))
}

#[cfg(test)]
mod pruebas {
    use super::*;

    #[test]
    fn convierte_la_muestra() {
        let v: Value = serde_json::from_str(include_str!("../../tests/datos/fuentes/datacite.json")).unwrap();
        let o = &desde_json(&v["data"][0]).unwrap();
        assert_eq!(o.referencia.titulo, "Tesis inventada sobre la hemodiálisis");
        assert_eq!(o.referencia.autores, "Muestra, Rebeca");
        assert_eq!((o.referencia.tipo.as_str(), o.referencia.anio, o.referencia.doi.as_str()), ("thesis", Some(2011), "10.5555/ragis.dc.1"));
        assert!(o.referencia.resumen.starts_with("Resumen inventado"));
        assert_eq!(o.referencia.revista, "Universidad Imaginaria");
    }
}
