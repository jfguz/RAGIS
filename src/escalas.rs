//! Catálogo de escalas: qué cuestionarios aparecen en la biblioteca, en qué estudios, y con qué versión, muestra, fiabilidad
//! y factores en cada uno. Encontrarlas no usa IA (se buscan sus nombres y sus siglas); los datos los propone el modelo con
//! su cita, como en la matriz, y la persona los corrige.
use crate::estado::App;
use crate::matriz::{self, Celda, Columna};
use crate::texto;
use crate::util::{ahora, malo, no_existe, Res};
use regex::Regex;
use rusqlite::{params, Connection, OptionalExtension};
use serde_json::{json, Value};
use std::collections::{BTreeMap, HashMap, HashSet};
use std::sync::{Arc, OnceLock};

/// (id del campo, nombre, columna con cuyas pistas se busca, qué se pregunta)
pub const CAMPOS: [(&str, &str, &str, &str); 6] = [
    ("items", "Ítems y respuesta", "p_items", "cuántos ítems tiene {E} y cómo se responden, por ejemplo «10 ítems, Likert de 1 a 7»"),
    ("idioma", "Idioma o versión", "p_idioma", "en qué idioma o versión se aplicó {E} en este estudio, y quién la tradujo o adaptó si se dice"),
    ("pais", "País", "pais", "en qué país respondieron a {E} los participantes de este estudio"),
    ("muestra", "Muestra", "poblacion", "cuántas personas respondieron a {E} en este estudio y quiénes eran"),
    ("fiabilidad", "Fiabilidad", "p_fiabilidad", "qué fiabilidad obtuvo {E} en la muestra de este estudio (alfa, omega o test-retest, con su cifra); no la que dan otros estudios que cita"),
    ("factores", "Factores", "p_factores", "cuántos factores o subescalas de {E} encuentra o usa este estudio, y cuáles son"),
];

#[derive(Debug, Clone, PartialEq)]
pub struct Escala {
    pub id: i64,
    pub nombre: String,
    pub siglas: String,
}

impl Escala {
    /// Si un texto la nombra: por sus siglas (palabra entera, con mayúsculas) o por su nombre completo.
    fn menciones(&self, t: &str) -> usize {
        let siglas = if self.siglas.is_empty() { 0 } else { palabras(t).filter(|p| de_la_familia(p, &self.siglas)).count() };
        if siglas > 0 {
            return siglas;
        }
        let n = texto::normalizar(&self.nombre);
        if n.chars().count() < 8 { 0 } else { texto::normalizar(t).matches(&n).count() }
    }

    fn dicha(&self) -> String {
        if self.siglas.is_empty() { format!("la escala «{}»", self.nombre) } else { format!("la escala «{}» ({})", self.nombre, self.siglas) }
    }
}

fn palabras(t: &str) -> impl Iterator<Item = &str> {
    t.split(|c: char| !(c.is_alphanumeric() || c == '-')).map(|x| x.trim_matches('-')).filter(|x| !x.is_empty())
}

/// «MLQ-P» y «MLQ-10» son de «MLQ»; «MLQS» no.
fn de_la_familia(palabra: &str, siglas: &str) -> bool {
    palabra.strip_prefix(siglas).is_some_and(|r| r.is_empty() || r.starts_with('-'))
}

fn patrones() -> &'static [Regex; 2] {
    static RE: OnceLock<[Regex; 2]> = OnceLock::new();
    RE.get_or_init(|| {
        let siglas = r"\s*[\(\[]\s*(?:the\s+)?([A-Z][A-Za-z0-9]*(?:-[A-Za-z0-9]+)*)\s*[;,\)\]]";
        [
            Regex::new(&format!(r"((?:[A-Z][\p{{L}}’'-]*\s+(?:(?:of|in|and|the|for|to|with|on|at)\s+)*){{1,9}}(?:Scales?|Questionnaire|Inventory|Test|Index|Survey|Schedule|Checklist))(?:\s+for\s+[A-Z]\p{{L}}+)?{siglas}")).expect("patrón"),
            Regex::new(&format!(r"((?:Escala|Cuestionario|Inventario|Test|Índice|Prueba)\s+[\p{{L}}][\p{{L}}0-9 ,’'“”«»-]{{3,80}}?){siglas}")).expect("patrón"),
        ]
    })
}

/// Unas siglas son dos mayúsculas o más («PIL», «MLQ-SF», «PwC»), no una palabra con mayúscula.
fn son_siglas(s: &str) -> bool {
    (2..=12).contains(&s.chars().count()) && s.chars().filter(|c| c.is_uppercase()).count() >= 2 && !matches!(s, "II" | "III" | "IV" | "CI" | "SD" | "DE" | "IC" | "US" | "UK" | "USA" | "CFA" | "EFA")
}

/// Las escalas que un texto presenta con su nombre y sus siglas: (siglas, nombre).
pub fn presentadas(t: &str) -> Vec<(String, String)> {
    let llano = t.split_whitespace().collect::<Vec<_>>().join(" ");
    let mut v = vec![];
    for re in patrones() {
        for c in re.captures_iter(&llano) {
            let siglas = c[2].to_string();
            // fuera el artículo o el verbo con que empieza la frase: «The Purpose…», «Using the Purpose…»
            let mut nombre = c[1].trim().trim_matches(['“', '”', '«', '»', ',']).to_string();
            while let Some((primera, resto)) = nombre.split_once(' ') {
                if ["The", "A", "An", "Using", "And", "In", "On", "With", "Both", "Our", "This", "Spanish", "Version"].contains(&primera) && resto.split(' ').count() > 1 {
                    nombre = resto.trim_start_matches("the ").to_string();
                } else {
                    break;
                }
            }
            if son_siglas(&siglas) && nombre.chars().count() <= 120 {
                v.push((siglas, nombre));
            }
        }
    }
    v
}

/// (documento, sección, texto)
fn pasajes(con: &Connection) -> Res<Vec<(i64, String, String)>> {
    let v: Vec<(i64, String, String)> = con
        .prepare("SELECT p.doc_id, p.seccion, p.texto FROM pasajes p JOIN documentos d ON d.id=p.doc_id WHERE d.propio=0 ORDER BY p.doc_id, p.id")?
        .query_map([], |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?)))?
        .collect::<Result<_, _>>()?;
    Ok(v.into_iter().filter(|x| !texto::seccion_excluida(&x.1)).collect())
}

/// Las escalas que aparecen en la biblioteca y aún no están en el catálogo, con en cuántos documentos.
pub fn detectadas(con: &Connection) -> Res<Vec<Value>> {
    let ps = pasajes(con)?;
    let mut nombres: HashMap<String, BTreeMap<String, usize>> = HashMap::new();
    for (_, _, t) in &ps {
        for (s, n) in presentadas(t) {
            *nombres.entry(s).or_default().entry(n).or_default() += 1;
        }
    }
    let ya: HashSet<String> = catalogo(con)?.into_iter().map(|e| e.siglas).collect();
    let mut docs: HashMap<&str, HashSet<i64>> = HashMap::new();
    for (d, _, t) in &ps {
        for p in palabras(t) {
            if let Some((s, _)) = nombres.get_key_value(p) {
                docs.entry(s).or_default().insert(*d);
            }
        }
    }
    let mut v: Vec<(usize, String, String)> = nombres
        .iter()
        .filter(|(s, _)| !ya.contains(*s))
        .map(|(s, n)| {
            // el nombre que más se repite; a igualdad, el más largo
            let nombre = n.iter().max_by_key(|(k, c)| (**c, k.chars().count())).map(|x| x.0.clone()).unwrap_or_default();
            (docs.get(s.as_str()).map_or(0, |d| d.len()), s.clone(), nombre)
        })
        .collect();
    v.sort_by(|a, b| b.0.cmp(&a.0).then(a.1.cmp(&b.1)));
    Ok(v.into_iter().map(|(n, s, nombre)| json!({"siglas": s, "nombre": nombre, "documentos": n})).collect())
}

pub fn catalogo(con: &Connection) -> Res<Vec<Escala>> {
    Ok(con.prepare("SELECT id, nombre, siglas FROM escalas ORDER BY nombre COLLATE ES")?.query_map([], |r| Ok(Escala { id: r.get(0)?, nombre: r.get(1)?, siglas: r.get(2)? }))?.collect::<Result<_, _>>()?)
}

pub fn listar(con: &Connection) -> Res<Vec<Value>> {
    Ok(con
        .prepare("SELECT id, nombre, siglas, nota, (SELECT count(*) FROM escala_usos u WHERE u.escala_id=e.id) FROM escalas e ORDER BY nombre COLLATE ES")?
        .query_map([], |r| Ok(json!({"id": r.get::<_, i64>(0)?, "nombre": r.get::<_, String>(1)?, "siglas": r.get::<_, String>(2)?, "nota": r.get::<_, String>(3)?, "estudios": r.get::<_, i64>(4)?})))?
        .collect::<Result<_, _>>()?)
}

fn una(con: &Connection, id: i64) -> Res<Escala> {
    catalogo(con)?.into_iter().find(|e| e.id == id).ok_or_else(|| no_existe("Esa escala ya no está en el catálogo."))
}

pub fn guardar(con: &Connection, id: Option<i64>, nombre: &str, siglas: &str, nota: &str) -> Res<i64> {
    let (nombre, siglas) = (nombre.trim(), siglas.trim());
    if nombre.chars().count() < 3 || nombre.chars().count() > 200 || siglas.chars().count() > 20 {
        return Err(malo("Escribe el nombre de la escala (y sus siglas, si tiene)."));
    }
    let repetida = catalogo(con)?.into_iter().any(|e| Some(e.id) != id && (texto::normalizar(&e.nombre) == texto::normalizar(nombre) || (!siglas.is_empty() && e.siglas == siglas)));
    if repetida {
        return Err(malo("Esa escala ya está en el catálogo."));
    }
    let nota: String = nota.trim().chars().take(4000).collect();
    match id {
        Some(i) => {
            if con.execute("UPDATE escalas SET nombre=?, siglas=?, nota=? WHERE id=?", params![nombre, siglas, nota, i])? == 0 {
                return Err(no_existe("Esa escala ya no está en el catálogo."));
            }
            Ok(i)
        }
        None => {
            con.execute("INSERT INTO escalas(nombre, siglas, nota, creada) VALUES (?,?,?,?)", params![nombre, siglas, nota, ahora()])?;
            Ok(con.last_insert_rowid())
        }
    }
}

/// La escala con los estudios que la nombran (los más, primero) y los datos que ya se sacaron de cada uno.
pub fn ver(con: &Connection, id: i64) -> Res<Value> {
    let e = una(con, id)?;
    let ps = pasajes(con)?;
    let con_metodo: HashSet<i64> = ps.iter().filter(|p| p.1 == "Método").map(|p| p.0).collect();
    // un estudio que la aplica la nombra en su método; el que solo la cita, no. Sin apartados, donde se habla de ítems o de alfa
    let (mut menciones, mut aplicada, mut por_nombre) = (HashMap::<i64, usize>::new(), HashSet::new(), HashSet::new());
    for (d, seccion, t) in &ps {
        let n = e.menciones(t);
        if n == 0 {
            continue;
        }
        *menciones.entry(*d).or_default() += n;
        let llano = texto::normalizar(t);
        if seccion == "Método" || (!con_metodo.contains(d) && ["cronbach", "likert", " items", "omega de"].iter().any(|x| llano.contains(x))) {
            aplicada.insert(*d);
        }
        if llano.contains(&texto::normalizar(&e.nombre)) || ["test", "scale", "escala"].iter().any(|x| llano.contains(&format!("{} {x}", texto::normalizar(&e.siglas))) || llano.contains(&format!("{}-{x}", texto::normalizar(&e.siglas)))) {
            por_nombre.insert(*d);
        }
    }
    let usos: HashMap<i64, Value> = con
        .prepare("SELECT doc_id, campos FROM escala_usos WHERE escala_id=?")?
        .query_map([id], |r| Ok((r.get(0)?, serde_json::from_str(&r.get::<_, String>(1)?).unwrap_or_default())))?
        .collect::<Result<_, _>>()?;
    let mut st = con.prepare("SELECT titulo, autores, anio FROM documentos WHERE id=?")?;
    let mut ids: Vec<i64> = menciones.keys().chain(usos.keys()).copied().collect::<HashSet<_>>().into_iter().collect();
    ids.sort_by_key(|d| (std::cmp::Reverse(usos.contains_key(d)), std::cmp::Reverse(aplicada.contains(d)), std::cmp::Reverse(menciones.get(d).copied().unwrap_or(0)), *d));
    let estudios: Vec<Value> = ids
        .into_iter()
        .map(|d| {
            let (t, a, y): (String, String, Option<i64>) = st.query_row([d], |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?)))?;
            Ok(json!({"id": d, "titulo": t, "autores": a, "anio": y, "menciones": menciones.get(&d).copied().unwrap_or(0), "aplicada": aplicada.contains(&d), "solo_siglas": !por_nombre.contains(&d), "campos": usos.get(&d)}))
        })
        .collect::<Result<_, rusqlite::Error>>()?;
    let nota: String = con.query_row("SELECT nota FROM escalas WHERE id=?", [id], |r| r.get(0))?;
    Ok(json!({"id": e.id, "nombre": e.nombre, "siglas": e.siglas, "nota": nota, "estudios": estudios, "campos": CAMPOS.map(|c| json!({"id": c.0, "nombre": c.1}))}))
}

fn poner(con: &Connection, escala: i64, doc: i64, campo: &str, c: &Celda) -> Res<()> {
    let antes: Option<String> = con.query_row("SELECT campos FROM escala_usos WHERE escala_id=? AND doc_id=?", params![escala, doc], |r| r.get(0)).optional()?;
    let mut v: Value = antes.and_then(|x| serde_json::from_str(&x).ok()).unwrap_or_else(|| json!({}));
    v[campo] = json!({"valor": c.valor, "cita": c.cita, "pagina": c.pagina, "estado": c.estado});
    con.execute("INSERT INTO escala_usos(escala_id, doc_id, campos, fecha) VALUES (?1,?2,?3,?4) ON CONFLICT(escala_id, doc_id) DO UPDATE SET campos=?3, fecha=?4", params![escala, doc, v.to_string(), ahora()])?;
    Ok(())
}

/// Lo que la persona corrige o confirma. La cita se conserva: sigue siendo de donde salió.
pub fn corregir(con: &Connection, escala: i64, doc: i64, campo: &str, valor: &str) -> Res<()> {
    if !CAMPOS.iter().any(|c| c.0 == campo) {
        return Err(malo("Ese dato no está en el catálogo."));
    }
    let campos: Option<String> = con.query_row("SELECT campos FROM escala_usos WHERE escala_id=? AND doc_id=?", params![escala, doc], |r| r.get(0)).optional()?;
    let v: Value = campos.and_then(|x| serde_json::from_str(&x).ok()).unwrap_or_default();
    let c = Celda { valor: valor.trim().chars().take(600).collect(), cita: v[campo]["cita"].as_str().unwrap_or("").into(), pagina: v[campo]["pagina"].as_i64(), estado: "corregida".into() };
    poner(con, escala, doc, campo, &c)
}

pub fn quitar_uso(con: &Connection, escala: i64, doc: i64) -> Res<()> {
    con.execute("DELETE FROM escala_usos WHERE escala_id=? AND doc_id=?", params![escala, doc])?;
    Ok(())
}

pub fn borrar(con: &Connection, id: i64) -> Res<()> {
    if con.execute("DELETE FROM escalas WHERE id=?", [id])? == 0 {
        return Err(no_existe("Esa escala ya no está en el catálogo."));
    }
    Ok(())
}

pub fn csv(con: &Connection, id: i64) -> Res<String> {
    let e = ver(con, id)?;
    let mut filas = vec![["Estudio", "Título"].into_iter().map(String::from).chain(CAMPOS.iter().flat_map(|c| [c.1.to_string(), format!("{}: página", c.1), format!("{}: cita", c.1)])).collect::<Vec<_>>()];
    for s in e["estudios"].as_array().into_iter().flatten().filter(|s| !s["campos"].is_null()) {
        let mut f = vec![crate::mapa::citas::cita(s["autores"].as_str().unwrap_or(""), s["anio"].as_i64(), s["titulo"].as_str().unwrap_or("")), s["titulo"].as_str().unwrap_or("").to_string()];
        for c in CAMPOS {
            let x = &s["campos"][c.0];
            f.extend([x["valor"].as_str().unwrap_or("").to_string(), x["pagina"].as_i64().map(|p| p.to_string()).unwrap_or_default(), x["cita"].as_str().unwrap_or("").to_string()]);
        }
        filas.push(f);
    }
    Ok(filas.iter().map(|f| crate::formatos::csv(f)).collect::<Vec<_>>().join("\n") + "\n")
}

/// Saca los datos de la escala de cada documento pedido. Lo que la persona corrigió no se toca.
pub async fn sacar(app: &Arc<App>, id: i64, docs: Vec<i64>, parar: impl Fn() -> bool + Sync, avanzar: impl Fn(usize, usize) + Sync) -> Result<usize, String> {
    let e = app.bd(move |c| una(c, id)).await.map_err(|x| x.1)?;
    let ia = app.ia("Proponer los datos de una escala en cada estudio");
    let mut hechos = 0;
    for doc in &docs {
        if parar() {
            break;
        }
        avanzar(hechos, docs.len());
        let doc = *doc;
        let ya: Value = app.bd(move |c| Ok(c.query_row("SELECT campos FROM escala_usos WHERE escala_id=? AND doc_id=?", params![id, doc], |r| r.get::<_, String>(0)).optional()?)).await.map_err(|x| x.1)?.and_then(|x| serde_json::from_str(&x).ok()).unwrap_or_default();
        let columnas: Vec<Columna> = CAMPOS.iter().filter(|c| ya[c.0]["estado"] != "corregida").map(|c| Columna { id: c.2.into(), nombre: c.1.into(), pregunta: c.3.replace("{E}", &e.dicha()), tipo: "propia".into() }).collect();
        let lista = |col: &str, mut c: Celda| -> Res<()> {
            // sin una cita que lo muestre no entra: el modelo rellena con lo que sabe de la escala
            if c.cita.is_empty() {
                c = Celda { estado: "no_consta".into(), ..Default::default() };
            }
            let campo = CAMPOS.iter().find(|x| x.2 == col).map_or(col, |x| x.0);
            poner(&*app.conexion()?, id, doc, campo, &c)
        };
        matriz::de_los_que_hablan_de(app, &ia, doc, &|t| e.menciones(t) > 0, &columnas, &parar, &lista).await?;
        hechos += 1;
    }
    if hechos > 0 {
        crate::usos::anotar(app, "Proponer los datos de una escala en cada estudio", &format!("{hechos} estudios")).await;
    }
    Ok(hechos)
}

#[cfg(test)]
mod pruebas {
    use super::*;

    #[test]
    fn encuentra_las_escalas_por_su_nombre_y_sus_siglas() {
        let v = presentadas("Participants completed the Meaning in Life Questionnaire (MLQ; Steger et al., 2006) and the Purpose in\nLife Test (PIL). La Escala de Satisfacción con la Vida (SWLS) tiene cinco ítems. The Index (II) and a Confirmatory Factor Analysis (CFA).");
        assert_eq!(v, [("MLQ", "Meaning in Life Questionnaire"), ("PIL", "Purpose in Life Test"), ("SWLS", "Escala de Satisfacción con la Vida")].map(|(a, b)| (a.to_string(), b.to_string())));
        let e = Escala { id: 1, nombre: "Meaning in Life Questionnaire".into(), siglas: "MLQ".into() };
        assert_eq!(e.menciones("El MLQ y el MLQ-P; no el MLQS."), 2);
        assert_eq!(e.menciones("We used the meaning in life questionnaire."), 1);
        assert_eq!(e.menciones("mlq"), 0);
    }

    #[test]
    fn catalogo_con_sus_estudios() {
        let con = crate::db::de_prueba("escalas");
        con.execute_batch(
            "INSERT INTO documentos(id,tipo,titulo,autores,anio,creado,modificado) VALUES (1,'texto','Uno','Paz, L.',2019,0,0),(2,'texto','Dos','Soto, A.',2020,0,0);
             INSERT INTO pasajes(id,doc_id,orden,pagina,seccion,texto) VALUES (1,1,0,2,'Método','Se aplicó el Purpose in Life Test (PIL). El PIL tiene 20 ítems.'),(2,2,0,1,'','Otros usan el PIL.'),(3,2,1,9,'Referencias','Satisfaction With Life Scale (SWLS)');",
        )
        .unwrap();
        let d = detectadas(&con).unwrap();
        assert_eq!(d, vec![json!({"siglas": "PIL", "nombre": "Purpose in Life Test", "documentos": 2})]);
        let id = guardar(&con, None, "Purpose in Life Test", "PIL", "").unwrap();
        assert!(guardar(&con, None, "Otro nombre", "PIL", "").is_err() && detectadas(&con).unwrap().is_empty());
        poner(&con, id, 1, "items", &Celda { valor: "20 ítems".into(), cita: "El PIL tiene 20 ítems.".into(), pagina: Some(2), estado: "comprobada".into() }).unwrap();
        corregir(&con, id, 1, "items", "20 ítems, 1 a 7").unwrap();
        assert!(corregir(&con, id, 1, "otro", "x").is_err());
        let v = ver(&con, id).unwrap();
        assert_eq!((v["estudios"][0]["id"].as_i64(), v["estudios"][0]["menciones"].as_u64(), v["estudios"][1]["menciones"].as_u64()), (Some(1), Some(2), Some(1)));
        // «Uno» la aplica (la nombra en su método); «Dos» solo la cita, y solo por sus siglas
        assert_eq!([0, 1].map(|i| (v["estudios"][i]["aplicada"].as_bool().unwrap(), v["estudios"][i]["solo_siglas"].as_bool().unwrap())), [(true, false), (false, true)]);
        assert_eq!(v["estudios"][0]["campos"]["items"], json!({"valor": "20 ítems, 1 a 7", "cita": "El PIL tiene 20 ítems.", "pagina": 2, "estado": "corregida"}));
        assert!(csv(&con, id).unwrap().contains("20 ítems, 1 a 7"));
    }
}
