//! Mapa de citas: quién cita a quién dentro de la biblioteca y qué obras citan varios de tus artículos y no tienes.
//! Las listas de referencias salen de Crossref (las deposita la editorial) y se guardan en `indice.sqlite`.
use super::{colocar, grupos, Arista, Nodo, ANCHO};
use crate::estado::App;
use crate::literatura::{crossref, fusion};
use crate::tareas::Tarea;
use crate::util::{ahora, Res};
use rusqlite::{params, Connection, OptionalExtension};
use serde::Serialize;
use serde_json::{json, Value};
use std::collections::{BTreeMap, BTreeSet, HashMap};
use std::sync::Arc;

/// Cuánto valen las listas pedidas antes de volver a pedirlas.
const VIGENCIA: i64 = 90 * 86_400;

#[derive(Debug, Clone, Default, PartialEq)]
pub struct Citada {
    pub doi: String,
    pub titulo: String,
    /// Primer autor, como lo dio la editorial.
    pub autor: String,
    pub anio: Option<i64>,
    pub revista: String,
    /// La referencia escrita de corrido, cuando es lo único que hay.
    pub texto: String,
}

#[derive(Debug, Clone, Serialize)]
pub struct Falta {
    pub doi: String,
    pub titulo: String,
    pub autor: String,
    pub anio: Option<i64>,
    pub revista: String,
    /// Cuántos de tus artículos la citan, y cuáles.
    pub veces: usize,
    pub citada_por: Vec<i64>,
}

#[derive(Debug, Clone, Serialize, Default)]
pub struct Red {
    pub nodos: Vec<Nodo>,
    pub aristas: Vec<Arista>,
    pub faltan: Vec<Falta>,
    pub cobertura: Value,
    pub anios: Vec<(i64, f64)>,
}

/// Pide a Crossref las listas de referencias que faltan (o que son viejas) y las guarda.
pub async fn actualizar(app: &Arc<App>, t: &Tarea) -> Result<Value, String> {
    let limite = ahora() - VIGENCIA;
    let pendientes: Vec<(i64, String, String)> = app
        .bd(move |c| {
            let mut st = c.prepare(
                "SELECT d.id, lower(d.doi), d.titulo FROM documentos d LEFT JOIN ind.referencias_estado e ON e.doc_id=d.id AND e.doi=lower(d.doi)
                 WHERE d.doi<>'' AND d.propio=0 AND (e.doc_id IS NULL OR e.fecha<? OR e.estado='error') ORDER BY d.id",
            )?;
            let v = st.query_map([limite], |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?)))?.collect::<Result<_, _>>()?;
            Ok(v)
        })
        .await
        .map_err(|e| e.1)?;
    let total = pendientes.len();
    if total > 0 && app.fuentes.sin_red() {
        return Err("El modo sin red está puesto: no se pueden pedir las listas de referencias. Se quita en «Ajustes».".into());
    }
    let (mut con_lista, mut errores, mut seguidos) = (0, 0, 0);
    for (i, (id, doi, titulo)) in pendientes.into_iter().enumerate() {
        if t.cancelada() {
            break;
        }
        t.avanzar(i, total + 1, titulo.chars().take(80).collect::<String>());
        let r = crossref::lista_citada(&app.fuentes, &app.cred(), &doi).await;
        let (estado, lista) = match r {
            Ok(Some(l)) if !l.is_empty() => ("con_lista", l),
            Ok(_) => ("sin_lista", vec![]),
            Err(_) => ("error", vec![]),
        };
        seguidos = if estado == "error" { seguidos + 1 } else { 0 };
        errores += usize::from(estado == "error");
        con_lista += usize::from(estado == "con_lista");
        app.bd(move |c| guardar(c, id, &doi, estado, &lista)).await.map_err(|e| e.1)?;
        if seguidos >= 4 {
            return Err("Crossref no responde. Lo que ya se había recibido queda guardado; vuelve a intentarlo más tarde.".into());
        }
    }
    t.avanzar(total, total + 1, "Completando los datos de las obras que te faltan…");
    completar_faltantes(app).await?;
    Ok(json!({"pedidas": total, "con_lista": con_lista, "errores": errores}))
}

pub fn guardar(con: &mut Connection, id: i64, doi: &str, estado: &str, lista: &[Citada]) -> Res<()> {
    let tx = con.transaction()?;
    if estado != "error" {
        tx.execute("DELETE FROM ind.referencias WHERE doc_id=?", [id])?;
        let mut st = tx.prepare("INSERT INTO ind.referencias(doc_id, orden, doi, titulo, autor, anio, revista, texto) VALUES (?,?,?,?,?,?,?,?)")?;
        for (i, r) in lista.iter().enumerate() {
            st.execute(params![id, i as i64, r.doi, r.titulo, r.autor, r.anio, r.revista, r.texto])?;
        }
    }
    tx.execute("INSERT OR REPLACE INTO ind.referencias_estado(doc_id, doi, estado, total, fecha) VALUES (?,?,?,?,?)", params![id, doi, estado, lista.len() as i64, ahora()])?;
    tx.commit()?;
    Ok(())
}

/// A las obras que te faltan y solo traen el DOI se les pide a Crossref su título y sus autores.
async fn completar_faltantes(app: &Arc<App>) -> Result<(), String> {
    let faltan: Vec<String> = app.bd(|c| Ok(red(c)?.faltan)).await.map_err(|e| e.1)?.into_iter().filter(|f| !f.doi.is_empty() && f.doi.starts_with("10.") && !f.doi.contains(',')).map(|f| f.doi).collect();
    for lote in faltan.chunks(20) {
        let Ok(obras) = crossref::varios(&app.fuentes, &app.cred(), lote).await else { return Ok(()) };
        app.bd(move |c| {
            for o in obras {
                let r = &o.referencia;
                let primero = r.autores.split(';').next().unwrap_or("").trim().to_string();
                let varios = r.autores.matches(';').count();
                let autor = format!("{}{}", primero.split(',').next().unwrap_or(&primero), if varios > 0 { " et al." } else { "" });
                c.execute("UPDATE ind.referencias SET titulo=?, autor=?, anio=coalesce(?, anio), revista=CASE WHEN ?='' THEN revista ELSE ? END WHERE doi=?", params![r.titulo, autor, r.anio, r.revista, r.revista, r.doi.to_lowercase()])?;
            }
            Ok(())
        })
        .await
        .map_err(|e| e.1)?;
    }
    Ok(())
}

fn apellido(a: &str) -> String {
    let a = a.split([';', ',']).next().unwrap_or("").replace(" et al.", "");
    let n = crate::texto::normalizar(&a);
    // «MF Steger», «M. F. Steger», «Steger» → steger
    n.split(|c: char| !c.is_alphanumeric() && c != '-').rfind(|p| p.chars().count() > 2).unwrap_or("").to_string()
}

struct Doc {
    id: i64,
    titulo: String,
    autores: String,
    anio: Option<i64>,
    doi: String,
    con_texto: bool,
}

fn documentos(con: &Connection) -> rusqlite::Result<Vec<Doc>> {
    let mut st = con.prepare("SELECT id, titulo, firma(autores, clase, libro), anio, lower(doi), tipo='texto' FROM documentos WHERE propio=0 ORDER BY id")?;
    let v = st.query_map([], |r| Ok(Doc { id: r.get(0)?, titulo: r.get(1)?, autores: r.get(2)?, anio: r.get(3)?, doi: r.get(4)?, con_texto: r.get(5)? }))?.collect();
    v
}

fn referencias(con: &Connection) -> rusqlite::Result<Vec<(i64, Citada)>> {
    let mut st = con.prepare("SELECT r.doc_id, r.doi, r.titulo, r.autor, r.anio, r.revista, r.texto FROM ind.referencias r JOIN documentos d ON d.id=r.doc_id JOIN ind.referencias_estado e ON e.doc_id=d.id AND e.doi=lower(d.doi) ORDER BY r.doc_id, r.orden")?;
    let v = st.query_map([], |r| Ok((r.get(0)?, Citada { doi: r.get(1)?, titulo: r.get(2)?, autor: r.get(3)?, anio: r.get(4)?, revista: r.get(5)?, texto: r.get(6)? })))?.collect();
    v
}

/// Reconoce si una referencia es una obra de la biblioteca: por DOI; si no, por el título (y el año, si lo hay).
struct Propias {
    doi: HashMap<String, usize>,
    titulo: HashMap<String, usize>,
    /// Los mismos títulos sin espacios, los de cinco palabras o más en orden y por cómo empiezan: comparar cada referencia con
    /// todos los títulos tardaba cinco segundos con mil artículos.
    junto: HashMap<String, Vec<(usize, usize)>>,
    largos: BTreeMap<String, usize>,
    empieza: HashMap<Vec<u8>, Vec<(String, usize)>>,
    datos: Vec<(String, Option<i64>)>,
}

/// Bytes por los que se busca un título dentro de una referencia escrita de corrido (con cinco palabras tiene al menos nueve).
const INICIO: usize = 9;

impl Propias {
    fn de(ds: &[Doc]) -> Propias {
        let titulo: HashMap<String, usize> = ds.iter().enumerate().map(|(i, d)| (fusion::norm_titulo(&d.titulo), i)).filter(|(t, _)| t.split(' ').count() >= 3).collect();
        let largos: BTreeMap<String, usize> = titulo.iter().filter(|(t, _)| t.split(' ').count() >= 5).map(|(t, i)| (t.clone(), *i)).collect();
        let mut junto: HashMap<String, Vec<(usize, usize)>> = HashMap::new();
        titulo.iter().for_each(|(t, i)| junto.entry(t.replace(' ', "")).or_default().push((t.len(), *i)));
        let mut empieza: HashMap<Vec<u8>, Vec<(String, usize)>> = HashMap::new();
        largos.iter().for_each(|(t, i)| empieza.entry(t.as_bytes()[..INICIO].to_vec()).or_default().push((t.clone(), *i)));
        Propias { doi: ds.iter().enumerate().filter(|(_, d)| !d.doi.is_empty()).map(|(i, d)| (d.doi.clone(), i)).collect(), titulo, junto, largos, empieza, datos: ds.iter().map(|d| (apellido(&d.autores), d.anio)).collect() }
    }

    fn buscar(&self, r: &Citada) -> Option<usize> {
        if let Some(i) = self.doi.get(&r.doi).filter(|_| !r.doi.is_empty()) {
            return Some(*i);
        }
        let anio_vale = |i: usize| match (self.datos[i].1, r.anio) {
            (Some(a), Some(b)) => (a - b).abs() <= 1,
            _ => true,
        };
        let t = fusion::norm_titulo(&r.titulo);
        if let Some(i) = self.titulo.get(&t).filter(|i| anio_vale(**i)) {
            return Some(*i);
        }
        // las mismas letras con otros espacios («Equations inR»)
        if t.chars().count() >= 25 {
            if let Some((_, i)) = self.junto.get(&t.replace(' ', "")).and_then(|v| v.iter().find(|(largo, i)| anio_vale(*i) && largo.abs_diff(t.len()) < 8)) {
                return Some(*i);
            }
        }
        // subtítulo de más o de menos, o la referencia escrita de corrido; si valen varios, el título más largo
        let corrido = fusion::norm_titulo(&r.texto);
        let mut valen: Vec<(usize, usize)> = vec![];
        for (n, inicio) in corrido.as_bytes().windows(INICIO).enumerate() {
            for (x, i) in self.empieza.get(inicio).into_iter().flatten().filter(|(x, i)| corrido.as_bytes()[n..].starts_with(x.as_bytes()) && anio_vale(*i)) {
                valen.push((x.len(), *i));
            }
        }
        if t.split(' ').count() >= 5 {
            let autor = apellido(&r.autor);
            let suyo = |i: usize| autor.is_empty() || self.datos[i].0.is_empty() || autor == self.datos[i].0;
            let mas_largos = self.largos.range(t.clone()..).take_while(|(x, _)| x.starts_with(&t));
            let mas_cortos = t.char_indices().filter_map(|(n, _)| self.largos.get_key_value(&t[..n]));
            valen.extend(mas_largos.chain(mas_cortos).filter(|(_, i)| anio_vale(**i) && suyo(**i)).map(|(x, i)| (x.len(), *i)));
        }
        valen.into_iter().max_by_key(|(largo, i)| (*largo, std::cmp::Reverse(*i))).map(|(_, i)| i)
    }
}

/// La red de citas y lo que falta.
pub fn red(con: &Connection) -> Res<Red> {
    let ds = documentos(con)?;
    let refs = referencias(con)?;
    let propias = Propias::de(&ds);
    let puesto: HashMap<i64, usize> = ds.iter().enumerate().map(|(i, d)| (d.id, i)).collect();
    let mut enlaces: BTreeSet<(usize, usize)> = BTreeSet::new();
    let mut ajenas: Vec<(usize, &Citada)> = vec![];
    for (doc, r) in &refs {
        let de = puesto[doc];
        match propias.buscar(r) {
            Some(a) if a != de => {
                enlaces.insert((de, a));
            }
            Some(_) => {}
            None => ajenas.push((de, r)),
        }
    }
    let faltan = agrupar(&ajenas, &ds);
    // en el dibujo, solo las obras que citan o son citadas por otra de la biblioteca
    let mut dentro: Vec<usize> = enlaces.iter().flat_map(|(a, b)| [*a, *b]).collect::<BTreeSet<_>>().into_iter().collect();
    dentro.sort_by_key(|i| (ds[*i].anio, ds[*i].id));
    let local: HashMap<usize, usize> = dentro.iter().enumerate().map(|(k, i)| (*i, k)).collect();
    let aristas: Vec<(usize, usize, f64)> = enlaces.iter().map(|(a, b)| (local[a], local[b], 1.0)).collect();
    let mut recibidas = vec![0usize; dentro.len()];
    aristas.iter().for_each(|(_, b, _)| recibidas[*b] += 1);
    let mut de = grupos::comunidades(dentro.len(), &aristas, 0.8);
    grupos::unir_pequenos(&mut de, &aristas, 3);
    let escala = Escala::nueva(&dentro.iter().filter_map(|i| ds[*i].anio).collect::<Vec<_>>());
    let mut nodos: Vec<Nodo> = dentro
        .iter()
        .enumerate()
        .map(|(k, i)| {
            let d = &ds[*i];
            Nodo { id: d.id, titulo: d.titulo.clone(), cita: cita(&d.autores, d.anio, &d.titulo), anio: d.anio, grupo: de[k], x: escala.x(d.anio), r: 5.5 + (recibidas[k] as f64).sqrt() * 3.4, con_texto: d.con_texto, ..Default::default() }
        })
        .collect();
    colocar(&mut nodos, &aristas, true);
    let cuenta = |e: &str| con.query_row("SELECT count(*) FROM ind.referencias_estado e JOIN documentos d ON d.id=e.doc_id AND lower(d.doi)=e.doi WHERE e.estado=?", [e], |r| r.get::<_, i64>(0));
    let con_doi = ds.iter().filter(|d| !d.doi.is_empty()).count();
    let ultima: Option<i64> = con.query_row("SELECT max(fecha) FROM ind.referencias_estado", [], |r| r.get(0)).optional()?.flatten();
    let cobertura = json!({"documentos": ds.len(), "con_doi": con_doi, "con_lista": cuenta("con_lista")?, "sin_lista": cuenta("sin_lista")?, "error": cuenta("error")?, "referencias": refs.len(), "citas_internas": enlaces.len(), "fecha": ultima});
    Ok(Red {
        aristas: enlaces.iter().map(|(a, b)| Arista { a: ds[*a].id, b: ds[*b].id, peso: 1.0 }).collect(),
        nodos,
        faltan,
        cobertura,
        anios: escala.marcas(),
    })
}

/// «Steger et al., 2006»
pub fn cita(autores: &str, anio: Option<i64>, titulo: &str) -> String {
    let r = crate::formatos::Referencia { autores: autores.into(), anio, titulo: titulo.into(), ..Default::default() };
    crate::formatos::cita_corta(&r).trim_start_matches('(').trim_end_matches(')').to_string()
}

/// Años en horizontal. Las décadas con pocas obras se estrechan, para que las recientes no se amontonen.
pub struct Escala {
    anios: Vec<i64>,
}

impl Escala {
    pub fn nueva(v: &[i64]) -> Escala {
        let mut anios = v.to_vec();
        anios.sort();
        Escala { anios }
    }

    pub fn x(&self, anio: Option<i64>) -> f64 {
        let Some(a) = anio else { return 40.0 };
        let (Some(min), Some(max)) = (self.anios.first(), self.anios.last()) else { return ANCHO / 2.0 };
        if min == max {
            return ANCHO / 2.0;
        }
        // mitad por el año, mitad por cuántas obras hay antes
        let lineal = (a - min) as f64 / (max - min) as f64;
        let antes = self.anios.iter().filter(|x| **x < a).count() as f64 / self.anios.len() as f64;
        let ultimo = self.anios.iter().filter(|x| **x < *max).count() as f64 / self.anios.len() as f64;
        70.0 + (lineal * 0.4 + antes / ultimo.max(0.01) * 0.6).min(1.0) * (ANCHO - 140.0)
    }

    pub fn marcas(&self) -> Vec<(i64, f64)> {
        let mut v: Vec<i64> = self.anios.clone();
        v.dedup();
        let mut sal: Vec<(i64, f64)> = vec![];
        for a in v {
            let x = self.x(Some(a));
            if sal.last().is_none_or(|u| x - u.1 > 52.0) {
                sal.push((a, (x * 10.0).round() / 10.0));
            }
        }
        sal
    }
}

/// Junta las referencias que son la misma obra (con DOI, con título o solo con autor y año) y cuenta quién la cita.
fn agrupar(v: &[(usize, &Citada)], ds: &[Doc]) -> Vec<Falta> {
    // el título de una obra con DOI sirve para reconocer sus citas sin DOI
    let mut doi_de: HashMap<String, String> = HashMap::new();
    let mut doi_por_autor: HashMap<(String, i64, String), BTreeSet<String>> = HashMap::new();
    let revista = |r: &Citada| fusion::norm_titulo(&r.revista).split(' ').filter_map(|p| p.chars().next()).collect::<String>();
    for (_, r) in v.iter().filter(|(_, r)| !r.doi.is_empty()) {
        let t = fusion::norm_titulo(&r.titulo);
        if t.split(' ').count() >= 3 {
            doi_de.entry(t).or_insert_with(|| r.doi.clone());
        }
        if let Some(a) = r.anio {
            doi_por_autor.entry((apellido(&r.autor), a, revista(r))).or_default().insert(r.doi.clone());
        }
    }
    let mut m: BTreeMap<String, (BTreeSet<usize>, Vec<&Citada>)> = BTreeMap::new();
    for (de, r) in v {
        let t = fusion::norm_titulo(&r.titulo);
        let clave = if !r.doi.is_empty() {
            r.doi.clone()
        } else if let Some(d) = doi_de.get(&t) {
            d.clone()
        } else if t.split(' ').count() >= 3 {
            format!("t:{t}")
        } else {
            let k = (apellido(&r.autor), r.anio.unwrap_or(0), revista(r));
            match doi_por_autor.get(&k).filter(|s| s.len() == 1 && !k.0.is_empty() && !k.2.is_empty()).and_then(|s| s.first()) {
                Some(d) => d.clone(),
                None => continue, // sin datos para saber qué obra es
            }
        };
        let e = m.entry(clave).or_default();
        e.0.insert(*de);
        e.1.push(r);
    }
    let mut sal: Vec<Falta> = m
        .into_iter()
        // un DOI sin título ni autor suele ser el de la revista entera, o estar mal copiado
        .filter(|(_, (quien, rs))| quien.len() >= 2 && rs.iter().any(|r| !r.titulo.is_empty() || !r.texto.is_empty() || !r.autor.is_empty()))
        .map(|(clave, (quien, rs))| {
            let mejor = |f: fn(&Citada) -> &str| rs.iter().map(|r| f(r)).max_by_key(|s| (s.contains(" et al.") as usize * 100 + s.chars().count()).min(400)).unwrap_or("").to_string();
            let mut anios: BTreeMap<i64, usize> = BTreeMap::new();
            rs.iter().filter_map(|r| r.anio).for_each(|a| *anios.entry(a).or_default() += 1);
            let texto = mejor(|r| &r.texto);
            Falta {
                doi: if clave.starts_with("t:") { String::new() } else { clave },
                titulo: Some(mejor(|r| &r.titulo)).filter(|t| !t.is_empty()).unwrap_or(texto),
                autor: mejor(|r| &r.autor),
                anio: anios.into_iter().max_by_key(|x| x.1).map(|x| x.0),
                revista: mejor(|r| &r.revista),
                veces: quien.len(),
                citada_por: quien.iter().map(|i| ds[*i].id).collect(),
            }
        })
        .collect();
    sal.sort_by(|a, b| b.veces.cmp(&a.veces).then(a.anio.cmp(&b.anio)).then(a.titulo.cmp(&b.titulo)));
    sal
}

#[cfg(test)]
mod pruebas {
    use super::*;

    fn cit(doi: &str, titulo: &str, autor: &str, anio: i64) -> Citada {
        Citada { doi: doi.into(), titulo: titulo.into(), autor: autor.into(), anio: Some(anio), revista: "J Couns Psychol".into(), ..Default::default() }
    }

    /// Las maneras de escribir un título que se dan por buenas, y que mil artículos con miles de referencias no hacen esperar.
    #[test]
    fn reconoce_los_titulos_sin_compararlos_todos() {
        let d = |id: i64, titulo: &str, autor: &str, anio: i64| Doc { id, titulo: titulo.into(), autores: autor.into(), anio: Some(anio), doi: String::new(), con_texto: true };
        let mut ds = vec![
            d(1, "Purpose in life and mortality", "Prueba", 2015),
            d(2, "Purpose in life and mortality among older people", "Prueba", 2015),
            d(3, "Structural equations in R: a gentle introduction for social scientists", "Rey", 2012),
            d(4, "Смысл жизни и благополучие пожилых людей", "Иванов", 2019),
            d(5, "Meaning and ageing", "Corto", 2001),
        ];
        let suelta = |t: &str, anio: i64| Citada { texto: t.into(), anio: Some(anio), ..Default::default() };
        let p = Propias::de(&ds);
        assert_eq!(p.buscar(&cit("", "Purpose in life and mortality", "Prueba", 2016)), Some(0));
        assert_eq!(p.buscar(&cit("", "Purpose in life and mortality among older people: a cohort", "Prueba", 2015)), Some(1), "el más largo de los que valen");
        assert_eq!(p.buscar(&cit("", "Purpose in life and mortality among older people: a cohort", "Otra", 2015)), None, "es de otra persona");
        assert_eq!(p.buscar(&cit("", "Structural equations inR: a gentle introduction for social scientists", "Rey", 2012)), Some(2));
        assert_eq!(p.buscar(&cit("", "Structural equations in R: a gentle introduction", "Rey", 2012)), Some(2));
        assert_eq!(p.buscar(&suelta("Prueba A. Purpose in Life and Mortality Among Older People. J X, 2015;3:1-9", 2015)), Some(1));
        assert_eq!(p.buscar(&suelta("Иванов А. Смысл жизни и благополучие пожилых людей. Журнал, 2019", 2019)), Some(3));
        assert_eq!((p.buscar(&suelta("Prueba A. Purpose in Life and Mortality. J X, 1999", 1999)), p.buscar(&suelta("Corto. Meaning and ageing. 2001", 2001))), (None, None), "otro año, o un título demasiado corto");

        // cuarenta veces más títulos no pueden tardar ni ocho veces más
        ds.extend((0..1600).map(|i| d(100 + i, &format!("Estudio número {i} sobre el sentido de la vida en personas mayores"), "Autora", 2000 + i % 25)));
        let tarda = |ds: &[Doc]| {
            let p = Propias::de(ds);
            let t = std::time::Instant::now();
            for i in 0..3000 {
                assert_eq!(p.buscar(&suelta(&format!("Nadie B. Otra obra {i} que no está en la biblioteca, con su revista y sus páginas. Revista de Prueba, 2010, 12, 34-56"), 2010)), None);
            }
            t.elapsed()
        };
        let (pocos, muchos) = (tarda(&ds[..40]), tarda(&ds));
        assert!(muchos < pocos * 8, "{pocos:?} con 40 títulos y {muchos:?} con {}", ds.len());
    }

    #[test]
    fn red_con_lo_que_falta() {
        let mut con = crate::db::de_prueba("citas");
        for (id, t, doi, a) in [(1, "Purpose in life and mortality among older people", "10.1/A", 2015), (2, "Meaning in life in retirement: a longitudinal study", "10.1/b", 2020), (3, "Validation of the purpose in life test in Spanish", "10.1/c", 2018), (4, "Logotherapy and existential vacuum in the elderly", "", 1990)] {
            con.execute("INSERT INTO documentos(id,titulo,autores,doi,anio,creado,modificado) VALUES (?,?,'Prueba, A.',?,?,0,0)", params![id, t, doi, a]).unwrap();
        }
        let steger = "The meaning in life questionnaire: Assessing the presence of and search for meaning in life";
        guardar(&mut con, 2, "10.1/b", "con_lista", &[cit("10.1/a", "", "Prueba", 2015), cit("10.9/mlq", steger, "Steger", 2006), Citada { texto: "Prueba A. Logotherapy and Existential Vacuum in the Elderly. Rev X, 1990".into(), ..Default::default() }]).unwrap();
        guardar(&mut con, 3, "10.1/c", "con_lista", &[cit("", steger, "MF Steger", 2006), cit("", "Purpose in life and mortality", "Prueba", 2015), cit("10.9/solo", "Citado una vez nada más", "Otro", 2001), Citada { doi: "10.9/(issn)1".into(), ..Default::default() }]).unwrap();
        guardar(&mut con, 1, "10.1/a", "con_lista", &[cit("", "", "Steger", 2006), cit("", "", "Nadie", 1999), Citada { doi: "10.9/(issn)1".into(), ..Default::default() }]).unwrap();
        let r = red(&con).unwrap();
        let e: Vec<(i64, i64)> = r.aristas.iter().map(|a| (a.a, a.b)).collect();
        assert_eq!(e, [(2, 1), (2, 4), (3, 1)]);
        assert_eq!(r.faltan.len(), 1, "{:?}", r.faltan);
        assert_eq!((r.faltan[0].doi.as_str(), r.faltan[0].veces, r.faltan[0].citada_por.clone()), ("10.9/mlq", 3, vec![1, 2, 3]));
        assert_eq!(r.cobertura["con_lista"], 3);
        // de izquierda a derecha, por año
        let x = |id: i64| r.nodos.iter().find(|n| n.id == id).unwrap().x;
        assert!(x(4) < x(1) && x(1) < x(3) && x(3) < x(2));
        // si el documento cambia de DOI, su lista ya no vale
        con.execute("UPDATE documentos SET doi='10.1/otro' WHERE id=2", []).unwrap();
        assert_eq!(red(&con).unwrap().aristas.len(), 1);
        // al añadir la obra, deja de faltar
        con.execute("UPDATE documentos SET doi='10.1/b' WHERE id=2", []).unwrap();
        con.execute("INSERT INTO documentos(id,titulo,autores,doi,anio,creado,modificado) VALUES (5,?,'Steger, M. F.','',2006,0,0)", [steger]).unwrap();
        assert!(red(&con).unwrap().faltan.is_empty());
    }
}
