//! Descarga de los metadatos completos de una o varias obras: RIS, BibTeX, CSL-JSON, CSV y JSON con todo.
use super::ficha::Ficha;
use crate::formatos;
use serde_json::{json, Value};

pub const FORMATOS: &[&str] = &["ris", "bibtex", "csl", "csv", "json", "apa"];

/// (nombre del archivo, tipo MIME, contenido)
pub fn escribir(formato: &str, f: &[Ficha], nombre: &str) -> Option<(String, &'static str, String)> {
    let refs = || f.iter().map(|x| x.referencia.clone()).collect::<Vec<_>>();
    Some(match formato {
        "ris" => (format!("{nombre}.ris"), "application/x-research-info-systems; charset=utf-8", f.iter().map(ris).collect()),
        "bibtex" => (format!("{nombre}.bib"), "application/x-bibtex; charset=utf-8", bibtex(f)),
        "csl" => (format!("{nombre}.csl.json"), "application/vnd.citationstyles.csl+json; charset=utf-8", serde_json::to_string_pretty(&f.iter().enumerate().map(|(i, x)| csl(x, i)).collect::<Vec<_>>()).ok()?),
        "csv" => (format!("{nombre}.csv"), "text/csv; charset=utf-8", csv(f)),
        "json" => (format!("{nombre}.json"), "application/json; charset=utf-8", serde_json::to_string_pretty(f).ok()?),
        "apa" => {
            let mut v: Vec<String> = formatos::lista_apa(&refs(), false).into_iter().map(|x| x.texto).collect();
            v.sort_by_key(|x| crate::texto::clave_de_orden(x, false));
            (format!("{nombre}-apa.txt"), "text/plain; charset=utf-8", v.join("\n\n"))
        }
        _ => return None,
    })
}

/// «10.1037/0022-0167.53.1.80» → «steger2006»: nombre de archivo reconocible.
pub fn nombre_de(f: &Ficha) -> String {
    let ap: String = super::fusion::norm_titulo(&formatos::apellido_cita(f.referencia.autores.split(';').next().unwrap_or(""))).replace(' ', "");
    let t: String = super::fusion::norm_titulo(&f.referencia.titulo).split_whitespace().filter(|p| p.len() > 3).take(4).collect::<Vec<_>>().join("-");
    let n = format!("{}{}-{t}", if ap.is_empty() { "obra".into() } else { ap }, f.referencia.anio.map(|a| a.to_string()).unwrap_or_default());
    n.chars().take(80).collect::<String>().trim_matches('-').to_string()
}

fn linea(s: &str) -> String {
    s.split_whitespace().collect::<Vec<_>>().join(" ")
}

fn ris(f: &Ficha) -> String {
    let base = formatos::escribir_ris(std::slice::from_ref(&f.referencia));
    let mut s = base.trim_end().trim_end_matches("ER  -").trim_end().to_string();
    let mut poner = |etq: &str, v: &str| {
        let v = linea(v);
        if !v.is_empty() {
            s.push_str(&format!("\n{etq}  - {v}"));
        }
    };
    poner("DA", &f.fecha.replace('-', "/"));
    if f.referencia.tipo == "article" {
        poner("PB", &f.referencia.libro.editorial);
    }
    f.issn.iter().chain(f.isbn.iter().filter(|x| !base.contains(&format!("\nSN  - {x}\n")))).for_each(|x| poner("SN", x));
    poner("LA", &f.idioma);
    f.palabras_clave.iter().chain(&f.mesh).for_each(|x| poner("KW", x));
    poner("UR", &if f.referencia.doi.is_empty() { f.url.clone() } else { crate::formatos::enlace_doi(&f.referencia.doi) });
    f.pdfs.iter().take(1).for_each(|x| poner("L1", &x.url));
    poner("AN", &f.ids.pmid);
    poner("C2", &f.ids.pmcid);
    f.autores_detalle.iter().flat_map(|a| &a.afiliaciones).take(50).for_each(|x| poner("AD", x));
    if f.retractado {
        poner("N1", "RETRACTADO");
    }
    s.push_str("\nER  - \n\n");
    s
}

fn bibtex(f: &[Ficha]) -> String {
    let base = formatos::escribir_bibtex(&f.iter().map(|x| x.referencia.clone()).collect::<Vec<_>>());
    let mut s = String::new();
    for (entrada, x) in base.split("\n}\n\n").filter(|e| !e.trim().is_empty()).zip(f) {
        s.push_str(entrada);
        let claves: Vec<&str> = x.palabras_clave.iter().chain(&x.mesh).map(String::as_str).collect();
        let editorial = if x.referencia.tipo == "article" { x.referencia.libro.editorial.clone() } else { String::new() };
        let isbn = if entrada.contains("\n  isbn = ") { String::new() } else { x.isbn.join(", ") };
        for (k, v) in [("date", x.fecha.clone()), ("publisher", editorial), ("issn", x.issn.join(", ")), ("isbn", isbn), ("langid", x.idioma.clone()), ("keywords", claves.join(", ")), ("pmid", x.ids.pmid.clone()), ("pmcid", x.ids.pmcid.clone()), ("abstract", x.referencia.resumen.clone())] {
            let v = formatos::escapar_bibtex(&linea(&v));
            if !v.is_empty() {
                s.push_str(&format!("\n  {k} = {{{v}}},"));
            }
        }
        s.push_str("\n}\n\n");
    }
    s
}

/// Un elemento CSL-JSON (Zotero, Pandoc, Word con Mendeley…).
pub fn csl(f: &Ficha, i: usize) -> Value {
    let r = &f.referencia;
    let tipo = match r.tipo.as_str() {
        "book" => "book",
        "chapter" => "chapter",
        "thesis" => "thesis",
        "conference" => "paper-conference",
        "report" => "report",
        _ if f.preprint => "article",
        _ => "article-journal",
    };
    let personas = |t: &str| t.split(';').map(str::trim).filter(|a| !a.is_empty()).map(|a| match a.split_once(',').filter(|_| !formatos::es_institucion(a)) {
        Some((f, g)) => json!({"family": f.trim(), "given": g.trim()}),
        None => json!({"literal": formatos::sin_marca(a)}),
    }).collect::<Vec<Value>>();
    let autores = personas(&r.autores);
    let partes: Vec<i64> = f.fecha.split('-').filter_map(|x| x.parse().ok()).collect();
    let partes = if partes.is_empty() { r.anio.into_iter().collect() } else { partes };
    let mut v = json!({"id": if r.doi.is_empty() { format!("obra-{}", i + 1) } else { r.doi.clone() }, "type": tipo, "title": r.titulo, "author": autores, "issued": {"date-parts": [partes]}});
    for (k, x) in [("container-title", r.revista.clone()), ("volume", r.volumen.clone()), ("issue", r.numero.clone()), ("page", r.paginas.clone()), ("DOI", r.doi.clone()), ("publisher", if r.libro.editorial.is_empty() { r.casa().to_string() } else { r.libro.editorial.clone() }), ("edition", r.libro.edicion.clone()), ("publisher-place", r.libro.lugar.clone()), ("genre", r.libro.genero.clone()), ("ISSN", f.issn.join(", ")), ("ISBN", f.isbn.join(", ")),
        ("language", f.idioma.clone()), ("abstract", r.resumen.clone()), ("keyword", f.palabras_clave.join(", ")), ("PMID", f.ids.pmid.clone()), ("PMCID", f.ids.pmcid.clone()), ("URL", f.url.clone())] {
        if !x.is_empty() {
            v[k] = json!(x);
        }
    }
    for (k, x) in [("editor", &r.libro.editores), ("translator", &r.libro.traductores)] {
        if !x.is_empty() {
            v[k] = json!(personas(x));
        }
    }
    if let Some(o) = r.original() {
        v["original-date"] = o.parse::<i64>().map_or_else(|_| json!({"literal": o}), |a| json!({"date-parts": [[a]]}));
    }
    v
}

fn csv(f: &[Ficha]) -> String {
    let titulos = ["titulo", "autores", "anio", "fecha", "revista", "volumen", "numero", "paginas", "doi", "pmid", "pmcid", "arxiv", "tipo", "clase_publicacion", "editorial", "issn", "isbn", "idioma", "licencia", "acceso_abierto", "via_abierta", "pdf", "palabras_clave", "mesh", "temas", "orcid", "afiliaciones", "financiadores", "citas", "referencias", "retractado", "resumen", "fuentes", "editores", "edicion", "lugar", "traductores", "anio_original"];
    let mut s = String::from("\u{feff}");
    s.push_str(&formatos::csv(&titulos.map(String::from)));
    s.push('\n');
    for x in f {
        let r = &x.referencia;
        let si = |b: bool| if b { "sí" } else { "no" }.to_string();
        let mut afi: Vec<String> = vec![];
        x.autores_detalle.iter().flat_map(|a| &a.afiliaciones).for_each(|a| {
            if !afi.contains(a) {
                afi.push(a.clone())
            }
        });
        let fila = vec![
            r.titulo.clone(), r.autores.clone(), r.anio.map(|a| a.to_string()).unwrap_or_default(), x.fecha.clone(), r.revista.clone(), r.volumen.clone(), r.numero.clone(), r.paginas.clone(), r.doi.clone(),
            x.ids.pmid.clone(), x.ids.pmcid.clone(), x.ids.arxiv.clone(), r.tipo.clone(), x.clase_publicacion.clone(), r.libro.editorial.clone(), x.issn.join("; "), x.isbn.join("; "), x.idioma.clone(), x.licencia.clone(),
            si(x.abierto), x.via_abierta.clone(), x.pdfs.first().map(|p| p.url.clone()).unwrap_or_default(), x.palabras_clave.join("; "), x.mesh.join("; "), x.temas.join("; "),
            x.autores_detalle.iter().filter(|a| !a.orcid.is_empty()).map(|a| format!("{}: {}", a.nombre, a.orcid)).collect::<Vec<_>>().join("; "), afi.join("; "),
            x.financiadores.iter().map(|y| if y.ayudas.is_empty() { y.nombre.clone() } else { format!("{} ({})", y.nombre, y.ayudas.join(", ")) }).collect::<Vec<_>>().join("; "),
            x.citas.to_string(), x.n_referencias.to_string(), si(x.retractado), r.resumen.clone(), x.fuentes.join("; "),
            r.libro.editores.clone(), r.libro.edicion.clone(), r.libro.lugar.clone(), r.libro.traductores.clone(), r.libro.anio_original.clone(),
        ];
        s.push_str(&formatos::csv(&fila));
        s.push('\n');
    }
    s
}

#[cfg(test)]
mod pruebas {
    use super::*;
    use crate::formatos::Referencia;
    use crate::literatura::{ficha::*, Ids};

    fn f() -> Ficha {
        Ficha {
            referencia: Referencia { titulo: "Sentido de vida & vejez".into(), autores: "Uno, Ana; Grupo X".into(), anio: Some(2021), doi: "10.5555/x".into(), revista: "Revista Z".into(), resumen: "Un  resumen\nde 50%".into(), volumen: "3".into(), tipo: "article".into(), libro: formatos::Libro { editorial: "Editorial Z".into(), ..Default::default() }, ..Default::default() },
            ids: Ids { doi: "10.5555/x".into(), pmid: "77".into(), ..Default::default() },
            issn: vec!["1111-2222".into()], fecha: "2021-05-03".into(), idioma: "es".into(), palabras_clave: vec!["vejez".into()], mesh: vec!["Aged".into()],
            autores_detalle: vec![Autor { nombre: "Uno, Ana".into(), orcid: "0000-0001-2345-6789".into(), afiliaciones: vec!["Universidad U".into()] }],
            financiadores: vec![Financiador { nombre: "Agencia".into(), ayudas: vec!["1".into()] }],
            ..Default::default()
        }
    }

    #[test]
    fn todos_los_formatos() {
        let (n, _, r) = escribir("ris", &[f(), f()], "busqueda").unwrap();
        assert_eq!(n, "busqueda.ris");
        assert!(r.contains("PB  - Editorial Z\nSN  - 1111-2222\nLA  - es\nKW  - vejez\nKW  - Aged\nUR  - https://doi.org/10.5555/x\nAN  - 77\nAD  - Universidad U\nER  - "), "{r}");
        assert_eq!(formatos::leer_ris(&r).len(), 2, "se vuelve a leer");
        let (_, _, b) = escribir("bibtex", &[f(), f()], "x").unwrap();
        assert!(b.contains("keywords = {vejez, Aged}") && b.contains("abstract = {Un resumen de 50\\%}") && b.contains("uno2021a"), "{b}");
        let l = formatos::leer_bibtex(&b);
        assert_eq!((l.len(), l[0].titulo.as_str(), l[1].doi.as_str()), (2, "Sentido de vida & vejez", "10.5555/x"), "{l:?}");
        let (_, _, c) = escribir("csl", &[f()], "x").unwrap();
        let c: Value = serde_json::from_str(&c).unwrap();
        assert_eq!((c[0]["type"].as_str(), c[0]["issued"]["date-parts"][0][1].as_i64(), c[0]["author"][1]["literal"].as_str()), (Some("article-journal"), Some(5), Some("Grupo X")));
        let (_, _, t) = escribir("csv", &[f()], "x").unwrap();
        assert!(t.contains("Uno, Ana: 0000-0001-2345-6789") && t.contains("Agencia (1)"));
        assert_eq!(t.lines().next().unwrap().matches(',').count(), 37);
        assert!(escribir("json", &[f()], "x").unwrap().2.contains("\"editorial\": \"Editorial Z\""));
        assert!(escribir("xml", &[f()], "x").is_none());
        assert_eq!(nombre_de(&f()), "uno2021-sentido-vida-vejez");
    }
}
