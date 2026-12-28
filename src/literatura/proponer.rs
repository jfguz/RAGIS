//! Una referencia sin DOI: se busca en Crossref y se dice si es la misma obra o una casi igual con otros datos.
use super::fusion::{norm_titulo, similitud};
use super::http::{Fuentes, Pet};
use super::{crossref, Cred, Fuente};
use crate::formatos::Referencia;

/// La obra de Crossref que corresponde a la referencia. `aviso`, en qué no coincide; vacío si coincide todo.
#[derive(Debug, Clone)]
pub struct Propuesta {
    pub doi: String,
    pub obra: Referencia,
    pub aviso: String,
}

/// `Ok(None)`: no está. `Err`: no se pudo preguntar, que no es lo mismo que no encontrarla.
pub async fn proponer_doi(f: &Fuentes, c: &Cred, linea: &str, titulo: &str, anio: i64) -> Result<Option<Propuesta>, String> {
    let pet = Pet::nueva(Fuente::Crossref, format!("{}/works", f.urls.crossref))
        .param("query.bibliographic", linea.chars().take(300).collect::<String>())
        .param("rows", "3")
        .param("select", crossref::SELECCION)
        .secreto("mailto", &c.correo)
        .vigencia(7 * 86_400);
    let v = f.pedir(&pet).await.map_err(|e| format!("{e:?}"))?.json().map_err(|e| format!("{e:?}"))?;
    Ok(elegir(crossref::convertir(&v, false, 0).1.into_iter().map(|o| o.referencia).collect(), linea, titulo, anio))
}

/// La misma obra: título (≥ 0,90), año, revista y primer autor. Así no se propone el DOI de una reseña del libro («Choice
/// Reviews») ni el de otra obra con el mismo título. Si solo fallan el año o la revista, se propone diciéndolo: puede ser una
/// errata, otra edición o una referencia inventada a medias.
fn elegir(obras: Vec<Referencia>, linea: &str, titulo: &str, anio: i64) -> Option<Propuesta> {
    let l = norm_titulo(linea);
    let revista_ok = |o: &Referencia| {
        let n = norm_titulo(&o.revista);
        o.revista.is_empty() || (!n.is_empty() && l.contains(&n))
    };
    let autor = |o: &Referencia| norm_titulo(o.autores.split([';', ',']).next().unwrap_or("")).replace(' ', "");
    let autor_esta = |o: &Referencia| l.replace(' ', "").contains(&autor(o));
    let propone = |o: &Referencia, aviso: String| Some(Propuesta { doi: o.doi.clone(), obra: o.clone(), aviso });
    if let Some(o) = obras.iter().find(|o| similitud(titulo, &o.titulo) >= 0.90 && o.anio == Some(anio) && revista_ok(o) && autor_esta(o)) {
        return propone(o, String::new());
    }
    let o = obras.iter().find(|o| similitud(titulo, &o.titulo) >= 0.95 && norm_titulo(&o.titulo).split(' ').count() >= 4 && !autor(o).is_empty() && autor_esta(o))?;
    let aviso = match (o.anio.filter(|a| *a != anio), revista_ok(o)) {
        (Some(a), true) => format!("Crossref tiene una casi igual, pero de {a}. DOI: {}", o.doi),
        (Some(a), false) => format!("Crossref tiene una casi igual, pero de {a} y en «{}». DOI: {}", o.revista, o.doi),
        (None, _) => format!("Crossref tiene una casi igual, pero en «{}». DOI: {}", o.revista, o.doi),
    };
    propone(o, aviso)
}

#[cfg(test)]
mod pruebas {
    use super::*;

    #[test]
    fn la_misma_o_una_casi_igual() {
        let titulo = "Un estudio inventado del propósito y la inflamación crónica";
        let obra = |t: &str, a: &str, y: i64, r: &str| Referencia { titulo: t.into(), autores: a.into(), anio: Some(y), revista: r.into(), doi: "10.5555/x".into(), ..Default::default() };
        let buena = obra(titulo, "Pruebález, Marta; Otra, Ana", 2015, "Revista de Prueba");
        let ve = |o: &Referencia, linea: &str, y: i64| elegir(vec![o.clone()], linea, titulo, y).map(|p| p.aviso);
        let linea = |y: i64, r: &str| format!("Pruebález, M. y Otra, A. ({y}). {titulo}. {r}, 3(2), 1-9.");
        assert_eq!(ve(&buena, &linea(2015, "Revista de Prueba"), 2015).unwrap(), "");
        assert_eq!(ve(&buena, &linea(2017, "Revista de Prueba"), 2017).unwrap(), "Crossref tiene una casi igual, pero de 2015. DOI: 10.5555/x");
        assert_eq!(ve(&buena, &linea(2017, "Otra Revista"), 2017).unwrap(), "Crossref tiene una casi igual, pero de 2015 y en «Revista de Prueba». DOI: 10.5555/x");
        assert_eq!(ve(&buena, &linea(2015, "Otra Revista"), 2015).unwrap(), "Crossref tiene una casi igual, pero en «Revista de Prueba». DOI: 10.5555/x");
        // una reseña lleva el título del libro y la firma otra persona; un título corto se repite; otro título es otra obra
        assert!(ve(&obra(titulo, "Reseñador, Luis", 2015, "Choice Reviews"), &linea(2015, "Editorial"), 2015).is_none());
        assert!(elegir(vec![obra("Meaning in life", "Pruebález, Marta", 2012, "X")], "Pruebález, M. (2015). Meaning in life. Y.", "Meaning in life", 2015).is_none());
        assert!(ve(&obra("Otro estudio distinto sobre la vejez y el ocio", "Pruebález, Marta", 2015, "Revista de Prueba"), &linea(2015, "Revista de Prueba"), 2015).is_none());
    }
}
