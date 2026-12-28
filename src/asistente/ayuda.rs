//! Lo que RAGIS sabe de sí mismo: sus guías, sus límites y sus medidas, que van dentro del programa. El asistente contesta con esos
//! trozos y dice de cuál sale cada frase; lo que no está ahí, no lo sabe.
use crate::ia::Ia;
use crate::{juez, preguntar, texto};
use serde_json::{json, Value};
use std::collections::{HashMap, HashSet};
use std::sync::OnceLock;

pub struct Trozo {
    /// «Guía», «Validación»…
    pub guia: &'static str,
    pub seccion: String,
    pub texto: String,
}

const ES: &[(&str, &str)] = &[
    ("Guía", include_str!("../../docs/GUIA.md")),
    ("Validación", include_str!("../../docs/VALIDACION.md")),
    ("Privacidad", include_str!("../../docs/PRIVACIDAD.md")),
    ("Equipos", include_str!("../../docs/EQUIPOS.md")),
];
const EN: &[(&str, &str)] = &[
    ("Guide", include_str!("../../docs/GUIDE.md")),
    ("Validation", include_str!("../../docs/VALIDACION.md")),
    ("Privacy", include_str!("../../docs/PRIVACY.md")),
    ("Teams", include_str!("../../docs/TEAMS.md")),
];
const LARGO: usize = 900;
const LEIDOS: usize = 4;

/// Cada guía por apartados, y los largos por párrafos o puntos de lista enteros.
fn trocear(guias: &'static [(&'static str, &'static str)]) -> Vec<Trozo> {
    let mut v: Vec<Trozo> = vec![];
    for (guia, t) in guias {
        let (mut seccion, mut junto, mut codigo) = (String::new(), String::new(), false);
        let mut soltar = |seccion: &str, junto: &mut String| {
            let t = junto.trim().to_string();
            junto.clear();
            if t.chars().count() > 40 {
                v.push(Trozo { guia, seccion: seccion.into(), texto: t });
            }
        };
        for l in t.lines() {
            codigo ^= l.trim_start().starts_with("```");
            if !codigo && l.starts_with('#') {
                soltar(&seccion, &mut junto);
                seccion = texto::sin_marcas(l.trim_start_matches('#')).trim().to_string();
                continue;
            }
            let empieza = l.is_empty() || l.starts_with("- ") || l.starts_with("**");
            if empieza && !codigo && junto.chars().count() > LARGO {
                soltar(&seccion, &mut junto);
            }
            junto.push_str(l);
            junto.push('\n');
        }
        soltar(&seccion, &mut junto);
    }
    v
}

fn trozos(ingles: bool) -> &'static [Trozo] {
    static A: OnceLock<Vec<Trozo>> = OnceLock::new();
    static B: OnceLock<Vec<Trozo>> = OnceLock::new();
    if ingles { B.get_or_init(|| trocear(EN)) } else { A.get_or_init(|| trocear(ES)) }
}

fn raices(t: &str) -> HashSet<String> {
    texto::terminos(t).iter().map(|x| x.chars().take(6).collect()).collect()
}

/// Los trozos que más dicen de lo que se pregunta. Una palabra que sale en todas partes («RAGIS») casi no cuenta, y las del título del
/// apartado cuentan doble.
pub fn cercanos(pregunta: &str, ingles: bool) -> Vec<&'static Trozo> {
    let v = trozos(ingles);
    let por: Vec<(HashSet<String>, HashSet<String>)> = v.iter().map(|x| (raices(&x.texto), raices(&x.seccion))).collect();
    let mut en: HashMap<&str, usize> = HashMap::new();
    for (t, s) in &por {
        t.union(s).for_each(|x| *en.entry(x).or_default() += 1);
    }
    let peso = |x: &str| en.get(x).map_or(0.0, |n| (v.len() as f64 / *n as f64).ln());
    let suyas = raices(pregunta);
    let mut p: Vec<(f64, usize)> = por
        .iter()
        .enumerate()
        .map(|(i, (t, s))| (suyas.iter().map(|x| peso(x) * (t.contains(x) as u8 as f64 + 1.5 * s.contains(x) as u8 as f64)).sum::<f64>(), i))
        .filter(|x| x.0 > 1.0)
        .collect();
    p.sort_by(|a, b| b.0.total_cmp(&a.0));
    p.into_iter().take(LEIDOS).map(|x| &v[x.1]).collect()
}

const PIDE: [&str; 2] = [
    "Eres la ayuda de RAGIS, un programa para investigar con una biblioteca propia. Contestas a la persona que lo usa, SOLO con estos trozos de \
su documentación.\n\
- Contesta justo lo que pregunta, en dos o tres frases cortas y claras, de tú a tú, sin saludar.\n\
- Al final de cada frase, entre corchetes, el número del trozo de donde sale: [1].\n\
- Copia los nombres de botones y pantallas como están escritos.\n\
- Si los trozos no lo dicen, contesta exactamente: NO LO DICE",
    "You are the help of RAGIS, a program for doing research with your own library. You answer the person using it, ONLY with these pieces of its \
documentation. Answer in English.\n\
- Answer exactly what is asked, in two or three short, clear sentences, no greeting.\n\
- End each sentence with the number of the piece it comes from in brackets: [1].\n\
- Copy the names of buttons and screens as they are written.\n\
- If the pieces do not say it, answer exactly: NO LO DICE",
];

/// La respuesta, frase a frase, con el apartado de donde sale cada una. `None`: la documentación no lo dice.
pub async fn explicar(ia: &Ia, pregunta: &str, ingles: bool) -> Result<Option<Value>, String> {
    let v = cercanos(pregunta, ingles);
    if v.is_empty() {
        return Ok(None);
    }
    let leer: String = v.iter().enumerate().map(|(i, x)| format!("[{}] ({} · {})\n{}\n\n", i + 1, x.guia, x.seccion, x.texto)).collect();
    let r = ia.responder(PIDE[ingles as usize], &format!("{leer}{}: {pregunta}", if ingles { "QUESTION" } else { "PREGUNTA" }), false).await?;
    let mut dichas = vec![];
    for (texto, de) in con_apartado(&r, &v) {
        let piezas: Vec<&str> = de.iter().map(|x| x.texto.as_str()).collect();
        if juez::juzgar(ia, &texto, &juez::sueltos(&piezas)).await?.veredicto == juez::Veredicto::Respalda {
            dichas.push(json!({"texto": texto, "de": de.iter().map(|x| format!("{} · {}", x.guia, x.seccion)).collect::<Vec<_>>()}));
        }
    }
    Ok((!dichas.is_empty()).then_some(json!(dichas)))
}

/// Solo queda lo que dice de dónde sale y no trae ninguna cifra que no esté ahí.
fn con_apartado<'a>(r: &str, v: &[&'a Trozo]) -> Vec<(String, Vec<&'a Trozo>)> {
    if r.contains("NO LO DICE") {
        return vec![];
    }
    preguntar::frases(r, v.len())
        .iter()
        .filter_map(|f| {
            let de: Vec<&Trozo> = f.citas.iter().filter_map(|n| v.get(n.wrapping_sub(1)).copied()).collect();
            let leido: Vec<&str> = de.iter().map(|x| x.texto.as_str()).collect();
            let texto = texto::sin_marcas(&preguntar::sin_citas(&f.texto)).replace("**", "").trim_start_matches("- ").to_string();
            (!de.is_empty() && juez::cifras_ausentes(&texto, &leido).is_empty()).then_some((texto, de))
        })
        .collect()
}

#[cfg(test)]
mod pruebas {
    use super::*;

    #[test]
    fn se_encuentra_el_apartado() {
        for (p, ingles, debe) in [
            ("¿la matriz detecta una mala traducción?", false, "traducci"),
            ("¿mis documentos salen de este equipo?", false, "equipo"),
            ("how accurate are the answers?", true, ""),
            ("what does the matrix not detect?", true, "matrix"),
        ] {
            let v = cercanos(p, ingles);
            assert!(!v.is_empty(), "{p}");
            assert!(v.iter().any(|x| x.seccion.to_lowercase().contains(debe) || x.texto.to_lowercase().contains(debe)), "{p}: {:?}", v.iter().map(|x| &x.seccion).collect::<Vec<_>>());
        }
        assert!(trozos(false).iter().chain(trozos(true)).all(|x| x.texto.chars().count() < 3500), "un trozo demasiado largo");
    }

    #[test]
    fn sin_apartado_o_con_otra_cifra_no_se_dice() {
        let t = Trozo { guia: "Guía", seccion: "Preguntar".into(), texto: "Se abstiene en 12 de 12 preguntas sin respuesta.".into() };
        let f = con_apartado("Se abstiene en 12 de 12 [1]. Acierta el 99 % de las veces [1]. Es muy bueno.", &[&t]);
        assert_eq!(f.len(), 1);
        assert_eq!(f[0].0, "Se abstiene en 12 de 12.");
        assert!(con_apartado("NO LO DICE", &[&t]).is_empty() && con_apartado("Es muy bueno.", &[&t]).is_empty());
    }
}
