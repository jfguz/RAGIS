//! Libros traducidos y reediciones: quién tradujo, de cuándo es la obra y cómo se cita, en todos los estilos y formatos.

use super::*;
use crate::formatos::{self, Libro};

fn obras() -> Vec<Referencia> {
    vec![
        Referencia {
            titulo: "El hombre en busca de sentido".into(),
            autores: "Frankl, Viktor E.".into(),
            anio: Some(2015),
            revista: "Herder".into(),
            tipo: "book".into(),
            libro: Libro { edicion: "3".into(), lugar: "Barcelona".into(), traductores: "Kopplhuber, Christine; Insausti, Gabriel".into(), anio_original: "1946".into(), ..Default::default() },
            ..Default::default()
        },
        Referencia {
            titulo: "De la esencia de la verdad".into(),
            autores: "Heidegger, Martin".into(),
            anio: Some(2000),
            revista: "Hitos".into(),
            paginas: "151-171".into(),
            tipo: "chapter".into(),
            libro: Libro { traductores: "Cortés, Helena".into(), anio_original: "1943".into(), editorial: "Alianza".into(), editores: "Leyte, Arturo".into(), ..Default::default() },
            ..Default::default()
        },
    ]
}

fn cita(obra: usize, pagina: &str) -> Citada {
    Citada { obra, pagina: pagina.into(), ..Default::default() }
}

fn escribe(clave: &str, refs: &[Referencia], grupos: &[Vec<Citada>], idioma: &str) -> (Vec<String>, Vec<String>) {
    let e = abrir(Path::new("/no-hay"), clave).unwrap().escribir(refs, grupos, idioma);
    (e.citas.iter().map(|c| plano(c)).collect(), e.lista.into_iter().map(|x| x.0).collect())
}

#[test]
fn quien_tradujo_y_de_que_ano_es_la_obra() {
    let grupos = [vec![cita(0, "")], vec![Citada { en_la_frase: true, ..cita(0, "") }], vec![cita(0, "15"), cita(1, "151-153")]];
    let (citas, lista) = escribe("apa", &obras(), &grupos, "es");
    assert_eq!(citas, ["(Frankl, 1946/2015)", "Frankl (1946/2015)", "(Frankl, 1946/2015, p. 15; Heidegger, 1943/2000, pp. 151–153)"]);
    assert_eq!(lista[0], "Frankl, V. E. (2015). El hombre en busca de sentido (C. Kopplhuber & G. Insausti, Trads.; 3.ª ed.). Herder. (Obra original publicada en 1946)");
    assert_eq!(lista[1], "Heidegger, M. (2000). De la esencia de la verdad (H. Cortés, Trad.). En A. Leyte (Ed.), Hitos (pp. 151–171). Alianza. (Obra original publicada en 1943)");
    assert!(escribe("apa-y", &obras(), &grupos, "es").1[0].contains("(C. Kopplhuber y G. Insausti, Trads.; 3.ª ed.)"));
    let en = escribe("apa", &obras(), &grupos, "en").1;
    assert!(en[0].ends_with("(C. Kopplhuber & G. Insausti, Trans.; 3rd ed.). Herder. (Original work published 1946)"), "{en:?}");
    let (citas, lista) = escribe("chicago", &obras(), &grupos, "es");
    assert_eq!(citas[2], "(Frankl [1946] 2015, 15; Heidegger [1943] 2000, 151–153)");
    assert_eq!(lista[0], "Frankl, Viktor E. (1946) 2015. El hombre en busca de sentido. Traducido por Christine Kopplhuber y Gabriel Insausti. 3.ª ed. Herder.");
    assert_eq!(escribe("iso690", &obras(), &grupos, "es").1[1], "HEIDEGGER, Martin, 2000. De la esencia de la verdad. Traducido por Helena Cortés. En: LEYTE, Arturo (ed.), Hitos. Alianza. p. 151-171.");
    assert_eq!(escribe("vancouver", &obras(), &grupos, "es").1[0], "1. Frankl VE. El hombre en busca de sentido. Kopplhuber C, Insausti G, trads. 3.ª ed. Herder; 2015.");
    // estos no nombran a quien traduce: así los define su revista
    let callan = ["nature", "cell", "frontiers", "mdpi", "elsevier", "elsevier-num", "springer", "annual"];
    for (clave, nombre, _) in ESTILOS {
        for idioma in ["es", "en"] {
            let (citas, lista) = escribe(clave, &obras(), &grupos, idioma);
            let dicen = lista.iter().any(|x| x.to_lowercase().contains("kopplhuber"));
            assert_eq!(dicen, !callan.contains(clave), "{nombre} ({clave}): {lista:#?}");
            assert!(lista.iter().any(|x| x.to_lowercase().contains("frankl") && x.contains("El hombre en busca de sentido")), "{nombre}: {lista:#?}");
            for x in citas.iter().chain(&lista) {
                assert!(x.matches("Hitos").count() < 2, "{nombre} ({clave}, {idioma}) repite el libro: {x}");
            }
            assert!(lista.iter().all(|x| !x.contains("..") && !x.contains(",,") && !x.contains(" ,")), "{nombre}: {lista:#?}");
        }
    }
}

/// Una cita con página la dice siempre, y con varias obras se sabe de cuál es cada una.
#[test]
fn la_pagina_no_se_pierde_en_ningun_estilo() {
    for (clave, nombre, _) in ESTILOS {
        let (citas, _) = escribe(clave, &obras(), &[vec![cita(0, "15")], vec![cita(0, "15"), cita(1, "151-153")], vec![cita(0, ""), cita(1, "")]], "es");
        assert!(citas[0].contains("15"), "{nombre}: {citas:?}");
        assert!(citas[1].contains("15") && citas[1].contains("153") && citas[1].contains(';'), "{nombre}: {citas:?}");
        assert!(!citas[2].contains("p."), "{nombre}: {citas:?}");
    }
    let num = |clave: &str| escribe(clave, &obras(), &[vec![cita(0, "15"), cita(1, "151-153")]], "es").0.remove(0);
    assert_eq!(num("nature"), "1 (p. 15); 2 (pp. 151–153)");
    assert_eq!(num("ieee"), "[1, p. 15]; [2, pp. 151–153]");
}

/// Lo que se lee de un gestor vuelve igual por cada formato en que se escribe.
#[test]
fn la_traduccion_va_y_vuelve_por_los_formatos() {
    let v = obras();
    let igual = |que: &str, w: &[Referencia]| {
        assert_eq!(w.len(), 2, "{que}");
        for (a, b) in v.iter().zip(w) {
            assert_eq!((&a.libro.traductores, &a.libro.anio_original, &a.libro.editores, a.anio), (&b.libro.traductores, &b.libro.anio_original, &b.libro.editores, b.anio), "{que}: {b:?}");
        }
    };
    igual("RIS", &formatos::leer_ris(&formatos::escribir_ris(&v)));
    igual("BibTeX", &formatos::leer_bibtex(&formatos::escribir_bibtex(&v)));
    let fichas: Vec<_> = v.iter().map(|r| crate::literatura::ficha::Ficha { referencia: r.clone(), ..Default::default() }).collect();
    for f in ["ris", "bibtex", "csl", "csv"] {
        let (nombre, _, t) = crate::literatura::salida::escribir(f, &fichas, "lista").unwrap();
        igual(f, &formatos::leer_lista(&nombre, &t).unwrap_or_else(|| panic!("{f}: {t}")).refs);
    }
}

/// EndNote: «%?» y «%E» en su formato de etiquetas, «subsidiary-authors» y «orig-pub» en el XML.
#[test]
fn la_traduccion_llega_de_endnote() {
    let enw = "%0 Book\n%A Frankl, Viktor E.\n%T El hombre en busca de sentido\n%? Kopplhuber, Christine\n%I Herder\n%D 2015\n";
    let r = formatos::leer_lista("a.enw", enw).unwrap().refs.remove(0);
    assert_eq!((r.libro.traductores.as_str(), r.anio), ("Kopplhuber, Christine", Some(2015)), "{r:?}");
    let xml = "<xml><records><record><ref-type name=\"Book\">6</ref-type><contributors><authors><author>Frankl, Viktor E.</author></authors><subsidiary-authors><author>Kopplhuber, Christine</author></subsidiary-authors></contributors><titles><title>El hombre en busca de sentido</title></titles><dates><year>2015</year></dates><publisher>Herder</publisher><orig-pub>1946</orig-pub></record></records></xml>";
    let r = formatos::leer_lista("a.xml", xml).unwrap().refs.remove(0);
    assert_eq!((r.libro.traductores.as_str(), r.libro.anio_original.as_str()), ("Kopplhuber, Christine", "1946"), "{r:?}");
}

#[test]
fn el_ano_de_la_obra_original() {
    for (t, x) in [("1946", "1946"), ("1946-05-01", "1946"), ("Deuticke, Wien, 1946", "1946"), ("-0349", "350 a. C."), ("ca. 350 a. C.", "ca. 350 a. C."), ("", "")] {
        assert_eq!(formatos::anio_original(t), x, "{t}");
    }
    let mut r = obras().remove(0);
    // el mismo año no es una reedición
    r.libro.anio_original = "2015".into();
    assert!(!escribe("apa", &[r.clone()], &[vec![cita(0, "")]], "es").1[0].contains("original"));
    r.libro.anio_original = "ca. 350 a. C.".into();
    let (c, l) = escribe("apa", &[r.clone()], &[vec![cita(0, "")]], "en");
    assert_eq!(c[0], "(Frankl, ca. 350 B.C.E./2015)");
    assert!(l[0].ends_with("(Original work published ca. 350 B.C.E.)"), "{l:?}");
    // en ningún estilo ni idioma queda una segunda era detrás, ni el año sin la suya
    for (clave, ..) in ESTILOS {
        for (idioma, era, otras) in [("es", "ca. 350 a. C.", ["d. C.", "B.C.E.", " AD"]), ("en", "ca. 350 B.C.E.", ["a. C.", "d. C.", " AD"])] {
            let (c, l) = escribe(clave, &[r.clone()], &[vec![cita(0, "")]], idioma);
            let todo = format!("{} {}", c[0], l.join(" ")).replace('\u{a0}', " ");
            assert_eq!(todo.matches("350").count(), todo.matches(era).count(), "{clave} {idioma}: {todo}");
            assert!(!otras.iter().any(|x| todo.contains(x)) && !todo.replace("B.C.E.", "").contains("C.E."), "{clave} {idioma}: {todo}");
        }
    }
    let (c, l) = escribe("apa", &[r], &[vec![cita(0, "")]], "es");
    assert_eq!(c[0], "(Frankl, ca. 350 a. C./2015)");
    assert!(l[0].ends_with("(Obra original publicada ca. 350 a. C.)"), "{l:?}");
}

/// APA 7, 10.6: la tesis dice su repositorio y, si no está en ninguno, que no se publicó.
#[test]
fn la_tesis_y_su_repositorio() {
    let r = |genero: &str, repo: &str| Referencia {
        titulo: "Una tesis inventada".into(),
        autores: "Prueba, Marta".into(),
        anio: Some(2020),
        revista: "Universidad de Ejemplo".into(),
        tipo: "thesis".into(),
        libro: Libro { genero: genero.into(), editorial: repo.into(), ..Default::default() },
        ..Default::default()
    };
    let e = |x: Referencia| escribe("apa", &[x], &[vec![cita(0, "")]], "es").1.remove(0);
    assert_eq!(e(r("Tesis de doctorado", "Repositorio Ejemplo")), "Prueba, M. (2020). Una tesis inventada [Tesis de doctorado, Universidad de Ejemplo]. Repositorio Ejemplo.");
    assert_eq!(e(r("Tesis de doctorado", "Universidad de Ejemplo")), "Prueba, M. (2020). Una tesis inventada [Tesis de doctorado, Universidad de Ejemplo].");
    assert_eq!(e(r("Tesis de maestría no publicada", "")), "Prueba, M. (2020). Una tesis inventada [Tesis de maestría no publicada]. Universidad de Ejemplo.");
}
