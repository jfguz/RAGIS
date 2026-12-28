//! Leer y escribir transcripciones con tiempos: .srt, .vtt (también los de Teams, Zoom y YouTube) y .sbv. Un archivo dañado no lo
//! rompe: se lee lo que se puede, y se dice qué venía mal. Ninguna palabra se pierde en silencio.
use crate::convertir::{entidades, DEMASIADO, TOPE_TEXTO};
use crate::texto::codificacion::{de_bytes, es_binario};
use crate::word::{literal, Bloque};
use regex::Regex;
use serde::{Deserialize, Serialize};
use std::collections::HashMap;
use std::sync::LazyLock;

/// Lo que dice una persona entre dos momentos, en milésimas de segundo.
#[derive(Serialize, Deserialize, Debug, Clone, PartialEq, Default)]
pub struct Frase {
    pub inicio: i64,
    pub fin: i64,
    /// Vacío: no se sabe quién.
    #[serde(default)]
    pub quien: String,
    pub texto: String,
}

/// Lo que venía mal en el archivo, contado: la persona decide si le importa.
#[derive(Serialize, Debug, Clone, PartialEq, Default)]
pub struct Leido {
    pub frases: Vec<Frase>,
    /// Tiempos que no se entienden: se pone el de al lado.
    pub sin_tiempo: usize,
    /// Frases que empiezan antes que la anterior: se dejan en el orden del archivo.
    pub hacia_atras: usize,
    /// Dos a la vez. No es un fallo: hay quien habla encima.
    pub solapadas: usize,
    /// Renglones que repetían lo que ya estaba en pantalla (subtítulos automáticos de YouTube).
    pub repetidas: usize,
}

/// Quien habla sin que el archivo diga quién, cuando de los demás sí lo dice: sin esto parecería que sigue el anterior.
pub const NADIE: &str = "?";

pub const EXTENSIONES: [&str; 3] = ["srt", "vtt", "sbv"];

pub fn es_de_tiempos(nombre: &str) -> bool {
    nombre.rsplit_once('.').is_some_and(|(_, e)| EXTENSIONES.contains(&e.to_ascii_lowercase().as_str()))
}

fn patron(r: &str) -> Regex {
    Regex::new(r).expect("expresión fija")
}

/// Un momento: «1:02:03,450», «02:03.450», «00:01:02», «3,5».
static MOMENTO: LazyLock<Regex> = LazyLock::new(|| patron(r"^(?:(?:(\d{1,3})\s*:\s*)?(\d{1,3})\s*:\s*)?(\d{1,2})(?:\s*[.,:;]\s*(\d{1,3})\d*)?$"));
/// La raya entre los dos momentos. Word y otros la cambian por una raya larga o una flecha.
static FLECHA: LazyLock<Regex> = LazyLock::new(|| patron(r"\s*(?:[-‐–—−]{1,3}\s?(?:>|&gt;|›)|→|➔)\s*"));
static DE_SBV: LazyLock<Regex> = LazyLock::new(|| patron(r"^\s*(\d{1,2}:\d{2}:\d{2}\.\d{1,3})\s*,\s*(\d{1,2}:\d{2}:\d{2}\.\d{1,3})\s*$"));
static MARCAS: LazyLock<Regex> = LazyLock::new(|| patron(r"(?i)</?(?:c|i|b|u|s|ruby|rt|lang|font|span)(?:[.\s][^<>]*)?/?>|<\d{1,3}:\d{2}[:.\d]*>|\{\\[^{}]*\}|</v>"));
static VOZ: LazyLock<Regex> = LazyLock::new(|| patron(r"(?i)<v(?:\.[^\s<>]*)?(?:[ \t]+([^<>]*))?>"));
static ENTRE_TIEMPOS: LazyLock<Regex> = LazyLock::new(|| patron(r"<\d{1,3}:\d{2}[:.\d]*>"));
/// «Ana Ruiz: …», «[Persona 1]: …», «SPEAKER_00: …», «(Entrevistadora) …» no: ese paréntesis suele ser una acotación.
static ROTULO: LazyLock<Regex> = LazyLock::new(|| patron(r"^\s*(?:>>+\s*|[-–—]\s*)?(\[[^\[\]\n]{1,40}\]|\?|[\p{L}\d][^:\n.;?¿!¡,«»\x22]{0,39}?(?:\.[^:\n;?¿!¡,«»\x22]{0,20}?)?)\s*:(?:\s+|$)"));

fn momento(t: &str) -> Option<i64> {
    let c = MOMENTO.captures(t.trim())?;
    let n = |i: usize| c.get(i).map_or(Some(0), |m| m.as_str().parse::<i64>().ok());
    // «,5» es medio segundo; «,050», cincuenta milésimas
    let milesimas = c.get(4).map_or(0, |m| format!("{:0<3}", m.as_str()).parse().unwrap_or(0));
    let (h, m, s) = (n(1)?, n(2)?, n(3)?);
    (s < 60 && (m < 60 || c.get(1).is_none())).then_some(((h * 60 + m) * 60 + s) * 1000 + milesimas)
}

/// Si el renglón es el de los tiempos, sus dos momentos; el que no se entiende va vacío.
fn tiempos(l: &str) -> Option<(Option<i64>, Option<i64>)> {
    if let Some(c) = DE_SBV.captures(l) {
        return Some((momento(&c[1]), momento(&c[2])));
    }
    let f = FLECHA.find(l)?;
    let (antes, despues) = (l[..f.start()].trim(), l[f.end()..].trim());
    // detrás pueden venir la colocación («align:start») o las coordenadas («X1:40»)
    let fin = despues.split_whitespace().next().unwrap_or("");
    let (a, b) = (momento(antes), momento(fin).or_else(|| momento(despues)));
    // una flecha dentro de una frase no es un tiempo; un tiempo con una errata, sí
    let parece = |t: &str| t.contains(':') && t.chars().filter(char::is_ascii_digit).count() >= 3 && t.chars().filter(|c| c.is_alphabetic()).count() <= 3 && t.chars().count() < 20;
    (a.is_some() && (b.is_some() || despues.is_empty() || parece(fin)) || b.is_some() && parece(antes) || parece(antes) && parece(fin)).then_some((a, b))
}

/// Lo que hay entre un renglón de tiempos y el siguiente.
struct Cacho {
    de: (Option<i64>, Option<i64>),
    renglones: Vec<String>,
}

/// `Err`: por qué no vale, dicho para la persona.
pub fn leer(bytes: &[u8]) -> Result<Leido, String> {
    if bytes.is_empty() {
        return Err("El archivo está vacío.".into());
    }
    if bytes.len() > TOPE_TEXTO {
        return Err(DEMASIADO.into());
    }
    let t = de_bytes(bytes);
    if es_binario(&t) {
        return Err("El archivo no es de texto, aunque su nombre lo diga.".into());
    }
    de_texto(&t)
}

pub fn de_texto(t: &str) -> Result<Leido, String> {
    let t = t.replace("\r\n", "\n").replace(['\r', '\u{2028}', '\u{85}'], "\n").replace(['\0', '\u{feff}', '\u{200e}', '\u{200f}'], "");
    let vtt = t.trim_start().get(..6).is_some_and(|x| x.eq_ignore_ascii_case("WEBVTT"));
    let (bloques, suelto) = partir(&t, vtt);
    if bloques.is_empty() {
        return Err(if vtt { "Ese archivo no tiene ninguna frase: solo su cabecera.".into() } else { "No encontré ningún tiempo como «00:01:02,000 --> 00:01:05,000». Si es una transcripción sin tiempos, guárdala como .txt o .docx.".into() });
    }
    let mut r = Leido::default();
    let bloques = sin_repetir(bloques, &mut r.repetidas);
    r.frases = con_voces(poner_tiempos(bloques, &mut r));
    // lo escrito antes del primer tiempo también es del archivo
    if !suelto.is_empty() {
        let inicio = r.frases.first().map_or(0, |f| f.inicio);
        r.frases.insert(0, Frase { inicio, fin: inicio, quien: String::new(), texto: limpiar(&suelto.join("\n")) });
        r.sin_tiempo += 1;
    }
    r.frases.retain(|f| f.texto.chars().any(|c| !c.is_whitespace()));
    if r.frases.is_empty() {
        return Err("Ese archivo tiene tiempos, pero ninguna palabra.".into());
    }
    for p in r.frases.windows(2) {
        r.hacia_atras += (p[1].inicio < p[0].inicio) as usize;
        r.solapadas += (p[1].inicio >= p[0].inicio && p[1].inicio < p[0].fin) as usize;
    }
    Ok(r)
}

/// Un bloque por cada renglón de tiempos, y lo que había antes del primero.
fn partir(t: &str, vtt: bool) -> (Vec<Cacho>, Vec<String>) {
    let lineas: Vec<&str> = t.lines().map(str::trim_end).collect();
    let (mut v, mut suelto): (Vec<Cacho>, Vec<String>) = (vec![], vec![]);
    let vacia = |i: usize| lineas.get(i).is_none_or(|l| l.trim().is_empty());
    let mut i = 0;
    // la cabecera de un .vtt llega hasta la primera línea vacía o el primer tiempo
    if vtt {
        while i < lineas.len() && !vacia(i) && tiempos(lineas[i]).is_none() {
            i += 1;
        }
    }
    while i < lineas.len() {
        let l = lineas[i].trim();
        if let Some(de) = tiempos(l) {
            v.push(Cacho { de, renglones: vec![] });
            i += 1;
            continue;
        }
        let detras_de_hueco = i == 0 || vacia(i - 1);
        // notas y estilos: no los dice nadie
        if vtt && detras_de_hueco && ["NOTE", "STYLE", "REGION"].iter().any(|x| l == *x || l.strip_prefix(x).is_some_and(|r| r.starts_with([' ', '\t', ':']))) {
            while i < lineas.len() && !vacia(i) && tiempos(lineas[i]).is_none() {
                i += 1;
            }
            continue;
        }
        // justo encima de un tiempo va el número de la frase; en un .vtt, cualquier nombre suelto
        let encima = lineas.get(i + 1).is_some_and(|s| tiempos(s).is_some());
        let numero = !l.is_empty() && l.chars().all(|c| c.is_ascii_digit());
        // sin hueco delante, solo si es el que toca: «42» puede ser la respuesta a «¿cuántos años tiene?»
        let toca = numero && (detras_de_hueco || l.parse::<usize>().is_ok_and(|n| n.abs_diff(v.len() + 1) <= 1));
        if encima && (toca || (vtt && detras_de_hueco)) {
            i += 1;
            continue;
        }
        if !l.is_empty() {
            match v.last_mut() {
                Some(b) => b.renglones.push(l.into()),
                None => suelto.push(l.into()),
            }
        }
        i += 1;
    }
    // un número solo al principio, sin su tiempo, es de una frase que falta
    suelto.retain(|l| !l.chars().all(|c| c.is_ascii_digit()));
    (v, suelto)
}

/// Los subtítulos automáticos de YouTube suben un renglón cada vez: cada frase trae otra vez la de antes.
fn sin_repetir(v: Vec<Cacho>, quitados: &mut usize) -> Vec<Cacho> {
    let limpios: Vec<Vec<String>> = v.iter().map(|b| b.renglones.iter().map(|l| limpiar(l)).filter(|l| !l.is_empty()).collect()).collect();
    // el siguiente empieza con lo último que ya se veía
    let ruedan = limpios.windows(2).filter(|p| !p[1].is_empty() && p[0].last() == p[1].first()).count();
    let marcados = v.iter().filter(|b| b.renglones.iter().any(|l| ENTRE_TIEMPOS.is_match(l))).count();
    let parejas = limpios.len().saturating_sub(1).max(1);
    if ruedan < 2 || !(ruedan * 10 >= parejas * 6 || (marcados * 3 >= v.len() && ruedan * 10 >= parejas * 3)) {
        return v;
    }
    let mut sale: Vec<Cacho> = vec![];
    let mut antes: Vec<String> = vec![];
    for (mut b, l) in v.into_iter().zip(limpios) {
        // cuántos renglones del principio estaban ya al final de lo que se veía
        let n = (1..=l.len().min(antes.len())).rev().find(|n| antes[antes.len() - n..] == l[..*n]).unwrap_or(0);
        *quitados += n;
        antes.clone_from(&l);
        // los renglones sin letras no están en `l`: se cuentan solo los que las tienen
        let mut faltan = n;
        b.renglones.retain(|x| {
            let quita = faltan > 0 && !limpiar(x).is_empty();
            faltan -= quita as usize;
            !quita
        });
        if b.renglones.iter().all(|x| limpiar(x).is_empty()) {
            // solo sostenía lo anterior en pantalla
            if let (Some(u), Some(fin)) = (sale.last_mut(), b.de.1) {
                u.de.1 = u.de.1.map(|x| x.max(fin));
            }
            continue;
        }
        sale.push(b);
    }
    sale
}

/// El que falta o no se entiende se saca de los de al lado.
fn poner_tiempos(v: Vec<Cacho>, r: &mut Leido) -> Vec<(i64, i64, Vec<String>)> {
    let mut sale: Vec<(i64, i64, Vec<String>)> = vec![];
    for (i, b) in v.iter().enumerate() {
        let anterior = sale.last().map_or(0, |x| x.1);
        let siguiente = v[i + 1..].iter().find_map(|x| x.de.0);
        r.sin_tiempo += (b.de.0.is_none() || b.de.1.is_none()) as usize;
        let inicio = b.de.0.unwrap_or_else(|| b.de.1.map_or(anterior, |f| f.min(anterior)));
        let fin = b.de.1.or(siguiente.filter(|s| *s >= inicio)).unwrap_or(inicio);
        // al revés: el segundo momento está mal
        r.sin_tiempo += (fin < inicio && b.de.0.is_some() && b.de.1.is_some()) as usize;
        sale.push((inicio, fin.max(inicio), b.renglones.clone()));
    }
    sale
}

fn limpiar(t: &str) -> String {
    let t = t.replace("<br>", "\n").replace("<br/>", "\n").replace("<br />", "\n").replace("\\N", "\n");
    let t = entidades(&MARCAS.replace_all(&VOZ.replace_all(&t, ""), ""));
    t.lines().map(|l| l.split_whitespace().collect::<Vec<_>>().join(" ")).filter(|l| !l.is_empty()).collect::<Vec<_>>().join("\n")
}

/// Un renglón detrás de otro es la misma frase, salvo en un diálogo con sus rayas: «- ¿Sola? / - Sí».
fn unir(t: &str) -> String {
    t.lines().fold(String::new(), |mut s, l| {
        if !s.is_empty() {
            s.push(if l.starts_with(['-', '–', '—']) { '\n' } else { ' ' });
        }
        s + l
    })
}

/// Un nombre, tal como se escribe: sin los corchetes, que son de quien transcribió, salvo en «[Persona 1]».
fn nombre(t: &str) -> String {
    let t = entidades(t).split_whitespace().collect::<Vec<_>>().join(" ");
    t.trim_end_matches(':').chars().take(40).collect::<String>().trim().to_string()
}

fn con_voces(v: Vec<(i64, i64, Vec<String>)>) -> Vec<Frase> {
    let mut frases = vec![];
    for (inicio, fin, renglones) in v {
        let t = renglones.join("\n");
        // «<v Ana>Hola</v> <v Beto>Hola»: dos personas en la misma frase
        let voces: Vec<(usize, usize, String)> = VOZ.captures_iter(&t).filter_map(|c| c.get(0).map(|m| (m.start(), m.end(), nombre(c.get(1).map_or("", |x| x.as_str()))))).collect();
        let hasta = voces.first().map_or(t.len(), |x| x.0);
        frases.push(Frase { inicio, fin, quien: String::new(), texto: limpiar(&t[..hasta]) });
        for (i, (_, desde, quien)) in voces.iter().enumerate() {
            let hasta = voces.get(i + 1).map_or(t.len(), |x| x.0);
            frases.push(Frase { inicio, fin, quien: quien.clone(), texto: limpiar(&t[*desde..hasta]) });
        }
    }
    frases.retain(|f| !f.texto.is_empty());
    if frases.iter().all(|f| f.quien.is_empty()) {
        frases = por_rotulos(frases);
    }
    for f in &mut frases {
        f.texto = unir(&f.texto);
    }
    frases
}

/// Zoom y los que exportan a .srt escriben «Ana Ruiz: …». Solo es una persona si el rótulo se repite, o si casi todo lo lleva.
fn por_rotulos(frases: Vec<Frase>) -> Vec<Frase> {
    let de = |l: &str| ROTULO.captures(l).and_then(|c| Some((nombre(&c[1]), c.get(0)?.end()))).filter(|x| !x.0.is_empty() && x.0.split(' ').count() <= 5);
    let mut veces: HashMap<String, usize> = HashMap::new();
    let mut con = 0;
    for f in &frases {
        let suyos: Vec<String> = f.texto.lines().filter_map(|l| de(l).map(|x| x.0)).collect();
        con += !suyos.is_empty() as usize;
        suyos.into_iter().for_each(|n| *veces.entry(n).or_default() += 1);
    }
    let casi_todas = con * 10 >= frases.len() * 6;
    let es = |n: &str| (n == NADIE && veces.len() > 1) || veces.get(n).is_some_and(|k| *k > 1) || (casi_todas && n.starts_with(|c: char| c.is_uppercase() || c == '['));
    let mut sale: Vec<Frase> = vec![];
    let mut habla = String::new();
    for f in frases {
        let mut trozos: Vec<(String, String)> = vec![(habla.clone(), String::new())];
        for l in f.texto.lines() {
            match de(l).filter(|x| es(&x.0)) {
                Some((quien, hasta)) => trozos.push((if quien == NADIE { String::new() } else { quien }, l[hasta..].trim().to_string())),
                None => {
                    // «>>» es otra persona, sin decir quién
                    let otra = l.trim_start().strip_prefix(">>").map(|r| r.trim_start_matches('>').trim_start());
                    if let Some(r) = otra {
                        trozos.push((String::new(), format!("— {r}")));
                    } else if let Some(u) = trozos.last_mut() {
                        u.1 += if u.1.is_empty() { "" } else { "\n" };
                        u.1 += l;
                    }
                }
            }
        }
        for (quien, texto) in trozos.into_iter().filter(|x| !x.1.trim().is_empty() || !x.0.is_empty()) {
            habla.clone_from(&quien);
            if !texto.trim().is_empty() {
                sale.push(Frase { quien, texto, ..f });
            }
        }
    }
    sale
}

// ---------------------------------------------------------------- escribir

/// «01:02:03,450»
pub fn escrito(ms: i64, coma: char) -> String {
    let ms = ms.max(0);
    format!("{:02}:{:02}:{:02}{coma}{:03}", ms / 3_600_000, ms / 60_000 % 60, ms / 1000 % 60, ms % 1000)
}

/// Para leerlo: «12:34», «1:02:03».
pub fn minuto(ms: i64) -> String {
    let s = ms.max(0) / 1000;
    if s >= 3600 { format!("{}:{:02}:{:02}", s / 3600, s / 60 % 60, s % 60) } else { format!("{}:{:02}", s / 60, s % 60) }
}

/// Una frase no puede llevar dentro un renglón vacío ni una flecha: se leería como otra.
fn seguro(t: &str) -> String {
    t.lines().map(str::trim).filter(|l| !l.is_empty()).collect::<Vec<_>>().join("\n").replace("-->", "—>")
}

pub fn a_srt(v: &[Frase]) -> String {
    let mut s = String::new();
    let voces = v.iter().any(|f| !f.quien.is_empty());
    for (i, f) in v.iter().enumerate() {
        let quien = if !voces { String::new() } else { format!("{}: ", if f.quien.is_empty() { NADIE } else { &f.quien }) };
        s += &format!("{}\n{} --> {}\n{quien}{}\n\n", i + 1, escrito(f.inicio, ','), escrito(f.fin, ','), seguro(&f.texto));
    }
    s
}

/// `nota`: lo que hay que saber antes de usarla.
pub fn a_vtt(v: &[Frase], nota: &str) -> String {
    let esc = |t: &str| t.replace('&', "&amp;").replace('<', "&lt;").replace('>', "&gt;");
    let mut s = String::from("WEBVTT\n\n");
    if !nota.is_empty() {
        s += &format!("NOTE {nota}\n\n");
    }
    for f in v {
        // en un .vtt la flecha se escribe con su entidad, y no se cambia
        let texto = esc(&f.texto.lines().map(str::trim).filter(|l| !l.is_empty()).collect::<Vec<_>>().join("\n"));
        let texto = if f.quien.is_empty() { texto } else { format!("<v {}>{texto}</v>", esc(&f.quien).replace("&gt;", "")) };
        s += &format!("{} --> {}\n{texto}\n\n", escrito(f.inicio, '.'), escrito(f.fin, '.'));
    }
    s
}

pub fn a_csv(v: &[Frase], en: bool) -> String {
    let cabeza = if en { ["start", "end", "speaker", "text"] } else { ["empieza", "acaba", "quien", "texto"] };
    let mut s = format!("\u{feff}{}\n", crate::formatos::csv(&cabeza.map(String::from)));
    for f in v {
        s += &(crate::formatos::csv(&[escrito(f.inicio, '.'), escrito(f.fin, '.'), f.quien.clone(), f.texto.clone()]) + "\n");
    }
    s
}

/// Para un anexo: el minuto, quién y qué.
pub fn en_bloques(v: &[Frase], nota: &str, en: bool) -> Vec<Bloque> {
    let voces = v.iter().any(|f| !f.quien.is_empty());
    let fila = |a: String, b: String, c: String| if voces { vec![a, b, c] } else { vec![a, c] };
    let mut t = vec![if en { fila("Time".into(), "Speaker".into(), "Text".into()) } else { fila("Minuto".into(), "Quién".into(), "Texto".into()) }];
    let mut antes: Option<&str> = None;
    for f in v {
        // una fila por intervención, con el minuto en que empieza
        match t.last_mut().filter(|x| voces && antes == Some(f.quien.as_str()) && x.last().is_some_and(|c| c.chars().count() < 700)) {
            Some(x) => x.last_mut().expect("tiene columnas").push_str(&format!(" {}", literal(&f.texto))),
            None => t.push(fila(minuto(f.inicio), literal(&f.quien), literal(&f.texto))),
        }
        antes = Some(&f.quien);
    }
    let mut b = vec![Bloque::Titulo(1, if en { "Interview transcript" } else { "Transcripción de la entrevista" }.into())];
    if !nota.is_empty() {
        b.push(Bloque::Parrafo(literal(nota)));
    }
    b.push(Bloque::Tabla(t));
    b
}

#[cfg(test)]
#[path = "subtitulos_pruebas.rs"]
mod pruebas;
