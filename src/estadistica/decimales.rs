//! Los guiones escriben los números como en APA en inglés («r = .54, 95 % [.41, .65]»). En español todo RAGIS los pone con coma,
//! con su cero delante y el intervalo separado por punto y coma: «r = 0,54, IC 95 % [0,41; 0,65]». Lo guardado no se toca.
use regex::Regex;
use serde_json::Value;
use std::sync::OnceLock;

/// ¿Se hizo con la interfaz en inglés? Las frases del resultado las escribió el guion, en el idioma de ese momento.
pub fn en_ingles(guion: &str) -> bool {
    guion.contains("\"idioma\": \"en\"")
}

/// «.54» → «0,54»; «[-.06, .19]» → «[-0,06; 0,19]». Lo que va entre «» son nombres de la persona y se queda igual; las
/// versiones («1.18.1») y los DOI, también.
pub fn con_coma(t: &str) -> String {
    let cs: Vec<char> = t.chars().collect();
    let digito = |i: usize| cs.get(i).is_some_and(char::is_ascii_digit);
    let mut s = String::with_capacity(t.len() + 8);
    let (mut i, mut nombre) = (0, false);
    while i < cs.len() {
        match cs[i] {
            '«' => nombre = true,
            '»' => nombre = false,
            _ => {}
        }
        let antes = i.checked_sub(1).map(|k| cs[k]);
        let pegado = antes.is_some_and(|c| c.is_alphanumeric() || matches!(c, '.' | '/' | '_')) || (antes == Some('-') && i > 1 && cs[i - 2].is_alphanumeric());
        if nombre || pegado || !(digito(i) || (cs[i] == '.' && digito(i + 1))) {
            s.push(cs[i]);
            i += 1;
            continue;
        }
        let ini = i;
        while digito(i) || (cs.get(i) == Some(&'.') && digito(i + 1)) {
            i += 1;
        }
        let n: String = cs[ini..i].iter().collect();
        let sigue = cs.get(i).is_some_and(|c| c.is_alphabetic() || matches!(c, '/' | '_'));
        match n.split_once('.') {
            Some((entera, decimal)) if !sigue && !decimal.contains('.') => s.push_str(&format!("{},{decimal}", if entera.is_empty() { "0" } else { entera })),
            _ => s.push_str(&n),
        }
    }
    static PAR: OnceLock<Regex> = OnceLock::new();
    let par = PAR.get_or_init(|| Regex::new(r"([\[(])(-?\d+(?:,\d+)?), (-?\d+(?:,\d+)?)([\])])").expect("patrón"));
    par.replace_all(&s, |c: &regex::Captures| if c[2].contains(',') || c[3].contains(',') { format!("{}{}; {}{}", &c[1], &c[2], &c[3], &c[4]) } else { c[0].to_string() }).into_owned()
}

/// El resultado de un análisis como se enseña y se exporta.
pub fn a_la_vista(salida: &Value, guion: &str) -> Value {
    let mut s = salida.clone();
    if en_ingles(guion) {
        return s;
    }
    let poner = |x: &mut Value| {
        if let Some(t) = x.as_str() {
            *x = Value::String(con_coma(t));
        }
    };
    if s["apa"].is_string() {
        poner(&mut s["apa"]);
    }
    for x in s["lectura"].as_array_mut().into_iter().flatten() {
        poner(x);
    }
    for x in s["supuestos"].as_array_mut().into_iter().flatten() {
        if x["dice"].is_string() {
            poner(&mut x["dice"]);
        }
    }
    // las cifras que se escriben sobre un dibujo; los nombres y los números con que se dibuja, no
    for g in s["graficos"].as_array_mut().into_iter().flatten().filter_map(Value::as_object_mut) {
        for k in ["a", "b", "c", "ab"] {
            g.get_mut(k).map(poner);
        }
        for (lista, k) in [("flechas", "vale"), ("nodos", "r2")] {
            g.get_mut(lista).and_then(Value::as_array_mut).into_iter().flatten().filter_map(|x| x.get_mut(k)).for_each(poner);
        }
    }
    for t in s["tablas"].as_array_mut().into_iter().flatten() {
        if t["nota"].is_string() {
            poner(&mut t["nota"]);
        }
        for fila in t["filas"].as_array_mut().into_iter().flatten() {
            for (j, c) in fila.as_array_mut().into_iter().flatten().enumerate() {
                // en la primera columna van los nombres de las variables y sus valores
                if j > 0 || c.as_str().is_some_and(|t| t.contains('.') && t.parse::<f64>().is_ok()) {
                    poner(c);
                }
            }
        }
    }
    s
}

#[cfg(test)]
mod pruebas {
    use super::*;
    use serde_json::json;

    #[test]
    fn en_espanol_con_coma() {
        for (a, b) in [
            ("rs(238) = .07, IC 95 % [-.06, .19], p = .304.", "rs(238) = 0,07, IC 95 % [-0,06; 0,19], p = 0,304."),
            ("R² = .31, F(5, 234) = 20.88, p < .001.", "R² = 0,31, F(5, 234) = 20,88, p < 0,001."),
            ("F(2.3, 57.1) = 4.20", "F(2,3; 57,1) = 4,20"),
            ("Falta el 0.1 % de los datos.", "Falta el 0,1 % de los datos."),
            ("un cambio de 3.826 en «Versión 2.0».", "un cambio de 3,826 en «Versión 2.0»."),
            ("SciPy 1.18.1, https://doi.org/10.1037/0022, v2.5, ítem_1.5", "SciPy 1.18.1, https://doi.org/10.1037/0022, v2.5, ítem_1.5"),
            ("1. edad (Kenny, Kaniskan y McCoach, 2015).", "1. edad (Kenny, Kaniskan y McCoach, 2015)."),
            ("**.78**", "**0,78**"),
            ("2.1 × 10⁻⁵; asimetría 0.04, curtosis -0.23", "2,1 × 10⁻⁵; asimetría 0,04, curtosis -0,23"),
            ("—", "—"),
        ] {
            assert_eq!(con_coma(a), b);
        }
    }

    #[test]
    fn lo_guardado_y_el_ingles_se_quedan() {
        let s = json!({"n": 240, "crudo": {"r": 0.54}, "apa": "r = .54", "lectura": ["Sube 1.5."], "supuestos": [{"que": "VIF", "dice": "máximo 1.58", "bien": true}],
                       "tablas": [{"titulo": "T", "columnas": ["Escala 2.0", "M"], "filas": [["Escala 2.0", "4.23"], ["1.5", "3"]], "nota": "p < .05"}]});
        let v = a_la_vista(&s, "\"idioma\": \"es\"");
        assert_eq!((&v["apa"], &v["lectura"][0], &v["crudo"]["r"]), (&json!("r = 0,54"), &json!("Sube 1,5."), &json!(0.54)));
        assert_eq!(v["tablas"][0], json!({"titulo": "T", "columnas": ["Escala 2.0", "M"], "filas": [["Escala 2.0", "4,23"], ["1,5", "3"]], "nota": "p < 0,05"}));
        assert_eq!(v["supuestos"][0]["dice"], "máximo 1,58");
        assert_eq!(a_la_vista(&s, "\"idioma\": \"en\""), s);
    }
}
