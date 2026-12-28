//! Las citas que aún son texto, `[@soto2020, p. 5]`, pasan a ser campos. Aquí solo se les hace sitio, con sus obras dentro
//! y lo que la persona escribió como texto; el estilo las escribe después con las demás.
use super::campos::{self, Mirado};
use super::{codigo, escribir, escritas, identificador, Opciones};
use crate::citar::documento::{self, aplicar, Cambio, Clase, Parrafo};
use crate::citar::{es_titulo_de_lista, Buscadas, Obras, Pedida, LISTA_REPETIDA, YA_HABIA};
use crate::formatos::Referencia;
use crate::word::xml as escapar;
use serde_json::{json, Value};
use std::collections::BTreeMap;

type Partes = Vec<(&'static str, String)>;

pub struct Puesto {
    pub partes: Partes,
    pub ajenas: BTreeMap<String, usize>,
    pub avisos: Vec<String>,
}

/// Lo que en el texto de un párrafo ya es de un campo: no se mira.
fn ocupado(p: &Parrafo, m: &Mirado) -> Vec<(usize, usize)> {
    let campos = m.campos.iter().map(|c| (c.desde, c.hasta)).chain(m.ajenos.iter().copied()).collect::<Vec<_>>();
    let mut i = 0;
    p.nodos
        .iter()
        .filter_map(|n| {
            let suyo = (i, i + n.texto.len());
            i = suyo.1;
            campos.iter().any(|(a, z)| n.desde >= *a && n.hasta <= *z).then_some(suyo)
        })
        .collect()
}

fn buscar(partes: &Partes, parrafos: &[Vec<Parrafo>], mirados: &[Mirado], refs: &[Referencia], a_mano: bool, avisos: &mut Vec<String>) -> Buscadas {
    let obras = Obras::de(refs);
    let firmas = a_mano.then(|| escritas::Firmas::de(refs));
    let mut b = Buscadas::default();
    for (a, v) in parrafos.iter().enumerate().take(partes.len()) {
        for (i, p) in v.iter().enumerate() {
            let t = p.texto();
            let ocupado = ocupado(p, &mirados[a]);
            b.mirar(&t, &obras, (a, i), p.desde, &ocupado);
            if let Some(f) = &firmas {
                for (desde, hasta, obras) in f.buscar(&t, avisos) {
                    if !ocupado.iter().any(|(x, z)| desde < *z && hasta > *x) && !b.pedidas.iter().any(|p| (p.donde.0, p.donde.1) == (a, i) && p.donde.2 < hasta && p.donde.3 > desde) {
                        b.pedidas.push(Pedida { donde: (a, i, desde, hasta), orden: (p.desde, desde), original: t[desde..hasta].to_string(), obras });
                    }
                }
            }
        }
    }
    b
}

fn parrafos(partes: &Partes) -> (Vec<Vec<Parrafo>>, Vec<Mirado>) {
    (partes.iter().map(|p| documento::parrafos(&p.1, Clase::Word)).collect(), partes.iter().map(|p| campos::mirar(&p.1)).collect())
}

/// Cuántas citas hay escritas con clave, y las claves que no se conocen.
pub fn contar(partes: &Partes, refs: &[Referencia]) -> (usize, Value) {
    let (p, m) = parrafos(partes);
    let b = buscar(partes, &p, &m, refs, false, &mut vec![]);
    (b.pedidas.len(), crate::citar::desconocidas(&b.ajenas, &Obras::de(refs)))
}

/// Parte un trozo de texto de Word y mete algo en medio. `puestos`: de dónde a dónde del texto del párrafo, y el XML nuevo.
fn en_parrafo(p: &Parrafo, puestos: &[(usize, usize, String)]) -> Vec<Cambio> {
    const ABRE: &str = "<w:t xml:space=\"preserve\">";
    let mut v = vec![];
    let mut base = 0;
    for n in &p.nodos {
        let (d, h) = (base, base + n.texto.len());
        base = h;
        let suyos: Vec<_> = puestos.iter().filter(|(a, z, _)| *a < h && *z > d).collect();
        if suyos.is_empty() {
            continue;
        }
        let letra = if n.letra.is_empty() { String::new() } else { format!("<w:rPr>{}</w:rPr>", n.letra) };
        let (mut s, mut i) = (ABRE.to_string(), 0);
        for (a, z, nuevo) in suyos {
            let (la, lz) = (a.saturating_sub(d), (*z).min(h) - d);
            s.push_str(&escapar(&n.texto[i..la]));
            // se pone donde empieza; en los demás trozos solo se borra
            if *a >= d && !nuevo.is_empty() {
                // sin dejar delante un texto vacío: el espacio de antes, si lo hay, está en el tramo anterior
                let entre = format!("<w:r>{letra}{ABRE}");
                s = match (s.strip_suffix(&entre), s.strip_suffix(ABRE)) {
                    (Some(x), _) => x.to_string(),
                    (_, Some(x)) => format!("{x}</w:r>"),
                    _ => s + "</w:t></w:r>",
                };
                s.push_str(&format!("{nuevo}{entre}"));
            }
            i = lz;
        }
        s.push_str(&escapar(&n.texto[i..]));
        v.push(Cambio { desde: n.etiqueta, hasta: n.hasta, nuevo: s });
    }
    v
}

pub fn poner(partes: Partes, refs: &[Referencia], op: &Opciones, idioma: &str) -> Puesto {
    let mut avisos = vec![];
    let (parrafos, mirados) = parrafos(&partes);
    let b = buscar(&partes, &parrafos, &mirados, refs, op.escritas, &mut avisos);
    let mut cambios: Vec<Vec<Cambio>> = partes.iter().map(|_| vec![]).collect();
    let mut marca = mirados.iter().map(|m| m.mayor_id).max().unwrap_or(0);
    type Trozos = Vec<(usize, usize, String)>;
    let mut por_parrafo: BTreeMap<(usize, usize), Trozos> = BTreeMap::new();
    // un cuadro de texto va dos veces en el archivo: sus citas llevan el mismo identificador en las dos copias
    let mut de_cuadros: Vec<(String, String)> = vec![];
    let semilla = partes[0].1.len();
    for (k, p) in b.pedidas.iter().enumerate() {
        let (a, i, desde, hasta) = p.donde;
        let parrafo = &parrafos[a][i];
        let antes = &partes[a].1[..parrafo.desde];
        let dentro_de = |e: &str| antes.rfind(&format!("<{e}>")).max(antes.rfind(&format!("<{e} "))) > antes.rfind(&format!("</{e}>"));
        let copia = dentro_de("mc:Fallback");
        let mut id = identificador(&format!("{semilla}/{k}/{}", p.original));
        if copia {
            if let Some(x) = de_cuadros.iter().position(|x| x.0 == p.original) {
                id = de_cuadros.remove(x).1;
            }
        } else if dentro_de("w:txbxContent") {
            de_cuadros.push((p.original.clone(), id.clone()));
        }
        let obras: Vec<_> = p.obras.iter().map(|(o, u)| (&refs[*o], u)).collect();
        let mut valor = codigo::nueva(&id, &obras);
        valor["properties"]["plainCitation"] = json!(p.original);
        let mut base = 0;
        let letra = parrafo.nodos.iter().find(|n| {
            base += n.texto.len();
            base > desde
        });
        let letra = letra.map_or("", |n| n.letra.as_str());
        let texto = [crate::estilos::Trozo { texto: p.original.clone(), ..Default::default() }];
        let mut nuevo = escribir::campo(&codigo::escribir(codigo::DELANTE, &valor), &documento::tramos(&texto, letra, false), letra);
        if let [(_, u)] = p.obras.as_slice() {
            if u.en_la_frase {
                marca += 1;
                // vacío: el nombre lo pone el estilo
                let l = if letra.is_empty() { String::new() } else { format!("<w:rPr>{letra}</w:rPr>") };
                nuevo = escribir::marcador('n', &format!("{id}_{}", escribir::huella("")), &marca.to_string(), &format!("<w:r>{l}<w:t></w:t></w:r>")) + &nuevo;
            }
        }
        por_parrafo.entry((a, i)).or_default().push((desde, hasta, nuevo));
    }
    let ya = mirados[0].campos.iter().any(|c| campos::es_lista(&c.codigo));
    let marca_de_lista = b.listas.iter().find(|l| l.0 == 0 && l.2 && !ya);
    let hay = !b.pedidas.is_empty() || mirados.iter().any(|m| m.campos.iter().any(|c| campos::es_cita(&c.codigo)));
    if let Some(m) = marca_de_lista {
        let p = &parrafos[0][m.1];
        cambios[0].push(Cambio { desde: p.desde, hasta: p.hasta, nuevo: escribir::hueco_de_lista(&p.formato, p.letra()) });
    } else if op.lista && !ya && hay {
        cambios[0].extend(sitio_de_lista(&partes[0].1, &parrafos[0], b.pedidas.iter().rev().find(|p| p.donde.0 == 0).map(|p| p.donde.1), if idioma == "en" { "References" } else { "Referencias" }, &mut avisos));
    }
    if b.listas.len() > usize::from(marca_de_lista.is_some()) {
        avisos.push(if marca_de_lista.is_some() || ya { LISTA_REPETIDA } else { "La marca [@bibliografia] tiene que ir sola en su párrafo: se quitó y la lista va al final." }.into());
    }
    for l in b.listas.iter().filter(|l| marca_de_lista.is_none_or(|m| *l != m)) {
        por_parrafo.entry((l.0, l.1)).or_default().push((l.3, l.4, String::new()));
    }
    for ((a, i), mut v) in por_parrafo {
        v.sort_by_key(|x| x.0);
        cambios[a].extend(en_parrafo(&parrafos[a][i], &v));
    }
    let partes = partes.into_iter().zip(cambios).map(|((ruta, xml), c)| (ruta, if c.is_empty() { xml } else { aplicar(&xml, c) })).collect();
    Puesto { partes, ajenas: b.ajenas, avisos }
}

/// Detrás de su título, o al final con título nuevo.
fn sitio_de_lista(xml: &str, v: &[Parrafo], modelo: Option<usize>, titulo: &str, avisos: &mut Vec<String>) -> Option<Cambio> {
    let modelo = modelo.map(|i| &v[i]).or_else(|| v.iter().rev().find(|p| p.texto().chars().count() > 80)).or(v.first())?;
    let formato = documento::sin(&documento::sin(&modelo.formato, "w:sectPr").0, "w:ind").0;
    let hueco = escribir::hueco_de_lista(&formato, modelo.letra());
    if let Some(i) = v.iter().rposition(|p| es_titulo_de_lista(&p.texto())) {
        if v[i + 1..].iter().any(|p| p.desde > v[i].hasta && !p.texto().trim().is_empty()) {
            avisos.push(YA_HABIA.into());
        }
        return Some(Cambio { desde: v[i].hasta, hasta: v[i].hasta, nuevo: hueco });
    }
    let fin = documento::final_del_texto(xml, Clase::Word);
    Some(Cambio { desde: fin, hasta: fin, nuevo: documento::lista(&[], modelo, Some(titulo), Clase::Word) + &hueco })
}
