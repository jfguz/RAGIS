//! La matriz como tabla: CSV, Excel, Word, Markdown y lo que pide `metafor`, con su guion.
use crate::word::{literal, Bloque, Parrafo, Tabla, Titulo};
use crate::xlsx::Hoja;
use crate::{formatos, matriz};
use serde_json::Value;

mod r;
pub use r::{guion, guion_r};

/// Cada fila con su cita corta; dos que se llamarían igual se distinguen («Lee, 2021a»).
pub(super) fn con_cita(m: &Value) -> Vec<(String, &Value)> {
    let filas: Vec<&Value> = m["filas"].as_array().into_iter().flatten().collect();
    let refs: Vec<formatos::Referencia> =
        filas.iter().map(|f| formatos::Referencia { autores: f["autores"].as_str().unwrap_or("").into(), anio: f["anio"].as_i64(), titulo: f["titulo"].as_str().unwrap_or("").into(), ..Default::default() }).collect();
    formatos::citas_distintas(&refs).into_iter().zip(filas).collect()
}

fn columnas(m: &Value) -> Vec<(&str, &str)> {
    m["columnas"].as_array().into_iter().flatten().map(|c| (c["id"].as_str().unwrap_or(""), c["nombre"].as_str().unwrap_or(""))).collect()
}

fn cabeza(en: bool) -> [&'static str; 4] {
    if en { ["Study", "Title", "Year", "DOI"] } else { ["Estudio", "Título", "Año", "DOI"] }
}

fn estado(c: &Value, en: bool) -> &'static str {
    let (es, ingles) = match c["estado"].as_str() {
        Some("comprobada") => ("comprobada", "checked"),
        Some("revisar") => ("por revisar", "to review"),
        Some("no_consta") => ("no consta", "not stated"),
        Some("corregida") => ("corregida", "corrected"),
        _ => ("sin hacer", "not done"),
    };
    if en { ingles } else { es }
}

/// El valor de una celda para leerlo: con su página, y avisando si está por revisar.
fn a_la_vista(c: &Value, en: bool, con_pagina: bool) -> String {
    let v = c["valor"].as_str().unwrap_or("");
    match (c["estado"].as_str(), c["pagina"].as_i64()) {
        (Some("revisar"), _) => format!("{v} ({})", if en { "to review" } else { "por revisar" }),
        (Some("no_consta") | None, _) => "—".into(),
        // sin espacio que se pueda partir: «(p.» y su número van en la misma línea
        (_, Some(p)) if con_pagina => format!("{v} (p.\u{a0}{p})"),
        _ => v.into(),
    }
}

/// Dos hojas: la matriz para leerla, y cada celda con la frase y la página de donde sale.
pub fn hojas(m: &Value, en: bool) -> Vec<Hoja> {
    let cols = columnas(m);
    let di = |es: &str, ingles: &str| (if en { ingles } else { es }).to_string();
    let mut tabla = vec![cabeza(en).iter().map(|x| x.to_string()).chain(cols.iter().map(|c| c.1.to_string())).collect::<Vec<_>>()];
    let mut citas = vec![vec![cabeza(en)[0].to_string(), di("Columna", "Column"), di("Valor", "Value"), di("Frase del artículo", "Sentence in the article"), di("Página", "Page"), di("Estado", "Status")]];
    for (corta, f) in con_cita(m) {
        let t = |k: &str| f[k].as_str().unwrap_or("").to_string();
        tabla.push([corta.clone(), t("titulo"), f["anio"].as_i64().map(|a| a.to_string()).unwrap_or_default(), t("doi")].into_iter().chain(cols.iter().map(|(id, _)| a_la_vista(&f["celdas"][*id], en, false))).collect());
        for (id, n) in &cols {
            let c = &f["celdas"][*id];
            let x = |k: &str| c[k].as_str().unwrap_or("").to_string();
            citas.push(vec![corta.clone(), n.to_string(), x("valor"), x("cita"), c["pagina"].as_i64().map(|p| p.to_string()).unwrap_or_default(), estado(c, en).into()]);
        }
    }
    // lo que se corrigió a mano, con lo que decía antes: quien revise la extracción lo necesita
    let mut cambios = vec![vec![cabeza(en)[0].to_string(), di("Columna", "Column"), di("Decía", "It said"), di("Frase del artículo", "Sentence in the article"), di("Página", "Page"), di("Estado", "Status"), di("Hasta", "Until"), di("Quién lo cambió", "Changed by")]];
    for (corta, f) in con_cita(m) {
        for (id, n) in &cols {
            for a in f["celdas"][*id]["antes"].as_array().into_iter().flatten() {
                let x = |k: &str| a[k].as_str().unwrap_or("").to_string();
                cambios.push(vec![corta.clone(), n.to_string(), x("valor"), x("cita"), a["pagina"].as_i64().map(|p| p.to_string()).unwrap_or_default(), estado(a, en).into(), crate::util::fecha(a["hasta"].as_i64().unwrap_or(0)), x("quien")]);
            }
        }
    }
    let mut v = vec![
        Hoja { nombre: di("Matriz", "Matrix"), filas: tabla, numeros: vec![2], anchos: vec![26, 44, 8, 26, 30] },
        Hoja { nombre: di("Citas", "Quotes"), filas: citas, numeros: vec![4], anchos: vec![26, 24, 36, 80, 9, 14] },
    ];
    if cambios.len() > 1 {
        v.push(Hoja { nombre: di("Cambios", "Changes"), filas: cambios, numeros: vec![4], anchos: vec![26, 24, 36, 80, 9, 14, 12, 20] });
    }
    v
}

/// La matriz para el manuscrito. Con muchas columnas sale en varias tablas, cada una con el estudio delante.
pub fn documento(m: &Value, en: bool) -> Vec<Bloque> {
    let cols = columnas(m);
    let mut b = vec![Titulo(1, literal(m["nombre"].as_str().unwrap_or("")))];
    for trozo in cols.chunks(6) {
        let mut t = vec![std::iter::once(cabeza(en)[0].to_string()).chain(trozo.iter().map(|c| literal(c.1))).collect::<Vec<_>>()];
        for (corta, f) in con_cita(m) {
            t.push(std::iter::once(literal(&corta)).chain(trozo.iter().map(|(id, _)| literal(&a_la_vista(&f["celdas"][*id], en, true)))).collect());
        }
        b.push(Tabla(t));
    }
    b.push(Parrafo((if en { "Between brackets, the page of the article. «—»: the article does not say it, or it has not been looked for. «To review»: nobody has confirmed it yet." } else { "Entre paréntesis, la página del artículo. «—»: el artículo no lo dice o no se ha buscado. «Por revisar»: aún no lo ha confirmado nadie." }).into()));
    b
}

/// Una fila por documento; por cada columna, su valor, su cita, su página y su estado.
pub fn tabla_csv(m: &Value, en: bool) -> String {
    let cols = columnas(m);
    let mut cab: Vec<String> = cabeza(en).map(String::from).to_vec();
    let (cita, pagina, como) = if en { ("quote", "page", "status") } else { ("cita", "página", "estado") };
    for (_, n) in &cols {
        cab.extend([n.to_string(), format!("{n}: {cita}"), format!("{n}: {pagina}"), format!("{n}: {como}")]);
    }
    let mut s = formatos::csv(&cab) + "\n";
    for (corta, f) in con_cita(m) {
        let mut v = vec![corta.clone(), f["titulo"].as_str().unwrap_or("").into(), f["anio"].as_i64().map(|a| a.to_string()).unwrap_or_default(), f["doi"].as_str().unwrap_or("").into()];
        for (id, _) in &cols {
            let c = &f["celdas"][*id];
            v.extend([
                c["valor"].as_str().unwrap_or("").into(),
                c["cita"].as_str().unwrap_or("").into(),
                c["pagina"].as_i64().map(|p| p.to_string()).unwrap_or_default(),
                estado(c, en).to_string(),
            ]);
        }
        s += &(formatos::csv(&v) + "\n");
    }
    s
}

pub fn tabla_md(m: &Value, en: bool) -> String {
    let limpio = |t: &str| t.replace('|', "\\|").replace('\n', " ");
    let cols = columnas(m);
    let mut s = format!("# {}\n\n| {} | {} |\n|{}\n", m["nombre"].as_str().unwrap_or(""), cabeza(en)[0], cols.iter().map(|c| limpio(c.1)).collect::<Vec<_>>().join(" | "), "---|".repeat(cols.len() + 1));
    for (corta, f) in con_cita(m) {
        let celdas: Vec<String> = cols.iter().map(|(id, _)| limpio(&a_la_vista(&f["celdas"][*id], en, true))).collect();
        s += &format!("| {} | {} |\n", limpio(&corta), celdas.join(" | "));
    }
    s
}

/// Tamaños de efecto listos para `metafor`: r → (ri, ni); OR/RR/HR con intervalo → (yi en logaritmo, sei). Al final, el valor y
/// los límites tal como los da el artículo: de ahí los calcula el guion de R, sin el redondeo de yi y sei.
pub fn tabla_metafor(m: &Value) -> String {
    let mut s = String::from("estudio,anio,medida,ri,ni,yi,sei,diseno,efecto_original,pagina,estado,valor,li,ls\n");
    for (corta, f) in con_cita(m) {
        let c = &f["celdas"];
        let efecto = c["efecto"]["valor"].as_str().unwrap_or("");
        if efecto.is_empty() {
            continue;
        }
        let n = matriz::primer_numero(c["n"]["valor"].as_str().unwrap_or(""));
        let e = matriz::efecto(efecto);
        let entero = |x: Option<f64>| x.map(|x| x.to_string()).unwrap_or_default();
        let t = |x: Option<f64>| x.map(|x| format!("{:.4}", x).trim_end_matches('0').trim_end_matches('.').to_string()).unwrap_or_default();
        let fila = [
            corta.clone(),
            f["anio"].as_i64().map(|a| a.to_string()).unwrap_or_default(),
            e.medida.clone(),
            t(e.r),
            n.map(|n| format!("{n:.0}")).unwrap_or_default(),
            t(e.yi),
            t(e.sei),
            c["diseno"]["valor"].as_str().unwrap_or("").into(),
            efecto.into(),
            c["efecto"]["pagina"].as_i64().map(|p| p.to_string()).unwrap_or_default(),
            c["efecto"]["estado"].as_str().unwrap_or("").into(),
            entero(e.valor),
            entero(e.intervalo.map(|x| x.0)),
            entero(e.intervalo.map(|x| x.1)),
        ];
        // los números negativos no son fórmulas: aquí no se les pone el apóstrofo de protección
        s += &(fila.iter().map(|x| if x.parse::<f64>().is_ok() { x.clone() } else { formatos::csv(std::slice::from_ref(x)) }).collect::<Vec<_>>().join(",") + "\n");
    }
    s
}

#[cfg(test)]
mod pruebas {
    use super::*;
    use serde_json::json;

    #[test]
    fn exportaciones() {
        let celda = |v: &str, e: &str| json!({"valor": v, "cita": "una cita", "pagina": 4, "estado": e});
        let m = json!({"nombre": "Sentido", "columnas": [{"id": "n", "nombre": "n"}, {"id": "efecto", "nombre": "Tamaño del efecto"}],
            "filas": [
                {"id": 1, "titulo": "Uno", "autores": "Steger, Michael F.; Frazier, P.", "anio": 2006, "doi": "10.1/a", "celdas": {"n": celda("1.240 adultos", "comprobada"), "efecto": celda("r = −.45, p < .001", "comprobada")}},
                {"id": 2, "titulo": "Dos | raro", "autores": "Wong, P.", "anio": 2012, "doi": "", "celdas": {"n": celda("300", "revisar"), "efecto": celda("OR = 0.71 [0.58, 0.87]", "corregida")}},
                {"id": 3, "titulo": "Tres", "autores": "", "anio": null, "doi": "", "celdas": {}}]});
        let c = tabla_csv(&m, false);
        assert!(c.lines().count() == 4 && c.contains("comprobada") && c.contains("sin hacer"), "{c}");
        assert!(tabla_csv(&m, true).starts_with("Study,Title,Year,DOI,n,n: quote,n: page,n: status"));
        let h = hojas(&m, false);
        assert_eq!((h[0].filas[1][2].as_str(), h[0].filas[1][4].as_str(), h[0].filas[2][4].as_str(), h[0].filas[3][4].as_str()), ("2006", "1.240 adultos", "300 (por revisar)", "—"));
        assert_eq!((h[1].filas.len(), h[1].filas[1][3].as_str(), h[1].filas[1][4].as_str(), hojas(&m, true)[1].filas[1][5].as_str()), (7, "una cita", "4", "checked"));
        let b = documento(&m, false);
        assert!(matches!(&b[1], Tabla(t) if t[1][1] == "1.240 adultos (p.\u{a0}4)" && t.len() == 4), "{b:?}");
        let md = tabla_md(&m, false);
        assert!(md.contains("(p.\u{a0}4)") && md.contains("(por revisar)") && md.contains("| — | — |"), "{md}");
        let r = tabla_metafor(&m);
        assert_eq!(r.lines().count(), 3, "{r}");
        // dos «Lee, 2021» no se llaman igual en ninguna salida
        let lee = |t: &str| json!({"titulo": t, "autores": "Lee, K.", "anio": 2021, "doi": "", "celdas": {}});
        let dos = json!({"nombre": "Dos", "columnas": [{"id": "n", "nombre": "n"}], "filas": [lee("Beta"), lee("Alfa")]});
        assert!(tabla_md(&dos, false).contains("| Lee, 2021b | — |\n| Lee, 2021a |") && hojas(&dos, false)[0].filas[2][0] == "Lee, 2021a", "{}", tabla_md(&dos, false));
        assert!(r.contains(",r,-0.45,1240,"), "{r}");
        assert!(r.lines().nth(2).unwrap().contains(",OR,,300,-0.3425,0.1034,"), "{r}");
        assert!(guion_r("Sentido").contains("Sentido-metafor.csv"));
    }
}
