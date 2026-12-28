//! Verificar un manuscrito (.docx, .odt, .md, .qmd, .tex, .txt o .pdf, con su .bib si lo tiene) antes de entregarlo:
//! ¿cada cita está en la lista de referencias, y al revés?, ¿cada DOI existe y es el de esa obra?, ¿y dice el artículo
//! citado lo que la frase le atribuye? Esto último, solo con los artículos cuyo texto está en la biblioteca.
use crate::biblioteca;
use crate::busqueda;
use crate::estado::App;
use crate::extraer;
use crate::formatos::{self, Referencia};
use crate::juez::{self, Veredicto};
use crate::literatura::{fusion::similitud, verificar, EstadoDoi};
use crate::texto;
use regex::Regex;
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};
use std::collections::HashMap;
use std::sync::{Arc, OnceLock};

mod citas;
pub(crate) use citas::atribuido;
mod cuaderno;
pub mod escribir;
pub mod evidencia;
pub mod matizar;
pub mod proponer;
pub use cuaderno::cuaderno;
pub use citas::Entrada;
use citas::*;

pub fn admitido(nombre: &str) -> bool {
    ["docx", "odt", "md", "qmd", "rmd", "tex", "txt", "markdown", "pdf"].iter().any(|e| nombre.to_lowercase().ends_with(&format!(".{e}")))
}

// ---------------------------------------------------------------- lectura

pub struct Leido {
    cuerpo: String,
    pub entradas: Vec<Entrada>,
}

/// El texto entero de un manuscrito, con sus títulos y, si es un PDF, sus páginas.
pub fn texto_de(nombre: &str, bytes: &[u8]) -> Result<String, String> {
    let bajo = nombre.to_lowercase();
    let t = if bajo.ends_with(".tex") { latex(&crate::texto::codificacion::de_bytes(bytes)) } else if bajo.ends_with(".md") || bajo.ends_with(".qmd") || bajo.ends_with(".rmd") || bajo.ends_with(".markdown") || bajo.ends_with(".txt") { markdown(&crate::texto::codificacion::de_bytes(bytes)) } else { extraer::leer(nombre, bytes)?.texto };
    Ok(t.replace('\u{a0}', " "))
}

/// Texto y lista de referencias del manuscrito. `bib`: el .bib que lo acompaña, si lo hay.
pub fn leer(nombre: &str, bytes: &[u8], bib: Option<&str>) -> Result<Leido, String> {
    let bajo = nombre.to_lowercase();
    let t = texto_de(nombre, bytes)?;
    let (cuerpo, mut entradas) = partir(&t);
    if let Some(b) = bib {
        let del_bib: Vec<Entrada> = formatos::leer_bibtex_con_claves(b).into_iter().map(|(k, r)| Entrada::de(&k, r)).collect();
        if del_bib.is_empty() {
            return Err("El .bib no tiene referencias que se puedan leer.".into());
        }
        entradas = del_bib;
    }
    if bajo.ends_with(".docx") {
        // lo que Zotero guardó en el documento completa la lista escrita (título, autores y DOI exactos)
        for r in extraer::referencias_docx(bytes) {
            let ya = entradas.iter_mut().find(|e| (!r.doi.is_empty() && e.doi == r.doi) || similitud(&e.titulo, &r.titulo) > 0.85);
            match ya {
                Some(e) => {
                    if e.doi.is_empty() {
                        e.doi = r.doi.clone();
                    }
                    e.referencia = r;
                }
                None => entradas.push(Entrada::de("", r)),
            }
        }
    }
    if cuerpo.chars().filter(|c| c.is_alphabetic()).count() < 200 {
        return Err("El manuscrito casi no tiene texto.".into());
    }
    Ok(Leido { cuerpo, entradas })
}

fn markdown(t: &str) -> String {
    static COD: OnceLock<Regex> = OnceLock::new();
    static COM: OnceLock<Regex> = OnceLock::new();
    let t = t.replace("\r\n", "\n");
    let t = if let Some(r) = t.strip_prefix("---\n") { r.split_once("\n---").map(|x| x.1.to_string()).unwrap_or(t) } else { t };
    let t = re(&COD, r"(?s)```.*?```").replace_all(&t, "\n").into_owned();
    re(&COM, r"(?s)<!--.*?-->").replace_all(&t, " ").into_owned()
}

/// LaTeX a texto: las citas pasan a la forma `[@clave, p. 3]`, los títulos a «# » y las demás órdenes dejan su contenido.
fn latex(t: &str) -> String {
    static COMENT: OnceLock<Regex> = OnceLock::new();
    static CITE: OnceLock<Regex> = OnceLock::new();
    static SECC: OnceLock<Regex> = OnceLock::new();
    static ENT: OnceLock<Regex> = OnceLock::new();
    static ORDEN: OnceLock<Regex> = OnceLock::new();
    let t = re(&COMENT, r"(?m)(^|[^\\])%.*$").replace_all(t, "$1").into_owned();
    let t = t.split_once("\\begin{document}").map(|x| x.1.to_string()).unwrap_or(t);
    let t = t.split("\\end{document}").next().unwrap_or("").to_string();
    let t = re(&ENT, r"(?s)\\begin\{(equation\*?|align\*?|tikzpicture|tabular[^}]*|lstlisting|verbatim|thebibliography)\}.*?\\end\{[^}]*\}").replace_all(&t, "\n").into_owned();
    let t = re(&CITE, r"\\([A-Za-z]*cite[A-Za-z]*\*?)((?:\[[^\]]*\])*)\{([^}]+)\}").replace_all(&t, |c: &regex::Captures| {
        let nota = c[2].trim_matches(['[', ']']).replace("][", " ").replace('~', " ");
        let narrativa = ["textcite", "citet", "citeauthor", "Textcite", "Citet"].iter().any(|n| c[1].starts_with(n));
        let claves: Vec<&str> = c[3].split(',').map(str::trim).collect();
        if narrativa && claves.len() == 1 {
            format!("@{}", claves[0])
        } else {
            format!("[{}]", claves.iter().enumerate().map(|(i, k)| if i + 1 == claves.len() && !nota.is_empty() { format!("@{k}, {nota}") } else { format!("@{k}") }).collect::<Vec<_>>().join("; "))
        }
    }).into_owned();
    let t = re(&SECC, r"\\(?:sub)*(?:section|chapter|part|paragraph)\*?\{([^}]*)\}").replace_all(&t, "\n\n# $1\n\n").into_owned();
    let mut t = t.replace("\\%", "%").replace("\\&", "&").replace("~", " ").replace("``", "«").replace("''", "»").replace("\\\\", "\n");
    let orden = re(&ORDEN, r"\\[A-Za-z]+\*?(?:\[[^\]]*\])?(?:\{([^{}]*)\})?");
    for _ in 0..3 {
        t = orden.replace_all(&t, "$1").into_owned();
    }
    t.replace(['{', '}', '$'], "")
}

// ---------------------------------------------------------------- comprobación

#[derive(Serialize, Debug, Clone, Default)]
pub struct Comprobada {
    pub frase: String,
    pub afirmacion: String,
    pub cita: String,
    /// Posición en la lista de referencias.
    pub referencia: Option<usize>,
    pub doc_id: Option<i64>,
    /// respalda | contradice | no_consta | sin_texto | sin_referencia
    pub estado: String,
    pub motivo: String,
    pub apoyo: String,
    pub pagina: Option<i64>,
}

fn igual_apellido(a: &str, b: &str) -> bool {
    let (a, b) = (&apellido(a), &apellido(b));
    !a.is_empty() && !b.is_empty() && (a == b || a.starts_with(&format!("{b} ")) || b.starts_with(&format!("{a} ")) || a.ends_with(&format!(" {b}")) || b.ends_with(&format!(" {a}")))
}

fn buscar_entrada(c: &Cita, entradas: &[Entrada]) -> Option<usize> {
    match &c.clase {
        Clase::Clave(k) => entradas.iter().position(|e| e.clave == *k),
        Clase::Numero(n) => entradas.iter().position(|e| e.clave == n.to_string()).or_else(|| (*n <= entradas.len()).then(|| n - 1)),
        Clase::AutorAnio(a, y) => {
            let ap = |e: &Entrada| primer_apellido(&e.autores);
            // una edición nueva de una obra antigua se cita con dos años: «Frankl (1946/2004)»
            let v: Vec<usize> = (0..entradas.len()).filter(|&i| entradas[i].anio == Some(*y) && igual_apellido(&ap(&entradas[i]), a)).collect();
            // «(Liu, Zhang et al., 2026)» y «(Liu, Wang et al., 2026)»: cuál es lo dice el segundo apellido
            let otros: Vec<String> = c.visible.split(|x: char| !x.is_alphabetic() && x != '-').skip(1).filter(|w| w.chars().count() > 2 && w.starts_with(char::is_uppercase)).map(texto::normalizar).collect();
            let suya = |i: &&usize| otros.iter().any(|o| texto::normalizar(&format!("{} {}", entradas[**i].autores, entradas[**i].texto)).split(|x: char| !x.is_alphabetic() && x != '-').any(|w| w == o));
            v.iter().find(|i| v.len() > 1 && suya(i)).or(v.first()).copied()
        }
    }
}

/// Documento de la biblioteca que corresponde a una referencia: por DOI; si no, por título (entero, o sin el subtítulo si
/// coinciden autor y año); si no, por autor y año cuando solo hay uno.
fn en_biblioteca(e: &Entrada, docs: &[biblioteca::Documento]) -> Option<i64> {
    if !e.doi.is_empty() {
        if let Some(d) = docs.iter().find(|d| d.doi.eq_ignore_ascii_case(&e.doi)) {
            return Some(d.id);
        }
    }
    if e.titulo.chars().count() >= 12 {
        let mejor = docs.iter().map(|d| (similitud(&d.titulo, &e.titulo), d)).max_by(|a, b| a.0.total_cmp(&b.0));
        if let Some((s, d)) = mejor {
            if s >= 0.85 {
                return Some(d.id);
            }
        }
        let (palabras, ap) = (texto::terminos(&e.titulo), primer_apellido(&e.autores));
        let parcial = |d: &&biblioteca::Documento| {
            let t = texto::terminos(&d.titulo);
            let n = palabras.iter().filter(|p| t.contains(p)).count();
            palabras.len() >= 4 && n * 10 >= palabras.len() * 8 && igual_apellido(&primer_apellido(d.firma()), &ap) && d.anio.zip(e.anio).is_some_and(|(x, y)| (x - y).abs() <= 1)
        };
        let v: Vec<_> = docs.iter().filter(parcial).collect();
        return (v.len() == 1).then(|| v[0].id);
    }
    let ap = primer_apellido(&e.autores);
    let mismos: Vec<_> = docs.iter().filter(|d| d.anio.is_some() && d.anio == e.anio && igual_apellido(&primer_apellido(d.firma()), &ap)).collect();
    (mismos.len() == 1).then(|| mismos[0].id)
}

/// Frases que afirman algo que suele necesitar cita y no la llevan.
fn pide_cita(f: &str) -> bool {
    static R: OnceLock<Regex> = OnceLock::new();
    static TODOS: OnceLock<Regex> = OnceLock::new();
    let n = texto::normalizar(f);
    re(&R, r"\b(estudios|investigaciones|autores|la literatura|la evidencia|metaanalisis|studies|researchers|the literature|evidence|research)\b.{0,40}\b(muestran?|demuestran?|han demostrado|ha demostrado|han mostrado|ha mostrado|senalan?|indican?|sugieren?|sostienen|coinciden|shows?|shown|suggests?|indicates?|demonstrated?)\b").is_match(&n)
        // «… en todos los estudios citados», «la mayoría de los trabajos»: sin decir cuáles no se puede comprobar
        || re(&TODOS, r"\b(todos|todas|ningun[oa]?|la mayoria|la mitad|cada uno|all|none|most|every)( (de|of))?( (los|las|l?os|as|the|estos|estas|these))?( \w+)? (estudios?|investigaciones|trabajos|articulos|autor[ae]s|studies|study|papers|articles|authors)\b").is_match(&n)
}

/// Los párrafos del texto, sin títulos ni tablas; las listas, punto por punto.
fn parrafos(cuerpo: &str) -> Vec<String> {
    trozos(cuerpo).into_iter().filter(|p| !p.starts_with('#')).collect()
}

/// Lo mismo, con los títulos.
fn trozos(cuerpo: &str) -> Vec<String> {
    texto::separar_titulos(cuerpo)
        .split("\n\n")
        .flat_map(|p| if p.lines().any(|l| l.trim_start().starts_with(['#', '-', '*', '|'])) { p.lines().map(String::from).collect::<Vec<_>>() } else { vec![p.replace('\n', " ")] })
        .map(|p| p.trim().to_string())
        .filter(|p| !p.is_empty() && !p.starts_with('|'))
        .collect()
}

/// Qué se mira además de las citas.
#[derive(Clone, Copy, Default)]
pub struct Ademas {
    /// Los DOI, en Crossref y DataCite.
    pub internet: bool,
    /// Cada afirmación, cite o no a alguien, contra toda la biblioteca.
    pub biblioteca: bool,
}

/// Une las referencias del manuscrito a la biblioteca. Dice si traía lista y cuántas van numeradas.
fn unir_a_biblioteca(entradas: &mut Vec<Entrada>, docs: &[biblioteca::Documento]) -> (bool, usize) {
    let con_lista = !entradas.is_empty();
    if !con_lista {
        // sin lista de referencias: las citas se buscan directamente en la biblioteca, también por su clave («[@hill2014]»)
        *entradas = docs.iter().map(|d| Entrada::de(&d.clave, biblioteca::a_referencia(d))).collect();
    }
    for e in entradas.iter_mut() {
        e.doc_id = en_biblioteca(e, docs);
        e.con_texto = e.doc_id.is_some_and(|id| docs.iter().any(|d| d.id == id && d.tipo == "texto"));
    }
    let numeradas = con_lista && entradas.iter().filter(|e| e.clave.parse::<usize>().is_ok()).count() * 2 > entradas.len();
    (con_lista, if numeradas { entradas.len() } else { 0 })
}

/// La obra de la biblioteca con ese autor y ese año, si solo hay una: la lista de referencias del texto puede ir a medias.
fn unica_en_biblioteca<'a>(c: &Cita, docs: &'a [biblioteca::Documento]) -> Option<&'a biblioteca::Documento> {
    let Clase::AutorAnio(a, y) = &c.clase else { return None };
    let mut suyas = docs.iter().filter(|d| d.anio == Some(*y) && igual_apellido(&primer_apellido(d.firma()), a));
    suyas.next().filter(|_| suyas.next().is_none())
}

/// Comprueba el manuscrito entero.
pub async fn comprobar(app: &Arc<App>, nombre: &str, leido: Leido, ademas: Ademas, parar: impl Fn() -> bool, avanzar: impl Fn(usize, usize, &str)) -> Result<Value, String> {
    let Leido { cuerpo, mut entradas } = leido;
    let internet = ademas.internet;
    let cuentas = crate::repaso::repasar(&cuerpo, None);
    let docs = app.bd(|c| Ok(biblioteca::listar(c, &biblioteca::Filtro::default())?)).await.map_err(|e| e.1)?;
    let (con_lista, numeradas) = unir_a_biblioteca(&mut entradas, &docs);
    // 1. citas del texto
    let mut citas: Vec<Comprobada> = vec![];
    let mut paginas_citadas: Vec<Option<i64>> = vec![];
    let mut sin_cita: Vec<String> = vec![];
    for parrafo in parrafos(&cuerpo) {
        for f in texto::frases(&parrafo) {
            let grupos = citas_de(&f, numeradas);
            if grupos.is_empty() {
                if pide_cita(&f) {
                    sin_cita.push(f);
                }
                continue;
            }
            for (i, g) in grupos.iter().enumerate() {
                let afirmacion = afirmacion_de(&f, &grupos, i);
                for c in &g.citas {
                    let r = buscar_entrada(c, &entradas);
                    if let Some(r) = r {
                        entradas[r].citada = true;
                    }
                    let estado = match r {
                        None => "sin_referencia",
                        Some(r) if !entradas[r].con_texto => "sin_texto",
                        _ => "",
                    };
                    let suya = if r.is_none() { unica_en_biblioteca(c, &docs).map(|d| d.id) } else { None };
                    paginas_citadas.push(c.pagina);
                    citas.push(Comprobada {
                        frase: f.clone(),
                        afirmacion: afirmacion.clone(),
                        cita: c.visible.clone(),
                        doc_id: r.and_then(|r| entradas[r].doc_id).or(suya),
                        referencia: if con_lista { r } else { None },
                        estado: estado.into(),
                        motivo: if suya.is_some() { "No está en tu lista de referencias, pero sí en tu biblioteca.".into() } else { String::new() },
                        ..Default::default()
                    });
                }
            }
        }
    }
    let frases = if ademas.biblioteca { evidencia::afirmaciones(&cuerpo) } else { vec![] };
    // un capítulo de resultados puede no citar a nadie: se repasan sus cuentas
    if citas.is_empty() && frases.is_empty() && cuentas.is_empty() {
        return Err("No se encontró ninguna cita en el texto. Se reconocen «(Autor, 2020)», «Autor (2020)», «[@clave]», «\\cite{clave}» y, con la lista de referencias numerada, «[3]».".into());
    }
    // 2. ¿dice el artículo lo que se le atribuye?
    let por_mirar: Vec<usize> = (0..citas.len()).filter(|&i| citas[i].estado.is_empty()).collect();
    let con_doi = if internet && con_lista { entradas.len() } else { 0 };
    let total = por_mirar.len() + con_doi.div_ceil(5) + frases.len() * 3;
    let ia = app.ia("Comprobar si las citas de un manuscrito respaldan sus frases");
    let mut vistos: HashMap<(String, i64), Comprobada> = HashMap::new();
    for (h, &i) in por_mirar.iter().enumerate() {
        if parar() {
            break;
        }
        avanzar(h, total, &format!("{} de {} citas", h + 1, por_mirar.len()));
        let (a, doc) = (citas[i].afirmacion.clone(), citas[i].doc_id.unwrap_or(0));
        let clave = (a.clone(), doc);
        let r = match vistos.get(&clave) {
            Some(r) => r.clone(),
            None => {
                let r = contra_documento(app, &ia, &a, doc, paginas_citadas[i]).await?;
                vistos.insert(clave, r.clone());
                r
            }
        };
        let c = &mut citas[i];
        (c.estado, c.motivo, c.apoyo, c.pagina) = (r.estado, r.motivo, r.apoyo, r.pagina);
    }
    for c in citas.iter_mut().filter(|c| c.estado.is_empty()) {
        c.estado = "sin_comprobar".into();
    }
    // 3. ¿existen los DOI y son los de esas obras?
    if con_doi > 0 && !parar() {
        avanzar(por_mirar.len(), total, "Comprobando los DOI…");
        dois(app, &mut entradas).await;
    }
    // 4. ¿qué dice el resto de la biblioteca de cada afirmación?
    let mut citados: HashMap<String, Vec<i64>> = HashMap::new();
    for c in &citas {
        citados.entry(c.frase.clone()).or_default().extend(c.doc_id);
    }
    let (antes, n_frases) = (total - frases.len() * 3, frases.len());
    let afirmaciones = evidencia::buscar(app, frases, &citados, &docs, &parar, |h, n, buscando| if buscando { avanzar(antes + h, total, &format!("Buscando en tu biblioteca: {} de {n} afirmaciones", h + 1)) } else { avanzar(antes + n + h * 2, total, &format!("{} de {n} afirmaciones, contra lo que dice tu biblioteca", h + 1)) }).await?;
    let n = |e: &str| citas.iter().filter(|c| c.estado == e).count();
    if n("respalda") + n("contradice") + n("no_consta") > 0 {
        crate::usos::anotar(app, "Comprobar si las citas de un manuscrito respaldan sus frases", nombre).await;
    }
    let refs = if con_lista { entradas } else { vec![] };
    let m = |f: &dyn Fn(&Entrada) -> bool| refs.iter().filter(|e| f(e)).count();
    Ok(json!({
        "archivo": nombre, "fecha": crate::util::ahora(), "con_lista": con_lista, "internet": internet,
        "resumen": {
            "citas": citas.len(), "respalda": n("respalda"), "contradice": n("contradice"), "no_consta": n("no_consta"), "sin_texto": n("sin_texto"),
            "sin_referencia": n("sin_referencia"), "sin_comprobar": n("sin_comprobar"), "referencias": refs.len(), "no_citadas": m(&|e| !e.citada),
            "doi_mal": m(&|e| ["no_existe", "discrepante"].contains(&e.doi_estado.as_str())), "retractadas": m(&|e| e.retractada), "sin_doi": m(&|e| e.doi.is_empty()), "no_encontradas": m(&|e| e.doi_estado == "no_encontrada"), "frases_sin_cita": sin_cita.len(),
            "afirmaciones": n_frases, "miradas": afirmaciones.len(), "con_contrario": afirmaciones.iter().filter(|a| !a.contrarios.is_empty()).count(), "sin_respaldo": afirmaciones.iter().filter(|a| a.respaldos.is_empty()).count()
        },
        "citas": citas, "referencias": refs, "frases_sin_cita": sin_cita, "afirmaciones": afirmaciones, "cuentas": cuentas
    }))
}

/// Busca en un documento lo que más se parece a la afirmación y pregunta al juez, en dos vueltas de cuatro pasajes.
pub(crate) async fn contra_documento(app: &Arc<App>, ia: &crate::ia::Ia, afirmacion: &str, doc: i64, pagina: Option<i64>) -> Result<Comprobada, String> {
    let r = busqueda::buscar(app, afirmacion, 8, Some(vec![doc]), 8).await.map_err(|e| e.1)?;
    let mut ps: Vec<(String, Option<i64>)> = r.encontrados.into_iter().map(|e| (e.pasaje.texto, e.pasaje.pagina)).collect();
    let todos = app.bd(move |c| Ok(biblioteca::pasajes_de(c, doc)?)).await.map_err(|e| e.1)?;
    let obra = todos.first().map(|p| juez::obra(&p.titulo, &p.autores, p.anio)).unwrap_or_default();
    // el resumen entra siempre en la primera vuelta: es donde el artículo dice en limpio lo que encontró
    let resumen: Vec<&biblioteca::Pasaje> = todos.iter().filter(|x| x.seccion == "Resumen").take(3).collect();
    if let Some(primero) = resumen.first() {
        let texto = resumen.iter().map(|x| x.texto.as_str()).collect::<Vec<_>>().join(" ");
        let hoja = primero.pagina;
        ps.retain(|x| !resumen.iter().any(|r| r.texto == x.0));
        ps.insert(ps.len().min(3), (texto, hoja));
    }
    if let Some(p) = pagina {
        // si la cita trae página, esa página va delante
        let mut delante: Vec<(String, Option<i64>)> = todos.iter().filter(|x| x.pagina == Some(p) || x.saltos.iter().any(|s| s.1 == p)).map(|x| (x.texto.clone(), x.pagina)).take(3).collect();
        ps.retain(|x| !delante.contains(x));
        delante.extend(ps);
        ps = delante;
    }
    if ps.is_empty() {
        return Ok(Comprobada { estado: "no_consta".into(), motivo: "El documento no tiene texto que mirar.".into(), ..Default::default() });
    }
    // antes del juez, con el modelo de vectores aún cargado
    let negaciones = juez::sentido::que_podrian_negarla(ia, afirmacion, &todos.iter().filter(|x| x.seccion != "Referencias").map(|x| x.texto.as_str()).collect::<Vec<_>>()).await;
    let mut primera: Option<Comprobada> = None;
    for lote in ps.chunks(4).take(2) {
        let textos: Vec<&str> = lote.iter().map(|x| x.0.as_str()).collect();
        let j = juez::juzgar(ia, afirmacion, &textos.iter().map(|t| juez::Pieza { de: &obra, texto: t }).collect::<Vec<_>>()).await?;
        let donde = lote.get(j.pasaje).and_then(|x| todos.iter().find(|p| p.texto == x.0).map_or(x.1, |p| p.pagina_de(&j.apoyo)));
        let mut c = Comprobada { estado: j.veredicto.id().into(), motivo: j.motivo, apoyo: j.apoyo, pagina: donde, ..Default::default() };
        match j.veredicto {
            Veredicto::Respalda => {
                if let (Some(p), Some(d)) = (pagina, donde) {
                    if p != d {
                        c.motivo = format!("Está en la p. {d} del PDF; la cita dice p. {p}.");
                    }
                }
                if let Some(f) = juez::sentido::la_niega(ia, &obra, afirmacion, &negaciones).await? {
                    let pagina = todos.iter().find(|p| p.texto.contains(&f)).and_then(|p| p.pagina_de(&f));
                    return Ok(Comprobada { estado: "contradice".into(), motivo: "El artículo dice también lo contrario: compara las dos frases.".into(), apoyo: f, pagina, ..Default::default() });
                }
                return Ok(c);
            }
            Veredicto::Contradice => return Ok(primera.filter(|p| p.estado == "contradice").unwrap_or(c)),
            Veredicto::NoConsta => {
                primera.get_or_insert(c);
            }
        }
    }
    Ok(primera.unwrap_or_default())
}

/// ¿Existen estas referencias, tal como están escritas? Solo sale a internet lo que lleva la lista: DOI, título y año.
pub async fn existen(app: &Arc<App>, textos: &[String]) -> Vec<Value> {
    let mut v: Vec<Entrada> = textos.iter().map(|t| citas::leer_entrada(t).unwrap_or_default()).collect();
    dois(app, &mut v).await;
    v.into_iter().map(|e| json!({"estado": e.doi_estado, "nota": e.nota, "retractada": e.retractada, "doi": e.doi})).collect()
}

/// Lo que se dice de una referencia sin DOI que Crossref no tiene.
pub const NO_ENCONTRADA: &str = "Crossref no la encuentra. Muchos libros, tesis e informes no están ahí: comprueba tú que existe.";

async fn dois(app: &Arc<App>, entradas: &mut [Entrada]) {
    let cred = app.cred();
    let con: Vec<usize> = (0..entradas.len()).filter(|&i| !entradas[i].doi.is_empty()).collect();
    let pedir: Vec<verificar::Entrada> = con.iter().map(|&i| verificar::Entrada { doi: entradas[i].doi.clone(), referencia: None }).collect();
    let r = verificar::verificar(&app.fuentes, &cred, &pedir, &|_, _| {}).await;
    for (&i, mut r) in con.iter().zip(r) {
        let e = &mut entradas[i];
        verificar::cotejar_linea(&mut r, &e.texto);
        e.doi_estado = serde_json::to_value(r.estado).ok().and_then(|v| v.as_str().map(String::from)).unwrap_or_default();
        e.retractada = r.retractado;
        e.nota = if r.retractado { "Este artículo está retractado.".into() } else { [r.diferencias.join(" · "), r.nota].into_iter().filter(|x| !x.is_empty()).collect::<Vec<_>>().join(" · ") };
        if r.estado == EstadoDoi::NoExiste && e.nota.is_empty() {
            e.nota = "Ese DOI no existe.".into();
        }
    }
    for e in entradas.iter_mut().filter(|e| e.doi.is_empty()).take(40) {
        e.doi_estado = "sin_doi".into();
        if let Some(a) = e.anio.filter(|_| e.titulo.chars().count() > 12) {
            let linea = if e.texto.is_empty() { format!("{} ({a}). {}", e.autores, e.titulo) } else { e.texto.clone() };
            match crate::literatura::proponer::proponer_doi(&app.fuentes, &cred, &linea, &e.titulo, a).await {
                Ok(Some(p)) if p.aviso.is_empty() => e.nota = format!("Crossref la tiene con el DOI {}.", p.doi),
                Ok(Some(p)) => {
                    e.doi_estado = "parecida".into();
                    e.nota = p.aviso;
                }
                // puede ser un libro, una tesis o un informe, que a menudo no están; o una referencia que no existe
                Ok(None) => {
                    e.doi_estado = "no_encontrada".into();
                    e.nota = NO_ENCONTRADA.into();
                }
                Err(_) => {}
            }
        }
    }
}

#[cfg(test)]
mod pruebas;
