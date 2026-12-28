//! EndNote: el XML que exporta y lo común con su formato de etiquetas.
use super::etiquetas::{gente, paginas_enteras, sin_punto, DeEndNote};
use super::*;
use crate::literatura::xml::sin_etiquetas;

pub(super) fn referencia(d: &DeEndNote) -> Referencia {
    let t = texto::normalizar(&d.tipo);
    let tipo = match t.trim() {
        "book" | "edited book" | "electronic book" | "conference proceedings" | "classical work" | "encyclopedia" | "dictionary" => "book",
        "book section" | "electronic book section" | "serial" => "chapter",
        "thesis" => "thesis",
        "conference paper" => "conference",
        "report" | "government document" | "standard" => "report",
        _ => "article",
    };
    let parte = matches!(tipo, "chapter" | "conference");
    let (mut autores, mut editores) = (gente(d.autores.clone()), gente(d.editores.clone()));
    // en un libro editado, EndNote guarda a los editores donde los autores
    if t.trim() == "edited book" && editores.is_empty() {
        editores = std::mem::take(&mut autores);
    }
    let doi = [texto::limpiar_doi(&d.doi)].into_iter().chain(d.direcciones.iter().filter_map(|u| texto::buscar_doi(u))).find(|x| !x.is_empty()).unwrap_or_default();
    let isbn = d.direcciones.iter().find_map(|x| identificar::isbn(x)).unwrap_or_default();
    Referencia {
        titulo: sin_punto(&d.titulo),
        autores,
        anio: texto::primer_anio(&d.anio),
        revista: match tipo {
            "book" | "thesis" | "report" => d.casa.clone(),
            "article" => d.fuente.clone(),
            _ => d.libro.clone(),
        },
        resumen: d.resumen.clone(),
        volumen: d.volumen.clone(),
        numero: d.numero.clone(),
        paginas: paginas_enteras(&d.paginas),
        tipo: tipo.into(),
        otro_id: identificar::elegir(&doi, &d.direcciones),
        doi,
        libro: if tipo == "article" {
            Libro { genero: if matches!(t.trim(), "web page" | "blog") { WEB.into() } else { String::new() }, ..Default::default() }
        } else {
            Libro { editores, editorial: if parte { d.casa.clone() } else { String::new() }, edicion: d.edicion.clone(), lugar: d.lugar.clone(), genero: if matches!(tipo, "thesis" | "report") { d.genero.clone() } else { String::new() }, isbn, traductores: gente(d.traductores.clone()), anio_original: anio_original(&d.original), en_prensa: false }
        },
        ..Default::default()
    }
    .con_prensa(&[&d.anio])
}

/// Lo de dentro de cada `<etiqueta …>…</etiqueta>`, en orden. No las hay unas dentro de otras con el mismo nombre.
fn bloques<'a>(t: &'a str, etiqueta: &str) -> Vec<&'a str> {
    let (abre, cierra) = (format!("<{etiqueta}"), format!("</{etiqueta}>"));
    let (mut v, mut i) = (vec![], 0);
    while let Some(p) = t[i..].find(&abre).map(|p| i + p + abre.len()) {
        i = p;
        // «<title» también empieza «<titles>»
        if !t[p..].starts_with(['>', ' ', '\n', '\t', '\r']) {
            continue;
        }
        let Some(a) = t[p..].find('>').map(|x| p + x + 1) else { break };
        if t[..a].ends_with("/>") {
            continue;
        }
        let Some(z) = t[a..].find(&cierra).map(|x| a + x) else { break };
        v.push(&t[a..z]);
        i = z + cierra.len();
    }
    v
}

pub(super) fn leer(t: &str) -> Vec<Referencia> {
    let nombre = regex::Regex::new(r#"<ref-type[^>]*\bname="([^"]*)""#).expect("expresión fija");
    bloques(t, "record")
        .iter()
        .map(|r| {
            let dentro = |de: &str, cada: &str| -> Vec<String> { bloques(r, de).iter().flat_map(|x| bloques(x, cada)).map(sin_etiquetas).filter(|x| !x.is_empty()).collect() };
            let uno = |k: &str| bloques(r, k).first().map(|x| sin_etiquetas(x)).unwrap_or_default();
            let (segundo, revista) = (uno("secondary-title"), uno("full-title"));
            referencia(&DeEndNote {
                tipo: nombre.captures(r).map(|c| c[1].to_string()).unwrap_or_default(),
                titulo: dentro("titles", "title").into_iter().next().unwrap_or_default(),
                autores: dentro("authors", "author"),
                editores: dentro("secondary-authors", "author"),
                anio: uno("year"),
                fuente: if segundo.is_empty() { revista } else { segundo.clone() },
                libro: segundo,
                volumen: uno("volume"),
                numero: uno("number"),
                paginas: uno("pages"),
                doi: uno("electronic-resource-num"),
                direcciones: [dentro("urls", "url"), vec![uno("isbn")]].concat(),
                resumen: uno("abstract"),
                casa: uno("publisher"),
                lugar: uno("pub-location"),
                edicion: uno("edition"),
                genero: uno("work-type"),
                traductores: dentro("subsidiary-authors", "author"),
                original: uno("orig-pub"),
            })
        })
        .collect()
}
