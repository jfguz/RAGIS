//! Búsqueda híbrida: por palabras (FTS5, bm25) y por significado (vectores, coseno), unidas con Reciprocal Rank
//! Fusion. Si Ollama no responde, sigue funcionando solo por palabras y lo avisa.
use crate::biblioteca::{self, Pasaje};
use crate::estado::App;
use crate::formatos::esc;
use crate::texto;
use crate::util::{log, malo, Res};
use rusqlite::{params, Connection};
use serde::Serialize;
use std::collections::{HashMap, HashSet};
use std::sync::Arc;
use std::time::Duration;

mod articulos;
mod resumenes;
pub use articulos::{por_articulo, por_articulo_y, PorArticulo};

const RRF_K: f64 = 60.0;
const CANDIDATOS: usize = 60;

/// Vectores de todos los pasajes en memoria (normalizados: el coseno es un producto escalar).
pub struct Indice {
    pub modelo: String,
    pub dim: usize,
    ids: Vec<i64>,
    docs: Vec<i64>,
    datos: Vec<f32>,
}

impl Indice {
    pub fn cargar(con: &Connection, modelo: &str) -> rusqlite::Result<Indice> {
        let mut ind = Indice { modelo: modelo.into(), dim: 0, ids: vec![], docs: vec![], datos: vec![] };
        let mut st = con.prepare("SELECT v.pasaje_id, p.doc_id, v.datos FROM ind.vectores v JOIN pasajes p ON p.id=v.pasaje_id JOIN documentos d ON d.id=p.doc_id
             WHERE v.modelo=? AND v.huella=huella(d.titulo, p.seccion, p.texto)")?;
        let mut filas = st.query([modelo])?;
        while let Some(f) = filas.next()? {
            let b = f.get_ref(2)?.as_blob()?;
            let n = b.len() / 4;
            if ind.dim == 0 {
                ind.dim = n;
            }
            if n != ind.dim || n == 0 {
                continue;
            }
            ind.ids.push(f.get(0)?);
            ind.docs.push(f.get(1)?);
            ind.datos.extend(b.as_chunks::<4>().0.iter().map(|c| f32::from_le_bytes([c[0], c[1], c[2], c[3]])));
        }
        Ok(ind)
    }

    pub fn len(&self) -> usize {
        self.ids.len()
    }

    pub fn is_empty(&self) -> bool {
        self.ids.is_empty()
    }

    /// Vector medio (normalizado) de cada documento: sirve para comparar documentos entre sí.
    pub fn centroides(&self) -> Vec<(i64, Vec<f32>)> {
        let mut m: std::collections::BTreeMap<i64, (Vec<f32>, usize)> = Default::default();
        for i in 0..self.ids.len() {
            let e = m.entry(self.docs[i]).or_insert_with(|| (vec![0.0; self.dim], 0));
            for (a, b) in e.0.iter_mut().zip(&self.datos[i * self.dim..(i + 1) * self.dim]) {
                *a += b;
            }
            e.1 += 1;
        }
        m.into_iter()
            .map(|(d, (mut v, _))| {
                normalizar(&mut v);
                (d, v)
            })
            .collect()
    }

    pub fn buscar(&self, q: &[f32], k: usize, filtro: Option<&HashSet<i64>>) -> Vec<(i64, f32)> {
        if self.dim == 0 || q.len() != self.dim {
            return vec![];
        }
        let mut puntos: Vec<(i64, f32)> = (0..self.ids.len())
            .filter(|&i| filtro.map(|f| f.contains(&self.docs[i])).unwrap_or(true))
            .map(|i| (self.ids[i], self.datos[i * self.dim..(i + 1) * self.dim].iter().zip(q).map(|(a, b)| a * b).sum()))
            .collect();
        let k = k.min(puntos.len());
        if k == 0 {
            return vec![];
        }
        puntos.select_nth_unstable_by(k - 1, |a, b| b.1.total_cmp(&a.1));
        puntos.truncate(k);
        puntos.sort_by(|a, b| b.1.total_cmp(&a.1));
        puntos
    }
}

pub fn normalizar(v: &mut [f32]) {
    let n = v.iter().map(|x| x * x).sum::<f32>().sqrt();
    if n > 0.0 {
        v.iter_mut().for_each(|x| *x /= n);
    }
}

pub fn a_bytes(v: &[f32]) -> Vec<u8> {
    v.iter().flat_map(|x| x.to_le_bytes()).collect()
}

#[derive(Serialize, Clone, Debug)]
pub struct Encontrado {
    #[serde(flatten)]
    pub pasaje: Pasaje,
    pub puntuacion: f64,
    /// Puesto en la lista por palabras y en la lista por significado (1 = primero).
    pub por_palabras: Option<usize>,
    pub por_significado: Option<usize>,
    /// Texto escapado con los términos de la consulta en <mark>.
    pub fragmento: String,
}

#[derive(Serialize)]
pub struct Resultado {
    pub encontrados: Vec<Encontrado>,
    /// Mayor parecido (coseno) entre la consulta y un pasaje, si se buscó por significado.
    pub parecido: Option<f32>,
    pub modo: &'static str,
    pub aviso: Option<String>,
    pub milisegundos: u128,
}

fn por_palabras(con: &Connection, consulta: Option<String>, docs: Option<&HashSet<i64>>) -> rusqlite::Result<Vec<i64>> {
    let Some(q) = consulta else { return Ok(vec![]) };
    let filtro = docs
        .map(|d| format!(" AND p.doc_id IN ({})", d.iter().map(|x| x.to_string()).collect::<Vec<_>>().join(",")))
        .unwrap_or_default();
    let mut st = con.prepare(&format!(
        "SELECT p.id FROM pasajes_fts JOIN pasajes p ON p.id=pasajes_fts.rowid WHERE pasajes_fts MATCH ?1{filtro} ORDER BY bm25(pasajes_fts) LIMIT {CANDIDATOS}"
    ))?;
    let filas = st.query_map([q], |r| r.get(0))?;
    filas.collect()
}

pub async fn indice(app: &Arc<App>) -> Res<Arc<Indice>> {
    let modelo = app.cfg().clave_vectores();
    if let Some(i) = app.indice.read().ok().and_then(|g| g.clone()) {
        if i.modelo == modelo {
            return Ok(i);
        }
    }
    let m = modelo.clone();
    let ind = Arc::new(app.bd(move |c| Ok(Indice::cargar(c, &m)?)).await?);
    if let Ok(mut g) = app.indice.write() {
        *g = Some(ind.clone());
    }
    Ok(ind)
}

/// Fusión por puestos: cada lista aporta peso/(60 + puesto).
fn fusionar_con_pesos(listas: &[(&[i64], f64)]) -> Vec<(i64, f64)> {
    let mut puntos: HashMap<i64, f64> = HashMap::new();
    for (lista, peso) in listas {
        for (i, id) in lista.iter().enumerate() {
            *puntos.entry(*id).or_default() += peso / (RRF_K + i as f64 + 1.0);
        }
    }
    let mut v: Vec<(i64, f64)> = puntos.into_iter().collect();
    v.sort_by(|a, b| b.1.total_cmp(&a.1).then(a.0.cmp(&b.0)));
    v
}

/// Peso de las palabras exactas al preguntar. Medido con 30 preguntas: de 0 a 0,15 el dato está entre los 5 primeros en
/// 29; con 0,5, en 28; con 1, en 27. Se deja lo justo para que entre un nombre o una sigla que el significado no ve.
const PESO_EXACTAS: f64 = 0.15;

/// Qué lista por palabras se une a la de significado.
#[derive(Clone, Copy, PartialEq)]
enum Palabras {
    /// Todas las de la consulta: para buscar.
    Todas,
    /// Solo siglas, cifras, nombres propios y lo que va entre comillas: para preguntar. Con todas las palabras la
    /// respuesta correcta baja de puesto (medido: 0,833 → 0,60).
    Exactas,
}

/// Busca `k` pasajes para responder una pregunta; como mucho `por_documento` de cada documento.
pub async fn buscar(app: &Arc<App>, consulta: &str, k: usize, docs: Option<Vec<i64>>, por_documento: usize) -> Res<Resultado> {
    buscar_interno(app, consulta, k, docs, por_documento, Palabras::Exactas).await
}

/// Para buscar un término («Frankl», «PIL-10»): un resultado exacto no puede quedar por debajo de los parecidos.
pub async fn buscar_palabras(app: &Arc<App>, consulta: &str, k: usize, docs: Option<Vec<i64>>, por_documento: usize) -> Res<Resultado> {
    buscar_interno(app, consulta, k, docs, por_documento, Palabras::Todas).await
}

async fn buscar_interno(app: &Arc<App>, consulta: &str, k: usize, docs: Option<Vec<i64>>, por_documento: usize, modo_palabras: Palabras) -> Res<Resultado> {
    let inicio = std::time::Instant::now();
    let consulta = consulta.trim().to_string();
    if consulta.is_empty() {
        return Err(malo("Escribe qué quieres buscar."));
    }
    if consulta.chars().count() > 2000 {
        return Err(malo("La consulta es demasiado larga (máximo 2000 caracteres)."));
    }
    let mut filtro: Option<HashSet<i64>> = docs.filter(|d| !d.is_empty()).map(|d| d.into_iter().collect());
    if filtro.is_none() {
        // lo propio (entrevistas, diarios) no es literatura: solo se busca en ello si se elige expresamente
        filtro = app.bd(|c| Ok(biblioteca::solo_literatura(c)?)).await?;
    }
    let (c2, f2) = (consulta.clone(), filtro.clone());
    let fts = if modo_palabras == Palabras::Todas { texto::consulta_fts(&c2) } else { texto::consulta_exacta(&c2) };
    let mut palabras = app.bd(move |c| Ok(por_palabras(c, fts, f2.as_ref())?)).await?;

    let mut aviso = None;
    let mut significado: Vec<i64> = vec![];
    let mut parecido = None;
    let ind = indice(app).await?;
    if ind.is_empty() {
        let estado = app.estado_vectores.lock().map(|x| x.clone()).unwrap_or_default();
        aviso = Some(match estado.strip_prefix("en espera: ") {
            // Ollama no responde o falta el modelo: decirlo, en vez de prometer vectores que no llegarán
            Some(motivo) => format!("Se busca solo por palabras: ahora no se puede preparar la búsqueda por significado. {motivo}"),
            None => "Se busca solo por palabras: la búsqueda por significado aún se está preparando, con Ollama.".into(),
        });
    } else {
        let ia = app.ia("");
        match tokio::time::timeout(Duration::from_secs(30), ia.vectores(std::slice::from_ref(&consulta))).await {
            Ok(Ok(mut v)) => {
                let mut q = v.remove(0);
                normalizar(&mut q);
                if q.len() != ind.dim {
                    aviso = Some("Se busca solo por palabras: cambió el modelo de búsqueda y tus documentos se están preparando otra vez.".into());
                } else {
                    let umbral = app.cfg().similitud_minima;
                    let cercanos = ind.buscar(&q, CANDIDATOS, filtro.as_ref());
                    parecido = cercanos.first().map(|x| x.1);
                    significado = cercanos.into_iter().filter(|x| x.1 >= umbral).map(|x| x.0).collect();
                }
            }
            Ok(Err(e)) => aviso = Some(format!("Búsqueda solo por palabras: {e}")),
            Err(_) => aviso = Some("Búsqueda solo por palabras: Ollama tardó demasiado en responder.".into()),
        }
    }
    // sin poder buscar por significado, las palabras exactas no bastan: se buscan todas
    if parecido.is_none() && modo_palabras == Palabras::Exactas {
        let (fts, f2) = (texto::consulta_fts(&consulta), filtro.clone());
        palabras = app.bd(move |c| Ok(por_palabras(c, fts, f2.as_ref())?)).await?;
    }
    let modo = if significado.is_empty() { "palabras" } else { "híbrida" };
    let peso = if modo_palabras == Palabras::Todas { 1.0 } else { PESO_EXACTAS };
    let fusion = fusionar_con_pesos(&[(&palabras, peso), (&significado, 1.0)]);
    let ids: Vec<i64> = fusion.iter().map(|x| x.0).collect();
    let pasajes = app.bd(move |c| Ok(biblioteca::pasajes_por_id(c, &ids)?)).await?;
    let puntos: HashMap<i64, f64> = fusion.into_iter().collect();
    let terminos = texto::terminos(&consulta);
    let mut por_doc: HashMap<i64, usize> = HashMap::new();
    let mut encontrados = Vec::new();
    // si los tres primeros son del mismo documento, la pregunta es sobre ese: no se le pone límite
    let duenno = pasajes.first().map(|p| p.doc_id).filter(|d| modo_palabras == Palabras::Exactas && pasajes.len() >= 3 && pasajes[..3].iter().all(|p| p.doc_id == *d));
    let mut resumenes = resumenes::Resumenes::default();
    for p in pasajes {
        if modo_palabras == Palabras::Exactas && resumenes.repite(&p) {
            continue;
        }
        let n = por_doc.entry(p.doc_id).or_default();
        if *n >= por_documento.max(1) && duenno != Some(p.doc_id) {
            continue;
        }
        *n += 1;
        encontrados.push(Encontrado {
            puntuacion: (puntos.get(&p.id).copied().unwrap_or(0.0) * 1e4).round() / 1e4,
            por_palabras: palabras.iter().position(|x| *x == p.id).map(|i| i + 1),
            por_significado: significado.iter().position(|x| *x == p.id).map(|i| i + 1),
            fragmento: resaltar(&p.texto, &terminos),
            pasaje: p,
        });
        if encontrados.len() >= k {
            break;
        }
    }
    Ok(Resultado { encontrados, parecido, modo, aviso, milisegundos: inicio.elapsed().as_millis() })
}

/// Escapa el texto y marca las palabras que empiezan por un término de la consulta (sin acentos).
pub fn resaltar(t: &str, terminos: &[String]) -> String {
    let mut sal = String::with_capacity(t.len() + 64);
    let mut palabra = String::new();
    let volcar = |palabra: &mut String, sal: &mut String| {
        if palabra.is_empty() {
            return;
        }
        let n = texto::normalizar(palabra);
        if terminos.iter().any(|x| n.starts_with(x.as_str())) {
            sal.push_str(&format!("<mark>{}</mark>", esc(palabra)));
        } else {
            sal.push_str(&esc(palabra));
        }
        palabra.clear();
    };
    for c in t.chars() {
        if c.is_alphanumeric() {
            palabra.push(c);
        } else {
            volcar(&mut palabra, &mut sal);
            sal.push_str(&esc(&c.to_string()));
        }
    }
    volcar(&mut palabra, &mut sal);
    sal
}

pub fn pendientes(con: &Connection, modelo: &str) -> rusqlite::Result<i64> {
    con.query_row(
        "SELECT count(*) FROM pasajes p JOIN documentos d ON d.id=p.doc_id LEFT JOIN ind.vectores v ON v.pasaje_id=p.id AND v.modelo=?
         WHERE v.pasaje_id IS NULL OR v.huella<>huella(d.titulo, p.seccion, p.texto)",
        [modelo],
        |r| r.get(0),
    )
}

/// Genera en segundo plano los vectores que faltan (lotes de 32). Si Ollama falla, espera y reintenta.
pub async fn trabajador_vectores(app: Arc<App>) {
    let mut hechos_desde_indice = 0usize;
    loop {
        let cfg = app.cfg();
        let modelo = cfg.clave_vectores();
        let con_contexto = cfg.contexto_en_vectores;
        let m = modelo.clone();
        let lote = app
            .bd(move |c| {
                let mut st = c.prepare(
                    "SELECT p.id, p.texto, d.titulo, p.seccion, huella(d.titulo, p.seccion, p.texto) FROM pasajes p JOIN documentos d ON d.id=p.doc_id
                     LEFT JOIN ind.vectores v ON v.pasaje_id=p.id AND v.modelo=?1
                     WHERE v.pasaje_id IS NULL OR v.huella<>huella(d.titulo, p.seccion, p.texto) ORDER BY p.id LIMIT 32",
                )?;
                let filas = st.query_map([&m], |r| {
                    let texto: String = r.get(1)?;
                    let texto = if con_contexto {
                        // título y sección delante: el pasaje suelto a menudo no dice de qué estudio habla
                        format!("{}\n{}\n{}", r.get::<_, String>(2)?, r.get::<_, String>(3)?, texto)
                    } else {
                        texto
                    };
                    Ok((r.get::<_, i64>(0)?, texto, r.get::<_, i64>(4)?))
                })?;
                Ok(filas.collect::<Result<Vec<_>, _>>()?)
            })
            .await;
        let espera = match lote {
            Ok(l) if l.is_empty() => {
                if hechos_desde_indice > 0 {
                    app.invalidar_indice();
                    hechos_desde_indice = 0;
                }
                app.fijar_estado_vectores("al día");
                // vectores de pasajes que ya no existen
                let _ = app.bd(|c| Ok(c.execute("DELETE FROM ind.vectores WHERE pasaje_id NOT IN (SELECT id FROM pasajes)", [])?)).await;
                Duration::from_secs(600)
            }
            Ok(l) => {
                let textos: Vec<String> = l.iter().map(|x| x.1.clone()).collect();
                match app.ia("").vectores(&textos).await {
                    Ok(vs) => {
                        let filas: Vec<(i64, i64, Vec<u8>)> = l
                            .iter()
                            .zip(vs)
                            .map(|((id, _, huella), mut v)| {
                                normalizar(&mut v);
                                (*id, *huella, a_bytes(&v))
                            })
                            .collect();
                        let m = modelo.clone();
                        let guardado = app
                            .bd(move |c| {
                                let tx = c.transaction()?;
                                {
                                    let mut st = tx.prepare("INSERT OR REPLACE INTO ind.vectores(pasaje_id, modelo, huella, datos) VALUES (?,?,?,?)")?;
                                    for (id, huella, b) in &filas {
                                        st.execute(params![id, m, huella, b])?;
                                    }
                                }
                                tx.commit()?;
                                Ok(pendientes(c, &m)?)
                            })
                            .await;
                        match guardado {
                            Ok(quedan) => {
                                hechos_desde_indice += l.len();
                                // el índice en memoria se rehace cada ~250 pasajes y al terminar
                                if hechos_desde_indice >= 256 || quedan == 0 {
                                    app.invalidar_indice();
                                    hechos_desde_indice = 0;
                                }
                                app.fijar_estado_vectores(format!("generando: faltan {quedan}"));
                                Duration::ZERO
                            }
                            Err(e) => {
                                log("ERROR", &format!("Vectores: {}", e.1));
                                Duration::from_secs(30)
                            }
                        }
                    }
                    Err(e) => {
                        app.fijar_estado_vectores(format!("en espera: {e}"));
                        Duration::from_secs(60)
                    }
                }
            }
            Err(e) => {
                log("ERROR", &format!("Vectores: {}", e.1));
                Duration::from_secs(30)
            }
        };
        if !espera.is_zero() {
            tokio::select! {
                _ = app.hay_vectores_pendientes.notified() => {}
                _ = tokio::time::sleep(espera) => {}
            }
        }
    }
}

#[cfg(test)]
mod pruebas {
    use super::*;

    #[test]
    fn fusion_y_resaltado() {
        let f = fusionar_con_pesos(&[(&[1, 2, 3], 1.0), (&[3, 4], 1.0)]);
        assert_eq!(f[0].0, 3); // aparece en las dos listas
        assert_eq!(f.len(), 4);
        assert_eq!(resaltar("El Sentído <de> vida", &["sentido".into()]), "El <mark>Sentído</mark> &lt;de&gt; vida");
    }

    #[test]
    fn indice_coseno() {
        let dir = std::env::temp_dir().join(format!("rr-ind-{}", crate::util::unico()));
        std::fs::create_dir_all(&dir).unwrap();
        let ruta = dir.join("ragis.sqlite");
        crate::db::preparar(&ruta).unwrap();
        let con = crate::db::abrir(&ruta).unwrap();
        con.execute_batch("INSERT INTO documentos(id,titulo,creado,modificado) VALUES (1,'a',0,0),(2,'b',0,0);
            INSERT INTO pasajes(id,doc_id,orden,texto) VALUES (10,1,0,'x'),(20,2,0,'y');").unwrap();
        for (id, v) in [(10, [1.0f32, 0.0]), (20, [0.6, 0.8])] {
            con.execute("INSERT INTO ind.vectores SELECT ?1, 'm', huella(d.titulo, p.seccion, p.texto), ?2 FROM pasajes p JOIN documentos d ON d.id=p.doc_id WHERE p.id=?1", params![id, a_bytes(&v)]).unwrap();
        }
        let ind = Indice::cargar(&con, "m").unwrap();
        assert_eq!((ind.len(), ind.dim), (2, 2));
        assert_eq!(ind.buscar(&[0.0, 1.0], 5, None)[0].0, 20);
        let solo1: HashSet<i64> = [1].into();
        assert_eq!(ind.buscar(&[0.0, 1.0], 5, Some(&solo1)), vec![(10, 0.0)]);
        assert_eq!(Indice::cargar(&con, "otro").unwrap().len(), 0);
        // si cambia el texto (o el título del documento), su vector ya no vale y vuelve a estar pendiente
        assert_eq!(pendientes(&con, "m").unwrap(), 0);
        con.execute("UPDATE pasajes SET texto='z' WHERE id=10", []).unwrap();
        assert_eq!((pendientes(&con, "m").unwrap(), Indice::cargar(&con, "m").unwrap().len()), (1, 1));
    }
}
