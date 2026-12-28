//! Mapa por temas: cada documento se compara por su título y su resumen, los parecidos se unen y los grupos salen solos.
//! Entran también las referencias sin PDF: para ver de qué trata un trabajo basta su resumen.
use super::{colocar, grupos, Arista, Nodo};
use crate::busqueda::{a_bytes, normalizar};
use crate::estado::App;
use crate::formatos;
use crate::util::{ahora, Res};
use rusqlite::{params, Connection};
use serde::Serialize;
use serde_json::{json, Value};
use std::collections::{BTreeMap, HashSet};
use std::sync::Arc;

#[derive(Debug, Clone, Serialize)]
pub struct Grupo {
    pub id: usize,
    pub nombre: String,
    pub terminos: Vec<String>,
    pub n: usize,
    /// terminos | ia | propio
    pub origen: String,
    pub documentos: Vec<i64>,
}

#[derive(Debug, Clone, Serialize, Default)]
pub struct Temas {
    pub nodos: Vec<Nodo>,
    pub aristas: Vec<Arista>,
    pub grupos: Vec<Grupo>,
    /// Documentos que aún no tienen vector.
    pub faltan: usize,
}

struct Ficha {
    id: i64,
    titulo: String,
    autores: String,
    anio: Option<i64>,
    con_texto: bool,
    texto: String,
}

/// Lo que se compara de cada documento: título y resumen; sin resumen, el comienzo de su texto.
fn fichas(con: &Connection) -> rusqlite::Result<Vec<Ficha>> {
    let mut st = con.prepare(
        "SELECT d.id, d.titulo, firma(d.autores, d.clase, d.libro), d.anio, d.tipo='texto', d.resumen,
                CASE WHEN d.tipo='texto' AND length(d.resumen)<150 THEN (SELECT group_concat(texto, ' ') FROM (SELECT texto FROM pasajes WHERE doc_id=d.id ORDER BY orden LIMIT 3)) ELSE '' END
         FROM documentos d WHERE d.propio=0 ORDER BY d.id",
    )?;
    let v = st
        .query_map([], |r| {
            let (titulo, resumen): (String, String) = (r.get(1)?, r.get(5)?);
            let inicio: String = r.get::<_, Option<String>>(6)?.unwrap_or_default();
            let cuerpo: String = if resumen.chars().count() >= 150 { resumen } else { format!("{resumen} {inicio}") }.chars().take(2200).collect();
            Ok(Ficha { id: r.get(0)?, texto: format!("{titulo}\n{}", cuerpo.trim()), titulo, autores: r.get(2)?, anio: r.get(3)?, con_texto: r.get(4)? })
        })?
        .collect();
    v
}

/// Calcula los vectores de ficha que faltan. Devuelve cuántos quedan (0: al día).
pub async fn preparar(app: &Arc<App>) -> Result<usize, String> {
    let modelo = app.cfg().clave_vectores();
    loop {
        let m = modelo.clone();
        let faltan: Vec<(i64, i64, String)> = app
            .bd(move |c| {
                let mut hay = c.prepare("SELECT 1 FROM ind.vectores_fichas WHERE doc_id=? AND modelo=? AND huella=huella(?,'','')")?;
                let mut v = vec![];
                for f in fichas(c)? {
                    if !hay.exists(params![f.id, m, f.texto])? {
                        v.push((f.id, 0, f.texto));
                    }
                }
                Ok(v)
            })
            .await
            .map_err(|e| e.1)?;
        if faltan.is_empty() {
            return Ok(0);
        }
        let lote: Vec<(i64, i64, String)> = faltan.into_iter().take(16).collect();
        let textos: Vec<String> = lote.iter().map(|x| x.2.clone()).collect();
        let vs = app.ia("Poner nombre a los temas del mapa").vectores(&textos).await?;
        let m = modelo.clone();
        app.bd(move |c| {
            for ((id, _, t), mut v) in lote.into_iter().zip(vs) {
                normalizar(&mut v);
                c.execute("INSERT OR REPLACE INTO ind.vectores_fichas(doc_id, modelo, huella, datos) VALUES (?,?,huella(?,'',''),?)", params![id, m, t, a_bytes(&v)])?;
            }
            c.execute("DELETE FROM ind.vectores_fichas WHERE doc_id NOT IN (SELECT id FROM documentos)", [])?;
            Ok(())
        })
        .await
        .map_err(|e| e.1)?;
    }
}

/// Los vecinos más parecidos de cada documento. Se resta antes el vector medio: en una biblioteca sobre un solo asunto
/// todos se parecen, y lo que separa los temas es lo que cada uno tiene de distinto.
fn vecinos(vs: &mut [Vec<f32>], k: usize) -> Vec<(usize, usize, f64)> {
    let n = vs.len();
    let dim = vs.first().map(Vec::len).unwrap_or(0);
    let mut media = vec![0.0f32; dim];
    for v in vs.iter() {
        media.iter_mut().zip(v).for_each(|(a, b)| *a += b / n as f32);
    }
    if n > 4 {
        for v in vs.iter_mut() {
            v.iter_mut().zip(&media).for_each(|(a, b)| *a -= b);
            normalizar(v);
        }
    }
    let mut a: BTreeMap<(usize, usize), f64> = BTreeMap::new();
    for i in 0..n {
        let mut s: Vec<(usize, f32)> = (0..n).filter(|j| *j != i).map(|j| (j, vs[i].iter().zip(&vs[j]).map(|(x, y)| x * y).sum())).collect();
        s.sort_by(|x, y| y.1.total_cmp(&x.1).then(x.0.cmp(&y.0)));
        for (j, p) in s.into_iter().take(k).filter(|x| x.1 > 0.05) {
            // los que se eligen el uno al otro pesan el doble
            *a.entry((i.min(j), i.max(j))).or_default() += p as f64;
        }
    }
    a.into_iter().map(|((i, j), p)| (i, j, p)).collect()
}

pub fn calcular(con: &Connection, modelo: &str) -> Res<Temas> {
    let todas = fichas(con)?;
    let total = todas.len();
    let mut st = con.prepare("SELECT datos FROM ind.vectores_fichas WHERE doc_id=? AND modelo=?")?;
    let mut fs: Vec<Ficha> = vec![];
    let mut vs: Vec<Vec<f32>> = vec![];
    for f in todas {
        let v: Option<Vec<u8>> = st.query_map(params![f.id, modelo], |r| r.get(0))?.next().transpose()?;
        if let Some(b) = v {
            vs.push(b.as_chunks::<4>().0.iter().map(|c| f32::from_le_bytes(*c)).collect());
            fs.push(f);
        }
    }
    let faltan = total - fs.len();
    if fs.len() < 3 {
        return Ok(Temas { faltan, ..Default::default() });
    }
    let aristas = vecinos(&mut vs, 6);
    let mut de = grupos::comunidades(fs.len(), &aristas, 1.0);
    grupos::unir_pequenos(&mut de, &aristas, if fs.len() < 25 { 2 } else { 4 });
    let textos: Vec<String> = fs.iter().map(|f| f.texto.clone()).collect();
    let terminos = grupos::terminos(&textos, &de, 5);
    let mut grado = vec![0usize; fs.len()];
    aristas.iter().for_each(|(a, b, _)| {
        grado[*a] += 1;
        grado[*b] += 1;
    });
    let mut nodos: Vec<Nodo> = fs
        .iter()
        .enumerate()
        .map(|(i, f)| Nodo {
            id: f.id,
            titulo: f.titulo.clone(),
            cita: super::citas::cita(&f.autores, f.anio, &f.titulo),
            anio: f.anio,
            grupo: de[i],
            r: 6.0 + (grado[i] as f64).sqrt() * 1.1,
            con_texto: f.con_texto,
            ..Default::default()
        })
        .collect();
    colocar(&mut nodos, &aristas, false);
    let puestos = nombres(con)?;
    let gs = terminos
        .into_iter()
        .enumerate()
        .map(|(g, t)| {
            let documentos: Vec<i64> = nodos.iter().filter(|n| n.grupo == g).map(|n| n.id).collect();
            let (nombre, origen) = nombre_puesto(&puestos, &documentos).unwrap_or_else(|| (t.iter().take(3).cloned().collect::<Vec<_>>().join(" · "), "terminos".into()));
            Grupo { id: g, nombre: if nombre.is_empty() { format!("Grupo {}", g + 1) } else { nombre }, terminos: t, n: documentos.len(), origen, documentos }
        })
        .collect();
    let aristas = aristas.into_iter().map(|(a, b, p)| Arista { a: nodos[a].id, b: nodos[b].id, peso: (p * 100.0).round() / 100.0 }).collect();
    Ok(Temas { nodos, aristas, grupos: gs, faltan })
}

// ---------------------------------------------------------------- nombres

struct Puesto {
    nombre: String,
    origen: String,
    ids: HashSet<i64>,
}

fn nombres(con: &Connection) -> rusqlite::Result<Vec<Puesto>> {
    let mut st = con.prepare("SELECT nombre, datos FROM informes WHERE tipo='tema' ORDER BY id DESC")?;
    let v = st
        .query_map([], |r| {
            let d: Value = serde_json::from_str(&r.get::<_, String>(1)?).unwrap_or_default();
            Ok(Puesto { nombre: r.get(0)?, origen: d["origen"].as_str().unwrap_or("ia").into(), ids: d["ids"].as_array().into_iter().flatten().filter_map(Value::as_i64).collect() })
        })?
        .collect();
    v
}

/// El nombre que se dio a un grupo casi igual: al añadir artículos el grupo cambia un poco, y su nombre debe seguir.
fn nombre_puesto(v: &[Puesto], ids: &[i64]) -> Option<(String, String)> {
    let comun = |p: &Puesto| {
        let c = ids.iter().filter(|i| p.ids.contains(i)).count() as f64;
        c / (ids.len() + p.ids.len()) as f64 * 2.0
    };
    // el que puso la persona manda sobre el que propuso la IA
    ["propio", "ia"].iter().find_map(|o| {
        v.iter().filter(|p| p.origen == *o).map(|p| (comun(p), p)).filter(|x| x.0 >= 0.6).max_by(|a, b| a.0.total_cmp(&b.0)).map(|x| (x.1.nombre.clone(), o.to_string()))
    })
}

pub fn poner_nombre(con: &Connection, ids: &[i64], nombre: &str, origen: &str) -> rusqlite::Result<()> {
    let mut iguales: Vec<i64> = vec![];
    {
        let mut st = con.prepare("SELECT id, datos FROM informes WHERE tipo='tema'")?;
        for f in st.query_map([], |r| Ok((r.get::<_, i64>(0)?, r.get::<_, String>(1)?)))? {
            let (id, d) = f?;
            let d: Value = serde_json::from_str(&d).unwrap_or_default();
            let suyos: HashSet<i64> = d["ids"].as_array().into_iter().flatten().filter_map(Value::as_i64).collect();
            let c = ids.iter().filter(|i| suyos.contains(i)).count() * 2;
            if d["origen"] == origen && c * 10 >= (ids.len() + suyos.len()) * 6 {
                iguales.push(id);
            }
        }
    }
    for i in iguales {
        con.execute("DELETE FROM informes WHERE id=?", [i])?;
    }
    let nombre: String = nombre.split_whitespace().collect::<Vec<_>>().join(" ").chars().take(80).collect();
    if !nombre.is_empty() {
        con.execute("INSERT INTO informes(tipo, nombre, datos, creado) VALUES ('tema',?,?,?)", params![nombre, json!({"ids": ids, "origen": origen}).to_string(), ahora()])?;
    }
    Ok(())
}

const SISTEMA: &str = "Pones nombre a grupos de artículos científicos. Cada nombre dice en español de qué tratan los artículos de ese grupo: de 2 a 6 palabras, concreto, sin punto final, y distinto de los demás. Fíjate en lo que los une y en lo que los separa de los otros grupos: si todos los grupos tratan del mismo asunto general, no lo repitas; di el matiz (la población, el método o la variable). El nombre tiene que valer para la mayoría de los títulos del grupo, no para uno o dos. Escribe con sus tildes y eñes: los términos van sin ellas. Responde solo con JSON.";

const CUADRA: &str = "Te doy el NOMBRE de un grupo de artículos y sus títulos, numerados, quizá en otros idiomas. Di los números de los títulos que tratan de lo que dice el NOMBRE entero, no solo de una de sus palabras.";
/// Títulos que se le enseñan de cada grupo.
const TITULOS: usize = 9;

/// ¿Vale el nombre para la mitad de sus artículos al menos? «Propósito vital y riesgo cognitivo» era cierto de dos de once.
async fn cuadra(ia: &crate::ia::Ia, nombre: &str, titulos: &[String]) -> Result<bool, String> {
    let forma = json!({"type": "object", "required": ["titulos"], "properties": {"titulos": {"type": "array", "items": {"type": "integer"}, "maxItems": TITULOS}}});
    let lista: Vec<String> = titulos.iter().enumerate().map(|(i, t)| format!("[{}] {t}", i + 1)).collect();
    let r = match ia.json_con_forma(CUADRA, &format!("NOMBRE: {nombre}\n{}", lista.join("\n")), 90, forma).await {
        Err(e) if e == crate::ia::SIN_FORMATO => return Ok(true),
        r => r?,
    };
    let si: HashSet<u64> = r["titulos"].as_array().into_iter().flatten().filter_map(Value::as_u64).filter(|n| (1..=titulos.len() as u64).contains(n)).collect();
    Ok(si.len() * 2 >= titulos.len())
}

/// Pide al modelo local un nombre para cada grupo, a partir de sus títulos y sus términos. Son propuestas: la persona
/// puede cambiarlas.
pub async fn nombrar(app: &Arc<App>) -> Result<usize, String> {
    let modelo = app.cfg().clave_vectores();
    let t = app.bd(move |c| calcular(c, &modelo)).await.map_err(|e| e.1)?;
    if t.grupos.is_empty() {
        return Err("Todavía no hay grupos que nombrar.".into());
    }
    let titulos_de = |g: &Grupo| -> Vec<String> {
        let mut suyos: Vec<&Nodo> = t.nodos.iter().filter(|n| n.grupo == g.id).collect();
        suyos.sort_by(|a, b| b.r.total_cmp(&a.r));
        suyos.iter().take(TITULOS).map(|n| n.titulo.chars().take(150).collect()).collect()
    };
    let describir = |g: &Grupo| format!("GRUPO {} ({} artículos). Términos: {}\n- {}\n\n", g.id + 1, g.n, g.terminos.join(", "), titulos_de(g).join("\n- "));
    let u: String = t.grupos.iter().map(describir).collect();
    let ia = app.ia("Poner nombre a los temas del mapa");
    let forma = json!({"type": "object", "properties": {"nombres": {"type": "array", "minItems": t.grupos.len(), "maxItems": t.grupos.len(),
        "items": {"type": "object", "properties": {"grupo": {"type": "integer"}, "nombre": {"type": "string"}}, "required": ["grupo", "nombre"]}}}, "required": ["nombres"]});
    let v = ia.json_con_forma(SISTEMA, &u, 60 * t.grupos.len() as u32 + 100, forma).await?;
    let mut n = 0;
    for x in v["nombres"].as_array().into_iter().flatten() {
        let (Some(g), Some(nombre)) = (x["grupo"].as_u64(), x["nombre"].as_str()) else { continue };
        let Some(g) = t.grupos.get((g as usize).wrapping_sub(1)) else { continue };
        let mut nombre = limpio(nombre);
        let titulos = titulos_de(g);
        if !cuadra(&ia, &nombre, &titulos).await? {
            // otra vez, solo este grupo y diciéndole qué falla; si tampoco vale, el grupo se queda con sus términos
            let una = json!({"type": "object", "required": ["nombre"], "properties": {"nombre": {"type": "string"}}});
            let r = ia.json_con_forma(SISTEMA, &format!("{}«{nombre}» solo vale para unos pocos. Da otro que valga para la mayoría, aunque sea más general.", describir(g)), 80, una).await.unwrap_or_default();
            nombre = limpio(r["nombre"].as_str().unwrap_or(""));
            if nombre.is_empty() || !cuadra(&ia, &nombre, &titulos).await? {
                continue;
            }
        }
        if nombre.chars().count() < 4 || nombre.split_whitespace().count() > 9 {
            continue;
        }
        let ids = g.documentos.clone();
        app.bd(move |c| Ok(poner_nombre(c, &ids, &nombre, "ia")?)).await.map_err(|e| e.1)?;
        n += 1;
    }
    crate::usos::anotar(app, "Poner nombre a los temas del mapa", &format!("{n} grupos")).await;
    Ok(n)
}

/// El modelo a veces lo da como «: Sentido de vida.».
fn limpio(nombre: &str) -> String {
    nombre.trim_matches(|c: char| c.is_whitespace() || ":;,.-–—".contains(c)).to_string()
}

pub fn a_csv(t: &Temas) -> String {
    let mut s = String::from("\u{feff}id,titulo,cita,anio,tema,con_texto\n");
    for n in &t.nodos {
        let g = t.grupos.get(n.grupo).map(|g| g.nombre.clone()).unwrap_or_default();
        s.push_str(&formatos::csv(&[n.id.to_string(), n.titulo.clone(), n.cita.clone(), n.anio.map(|a| a.to_string()).unwrap_or_default(), g, if n.con_texto { "sí" } else { "no" }.into()]));
        s.push('\n');
    }
    s
}

#[cfg(test)]
mod pruebas {
    use super::*;

    #[test]
    fn el_nombre_de_un_tema_no_empieza_por_dos_puntos() {
        for t in [": Sentido de vida", " Sentido de vida. ", "- Sentido de vida"] {
            assert_eq!(limpio(t), "Sentido de vida");
        }
        assert_eq!(limpio("Salud: jóvenes (15-18)"), "Salud: jóvenes (15-18)");
    }

    #[test]
    fn mapa_con_dos_temas_y_nombres_que_siguen_al_grupo() {
        let con = crate::db::de_prueba("temas");
        for i in 0..12i64 {
            let (t, v) = if i < 6 { ("Mortality in older adults", [1.0f32, 0.05 * i as f32, 0.3]) } else { ("Questionnaire factor analysis", [0.05 * i as f32, 1.0, 0.3]) };
            con.execute("INSERT INTO documentos(id,tipo,titulo,autores,anio,creado,modificado) VALUES (?,'referencia',?,'Frankl, V.',2000,0,0)", params![i + 1, format!("{t} {i}")]).unwrap();
            let mut v = v.to_vec();
            normalizar(&mut v);
            con.execute("INSERT INTO ind.vectores_fichas VALUES (?,'m',0,?)", params![i + 1, a_bytes(&v)]).unwrap();
        }
        con.execute("INSERT INTO documentos(id,tipo,titulo,creado,modificado) VALUES (99,'referencia','sin vector',0,0)", []).unwrap();
        con.execute("INSERT INTO documentos(id,tipo,titulo,propio,creado,modificado) VALUES (98,'texto','Entrevista',1,0,0)", []).unwrap();
        let t = calcular(&con, "m").unwrap();
        assert_eq!((t.nodos.len(), t.grupos.len(), t.faltan), (12, 2, 1));
        assert!(t.grupos.iter().all(|g| g.n == 6 && g.origen == "terminos"), "{:?}", t.grupos);
        let ids = t.grupos[0].documentos.clone();
        poner_nombre(&con, &ids, "Propuesto", "ia").unwrap();
        poner_nombre(&con, &ids[1..], "  Mi   nombre ", "propio").unwrap();
        let t = calcular(&con, "m").unwrap();
        let g = t.grupos.iter().find(|g| g.documentos == ids).unwrap();
        assert_eq!((g.nombre.as_str(), g.origen.as_str()), ("Mi nombre", "propio"));
        poner_nombre(&con, &ids, "", "propio").unwrap(); // borrar el propio devuelve el propuesto
        assert!(calcular(&con, "m").unwrap().grupos.iter().any(|g| g.nombre == "Propuesto"));
        assert!(a_csv(&t).contains("Frankl, 2000"));
    }
}
