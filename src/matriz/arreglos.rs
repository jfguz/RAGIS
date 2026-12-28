//! Lo que una celda dice mal aunque su cita sea buena: el símbolo de otra cifra, el intervalo de otra columna de la tabla, unas siglas
//! desarrolladas de memoria o un trozo sin traducir. Lo que se puede corregir con el texto se corrige; lo demás queda por revisar.
use super::{Celda, Columna};
use crate::biblioteca::Pasaje;
use crate::ia::Ia;
use crate::{preguntar, texto};
use regex::Regex;
use std::collections::BTreeSet;
use std::sync::OnceLock;

fn re(donde: &'static OnceLock<Regex>, patron: &str) -> &'static Regex {
    donde.get_or_init(|| Regex::new(patron).expect("patrón"))
}

const NUMERO: &str = r"[-−–]?\s?\d*[.,]?\d+";

fn numero(t: &str) -> Option<f64> {
    t.replace(['−', '–'], "-").replace(' ', "").replace(',', ".").parse().ok()
}

/// «R²», «R2» y «r²» son lo mismo; «r» y «R²», no.
fn llano(s: &str) -> String {
    s.trim().replace('²', "2").replace(['ₚ', '_', ' '], "").replace("η2p", "ηp2").replace("beta", "β").replace("Beta", "β")
}

/// «η² = 0,366» cuando el artículo escribe «R² = 0.366»: vale el del artículo, si solo le da uno.
pub(super) fn con_su_simbolo(valor: &str, pasaje: &str) -> String {
    static RE: OnceLock<Regex> = OnceLock::new();
    let re = re(&RE, &format!(r"(η\s?[²2]?\s?[pₚ]?\s?[²2]?|[ηωε][²2]|[Rrfd][²2]?|β|[Bb]eta|[Bb]|OR|HR|RR|g|ρ|V)\s?=\s?({NUMERO})"));
    let suyos: Vec<(String, f64)> = re.captures_iter(pasaje).filter_map(|c| Some((c[1].trim().to_string(), numero(&c[2])?))).collect();
    re.replace_all(valor, |c: &regex::Captures| {
        let entero = c[0].to_string();
        let Some(n) = numero(&c[2]) else { return entero };
        let son: BTreeSet<String> = suyos.iter().filter(|x| (x.1 - n).abs() < 1e-9).map(|x| llano(&x.0)).collect();
        if son.len() != 1 || son.contains(&llano(&c[1])) {
            return entero;
        }
        let bueno = &suyos.iter().find(|x| (x.1 - n).abs() < 1e-9).expect("hay uno").0;
        entero.replacen(&c[1], &format!("{bueno}{}", if c[1].ends_with(' ') { " " } else { "" }), 1)
    })
    .into_owned()
}

/// La estimación y su intervalo: «β = 0.161 [2.070–6.286]» no puede ser. (símbolo, valor, límite inferior, límite superior)
fn con_intervalo(valor: &str) -> Option<(String, f64, f64, f64)> {
    static RE: OnceLock<Regex> = OnceLock::new();
    let re = re(&RE, &format!(r"([\p{{L}}²]+)\s?=\s?({NUMERO})[^\[\(\d]*[\[\(][^\d\-−–]*(?:95\s?%\s?[:=,]?\s*)?(?:CI|IC)?[^\d\-−–]*(?:95\s?%?\s?[:=,]?\s*)?({NUMERO})\s*(?:,|;|–|-|to|a|y)\s*({NUMERO})\s*[\]\)]"));
    let c = re.captures(valor)?;
    let (v, a, b) = (numero(&c[2])?, numero(&c[3])?, numero(&c[4])?);
    (a <= b).then(|| (c[1].to_string(), v, a, b))
}

/// Si el intervalo es de otra columna de la misma fila de la tabla, la estimación que le toca: su nombre y su valor, como están escritos.
fn el_de_su_intervalo(pasaje: &str, a: f64, b: f64) -> Option<(String, String)> {
    let celdas = |l: &str| l.trim().trim_matches('|').split('|').map(|x| x.trim().to_string()).collect::<Vec<_>>();
    let lineas: Vec<&str> = pasaje.lines().filter(|l| l.trim_start().starts_with('|')).collect();
    let cabeza = celdas(lineas.first()?);
    let tiene = |t: &str, n: f64| {
        static RE: OnceLock<Regex> = OnceLock::new();
        re(&RE, r"[-−]?\d*[.,]?\d+").find_iter(t).filter_map(|m| numero(m.as_str())).any(|x| (x - n).abs() < 1e-9)
    };
    let fila = lineas.iter().skip(1).find(|l| tiene(l, a) && tiene(l, b))?;
    let posibles: Vec<(String, String)> = celdas(fila)
        .into_iter()
        .zip(cabeza)
        .filter(|(x, h)| {
            let h = h.trim().to_lowercase();
            let es = ["b", "β", "beta", "or", "aor", "hr", "ahr", "rr", "d", "g", "r", "estimate", "estimación", "coef", "coefficient", "coeficiente", "effect", "efecto"].contains(&h.trim_end_matches('.'));
            es && numero(x).is_some_and(|n| a <= n && n <= b)
        })
        .map(|(x, h)| (h, x))
        .collect();
    match posibles.as_slice() {
        [uno] => Some(uno.clone()),
        _ => None,
    }
}

/// El valor con la estimación que le toca al intervalo, y si se puede dar por bueno.
pub(super) fn dentro_de_su_intervalo(valor: &str, pasaje: &str) -> (String, bool) {
    let Some((simbolo, v, a, b)) = con_intervalo(valor) else { return (valor.into(), true) };
    if a <= v && v <= b {
        return (valor.into(), true);
    }
    match el_de_su_intervalo(pasaje, a, b) {
        Some((h, n)) => {
            static RE: OnceLock<Regex> = OnceLock::new();
            let re = re(&RE, &format!(r"[\p{{L}}²]+\s?=\s?{NUMERO}"));
            let desde = valor.find(&simbolo).unwrap_or(0);
            (format!("{}{}", &valor[..desde], re.replacen(&valor[desde..], 1, format!("{h} = {n}").as_str())), true)
        }
        None => (valor.into(), false),
    }
}

/// Las palabras con las que el artículo presenta unas siglas: «Purpose-in-life (PiL)».
fn presentadas(siglas: &str, articulo: &str) -> Option<String> {
    let letras: Vec<char> = siglas.chars().filter(|c| c.is_alphabetic()).flat_map(char::to_lowercase).collect();
    let marca = format!("({siglas})");
    for (i, _) in articulo.match_indices(&marca) {
        let antes: Vec<&str> = articulo[..i].split(|c: char| c.is_whitespace() || matches!(c, '-' | '–' | '‐' | '‑')).filter(|w| !w.is_empty()).collect();
        // hacia atrás, hasta la palabra que empieza por la primera letra, con tantas palabras como letras más las de enlace
        for n in letras.len()..=letras.len() + 3 {
            let Some(desde) = antes.len().checked_sub(n) else { break };
            let v = &antes[desde..];
            let iniciales: Vec<char> = v.iter().filter_map(|w| w.chars().next()).flat_map(char::to_lowercase).collect();
            let mut k = letras.iter();
            let mut falta = k.next();
            for c in &iniciales {
                if falta == Some(c) {
                    falta = k.next();
                }
            }
            if falta.is_none() && iniciales.first() == letras.first() {
                return Some(v.join(" ").to_lowercase());
            }
        }
    }
    None
}

/// «PiL (Positive Illusion)»: lo que significan unas siglas lo dice el artículo, no el modelo.
pub(super) fn siglas_del_articulo(valor: &str, articulo: &str) -> String {
    static RE: OnceLock<Regex> = OnceLock::new();
    let re = re(&RE, r"\b(\p{L}{2,8}) \((\p{L}[\p{L} \-]{5,70})\)");
    let llano = texto::normalizar(articulo);
    re.replace_all(valor, |c: &regex::Captures| {
        let (sigla, dice) = (&c[1], &c[2]);
        if sigla.chars().filter(|x| x.is_uppercase()).count() < 2 || llano.contains(&texto::normalizar(dice)) {
            return c[0].to_string();
        }
        match presentadas(sigla, articulo) {
            Some(x) => format!("{sigla} ({x})"),
            None => c[0].to_string(),
        }
    })
    .into_owned()
}

/// «Estados Unidos (Michigan)» con una cita que no nombra Michigan: el paréntesis sale de otro sitio.
fn sin_lugar_de_mas(valor: &str, cita: &str) -> String {
    static RE: OnceLock<Regex> = OnceLock::new();
    let cita = texto::normalizar(cita);
    re(&RE, r"\s*\(([^()]+)\)").replace_all(valor, |c: &regex::Captures| if texto::normalizar(&c[1]).split(|x: char| !x.is_alphanumeric()).filter(|w| w.chars().count() > 3).all(|w| cita.contains(w)) { c[0].to_string() } else { String::new() }).into_owned()
}

/// Copiado del artículo en vez de dicho en español: todas sus palabras están en la cita, y la cita no está en español.
/// `donde`: la cita o, mejor, el pasaje entero, que con pocas palabras no se sabe en qué idioma está.
pub(super) fn sin_traducir(valor: &str, donde: &str) -> bool {
    let palabras = |t: &str| texto::normalizar(t).split(|c: char| !c.is_alphabetic()).filter(|w| w.chars().count() > 2).map(String::from).collect::<Vec<_>>();
    let (v, c) = (palabras(valor), palabras(donde));
    let nombre_propio = valor.split_whitespace().count() == 1;
    !v.is_empty() && !nombre_propio && v.iter().filter(|w| c.contains(w)).count() * 10 >= v.len() * 9 && preguntar::idioma(donde) != "es"
}

/// «b = 2.44 [0.39 a 4.48], p < 0.001» cuando detrás de ese 2.44 el artículo pone «p = 0.020»: la p es la de su estimación.
fn con_su_p(valor: &str, pasaje: &str) -> String {
    static P: OnceLock<Regex> = OnceLock::new();
    let re = P.get_or_init(|| Regex::new(r"(?i)\bp\s*([=<>≤≥])\s*(0?[.,]\d+)").expect("patrón"));
    let dichas: Vec<_> = re.captures_iter(valor).collect();
    let [una] = &dichas[..] else { return valor.to_string() };
    let numero = |t: &str| t.replace(',', ".").trim_start_matches('0').to_string();
    static N: OnceLock<Regex> = OnceLock::new();
    let n = N.get_or_init(|| Regex::new(r"\d*[.,]\d+").expect("patrón"));
    let Some(estima) = n.find(&valor[..una.get(0).map_or(0, |m| m.start())]).map(|m| m.as_str().to_string()) else { return valor.to_string() };
    // la primera p detrás de cada vez que sale la estimación, sin pasar a la siguiente frase ni a otra estimación
    let suyas: Vec<(String, String)> = pasaje
        .match_indices(estima.as_str())
        .filter(|(i, _)| !pasaje[..*i].ends_with(|c: char| c.is_ascii_digit() || c == '.') && !pasaje[i + estima.len()..].starts_with(|c: char| c.is_ascii_digit()))
        .filter_map(|(i, _)| {
            let detras: String = pasaje[i + estima.len()..].chars().take(70).collect();
            re.captures(&detras).map(|c| (c[1].to_string(), c[2].to_string()))
        })
        .collect();
    match suyas.first() {
        Some((signo, p)) if !suyas.iter().any(|(s, q)| s == &una[1] && numero(q) == numero(&una[2])) => valor.replace(&una[0], &format!("p {signo} {p}")),
        _ => valor.to_string(),
    }
}

/// Los países que más salen en inglés; el modelo a veces los devuelve igual aunque se le pida traducirlos.
const PAISES: &[(&str, &str)] = &[
    ("United States of America", "Estados Unidos"), ("United States", "Estados Unidos"), ("USA", "Estados Unidos"), ("US", "Estados Unidos"), ("U.S", "Estados Unidos"), ("U.S.A", "Estados Unidos"), ("North America", "Norteamérica"), ("Latin America", "América Latina"),
    ("United Kingdom", "Reino Unido"), ("UK", "Reino Unido"), ("England", "Inglaterra"), ("Scotland", "Escocia"), ("Ireland", "Irlanda"), ("Canada", "Canadá"), ("Mexico", "México"), ("Brazil", "Brasil"), ("Peru", "Perú"),
    ("Spain", "España"), ("Germany", "Alemania"), ("France", "Francia"), ("Italy", "Italia"), ("Netherlands", "Países Bajos"), ("The Netherlands", "Países Bajos"), ("Belgium", "Bélgica"), ("Switzerland", "Suiza"),
    ("Sweden", "Suecia"), ("Norway", "Noruega"), ("Denmark", "Dinamarca"), ("Finland", "Finlandia"), ("Poland", "Polonia"), ("Greece", "Grecia"), ("Turkey", "Turquía"), ("Türkiye", "Turquía"), ("Ukraine", "Ucrania"),
    ("Russia", "Rusia"), ("Romania", "Rumanía"), ("Hungary", "Hungría"), ("Czech Republic", "República Checa"), ("Japan", "Japón"), ("South Korea", "Corea del Sur"), ("Korea", "Corea"), ("Taiwan", "Taiwán"),
    ("Iran", "Irán"), ("Egypt", "Egipto"), ("Lebanon", "Líbano"), ("Saudi Arabia", "Arabia Saudí"), ("South Africa", "Sudáfrica"), ("New Zealand", "Nueva Zelanda"), ("Philippines", "Filipinas"), ("Malaysia", "Malasia"),
    ("Singapore", "Singapur"), ("Thailand", "Tailandia"), ("Pakistan", "Pakistán"), ("Bangladesh", "Bangladés"), ("Kenya", "Kenia"), ("Ethiopia", "Etiopía"),
];

fn paises(valor: &str) -> String {
    static SEPARA: OnceLock<Regex> = OnceLock::new();
    let re = SEPARA.get_or_init(|| Regex::new(r"(\s*[;,/]\s*(?:and\s+|y\s+)?|\s+and\s+|\s+y\s+)").expect("patrón"));
    let uno = |t: &str| PAISES.iter().find(|(en, _)| en.eq_ignore_ascii_case(t.trim().trim_end_matches('.'))).map_or(t.to_string(), |x| x.1.to_string());
    let (mut sal, mut i) = (String::new(), 0);
    for m in re.find_iter(valor) {
        sal.push_str(&uno(&valor[i..m.start()]));
        sal.push_str(&m.as_str().replace("and", "y"));
        i = m.end();
    }
    sal + &uno(&valor[i..])
}

/// ¿Dice el artículo que siguió a la gente en el tiempo, o que la midió una sola vez? «Longitudinal» salía de que los datos venían de una
/// cohorte conocida.
fn diseno_dicho(valor: &str, pasaje: &str) -> bool {
    static RE: OnceLock<[Regex; 2]> = OnceLock::new();
    let [largo, corte] = RE.get_or_init(|| {
        [r"\b(longitudinal\w*|waves?|olas|follow(ed)?[ -]?ups?|seguimiento|prospective (cohort|design|study|survey)|prospectiv[oa]s?|years? later|anos despues|panel|repeated|repetidas|baseline|linea (de )?base|micro longitudinal|diar(y|ies))\b",
         r"\b(cross[ -]?sectional\w*|transversal\w*|transeccional|surveys?|encuestas?|correlacional\w*|correlational|one time point|un solo momento)\b"].map(|t| Regex::new(t).expect("patrón"))
    });
    let (v, p) = (texto::normalizar(valor), texto::normalizar(pasaje));
    (!v.contains("longitudinal") || largo.is_match(&p)) && (!v.contains("transversal") || corte.is_match(&p))
}

/// «Interestingly, …» no presenta el resultado principal.
fn de_paso(cita: &str) -> bool {
    static RE: OnceLock<Regex> = OnceLock::new();
    RE.get_or_init(|| Regex::new(r"^(interestingly|moreover|furthermore|additionally|in addition|notably|unexpectedly|surprisingly|of note|curiosamente|ademas|asimismo|por otra parte|llama la atencion|cabe destacar)\b").expect("patrón")).is_match(texto::normalizar(cita).trim())
}

/// Todos los arreglos, según la columna.
pub(super) async fn arreglada(ia: &Ia, c: &Columna, mut x: Celda, pasajes: &[Pasaje]) -> Result<Celda, String> {
    if x.cita.is_empty() {
        return Ok(x);
    }
    let pasaje = pasajes.iter().find(|p| super::extraer::literal(&x.cita, &p.texto)).map(|p| p.texto.clone()).unwrap_or_else(|| x.cita.clone());
    if c.id == "efecto" {
        let (valor, bien) = dentro_de_su_intervalo(&con_su_p(&con_su_simbolo(&x.valor, &pasaje), &pasaje), &pasaje);
        x.valor = valor;
        if !bien {
            x.estado = "revisar".into();
        }
    }
    if c.id == "diseno" && !diseno_dicho(&x.valor, &pasaje) || c.id == "resultado" && de_paso(&x.cita) {
        x.estado = "revisar".into();
    }
    x.valor = siglas_del_articulo(&x.valor, &pasajes.iter().map(|p| p.texto.as_str()).collect::<Vec<_>>().join("\n"));
    if c.id == "pais" {
        x.valor = paises(&sin_lugar_de_mas(&x.valor, &x.cita));
    }
    if ["diseno", "poblacion", "pais", "variables", "analisis", "resultado", "limitaciones"].contains(&c.id.as_str()) && sin_traducir(&x.valor, &pasaje) {
        if let Some(t) = ia.json_corto("Pones en español un dato de una tabla. Conserva tal cual las cifras y las siglas de escalas; escribe enteras en español las abreviaturas corrientes (M: media, F: mujeres, W: blancos). No añadas ni quites nada. Responde JSON: {\"espanol\":\"…\"}", &format!("DATO: {}\nDE DÓNDE SALE: {}", x.valor, x.cita), 120).await.ok().and_then(|r| r["espanol"].as_str().map(|t| t.trim().to_string())) {
            let mismas = |a: &str, b: &str| crate::juez::cifras_ausentes(a, &[b]).is_empty();
            if !t.is_empty() && mismas(&t, &x.valor) && mismas(&x.valor, &t) {
                x.valor = t;
            }
        }
    }
    Ok(x)
}

#[cfg(test)]
mod pruebas {
    use super::*;

    #[test]
    fn paises_diseno_y_resultado() {
        assert_eq!((paises("North America"), paises("United States and Spain"), paises("China, Japan"), paises("Ecuador")), ("Norteamérica".into(), "Estados Unidos y España".into(), "China, Japón".into(), "Ecuador".into()));
        assert!(!diseno_dicho("longitudinal", "Individuals with higher PiL had better health in prospective studies. Participants were recruited by the Health and Retirement Study."));
        assert!(diseno_dicho("longitudinal", "We used six waves of data") && diseno_dicho("transversal", "A cross-sectional survey was conducted") && diseno_dicho("ensayo aleatorizado", "x"));
        assert!(diseno_dicho("transversal y micro-longitudinal", "Using cross-sectional surveys and daily diary data") && !diseno_dicho("transversal", "Participants answered the PIL."));
        assert!(de_paso("Interestingly, when we examined both groups together, being Black was associated with higher PiL.") && !de_paso("We found robust evidence."));
    }

    #[test]
    fn la_p_es_la_de_su_estimacion() {
        let t = "healthcare employment (b = 2.44; 95% CI, 0.39 to 4.48; p = 0.020), dedicated education (b = 2.96; 95% CI, 1.20 to 4.72; p = 0.001), and fear (b = -0.90; p < 0.001).";
        assert_eq!(con_su_p("b = 2.44 [0.39 a 4.48], p < 0.001", t), "b = 2.44 [0.39 a 4.48], p = 0.020");
        for bien in ["b = 2.96 [1.20 a 4.72], p = .001", "b = 2.44 [0.39 a 4.48], p = 0,020", "r = 0.431, p < 0.05; r = 0.263, p = 0.005", "HR = 0.72, p < 0.001", "b = 2.44"] {
            assert_eq!(con_su_p(bien, t), bien);
        }
    }

    #[test]
    fn cada_cifra_con_su_simbolo() {
        let p = "The model explained 16.0% of the variance in self-control (R² = 0.160) and 36.6% in academic engagement (R² = 0.366), β = 0.40, d = .40.";
        assert_eq!(con_su_simbolo("η² = 0.366", p), "R² = 0.366");
        assert_eq!(con_su_simbolo("R2 = 0,366", p), "R2 = 0,366");
        assert_eq!(con_su_simbolo("β = 0.40", p), "β = 0.40", "dos símbolos con la misma cifra: no se toca");
        assert_eq!(con_su_simbolo("OR = 1.20", p), "OR = 1.20");
        assert_eq!(con_su_simbolo("η²p = .910", "with a partial eta squared (ηp² = 0.910)"), "η²p = .910");
    }

    #[test]
    fn el_intervalo_es_de_su_estimacion() {
        let t = "Table 4\n\n| Effect | B | SE_boot | β | 95% Bootstrap CI | p |\n| --- | --- | --- | --- | --- | --- |\n| Moderate vs. high support | 4.178 | 1.070 | 0.161 | [2.070, 6.286] | < 0.001 |";
        assert_eq!(dentro_de_su_intervalo("β = 0.161 [IC95%: 2.070–6.286], p < 0.001", t), ("B = 4.178 [IC95%: 2.070–6.286], p < 0.001".into(), true));
        for bien in ["OR = 0.71, 95% CI [0.58, 0.87]", "HR = 0,83 (IC 95 % 0,75–0,91)", "d = -0.40 [-0.60, -0.20]", "r = .45"] {
            assert_eq!(dentro_de_su_intervalo(bien, ""), (bien.to_string(), true));
        }
        assert!(!dentro_de_su_intervalo("β = 0.161 [2.070, 6.286]", "Sin tabla.").1);
    }

    #[test]
    fn las_siglas_las_explica_el_articulo() {
        let a = "Background: Purpose-in-life (PiL) refers to the tendency to derive meaning. The Self-Control Scale (SCS) was used.";
        assert_eq!(siglas_del_articulo("Resultado: PiL (Positive Illusion).", a), "Resultado: PiL (purpose in life).");
        assert_eq!(siglas_del_articulo("SCS (self-control scale) y GCLM (modelo de paneles)", a), "SCS (self-control scale) y GCLM (modelo de paneles)");
        assert_eq!(sin_lugar_de_mas("Estados Unidos (Michigan)", "The HRS is sponsored by the National Institute on Aging"), "Estados Unidos");
        assert_eq!(sin_lugar_de_mas("China (Guizhou)", "four universities in Guizhou, China"), "China (Guizhou)");
        assert!(sin_traducir("North America", "graduate students at 18 seminaries across North America with the others") && !sin_traducir("Norteamérica", "across North America with the others"));
        assert!(!sin_traducir("136 estudiantes", "una muestra de 136 estudiantes de la carrera de Pedagogía"));
    }
}
