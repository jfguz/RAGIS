//! El apellido con partícula, dos personas del mismo apellido y dos firmas largas que se acortan igual.
use super::*;

fn obra(titulo: &str, autores: &str, anio: i64) -> Referencia {
    Referencia { titulo: titulo.into(), autores: autores.into(), anio: Some(anio), revista: "Paidós".into(), tipo: "book".into(), ..Default::default() }
}

fn obras() -> Vec<Referencia> {
    vec![
        obra("Uno", "García, José", 2017),
        obra("Dos", "García, Marta", 2016),
        obra("Tres", "García, Pablo", 2016),
        obra("Cuatro", "de la Fuente, Rosa", 2015),
        obra("Cinco", "Lara, Ana; Mora, Eva; Nieto, Luz", 2018),
        obra("Seis", "Lara, Ana; Mora, Eva; Otero, Paz", 2018),
        obra("Siete", "Roca, Ana; Mora, Eva; Nieto, Luz; Paz, Leo", 2019),
        obra("Ocho", "Roca, Ana; Vera, Sol; Otero, Paz; Gil, Ada", 2019),
        obra("Nueve", "van der Berg, Jan; Soler, Marta", 2014),
        obra("Diez", "García, Marta", 2016),
        obra("Once", "García Pérez, Ana", 2016),
        obra("Doce", "Fuente, Marta", 2015),
        obra("Trece", "Garcías, Ana", 2011),
    ]
}

fn escribe(clave: &str, grupos: &[&[usize]], frase: bool, idioma: &str) -> (Vec<String>, Vec<String>) {
    let g: Vec<Vec<Citada>> = grupos.iter().map(|g| g.iter().map(|i| Citada { obra: *i, en_la_frase: frase, ..Default::default() }).collect()).collect();
    let e = abrir(Path::new("/no-hay"), clave).unwrap().escribir(&obras(), &g, idioma);
    (e.citas.iter().map(|c| plano(c).replace('\u{a0}', " ")).collect(), e.lista.into_iter().map(|x| x.0).collect())
}

#[test]
fn cada_firma_se_distingue_en_apa() {
    let (citas, lista) = escribe("apa-y", &[&[0, 1], &[2], &[3], &[4, 5], &[6, 7], &[8], &[1, 9], &[10, 11], &[12]], false, "es");
    assert_eq!(
        citas,
        [
            "(J. García, 2017; M. García, 2016b)",
            "(P. García, 2016)",
            "(de la Fuente, 2015)",
            "(Lara, Mora y Nieto, 2018; Lara, Mora y Otero, 2018)",
            "(Roca, Mora, et al., 2019; Roca, Vera, et al., 2019)",
            "(van der Berg y Soler, 2014)",
            "(M. García, 2016a, 2016b)",
            "(Fuente, 2015; García Pérez, 2016)",
            "(Garcías, 2011)",
        ]
    );
    // la letra, solo a dos obras de la misma persona; y García, antes que García Pérez y que Garcías
    let empieza: Vec<&str> = lista.iter().map(|x| x.split(". ").next().unwrap()).collect();
    assert_eq!(empieza, ["de la Fuente, R", "Fuente, M", "García, J", "García, M", "García, M", "García, P", "García Pérez, A", "Garcías, A", "Lara, A., Mora, E", "Lara, A., Mora, E", "Roca, A., Mora, E., Nieto, L", "Roca, A., Vera, S., Otero, P", "van der Berg, J"]);
    assert_eq!(lista.iter().filter(|x| x.contains("2016a") || x.contains("2016b")).count(), 2, "{lista:#?}");
    assert!(!lista.iter().any(|x| x.contains("2018a") || x.contains("2019a")), "{lista:#?}");
    // dentro de la frase, con la palabra
    assert_eq!(escribe("apa", &[&[4], &[5], &[3], &[8], &[1]], true, "en").0, ["Lara, Mora, and Nieto (2018)", "Lara, Mora, and Otero (2018)", "de la Fuente (2015)", "van der Berg and Soler (2014)", "García (2016)"]);
}

#[test]
fn y_en_los_demas_estilos() {
    for (clave, ..) in ESTILOS {
        let e = abrir(Path::new("/no-hay"), clave).unwrap();
        if e.numerico() || e.de_notas() || clave.starts_with("apa") && *clave != "apsa" {
            continue;
        }
        let (citas, lista) = escribe(clave, &[&[0, 1], &[2], &[3], &[8], &[10], &[12]], false, "es");
        let todo = citas.join(" ");
        assert!(todo.to_lowercase().contains("de la fuente") && todo.to_lowercase().contains("van der berg"), "{clave}: {todo}");
        assert!(["J. García", "García, J."].iter().any(|x| todo.contains(x)) && ["P. García", "García, P."].iter().any(|x| todo.contains(x)), "{clave}: {todo}");
        // son tres personas: ninguna lleva letra, ni en el texto ni en la lista
        assert!(!todo.contains("2016a") && !lista.iter().any(|x| x.contains("2016a")), "{clave}: {todo} {lista:#?}");
        let sitio = |t: &str| lista.iter().position(|x| x.contains(t)).unwrap_or_else(|| panic!("{clave}: {lista:#?}"));
        assert!(sitio("Uno") < sitio("Once") && sitio("Once") < sitio("Trece"), "{clave}: {lista:#?}");
        assert!(!format!("{todo}{lista:?}").chars().any(|c| c.is_control() || c == '\u{2E31}'), "{clave}: {todo}");
    }
}

/// Una obra sin firma no pierde el título, y nada inventado se cuela en la lista.
#[test]
fn sin_firma_sin_volumen_y_con_letras() {
    let a = |tipo: &str, t: &str, rev: &str, vol: &str, doi: &str| Referencia { titulo: t.into(), autores: "Soler, Ana".into(), anio: Some(2020), revista: rev.into(), tipo: tipo.into(), volumen: vol.into(), paginas: if vol.is_empty() { "".into() } else { "1-2".into() }, doi: doi.into(), ..Default::default() };
    let refs = [
        a("article", "El propósito en la vida de los mayores", "Revista de Psicología", "", "10.1/a#b"),
        a("article", "Purpose in life among older adults", "Journal of Ageing", "1", "10.1/x"),
        a("article", "La soledad en las ciudades", "Boletín", "7", ""),
        a("book", "Los años de la memoria", "Paidós", "", ""),
        Referencia { autores: "".into(), ..a("article", "Vejez en el sur", "Rev", "2", "") },
    ];
    let letra = regex::Regex::new(r"2020([a-d])").unwrap();
    for (clave, ..) in ESTILOS {
        let estilo = abrir(Path::new("/no-hay"), clave).unwrap();
        for idioma in ["es", "en"] {
            let g: Vec<Vec<Citada>> = [false, true].iter().flat_map(|f| (0..5).map(|i| vec![Citada { obra: i, en_la_frase: *f, ..Default::default() }])).collect();
            let e = estilo.escribir(&refs, &g, idioma);
            let lista = e.lista.iter().map(|x| x.0.as_str()).collect::<Vec<_>>().join("\n");
            assert!(!["[Preprint]", "ahead of print", " : ", "doi.org/10.1/a#b", "sin fecha", "no date"].iter().any(|x| lista.contains(x)), "{clave} {idioma}: {lista}");
            if estilo.numerico() || estilo.de_notas() {
                continue;
            }
            let (dentro, frase) = (plano(&e.citas[4]), plano(&e.citas[9]));
            let quien = if *clave == "harvard" { "Rev" } else { "Vejez en el sur" };
            assert!(dentro.contains(quien) && frase.contains(quien) && !frase.starts_with('('), "{clave} {idioma}: {dentro} // {frase}");
            assert!(*clave == "mla" || frase.ends_with(" (2020)"), "{clave} {idioma}: {frase}");
            // la letra del texto está en la lista
            for i in 0..4 {
                let Some(l) = letra.captures(&plano(&e.citas[i])).map(|m| m[0].to_string()) else { assert_eq!(*clave, "mla"); continue };
                assert!(e.lista.iter().any(|x| x.0.to_lowercase().contains(&refs[i].titulo[..15].to_lowercase()) && x.0.contains(&l)), "{clave} {idioma}: {l} {lista}");
            }
        }
    }
}
