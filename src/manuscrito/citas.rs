//! La lista de referencias y las citas dentro del texto.
use super::*;

// ---------------------------------------------------------------- referencias

#[derive(Serialize, Debug, Clone, Default)]
pub struct Entrada {
    /// Clave de BibTeX, o número en las listas numeradas.
    pub clave: String,
    pub texto: String,
    pub autores: String,
    pub anio: Option<i64>,
    pub titulo: String,
    pub doi: String,
    /// Documento de la biblioteca, y si se tiene su texto.
    pub doc_id: Option<i64>,
    pub con_texto: bool,
    pub citada: bool,
    /// verificado | discrepante | no_existe | sin_metadatos | sin_comprobar | sin_doi | no_encontrada | parecida | «» (no se ha mirado)
    pub doi_estado: String,
    pub nota: String,
    pub retractada: bool,
    #[serde(skip)]
    pub(super) referencia: Referencia,
}

impl Entrada {
    pub(super) fn de(clave: &str, r: Referencia) -> Entrada {
        Entrada { clave: clave.into(), texto: formatos::apa(&r).0, autores: r.autores.clone(), anio: r.anio, titulo: r.titulo.clone(), doi: r.doi.clone(), referencia: r, ..Default::default() }
    }
}

pub(super) fn re(celda: &'static OnceLock<Regex>, patron: &str) -> &'static Regex {
    celda.get_or_init(|| Regex::new(patron).expect("patrón"))
}

/// Sin acentos, guiones ni apóstrofos: «O'Súilleabháin» y «García-López» se escriben de muchas maneras.
pub(super) fn apellido(t: &str) -> String {
    texto::normalizar(t).split(|c: char| !c.is_alphanumeric()).filter(|x| !x.is_empty()).collect::<Vec<_>>().join(" ")
}

/// «Apellido» del primer autor, en minúsculas y sin acentos.
pub(super) fn primer_apellido(autores: &str) -> String {
    apellido(autores.split(';').next().unwrap_or("").split(',').next().unwrap_or(""))
}

/// Una línea de la lista de referencias: APA («Autor, A. (2006). Título…») o Vancouver («3. Autor A. Título. Rev. 2006;…»).
pub(super) fn leer_entrada(linea: &str) -> Option<Entrada> {
    static NUM: OnceLock<Regex> = OnceLock::new();
    static ANIO_APA: OnceLock<Regex> = OnceLock::new();
    static ANIO: OnceLock<Regex> = OnceLock::new();
    let linea = linea.trim().trim_start_matches(['-', '*', '•', '#', ' ']).replace(['*', '_'], "");
    if linea.chars().count() < 25 {
        return None;
    }
    let (clave, cuerpo) = match re(&NUM, r"^\[?(\d{1,3})[\].)]+\s+(.+)$").captures(&linea) {
        Some(c) => (c[1].to_string(), c[2].to_string()),
        None => (String::new(), linea.clone()),
    };
    let doi = verificar::extraer_dois(&cuerpo).into_iter().next().unwrap_or_default();
    let (autores, anio, titulo) = match re(&ANIO_APA, r"\((?:ca?\. ?)?(?:\d{3,4}(?: a\. ?C\.)?/)?((?:19|20|18)\d{2})[a-z]?(?:[,/][^)]*)?\)|\((?:s\. ?f\.|n\. ?d\.|en prensa|in press)(?:-[a-z])?\)").captures(&cuerpo) {
        Some(c) => {
            let m = c.get(0)?;
            let antes = cuerpo[..m.start()].trim().trim_end_matches('.').to_string();
            let titulo = verificar::titulo_apa(&cuerpo).unwrap_or_else(|| cuerpo[m.end()..].trim_start_matches(['.', ' ']).split(". ").next().unwrap_or("").to_string());
            (antes, c.get(1).and_then(|y| y.as_str().parse().ok()), titulo)
        }
        None => {
            let anio = re(&ANIO, r"\b((?:19|20)\d{2})\b").captures(&cuerpo)?[1].parse().ok();
            let mut p = cuerpo.splitn(3, ". ");
            (p.next()?.to_string(), anio, p.next().unwrap_or("").to_string())
        }
    };
    if !autores.chars().any(char::is_alphabetic) {
        return None;
    }
    // en la lista, «Steger, M. F., Frazier, P., & Oishi, S.»: solo hace falta el primer autor, para emparejar
    let primero = autores.split([',', '&']).next().unwrap_or("").trim().to_string();
    let primero = if clave.is_empty() { primero } else { primero.split(' ').filter(|x| x.chars().count() > 2 || x.chars().any(char::is_lowercase)).collect::<Vec<_>>().join(" ") };
    let referencia = Referencia { titulo: titulo.clone(), autores: primero.clone(), anio, doi: doi.clone(), ..Default::default() };
    Some(Entrada { clave, texto: cuerpo, autores: primero, anio, titulo, doi, referencia, ..Default::default() })
}

/// Separa el cuerpo de la lista de referencias del final.
pub(super) fn partir(t: &str) -> (String, Vec<Entrada>) {
    static TIT: OnceLock<Regex> = OnceLock::new();
    let titulo = re(&TIT, r"^(?:\d+\.?\s*)?(referencias(?: bibliograficas)?|bibliografia|lista de referencias|literatura citada|references(?: cited)?|reference list|bibliography|works cited|literature cited|referencias bibliograficas citadas|fuentes consultadas)\s*[:.]?$");
    let lineas: Vec<&str> = t.lines().collect();
    let corte = lineas.iter().rposition(|l| titulo.is_match(&texto::normalizar(l.trim().trim_matches(['#', '*', '_', ' ']))));
    let Some(corte) = corte else { return (t.to_string(), vec![]) };
    let mut entradas = vec![];
    let mut resto = vec![];
    let mut fin = false;
    for l in &lineas[corte + 1..] {
        let cabecera = l.trim_start().starts_with('#');
        fin = fin || (cabecera && !entradas.is_empty());
        if fin {
            resto.push(*l);
        } else if let Some(e) = leer_entrada(l) {
            entradas.push(e);
        }
    }
    if entradas.len() < 2 {
        return (t.to_string(), vec![]);
    }
    (format!("{}\n\n{}", lineas[..corte].join("\n"), resto.join("\n")), entradas)
}

// ---------------------------------------------------------------- citas en el texto

#[derive(Debug, Clone, PartialEq)]
pub(super) enum Clase {
    Clave(String),
    Numero(usize),
    AutorAnio(String, i64),
}

#[derive(Debug, Clone, PartialEq)]
pub(super) struct Cita {
    pub(super) clase: Clase,
    pub(super) pagina: Option<i64>,
    pub(super) visible: String,
}

#[derive(Debug, PartialEq)]
pub(super) struct Grupo {
    /// Dónde empieza y acaba en la frase (en bytes).
    pub(super) tramo: std::ops::Range<usize>,
    pub(super) citas: Vec<Cita>,
    /// «Steger et al. (2006) hallaron…»: el autor es parte de la oración.
    pub(super) narrativa: bool,
}

pub(super) fn pagina_de(t: &str) -> Option<i64> {
    static P: OnceLock<Regex> = OnceLock::new();
    re(&P, r"(?i)(?:\bpp?\.?~?\s*|\bp[aá]gs?\.?\s*)(\d{1,4})").captures(t).and_then(|c| c[1].parse().ok())
}

/// ¿Lo que va delante del año es un mes, una estación o el momento de la medida? «(May, 1953)» lleva coma y es Rollo May; «May 2020» es una fecha.
fn es_una_fecha(antes: &str) -> bool {
    static F: OnceLock<Regex> = OnceLock::new();
    re(&F, r"\b(january|february|march|april|may|june|july|august|september|october|november|december|spring|summer|autumn|fall|winter|enero|febrero|marzo|abril|mayo|junio|julio|agosto|sep?tiembre|octubre|noviembre|diciembre|primavera|verano|otono|invierno|janeiro|fevereiro|marco|maio|junho|julho|setembro|outubro|novembro|dezembro|verao|outono|inverno)( (de|of|do))?\s+\(?$|^\W*(baseline|follow-?up|linea base|seguimiento|linha de base)\b")
        .is_match(&texto::normalizar(antes))
}

/// Autores y años de una cita: «Steger et al., 2006, p. 4» → (steger, 2006).
pub(super) fn partes_autor(t: &str) -> Vec<Cita> {
    static A: OnceLock<Regex> = OnceLock::new();
    let r = re(&A, r"^\s*(?:\(?(?i:v[eé]ase(?: tambi[eé]n)?|ver|cf\.|p\. ?ej\.,?|e\.g\.,?|por ejemplo,?|see(?: also)?|citado (?:en|por))\s+)*((?:[\p{Lu}][\p{L}'’\-]+|de|del|la|las|los|van|von|der|den|da|dos|di|el)(?:\s+(?:[\p{Lu}][\p{L}'’\-]+|de|del|la|las|los|van|von|der|den))*)[^\d]*?\b(?:\d{3,4}(?: a\. ?C\.)?/)?((?:18|19|20)\d{2})[a-z]?((?:\s*,\s*(?:18|19|20)\d{2}[a-z]?)*)(.*)$");
    let Some(c) = r.captures(t) else { return vec![] };
    // «(BL: March to April 2020, N=1239)» o «Baseline (2006)» dicen cuándo se midió, no de quién es
    if es_una_fecha(&t[..c.get(2).map_or(0, |m| m.start())]) {
        return vec![];
    }
    // «Frankl, 1946/2004» es una sola obra: el año de la original y el de la que se leyó (APA 7, 8.15)
    let autor = texto::normalizar(&c[1]);
    let mut anios: Vec<i64> = vec![c[2].parse().unwrap_or(0)];
    anios.extend(c[3].split(',').filter_map(|x| x.trim().trim_end_matches(|c: char| c.is_alphabetic()).parse::<i64>().ok()));
    let pagina = pagina_de(&c[4]);
    anios.into_iter().map(|a| Cita { clase: Clase::AutorAnio(autor.clone(), a), pagina, visible: t.trim().to_string() }).collect()
}

/// Citas de una frase, en orden.
pub(super) fn citas_de(f: &str, numeradas: usize) -> Vec<Grupo> {
    static CORCH: OnceLock<Regex> = OnceLock::new();
    static CLAVE: OnceLock<Regex> = OnceLock::new();
    static PAREN: OnceLock<Regex> = OnceLock::new();
    static SOLO_ANIO: OnceLock<Regex> = OnceLock::new();
    static ANTES: OnceLock<Regex> = OnceLock::new();
    static ABRE: OnceLock<Regex> = OnceLock::new();
    let clave = re(&CLAVE, r"@([\p{L}\d_][\p{L}\d_:.#$%&\-+?<>~/]*)");
    let mut v: Vec<Grupo> = vec![];
    for c in re(&CORCH, r"\[([^\[\]]+)\]").captures_iter(f) {
        let (Some(todo), dentro) = (c.get(0), &c[1]) else { continue };
        if crate::citar::es_sitio_de_lista(dentro) {
            v.push(Grupo { tramo: todo.range(), citas: vec![], narrativa: false });
            continue;
        }
        if dentro.contains('@') {
            let citas = dentro
                .split(';')
                .filter_map(|p| clave.captures(p).map(|k| Cita { clase: Clase::Clave(k[1].trim_end_matches(['.', ':', '?']).to_string()), pagina: pagina_de(p), visible: p.trim().to_string() }))
                .collect::<Vec<_>>();
            v.push(Grupo { tramo: todo.range(), citas, narrativa: false });
        } else if numeradas > 0 && dentro.chars().all(|c| c.is_ascii_digit() || ",;-– ".contains(c)) {
            let mut n = vec![];
            for p in dentro.split([',', ';']) {
                let mut x = p.split(['-', '–']).filter_map(|y| y.trim().parse::<usize>().ok());
                if let Some(a) = x.next() {
                    n.extend(a..=x.next().unwrap_or(a).min(a + 30));
                }
            }
            if !n.is_empty() && n.iter().all(|x| (1..=numeradas).contains(x)) {
                v.push(Grupo { tramo: todo.range(), citas: n.into_iter().map(|x| Cita { clase: Clase::Numero(x), pagina: None, visible: format!("[{x}]") }).collect(), narrativa: false });
            }
        }
    }
    for c in clave.captures_iter(f) {
        let Some(m) = c.get(0) else { continue };
        let libre = f[..m.start()].chars().next_back().is_none_or(|x| !x.is_alphanumeric());
        if libre && !v.iter().any(|g| g.tramo.contains(&m.start())) {
            let k = c[1].trim_end_matches(['.', ':', '?', ',']).to_string();
            let fin = m.start() + 1 + k.len();
            v.push(Grupo { tramo: m.start()..fin, citas: vec![Cita { clase: Clase::Clave(k), pagina: None, visible: f[m.start()..fin].to_string() }], narrativa: true });
        }
    }
    for c in re(&PAREN, r"\(([^()]*\b(?:18|19|20)\d{2}[a-z]?[^()]*)\)").captures_iter(f) {
        let (Some(todo), dentro) = (c.get(0), &c[1]) else { continue };
        if let Some(a) = re(&SOLO_ANIO, r"^\s*(?:(?:ca?\. ?)?\d{3,4}(?: a\. ?C\.)?/)?((?:18|19|20)\d{2}[a-z]?(?:\s*,\s*(?:18|19|20)\d{2}[a-z]?)*)(?:,?\s*(?:pp?\.|p[aá]gs?\.).*)?\s*$").captures(dentro) {
            // narrativa: el autor va delante del paréntesis
            let antes = re(&ANTES, r"((?:[\p{Lu}][\p{L}'’\-]+)(?:\s+(?:[\p{Lu}][\p{L}'’\-]+|de|del|la|van|von|der))*(?:\s*,\s*[\p{Lu}][\p{L}'’\-]+)*(?:\s*,?\s*(?:y|e|&|and)\s+[\p{Lu}][\p{L}'’\-]+(?:\s+[\p{Lu}][\p{L}'’\-]+)?|\s+(?:et al\.?|y cols?\.?|y colaboradores))?)\s*$");
            if let Some(m) = antes.captures(&f[..todo.start()]).and_then(|x| x.get(1)) {
                // «Según Frankl (1946)»: la palabra que abre la oración no es un apellido
                let abre = re(&ABRE, r"^(?:Según|Para|Como|En|Desde|Así|Ya|Además|También|Por|Con|Aunque|Mientras|Tanto|Segundo|Finalmente|Posteriormente|According|As|In|By|For|While|Although|Both|Following|Conforme|Siguiendo|Coincidiendo|Entre|Sobre|Tras|Cuando|Donde|Al)\s+").find(m.as_str()).map_or(0, |x| x.end());
                let (inicio, autor) = (m.start() + abre, &m.as_str()[abre..]);
                let citas: Vec<Cita> = partes_autor(&format!("{autor}, {}", &a[1])).into_iter().map(|x| Cita { pagina: pagina_de(dentro), visible: format!("{autor} ({dentro})"), ..x }).collect();
                if !citas.is_empty() {
                    v.push(Grupo { tramo: inicio..todo.end(), citas, narrativa: true });
                }
            }
            continue;
        }
        let citas: Vec<Cita> = dentro.split(';').flat_map(partes_autor).collect();
        if !citas.is_empty() {
            v.push(Grupo { tramo: todo.range(), citas, narrativa: false });
        }
    }
    v.retain(|g| !g.citas.is_empty());
    v.sort_by_key(|g| g.tramo.start);
    v
}

/// Lo que se le atribuye a cada grupo de citas: su tramo de la frase si hay varios grupos, o la frase entera.
pub(super) fn afirmacion_de(f: &str, grupos: &[Grupo], i: usize) -> String {
    let limpiar = |t: std::ops::Range<usize>| {
        let mut s = String::new();
        let mut desde = t.start;
        for g in grupos.iter().filter(|g| g.tramo.start >= t.start && g.tramo.end <= t.end) {
            s.push_str(&f[desde..g.tramo.start]);
            if g.narrativa {
                s.push_str("el estudio");
            }
            desde = g.tramo.end;
        }
        s.push_str(&f[desde..t.end]);
        let s = s.split_whitespace().collect::<Vec<_>>().join(" ").replace(" .", ".").replace(" ,", ",").replace(" ;", ";");
        s.trim_matches([' ', ',', ';', ':']).trim_start_matches(['.', ')']).trim().to_string()
    };
    let entera = limpiar(0..f.len());
    if grupos.len() < 2 || grupos[i].narrativa {
        return entera;
    }
    let ini = if i == 0 { 0 } else { grupos[i - 1].tramo.end };
    // la última cita también abarca lo que le sigue
    let fin = if i + 1 == grupos.len() { f.len() } else { grupos[i].tramo.end };
    let trozo = limpiar(ini..fin);
    if texto::terminos(&trozo).len() >= 4 { trozo } else { entera }
}

/// Lo que se le atribuye a una cita de un párrafo: su frase, sin las citas. `vez`, cuántas iguales hay antes en el párrafo.
pub(crate) fn atribuido(parrafo: &str, cita: &str, vez: usize) -> String {
    let junto = |t: &str| t.split_whitespace().collect::<Vec<_>>().join(" ");
    let cita = junto(cita);
    let mut van = 0;
    for f in texto::frases(parrafo).iter().filter(|_| !cita.is_empty()) {
        for (a, _) in f.match_indices(&cita) {
            if van == vez {
                let grupos = citas_de(f, 9999);
                return match grupos.iter().position(|g| g.tramo.start < a + cita.len() && g.tramo.end > a) {
                    Some(i) => afirmacion_de(f, &grupos, i),
                    None => junto(&f.replacen(&cita, "", 1)).replace(" .", ".").replace(" ,", ","),
                };
            }
            van += 1;
        }
    }
    junto(parrafo)
}
