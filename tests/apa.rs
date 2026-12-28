//! 50 referencias variadas en APA 7 (en castellano: «En», «s. f.», «[Tesis]»), leídas desde BibTeX y RIS como las
//! exportan Zotero, Mendeley u otros gestores. Los autores y títulos son inventados.

use rust_ragis::formatos::{apa, leer_bibtex, leer_ris};

fn b(bib: &str) -> String {
    let v = leer_bibtex(bib);
    assert_eq!(v.len(), 1, "no se leyó la entrada: {bib}");
    apa(&v[0]).0
}

fn b_html(bib: &str) -> String {
    apa(&leer_bibtex(bib)[0]).1
}

fn r(ris: &str) -> String {
    let v = leer_ris(ris);
    assert_eq!(v.len(), 1, "no se leyó la entrada: {ris}");
    apa(&v[0]).0
}

/// Artículo con n autores «Nombre ApellidoNN».
fn n_autores(n: usize) -> String {
    let autores: Vec<String> = (1..=n).map(|i| format!("Ana Autora{i:02}")).collect();
    format!("@article{{x, author = {{{}}}, title = {{Muchos autores}}, journal = {{Revista Colectiva}}, year = {{2024}}, volume = {{1}}, pages = {{1--9}}}}", autores.join(" and "))
}

fn lista(desde: usize, hasta: usize) -> String {
    (desde..=hasta).map(|i| format!("Autora{i:02}, A.")).collect::<Vec<_>>().join(", ")
}

#[test]
fn cincuenta_referencias() {
    let casos: Vec<(String, &str)> = vec![
        // ---- autores: cantidad ----
        (
            b("@article{a1, author = {Soler, María}, title = {Sentido de vida en adultos}, journal = {Revista de Psicología}, year = {2020}, volume = {12}, number = {3}, pages = {45--60}, doi = {10.1234/rp.2020.12}}"),
            "Soler, M. (2020). Sentido de vida en adultos. Revista de Psicología, 12(3), 45–60. https://doi.org/10.1234/rp.2020.12",
        ),
        (
            b("@article{a2, author = {Ana Pérez and Luis Gómez}, title = {Propósito y salud}, journal = {Salud Mental}, year = {2019}, volume = {4}, pages = {10--20}}"),
            "Pérez, A., & Gómez, L. (2019). Propósito y salud. Salud Mental, 4, 10–20.",
        ),
        (
            b("@article{a3, author = {Ana Pérez and Luis Gómez and Rosa Díaz}, title = {Tres autores}, journal = {Salud Mental}, year = {2019}, volume = {4}}"),
            "Pérez, A., Gómez, L., & Díaz, R. (2019). Tres autores. Salud Mental, 4.",
        ),
        (b(&n_autores(20)), "PLACEHOLDER20"),
        (b(&n_autores(21)), "PLACEHOLDER21"),
        (b(&n_autores(25)), "PLACEHOLDER25"),
        // ---- autores institucionales ----
        (
            b("@book{i1, author = {{World Health Organization}}, title = {Mental health atlas}, publisher = {WHO}, year = {2021}}"),
            "World Health Organization. (2021). Mental health atlas. WHO.",
        ),
        (
            b("@techreport{i2, author = {{Organización Panamericana de la Salud (OPS)}}, title = {Informe regional}, year = {2022}}"),
            "Organización Panamericana de la Salud (OPS). (2022). Informe regional.",
        ),
        (
            b("@article{i3, author = {{Instituto Nacional de Estadística} and María Soler}, title = {Encuesta continua}, journal = {Boletín}, year = {2018}}"),
            "Instituto Nacional de Estadística, & Soler, M. (2018). Encuesta continua. Boletín.",
        ),
        (
            b("@article{i4, author = {{American Psychological Association} and {Consejo Nacional de Investigación}}, title = {Guía conjunta}, journal = {Boletín}, year = {2020}}"),
            "American Psychological Association, & Consejo Nacional de Investigación. (2020). Guía conjunta. Boletín.",
        ),
        // ---- nombres difíciles ----
        (b("@article{n1, author = {Jean-Paul Sartre}, title = {Ensayo}, journal = {Les Temps}, year = {1946}}"), "Sartre, J.-P. (1946). Ensayo. Les Temps."),
        (
            b("@article{n2, author = {García Márquez, Gabriel José}, title = {Crónica}, journal = {El Espectador}, year = {1955}}"),
            "García Márquez, G. J. (1955). Crónica. El Espectador.",
        ),
        (b("@article{n3, author = {Ludwig van Beethoven}, title = {Cartas}, journal = {Musik}, year = {1810}}"), "van Beethoven, L. (1810). Cartas. Musik."),
        (b("@article{n4, author = {María de la Fuente}, title = {Vejez}, journal = {Gerontología}, year = {2015}}"), "de la Fuente, M. (2015). Vejez. Gerontología."),
        (b("@article{n5, author = {Juan de Dios Pérez}, title = {Fe}, journal = {Teología}, year = {2001}}"), "Pérez, J. D. (2001). Fe. Teología."),
        (b("@article{n6, author = {van der Berg, Jan}, title = {Polders}, journal = {Water}, year = {2010}}"), "van der Berg, J. (2010). Polders. Water."),
        (b("@article{n7, author = {Beethoven, Ludwig van}, title = {Cartas}, journal = {Musik}, year = {1811}}"), "van Beethoven, L. (1811). Cartas. Musik."),
        (b("@article{n8, author = {King, Jr., Martin Luther}, title = {Sueño}, journal = {Speech}, year = {1963}}"), "King, M. L., Jr. (1963). Sueño. Speech."),
        (b("@article{n9, author = {Martin Luther King Jr.}, title = {Sueño}, journal = {Speech}, year = {1964}}"), "King, M. L., Jr. (1964). Sueño. Speech."),
        (b("@article{n10, author = {Platón}, title = {La república}, journal = {Diálogos}, year = {2000}}"), "Platón. (2000). La república. Diálogos."),
        (b("@article{n11, author = {Núñez, Íñigo}, title = {Señales}, journal = {Año}, year = {2012}}"), "Núñez, Í. (2012). Señales. Año."),
        (b("@article{n12, author = {ana maría lópez}, title = {Minúsculas}, journal = {R}, year = {2012}}"), "lópez, A. M. (2012). Minúsculas. R."),
        (b("@article{n13, author = {María del Carmen López}, title = {Nombres}, journal = {R}, year = {2013}}"), "López, M. C. (2013). Nombres. R."),
        (b("@article{n14, author = {Garc{\\'\\i}a, Mar{\\'\\i}a and Nu{\\~n}ez, Jos{\\'e}}, title = {Acentos de {\\LaTeX}}, journal = {R}, year = {2014}}"), "García, M., & Nuñez, J. (2014). Acentos de LaTeX. R."),
        (b("@article{n15, author = {Rosa Díaz and others}, title = {Y otros}, journal = {R}, year = {2015}}"), "Díaz, R. (2015). Y otros. R."),
        (b("@article{n16, author = {Jos\\'e Mart\\'{\\i}nez}, title = {Sin llaves}, journal = {R}, year = {2016}}"), "Martínez, J. (2016). Sin llaves. R."),
        // ---- libros ----
        (
            b("@book{l1, author = {Viktor E. Frankl}, title = {El hombre en busca de sentido}, publisher = {Herder}, year = {2015}}"),
            "Frankl, V. E. (2015). El hombre en busca de sentido. Herder.",
        ),
        (b("@book{l2, author = {Rosa Díaz}, title = {Libro sin editorial}, year = {2011}}"), "Díaz, R. (2011). Libro sin editorial."),
        (b("@book{l3, author = {Rosa Díaz}, title = {Libro con DOI}, publisher = {Paidós}, year = {2012}, doi = {10.9999/libro.1}}"), "Díaz, R. (2012). Libro con DOI. Paidós. https://doi.org/10.9999/libro.1"),
        // ---- capítulos y ponencias ----
        (
            b("@incollection{c1, author = {Laura Ruiz}, title = {Evaluación del sentido}, booktitle = {Manual de psicometría}, pages = {101--130}, year = {2018}}"),
            "Ruiz, L. (2018). Evaluación del sentido. En Manual de psicometría (pp. 101–130).",
        ),
        (b("@inbook{c2, author = {Laura Ruiz}, title = {Capítulo sin páginas}, booktitle = {Manual}, year = {2019}}"), "Ruiz, L. (2019). Capítulo sin páginas. En Manual."),
        (
            b("@inproceedings{c3, author = {Laura Ruiz and Pablo Silva}, title = {Ponencia}, booktitle = {Actas del Congreso de Psicología}, pages = {5-8}, year = {2020}}"),
            "Ruiz, L., & Silva, P. (2020). Ponencia. En Actas del Congreso de Psicología (pp. 5–8).",
        ),
        // ---- tesis ----
        (
            b("@phdthesis{t1, author = {Pablo Silva}, title = {Bienestar y propósito}, school = {Universidad de la República}, year = {2021}}"),
            "Silva, P. (2021). Bienestar y propósito [Tesis de doctorado, Universidad de la República].",
        ),
        (b("@mastersthesis{t2, author = {Pablo Silva}, title = {Tesis sin universidad}, year = {2017}}"), "Silva, P. (2017). Tesis sin universidad [Tesis de maestría]."),
        // ---- años, títulos y autores ausentes ----
        (b("@article{s1, author = {Rosa Díaz}, title = {Sin fecha}, journal = {R}}"), "Díaz, R. (s. f.). Sin fecha. R."),
        (b("@article{s2, title = {Sin autores}, journal = {Revista}, year = {2020}, volume = {1}}"), "Sin autores. (2020). Revista, 1."),
        (b("@misc{s3, title = {Ni autores ni fecha}}"), "Ni autores ni fecha. (s. f.)."),
        (b("@article{s4, author = {Pablo Silva}, title = {¿Existe el sentido?}, journal = {Revista X}, year = {2020}, volume = {3}, number = {1}, pages = {1--2}}"), "Silva, P. (2020). ¿Existe el sentido? Revista X, 3(1), 1–2."),
        (b("@article{s5, author = {Pablo Silva}, title = {Título con punto.}, journal = {R}, year = {2020}}"), "Silva, P. (2020). Título con punto. R."),
        // ---- DOI, páginas, volumen y número ----
        (b("@article{d1, author = {Rosa Díaz}, title = {DOI como enlace}, journal = {R}, year = {2020}, doi = {https://doi.org/10.1037/ABC.123}}"), "Díaz, R. (2020). DOI como enlace. R. https://doi.org/10.1037/abc.123"),
        (b("@article{d2, author = {Rosa Díaz}, title = {DOI con prefijo}, journal = {R}, year = {2020}, doi = {doi:10.5555/x.9.}}"), "Díaz, R. (2020). DOI con prefijo. R. https://doi.org/10.5555/x.9"),
        (b("@article{d3, author = {Rosa Díaz}, title = {Número de artículo}, journal = {PLOS ONE}, year = {2021}, volume = {16}, number = {4}, pages = {e0249123}}"), "Díaz, R. (2021). Número de artículo. PLOS ONE, 16(4), Artículo e0249123."),
        (b("@article{d4, author = {Rosa Díaz}, title = {Una página}, journal = {R}, year = {2021}, volume = {2}, pages = {15}}"), "Díaz, R. (2021). Una página. R, 2, 15."),
        (b("@article{d5, author = {Rosa Díaz}, title = {Número sin volumen}, journal = {R}, year = {2021}, number = {2}, pages = {3--4}}"), "Díaz, R. (2021). Número sin volumen. R, (2), 3–4."),
        (b("@article{d6, author = {Rosa Díaz}, title = {Revista con ampersand}, journal = {Psychology \\& Health}, year = {2021}}"), "Díaz, R. (2021). Revista con ampersand. Psychology & Health."),
        // ---- RIS ----
        (
            r("TY  - JOUR\nAU  - Steger, Michael F.\nAU  - Frazier, Patricia\nTI  - Meaning in life\nJO  - Journal of Tests\nPY  - 2006\nVL  - 53\nIS  - 1\nSP  - 80\nEP  - 93\nDO  - 10.1037/0022-0167.53.1.80\nER  - \n"),
            "Steger, M. F., & Frazier, P. (2006). Meaning in life. Journal of Tests, 53(1), 80–93. https://doi.org/10.1037/0022-0167.53.1.80",
        ),
        (r("TY  - BOOK\nAU  - Díaz, Rosa\nTI  - Libro en RIS\nPB  - Siglo XXI\nPY  - 2009\nER  - \n"), "Díaz, R. (2009). Libro en RIS. Siglo XXI."),
        (
            r("TY  - CHAP\nAU  - Ruiz, Laura\nTI  - Capítulo en RIS\nT2  - Libro colectivo\nSP  - 11\nEP  - 29\nPY  - 2014\nER  - \n"),
            "Ruiz, L. (2014). Capítulo en RIS. En Libro colectivo (pp. 11–29).",
        ),
        (r("TY  - THES\nAU  - Silva, Pablo\nTI  - Tesis en RIS\nPB  - Universidad Católica\nPY  - 2019\nER  - \n"), "Silva, P. (2019). Tesis en RIS [Tesis, Universidad Católica]."),
        (r("TY  - JOUR\nAU  - Díaz, Rosa\nTI  - DOI en el enlace\nJO  - R\nPY  - 2018\nUR  - https://doi.org/10.1000/xyz.5\nER  - \n"), "Díaz, R. (2018). DOI en el enlace. R. https://doi.org/10.1000/xyz.5"),
    ];
    assert_eq!(casos.len(), 50, "deben ser 50 referencias");
    let esperado_20 = format!("{}, & Autora20, A. (2024). Muchos autores. Revista Colectiva, 1, 1–9.", lista(1, 19));
    let esperado_21 = format!("{}, . . . Autora21, A. (2024). Muchos autores. Revista Colectiva, 1, 1–9.", lista(1, 19));
    let esperado_25 = format!("{}, . . . Autora25, A. (2024). Muchos autores. Revista Colectiva, 1, 1–9.", lista(1, 19));
    let mut fallos = vec![];
    for (i, (obtenido, esperado)) in casos.iter().enumerate() {
        let esperado = match *esperado {
            "PLACEHOLDER20" => esperado_20.as_str(),
            "PLACEHOLDER21" => esperado_21.as_str(),
            "PLACEHOLDER25" => esperado_25.as_str(),
            e => e,
        };
        if obtenido != esperado {
            fallos.push(format!("#{}\n  obtenido: {obtenido}\n  esperado: {esperado}", i + 1));
        }
    }
    assert!(fallos.is_empty(), "{} de 50 referencias mal:\n{}", fallos.len(), fallos.join("\n"));
}

/// Cursivas: revista y volumen en un artículo; título en libros y tesis; título del libro en un capítulo.
#[test]
fn cursivas() {
    let h = b_html("@article{a, author = {Rosa Díaz}, title = {Salud & bienestar}, journal = {Revista}, year = {2020}, volume = {3}, number = {2}}");
    assert!(h.contains("Salud &amp; bienestar") && h.contains("<i>Revista</i>, <i>3</i>(2)"), "{h}");
    let h = b_html("@book{l, author = {Rosa Díaz}, title = {Un libro}, publisher = {Herder}, year = {2020}}");
    assert!(h.contains("<i>Un libro</i>. Herder."), "{h}");
    let h = b_html("@phdthesis{t, author = {Rosa Díaz}, title = {Una tesis}, school = {UdelaR}, year = {2020}}");
    assert!(h.contains("<i>Una tesis</i> [Tesis de doctorado, UdelaR]."), "{h}");
    let h = b_html("@incollection{c, author = {Rosa Díaz}, title = {Un capítulo}, booktitle = {Un manual}, pages = {1--2}, year = {2020}}");
    assert!(h.contains("En <i>Un manual</i> (pp. 1–2)."), "{h}");
}
