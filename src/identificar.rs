//! Con qué se reconoce una obra que no tiene DOI: ISBN, PMID, PMCID, número de arXiv o una dirección fija.
//! Se guarda en una línea: «isbn:9788425432033», «pmid:16313163», «url:https://hdl.handle.net/…».
use crate::literatura::consulta::{reconocer, Entrada, Identificador};
use crate::literatura::{ficha::Ficha, Ids};
use crate::texto;
use regex::Regex;
use rusqlite::{params, Connection};
use std::sync::LazyLock;

fn re(s: &str) -> Regex {
    Regex::new(s).expect("expresión regular")
}

/// Un ISBN con su cifra de control bien puesta, en 13 cifras (el de 10 se pasa a 13).
pub fn isbn(t: &str) -> Option<String> {
    let c: Vec<char> = t.chars().filter(|c| !c.is_whitespace() && !"-–‐.".contains(*c)).collect();
    let n = |c: char| c.to_digit(10);
    let control = |v: &[u32]| (10 - v.iter().enumerate().map(|(i, d)| d * if i % 2 == 0 { 1 } else { 3 }).sum::<u32>() % 10) % 10;
    match c.len() {
        13 => {
            let v: Vec<u32> = c.iter().map(|x| n(*x)).collect::<Option<_>>()?;
            let s: String = c.iter().collect();
            ((s.starts_with("978") || s.starts_with("979")) && control(&v[..12]) == v[12]).then_some(s)
        }
        10 => {
            let mut v: Vec<u32> = c[..9].iter().map(|x| n(*x)).collect::<Option<_>>()?;
            let ultima = if matches!(c[9], 'x' | 'X') { 10 } else { n(c[9])? };
            if (v.iter().enumerate().map(|(i, d)| d * (10 - i as u32)).sum::<u32>() + ultima) % 11 != 0 || v.iter().all(|d| *d == v[0]) {
                return None;
            }
            v.splice(0..0, [9, 7, 8]);
            v.push(control(&v));
            Some(v.iter().map(|d| d.to_string()).collect())
        }
        _ => None,
    }
}

static ISBN_ESCRITO: LazyLock<Regex> = LazyLock::new(|| re(r"(?i)\bISBN(?:[\s\-–]*1[03])?[\s:.]*((?:97[89][\s\-–]?)?(?:\d[\s\-–]?){9}[\dX])\b"));
static FIJA: LazyLock<Regex> = LazyLock::new(|| re(r#"(?i)https?://(?:hdl\.handle\.net/|[^\s"<>]+/handle/)\d[^\s"<>]*/[^\s"<>,;)]+"#));

/// Un ISBN suelto o con su nombre delante («ISBN-13: 978-…»).
pub fn isbn_en(t: &str) -> Option<String> {
    isbn(t).or_else(|| ISBN_ESCRITO.captures(t).and_then(|c| isbn(&c[1])))
}

/// Lo que escribió una persona, puesto en su forma. Un DOI no: tiene su propio sitio.
pub fn leer(t: &str) -> Option<String> {
    let t = t.trim();
    let suelto = t.strip_prefix("isbn:").or_else(|| t.strip_prefix("url:")).unwrap_or(t).trim();
    if let Some(i) = isbn_en(suelto) {
        return Some(format!("isbn:{i}"));
    }
    if let Entrada::Identificadores(v) = reconocer(t) {
        return de(v.first()?);
    }
    let resto = suelto.strip_prefix("https://").or_else(|| suelto.strip_prefix("http://"))?;
    let sitio = resto.split('/').next().unwrap_or("");
    (sitio.contains('.') && suelto.len() <= 600 && !suelto.contains(|c: char| c.is_whitespace() || "\"<>\\".contains(c))).then(|| format!("url:{suelto}"))
}

fn de(i: &Identificador) -> Option<String> {
    Some(match i {
        Identificador::Doi(_) => return None,
        Identificador::Isbn(x) => format!("isbn:{x}"),
        Identificador::Pmid(x) => format!("pmid:{x}"),
        Identificador::Pmcid(x) => format!("pmcid:{x}"),
        Identificador::Arxiv(x) => format!("arxiv:{x}"),
    })
}

pub fn partir(id: &str) -> (&str, &str) {
    id.split_once(':').unwrap_or(("", ""))
}

/// «ISBN 9788425432033», para enseñarlo.
pub fn nombre(id: &str) -> String {
    let (k, v) = partir(id);
    match k {
        "isbn" => format!("ISBN {v}"),
        "pmid" => format!("PMID {v}"),
        "arxiv" => format!("arXiv:{v}"),
        _ => v.to_string(),
    }
}

pub fn enlace(id: &str) -> String {
    let (k, v) = partir(id);
    match k {
        "isbn" => format!("https://openlibrary.org/isbn/{v}"),
        "pmid" => format!("https://pubmed.ncbi.nlm.nih.gov/{v}/"),
        "pmcid" => format!("https://pmc.ncbi.nlm.nih.gov/articles/{v}/"),
        "arxiv" => format!("https://arxiv.org/abs/{v}"),
        _ => v.to_string(),
    }
}

/// La dirección que va en la referencia cuando no hay DOI. Un ISBN o un PMID no la dan: no llevan a la obra.
pub fn direccion(id: &str) -> Option<String> {
    matches!(partir(id).0, "url" | "arxiv" | "pmcid").then(|| enlace(id))
}

/// Para pedir su ficha a las bases.
pub fn ids(doi: &str, otro: &str) -> Ids {
    let (k, v) = partir(otro);
    let si = |x: &str| if k == x { v.to_string() } else { String::new() };
    Ids { doi: doi.to_string(), pmid: si("pmid"), pmcid: si("pmcid"), arxiv: si("arxiv"), isbn: si("isbn"), ..Default::default() }
}

/// El que lleva escrito el propio documento en sus primeras páginas: el ISBN del libro o la dirección de su repositorio.
pub fn en_texto(inicio: &str) -> Option<String> {
    if let Some(i) = ISBN_ESCRITO.captures_iter(inicio).find_map(|c| isbn(&c[1])) {
        return Some(format!("isbn:{i}"));
    }
    FIJA.find(inicio).map(|m| format!("url:{}", m.as_str().trim_end_matches('.')))
}

/// El que declara el archivo (EPUB) o, si no, el que lleva escrito.
pub fn de_archivo(l: &crate::extraer::Leido) -> String {
    isbn(&l.ficha.isbn).map(|i| format!("isbn:{i}")).or_else(|| en_texto(&l.inicio)).unwrap_or_default()
}

/// Lo que ya estaba en la biblioteca sin DOI: el que lleve su ficha o sus primeros pasajes.
pub fn poner_los_que_se_ven(con: &Connection) -> rusqlite::Result<()> {
    if con.query_row("SELECT count(*) FROM main.sqlite_master WHERE type='table' AND name='pasajes'", [], |r| r.get::<_, i64>(0))? == 0 {
        return Ok(());
    }
    let faltan: Vec<(i64, String, String)> = con
        .prepare("SELECT id, ficha, coalesce((SELECT group_concat(texto, char(10)) FROM (SELECT texto FROM pasajes WHERE doc_id=documentos.id ORDER BY orden LIMIT 8)), '') FROM documentos WHERE doi='' AND otro_id='' AND propio=0")?
        .query_map([], |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?)))?
        .collect::<Result<_, _>>()?;
    for (id, ficha, inicio) in faltan {
        let f: Ficha = serde_json::from_str(&ficha).unwrap_or_default();
        let de_ficha = [(&f.ids.pmid, "pmid"), (&f.ids.arxiv, "arxiv")].iter().find(|x| !x.0.is_empty()).map(|x| format!("{}:{}", x.1, x.0)).or_else(|| f.isbn.first().and_then(|i| isbn(i)).map(|i| format!("isbn:{i}")));
        if let Some(x) = de_ficha.or_else(|| en_texto(&inicio)) {
            con.execute("UPDATE documentos SET otro_id=? WHERE id=?", params![x, id])?;
        }
    }
    Ok(())
}

/// El que traía una referencia de otro programa, en este orden. Nada si ya tiene DOI o si la dirección es del propio DOI.
pub fn elegir(doi: &str, candidatos: &[String]) -> String {
    if !doi.is_empty() {
        return String::new();
    }
    candidatos.iter().filter(|c| !c.trim().is_empty() && texto::buscar_doi(c).is_none()).find_map(|c| leer(c)).unwrap_or_default()
}

#[cfg(test)]
mod pruebas {
    use super::*;

    #[test]
    fn isbn_con_su_cifra_de_control() {
        assert_eq!(isbn("978-84-254-3203-3"), isbn("9788425432033"));
        assert_eq!(isbn("0-8070-1429-X").as_deref(), Some("9780807014295"));
        for malo in ["9780807014296", "0807014290", "1234567890123", "0000000000", "12345"] {
            assert_eq!(isbn(malo), None, "{malo}");
        }
    }

    #[test]
    fn lo_que_escribe_la_persona() {
        for (t, id) in [
            ("ISBN: 978-0-8070-1429-5", "isbn:9780807014295"), ("080701429X", "isbn:9780807014295"), ("isbn:9780807014295", "isbn:9780807014295"),
            ("PMID: 16313163", "pmid:16313163"), ("pmid:16313163", "pmid:16313163"), ("https://pubmed.ncbi.nlm.nih.gov/16313163/", "pmid:16313163"),
            ("arXiv:2101.00001v2", "arxiv:2101.00001"), ("https://hdl.handle.net/10803/1234", "url:https://hdl.handle.net/10803/1234"),
        ] {
            assert_eq!(leer(t).as_deref(), Some(id), "{t}");
        }
        for t in ["", "10.1037/0022-0167.53.1.80", "https://doi.org/10.1037/0022-0167.53.1.80", "1234-5678", "un libro", "javascript:alert(1)", "https://sin punto"] {
            assert_eq!(leer(t), None, "{t}");
        }
    }

    #[test]
    fn lo_que_ya_estaba() {
        let con = crate::db::de_prueba("identificar");
        con.execute_batch("INSERT INTO documentos(id,titulo,doi,propio,creado,modificado) VALUES (1,'Libro','',0,0,0),(2,'Con DOI','10.1/a',0,0,0),(3,'Entrevista','',1,0,0),(4,'Nada','',0,0,0);
            INSERT INTO pasajes(doc_id,orden,texto) VALUES (1,0,'Portada'),(1,1,'ISBN 978-0-8070-1429-5'),(2,0,'ISBN 978-0-8070-1429-5'),(3,0,'ISBN 978-0-8070-1429-5'),(4,0,'Texto');").unwrap();
        poner_los_que_se_ven(&con).unwrap();
        let v: Vec<String> = con.prepare("SELECT otro_id FROM documentos ORDER BY id").unwrap().query_map([], |r| r.get(0)).unwrap().map(Result::unwrap).collect();
        assert_eq!(v, ["isbn:9780807014295", "", "", ""]);
    }

    #[test]
    fn el_que_lleva_el_documento() {
        assert_eq!(en_texto("© Editorial Inventada\nISBN-13: 978-0-8070-1429-5 (rústica)").as_deref(), Some("isbn:9780807014295"));
        assert_eq!(en_texto("Tesis doctoral. http://hdl.handle.net/10803/98765. Barcelona").as_deref(), Some("url:http://hdl.handle.net/10803/98765"));
        assert_eq!(en_texto("ISSN 1234-5678. Vol. 3"), None);
        assert_eq!(elegir("", &["".into(), "https://doi.org/10.1234/abc".into(), "https://ejemplo.org/a".into()]), "url:https://ejemplo.org/a");
        assert_eq!(elegir("10.1/a", &["https://ejemplo.org/a".into()]), "");
        assert_eq!((nombre("isbn:9780807014295").as_str(), direccion("pmid:1"), enlace("pmid:1").as_str()), ("ISBN 9780807014295", None, "https://pubmed.ncbi.nlm.nih.gov/1/"));
    }
}
