#[test]
fn la_llave_del_json() {
    assert_eq!(sin_llave_suelta("Fue de 2.59 (IC del 95% = 1.43, 4.68) }."), "Fue de 2.59 (IC del 95% = 1.43, 4.68).");
    assert_eq!(sin_llave_suelta("Baja la carga.\"}"), "Baja la carga.");
    assert_eq!(sin_llave_suelta("El conjunto {a, b} tiene dos."), "El conjunto {a, b} tiene dos.");
}

#[test]
fn las_abreviaturas_no_cortan_frases() {
    let f = super::frases("Steger et al. (2006) lo midieron (p. 4). Viktor E. Frankl lo llamó así, p. ej. en 1946. Fin.");
    assert_eq!(f, vec!["Steger et al. (2006) lo midieron (p. 4).", "Viktor E. Frankl lo llamó así, p. ej. en 1946.", "Fin."]);
}

#[test]
fn solo_lo_que_se_busca_al_pie_de_la_letra() {
    let c = super::consulta_exacta;
    assert_eq!(c("¿Qué relación hay entre propósito y depresión?"), None);
    assert_eq!(c("¿Qué fiabilidad tuvo el PIL-10 según Steger?").unwrap(), "\"pil 10\" OR \"steger\"");
    assert_eq!(c("\"voluntad de sentido\" en mayores").unwrap(), "\"voluntad de sentido\"");
    assert_eq!(c("Frankl"), None); // al principio de la frase cualquier palabra lleva mayúscula
}

#[test]
fn doi_con_parentesis_propios_y_ajenos() {
    // el «)» de «(97)» es del DOI; el del final de «(doi 10.1/abc)» es de la frase
    assert_eq!(super::limpiar_doi("https://doi.org/10.1016/S0140-6736(97)11096-0."), "10.1016/s0140-6736(97)11096-0");
    assert_eq!(super::limpiar_doi("(doi 10.1234/abc)"), "10.1234/abc");
    assert_eq!(super::limpiar_doi("10.1002/(SICI)1097-0258(19980815)17:15<1661::AID-SIM968>3.0.CO;2-2"), "10.1002/(sici)1097-0258(19980815)17:15<1661::aid-sim968>3.0.co;2-2");
    assert_eq!(super::limpiar_doi("10.1234/a(b)),"), "10.1234/a(b)");
}


use super::*;

#[test]
fn quita_acentos_y_terminos() {
    assert_eq!(normalizar("Sentído de VIDA, ñandú"), "sentido de vida, nandu");
    assert_eq!(terminos("¿Qué relación hay entre sentido de vida y bienestar? Sentido."), vec!["sentido", "vida", "bienestar"]);
    assert_eq!(consulta_fts("sentido de vida").unwrap(), "\"sentido\"* OR \"vida\"*");
    assert!(consulta_fts("de la y").is_none());
}

#[test]
fn frontmatter_completo() {
    let t = "---\ntitle: \"Mi artículo\"\nauthor:\n  - Soler, María José\n  - Ponce, Rodrigo\ndate: 2025-02-14\ndoi: https://doi.org/10.22235/CP.v19i1.4063\njournal: Ciencias Psicológicas\ntags: [tesis, fuente]\n---\n\n# Otro\n\nTexto";
    let (m, c) = separar_frontmatter(t);
    assert_eq!(m.titulo, "Mi artículo");
    assert_eq!(m.autores, "Soler, María José; Ponce, Rodrigo");
    assert_eq!(m.anio, Some(2025));
    assert_eq!(m.doi, "10.22235/cp.v19i1.4063");
    assert_eq!(m.revista, "Ciencias Psicológicas");
    assert_eq!(m.etiquetas, "tesis, fuente");
    assert!(c.starts_with("# Otro"));
}

#[test]
fn titulos_reales() {
    let m = Metadatos::default();
    assert_eq!(titulo(&m, "##### OPEN ACCESS\n\n# **El Sentido de la Vida (PIL-Test) en mujeres**", "x.md"), "El Sentido de la Vida (PIL-Test) en mujeres");
    assert_eq!(titulo(&m, "sin encabezados", "/a/b/archivo.pdf"), "archivo");
}

#[test]
fn doi_en_texto_y_anio() {
    assert_eq!(buscar_doi("Front. Psychol. 15:1332640. doi: 10.3389/fpsyg.2024.1332640 COPYRIGHT").as_deref(), Some("10.3389/fpsyg.2024.1332640"));
    assert_eq!(buscar_doi("versión 10.5 de algo"), None);
    assert_eq!(primer_anio("Recibido: 15/05/2024"), Some(2024));
    assert_eq!(primer_anio("12345"), None);
}

#[test]
fn paginas_secciones_y_referencias() {
    let largo = "Una frase bastante larga sobre el sentido de la vida en adultos mayores jubilados. ".repeat(30);
    let t = format!("<!-- página 1 -->\n\n# **Introducción**\n\nPárrafo inicial con suficiente texto para contar como un pasaje de verdad<sup>1</sup>.\n\n<!-- página 2 -->\n\n# Resultados\n\n{largo}\n\n# **REFERENCES**\n\n- Krause, N. (2009). Meaning in life and mortality. The Journals of Gerontology, Series B.\n\n## 7. Referencias bibliográficas\n\nFrankl, V. (1946). El hombre en busca de sentido, una obra clásica de la logoterapia y del análisis.");
    let p = trocear(&t, 900);
    assert_eq!(p[0].seccion, "Introducción");
    assert_eq!(p[0].pagina, Some(1));
    assert!(!p[0].texto.contains("<sup>"));
    assert!(p.len() >= 3);
    assert!(p.iter().skip(1).all(|x| x.seccion == "Resultados" && x.pagina == Some(2)));
    assert!(p.iter().all(|x| !x.texto.contains("Krause") && !x.texto.contains("Frankl")));
    assert!(p.iter().all(|x| x.texto.chars().count() <= 1900));
}

#[test]
fn tablas_enteras() {
    let filas: String = (1..=60).map(|i| format!("| Variable {i} | {i}.5 | 0.{i:02} |\n")).collect();
    let t = format!("# Resultados\n\nTexto previo de resultados con suficiente longitud para ser un pasaje propio aquí.\n\nTable 2. Correlaciones entre variables\n\n| Variable | M | r |\n|---|---|---|\n{filas}\n\n# Discusión\n\nLa discusión empieza en su propia sección y no se mezcla con la tabla de arriba.");
    let p = trocear(&t, 900);
    let tablas: Vec<&Pasaje> = p.iter().filter(|x| x.texto.contains("| Variable |")).collect();
    assert!(tablas.len() >= 2);
    // cada trozo de tabla lleva la cabecera y filas completas
    for x in &tablas {
        assert!(x.texto.lines().filter(|l| l.starts_with("| Variable ")).all(|l| l.ends_with('|')));
        assert!(x.seccion == "Resultados");
    }
    assert!(tablas[0].texto.starts_with("Table 2."));
    assert!(p.iter().any(|x| x.texto.starts_with("Texto previo") && !x.texto.contains('|')));
    assert_eq!(p.last().unwrap().seccion, "Discusión");
    let todas: String = tablas.iter().map(|x| x.texto.as_str()).collect();
    assert!((1..=60).all(|i| todas.contains(&format!("| Variable {i} |"))));
}

#[test]
fn frases_con_citas() {
    let f = frases("El sentido protege [1]. También reduce la depresión [2][3].\nSin cita aquí. Fin");
    assert_eq!(f, vec!["El sentido protege [1].", "También reduce la depresión [2][3].", "Sin cita aquí.", "Fin"]);
    let g = frases("Se asocia con bienestar. [1] Y con salud. [2]");
    assert_eq!(g, vec!["Se asocia con bienestar. [1]", "Y con salud. [2]"]);
}

#[test]
fn un_parrafo_largo_no_se_parte_por_una_cifra() {
    let p = "La relación fue negativa (efecto = −0.21, IC del 95 % [−0.35, −0.08], p = .003), como en Steger et al. (2006). «Fue así.» Después siguió.Otra cosa vino luego [3].";
    assert_eq!(super::trozos::por_frases(p), ["La relación fue negativa (efecto = −0.21, IC del 95 % [−0.35, −0.08], p = .003), como en Steger et al. (2006).", " «Fue así.»", " Después siguió.", "Otra cosa vino luego [3]."]);
    assert_eq!(super::trozos::por_frases(p).concat(), p);
    let largo = p.repeat(30);
    let v = super::trocear(&largo, 900);
    assert!(v.len() > 3 && v.iter().all(|x| !x.texto.ends_with("0.") && !x.texto.ends_with("al.") && x.texto.chars().count() <= 1000), "{:#?}", v.iter().map(|x| &x.texto).collect::<Vec<_>>());
    // sin finales de frase, se corta en un espacio
    let cifras = "0.21 0.35 ".repeat(400);
    let v = super::trocear(&cifras, 900);
    assert!(v.len() > 2 && v.iter().all(|x| x.texto.chars().count() <= 1800 && x.texto.split_whitespace().all(|w| w == "0.21" || w == "0.35")));
}

#[test]
fn cada_frase_sabe_en_que_pagina_esta() {
    let uno = "La muestra final fue de 1056 estudiantes de tres ciudades y todos dieron su permiso por escrito.";
    let dos = "El alfa de Cronbach de la escala en la segunda medida fue de 0,69, algo menor que en la primera.";
    let v = trocear(&format!("<!-- página 3 -->\n\n{uno}\n\n<!-- página 4 -->\n\n{dos}\n\n<!-- página 5 -->\n\n# Otra\n\n{uno}"), 900);
    assert_eq!((v.len(), v[0].pagina, v[0].saltos.clone()), (2, Some(3), vec![(uno.chars().count() + 2, 4)]));
    assert_eq!((v[1].pagina, v[1].saltos.len()), (Some(5), 0));
    let p = crate::biblioteca::Pasaje { texto: v[0].texto.clone(), pagina: v[0].pagina, saltos: v[0].saltos.clone(), ..Default::default() };
    assert_eq!((p.pagina_de(uno), p.pagina_de(dos), p.pagina_de("El  alfa de\nCronbach de la escala"), p.pagina_de("no está")), (Some(3), Some(4), Some(4), Some(3)));
    // un párrafo enorme se parte por frases y cada trozo empieza en su página
    let largo = format!("{} ", dos).repeat(30);
    let v = trocear(&format!("<!-- página 7 -->\n\n{uno}\n\n<!-- página 8 -->\n\n{largo}"), 900);
    assert!(v.len() > 2 && v[0].pagina == Some(7) && v[1..].iter().all(|p| p.pagina == Some(8)) && v.iter().all(|p| p.saltos.is_empty()), "{:?}", v.iter().map(|p| (p.pagina, p.saltos.clone())).collect::<Vec<_>>());
}
