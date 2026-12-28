//! Las ideas de cada artículo: qué se propone, qué entiende por cada concepto, cómo lo estudia, qué encuentra (con sus cifras),
//! qué límites reconoce y qué implica. Cada una va atada a una frase literal con su página. Sin frase, no se guarda.
use crate::biblioteca::{self, Pasaje};
use crate::estado::App;
use crate::ia::Ia;
use crate::matriz::literal;
use crate::util::{ahora, malo, no_existe, Res};
use crate::{busqueda, texto};
use rusqlite::{params, Connection};
use serde::Serialize;
use serde_json::{json, Value};
use std::sync::{Arc, OnceLock};

pub const TIPOS: [&str; 7] = ["objetivo", "concepto", "metodo", "hallazgo", "limite", "implicacion", "antecedente"];
/// Cuánto texto lee el modelo cada vez.
const TROZO: usize = 5200;
/// Dos ideas del mismo artículo más parecidas que esto dicen lo mismo.
const REPETIDA: f32 = 0.9;
/// Por debajo, la idea se aparta demasiado de su frase y la persona debe mirarla.
const LEJOS: f32 = 0.55;

#[derive(Serialize, Debug, Clone, Default)]
pub struct Idea {
    pub id: i64,
    pub doc_id: i64,
    pub tipo: String,
    pub idea: String,
    pub cita: String,
    pub pagina: Option<i64>,
    pub seccion: String,
    pub estado: String,
    pub modelo: String,
    pub creada: i64,
    /// «Steger et al., 2006»
    pub fuente: String,
    pub titulo: String,
    pub doi: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub parecido: Option<f32>,
}

const SISTEMA: &str = "Eres quien documenta artículos científicos para una revisión. Recibes frases numeradas de UN artículo. Saca las ideas propias de este artículo que alguien necesitaría para citarlo bien, y di qué frase sostiene cada una.
Tipos:
- objetivo: qué se propuso o qué hipótesis planteó este estudio.
- concepto: cómo define un concepto o qué teoría toma como base.
- metodo: diseño, participantes con su número, instrumentos o análisis.
- hallazgo: un resultado de este estudio, con su dirección y sus cifras.
- limite: una limitación que reconocen quienes lo firman.
- implicacion: qué recomiendan o qué consecuencia sacan.
- antecedente: lo que encontraron OTROS estudios, según este artículo. Nómbralos: «Según Hill et al. (2014), …» o «Otros estudios…».
Reglas:
1. «frase» es el número de la frase que dice esa idea por sí sola.
2. «idea» se entiende sin leer el artículo: di quién, qué y cuánto, con las cifras de la frase. Una sola idea en cada una. Nada que la frase no diga.
3. Un resultado con la cita de otros autores entre paréntesis es un antecedente, no un hallazgo de este estudio.
4. Entre 0 y 6 ideas, las más importantes. Si no hay ninguna (datos de contacto, tablas sueltas, bibliografía), devuelve una lista vacía.";

const LIMITES: &str = "Estas frases cuentan las limitaciones del estudio: saca solo eso, una idea de tipo «limite» por cada limitación.";

/// Las frases en que el artículo reconoce sus límites y las que siguen. Entre tantos resultados el modelo se las saltaba: 38 ideas y ninguna limitación.
fn limites(fs: &[Frase]) -> &[Frase] {
    let dice = |f: &Frase| {
        let t = texto::normalizar(&f.texto);
        ["limitaciones de est", "limitaciones del", "limitacion", "limitations", "limitation of", "limitacoes"].iter().any(|x| t.contains(x)) && ["Discusión", "Conclusiones", "Resumen", ""].contains(&f.seccion.as_str())
    };
    fs.iter().position(dice).map_or(&[], |i| &fs[i..(i + 6).min(fs.len())])
}

/// Una frase del artículo con su sitio.
#[derive(Clone, Default)]
struct Frase {
    texto: String,
    pagina: Option<i64>,
    seccion: String,
    /// Pasaje y lugar dentro de él: dos frases seguidas se pueden citar juntas.
    sitio: (i64, usize),
}

/// Las frases del artículo en trozos que el modelo lee de una vez. Las tablas y los renglones sueltos no cuentan.
fn trozos(ps: &[Pasaje]) -> Vec<Vec<Frase>> {
    let mut v: Vec<Vec<Frase>> = vec![];
    let mut largo = TROZO;
    for p in ps.iter().filter(|p| !texto::seccion_excluida(&p.seccion) && !p.texto.contains("|---")) {
        let fs: Vec<(usize, String)> = texto::frases(&p.texto).into_iter().enumerate().filter(|(_, f)| (5..=120).contains(&f.split_whitespace().count()) && !f.contains('|')).collect();
        let n: usize = fs.iter().map(|f| f.1.chars().count()).sum();
        if n == 0 {
            continue;
        }
        if largo + n > TROZO {
            v.push(vec![]);
            largo = 0;
        }
        largo += n;
        if let Some(u) = v.last_mut() {
            u.extend(fs.into_iter().map(|(i, t)| Frase { pagina: p.pagina_de(&t), texto: t, seccion: texto::sin_marcas(&p.seccion), sitio: (p.id, i) }));
        }
    }
    v
}

/// Las cifras de una idea, tal como se comparan: «950», «.31» (también si pone 0,31), «50».
fn cifras(t: &str) -> Vec<String> {
    t.split(|c: char| !(c.is_ascii_digit() || matches!(c, '.' | ',')))
        .map(|x| x.trim_end_matches(['.', ',']).replace(',', "."))
        .filter(|x| x.chars().any(|c| c.is_ascii_digit()))
        .map(|x| x.trim_start_matches('0').to_string())
        .filter(|x| !x.is_empty())
        .collect()
}

/// ¿Trae la idea alguna cifra que su frase no tiene?
fn inventa_cifras(idea: &str, cita: &str) -> bool {
    let hay = cifras(cita);
    cifras(idea).iter().any(|c| !hay.contains(c))
}

/// ¿Da la idea por seguro lo que su frase deja en duda? («may reduce» → «reduce»; «is unlikely to be» → «no es»).
fn pierde_la_duda(idea: &str, cita: &str) -> bool {
    static DUDA: OnceLock<regex::Regex> = OnceLock::new();
    static LA_DICE: OnceLock<regex::Regex> = OnceLock::new();
    let duda = DUDA.get_or_init(|| regex::Regex::new(r"\b(may|might|unlikely|likely|perhaps|podrian?|quizas?|tal vez|improbables?|(poco|muy) probables?|talvez|poderiam?|provavel(mente)?)\b").expect("patrón"));
    let la_dice = LA_DICE.get_or_init(|| regex::Regex::new(r"\b(may|might|could|can|(un)?likely|perhaps|possibl[ey]|suggest\w*|seems?|appears?|podrian?|pued[ae]n?|quizas?|tal vez|(im)?probables?|probablemente|posibles?|posiblemente|sugier[ae]n?|sugirio|sugirieron|parecen?|teoriza\w*)\b").expect("patrón"));
    duda.is_match(&texto::normalizar(cita)) && !la_dice.is_match(&texto::normalizar(idea))
}

fn estado_de(idea: &str, cita: &str) -> String {
    if inventa_cifras(idea, cita) || pierde_la_duda(idea, cita) { "revisar" } else { "propuesta" }.into()
}

/// El tipo que de verdad le toca. Lo que se cuenta en la introducción, o con la cita de otros y sin hablar de este estudio, no
/// es un hallazgo de este artículo: quien lo use tiene que ir a la fuente original.
fn tipo_real(tipo: &str, f: &Frase) -> &'static str {
    static CITA: OnceLock<regex::Regex> = OnceLock::new();
    static PROPIO: OnceLock<regex::Regex> = OnceLock::new();
    static HIPOTESIS: OnceLock<regex::Regex> = OnceLock::new();
    static CIFRA: OnceLock<regex::Regex> = OnceLock::new();
    let hay = |celda: &'static OnceLock<regex::Regex>, p: &str, t: &str| celda.get_or_init(|| regex::Regex::new(p).expect("patrón")).is_match(t);
    let (s, n) = (texto::normalizar(&f.seccion), texto::normalizar(&f.texto));
    if ["concepto", "metodo"].contains(&tipo) && hay(&HIPOTESIS, r"\b(hipotesis|hypothes\w+|se anticipa|we expected|se espera(ba)? (que|encontrar))\b", &n) {
        return "objetivo";
    }
    if ["hallazgo", "metodo", "limite"].contains(&tipo) {
        let propio = hay(&PROPIO, r"\b(este (estudio|trabajo|articulo)|esta (investigacion|muestra|revision)|(el|la) presente (estudio|trabajo|investigacion)|nuestr[oa]s?|(our|this|the present|the current) (study|results|findings|sample|work|data|review)|our|we|los resultados (difieren|coinciden|sugieren|muestran))\b", &n);
        let introduccion = ["introduc", "background", "antecedentes", "marco teorico", "theoretical", "revision de la literatura", "literature review", "estado del arte"].iter().any(|x| s.contains(x));
        // un índice o una prueba con la cita de quien fijó el criterio («α = .82 (Nunnally, 1978)») es un resultado propio
        let resultado = ["result", "hallazgos", "findings"].iter().any(|x| s.contains(x)) || (!introduccion && hay(&CIFRA, r"\b(p|r|t|f|z|kmo|cfi|rmsea|hr|or|alpha|alfa|omega)\b ?(\(\d[^)]*\) ?)?(was|fue de|fue|de)? ?[=<>.]+ ?\.?\d", &n));
        let de_otros = !resultado && hay(&CITA, r"\(([^()]*[a-z][^()]*,? )?(19|20)\d{2}[a-z]?(;[^()]*)?\)|\bet al\b", &n);
        if !propio && (introduccion || (de_otros && !s.contains("metod") && !s.contains("method"))) {
            return "antecedente";
        }
    }
    TIPOS.into_iter().find(|t| *t == tipo).unwrap_or("antecedente")
}

/// Lo que propone el modelo para un trozo, ya con su frase. Un número que no existe se descarta.
fn comprobar(v: &Value, fs: &[Frase]) -> Vec<Idea> {
    let mut sal: Vec<Idea> = vec![];
    for x in v["ideas"].as_array().into_iter().flatten() {
        let (tipo, idea) = (x["tipo"].as_str().unwrap_or("").to_string(), x["idea"].as_str().unwrap_or("").trim().to_string());
        let Some(f) = x["frase"].as_u64().and_then(|n| fs.get((n as usize).wrapping_sub(1))) else { continue };
        if !TIPOS.contains(&tipo.as_str()) || idea.chars().count() < 15 || sal.iter().any(|y| y.cita == f.texto && y.tipo == tipo) {
            continue;
        }
        let tipo = tipo_real(&tipo, f).to_string();
        let estado = estado_de(&idea, &f.texto);
        sal.push(Idea { tipo, idea, cita: f.texto.clone(), pagina: f.pagina, seccion: f.seccion.clone(), estado, ..Default::default() });
    }
    sal
}

/// El modelo a veces da el número de la frase de al lado. Se queda con la vecina que de verdad dice la idea; y si las
/// cifras están repartidas entre dos frases seguidas, cita las dos.
async fn afinar(ia: &Ia, v: Vec<Idea>, fs: &[Frase]) -> Result<Vec<Idea>, String> {
    let cerca: Vec<Vec<usize>> = v.iter().map(|x| fs.iter().position(|f| f.texto == x.cita).map(|i| (i.saturating_sub(2)..(i + 3).min(fs.len())).collect()).unwrap_or_default()).collect();
    let textos: Vec<String> = v.iter().map(|x| x.idea.clone()).chain(cerca.iter().flatten().map(|i| fs[*i].texto.clone())).collect();
    if textos.is_empty() {
        return Ok(v);
    }
    let mut vs = ia.vectores(&textos).await?;
    vs.iter_mut().for_each(|x| busqueda::normalizar(x));
    let mut k = v.len();
    Ok(v.into_iter()
        .enumerate()
        .map(|(j, mut x)| {
            let c = &cerca[j];
            let p: Vec<f32> = c.iter().enumerate().map(|(n, _)| vs[j].iter().zip(&vs[k + n]).map(|(a, b)| a * b).sum()).collect();
            k += c.len();
            let Some(suya) = c.iter().position(|i| fs[*i].texto == x.cita) else { return x };
            // cuántas cifras de la idea faltan en un texto
            let faltan = |t: &str| cifras(&x.idea).iter().filter(|z| !cifras(t).contains(z)).count();
            let mejor = (0..c.len()).filter(|n| p[*n] > p[suya] + 0.06 && faltan(&fs[c[*n]].texto) <= faltan(&x.cita)).max_by(|a, b| p[*a].total_cmp(&p[*b])).unwrap_or(suya);
            let f = &fs[c[mejor]];
            (x.cita, x.pagina, x.seccion) = (f.texto.clone(), f.pagina, f.seccion.clone());
            if inventa_cifras(&x.idea, &f.texto) {
                let pareja = [c[mejor].checked_sub(1).map(|a| (a, c[mejor])), Some((c[mejor], c[mejor] + 1))].into_iter().flatten().filter(|(a, b)| *b < fs.len() && fs[*a].sitio.0 == fs[*b].sitio.0 && fs[*a].sitio.1 + 1 == fs[*b].sitio.1).map(|(a, b)| format!("{} {}", fs[a].texto, fs[b].texto)).find(|t| !inventa_cifras(&x.idea, t));
                if let Some(t) = pareja {
                    x.cita = t;
                }
            }
            x.tipo = tipo_real(&x.tipo, f).into();
            x.estado = estado_de(&x.idea, &x.cita);
            x
        })
        .collect())
}

/// Quita las que repiten otra y aparta las que se alejan de su frase.
async fn depurar(ia: &Ia, v: Vec<Idea>) -> Result<Vec<Idea>, String> {
    if v.is_empty() {
        return Ok(v);
    }
    let textos: Vec<String> = v.iter().map(|x| x.idea.clone()).chain(v.iter().map(|x| x.cita.clone())).collect();
    let mut vs = ia.vectores(&textos).await?;
    vs.iter_mut().for_each(|x| busqueda::normalizar(x));
    let n = v.len();
    let punto = |a: usize, b: usize| vs[a].iter().zip(&vs[b]).map(|(x, y)| x * y).sum::<f32>();
    let mut quedan: Vec<usize> = vec![];
    let mut sal: Vec<Idea> = vec![];
    for (i, mut x) in v.into_iter().enumerate() {
        // el resumen, los resultados y la discusión repiten lo mismo: se queda la que da más cifras
        if let Some(k) = quedan.iter().zip(&sal).position(|(j, y)| y.tipo == x.tipo && punto(i, *j) > REPETIDA) {
            if cifras(&x.idea).len() > cifras(&sal[k].idea).len() && x.estado == "propuesta" {
                (quedan[k], sal[k]) = (i, x);
            }
            continue;
        }
        if punto(i, n + i) < LEJOS {
            x.estado = "revisar".into();
        }
        quedan.push(i);
        sal.push(x);
    }
    Ok(sal)
}

/// Lee un artículo entero y guarda sus ideas. Las que la persona ya aceptó o descartó se respetan.
pub async fn sacar(app: &Arc<App>, doc: i64, ingles: bool, parar: &(dyn Fn() -> bool + Sync), avanzar: &(dyn Fn(usize, usize) + Sync)) -> Result<usize, String> {
    let ia = app.ia("Sacar las ideas de cada artículo con su frase");
    let ps = app.bd(move |c| Ok(biblioteca::pasajes_de(c, doc)?)).await.map_err(|e| e.1)?;
    let partes = trozos(&ps);
    if partes.is_empty() {
        return Err("Este documento no tiene texto que leer.".into());
    }
    let forma = json!({"type": "object", "required": ["ideas"], "properties": {"ideas": {"type": "array", "maxItems": 6, "items": {"type": "object",
        "required": ["frase", "tipo", "idea"], "properties": {"frase": {"type": "integer"}, "tipo": {"type": "string", "enum": TIPOS}, "idea": {"type": "string"}}}}}});
    let sistema = format!("{SISTEMA}\nEscribe «idea» en {}.", if ingles { "inglés" } else { "español" });
    let mut halladas = vec![];
    for (i, parte) in partes.iter().enumerate() {
        if parar() {
            return Err("Se canceló antes de terminar el artículo.".into());
        }
        avanzar(i, partes.len());
        let texto: String = parte.iter().enumerate().map(|(k, f)| format!("[{}] {}\n", k + 1, f.texto)).collect();
        crate::tareas::fase("leer");
        match ia.json_con_forma(&sistema, &texto, 900, forma.clone()).await {
            Ok(v) => {
                crate::tareas::fase("comprobar");
                halladas.extend(afinar(&ia, comprobar(&v, parte), parte).await?)
            }
            Err(e) if e == crate::ia::SIN_FORMATO => continue,
            Err(e) => return Err(e),
        }
        let suyos = limites(parte);
        if !suyos.is_empty() && halladas.iter().all(|x: &Idea| x.tipo != "limite" || suyos.iter().all(|f| !x.cita.contains(&f.texto))) {
            let texto: String = suyos.iter().enumerate().map(|(k, f)| format!("[{}] {}\n", k + 1, f.texto)).collect();
            if let Ok(v) = ia.json_con_forma(&format!("{sistema}\n{LIMITES}"), &texto, 600, forma.clone()).await {
                halladas.extend(afinar(&ia, comprobar(&v, suyos), suyos).await?.into_iter().filter(|x| x.tipo == "limite"));
            }
        }
    }
    let v = depurar(&ia, halladas).await?;
    let modelo = app.cfg().destino().1;
    let n = app
        .bd(move |c| {
            let tx = c.transaction()?;
            tx.execute("DELETE FROM ideas WHERE doc_id=? AND estado IN ('propuesta','revisar') AND modelo<>''", [doc])?;
            let ya: Vec<String> = tx.prepare("SELECT cita FROM ideas WHERE doc_id=?")?.query_map([doc], |r| r.get(0))?.collect::<Result<_, _>>()?;
            let mut n = 0;
            for x in v.iter().filter(|x| !ya.contains(&x.cita)) {
                tx.execute("INSERT INTO ideas(doc_id, tipo, idea, cita, pagina, seccion, estado, modelo, creada) VALUES (?,?,?,?,?,?,?,?,?)", params![doc, x.tipo, x.idea, x.cita, x.pagina, x.seccion, x.estado, modelo, ahora()])?;
                n += 1;
            }
            tx.commit()?;
            Ok(n)
        })
        .await
        .map_err(|e| e.1)?;
    Ok(n)
}

// ---------------------------------------------------------------- lo guardado

const COLUMNAS: &str = "i.id, i.doc_id, i.tipo, i.idea, i.cita, i.pagina, i.seccion, i.estado, i.modelo, i.creada, firma(d.autores, d.clase, d.libro), d.anio, d.titulo, d.doi";

fn fila(r: &rusqlite::Row) -> rusqlite::Result<Idea> {
    let titulo: String = r.get(12)?;
    Ok(Idea {
        id: r.get(0)?,
        doc_id: r.get(1)?,
        tipo: r.get(2)?,
        idea: r.get(3)?,
        cita: r.get(4)?,
        pagina: r.get(5)?,
        seccion: r.get(6)?,
        estado: r.get(7)?,
        modelo: r.get(8)?,
        creada: r.get(9)?,
        fuente: crate::mapa::citas::cita(&r.get::<_, String>(10)?, r.get(11)?, &titulo),
        titulo,
        doi: r.get(13)?,
        parecido: None,
    })
}

/// Las ideas de un documento, o las de todos. Las descartadas solo si se piden.
pub fn listar(con: &Connection, doc: Option<i64>, descartadas: bool) -> rusqlite::Result<Vec<Idea>> {
    con.prepare(&format!("SELECT {COLUMNAS} FROM ideas i JOIN documentos d ON d.id=i.doc_id WHERE (?1 IS NULL OR i.doc_id=?1) AND (?2 OR i.estado<>'descartada') ORDER BY d.titulo COLLATE ES, i.doc_id, i.id"))?
        .query_map(params![doc, descartadas], fila)?
        .collect()
}

pub fn una(con: &Connection, id: i64) -> Res<Idea> {
    con.query_row(&format!("SELECT {COLUMNAS} FROM ideas i JOIN documentos d ON d.id=i.doc_id WHERE i.id=?"), [id], fila).map_err(|_| no_existe("No existe esa idea."))
}

/// Cambia el texto, el tipo o el estado. La frase literal y su página no se tocan.
pub fn editar(con: &Connection, id: i64, cambios: &Value) -> Res<Idea> {
    let mut x = una(con, id)?;
    if let Some(t) = cambios["idea"].as_str() {
        if t.trim().is_empty() || t.chars().count() > 4000 {
            return Err(malo("Escribe la idea (como mucho 4000 caracteres)."));
        }
        x.idea = t.trim().into();
        x.estado = "aceptada".into();
    }
    if let Some(t) = cambios["tipo"].as_str() {
        if !TIPOS.contains(&t) {
            return Err(malo("Ese tipo de idea no existe."));
        }
        x.tipo = t.into();
    }
    if let Some(t) = cambios["estado"].as_str() {
        // «revisar» solo se pide al deshacer: vuelve a estar por comparar con su frase
        if !["propuesta", "revisar", "aceptada", "descartada"].contains(&t) {
            return Err(malo("Ese estado no existe."));
        }
        x.estado = t.into();
    }
    con.execute("UPDATE ideas SET idea=?, tipo=?, estado=? WHERE id=?", params![x.idea, x.tipo, x.estado, id])?;
    Ok(x)
}

/// Una idea escrita por la persona sobre una frase del documento. La frase tiene que estar en el texto.
pub fn anadir(con: &Connection, doc: i64, tipo: &str, idea: &str, cita: &str) -> Res<i64> {
    if !TIPOS.contains(&tipo) || idea.trim().is_empty() {
        return Err(malo("Escribe la idea y elige su tipo."));
    }
    let ps = biblioteca::pasajes_de(con, doc)?;
    let p = ps.iter().find(|p| literal(cita, &p.texto)).ok_or_else(|| malo("Esa frase no está en el texto del documento. Cópiala tal cual."))?;
    con.execute("INSERT INTO ideas(doc_id, tipo, idea, cita, pagina, seccion, estado, creada) VALUES (?,?,?,?,?,?,'aceptada',?)", params![doc, tipo, idea.trim(), cita.trim(), p.pagina_de(cita), p.seccion, ahora()])?;
    Ok(con.last_insert_rowid())
}

/// Cuántas ideas tiene cada documento y a cuáles les faltan.
pub fn resumen(con: &Connection) -> rusqlite::Result<Value> {
    let n = |sql: &str| con.query_row(sql, [], |r| r.get::<_, i64>(0));
    Ok(json!({
        "ideas": n("SELECT count(*) FROM ideas WHERE estado<>'descartada'")?,
        "aceptadas": n("SELECT count(*) FROM ideas WHERE estado='aceptada'")?,
        "documentos": n("SELECT count(DISTINCT doc_id) FROM ideas")?,
        "sin_leer": n("SELECT count(*) FROM documentos d WHERE d.tipo='texto' AND d.propio=0 AND NOT EXISTS (SELECT 1 FROM ideas i WHERE i.doc_id=d.id)")?,
    }))
}

/// Las ideas que hablan de `q`, por significado y por palabras. Los vectores que falten se calculan y se guardan.
pub async fn buscar(app: &Arc<App>, q: &str, cuantas: usize) -> Res<Vec<Idea>> {
    let ia = app.ia("Sacar las ideas de cada artículo con su frase");
    let modelo = app.cfg().modelo_vectores;
    let m = modelo.clone();
    let faltan: Vec<(i64, String)> = app
        .bd(move |c| {
            let v = c
                .prepare("SELECT i.id, i.idea || ' ' || i.cita, v.huella, v.modelo FROM ideas i LEFT JOIN ind.vectores_ideas v ON v.idea_id=i.id WHERE i.estado<>'descartada'")?
                .query_map([], |r| Ok((r.get::<_, i64>(0)?, r.get::<_, String>(1)?, r.get::<_, Option<i64>>(2)?, r.get::<_, Option<String>>(3)?)))?
                .collect::<Result<Vec<_>, _>>()?;
            Ok(v.into_iter().filter(|(_, t, h, mo)| *h != Some(crate::db::huella(&[t])) || mo.as_deref() != Some(m.as_str())).map(|(i, t, ..)| (i, t)).collect())
        })
        .await?;
    for grupo in faltan.chunks(64) {
        let vs = ia.vectores(&grupo.iter().map(|x| x.1.clone()).collect::<Vec<_>>()).await.map_err(malo)?;
        let filas: Vec<(i64, i64, Vec<u8>)> = grupo
            .iter()
            .zip(vs)
            .map(|((i, t), mut v)| {
                busqueda::normalizar(&mut v);
                (*i, crate::db::huella(&[t]), v.iter().flat_map(|x| x.to_le_bytes()).collect())
            })
            .collect();
        let m = modelo.clone();
        app.bd(move |c| {
            let tx = c.transaction()?;
            for (i, h, b) in &filas {
                tx.execute("INSERT OR REPLACE INTO ind.vectores_ideas(idea_id, modelo, huella, datos) VALUES (?,?,?,?)", params![i, m, h, b])?;
            }
            Ok(tx.commit()?)
        })
        .await?;
    }
    let mut v = ia.vectores(&[q.to_string()]).await.map_err(malo)?.pop().unwrap_or_default();
    busqueda::normalizar(&mut v);
    let palabras: Vec<String> = texto::normalizar(q).split_whitespace().filter(|w| w.chars().count() > 3).map(String::from).collect();
    app.bd(move |c| {
        let vs: std::collections::HashMap<i64, Vec<u8>> = c.prepare("SELECT idea_id, datos FROM ind.vectores_ideas")?.query_map([], |r| Ok((r.get(0)?, r.get(1)?)))?.collect::<Result<_, _>>()?;
        let mut sal: Vec<Idea> = listar(c, None, false)?;
        for x in sal.iter_mut() {
            let sem: f32 = vs.get(&x.id).map_or(0.0, |b| b.as_chunks::<4>().0.iter().map(|c| f32::from_le_bytes(*c)).zip(&v).map(|(a, b)| a * b).sum());
            let n = texto::normalizar(&format!("{} {}", x.idea, x.cita));
            let lex = palabras.iter().filter(|w| n.contains(w.as_str())).count() as f32 / palabras.len().max(1) as f32;
            x.parecido = Some(sem + 0.12 * lex);
        }
        sal.sort_by(|a, b| b.parecido.partial_cmp(&a.parecido).unwrap_or(std::cmp::Ordering::Equal));
        sal.truncate(cuantas);
        Ok(sal)
    })
    .await
}

#[cfg(test)]
#[path = "ideas/pruebas.rs"]
mod pruebas;
