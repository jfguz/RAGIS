use super::*;

#[test]
fn reconoce_identificadores_en_cualquier_forma() {
    let id = |q: &str| match reconocer(q) {
        Entrada::Identificadores(v) => v,
        x => panic!("{q}: {x:?}"),
    };
    for q in ["10.1037/0022-0167.53.1.80", "doi:10.1037/0022-0167.53.1.80", "https://doi.org/10.1037/0022-0167.53.1.80", "Steger, M. F. (2006). MLQ. J Couns Psychol. https://doi.org/10.1037/0022-0167.53.1.80"] {
        assert_eq!(id(q), vec![Identificador::Doi("10.1037/0022-0167.53.1.80".into())], "{q}");
    }
    for q in ["PMID: 28931024", "28931024", "https://pubmed.ncbi.nlm.nih.gov/28931024/"] {
        assert_eq!(id(q), vec![Identificador::Pmid("28931024".into())], "{q}");
    }
    assert_eq!(id("https://pmc.ncbi.nlm.nih.gov/articles/PMC5606922/"), vec![Identificador::Pmcid("PMC5606922".into())]);
    for q in ["arXiv:2101.00001v2", "https://arxiv.org/pdf/2101.00001", "2101.00001", "10.48550/arXiv.2101.00001"] {
        assert_eq!(id(q), vec![Identificador::Arxiv("2101.00001".into())], "{q}");
    }
    assert_eq!(id("10.5555/a, 10.5555/b\n10.5555/a").len(), 2, "varios, sin repetir");
    assert_eq!(reconocer("covid-19 2020"), Entrada::Temas);
    assert_eq!(reconocer("meaning in life questionnaire validation"), Entrada::Temas);
}

#[test]
fn reconoce_una_referencia_pegada() {
    assert!(matches!(reconocer("Steger, M. F., Frazier, P., Oishi, S., & Kaler, M. (2006). The meaning in life questionnaire. Journal of Counseling Psychology, 53(1), 80-93."), Entrada::Cita(_)));
    assert!(matches!(reconocer("Frankl VE, Man's search for meaning: an introduction to logotherapy. New York: Pocket Books, 1985."), Entrada::Cita(_)));
    for c in ["Frankl VE. El hombre en busca de sentido. 1946", "Frankl, V. E. El hombre en busca de sentido (libro), 1946", "Frankl V. El hombre en busca de sentido (libro). Herder; 1991.", "García-Alandete J, Rosa E. Estructura del PIL. 2013"] {
        assert!(matches!(reconocer(c), Entrada::Cita(_)), "{c}");
    }
    for t in ["COVID-19 AND loneliness 2020 older adults", "Purpose in life y mortalidad 2019 en mayores", "Frankl logoterapia 2015 revisión sistemática"] {
        assert_eq!(reconocer(t), Entrada::Temas, "{t}");
    }
    assert_eq!(reconocer("salud mental del personal de salud durante la COVID-19 en 2020 y 2021 en América"), Entrada::Temas);
    assert_eq!(reconocer("autor:steger año:2006 presence of meaning and search for meaning, well-being"), Entrada::Temas);
}

#[test]
fn separa_campos_operadores_y_frases() {
    let c = Consulta::leer("«meaning in life» Y (aged O elderly) NO adolescents autor:steger título:\"questionnaire\" revista:\"Aging & Mental Health\" año:2010-2020");
    assert_eq!(c.con_sintaxis(), "\"meaning in life\" AND (aged OR elderly) NOT adolescents");
    assert_eq!(c.plana(), "meaning in life aged elderly");
    assert_eq!((c.autor.clone(), c.titulo.clone(), c.revista.clone()), (vec!["steger".to_string()], vec!["questionnaire".to_string()], vec!["Aging & Mental Health".to_string()]));
    assert_eq!((c.desde, c.hasta), (Some(2010), Some(2020)));
    assert_eq!((c.negadas(), c.frases()), (vec!["adolescents".to_string()], vec!["meaning in life".to_string()]));
    assert_eq!(Consulta::leer("año:2015-").desde, Some(2015));
    assert_eq!(Consulta::leer("year:2015").hasta, Some(2015));
    // sin operadores colgando ni paréntesis sueltos
    assert_eq!(Consulta::leer("AND meaning OR (").con_sintaxis(), "meaning");
    assert_eq!(Consulta::leer("SENTIDO Y PROPOSITO").con_sintaxis(), "SENTIDO Y PROPOSITO", "todo en mayúsculas no son operadores");
    assert_eq!(Consulta::leer("resiliencia -infancia").con_sintaxis(), "resiliencia NOT infancia");
    assert_eq!(Consulta::leer("well-being COVID-19").plana(), "well-being COVID-19");
}

#[test]
fn comprueba_lo_que_las_bases_ignoran() {
    let c = Consulta::leer("\"meaning in life\" NOT adolescents");
    assert!(c.cumple("Meaning in Life and aging", "Older adults…", "", ""));
    assert!(!c.cumple("Life and its meaning", "Older adults…", "", ""), "la frase exacta no está");
    assert!(c.cumple("Life and its meaning", "", "", ""), "sin resumen no se puede saber: se deja");
    assert!(!c.cumple("Meaning in life in adolescents", "x", "", ""));
    let a = Consulta::leer("autor:Martínez revista:\"Ciencias Psicológicas\"");
    assert!(a.cumple("t", "", "Martinez, Ana; Otro, B.", "Ciencias Psicologicas"));
    assert!(!a.cumple("t", "", "Pérez, Ana", "Ciencias Psicologicas") && !a.cumple("t", "", "Martinez, Ana", "Psicothema"));
}

#[test]
fn mide_cuanto_de_la_busqueda_hay_en_la_obra() {
    let t = Consulta::leer("competencias emocionales en la educación").terminos();
    assert_eq!(cobertura(&t, "Las competencias emocionales y la educación", ""), 1.0);
    assert!(cobertura(&t, "Competencia emocional", "en educación secundaria") > 0.8, "{t:?}");
    assert_eq!(cobertura(&t, "Impacto de la COVID-19", "Estudio transversal"), 0.0);
}

#[test]
fn distingue_el_idioma_de_la_busqueda() {
    let oro: serde_json::Value = serde_json::from_str(include_str!("../../../eval/literatura-oro.json")).unwrap();
    let mal: Vec<String> = oro["consultas"].as_array().unwrap().iter().filter(|c| idioma(c["consulta"].as_str().unwrap()) != c["idioma"]).map(|c| format!("{} → «{}»", c["consulta"], idioma(c["consulta"].as_str().unwrap()))).collect();
    assert!(mal.is_empty(), "{mal:?}");
    assert_ne!(idioma("burnout nurses"), "es");
    for q in ["mindfulness burnout enfermeras", "burnout docentes mindfulness sintomas", "coping strategies cuidadoras", "bullying ciberacoso escolares"] {
        assert_eq!(idioma(q), "es", "{q}");
    }
    for q in ["dementia caregiver burden", "schizophrenia insomnia", "placebo response depression", "childhood trauma resilience", "burnout nurses mindfulness", "stigma HIV Africa", "data replica psychology"] {
        assert_ne!(idioma(q), "es", "{q}");
    }
    for (q, i) in [("sentido de la vida", "es"), ("propósito vital vejez", "es"), ("sentido da vida em idosos", "pt"), ("avaliação da qualidade de vida", "pt"), ("meaning of life elderly", "en"), ("resiliencia", "es"), ("apoyo social mayores", "es")] {
        assert_eq!(idioma(q), i, "{q}");
    }
}
