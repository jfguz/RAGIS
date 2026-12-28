//! Lo propio de cada obra (notas, subrayados, lectura, favorito y etiquetas) para llevárselo: en Markdown, en una tabla CSV o
//! dentro de RIS (un N1 por cada cosa) y de BibTeX (`annote`, que los estilos no imprimen; `note` sí saldría en la bibliografía).
//! Todo se puede volver a traer: cada trozo lleva una marca que dice qué es.
use super::*;
use serde_json::{json, Value};

#[derive(Default, Debug, Clone, PartialEq)]
pub struct Apuntes {
    pub notas: String,
    /// '' | por_leer | leyendo | leido | citado
    pub lectura: String,
    pub favorito: bool,
    pub etiquetas: String,
    pub subrayados: Vec<Subrayado>,
}

#[derive(Default, Debug, Clone, PartialEq)]
pub struct Subrayado {
    pub pagina: Option<i64>,
    pub texto: String,
    pub nota: String,
}

impl Apuntes {
    pub fn hay(&self) -> bool {
        *self != Apuntes::default()
    }
}

/// (clave, español, inglés)
const LECTURAS: [(&str, &str, &str); 4] = [("por_leer", "por leer", "to read"), ("leyendo", "leyendo", "reading"), ("leido", "leído", "read"), ("citado", "citado", "cited")];

fn lectura(k: &str, en: bool) -> &'static str {
    LECTURAS.iter().find(|x| x.0 == k).map_or("", |x| if en { x.2 } else { x.1 })
}
fn de_lectura(t: &str) -> String {
    let t = t.trim().to_lowercase();
    LECTURAS.iter().find(|x| t == x.0 || t == x.1 || t == x.2).map(|x| x.0.to_string()).unwrap_or_default()
}

// ---------------------------------------------------------------- RIS y BibTeX

const MARCA: &str = "[RAGIS]";
/// Lo que va detrás de la marca: en español y en inglés.
const QUE: [(&str, &str); 4] = [("Estado", "Status"), ("Notas", "Notes"), ("Subrayado", "Highlight"), ("Nota del subrayado", "Note on the highlight")];

/// En un campo de una sola línea, los saltos van como «¶»; el «¶» que ya hubiera, doble.
fn en_linea(t: &str) -> String {
    t.trim().replace(MARCA, "(RAGIS)").replace('¶', "¶¶").replace("\r\n", "\n").replace('\n', " ¶ ")
}
fn con_saltos(t: &str) -> String {
    t.replace("¶¶", "\u{1}").split('¶').map(|l| l.strip_prefix(' ').unwrap_or(l)).map(|l| l.strip_suffix(' ').unwrap_or(l)).collect::<Vec<_>>().join("\n").replace('\u{1}', "¶").trim().to_string()
}

/// Cada cosa en su trozo: «[RAGIS] Subrayado, p. 12: …».
pub(super) fn en_trozos(a: &Apuntes, en: bool) -> Vec<String> {
    let di = |i: usize| if en { QUE[i].1 } else { QUE[i].0 };
    let mut v = vec![];
    let estado: Vec<String> = [
        lectura(&a.lectura, en).to_string(),
        if a.favorito { if en { "favourite" } else { "favorito" }.into() } else { String::new() },
        if a.etiquetas.is_empty() { String::new() } else { format!("{}: {}", if en { "tags" } else { "etiquetas" }, en_linea(&a.etiquetas)) },
    ].into_iter().filter(|x| !x.is_empty()).collect();
    if !estado.is_empty() {
        v.push(format!("{MARCA} {}: {}", di(0), estado.join(" · ")));
    }
    if !a.notas.trim().is_empty() {
        v.push(format!("{MARCA} {}: {}", di(1), en_linea(&a.notas)));
    }
    for s in &a.subrayados {
        let pagina = s.pagina.map(|p| format!(", p. {p}")).unwrap_or_default();
        v.push(format!("{MARCA} {}{pagina}: {}", di(2), en_linea(&s.texto)));
        if !s.nota.trim().is_empty() {
            v.push(format!("{MARCA} {}: {}", di(3), en_linea(&s.nota)));
        }
    }
    v
}

/// Los trozos, vengan sueltos o seguidos en un solo campo. Una nota de otro programa no lleva la marca y no se toca.
pub(super) fn de_trozos(t: &str) -> Apuntes {
    let mut a = Apuntes::default();
    for trozo in t.split(MARCA).skip(1) {
        let Some((que, dice)) = trozo.trim().split_once(": ") else { continue };
        let (que, pagina) = que.split_once(", p. ").map_or((que, None), |(q, p)| (q, p.trim().parse().ok()));
        match QUE.iter().position(|(es, en)| que == *es || que == *en) {
            Some(0) => {
                let mut resto = dice.trim();
                while !resto.is_empty() {
                    if let Some(e) = resto.strip_prefix("etiquetas: ").or_else(|| resto.strip_prefix("tags: ")) {
                        a.etiquetas = con_saltos(e);
                        break;
                    }
                    let (uno, otro) = resto.split_once(" · ").unwrap_or((resto, ""));
                    if matches!(uno, "favorito" | "favourite") { a.favorito = true } else { a.lectura = de_lectura(uno) }
                    resto = otro;
                }
            }
            Some(1) => a.notas = con_saltos(dice),
            Some(2) => a.subrayados.push(Subrayado { pagina, texto: con_saltos(dice), nota: String::new() }),
            Some(3) => if let Some(s) = a.subrayados.last_mut() { s.nota = con_saltos(dice) },
            _ => {}
        }
    }
    a
}

// ---------------------------------------------------------------- Markdown

const INICIO: &str = "<!-- ragis:apuntes";
const FIN: &str = "<!-- /ragis -->";

pub fn es_markdown(t: &str) -> bool {
    t.trim_start_matches('\u{feff}').trim_start().starts_with(INICIO)
}

/// Un comentario no se ve al leer el archivo. Nada de dentro puede cerrarlo.
fn comentario(que: &str, v: Option<Value>) -> String {
    format!("<!-- ragis:{que}{} -->\n", v.map(|v| format!(" {}", v.to_string().replace('<', "\\u003c").replace('>', "\\u003e"))).unwrap_or_default())
}
fn sin_fin(t: &str) -> String {
    t.trim().replace("<!-- /ragis", "<!-- / ragis").replace("<!-- ragis:", "<!-- ragis :")
}

pub fn en_markdown(refs: &[Referencia], en: bool) -> String {
    let di = |es: &'static str, ing: &'static str| if en { ing } else { es };
    let mut s = format!("{INICIO} 1 -->\n# {}\n\n{}\n", di("Mis notas y subrayados", "My notes and highlights"), di("Puedes corregir el texto de las notas y volver a traer este archivo a RAGIS: no se repite lo que ya esté.", "You can edit the text of the notes and load this file back into RAGIS: what is already there is not repeated."));
    for r in refs.iter().filter(|r| r.apuntes.hay()) {
        let a = &r.apuntes;
        let ficha = Referencia { resumen: String::new(), etiquetas: String::new(), ..r.clone() };
        s += "\n";
        s += &comentario("ficha", Some(json!({"obra": ficha, "lectura": a.lectura, "favorito": a.favorito, "etiquetas": a.etiquetas})));
        s += &format!("## {}\n\n", r.titulo.split_whitespace().collect::<Vec<_>>().join(" "));
        s += &format!("{}\n\n", apa_con(r, en, false, "").0);
        let estado: Vec<String> = [
            Some(lectura(&a.lectura, en)).filter(|x| !x.is_empty()).map(|x| format!("**{}:** {x}", di("Lectura", "Reading"))),
            a.favorito.then(|| format!("**{}**", di("Favorito", "Favourite"))),
            Some(&a.etiquetas).filter(|x| !x.is_empty()).map(|x| format!("**{}:** {x}", di("Etiquetas", "Tags"))),
        ].into_iter().flatten().collect();
        if !estado.is_empty() {
            s += &format!("{}\n\n", estado.join(" · "));
        }
        if !a.notas.trim().is_empty() {
            s += &format!("### {}\n\n{}{}\n{FIN}\n\n", di("Notas", "Notes"), comentario("notas", None), sin_fin(&a.notas));
        }
        if !a.subrayados.is_empty() {
            s += &format!("### {}\n\n", di("Subrayados", "Highlights"));
        }
        for x in &a.subrayados {
            let cita: Vec<String> = sin_fin(&x.texto).lines().map(|l| if l.is_empty() { ">".into() } else { format!("> {l}") }).collect();
            s += &format!("{}{}\n{FIN}\n\n", comentario("subrayado", Some(json!({"pagina": x.pagina}))), cita.join("\n"));
            if let Some(p) = x.pagina {
                s += &format!("{} {p}\n\n", di("Página", "Page"));
            }
            if !x.nota.trim().is_empty() {
                s += &format!("{}{}\n{FIN}\n\n", comentario("nota", None), sin_fin(&x.nota));
            }
        }
    }
    s
}

pub(super) fn de_markdown(t: &str) -> Vec<Referencia> {
    let mut v: Vec<Referencia> = vec![];
    let mut lineas = t.lines();
    while let Some(l) = lineas.next() {
        let Some(m) = l.trim().strip_prefix("<!-- ragis:").and_then(|x| x.strip_suffix("-->")) else { continue };
        let (que, datos) = m.trim().split_once(' ').unwrap_or((m.trim(), ""));
        let datos: Value = serde_json::from_str(datos).unwrap_or(Value::Null);
        if que == "ficha" {
            let mut r: Referencia = serde_json::from_value(datos["obra"].clone()).unwrap_or_default();
            r.apuntes = Apuntes { lectura: de_lectura(datos["lectura"].as_str().unwrap_or("")), favorito: datos["favorito"] == true, etiquetas: datos["etiquetas"].as_str().unwrap_or("").into(), ..Default::default() };
            v.push(r);
            continue;
        }
        let (Some(r), true) = (v.last_mut(), matches!(que, "notas" | "subrayado" | "nota")) else { continue };
        let dentro: Vec<&str> = lineas.by_ref().take_while(|l| l.trim() != FIN).collect();
        match que {
            "notas" => r.apuntes.notas = dentro.join("\n").trim().into(),
            "subrayado" => {
                let texto = dentro.iter().map(|l| l.strip_prefix("> ").or_else(|| l.strip_prefix('>')).unwrap_or(l)).collect::<Vec<_>>().join("\n");
                r.apuntes.subrayados.push(Subrayado { pagina: datos["pagina"].as_i64(), texto: texto.trim().into(), nota: String::new() });
            }
            _ => if let Some(s) = r.apuntes.subrayados.last_mut() { s.nota = dentro.join("\n").trim().into() },
        }
    }
    v
}

// ---------------------------------------------------------------- CSV

/// Una fila con las notas de cada obra y otra por subrayado. La primera columna dice qué es y de dónde viene la tabla.
const COLUMNAS: [(&str, &str); 15] = [
    ("RAGIS", "RAGIS"), ("título", "title"), ("autores", "authors"), ("año", "year"), ("publicado en", "published in"), ("tipo", "type"), ("DOI", "DOI"), ("identificador", "identifier"),
    ("clave", "key"), ("lectura", "reading"), ("favorito", "favourite"), ("etiquetas", "tags"), ("página", "page"), ("texto", "text"), ("nota", "note"),
];

pub(super) fn es_csv(t: &str) -> bool {
    let primera = con_sep(t.trim_start_matches('\u{feff}')).1.lines().find(|l| !l.trim().is_empty()).unwrap_or("").to_string();
    filas_csv(&primera).first().is_some_and(|f| f.first().is_some_and(|c| c.trim() == "RAGIS") && f.iter().any(|c| matches!(c.trim(), "texto" | "text")))
}

pub fn en_csv(refs: &[Referencia], en: bool) -> String {
    let mut s = format!("\u{feff}{}\n", csv(&COLUMNAS.map(|c| if en { c.1 } else { c.0 }.to_string())));
    for r in refs.iter().filter(|r| r.apuntes.hay()) {
        let a = &r.apuntes;
        let anio = if r.anio.is_some() || r.en_prensa() { r.fecha(en) } else { String::new() };
        let si = if a.favorito { if en { "yes" } else { "sí" } } else { "" };
        let mut fila = |que: usize, pagina: String, texto: &str, nota: &str| {
            let v = [if en { QUE[que].1 } else { QUE[que].0 }, &r.titulo, &r.autores, &anio, &r.revista, &r.tipo, &r.doi, &r.otro_id, &r.clave, lectura(&a.lectura, en), si, &a.etiquetas, &pagina, texto, nota];
            s += &csv(&v.map(String::from));
            s += "\n";
        };
        fila(1, String::new(), &a.notas, "");
        for x in &a.subrayados {
            fila(2, x.pagina.map(|p| p.to_string()).unwrap_or_default(), &x.texto, &x.nota);
        }
    }
    s
}

pub(super) fn de_csv(t: &str) -> (Vec<Referencia>, Avisos) {
    let (filas, rota) = csv_revisado(t.trim_start_matches('\u{feff}'));
    let Some((primera, filas)) = filas.split_first() else { return Default::default() };
    let sitio = COLUMNAS.map(|(es, en)| primera.iter().position(|c| { let c = c.trim().trim_start_matches('\u{feff}'); c.eq_ignore_ascii_case(es) || c.eq_ignore_ascii_case(en) }));
    let mut v: Vec<Referencia> = vec![];
    let mut cual: std::collections::HashMap<(String, String), usize> = Default::default();
    for f in filas {
        let [que, titulo, autores, anio, revista, tipo, doi, otro_id, clave_, leida, favorito, etiquetas, pagina, texto, nota] = sitio.map(|i| i.and_then(|i| f.get(i)).map(|c| sin_apostrofo(c.trim()).replace("\r\n", "\n")).unwrap_or_default());
        if titulo.is_empty() {
            continue;
        }
        let i = *cual.entry((clave(&titulo, &doi, crate::texto::primer_anio(&anio)), otro_id.clone())).or_insert_with(|| {
            let a = Apuntes { lectura: de_lectura(&leida), favorito: matches!(favorito.to_lowercase().as_str(), "sí" | "si" | "yes" | "x" | "1"), etiquetas, ..Default::default() };
            v.push(Referencia { titulo, autores, anio: crate::texto::primer_anio(&anio), revista, tipo, doi: crate::texto::limpiar_doi(&doi), otro_id, clave: clave_, apuntes: a, ..Default::default() }.con_prensa(&[&anio]));
            v.len() - 1
        });
        let a = &mut v[i].apuntes;
        match QUE.iter().position(|q| que == q.0 || que == q.1) {
            Some(1) if !texto.is_empty() => a.notas = texto,
            Some(2) if !texto.is_empty() => a.subrayados.push(Subrayado { pagina: pagina.parse().ok(), texto, nota }),
            _ => {}
        }
    }
    (v, rota.map(|n| (format!("Línea {n}"), "Abre unas comillas que no se cierran: lo que sigue puede estar mal repartido.".into())).into_iter().collect())
}
