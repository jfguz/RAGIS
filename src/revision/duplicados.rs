//! Registros repetidos. Se unen solos los que no admiten duda; los dudosos se proponen, y todo se puede deshacer.
use super::{importaciones::Importacion, obtener, Mas};
use crate::formatos::{self, Referencia};
use crate::texto;
use crate::util::{ahora, malo, no_existe, Res};
use rusqlite::{params, Connection, OptionalExtension};
use serde_json::{json, Value};
use std::collections::{HashMap, HashSet};

/// Apellido de la primera persona que firma, sin acentos ni mayúsculas.
fn primer_apellido(autores: &str) -> String {
    let a = autores.split(';').next().unwrap_or("").trim();
    let apellido = match a.split_once(',') {
        Some((x, _)) => x,
        // «Steger MF» o «Michael F. Steger»
        None => a.split_whitespace().rfind(|p| p.chars().filter(|c| c.is_alphabetic()).count() > 2).unwrap_or(a),
    };
    texto::normalizar(apellido).chars().filter(|c| c.is_alphanumeric()).collect()
}

/// Lo que hace falta saber de un registro para compararlo con otro.
#[derive(Clone, Default)]
struct Ficha {
    id: i64,
    titulo: String,
    doi: String,
    anio: Option<i64>,
    apellido: String,
    revista: String,
}

impl Ficha {
    fn nueva(id: i64, r: &Referencia) -> Ficha {
        Ficha { id, titulo: r.titulo.trim().into(), doi: texto::limpiar_doi(&r.doi), anio: r.anio, apellido: primer_apellido(&r.autores), revista: texto::normalizar(&r.revista) }
    }

    /// Con el mismo título y año, ¿es la misma obra sin ninguna duda?
    fn segura(&self, o: &Ficha) -> bool {
        // dos DOI distintos son dos obras hasta que alguien diga lo contrario
        if !self.doi.is_empty() && !o.doi.is_empty() {
            return self.doi == o.doi;
        }
        let firman = self.apellido.is_empty() || o.apellido.is_empty() || self.apellido == o.apellido;
        // «Editorial» o «Introducción» lo titula cualquiera: ahí hace falta que coincida también quién firma y dónde
        let generico = self.titulo.split_whitespace().count() < 4;
        let mismo_sitio = !self.apellido.is_empty() && self.apellido == o.apellido && self.revista == o.revista;
        firman && (!generico || mismo_sitio || (self.apellido.is_empty() && o.apellido.is_empty()))
    }

    fn otra_firma(&self, o: &Ficha) -> bool {
        !self.apellido.is_empty() && !o.apellido.is_empty() && self.apellido != o.apellido
    }

    /// Con el mismo DOI, ¿dicen lo mismo los títulos? El DOI solo no basta: los resúmenes de un suplemento y los capítulos de un
    /// libro comparten el del conjunto, y unirlos haría desaparecer estudios sin que nadie los viera. `t` y `to`: los títulos pegados.
    fn mismo_doi_y_titulo(&self, t: &str, o: &Ficha, to: &str) -> bool {
        // una base añade el subtítulo, «(vol 3, pg 21)» o el título en su idioma entre corchetes
        !self.otra_firma(o) && (t.contains(to) || to.contains(t) || parecido(&palabras(&self.titulo), &palabras(&o.titulo)) >= CASI)
    }
}

/// Desde aquí, dos títulos son «casi iguales» (de 0 a 1: palabras en común).
const CASI: f64 = 0.88;

fn parecido(a: &HashSet<String>, b: &HashSet<String>) -> f64 {
    a.intersection(b).count() as f64 / (a.len() + b.len()).max(1) as f64 * 2.0
}

/// Lo que ya hay en la revisión, para encontrar los repetidos sin recorrerlo entero cada vez.
#[derive(Default)]
struct Indice {
    /// Con el título pegado: en un suplemento de congreso, cientos de resúmenes comparten el DOI.
    por_doi: HashMap<String, Vec<(String, Ficha)>>,
    por_titulo: HashMap<String, Vec<Ficha>>,
}

impl Indice {
    fn leer(con: &Connection, rev: i64) -> rusqlite::Result<Indice> {
        let mut i = Indice::default();
        for f in fichas(con, rev)? {
            i.anotar(f);
        }
        Ok(i)
    }
    fn anotar(&mut self, f: Ficha) {
        if !f.doi.is_empty() {
            self.por_doi.entry(f.doi.clone()).or_default().push((pegado(&f.titulo), f.clone()));
        }
        self.por_titulo.entry(formatos::clave(&f.titulo, "", f.anio)).or_default().push(f);
    }
    fn original(&self, f: &Ficha) -> Option<i64> {
        let con_su_doi = || {
            let t = pegado(&f.titulo);
            self.por_doi.get(&f.doi)?.iter().find(|(x, o)| *x == t || f.mismo_doi_y_titulo(&t, o, x)).map(|(_, o)| o.id)
        };
        con_su_doi().or_else(|| self.por_titulo.get(&formatos::clave(&f.titulo, "", f.anio))?.iter().find(|x| x.segura(f)).map(|x| x.id))
    }
}

fn fichas(con: &Connection, rev: i64) -> rusqlite::Result<Vec<Ficha>> {
    con.prepare("SELECT id, titulo, doi, anio, autores, revista FROM registros WHERE revision_id=? AND duplicado_de IS NULL ORDER BY id")?
        .query_map([rev], |r| {
            Ok(Ficha { id: r.get(0)?, titulo: r.get(1)?, doi: texto::limpiar_doi(&r.get::<_, String>(2)?), anio: r.get(3)?, apellido: primer_apellido(&r.get::<_, String>(4)?), revista: texto::normalizar(&r.get::<_, String>(5)?) })
        })?
        .collect()
}

/// Añade lo que se trajo de una base. Cada registro cuenta en la suya: si una obra está en tres, son tres registros
/// identificados y dos duplicados, como pide PRISMA.
pub fn importar_de(con: &mut Connection, rev: i64, refs: &[Referencia], de: &Importacion) -> Res<Value> {
    obtener(con, rev)?;
    let tx = con.transaction()?;
    let imp = super::importaciones::crear(&tx, rev, de)?;
    let mut indice = Indice::leer(&tx, rev)?;
    let (mut nuevos, mut duplicados) = (0, 0);
    for r in refs.iter().filter(|r| !r.titulo.trim().is_empty()) {
        let mut f = Ficha::nueva(0, r);
        let original = indice.original(&f);
        tx.prepare_cached(
            "INSERT INTO registros(revision_id, titulo, autores, anio, doi, revista, resumen, fuente, clave, duplicado_de, creado, importacion_id, mas) VALUES (?,?,?,?,?,?,?,?,?,?,?,?,?)",
        )?
        .execute(params![rev, f.titulo, r.autores.trim(), r.anio, f.doi, r.revista.trim(), r.resumen.trim(), de.base, formatos::clave(&f.titulo, &f.doi, r.anio), original, ahora(), imp, Mas::de(r)])?;
        if original.is_some() {
            duplicados += 1;
        } else {
            nuevos += 1;
            f.id = tx.last_insert_rowid();
            indice.anotar(f);
        }
    }
    if nuevos + duplicados == 0 {
        return Err(malo("No hay registros que añadir."));
    }
    tx.commit()?;
    Ok(json!({"nuevos": nuevos, "duplicados": duplicados, "importacion": imp}))
}

fn palabras(t: &str) -> HashSet<String> {
    texto::normalizar(t).split(|c: char| !c.is_alphanumeric()).filter(|p| p.chars().count() > 2).map(String::from).collect()
}

fn pegado(t: &str) -> String {
    texto::normalizar(t).chars().filter(|c| c.is_alphanumeric()).collect()
}

/// El título sin el subtítulo.
fn principal(t: &str) -> &str {
    t.split([':', '?', '—', '–']).next().unwrap_or(t).split(". ").next().unwrap_or(t).trim()
}

/// Por qué dos registros podrían ser la misma obra. None: no se parecen lo bastante, o son dos sin duda.
/// `del_doi`: cuántos registros llevan el DOI de `a`.
fn motivo(a: &Ficha, b: &Ficha, pa: &HashSet<String>, pb: &HashSet<String>, del_doi: usize) -> Option<&'static str> {
    let (dos_doi, firman) = (!a.doi.is_empty() && !b.doi.is_empty(), !a.apellido.is_empty() && a.apellido == b.apellido);
    if dos_doi && a.doi == b.doi {
        // con otro título: una traducción, o dos resúmenes de un suplemento. Si el suplemento es grande, solo si puede firmar la misma persona
        return (del_doi <= 3 || !a.otra_firma(b)).then_some("Mismo DOI, con otro título: puede ser una traducción, o dos resúmenes de un mismo suplemento o dos capítulos de un libro.");
    }
    if dos_doi && !firman {
        return None;
    }
    let cerca = match (a.anio, b.anio) {
        (Some(x), Some(y)) => (x - y).abs() <= 1,
        _ => true,
    };
    let igual = pegado(&a.titulo) == pegado(&b.titulo);
    if igual {
        let m = if dos_doi {
            "Mismo título y autoría, con otro DOI: puede ser la versión previa o una reimpresión."
        } else if a.anio != b.anio {
            "Mismo título, con otro año."
        } else {
            "Mismo título y año; la autoría es otra o está escrita de otra forma."
        };
        return (cerca || firman).then_some(m);
    }
    // una base guarda el subtítulo y la otra no
    let corto = |x: &Ficha, y: &Ficha| pegado(principal(&x.titulo)) == pegado(&y.titulo) && y.titulo.split_whitespace().count() >= 3;
    if !dos_doi && firman && cerca && (corto(a, b) || corto(b, a)) {
        return Some("Mismo título, pero a uno le falta el subtítulo.");
    }
    (cerca && pa.len().min(pb.len()) >= 4 && parecido(pa, pb) >= CASI && (firman || a.apellido.is_empty() || b.apellido.is_empty())).then_some("Título casi igual.")
}

/// Parejas que podrían ser la misma obra, para que lo diga una persona. No se vuelve a preguntar por las que ya dijo.
pub fn posibles(con: &Connection, rev: i64) -> Res<Vec<(i64, i64, &'static str)>> {
    let f = fichas(con, rev)?;
    let p: Vec<HashSet<String>> = f.iter().map(|x| palabras(&x.titulo)).collect();
    let vistas: HashSet<(i64, i64)> = con
        .prepare("SELECT n.a, n.b FROM no_duplicados n JOIN registros r ON r.id=n.a WHERE r.revision_id=?")?
        .query_map([rev], |r| Ok((r.get(0)?, r.get(1)?)))?
        .collect::<Result<_, _>>()?;
    let mut veces: HashMap<&str, u32> = HashMap::new();
    p.iter().flatten().for_each(|w| *veces.entry(w).or_default() += 1);
    let mut del_doi: HashMap<&str, usize> = HashMap::new();
    f.iter().filter(|x| !x.doi.is_empty()).for_each(|x| *del_doi.entry(&x.doi).or_default() += 1);
    // solo se comparan los que comparten el DOI, el título entero o alguna de sus tres palabras más raras
    let mut cajones: HashMap<String, Vec<usize>> = HashMap::new();
    for (i, w) in p.iter().enumerate() {
        let mut w: Vec<&String> = w.iter().collect();
        w.sort_by_key(|x| (veces[x.as_str()], x.as_str()));
        for k in w.into_iter().take(3).cloned().chain(HashSet::from([pegado(&f[i].titulo), pegado(principal(&f[i].titulo))])) {
            cajones.entry(k).or_default().push(i);
        }
        if del_doi.get(f[i].doi.as_str()).is_some_and(|n| *n > 1) {
            cajones.entry(format!("doi:{}", f[i].doi)).or_default().push(i);
        }
    }
    let mut hechas = HashSet::new();
    let mut sal = vec![];
    for c in cajones.values().filter(|c| c.len() <= 400) {
        for (n, &i) in c.iter().enumerate() {
            for &j in &c[n + 1..] {
                let (a, b) = (&f[i.min(j)], &f[i.max(j)]);
                if i == j || !hechas.insert((a.id, b.id)) || vistas.contains(&(a.id, b.id)) {
                    continue;
                }
                if let Some(m) = motivo(a, b, &p[i.min(j)], &p[i.max(j)], del_doi.get(a.doi.as_str()).copied().unwrap_or(0)) {
                    sal.push((a.id, b.id, m));
                }
            }
        }
    }
    sal.sort_unstable();
    Ok(sal)
}

fn de_revision(con: &Connection, reg: i64) -> Res<(i64, Option<i64>)> {
    con.query_row("SELECT revision_id, duplicado_de FROM registros WHERE id=?", [reg], |r| Ok((r.get(0)?, r.get(1)?))).optional()?.ok_or_else(|| no_existe("No existe ese registro."))
}

/// ¿Ya se trabajó con él? (cribado por cualquiera, o con el riesgo de sesgo juzgado)
fn trabajado(con: &Connection, reg: i64) -> rusqlite::Result<bool> {
    con.query_row(
        "SELECT decision_ta<>'' OR EXISTS(SELECT 1 FROM decisiones WHERE registro_id=r.id) OR EXISTS(SELECT 1 FROM sesgo_juicios WHERE registro_id=r.id) FROM registros r WHERE id=?",
        [reg],
        |r| r.get(0),
    )
}

/// Dos registros son la misma obra. Queda el que ya se cribó; si ninguno o los dos, el primero. Devuelve cuál queda.
pub fn unir(con: &mut Connection, a: i64, b: i64) -> Res<i64> {
    let raiz = |con: &Connection, x: i64| -> Res<(i64, i64)> { de_revision(con, x).map(|(rev, d)| (rev, d.unwrap_or(x))) };
    let ((ra, a), (rb, b)) = (raiz(con, a)?, raiz(con, b)?);
    if a == b {
        return Err(malo("Ya estaban unidos."));
    }
    if ra != rb {
        return Err(malo("Los dos registros tienen que ser de la misma revisión."));
    }
    let (mut queda, mut sobra) = (a.min(b), a.max(b));
    if trabajado(con, sobra)? && !trabajado(con, queda)? {
        std::mem::swap(&mut queda, &mut sobra);
    }
    let tx = con.transaction()?;
    tx.execute("UPDATE registros SET duplicado_de=?1 WHERE id=?2 OR duplicado_de=?2", [queda, sobra])?;
    tx.execute("UPDATE registros SET estudio_de=NULL WHERE id=?1", [sobra])?;
    tx.execute("UPDATE registros SET estudio_de=?1 WHERE estudio_de=?2 AND id<>?1", [queda, sobra])?;
    tx.execute("DELETE FROM no_duplicados WHERE a=?1 AND b=?2", [a.min(b), a.max(b)])?;
    tx.commit()?;
    Ok(queda)
}

/// No son la misma obra: el duplicado vuelve a la lista con lo que se hubiera decidido sobre él, y no se vuelve a proponer.
pub fn separar(con: &Connection, reg: i64) -> Res<()> {
    let (_, Some(de)) = de_revision(con, reg)? else { return Err(malo("Ese registro no es un duplicado.")) };
    con.execute("UPDATE registros SET duplicado_de=NULL WHERE id=?", [reg])?;
    distintos(con, reg, de)
}

pub fn distintos(con: &Connection, a: i64, b: i64) -> Res<()> {
    if a == b || de_revision(con, a)?.0 != de_revision(con, b)?.0 {
        return Err(malo("Los dos registros tienen que ser de la misma revisión."));
    }
    con.execute("INSERT OR IGNORE INTO no_duplicados(a, b) VALUES (?,?)", [a.min(b), a.max(b)])?;
    Ok(())
}

/// Dos artículos distintos pueden contar el mismo estudio: PRISMA cuenta aparte estudios y publicaciones.
pub fn mismo_estudio(con: &Connection, reg: i64, de: Option<i64>) -> Res<()> {
    let (rev, _) = de_revision(con, reg)?;
    let de = match de {
        None => None,
        Some(d) => {
            let (r2, dup) = de_revision(con, d)?;
            // si ese ya cuelga de otro, se une al principal
            let d: i64 = con.query_row("SELECT coalesce(estudio_de, id) FROM registros WHERE id=?", [d], |r| r.get(0))?;
            if r2 != rev || dup.is_some() || d == reg {
                return Err(malo("Elige otro registro de la misma revisión."));
            }
            con.execute("UPDATE registros SET estudio_de=? WHERE estudio_de=?", [d, reg])?;
            Some(d)
        }
    };
    con.execute("UPDATE registros SET estudio_de=? WHERE id=?", params![de, reg])?;
    Ok(())
}

#[cfg(test)]
mod pruebas {
    use super::super::*;
    use super::*;

    fn r(t: &str, autores: &str, anio: Option<i64>, doi: &str, revista: &str) -> Referencia {
        Referencia { titulo: t.into(), autores: autores.into(), anio, doi: doi.into(), revista: revista.into(), ..Default::default() }
    }

    #[test]
    fn solo_se_unen_solos_los_que_no_admiten_duda() {
        let mut con = crate::db::de_prueba("dup");
        let rev = guardar(&con, &Revision { nombre: "R".into(), ..Default::default() }).unwrap().id;
        let lote = [
            r("Editorial", "Pérez, Ana", Some(2021), "10.1000/aaa.1", "Revista A"),
            r("Editorial", "Smith, John", Some(2021), "10.2000/bbb.2", "Journal B"),
            r("Editorial", "Gómez, Eva", Some(2021), "", "Revista C"),
            r("Purpose in life and mortality", "Boyle, Patricia", Some(2010), "10.3000/ccc.3", "Psychosomatic Medicine"),
            r("Purpose in life and mortality", "Tanaka, Ken", Some(2010), "10.4000/ddd.4", "Congress"),
            r("Meaning in life interventions: a meta-analysis", "Vos, Joel", Some(2018), "10.5/v", "Journal X"),
            // el mismo sin DOI: seguro
            r("Meaning in life interventions: A meta-analysis.", "Vos J", Some(2018), "", "J X"),
            // sin guion, un año después, y la versión previa con su propio DOI: se proponen
            r("Meaning in life interventions: a metaanalysis", "Vos, Joel", Some(2019), "", "Journal X"),
            r("Meaning in life interventions: a meta-analysis", "Vos, J.", Some(2017), "10.31234/previa", "PsyArXiv"),
        ];
        assert_eq!(importar(&mut con, rev, &lote, "Scopus").unwrap()["duplicados"], 1);
        let p = posibles(&con, rev).unwrap();
        let ids: Vec<i64> = registros(&con, rev, "todos").unwrap().iter().map(|x| x.id).collect();
        assert_eq!(ids.len(), 8);
        let pares: Vec<(i64, i64)> = p.iter().map(|x| (x.0, x.1)).collect();
        let (vos, sin_guion, previa) = (ids[5], ids[6], ids[7]);
        assert!(pares.contains(&(vos, sin_guion)) && pares.contains(&(vos, previa)), "{p:?}");
        // dos obras con DOI y autoría distintos no se proponen: son dos
        assert!(!pares.contains(&(ids[0], ids[1])) && !pares.contains(&(ids[3], ids[4])), "{p:?}");
        // decir que son la misma, y deshacerlo
        decidir(&con, sin_guion, "ta", "incluir", "").unwrap();
        assert_eq!(unir(&mut con, vos, sin_guion).unwrap(), sin_guion, "queda el que ya se había cribado");
        assert!(decidir(&con, vos, "ta", "incluir", "").is_err());
        assert!(unir(&mut con, vos, sin_guion).is_err());
        let dup = registros(&con, rev, "duplicados").unwrap();
        assert_eq!(dup.len(), 2, "el que colgaba de «vos» pasa a colgar del que queda");
        assert!(dup.iter().all(|x| x.duplicado_de == Some(sin_guion) && x.original.contains("metaanalysis")));
        separar(&con, vos).unwrap();
        assert!(!posibles(&con, rev).unwrap().iter().any(|x| (x.0, x.1) == (vos, sin_guion)), "ya se dijo que no");
        decidir(&con, vos, "ta", "incluir", "").unwrap();
        distintos(&con, vos, previa).unwrap();
        assert!(!posibles(&con, rev).unwrap().iter().any(|x| (x.0, x.1) == (vos, previa)));
        // dos publicaciones de un mismo estudio
        for x in [vos, sin_guion] {
            decidir(&con, x, "ft", "incluir", "").unwrap();
        }
        mismo_estudio(&con, vos, Some(sin_guion)).unwrap();
        assert!(mismo_estudio(&con, sin_guion, Some(vos)).is_err(), "no en círculo");
        let p = prisma(&con, rev).unwrap();
        assert_eq!((p.total.incluidos, p.estudios), (2, 1));
    }

    /// Los resúmenes de un congreso llevan el DOI del suplemento: unirlos solos borraba estudios sin que nadie lo viera.
    #[test]
    fn el_doi_de_un_suplemento_no_une_resumenes_distintos() {
        let mut con = crate::db::de_prueba("dup-suplemento");
        let rev = guardar(&con, &Revision { nombre: "R".into(), ..Default::default() }).unwrap().id;
        let doi = "10.5555/suplemento.2022";
        let lote = [
            r("Meaning-centred groups for nursing home residents: a randomised trial", "Rossi, Carla", Some(2022), doi, "Congress"),
            r("Volunteering and mortality after retirement", "Moreno, Juan", Some(2022), doi, "Congress"),
            // la misma persona firma dos, y casi con el mismo título
            r("Meaning in life and depression in older adults", "Vega, Inés", Some(2022), doi, "Congress"),
            r("Meaning in life and anxiety in older adults", "Vega, Inés", Some(2022), doi, "Congress"),
            // los dos primeros en otra base, con otra ortografía y con lo que añade detrás: esos sí
            r("Meaning-centered groups for nursing home residents: a randomised trial", "Rossi C", Some(2022), &format!("https://doi.org/{doi}"), "Congress"),
            r("Volunteering and mortality after retirement (vol 3, pg 21, 2022)", "Moreno J", Some(2022), doi, "Congress"),
        ];
        let n = importar(&mut con, rev, &lote, "Scopus").unwrap();
        assert_eq!((n["nuevos"].as_i64(), n["duplicados"].as_i64()), (Some(4), Some(2)), "{:?}", registros(&con, rev, "todos").unwrap().iter().map(|x| &x.titulo).collect::<Vec<_>>());
        let ids: Vec<i64> = registros(&con, rev, "todos").unwrap().iter().map(|x| x.id).collect();
        let pares: Vec<(i64, i64)> = posibles(&con, rev).unwrap().iter().map(|x| (x.0, x.1)).collect();
        assert!(pares.contains(&(ids[2], ids[3])), "los de la misma persona se preguntan: {pares:?}");
        assert!(!pares.contains(&(ids[0], ids[1])), "los de otra, en un suplemento grande, no: {pares:?}");
        // solo dos con el mismo DOI, uno traducido: se pregunta
        let rev = guardar(&con, &Revision { nombre: "S".into(), ..Default::default() }).unwrap().id;
        let lote = [r("El sentido de la vida en la vejez", "Soto, Eva", Some(2020), "10.1/t", ""), r("Meaning in life in old age", "Soto, Eva", Some(2020), "10.1/t", "")];
        assert_eq!(importar(&mut con, rev, &lote, "x").unwrap()["duplicados"], 0);
        assert!(posibles(&con, rev).unwrap()[0].2.starts_with("Mismo DOI"));
    }

    #[test]
    fn sin_el_subtitulo_se_propone() {
        let mut con = crate::db::de_prueba("dup-sub");
        let rev = guardar(&con, &Revision { nombre: "R".into(), ..Default::default() }).unwrap().id;
        let lote = [
            r("Psicoterapia Centrada en el Sentido: una revisión acerca de estrategias de intervención", "Ruiz, Ana", Some(2021), "10.1/a", ""),
            r("Psicoterapia centrada en el sentido", "Ruiz, A.", Some(2021), "", ""),
            r("Psicoterapia centrada en el sentido", "Soto, Eva", Some(2021), "", ""),
            r("Psicoterapia centrada en el sentido: manual de grupo", "Ruiz, Ana", Some(2021), "10.1/b", ""),
        ];
        importar(&mut con, rev, &lote, "x").unwrap();
        let ids: Vec<i64> = registros(&con, rev, "todos").unwrap().iter().map(|x| x.id).collect();
        let pares: Vec<(i64, i64)> = posibles(&con, rev).unwrap().iter().map(|x| (x.0, x.1)).collect();
        assert!(pares.contains(&(ids[0], ids[1])) && pares.contains(&(ids[1], ids[3])), "{pares:?}");
        assert!(!pares.contains(&(ids[0], ids[3])) && !pares.contains(&(ids[0], ids[2])), "dos DOI y otra autoría: {pares:?}");
    }

    #[test]
    fn un_libro_sale_como_entro() {
        let mut con = crate::db::de_prueba("dup-libro");
        let rev = guardar(&con, &Revision { nombre: "R".into(), ..Default::default() }).unwrap().id;
        let lote = [
            Referencia { tipo: "book".into(), otro_id: "isbn:9788425423314".into(), ..r("El libro inventado", "Autora, Ana", Some(2015), "", "Editorial Imaginaria") },
            Referencia { tipo: "article".into(), volumen: "12".into(), numero: "3".into(), paginas: "4-9".into(), ..r("Un artículo inventado", "Autora, Ana", Some(2016), "", "Revista") },
        ];
        importar(&mut con, rev, &lote, "x").unwrap();
        let v: Vec<Referencia> = registros(&con, rev, "todos").unwrap().iter().map(a_referencia).collect();
        assert_eq!((v[0].tipo.as_str(), v[0].otro_id.as_str()), ("book", "isbn:9788425423314"));
        assert_eq!((v[1].volumen.as_str(), v[1].numero.as_str(), v[1].paginas.as_str()), ("12", "3", "4-9"));
        let (ris, bib) = (formatos::escribir_ris(&v), formatos::escribir_bibtex(&v));
        assert!(ris.contains("TY  - BOOK") && ris.contains("VL  - 12") && bib.contains("@book{") && bib.contains("publisher = {Editorial Imaginaria}"), "{ris}{bib}");
    }

    #[test]
    fn muchos_registros_en_poco_tiempo() {
        let mut con = crate::db::de_prueba("dup-muchos");
        let rev = guardar(&con, &Revision { nombre: "R".into(), ..Default::default() }).unwrap().id;
        let lote: Vec<Referencia> = (0..4000).map(|i| r(&format!("Purpose {i} in life and health outcome {} among older adults {}", i * 7, i % 13), "Autora, A.", Some(2000 + i % 20), "", "")).collect();
        let t = std::time::Instant::now();
        assert_eq!(importar(&mut con, rev, &lote, "x").unwrap()["nuevos"], 4000);
        posibles(&con, rev).unwrap();
        assert!(t.elapsed().as_secs() < 20, "{:?}", t.elapsed());
    }
}
