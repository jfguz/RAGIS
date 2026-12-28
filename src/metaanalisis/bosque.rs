//! El gráfico de bosque. Con grupos, cada uno lleva su cabecera, sus estudios y su media, y debajo va la de todos.
use super::graficos::{cifra, en, inv, marcas, nombre, por_ciento};
use super::*;
use crate::formatos::{esc, figura};

const IZQ: f64 = 230.0;
const GRAF: f64 = 330.0;
const DER: f64 = 210.0;
const FILA: f64 = 24.0;
const ARRIBA: f64 = 58.0;

enum Fila<'a> {
    Hueco,
    Titulo(String),
    Estudio(usize),
    Media(String, &'a Combinado, &'static str),
    Prediccion(f64, f64),
}

fn filas<'a>(r: &'a Resultado, ingles: bool) -> Vec<Fila<'a>> {
    let mut v = vec![];
    match &r.subgrupos {
        None => v.extend((0..r.estudios.len()).map(Fila::Estudio)),
        Some(s) => {
            for g in &s.grupos {
                v.push(Fila::Titulo(g.nombre.clone()));
                v.extend(g.cuales.iter().map(|&i| Fila::Estudio(i)));
                // con un solo estudio, su media es él mismo
                if g.k > 1 {
                    v.push(Fila::Media(en(ingles, "Media del grupo", "Group mean").into(), &g.efecto, "#d98c2b"));
                }
            }
            if !s.sin_grupo.is_empty() {
                v.push(Fila::Titulo(en(ingles, "Sin grupo", "No group").into()));
                v.extend(s.sin_grupo.iter().map(|&i| Fila::Estudio(i)));
            }
            v.push(Fila::Hueco);
        }
    }
    v.push(Fila::Media(en(ingles, "Efecto común", "Common effect").into(), &r.fijo, "#888"));
    v.push(Fila::Media(en(ingles, "Efectos aleatorios", "Random effects").into(), &r.aleatorio, "#c0392b"));
    v.extend(r.prediccion.map(|(a, b)| Fila::Prediccion(a, b)));
    v
}

/// Los límites del eje, en la escala de análisis.
fn limites(r: &Resultado) -> (f64, f64) {
    let (mut lo, mut hi) = (f64::MAX, f64::MIN);
    for e in &r.estudios {
        let (y, s) = (e["y"].as_f64().unwrap_or(0.0), e["v"].as_f64().unwrap_or(0.0).sqrt());
        lo = lo.min(y - Z95 * s);
        hi = hi.max(y + Z95 * s);
    }
    for (li, ls) in [Some((r.aleatorio.li, r.aleatorio.ls)), r.prediccion].into_iter().flatten() {
        // un intervalo desmedido (dos estudios) no puede aplastar los demás
        let tope = 1.5 * (hi - lo);
        (lo, hi) = (lo.min(inv(&r.medida, li).max(lo - tope)), hi.max(inv(&r.medida, ls).min(hi + tope)));
    }
    (lo, hi) = (lo.min(0.0), hi.max(0.0));
    let margen = (hi - lo) * 0.08 + 1e-9;
    (lo - margen, hi + margen)
}

/// Qué significa caer a cada lado de la línea sin efecto. Qué lado es «mejor» depende de lo que se mida, y eso no se supone.
fn lados(medida: &str, ingles: bool) -> Option<(&'static str, &'static str)> {
    Some(match medida {
        "r" => (en(ingles, "relación inversa", "inverse relationship"), en(ingles, "relación directa", "direct relationship")),
        "smd" | "md" => (en(ingles, "más alto en el grupo 2", "higher in group 2"), en(ingles, "más alto en el grupo 1", "higher in group 1")),
        "or" | "rr" | "hr" => (en(ingles, "más casos en el grupo 2", "more events in group 2"), en(ingles, "más casos en el grupo 1", "more events in group 1")),
        _ => return None,
    })
}

/// Gráfico de bosque (forest plot) en SVG.
pub fn bosque_svg(r: &Resultado, titulo: &str, ingles: bool) -> String {
    let filas = filas(r, ingles);
    let ancho = IZQ + GRAF + DER;
    let y_fin = ARRIBA + filas.len() as f64 * FILA + 6.0;
    let entre_grupos = r.subgrupos.as_ref();
    let hacia = lados(&r.medida, ingles);
    let baja = if hacia.is_some() { 18.0 } else { 0.0 };
    let alto = y_fin + baja + if entre_grupos.is_some() { 72.0 } else { 54.0 };
    let (lo, hi) = limites(r);
    let x = |v: f64| IZQ + (v - lo) / (hi - lo) * GRAF;
    let dentro = |v: f64| x(inv(&r.medida, v).clamp(lo, hi));
    let sep = en(ingles, ";", ",");
    let rango = |li: f64, ls: f64| format!("[{}{sep} {}]", cifra(li, 2, ingles), cifra(ls, 2, ingles));
    let derecha = IZQ + GRAF + 12.0;
    let mut s = format!(
        "<svg xmlns=\"http://www.w3.org/2000/svg\" viewBox=\"0 0 {ancho} {alto}\" width=\"{ancho}\" height=\"{alto}\" font-family=\"Helvetica, Arial, sans-serif\" font-size=\"12\">\
         <rect width=\"100%\" height=\"100%\" fill=\"#fff\"/>\
         <text x=\"12\" y=\"22\" font-size=\"15\" font-weight=\"bold\">{}</text>\
         <text x=\"12\" y=\"46\" font-weight=\"bold\">{}</text><text x=\"{derecha}\" y=\"46\" font-weight=\"bold\">{} {}</text><text x=\"{}\" y=\"46\" font-weight=\"bold\" text-anchor=\"end\">{}</text>\
         <line x1=\"{c}\" y1=\"{}\" x2=\"{c}\" y2=\"{y_fin}\" stroke=\"#888\" stroke-dasharray=\"4 3\"/>",
        esc(if titulo.is_empty() { en(ingles, "Gráfico de bosque", "Forest plot") } else { titulo }),
        en(ingles, "Estudio", "Study"),
        nombre(&r.medida, ingles),
        en(ingles, "[IC 95 %]", "[95% CI]"),
        ancho - 12.0,
        en(ingles, "Peso", "Weight"),
        ARRIBA - 6.0,
        c = x(0.0)
    );
    let pmax = r.estudios.iter().map(|e| e["peso_aleatorio"].as_f64().unwrap_or(0.0)).fold(0.0, f64::max).max(1e-9);
    let sangria = if entre_grupos.is_some() { 24.0 } else { 12.0 };
    for (i, fila) in filas.iter().enumerate() {
        let cy = ARRIBA + i as f64 * FILA + 10.0;
        let t = cy + 4.0;
        match fila {
            Fila::Hueco => {}
            Fila::Titulo(g) => s.push_str(&format!("<text x=\"12\" y=\"{t}\" font-weight=\"bold\">{}</text>", esc(&g.chars().take(34).collect::<String>()))),
            Fila::Estudio(i) => {
                let e = &r.estudios[*i];
                let de = |k: &str| e[k].as_f64().unwrap_or(0.0);
                let (yv, sd, peso) = (de("y"), de("v").sqrt(), de("peso_aleatorio"));
                let lado = 5.0 + 9.0 * (peso / pmax).sqrt();
                s.push_str(&format!(
                    "<text x=\"{sangria}\" y=\"{t}\">{}</text><line x1=\"{}\" y1=\"{cy}\" x2=\"{}\" y2=\"{cy}\" stroke=\"#222\"/>\
                     <rect x=\"{}\" y=\"{}\" width=\"{lado}\" height=\"{lado}\" fill=\"#2b5fab\"/>\
                     <text x=\"{derecha}\" y=\"{t}\">{} {}</text><text x=\"{}\" y=\"{t}\" text-anchor=\"end\">{}</text>",
                    esc(&e["nombre"].as_str().unwrap_or("").chars().take(34).collect::<String>()),
                    x(yv - Z95 * sd),
                    x(yv + Z95 * sd),
                    x(yv) - lado / 2.0,
                    cy - lado / 2.0,
                    cifra(de("estimacion"), 2, ingles),
                    rango(de("li"), de("ls")),
                    ancho - 12.0,
                    por_ciento(peso, 1, ingles)
                ));
            }
            Fila::Media(etiqueta, c, color) => s.push_str(&format!(
                "<polygon points=\"{},{cy} {m},{} {},{cy} {m},{}\" fill=\"{color}\"/><text x=\"{}\" y=\"{t}\" font-weight=\"bold\">{}</text>\
                 <text x=\"{derecha}\" y=\"{t}\" font-weight=\"bold\">{} {}</text>",
                dentro(c.li),
                cy - 7.0,
                dentro(c.ls),
                cy + 7.0,
                if *color == "#d98c2b" { sangria } else { 12.0 },
                esc(etiqueta),
                cifra(c.estimacion, 2, ingles),
                rango(c.li, c.ls),
                m = dentro(c.estimacion)
            )),
            Fila::Prediccion(a, b) => s.push_str(&format!(
                "<text x=\"12\" y=\"{t}\">{}</text><line x1=\"{}\" y1=\"{cy}\" x2=\"{}\" y2=\"{cy}\" stroke=\"#c0392b\" stroke-width=\"2\" stroke-dasharray=\"6 3\"/><text x=\"{derecha}\" y=\"{t}\">{}</text>",
                en(ingles, "Intervalo de predicción", "Prediction interval"),
                dentro(*a),
                dentro(*b),
                rango(*a, *b)
            )),
        }
    }
    s.push_str(&format!("<line x1=\"{IZQ}\" y1=\"{y_fin}\" x2=\"{}\" y2=\"{y_fin}\" stroke=\"#222\"/>", IZQ + GRAF));
    for (v, texto) in marcas(&r.medida, lo, hi, ingles) {
        s.push_str(&format!("<line x1=\"{0}\" y1=\"{y_fin}\" x2=\"{0}\" y2=\"{1}\" stroke=\"#222\"/><text x=\"{0}\" y=\"{2}\" text-anchor=\"middle\">{texto}</text>", x(v), y_fin + 5.0, y_fin + 18.0));
    }
    if let Some((menos, mas)) = hacia {
        let (c, y) = (x(0.0), y_fin + 36.0);
        s.push_str(&format!("<text x=\"{}\" y=\"{y}\" font-size=\"11\" fill=\"#444\" text-anchor=\"end\">← {menos}</text><text x=\"{}\" y=\"{y}\" font-size=\"11\" fill=\"#444\">{mas} →</text>", c - 8.0, c + 8.0));
    }
    let y_fin = y_fin + baja;
    let p = |p: f64| p_escrita(p, ingles);
    let gl = en(ingles, "gl", "df");
    s.push_str(&format!(
        "<text x=\"12\" y=\"{}\" fill=\"#444\">{}: Q = {}, {gl} = {}, p {}; I² = {}; τ² = {}. {}</text>",
        y_fin + 40.0,
        en(ingles, "Heterogeneidad", "Heterogeneity"),
        cifra(r.q, 2, ingles),
        r.gl,
        esc(&p(r.p_q)),
        por_ciento(r.i2, 0, ingles),
        cifra(r.tau2, 3, ingles),
        r.metodo.nombre()
    ));
    if let Some(g) = entre_grupos {
        s.push_str(&format!("<text x=\"12\" y=\"{}\" fill=\"#444\">{}: Q = {}, {gl} = {}, p {}</text>", y_fin + 58.0, en(ingles, "Diferencia entre grupos", "Difference between groups"), cifra(g.q, 2, ingles), g.gl, esc(&p(g.p))));
    }
    s.push_str("</svg>");
    // lo mismo que se lee en la figura, en el mismo orden
    let mut dice = format!("{} · {} {}. ", if r.k == 1 { en(ingles, "1 estudio", "1 study").into() } else { format!("{} {}", r.k, en(ingles, "estudios", "studies")) }, nombre(&r.medida, ingles), en(ingles, "[IC 95 %]", "[95% CI]"));
    for f in &filas {
        dice += &match f {
            Fila::Hueco => String::new(),
            Fila::Titulo(g) => format!("{g}: "),
            Fila::Estudio(i) => {
                let e = &r.estudios[*i];
                let de = |k: &str| e[k].as_f64().unwrap_or(0.0);
                format!("{}: {} {}, {} {}. ", e["nombre"].as_str().unwrap_or(""), cifra(de("estimacion"), 2, ingles), rango(de("li"), de("ls")), en(ingles, "peso", "weight"), por_ciento(de("peso_aleatorio"), 1, ingles))
            }
            Fila::Media(etiqueta, c, _) => format!("{etiqueta}: {} {}. ", cifra(c.estimacion, 2, ingles), rango(c.li, c.ls)),
            Fila::Prediccion(a, b) => format!("{}: {}. ", en(ingles, "Intervalo de predicción", "Prediction interval"), rango(*a, *b)),
        };
    }
    dice += &format!("I² = {}; τ² = {}.", por_ciento(r.i2, 0, ingles), cifra(r.tau2, 3, ingles));
    figura(s, if titulo.is_empty() { en(ingles, "Gráfico de bosque", "Forest plot") } else { titulo }, &dice)
}
