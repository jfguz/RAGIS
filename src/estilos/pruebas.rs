use super::*;

fn muestra() -> Vec<Referencia> {
    vec![
        Referencia { titulo: "Un cuestionario inventado sobre el sentido de la vida".into(), autores: "Prueba, Marta; Ejemplo, Juan Carlos".into(), anio: Some(2006), doi: "10.5555/ragis.1".into(), revista: "Revista Imaginaria".into(), volumen: "53".into(), numero: "1".into(), paginas: "80-93".into(), tipo: "article".into(), ..Default::default() },
        Referencia { titulo: "Un libro inventado & sus notas".into(), autores: "Autora, Ana".into(), anio: Some(1985), revista: "Editorial Imaginaria".into(), tipo: "book".into(), ..Default::default() },
    ]
}

fn escrita(estilo: &str, refs: &[Referencia]) -> Vec<(String, String)> {
    abrir(Path::new("/no-hay"), estilo).unwrap().lista(refs, "es")
}

#[test]
fn todos_los_estilos_escriben_todas_las_referencias() {
    let mut v = muestra();
    v.push(Referencia { titulo: "Un capítulo inventado".into(), autores: "Capitular, Eva; Otra, Luz".into(), anio: Some(2010), revista: "El libro entero".into(), paginas: "12-34".into(), tipo: "chapter".into(), ..Default::default() });
    for (clave, nombre, _) in ESTILOS {
        let v = escrita(clave, &v);
        assert_eq!(v.len(), 3, "{nombre}");
        let junto = v.iter().map(|x| x.0.as_str()).collect::<Vec<_>>().join("\n").to_lowercase();
        for x in ["prueba", "autora", "2006", "1985", "cuestionario", "libro inventado", "imaginaria", "capitular", "un capítulo inventado", "2010"] {
            assert!(junto.contains(x), "{nombre}: falta «{x}» en\n{junto}");
        }
        assert!(junto.matches("el libro entero").count() == 1, "{nombre}: {junto}");
        assert!(!junto.contains("\\&") && !junto.contains('{') && !junto.contains(".."), "{nombre}: {junto}");
    }
    assert!(abrir(Path::new("/no-hay"), "inventado").is_err() && abrir(Path::new("/no-hay"), "propio:../../x").is_err());
    // las cursivas llegan y el texto va escapado
    let mla = escrita("mla", &muestra());
    assert!(mla.iter().any(|x| x.1.contains("<em>Revista Imaginaria</em>")), "{mla:?}");
    assert!(mla.iter().any(|x| x.1.contains("inventado &amp; sus")), "{mla:?}");
    let medica = Referencia { titulo: "Declaración inventada.".into(), autores: "World Medical Association".into(), anio: Some(2025), revista: "JAMA".into(), tipo: "article".into(), ..Default::default() };
    assert_eq!(escrita("chicago", &[medica])[0].0, "World Medical Association. 2025. «Declaración inventada». JAMA.");
    assert_eq!(escrita("vancouver", &muestra())[0].0, "1. Prueba M, Ejemplo JC. Un cuestionario inventado sobre el sentido de la vida. Revista Imaginaria. 2006;53(1):80-93. doi:10.5555/ragis.1");
}

#[test]
fn citas_en_el_texto() {
    let mut v = muestra();
    v.push(Referencia { titulo: "Otro del mismo año".into(), anio: Some(2006), ..v[0].clone() });
    let c = |obra: usize| Citada { obra, ..Default::default() };
    let citas = [vec![c(0), c(1)], vec![Citada { pagina: "15".into(), ..c(1) }], vec![Citada { en_la_frase: true, ..c(1) }], vec![c(2)]];
    let con = |e: &str| {
        let r = abrir(Path::new("/no-hay"), e).unwrap().escribir(&v, &citas, "es");
        (r.citas.iter().map(|x| plano(x)).collect::<Vec<_>>(), r)
    };
    let (apa, r) = con("apa");
    assert_eq!(apa[1..3], ["(Autora, 1985, p. 15)", "Autora (1985)"], "{apa:?}");
    // dos obras de los mismos autores y el mismo año llevan letra, en la cita y en la lista
    assert!(apa[0].contains("2006a") && apa[3].contains("2006b") || apa[0].contains("2006b") && apa[3].contains("2006a"), "{apa:?}");
    assert!(r.lista.iter().any(|x| x.0.contains("(2006a)")) && r.lista.iter().any(|x| x.0.contains("(2006b)")), "{:?}", r.lista);
    // sin fecha, la letra va detrás de un guion (APA 7, 8.19)
    let sin = |t: &str| Referencia { titulo: t.into(), anio: None, ..v[0].clone() };
    let r = abrir(Path::new("/no-hay"), "apa").unwrap().escribir(&[sin("Una cosa"), sin("Otra cosa")], &[vec![c(0), c(1)]], "es");
    assert!(r.lista[0].0.contains("(s. f.-a)") && r.lista[1].0.contains("(s. f.-b)"), "{:?}", r.lista);
    assert_eq!(plano(&r.citas[0]), "(Prueba & Ejemplo, s. f.-a, s. f.-b)");
    let r = abrir(Path::new("/no-hay"), "apa").unwrap().escribir(&[sin("Una cosa"), v[2].clone()], &[vec![Citada { pagina: "1000".into(), ..c(0) }], vec![Citada { en_la_frase: true, ..c(0) }]], "en");
    assert_eq!(r.citas.iter().map(|x| plano(x)).collect::<Vec<_>>(), ["(Prueba & Ejemplo, n.d., p. 1000)", "Prueba and Ejemplo (n.d.)"]);
    let r = abrir(Path::new("/no-hay"), "apa").unwrap().escribir(&[Referencia { autores: "Vega, Ana; Ibarra & Hijos,".into(), ..v[0].clone() }], &[vec![Citada { en_la_frase: true, ..c(0) }], vec![c(0)]], "es");
    assert_eq!(r.citas.iter().map(|x| plano(x)).collect::<Vec<_>>(), ["Vega e Ibarra & Hijos (2006)", "(Vega & Ibarra & Hijos, 2006)"]);
    let (ieee, r) = con("ieee");
    assert!(ieee[0].starts_with("[1]") && ieee[3] == "[3]" && r.lista[1].0.starts_with("[2] A. Autora"), "{ieee:?} {:?}", r.lista);
    assert!(con("nature").1.citas[0][0].volada);
    assert!(abrir(Path::new("/no-hay"), "chicago-notas").unwrap().de_notas() && !abrir(Path::new("/no-hay"), "apa").unwrap().de_notas());
}

#[test]
fn estilos_propios() {
    let datos = std::env::temp_dir().join(format!("rr-csl-{}", crate::util::unico()));
    let csl = r#"<?xml version="1.0" encoding="utf-8"?><style xmlns="http://purl.org/net/xbiblio/csl" class="in-text" version="1.0"><info><title>Revista de prueba</title><id>http://ejemplo.org/prueba</id><updated>2026-01-01T00:00:00+00:00</updated></info>
        <citation><layout prefix="(" suffix=")" delimiter="; "><names variable="author"><name form="short"/></names></layout></citation>
        <bibliography><layout suffix="."><names variable="author"/><text variable="title" prefix=": "/></layout></bibliography></style>"#;
    let e = guardar(&datos, "Mi revista.csl", csl).unwrap();
    assert_eq!((e.id.as_str(), e.nombre.as_str()), ("propio:Mi-revista", "Revista de prueba"));
    assert!(todos(&datos).last().unwrap().2 && abrir(&datos, &e.id).unwrap().lista(&muestra(), "es")[0].0.contains("Un cuestionario inventado"));
    // uno que remite a otro incluido vale; si remite a uno que no está, se dice a cuál
    let remite = |a: &str| format!(r#"<?xml version="1.0" encoding="utf-8"?><style xmlns="http://purl.org/net/xbiblio/csl" version="1.0"><info><title>Remite</title><id>http://ejemplo.org/r</id><link href="http://www.zotero.org/styles/{a}" rel="independent-parent"/><updated>2026-01-01T00:00:00+00:00</updated></info></style>"#);
    assert_eq!(guardar(&datos, "r.csl", &remite("american-medical-association")).unwrap().nombre, "Remite");
    // los de Vancouver no llevan `<name/>` y la fecha sin mes dejaba un espacio: «2006 ;53»
    let nlm = guardar(&datos, "nlm.csl", &remite("nlm-citation-sequence-superscript")).unwrap().lista(&muestra(), "en")[0].0.clone();
    assert!(nlm.starts_with("1. Prueba M, Ejemplo JC. Un cuestionario") && nlm.contains("2006;53(1):80"), "{nlm}");
    assert!(guardar(&datos, "s.csl", &remite("revista-rara")).err().unwrap().1.contains("revista-rara"));
    assert!(guardar(&datos, "x.csl", "hola").is_err() && quitar(&datos, "apa").is_err());
    quitar(&datos, &e.id).unwrap();
    assert!(abrir(&datos, &e.id).is_err());
    let _ = std::fs::remove_dir_all(datos);
}

/// Un capítulo con editores, una tesis, un libro sin autores y un informe, como los exporta Zotero.
#[test]
fn libros_en_todos_los_estilos() {
    let l = |editores: &str, editorial: &str, edicion: &str, genero: &str| formatos::Libro { editores: editores.into(), editorial: editorial.into(), edicion: edicion.into(), genero: genero.into(), ..Default::default() };
    let r = [
        Referencia { titulo: "La voluntad en la vejez".into(), autores: "Capitular, Eva".into(), anio: Some(2014), revista: "El libro entero".into(), paginas: "45-62".into(), tipo: "chapter".into(), libro: l("Editora, Ana; Otro-Más, Luis", "Casa Imaginaria", "2.ª ed.", ""), ..Default::default() },
        Referencia { titulo: "Una tesis inventada".into(), autores: "Doctoranda, Marta".into(), anio: Some(2019), revista: "Universidad Inventada".into(), tipo: "thesis".into(), libro: l("", "", "", "PhD thesis"), ..Default::default() },
        Referencia { titulo: "Manual colectivo".into(), anio: Some(2018), revista: "Casa Dos".into(), tipo: "book".into(), libro: l("Directora, Inés; Segundo, Pau", "", "1", ""), ..Default::default() },
        Referencia { titulo: "Informe sobre la vejez".into(), autores: "Organización Mundial de la Salud".into(), anio: Some(2015), revista: "Organización Mundial de la Salud".into(), tipo: "report".into(), ..Default::default() },
    ];
    for (clave, nombre, _) in ESTILOS {
        let v = escrita(clave, &r);
        let junto = v.iter().map(|x| x.0.as_str()).collect::<Vec<_>>().join("\n");
        let bajo = junto.to_lowercase();
        // The Lancet, BMJ y Cell no dicen de qué universidad es una tesis
        for x in ["editora", "otro-más", "casa imaginaria", "directora", "segundo", "casa dos", "2018", "manual colectivo", "ed"] {
            assert!(bajo.contains(x), "{nombre}: falta «{x}» en\n{junto}");
        }
        assert!(bajo.contains("universidad inventada") || ["lancet", "bmj", "cell"].contains(clave), "{nombre}: {junto}");
        assert!(bajo.matches("el libro entero").count() == 1 && !bajo.contains("technical report") && !bajo.contains("..") && !bajo.contains("1.ª"), "{nombre}: {junto}");
        let citas = abrir(Path::new("/no-hay"), clave).unwrap().escribir(&r, &[vec![Citada { obra: 2, ..Default::default() }]], "es").citas;
        assert!(plano(&citas[0]).contains("Directora") || abrir(Path::new("/no-hay"), clave).unwrap().numerico(), "{nombre}: {}", plano(&citas[0]));
    }
    assert_eq!(escrita("vancouver", &r[2..3])[0].0, "1. Directora I, Segundo P, eds. Manual colectivo. Casa Dos; 2018.");
    assert_eq!(escrita("vancouver", &r[..1])[0].0, "1. Capitular E. La voluntad en la vejez. En: Editora A, Otro-Más L, eds. El libro entero. 2.ª ed. Casa Imaginaria; 2014:45-62.");
    assert_eq!(escrita("chicago", &r[..1])[0].0, "Capitular, Eva. 2014. «La voluntad en la vejez». En El libro entero, 2.ª ed., editado por Ana Editora y Luis Otro-Más. Casa Imaginaria.");
    assert_eq!(escrita("iso690", &r[2..3])[0].0, "DIRECTORA, Inés y SEGUNDO, Pau (eds.), 2018. Manual colectivo. Casa Dos.");
}

#[test]
fn la_lista_en_apa_va_por_cada_firmante() {
    let r = |a: &str, y: i64, t: &str| Referencia { titulo: t.into(), autores: a.into(), anio: Some(y), revista: "R".into(), tipo: "article".into(), ..Default::default() };
    let v = [
        r("Sutin, Angelina R.; Luchetti, Martina; Terracciano, Antonio", 2018, "Uno"), r("Sutin, Angelina R.; Luchetti, Martina; Sesker, Amanda A.", 2022, "Dos"),
        r("Sutin, Angelina R.", 2024, "Tres"), r("de la Fuente, María", 2020, "Cuatro"), r("Dávila, Luz", 2020, "Cinco"), r("Sutin, Angelina R.", 2024, "El otro"), r("", 2020, "La zeta"),
    ];
    let l: Vec<String> = escrita("apa", &v).into_iter().map(|x| x.0).collect();
    let sitio = |t: &str| l.iter().position(|x| x.contains(t)).unwrap();
    let orden = ["Cinco.", "Cuatro.", "El otro.", "Tres.", "Dos.", "Uno.", "La zeta."].map(sitio);
    assert_eq!(orden, [0, 1, 2, 3, 4, 5, 6], "{l:#?}");
    // «Di Marco» y «De la Cruz» no se parten: la partícula con mayúscula es del apellido
    for e in super::ESTILOS.iter().map(|x| x.0) {
        let t = escrita(e, &[r("Di Marco, María Elisa; Otra, Ana", 2022, "Uno"), r("De la Cruz, Juan; Otra, Ana", 2023, "Dos")]).into_iter().map(|x| x.0.to_lowercase()).collect::<String>();
        assert!(t.contains("di marco") && t.contains("de la cruz") && !t.contains(super::arreglos::UNIDO), "{e}: {t}");
    }
    assert!(l[2].contains("(2024a)") && l[3].contains("(2024b)"), "{l:#?}");
}

/// La lista que se baja en Word, OpenDocument, Markdown o LaTeX: el DOI salía como «<a href="…">».
#[test]
fn la_lista_en_marcas_no_lleva_html() {
    let mut v = muestra();
    v[0].doi = "10.1002/(SICI)1097(199903)55:3<243::AID>3.0.CO;2-N".into();
    v[1].titulo = "Un libro * & <raro>".into();
    for (clave, nombre, _) in ESTILOS {
        let t: String = escrita(clave, &v).iter().map(|x| en_marcas(&x.1) + "\n").collect();
        assert!(!["<a", "</", "&amp;", "&lt;", "<em", "<i>"].iter().any(|x| t.contains(x)), "{nombre}: {t}");
        assert_eq!(t.contains("https://doi.org/"), t.contains("https://doi.org/10.1002/(SICI)1097(199903)55:3<243::AID>3.0.CO;2-N"), "{nombre}: {t}");
    }
    let t: Vec<String> = escrita("apa", &v).iter().map(|x| en_marcas(&x.1)).collect();
    assert!(t[1].ends_with("*Revista Imaginaria*, *53*(1), 80–93. https://doi.org/10.1002/(SICI)1097(199903)55:3<243::AID>3.0.CO;2-N"), "{t:?}");
}

/// Lo que las definiciones de los estilos se inventaban, dejaban en inglés o ponían al revés.
#[test]
fn ni_inventos_ni_restos_en_ingles() {
    let v = [
        Referencia { titulo: "Un preprint".into(), autores: "de la Cruz, Juan; Vega, Ana".into(), anio: Some(2023), revista: "PsyArXiv".into(), doi: "10.31234/osf.io/zz9zz".into(), tipo: "article".into(), ..Default::default() },
        Referencia { titulo: "Una ponencia".into(), autores: "Vega, Ana".into(), anio: Some(2017), revista: "Actas del congreso".into(), paginas: "45-52".into(), tipo: "conference".into(), libro: crate::formatos::Libro { editorial: "Universidad de Ejemplo".into(), lugar: "Lima".into(), ..Default::default() }, ..Default::default() },
        Referencia { titulo: "Una página".into(), autores: "Organización Mundial de la Salud".into(), anio: Some(2022), otro_id: "url:https://e.org/x".into(), tipo: "article".into(), ..Default::default() },
        Referencia { titulo: "En prensa".into(), autores: "Vega, Ana".into(), anio: Some(2025), revista: "Revista Imaginaria".into(), doi: "10.5555/p".into(), tipo: "article".into(), ..Default::default() },
    ];
    for (clave, nombre, _) in ESTILOS {
        let t = escrita(clave, &v).into_iter().map(|x| x.0 + "\n" + &x.1).collect::<Vec<_>>().join("\n");
        let bajo = t.to_lowercase();
        for x in ["special issue", "advance online", "available from", "[no date]", ". online.", "published online"] {
            assert!(!bajo.contains(x), "{nombre}: «{x}» en\n{t}");
        }
        assert!(bajo.contains("actas del congreso") && bajo.contains("psyarxiv"), "{nombre}: {t}");
    }
    let v3 = escrita("vancouver", &v);
    assert_eq!(v3[0].0, "1. de la Cruz J, Vega A. Un preprint. PsyArXiv [preprint]. 2023. doi:10.31234/osf.io/zz9zz");
    assert!(v3[0].1.contains("<em>PsyArXiv</em> [preprint]. 2023"), "{v3:?}");
    assert!(escrita("chicago", &v).iter().any(|x| x.0 == "Vega, Ana. 2017. «Una ponencia». En Actas del congreso. Universidad de Ejemplo."), "{:?}", escrita("chicago", &v));
    assert!(escrita("iso690", &v).iter().any(|x| x.0.contains("Una página. En línea. 2022. Disponible en: https://e.org/x")), "{:?}", escrita("iso690", &v));
}

/// Para mirar un estilo suelto: `RAGIS_CSL_VER=estilo.csl cargo test --lib -- estilos::pruebas::ver_uno --nocapture`
#[test]
fn ver_uno() {
    let Ok(ruta) = std::env::var("RAGIS_CSL_VER") else { return };
    let csl = propios::leer_csl(Path::new("/no-hay"), &std::fs::read_to_string(ruta).unwrap()).unwrap();
    let r = muestra();
    let e = Estilo::nuevo("ver".into(), "ver".into(), csl).escribir(&r, &[vec![Citada::default()]], "en");
    println!("{:?}\n{}", e.citas, e.lista.iter().map(|x| x.0.as_str()).collect::<Vec<_>>().join("\n"));
}
