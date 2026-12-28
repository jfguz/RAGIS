//! Qué lleva cada nota. Los datos propios (entrevistas, diarios) no se copian nunca: pueden identificar a personas.
use super::lienzo::{self, lienzo};
use super::{Nota, Valor};
use crate::biblioteca::{self, Documento};
use crate::codigos::{self, Filtro, Recorte};
use crate::ideas::{self, Idea};
use crate::literatura::ficha::Ficha;
use crate::mapa::{citas, temas};
use crate::util::{fecha, Res};
use crate::{formatos, matriz};
use rusqlite::Connection;
use std::collections::{BTreeMap, HashMap};

/// Un nombre de archivo que Obsidian y los tres sistemas aceptan, y que se puede enlazar.
pub(super) fn nombre(t: &str) -> String {
    let s: String = t.chars().map(|c| if c.is_control() || "[]#^|\\/:*\"<>?%".contains(c) { ' ' } else { c }).collect();
    let s = s.split_whitespace().collect::<Vec<_>>().join(" ");
    let s: String = s.chars().take(90).collect();
    let s = s.trim().trim_matches('.').trim().to_string();
    if s.is_empty() { "sin nombre".into() } else { s }
}

/// Una etiqueta de Obsidian: sin espacios ni signos, y no solo con números.
pub(super) fn etiqueta(t: &str) -> Option<String> {
    let s: String = t.trim().chars().map(|c| if c.is_alphanumeric() || "_-/".contains(c) { c } else { '-' }).collect();
    let s = s.split('-').filter(|x| !x.is_empty()).collect::<Vec<_>>().join("-");
    (!s.is_empty() && !s.chars().all(|c| c.is_ascii_digit())).then_some(s)
}

fn en_una(t: &str) -> String {
    t.split_whitespace().collect::<Vec<_>>().join(" ")
}

/// Texto de un artículo, en una línea y como texto: lo que Obsidian entendería como una marca se escapa. Si no, un resumen
/// podría cargar una imagen de internet cada vez que se abre la nota, o llevar código que ejecuta un complemento.
fn linea(t: &str) -> String {
    let t = en_una(t);
    let (mut s, mut antes, mut v) = (String::with_capacity(t.len() + 8), ' ', t.chars().peekable());
    while let Some(c) = v.next() {
        match c {
            '\\' | '`' => s.push('\\'),
            // «p < .05» no es HTML
            '<' if v.peek().is_some_and(|x| x.is_alphabetic() || "/!?".contains(*x)) => s.push('\\'),
            '[' if antes == '!' => s.push('\\'),
            '(' if antes == ']' => s.push('\\'),
            '~' if antes == '~' => s.push('\\'),
            '%' | '[' if antes == c => s.push(' '),
            _ => {}
        }
        s.push(c);
        antes = c;
    }
    s
}

fn cita_en_bloque(t: &str) -> String {
    t.trim().lines().map(|l| format!("> {}\n", linea(l))).collect()
}

struct Textos {
    articulos: &'static str,
    temas: &'static str,
    codigos: &'static str,
    ingles: bool,
}

impl Textos {
    fn t(&self, es: &'static str, en: &'static str) -> &'static str {
        if self.ingles { en } else { es }
    }

    fn pagina(&self, p: Option<i64>) -> String {
        p.map(|p| format!(" (p. {p})")).unwrap_or_default()
    }
}

/// Matriz, columna, valor y página.
type Celda = (String, String, String, Option<i64>);

struct Todo {
    ideas: HashMap<i64, Vec<Idea>>,
    recortes: HashMap<i64, Vec<Recorte>>,
    codigos: HashMap<i64, String>,
    memos: Vec<codigos::Memo>,
    celdas: HashMap<i64, Vec<Celda>>,
    cita_a: HashMap<i64, Vec<i64>>,
    citado_por: HashMap<i64, Vec<i64>>,
    tema: HashMap<i64, String>,
    fichas: HashMap<i64, Ficha>,
    /// id → (clave, «Steger et al., 2006»)
    claves: HashMap<i64, (String, String)>,
    enlace: String,
}

impl Todo {
    fn enlazar(&self, id: i64) -> Option<String> {
        self.claves.get(&id).map(|(k, c)| format!("[[{}|{}]]", nombre(k), linea(c).replace(['|', ']'], " ")))
    }
}

fn agrupar<T>(v: Vec<T>, de: impl Fn(&T) -> i64) -> HashMap<i64, Vec<T>> {
    let mut m: HashMap<i64, Vec<T>> = HashMap::new();
    v.into_iter().for_each(|x| m.entry(de(&x)).or_default().push(x));
    m
}

/// Todas las notas de la biblioteca. `enlace`: la dirección de este RAGIS, para volver de la nota al documento.
pub fn notas(con: &Connection, modelo_vectores: &str, enlace: &str, ingles: bool) -> Res<Vec<Nota>> {
    let x = if ingles { Textos { articulos: "Articles", temas: "Topics", codigos: "Codes", ingles } } else { Textos { articulos: "Artículos", temas: "Temas", codigos: "Códigos", ingles } };
    biblioteca::poner_claves(con)?;
    let mut docs: Vec<Documento> = biblioteca::listar(con, &Default::default())?.into_iter().filter(|d| !d.propio).collect();
    docs.sort_by(|a, b| a.clave.cmp(&b.clave));
    let cs = codigos::codigos(con)?;
    let red = citas::red(con)?;
    let gs = temas::calcular(con, modelo_vectores)?.grupos;
    let celdas = con
        .prepare("SELECT c.doc_id, m.nombre, m.columnas, c.columna, c.valor, c.pagina FROM celdas c JOIN matrices m ON m.id=c.matriz_id WHERE c.valor<>'' AND c.estado IN ('comprobada','corregida') ORDER BY m.id")?
        .query_map([], |r| {
            let columnas: Vec<matriz::Columna> = serde_json::from_str(&r.get::<_, String>(2)?).unwrap_or_default();
            let id: String = r.get(3)?;
            let titulo = columnas.into_iter().find(|c| c.id == id).map(|c| c.nombre).unwrap_or(id);
            Ok((r.get::<_, i64>(0)?, (r.get::<_, String>(1)?, titulo, r.get::<_, String>(4)?, r.get::<_, Option<i64>>(5)?)))
        })?
        .collect::<Result<Vec<_>, _>>()?;
    let mut por_doc: HashMap<i64, Vec<_>> = HashMap::new();
    celdas.into_iter().for_each(|(d, c)| por_doc.entry(d).or_default().push(c));
    let fichas = con
        .prepare("SELECT id, ficha FROM documentos WHERE ficha<>''")?
        .query_map([], |r| Ok((r.get::<_, i64>(0)?, serde_json::from_str::<Ficha>(&r.get::<_, String>(1)?).unwrap_or_default())))?
        .collect::<Result<_, _>>()?;
    let mut todo = Todo {
        ideas: agrupar(ideas::listar(con, None, false)?, |i| i.doc_id),
        recortes: agrupar(codigos::recortes(con, &Filtro { ambito: "literatura".into(), ..Default::default() })?, |r| r.doc_id),
        codigos: codigos::rutas(&cs),
        memos: codigos::memos(con)?.into_iter().filter(|m| !m.propio).collect(),
        celdas: por_doc,
        cita_a: HashMap::new(),
        citado_por: HashMap::new(),
        tema: gs.iter().flat_map(|g| g.documentos.iter().map(|d| (*d, nombre(&g.nombre)))).collect(),
        fichas,
        claves: docs.iter().map(|d| (d.id, (d.clave.clone(), citas::cita(d.firma(), d.anio, &d.titulo)))).collect(),
        enlace: enlace.trim_end_matches('/').into(),
    };
    for a in &red.aristas {
        todo.cita_a.entry(a.a).or_default().push(a.b);
        todo.citado_por.entry(a.b).or_default().push(a.a);
    }
    let mut v: Vec<Nota> = docs.iter().map(|d| articulo(&x, d, &todo)).collect();
    v.extend(gs.iter().map(|g| tema(&x, g, &todo)));
    v.extend(cs.iter().map(|c| codigo(&x, c, &todo)));
    v.push(indice(&x, &docs, &gs, &cs, &todo));
    v.push(tabla(&x));
    v.push(mapa(&x, &docs, &gs, &red));
    // dos temas con el mismo nombre, o dos códigos que solo cambian en un signo, no pueden pisarse
    let mut usadas: HashMap<String, usize> = HashMap::new();
    for n in v.iter_mut() {
        let k = usadas.entry(n.ruta.to_lowercase()).or_default();
        *k += 1;
        if *k > 1 {
            n.ruta = format!("{} ({k}).md", n.ruta.trim_end_matches(".md"));
        }
    }
    Ok(v)
}

/// Qué identifica a la obra: el DOI, si se comprobó, o lo que haya. Sin nada, se dice.
fn identificador(d: &Documento, f: Option<&Ficha>) -> (&'static str, String) {
    if !d.doi.is_empty() {
        return (if d.doi_estado == "verificado" { "doi-verificado" } else { "doi-sin-comprobar" }, crate::formatos::enlace_doi(&d.doi));
    }
    if !d.otro_id.is_empty() {
        return ("otro-identificador", if d.otro_id.starts_with("isbn:") { crate::identificar::nombre(&d.otro_id) } else { crate::identificar::enlace(&d.otro_id) });
    }
    let otro = f.and_then(|f| {
        let i = &f.ids;
        [("https://pubmed.ncbi.nlm.nih.gov/", &i.pmid), ("https://arxiv.org/abs/", &i.arxiv)].iter().find(|(_, x)| !x.is_empty()).map(|(u, x)| format!("{u}{x}")).or_else(|| f.isbn.first().map(|x| format!("ISBN {x}")))
    });
    match otro {
        Some(o) => ("otro-identificador", o),
        None => ("sin-identificador", String::new()),
    }
}

fn articulo(x: &Textos, d: &Documento, todo: &Todo) -> Nota {
    let f = todo.fichas.get(&d.id);
    let (estado_id, id) = identificador(d, f);
    let apa = formatos::apa(&biblioteca::a_referencia(d)).0;
    let texto = |t: &str| Valor::Texto(t.to_string());
    let mut p: Vec<(&'static str, Valor)> = vec![
        ("title", texto(&d.titulo)),
        ("aliases", Valor::Lista(vec![todo.claves.get(&d.id).map(|c| c.1.clone()).unwrap_or_default(), en_una(&d.titulo)])),
        ("citekey", texto(&d.clave)),
        ("authors", Valor::Lista(d.autores.split(';').map(|a| a.trim().to_string()).filter(|a| !a.is_empty()).collect())),
    ];
    d.anio.into_iter().for_each(|a| p.push(("year", Valor::Numero(a))));
    let casa = f.map(|f| f.referencia.libro.editorial.as_str()).filter(|_| d.libro.editorial.is_empty()).unwrap_or(&d.libro.editorial);
    for (k, t) in [("type", d.clase.as_str()), ("journal", &d.revista), ("editors", &d.libro.editores), ("translators", &d.libro.traductores), ("original_year", &d.libro.anio_original), ("edition", &d.libro.edicion), ("publisher", casa), ("volume", &d.volumen), ("issue", &d.numero), ("pages", &d.paginas), ("doi", &d.doi), ("url", if d.doi.is_empty() && !id.starts_with("http") { "" } else { &id })] {
        if !t.is_empty() {
            p.push((k, texto(t)));
        }
    }
    p.push(("identifier", texto(estado_id)));
    if let Some(f) = f {
        let orcid: Vec<String> = f.autores_detalle.iter().filter(|a| !a.orcid.is_empty()).map(|a| format!("{}: {}", a.nombre, a.orcid)).collect();
        let mut lugares: Vec<String> = f.autores_detalle.iter().flat_map(|a| a.afiliaciones.clone()).collect();
        lugares.dedup();
        for (k, v) in [("orcid", orcid), ("affiliations", lugares), ("issn", f.issn.clone()), ("isbn", f.isbn.clone()), ("keywords", f.palabras_clave.clone()), ("mesh", f.mesh.clone()),
            ("funders", f.financiadores.iter().map(|z| z.nombre.clone()).collect()), ("metadata_from", f.fuentes.clone())]
        {
            if !v.is_empty() {
                p.push((k, Valor::Lista(v)));
            }
        }
        for (k, t) in [("published", &f.fecha), ("language", &f.idioma), ("license", &f.licencia)] {
            if !t.is_empty() {
                p.push((k, texto(t)));
            }
        }
    }
    let mut tags = vec![x.t("artículo", "article").to_string()];
    tags.extend(d.etiquetas.split(',').filter_map(etiqueta));
    tags.dedup();
    p.push(("tags", Valor::Lista(tags)));
    p.push(("reading", texto(if d.lectura.is_empty() { x.t("sin marcar", "unmarked") } else { x_lectura(x, &d.lectura) })));
    // sin haber preguntado, «no retractado» sería una afirmación sin base
    if d.retractado || d.doi_comprobado.is_some() {
        p.push(("retracted", Valor::Si(d.retractado)));
    }
    p.push(("full_text", Valor::Si(d.pasajes > 0)));
    p.push(("source", texto(if d.origen.is_empty() { "RAGIS" } else { &d.origen })));
    p.push(("added", texto(&fecha(d.creado)[..10])));
    p.push(("ragis", texto(&format!("{}/#documento/{}", todo.enlace, d.id))));

    let mut c = format!("# {}\n\n", linea(&d.titulo));
    if d.retractado {
        c.push_str(&format!("> [!danger] {}\n\n", x.t("Artículo retractado: no lo uses como evidencia.", "Retracted article: do not use it as evidence.")));
    }
    c.push_str(&format!("{}\n\n", linea(&apa)));
    match estado_id {
        "doi-sin-comprobar" => c.push_str(&format!("> [!warning] {}\n\n", x.t("El DOI no se ha comprobado.", "The DOI has not been checked."))),
        "otro-identificador" => c.push_str(&format!("> [!info] {} {}\n\n", x.t("Sin DOI. Otro identificador:", "No DOI. Other identifier:"), linea(&id))),
        "sin-identificador" => c.push_str(&format!("> [!warning] {}\n\n", x.t("Sin DOI ni otro identificador comprobable.", "No DOI or any other verifiable identifier."))),
        _ => {}
    }
    c.push_str(&format!("[{}]({}/#documento/{})\n", x.t("Abrir en RAGIS", "Open in RAGIS"), todo.enlace, d.id));
    if !d.resumen.trim().is_empty() {
        c.push_str(&format!("\n## {}\n\n{}\n", x.t("Resumen", "Abstract"), linea(&d.resumen)));
    }
    if let Some(v) = todo.ideas.get(&d.id) {
        c.push_str(&format!("\n## {}\n", x.t("Ideas", "Ideas")));
        for (tipo, es, en) in [("objetivo", "Objetivos", "Aims"), ("concepto", "Conceptos", "Concepts"), ("metodo", "Método", "Method"), ("hallazgo", "Hallazgos", "Findings"), ("limite", "Límites", "Limitations"), ("implicacion", "Implicaciones", "Implications"), ("antecedente", "Lo que cuenta de otros estudios (cita el original)", "What it reports from other studies (cite the original)")] {
            let de: Vec<&Idea> = v.iter().filter(|i| i.tipo == tipo).collect();
            if !de.is_empty() {
                c.push_str(&format!("\n### {}\n\n", x.t(es, en)));
            }
            for i in de {
                let marca = if i.estado == "aceptada" { "" } else { x.t(" *(propuesta de la IA, sin revisar)*", " *(AI suggestion, not reviewed)*") };
                c.push_str(&format!("- {}{marca}\n  > «{}»{} ^idea-{}\n", linea(&i.idea), linea(&i.cita), x.pagina(i.pagina), i.id));
            }
        }
    }
    if let Some(v) = todo.recortes.get(&d.id) {
        c.push_str(&format!("\n## {}\n", x.t("Subrayados", "Highlights")));
        for r in v {
            c.push_str(&format!("\n{}> —{}\n", cita_en_bloque(&r.texto), x.pagina(r.pagina)));
            if !r.nota.trim().is_empty() {
                c.push_str(&format!("\n{}\n", r.nota.trim().replace("%%", "% %")));
            }
            let ks: Vec<String> = r.codigos.iter().filter_map(|k| todo.codigos.get(k)).map(|k| format!("[[{}]]", nombre(k))).collect();
            if !ks.is_empty() {
                c.push_str(&format!("\n{}: {}\n", x.t("Códigos", "Codes"), ks.join(", ")));
            }
        }
    }
    if let Some(v) = todo.celdas.get(&d.id) {
        let mut por: BTreeMap<&str, Vec<_>> = BTreeMap::new();
        v.iter().for_each(|z| por.entry(&z.0).or_default().push(z));
        c.push_str(&format!("\n## {}\n", x.t("Datos de las matrices", "Matrix data")));
        for (m, filas) in por {
            c.push_str(&format!("\n**{}**\n\n| {} | {} | p. |\n|---|---|---|\n", linea(m), x.t("Dato", "Item"), x.t("Valor", "Value")));
            filas.iter().for_each(|z| c.push_str(&format!("| {} | {} | {} |\n", linea(&z.1).replace('|', "\\|"), linea(&z.2).replace('|', "\\|"), z.3.map(|p| p.to_string()).unwrap_or_default())));
        }
    }
    let suyos: Vec<&codigos::Memo> = todo.memos.iter().filter(|m| m.doc_id == Some(d.id)).collect();
    if !d.notas.trim().is_empty() || !suyos.is_empty() {
        c.push_str(&format!("\n## {}\n", x.t("Notas escritas en RAGIS", "Notes written in RAGIS")));
        if !d.notas.trim().is_empty() {
            c.push_str(&format!("\n{}\n", d.notas.trim().replace("%%", "% %")));
        }
        suyos.iter().for_each(|m| c.push_str(&format!("\n### {}\n\n{}\n", linea(&m.titulo), m.texto.trim().replace("%%", "% %"))));
    }
    let lista = |m: &HashMap<i64, Vec<i64>>| m.get(&d.id).into_iter().flatten().filter_map(|i| todo.enlazar(*i)).map(|e| format!("- {e}\n")).collect::<String>();
    let (cita, citado) = (lista(&todo.cita_a), lista(&todo.citado_por));
    let tema = todo.tema.get(&d.id).map(|n| format!("- {}: [[{n}]]\n", x.t("Tema", "Topic"))).unwrap_or_default();
    if !(cita.is_empty() && citado.is_empty() && tema.is_empty()) {
        c.push_str(&format!("\n## {}\n\n{tema}", x.t("Conexiones", "Connections")));
        for (t, l) in [(x.t("Cita a", "Cites"), cita), (x.t("Lo citan", "Cited by"), citado)] {
            if !l.is_empty() {
                c.push_str(&format!("\n**{t}**\n\n{l}"));
            }
        }
    }
    Nota { ruta: format!("{}/{}.md", x.articulos, nombre(&d.clave)), propiedades: p, cuerpo: c, al_final: format!("## {}\n", x.t("Mis notas", "My notes")), solo_crear: false }
}

fn x_lectura(x: &Textos, l: &str) -> &'static str {
    match l {
        "por_leer" => x.t("por leer", "to read"),
        "leyendo" => x.t("leyendo", "reading"),
        "leido" => x.t("leído", "read"),
        _ => x.t("citado", "cited"),
    }
}

fn tema(x: &Textos, g: &temas::Grupo, todo: &Todo) -> Nota {
    let mut c = format!("# {}\n\n{}: {}\n\n## {}\n\n", linea(&g.nombre), x.t("Palabras que lo distinguen", "Words that set it apart"), g.terminos.join(", "), x.t("Artículos", "Articles"));
    g.documentos.iter().filter_map(|d| todo.enlazar(*d)).for_each(|e| c.push_str(&format!("- {e}\n")));
    Nota { ruta: format!("{}/{}.md", x.temas, nombre(&g.nombre)), propiedades: vec![("tags", Valor::Lista(vec![x.t("tema", "topic").into()])), ("articles", Valor::Numero(g.n as i64))], cuerpo: c, al_final: format!("## {}\n", x.t("Mis notas", "My notes")), solo_crear: false }
}

fn codigo(x: &Textos, k: &codigos::Codigo, todo: &Todo) -> Nota {
    let ruta = todo.codigos.get(&k.id).cloned().unwrap_or_else(|| k.nombre.clone());
    let mut c = format!("# {}\n", linea(&ruta));
    if !k.descripcion.trim().is_empty() {
        c.push_str(&format!("\n{}\n", k.descripcion.trim().replace("%%", "% %")));
    }
    let mut rs: Vec<&Recorte> = todo.recortes.values().flatten().filter(|r| r.codigos.contains(&k.id)).collect();
    rs.sort_by_key(|r| (r.doc_id, r.pagina, r.id));
    if !rs.is_empty() {
        c.push_str(&format!("\n## {}\n", x.t("Citas", "Quotations")));
    }
    for r in rs {
        c.push_str(&format!("\n{}> — {}{}\n", cita_en_bloque(&r.texto), todo.enlazar(r.doc_id).unwrap_or_default(), x.pagina(r.pagina)));
    }
    for m in todo.memos.iter().filter(|m| m.codigo_id == Some(k.id)) {
        c.push_str(&format!("\n## {}\n\n{}\n", linea(&m.titulo), m.texto.trim().replace("%%", "% %")));
    }
    Nota { ruta: format!("{}/{}.md", x.codigos, nombre(&ruta)), propiedades: vec![("tags", Valor::Lista(vec![x.t("código", "code").into()]))], cuerpo: c, al_final: format!("## {}\n", x.t("Mis notas", "My notes")), solo_crear: false }
}

fn indice(x: &Textos, docs: &[Documento], gs: &[temas::Grupo], cs: &[codigos::Codigo], todo: &Todo) -> Nota {
    let mut c = format!("# {}\n\n{} {} · {} {} · {} {}\n", x.t("Mi biblioteca de investigación", "My research library"), docs.len(), x.t("artículos", "articles"), gs.len(), x.t("temas", "topics"), cs.len(), x.t("códigos", "codes"));
    for (t, l) in [
        (x.t("Temas", "Topics"), gs.iter().map(|g| format!("- [[{}]] ({})\n", nombre(&g.nombre), g.n)).collect::<String>()),
        (x.t("Códigos", "Codes"), cs.iter().map(|k| format!("- [[{}]] ({})\n", nombre(todo.codigos.get(&k.id).unwrap_or(&k.nombre)), k.recortes)).collect()),
        (x.t("Memos", "Memos"), todo.memos.iter().filter(|m| m.doc_id.is_none() && m.codigo_id.is_none()).map(|m| format!("### {}\n\n{}\n\n", linea(&m.titulo), m.texto.trim().replace("%%", "% %"))).collect()),
        (x.t("Sin DOI comprobado", "Without a verified DOI"), docs.iter().filter(|d| d.doi_estado != "verificado").filter_map(|d| todo.enlazar(d.id)).map(|e| format!("- {e}\n")).collect()),
    ] {
        if !l.is_empty() {
            c.push_str(&format!("\n## {t}\n\n{l}"));
        }
    }
    Nota { ruta: format!("{}.md", x.t("Índice", "Index")), propiedades: vec![("tags", Valor::Lista(vec!["ragis".into()]))], cuerpo: c, al_final: String::new(), solo_crear: false }
}

/// El mapa de temas y citas, para moverlo y escribir encima.
fn mapa(x: &Textos, docs: &[Documento], gs: &[temas::Grupo], red: &citas::Red) -> Nota {
    let fichas: Vec<lienzo::Ficha> = docs.iter().map(|d| lienzo::Ficha { id: d.id, ruta: format!("{}/{}/{}.md", super::CARPETA, x.articulos, nombre(&d.clave)), anio: d.anio }).collect();
    let temas: Vec<(String, Vec<i64>)> = gs.iter().map(|g| (g.nombre.clone(), g.documentos.clone())).collect();
    let pares: Vec<(i64, i64)> = red.aristas.iter().map(|a| (a.a, a.b)).collect();
    let nuevos = format!("{} · {}", x.t("Nuevos", "New"), fecha(crate::util::ahora()));
    Nota { ruta: format!("{}.canvas", x.t("Mapa de la literatura", "Literature map")), cuerpo: lienzo(&fichas, &temas, &pares, x.t("Sin tema", "No topic")), al_final: nuevos, solo_crear: true, ..Default::default() }
}

/// Una tabla de Obsidian (Bases) con todos los artículos. Solo se crea: la persona la cambia a su gusto.
fn tabla(x: &Textos) -> Nota {
    let c = format!(
        "filters:\n  and:\n    - file.folder.endsWith(\"{}/{}\")\nviews:\n  - type: table\n    name: {}\n    order:\n      - file.name\n      - title\n      - authors\n      - year\n      - journal\n      - reading\n      - identifier\n      - tags\n    sort:\n      - property: year\n        direction: DESC\n",
        super::CARPETA, x.articulos, x.articulos
    );
    Nota { ruta: format!("{}.base", x.articulos), cuerpo: c, solo_crear: true, ..Default::default() }
}
