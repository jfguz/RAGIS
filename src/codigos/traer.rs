//! Traer un proyecto REFI-QDA (.qdpx) de QualCoder, NVivo, ATLAS.ti o MAXQDA: sus códigos, sus textos con lo codificado y sus memos.
//! Solo añade: el código que ya está con ese nombre y en ese sitio se aprovecha, y al texto que ya está se le suma lo codificado.
use super::destino::{self, Aqui, Fuente, Trozo as Suyo, ARTICULO, ENTREVISTA, NO, UNIR};
use super::refi::{COLORES, NIVELES};
use super::{corregir, historia, propios, sitio, Ficha, Memo};
use crate::biblioteca::{self, Resultado};
use crate::convertir::{abrir_zip_de, atributo, de_zip, entidades, piezas, Pieza};
use crate::extraer::Leido;
use crate::util::{malo, Res};
use rusqlite::{params, Connection, OptionalExtension};
use serde::Serialize;
use std::collections::{BTreeMap, BTreeSet, HashMap};

/// Lo que se añade (o se añadiría) y lo que no.
#[derive(Serialize, Default, Debug, PartialEq)]
pub struct Traido {
    pub entrevistas: usize,
    pub articulos: usize,
    pub codigos: usize,
    pub recortes: usize,
    pub memos: usize,
    /// Textos que ya estaban aquí: no se tocan, y lo codificado en ellos se junta con lo de aquí.
    pub ya_estaban: usize,
    /// Recortes de aquí que ganan un código o una nota.
    pub sumados: usize,
    /// Cada texto con algo escrito, y a dónde va.
    pub textos: Vec<Fuente>,
    /// PDF, imágenes, audios, vídeos y textos vacíos o que faltan en el archivo.
    pub otras: usize,
    /// Trozos codificados que no caen en el texto, o que son un documento entero.
    pub sin_sitio: usize,
    /// Cuántas personas codificaron: lo de todas queda junto, y cada código con el nombre de quien lo puso.
    pub personas: usize,
    /// Códigos que ya estaban aquí con otra definición: se queda la de aquí.
    pub otra_definicion: usize,
    /// Trozos cuyo código no está en el proyecto.
    pub sin_codigo: usize,
}

/// Textos que se abren como mucho, en caracteres, entre todos los del archivo.
const TOPE: usize = 60_000_000;
const CORTADO: &str = "Ese proyecto está cortado: el archivo no llegó entero. Vuelve a exportarlo.";
/// Un libro de códigos no pasa de unos cientos; con decenas de miles, guardarlos tendría parado el proyecto a las demás personas.
const MAX_CODIGOS: usize = 3000;
const NO_VALE: &str = "Ese archivo no es un proyecto REFI-QDA (.qdpx).";
const QDE_GRANDE: &str = "El índice de ese proyecto (su archivo .qde) no se puede leer: ocupa más de 80 MB o está dañado. En el otro programa, haz una copia del proyecto con menos documentos y exporta cada parte.";

/// Qué hacer con lo que llega.
#[derive(Default)]
pub struct Encargo {
    /// Quién lo trae.
    pub quien: String,
    /// Solo dice qué traería, y no guarda nada.
    pub probar: bool,
    /// Lo que la persona cambió de lo propuesto: el número del texto → qué se hace con él.
    pub elige: BTreeMap<usize, String>,
    /// No puede añadir artículos a la biblioteca.
    pub sin_biblioteca: bool,
}

#[derive(Default)]
struct Codigo {
    guid: String,
    ficha: Ficha,
    padre: Option<usize>,
}

#[derive(Default)]
struct TrozoLeido {
    desde: Option<usize>,
    hasta: Option<usize>,
    nota: String,
    /// Cada código y quién lo puso, por su identificador.
    codigos: Vec<(String, String)>,
    notas: Vec<String>,
}

/// Un documento o un memo: en el formato son lo mismo.
#[derive(Default)]
struct Texto {
    guid: String,
    nombre: String,
    ruta: String,
    escrito: String,
    nota: String,
    trozos: Vec<TrozoLeido>,
}

#[derive(Default)]
struct Proyecto {
    codigos: Vec<Codigo>,
    textos: Vec<Texto>,
    memos: Vec<Texto>,
    /// Memo → el código o el documento del que habla.
    del_codigo: HashMap<String, usize>,
    del_texto: HashMap<String, usize>,
    otras: usize,
    enteros: usize,
    personas: BTreeSet<String>,
    nombres: HashMap<String, String>,
    /// Quién puso el código que se está leyendo.
    pone: String,
    /// Lo escribió RAGIS.
    de_aqui: bool,
    /// Quedaron etiquetas sin cerrar.
    cortado: bool,
}

#[derive(Clone, Copy, PartialEq)]
enum En {
    Codigo(usize),
    Texto(usize),
    Trozo(usize),
    Memo(usize),
    /// Lo que no se trae: dentro de un PDF también hay trozos de texto.
    Ajeno,
    Igual,
}

fn leer(xml: &str) -> Result<Proyecto, String> {
    let mut p = Proyecto::default();
    let mut pila: Vec<(String, En)> = vec![];
    for pieza in piezas(xml) {
        let en = pila.iter().rev().map(|x| x.1).find(|e| *e != En::Igual).unwrap_or(En::Igual);
        match pieza {
            Pieza::Abre(nombre, a, sola) => {
                let nombre = nombre.rsplit(':').next().unwrap_or("").to_string();
                let dice = |que: &str| atributo(a, que).unwrap_or_default();
                let guid = |que: &str| dice(que).trim().trim_matches(['{', '}']).to_ascii_lowercase();
                let texto = || Texto { guid: guid("guid"), nombre: dice("name"), ruta: dice("plainTextPath"), ..Default::default() };
                let ahora_en = match (nombre.as_str(), en) {
                    ("project", _) => {
                        p.de_aqui = dice("origin").starts_with("RAGIS");
                        En::Igual
                    }
                    ("code", En::Igual | En::Codigo(_)) => {
                        let padre = if let En::Codigo(i) = en { Some(i) } else { None };
                        if pila.iter().filter(|x| matches!(x.1, En::Codigo(_))).count() >= NIVELES {
                            return Err(format!("Ese proyecto tiene códigos dentro de códigos a más de {NIVELES} niveles, y RAGIS lee hasta {NIVELES}. En el otro programa, sube de nivel los más hondos y vuelve a exportarlo."));
                        }
                        p.codigos.push(Codigo { guid: guid("guid"), padre, ficha: Ficha { nombre: dice("name"), color: color(&dice("color")), ..Default::default() } });
                        En::Codigo(p.codigos.len() - 1)
                    }
                    ("textsource", En::Igual) => {
                        p.textos.push(texto());
                        En::Texto(p.textos.len() - 1)
                    }
                    ("note", En::Igual) => {
                        p.memos.push(texto());
                        En::Memo(p.memos.len() - 1)
                    }
                    ("pdfsource" | "picturesource" | "audiosource" | "videosource", _) => {
                        p.otras += 1;
                        En::Ajeno
                    }
                    ("plaintextselection", En::Texto(i)) => {
                        let n = |que: &str| dice(que).trim().parse().ok();
                        p.textos[i].trozos.push(TrozoLeido { desde: n("startPosition"), hasta: n("endPosition"), ..Default::default() });
                        En::Trozo(i)
                    }
                    ("coding", En::Trozo(_) | En::Texto(_)) => {
                        p.pone = guid("creatingUser");
                        p.personas.extend(Some(p.pone.clone()).filter(|x| !x.is_empty()));
                        p.enteros += matches!(en, En::Texto(_)) as usize;
                        En::Igual
                    }
                    ("user", En::Igual) => {
                        p.nombres.insert(guid("guid"), dice("name").split_whitespace().collect::<Vec<_>>().join(" ").chars().take(80).collect());
                        En::Igual
                    }
                    ("coderef", En::Trozo(i)) => {
                        let quien = p.pone.clone();
                        p.textos[i].trozos.last_mut().expect("está abierto").codigos.push((guid("targetGUID"), quien));
                        En::Igual
                    }
                    ("noteref", _) => {
                        let g = guid("targetGUID");
                        match en {
                            En::Codigo(i) => _ = p.del_codigo.insert(g, i),
                            En::Texto(i) => _ = p.del_texto.insert(g, i),
                            En::Trozo(i) => p.textos[i].trozos.last_mut().expect("está abierto").notas.push(g),
                            _ => {}
                        }
                        En::Igual
                    }
                    ("sets" | "cases" | "graphs" | "links" | "variables", _) => En::Ajeno,
                    _ => En::Igual,
                };
                if !sola {
                    pila.push((nombre, ahora_en));
                    if pila.len() > NIVELES + 100 {
                        return Err(NO_VALE.into());
                    }
                }
            }
            Pieza::Cierra(nombre) => {
                let nombre = nombre.rsplit(':').next().unwrap_or("");
                if let Some(i) = pila.iter().rposition(|x| x.0 == nombre) {
                    pila.truncate(i);
                }
            }
            Pieza::Texto(t) => {
                let donde = match (pila.last().map(|x| x.0.as_str()), en) {
                    (Some("description"), En::Codigo(i)) => &mut p.codigos[i].ficha.descripcion,
                    (Some("description"), En::Trozo(i)) => &mut p.textos[i].trozos.last_mut().expect("está abierto").nota,
                    (Some("description"), En::Texto(i)) => &mut p.textos[i].nota,
                    (Some("plaintextcontent"), En::Texto(i)) => &mut p.textos[i].escrito,
                    (Some("plaintextcontent"), En::Memo(i)) => &mut p.memos[i].escrito,
                    _ => continue,
                };
                donde.push_str(&entidades(t));
            }
        }
    }
    p.cortado = !pila.is_empty();
    Ok(p)
}

/// De los colores de aquí, el que más se parece.
fn color(c: &str) -> String {
    let de = |c: &str| u32::from_str_radix(c.trim().trim_start_matches('#').get(..6)?, 16).ok().map(|n| [n >> 16 & 255, n >> 8 & 255, n & 255]);
    let Some(c) = de(c) else { return String::new() };
    let lejos = |o: &str| de(o).map_or(u32::MAX, |o| o.iter().zip(c).map(|(a, b)| a.abs_diff(b).pow(2)).sum());
    (0..COLORES.len()).min_by_key(|i| lejos(COLORES[*i])).unwrap_or(0).to_string()
}

pub fn traer(con: &mut Connection, bytes: &[u8], e: &Encargo) -> Res<Traido> {
    let quien = e.quien.as_str();
    let mut z = abrir_zip_de(bytes, NO_VALE).map_err(malo)?;
    let nombre = z.file_names().find(|n| n.to_ascii_lowercase().ends_with(".qde")).map(String::from).ok_or_else(|| malo(NO_VALE))?;
    let mut p = leer(&de_zip(&mut z, &nombre).ok_or_else(|| malo(QDE_GRANDE))?).map_err(malo)?;
    if p.cortado {
        return Err(malo(CORTADO));
    }
    let mut vistos: HashMap<&str, &str> = HashMap::new();
    if p.codigos.iter().filter(|c| !c.guid.is_empty()).any(|c| vistos.insert(&c.guid, &c.ficha.nombre).is_some()) {
        return Err(malo("En ese proyecto dos códigos llevan el mismo identificador, y no se sabe cuál es el de cada trozo."));
    }
    if p.codigos.len() > MAX_CODIGOS {
        return Err(malo(format!("Ese proyecto tiene {} códigos, y RAGIS trae como mucho {MAX_CODIGOS}.", p.codigos.len())));
    }
    // solo lo que viene dentro: una dirección de fuera del archivo no se abre
    let mut quedan = TOPE;
    let mut abrir = |t: &mut Texto| -> Res<String> {
        let dentro = t.ruta.strip_prefix("internal://").map(|r| r.trim_start_matches('/'));
        let leido = dentro.and_then(|r| ["Sources", "sources"].iter().find_map(|c| de_zip(&mut z, &format!("{c}/{r}"))));
        let texto = leido.unwrap_or_else(|| std::mem::take(&mut t.escrito));
        quedan = quedan.checked_sub(texto.len()).ok_or_else(|| malo("Los textos de ese proyecto ocupan demasiado: expórtalo por partes."))?;
        Ok(texto.strip_prefix('\u{feff}').map(String::from).unwrap_or(texto))
    };
    let textos = p.textos.iter_mut().map(&mut abrir).collect::<Res<Vec<_>>>()?;
    let memos = p.memos.iter_mut().map(&mut abrir).collect::<Res<Vec<_>>>()?;
    let por_guid: HashMap<&str, usize> = p.memos.iter().enumerate().map(|(i, m)| (m.guid.as_str(), i)).collect();

    let tx = con.transaction()?;
    let mut hecho = Traido { otras: p.otras, sin_sitio: p.enteros, personas: p.personas.len(), ..Default::default() };
    let q = historia::Quien { persona: quien.into(), porque: "REFI-QDA".into() };
    let mut ids: Vec<i64> = vec![];
    for c in &p.codigos {
        let nombre: String = c.ficha.nombre.split_whitespace().collect::<Vec<_>>().join(" ").chars().take(120).collect();
        let mut f = Ficha { nombre: if nombre.is_empty() { "…".into() } else { nombre }, padre_id: c.padre.map(|i| ids[i]), ..c.ficha.clone() };
        let busca = |f: &Ficha| tx.query_row("SELECT id FROM codigos WHERE coalesce(padre_id,0)=? AND nombre=? COLLATE NOCASE", params![f.padre_id.unwrap_or(0), f.nombre.trim()], |r| r.get::<_, i64>(0)).optional();
        let mut ya = busca(&f)?;
        // dos códigos de ese proyecto que aquí se llamarían igual (se corta en 120 letras) siguen siendo dos
        let (corto, mut n) = (f.nombre.chars().take(112).collect::<String>(), 1);
        while ya.is_some_and(|x| ids.contains(&x)) {
            n += 1;
            f.nombre = format!("{} ({n})", corto.trim_end());
            ya = busca(&f)?;
        }
        hecho.codigos += ya.is_none() as usize;
        if let Some(i) = ya.filter(|_| !f.descripcion.trim().is_empty()) {
            hecho.otra_definicion += (tx.query_row("SELECT descripcion FROM codigos WHERE id=?", [i], |r| r.get::<_, String>(0))?.trim() != f.descripcion.trim()) as usize;
        }
        ids.push(ya.map_or_else(|| historia::guardar_en(&tx, None, &f, &q), Ok)?);
    }
    let codigo: HashMap<&str, i64> = p.codigos.iter().zip(&ids).map(|(c, i)| (c.guid.as_str(), *i)).collect();

    let mut aqui = Aqui::leer(&tx)?;
    let mut docs: Vec<Option<i64>> = vec![];
    for (i, (t, texto)) in p.textos.iter().zip(&textos).enumerate() {
        docs.push(None);
        if destino::junto(texto).is_empty() {
            hecho.otras += 1;
            continue;
        }
        let nombre = if t.nombre.trim().is_empty() { format!("REFI-QDA {}", i + 1) } else { t.nombre.clone() };
        let mut f = aqui.propone(&tx, &nombre, &t.nota, texto, p.de_aqui)?;
        if e.sin_biblioteca {
            f.puede.retain(|x| *x != ARTICULO);
            f.como = if f.como == ARTICULO { NO } else { f.como };
        }
        f.trozos = t.trozos.len();
        if let Some(x) = e.elige.get(&hecho.textos.len()) {
            f.como = f.puede.iter().find(|y| *y == x).ok_or_else(|| malo("Los textos de aquí cambiaron mientras elegías. Vuelve a traer el proyecto."))?;
        }
        let (doc, propio) = match f.como {
            UNIR => (f.doc.expect("se junta con uno"), !f.de_articulo),
            ENTREVISTA => (propios::guardar_en(&tx, &nombre, texto, "")?, true),
            ARTICULO => match articulo(&tx, &nombre, &t.nota, texto)? {
                (doc, true) => (doc, false),
                // el mismo artículo con otro nombre
                (doc, false) => {
                    f = Fuente { como: UNIR, doc: Some(doc), de_articulo: true, ..f };
                    (doc, false)
                }
            },
            _ => {
                hecho.textos.push(f);
                continue;
            }
        };
        docs[i] = Some(doc);
        match f.como {
            UNIR => hecho.ya_estaban += 1,
            ENTREVISTA => hecho.entrevistas += 1,
            _ => hecho.articulos += 1,
        }
        if f.como != UNIR {
            aqui.anotar(&tx, doc, nombre, propio)?;
        }
        let guardado = sitio::Texto::de(&tx, doc)?;
        // dónde cae cada trozo aquí: en un artículo se busca, porque el PDF pudo leerse de otra manera
        let paso = sitio::Paso::nuevo(texto, &guardado);
        let suyos: Vec<char> = texto.chars().collect();
        let fuera = |x: &TrozoLeido| x.desde.zip(x.hasta).filter(|(a, b)| a < b && *b <= suyos.len() && suyos[*a..*b].iter().any(|c| !c.is_whitespace()));
        let mudados = if f.porque == "cambiado" && f.como == UNIR { corregir::mudar(texto, &guardado.letras.iter().collect::<String>(), &t.trozos.iter().map(|x| fuera(x).unwrap_or((0, 0))).collect::<Vec<_>>()) } else { None };
        let con_tiempos = propio && f.como == UNIR && !crate::entrevistas::tiempos::de(&tx, doc)?.is_empty();
        // hay programas que ponen un trozo por cada código: los del mismo sitio son un recorte
        let mut recortes: BTreeMap<sitio::Tramo, Suyo> = BTreeMap::new();
        for (n, x) in t.trozos.iter().enumerate() {
            let en = fuera(x).and_then(|s| match (&mudados, propio) {
                (Some(m), _) => m[n].map(|s| (s, true)),
                (None, true) => paso.de(s).map(|s| (s, true)),
                (None, false) => Some((s, false)),
            });
            let Some((s, situado)) = en else {
                hecho.sin_sitio += 1;
                continue;
            };
            hecho.sin_codigo += x.codigos.iter().any(|(g, _)| !codigo.contains_key(g.as_str())) as usize;
            let r = recortes.entry(s).or_insert_with(|| Suyo { sitio: situado.then_some(s), texto: if situado { String::new() } else { suyos[s.0..s.1].iter().collect() }, pagina: None, codigos: BTreeMap::new(), notas: vec![] });
            for (g, u) in &x.codigos {
                if let Some(c) = codigo.get(g.as_str()) {
                    // «RAGIS»: aquí nadie lo firmó
                    let firma = p.nombres.get(u).filter(|n| !n.is_empty() && !(p.de_aqui && *n == "RAGIS"));
                    r.codigos.entry(*c).or_insert_with(|| firma.map_or(quien, String::as_str).to_string());
                }
            }
            let suyas = x.notas.iter().filter_map(|g| por_guid.get(g.as_str())).map(|i| memos[*i].as_str());
            for n in std::iter::once(x.nota.as_str()).chain(suyas) {
                let (pagina, sin) = destino::sin_lugar(n.trim());
                let n = if p.de_aqui && (!propio || con_tiempos) { sin } else { n.trim() };
                r.pagina = r.pagina.or(pagina.filter(|_| p.de_aqui && !propio));
                if !n.is_empty() && !r.notas.iter().any(|x| x == n) {
                    r.notas.push(n.into());
                }
            }
        }
        let (nuevos, sumados) = destino::juntar(&tx, doc, propio, recortes.into_values().collect())?;
        hecho.recortes += nuevos;
        hecho.sumados += sumados;
        hecho.textos.push(f);
    }
    let en_recorte: BTreeSet<&str> = p.textos.iter().flat_map(|t| &t.trozos).flat_map(|t| &t.notas).map(String::as_str).collect();
    for (m, texto) in p.memos.iter().zip(&memos) {
        let texto = texto.trim();
        let de_doc = p.del_texto.get(&m.guid).map(|i| docs[*i]);
        // lo que sale de aquí lleva detrás de qué era: por eso vale con que empiece igual
        // el de un recorte ya va en su nota; el de una entrevista que no se trajo, tampoco se trae
        if texto.is_empty() || en_recorte.contains(m.guid.as_str()) || de_doc == Some(None) {
            continue;
        }
        // y si ya se sabe de qué es, lo de detrás sobra
        let de_algo = p.de_aqui && (de_doc.is_some() || p.del_codigo.contains_key(&m.guid));
        let texto = texto.rsplit_once("\n\n[").filter(|x| de_algo && x.1.ends_with(']') && !x.1.contains('\n')).map_or(texto, |x| x.0.trim_end());
        let titulo = if m.nombre.trim().is_empty() { texto.chars().take(60).collect() } else { m.nombre.trim().to_string() };
        if tx.prepare("SELECT 1 FROM memos WHERE titulo=?1 AND texto<>'' AND substr(?2, 1, length(texto))=texto")?.exists([titulo.as_str(), texto])? {
            continue;
        }
        let memo = Memo { titulo, texto: texto.into(), doc_id: de_doc.flatten(), codigo_id: p.del_codigo.get(&m.guid).map(|i| ids[*i]), ..Default::default() };
        super::guardar_memo(&tx, None, &memo)?;
        hecho.memos += 1;
    }
    if hecho.textos.len() + hecho.codigos + hecho.memos + hecho.otras == 0 {
        return Err(malo("Ese proyecto está vacío, o todo lo que trae ya está aquí."));
    }
    if e.probar {
        tx.rollback()?;
    } else {
        tx.commit()?;
    }
    Ok(hecho)
}

/// Un artículo nuevo, con lo que RAGIS dejó dicho de él al exportarlo; o el que ya había con ese DOI (`false`).
fn articulo(con: &Connection, nombre: &str, nota: &str, texto: &str) -> Res<(i64, bool)> {
    let suyo: Vec<&str> = if nota.starts_with(destino::MARCA) { nota.split(" · ").skip(1).collect() } else { vec![] };
    let titulo = nombre.trim();
    let titulo = titulo.rsplit_once('.').filter(|x| ["pdf", "txt", "docx", "md"].contains(&x.1.to_ascii_lowercase().as_str())).map_or(titulo, |x| x.0);
    let leido = Leido { texto: texto.into(), titulo: titulo.into(), inicio: format!("{}\n{}", suyo.get(2).unwrap_or(&""), texto.chars().take(8000).collect::<String>()), ..Default::default() };
    Ok(match biblioteca::guardar_leido_en(con, "", &leido, "refi-qda")? {
        Resultado::Nuevo { id, .. } => {
            con.execute("UPDATE documentos SET autores=CASE WHEN autores='' THEN ? ELSE autores END, anio=coalesce(anio,?) WHERE id=?", params![suyo.first().unwrap_or(&""), suyo.get(1).and_then(|a| a.parse::<i64>().ok()), id])?;
            (id, true)
        }
        Resultado::Completado { id, .. } | Resultado::Repetido { id, .. } => (id, false),
    })
}

#[cfg(test)]
#[path = "traer_pruebas.rs"]
mod pruebas;
