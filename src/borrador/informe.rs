//! El informe para llevarse: la tabla que piden las revistas o las preguntas con sus respuestas.
use super::*;
use crate::word::{literal, Bloque, Cita, Parrafo, Punto, Tabla, Titulo};

pub fn bloques(tipo: &str, v: &Value, ingles: bool) -> Vec<Bloque> {
    let di = |es: &str, en: &str| if ingles { en.to_string() } else { es.to_string() };
    let t = |x: &Value| literal(x.as_str().unwrap_or(""));
    let lugar = |x: &Value| {
        let p = x["pagina"].as_i64().map(|p| format!("{} {p}", di("p.", "p."))).unwrap_or_default();
        [t(&x["seccion"]), p].into_iter().filter(|s| !s.is_empty()).collect::<Vec<_>>().join(", ")
    };
    let nada = vec![];
    if tipo == "guia" {
        let Some(g) = guias::guia(v["guia"].as_str().unwrap_or("")) else { return vec![] };
        let mut b = vec![
            Titulo(1, format!("{} · {}", g.nombre, t(&v["archivo"]))),
            Parrafo(format!("{}: {} (https://doi.org/{}). {}", di("Guía", "Guideline"), literal(g.fuente), g.doi, di("Los puntos están dichos con otras palabras; el texto oficial es el de la guía.", "The items are paraphrased; the official wording is that of the guideline."))),
        ];
        let nota = if ingles { g.nota_en } else { g.nota };
        if !nota.is_empty() {
            b.push(Parrafo(nota.into()));
        }
        let mut filas = vec![vec![di("Nº", "No."), di("Qué debe aparecer", "What should be reported"), di("Dónde está", "Where it is"), di("Lo que dice el texto", "What the text says"), di("Decisión", "Decision")]];
        for (p, x) in v["puntos"].as_array().unwrap_or(&nada).iter().filter_map(|x| Some((g.puntos.iter().find(|p| x["n"] == p.0)?, x))) {
            let decision = match x["decision"].as_str().unwrap_or("") {
                "si" => di("Está", "Reported"),
                "parte" => di("En parte", "Partly"),
                "no" => di("Falta", "Missing"),
                "na" => di("No procede", "Not applicable"),
                _ => di("Sin decidir", "Undecided"),
            };
            let nota = t(&x["nota"]);
            filas.push(vec![p.0.into(), literal(if ingles { p.3 } else { p.2 }), lugar(x), t(&x["cita"]), if nota.is_empty() { decision } else { format!("{decision}. {nota}") }]);
        }
        b.push(Tabla(filas));
        return b;
    }
    let mut b = vec![Titulo(1, format!("{} · {}", di("Preguntas de tribunal", "Examiner questions"), t(&v["archivo"])))];
    if let (Some(a), Some(n)) = (v["leidas"].as_i64(), v["lecturas"].as_i64()) {
        if a < n {
            b.push(Parrafo(if ingles { format!("The reading was stopped halfway: {a} of {n} parts were read. There may be more questions.") } else { format!("La lectura se paró a mitad: se leyeron {a} de {n} partes. Puede haber más preguntas.") }));
        }
    }
    for (i, x) in v["preguntas"].as_array().unwrap_or(&nada).iter().enumerate() {
        b.push(Titulo(2, format!("{}. {}", i + 1, t(&x["pregunta"]))));
        let l = lugar(x);
        b.push(Cita(if l.is_empty() { t(&x["cita"]) } else { format!("{} ({l})", t(&x["cita"])) }));
        b.push(Parrafo(format!("{}: {}", di("Para llevar preparado", "To have ready"), t(&x["prepara"]))));
        for f in x["lecturas"].as_array().unwrap_or(&nada) {
            b.push(Punto(format!("{}{}: «{}»", t(&f["cita"]), f["pagina"].as_i64().map(|p| format!(", p. {p}")).unwrap_or_default(), t(&f["apoyo"]))));
        }
        let r = x["respuesta"].as_str().unwrap_or("").trim();
        b.push(Parrafo(if r.is_empty() { di("Respuesta: (sin escribir)", "Answer: (not written)") } else { format!("{}: {}", di("Respuesta", "Answer"), literal(r)) }));
    }
    b
}
