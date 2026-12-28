use super::*;

#[test]
fn autores_institucionales() {
    assert_eq!(autor_apa("Council for International Organizations of Medical Sciences (CIOMS)"), "Council for International Organizations of Medical Sciences (CIOMS)");
    assert_eq!(autor_apa("World Medical Association"), "World Medical Association");
    assert_eq!(autor_apa("Organización Mundial de la Salud"), "Organización Mundial de la Salud");
    assert_eq!(autor_apa("Brandon Alexander"), "Alexander, B.");
    assert_eq!(autor_apa("Soler, María José"), "Soler, M. J.");
    assert_eq!(apellido_cita("World Medical Association"), "World Medical Association");
    assert_eq!(apellido_cita("Brandon Alexander"), "Alexander");
    assert_eq!(apellido_cita("Ponce de León, Rodrigo"), "Ponce de León");
}

const RIS: &str = "TY  - JOUR\nTI  - Meaning in life and well-being\nAU  - Steger, Michael F.\nAU  - Frazier, Patricia\nPY  - 2006///\nT2  - Journal of Counseling Psychology\nVL  - 53\nIS  - 1\nSP  - 80\nEP  - 93\nDO  - https://doi.org/10.1037/0022-0167.53.1.80\nAB  - We studied meaning\n  across two samples.\nER  - \n\nTY  - BOOK\nTI  - El hombre en busca de sentido\nAU  - Frankl, Viktor\nPY  - 1946\nER  - \n";

#[test]
fn ris_ida_y_vuelta() {
    let r = leer_ris(RIS);
    assert_eq!(r.len(), 2);
    assert_eq!(r[0].autores, "Steger, Michael F.; Frazier, Patricia");
    assert_eq!(r[0].anio, Some(2006));
    assert_eq!(r[0].doi, "10.1037/0022-0167.53.1.80");
    assert_eq!(r[0].paginas, "80-93");
    assert_eq!(r[0].resumen, "We studied meaning across two samples.");
    assert_eq!(r[1].tipo, "book");
    assert_eq!(leer_ris(&escribir_ris(&r)), r);
    // las etiquetas salen para otros programas
    let con = [Referencia { etiquetas: "sentido, vejez & salud".into(), ..r[0].clone() }];
    assert!(escribir_ris(&con).contains("KW  - sentido\nKW  - vejez & salud\n") && bibtex_con_resumen(&con).contains("keywords = {sentido, vejez \\& salud}"));
}

#[test]
fn bibtex_ida_y_vuelta() {
    let b = "@comment{x}\n@Article{steger2006,\n  title = {Meaning in {L}ife \\& well-being},\n  author = {Steger, Michael F. and Patricia Frazier},\n  year = 2006,\n  journal = \"Journal of Counseling Psychology\",\n  pages = {80--93},\n  doi = {10.1037/0022-0167.53.1.80}\n}\n";
    let r = leer_bibtex(b);
    assert_eq!(r.len(), 1);
    assert_eq!(r[0].titulo, "Meaning in Life & well-being");
    assert_eq!(r[0].autores, "Steger, Michael F.; Frazier, Patricia");
    assert_eq!(r[0].anio, Some(2006));
    assert_eq!(r[0].revista, "Journal of Counseling Psychology");
    assert_eq!(r[0].paginas, "80-93");
    let salida = escribir_bibtex(&[r[0].clone(), r[0].clone()]);
    assert!(salida.contains("@article{steger2006,") && salida.contains("@article{steger2006a,"));
    assert_eq!(leer_bibtex(&salida)[0], r[0]);
}

#[test]
fn apa_7() {
    let r = &leer_ris(RIS)[0];
    let (plano, html) = apa(r);
    assert_eq!(plano, "Steger, M. F., & Frazier, P. (2006). Meaning in life and well-being. Journal of Counseling Psychology, 53(1), 80–93. https://doi.org/10.1037/0022-0167.53.1.80");
    assert!(html.contains("<i>Journal of Counseling Psychology</i>, <i>53</i>(1)"));
    let tres = Referencia { titulo: "T".into(), autores: "Soler, María José; Ponce de León Chelle, Rodrigo Andrés; García-Álvarez, Diego".into(), anio: Some(2025), ..Default::default() };
    assert_eq!(apa(&tres).0, "Soler, M. J., Ponce de León Chelle, R. A., & García-Álvarez, D. (2025). T.");
    assert_eq!(cita_corta(&tres), "(Soler et al., 2025)");
    let natural = Referencia { titulo: "T".into(), autores: "Brandon Alexander".into(), anio: Some(2026), ..Default::default() };
    assert_eq!(cita_corta(&natural), "(Alexander, 2026)");
    let titulo = Referencia { titulo: "Fiabilidad y validez del PIL en una muestra".into(), ..Default::default() };
    assert_eq!(cita_corta(&titulo), "(“Fiabilidad y validez del…”, s. f.)");
    let sin = Referencia { titulo: "Informe anual".into(), ..Default::default() };
    assert_eq!(apa(&sin).0, "Informe anual. (s. f.).");
    assert_eq!(autor_apa("Jean-Paul Sartre"), "Sartre, J.-P.");
}

#[test]
fn muchas_claves_repetidas() {
    let sin_autor = Referencia { titulo: "Texto".into(), ..Default::default() };
    let salida = escribir_bibtex(&vec![sin_autor; 800]);
    assert_eq!(salida.matches("@article{").count(), 800);
    assert!(salida.contains("{anon,") && salida.contains("{anonz,") && salida.contains("{anonaa,") && salida.contains("{anonadc,"));
    assert_eq!(sufijo_clave(0), "a");
    assert_eq!(sufijo_clave(26), "aa");
    assert_eq!(sufijo_clave(701), "zz");
    assert_eq!(sufijo_clave(702), "aaa");
    // libro y tesis: ida y vuelta con editorial y universidad
    let libro = Referencia { titulo: "L".into(), tipo: "book".into(), revista: "Herder".into(), anio: Some(2015), ..Default::default() };
    let tesis = Referencia { titulo: "T".into(), tipo: "thesis".into(), revista: "UdelaR".into(), anio: Some(2020), ..Default::default() };
    assert_eq!(leer_bibtex(&escribir_bibtex(&[libro.clone(), tesis.clone()])), vec![libro, tesis]);
}

#[test]
fn csv_de_vuelta() {
    let (c, f) = leer_csv("\u{feff}Title;Notes\r\n\"Uno; dos\";\"dijo \"\"sí\"\"\ny más\"\r\n\r\nTres;");
    assert_eq!(c, vec!["title", "notes"]);
    assert_eq!(f, vec![vec!["Uno; dos".to_string(), "dijo \"sí\"\ny más".into()], vec!["Tres".into(), "".into()]]);
}

#[test]
fn claves_y_csv() {
    assert_eq!(clave("X", "https://doi.org/10.1/ABC", None), "doi:10.1/abc");
    assert_eq!(clave("El Sentído: de la vida!", "", Some(2020)), clave("el sentido de la vida", "", Some(2020)));
    assert_eq!(csv(&["a,b".into(), "=1+1".into(), "c\"d".into()]), "\"a,b\",'=1+1,\"c\"\"d\"");
}

#[test]
fn dos_estudios_no_se_llaman_igual() {
    let r = |a: &str, y: Option<i64>, t: &str| Referencia { autores: a.into(), anio: y, titulo: t.into(), ..Default::default() };
    let v = [r("Lee, Jane", Some(2021), "B"), r("Lee, Kim", Some(2021), "A"), r("Lee, K.", Some(2021), "C"), r("Soto, Eva", Some(2020), "Z"), r("Soto, Eva", Some(2020), "El uno"), r("Paz, Ana", None, "Y"), r("Paz, Ana", None, "X"), r("Ruiz, Ana", Some(2020), "D")];
    assert_eq!(citas_distintas(&v), ["J. Lee, 2021", "K. Lee, 2021a", "K. Lee, 2021b", "Soto, 2020b", "Soto, 2020a", "Paz, s. f.-b", "Paz, s. f.-a", "Ruiz, 2020"]);
}

/// Como los escribe Zotero: en un capítulo, A2 son los editores del libro.
const LIBROS_RIS: &str = "TY  - CHAP\nTI  - La voluntad de sentido en la vejez\nAU  - Lukas, Elisabeth\nA2  - Batthyány, Alexander\nA2  - Russo-Netzer, Pninit\nT2  - Meaning in Positive and Existential Psychology\nPY  - 2014\nPB  - Springer\nCY  - New York\nET  - 2\nSP  - 45\nEP  - 62\nSN  - 9781493903078\nER  - \n
TY  - THES\nTI  - Sentido de la vida en docentes jubilados\nAU  - Rodríguez, Marta\nA3  - Directora, Ana\nPY  - 2019\nPB  - Universidad de la República\nM3  - Tesis de doctorado\nER  - \n
TY  - BOOK\nTI  - Handbook of Wellbeing\nED  - Diener, Ed\nED  - Oishi, Shigehiro\nPY  - 2018\nET  - 1\nPB  - DEF\nER  - \n
TY  - GOVDOC\nTI  - Informe mundial sobre el envejecimiento y la salud\nAU  - {Organización Mundial de la Salud}\nPB  - Organización Mundial de la Salud\nPY  - 2015\nUR  - https://example.org/informe\nER  - \n";

#[test]
fn libros_capitulos_tesis_e_informes() {
    let r = leer_ris(LIBROS_RIS);
    assert_eq!(r.len(), 4);
    assert_eq!((r[0].autores.as_str(), r[0].libro.editores.as_str(), r[0].libro.editorial.as_str(), r[0].libro.isbn.as_str()), ("Lukas, Elisabeth", "Batthyány, Alexander; Russo-Netzer, Pninit", "Springer", "9781493903078"));
    assert_eq!(apa(&r[0]).0, "Lukas, E. (2014). La voluntad de sentido en la vejez. En A. Batthyány & P. Russo-Netzer (Eds.), Meaning in Positive and Existential Psychology (2.ª ed., pp. 45–62). Springer.");
    assert_eq!(apa_en(&r[0], true).0, "Lukas, E. (2014). La voluntad de sentido en la vejez. In A. Batthyány & P. Russo-Netzer (Eds.), Meaning in Positive and Existential Psychology (2nd ed., pp. 45–62). Springer.");
    assert!(apa(&r[0]).1.contains("(Eds.), <i>Meaning in Positive and Existential Psychology</i> (2.ª ed., pp. 45–62). Springer."));
    // quien dirige la tesis no la firma
    assert_eq!(apa(&r[1]).0, "Rodríguez, M. (2019). Sentido de la vida en docentes jubilados [Tesis de doctorado, Universidad de la República].");
    assert_eq!(apa_en(&r[1], true).0, "Rodríguez, M. (2019). Sentido de la vida en docentes jubilados [Doctoral dissertation, Universidad de la República].");
    // un libro sin autores lo firman sus editores, también en la cita; la primera edición no se dice
    assert_eq!(apa(&r[2]).0, "Diener, E., & Oishi, S. (Eds.). (2018). Handbook of Wellbeing. DEF.");
    assert_eq!(cita_corta(&r[2]), "(Diener & Oishi, 2018)");
    // la editorial no se repite si es quien firma
    assert_eq!(apa(&r[3]).0, "Organización Mundial de la Salud. (2015). Informe mundial sobre el envejecimiento y la salud. https://example.org/informe");
    assert_eq!(leer_ris(&escribir_ris(&r)), r);
    let ris = escribir_ris(&r);
    for x in ["A2  - Batthyány, Alexander", "PB  - Springer", "CY  - New York", "ET  - 2", "SP  - 45\nEP  - 62", "SN  - 9781493903078", "ED  - Diener, Ed", "TY  - RPRT", "M3  - Tesis de doctorado"] {
        assert!(ris.contains(x), "falta {x} en\n{ris}");
    }
    let de_bib = leer_bibtex(&escribir_bibtex(&r));
    assert_eq!(de_bib, r, "{}", escribir_bibtex(&r));
}

#[test]
fn libros_en_bibtex() {
    let b = "@incollection{lukasb, title={Sentido y ancianidad}, author={Lukas, Elisabeth}, editor={Batthyány, Alexander and Russo-Netzer, Pninit}, booktitle={Existential Psychology Handbook}, publisher={Springer}, year={2015}, pages={45--62}, edition={Second}}
@techreport{omsb, title={Informe sobre la vejez}, author={{Organización Mundial de la Salud}}, institution={OMS}, number={12}, year={2021}}
@mastersthesis{m, title={Una tesis}, author={Paz, Ana}, school={UBA}, year={2020}}
@phdthesis{d, title={Otra tesis}, author={Paz, Ana}, school={UBA}, year={2021}, type={Tesis}}";
    let r = leer_bibtex(b);
    let t: Vec<String> = r.iter().map(|x| apa(x).0).collect();
    assert_eq!(t, [
        "Lukas, E. (2015). Sentido y ancianidad. En A. Batthyány & P. Russo-Netzer (Eds.), Existential Psychology Handbook (2.ª ed., pp. 45–62). Springer.",
        "Organización Mundial de la Salud. (2021). Informe sobre la vejez (N.º 12). OMS.",
        "Paz, A. (2020). Una tesis [Tesis de maestría, UBA].",
        "Paz, A. (2021). Otra tesis [Tesis, UBA].",
    ]);
    assert_eq!(["2", "2nd", "2.ª ed.", "Segunda edición", "3rd", "1", "", "revisada", "Ed. revisada", "11"].map(|x| edicion(x, true)), ["2nd ed.", "2nd ed.", "2nd ed.", "2nd ed.", "3rd ed.", "", "", "revisada ed.", "Ed. revisada", "11th ed."]);
    // Springer escribe el libro en BT
    let s = "TY  - CHAP\nAU  - Uno, Ana\nED  - Dos, Eva\nPY  - 2020\nTI  - El capítulo\nBT  - El libro\nT3  - La colección\nSP  - 7\nEP  - 7\nPB  - Springer\nER  - \n";
    assert_eq!(apa(&leer_ris(s)[0]).0, "Uno, A. (2020). El capítulo. En E. Dos (Ed.), El libro (p. 7). Springer.");
}

/// Lo que se escribe se vuelve a leer igual, lleve lo que lleve.
#[test]
fn ida_y_vuelta_de_lo_dificil() {
    let r = |titulo: &str, autores: &str, n: i64| Referencia { titulo: titulo.into(), autores: autores.into(), anio: Some(n), revista: "Revista & Cía. #1".into(), doi: format!("10.9999/iv.{n}"), tipo: "article".into(), resumen: "Objetivos: 1) medir; 2) comparar (n = 30, 50 % {a}, y 3) escribir a a@b.org.".into(), ..Default::default() };
    let v = vec![
        r("Año, niñez y «comillas» con ‘simples’ y \"dobles\"", "Peña, Íñigo; de la Cruz, Juan; van der Berg, Hans", 2001),
        r("Efecto de α, β y χ² ≤ .05 en 老年人的生活意义", "王, 小明; Ødegård, Ærlig; Łukasz, Świętość", 2002),
        r("Un título con {llaves}, 100 % seguro, a_b, C# y $5 \\ barra ~ tilde ^ gorro", "Vega, Ana", 2003),
        r("Cara sonriente :) y a) primero, b) segundo", "Vega, Ana", 2004),
        r("Paréntesis abierto (sin cerrar", "Vega, Ana", 2005),
        r("Llave suelta } y otra { cruzada", "King, Martin Luther, Jr.; Madonna", 2006),
        r("@article{trampa, title={x}}", "Centers for Disease Control and Prevention; Acme Salud,; Naciones Unidas", 2007),
        r("TY - JOUR de broma", "Department of Health,, Education, and Welfare; Banco de Previsión Social", 2008),
        Referencia { tipo: "chapter".into(), otro_id: "url:https://e.org/a_b?x=1&y=2%20z".into(), doi: String::new(), libro: Libro { editores: "Ponce de León, Eva; Acme Salud,".into(), editorial: "Uno & Dos".into(), edicion: "2".into(), ..Default::default() }, ..r("Capítulo", "Vega, Ana", 2009) },
    ];
    let bib = bibtex_con_resumen(&v);
    let (de_bib, avisos) = leer_bibtex_con_avisos(&bib);
    assert_eq!(avisos, vec![], "{bib}");
    assert_eq!(de_bib.into_iter().map(|x| x.1).collect::<Vec<_>>(), v, "{bib}");
    assert!(bib.contains("url = {https://e.org/a_b?x=1&y=2%20z}") && bib.contains("{Acme Salud}") && bib.contains("Revista \\& Cía. \\#1"));
    let (de_ris, avisos) = leer_ris_con_avisos(&escribir_ris(&v));
    assert_eq!((de_ris, avisos), (v, vec![]));
}

#[test]
fn bibtex_de_otros_programas() {
    let b = r#"% Encoding: UTF-8
@Comment{jabref-meta: databaseType:bibtex;}
@string{jpsp = {Journal of Personality}}
@article{zotero_2020,
	title = {Efecto de \textit{Panax ginseng} en el {TEPT}: un ensayo {\textquotedblleft}ciego{\textquotedblright}},
	url = {https://ejemplo.org/a_b?x=1&y=2},
	abstract = {Objetivos: 1) medir; 2) comparar (n = 30), y 3) escribir a autora@ejemplo.org. Resultados: p {\textless} .05.},
	author = {García, José and {Banco de Previsión Social} and {\v S}ev{\v c}{\'i}k, Petr and {Acme Salud}},
	month = jan,
	year = {2020},
	pages = {11--20},
}
@article{dos, title="Con ""nada"" # y {"}comillas{"}", journal = jpsp # " and Social", author="Uno, A.", year=2019}
@online{web, title={Envejecimiento y salud}, author={{Organización Mundial de la Salud}}, date={2022-10-01}, url={https://www.who.int/x}, organization={OMS}}
@misc{pre, title={Un preprint}, author={Dos, Eva}, eprint={2101.00002}, eprinttype={arxiv}, year={2021}}
@book{trad, title={La voluntad}, subtitle={Conferencias}, author={Juan {de la Cruz}}, publisher={Herder}, date={1994}}
@article(cuatro, title = {Con paréntesis}, author={Cuatro, Eva}, year={2020})
@inproceedings{cr, title={Hereda}, author={Cinco, E}, crossref={Actas}}
@proceedings{actas, title={Actas del congreso}, year={2018}, publisher={Casa}}
@article{et, title={Con otros}, author={Seis, Eva and others} year={2020}}
"#;
    let (v, avisos) = leer_bibtex_con_avisos(b);
    let de = |k: &str| &v.iter().find(|x| x.0 == k).unwrap_or_else(|| panic!("falta {k}: {v:#?}")).1;
    let z = de("zotero_2020");
    assert_eq!((z.titulo.as_str(), z.autores.as_str(), z.anio, z.paginas.as_str()), ("Efecto de Panax ginseng en el TEPT: un ensayo “ciego”", "García, José; Banco de Previsión Social; Ševčík, Petr; Acme Salud,", Some(2020), "11-20"));
    assert_eq!((z.resumen.as_str(), z.otro_id.as_str()), ("Objetivos: 1) medir; 2) comparar (n = 30), y 3) escribir a autora@ejemplo.org. Resultados: p < .05.", "url:https://ejemplo.org/a_b?x=1&y=2"));
    assert_eq!((de("web").revista.as_str(), de("web").anio, de("pre").revista.as_str(), de("pre").otro_id.as_str()), ("OMS", Some(2022), "arXiv", "arxiv:2101.00002"));
    assert_eq!((de("trad").titulo.as_str(), de("trad").autores.as_str()), ("La voluntad: Conferencias", "de la Cruz, Juan"));
    assert_eq!((de("cuatro").anio, de("cr").revista.as_str(), de("cr").anio, de("cr").libro.editorial.as_str()), (Some(2020), "Actas del congreso", Some(2018), "Casa"));
    assert_eq!((de("et").autores.as_str(), de("et").anio), ("Seis, Eva", Some(2020)));
    // «""nada""» no es BibTeX: se dice, y no se lleva por delante lo que sigue
    assert_eq!((v.len(), avisos.iter().map(|x| x.0.as_str()).collect::<Vec<_>>()), (9, vec!["dos", "et"]));
}

/// Una entrada rota no se lleva las que vienen detrás.
#[test]
fn bibtex_roto() {
    let b = "@article{uno,\n  title = {Sin cerrar,\n  author = {Vega, Ana},\n  year = {2020},\n}\n\n@article{dos,\n  title = {Llave suelta } y otra { cruzada},\n  author = {Vega, Ana},\n  year = {2021},\n}\n\n@article{tres,\n  title = {Entera},\n  author = {Vega, Ana},\n  year = {2022},\n}\n\n@article{cuatro,\n  title = {Cortada},\n  author = {Vega, A";
    let (v, avisos) = leer_bibtex_con_avisos(b);
    assert_eq!(v.iter().map(|x| (x.0.as_str(), x.1.titulo.as_str(), x.1.anio)).collect::<Vec<_>>(), [("uno", "Sin cerrar", Some(2020)), ("dos", "Llave suelta y otra cruzada", Some(2021)), ("tres", "Entera", Some(2022)), ("cuatro", "Cortada", None)]);
    assert_eq!(avisos.iter().map(|x| x.0.as_str()).collect::<Vec<_>>(), ["uno", "dos", "cuatro"]);
    // basura larga: ni se atasca ni se cae
    let t = std::time::Instant::now();
    for x in ["@article{a, title={".repeat(20_000), "{".repeat(200_000), format!("@article{{a,{}", "x={\n".repeat(50_000)), "@".repeat(200_000)] {
        leer_bibtex_con_avisos(&x);
    }
    assert!(t.elapsed().as_secs() < 20, "{:?}", t.elapsed());
}

#[test]
fn formulas_en_un_csv() {
    for c in ["=1+1", "+cmd|' /C calc'!A0", "-1+1", "@SUM(A1)", "\t=1", "-0.45x", "＝1"] {
        assert!(es_formula(c), "{c:?}");
    }
    for c in ["-0.45", "+3", "-1,25", "-12%", "-", "-.5", "-1e-5", "a=1", "", "[-0.45, 0.10]"] {
        assert!(!es_formula(c), "{c:?}");
    }
    assert_eq!(csv(&["-0.45".into(), "=1".into(), "a\rb".into()]), "-0.45,'=1,\"a\rb\"");
    assert_eq!(filas_csv("a;b\r1;2\r\r\"x\ry\";3"), [["a", "b"], ["1", "2"], ["x\ry", "3"]]);
}

/// `title = "El "sentido" de la vida"` no es BibTeX, pero circula: el título y lo que sigue entran enteros.
#[test]
fn comillas_dentro_de_comillas() {
    let r = leer_bibtex("@article{a, title = \"El \"sentido\", de la vida\", author = \"Soto, Ana\", year = 2020 }\n@book{b, title = \"Uno {\"}dos{\"}\" # \" y tres\"\n, year = \"1999\"}\n@misc{c, title = \"Sin coma\"\n  year = \"2001\",\n}");
    let v: Vec<_> = r.iter().map(|x| (x.titulo.as_str(), x.anio)).collect();
    assert_eq!(v, [("El \"sentido\", de la vida", Some(2020)), ("Uno \"dos\" y tres", Some(1999)), ("Sin coma", Some(2001))]);
}

#[test]
fn lo_que_no_se_leia_de_zotero_y_bibtex() {
    let l = leer_lista("zotero.csv", "\"Item Type\",\"Author\",\"Title\",\"Publication Year\",\"Publisher\",\"Type\"\n\"thesis\",\"Soler, Ana\",\"Una tesis\",\"2020\",\"Universidad de Prueba\",\"Tesis de doctorado no publicada\"\n");
    let v = l.unwrap().refs;
    assert!(apa(&v[0]).0.contains("[Tesis de doctorado no publicada]. Universidad de Prueba."), "{}", apa(&v[0]).0);
    let (_, avisos) = leer_bibtex_con_avisos("@book{a, title={Uno}, author={Soler, Ana}, translator={Paz, Luz and others}, year={2001}}");
    assert!(avisos.len() == 1 && avisos[0].1.contains("traductores"), "{avisos:?}");
    // una casa con «&» no es una persona con dos nombres
    assert_eq!(autor_apa("Smith & Nephew"), "Smith & Nephew");
    assert_eq!(autor_apa("José Ortega y Gasset"), "Ortega y Gasset, J.");
}
