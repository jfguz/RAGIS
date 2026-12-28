//! Revisión sistemática: registros importados, duplicados, cribado en dos fases y PRISMA 2020.
use crate::formatos::{self, Referencia};
use crate::util::{ahora, malo, no_existe, Res};
use rusqlite::{params, Connection, OptionalExtension};
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};
use std::collections::HashMap;

pub mod criterios;
pub mod diferencias;
pub mod duplicados;
pub mod importaciones;
mod prisma;
pub use duplicados::importar_de;
pub use importaciones::Importacion;
pub use prisma::{poner_fuera, prisma, prisma_para, prisma_svg, Fuera, Prisma};

#[derive(Serialize, Deserialize, Default, Clone, Debug)]
#[serde(default)]
pub struct Revision {
    pub id: i64,
    pub nombre: String,
    pub pregunta: String,
    pub incluir: String,
    pub excluir: String,
    pub creada: i64,
    /// Los que valieron antes, del más antiguo al último. Solo se leen.
    pub criterios_antes: Vec<criterios::Anteriores>,
    /// Por qué se cambian la pregunta o los criterios, y quién: solo al guardar.
    #[serde(skip_serializing)]
    pub motivo: String,
    #[serde(skip)]
    pub quien: String,
}

pub fn guardar(con: &Connection, r: &Revision) -> Res<Revision> {
    let nombre = r.nombre.trim();
    if nombre.is_empty() {
        return Err(malo("La revisión necesita un nombre."));
    }
    let id = if r.id == 0 {
        con.execute(
            "INSERT INTO revisiones(nombre, pregunta, incluir, excluir, creada) VALUES (?,?,?,?,?)",
            params![nombre, r.pregunta.trim(), r.incluir.trim(), r.excluir.trim(), ahora()],
        )?;
        con.last_insert_rowid()
    } else {
        let mut antes = obtener(con, r.id)?;
        let cambio = criterios::al_cambiar(con, &antes, r)?;
        antes.criterios_antes.extend(cambio);
        con.execute(
            "UPDATE revisiones SET nombre=?, pregunta=?, incluir=?, excluir=?, criterios_antes=? WHERE id=?",
            params![nombre, r.pregunta.trim(), r.incluir.trim(), r.excluir.trim(), json!(antes.criterios_antes).to_string(), r.id],
        )?;
        r.id
    };
    obtener(con, id)
}

pub fn obtener(con: &Connection, id: i64) -> Res<Revision> {
    con.query_row("SELECT id, nombre, pregunta, incluir, excluir, creada, criterios_antes FROM revisiones WHERE id=?", [id], |f| {
        Ok(Revision { id: f.get(0)?, nombre: f.get(1)?, pregunta: f.get(2)?, incluir: f.get(3)?, excluir: f.get(4)?, creada: f.get(5)?, criterios_antes: serde_json::from_str(&f.get::<_, String>(6)?).unwrap_or_default(), ..Default::default() })
    })
    .optional()?
    .ok_or_else(|| no_existe("No existe esa revisión."))
}

pub fn listar(con: &Connection) -> Res<Vec<Value>> {
    let mut st = con.prepare("SELECT id FROM revisiones ORDER BY id DESC")?;
    let ids: Vec<i64> = st.query_map([], |r| r.get(0))?.collect::<Result<_, _>>()?;
    ids.into_iter().map(|id| Ok(json!({"revision": obtener(con, id)?, "prisma": prisma(con, id)?}))).collect()
}

pub fn borrar(con: &Connection, id: i64) -> Res<()> {
    if con.execute("DELETE FROM revisiones WHERE id=?", [id])? == 0 {
        return Err(no_existe("No existe esa revisión."));
    }
    Ok(())
}

/// Añade registros de una base de la que solo se sabe el nombre.
pub fn importar(con: &mut Connection, rev: i64, refs: &[Referencia], base: &str) -> Res<Value> {
    importar_de(con, rev, refs, &Importacion::de(base))
}

#[derive(Default, Serialize, Debug, Clone)]
pub struct Registro {
    pub id: i64,
    pub titulo: String,
    pub autores: String,
    pub anio: Option<i64>,
    pub doi: String,
    pub revista: String,
    pub resumen: String,
    /// «biblioteca»: es el que alguien guardó en la biblioteca y puede no ser el de la revista.
    pub resumen_de: &'static str,
    pub fuente: String,
    pub duplicado_de: Option<i64>,
    /// Título y base del registro del que es duplicado.
    pub original: String,
    /// Otra publicación del mismo estudio.
    pub estudio_de: Option<i64>,
    pub decision_ta: String,
    pub razon_ta: String,
    pub decision_ft: String,
    pub razon_ft: String,
    /// Quién tomó la última decisión, en un servidor de equipos.
    pub quien: String,
    #[serde(skip)]
    pub mas: Mas,
}

/// Lo que no hace falta para cribar pero sí para citarlo: si se pierde, un libro sale de la revisión como un artículo.
#[derive(Serialize, serde::Deserialize, Debug, Clone, Default, PartialEq)]
#[serde(default)]
pub struct Mas {
    pub tipo: String,
    pub volumen: String,
    pub numero: String,
    pub paginas: String,
    pub otro_id: String,
    #[serde(flatten)]
    pub libro: formatos::Libro,
}

impl Mas {
    pub fn de(r: &Referencia) -> String {
        let m = Mas { tipo: r.tipo.clone(), volumen: r.volumen.clone(), numero: r.numero.clone(), paginas: r.paginas.clone(), otro_id: r.otro_id.clone(), libro: r.libro.clone() };
        if m == Mas::default() { String::new() } else { serde_json::to_string(&m).unwrap_or_default() }
    }
}

/// Con el resumen que haya: el suyo, el de la ficha de la biblioteca (el de la revista) o el de un duplicado.
const COL_REG: &str = "id, titulo, autores, anio, doi, revista, resumen, fuente, duplicado_de, decision_ta, razon_ta, decision_ft, razon_ft, estudio_de,
    CASE WHEN resumen='' OR fuente='Biblioteca' THEN (SELECT json_extract(d.ficha, '$.resumen') FROM documentos d WHERE d.doi<>'' AND lower(d.doi)=lower(registros.doi) AND d.ficha<>'') END,
    CASE WHEN resumen='' THEN (SELECT x.resumen FROM registros x WHERE x.duplicado_de=registros.id AND x.resumen<>'' LIMIT 1) END,
    (SELECT o.titulo || ' (' || o.fuente || ')' FROM registros o WHERE o.id=registros.duplicado_de), mas,
    CASE WHEN decision_ft<>'' THEN quien_ft WHEN decision_ta<>'' THEN quien_ta ELSE '' END";

fn fila_reg(f: &rusqlite::Row) -> rusqlite::Result<Registro> {
    let (propio, fuente): (String, String) = (f.get(6)?, f.get(7)?);
    let hay = |i: usize| -> rusqlite::Result<Option<String>> { Ok(f.get::<_, Option<String>>(i)?.filter(|x| !x.trim().is_empty())) };
    let (resumen, resumen_de) = match (hay(14)?, hay(15)?) {
        (Some(r), _) => (r, "revista"),
        (None, Some(r)) => (r, ""),
        _ if fuente == "Biblioteca" && !propio.is_empty() => (propio, "biblioteca"),
        _ => (propio, ""),
    };
    Ok(Registro {
        id: f.get(0)?,
        titulo: f.get(1)?,
        autores: f.get(2)?,
        anio: f.get(3)?,
        doi: f.get(4)?,
        revista: f.get(5)?,
        resumen,
        resumen_de,
        fuente,
        duplicado_de: f.get(8)?,
        decision_ta: f.get(9)?,
        razon_ta: f.get(10)?,
        decision_ft: f.get(11)?,
        razon_ft: f.get(12)?,
        estudio_de: f.get(13)?,
        original: hay(16)?.unwrap_or_default(),
        mas: serde_json::from_str(&f.get::<_, String>(17)?).unwrap_or_default(),
        quien: f.get(18)?,
    })
}

/// Vista: todos | pendientes_ta | incluidos_ta | excluidos_ta | pendientes_ft | incluidos | excluidos_ft | sin_acceso | duplicados
pub fn registros(con: &Connection, rev: i64, vista: &str) -> Res<Vec<Registro>> {
    let cond = match vista {
        "duplicados" => "duplicado_de IS NOT NULL",
        "pendientes_ta" => "duplicado_de IS NULL AND decision_ta=''",
        "incluidos_ta" => "duplicado_de IS NULL AND decision_ta='incluir'",
        "excluidos_ta" => "duplicado_de IS NULL AND decision_ta='excluir'",
        "pendientes_ft" => "duplicado_de IS NULL AND decision_ta='incluir' AND decision_ft=''",
        "incluidos" => "duplicado_de IS NULL AND decision_ta='incluir' AND decision_ft='incluir'",
        "excluidos_ft" => "duplicado_de IS NULL AND decision_ta='incluir' AND decision_ft='excluir'",
        "sin_acceso" => "duplicado_de IS NULL AND decision_ta='incluir' AND decision_ft='sin_acceso'",
        _ => "duplicado_de IS NULL",
    };
    let mut st = con.prepare(&format!("SELECT {COL_REG} FROM registros WHERE revision_id=? AND {cond} ORDER BY id"))?;
    let filas = st.query_map([rev], fila_reg)?;
    Ok(filas.collect::<Result<_, _>>()?)
}

/// Decisión humana. fase: ta (título/resumen) o ft (texto completo); decisión: incluir | excluir | «» (deshacer).
/// Excluir en texto completo exige una razón (PRISMA la pide). «sin_acceso»: no se consiguió leerlo, que no es excluirlo.
pub fn decidir(con: &Connection, reg: i64, fase: &str, decision: &str, razon: &str) -> Res<Registro> {
    if !["incluir", "excluir", ""].contains(&decision) && (fase, decision) != ("ft", "sin_acceso") {
        return Err(malo("La decisión debe ser «incluir», «excluir» o vacía."));
    }
    let r = con
        .query_row(&format!("SELECT {COL_REG} FROM registros WHERE id=?"), [reg], fila_reg)
        .optional()?
        .ok_or_else(|| no_existe("No existe ese registro."))?;
    if r.duplicado_de.is_some() {
        return Err(malo("Ese registro es un duplicado: no se criba."));
    }
    match fase {
        "ta" => {
            // si se deja de incluir, la decisión de texto completo ya no aplica
            if decision != "incluir" {
                con.execute("UPDATE registros SET decision_ft='', razon_ft='', quien_ft='' WHERE id=?", [reg])?;
            }
            con.execute("UPDATE registros SET decision_ta=?, razon_ta=? WHERE id=?", params![decision, razon.trim(), reg])?;
        }
        "ft" => {
            if r.decision_ta != "incluir" {
                return Err(malo("Solo se evalúa a texto completo lo incluido en el cribado por título y resumen."));
            }
            if decision == "excluir" && razon.trim().is_empty() {
                return Err(malo("Indica la razón de exclusión (PRISMA la pide para el texto completo)."));
            }
            con.execute("UPDATE registros SET decision_ft=?, razon_ft=? WHERE id=?", params![decision, razon.trim(), reg])?;
        }
        _ => return Err(malo("La fase debe ser «ta» o «ft».")),
    }
    Ok(con.query_row(&format!("SELECT {COL_REG} FROM registros WHERE id=?"), [reg], fila_reg)?)
}

/// Lo que decidió cada quien en un registro y una fase: la segunda persona, la primera antes de acordar y lo acordado.
fn de_cada_quien(con: &Connection, rev: i64) -> Res<HashMap<(i64, String, u8), String>> {
    let mut m: HashMap<(i64, String, u8), String> = HashMap::new();
    let mut st = con.prepare("SELECT d.registro_id, d.fase, d.revisor, d.decision, d.razon FROM decisiones d JOIN registros r ON r.id=d.registro_id WHERE r.revision_id=? ORDER BY d.fecha, d.revisor")?;
    let filas = st.query_map([rev], |r| Ok((r.get(0)?, r.get(1)?, r.get::<_, String>(2)?, r.get::<_, String>(3)?, r.get::<_, String>(4)?)))?;
    for f in filas {
        let (id, fase, quien, decision, razon) = f?;
        let (que, nombre) = match quien.as_str() {
            "" => (1, String::new()),
            "=" => (2, String::new()),
            _ => (0, format!("{quien}: ")),
        };
        let v = m.entry((id, fase, que)).or_default();
        *v = format!("{v}{}{nombre}{decision}{}", if v.is_empty() { "" } else { "; " }, if razon.is_empty() { razon } else { format!(" ({razon})") });
    }
    Ok(m)
}

pub fn csv(con: &Connection, rev: i64) -> Res<String> {
    let quien: HashMap<i64, (String, String)> =
        con.prepare("SELECT id, quien_ta, quien_ft FROM registros WHERE revision_id=?")?.query_map([rev], |r| Ok((r.get(0)?, (r.get(1)?, r.get(2)?))))?.collect::<Result<_, _>>()?;
    let mut cada = de_cada_quien(con, rev)?;
    let mut st = con.prepare(&format!("SELECT {COL_REG} FROM registros WHERE revision_id=? ORDER BY id"))?;
    let filas: Vec<Registro> = st.query_map([rev], fila_reg)?.collect::<Result<_, _>>()?;
    let mut s = formatos::csv(&[
        "id", "titulo", "autores", "anio", "doi", "revista", "fuente", "duplicado_de", "decision_titulo_resumen", "razon_titulo_resumen",
        "decision_texto_completo", "razon_texto_completo", "mismo_estudio_que",
        "quien_titulo_resumen", "quien_texto_completo", "segunda_persona_titulo_resumen", "antes_de_acordar_titulo_resumen", "acordado_titulo_resumen",
        "segunda_persona_texto_completo", "antes_de_acordar_texto_completo", "acordado_texto_completo",
    ].map(String::from));
    s.push('\n');
    for r in filas {
        let (ta, ft) = quien.get(&r.id).cloned().unwrap_or_default();
        let mut de = |fase: &str, que| cada.remove(&(r.id, fase.to_string(), que)).unwrap_or_default();
        let otras = [de("ta", 0), de("ta", 1), de("ta", 2), de("ft", 0), de("ft", 1), de("ft", 2)];
        let [a, b, c, d, e, f] = otras;
        s.push_str(&formatos::csv(&[
            r.id.to_string(), r.titulo, r.autores, r.anio.map(|a| a.to_string()).unwrap_or_default(), r.doi, r.revista, r.fuente,
            r.duplicado_de.map(|d| d.to_string()).unwrap_or_default(), r.decision_ta, r.razon_ta, r.decision_ft, r.razon_ft,
            r.estudio_de.map(|d| d.to_string()).unwrap_or_default(), ta, ft, a, b, c, d, e, f,
        ]));
        s.push('\n');
    }
    Ok(s)
}

pub fn a_referencia(r: &Registro) -> Referencia {
    Referencia {
        apuntes: Default::default(),
        etiquetas: String::new(),
        titulo: r.titulo.clone(),
        autores: r.autores.clone(),
        anio: r.anio,
        doi: r.doi.clone(),
        revista: r.revista.clone(),
        resumen: r.resumen.clone(),
        tipo: if r.mas.tipo.is_empty() { "article".into() } else { r.mas.tipo.clone() },
        volumen: r.mas.volumen.clone(),
        numero: r.mas.numero.clone(),
        paginas: r.mas.paginas.clone(),
        otro_id: r.mas.otro_id.clone(),
        libro: r.mas.libro.clone(),
        clave: String::new(),
    }
}

#[cfg(test)]
mod pruebas {
    use super::*;

    fn base() -> Connection {
        let dir = std::env::temp_dir().join(format!("rr-rev-{}", crate::util::unico()));
        std::fs::create_dir_all(&dir).unwrap();
        let ruta = dir.join("ragis.sqlite");
        crate::db::preparar(&ruta).unwrap();
        crate::db::abrir(&ruta).unwrap()
    }

    fn r(t: &str, doi: &str, anio: i64) -> Referencia {
        Referencia { titulo: t.into(), doi: doi.into(), anio: Some(anio), ..Default::default() }
    }

    #[test]
    fn flujo_completo() {
        let mut con = base();
        assert!(guardar(&con, &Revision::default()).is_err());
        let rev = guardar(&con, &Revision { nombre: "Sentido de vida".into(), pregunta: "¿?".into(), ..Default::default() }).unwrap();
        let lote1 = [r("Uno", "10.1/a", 2020), r("Dos", "", 2021), r("Tres", "10.1/c", 2022)];
        let n = |v: Value| (v["nuevos"].as_i64(), v["duplicados"].as_i64());
        assert_eq!(n(importar(&mut con, rev.id, &lote1, "RIS").unwrap()), (Some(3), Some(0)));
        // mismo DOI con otro título; mismo título y año sin DOI; título igual con DOI nuevo pero el original no tenía DOI
        let lote2 = [r("Uno (versión)", "https://doi.org/10.1/A", 2020), r("dos!", "", 2021), r("Cuatro", "", 2019)];
        assert_eq!(n(importar(&mut con, rev.id, &lote2, "OpenAlex").unwrap()), (Some(1), Some(2)));
        let regs = registros(&con, rev.id, "todos").unwrap();
        assert_eq!(regs.len(), 4);
        let id = |t: &str| regs.iter().find(|x| x.titulo == t).unwrap().id;
        assert!(decidir(&con, id("Uno"), "ft", "incluir", "").is_err()); // primero título/resumen
        decidir(&con, id("Uno"), "ta", "incluir", "").unwrap();
        decidir(&con, id("Dos"), "ta", "incluir", "").unwrap();
        decidir(&con, id("Tres"), "ta", "excluir", "otra población").unwrap();
        decidir(&con, id("Uno"), "ft", "incluir", "").unwrap();
        assert!(decidir(&con, id("Dos"), "ft", "excluir", " ").is_err()); // falta la razón
        decidir(&con, id("Dos"), "ft", "excluir", "Sin datos de sentido de vida").unwrap();
        let p = prisma(&con, rev.id).unwrap();
        assert_eq!((p.total.identificados, p.total.duplicados, p.total.cribados, p.total.excluidos_ta, p.total.pendientes_ta), (6, 2, 4, 1, 1));
        assert_eq!((p.total.a_texto_completo, p.total.evaluados_ft, p.total.excluidos_ft, p.total.incluidos, p.total.pendientes_ft), (2, 2, 1, 1, 0));
        assert_eq!(p.total.razones_ft, vec![("Sin datos de sentido de vida".to_string(), 1)]);
        assert_eq!(p.total.por_fuente, vec![("OpenAlex".to_string(), 3), ("RIS".to_string(), 3)]);
        // deshacer la inclusión en título/resumen borra la decisión de texto completo
        decidir(&con, id("Uno"), "ta", "", "").unwrap();
        assert_eq!(prisma(&con, rev.id).unwrap().total.incluidos, 0);
        let svg = prisma_svg(&p, "Sentido <vida>", false);
        assert!(svg.starts_with("<svg") && svg.contains("Estudios incluidos en la revisión (n = 1)") && svg.contains("Sentido &lt;vida&gt;"));
        let c = csv(&con, rev.id).unwrap();
        assert_eq!(c.lines().count(), 7);
        borrar(&con, rev.id).unwrap();
        assert_eq!(con.query_row("SELECT count(*) FROM registros", [], |r| r.get::<_, i64>(0)).unwrap(), 0);
    }
}
