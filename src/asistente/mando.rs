//! Lo que el asistente puede hacer en la pantalla: elegir uno de los controles que se ven o una de las pantallas de RAGIS. Nada más: el
//! modelo elige de esa lista y lo que escribe en un campo tiene que haberlo dicho la persona. Lo pulsa la interfaz, con su permiso.
use crate::ia::Ia;
use crate::texto;
use serde::Deserialize;
use serde_json::{json, Value};
use std::collections::HashSet;

const RELLENA: &str = "Una persona pidió algo y se abrió un formulario. Di qué va en cada campo, SOLO con lo que ella dijo, copiado de sus palabras.\n\
Si no dijo qué poner en un campo, déjalo vacío. No inventes ni completes. Ejemplo: «crea una tabla llamada Sueño» → Nombre: Sueño; Descripción: vacío.";

/// Rellena la ventana que abrió un encargo, campo a campo. `None`: no queda nada que escribir y toca su botón. Si no dijo nada para ningún
/// campo, se le pregunta por el primero.
pub async fn rellenar(ia: &Ia, pide: &str, v: &[Control], hechos: &[String]) -> Result<Option<Value>, String> {
    let campos: Vec<&Control> = v.iter().filter(|c| matches!(c.tipo.as_str(), "campo" | "lista")).take(6).collect();
    let hecho = |c: &Control| hechos.iter().any(|h| h.contains("poner ") && h.ends_with(&format!("«{}»", c.nombre)));
    let ya = campos.iter().any(|c| hecho(c));
    if campos.iter().all(|c| hecho(c)) {
        return Ok(None);
    }
    let claves: Vec<String> = campos.iter().map(|c| format!("c{}", c.n)).collect();
    let forma = json!({"type": "object", "required": claves, "properties": claves.iter().map(|k| (k.clone(), json!({"type": "string"}))).collect::<serde_json::Map<_, _>>()});
    let lista: String = campos.iter().map(|c| format!("c{}: {} «{}»{}\n", c.n, tipo(&c.tipo), c.nombre, if c.tipo == "lista" { format!(" ({})", c.valor) } else { String::new() })).collect();
    let r = ia.json_con_forma(RELLENA, &format!("CAMPOS:\n{lista}\nPIDE: {pide}"), 200, forma).await?;
    for c in campos.iter().filter(|c| !hecho(c)) {
        let k = format!("c{}", c.n);
        if let Some(o) = orden(&json!({"opcion": k, "texto": r[&k]}), pide, v).filter(|o| o["falta_texto"] == false) {
            return Ok(Some(o));
        }
    }
    // lo que va detrás de «:» o de «que se llame» es para el primero
    let suyo = partido(pide).map_or("", |x| x.1);
    Ok(campos.first().filter(|c| !ya && c.tipo == "campo").and_then(|c| orden(&json!({"opcion": format!("c{}", c.n), "texto": suyo}), pide, v)))
}

/// Un control de la pantalla, como lo oiría un lector de pantalla.
#[derive(Deserialize, Clone, Debug, Default)]
#[serde(default)]
pub struct Control {
    pub n: usize,
    /// boton | enlace | pestana | campo | lista | casilla
    pub tipo: String,
    pub nombre: String,
    /// Las opciones de una lista, separadas por « / », o la explicación que lleva un botón debajo.
    pub valor: String,
}

/// A dónde se puede ir desde cualquier sitio.
pub const SITIOS: &[(&str, &str, &str)] = &[
    ("#inicio", "Inicio", "Home"),
    ("#proyecto", "Proyecto: datos del estudio", "Project: study details"),
    ("#proyecto/etica", "Ética del proyecto", "Project ethics"),
    ("#proyecto/auditoria", "Registro de cambios", "Record of changes"),
    ("#literatura", "Literatura: buscar en las bases científicas", "Literature: search the scientific databases"),
    ("#literatura/novedades/", "Novedades de las búsquedas vigiladas", "What's new in watched searches"),
    ("#revision", "Revisiones sistemáticas", "Systematic reviews"),
    ("#biblioteca", "Biblioteca: tus documentos", "Library: your documents"),
    ("#biblioteca/ideas", "Ideas de los artículos", "Ideas from the articles"),
    ("#preguntar", "Preguntar a los artículos", "Ask the articles"),
    ("#matriz", "Matrices y metaanálisis", "Matrices and meta-analyses"),
    ("#matriz/escalas", "Escalas e instrumentos", "Scales and instruments"),
    ("#mapa", "Mapa de temas", "Topic map"),
    ("#mapa/citas", "Mapa de citas", "Citation map"),
    ("#mapa/huecos", "Huecos de la literatura", "Gaps in the literature"),
    ("#mapa/historia", "Historia de un concepto", "History of a concept"),
    ("#analisis", "Análisis de datos", "Data analysis"),
    ("#analisis/muestra", "Cuántas personas hacen falta", "How many people are needed"),
    ("#investigacion", "Mi investigación: plan", "My research: plan"),
    ("#investigacion/codigos", "Códigos y entrevistas", "Codes and interviews"),
    ("#investigacion/memos", "Memos", "Memos"),
    ("#verificar", "Verificar un manuscrito", "Verify a manuscript"),
    ("#verificar/escribir", "Comprobar mientras escribes", "Check while you write"),
    ("#verificar/citar", "Poner las citas en un estilo", "Format citations in a style"),
    ("#verificar/revisores", "Responder a los revisores", "Reply to reviewers"),
    ("#ajustes", "Ajustes: idioma y aspecto", "Settings: language and appearance"),
    ("#ajustes/modelos", "Modelos de IA", "AI models"),
    ("#ajustes/copias", "Copias de seguridad", "Backups"),
];
const TOPE: usize = 24;

fn raices(t: &str) -> HashSet<String> {
    texto::terminos(t).iter().map(|x| x.chars().take(5).collect()).collect()
}

/// Lo que borra, quita o cierra algo: se enseña dónde está, pero lo pulsa la persona.
pub fn con_cuidado(nombre: &str) -> bool {
    const PALABRAS: &[&str] = &[
        "borrar", "quitar", "vaciar", "eliminar", "olvidar", "retirar", "descartar", "deshacer", "recuperar esta", "restaurar", "cerrar la sesion", "sobrescribir", "delete", "remove", "clear", "empty", "forget",
        "withdraw", "discard", "undo", "restore", "sign out", "overwrite",
    ];
    let n = texto::normalizar(nombre);
    PALABRAS.iter().any(|p| n.starts_with(p) || n.contains(&format!(" {p}")))
}

fn tipo(t: &str) -> &'static str {
    match t {
        "campo" => "campo para escribir",
        "lista" => "lista para elegir",
        "casilla" => "casilla",
        "pestana" => "pestaña",
        "enlace" => "enlace",
        _ => "botón",
    }
}

/// Lo que se manda, sin lo que hay que escribir: «añade la hipótesis: a más edad…», «crea una matriz que se llame Duelo».
fn mandato(m: &str) -> &str {
    partido(m).map_or(m, |x| x.0)
}
/// El mandato y lo que hay que escribir.
fn partido(m: &str) -> Option<(&str, &str)> {
    let cortes = [": ", " que se llame ", " que diga ", " llamada ", " llamado ", " con el nombre ", " called ", " named "];
    cortes.iter().filter_map(|x| m.split_once(x)).min_by_key(|x| x.0.len()).filter(|x| x.0.split_whitespace().count() > 1 && !x.1.trim().is_empty())
}

/// (parecido, código, cómo se le cuenta al modelo)
type Opcion = (f32, String, String);

/// Las opciones entre las que se elige: primero lo que se parece a lo que se pide, por las palabras y, si se sabe, por el significado.
fn opciones(pide: &str, v: &[Control], cerca: &[f32], ingles: bool) -> Vec<Opcion> {
    let suyas = raices(pide);
    let parecido = |t: &str| raices(t).intersection(&suyas).count();
    // lo que el botón llama de otra forma: «bájame el plan» está en «Exportar»
    let verbo = verbo(pide).map_or(String::new(), |v| match v.as_str() {
        "baja" | "descarga" | "saca" | "download" => "expo".into(),
        "agrega" | "add" => "anad".into(),
        _ => v.chars().take(4).collect(),
    });
    // las siglas son cortas pero dicen mucho: «añade el artículo con DOI…»
    let dice = super::fichas::llano(pide);
    let sigla = |t: &str| ["doi", "isbn", "pmid", "pdf", "ris", "csv", "svg", "png", "word", "excel", "zotero", "obsidian", "latex", "spss"].iter().any(|x| dice.contains(&format!(" {x} ")) && super::fichas::llano(t).contains(&format!(" {x} ")));
    let mut o: Vec<Opcion> = v
        .iter()
        .enumerate()
        .filter(|(_, c)| !c.nombre.trim().is_empty())
        .map(|(i, c)| {
            // un nombre largo comparte palabras por casualidad: cuenta qué parte de él se dijo
            let parte = parecido(&c.nombre) as f32 / raices(&c.nombre).len().max(1) as f32;
            let hace = !verbo.is_empty() && super::fichas::llano(&c.nombre).contains(&format!(" {verbo}"));
            let puntos = parecido(&c.nombre) as f32 * (0.1 + 0.1 * parte) + parecido(&c.valor) as f32 * 0.1 + if hace { 0.2 } else { 0.0 } + if sigla(&c.nombre) { 0.3 } else { 0.0 } + cerca.get(i).copied().unwrap_or(0.0);
            (puntos, format!("c{}", c.n), format!("{} «{}»{}", tipo(&c.tipo), c.nombre.trim(), if c.valor.is_empty() { String::new() } else { format!(" ({})", c.valor) }))
        })
        // un control de aquí va antes que marcharse a otra pantalla
        .chain(SITIOS.iter().map(|(r, es, en)| (parecido(es).max(parecido(en)) as f32 * 0.2 + if cerca.is_empty() { 0.0 } else { 0.35 }, r.to_string(), format!("ir a la pantalla «{}»", if ingles { en } else { es }))))
        .collect();
    o.sort_by(|a, b| b.0.total_cmp(&a.0));
    o.truncate(TOPE);
    o
}

/// El botón que se nombra con todas las letras, si ningún otro se le acerca: no hace falta preguntar al modelo.
fn nombrado(pide: &str, o: &[Opcion], v: &[Control]) -> Option<Value> {
    // «muestra las citas» con una pestaña «Citas»: es esa, si no se nombra otra
    const VER: &[&str] = &["abre", "abri", "abreme", "muestra", "muestrame", "ensename", "pasa", "ve", "cambia", "pulsa", "open", "show", "go", "switch", "press", "click"];
    let t = super::fichas::llano(pide);
    if t.split_whitespace().any(|x| VER.contains(&x)) {
        let nombre = |c: &Control| super::fichas::llano(c.nombre.split('(').next().unwrap_or("").trim_end_matches(|x: char| x.is_ascii_digit() || x == ' '));
        let mut hay = v.iter().filter(|c| !matches!(c.tipo.as_str(), "campo" | "lista" | "casilla") && nombre(c).len() > 5 && t.contains(&nombre(c)));
        if let (Some(c), None) = (hay.next(), hay.next()) {
            return Some(json!({"opcion": format!("c{}", c.n), "texto": ""}));
        }
    }
    let (a, b) = (o.first()?, o.get(1).map_or(0.0, |x| x.0));
    let c = v.iter().find(|c| a.1 == format!("c{}", c.n) && !matches!(c.tipo.as_str(), "campo" | "lista"))?;
    (a.0 >= 0.95 && a.0 - b >= 0.2).then(|| json!({"opcion": format!("c{}", c.n), "texto": ""}))
}

/// «Llévame a la biblioteca», «enséñame los huecos»: si todo lo que se dice nombra una pantalla, se va sin preguntar al modelo.
pub fn directo(m: &str) -> Option<usize> {
    const LLEVAR: &[&str] = &["llevame", "vamos a", "ve a", "vete a", "muestrame", "ensename", "abre", "abreme", "quiero ver", "ir a", "take me to", "show me", "go to", "open", "let's go to", "i want to see"];
    let t = super::fichas::llano(m);
    if m.contains(',') && t.split_whitespace().count() > 7 || !LLEVAR.iter().any(|x| t.contains(&format!(" {x} "))) {
        return None;
    }
    let mut resto = t;
    for x in LLEVAR.iter().chain(&["mis", "mi", "my", "me", "la pantalla de", "la seccion de", "por favor", "please"]) {
        resto = resto.replace(&format!(" {x} "), "  ");
    }
    let pide = raices(&resto);
    // lo que se dice tiene que ser el nombre: «los datos» no basta para «Proyecto: datos del estudio»
    let primera = |x: &str| raices(x.split([':', ' ']).next().unwrap_or("")).is_subset(&pide);
    SITIOS.iter().position(|s| !pide.is_empty() && (primera(s.1) || primera(s.2)) && pide.is_subset(&raices(&format!("{} {}", s.1, s.2))))
}

/// «Ponme la biblioteca ordenada por autor» desde otra pantalla: ordenar y filtrar se hace en ella, así que primero se va.
pub fn donde_se_hace(m: &str, ruta: &str) -> Option<usize> {
    let t = super::fichas::llano(m);
    // «apunta una idea: …» es un memo, salvo leyendo un documento, donde se anota sobre él
    if verbo(m).is_some_and(|v| APUNTA.contains(&v.as_str())) && !["documento", "investigacion/memos"].iter().any(|x| ruta.starts_with(x)) {
        return SITIOS.iter().position(|s| s.0 == "#investigacion/memos");
    }
    let ordena = t.split_whitespace().any(|x| ["orden", "filtr", "sort", "filter"].iter().any(|y| x.starts_with(y)));
    let pide = raices(&t);
    let i = SITIOS.iter().position(|s| [s.1, s.2].iter().any(|n| {
        let nombre = raices(n.split([':', ' ']).next().unwrap_or(""));
        !nombre.is_empty() && nombre.is_subset(&pide)
    }))?;
    (ordena && !format!("#{ruta}").starts_with(SITIOS[i].0)).then_some(i)
}

/// El primero de los pasos de un encargo largo. `None`: es de uno solo.
pub fn primera_parte(m: &str) -> Option<&str> {
    [", ", " y ", " e ", " luego ", " después ", " and ", " then "].iter().filter_map(|x| m.find(x)).min().map(|i| m[..i].trim())
}

pub fn ir_a(i: usize) -> Value {
    json!({"ir": SITIOS[i].0, "nombre": [SITIOS[i].1, SITIOS[i].2]})
}

/// ¿Se nombra algo que está en la pantalla y que no es la pantalla `i`?
pub fn hay_mejor(m: &str, i: usize, v: &[Control]) -> bool {
    let sitio = raices(&format!("{} {}", SITIOS[i].1, SITIOS[i].2));
    let resto: HashSet<String> = raices(m).difference(&sitio).cloned().collect();
    v.iter().any(|c| raices(&c.nombre).intersection(&resto).count() * 2 > resto.len())
}

/// ¿Es una orden, «exporta la tabla», y no una pregunta ni «quiero aprender a…»?
pub fn es_orden(m: &str) -> bool {
    verbo(m).is_some()
}

fn verbo(m: &str) -> Option<String> {
    const ANTES: &[&str] = &["por", "favor", "please", "ahora", "now", "y", "ok", "oye", "puedes", "podrias", "can", "could", "you", "me", "entonces", "bueno"];
    const VERBOS: &[&str] = &[
        "abre", "abri", "acerca", "activa", "aleja", "anade", "agrega", "anota", "apunta", "apaga", "baja", "borra", "busca", "calcula", "cambia", "cierra", "comprueba", "copia", "crea", "deja", "descarga", "deshaz", "deshace", "desmarca",
        "edita", "elige", "elegi", "elimina", "empieza", "enciende", "ensena", "escribe", "escribi", "excluye", "exclui", "exporta", "filtra", "genera", "guarda", "haz", "hace", "incluye", "inclui", "inicia", "invita", "marca",
        "mostra", "muestra", "ordena", "pasa", "pega", "pon", "pone", "pregunta", "presiona", "pulsa", "quita", "redacta", "rellena", "renombra", "repite", "resalta", "saca", "selecciona", "sube", "subi", "termina", "trae",
        "traduce", "ve", "verifica", "vigila", "vuelve", "add", "bring", "calculate", "change", "check", "choose", "clear", "click", "close", "compute", "copy", "create", "delete", "download", "draft", "edit", "exclude",
        "export", "filter", "find", "generate", "go", "hide", "highlight", "import", "include", "invite", "jot", "make", "mark", "open", "paste", "pick", "press", "put", "remove", "rename", "repeat", "run", "save", "search",
        "select", "set", "show", "sort", "start", "stop", "switch", "tick", "turn", "type", "undo", "untick", "upload", "watch", "write", "zoom",
    ];
    let t = super::fichas::llano(m);
    let v = t.split_whitespace().find(|x| !ANTES.contains(x))?;
    // «cámbiale», «tráeme», «ponlo»
    let solo = ["melo", "mela", "melos", "melas", "selo", "sela", "me", "le", "les", "lo", "la", "los", "las", "te"].iter().filter_map(|c| v.strip_suffix(c)).find(|x| VERBOS.contains(x));
    if VERBOS.contains(&v) { Some(v) } else { solo }.map(String::from)
}

const APUNTA: &[&str] = &["apunta", "anota", "jot"];

/// «Busca en la lista los de Fabry»: lo que hay que escribir en el buscador de la pantalla, si solo hay uno.
fn a_buscar(pide: &str, v: &[Control]) -> Option<Value> {
    static RE: std::sync::OnceLock<regex::Regex> = std::sync::OnceLock::new();
    if !verbo(pide).is_some_and(|x| ["busca", "filtra", "search", "find", "filter"].contains(&x.as_str())) {
        return None;
    }
    let campos: Vec<&Control> = v.iter().filter(|c| c.tipo == "campo" && [" buscar", " filtrar", " search", " filter"].iter().any(|x| super::fichas::llano(&c.nombre).starts_with(x))).collect();
    // en Biblioteca hay dos: el de arriba busca dentro de los textos y el de la lista la filtra
    let t = super::fichas::llano(pide);
    let de_la_lista = [" lista", " tabla", " filtra", " filter", " list ", " table", " los de ", " las de "].iter().any(|x| t.contains(x));
    let uno = match campos[..] {
        [uno] => uno,
        _ => campos.into_iter().find(|c| de_la_lista && [" filtrar", " filter"].iter().any(|x| super::fichas::llano(&c.nombre).starts_with(x)))?,
    };
    let re = RE.get_or_init(|| regex::Regex::new(r"(?i)^(?:por favor,? |please,? )?(?:b[uú]sca\w*|filtra\w*|search|find|filter)(?: (?:en|in|por|by|for))?(?: (?:la|el|mi|esta|the|my|this) (?:lista|tabla|biblioteca|pantalla|list|table|library|screen))?(?: (?:for|por))?(?: (?:los|las|lo|el|la|the)? ?(?:art[ií]culos|documentos|papers|articles|ones|documents)?)?(?: ?(?:de|sobre|que hablan? de|on|about|by|from))? +(.+?)[.!?]*$").expect("patrón"));
    let que = re.captures(pide.trim())?[1].trim().to_string();
    let palabras = que.split_whitespace().count();
    (palabras > 0 && palabras <= 4).then(|| json!({"opcion": format!("c{}", uno.n), "texto": que}))
}

/// «Apunta una idea: …», ya en Memos: su botón abre la ventana donde se escribe.
fn en_un_memo(pide: &str, v: &[Control]) -> Option<Value> {
    let c = v.iter().find(|c| c.tipo == "boton" && super::fichas::llano(&c.nombre).trim() == "memo")?;
    verbo(pide).is_some_and(|x| APUNTA.contains(&x.as_str())).then(|| json!({"opcion": format!("c{}", c.n), "texto": ""}))
}

/// «Comprueba si existe este DOI: 10.…»: va al campo que lo pide o, si no está a la vista, a la pestaña de las referencias.
fn con_su_doi(pide: &str, v: &[Control]) -> Option<Value> {
    let doi = crate::literatura::verificar::extraer_dois(pide).into_iter().next()?;
    let nombra = |c: &&Control, x: &str| super::fichas::llano(&c.nombre).contains(x);
    if let Some(c) = v.iter().find(|c| c.tipo == "campo" && (nombra(c, "doi") || nombra(c, "referencia"))) {
        return Some(json!({"opcion": format!("c{}", c.n), "texto": doi}));
    }
    v.iter().find(|c| c.tipo == "pestana" && nombra(c, "referenc")).map(|c| json!({"opcion": format!("c{}", c.n), "texto": ""}))
}

/// Cuántas cosas se piden: «abre la biblioteca y filtra por año» son dos.
pub fn partes(m: &str) -> usize {
    let m = mandato(m);
    1 + [", ", " y ", " luego ", " después ", " and ", " then "].iter().map(|x| m.matches(x).count()).sum::<usize>()
}

const PIDE: &str = "Una persona usa un programa y pide que hagas algo en la pantalla. Di qué control hay que usar.\n\
- «opcion»: el código del control de la lista. Si ninguno hace lo que pide, «ninguno».\n\
- «texto»: solo si es un campo para escribir o una lista: lo que hay que poner, copiado de lo que dijo la persona. Si no lo dijo, vacío.\n\
No elijas uno parecido que haga otra cosa. Si lo que pide necesita varios pasos, elige el primero que falte.";

/// Lo que tiene que parecerse un control a lo que se pide. Más si borra algo («deshaz lo último» no es «Borrar la revisión») o si es un campo
/// y no se dijo qué escribir («haz un metaanálisis» no es «Tu pregunta»).
const PARECIDO: f32 = 0.42;
const MUY_PARECIDO: f32 = 0.8;

/// Qué hacer. `None`: en esta pantalla no hay con qué.
pub async fn elegir(ia: &Ia, pide: &str, pantalla: &str, v: &[Control], hechos: &[String], ingles: bool) -> Result<Option<Value>, String> {
    // «crea un código que se llame soledad» no es buscar «soledad»
    let crea = verbo(pide).is_some_and(|x| ["crea", "anade", "agrega", "apunta", "anota", "jot", "haz", "hace", "genera", "create", "add", "make", "generate"].contains(&x.as_str()));
    let busca = |c: &Control| c.tipo == "campo" && [" buscar", " filtrar", " resaltar", " search", " filter", " highlight", " tu pregunta", " your question"].iter().any(|x| super::fichas::llano(&c.nombre).starts_with(x));
    // lo que ya se hizo no se vuelve a ofrecer
    let hecho = |c: &Control| hechos.iter().any(|h| h.ends_with(&format!("«{}»", c.nombre)));
    // «saca las ideas de todos» no es elegir qué ideas se ven
    let saca = verbo(pide).is_some_and(|x| ["saca", "genera", "calcula", "generate", "compute", "calculate"].contains(&x.as_str()));
    let v: Vec<Control> = v.iter().filter(|c| !hecho(c) && !(crea && busca(c)) && !(saca && c.tipo == "lista")).cloned().collect();
    let v = v.as_slice();
    let manda = mandato(pide);
    // lo que se entiende sin preguntar a nadie sale al momento
    let de_camino = hechos.iter().all(|h| h.starts_with("[camino]") && !h.contains("poner "));
    if let Some(r) = a_buscar(pide, v).or_else(|| con_su_doi(pide, v)).or_else(|| en_un_memo(pide, v)).filter(|_| de_camino) {
        let mut o = orden(&r, pide, v);
        if let Some(o) = o.as_mut().filter(|o| o["tipo"] == "pestana") {
            o["sigue"] = json!(true);
        }
        return Ok(o);
    }
    let cerca = super::destino::parecidos(ia, manda, &v.iter().map(|c| format!("{} {}", c.nombre, c.valor)).collect::<Vec<_>>()).await.unwrap_or_default();
    let opciones = opciones(manda, v, &cerca, ingles);
    let mut codigos: Vec<&str> = opciones.iter().map(|x| x.1.as_str()).collect();
    let mut ya = String::new();
    if hechos.is_empty() {
        codigos.push("ninguno");
    } else {
        codigos.push("listo");
        ya = format!("YA HECHO: {}\nSi con eso está todo lo que pide, elige «listo».\n", hechos.join("; "));
    }
    let forma = json!({"type": "object", "properties": {"opcion": {"type": "string", "enum": codigos}, "texto": {"type": "string", "maxLength": 300}}, "required": ["opcion", "texto"]});
    let r = match nombrado(manda, &opciones, v).filter(|_| hechos.is_empty()) {
        Some(r) => r,
        None => {
            let lista: String = opciones.iter().map(|(_, c, n)| format!("{c}: {n}\n")).collect();
            ia.json_con_forma(PIDE, &format!("PANTALLA: {pantalla}\nCONTROLES:\n{lista}\nPIDE: {pide}\n{ya}"), 160, forma).await?
        }
    };
    let Some(mut o) = orden(&r, pide, v) else { return Ok(None) };
    let i = v.iter().position(|c| o["control"] == c.n);
    if let (Some(i), false) = (i, cerca.is_empty()) {
        let puntos = opciones.iter().find(|x| x.1 == format!("c{}", v[i].n)).map_or(0.0, |x| x.0);
        let campo_vacio = v[i].tipo == "campo" && o["falta_texto"] == true;
        if puntos < if o["cuidado"] == true || campo_vacio { MUY_PARECIDO } else { PARECIDO } {
            return Ok(None);
        }
    }
    // «ponlo en inglés»: de la lista se elige entre lo que tiene, con otro nombre o en otro idioma
    if let Some(c) = i.map(|i| &v[i]).filter(|c| c.tipo == "lista" && o["falta_texto"] == true) {
        let hay: Vec<&str> = c.valor.split(" / ").chain(["ninguna"]).collect();
        let (x, _) = ia.elegir("Una persona pide un cambio en un programa. Di cuál de las opciones de la lista quiere. Si no lo dice, «ninguna».", &format!("LISTA «{}»: {}\nPIDE: {pide}", c.nombre, c.valor), "opcion", &hay).await?;
        if x != "ninguna" {
            (o["texto"], o["falta_texto"]) = (json!(x), json!(false));
        }
    }
    Ok(Some(o))
}

/// Lo elegido, si existe y si lo que se va a escribir lo dijo la persona.
fn orden(r: &Value, pide: &str, v: &[Control]) -> Option<Value> {
    let cual = r["opcion"].as_str()?;
    if cual == "listo" {
        return Some(json!({"listo": true}));
    }
    if let Some(s) = SITIOS.iter().find(|s| s.0 == cual) {
        return Some(json!({"ir": s.0, "nombre": [s.1, s.2]}));
    }
    let c = v.iter().find(|c| cual == format!("c{}", c.n))?;
    let escribe = matches!(c.tipo.as_str(), "campo" | "lista");
    let dicho = r["texto"].as_str().unwrap_or("").trim().trim_matches(['«', '»', '"', '“', '”']).trim();
    let suyo = !dicho.is_empty() && super::fichas::llano(pide).contains(&super::fichas::llano(dicho));
    // en una lista, el nombre de una de sus opciones o lo que dijo la persona, si está en alguna
    let vale = if c.tipo == "lista" { !dicho.is_empty() && c.valor.split(" / ").any(|x| x == dicho || suyo && super::fichas::llano(x).contains(super::fichas::llano(dicho).trim())) } else { suyo };
    Some(json!({"control": c.n, "tipo": c.tipo, "nombre": c.nombre, "texto": if escribe && vale { dicho } else { "" }, "falta_texto": escribe && !vale, "cuidado": con_cuidado(&c.nombre)}))
}

#[cfg(test)]
mod pruebas {
    use super::*;

    fn c(n: usize, tipo: &str, nombre: &str, valor: &str) -> Control {
        Control { n, tipo: tipo.into(), nombre: nombre.into(), valor: valor.into() }
    }

    #[test]
    fn lo_parecido_va_delante_y_cabe() {
        let v: Vec<Control> = (0..60).map(|i| c(i, "boton", &format!("Cosa {i}"), "")).chain([c(99, "boton", "Nueva matriz", "")]).collect();
        let o = opciones("crea una matriz nueva", &v, &[], false);
        assert_eq!((o.len(), o[0].1.as_str()), (TOPE, "c99"));
        assert!(o.iter().any(|x| x.1 == "#matriz"));
        // nombrado entero y sin rival no se pregunta al modelo; con rival, sí
        let cerca: Vec<f32> = v.iter().map(|c| if c.n == 99 { 0.9 } else { 0.4 }).collect();
        assert_eq!(nombrado("crea una matriz nueva", &opciones("crea una matriz nueva", &v, &cerca, false), &v).unwrap()["opcion"], "c99");
        let dos = [c(1, "boton", "Nueva matriz", ""), c(2, "boton", "Nueva matriz vacía", "")];
        assert!(nombrado("crea una matriz nueva", &opciones("crea una matriz nueva", &dos, &[0.9, 0.85], false), &dos).is_none());
        let mapa = [c(1, "boton", "Ver todo", ""), c(2, "pestana", "Citas 40", ""), c(3, "boton", "Más", "")];
        assert_eq!(nombrado("muestra las citas", &[], &mapa).unwrap()["opcion"], "c2");
        assert!(nombrado("muestra más cosas", &[], &mapa).is_none());
    }

    #[test]
    fn lo_que_se_busca_en_la_lista() {
        let v = [c(1, "campo", "Buscar en la biblioteca", ""), c(2, "casilla", "Solo los de Fabry", "")];
        let que = |p: &str| a_buscar(p, &v).map(|x| x["texto"].as_str().unwrap_or("").to_string());
        for (p, t) in [("busca en la lista los de Fabry", "Fabry"), ("búscame los artículos sobre soledad", "soledad"), ("Busca Frankl.", "Frankl"), ("search the library for burnout", "burnout"), ("filtra por Steger", "Steger")] {
            assert_eq!(que(p).as_deref(), Some(t), "{p}");
        }
        let dos = [c(1, "campo", "Buscar en mis documentos", ""), c(4, "campo", "Filtrar", "")];
        assert_eq!(a_buscar("busca en la lista los de Fabry", &dos).unwrap()["opcion"], "c4");
        assert!(a_buscar("busca soledad", &dos).is_none());
        assert!(que("busca estudios longitudinales sobre propósito en la vida y mortalidad").is_none() && que("ordena por año").is_none());
        let v = [c(1, "pestana", "Referencias", ""), c(2, "casilla", "Comprobar también los DOI en Crossref", "")];
        assert_eq!(con_su_doi("comprueba si este DOI existe: 10.1371/journal.pone.0363212", &v).unwrap()["opcion"], "c1");
        let v = [c(1, "pestana", "Referencias", ""), c(3, "campo", "Pega tus referencias o DOI", "")];
        assert_eq!(con_su_doi("comprueba si este DOI existe: 10.1371/journal.pone.0363212", &v).unwrap()["texto"], "10.1371/journal.pone.0363212");
        assert_eq!(donde_se_hace("apunta una idea: estudiar el sueño en judocas", "mapa").map(|i| SITIOS[i].0), Some("#investigacion/memos"));
        assert_eq!(en_un_memo("apunta una idea: estudiar el sueño", &[c(7, "boton", "Memo", "")]).unwrap()["opcion"], "c7");
        assert!(donde_se_hace("anota esto", "documento/3").is_none());
    }

    #[test]
    fn solo_se_escribe_lo_que_dijo_la_persona() {
        let v = [c(1, "campo", "Título", ""), c(2, "boton", "Borrar la matriz", ""), c(3, "lista", "Orden", "Título / Autor / Año")];
        let r = |o: &str, t: &str, p: &str| orden(&json!({"opcion": o, "texto": t}), p, &v);
        assert_eq!(r("c1", "Propósito y salud", "ponle de título «Propósito y salud»").unwrap()["texto"], "Propósito y salud");
        let x = r("c1", "Un título que se inventa", "ponle un título").unwrap();
        assert!(x["texto"] == "" && x["falta_texto"] == true);
        assert_eq!(r("c2", "", "borra esta matriz").unwrap()["cuidado"], true);
        assert_eq!(r("c3", "Año", "ordena por fecha").unwrap()["texto"], "Año");
        assert!(r("ninguno", "", "haz café").is_none() && r("c77", "", "x").is_none());
        assert_eq!(r("#mapa", "", "enséñame el mapa").unwrap()["ir"], "#mapa");
    }

    #[test]
    fn una_orden_no_es_una_pregunta() {
        for m in ["exporta la matriz a Excel", "cámbiale el nombre", "por favor, tráeme lo de Zotero", "¿puedes ordenar… ? ordena por año", "please add a column", "abrí los ajustes", "ponlo en inglés", "can you export this"] {
            assert_eq!(es_orden(m), !m.contains("ordenar"), "{m}");
        }
        for m in ["¿cómo exporto la matriz?", "la matriz está vacía", "¿qué significa esto?", "quiero comparar estudios", "how do I export", "dime qué falta"] {
            assert!(!es_orden(m), "{m}");
        }
    }

    #[test]
    fn ir_a_un_sitio_no_necesita_modelo() {
        for (m, r) in [("Llévame a la biblioteca", "#biblioteca"), ("muéstrame los códigos", "#investigacion/codigos"), ("vamos a los ajustes", "#ajustes"), ("enséñame los huecos", "#mapa/huecos"), ("show me the citation map", "#mapa/citas"), ("quiero ver mis memos, llévame", "#investigacion/memos"), ("take me to the settings", "#ajustes"), ("abre la literatura", "#literatura"), ("abre el mapa", "#mapa")] {
            assert_eq!(directo(m).map(|i| SITIOS[i].0), Some(r), "{m}");
        }
        // ordenar y filtrar se hace en su pantalla: desde otra, primero se va
        let en = |m: &str, ruta: &str| donde_se_hace(m, ruta).map(|i| SITIOS[i].0);
        assert_eq!((en("ponme la biblioteca ordenada por el nombre del autor", "inicio"), en("sort my library by year", "matriz/3")), (Some("#biblioteca"), Some("#biblioteca")));
        assert_eq!((en("ponme la biblioteca ordenada por autor", "biblioteca"), en("ordena la tabla por año", "matriz/3"), en("abre la biblioteca", "inicio")), (None, None, None));
        assert_eq!(primera_parte("abre la biblioteca y filtra por año").and_then(directo).map(|i| SITIOS[i].0), Some("#biblioteca"));
        assert!(primera_parte("abre la biblioteca").is_none());
        for m in ["enséñame a comprobar las citas", "abre la matriz Medición Psicometría", "¿qué dice el mapa?", "muéstrame qué dicen los estudios sobre el duelo"] {
            assert!(directo(m).is_none(), "{m}: {:?}", directo(m));
        }
    }

    #[test]
    fn lo_que_no_tiene_vuelta_lo_pulsa_la_persona() {
        assert!(con_cuidado("Borrar") && con_cuidado("Quitar de la biblioteca") && con_cuidado("Delete the matrix") && con_cuidado("Cerrar la sesión"));
        assert!(!con_cuidado("Nueva matriz") && !con_cuidado("Exportar") && !con_cuidado("Cambiar el nombre"));
    }
}
