//! El cuaderno de evidencia: el anexo que enseña, frase por frase, en qué artículo, en qué página y con qué palabras se apoya
//! un texto. Lo que no tiene respaldo también sale: es lo que un tribunal pregunta primero.
use crate::biblioteca::{self, Documento};
use crate::word::{literal, Bloque, Cita as Literal, Parrafo, Referencia as Ref, Tabla, Titulo};
use serde_json::Value;
use std::collections::BTreeSet;

pub fn cuaderno(v: &Value, docs: &[Documento], ingles: bool) -> Vec<Bloque> {
    let di = |es: &str, en: &str| if ingles { en.to_string() } else { es.to_string() };
    let t = |x: &Value| literal(x.as_str().unwrap_or(""));
    let vacio = vec![];
    let citas = v["citas"].as_array().unwrap_or(&vacio);
    let afirmaciones = v["afirmaciones"].as_array().unwrap_or(&vacio);
    let doc = |id: &Value| docs.iter().find(|d| Some(d.id) == id.as_i64());
    let pag = |x: &Value| x.as_i64().map(|p| format!("{} {p}", if ingles { "PDF p." } else { "p. del PDF" })).unwrap_or_default();
    let mut usadas: BTreeSet<i64> = BTreeSet::new();
    let mut b = vec![
        Titulo(1, di("Cuaderno de evidencia", "Evidence notebook")),
        Parrafo(format!("{}: {}. {}: {}.", di("Texto", "Text"), t(&v["archivo"]), di("Comprobado el", "Checked on"), crate::util::fecha(v["fecha"].as_i64().unwrap_or(0)))),
        Parrafo(di(
            "Cada frase del texto, con el artículo que la respalda y las palabras exactas de ese artículo. La comparación la propone un modelo de lenguaje y la revisa quien firma el texto.",
            "Each sentence of the text, with the article that supports it and the exact words of that article. The comparison is proposed by a language model and reviewed by the author of the text.",
        )),
    ];
    // en el orden del texto: las citas comprobadas y, de la pasada por la biblioteca, lo que respalda y no se cita
    let mut filas = vec![];
    for c in citas.iter().filter(|c| c["estado"] == "respalda") {
        usadas.extend(c["doc_id"].as_i64());
        filas.push(vec![t(&c["frase"]), t(&c["cita"]), t(&c["apoyo"]), pag(&c["pagina"])]);
    }
    if !citas.is_empty() {
        b.push(Titulo(2, di("Frases con su respaldo", "Sentences with their support")));
    }
    if filas.is_empty() && !citas.is_empty() {
        b.push(Parrafo(di("Ninguna cita del texto quedó respaldada por el texto de su artículo.", "No citation in the text was supported by the text of its article.")));
    } else if !filas.is_empty() {
        b.push(Tabla([vec![vec![di("Frase", "Sentence"), di("Cita", "Citation"), di("Lo que dice el artículo", "What the article says"), di("Página", "Page")]], filas].concat()));
    }
    let otras: Vec<Vec<String>> = afirmaciones
        .iter()
        .flat_map(|a| a["respaldos"].as_array().into_iter().flatten().filter(|f| f["citada"] != true).map(move |f| (a, f)))
        .map(|(a, f)| {
            usadas.extend(f["doc_id"].as_i64());
            vec![t(&a["frase"]), t(&f["cita"]), t(&f["apoyo"]), pag(&f["pagina"])]
        })
        .collect();
    if !otras.is_empty() {
        b.push(Titulo(2, di("Respaldo que tienes y el texto no cita", "Support you have and the text does not cite")));
        b.push(Tabla([vec![vec![di("Frase", "Sentence"), di("Artículo", "Article"), di("Lo que dice el artículo", "What the article says"), di("Página", "Page")]], otras].concat()));
    }
    let contrarias: Vec<(&Value, &Value)> = afirmaciones.iter().flat_map(|a| a["contrarios"].as_array().into_iter().flatten().map(move |f| (&a["frase"], f))).chain(citas.iter().filter(|c| c["estado"] == "contradice").map(|c| (&c["frase"], c))).collect();
    if !contrarias.is_empty() {
        b.push(Titulo(2, di("Lo que dice lo contrario", "What says the opposite")));
        for (frase, f) in contrarias {
            usadas.extend(f["doc_id"].as_i64());
            b.push(Parrafo(t(frase)));
            b.push(Literal(format!("{} ({}{})", t(&f["apoyo"]), t(&f["cita"]), Some(pag(&f["pagina"])).filter(|p| !p.is_empty()).map(|p| format!(", {p}")).unwrap_or_default())));
        }
    }
    let mut sin: Vec<String> = citas.iter().filter(|c| c["estado"] == "no_consta").map(|c| t(&c["frase"])).collect();
    sin.extend(afirmaciones.iter().filter(|a| a["respaldos"].as_array().is_none_or(|r| r.is_empty())).map(|a| t(&a["frase"])).filter(|f| !citas.iter().any(|c| c["estado"] == "respalda" && t(&c["frase"]) == *f)));
    let mut vistas = BTreeSet::new();
    sin.retain(|f| vistas.insert(f.clone()));
    if !sin.is_empty() {
        b.push(Titulo(2, di("Sin respaldo encontrado", "No support found")));
        b.extend(sin.into_iter().map(Bloque::Punto));
    }
    let obras: Vec<_> = usadas.iter().filter_map(|id| doc(&Value::from(*id))).map(biblioteca::a_referencia).collect();
    let mut refs: Vec<String> = crate::formatos::lista_apa(&obras, ingles).iter().map(|x| literal(&x.texto)).collect();
    refs.sort_by_cached_key(|r| crate::texto::clave_de_orden(r, ingles));
    if !refs.is_empty() {
        b.push(Titulo(2, di("Referencias", "References")));
        b.extend(refs.into_iter().map(Ref));
    }
    b
}
