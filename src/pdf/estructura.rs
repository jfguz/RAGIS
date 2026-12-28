//! De páginas sueltas a secciones, párrafos, título y referencias.
use super::*;

// ---------------------------------------------------------------- estructura

/// Nombre normal de una sección conocida («1. Materials and methods» → «Método»), o nada.
pub fn seccion_conocida(t: &str) -> Option<&'static str> {
    let n = crate::texto::normalizar(t);
    // numeración inicial: «1.», «2.1», «IV.», «3 |»
    let n = n.trim().trim_start_matches(|c: char| c.is_ascii_digit() || matches!(c, '.' | ' ' | '|' | ')' | '-' | '–' | '•' | '■'));
    let n = ["iv. ", "iii. ", "ii. ", "i. ", "vi. ", "v. "].iter().find_map(|r| n.strip_prefix(r)).unwrap_or(n);
    let n = n.trim_end_matches([':', '.', ' ']);
    let es = |v: &[&str]| v.contains(&n);
    if es(&["abstract", "resumen", "summary", "resumo"]) {
        Some("Resumen")
    } else if es(&["introduction", "introduccion", "background", "antecedentes", "introducao", "introduction and background"]) {
        Some("Introducción")
    } else if es(&["theoretical framework", "marco teorico", "literature review", "theoretical background", "revision de la literatura", "estado del arte", "related work"]) {
        Some("Marco teórico")
    } else if es(&["method", "methods", "metodo", "metodos", "methodology", "metodologia", "materials and methods", "material and methods", "materiales y metodos", "material y metodos",
                   "methods and materials", "patients and methods", "pacientes y metodos", "the present study", "present study", "diseno metodologico", "materiais e metodos",
                   "participants", "participantes", "sample", "muestra", "instruments", "instrumentos", "measures", "medidas", "procedure", "procedimiento", "statistical analysis",
                   "statistical analyses", "analisis estadistico", "data analysis", "analisis de datos", "study design", "diseno", "design", "data collection"]) {
        Some("Método")
    } else if es(&["results", "resultados", "findings", "hallazgos", "result"]) {
        Some("Resultados")
    } else if es(&["discussion", "discusion", "general discussion", "discussion and conclusion", "discussion and conclusions", "discusion y conclusiones", "results and discussion", "resultados y discusion",
                   "discussao", "discusion general"]) {
        Some("Discusión")
    } else if es(&["limitations", "limitaciones", "strengths and limitations", "limitations and future directions", "limitations and future research"]) {
        Some("Limitaciones")
    } else if es(&["conclusion", "conclusions", "conclusiones", "concluding remarks", "consideraciones finales", "conclusao", "conclusoes"]) {
        Some("Conclusiones")
    } else if es(&["references", "referencias", "bibliography", "bibliografia", "referencias bibliograficas", "literature cited", "works cited", "referencias"]) {
        Some("Referencias")
    } else if es(&["acknowledgements", "acknowledgments", "acknowledgement", "agradecimientos", "funding", "financiacion", "financiamiento", "conflict of interest", "conflicts of interest", "conflicto de intereses",
                   "declaration of competing interest", "declaration of competing interests", "competing interests", "author contributions", "credit authorship contribution statement", "data availability",
                   "data availability statement", "ethics statement", "ethical approval", "ethics approval", "publisher's note", "supplementary material", "supplementary materials", "supplementary information",
                   "author details", "author information", "about the authors", "orcid", "open access", "declarations", "generative ai statement", "authors' contributions", "consent for publication",
                   "ethics approval and consent to participate", "publisher’s note", "authors’ contributions", "availability of data and materials", "abbreviations"]) {
        Some("Otros")
    } else if es(&["keywords", "key words", "palabras clave", "palavras-chave", "descriptores"]) {
        Some("Palabras clave")
    } else if es(&["appendix", "appendices", "anexo", "anexos", "apendice", "appendix a", "supplementary appendix"]) {
        Some("Anexos")
    } else {
        None
    }
}

pub(super) fn tam_cuerpo(ps: &[Pagina]) -> f32 {
    let mut m: HashMap<i32, usize> = HashMap::new();
    for l in ps.iter().flat_map(|p| &p.lineas) {
        *m.entry((l.tam * 2.0).round() as i32).or_default() += l.texto.chars().count();
    }
    m.into_iter().max_by_key(|x| (x.1, x.0)).map(|x| x.0 as f32 / 2.0).unwrap_or(10.0)
}

pub(super) fn firma(t: &str) -> String {
    crate::texto::normalizar(t).chars().filter(|c| c.is_alphabetic()).collect()
}

/// Cabeceras y pies: líneas de los márgenes que se repiten en varias páginas, y números de página sueltos.
pub(super) fn repetidas(ps: &[Pagina]) -> HashMap<String, usize> {
    let mut m: HashMap<String, usize> = HashMap::new();
    for p in ps {
        let mut vistas = std::collections::HashSet::new();
        for l in p.lineas.iter().filter(|l| en_margen(l, p)) {
            let f = firma(&l.texto);
            if vistas.insert(f.clone()) {
                *m.entry(f).or_default() += 1;
            }
        }
    }
    m
}

pub(super) fn en_margen(l: &Linea, p: &Pagina) -> bool {
    l.abajo < p.alto * 0.11 || l.arriba > p.alto * 0.90
}

#[derive(Debug, Default)]
pub struct Estructura {
    /// Texto con marcas («<!-- página N -->», «# Sección») para `texto::trocear`.
    pub cuerpo: String,
    pub titulo: String,
    pub resumen: String,
    /// Texto de las dos primeras páginas, para buscar el DOI y comprobar el título.
    pub inicio: String,
    /// Páginas sin texto (escaneadas).
    pub vacias: Vec<usize>,
}

pub(super) fn es_vineta(t: &str) -> bool {
    t.starts_with(['•', '▪', '●', '–', '■'])
}

/// Título del artículo: el bloque con la letra más grande de la mitad superior de la primera página con texto.
pub(super) fn titulo_de(ps: &[Pagina]) -> String {
    for p in ps.iter().take(2) {
        let arriba: Vec<&Linea> = p.lineas.iter().filter(|l| l.arriba < p.alto * 0.62).collect();
        let mut tams: Vec<f32> = arriba.iter().filter(|l| l.texto.chars().filter(|c| c.is_alphabetic()).count() >= 6).map(|l| l.tam).collect();
        tams.sort_by(|a, b| b.total_cmp(a));
        tams.dedup_by(|a, b| (*a - *b).abs() < 0.3);
        for t in tams.into_iter().take(5) {
            let mut bloque: Vec<&str> = vec![];
            let mut ultimo: Option<&Linea> = None;
            for l in arriba.iter().filter(|l| (l.tam - t).abs() < 0.6) {
                // salto grande, o una línea que vuelve hacia arriba: es otro bloque (el nombre de la revista, un sello)
                if ultimo.is_some_and(|u| l.arriba - u.abajo > t * 1.6 || l.arriba < u.arriba - t * 0.5) {
                    if bloque.join(" ").split_whitespace().count() >= 4 {
                        break;
                    }
                    bloque.clear();
                }
                bloque.push(&l.texto);
                ultimo = Some(l);
            }
            let s = unir(&bloque);
            let n = s.split_whitespace().count();
            let bajo = crate::texto::normalizar(&s);
            let revista = ["journal of", "contents lists", "revista ", "volume ", "original article", "research article", "open access", "www.", "http", "issn", "doi", "universidad", "university"].iter().any(|x| bajo.starts_with(x))
                || bajo.contains("issn")
                || s.chars().filter(|c| c.is_ascii_digit()).count() * 4 > s.chars().count();
            if (4..=45).contains(&n) && !revista {
                return s;
            }
        }
        // todo en el mismo tamaño: el título es el primer bloque seguido en mayúsculas o en negrita
        for destaca in [(|l: &Linea| es_mayusculas(&l.texto)) as fn(&Linea) -> bool, |l| l.negrita] {
            for grupo in arriba.chunk_by(|a, b| destaca(a) == destaca(b)).filter(|g| destaca(g[0])) {
                let s = unir(&grupo.iter().map(|l| l.texto.as_str()).collect::<Vec<_>>());
                if (5..=45).contains(&s.split_whitespace().count()) && seccion_conocida(&s).is_none() && s.chars().filter(|c| c.is_ascii_digit()).count() < 5 {
                    return s;
                }
            }
        }
    }
    String::new()
}

pub(super) fn unir(ls: &[&str]) -> String {
    let mut s = String::new();
    for l in ls {
        pegar(&mut s, l);
    }
    s
}

/// Añade una línea a un párrafo: une las palabras partidas por guion al final de la línea.
pub(super) fn pegar(s: &mut String, l: &str) {
    if s.is_empty() {
        s.push_str(l);
        return;
    }
    let antes = s.chars().rev().nth(1);
    if s.ends_with('-') && antes.is_some_and(|c| c.is_lowercase()) && l.chars().next().is_some_and(|c| c.is_lowercase()) {
        s.pop();
    } else {
        s.push(' ');
    }
    s.push_str(l);
}

pub(super) fn termina(s: &str) -> bool {
    s.trim_end().ends_with(['.', '?', '!', ':', ';', '"', '”', '»', ')'])
}

/// Texto de un OCR (páginas separadas por \f) con las mismas marcas de página y sección.
pub fn estructura_de_texto(paginas: &[String]) -> Estructura {
    let mut e = Estructura::default();
    let mut en_referencias = false;
    for (i, p) in paginas.iter().enumerate() {
        e.cuerpo.push_str(&format!("<!-- página {} -->\n\n", i + 1));
        if i < 2 {
            e.inicio.push_str(p);
            e.inicio.push('\n');
        }
        let mut parrafo = String::new();
        for l in p.lines().map(str::trim) {
            let s = (l.chars().count() <= 60).then(|| seccion_conocida(l)).flatten().filter(|s| !matches!(*s, "Otros" | "Palabras clave"));
            let s = s.filter(|s| !(*s == "Referencias" && (i + 1) * 10 < paginas.len() * 3));
            if l.is_empty() || s.is_some() {
                if !parrafo.is_empty() {
                    e.cuerpo.push_str(parrafo.trim_start_matches('#'));
                    e.cuerpo.push_str("\n\n");
                    parrafo.clear();
                }
                if let Some(s) = s.filter(|_| !en_referencias) {
                    en_referencias = s == "Referencias";
                    e.cuerpo.push_str(&format!("# {s}\n\n"));
                }
            } else {
                pegar(&mut parrafo, l);
            }
        }
        if !parrafo.is_empty() {
            e.cuerpo.push_str(parrafo.trim_start_matches('#'));
            e.cuerpo.push_str("\n\n");
        }
    }
    e
}

/// Escribe una tabla en el texto. En una sección que no se indexa (los manuscritos llevan las tablas detrás de las
/// referencias) va en su propio apartado, y después se vuelve a la sección que estaba abierta.
fn poner_tabla(e: &mut Estructura, t: Option<&Tabla>, seccion: &str) {
    let Some(t) = t else { return };
    let fuera = matches!(seccion, "Referencias" | "Otros" | "Palabras clave" | "Resumen");
    if fuera {
        e.cuerpo.push_str("# Tablas\n\n");
    }
    e.cuerpo.push_str(t.markdown().trim_end());
    e.cuerpo.push_str("\n\n");
    if fuera {
        e.cuerpo.push_str(&format!("# {}\n\n", if seccion == "Otros" { "Agradecimientos" } else { seccion }));
    }
}

/// Reconstruye el texto con páginas, secciones y párrafos.
pub fn estructura(ps: &[Pagina]) -> Estructura {
    let cuerpo_tam = tam_cuerpo(ps);
    let rep = repetidas(ps);
    let tope = (ps.len() / 3).max(3);
    let titulo = titulo_de(ps);
    let clave_titulo = firma(&titulo);
    let mut e = Estructura { titulo, ..Default::default() };
    let mut parrafo = String::new();
    let mut seccion = "";
    let mut en_referencias = false;
    let cerrar = |parrafo: &mut String, seccion: &str, e: &mut Estructura| {
        // «#» inicial es una marca de nota, no un título
        let t = parrafo.trim().trim_start_matches('#').trim_start();
        if !t.is_empty() {
            if seccion == "Resumen" && e.resumen.chars().count() < 2500 {
                if !e.resumen.is_empty() {
                    e.resumen.push(' ');
                }
                e.resumen.push_str(t);
            }
            e.cuerpo.push_str(t);
            e.cuerpo.push_str("\n\n");
        }
        parrafo.clear();
    };
    let n_pag = ps.len();
    // tras las palabras clave, el texto sin título propio es la introducción
    let mut tras_claves = false;
    for (i, p) in ps.iter().enumerate() {
        if p.lineas.iter().map(|l| l.texto.chars().count()).sum::<usize>() < 25 {
            e.vacias.push(i + 1);
        }
        if i < 2 {
            for l in &p.lineas {
                e.inicio.push_str(&l.texto);
                e.inicio.push('\n');
            }
        }
        // un párrafo que sigue en la página siguiente se corta aquí: cada pasaje pertenece a una sola página
        cerrar(&mut parrafo, seccion, &mut e);
        e.cuerpo.push_str(&format!("<!-- página {} -->\n\n", i + 1));
        let mut previa: Option<&Linea> = None;
        let mut tablas = p.tablas.iter().peekable();
        for (k, l) in p.lineas.iter().enumerate() {
            // una tabla corta el texto por donde caiga: se espera a que acabe el párrafo que estaba abierto
            while tablas.peek().is_some_and(|t| t.antes_de <= k) && (parrafo.is_empty() || termina(&parrafo) && !parrafo.ends_with(':')) {
                cerrar(&mut parrafo, seccion, &mut e);
                poner_tabla(&mut e, tablas.next(), seccion);
            }
            let f = firma(&l.texto);
            if en_margen(l, p) && (f.chars().count() < 3 || rep.get(&f).is_some_and(|n| *n >= tope)) {
                continue;
            }
            let n_car = l.texto.chars().count();
            let mut conocida = (n_car <= 60).then(|| seccion_conocida(&l.texto)).flatten();
            // «Referencias» y los apartados finales solo valen hacia el final; un aviso de «Open access» en la primera
            // página no puede ocultar el artículo entero
            if (conocida == Some("Referencias") && (i + 1) * 10 < n_pag * 3) || (conocida == Some("Otros") && (i + 1) * 2 < n_pag) {
                conocida = None;
            }
            // «Abstract: texto…» o «Resumen. Texto…» en la misma línea
            let en_linea = conocida.is_none().then(|| cabeza_en_linea(&l.texto)).flatten();
            let destaca = l.negrita || l.tam > cuerpo_tam + 0.4 || es_mayusculas(&l.texto);
            let aislada = previa.is_none_or(|u| l.arriba < u.arriba || l.arriba - u.abajo > l.tam * 0.25);
            let letras_n = l.texto.chars().filter(|c| c.is_alphabetic()).count();
            let sub = conocida.is_none()
                && en_linea.is_none()
                && (l.tam > cuerpo_tam + 0.9 || (l.negrita && aislada))
                && (4..=110).contains(&n_car)
                && letras_n * 10 >= n_car * 7
                && !termina(&l.texto)
                && l.texto.starts_with(|c: char| c.is_uppercase() || c.is_ascii_digit() || c == '¿')
                && !(i == 0 && clave_titulo.contains(&f));
            if let Some(s) = conocida.filter(|_| destaca || aislada) {
                // dentro de las referencias solo las cierra otra sección conocida y destacada
                if !en_referencias || (destaca && matches!(s, "Anexos" | "Otros" | "Discusión" | "Resultados" | "Conclusiones")) {
                    cerrar(&mut parrafo, seccion, &mut e);
                    tras_claves = s == "Palabras clave";
                    seccion = s;
                    en_referencias = s == "Referencias";
                    e.cuerpo.push_str(&format!("# {}\n\n", if s == "Otros" { "Agradecimientos" } else { s }));
                    previa = Some(l);
                    continue;
                }
            }
            if let Some((s, resto)) = en_linea.filter(|_| !en_referencias) {
                cerrar(&mut parrafo, seccion, &mut e);
                tras_claves = s == "Palabras clave";
                seccion = s;
                e.cuerpo.push_str(&format!("# {s}\n\n"));
                parrafo.push_str(resto);
                previa = Some(l);
                continue;
            }
            // ¿empieza un párrafo? salto vertical, cambio de letra, sangría tras punto o viñeta
            let nuevo = match previa {
                None => true,
                Some(u) => {
                    let salto = l.arriba - u.abajo;
                    if l.arriba < u.arriba - l.tam {
                        termina(&parrafo) // columna siguiente
                    } else {
                        salto > l.tam * 0.75 || (l.tam - u.tam).abs() > 1.2 || es_vineta(&l.texto) || (l.izq - u.izq > l.tam * 0.8 && l.izq - u.izq < l.tam * 4.0 && termina(&parrafo))
                    }
                }
            };
            if tras_claves && !parrafo.is_empty() && (nuevo || sub) {
                cerrar(&mut parrafo, seccion, &mut e);
                tras_claves = false;
                seccion = "Introducción";
                e.cuerpo.push_str("# Introducción\n\n");
            }
            if sub && !en_referencias {
                let sigue = previa.is_some_and(|u| (u.tam - l.tam).abs() < 0.3 && u.negrita == l.negrita && l.arriba >= u.arriba && l.arriba - u.abajo < l.tam) && parrafo.ends_with(':');
                if sigue {
                    parrafo.pop(); // subtítulo de dos líneas
                    pegar(&mut parrafo, &l.texto);
                } else {
                    cerrar(&mut parrafo, seccion, &mut e);
                    // se queda con el texto que sigue, sin cambiar la sección
                    parrafo.push_str(&l.texto);
                }
                parrafo.push(':');
                previa = Some(l);
                continue;
            }
            if nuevo && !parrafo.ends_with(':') {
                cerrar(&mut parrafo, seccion, &mut e);
            }
            pegar(&mut parrafo, &l.texto);
            previa = Some(l);
        }
        if tablas.peek().is_some() {
            cerrar(&mut parrafo, seccion, &mut e);
            tablas.for_each(|t| poner_tabla(&mut e, Some(t), seccion));
        }
    }
    cerrar(&mut parrafo, seccion, &mut e);
    e.resumen = e.resumen.trim().chars().take(4000).collect();
    e
}

pub(super) fn es_mayusculas(t: &str) -> bool {
    let l: Vec<char> = t.chars().filter(|c| c.is_alphabetic()).collect();
    l.len() >= 4 && l.iter().all(|c| c.is_uppercase())
}

/// «Abstract: We studied…» → (Resumen, «We studied…»).
pub(super) fn cabeza_en_linea(t: &str) -> Option<(&'static str, &str)> {
    let i = t.find([':', '.', '—', '–'])?;
    let (a, b) = (t.get(..i)?, t.get(i..)?);
    if a.chars().count() > 22 || !a.starts_with(|c: char| c.is_uppercase()) {
        return None;
    }
    let n = crate::texto::normalizar(a);
    let s = match n.trim() {
        "abstract" | "resumen" | "summary" | "resumo" => "Resumen",
        "keywords" | "palabras clave" | "key words" | "palavras-chave" | "descriptores" => "Palabras clave",
        _ => return None,
    };
    let resto = b.trim_start_matches([':', '.', '—', '–', ' ']);
    (!resto.is_empty()).then_some((s, resto))
}
