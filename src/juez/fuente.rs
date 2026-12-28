//! Lo que el juez necesita saber además del pasaje: de qué obra es (un trozo suelto no dice quién lo escribió ni, muchas
//! veces, a quién se estudió) y, si es una tabla, en qué fila y columna está cada cifra de la afirmación.
use super::{cifras, cifras_ausentes, partir_largo};
use crate::texto;
use regex::Regex;
use std::sync::OnceLock;

/// Un pasaje y la obra de la que sale («» si no se sabe).
#[derive(Debug, Clone, Copy, Default)]
pub struct Pieza<'a> {
    pub de: &'a str,
    pub texto: &'a str,
}

impl<'a> From<&'a str> for Pieza<'a> {
    fn from(texto: &'a str) -> Self {
        Pieza { de: "", texto }
    }
}

/// Pasajes de los que no se sabe la obra.
pub fn sueltos<'a>(textos: &[&'a str]) -> Vec<Pieza<'a>> {
    textos.iter().map(|t| Pieza::from(*t)).collect()
}

/// Cada pasaje con su obra.
pub fn piezas<'a>(textos: &'a [String], obras: &'a [String]) -> Vec<Pieza<'a>> {
    textos.iter().enumerate().map(|(i, t)| Pieza { de: obras.get(i).map_or("", String::as_str), texto: t }).collect()
}

/// «Purpose in life and mortality» (Zilioli, Slatcher y otros, 2015)
pub fn obra(titulo: &str, autores: &str, anio: Option<i64>) -> String {
    let apellidos: Vec<&str> = autores.split(';').map(|a| a.split(',').next().unwrap_or("").trim()).filter(|a| !a.is_empty()).collect();
    let mut quien = apellidos.iter().take(3).copied().collect::<Vec<_>>().join(", ");
    if apellidos.len() > 3 {
        quien.push_str(" y otros");
    }
    let detras: Vec<String> = [quien, anio.map(|a| a.to_string()).unwrap_or_default()].into_iter().filter(|x| !x.is_empty()).collect();
    let titulo: String = titulo.trim().chars().take(220).collect();
    match (titulo.is_empty(), detras.is_empty()) {
        (true, _) => detras.join(", "),
        (_, true) => format!("«{titulo}»"),
        _ => format!("«{titulo}» ({})", detras.join(", ")),
    }
}

/// La afirmación nombra a unos autores con su año y ninguno es de las obras citadas ni sale en sus pasajes.
pub(super) fn autor_ajeno(afirmacion: &str, piezas: &[Pieza]) -> Option<String> {
    static RE: OnceLock<Regex> = OnceLock::new();
    let re = RE.get_or_init(|| {
        let nombre = r"\p{Lu}[\p{L}'’-]+";
        Regex::new(&format!(r"({nombre}(?:(?:, | y | e | and | & |, y |, and |, & ){nombre})*)(?:,? et al\.?| y otr[oa]s| y colaborador[ea]s| y cols\.?| and (?:others|colleagues))?,? \((?:19|20)\d{{2}}[a-z]?\)")).expect("patrón")
    });
    // sin saber de quién es el pasaje no se puede decir que no sea suyo
    if piezas.iter().any(|p| p.de.is_empty()) {
        return None;
    }
    let todo = texto::normalizar(&piezas.iter().map(|p| format!("{} {} ", p.de, p.texto)).collect::<String>());
    let palabras: std::collections::HashSet<&str> = todo.split(|c: char| !c.is_alphanumeric()).collect();
    re.captures_iter(afirmacion).find_map(|c| {
        let quien = c.get(1)?.as_str();
        let suyos = texto::normalizar(quien);
        let mut nombres = suyos.split(|c: char| !c.is_alphanumeric()).filter(|w| w.chars().count() > 2 && *w != "and");
        (!nombres.any(|n| palabras.contains(n))).then(|| quien.to_string())
    })
}

fn celdas_de(linea: &str) -> Vec<&str> {
    linea.trim().trim_matches('|').split('|').map(str::trim).collect()
}

fn es_raya(linea: &str) -> bool {
    let l = linea.trim();
    l.starts_with('|') && l.contains("---") && l.chars().all(|c| "|-: ".contains(c))
}

/// «El 10 % de las mujeres tiene vacío existencial», de una tabla «Total 21 % | Hombres 10 % | Mujeres 10 % | LGBTQ+ 1 %»: si las columnas
/// suman el total, el 10 % es de todas las personas estudiadas, y entre las mujeres es otro. Da el grupo mal tomado.
pub(super) fn base_equivocada(afirmacion: &str, pasajes: &[Pieza]) -> Option<String> {
    static RE: OnceLock<Regex> = OnceLock::new();
    let re = RE.get_or_init(|| Regex::new(r"(?i)(\d+(?:[.,]\d+)?\s*%)\s+(?:de|of|das|dos|do|da)\s*(?:las?|los?|the|as|os)?\s*(\p{L}{3,})").expect("patrón"));
    let grupo = |t: &str| -> String {
        let n = texto::normalizar(t);
        let hay = |v: &[&str]| n.split(|c: char| !c.is_alphanumeric()).any(|w| v.contains(&w));
        match () {
            _ if hay(&["mujeres", "women", "mulheres", "female", "females", "mujer"]) => "mujeres".into(),
            _ if hay(&["hombres", "men", "homens", "male", "males", "hombre", "varones"]) => "hombres".into(),
            _ => n.trim().chars().take(6).collect(),
        }
    };
    let valor = |t: &str| cifras(t, false).first().and_then(super::Cifra::valor);
    re.captures_iter(afirmacion).find_map(|c| {
        let (dicho, de) = (valor(&c[1])?, grupo(&c[2]));
        for p in pasajes {
            let lineas: Vec<&str> = p.texto.lines().collect();
            let Some(raya) = lineas.iter().position(|l| es_raya(l)).filter(|&i| i > 0) else { continue };
            let columnas = celdas_de(lineas[raya - 1]);
            let Some(total) = columnas.iter().position(|x| texto::normalizar(x).contains("total")) else { continue };
            for fila in lineas[raya + 1..].iter().take_while(|l| l.trim_start().starts_with('|')).map(|l| celdas_de(l)) {
                let suya = (1..fila.len()).any(|k| k != total && columnas.get(k).is_some_and(|x| grupo(x) == de) && valor(fila[k]) == Some(dicho));
                let resto: Vec<f64> = (1..fila.len()).filter(|&k| k != total).filter_map(|k| valor(fila[k])).collect();
                let suma: f64 = resto.iter().sum();
                if suya && resto.len() > 1 && fila.get(total).and_then(|t| valor(t)).is_some_and(|t| (t - suma).abs() <= 1.5) {
                    return Some(c[2].to_string());
                }
            }
        }
        None
    })
}

/// En una tabla el «%» suele estar en la cabecera o en el título, y las celdas llevan solo el número.
pub(super) fn porcentajes_de_tabla(pasaje: &str) -> Vec<super::Cifra> {
    static RE: OnceLock<Regex> = OnceLock::new();
    let filas = || pasaje.lines().filter(|l| l.trim_start().starts_with('|'));
    if filas().next().is_none() || !RE.get_or_init(|| Regex::new(r"(?i)%|porcentaje|percent|varian[zc]|variância").expect("patrón")).is_match(pasaje) {
        return vec![];
    }
    filas().flat_map(|l| cifras(l, false)).map(|c| super::Cifra { porcentaje: true, ..c }).collect()
}

/// «Explicó el 80 % de la varianza» es R² = 0,80.
pub(super) fn varianza_explicada(afirmacion: &str, pasaje: &str) -> Vec<super::Cifra> {
    static HABLA: OnceLock<Regex> = OnceLock::new();
    static R2: OnceLock<Regex> = OnceLock::new();
    if !HABLA.get_or_init(|| Regex::new(r"(?i)varian[zc]|variância|variabili").expect("patrón")).is_match(afirmacion) {
        return vec![];
    }
    R2.get_or_init(|| Regex::new(r"(?i)\bR(?:\s?(?:²|2|\^2)|-squared| squared)\s*(?:adj\w*\s*|ajustad\w\s*)?(?:[=:]|of|was|de|fue)\s*0?[.,](\d{2,3})\b").expect("patrón"))
        .captures_iter(pasaje)
        .filter_map(|c| format!("0.{}", &c[1]).parse::<f64>().ok())
        .map(|x| super::Cifra { escrita: format!("{} %", x * 100.0), valores: vec![(x * 1000.0).round() / 10.0], porcentaje: true })
        .collect()
}

/// Dónde está en las tablas del pasaje cada cifra de la afirmación: «0.86 (0.72, 1.03): fila «Meaning in life», columna
/// «Model 3 HR (95% CI)»». A un modelo pequeño se le va la columna en cuanto hay más de cuatro.
pub(super) fn coordenadas(afirmacion: &str, pasaje: &str) -> Vec<String> {
    let buscadas: Vec<_> = cifras(afirmacion, false).into_iter().filter(|c| c.escrita.chars().filter(char::is_ascii_digit).count() >= 2).collect();
    let lineas: Vec<&str> = pasaje.lines().collect();
    if buscadas.is_empty() || !lineas.iter().any(|l| es_raya(l)) {
        return vec![];
    }
    let mut halladas: Vec<Vec<String>> = vec![vec![]; buscadas.len()];
    let (mut columnas, mut apartado): (Vec<&str>, &str) = (vec![], "");
    for (i, l) in lineas.iter().enumerate() {
        if !l.trim_start().starts_with('|') {
            columnas.clear();
            continue;
        }
        if es_raya(l) {
            columnas = i.checked_sub(1).map(|k| celdas_de(lineas[k])).unwrap_or_default();
            apartado = "";
            continue;
        }
        if columnas.is_empty() {
            continue;
        }
        let fila = celdas_de(l);
        // una fila con solo la primera celda es el título de un apartado
        if fila.len() > 1 && !fila[0].is_empty() && fila[1..].iter().all(|x| x.is_empty()) {
            apartado = fila[0];
            continue;
        }
        for (k, x) in fila.iter().enumerate().skip(1) {
            let suyas = cifras(x, false);
            for (b, v) in buscadas.iter().zip(halladas.iter_mut()) {
                if suyas.iter().any(|c| c.igual(b)) {
                    let columna = columnas.get(k).copied().unwrap_or("");
                    let dentro = if apartado.is_empty() { String::new() } else { format!(", en el apartado «{apartado}»") };
                    v.push(format!("{x}: fila «{}», columna «{columna}»{dentro}", fila[0]));
                }
            }
        }
    }
    // una cifra repetida por toda la tabla no orienta
    let mut sal: Vec<String> = halladas.into_iter().filter(|v| v.len() <= 4).flatten().collect();
    let mut vistas = std::collections::HashSet::new();
    sal.retain(|x| vistas.insert(x.clone()));
    sal.truncate(8);
    sal
}

/// Las frases de los pasajes que dan una cifra de la afirmación y se quedaron fuera de lo que va a leer el juez: con dos obras
/// citadas, la cifra de la segunda no está junto a la de la primera.
pub(super) fn con_sus_cifras(afirmacion: &str, leido: &str, pasajes: &[Pieza<'_>]) -> Vec<String> {
    let mut v: Vec<String> = vec![];
    for c in cifras_ausentes(afirmacion, &[leido]) {
        if v.len() == 3 {
            break;
        }
        let da = |f: &String| cifras_ausentes(&c, &[f]).is_empty();
        if v.iter().any(da) {
            continue;
        }
        v.extend(pasajes.iter().find_map(|p| {
            let fs: Vec<String> = texto::frases(p.texto).into_iter().flat_map(partir_largo).collect();
            let i = fs.iter().position(da)?;
            // «N = 4,632.» sola no dice nada: va con las de los lados
            Some(if fs[i].chars().count() < 80 { fs[i.saturating_sub(1)..(i + 2).min(fs.len())].join(" ") } else { fs[i].clone() })
        }));
    }
    // un modelo pequeño no sabe que R² = 0,80 es el 80 % de la varianza
    let pide = cifras(afirmacion, false);
    v.extend(pasajes.iter().find_map(|p| {
        let f = texto::frases(p.texto).into_iter().find(|f| varianza_explicada(afirmacion, f).iter().any(|x| pide.iter().any(|y| y.porcentaje && y.igual(x))))?;
        let x = varianza_explicada(afirmacion, &f).into_iter().find(|x| pide.iter().any(|y| y.porcentaje && y.igual(x)))?;
        Some(format!("{f} (Un R² de {:.2} quiere decir que el modelo explica el {} de la varianza.)", x.valor()? / 100.0, x.escrita))
    }));
    v
}

#[cfg(test)]
mod pruebas {
    use super::*;

    #[test]
    fn la_obra_en_una_linea() {
        assert_eq!(obra("Purpose", "Zilioli, Samuele; Slatcher, R.; Ong, A.; Gruenewald, T.", Some(2015)), "«Purpose» (Zilioli, Slatcher, Ong y otros, 2015)");
        assert_eq!(obra("Purpose", "", None), "«Purpose»");
        assert_eq!(obra("", "", None), "");
    }

    #[test]
    fn un_autor_que_no_es_del_pasaje() {
        let p = [Pieza { de: "«Purpose» (Halvorsen, Medina y otros, 2017)", texto: "As shown by King (2006), purpose matters." }];
        assert_eq!(autor_ajeno("Halvorsen y otros (2017) hallaron más fuerza.", &p), None);
        assert_eq!(autor_ajeno("Kowalczyk y otros (2020) hallaron más fuerza.", &p).as_deref(), Some("Kowalczyk"));
        assert_eq!(autor_ajeno("Reyes, Kowalczyk y Paredes (2020) hallaron más fuerza.", &p).as_deref(), Some("Reyes, Kowalczyk y Paredes"));
        assert_eq!(autor_ajeno("King (2006) ya lo decía.", &p), None, "lo nombra el pasaje");
        assert_eq!(autor_ajeno("Medina et al. (2017) found it.", &p), None);
        assert_eq!(autor_ajeno("La escala (2017) tiene diez ítems.", &p), None);
        assert_eq!(autor_ajeno("Kowalczyk y otros (2020) hallaron más fuerza.", &sueltos(&["Un pasaje"])), None, "sin obra no se sabe");
    }

    #[test]
    fn el_porcentaje_de_una_tabla_lleva_el_signo_en_la_cabecera() {
        let t = "Tabla 3. Varianza total explicada\n\n| Factor | Total | % de la varianza |\n|---|---|---|\n| 1 | 7,67 | 38,33 |\n| 2 | 1,52 | 7,60 |";
        assert!(cifras_ausentes("El primer factor explica el 38,33 % de la varianza.", &[t]).is_empty());
        assert_eq!(cifras_ausentes("El primer factor explica el 41,20 % de la varianza.", &[t]).len(), 1);
        assert_eq!(cifras_ausentes("El 38,33 % eran mujeres.", &["La media fue 38,33 puntos."]).len(), 1, "sin tabla, el signo cuenta");
    }

    #[test]
    fn el_porcentaje_del_total_no_es_el_del_grupo() {
        let t = "Tabla 1\n\n| Criterio | Proporción total | Hombres | Mujeres | LGBTQ+ |\n|---|---|---|---|---|\n| Vacío existencial | 21% | 10% | 10% | 1% |";
        let p = [Pieza { de: "", texto: t }];
        assert_eq!(base_equivocada("El 10 % de las mujeres presenta vacío existencial.", &p).as_deref(), Some("mujeres"));
        assert_eq!(base_equivocada("10% of men showed an existential vacuum.", &p).as_deref(), Some("men"));
        assert_eq!(base_equivocada("El 21 % de los estudiantes presenta vacío existencial.", &p), None);
        let q = [Pieza { de: "", texto: "| Criterio | Total | Hombres | Mujeres |\n|---|---|---|---|\n| Vacío | 21% | 18% | 24% |" }];
        assert_eq!(base_equivocada("El 24 % de las mujeres presenta vacío.", &q), None, "aquí sí es dentro del grupo");
    }

    #[test]
    fn cada_cifra_con_su_fila_y_su_columna() {
        let t = "Table 2.\n\n| Predictor | Model 1 HR | Model 2 HR |\n|---|---|---|\n| Years 1-4 | | |\n| Meaning | 0.71 (0.60, 0.84) | 0.78 |\n| Years 5-8 | | |\n| Meaning | 0.78 | 0.90 |";
        assert_eq!(coordenadas("La razón fue 0,71.", t), ["0.71 (0.60, 0.84): fila «Meaning», columna «Model 1 HR», en el apartado «Years 1-4»"]);
        assert_eq!(coordenadas("La razón fue 0,78.", t).len(), 2);
        assert!(coordenadas("La razón fue 0,71.", "La razón fue 0,71 en el modelo 1.").is_empty());
        assert!(coordenadas("No hubo diferencias.", t).is_empty());
    }

    #[test]
    fn el_juez_lee_todas_las_cifras_citadas() {
        let largo = format!("The study by Howard included 13,765 participants. {} It ended in 2020.", "More text about the study. ".repeat(80));
        let otro = format!("{} Note. N = 4,632. Bs are standardized.", "Rows of a long table. ".repeat(40));
        let ps = [Pieza { de: "Howard, 2025", texto: &largo }, Pieza { de: "Sutin, 2024", texto: &otro }];
        let a = "El estudio de Howard incluyó a 13.765 participantes, mientras que el de Sutin incluyó a 4.632.";
        let t = super::super::recortar(a, &ps, "The study by Howard included 13,765 participants.");
        assert!(t.contains("13,765") && t.contains("4,632"), "{t}");
        assert!(con_sus_cifras("Participaron 13.765 personas.", &largo, &ps).is_empty(), "lo que ya se lee no se repite");
        assert!(con_sus_cifras("Participaron 99.999 personas.", &largo, &ps).is_empty());
    }

    #[test]
    fn la_varianza_explicada_es_r2() {
        let falta = |a: &str, p: &str| super::super::cifras_ausentes(a, &[p]);
        assert!(falta("El modelo explicó el 80 % de la varianza de la presión.", "The model was strong (R² = 0.80, p < .001).").is_empty());
        let p = [Pieza { de: "", texto: "The model was strong for the outcome (R² = 0.80, p < .001). Other things followed." }];
        let nota = con_sus_cifras("El modelo explicó el 80 % de la varianza de la presión.", p[0].texto, &p);
        assert!(nota.len() == 1 && nota[0].contains("explica el 80 % de la varianza"), "{nota:?}");
        assert!(con_sus_cifras("El 80 % de los pacientes mejoró.", "The model (R² = 0.80). 80 % improved.", &p).is_empty());
        assert!(!falta("El modelo explicó el 81 % de la varianza de la presión.", "The model was strong (R² = 0.80, p < .001).").is_empty());
        assert!(!falta("El 80 % de los pacientes mejoró.", "The model was strong (R² = 0.80, p < .001).").is_empty());
    }
}
