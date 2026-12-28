//! Citas vivas en un Word, como las de Zotero: cada una es un campo que se lee como texto normal y lleva escondido qué obra
//! cita. Aquí se buscan en el .docx, se vuelven a escribir en otro estilo y se rehace la lista. No hace falta Word.
//!
//! El código del campo es el de Zotero (`codigo`), así que un documento pasa de un programa a otro. Lo que Zotero no sabe
//! decir va en marcadores ocultos de Word (`campos::Marcador`): el nombre de «Soto (2020)», que queda fuera del campo; el
//! espacio que se quita delante de un número volado, y qué citas pasaron del texto a una nota al pie. Con eso se vuelve al
//! estilo de partida sin que cambie nada.
use crate::citar::{self, Citado};
use crate::convertir::{abrir_zip_de, de_zip};
use crate::estilos::{self, Estilo, Trozo};
use crate::formatos::{self, Referencia};
use campos::{Campo, Llamada, Marcador, Mirado};
use serde_json::{json, Value};
use std::collections::{HashMap, HashSet};

pub mod campos;
pub mod certificado;
pub mod codigo;
mod escribir;
mod escritas;
mod paquete;
pub mod panel;
mod poner;
pub mod servidor;

pub type Obra = (usize, citar::lector::Una);

const CUERPO: &str = "word/document.xml";
const PIES: &str = "word/footnotes.xml";
const FINALES: &str = "word/endnotes.xml";

#[derive(Debug, Clone, Default)]
pub struct Opciones {
    /// Volver a escribir también las que la persona cambió a mano.
    pub a_mano: bool,
    /// Convertir también las escritas a mano que solo pueden ser una obra de la biblioteca: «(Soto, 2020)».
    pub escritas: bool,
    /// Poner la lista de referencias si no la tiene.
    pub lista: bool,
}

#[derive(Debug, Clone, Copy, PartialEq)]
enum Estado {
    Viva,
    /// La persona cambió lo que se lee.
    AMano,
    /// No se puede tocar, y por qué.
    Quieta(&'static str),
}

struct Cita {
    parte: usize,
    campo: Campo,
    delante: String,
    valor: Value,
    obras: Vec<Obra>,
    estado: Estado,
    /// Sus marcadores, que están delante de ella o, si pasó a una nota, delante de la llamada.
    nombre: Option<Marcador>,
    hueco: Option<Marcador>,
    /// Si está sola en una nota a la que la llevó un estilo de notas: su llamada, y el marcador que lo dice.
    llamada: Option<(Llamada, Option<Marcador>)>,
    /// Es la copia de otra, en un cuadro de texto.
    copia_de: Option<usize>,
    orden: (usize, usize),
}

/// Las obras citadas, cada una una vez. `en`: su sitio en la biblioteca.
#[derive(Default)]
struct Obras {
    refs: Vec<Referencia>,
    en: Vec<Option<usize>>,
    por: HashMap<String, usize>,
}

/// La biblioteca, para reconocer una obra por su DOI, por su otro identificador o por su título y su año.
pub struct Biblioteca<'a> {
    pub refs: &'a [Referencia],
    por: HashMap<String, usize>,
}

impl<'a> Biblioteca<'a> {
    pub fn de(refs: &'a [Referencia]) -> Self {
        let mut por = HashMap::new();
        for (i, r) in refs.iter().enumerate() {
            for k in claves(r) {
                por.entry(k).or_insert(i);
            }
        }
        Biblioteca { refs, por }
    }
    pub fn cual(&self, r: &Referencia) -> Option<usize> {
        claves(r).iter().find_map(|k| self.por.get(k)).copied()
    }
}

fn claves(r: &Referencia) -> Vec<String> {
    let mut v = vec![];
    if !r.doi.is_empty() {
        v.push(formatos::clave("", &r.doi, None));
    }
    if !r.otro_id.is_empty() {
        v.push(r.otro_id.to_lowercase());
    }
    if !r.titulo.trim().is_empty() {
        v.push(formatos::clave(&r.titulo, "", r.anio));
    }
    v
}

struct Documento {
    partes: Vec<(&'static str, String)>,
    mirados: Vec<Mirado>,
    citas: Vec<Cita>,
    obras: Obras,
    actual: paquete::Actual,
    avisos: Vec<String>,
}

const NO_VALE: &str = "El archivo está dañado o no es un documento de Word (.docx).";

fn partes(bytes: &[u8]) -> Result<Vec<(&'static str, String)>, String> {
    let mut z = abrir_zip_de(bytes, NO_VALE)?;
    let v: Vec<_> = [CUERPO, PIES, FINALES].into_iter().filter_map(|r| Some((r, de_zip(&mut z, r)?))).collect();
    if v.first().is_none_or(|p| p.0 != CUERPO) {
        return Err(NO_VALE.into());
    }
    Ok(v)
}

/// Entre los dos sitios no hay texto, ni otra cita, ni acaba un párrafo.
fn juntos(xml: &str, a: usize, z: usize) -> bool {
    a <= z && !["<w:t>", "<w:t ", "</w:p>", "<w:tab", "<w:br", "<w:fldChar", "<w:footnoteReference", "<w:endnoteReference"].iter().any(|x| xml[a..z].contains(x))
}

impl Documento {
    fn leer(partes: Vec<(&'static str, String)>, biblioteca: &Biblioteca, actual: paquete::Actual) -> Self {
        let mirados: Vec<Mirado> = partes.iter().map(|p| campos::mirar(&p.1)).collect();
        let mut d = Documento { partes, mirados: vec![], citas: vec![], obras: Obras::default(), actual, avisos: vec![] };
        // un documento de Zotero en un estilo de notas: las que solo llevan la cita las puso él
        let suyas = d.actual.en_notas && !d.actual.de_ragis;
        let mut vistas = HashSet::new();
        for (parte, m) in mirados.iter().enumerate() {
            let xml = &d.partes[parte].1;
            for c in m.campos.iter().filter(|c| campos::es_cita(&c.codigo)) {
                let Some((delante, mut valor)) = codigo::leer(&c.codigo) else { continue };
                let pegado = |clases: &[char], antes_de: usize, v: &[Marcador], xml: &str| v.iter().rev().find(|k| clases.contains(&k.clase) && k.hasta <= antes_de && juntos(xml, k.hasta, antes_de)).cloned();
                let llamada = c.nota.as_ref().and_then(|n| mirados[0].llamadas.iter().find(|l| l.nota == *n && !l.copia)).cloned();
                let movida = llamada.as_ref().and_then(|l| mirados[0].marcadores.iter().find(|k| k.clase == 'f' && k.desde <= l.desde && k.hasta >= l.hasta)).cloned();
                let en_nota = llamada.clone().filter(|l| l.sola && c.solo_en_la_nota && (movida.is_some() || suyas));
                let delante_de = |clases: &[char]| match &en_nota {
                    Some(l) => pegado(clases, movida.as_ref().map_or(l.desde, |k| k.desde), &mirados[0].marcadores, &d.partes[0].1),
                    None => pegado(clases, c.desde, &m.marcadores, xml),
                };
                let (nombre, hueco) = (delante_de(&['n']), delante_de(&['e', 'd']));
                let items: Vec<Value> = valor["citationItems"].as_array().cloned().unwrap_or_default();
                let en_la_frase = nombre.is_some() && items.len() == 1;
                let obras: Option<Vec<Obra>> = items.iter().map(|x| Some((d.obras.apuntar(x, biblioteca)?, codigo::una(x, en_la_frase)))).collect();
                let copia_de = c.copia.then(|| d.citas.iter().position(|x| x.copia_de.is_none() && x.campo.codigo == c.codigo)).flatten();
                // copiar y pegar una cita repite su identificador
                let id: String = valor["citationID"].as_str().unwrap_or("").chars().filter(char::is_ascii_alphanumeric).take(16).collect();
                if copia_de.is_none() && (id.is_empty() || !vistas.insert(id.clone())) {
                    let nuevo = (1..).map(|n| identificador(&format!("{id}{n}"))).find(|x| !vistas.contains(x)).unwrap_or_default();
                    vistas.insert(nuevo.clone());
                    valor["citationID"] = json!(nuevo);
                }
                let estado = match (c.estorbo, &obras) {
                    (Some(e), _) => Estado::Quieta(e),
                    (_, None) => Estado::Quieta("No lleva dentro los datos de la obra y no está en tu biblioteca."),
                    _ if c.copia && copia_de.is_none() => Estado::Quieta("Está en una copia de un cuadro de texto que no coincide con la buena."),
                    _ if codigo::a_mano(&valor, &c.texto) => Estado::AMano,
                    _ => Estado::Viva,
                };
                let orden = if parte == 0 { (c.desde, 0) } else { (llamada.map_or(usize::MAX, |l| l.desde), c.desde) };
                d.citas.push(Cita { parte, campo: c.clone(), delante, valor, obras: obras.unwrap_or_default(), estado, nombre, hueco, llamada: en_nota.map(|l| (l, movida)), copia_de, orden });
            }
        }
        d.mirados = mirados;
        d
    }

    /// Escribe todas las citas en su orden, y la lista.
    fn componer(&self, estilo: &Estilo, idioma: &str) -> (HashMap<usize, Vec<Trozo>>, citar::Hecho) {
        let mut v: Vec<usize> = (0..self.citas.len()).filter(|i| self.citas[*i].copia_de.is_none() && !self.citas[*i].obras.is_empty()).collect();
        v.sort_by_key(|i| self.citas[*i].orden);
        let pedidas: Vec<(&str, &[Obra])> = v.iter().map(|i| (self.citas[*i].campo.texto.as_str(), self.citas[*i].obras.as_slice())).collect();
        let mut h = citar::componer(&pedidas, &self.obras.refs, estilo, idioma);
        (v.into_iter().zip(std::mem::take(&mut h.citas)).collect(), h)
    }

    fn informe(&self, escritas: Option<&HashMap<usize, Vec<Trozo>>>, biblioteca: &Biblioteca) -> Value {
        let mut v: Vec<usize> = (0..self.citas.len()).filter(|i| self.citas[*i].copia_de.is_none()).collect();
        v.sort_by_key(|i| self.citas[*i].orden);
        let obra = |i: usize| {
            let r = &self.obras.refs[i];
            json!({"titulo": r.titulo, "cita": formatos::cita_corta(r), "clave": self.obras.en[i].map(|b| biblioteca.refs[b].clave.as_str()), "en_biblioteca": self.obras.en[i].is_some()})
        };
        let citas: Vec<Value> = v
            .iter()
            .map(|i| {
                let c = &self.citas[*i];
                let antes = format!("{}{}", c.nombre.as_ref().map_or("", |n| &n.texto), c.campo.texto);
                let despues = escritas.and_then(|e| e.get(i)).filter(|_| c.estado == Estado::Viva).map_or_else(|| antes.clone(), |t| estilos::plano(t));
                let (estado, motivo) = match c.estado {
                    Estado::Viva => ("viva", ""),
                    Estado::AMano => ("a_mano", "La cambiaste a mano."),
                    Estado::Quieta(e) => ("quieta", e),
                };
                json!({"antes": antes, "despues": despues, "estado": estado, "motivo": motivo, "nota": c.campo.nota.is_some(), "obras": c.obras.iter().map(|o| o.0).collect::<Vec<_>>()})
            })
            .collect();
        json!({"citas": citas, "obras": (0..self.obras.refs.len()).map(obra).collect::<Vec<_>>(), "con_lista": self.mirados[0].campos.iter().any(|c| campos::es_lista(&c.codigo)), "avisos": self.avisos})
    }
}

/// Ocho letras y cifras, como los identificadores de Zotero.
fn identificador(de: &str) -> String {
    crate::util::sha256(de.as_bytes())[..10].to_string()
}

impl Obras {
    /// La obra de un elemento del código, sin repetir. `None`: no trae sus datos ni se conoce.
    fn apuntar(&mut self, item: &Value, b: &Biblioteca) -> Option<usize> {
        let suya = formatos::de_csl(&item["itemData"]);
        let en = b.cual(&suya).or_else(|| b.refs.iter().position(|r| item["uris"].as_array().into_iter().flatten().any(|u| u.as_str() == Some(codigo::uri(r).as_str()))));
        // lo que puso RAGIS se pone al día con la biblioteca; lo de Zotero lleva sus propios datos
        let r = match en {
            Some(i) if codigo::es_de_ragis(item) || suya.titulo.is_empty() => b.refs[i].clone(),
            _ if suya.titulo.is_empty() => return None,
            _ => suya,
        };
        let k = en.map_or_else(|| formatos::clave(&r.titulo, &r.doi, r.anio), |i| format!("b{i}"));
        Some(*self.por.entry(k).or_insert_with(|| {
            self.refs.push(r);
            self.en.push(en);
            self.refs.len() - 1
        }))
    }
}

/// Lo que se sabe de otros programas que RAGIS no entiende.
fn ajenas(xml: &str) -> Option<&'static str> {
    if xml.contains("ADDIN EN.CITE") || xml.contains("ADDIN EN.REFLIST") {
        return Some("Hay citas de EndNote: siguen como estaban. Para que RAGIS las lea, conviértelas antes con su propio programa.");
    }
    if xml.contains("ZOTERO_BREF_") {
        return Some("Hay citas de Zotero guardadas como marcadores: siguen como estaban. En Zotero, Preferencias del documento, elige «Campos».");
    }
    (xml.contains("MENDELEY_CITATION") || xml.contains("<w:citation")).then_some("Hay citas de Mendeley Cite o del propio Word: siguen como estaban.")
}

/// Cada parte del documento con texto, y con qué estilo está.
type Abierto = (Vec<(&'static str, String)>, paquete::Actual);

fn abrir(bytes: &[u8]) -> Result<Abierto, String> {
    let mut z = abrir_zip_de(bytes, NO_VALE)?;
    Ok((partes(bytes)?, paquete::actual(de_zip(&mut z, paquete::RUTA).as_deref())))
}

/// Qué citas tiene el documento y cómo están. No cambia nada.
pub fn leer(bytes: &[u8], refs: &[Referencia]) -> Result<Value, String> {
    let (partes, actual) = abrir(bytes)?;
    let biblioteca = Biblioteca::de(refs);
    let (claves, sin_obra) = poner::contar(&partes, refs);
    let mut d = Documento::leer(partes, &biblioteca, actual);
    d.avisos.extend(ajenas(&d.partes[0].1).map(String::from));
    let mut v = d.informe(None, &biblioteca);
    v["estilo"] = json!({"id": d.actual.estilo, "zotero": d.actual.zotero, "idioma": d.actual.idioma});
    v["con_clave"] = json!(claves);
    v["desconocidas"] = sin_obra;
    Ok(v)
}

/// El documento con sus citas en el estilo pedido: las que ya eran campos y las que estaban escritas con clave.
pub fn rehacer(bytes: &[u8], refs: &[Referencia], estilo: &Estilo, idioma: &str, op: &Opciones) -> Result<Citado, String> {
    let (partes, actual) = abrir(bytes)?;
    let biblioteca = Biblioteca::de(refs);
    let puesto = poner::poner(partes, refs, op, idioma);
    let mut d = Documento::leer(puesto.partes, &biblioteca, actual);
    if d.citas.is_empty() {
        return Err(if puesto.ajenas.is_empty() {
            "No encontré ninguna cita en el documento: ni de RAGIS, ni de Zotero, ni con clave. Se escriben así: [@steger2006, p. 5].".into()
        } else {
            format!("Ninguna de las claves del documento está en tu biblioteca: {}.", puesto.ajenas.iter().take(8).map(|k| format!("@{}", k.0)).collect::<Vec<_>>().join(", "))
        });
    }
    d.avisos = puesto.avisos;
    d.avisos.extend(ajenas(&d.partes[0].1).map(String::from));
    if op.a_mano {
        d.citas.iter_mut().filter(|c| c.estado == Estado::AMano).for_each(|c| c.estado = Estado::Viva);
    }
    let (escritas, mut hecho) = d.componer(estilo, idioma);
    d.avisos.append(&mut hecho.avisos);
    let nuevas = escribir::escribir(&mut d, bytes, &escritas, &hecho.lista, estilo, idioma)?;
    let mut informe = d.informe(Some(&escritas), &biblioteca);
    informe["estilo"] = json!(estilo.nombre);
    informe["lista"] = json!(hecho.lista.iter().map(|x| x.1.as_str()).collect::<Vec<_>>());
    informe["desconocidas"] = citar::desconocidas(&puesto.ajenas, &citar::Obras::de(refs));
    let nuevas: HashMap<&str, String> = nuevas.iter().map(|(k, v)| (k.as_str(), v.clone())).collect();
    Ok(Citado { archivo: citar::rehacer(bytes, &nuevas)?, informe })
}

#[cfg(test)]
mod pruebas;
