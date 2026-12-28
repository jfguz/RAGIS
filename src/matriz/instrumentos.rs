//! Un artículo describe varias escalas seguidas: «The instrument consists of 32 statements» puede ser de la de al lado. Aquí
//! se mira de cuál se estaba hablando cuando se dijo.
use crate::biblioteca::Pasaje;
use crate::texto;
use regex::Regex;
use std::sync::OnceLock;

/// Hasta dónde llega la descripción de una escala desde que se presenta («Death Attitude Profile-Revised (DAP-R)»).
const ALCANCE: usize = 1600;

/// Las siglas sin la versión: «FATCOD-B-9» y «FATCOD-B» son la misma escala.
fn raiz(siglas: &str) -> String {
    siglas.split(['-', '–', '‐', '‑']).next().unwrap_or("").to_uppercase()
}

/// Dónde se presenta cada escala del artículo, con sus siglas: (final de la presentación, raíz de las siglas).
fn presentadas(t: &str) -> Vec<(usize, String)> {
    static RE: OnceLock<Regex> = OnceLock::new();
    let re = RE.get_or_init(|| {
        Regex::new(r"(?:Scales?|Questionnaire|Test|Inventory|Profile|Index|Checklist|Survey|Schedule|Escala|Cuestionario|Inventario|Perfil|Índice|scales?|questionnaire|test|inventory|escala|cuestionario|inventario)\b[^().;]{0,90}\(([A-Z][A-Za-z]*[A-Z][A-Za-z0-9]*(?:[-–‐‑][A-Za-z0-9]+)*)[,;)\s]").expect("patrón")
    });
    re.captures_iter(t).filter_map(|c| Some((c.get(0)?.end(), raiz(c.get(1)?.as_str())))).collect()
}

/// ¿El dato es de otra escala que no es `evaluada`? Solo se dice que sí cuando el texto lo enseña: la cita o el valor nombran a
/// otra y no a ella, o la cita está en la descripción de otra, presentada justo antes y sin volver a nombrar a la evaluada.
pub(super) fn es_de_otra(valor: &str, cita: &str, evaluada: &str, pasajes: &[Pasaje]) -> bool {
    let t = pasajes.iter().map(|p| p.texto.as_str()).collect::<Vec<_>>().join("\n");
    let limpia = |x: &str| x.split_whitespace().collect::<Vec<_>>().join(" ");
    let (t, cita) = (limpia(&t), limpia(cita));
    let Some(desde) = t.find(&cita).filter(|_| !cita.is_empty()) else { return false };
    let hasta = desde + cita.len();
    let mayusculas = evaluada.to_uppercase();
    let suya = |r: &str| r.chars().count() >= 2 && mayusculas.split(|c: char| !c.is_alphanumeric()).any(|w| w == r);
    let todas = presentadas(&t);
    // sin las siglas de la evaluada en el artículo no se puede distinguir de quién se habla
    let Some(sigla) = todas.iter().map(|x| &x.1).find(|r| suya(r)) else { return false };
    let nombra = |x: &str, r: &str| x.split(|c: char| !c.is_alphanumeric()).any(|w| w == r);
    for x in [valor, cita.as_str()] {
        let x = x.to_uppercase();
        if todas.iter().any(|(_, r)| r != sigla && !suya(r) && nombra(&x, r)) && !todas.iter().any(|(_, r)| suya(r) && nombra(&x, r)) {
            return true;
        }
    }
    let Some((fin, otra)) = todas.iter().rfind(|x| x.0 <= hasta) else { return false };
    if suya(otra) || hasta - fin > ALCANCE {
        return false;
    }
    let en_medio = &t[*fin..hasta];
    let nombre = texto::normalizar(evaluada.split('(').next().unwrap_or(""));
    !en_medio.to_uppercase().contains(sigla.as_str()) && (nombre.split_whitespace().count() < 2 || !texto::normalizar(en_medio).contains(nombre.trim()))
}

#[cfg(test)]
mod pruebas {
    use super::*;

    fn pasajes(v: &[&str]) -> Vec<Pasaje> {
        v.iter().enumerate().map(|(i, t)| Pasaje { id: i as i64, texto: t.to_string(), ..Default::default() }).collect()
    }

    #[test]
    fn de_que_escala_se_habla() {
        let p = pasajes(&[
            "Attitudes were measured with the Frommelt Attitude Toward Care of the Dying Scale (FATCOD-B-9). It has nine items rated on a five-point scale.",
            "The Death Attitude Profile–Revised (DAP-R), validated in Poland",
            ", assesses five dimensions of attitudes toward death. The instrument consists of 32 statements rated on a seven-point Likert scale. The FATCOD-B-9 showed an alpha of 0.80 in our sample.",
            "Results. The internal consistency of the scale was 0.80. The third block added the five DAP-R dimensions. The FATCOD-B-9 correlated with the DAP-R.",
        ]);
        let e = "Frommelt Attitude Toward Care of the Dying Scale (FATCOD-B-9), versión en polaco";
        assert!(es_de_otra("", "The instrument consists of 32 statements rated on a seven-point Likert scale.", e, &p));
        assert!(es_de_otra("", "assesses five dimensions of attitudes toward death", e, &p));
        // la cita o el valor llevan las siglas de otra, aunque en medio se haya hablado de la evaluada
        assert!(es_de_otra("cinco dimensiones", "The third block added the five DAP-R dimensions.", e, &p));
        assert!(es_de_otra("cinco dimensiones (DAP-R)", "The internal consistency of the scale was 0.80.", e, &p));
        for suya in ["The FATCOD-B-9 correlated with the DAP-R.", "It has nine items rated on a five-point scale.", "The FATCOD-B-9 showed an alpha of 0.80 in our sample.", "The internal consistency of the scale was 0.80.", "esto no está en el texto"] {
            assert!(!es_de_otra("", suya, e, &p), "{suya}");
        }
        assert!(!es_de_otra("", "The instrument consists of 32 statements rated on a seven-point Likert scale.", "Death Attitude Profile-Revised (DAP-R)", &p));
        assert!(!es_de_otra("", "The instrument consists of 32 statements rated on a seven-point Likert scale.", "Purpose in Life Test", &p), "sin saber cuál es la suya, no se quita nada");
    }
}
