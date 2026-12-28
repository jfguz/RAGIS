//! La extracción por dos personas en lo que sale de RAGIS: la frase para el método, dos hojas del Excel y un CSV.
use crate::formatos;
use crate::xlsx::Hoja;
use serde_json::Value;

fn numero(x: &Value, decimales: usize, en: bool) -> String {
    let x = x.as_f64().map_or("—".into(), |x| format!("{x:.decimales$}"));
    let x = if x.trim_start_matches(['-', '0', '.']).is_empty() { x.replace('-', "") } else { x.replace('-', "−") };
    if en { x } else { x.replace('.', ",") }
}

fn n(a: &Value, k: &str) -> i64 {
    a[k].as_i64().unwrap_or(0)
}

fn por_ciento(a: &Value) -> String {
    let (si, de) = (n(a, "iguales"), n(a, "comparadas"));
    // «100 %» solo si son todos
    let x = (si as f64 / de.max(1) as f64 * 100.0).round();
    format!("{:.0}", if si < de { x.min(99.0) } else { x })
}

/// «κ = 0,81, IC 95 % [0,62; 1,00]»
fn coeficiente(c: &Value, en: bool) -> Option<String> {
    let que = match c["que"].as_str()? {
        "cci" => if en { "ICC" } else { "CCI" },
        _ => "κ",
    };
    let ic = c["li"].as_f64().map(|_| {
        let (a, b) = (numero(&c["li"], 2, en), numero(&c["ls"], 2, en));
        if en { format!(", 95% CI [{a}, {b}]") } else { format!(", IC 95 % [{a}; {b}]") }
    });
    Some(format!("{que} = {}{}", numero(&c["coeficiente"], 2, en), ic.unwrap_or_default()))
}

/// La frase para el método. Dice lo que consta y nada más: quién resolvió cada desacuerdo, y cuántos de los primeros datos los
/// propuso el modelo sin que nadie los hubiera mirado, porque ahí no se compararon dos personas.
pub fn frase(a: &Value, en: bool) -> String {
    let (de, estudios) = (n(a, "comparadas"), n(a, "estudios"));
    if de == 0 {
        return String::new();
    }
    let di = |es: String, ingles: String| if en { ingles } else { es };
    let uno = |x: i64, uno: &str, varios: &str| if x == 1 { format!("{x} {uno}") } else { format!("{x} {varios}") };
    let mut s = vec![di(
        format!("Dos personas extrajeron por separado {} de {} y coincidieron en el {} %.", uno(de, "dato", "datos"), uno(estudios, "estudio", "estudios"), por_ciento(a)),
        format!("Two people independently extracted {} from {} and agreed on {}%.", uno(de, "data item", "data items"), uno(estudios, "study", "studies"), por_ciento(a)),
    )];
    let cols: Vec<String> = a["columnas"]
        .as_array()
        .into_iter()
        .flatten()
        .filter_map(|c| {
            let nombre = c["nombre"].as_str().unwrap_or("");
            Some(if en { format!("{nombre}, {}% ({})", por_ciento(c), coeficiente(c, en)?) } else { format!("{nombre}, {} % ({})", por_ciento(c), coeficiente(c, en)?) })
        })
        .collect();
    if !cols.is_empty() {
        s.push(di(format!("Por columna: {}.", cols.join("; ")), format!("By column: {}.", cols.join("; "))));
    }
    let palabras = n(a, "otras_palabras");
    if palabras > 0 {
        s.push(di(format!("Entre las coincidencias se cuentan {} que decían lo mismo con otras palabras.", uno(palabras, "dato", "datos")), format!("Agreements include {} worded differently but with the same meaning.", uno(palabras, "item", "items"))));
    }
    let r = &a["resueltos"];
    let modos = [("consenso", "por consenso", "by consensus"), ("tercera", "por una tercera persona", "by a third person"), ("una", "por una de las dos", "by one of the two"), ("no_consta", "sin anotar por quién", "with no record of by whom")];
    let v: Vec<(i64, &str)> = modos.iter().map(|m| (n(r, m.0), if en { m.2 } else { m.1 })).filter(|x| x.0 > 0).collect();
    let quedan = n(a, "sin_resolver");
    s.push(match v.as_slice() {
        [] if quedan == 0 => di("No hubo desacuerdos.".into(), "There were no disagreements.".into()),
        [] => String::new(),
        [(_, como)] => di(format!("Los desacuerdos se resolvieron {como}."), format!("Disagreements were resolved {como}.")),
        v => {
            let v = v.iter().map(|(n, como)| format!("{como}, {n}")).collect::<Vec<_>>().join("; ");
            di(format!("Los desacuerdos se resolvieron así: {v}."), format!("Disagreements were resolved as follows: {v}."))
        }
    });
    if quedan > 0 {
        s.push(di(format!("Quedan {quedan} sin resolver."), format!("{quedan} remain unresolved.")));
    }
    let modelo = n(a, "del_modelo");
    if modelo > 0 {
        s.push(di(
            format!("En {} el primer valor lo propuso un modelo de lenguaje y nadie lo había revisado: ahí se comparó al modelo con una persona.", if modelo == de { "todos los datos comparados".into() } else { format!("{modelo} de los datos comparados") }),
            format!("In {} the first value was proposed by a language model and nobody had reviewed it: there, the model was compared with one person.", if modelo == de { "all the items compared".into() } else { format!("{modelo} of the items compared") }),
        ));
    }
    s.retain(|x| !x.is_empty());
    s.join(" ")
}

fn como(c: &str, en: bool) -> &'static str {
    let (es, ingles) = match c {
        "consenso" => ("por consenso", "by consensus"),
        "tercera" => ("una tercera persona", "a third person"),
        "una" => ("una de las dos personas", "one of the two people"),
        "igual" => ("dicen lo mismo con otras palabras", "same meaning, different words"),
        _ => ("", ""),
    };
    if en { ingles } else { es }
}

fn cabecera(en: bool) -> Vec<String> {
    let v = if en {
        ["Study", "Column", "First extraction", "Page", "Proposed by the model, not reviewed", "Second extraction", "Page", "Agree", "Final value", "Resolved", "By", "Reason"]
    } else {
        ["Estudio", "Columna", "Primera extracción", "Página", "La propuso el modelo, sin revisar", "Segunda extracción", "Página", "Coinciden", "Queda en", "Cómo se resolvió", "Quién", "Motivo"]
    };
    v.map(String::from).to_vec()
}

/// Una fila por dato comparado. `quienes`: con el nombre de quien resolvió.
fn filas<'a>(a: &'a Value, en: bool, quienes: bool) -> impl Iterator<Item = Vec<String>> + 'a {
    let si = move |x: bool| (if !x { "no" } else if en { "yes" } else { "sí" }).to_string();
    a["datos"].as_array().into_iter().flatten().map(move |d| {
        let t = |x: &Value| x.as_str().unwrap_or("").to_string();
        let p = |x: &Value| x["pagina"].as_i64().map(|p| p.to_string()).unwrap_or_default();
        let (fin, coinciden) = (&d["acordado"], d["coinciden"] == true);
        let queda = if !fin.is_null() { t(&fin["valor"]) } else if coinciden { t(&d["primera"]["valor"]) } else { String::new() };
        let resuelto = if fin.is_null() && !coinciden { if en { "unresolved" } else { "sin resolver" } } else { como(fin["como"].as_str().unwrap_or(""), en) };
        vec![t(&d["estudio"]), t(&d["nombre"]), t(&d["primera"]["valor"]), p(&d["primera"]), si(d["modelo"] == true), t(&d["segunda"]["valor"]), p(&d["segunda"]), si(coinciden), queda, resuelto.into(), if quienes { t(&fin["quien"]) } else { String::new() }, t(&fin["razon"])]
    })
}

/// Para el Excel: el acuerdo por columna con la frase, y los datos de las dos, uno a uno.
pub fn hojas(v: &[Value], en: bool) -> Vec<Hoja> {
    let di = |es: &str, ingles: &str| (if en { ingles } else { es }).to_string();
    let mut hojas = vec![];
    for (i, a) in v.iter().enumerate() {
        let nombre = |es: &str, ingles: &str| if v.len() > 1 { format!("{} {}", di(es, ingles), i + 1) } else { di(es, ingles) };
        let mut t = vec![vec![di("Columna", "Column"), di("Comparados", "Compared"), di("Coinciden", "Agree"), "%".into(), di("Coeficiente", "Coefficient")]];
        for c in a["columnas"].as_array().into_iter().flatten() {
            t.push(vec![c["nombre"].as_str().unwrap_or("").into(), n(c, "comparadas").to_string(), n(c, "iguales").to_string(), por_ciento(c), coeficiente(c, en).unwrap_or_default()]);
        }
        t.push(vec![di("Todas", "All"), n(a, "comparadas").to_string(), n(a, "iguales").to_string(), por_ciento(a), String::new()]);
        t.push(vec![]);
        t.push(vec![format!("{}: {}", di("Segunda persona", "Second person"), a["revisor"].as_str().unwrap_or(""))]);
        t.push(vec![frase(a, en)]);
        hojas.push(Hoja { nombre: nombre("Acuerdo", "Agreement"), filas: t, numeros: vec![1, 2, 3], anchos: vec![44, 12, 12, 8, 34] });
        hojas.push(Hoja { nombre: nombre("Dos extracciones", "Two extractions"), filas: std::iter::once(cabecera(en)).chain(filas(a, en, true)).collect(), numeros: vec![3, 6], anchos: vec![26, 24, 34, 9, 16, 34, 9, 11, 34, 24, 20, 34] });
    }
    hojas
}

/// Para el paquete reproducible, sin nombres: para repetir la revisión no hace falta saber quién era quién.
pub fn csv(a: &Value, en: bool) -> String {
    let mut s = formatos::csv(&cabecera(en)) + "\n";
    for f in filas(a, en, false) {
        s += &(formatos::csv(&f) + "\n");
    }
    s
}
