//! Lo que se lleva a un artículo: un párrafo para el método, con lo que se buscó, dónde y cuándo, y la lista de lo que se leyó.
use crate::formatos::{self, apa_en};
use crate::util::fecha;
use serde_json::Value;

fn t<'a>(v: &'a Value, k: &str) -> &'a str {
    v[k].as_str().unwrap_or("")
}

fn si(en: bool, es: &str, ingles: &str) -> String {
    if en { ingles } else { es }.to_string()
}

pub fn postura(p: &str, en: bool) -> String {
    match p {
        "apoya" => si(en, "Apoya", "Supports"),
        "no_apoya" => si(en, "No apoya", "Does not support"),
        "mixto" => si(en, "Resultados mixtos", "Mixed results"),
        "responde" => si(en, "Responde", "Answers"),
        "no_responde" => si(en, "No responde a la pregunta", "Does not answer the question"),
        _ => si(en, "Sin leer", "Not read"),
    }
}

pub fn leido(p: &str, en: bool) -> String {
    match p {
        "texto_abierto" => si(en, "Partes del texto abierto", "Parts of the open full text"),
        "resumen" => si(en, "Solo el resumen", "Abstract only"),
        _ => String::new(),
    }
}

fn avisos(e: &Value, en: bool) -> String {
    let mut v = vec![];
    if e["retractado"] == true {
        v.push(si(en, "retractado: no cuenta", "retracted: not counted"));
    }
    if e["preprint"] == true {
        v.push(si(en, "preprint", "preprint"));
    }
    if e["revision"] == true {
        v.push(si(en, "revisión", "review"));
    }
    if let Some(n) = e["igual_que"].as_u64() {
        v.push(si(en, &format!("mismo estudio que el {n}: no cuenta"), &format!("same study as {n}: not counted")));
    }
    if e["revisado"] == true {
        let antes = t(e, "postura_modelo");
        v.push(if antes == t(e, "postura") { si(en, "comprobado por una persona", "checked by a person") } else { format!("{}: {}", si(en, "corregido por una persona; el modelo dijo", "corrected by a person; the model said"), postura(antes, en)) });
    }
    v.join("; ")
}

pub fn csv(v: &Value, en: bool) -> String {
    let cabecera: &[&str] = if en {
        &["n", "title", "authors", "year", "journal", "doi", "what was read", "result", "sentence", "design", "sample", "notes"]
    } else {
        &["n", "titulo", "autores", "anio", "revista", "doi", "que se leyo", "resultado", "frase", "diseno", "muestra", "avisos"]
    };
    let mut s = formatos::csv(&cabecera.iter().map(|x| x.to_string()).collect::<Vec<_>>()) + "\n";
    for e in v["estudios"].as_array().into_iter().flatten() {
        let fila = [
            e["n"].to_string(), t(e, "titulo").into(), t(e, "autores").into(), e["anio"].as_i64().map(|a| a.to_string()).unwrap_or_default(), t(e, "revista").into(), t(e, "doi").into(),
            leido(t(e, "leido"), en), postura(t(e, "postura"), en), t(e, "frase").into(), t(e, "diseno").into(), t(e, "muestra").into(), avisos(e, en),
        ];
        s += &(formatos::csv(&fila) + "\n");
    }
    s
}

/// El párrafo del método: bases, fecha, consulta y cuántos resultados se miraron.
pub fn metodo(v: &Value, en: bool) -> String {
    let bases = |con: bool| v["bases"].as_array().into_iter().flatten().filter(|b| (b["estado"] == "ok") == con).cloned().collect::<Vec<Value>>();
    let base = |b: &Value| if en { t(b, "nombre").replace("Salud, América Latina", "Health, Latin America").replace("(por ", "(via ") } else { t(b, "nombre").to_string() };
    let lista = |v: Vec<Value>| v.iter().map(|b| format!("{} ({})", base(b), b["total"].as_u64().unwrap_or(0))).collect::<Vec<_>>().join(", ");
    let (fecha, hechas) = (fecha(v["creada"].as_i64().unwrap_or(0)), lista(bases(true)));
    let consulta = match t(v, "en") {
        "" => format!("«{}»", t(v, "consulta")),
        x => format!("«{}» {} «{x}»", t(v, "consulta"), if en { "and" } else { "y" }),
    };
    let n = |k: &str| v["cuantos"][k].as_u64().unwrap_or(0);
    let revisadas = match super::revisar::cuantos(v) {
        (0, ..) => si(en, "ninguna persona ha comprobado esas clasificaciones", "no person has checked those classifications"),
        (c, x, de) if en => format!("a person checked {c} of the {de} and changed {x}"),
        (c, x, de) => format!("una persona comprobó {c} de las {de} y cambió {x}"),
    };
    let mut s = if en {
        format!("The search was run on {fecha} with RAGIS in {hechas}; the number of records each database reported is given in brackets. The query was {consulta}. After merging duplicates, {} records remained, {} of them with an abstract, and the {} closest to the question were read: {} by their abstract and {} by parts of their open full text. A language model ({}) classified each one; {revisadas}.", n("encontrados"), n("con_resumen"), n("leidos"), n("resumen"), n("texto_abierto"), t(v, "modelo"))
    } else {
        format!("La búsqueda se hizo el {fecha} con RAGIS en {hechas}; entre paréntesis, los resultados que dijo tener cada base. La consulta fue {consulta}. Al unir los repetidos quedaron {}, {} con resumen, y se leyeron los {} más cercanos a la pregunta: {} por su resumen y {} por partes de su texto abierto. Un modelo de lenguaje ({}) clasificó cada uno; {revisadas}.", n("encontrados"), n("con_resumen"), n("leidos"), n("resumen"), n("texto_abierto"), t(v, "modelo"))
    };
    let fallidas: Vec<String> = bases(false).iter().map(base).collect();
    if !fallidas.is_empty() {
        s += &format!(" {} {}.", if en { "These databases did not answer:" } else { "No respondieron:" }, fallidas.join(", "));
    }
    s
}

pub fn md(v: &Value, en: bool) -> String {
    let limpio = |s: &str| s.replace('|', "\\|").replace('\n', " ");
    let mut s = format!("# {}\n\n", t(v, "pregunta"));
    if !t(v, "respuesta").is_empty() {
        s += &format!("## {}\n\n{}\n\n", si(en, "En la literatura abierta", "In the open literature"), t(v, "respuesta"));
    }
    let b = &v["balance"];
    for (k, titulo) in [("estudios", si(en, "Estudios", "Studies")), ("revisiones", si(en, "Revisiones", "Reviews"))] {
        if b[k]["bastan"] == true {
            let cuantos = |p: &str| {
                let x: Vec<String> = b[k][p].as_array().into_iter().flatten().map(|n| format!("[{n}]")).collect();
                format!("{} {}", x.len(), x.concat())
            };
            s += &format!("- **{titulo}** ({}): {}: {}; {}: {}; {}: {}\n", b[k]["total"], postura("apoya", en), cuantos("apoya"), postura("no_apoya", en), cuantos("no_apoya"), postura("mixto", en), cuantos("mixto"));
        }
    }
    s += &format!("\n{}\n\n## {}\n\n{}\n\n## {}\n\n", si(en, "Contar estudios no es pesar la evidencia: no dice cuáles son mejores ni cuánto mide el efecto.", "Counting studies is not weighing the evidence: it does not say which ones are better or how large the effect is."), si(en, "Método", "Method"), metodo(v, en), si(en, "Lo que se leyó", "What was read"));
    s += &si(en, "| N.º | Estudio | Qué se leyó | Resultado | Frase | Diseño | Muestra | Avisos |\n", "| No. | Study | What was read | Result | Sentence | Design | Sample | Notes |\n");
    s += "|---|---|---|---|---|---|---|---|\n";
    let no_dice = si(en, "no lo dice", "not stated");
    let o = |x: &str| if x.is_empty() { no_dice.clone() } else { limpio(x) };
    for e in v["estudios"].as_array().into_iter().flatten() {
        let r: formatos::Referencia = serde_json::from_value(e.clone()).unwrap_or_default();
        s += &format!("| {} | {} | {} | {} | {} | {} | {} | {} |\n", e["n"], limpio(&apa_en(&r, en).0), leido(t(e, "leido"), en), postura(t(e, "postura"), en), limpio(t(e, "frase")), o(t(e, "diseno")), o(t(e, "muestra")), avisos(e, en));
    }
    s
}

#[cfg(test)]
mod pruebas {
    use super::*;
    use serde_json::json;

    #[test]
    fn el_metodo_dice_que_se_busco_donde_y_cuanto_se_miro() {
        let v = json!({"pregunta": "¿A | B?", "consulta": "soledad mortalidad", "en": "loneliness mortality", "creada": 1_767_000_000, "respuesta": "Sí [1].",
            "bases": [{"nombre": "PubMed", "estado": "ok", "total": 120}, {"nombre": "DOAJ", "estado": "error", "total": 0}],
            "cuantos": {"encontrados": 40, "con_resumen": 31, "leidos": 20, "resumen": 18, "texto_abierto": 2},
            "balance": {"estudios": {"bastan": true, "total": 5, "apoya": [1, 2, 3], "no_apoya": [4], "mixto": [5]}, "revisiones": {"bastan": false}},
            "estudios": [{"n": 1, "titulo": "Uno | dos", "autores": "Pérez, Ana", "anio": 2020, "doi": "10.5555/x", "leido": "resumen", "postura": "apoya", "frase": "=SUM(1)", "diseno": "", "muestra": "120 adultos", "preprint": true, "igual_que": 3}]});
        let m = metodo(&v, false);
        assert!(m.contains("PubMed (120)") && m.contains("«soledad mortalidad» y «loneliness mortality»") && m.contains("18 por su resumen") && m.contains("No respondieron: DOAJ."), "{m}");
        let d = md(&v, false);
        assert!(d.contains("Apoya: 3 [1][2][3]") && d.contains("no es pesar la evidencia") && d.contains("Uno \\| dos") && d.contains("Solo el resumen") && d.contains("no lo dice") && d.contains("mismo estudio que el 3"), "{d}");
        assert!(!d.contains("**Revisiones**"));
        let c = csv(&v, true);
        assert!(c.lines().nth(1).unwrap().contains("Abstract only") && c.contains("'=SUM(1)"), "{c}");
    }
}
