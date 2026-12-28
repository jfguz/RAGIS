//! Mi tesis: preguntas, objetivos, hipótesis, variables, método y capítulos, cada uno con la evidencia de la biblioteca
//! que lo sostiene; y lo que está sin atar.
pub mod informe;
pub mod presentacion;
mod trabajo;
pub mod usos;

use crate::entrevistas::tiempos;
use crate::mapa::citas::cita as cita_breve;
use crate::util::{ahora, malo, no_existe, Res};
use rusqlite::{params, Connection, OptionalExtension};
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};
use std::collections::{BTreeMap, HashMap, HashSet};

/// De qué puede colgar cada cosa.
const TIPOS: &[(&str, &[&str])] = &[
    ("pregunta", &["pregunta"]),
    ("objetivo", &["pregunta", "objetivo"]),
    ("hipotesis", &["objetivo", "pregunta", "hipotesis"]),
    ("variable", &["hipotesis", "objetivo"]),
    ("metodo", &[]),
    ("capitulo", &[]),
    ("apartado", &["capitulo", "apartado"]),
];
/// Lo que se puede anotar de una variable y del método.
pub const DE_VARIABLE: &[(&str, &str)] = &[("definicion", "Definición conceptual"), ("operacional", "Definición operacional"), ("dimensiones", "Dimensiones"), ("indicadores", "Indicadores"), ("instrumento", "Instrumento"), ("escala", "Escala de medida")];
pub const DE_METODO: &[(&str, &str)] = &[("enfoque", "Enfoque"), ("diseno", "Diseño"), ("poblacion", "Población"), ("muestra", "Muestra y muestreo"), ("instrumentos", "Técnicas e instrumentos"), ("analisis", "Análisis de datos"), ("etica", "Aspectos éticos")];

/// La ficha de una pregunta. Lo que la apoyaría y lo que la refutaría se escribe antes de tener los resultados. La idea es de
/// la «Research Question Card» de claude-scholar (Gaorui Zhang, MIT).
pub const DE_PREGUNTA: &[(&str, &str)] = &[
    ("clase", "Para qué es"),
    ("porque", "Por qué importa"),
    ("sabe", "Qué se sabe ya"),
    ("falta", "Qué falta por saber"),
    ("apoyaria", "Qué resultado la apoyaría"),
    ("refutaria", "Qué resultado la refutaría"),
    ("siguiente", "Próximo paso"),
    ("decision", "Qué decidí"),
];
pub const CLASES: &[(&str, &str)] = &[("explorar", "Explorar"), ("confirmar", "Poner a prueba una hipótesis"), ("comprender", "Comprender una experiencia"), ("aplicar", "Resolver un problema práctico")];

#[derive(Serialize, Deserialize, Debug, Clone, Default)]
#[serde(default)]
pub struct Nodo {
    pub id: i64,
    pub tipo: String,
    pub padre_id: Option<i64>,
    pub orden: i64,
    pub titulo: String,
    pub texto: String,
    pub datos: BTreeMap<String, String>,
    /// En un capítulo o apartado: los objetivos que trata.
    pub enlaces: Vec<i64>,
    #[serde(skip_deserializing)]
    pub evidencia: Vec<Evidencia>,
}

#[derive(Serialize, Debug, Clone, Default)]
pub struct Evidencia {
    pub id: i64,
    /// recorte | idea | pregunta | documento | fila | memo | analisis | revision | certeza | metaanalisis
    pub tipo: String,
    #[serde(rename = "ref")]
    pub referencia: String,
    pub nota: String,
    pub titulo: String,
    pub texto: String,
    pub cita: String,
    pub doc_id: Option<i64>,
    pub pagina: Option<i64>,
    /// De una revisión, o de un resultado suyo: cuál.
    pub revision: Option<i64>,
    /// Falso si lo que se unió ya no está en RAGIS.
    pub existe: bool,
}

#[derive(Serialize, Debug, Clone, PartialEq)]
pub struct Falta {
    pub nodo: Option<i64>,
    /// Clave del aviso; el texto lo pone la interfaz.
    pub que: &'static str,
}

fn recortado(t: &str, n: usize) -> String {
    match t.char_indices().nth(n) {
        Some((i, _)) => format!("{}…", t[..i].trim_end()),
        None => t.trim().to_string(),
    }
}

/// Lo que se enseña de una pieza de evidencia.
fn resolver(con: &Connection, tipo: &str, referencia: &str, en: bool) -> rusqlite::Result<Option<Evidencia>> {
    let doc = |id: i64| con.query_row("SELECT titulo, autores, anio, propio FROM documentos WHERE id=?", [id], |r| Ok((r.get::<_, String>(0)?, r.get::<_, String>(1)?, r.get::<_, Option<i64>>(2)?, r.get::<_, bool>(3)?))).optional();
    let con_doc = |id: i64, e: Evidencia| -> rusqlite::Result<Option<Evidencia>> {
        Ok(doc(id)?.map(|(t, a, n, propio)| Evidencia { cita: if propio { t.clone() } else { cita_breve(&a, n, &t) }, titulo: t, doc_id: Some(id), existe: true, ..e }))
    };
    let n: i64 = referencia.split(':').next().and_then(|x| x.parse().ok()).unwrap_or(0);
    match tipo {
        "documento" => con_doc(n, Evidencia::default()),
        "recorte" => match con.query_row("SELECT doc_id, pagina, texto FROM recortes WHERE id=?", [n], |r| Ok((r.get::<_, i64>(0)?, r.get(1)?, r.get::<_, String>(2)?))).optional()? {
            Some((d, pagina, texto)) => {
                // de una entrevista con tiempos se cita el minuto
                let minuto = tiempos::Minutos::default().de(con, d, n).ok().flatten();
                Ok(con_doc(d, Evidencia { pagina, texto, ..Default::default() })?.map(|e| Evidencia { cita: tiempos::dicho(minuto).map_or(e.cita.clone(), |m| format!("{}, {m}", e.cita)), ..e }))
            }
            None => Ok(None),
        },
        "idea" => match con.query_row("SELECT doc_id, pagina, idea || ' «' || cita || '»' FROM ideas WHERE id=?", [n], |r| Ok((r.get::<_, i64>(0)?, r.get(1)?, r.get::<_, String>(2)?))).optional()? {
            Some((d, pagina, texto)) => con_doc(d, Evidencia { pagina, texto, ..Default::default() }),
            None => Ok(None),
        },
        "pregunta" => con
            .query_row("SELECT pregunta, respuesta FROM preguntas WHERE id=?", [n], |r| Ok(Evidencia { titulo: r.get(0)?, texto: recortado(&r.get::<_, String>(1)?, 700), existe: true, ..Default::default() }))
            .optional(),
        // los resultados de un análisis de datos: su lectura en palabras y su forma APA
        "analisis" => con
            .query_row("SELECT titulo, salida, guion FROM datos_analisis WHERE id=?", [n], |r| {
                let s = crate::estadistica::decimales::a_la_vista(&serde_json::from_str(&r.get::<_, String>(1)?).unwrap_or_default(), &r.get::<_, String>(2)?);
                let texto = s["lectura"].as_array().into_iter().flatten().chain([&s["apa"]]).filter_map(Value::as_str).collect::<Vec<_>>().join(" ");
                Ok(Evidencia { titulo: r.get(0)?, texto: recortado(&texto, 700), existe: true, ..Default::default() })
            })
            .optional(),
        "memo" => con.query_row("SELECT titulo, texto FROM memos WHERE id=?", [n], |r| Ok(Evidencia { titulo: r.get(0)?, texto: r.get(1)?, existe: true, ..Default::default() })).optional(),
        "fila" => {
            let d: i64 = referencia.split(':').nth(1).and_then(|x| x.parse().ok()).unwrap_or(0);
            let Some((nombre, columnas)) = con.query_row("SELECT m.nombre, m.columnas FROM matrices m JOIN matriz_documentos x ON x.matriz_id=m.id AND x.doc_id=? WHERE m.id=?", [d, n], |r| Ok((r.get::<_, String>(0)?, r.get::<_, String>(1)?))).optional()? else { return Ok(None) };
            let columnas: Vec<crate::matriz::Columna> = serde_json::from_str(&columnas).unwrap_or_default();
            let v: HashMap<String, String> = con.prepare("SELECT columna, valor FROM celdas WHERE matriz_id=? AND doc_id=? AND valor<>'' AND estado<>'no_consta'")?.query_map([n, d], |r| Ok((r.get(0)?, r.get(1)?)))?.collect::<Result<_, _>>()?;
            let texto = columnas.iter().filter_map(|c| v.get(&c.id).map(|x| format!("{}: {x}", c.nombre))).collect::<Vec<_>>().join(" · ");
            Ok(con_doc(d, Evidencia { texto, ..Default::default() })?.map(|e| Evidencia { titulo: format!("{} ({nombre})", e.titulo), ..e }))
        }
        "revision" => Ok(trabajo::de_revision(con, n, en)),
        "certeza" => Ok(trabajo::de_certeza(con, n, en)),
        "metaanalisis" => Ok(trabajo::de_meta(con, n, en)),
        _ => Ok(None),
    }
}

pub fn nodos(con: &Connection) -> rusqlite::Result<Vec<Nodo>> {
    nodos_en(con, false)
}

/// Lo mismo, con lo que RAGIS redacta (PRISMA, certeza, metaanálisis) en inglés si `en`.
pub fn nodos_en(con: &Connection, en: bool) -> rusqlite::Result<Vec<Nodo>> {
    let mut v: Vec<Nodo> = con
        .prepare("SELECT id, tipo, padre_id, orden, titulo, texto, datos FROM tesis_nodos ORDER BY orden, id")?
        .query_map([], |r| Ok(Nodo { id: r.get(0)?, tipo: r.get(1)?, padre_id: r.get(2)?, orden: r.get(3)?, titulo: r.get(4)?, texto: r.get(5)?, datos: serde_json::from_str(&r.get::<_, String>(6)?).unwrap_or_default(), ..Default::default() }))?
        .collect::<Result<_, _>>()?;
    let donde: HashMap<i64, usize> = v.iter().enumerate().map(|(i, n)| (n.id, i)).collect();
    for x in con.prepare("SELECT desde, hasta FROM tesis_enlaces ORDER BY hasta")?.query_map([], |r| Ok((r.get::<_, i64>(0)?, r.get::<_, i64>(1)?)))? {
        let (a, b) = x?;
        v[donde[&a]].enlaces.push(b);
    }
    type Fila = (i64, i64, String, String, String, String);
    let filas: Vec<Fila> = con.prepare("SELECT id, nodo_id, tipo, ref, nota, copia FROM tesis_evidencia ORDER BY id")?.query_map([], |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?, r.get(3)?, r.get(4)?, r.get(5)?)))?.collect::<Result<_, _>>()?;
    for (id, nodo, tipo, referencia, nota, copia) in filas {
        // a quien no puede ver los datos del estudio no se le distingue lo apartado de lo borrado
        let apartada = crate::equipos::participantes::apartados();
        let vista = resolver(con, &tipo, &referencia, en)?;
        let nota = if apartada && vista.is_none() { String::new() } else { nota };
        let e = vista.unwrap_or_else(|| if apartada { Evidencia::default() } else { de_copia(&copia) });
        v[donde[&nodo]].evidencia.push(Evidencia { id, tipo, referencia, nota, ..e });
    }
    Ok(v)
}

/// Lo que está sin atar. No juzga el contenido: solo mira qué no está unido con qué.
pub fn faltas(v: &[Nodo]) -> Vec<Falta> {
    let de = |t: &str| v.iter().filter(|n| n.tipo == t).collect::<Vec<_>>();
    let mut f = vec![];
    let (preguntas, objetivos, capitulos) = (de("pregunta"), de("objetivo"), de("capitulo"));
    if preguntas.is_empty() {
        f.push(Falta { nodo: None, que: "sin_pregunta" });
    }
    let hijos = |id: i64, t: &str| v.iter().any(|n| n.tipo == t && n.padre_id == Some(id));
    preguntas.iter().filter(|p| !hijos(p.id, "objetivo") && !objetivos.iter().any(|o| o.enlaces.contains(&p.id))).for_each(|p| f.push(Falta { nodo: Some(p.id), que: "pregunta_sin_objetivo" }));
    let tiene = |n: &Nodo, k: &str| n.datos.get(k).is_some_and(|x| !x.trim().is_empty());
    preguntas.iter().filter(|p| p.datos.get("clase").is_some_and(|c| c == "confirmar") && !tiene(p, "refutaria")).for_each(|p| f.push(Falta { nodo: Some(p.id), que: "pregunta_sin_refutar" }));
    objetivos.iter().filter(|o| o.padre_id.is_none() && o.enlaces.is_empty() && !preguntas.is_empty()).for_each(|o| f.push(Falta { nodo: Some(o.id), que: "objetivo_sin_pregunta" }));
    objetivos.iter().filter(|o| o.evidencia.is_empty()).for_each(|o| f.push(Falta { nodo: Some(o.id), que: "objetivo_sin_evidencia" }));
    if !capitulos.is_empty() {
        let tratados: HashSet<i64> = v.iter().filter(|n| n.tipo != "objetivo").flat_map(|n| n.enlaces.iter().copied()).collect();
        objetivos.iter().filter(|o| !tratados.contains(&o.id)).for_each(|o| f.push(Falta { nodo: Some(o.id), que: "objetivo_sin_capitulo" }));
    }
    de("hipotesis").iter().filter(|h| h.padre_id.is_none()).for_each(|h| f.push(Falta { nodo: Some(h.id), que: "hipotesis_suelta" }));
    for x in de("variable") {
        if x.datos.get("instrumento").is_none_or(|t| t.trim().is_empty()) {
            f.push(Falta { nodo: Some(x.id), que: "variable_sin_instrumento" });
        }
        if x.datos.get("definicion").is_none_or(|t| t.trim().is_empty()) {
            f.push(Falta { nodo: Some(x.id), que: "variable_sin_definicion" });
        }
    }
    for c in &capitulos {
        // la evidencia de sus apartados también es del capítulo
        let mut suyos = vec![c.id];
        let mut i = 0;
        while i < suyos.len() {
            let de = Some(suyos[i]);
            suyos.extend(v.iter().filter(|n| n.padre_id == de).map(|n| n.id));
            i += 1;
        }
        if v.iter().filter(|n| suyos.contains(&n.id)).all(|n| n.evidencia.is_empty()) {
            f.push(Falta { nodo: Some(c.id), que: "capitulo_sin_evidencia" });
        }
    }
    v.iter().filter(|n| n.evidencia.iter().any(|e| !e.existe)).for_each(|n| f.push(Falta { nodo: Some(n.id), que: "evidencia_perdida" }));
    f
}

fn validar(con: &Connection, id: Option<i64>, n: &Nodo) -> Res<()> {
    let Some((_, padres)) = TIPOS.iter().find(|t| t.0 == n.tipo) else { return Err(malo("Tipo no válido.")) };
    if n.titulo.trim().is_empty() || n.titulo.chars().count() > 2000 || n.texto.chars().count() > 200_000 {
        return Err(malo("Escribe el texto (2000 caracteres como mucho)."));
    }
    if n.datos.get("clase").is_some_and(|c| !c.is_empty() && !CLASES.iter().any(|x| x.0 == *c)) {
        return Err(malo("Elige una opción de la lista."));
    }
    let Some(p) = n.padre_id else { return Ok(()) };
    let tipo: String = con.query_row("SELECT tipo FROM tesis_nodos WHERE id=?", [p], |r| r.get(0)).optional()?.ok_or_else(|| no_existe("El elemento de arriba ya no existe."))?;
    if !padres.contains(&tipo.as_str()) {
        return Err(malo("Ese elemento no puede ir ahí dentro."));
    }
    let mut x = Some(p);
    while let Some(y) = x {
        if Some(y) == id {
            return Err(malo("Un elemento no puede ir dentro de sí mismo."));
        }
        x = con.query_row("SELECT padre_id FROM tesis_nodos WHERE id=?", [y], |r| r.get(0)).optional()?.flatten();
    }
    Ok(())
}

pub fn guardar(con: &mut Connection, id: Option<i64>, n: &Nodo) -> Res<i64> {
    validar(con, id, n)?;
    let datos = json!(n.datos.iter().filter(|(k, v)| !v.trim().is_empty() && DE_VARIABLE.iter().chain(DE_METODO).chain(DE_PREGUNTA).any(|c| c.0 == *k)).collect::<BTreeMap<_, _>>()).to_string();
    let tx = con.transaction()?;
    let id = match id {
        Some(i) => {
            if tx.execute("UPDATE tesis_nodos SET padre_id=?, titulo=?, texto=?, datos=?, modificado=? WHERE id=? AND tipo=?", params![n.padre_id, n.titulo.trim(), n.texto.trim(), datos, ahora(), i, n.tipo])? == 0 {
                return Err(no_existe("Ya no existe."));
            }
            i
        }
        None => {
            if n.tipo == "metodo" && tx.query_row("SELECT count(*) FROM tesis_nodos WHERE tipo='metodo'", [], |r| r.get::<_, i64>(0))? > 0 {
                return Err(malo("El método ya está."));
            }
            tx.execute(
                "INSERT INTO tesis_nodos(tipo, padre_id, orden, titulo, texto, datos, creado, modificado) VALUES (?1,?2,(SELECT coalesce(max(orden),0)+1 FROM tesis_nodos),?3,?4,?5,?6,?6)",
                params![n.tipo, n.padre_id, n.titulo.trim(), n.texto.trim(), datos, ahora()],
            )?;
            tx.last_insert_rowid()
        }
    };
    tx.execute("DELETE FROM tesis_enlaces WHERE desde=?", [id])?;
    // un capítulo trata objetivos; un objetivo específico, que cuelga del general, responde además a su propia pregunta
    let hacia = if n.tipo == "objetivo" { "pregunta" } else { "objetivo" };
    for o in n.enlaces.iter().collect::<HashSet<_>>() {
        if tx.execute("INSERT INTO tesis_enlaces(desde, hasta) SELECT ?, id FROM tesis_nodos WHERE id=? AND tipo=?", params![id, o, hacia])? == 0 {
            return Err(no_existe("Uno de los elementos elegidos ya no existe."));
        }
    }
    tx.commit()?;
    Ok(id)
}

/// Quita un elemento. Lo que colgaba de él pasa a su padre, si puede colgar de él; si no, queda suelto.
pub fn borrar(con: &mut Connection, id: i64) -> Res<()> {
    let tx = con.transaction()?;
    let padre: Option<i64> = tx.query_row("SELECT padre_id FROM tesis_nodos WHERE id=?", [id], |r| r.get(0)).optional()?.ok_or_else(|| no_existe("Ya no existe."))?;
    let tipo_padre: String = padre.map(|p| tx.query_row("SELECT tipo FROM tesis_nodos WHERE id=?", [p], |r| r.get(0))).transpose()?.unwrap_or_default();
    let hijos: Vec<(i64, String)> = tx.prepare("SELECT id, tipo FROM tesis_nodos WHERE padre_id=?")?.query_map([id], |r| Ok((r.get(0)?, r.get(1)?)))?.collect::<Result<_, _>>()?;
    for (h, t) in hijos {
        let cabe = TIPOS.iter().any(|x| x.0 == t && x.1.contains(&tipo_padre.as_str()));
        tx.execute("UPDATE tesis_nodos SET padre_id=? WHERE id=?", params![padre.filter(|_| cabe), h])?;
    }
    tx.execute("DELETE FROM tesis_nodos WHERE id=?", [id])?;
    tx.commit()?;
    Ok(())
}

/// Pone un elemento justo antes o después de su vecino del mismo tipo y del mismo padre.
pub fn mover(con: &Connection, id: i64, abajo: bool) -> Res<()> {
    let (tipo, padre): (String, Option<i64>) = con.query_row("SELECT tipo, padre_id FROM tesis_nodos WHERE id=?", [id], |r| Ok((r.get(0)?, r.get(1)?))).optional()?.ok_or_else(|| no_existe("Ya no existe."))?;
    let v: Vec<i64> = con.prepare("SELECT id FROM tesis_nodos WHERE tipo=? AND padre_id IS ? ORDER BY orden, id")?.query_map(params![tipo, padre], |r| r.get(0))?.collect::<Result<_, _>>()?;
    let i = v.iter().position(|x| *x == id).unwrap_or(0);
    let j = if abajo { i + 1 } else { i.wrapping_sub(1) };
    if let Some(o) = v.get(j) {
        con.execute("UPDATE tesis_nodos SET orden=(SELECT sum(orden) FROM tesis_nodos WHERE id IN (?1,?2))-orden WHERE id IN (?1,?2)", [id, *o])?;
    }
    Ok(())
}

/// Lo que decía una pieza al unirla, para que siga leyéndose si se borra. De lo que dijeron los participantes no queda copia.
fn a_copia(con: &Connection, e: &Evidencia, tipo: &str, referencia: &str) -> rusqlite::Result<String> {
    if crate::equipos::participantes::es_material(con, tipo, referencia)? {
        return Ok(String::new());
    }
    Ok(json!({"titulo": recortado(&e.titulo, 400), "texto": recortado(&e.texto, 1500), "cita": e.cita, "pagina": e.pagina}).to_string())
}

fn de_copia(copia: &str) -> Evidencia {
    let v: Value = serde_json::from_str(copia).unwrap_or_default();
    let t = |k: &str| v[k].as_str().unwrap_or("").to_string();
    Evidencia { titulo: t("titulo"), texto: t("texto"), cita: t("cita"), pagina: v["pagina"].as_i64(), ..Default::default() }
}

/// Al actualizar RAGIS: la copia de lo que ya estaba unido.
pub fn copiar_lo_unido(con: &Connection) -> rusqlite::Result<()> {
    let v: Vec<(i64, String, String)> = con.prepare("SELECT id, tipo, ref FROM tesis_evidencia WHERE copia=''")?.query_map([], |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?)))?.collect::<Result<_, _>>()?;
    for (id, tipo, referencia) in v {
        if let Some(e) = resolver(con, &tipo, &referencia, false)? {
            con.execute("UPDATE tesis_evidencia SET copia=? WHERE id=?", params![a_copia(con, &e, &tipo, &referencia)?, id])?;
        }
    }
    Ok(())
}

/// Une una pieza de evidencia a un elemento. Repetirla solo cambia su nota.
pub fn unir(con: &Connection, nodo: i64, tipo: &str, referencia: &str, nota: &str) -> Res<i64> {
    let Some(e) = resolver(con, tipo, referencia, false)? else { return Err(no_existe("Eso ya no está en RAGIS.")) };
    if con.query_row("SELECT 1 FROM tesis_nodos WHERE id=?", [nodo], |_| Ok(())).optional()?.is_none() {
        return Err(no_existe("Ese apartado de tu investigación ya no existe."));
    }
    con.execute(
        "INSERT INTO tesis_evidencia(nodo_id, tipo, ref, nota, creado, copia) VALUES (?,?,?,?,?,?) ON CONFLICT(nodo_id, tipo, ref) DO UPDATE SET copia=excluded.copia, nota=CASE WHEN excluded.nota='' THEN nota ELSE excluded.nota END",
        params![nodo, tipo, referencia, nota.trim(), ahora(), a_copia(con, &e, tipo, referencia)?],
    )?;
    Ok(con.query_row("SELECT id FROM tesis_evidencia WHERE nodo_id=? AND tipo=? AND ref=?", params![nodo, tipo, referencia], |r| r.get(0))?)
}

/// Lo que se puede unir como evidencia, por tipo y con unas palabras.
pub fn candidatos(con: &Connection, tipo: &str, q: &str, en: bool) -> Res<Vec<Evidencia>> {
    let refs: Vec<String> = con
        .prepare(match tipo {
            "recorte" => "SELECT CAST(id AS TEXT) FROM recortes ORDER BY id DESC LIMIT 3000",
            "pregunta" => "SELECT CAST(id AS TEXT) FROM preguntas ORDER BY id DESC LIMIT 1000",
            "documento" => "SELECT CAST(id AS TEXT) FROM documentos WHERE propio=0 ORDER BY titulo COLLATE ES",
            "memo" => "SELECT CAST(id AS TEXT) FROM memos ORDER BY modificado DESC",
            // los que ya están en la tesis se ven; elegir entre todos es de quien puede ver los datos del estudio
            "analisis" if crate::equipos::participantes::apartados() => return Ok(vec![]),
            "analisis" => "SELECT CAST(id AS TEXT) FROM datos_analisis ORDER BY id DESC LIMIT 1000",
            "revision" => "SELECT CAST(id AS TEXT) FROM revisiones ORDER BY id DESC",
            "certeza" => "SELECT CAST(id AS TEXT) FROM certezas ORDER BY revision_id DESC, orden, id LIMIT 1000",
            "metaanalisis" => "SELECT CAST(id AS TEXT) FROM metaanalisis ORDER BY modificado DESC, id DESC LIMIT 300",
            "idea" => "SELECT CAST(id AS TEXT) FROM ideas WHERE estado<>'descartada' ORDER BY id DESC LIMIT 5000",
            "fila" => "SELECT x.matriz_id || ':' || x.doc_id FROM matriz_documentos x JOIN matrices m ON m.id=x.matriz_id ORDER BY m.id DESC, x.doc_id",
            _ => return Err(malo("Tipo de evidencia no válido.")),
        })?
        .query_map([], |r| r.get(0))?
        .collect::<Result<_, _>>()?;
    let palabras: Vec<String> = crate::texto::normalizar(q).split_whitespace().map(String::from).collect();
    let mut v = vec![];
    for r in refs {
        let Some(e) = resolver(con, tipo, &r, en)? else { continue };
        let t = crate::texto::normalizar(&format!("{} {} {}", e.titulo, e.cita, e.texto));
        if palabras.iter().all(|p| t.contains(p.as_str())) {
            v.push(Evidencia { texto: recortado(&e.texto, 400), tipo: tipo.into(), referencia: r, ..e });
        }
        if v.len() == 60 {
            break;
        }
    }
    Ok(v)
}

pub fn todo(con: &Connection, en: bool) -> Res<Value> {
    let v = nodos_en(con, en)?;
    let f = faltas(&v);
    Ok(json!({"nodos": v, "faltas": f, "de_variable": DE_VARIABLE, "de_metodo": DE_METODO, "de_pregunta": DE_PREGUNTA, "clases": CLASES, "consistencia": informe::consistencia(&v)}))
}

#[cfg(test)]
mod pruebas;
