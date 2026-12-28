//! APA y otros estilos escriben el título como una frase («Meaning in life among older adults»), y muchas bases lo dan Con
//! Mayúsculas En Cada Palabra. Pasarlo a mano es lento y hacerlo a ciegas estropea los nombres propios, así que aquí solo se
//! propone: los nombres se reconocen porque el propio artículo los escribe con mayúscula en mitad de una frase.
use crate::texto::normalizar;
use regex::Regex;
use std::collections::HashMap;
use std::sync::OnceLock;

/// Nombres propios en cualquier idioma: países, personas que dan nombre a algo, meses en inglés aparte.
const NOMBRES: &[&str] = &[
    "africa", "america", "asia", "europe", "europa", "argentina", "australia", "austria", "belgium", "bolivia", "brazil", "brasil", "canada", "chile", "china", "colombia", "cuba", "denmark", "ecuador", "egypt", "england",
    "espana", "spain", "finland", "france", "francia", "germany", "alemania", "ghana", "greece", "hong", "kong", "hungary", "india", "indonesia", "iran", "iraq", "ireland", "israel", "italy", "italia", "japan", "japon", "kenya", "korea",
    "malaysia", "mexico", "netherlands", "nigeria", "norway", "pakistan", "paraguay", "peru", "philippines", "poland", "polonia", "portugal", "romania", "russia", "scotland", "singapore", "sweden", "switzerland", "taiwan",
    "thailand", "turkey", "turquia", "uganda", "ukraine", "uruguay", "venezuela", "vietnam", "wales", "york", "london", "kingdom",
    "alzheimer", "parkinson", "bayes", "cronbach", "frankl", "likert", "maslow", "carlo", "pearson", "rasch", "rosenberg", "spearman", "beck", "markov", "poisson", "gauss", "covid", "facebook", "twitter", "instagram",
];
/// En inglés, y solo en inglés, también las nacionalidades, las lenguas, las religiones, los meses y los días.
const SOLO_INGLES: &[&str] = &[
    "african", "american", "americans", "asian", "european", "argentine", "argentinian", "australian", "austrian", "belgian", "brazilian", "british", "canadian", "chilean", "chinese", "colombian", "cuban", "danish", "dutch", "egyptian",
    "english", "finnish", "french", "german", "greek", "hispanic", "hungarian", "indian", "indonesian", "iranian", "irish", "israeli", "italian", "japanese", "korean", "latin", "latino", "latinos", "malaysian", "mexican", "nigerian",
    "norwegian", "persian", "peruvian", "polish", "portuguese", "romanian", "russian", "spanish", "swedish", "swiss", "thai", "turkish", "ukrainian", "uruguayan", "vietnamese", "western", "buddhist", "catholic", "christian", "christians",
    "hindu", "islamic", "jewish", "muslim", "muslims", "bayesian", "gaussian", "january", "february", "april", "june", "july", "august", "september", "october", "november", "december", "monday", "sunday",
];
/// Con lo que acaba el nombre de una prueba, que en APA va con mayúsculas.
const PRUEBAS: &[&str] = &["scale", "scales", "test", "questionnaire", "inventory", "index", "checklist", "survey", "schedule", "battery", "escala", "cuestionario", "inventario", "indice"];

/// Nombres de dos palabras que sueltas no lo son.
const DOBLES: &[&str] = &["monte carlo", "united states", "united kingdom", "united nations", "new york", "new zealand", "south africa", "south korea", "latin america", "north america", "south america", "middle east", "saudi arabia", "sri lanka", "puerto rico", "costa rica", "estados unidos", "reino unido", "nueva york", "nueva zelanda", "america latina"];
/// «American Psychological Association»: con dos palabras en mayúscula delante es una organización.
const ORGANIZACIONES: &[&str] = &["association", "organization", "organisation", "society", "university", "institute", "council", "asociacion", "organizacion", "sociedad", "universidad", "instituto"];

fn palabra() -> &'static Regex {
    static RE: OnceLock<Regex> = OnceLock::new();
    RE.get_or_init(|| Regex::new(r"[\p{L}\p{N}]+(?:['’]\p{L}+)?").expect("patrón"))
}

fn empieza_en_mayuscula(w: &str) -> bool {
    w.starts_with(char::is_uppercase)
}

/// «LMS», «McDonald», «COVID19», «lavaanR»: lleva mayúsculas o cifras que no son la inicial.
fn con_forma_propia(w: &str) -> bool {
    w.chars().skip(1).any(char::is_uppercase) || w.chars().any(char::is_numeric)
}

/// Cuántas veces el texto escribe cada palabra con mayúscula y con minúscula en mitad de una frase.
fn como_se_escribe(texto: &str) -> HashMap<String, (usize, usize)> {
    static SIGUE: OnceLock<Regex> = OnceLock::new();
    // «the Perceived Stress…», «the Assessment of Spirituality…»: la mayúscula es del nombre entero
    let sigue = SIGUE.get_or_init(|| Regex::new(r"^[ -](?:(?:of|and|in|for|the|to|with|de|del|la|el|y|en|do|da|e) ){0,3}\p{Lu}").expect("patrón"));
    let mut m: HashMap<String, (usize, usize)> = HashMap::new();
    let mut anterior: Option<regex::Match> = None;
    for w in palabra().find_iter(texto) {
        // solo cuenta tras una palabra en minúscula y sin punto por medio: ni principio de frase ni un título
        if let Some(a) = anterior.filter(|a| a.as_str().starts_with(char::is_lowercase)) {
            let entre = &texto[a.end()..w.start()];
            if !entre.is_empty() && !entre.contains(['.', ':', '?', '!', '\n', '•']) {
                let x = m.entry(normalizar(w.as_str())).or_default();
                if !empieza_en_mayuscula(w.as_str()) { x.1 += 1 } else if !sigue.is_match(&texto[w.end()..]) { x.0 += 1 }
            }
        }
        anterior = Some(w);
    }
    m
}

/// El título escrito como una frase, o `None` si ya lo está o no se sabe decir. `texto`: el resumen y el principio del artículo.
pub fn como_frase(titulo: &str, texto: &str) -> Option<String> {
    let v: Vec<regex::Match> = palabra().find_iter(titulo).collect();
    let espaciado = format!(" {} ", normalizar(titulo));
    let hay = |l: &[&str]| l.iter().any(|w| espaciado.contains(&format!(" {w} ")));
    if v.len() < 3 || hay(&["und", "der", "das", "fur", "eine", "zur"]) {
        return None; // en alemán los sustantivos van con mayúscula
    }
    let ingles = !hay(&["de", "del", "la", "el", "los", "las", "y", "en", "e", "da", "do", "et", "des", "les"]);
    let empieza = |i: usize| i == 0 || { let e = &titulo[v[i - 1].end()..v[i].start()]; e.contains([':', '?', '!', '—', '/', '¿', '¡']) || e.contains(". ") || e.contains(" – ") || e.contains(" - ") };
    let largas: Vec<&str> = (0..v.len()).filter(|&i| !empieza(i)).map(|i| v[i].as_str()).filter(|w| w.chars().count() > 3 && w.starts_with(char::is_alphabetic)).collect();
    let todo_mayusculas = !titulo.chars().any(char::is_lowercase);
    if largas.len() < 2 || largas.iter().filter(|w| empieza_en_mayuscula(w)).count() * 10 < largas.len() * 6 {
        return None;
    }

    let escrito = como_se_escribe(texto);
    let seguido = texto.split_whitespace().collect::<Vec<_>>().join(" ");
    let mut queda = vec![false; v.len()];
    for i in 0..v.len() {
        // el nombre de una prueba, si el artículo lo escribe así
        if PRUEBAS.contains(&normalizar(v[i].as_str()).as_str()) && !todo_mayusculas {
            if let Some(d) = (i.saturating_sub(8)..i).find(|&d| empieza_en_mayuscula(v[d].as_str()) && en_frase(&seguido, &titulo[v[d].start()..v[i].end()])) {
                queda[d..=i].fill(true);
            }
        }
        if i > 0 && DOBLES.contains(&format!("{} {}", normalizar(v[i - 1].as_str()), normalizar(v[i].as_str())).as_str()) {
            queda[i - 1..=i].fill(true);
        }
        if ORGANIZACIONES.contains(&normalizar(v[i].as_str()).as_str()) && !todo_mayusculas && !v.get(i + 1).is_some_and(|s| ["between", "with", "of", "among", "entre", "de"].contains(&normalizar(s.as_str()).as_str())) {
            let d = (0..i).rev().take_while(|&d| empieza_en_mayuscula(v[d].as_str()) && titulo[v[d].end()..v[d + 1].start()] == *" ").last().unwrap_or(i);
            if i - d >= 2 {
                queda[d..=i].fill(true);
            }
        }
        // unas siglas escritas como palabra: «(Aspires)»
        queda[i] |= titulo[..v[i].start()].ends_with('(') && titulo[v[i].end()..].starts_with(')');
        // «Perceived Stress Scale (PSS)»: las siglas dicen dónde empieza el nombre
        let siglas = v[i].as_str();
        if i > 1 && siglas.chars().count() >= 2 && siglas.chars().all(char::is_uppercase) && titulo[..v[i].start()].ends_with('(') && !todo_mayusculas {
            let (mut d, mut faltan) = (i, siglas.chars().rev().peekable());
            while d > 0 && faltan.peek().is_some() {
                d -= 1;
                if v[d].as_str().chars().next() == faltan.peek().copied() {
                    faltan.next();
                } else if empieza_en_mayuscula(v[d].as_str()) {
                    break;
                }
            }
            if faltan.peek().is_none() {
                queda[d..i].fill(true);
            }
        }
    }
    let mut sale = String::new();
    let mut hasta = 0;
    for (i, m) in v.iter().enumerate() {
        sale.push_str(&titulo[hasta..m.start()]);
        hasta = m.end();
        let (w, n) = (m.as_str(), normalizar(m.as_str()));
        let base = n.split(['\'', '’']).next().unwrap_or(&n).to_string();
        let (con, sin) = escrito.get(&n).copied().unwrap_or_default();
        let nombre = NOMBRES.contains(&base.as_str()) || (ingles && SOLO_INGLES.contains(&base.as_str())) || (con > 0 && con > sin * 4 && n.chars().count() > 3 && !PRUEBAS.contains(&n.as_str()));
        let suelta = w.chars().count() == 1 && !["A", "Y", "E", "O", "U"].contains(&w);
        if todo_mayusculas {
            // sin minúsculas no se distinguen las siglas: solo las que el texto escribe así
            let siglas = w.chars().count() > 1 && w.chars().any(char::is_alphabetic) && palabra().find_iter(texto).any(|x| x.as_str() == w) && sin == 0 && con > 0;
            let baja = w.to_lowercase();
            // «P53 MUTATIONS…»: si el artículo escribe «p53», así va también al principio
            let minuscula = con_forma_propia(w) && palabra().find_iter(texto).any(|x| x.as_str() == baja);
            sale.push_str(&if siglas { w.to_string() } else if minuscula { baja } else if empieza(i) || nombre { inicial(&baja) } else { baja });
        } else if empieza(i) || queda[i] || nombre || suelta || con_forma_propia(w) || (ingles && w.starts_with("I’") || w == "I") {
            sale.push_str(w);
        } else {
            sale.push_str(&w.to_lowercase());
        }
    }
    sale.push_str(&titulo[hasta..]);
    (sale != titulo).then_some(sale)
}

/// ¿Está en el texto en mitad de una frase? Al principio de la página el título aparece igual y no dice nada.
fn en_frase(texto: &str, trozo: &str) -> bool {
    texto.match_indices(trozo).any(|(i, _)| {
        let antes = texto[..i].trim_end();
        antes.len() < i && antes.split(' ').next_back().is_some_and(|w| w.starts_with(char::is_lowercase) && w.ends_with(char::is_alphanumeric))
            && texto[i + trozo.len()..].trim_start().chars().next().is_none_or(|c| !c.is_uppercase())
    })
}

fn inicial(w: &str) -> String {
    let mut c = w.chars();
    c.next().map(|x| x.to_uppercase().chain(c).collect()).unwrap_or_default()
}

/// «1332640–1332640» es una sola página.
pub fn paginas(p: &str) -> String {
    let p = p.trim();
    let v: Vec<&str> = p.split(['-', '–', '—']).map(str::trim).filter(|x| !x.is_empty()).collect();
    if v.len() == 2 && v[0] == v[1] { v[0].to_string() } else { p.to_string() }
}

#[cfg(test)]
mod pruebas {
    use super::*;

    #[test]
    fn el_titulo_como_una_frase() {
        for (t, texto, sale) in [
            ("Does Meaning in Life Buffer the Link Between Anxiety and Depression? Evidence From Young Adults", "", "Does meaning in life buffer the link between anxiety and depression? Evidence from young adults"),
            ("Meaning in Life and Self-Control Buffer Stress in Times of COVID-19: Moderating and Mediating Effects", "", "Meaning in life and self-control buffer stress in times of COVID-19: Moderating and mediating effects"),
            ("Public Sector Workers’ Mental Health in Argentina: Comparative Psychometrics of the Perceived Stress Scale", "We used the Perceived Stress Scale with public workers.", "Public sector workers’ mental health in Argentina: Comparative psychometrics of the Perceived Stress Scale"),
            ("Psychometric Properties of a European Spanish Version of the Perceived Stress Scale (PSS)", "", "Psychometric properties of a European Spanish version of the Perceived Stress Scale (PSS)"),
            ("How to Use a Monte Carlo Study to Decide on Sample Size", "with Monte Carlo methods", "How to use a Monte Carlo study to decide on sample size"),
            ("COMORBIDITY OF ANXIETY AND UNIPOLAR MOOD DISORDERS", "", "Comorbidity of anxiety and unipolar mood disorders"),
            ("P53 MUTATIONS AND PH IN CANCER CELLS", "Loss of p53 changes the pH of the cell", "p53 mutations and ph in cancer cells"),
            ("p53 Mutations and the Cell Cycle in Human Cancer", "", "p53 mutations and the cell cycle in human cancer"),
            ("Espiritualidad, Religiosidad y Personalidad como Predictores del Florecimiento", "", "Espiritualidad, religiosidad y personalidad como predictores del florecimiento"),
            ("Maximum Likelihood Estimation of Latent Interaction Effects with the LMS Method", "", "Maximum likelihood estimation of latent interaction effects with the LMS method"),
            ("A Global Measure of Perceived Stress", "we present the Perceived Stress Scale, a measure of the degree", "A global measure of perceived stress"),
            ("Life Purpose Lowers Risk in a United States Population-Based Cohort", "", "Life purpose lowers risk in a United States population-based cohort"),
            ("Publication Manual of the American Psychological Association (7th ed.)", "", "Publication manual of the American Psychological Association (7th ed.)"),
            ("Testing the Association Between Purpose and Sleep Quality", "", "Testing the association between purpose and sleep quality"),
            ("Applying Schwartz Values to Health Behaviour Research", "we follow Schwartz here, and by Schwartz too; the values matter and other values", "Applying Schwartz values to health behaviour research"),
        ] {
            assert_eq!(como_frase(t, texto).as_deref(), Some(sale));
        }
        for t in ["Meaning in life among older adults in Spain", "Purpose in life", "Lebenssinn und Gesundheit im Hohen Alter der Frauen", "The association between purpose and the Big Five"] {
            assert_eq!(como_frase(t, ""), None, "{t}");
        }
    }

    #[test]
    fn una_pagina_no_es_un_intervalo() {
        assert_eq!([paginas("1332640–1332640"), paginas("74-81"), paginas("e12--e12"), paginas(" 5 ")], ["1332640", "74-81", "e12", "5"]);
    }
}
