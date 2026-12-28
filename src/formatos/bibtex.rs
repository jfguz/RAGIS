//! BibTeX y BibLaTeX: leer y escribir.
use super::personas::entre_llaves;
use super::*;
use std::collections::HashMap;

pub fn leer_bibtex(texto: &str) -> Vec<Referencia> {
    leer_bibtex_con_claves(texto).into_iter().map(|x| x.1).collect()
}

/// Cada entrada con su clave («steger2006»), para emparejarla con `\\cite{steger2006}` o `[@steger2006]`.
pub fn leer_bibtex_con_claves(texto: &str) -> Vec<(String, Referencia)> {
    leer_bibtex_con_avisos(texto).0
}

/// Una entrada como viene: los valores conservan sus llaves y sus órdenes de LaTeX.
struct Entrada {
    tipo: String,
    clave: String,
    campos: Vec<(String, String)>,
}

impl Entrada {
    fn crudo(&self, n: &str) -> &str {
        self.campos.iter().find(|(k, _)| k == n).map_or("", |x| x.1.trim())
    }
    fn campo(&self, n: &str) -> String {
        tex::a_texto(self.crudo(n))
    }
    fn uno(&self, v: &[&str]) -> String {
        v.iter().map(|k| self.campo(k)).find(|x| !x.is_empty()).unwrap_or_default()
    }
}

/// Y lo que no se pudo leer bien: (de qué entrada, qué le pasa).
pub fn leer_bibtex_con_avisos(texto: &str) -> (Vec<(String, Referencia)>, Avisos) {
    let cs: Vec<char> = texto.chars().collect();
    let (mut entradas, mut avisos, mut macros) = (vec![], vec![], HashMap::new());
    let mut i = 0;
    while let Some(p) = cs[i..].iter().position(|&c| c == '@') {
        i += p + 1;
        let tipo: String = cs[i..].iter().take_while(|c| c.is_ascii_alphabetic()).collect::<String>().to_lowercase();
        let mut l = Lector { cs: &cs, i: i + tipo.len(), macros: &macros, rotos: 0 };
        l.blancos();
        let Some(cierre) = (match cs.get(l.i) { Some('{') => Some('}'), Some('(') => Some(')'), _ => None }).filter(|_| !tipo.is_empty()) else { continue };
        match tipo.as_str() {
            "comment" | "preamble" => i = l.hasta_cerrar().unwrap_or(l.i),
            "string" => {
                l.i += 1;
                let v = l.campos(cierre);
                i = l.i;
                macros.extend(v);
            }
            _ => {
                l.i += 1;
                let clave = l.clave(cierre);
                let campos = l.campos(cierre);
                let rotos = l.rotos;
                i = l.i;
                let e = Entrada { tipo, clave, campos };
                if rotos > 0 {
                    avisos.push((e.clave.clone(), "Tiene llaves o comillas sin cerrar: comprueba sus datos.".to_string()));
                }
                entradas.push(e);
            }
        }
    }
    heredar(&mut entradas);
    let mut v = vec![];
    for e in &entradas {
        let r = referencia(e);
        if r.titulo.is_empty() {
            avisos.push((e.clave.clone(), "No tiene título.".into()));
            continue;
        }
        if personas_crudas(e.crudo("author")).iter().any(|a| a == "others") {
            avisos.push((e.clave.clone(), "La lista de autores acaba en «others»: faltan nombres.".into()));
        }
        if ["editor", "translator"].iter().any(|c| personas_crudas(e.crudo(c)).iter().any(|a| a == "others")) {
            avisos.push((e.clave.clone(), "La lista de editores o traductores acaba en «others»: faltan nombres.".into()));
        }
        v.push((e.clave.clone(), r));
    }
    (v, avisos)
}

struct Lector<'a> {
    cs: &'a [char],
    i: usize,
    macros: &'a HashMap<String, String>,
    /// Valores sin cerrar que hubo que cortar al final de su línea.
    rotos: usize,
}

impl Lector<'_> {
    fn blancos(&mut self) {
        while self.cs.get(self.i).is_some_and(|c| c.is_whitespace()) {
            self.i += 1;
        }
    }

    /// Tras unas comillas: ¿acaba ahí el campo? En `title = "El "sentido" de la vida"`, que BibTeX no admite pero circula, las de
    /// dentro no lo cierran.
    fn cierra_aqui(&self, k: usize, cierre: char) -> bool {
        let sigue = |mut k: usize| {
            while self.cs.get(k).is_some_and(|c| c.is_whitespace()) {
                k += 1;
            }
            k
        };
        // «nombre =»
        let campo = |k: usize| {
            let n = self.cs[k.min(self.cs.len())..].iter().take_while(|c| c.is_alphanumeric() || matches!(c, '-' | '_' | ':')).count();
            n > 0 && self.cs.get(sigue(k + n)) == Some(&'=')
        };
        let k = sigue(k);
        match self.cs.get(k) {
            None | Some('#') => true,
            Some(c) if *c == cierre => true,
            Some(',') => {
                let k = sigue(k + 1);
                campo(k) || self.cs.get(k).is_none_or(|c| *c == cierre || matches!(c, '@' | '%'))
            }
            Some(_) => campo(k),
        }
    }

    /// ¿Empieza aquí, a principio de línea, otra entrada? Ahí acaba la de antes aunque no se cerrara.
    fn otra_entrada(&self, k: usize) -> bool {
        self.cs[k] == '@'
            && self.cs[..k].iter().rev().find(|c| **c == '\n' || !c.is_whitespace()).is_none_or(|c| *c == '\n')
            && {
                let letras = self.cs[k + 1..].iter().take_while(|c| c.is_ascii_alphabetic()).count();
                letras > 2 && self.cs[k + 1 + letras..].iter().find(|c| !c.is_whitespace()).is_some_and(|c| matches!(c, '{' | '('))
            }
    }

    /// Dónde sigue el texto, saltado el grupo de llaves o paréntesis que empieza aquí.
    fn hasta_cerrar(&self) -> Option<usize> {
        let (abre, cierra) = if self.cs[self.i] == '(' { ('(', ')') } else { ('{', '}') };
        let mut nivel = 0i32;
        for k in self.i..self.cs.len() {
            let c = self.cs[k];
            nivel += i32::from(c == abre) - i32::from(c == cierra);
            if nivel == 0 {
                return Some(k + 1);
            }
            if self.otra_entrada(k) {
                return None;
            }
        }
        None
    }

    fn clave(&mut self, cierre: char) -> String {
        let fin = self.cs[self.i..].iter().position(|c| *c == ',' || *c == cierre || *c == '=').map_or(self.cs.len(), |p| self.i + p);
        // sin clave: lo primero ya es un campo
        if self.cs.get(fin) == Some(&'=') {
            return String::new();
        }
        let k = self.cs[self.i..fin].iter().collect::<String>().trim().to_string();
        self.i = fin;
        k
    }

    /// «title = {Un {T}ítulo}, year = 2020» hasta el cierre de la entrada, que se consume.
    fn campos(&mut self, cierre: char) -> Vec<(String, String)> {
        let mut v: Vec<(String, String)> = vec![];
        loop {
            while self.cs.get(self.i).is_some_and(|c| c.is_whitespace() || *c == ',') {
                self.i += 1;
            }
            let Some(&c) = self.cs.get(self.i) else { return v };
            if c == cierre {
                self.i += 1;
                return v;
            }
            if self.otra_entrada(self.i) {
                self.rotos += 1;
                return v;
            }
            let ini = self.i;
            let nombre: String = self.cs[ini..].iter().take_while(|c| c.is_alphanumeric() || "-_:+.".contains(**c)).collect();
            self.i += nombre.chars().count();
            self.blancos();
            if nombre.is_empty() || self.cs.get(self.i) != Some(&'=') {
                // ni un campo ni el final: se sigue en la línea siguiente
                self.rotos += 1;
                self.i = self.fin_de_linea(ini).max(ini + 1);
                continue;
            }
            self.i += 1;
            let desde = self.i;
            let valor = match self.valor(cierre) {
                Some(x) => x,
                None => {
                    self.rotos += 1;
                    let fin = self.fin_de_linea(desde);
                    let t: String = self.cs[desde..fin].iter().collect();
                    self.i = fin;
                    let t = t.trim().trim_end_matches(',').trim_end();
                    let t = t.strip_prefix(['{', '"']).unwrap_or(t);
                    t.strip_suffix(['}', '"']).unwrap_or(t).to_string()
                }
            };
            v.push((nombre.to_lowercase(), valor));
            if self.rotos > 50 {
                return v;
            }
        }
    }

    fn fin_de_linea(&self, desde: usize) -> usize {
        self.cs[desde..].iter().position(|c| *c == '\n').map_or(self.cs.len(), |p| desde + p)
    }

    /// Uno o varios trozos unidos con «#». `None` si no se cierra o si detrás no viene lo que toca.
    fn valor(&mut self, cierre: char) -> Option<String> {
        let mut s = String::new();
        loop {
            self.blancos();
            let c = *self.cs.get(self.i)?;
            if c == '{' {
                let fin = self.hasta_cerrar()?;
                s.extend(&self.cs[self.i + 1..fin - 1]);
                self.i = fin;
            } else if c == '"' {
                let mut nivel = 0i32;
                let mut k = self.i + 1;
                loop {
                    match *self.cs.get(k)? {
                        '{' => nivel += 1,
                        '}' => nivel -= 1,
                        '"' if nivel == 0 && self.cierra_aqui(k + 1, cierre) => break,
                        _ if self.otra_entrada(k) => return None,
                        _ => {}
                    }
                    k += 1;
                }
                s.extend(&self.cs[self.i + 1..k]);
                self.i = k + 1;
            } else {
                let t: String = self.cs[self.i..].iter().take_while(|c| !c.is_whitespace() && !matches!(c, ',' | '#' | '{' | '}' | '"') && **c != cierre).collect();
                self.i += t.chars().count();
                // un número, un mes o una abreviatura de `@string`
                s.push_str(self.macros.get(&t.to_lowercase()).unwrap_or(&t));
            }
            self.blancos();
            match self.cs.get(self.i) {
                Some('#') => self.i += 1,
                None | Some(',') => return Some(s),
                Some(c) if *c == cierre => return Some(s),
                // falta la coma, pero lo que sigue es otro campo
                Some(c) if c.is_ascii_alphabetic() => {
                    let resto = &self.cs[self.i..];
                    let n = resto.iter().take_while(|c| c.is_ascii_alphabetic()).count();
                    return (resto[n..].iter().find(|c| !c.is_whitespace()) == Some(&'=')).then_some(s);
                }
                _ => return None,
            }
        }
    }
}

/// Lo que un capítulo no dice y sí su libro (`crossref`).
fn heredar(v: &mut [Entrada]) {
    let por_clave: HashMap<String, usize> = v.iter().enumerate().map(|(i, e)| (e.clave.to_lowercase(), i)).collect();
    for i in 0..v.len() {
        let Some(&p) = por_clave.get(&v[i].crudo("crossref").to_lowercase()).filter(|p| **p != i && !v[i].crudo("crossref").is_empty()) else { continue };
        let de_el: Vec<(String, String)> = v[p].campos.iter().filter(|(k, _)| !matches!(k.as_str(), "crossref" | "author" | "abstract" | "keywords" | "doi" | "url" | "pages")).cloned().collect();
        for (k, x) in de_el {
            let k = match k.as_str() { "title" => "booktitle".into(), "subtitle" => "booksubtitle".into(), _ => k };
            if v[i].crudo(&k).is_empty() {
                v[i].campos.push((k, x));
            }
        }
    }
}

/// «Diener, Ed and Oishi, Shigehiro»: cada uno con sus llaves. Un «and» dentro de llaves es del nombre.
fn personas_crudas(t: &str) -> Vec<String> {
    let mut v = vec![String::new()];
    let mut nivel = 0i32;
    for p in t.split_whitespace() {
        if nivel == 0 && p.eq_ignore_ascii_case("and") {
            v.push(String::new());
            continue;
        }
        nivel += p.matches('{').count() as i32 - p.matches('}').count() as i32;
        let u = v.last_mut().expect("tiene al menos uno");
        if !u.is_empty() {
            u.push(' ');
        }
        u.push_str(p);
    }
    v.retain(|x| !x.is_empty());
    v
}

/// «Diener, Ed and Oishi, Shigehiro» → «Diener, Ed; Oishi, Shigehiro». Un nombre entero entre llaves es una institución.
fn personas(t: &str) -> String {
    let mut v = vec![];
    for a in personas_crudas(t).into_iter().filter(|a| a != "others") {
        let Some(dentro) = entre_llaves(&a) else {
            let n = tex::a_texto(&a).replace(';', ",");
            // «Juan {de la Cruz}»: lo que va entre llaves al final es el apellido
            let apellido = a.rfind(" {").filter(|i| !a.contains(',') && entre_llaves(&a[i + 1..]).is_some_and(|x| !x.starts_with('\\')));
            v.push(match apellido {
                Some(i) => format!("{}, {}", tex::a_texto(&a[i + 1..]), tex::a_texto(&a[..i])),
                None if n.contains(',') => n,
                None => invertir_nombre(&n),
            });
            continue;
        };
        // «{{Frankl, Viktor}}» y «{{Uno, Ana and Dos, Eva}}»: llaves de más alrededor de personas
        let todos = personas_crudas(dentro);
        if todos.len() > 1 && todos.iter().all(|x| x.contains(',')) {
            v.push(personas(dentro));
        } else {
            let n = tex::a_texto(dentro);
            let de_persona = n.matches(',').count() == 1 && n.split_whitespace().count() <= 4 && !es_institucion(&n.replace(',', ""));
            v.push(if de_persona { n } else { institucion(&n) });
        }
    }
    v.join("; ")
}

fn referencia(e: &Entrada) -> Referencia {
    let (campo, uno) = (|n: &str| e.campo(n), |v: &[&str]| e.uno(v));
    let clase = match e.tipo.as_str() {
        "book" | "collection" | "proceedings" | "mvbook" | "mvcollection" | "mvproceedings" | "booklet" | "manual" | "mvreference" | "reference" => "book",
        "incollection" | "inbook" | "inreference" | "bookinbook" | "suppbook" | "suppcollection" => "chapter",
        "phdthesis" | "mastersthesis" | "thesis" => "thesis",
        "inproceedings" | "conference" => "conference",
        "techreport" | "report" => "report",
        _ => "article",
    };
    let casa = uno(&["publisher", "institution", "organization"]);
    let arxiv = [e.crudo("archiveprefix"), e.crudo("eprinttype")].iter().any(|x| x.eq_ignore_ascii_case("arxiv"));
    let url = [tex::literal(e.crudo("url")), tex::literal(e.crudo("howpublished"))].into_iter().find(|u| u.starts_with("http")).unwrap_or_default();
    let doi = texto::limpiar_doi(&tex::literal(e.crudo("doi")));
    let genero = match (e.tipo.as_str(), campo("type")) {
        ("phdthesis", g) if g.is_empty() => "Tesis de doctorado".into(),
        ("mastersthesis", g) if g.is_empty() => "Tesis de maestría".into(),
        (_, g) if clase == "thesis" => Some(super::genero(&g, false)).filter(|x| x != "Tesis").unwrap_or_default(),
        ("techreport" | "report", g) => g,
        _ => String::new(),
    };
    let web = match e.tipo.as_str() {
        "online" | "www" | "electronic" | "webpage" => true,
        "misc" => !url.is_empty() && campo("journal").is_empty(),
        _ => false,
    };
    let libro = if clase == "article" {
        Libro { genero: if web && doi.is_empty() && !arxiv { WEB.into() } else { String::new() }, ..Default::default() }
    } else {
        Libro {
            editores: personas(e.crudo("editor")),
            editorial: if matches!(clase, "chapter" | "conference") { casa.clone() } else if clase == "thesis" { uno(&["archive", "repository", "library"]) } else { String::new() },
            edicion: campo("edition"),
            lugar: uno(&["address", "location"]),
            genero,
            isbn: identificar::isbn(&campo("isbn")).unwrap_or_default(),
            traductores: personas(e.crudo("translator")),
            anio_original: super::anio_original(&uno(&["origdate", "origyear", "originalyear", "originaldate"])),
            en_prensa: false,
        }
    };
    let con_subtitulo = |t: &str, s: &str| match (campo(t), campo(s)) {
        (t, s) if s.is_empty() || t.is_empty() => t,
        (t, s) => format!("{}{} {s}", t.trim_end_matches([':', '.']), if t.ends_with(['?', '!']) { "" } else { ":" }),
    };
    let revista = match clase {
        "book" | "report" if casa.is_empty() => campo("booktitle"),
        "book" | "report" => casa,
        "thesis" => uno(&["school", "institution", "publisher"]),
        "article" => {
            let r = uno(&["journal", "journaltitle", "booktitle"]);
            // una página web o un preprint: el sitio o el repositorio
            if !r.is_empty() { r } else if arxiv { "arXiv".into() } else if matches!(e.tipo.as_str(), "article" | "") { r } else { uno(&["organization", "publisher", "institution", "howpublished"]) }
        }
        _ => [con_subtitulo("booktitle", "booksubtitle"), uno(&["journal", "journaltitle"])].into_iter().find(|x| !x.is_empty()).unwrap_or_default(),
    };
    Referencia {
        etiquetas: String::new(),
        apuntes: apuntes::de_trozos(&campo("annote")),
        titulo: con_subtitulo("title", "subtitle"),
        autores: personas(e.crudo("author")),
        anio: texto::primer_anio(&campo("year")).or_else(|| texto::primer_anio(&campo("date"))),
        revista: if revista.starts_with("http") { String::new() } else { revista },
        resumen: campo("abstract"),
        volumen: campo("volume"),
        numero: uno(&["number", "issue"]),
        paginas: campo("pages").replace(['–', '—'], "-"),
        tipo: clase.into(),
        clave: String::new(),
        otro_id: identificar::elegir(&doi, &[campo("isbn"), if campo("pmid").is_empty() { String::new() } else { format!("PMID {}", campo("pmid")) }, if arxiv { format!("arXiv:{}", tex::literal(e.crudo("eprint"))) } else { String::new() }, url]),
        doi,
        libro,
    }
    .con_prensa(&[&campo("year"), &campo("date"), &campo("pubstate")])
}

/// Una institución va entre llaves: si no, «World Medical Association» se lee como nombre y apellido.
fn unidas(t: &str) -> String {
    t.split(';').map(str::trim).filter(|a| !a.is_empty()).map(|a| if es_institucion(a) { format!("{{{}}}", tex::escapar(&sin_marca(a))) } else { tex::escapar(a) }).collect::<Vec<_>>().join(" and ")
}

/// Un DOI o una dirección no se escapan: BibLaTeX los toma tal cual. Unas llaves sin pareja romperían la entrada.
fn sin_escapar(t: &str) -> String {
    if t.matches('{').count() == t.matches('}').count() { t.to_string() } else { t.replace('{', "%7B").replace('}', "%7D") }
}

/// Para citar en otros programas, con las siglas del título protegidas.
pub fn escribir_bibtex(refs: &[Referencia]) -> String {
    escribir(refs, false)
}

/// Para llevarse la biblioteca entera: también los resúmenes.
pub fn bibtex_con_resumen(refs: &[Referencia]) -> String {
    escribir(refs, true)
}

/// Para la biblioteca que escribe los estilos: ella decide las mayúsculas, menos las de «p53», «pH» o «McDonald».
pub fn bibtex_de_estilos(r: &Referencia) -> String {
    escribir(std::slice::from_ref(r), false)
}

fn escribir(refs: &[Referencia], resumen: bool) -> String {
    let mut usadas = std::collections::HashSet::new();
    let mut s = String::new();
    for r in refs {
        let base = if r.clave.is_empty() { clave_de_cita(r.firma(), r.anio) } else { r.clave.clone() };
        // clave única: steger2006, steger2006a … steger2006z, steger2006aa … (sin límite: antes, con más de
        // 255 obras con la misma clave, p. ej. textos sin autor ni año, el contador se desbordaba y no terminaba)
        let clave = clave_libre(&base, &mut usadas);
        let genero = genero(&r.libro.genero, false);
        let tipo = match r.tipo.as_str() {
            "book" => "book",
            "chapter" => "incollection",
            "thesis" if genero == "Tesis de maestría" => "mastersthesis",
            "thesis" => "phdthesis",
            "conference" => "inproceedings",
            "report" => "techreport",
            _ if es_web(r) => "online",
            _ => "article",
        };
        // la revista guarda la editorial en un libro, la universidad en una tesis y quién lo publica en un informe (como al leer)
        let campo_revista = match tipo {
            "article" => "journal",
            "book" => "publisher",
            "phdthesis" | "mastersthesis" => "school",
            "techreport" => "institution",
            "online" => "organization",
            _ => "booktitle",
        };
        s.push_str(&format!("@{tipo}{{{clave},\n"));
        let e = |t: &str| tex::escapar(t.trim());
        let titulo = tex::con_siglas(&e(&r.titulo));
        let mut campos = vec![("title", titulo), ("author", unidas(&r.autores)), ("year", if r.anio.is_some() || r.en_prensa() { r.fecha(true) } else { String::new() }), ("pubstate", if r.en_prensa() { "inpress".into() } else { String::new() }), (campo_revista, e(&r.revista))];
        if !matches!(tipo, "article" | "online") {
            campos.push(("editor", unidas(&r.libro.editores)));
            campos.push(("translator", unidas(&r.libro.traductores)));
            campos.push(("origdate", e(&r.libro.anio_original)));
            campos.push(("edition", e(&r.libro.edicion)));
            campos.push(("archive", if r.tipo == "thesis" { e(&r.libro.editorial) } else { String::new() }));
            campos.push(("publisher", if r.es_parte() || (tipo == "book" && r.revista.is_empty()) { e(&r.libro.editorial) } else { String::new() }));
            campos.push(("address", e(&r.libro.lugar)));
            // «tipo» dice qué es: sin él, BibTeX da por tesis doctoral cualquiera
            campos.push(("type", if r.tipo == "thesis" { genero } else { e(&r.libro.genero) }));
        }
        let es_isbn = r.otro_id.starts_with("isbn:");
        campos.extend([("volume", e(&r.volumen)), ("number", e(&r.numero)), ("pages", r.paginas.replace("--", "-").replace('-', "--")), ("doi", sin_escapar(&r.doi)), (if es_isbn { "isbn" } else { "url" }, sin_escapar(&ris::sin_prefijo(&r.otro_id)))]);
        if !es_isbn {
            campos.push(("isbn", r.libro.isbn.clone()));
        }
        if resumen {
            campos.push(("abstract", e(&r.resumen)));
            campos.push(("keywords", e(&r.etiquetas)));
        }
        campos.push(("annote", e(&apuntes::en_trozos(&r.apuntes, false).join(" "))));
        for (k, v) in campos {
            if !v.is_empty() {
                s.push_str(&format!("  {k} = {{{v}}},\n"));
            }
        }
        s.push_str("}\n\n");
    }
    s
}
