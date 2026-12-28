//! El minuto de cada frase de una entrevista. Va por su sitio en el texto: si se cambia un nombre o se corrige una errata, se mueve
//! con él. Quién habla no se guarda aparte, para que al cambiar los nombres no quede ninguno por detrás.
use super::subtitulos::{minuto, Frase, NADIE};
use crate::codigos::sitio::{self, Tramo};
use crate::util::Res;
use rusqlite::{params, Connection};
use serde::{Deserialize, Serialize};
use std::collections::HashMap;

#[derive(Serialize, Deserialize, Debug, Clone, Copy, PartialEq)]
pub struct Marca {
    pub desde: usize,
    pub hasta: usize,
    pub inicio: i64,
    pub fin: i64,
    /// Su renglón empieza por quién habla.
    #[serde(default)]
    pub voz: bool,
}

/// Lo que se leyó del archivo, y dónde está cada frase en ese texto.
#[derive(Serialize, Deserialize, Debug, Clone, Default)]
pub struct Tiempos {
    pub texto: String,
    pub marcas: Vec<Marca>,
}

/// Una intervención más larga se parte por el final de una frase, repitiendo quién habla.
const LARGA: usize = 700;

/// Tras un silencio así, la misma persona empieza renglón nuevo: se ve el minuto en que vuelve a hablar.
const CALLADA: i64 = 10_000;

fn acaba(t: &str) -> bool {
    t.trim_end().ends_with(['.', '?', '!', '…', '»', '”', '"'])
}

/// El texto como se lee y se codifica: un renglón por intervención, con quién habla delante.
pub fn componer(frases: &[Frase]) -> Tiempos {
    let voces = frases.iter().any(|f| !f.quien.is_empty());
    let mut t = Tiempos::default();
    let (mut n, mut largo) = (0, 0);
    let mut poner = |t: &mut Tiempos, que: &str| {
        t.texto.push_str(que);
        n += que.chars().count();
        n
    };
    let mut antes: Option<&Frase> = None;
    for f in frases {
        let sigue = antes.is_some_and(|a| {
            let raya = f.texto.starts_with(['-', '–', '—']);
            let pausa = f.inicio - a.fin;
            a.quien == f.quien && !raya && largo < LARGA * 2 && !(largo > LARGA && acaba(&a.texto)) && if voces { pausa < CALLADA } else { !(pausa >= 2000 && acaba(&a.texto)) && pausa < 6000 }
        });
        if sigue {
            poner(&mut t, " ");
        } else {
            largo = 0;
            let salto = if antes.is_some() { "\n" } else { "" };
            let quien = if voces { format!("{}: ", if f.quien.is_empty() { NADIE.into() } else { f.quien.replace(':', " ").trim().to_string() }) } else { String::new() };
            poner(&mut t, &format!("{salto}{quien}"));
        }
        let desde = poner(&mut t, "");
        let hasta = poner(&mut t, &f.texto);
        largo += hasta - desde;
        t.marcas.push(Marca { desde, hasta, inicio: f.inicio, fin: f.fin, voz: voces });
        antes = Some(f);
    }
    t
}

/// Las marcas, después de cambiar los trozos `hechos` (en octetos, en orden) de `texto`.
pub fn tras_cambios(texto: &str, hechos: &[(usize, usize, &str)], marcas: &[Marca]) -> Vec<Marca> {
    // en caracteres: el trozo que había y el que hay
    let (mut v, mut oct, mut car, mut nuevo) = (vec![], 0, 0, 0);
    for (a, b, por) in hechos {
        let hueco = texto[oct..*a].chars().count();
        let (era, es) = (texto[*a..*b].chars().count(), por.chars().count());
        v.push(((car + hueco, car + hueco + era), (nuevo + hueco, nuevo + hueco + es)));
        (oct, car, nuevo) = (*b, car + hueco + era, nuevo + hueco + es);
    }
    let pasa = |x: usize, fin: bool| {
        let i = v.partition_point(|(era, _): &(Tramo, Tramo)| if fin { era.0 < x } else { era.0 <= x });
        match i.checked_sub(1).map(|i| v[i]) {
            None => x,
            Some((era, es)) if x < era.1 => if fin { es.1 } else { es.0 },
            Some((era, es)) => es.1 + x - era.1,
        }
    };
    marcas.iter().map(|m| Marca { desde: pasa(m.desde, false), hasta: pasa(m.hasta, true), ..*m }).filter(|m| m.desde < m.hasta).collect()
}

/// Quien corrige una transcripción automática escribe quién habla delante de cada renglón: «Ana: …». Cuenta como voz si ya lo era o si
/// abre al menos dos renglones; «Y le dije: vete» abre uno solo.
pub fn con_voces(letras: &[char], marcas: &mut [Marca]) {
    let mut renglones: Vec<(Tramo, String)> = vec![];
    let mut a = 0;
    for linea in letras.split(|c| *c == '\n') {
        let rotulo = linea.iter().take(42).position(|c| *c == ':').filter(|p| linea.get(p + 1).is_some_and(|c| c.is_whitespace()));
        if let Some(p) = rotulo.filter(|_| linea[0].is_uppercase() || linea[0] == '[') {
            renglones.push(((a, a + linea.len()), linea[..p].iter().collect()));
        }
        a += linea.len() + 1;
    }
    let en = |m: &Marca| renglones.partition_point(|(r, _)| r.0 <= m.desde).checked_sub(1).filter(|i| m.desde < renglones[*i].0 .1);
    let voces: std::collections::HashSet<String> = marcas.iter().filter(|m| m.voz).filter_map(|m| Some(renglones[en(m)?].1.clone())).collect();
    let veces = |q: &str| renglones.iter().filter(|r| r.1 == q).count();
    let nuevas: Vec<usize> = (0..marcas.len()).filter(|i| en(&marcas[*i]).is_some_and(|r| voces.contains(&renglones[r].1) || veces(&renglones[r].1) > 1)).collect();
    nuevas.into_iter().for_each(|i| marcas[i].voz = true);
}

pub fn poner(con: &Connection, doc: i64, marcas: &[Marca]) -> Res<()> {
    con.execute("DELETE FROM entrevista_tiempos WHERE doc_id=?", [doc])?;
    let mut st = con.prepare_cached("INSERT INTO entrevista_tiempos(doc_id, desde, hasta, inicio, fin, voz) VALUES (?,?,?,?,?,?)")?;
    for m in marcas {
        st.execute(params![doc, m.desde, m.hasta, m.inicio.max(0), m.fin.max(m.inicio), m.voz])?;
    }
    Ok(())
}

pub fn de(con: &Connection, doc: i64) -> rusqlite::Result<Vec<Marca>> {
    con.prepare_cached("SELECT desde, hasta, inicio, fin, voz FROM entrevista_tiempos WHERE doc_id=? ORDER BY desde, rowid")?
        .query_map([doc], |r| Ok(Marca { desde: r.get(0)?, hasta: r.get(1)?, inicio: r.get(2)?, fin: r.get(3)?, voz: r.get(4)? }))?
        .collect()
}

/// Cuándo se dice lo que hay en ese sitio: del principio de la primera frase que toca al final de la última.
pub fn cuando(marcas: &[Marca], (a, b): Tramo) -> Option<(i64, i64)> {
    let v = marcas.iter().filter(|m| m.desde < b && m.hasta > a);
    v.fold(None, |s: Option<(i64, i64)>, m| Some(s.map_or((m.inicio, m.fin), |x| (x.0.min(m.inicio), x.1.max(m.fin)))))
}

/// El minuto de cada recorte de esa entrevista. Vacío si no tiene tiempos.
pub fn de_recortes(con: &Connection, doc: i64) -> Res<HashMap<i64, (i64, i64)>> {
    let marcas = de(con, doc)?;
    if marcas.is_empty() {
        return Ok(HashMap::new());
    }
    let sitios = sitio::de_documento(con, doc, &sitio::Texto::de(con, doc)?)?;
    Ok(sitios.into_iter().filter_map(|(id, s)| Some((id, cuando(&marcas, s)?))).collect())
}

/// Los minutos de los recortes de varias entrevistas, según se van pidiendo.
#[derive(Default)]
pub struct Minutos(HashMap<i64, HashMap<i64, (i64, i64)>>);

impl Minutos {
    pub fn de(&mut self, con: &Connection, doc: i64, recorte: i64) -> Res<Option<(i64, i64)>> {
        if let std::collections::hash_map::Entry::Vacant(v) = self.0.entry(doc) {
            v.insert(de_recortes(con, doc)?);
        }
        Ok(self.0[&doc].get(&recorte).copied())
    }
}

/// «min 12:34», para citar.
pub fn dicho(cuando: Option<(i64, i64)>) -> Option<String> {
    cuando.map(|(a, _)| format!("min {}", minuto(a)))
}

/// La entrevista otra vez en frases con su tiempo, con lo que se haya corregido. Lo que se añadió a mano va con la frase de antes.
pub fn frases(con: &Connection, doc: i64) -> Res<Vec<Frase>> {
    let marcas = de(con, doc)?;
    let letras = sitio::Texto::de(con, doc)?.letras;
    let trozo = |a: usize, b: usize| letras[a.min(letras.len())..b.min(letras.len())].iter().collect::<String>().trim().to_string();
    let mut v: Vec<Frase> = vec![];
    if marcas.is_empty() {
        return Ok(v);
    }
    let mut a = 0;
    for linea in letras.split(|c| *c == '\n') {
        let (desde, fin) = (a, a + linea.len());
        a = fin + 1;
        if linea.iter().all(|c| c.is_whitespace()) {
            continue;
        }
        let i = marcas.partition_point(|m| m.desde < desde);
        let suyas = &marcas[i..i + marcas[i..].partition_point(|m| m.desde < fin)];
        // «Ana: …» solo es quien habla si la entrevista vino con quién habla
        let voz = suyas.first().or(marcas[..i].last()).is_some_and(|m| m.voz);
        let rotulo = linea.iter().take(42).position(|c| *c == ':').filter(|p| voz && *p > 0 && linea.get(p + 1).is_none_or(|c| c.is_whitespace()) && suyas.first().is_none_or(|m| m.desde > desde + p));
        let quien = rotulo.map(|p| trozo(desde, desde + p)).filter(|q| q != NADIE).unwrap_or_default();
        let cuerpo = desde + rotulo.map_or(0, |p| p + 1);
        if suyas.is_empty() {
            match v.last_mut() {
                Some(u) if rotulo.is_none() => u.texto = format!("{}\n{}", u.texto, trozo(cuerpo, fin)),
                u => {
                    let t = u.map_or(marcas[0].inicio, |u| u.fin);
                    v.push(Frase { inicio: t, fin: t, quien, texto: trozo(cuerpo, fin) });
                }
            }
            continue;
        }
        for (k, m) in suyas.iter().enumerate() {
            let de = if k == 0 { cuerpo } else { m.desde };
            let hasta = suyas.get(k + 1).map_or(fin, |s| s.desde);
            v.push(Frase { inicio: m.inicio, fin: m.fin, quien: quien.clone(), texto: trozo(de, hasta) });
        }
    }
    Ok(v)
}

#[cfg(test)]
#[path = "tiempos_pruebas.rs"]
mod pruebas;
