//! Dónde está cada recorte en el texto de su documento, en caracteres. En una entrevista se guarda al subrayar, porque la misma
//! frase puede estar dicha dos veces; en lo demás (y en lo subrayado antes) se busca.
use crate::util::Res;
use rusqlite::Connection;
use std::collections::HashMap;

pub type Tramo = (usize, usize);

/// Solo letras y cifras: un recorte de un PDF viene con otros espacios y otros guiones de fin de línea.
fn llano(c: char) -> impl Iterator<Item = char> {
    use unicode_normalization::UnicodeNormalization;
    std::iter::once(c).nfkd().filter(|x| x.is_alphanumeric()).flat_map(char::to_lowercase)
}

pub struct Texto {
    pub letras: Vec<char>,
    llano: Vec<char>,
    /// De qué carácter de `letras` sale cada uno de `llano`.
    donde: Vec<usize>,
}

impl Texto {
    pub fn nuevo(t: &str) -> Texto {
        let letras: Vec<char> = t.chars().collect();
        let (llano, donde) = letras.iter().enumerate().flat_map(|(i, c)| llano(*c).map(move |x| (x, i))).unzip();
        Texto { letras, llano, donde }
    }

    /// Los pasajes de un documento, uno tras otro, con una línea en blanco entre cada dos.
    pub fn de(con: &Connection, doc: i64) -> rusqlite::Result<Texto> {
        let v: Vec<String> = con.prepare_cached("SELECT texto FROM pasajes WHERE doc_id=? ORDER BY orden")?.query_map([doc], |r| r.get(0))?.collect::<Result<_, _>>()?;
        Ok(Texto::nuevo(&v.join("\n\n")))
    }

    pub fn trozo(&self, (a, b): Tramo) -> String {
        self.letras[a..b].iter().collect()
    }

    /// La primera vez que sale, con los signos que lo abren y lo cierran.
    pub fn buscar(&self, recorte: &str) -> Option<Tramo> {
        let r: Vec<char> = recorte.chars().flat_map(llano).collect();
        if r.is_empty() {
            // solo signos o emojis: tal cual
            let r: Vec<char> = recorte.trim().chars().collect();
            return (!r.is_empty()).then(|| self.letras.windows(r.len()).position(|w| w == r).map(|i| (i, i + r.len()))).flatten();
        }
        let i = self.llano.windows(r.len()).position(|w| w == r)?;
        Some(self.con_signos(recorte, (self.donde[i], self.donde[i + r.len() - 1] + 1)))
    }

    /// El recorte empieza y acaba donde empieza y acaba, no en su primera y su última letra: «¿Y la plata?», «es todo 😊.».
    fn con_signos(&self, recorte: &str, (mut a, mut b): Tramo) -> Tramo {
        let es = |c: &char| llano(*c).next().is_some();
        let v: Vec<char> = recorte.trim().chars().collect();
        let (antes, despues) = (v.iter().position(es).unwrap_or(0), v.iter().rposition(es).map_or(v.len(), |i| i + 1));
        // los espacios se saltan, haya los que haya
        let sigue = |quedan: Vec<char>, mut en: Box<dyn FnMut(usize) -> Option<char> + '_>| -> usize {
            let (mut k, mut hasta) = (0, 0);
            for c in quedan.into_iter().filter(|c| !c.is_whitespace()) {
                while en(k).is_some_and(char::is_whitespace) {
                    k += 1;
                }
                if en(k) != Some(c) {
                    break;
                }
                k += 1;
                hasta = k;
            }
            hasta
        };
        let atras = sigue(v[..antes].iter().rev().copied().collect(), Box::new(|k| (a > k).then(|| self.letras[a - 1 - k])));
        let delante = sigue(v[despues..].to_vec(), Box::new(|k| self.letras.get(b + k).copied()));
        a -= atras;
        b += delante;
        (a, b)
    }

    /// El sitio guardado, si ahí sigue diciendo lo mismo; si no, donde se encuentre.
    pub fn situar(&self, recorte: &str, guardado: Option<Tramo>) -> Option<Tramo> {
        let igual = |(a, b): Tramo| {
            let trozo: String = self.letras.get(a..b)?.iter().collect();
            let l = |t: &str| t.chars().flat_map(llano).collect::<String>();
            (l(&trozo) == l(recorte) && (!l(recorte).is_empty() || trozo.trim() == recorte.trim())).then_some((a, b))
        };
        guardado.and_then(igual).or_else(|| self.buscar(recorte))
    }

    /// Alguien subrayó aquí con la página abierta desde antes de que se corrigiera el texto: el sitio ya no dice eso, y como la frase está
    /// más de una vez, no se sabe cuál era.
    pub fn se_movio(&self, recorte: &str, dicho: Tramo) -> bool {
        let l = |t: &str| t.chars().flat_map(llano).collect::<String>();
        self.situar(recorte, Some(dicho)) != Some(dicho) && !l(recorte).is_empty() && l(&self.letras.iter().collect::<String>()).matches(&l(recorte)).count() > 1
    }
}

/// Las posiciones de un texto de fuera en el que se guarda aquí, que solo cambia los espacios: se cuentan las letras que no lo son.
pub struct Paso {
    antes: Vec<usize>,
    lugares: Vec<usize>,
}

impl Paso {
    pub fn nuevo(original: &str, guardado: &Texto) -> Paso {
        let mut antes = vec![0];
        antes.extend(original.chars().scan(0, |n, c| {
            *n += !c.is_whitespace() as usize;
            Some(*n)
        }));
        Paso { antes, lugares: guardado.letras.iter().enumerate().filter(|x| !x.1.is_whitespace()).map(|x| x.0).collect() }
    }

    pub fn de(&self, (a, b): Tramo) -> Option<Tramo> {
        let (i, j) = (*self.antes.get(a)?, *self.antes.get(b)?);
        (i < j).then(|| Some((*self.lugares.get(i)?, self.lugares.get(j - 1)? + 1)))?
    }
}

/// El sitio de cada recorte de un documento, en su texto. Los que no se encuentran no están.
pub fn de_documento(con: &Connection, doc: i64, texto: &Texto) -> Res<HashMap<i64, Tramo>> {
    let v: Vec<(i64, String, Option<usize>, Option<usize>)> = con.prepare_cached("SELECT id, texto, desde, hasta FROM recortes WHERE doc_id=?")?.query_map([doc], |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?, r.get(3)?)))?.collect::<Result<_, _>>()?;
    Ok(v.into_iter().filter_map(|(id, t, a, b)| Some((id, texto.situar(&t, a.zip(b))?))).collect())
}

#[cfg(test)]
mod pruebas {
    use super::*;

    #[test]
    fn el_sitio_exacto_con_sus_signos() {
        let t = Texto::nuevo("E: ¿Está sola?\nP: Sí, sola. Mi nieta es todo 😊. Años.\n\nE: ¿Y los domingos?\nP: Sí, sola. «Bravísimos», eh… 🎣🎣");
        let da = |r: &str| t.buscar(r).map(|x| t.trozo(x));
        for r in ["¿Está sola?", "es todo 😊.", "¿Y los domingos?", "«Bravísimos»", "Años.", "eh… 🎣🎣", "sola", "🎣🎣"] {
            assert_eq!(da(r).as_deref(), Some(r));
        }
        // con otros espacios, y sin comerse el signo que el recorte no lleva
        assert_eq!(da("es  todo\n😊."), Some("es todo 😊.".into()));
        assert_eq!(da("Bravísimos"), Some("Bravísimos".into()));
        assert_eq!((da("no está"), da("…!"), da("  ")), (None, None, None));
        // la segunda vez que lo dice, si se sabe; si ahí ya no lo dice, donde esté
        let (uno, dos) = (t.buscar("Sí, sola.").unwrap(), t.letras.len() - 30);
        let dos = (dos..).find(|i| t.letras[*i..].starts_with(&['S', 'í'])).map(|i| (i, i + 9)).unwrap();
        assert!(dos.0 > uno.0 && t.trozo(dos) == "Sí, sola.");
        assert_eq!((t.situar("Sí, sola.", Some(dos)), t.situar("Sí, sola.", Some((3, 12))), t.situar("Sí, sola.", Some((0, 9999)))), (Some(dos), Some(uno), Some(uno)));
    }
}
