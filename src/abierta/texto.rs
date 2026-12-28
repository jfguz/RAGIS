//! Qué se lee de cada estudio: su resumen o, si no basta y está abierto en Europe PMC, los párrafos de su texto que tratan de lo
//! que se pregunta. Se dice siempre cuál de los dos: un resumen no es el artículo.
use crate::literatura::http::{Fuentes, Pet};
use crate::literatura::{xml, Fuente};
use crate::texto::terminos;

/// Con menos letras no es un resumen: suele ser un aviso de la editorial.
pub const MINIMO: usize = 200;
const PARRAFOS: usize = 6;
const LETRAS: usize = 4500;

/// Los párrafos del texto abierto que más hablan de `busca`, en su orden. Solo lo que Europe PMC ofrece con licencia abierta.
pub async fn abierto(f: &Fuentes, pmcid: &str, busca: &str) -> Option<String> {
    let pmcid = pmcid.trim().to_uppercase();
    let numero = pmcid.strip_prefix("PMC")?;
    if numero.is_empty() || !numero.chars().all(|c| c.is_ascii_digit()) {
        return None;
    }
    let pet = Pet::nueva(Fuente::EuropePmc, format!("{}/{pmcid}/fullTextXML", f.urls.europepmc)).aceptar("application/xml").vigencia(30 * 86_400);
    elegir(&f.pedir(&pet).await.ok()?.texto(), busca)
}

fn elegir(x: &str, busca: &str) -> Option<String> {
    let (_, cuerpo) = xml::bloques(x, "body").into_iter().next()?;
    let terminos = terminos(busca);
    let mut v: Vec<(usize, usize, String)> = xml::bloques(cuerpo, "p")
        .into_iter()
        .map(|(_, p)| xml::sin_etiquetas(p))
        .filter(|p| p.chars().count() >= 120)
        .enumerate()
        .map(|(i, p)| {
            let llano = crate::texto::normalizar(&p);
            (terminos.iter().filter(|t| llano.contains(t.as_str())).count(), i, p)
        })
        .filter(|(n, ..)| *n > 0)
        .collect();
    // de los que hablan de lo mismo, antes los del final: los resultados y la discusión van detrás de la introducción
    v.sort_by(|a, b| b.0.cmp(&a.0).then(b.1.cmp(&a.1)));
    v.truncate(PARRAFOS);
    v.sort_by_key(|(_, i, _)| *i);
    let mut t = String::new();
    for (_, _, p) in v {
        if t.chars().count() + p.chars().count() > LETRAS {
            break;
        }
        t += &(p + "\n");
    }
    (!t.is_empty()).then(|| t.trim_end().to_string())
}

#[cfg(test)]
mod pruebas {
    use super::*;

    #[test]
    fn elige_los_parrafos_que_hablan_de_lo_que_se_pregunta() {
        let largo = |s: &str| format!("<p>{s} {}</p>", "relleno que no dice nada del asunto ".repeat(5));
        let x = format!("<article><front><abstract><p>loneliness mortality</p></abstract></front><body><sec><title>Results</title>{}{}{}</sec></body><back><ref-list><p>loneliness mortality</p></ref-list></back></article>",
            largo("Weather was fine."), largo("Loneliness predicted <italic>mortality</italic> (p <.05)."), "<p>corto loneliness</p>");
        let t = elegir(&x, "loneliness mortality").unwrap();
        assert!(t.starts_with("Loneliness predicted mortality (p <.05)."), "{t}");
        assert!(!t.contains("Weather") && !t.contains("corto") && t.lines().count() == 1);
        assert_eq!(elegir("<article><front/></article>", "x"), None);
    }
}
