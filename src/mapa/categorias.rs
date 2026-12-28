//! Categorías para cruzar estudios: palabras que indican cada diseño, población o país, en español e inglés. Una
//! palabra vale al comienzo de una palabra del texto («adolescen» reconoce «adolescentes» y «adolescence»); con «=»
//! delante, solo entera («=meta»). La persona puede cambiar cualquiera de ellas.
use crate::texto::normalizar;
use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Default)]
pub struct Categoria {
    pub nombre: String,
    pub palabras: Vec<String>,
}

type Lista = &'static [(&'static str, &'static str)];

pub const DISENO: Lista = &[
    ("Transversal", "transversal, cross-sectional, cross sectional, correlacional, correlational, descriptivo"),
    ("Longitudinal", "longitudinal, prospectiv, cohort, cohorte, follow-up study, panel study, estudio de seguimiento"),
    ("Ensayo aleatorizado", "aleatorizad, randomized, randomised, ensayo clinico, ensayo controlado, =rct"),
    ("Cuasiexperimental", "cuasiexperiment, cuasi-experiment, quasi-experiment, quasiexperiment, pre-post, pretest"),
    ("Cualitativo", "cualitativ, qualitative, fenomenolog, phenomenolog, grounded theory, teoria fundamentada, entrevistas en profundidad, thematic analysis"),
    ("Mixto", "metodos mixtos, metodo mixto, diseno mixto, mixed method, mixed-method"),
    ("Revisión sistemática", "revision sistematica, systematic review, scoping review, revision de alcance"),
    ("Metaanálisis", "metaanalisis, meta-analisis, meta-analysis, metaanalysis, meta-analytic"),
    ("Validación de una escala", "instrumental, validacion, validation, psychometric, psicometric, factor analysis, analisis factorial, factor structure, estructura factorial"),
    ("Teórico", "teorico, ensayo teorico, theoretical, conceptual analysis, conceptual paper, narrative review, revision narrativa"),
];

pub const POBLACION: Lista = &[
    ("Niñez", "ninos, ninas, ninez, infancia, children, childhood, preescolar"),
    ("Adolescentes", "adolescen, teenager, escolares de secundaria, high school student"),
    ("Universitarios", "universitari, undergraduate, university student, college student, estudiantes de grado"),
    ("Adultos jóvenes", "adultos jovenes, jovenes adultos, young adult, emerging adult, adultez emergente"),
    ("Mediana edad", "mediana edad, middle-aged, middle aged, midlife, middle age, adultez media"),
    ("Personas mayores", "adultos mayores, personas mayores, adulto mayor, tercera edad, vejez, ancian, elderly, older adult, older people, older person, late life, later life, old age, gerontolog, aging, ageing, envejec, geriatric"),
    ("Jubilados", "jubila, pensionad, pensionist, retiree, retirement, retired"),
    ("Pacientes con cáncer", "cancer, oncolog"),
    ("Pacientes con otra enfermedad", "pacientes, patients, enfermedad cronica, chronic illness, chronic disease, hipertens, diabet"),
    ("Salud mental", "depresi, depression, depressed, ansiedad, anxiety, suicid, esquizofren, schizophren, trastorno, disorder"),
    ("Profesionales de la salud", "enfermeras, enfermeros, enfermeria, nurses, nursing, medicos, physicians, healthcare worker, health care worker, frontline worker, profesionales de la salud"),
    ("Trabajadores", "trabajador, empleados, employees, workers, burnout, laboral"),
    ("Mujeres", "mujeres, =women"),
    ("Cuidadores", "cuidadores, caregiver"),
];

pub const PAIS: Lista = &[
    ("Argentina", "argentin"), ("Uruguay", "uruguay"), ("Chile", "=chile, chilen"), ("Brasil", "brasil, brazil"), ("Perú", "=peru, peruan, peruvian"), ("Colombia", "colombia"), ("Ecuador", "ecuador, ecuatorian"),
    ("México", "=mexico, mexican"), ("Bolivia", "bolivia"), ("Paraguay", "paraguay"), ("Venezuela", "venezuel, venezolan"), ("Costa Rica", "costa rica, costarricens"), ("Guatemala", "guatemal"), ("El Salvador", "el salvador, salvadoren"),
    ("Honduras", "hondur"), ("Nicaragua", "nicaragu"), ("Panamá", "=panama, panamen"), ("Cuba", "=cuba, cuban"), ("Puerto Rico", "puerto ric, puertorriquen"), ("República Dominicana", "republica dominicana, dominican republic"),
    ("España", "espana, espanol, spain, =spanish sample, spaniard"), ("Portugal", "portugal, =portuguese sample"), ("Estados Unidos", "estados unidos, estadounidens, =ee. uu, united states, =u.s, =usa, =us, midus, estudio hrs eeuu"), ("Canadá", "=canada, canadian, canadiens"),
    ("Reino Unido", "reino unido, united kingdom, =uk, england, inglaterra, britan, scotland, escocia, =wales"), ("Irlanda", "=ireland, =irlanda, irish"), ("Francia", "=france, francia, =french sample"), ("Alemania", "germany, aleman, =german sample"),
    ("Italia", "=italy, italia"), ("Países Bajos", "netherlands, paises bajos, =dutch, holand"), ("Bélgica", "belgium, belgica, belgian, flemish"), ("Suiza", "switzerland, suiza, =swiss"), ("Austria", "austria"), ("Suecia", "sweden, suecia, swedish"),
    ("Noruega", "norway, noruega, norwegian"), ("Dinamarca", "denmark, dinamarca, danish, danes"), ("Finlandia", "finland, finlandia, finnish"), ("Polonia", "poland, polonia, =polish"), ("Rumanía", "romania, rumania"), ("Hungría", "hungary, hungria, hungarian"),
    ("Grecia", "greece, grecia, =greek sample"), ("Rusia", "russia, =rusia"), ("Ucrania", "ukrain, ucrania"), ("Turquía", "turkey, turquia, turkish, =turkiye, =turcos"), ("Israel", "israel"), ("Irán", "=iran, iranian, irani"), ("Líbano", "lebanon, =libano, lebanese"),
    ("Arabia Saudí", "saudi"), ("Egipto", "egypt, egipto"), ("Sudáfrica", "south africa, sudafric"), ("Nigeria", "nigeria"), ("India", "=india, =indian"), ("Pakistán", "pakistan"), ("Bangladés", "banglades"), ("China", "=china, chinese, =chinos, =chinas"),
    ("Hong Kong", "hong kong"), ("Taiwán", "taiwan"), ("Japón", "japan, japon"), ("Corea del Sur", "korea, corea"), ("Filipinas", "philippin, filipin"), ("Indonesia", "indonesi"), ("Malasia", "malaysia, malasia"), ("Singapur", "singapo, singapur"),
    ("Vietnam", "vietnam"), ("Tailandia", "thailand, tailandia, =thai"), ("Australia", "australia"), ("Nueva Zelanda", "new zealand, nueva zelanda"), ("Internacional", "varios paises, countries, cross-national, 22 paises, multinational"),
];

pub fn de_lista(l: Lista) -> Vec<Categoria> {
    l.iter().map(|(n, p)| Categoria { nombre: n.to_string(), palabras: p.split(", ").map(String::from).collect() }).collect()
}

/// Deja el texto listo para `Patron::esta_en`: sin acentos, en minúsculas y con espacios por los demás signos.
pub fn plano(t: &str) -> String {
    let mut s = String::with_capacity(t.len() + 2);
    s.push(' ');
    for c in normalizar(t).chars() {
        if c.is_alphanumeric() {
            s.push(c);
        } else if !s.ends_with(' ') {
            s.push(' ');
        }
    }
    s.push(' ');
    // el «Health and Retirement Study» es una encuesta de Estados Unidos, no un estudio sobre jubilados
    s.replace(" health and retirement study ", " estudio hrs eeuu ")
}

/// Las palabras de una categoría, preparadas para buscarlas muchas veces.
pub struct Patron(Vec<String>);

impl Patron {
    pub fn de(c: &Categoria) -> Patron {
        Patron(
            c.palabras
                .iter()
                .map(|p| (p.trim().strip_prefix('='), p))
                .map(|(entera, p)| {
                    let x = plano(entera.unwrap_or(p));
                    if entera.is_some() { x } else { x.trim_end().to_string() }
                })
                .filter(|p| p.trim().chars().count() >= 2)
                .collect(),
        )
    }

    pub fn esta_en(&self, plano: &str) -> bool {
        self.0.iter().any(|p| plano.contains(p.as_str()))
    }
}

/// «Nombre: palabra, palabra», una categoría por línea. Sin dos puntos, el nombre es también la palabra.
pub fn leer(t: &str) -> Vec<Categoria> {
    t.lines()
        .filter_map(|l| {
            let (nombre, p) = l.split_once(':').unwrap_or((l, l));
            let nombre: String = nombre.trim().chars().take(60).collect();
            let palabras: Vec<String> = p.split([',', ';']).map(|x| x.trim().to_lowercase()).filter(|x| x.trim_start_matches('=').chars().count() >= 2).take(40).collect();
            (!nombre.is_empty() && !palabras.is_empty()).then_some(Categoria { nombre, palabras })
        })
        .take(80)
        .collect()
}

pub fn escribir(v: &[Categoria]) -> String {
    v.iter().map(|c| format!("{}: {}", c.nombre, c.palabras.join(", "))).collect::<Vec<_>>().join("\n")
}

/// Para una columna cualquiera: los valores que se repiten, separados por comas o puntos y comas.
pub fn de_valores(valores: &[String]) -> Vec<Categoria> {
    let mut veces: std::collections::HashMap<String, (usize, String)> = Default::default();
    for v in valores {
        let mut vistos = std::collections::HashSet::new();
        for x in v.split([',', ';', '/', '(', ')', '\n']).map(|x| x.trim().trim_end_matches('.')) {
            let p = plano(x).trim().to_string();
            if (3..=45).contains(&p.chars().count()) && !p.chars().all(|c| c.is_ascii_digit() || c == ' ') && vistos.insert(p.clone()) {
                veces.entry(p).or_insert((0, x.to_string())).0 += 1;
            }
        }
    }
    let mut v: Vec<(String, (usize, String))> = veces.into_iter().filter(|(_, (n, _))| *n >= 2).collect();
    v.sort_by(|a, b| b.1 .0.cmp(&a.1 .0).then(a.0.cmp(&b.0)));
    v.into_iter().take(16).map(|(p, (_, nombre))| Categoria { nombre, palabras: vec![format!("={p}")] }).collect()
}

#[cfg(test)]
mod pruebas {
    use super::*;

    #[test]
    fn reconoce_por_comienzo_y_enteras() {
        let c = |n: &str, l: Lista| Patron::de(&de_lista(l).into_iter().find(|c| c.nombre == n).unwrap());
        let t = |s: &str| plano(s);
        assert!(c("Adolescentes", POBLACION).esta_en(&t("312 adolescentes de Lima")));
        assert!(c("Transversal", DISENO).esta_en(&t("A cross-sectional survey")));
        assert!(!c("Estados Unidos", PAIS).esta_en(&t("The use of status")), "«us» solo vale entera");
        assert!(c("Estados Unidos", PAIS).esta_en(&t("adults in the US.")));
        assert!(!c("Perú", PAIS).esta_en(&t("perusal of data")) && c("Perú", PAIS).esta_en(&t("Lima, Perú")));
        assert!(!c("Jubilados", POBLACION).esta_en(&t("Data came from the Health and Retirement Study.")) && c("Estados Unidos", PAIS).esta_en(&t("the Health and Retirement Study (HRS)")));
        assert!(!c("Chile", PAIS).esta_en(&t("children")));
        let v = leer("Mayores: older, =vejez\n\nPIL-Test\n: nada");
        assert_eq!(v.len(), 2);
        assert_eq!(leer(&escribir(&v)), v);
        let r = de_valores(&["PIL; MLQ".into(), "MLQ, SWLS".into(), "MLQ".into(), "PIL".into()]);
        assert_eq!(r.iter().map(|c| c.nombre.as_str()).collect::<Vec<_>>(), ["MLQ", "PIL"]);
    }
}
