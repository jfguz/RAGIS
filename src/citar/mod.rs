//! «Poner las citas»: la persona escribe en su Word con claves (`[@steger2006, p. 5]`) y RAGIS le devuelve el mismo
//! documento, con su formato intacto, con las citas y la lista de referencias en el estilo que pidan.
use crate::estilos::{self, Citada, Estilo, Trozo};
use crate::formatos::{self, Referencia};
use documento::{Cambio, Clase, Parrafo};
use lector::{Marca, Una};
use serde_json::{json, Value};
use std::collections::{BTreeMap, HashMap};
use std::io::Read;

pub(crate) mod documento;
pub(crate) mod lector;
pub use lector::es_sitio_de_lista;

pub const FORMATOS: &[&str] = &["docx", "odt", "md", "qmd", "txt"];

pub struct Citado {
    pub archivo: Vec<u8>,
    pub informe: Value,
}

/// Las obras de la biblioteca por clave, y por DOI para quien prefiera citar así.
pub(crate) struct Obras<'a> {
    refs: &'a [Referencia],
    por: HashMap<String, usize>,
}

impl<'a> Obras<'a> {
    pub(crate) fn de(refs: &'a [Referencia]) -> Self {
        let mut por = HashMap::new();
        for (i, r) in refs.iter().enumerate() {
            for k in [&r.clave, &r.doi] {
                if !k.is_empty() {
                    por.entry(k.to_lowercase()).or_insert(i);
                }
            }
        }
        Obras { refs, por }
    }
    pub(crate) fn cual(&self, clave: &str) -> Option<usize> {
        self.por.get(&clave.to_lowercase()).copied()
    }
    /// Claves que se le parecen: mismo apellido o casi.
    pub(crate) fn parecidas(&self, clave: &str) -> Vec<String> {
        let letras = |k: &str| k.to_lowercase().chars().take_while(|c| c.is_alphabetic() || *c == '-').collect::<String>();
        let l = letras(clave);
        // una o dos letras de diferencia; a igual apellido, primero la que más se parece entera
        let mut v: Vec<(usize, usize, &str)> = self.refs.iter().filter(|r| !r.clave.is_empty()).map(|r| (erratas(&l, &letras(&r.clave)), erratas(&clave.to_lowercase(), &r.clave.to_lowercase()), r.clave.as_str())).filter(|x| x.0 <= l.chars().count() / 4).collect();
        v.sort();
        v.into_iter().take(3).map(|x| x.2.to_string()).collect()
    }
}

/// Letras que hay que quitar, poner o cambiar para pasar de una palabra a otra.
pub(crate) fn erratas(a: &str, b: &str) -> usize {
    let b: Vec<char> = b.chars().collect();
    let mut fila: Vec<usize> = (0..=b.len()).collect();
    for (i, x) in a.chars().enumerate() {
        let mut diagonal = std::mem::replace(&mut fila[0], i + 1);
        for (j, y) in b.iter().enumerate() {
            let nuevo = (diagonal + usize::from(x != *y)).min(fila[j] + 1).min(fila[j + 1] + 1);
            diagonal = std::mem::replace(&mut fila[j + 1], nuevo);
        }
    }
    fila[b.len()]
}

/// Una cita encontrada, a la espera de que el estilo la escriba.
pub(crate) struct Pedida {
    /// Archivo del documento, párrafo y posiciones dentro de su texto.
    pub donde: (usize, usize, usize, usize),
    /// Para numerarlas como se leen: una nota va donde está su llamada.
    pub orden: (usize, usize),
    pub original: String,
    pub obras: Vec<(usize, Una)>,
}

/// Las citas y los sitios para la lista de un texto, y las claves que no se conocen.
#[derive(Default)]
pub(crate) struct Buscadas {
    pub pedidas: Vec<Pedida>,
    /// (archivo, párrafo, ¿ocupa el párrafo entero?, desde, hasta)
    pub listas: Vec<(usize, usize, bool, usize, usize)>,
    pub ajenas: BTreeMap<String, usize>,
}

impl Buscadas {
    pub(crate) fn mirar(&mut self, t: &str, obras: &Obras, donde: (usize, usize), orden: usize, saltar: &[(usize, usize)]) {
        for h in lector::citas(t) {
            if saltar.iter().any(|(a, z)| h.desde < *z && h.hasta > *a) {
                continue;
            }
            let v = match h.marca {
                Marca::Lista => {
                    self.listas.push((donde.0, donde.1, t.trim() == &t[h.desde..h.hasta], h.desde, h.hasta));
                    continue;
                }
                Marca::Citas(v) => v,
            };
            let ajenas: Vec<&Una> = v.iter().filter(|u| obras.cual(&u.clave).is_none()).collect();
            if ajenas.is_empty() {
                let obras = v.iter().filter_map(|u| Some((obras.cual(&u.clave)?, u.clone()))).collect();
                self.pedidas.push(Pedida { donde: (donde.0, donde.1, h.desde, h.hasta), orden: (orden, h.desde), original: t[h.desde..h.hasta].to_string(), obras });
            }
            for u in ajenas {
                // «@usuario» en medio de una frase no tiene por qué ser una cita
                if !u.en_la_frase || u.clave.chars().any(|c| c.is_ascii_digit()) {
                    *self.ajenas.entry(u.clave.clone()).or_default() += 1;
                }
            }
        }
    }
}

#[derive(Default)]
pub(crate) struct Hecho {
    /// En el orden en que se piden.
    pub citas: Vec<Vec<Trozo>>,
    pub lista: Vec<(String, String)>,
    pub avisos: Vec<String>,
}

fn escribir(b: &mut Buscadas, obras: &Obras, estilo: &Estilo, idioma: &str) -> Hecho {
    b.pedidas.sort_by_key(|p| p.orden);
    componer(&b.pedidas.iter().map(|p| (p.original.as_str(), p.obras.as_slice())).collect::<Vec<_>>(), obras.refs, estilo, idioma)
}

/// Escribe las citas en el orden en que se leen: (cómo se la nombra en un aviso, sus obras).
pub(crate) fn componer(pedidas: &[(&str, &[(usize, Una)])], refs: &[Referencia], estilo: &Estilo, idioma: &str) -> Hecho {
    // en estos el nombre de «Steger et al. [1]» no lo pone el estilo
    let aparte = estilo.numerico() || estilo.de_notas();
    // solo lo citado: la letra de «2006a» depende de lo que hay en este documento
    let mut usadas: Vec<usize> = vec![];
    let citas: Vec<Vec<Citada>> = pedidas
        .iter()
        .map(|(_, obras)| {
            obras
                .iter()
                .map(|(i, u)| {
                    let obra = usadas.iter().position(|x| x == i).unwrap_or_else(|| {
                        usadas.push(*i);
                        usadas.len() - 1
                    });
                    let (parte, pagina) = u.parte.clone().map_or((None, String::new()), |(a, b)| (Some(a), b));
                    Citada { obra, en_la_frase: u.en_la_frase && !aparte, solo_anio: u.solo_anio && !aparte && pagina.is_empty(), pagina, parte }
                })
                .collect()
        })
        .collect();
    let suyas: Vec<Referencia> = usadas.iter().map(|i| refs[*i].clone()).collect();
    let r = estilo.escribir(&suyas, &citas, idioma);
    let mut avisos = vec![];
    let escritas = r.citas.into_iter().zip(pedidas).map(|(mut t, (original, obras))| {
        if let Some((i, _)) = obras.first().filter(|x| x.1.en_la_frase && aparte) {
            let pegada = t.first().is_some_and(|x| x.volada) || estilo.de_notas();
            t.insert(0, Trozo { texto: format!("{}{}", en_la_frase(&refs[*i], idioma), if pegada { "" } else { " " }), ..Default::default() });
        }
        for (i, _) in obras.iter().filter(|x| x.1.en_la_frase) {
            if let Some(x) = t.iter_mut().find(|x| x.texto.contains(" & ")) {
                x.texto = crate::estilos::arreglos::en_la_frase(&x.texto, &refs[*i], idioma == "en");
            }
        }
        // solo el año, con su página: a «(Steger et al., 2006, p. 5)» se le quitan los nombres
        if let [(i, u)] = obras {
            if let (true, Some(a)) = (u.solo_anio && u.parte.is_some() && !aparte, refs[*i].anio.map(|a| a.to_string())) {
                // «1946/2015» en APA, «[1946] 2015» en Chicago
                let anios = refs[*i].original_en(idioma == "en").into_iter().flat_map(|o| [format!("{o}/{a}"), format!("[{o}] {a}")]).chain([a.clone()]).collect::<Vec<_>>();
                if let Some((n, k)) = anios.iter().find_map(|a| t.iter().enumerate().find_map(|(n, x)| Some((n, x.texto.find(a.as_str())?)))) {
                    t.drain(..n);
                    t[0].texto = format!("({}", &t[0].texto[k..]);
                }
            }
        }
        // «Steger lo dijo antes (2006)»
        if !estilo.de_notas() && obras.iter().all(|x| x.1.solo_anio) && t.iter().all(|x| !x.volada) && !t.first().is_some_and(|x| x.texto.starts_with(['(', '['])) {
            t.insert(0, Trozo { texto: "(".into(), ..Default::default() });
            t.push(Trozo { texto: ")".into(), ..Default::default() });
        }
        con_palabras(t, obras, refs, original, &mut avisos)
    }).collect();
    Hecho { citas: escritas, lista: r.lista, avisos }
}

/// «Steger», «Steger y Frankl», «Steger et al.»
pub(crate) fn en_la_frase(r: &Referencia, idioma: &str) -> String {
    let v: Vec<String> = r.autores.split(';').map(str::trim).filter(|a| !a.is_empty()).map(formatos::apellido_cita).collect();
    match v.as_slice() {
        [] => r.titulo.clone(),
        [a] => a.clone(),
        [a, b] => format!("{a} {} {b}", if idioma == "en" { "and" } else { "y" }),
        [a, ..] => format!("{a} et al."),
    }
}

/// «véase» y «énfasis añadido»: el estilo no los conoce y se ponen junto a su obra.
fn con_palabras(mut t: Vec<Trozo>, obras: &[(usize, Una)], refs: &[Referencia], original: &str, avisos: &mut Vec<String>) -> Vec<Trozo> {
    let abre = |t: &[Trozo]| t.first().is_some_and(|x| x.texto.starts_with(['(', '[']));
    for (k, (i, u)) in obras.iter().enumerate() {
        if !u.antes.is_empty() {
            let autor = refs[*i].autores.split(';').next().map(formatos::apellido_cita).unwrap_or_default();
            let sitio = t.iter().enumerate().find_map(|(n, x)| x.texto.find(&autor).filter(|_| !autor.is_empty()).map(|p| (n, p)));
            match sitio {
                Some((n, p)) => t[n].texto.insert_str(p, &format!("{} ", u.antes)),
                None if k == 0 && abre(&t) => t[0].texto.insert_str(1, &format!("{} ", u.antes)),
                None if k == 0 => t.insert(0, Trozo { texto: format!("{} ", u.antes), ..Default::default() }),
                None => avisos.push(format!("En {original} no hubo dónde poner «{}».", u.antes)),
            }
        }
        if !u.despues.is_empty() {
            let todo = estilos::plano(&t);
            let fin = todo.len() - todo.chars().next_back().filter(|c| ")]".contains(*c)).map_or(0, char::len_utf8);
            // el estilo puede cambiar el orden de las obras: las palabras van con la suya
            let autor = refs[*i].autores.split(';').next().map(formatos::apellido_cita).unwrap_or_default();
            let suyo = todo.find(&autor).filter(|_| !autor.is_empty()).map(|p| todo[p..].find("; ").map_or(fin, |x| p + x));
            match suyo.or((k + 1 == obras.len() && fin < todo.len()).then_some(fin)) {
                Some(p) => meter(&mut t, p, &format!(", {}", u.despues)),
                None => avisos.push(format!("En {original} no hubo dónde poner «{}».", u.despues)),
            }
        }
    }
    t
}

/// Mete unas palabras en la posición `p` del texto seguido.
fn meter(t: &mut [Trozo], mut p: usize, que: &str) {
    for x in t {
        if p <= x.texto.len() {
            return x.texto.insert_str(p, que);
        }
        p -= x.texto.len();
    }
}

pub fn citar(nombre: &str, bytes: &[u8], refs: &[Referencia], estilo: &Estilo, idioma: &str) -> Result<Citado, String> {
    if estilo.de_notas() {
        return Err(format!("{} pone las citas en notas al pie y RAGIS aún no las escribe. Elige un estilo que cite en el texto.", estilo.nombre));
    }
    let obras = Obras::de(refs);
    let ext = nombre.rsplit('.').next().unwrap_or("").to_lowercase();
    match ext.as_str() {
        "docx" => en_zip(bytes, Clase::Word, &obras, estilo, idioma),
        "odt" => en_zip(bytes, Clase::Odt, &obras, estilo, idioma),
        "md" | "qmd" | "txt" => en_texto(&crate::texto::codificacion::de_bytes(bytes), &obras, estilo, idioma),
        _ => Err(format!("Formato no admitido ({}).", FORMATOS.join(", "))),
    }
}

/// Un número volado va pegado a la palabra: se lleva el espacio de antes.
fn pegada(texto: &str, desde: usize, cita: &[Trozo]) -> usize {
    let antes = texto[..desde].trim_end_matches([' ', '\u{a0}']);
    if cita.first().is_some_and(|x| x.volada) && antes.ends_with(|c: char| c.is_alphanumeric() || ".,;:)»”\"".contains(c)) { antes.len() } else { desde }
}

fn informe(b: &Buscadas, h: &Hecho, obras: &Obras, estilo: &Estilo, mut avisos: Vec<String>) -> Value {
    avisos.extend(h.avisos.iter().cloned());
    let cambios: Vec<Value> = b.pedidas.iter().zip(&h.citas).map(|(p, t)| json!({"antes": p.original, "despues": estilos::plano(t)})).collect();
    let ajenas = desconocidas(&b.ajenas, obras);
    json!({"estilo": estilo.nombre, "citas": cambios, "lista": h.lista.iter().map(|x| x.1.as_str()).collect::<Vec<_>>(), "desconocidas": ajenas, "avisos": avisos})
}

/// Las claves que no están en la biblioteca, con las que se les parecen.
pub(crate) fn desconocidas(v: &BTreeMap<String, usize>, obras: &Obras) -> Value {
    v.iter().map(|(k, n)| json!({"clave": k, "veces": n, "parecidas": obras.parecidas(k)})).collect()
}

fn sin_citas(b: &Buscadas) -> Result<(), String> {
    if !b.pedidas.is_empty() {
        return Ok(());
    }
    Err(if b.ajenas.is_empty() {
        "No encontré ninguna cita con clave en el documento. Se escriben así: [@steger2006, p. 5].".into()
    } else {
        format!("Ninguna de las claves del documento está en tu biblioteca: {}.", b.ajenas.keys().take(8).map(|k| format!("@{k}")).collect::<Vec<_>>().join(", "))
    })
}

pub(crate) fn es_titulo_de_lista(t: &str) -> bool {
    let n = crate::texto::normalizar(t);
    let n = n.trim_start_matches(|c: char| !c.is_alphabetic()).trim_end_matches(|c: char| !c.is_alphabetic());
    ["referencias", "referencias bibliograficas", "bibliografia", "lista de referencias", "references", "bibliography", "reference list", "works cited", "obras citadas"].contains(&n)
}

pub(crate) const LISTA_REPETIDA: &str = "Solo se pone una lista de referencias: las demás marcas [@bibliografia] se quitaron.";
pub(crate) const YA_HABIA: &str = "El documento ya tenía texto detrás del título de las referencias. La lista nueva va delante: revisa si sobra lo anterior.";

fn en_zip(bytes: &[u8], clase: Clase, obras: &Obras, estilo: &Estilo, idioma: &str) -> Result<Citado, String> {
    let mut z = crate::convertir::abrir_zip(bytes)?;
    let rutas: &[&str] = if clase == Clase::Word { &["word/document.xml", "word/footnotes.xml", "word/endnotes.xml"] } else { &["content.xml"] };
    let partes: Vec<(&str, String)> = rutas.iter().filter_map(|r| Some((*r, crate::convertir::de_zip(&mut z, r)?))).collect();
    let cuerpo = partes.first().filter(|p| p.0 == rutas[0]).map(|p| p.1.as_str()).ok_or("El documento no tiene texto.")?;
    let parrafos: Vec<Vec<Parrafo>> = partes.iter().map(|p| documento::parrafos(&p.1, clase)).collect();
    let mut b = Buscadas::default();
    for (a, v) in parrafos.iter().enumerate() {
        for (i, p) in v.iter().enumerate() {
            let orden = p.nota.as_ref().map_or(p.desde, |n| {
                let marca = format!("<w:{}noteReference", if n.starts_with('f') { "foot" } else { "end" });
                cuerpo.match_indices(&marca).map(|x| x.0).find(|i| crate::convertir::atributo(&cuerpo[*i..*i + 200.min(cuerpo.len() - i)].split('>').next().unwrap_or("")[marca.len()..], "w:id").as_deref() == Some(&n[1..])).unwrap_or(usize::MAX)
            });
            b.mirar(&p.texto(), obras, (a, i), orden, &[]);
        }
    }
    sin_citas(&b)?;
    let h = escribir(&mut b, obras, estilo, idioma);
    let mut avisos = vec![];
    if cuerpo.contains("ADDIN ZOTERO_") || cuerpo.contains("ADDIN CSL_CITATION") || cuerpo.contains("ADDIN EN.CITE") {
        avisos.push("El documento ya tiene citas de Zotero, Mendeley o EndNote: siguen como estaban y no entran en esta lista.".into());
    }
    let lista: Vec<Vec<Trozo>> = h.lista.iter().map(|x| estilos::de_html(&x.1)).collect();
    let mut cambios: Vec<Vec<Cambio>> = partes.iter().map(|_| vec![]).collect();
    // dónde va la lista: en su marca, detrás de su título o al final
    let v = &parrafos[0];
    let modelo = b.pedidas.iter().rev().find(|p| p.donde.0 == 0).map(|p| &v[p.donde.1]).or_else(|| v.iter().rev().find(|p| p.texto().chars().count() > 80)).or(v.first()).ok_or("El documento no tiene texto.")?;
    let mut como = modelo;
    let marca = b.listas.iter().find(|l| l.0 == 0 && l.2);
    if let Some(m) = marca {
        como = &v[m.1];
        cambios[0].push(Cambio { desde: como.desde, hasta: como.hasta, nuevo: documento::lista(&lista, como, None, clase) });
    } else if let Some(i) = v.iter().rposition(|p| es_titulo_de_lista(&p.texto())) {
        cambios[0].push(Cambio { desde: v[i].hasta, hasta: v[i].hasta, nuevo: documento::lista(&lista, modelo, None, clase) });
        if v[i + 1..].iter().any(|p| p.desde > v[i].hasta && !p.texto().trim().is_empty()) {
            avisos.push(YA_HABIA.into());
        }
    } else {
        let fin = documento::final_del_texto(cuerpo, clase);
        cambios[0].push(Cambio { desde: fin, hasta: fin, nuevo: documento::lista(&lista, modelo, Some(if idioma == "en" { "References" } else { "Referencias" }), clase) });
    }
    if b.listas.len() > usize::from(marca.is_some()) {
        avisos.push(if marca.is_some() { LISTA_REPETIDA } else { "La marca [@bibliografia] tiene que ir sola en su párrafo: se quitó y la lista va al final." }.into());
    }
    // en cada párrafo, sus citas de una vez
    let mut por_parrafo: BTreeMap<(usize, usize), Vec<documento::Puesto>> = BTreeMap::new();
    for (p, t) in b.pedidas.iter().zip(&h.citas) {
        let desde = pegada(&parrafos[p.donde.0][p.donde.1].texto(), p.donde.2, t);
        por_parrafo.entry((p.donde.0, p.donde.1)).or_default().push((desde, p.donde.3, t.clone()));
    }
    for l in b.listas.iter().filter(|l| marca.is_none_or(|m| *l != m)) {
        por_parrafo.entry((l.0, l.1)).or_default().push((l.3, l.4, vec![]));
    }
    for ((a, i), mut t) in por_parrafo {
        t.sort_by_key(|x| x.0);
        cambios[a].extend(documento::en_parrafo(&parrafos[a][i], &t, clase));
    }
    let nuevas: HashMap<&str, String> = partes
        .iter()
        .zip(cambios)
        .map(|((ruta, xml), c)| {
            let x = documento::aplicar(xml, c);
            (*ruta, if clase == Clase::Odt { documento::estilos_odt(&x, como) } else { x })
        })
        .collect();
    Ok(Citado { archivo: rehacer(bytes, &nuevas)?, informe: informe(&b, &h, obras, estilo, avisos) })
}

/// El mismo ZIP con algunos archivos cambiados o añadidos. Los demás se copian sin descomprimir.
pub(crate) fn rehacer(bytes: &[u8], nuevas: &HashMap<&str, String>) -> Result<Vec<u8>, String> {
    let mal = |e: zip::result::ZipError| format!("No se pudo escribir el documento: {e}");
    let mut de = crate::convertir::abrir_zip(bytes)?;
    let mut a = zip::ZipWriter::new(std::io::Cursor::new(Vec::with_capacity(bytes.len() + 65536)));
    let poner = |a: &mut zip::ZipWriter<_>, n: &str, x: &str| {
        a.start_file(n, zip::write::SimpleFileOptions::default().compression_method(zip::CompressionMethod::Deflated)).map_err(mal)?;
        std::io::copy(&mut x.as_bytes().take(u64::MAX), a).map_err(|e| e.to_string()).map(|_| ())
    };
    let mut puestas = vec![];
    for i in 0..de.len() {
        let f = de.by_index_raw(i).map_err(mal)?;
        let n = f.name().to_string();
        match nuevas.get(n.as_str()) {
            Some(x) => poner(&mut a, &n, x)?,
            None => a.raw_copy_file(f).map_err(mal)?,
        }
        puestas.push(n);
    }
    let mut faltan: Vec<_> = nuevas.iter().filter(|(n, _)| !puestas.iter().any(|p| p == *n)).collect();
    faltan.sort();
    for (n, x) in faltan {
        poner(&mut a, n, x)?;
    }
    Ok(a.finish().map_err(mal)?.into_inner())
}

/// Con las marcas de Markdown.
fn marcado(v: &[Trozo]) -> String {
    let marca = |si: bool, m: &str, x: String| if si { format!("{m}{x}{m}") } else { x };
    v.iter().map(|t| marca(t.volada, "^", marca(t.negrita, "**", marca(t.cursiva, "*", t.texto.clone())))).collect()
}

/// Lo que en un Markdown no es texto: cabecera YAML y código.
fn codigo(t: &str) -> Vec<(usize, usize)> {
    let mut v = vec![];
    let (mut i, mut abierto) = (0, None::<(usize, &str)>);
    let yaml = t.starts_with("---\n") || t.starts_with("---\r\n");
    for (n, l) in t.split_inclusive('\n').enumerate() {
        let s = l.trim();
        let cerca = if s.starts_with("```") { "```" } else if s.starts_with("~~~") { "~~~" } else if yaml && (n == 0 || abierto.is_some_and(|a| a.1 == "---")) && (s == "---" || s == "...") { "---" } else { "" };
        match abierto {
            Some((a, c)) if c == cerca => {
                v.push((a, i + l.len()));
                abierto = None;
            }
            None if !cerca.is_empty() => abierto = Some((i, cerca)),
            None => {
                let mut comillas = l.match_indices('`').map(|x| x.0 + i);
                while let (Some(a), Some(z)) = (comillas.next(), comillas.next()) {
                    v.push((a, z));
                }
            }
            _ => {}
        }
        i += l.len();
    }
    v.extend(abierto.map(|(a, _)| (a, t.len())));
    v
}

fn en_texto(t: &str, obras: &Obras, estilo: &Estilo, idioma: &str) -> Result<Citado, String> {
    let mut b = Buscadas::default();
    b.mirar(t, obras, (0, 0), 0, &codigo(t));
    sin_citas(&b)?;
    let h = escribir(&mut b, obras, estilo, idioma);
    let lista = h.lista.iter().map(|x| marcado(&estilos::de_html(&x.1))).collect::<Vec<_>>().join("\n\n");
    let mut cambios: Vec<Cambio> = b.pedidas.iter().zip(&h.citas).map(|(p, c)| Cambio { desde: pegada(t, p.donde.2, c), hasta: p.donde.3, nuevo: marcado(c) }).collect();
    let mut avisos = vec![];
    for (i, l) in b.listas.iter().enumerate() {
        cambios.push(Cambio { desde: l.3, hasta: l.4, nuevo: if i == 0 { lista.clone() } else { String::new() } });
    }
    if b.listas.len() > 1 {
        avisos.push(LISTA_REPETIDA.into());
    }
    let mut s = documento::aplicar(t, cambios);
    if b.listas.is_empty() {
        let ultimo = s.trim_end().lines().last().unwrap_or("").trim_start_matches('#').trim().to_string();
        let titulo = if es_titulo_de_lista(&ultimo) { String::new() } else { format!("# {}\n\n", if idioma == "en" { "References" } else { "Referencias" }) };
        s = format!("{}\n\n{titulo}{lista}\n", s.trim_end());
    }
    Ok(Citado { archivo: s.into_bytes(), informe: informe(&b, &h, obras, estilo, avisos) })
}

#[cfg(test)]
mod pruebas;
