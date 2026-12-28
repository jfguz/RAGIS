//! Los campos de cita de un Word: dónde empieza y acaba cada uno, qué dice su código y qué se lee. Solo se mira: quien
//! escribe es `escribir`. Los códigos son los de Zotero (`ADDIN ZOTERO_ITEM CSL_CITATION {…}`), que es un formato abierto.
use crate::citar::documento::sin;
use crate::convertir::{atributo, entidades, piezas, Pieza};

#[derive(Debug, Clone, Default, PartialEq)]
pub struct Campo {
    /// En bytes, dentro del XML de su parte: desde el tramo que lo abre hasta el que lo cierra.
    pub desde: usize,
    pub hasta: usize,
    /// El tramo que lo abre (o el que lo cierra) lleva además otra cosa: al sustituirlo hay que cerrarlo (o volverlo a abrir).
    pub a_medias: (bool, bool),
    pub codigo: String,
    pub texto: String,
    /// Lo de dentro de `<w:rPr>` del tramo que lo abre, y del que lo cierra.
    pub letra: String,
    pub letra_fin: String,
    /// «f3», «e2»: la nota en la que está.
    pub nota: Option<String>,
    /// En su nota no hay nada más.
    pub solo_en_la_nota: bool,
    /// En un cuadro de texto, donde Word no admite notas al pie.
    pub en_cuadro: bool,
    /// La copia del cuadro de texto que Word guarda para programas antiguos.
    pub copia: bool,
    /// Por qué no se puede tocar.
    pub estorbo: Option<&'static str>,
    /// Marcadores y comentarios que empiezan o acaban dentro: van delante y detrás.
    pub rescate: (String, String),
    /// El texto que va justo delante, si nada se interpone: dónde acaba dentro del XML.
    pub detras_de: Option<usize>,
    /// Lo de dentro de `<w:pPr>` del párrafo donde empieza y de aquel donde acaba, y si cambia de párrafo.
    pub parrafo: String,
    pub parrafo_en: usize,
    pub parrafo_fin: String,
    pub cruza: bool,
}

/// La llamada a una nota: su tramo entero.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Llamada {
    pub nota: String,
    pub desde: usize,
    pub hasta: usize,
    pub letra: String,
    /// En su tramo no hay nada más.
    pub sola: bool,
    pub copia: bool,
    pub detras_de: Option<usize>,
}

/// Un marcador oculto de RAGIS: `_RAGIS_n_…` (el nombre de «Soto (2020)»), `_RAGIS_e_…` (aquí había un espacio),
/// `_RAGIS_f_…` (esta cita estaba en el texto y pasó a una nota).
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Marcador {
    pub clase: char,
    pub de: String,
    /// Con sus dos etiquetas, y lo de dentro.
    pub desde: usize,
    pub hasta: usize,
    pub dentro: (usize, usize),
    pub texto: String,
    pub letra: String,
    /// El identificador que le puso Word.
    pub id: String,
    /// Como `Campo::detras_de`.
    pub detras_de: Option<usize>,
}

#[derive(Debug, Default)]
pub struct Mirado {
    pub campos: Vec<Campo>,
    pub marcadores: Vec<Marcador>,
    pub llamadas: Vec<Llamada>,
    /// Los demás campos (índices, enlaces…) y lo borrado o movido con control de cambios: lo que ocupa cada uno.
    pub ajenos: Vec<(usize, usize)>,
    /// Las notas con su sitio en el XML: («f3», desde, hasta).
    pub notas: Vec<(String, usize, usize)>,
    /// El mayor `w:id` que se usa.
    pub mayor_id: i64,
}

pub const MARCA: &str = "_RAGIS_";

pub fn es_cita(codigo: &str) -> bool {
    codigo.contains("CSL_CITATION") && codigo.contains('{')
}

pub fn es_lista(codigo: &str) -> bool {
    codigo.contains("CSL_BIBLIOGRAPHY") || codigo.contains("ZOTERO_BIBL")
}

#[derive(Default)]
struct Abierto {
    c: Campo,
    /// 0: su código; 1: lo que se lee.
    fase: u8,
    /// La etiqueta dentro de la que está, y la de su párrafo.
    contenedor: usize,
    parrafo: usize,
    casa: usize,
    dentro: Vec<(String, usize, usize)>,
}

/// Lo que, dentro de una cita, no se puede perder ni mover.
fn estorba(n: &str) -> Option<&'static str> {
    Some(match n {
        "w:ins" | "w:del" | "w:movefrom" | "w:moveto" | "w:delinstrtext" => "Tiene cambios sin aceptar.",
        "w:footnotereference" | "w:endnotereference" => "Lleva dentro la llamada a una nota.",
        "w:drawing" | "w:pict" | "w:object" | "w:sdt" | "w:tbl" => "Lleva dentro una imagen o un objeto.",
        _ => return None,
    })
}

/// Etiquetas de un documento que no son ni texto ni sitio: entre una palabra y su cita no cuentan.
fn transparente(n: &str) -> bool {
    matches!(n, "w:r" | "w:rpr" | "w:prooferr" | "w:bookmarkstart" | "w:bookmarkend" | "w:t" | "w:commentrangestart" | "w:commentrangeend" | "w:lastrenderedpagebreak" | "w:footnotereference" | "w:endnotereference")
}

pub fn mirar(xml: &str) -> Mirado {
    let mut m = Mirado::default();
    // (nombre, número) de cada etiqueta abierta
    let mut pila: Vec<(String, usize)> = vec![];
    let mut numero = 0;
    let mut abiertos: Vec<Abierto> = vec![];
    // los que acaban en este tramo, a falta de saber si detrás hay algo más
    let mut por_cerrar: Vec<Abierto> = vec![];
    let mut marcas: Vec<Marcador> = vec![];
    let mut desde_borrado = 0;
    let (mut borrado, mut copia, mut cuadro) = (0usize, 0usize, 0usize);
    let (mut tramo, mut cosas, mut en_tramo) = (0usize, 0usize, false);
    let (mut letra, mut abre_letra, mut abre_parrafo) = (String::new(), None::<usize>, None::<usize>);
    // (número, dentro de qué, dónde empieza su formato, formato)
    let mut parrafos: Vec<(usize, usize, usize, String)> = vec![(0, 0, 0, String::new())];
    let mut llamada: Option<Llamada> = None;
    let mut nota: Option<(String, usize)> = None;
    let mut ultimo: Option<usize> = None;
    let mut en_texto = false;
    let mut en_codigo = false;
    let mut it = piezas(xml);
    loop {
        let antes = xml.len() - it.faltan();
        let Some(p) = it.next() else { break };
        let ahora = xml.len() - it.faltan();
        match p {
            Pieza::Abre(n, a, sola) => {
                let v = |k: &str| atributo(a, k);
                if let Some(i) = v("w:id").and_then(|x| x.parse::<i64>().ok()) {
                    m.mayor_id = m.mayor_id.max(i);
                }
                if n == "w:r" && !sola {
                    (tramo, cosas, en_tramo) = (antes, 0, true);
                    letra.clear();
                } else if en_tramo && pila.last().is_some_and(|x| x.0 == "w:r") && n != "w:rpr" {
                    // detrás del final de un campo hay algo más en el mismo tramo
                    for mut x in por_cerrar.drain(..) {
                        x.c.a_medias.1 = true;
                        x.c.letra_fin = letra.clone();
                        cerrar(x, &mut m, copia, cuadro, borrado);
                    }
                    cosas += 1;
                    if let Some(l) = llamada.as_mut() {
                        l.sola = false;
                    }
                }
                if abre_letra.is_none() && !transparente(&n) && !(n == "w:fldchar" || n == "w:instrtext") {
                    ultimo = None;
                }
                for x in abiertos.iter_mut() {
                    if x.fase == 1 {
                        x.dentro.push((n.clone(), antes, if sola { ahora } else { 0 }));
                    }
                    x.c.estorbo = x.c.estorbo.or(estorba(&n));
                }
                match n.as_str() {
                    "w:p" => {
                        ultimo = None;
                        if !sola {
                            parrafos.push((numero + 1, pila.last().map_or(0, |x| x.1), 0, String::new()));
                        }
                    }
                    // el formato de antes de un cambio va dentro del de ahora: ese no cuenta
                    "w:ppr" if !sola && abre_parrafo.is_none() => abre_parrafo = Some(ahora),
                    "w:rpr" if !sola && abre_parrafo.is_none() && abre_letra.is_none() => abre_letra = Some(ahora),
                    "w:del" | "w:movefrom" if !sola => {
                        if borrado == 0 {
                            desde_borrado = antes;
                        }
                        borrado += 1;
                    }
                    "mc:fallback" if !sola => copia += 1,
                    "w:txbxcontent" if !sola => cuadro += 1,
                    "w:footnote" | "w:endnote" if !sola => nota = Some((format!("{}{}", &n[2..3], v("w:id").unwrap_or_default()), antes)),
                    "w:footnotereference" | "w:endnotereference" => {
                        if borrado == 0 {
                            let nota = format!("{}{}", &n[2..3], v("w:id").unwrap_or_default());
                            llamada = Some(Llamada { nota, desde: tramo, letra: letra.clone(), sola: cosas == 1, copia: copia > 0, detras_de: ultimo, ..Default::default() });
                        }
                    }
                    "w:t" => en_texto = !sola,
                    "w:instrtext" => en_codigo = !sola,
                    "w:bookmarkstart" => {
                        let nombre = v("w:name").unwrap_or_default();
                        if let Some((clase, de)) = nombre.strip_prefix(MARCA).and_then(|x| Some((x.chars().next()?, x.get(2..)?.to_string()))) {
                            marcas.push(Marcador { clase, de, desde: antes, dentro: (ahora, ahora), id: v("w:id").unwrap_or_default(), detras_de: ultimo, ..Default::default() });
                        }
                    }
                    "w:bookmarkend" => {
                        let id = v("w:id").unwrap_or_default();
                        if let Some(i) = marcas.iter().position(|x| x.id == id) {
                            let mut x = marcas.remove(i);
                            (x.dentro.1, x.hasta) = (antes, ahora);
                            if borrado == 0 {
                                m.marcadores.push(x);
                            }
                        }
                    }
                    "w:fldsimple" if !sola => {
                        let c = Campo { desde: antes, codigo: v("w:instr").unwrap_or_default(), detras_de: ultimo, nota: nota.as_ref().map(|x| x.0.clone()), ..Default::default() };
                        // se cierra con su etiqueta, no con un `fldChar`
                        abiertos.push(Abierto { c, fase: 1, contenedor: usize::MAX, ..Default::default() });
                    }
                    "w:fldchar" => match v("w:fldCharType").as_deref() {
                        Some("begin") => {
                            let limpio = cosas == 1;
                            let este = parrafos.last().cloned().unwrap_or_default();
                            let c = Campo {
                                desde: if limpio { tramo } else { antes },
                                a_medias: (!limpio, false),
                                letra: letra.clone(),
                                nota: nota.as_ref().map(|x| x.0.clone()),
                                detras_de: ultimo,
                                parrafo: este.3.clone(),
                                parrafo_en: este.2,
                                ..Default::default()
                            };
                            // el sitio del tramo, no el de esta etiqueta, que va dentro
                            let sitio = pila.len().checked_sub(2).map_or(0, |i| pila[i].1);
                            abiertos.push(Abierto { c, contenedor: sitio, parrafo: este.0, casa: este.1, ..Default::default() });
                        }
                        Some("separate") => {
                            if let Some(x) = abiertos.last_mut() {
                                x.fase = 1;
                                x.dentro.clear();
                            }
                        }
                        Some("end") if abiertos.last().is_some_and(|x| x.contenedor != usize::MAX) => {
                            let mut x = abiertos.pop().unwrap_or_default();
                            let sitio = pila.len().checked_sub(2).map_or(0, |i| pila[i].1);
                            let este = parrafos.last().cloned().unwrap_or_default();
                            x.c.hasta = ahora;
                            x.c.cruza = este.0 != x.parrafo;
                            x.c.parrafo_fin = este.3;
                            // el final puede estar en un párrafo de otra celda
                            if if x.c.cruza { este.1 != x.casa } else { sitio != x.contenedor } {
                                x.c.estorbo = x.c.estorbo.or(Some("Tiene cambios sin aceptar."));
                            }
                            rescatar(&mut x, xml);
                            ultimo = None;
                            por_cerrar.push(x);
                        }
                        _ => {}
                    },
                    _ => {}
                }
                if !sola {
                    numero += 1;
                    pila.push((n, numero));
                }
            }
            Pieza::Cierra(n) => {
                if let Some(i) = pila.iter().rposition(|x| x.0 == n) {
                    pila.truncate(i);
                }
                for x in abiertos.iter_mut().filter(|x| x.fase == 1) {
                    if let Some(d) = x.dentro.iter_mut().rev().find(|d| d.0 == n && d.2 == 0) {
                        d.2 = ahora;
                    }
                }
                match n.as_str() {
                    "w:r" => {
                        en_tramo = false;
                        // un nombre todavía vacío también tiene su letra
                        marcas.iter_mut().filter(|x| x.texto.is_empty()).for_each(|x| x.letra = letra.clone());
                        if let Some(l) = llamada.take() {
                            m.llamadas.push(Llamada { hasta: ahora, ..l });
                            ultimo = None;
                        }
                        for mut x in por_cerrar.drain(..) {
                            x.c.hasta = ahora;
                            cerrar(x, &mut m, copia, cuadro, borrado);
                        }
                    }
                    "w:rpr" if pila.last().is_none_or(|x| x.0 != "w:rprchange") => {
                        if let Some(d) = abre_letra.take() {
                            letra = sin(&xml[d..antes], "w:rPrChange").0;
                        }
                    }
                    "w:ppr" if pila.last().is_none_or(|x| x.0 != "w:pprchange") => {
                        if let (Some(d), Some(p)) = (abre_parrafo.take(), parrafos.last_mut()) {
                            (p.2, p.3) = (d, xml[d..antes].to_string());
                        }
                    }
                    "w:p" => {
                        ultimo = None;
                        if parrafos.len() > 1 {
                            parrafos.pop();
                        }
                    }
                    "w:t" => {
                        en_texto = false;
                        if borrado == 0 {
                            ultimo = Some(antes);
                        }
                    }
                    "w:instrtext" => en_codigo = false,
                    "w:del" | "w:movefrom" => {
                        borrado = borrado.saturating_sub(1);
                        if borrado == 0 {
                            m.ajenos.push((desde_borrado, ahora));
                        }
                    }
                    "mc:fallback" => copia = copia.saturating_sub(1),
                    "w:txbxcontent" => cuadro = cuadro.saturating_sub(1),
                    "w:footnote" | "w:endnote" => {
                        if let Some((id, d)) = nota.take() {
                            solo_en_su_nota(&mut m, &id, xml, d, ahora);
                            m.notas.push((id, d, ahora));
                        }
                    }
                    "w:fldsimple" => {
                        if let Some(i) = abiertos.iter().rposition(|x| x.contenedor == usize::MAX) {
                            let mut x = abiertos.remove(i);
                            x.c.hasta = ahora;
                            ultimo = None;
                            rescatar(&mut x, xml);
                            cerrar(x, &mut m, copia, cuadro, borrado);
                        }
                    }
                    _ => {}
                }
            }
            Pieza::Texto(t) => {
                if en_codigo {
                    if let Some(x) = abiertos.iter_mut().rev().find(|x| x.fase == 0) {
                        x.c.codigo.push_str(&entidades_del_codigo(t));
                    }
                } else if en_texto && borrado == 0 {
                    let t = entidades(t);
                    // el código de un campo de dentro no es texto de los de fuera
                    if abiertos.last().is_none_or(|x| x.fase == 1) {
                        abiertos.iter_mut().filter(|x| x.fase == 1).for_each(|x| x.c.texto.push_str(&t));
                    }
                    for x in marcas.iter_mut() {
                        if x.texto.is_empty() {
                            x.letra = letra.clone();
                        }
                        x.texto.push_str(&t);
                    }
                }
            }
        }
    }
    m.campos.sort_by_key(|c| c.desde);
    m.marcadores.sort_by_key(|c| c.desde);
    m
}

/// Con el espacio duro tal cual: `entidades` lo vuelve normal, y aquí cambiaría el JSON.
pub(super) fn entidades_del_codigo(t: &str) -> String {
    t.replace("&#160;", "\u{a0}").replace("&#xA0;", "\u{a0}").split('\u{a0}').map(entidades).collect::<Vec<_>>().join("\u{a0}")
}

fn cerrar(x: Abierto, m: &mut Mirado, copia: usize, cuadro: usize, borrado: usize) {
    let mut c = x.c;
    if borrado > 0 {
        return;
    }
    if !(es_cita(&c.codigo) || es_lista(&c.codigo)) {
        return m.ajenos.push((c.desde, c.hasta));
    }
    (c.copia, c.en_cuadro) = (copia > 0, cuadro > 0);
    if es_cita(&c.codigo) && c.cruza {
        c.estorbo = Some("Empieza en un párrafo y acaba en otro.");
    }
    if es_lista(&c.codigo) {
        // una lista con enlaces o con cambios se rehace entera
        c.estorbo = c.estorbo.filter(|e| e.contains("cambios"));
    }
    m.campos.push(c);
}

/// Un comentario o un marcador que empieza o acaba dentro de la cita no se pierde.
fn rescatar(x: &mut Abierto, xml: &str) {
    for (n, a, z) in &x.dentro {
        let t = if *z > *a { &xml[*a..*z] } else { continue };
        match n.as_str() {
            "w:bookmarkstart" | "w:commentrangestart" | "w:permstart" => x.c.rescate.0.push_str(t),
            "w:bookmarkend" | "w:commentrangeend" | "w:permend" => x.c.rescate.1.push_str(t),
            "w:commentreference" => x.c.rescate.1.push_str(&format!("<w:r>{t}</w:r>")),
            _ => {}
        }
    }
}

/// En la nota no hay más texto que el de la cita.
fn solo_en_su_nota(m: &mut Mirado, id: &str, xml: &str, desde: usize, hasta: usize) {
    let suyos: Vec<usize> = m.campos.iter().enumerate().filter(|(_, c)| c.nota.as_deref() == Some(id)).map(|x| x.0).collect();
    let [i] = suyos.as_slice() else { return };
    let c = &m.campos[*i];
    let resto = format!("{}{}", &xml[desde..c.desde], &xml[c.hasta..hasta]);
    let texto: String = piezas(&resto).filter_map(|p| if let Pieza::Texto(t) = p { Some(entidades(t)) } else { None }).collect();
    let cosas = ["<w:drawing", "<w:pict", "<w:fldChar", "<w:object", "<w:tbl"].iter().any(|x| resto.contains(x));
    m.campos[*i].solo_en_la_nota = texto.trim().is_empty() && !cosas && resto.matches("<w:p>").count() + resto.matches("<w:p ").count() == 1;
}
