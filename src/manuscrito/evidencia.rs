//! Lo que dice toda la biblioteca de cada afirmación de un borrador, cite o no a alguien: qué artículos la respaldan, cuáles
//! dicen lo contrario y qué afirmaciones se quedan sin respaldo. Con la frase literal, la página y el DOI de cada uno.
use super::*;
use crate::matriz::contradicciones::{se_contradicen, Hallazgo};

/// Un pasaje de la biblioteca que habla de la afirmación.
#[derive(Serialize, Deserialize, Debug, Clone, Default)]
#[serde(default)]
pub struct Fuente {
    pub doc_id: i64,
    pub cita: String,
    pub titulo: String,
    pub doi: String,
    pub pagina: Option<i64>,
    pub apoyo: String,
    /// El borrador ya cita esta obra en esa frase.
    pub citada: bool,
    /// Esa frase del artículo cuenta lo que encontraron otros: conviene ir al original.
    pub segunda_mano: bool,
    /// La idea guardada de ese artículo que se apoya en la misma frase.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub idea: Option<(i64, String)>,
}

#[derive(Serialize, Deserialize, Debug, Clone, Default)]
#[serde(default)]
pub struct Afirmacion {
    pub frase: String,
    pub respaldos: Vec<Fuente>,
    pub contrarios: Vec<Fuente>,
}

/// La frase sin sus citas: «(Hill, 2014)», «[3, 5]», «[@hill2014]».
pub(crate) fn sin_citas(f: &str) -> String {
    static RE: OnceLock<Regex> = OnceLock::new();
    re(&RE, r"\s*(\([^()]*\b(1[89]|20)\d\d[a-z]?[^()]*\)|\[[^\]]*@[^\]]*\]|\[[\d,;–\s-]+\])").replace_all(f, "").into_owned()
}

/// La frase de un artículo que cuenta lo que encontraron otros: lleva sus citas, con autor y año, «[3, 5]», «mortality.1–16» o «rate8».
pub fn de_otros(f: &str) -> bool {
    static NUMEROS: OnceLock<Regex> = OnceLock::new();
    static UMBRAL: OnceLock<Regex> = OnceLock::new();
    // «alpha was .82, above the accepted threshold of .70 (Nunnally, 1978)»: el resultado es suyo; lo citado, el umbral
    let umbral = r"(?i)\b(umbral|punto de corte|criterio|recomendad\w+|limiar|threshold|cut-?offs?|criterion|criteria|recommended|rule of thumb)\b[^()\[\]]{0,60}(\([^()]*\b(19|20)\d\d[a-z]?[^()]*\)|\[\d[\d,;–\s-]*\])";
    let f = &*re(&UMBRAL, umbral).replace_all(f, "$1");
    // «As shown in Table 3 (Model 1),2 purpose was…»: el 2 es una nota al pie, no una cita
    static ROTULO: OnceLock<Regex> = OnceLock::new();
    let f = &*re(&ROTULO, r"(?i)\((model|modelo|table|tabla|figure|figura|panel|step|paso)s?\s*\d+\w?\)[.,;]?\d{0,2}").replace_all(f, " ");
    if midio_y_dio(f) || midio_con(f) {
        return false;
    }
    static PREVIOS: OnceLock<Regex> = OnceLock::new();
    // «Extant work demonstrates…», «Los estudios previos han mostrado…», cuando son el sujeto y no aquello con lo que se compara
    let previos = r"(?i)(^|, |; )(\W*\w+\W+){0,3}?((extant|existing|previous|prior|past|earlier) (work|studies|research|literature|evidence)|(estudios|trabajos|investigaciones) (previ[oa]s|anteriores)|estudos (prévios|anteriores)|(the|la) literatur[ea])( \w+){0,2} (ha[sd]?|have|show(s|ed|n)?|found|finds?|demonstrate[sd]?|suggest(s|ed)?|report(s|ed)?|indicate[sd]?|document(s|ed)?|examined?|concludes?|concluded|holds?|links?|linked|han|mostr\w+|muestran|encontr\w+|demostr\w+|suger\w+|sugieren|conclu\w+|indican?|têm)\b";
    !citas_de(f, 0).is_empty() || nota_pegada(f) || re(&PREVIOS, previos).is_match(f) || re(&NUMEROS, r"\[\d{1,3}(\s?[,;–-]\s?\d{1,3})*(\]|$)|(\p{L}{3}|\p{L}\)|\d\))[.,;]\d{1,3}([,–-]\d{1,3})*(\s|$)|(?i)(^|\ba )(19|20)\d\d (meta-?analysis|systematic review)|\ba recent (study|meta-?analysis|review)|\bun (estudio|metaan[aá]lisis) (reciente|de (19|20)\d\d)").is_match(f)
}

/// «Each item of the scale [29] was rated from 1 to 7, and the index (α = .35) was computed…»: se cita de dónde sale la escala; la cifra, que va
/// detrás de la última cita, es de quien escribe.
fn midio_y_dio(f: &str) -> bool {
    static MIDIO: OnceLock<Regex> = OnceLock::new();
    static CITA: OnceLock<Regex> = OnceLock::new();
    let midio = re(&MIDIO, r"(?i)\b(was|were) (\w+ )?(assessed|measured|rated|scored|computed|calculated|administered)\b|\bse (midi[oó]|evalu[oó]|calcul[oó]|administr[oó]|aplic[oó]|puntu[oó])\b|\bfue (medid|evaluad|calculad)[oa]\b");
    let ultima = re(&CITA, r"\[\d[\d,;–\s-]*\]|\([^()]*\b(19|20)\d\d[a-z]?[^()]*\)").find_iter(f).last().map(|m| m.end());
    let dato = datos().find_iter(f).last().map(|m| m.start());
    midio.is_match(f) && matches!((ultima, dato), (Some(c), Some(d)) if d > c)
}

fn datos() -> &'static Regex {
    static DATO: OnceLock<Regex> = OnceLock::new();
    re(&DATO, r"(?i)([αω]|alpha|alfa|omega|\bM|\bSD|\bDE|\br)\s*(was|of|fue|de)?\s*[=:]?\s*-?[01]?[.,]\d")
}

/// «Depression was measured with the Kessler Psychological Distress Scale (K6; Kessler et al., 2003)»: se cita a quien hizo la escala, y
/// medir con ella es de este estudio. Si la frase trae un alfa o una media, no se sabe de quién es: sigue siendo de otros.
fn midio_con(f: &str) -> bool {
    static USA: OnceLock<Regex> = OnceLock::new();
    static ESCALA: OnceLock<Regex> = OnceLock::new();
    static OTROS: OnceLock<Regex> = OnceLock::new();
    let usa = r"(?i)\b(was|were) (\w+ )?(assessed|measured|evaluated|administered|used|employed|applied|scored)\b|\b(we|participants|respondents|patients|students) (\w+ )?(used|completed|administered|answered|filled)\b|\bse (midi[oó]|midieron|evalu[oó]|administr[oó]|aplic[oó]|utiliz[oó]|utilizaron|us[oó]|emple[oó])(\s|$)|\b(completaron|respondieron|contestaron)\b|\bfue(ron)? (medid|evaluad|aplicad|utilizad)[oa]s?\b";
    let escala = r"((?i)\b(scale|inventory|questionnaire|index|schedule|test|checklist|escala|inventario|cuestionario|[ií]ndice|question[aá]rio)s?\b[^().\[\]]{0,60}|\b[A-Z]{1,6}-?\d{0,2}\s?)(\([^()]*\b(19|20)\d\d[a-z]?[^()]*\)|\[\d[\d,;–\s-]*\])";
    let otros = r"(?i)\b(previous(ly)?|prior|earlier|other (studies|authors)|previ[oa]s?|anterior(es)?|otros (estudios|autores))\b";
    re(&USA, usa).is_match(f) && re(&ESCALA, escala).is_match(f) && !datos().is_match(f) && !re(&OTROS, otros).is_match(f)
}

/// «a lower mortality rate8»: el número de la nota, que al leer el PDF queda pegado a la palabra. «Wave2» o «ítem15» no lo son.
fn nota_pegada(f: &str) -> bool {
    static PEGADA: OnceLock<Regex> = OnceLock::new();
    const NUMERADO: &[&str] = &["time", "wave", "model", "step", "table", "figure", "phase", "study", "item", "group", "class", "level", "factor", "covid", "sars", "type", "tiempo", "onda", "modelo", "paso", "tabla", "figura", "fase", "estudio", "grupo", "clase", "nivel", "tipo", "omega", "beta", "chi"];
    re(&PEGADA, r"(?:^|[\s(])(\p{Ll}{4,})\d{1,2}(?:[,–-]\d{1,3})*(?:[.,;)\s]|$)").captures_iter(f).any(|m| !NUMERADO.contains(&texto::normalizar(&m[1]).as_str()))
}

/// Una frase que afirma algo comprobable en la literatura: ni lo que hizo o hará este trabajo, ni preguntas, ni trozos sueltos.
pub fn es_afirmacion(f: &str) -> bool {
    static PROPIO: OnceLock<Regex> = OnceLock::new();
    let limpia = sin_citas(f);
    let n = format!(" {} ", texto::normalizar(&limpia));
    limpia.split_whitespace().count() >= 7
        && !limpia.trim_end().ends_with(['?', ':'])
        && !re(&PROPIO, r"\b(est[ea] (tesis|trabajo|capitulo|estudio|investigacion|apartado|seccion|proyecto)|(el|la) presente (tesis|trabajo|estudio|investigacion)|en este (capitulo|apartado|trabajo)|nuestr[oa]s?|se (utilizara|aplicara|analizara|realizara|describira|presentara|propone|plantea)n?|this (thesis|chapter|section|paper|dissertation)|the present (study|thesis|work)|(we|i) (will|propose|aim|describe|present)|our (study|sample|results|data|hypothes[ei]s))\b").is_match(&n)
}

/// Las afirmaciones del borrador, en su orden y sin repetir.
pub(super) fn afirmaciones(cuerpo: &str) -> Vec<String> {
    let mut v: Vec<String> = vec![];
    for p in parrafos(cuerpo) {
        for f in texto::frases(&p) {
            if es_afirmacion(&f) && !v.contains(&f) {
                v.push(f);
            }
        }
    }
    v
}

const CLASIFICAR: &str = "Tienes una AFIRMACIÓN de un borrador y varias frases numeradas de artículos científicos, cada una con el título de su artículo. Di qué frases la respaldan y cuáles dicen lo contrario.
- respaldan: dicen lo mismo, aunque con otras palabras, en otro idioma, del revés («más A, menos B» y «menos A, más B») o con cifras que lo muestran (un alfa de .88 es una buena consistencia interna).
- contradicen: hablan de lo mismo y encuentran lo contrario, o que no hay relación o diferencia, o una cifra o un número distinto para el mismo grupo.
El título dice de qué trata y a quién estudió el artículo: cuenta como parte de la frase.
Las que solo tocan el tema, hablan de otro grupo o presentan un objetivo no van en ninguna lista. Lo normal es que casi todas queden fuera.";

/// Una frase de un artículo, con lo de alrededor.
#[derive(Clone)]
pub(super) struct Candidata {
    pub(super) doc: i64,
    pagina: Option<i64>,
    pub(super) frase: String,
    contexto: String,
    pub(super) parecido: f32,
    idea: Option<(i64, String)>,
}

impl Candidata {
    pub(super) fn citada(doc: i64, pagina: Option<i64>, frase: String) -> Candidata {
        Candidata { doc, pagina, contexto: String::new(), frase, parecido: 1.0, idea: None }
    }

    pub(super) fn fuente(&self, docs: &[biblioteca::Documento], suyos: &[i64]) -> Fuente {
        let d = docs.iter().find(|d| d.id == self.doc);
        Fuente {
            doc_id: self.doc,
            cita: d.map(|d| crate::mapa::citas::cita(d.firma(), d.anio, &d.titulo)).unwrap_or_default(),
            titulo: d.map(|d| d.titulo.clone()).unwrap_or_default(),
            doi: d.map(|d| d.doi.clone()).unwrap_or_default(),
            pagina: self.pagina,
            apoyo: self.frase.clone(),
            citada: suyos.contains(&self.doc),
            segunda_mano: de_otros(&self.frase),
            idea: self.idea.clone(),
        }
    }
}

/// Cuántos pasajes se leen, cuántas frases se le enseñan al modelo y cuántas, como mucho, de cada artículo.
const PASAJES: usize = 30;
const FRASES: usize = 12;
const POR_ARTICULO: usize = 4;

/// Las frases ya leídas de cada pasaje con su vector: muchas afirmaciones de un capítulo caen en los mismos pasajes.
#[derive(Default)]
pub struct Leidas(HashMap<i64, Vec<(String, String, Vec<f32>)>>, HashMap<i64, Vec<f32>>);

impl Leidas {
    /// Cuántas frases se guardan: cada una ocupa unos 4 KB.
    pub(super) fn cuantas(&self) -> usize {
        self.0.values().map(Vec::len).sum()
    }

    async fn leer(&mut self, ia: &crate::ia::Ia, pasajes: &[biblioteca::Pasaje], docs: &[biblioteca::Documento]) -> Result<(), String> {
        let faltan: Vec<&biblioteca::Pasaje> = pasajes.iter().filter(|p| !self.0.contains_key(&p.id)).collect();
        let mut titulos: Vec<&biblioteca::Documento> = docs.iter().filter(|d| !self.1.contains_key(&d.id) && faltan.iter().any(|p| p.doc_id == d.id)).collect();
        titulos.dedup_by_key(|d| d.id);
        let (mut textos, mut donde) = (vec![], vec![]);
        for p in &faltan {
            let fs = juez::frases_de(&p.texto);
            for (i, f) in fs.iter().enumerate() {
                // una frase muy corta no dice nada por sí sola, y una fila de números tampoco
                if f.split_whitespace().filter(|w| w.chars().any(char::is_alphabetic)).count() < 6 || f.matches(" | ").count() > 4 {
                    continue;
                }
                textos.push(f.chars().take(500).collect::<String>());
                donde.push((p.id, f.clone(), fs[i.saturating_sub(1)..(i + 2).min(fs.len())].join(" ")));
            }
        }
        let n = textos.len();
        textos.extend(titulos.iter().map(|d| d.titulo.clone()));
        for p in &faltan {
            self.0.insert(p.id, vec![]);
        }
        let mut vs = if textos.is_empty() { vec![] } else { ia.vectores(&textos).await? };
        vs.iter_mut().for_each(|x| busqueda::normalizar(x));
        for (d, x) in titulos.iter().zip(vs.split_off(n.min(vs.len()))) {
            self.1.insert(d.id, x);
        }
        for ((id, f, c), x) in donde.into_iter().zip(vs) {
            self.0.entry(id).or_default().push((f, c, x));
        }
        Ok(())
    }
}

fn coseno(a: &[f32], b: &[f32]) -> f32 {
    a.iter().zip(b).map(|(x, y)| x * y).sum()
}

/// Las frases de la biblioteca que más se acercan a la afirmación, por significado y no por palabras: por palabras gana casi
/// siempre el título.
pub(super) async fn candidatas(app: &Arc<App>, ia: &crate::ia::Ia, leidas: &mut Leidas, afirmacion: &str, suyos: &[i64], docs: &[biblioteca::Documento]) -> Result<Vec<Candidata>, String> {
    let mut pasajes: Vec<biblioteca::Pasaje> = busqueda::buscar(app, afirmacion, PASAJES, None, 5).await.map_err(|e| e.1)?.encontrados.into_iter().map(|e| e.pasaje).collect();
    let suyos: Vec<i64> = suyos.iter().filter(|d| docs.iter().any(|x| x.id == **d && x.tipo == "texto")).copied().collect();
    if !suyos.is_empty() {
        // los que el borrador ya cita ahí se miran siempre
        pasajes.extend(busqueda::buscar(app, afirmacion, 8, Some(suyos), 5).await.map_err(|e| e.1)?.encontrados.into_iter().map(|e| e.pasaje));
    }
    let mut vistas = std::collections::HashSet::new();
    pasajes.retain(|p| vistas.insert(p.id));
    leidas.leer(ia, &pasajes, docs).await?;
    let mut q = ia.vectores(&[afirmacion.to_string()]).await?.pop().unwrap_or_default();
    busqueda::normalizar(&mut q);
    let mut v: Vec<Candidata> = vec![];
    for p in &pasajes {
        for (f, c, x) in leidas.0.get(&p.id).into_iter().flatten() {
            // el título, también traducido, no es un resultado
            if leidas.1.get(&p.doc_id).is_some_and(|t| coseno(t, x) > 0.86) {
                continue;
            }
            v.push(Candidata { doc: p.doc_id, pagina: p.pagina, frase: f.clone(), contexto: c.clone(), parecido: coseno(&q, x), idea: None });
        }
    }
    // las ideas ya sacadas de cada artículo, con la frase en la que se apoyan
    for i in crate::ideas::buscar(app, afirmacion, FRASES).await.map_err(|e| e.1)? {
        let parecido = i.parecido.unwrap_or(0.0);
        let idea = Some((i.id, i.idea));
        match v.iter_mut().find(|c| c.doc == i.doc_id && (c.frase.contains(&i.cita) || i.cita.contains(&c.frase))) {
            Some(c) => (c.idea, c.parecido) = (idea, c.parecido.max(parecido)),
            None => v.push(Candidata { doc: i.doc_id, pagina: i.pagina, contexto: i.cita.clone(), frase: i.cita, parecido, idea }),
        }
    }
    v.sort_by(|a, b| b.parecido.total_cmp(&a.parecido));
    v.dedup_by(|a, b| a.frase == b.frase);
    let mut n: HashMap<i64, usize> = HashMap::new();
    v.retain(|c| {
        let x = n.entry(c.doc).or_default();
        *x += 1;
        *x <= POR_ARTICULO
    });
    v.truncate(FRASES);
    Ok(v)
}

/// De unas frases, cada una con el título de su artículo delante, cuáles dicen lo mismo que la afirmación y cuáles lo contrario.
pub(crate) async fn cuales(ia: &crate::ia::Ia, afirmacion: &str, lineas: &[String]) -> Result<(Vec<usize>, Vec<usize>), String> {
    let numeros = json!({"type": "array", "items": {"type": "integer"}, "maxItems": 6});
    let forma = json!({"type": "object", "required": ["respaldan", "contradicen"], "properties": {"respaldan": numeros, "contradicen": numeros}});
    let lista: Vec<String> = lineas.iter().enumerate().map(|(i, l)| format!("[{}] {l}", i + 1)).collect();
    let r = match ia.json_con_forma(CLASIFICAR, &format!("AFIRMACIÓN: {afirmacion}\n\n{}", lista.join("\n")), 90, forma).await {
        Err(e) if e == crate::ia::SIN_FORMATO => return Ok((vec![], vec![])),
        r => r?,
    };
    let de = |k: &str| -> Vec<usize> { r[k].as_array().into_iter().flatten().filter_map(|n| (n.as_u64()? as usize).checked_sub(1).filter(|i| *i < lineas.len())).collect() };
    Ok((de("respaldan"), de("contradicen")))
}

pub(super) async fn una(ia: &crate::ia::Ia, frase: String, v: &[Candidata], suyos: &[i64], docs: &[biblioteca::Documento]) -> Result<Afirmacion, String> {
    let limpia = sin_citas(&frase);
    let mut a = Afirmacion { frase, ..Default::default() };
    if v.is_empty() {
        return Ok(a);
    }
    let ficha = |doc: i64| docs.iter().find(|d| d.id == doc);
    let titulo = |doc: i64| ficha(doc).map(|d| d.titulo.chars().take(160).collect::<String>()).unwrap_or_default();
    let obra = |doc: i64| ficha(doc).map(|d| juez::obra(&d.titulo, d.firma(), d.anio)).unwrap_or_default();
    let lista: Vec<String> = v.iter().map(|c| format!("«{}»: {}", titulo(c.doc), c.frase)).collect();
    let (si, no) = cuales(ia, &limpia, &lista).await?;
    // cada una se confirma por separado, con el resumen del artículo delante: ahí dice a quién se estudió. El primer modelo
    // solo elige dónde mirar; quien decide si respalda o contradice es el juez. De cada artículo basta una frase.
    let mut vistas = std::collections::HashSet::new();
    let orden: Vec<&Candidata> = si.into_iter().chain(no).map(|i| &v[i]).filter(|c| vistas.insert(c.frase.as_str())).collect();
    for c in orden {
        if a.respaldos.iter().chain(&a.contrarios).any(|f| f.doc_id == c.doc) {
            continue;
        }
        let resumen: String = ficha(c.doc).map(|d| d.resumen.chars().take(800).collect()).unwrap_or_default();
        match juez::con_apoyo(ia, &limpia, &[juez::Pieza { de: &obra(c.doc), texto: &format!("{resumen}\n{}", c.contexto) }], 0, c.frase.clone()).await?.veredicto {
            Veredicto::Respalda => a.respaldos.push(c.fuente(docs, suyos)),
            Veredicto::Contradice => {
                // decir que un artículo contradice al borrador es serio: se comprueba como entre dos estudios
                let (x, y) = (Hallazgo { doc: 0, valor: limpia.clone(), cita: String::new() }, Hallazgo { doc: c.doc, valor: c.frase.clone(), cita: String::new() });
                if se_contradicen(ia, &x, &y).await?.is_some() {
                    a.contrarios.push(c.fuente(docs, suyos));
                }
            }
            Veredicto::NoConsta => {}
        }
    }
    Ok(a)
}

/// `citados`: los documentos que el borrador cita en cada frase.
pub(super) async fn buscar(app: &Arc<App>, frases: Vec<String>, citados: &HashMap<String, Vec<i64>>, docs: &[biblioteca::Documento], parar: &impl Fn() -> bool, avanzar: impl Fn(usize, usize, bool)) -> Result<Vec<Afirmacion>, String> {
    let ia = app.ia("Buscar en la biblioteca respaldo o contradicción para una frase");
    let total = frases.len();
    // primero todas las búsquedas y después todos los juicios: son dos modelos, y cargar uno descarga el otro
    let (mut leidas, mut buscadas) = (Leidas::default(), vec![]);
    for (i, frase) in frases.into_iter().enumerate() {
        if parar() {
            break;
        }
        avanzar(i, total, true);
        let suyos = citados.get(&frase).cloned().unwrap_or_default();
        let v = candidatas(app, &ia, &mut leidas, &sin_citas(&frase), &suyos, docs).await?;
        buscadas.push((frase, v, suyos));
    }
    let mut v = vec![];
    for (i, (frase, c, suyos)) in buscadas.into_iter().enumerate() {
        if parar() {
            break;
        }
        avanzar(i, total, false);
        v.push(una(&ia, frase, &c, &suyos, docs).await?);
    }
    Ok(v)
}
