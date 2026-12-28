//! Ética y prerregistro: qué pide cada país según lo que hace el estudio, el protocolo para el comité, la hoja de
//! información y el plan que se registra antes de empezar. El texto es de la persona: aquí no interviene ninguna IA.
pub mod hoja;
pub mod informe;

use crate::proyecto::Proyecto;
use crate::tesis::{self, Nodo};
use crate::util::{ahora, malo, no_existe, sha256, Res};
use rusqlite::{params, Connection, OptionalExtension};
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};
use std::collections::{BTreeMap, BTreeSet};
use std::sync::LazyLock;

/// Un texto en los dos idiomas.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct Par {
    pub es: String,
    pub en: String,
}

impl Par {
    pub fn en(&self, ingles: bool) -> &str {
        if ingles {
            &self.en
        } else {
            &self.es
        }
    }
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Campo {
    pub id: String,
    pub nombre: Par,
    #[serde(default)]
    pub ayuda: Par,
    /// `linea` o `texto`: cuánto espacio se le da.
    #[serde(default)]
    pub tipo: String,
    /// Situaciones en las que hace falta; vacío, siempre.
    #[serde(default)]
    pub si: Vec<String>,
    /// En una plantilla de prerregistro: 1 si es obligatorio.
    #[serde(default)]
    pub pide: u8,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Fuente {
    pub id: String,
    pub pais: String,
    pub nombre: Par,
    pub url: String,
    pub estado: Par,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Exigencia {
    pub id: String,
    pub fuente: String,
    pub articulo: String,
    pub apartado: String,
    /// Basta con una. Con «+», todas a la vez.
    pub si: Vec<String>,
    pub texto: Par,
    /// Aclara algo; no es una exigencia que se cumpla.
    #[serde(default)]
    pub nota: bool,
}

#[derive(Deserialize)]
pub struct Normas {
    /// El día en que se leyeron todas en su fuente.
    pub consultado: String,
    pub ue: Vec<String>,
    pub situaciones: Vec<Campo>,
    pub fuentes: Vec<Fuente>,
    pub exigencias: Vec<Exigencia>,
}

#[derive(Clone, Serialize, Deserialize)]
pub struct Grupo {
    pub nombre: Par,
    pub campos: Vec<Campo>,
}

#[derive(Clone, Serialize, Deserialize)]
pub struct Plantilla {
    pub id: String,
    pub nombre: Par,
    pub fuente: String,
    pub url: String,
    pub grupos: Vec<Grupo>,
}

impl Plantilla {
    pub fn campos(&self) -> impl Iterator<Item = &Campo> {
        self.grupos.iter().flat_map(|g| &g.campos)
    }
}

#[derive(Deserialize)]
pub struct Textos {
    pub apartados: Vec<Campo>,
    pub hoja: Vec<Campo>,
    pub hoja_pais: Vec<Campo>,
    pub autoridades: BTreeMap<String, Par>,
    pub plantillas: Vec<Plantilla>,
}

pub static NORMAS: LazyLock<Normas> = LazyLock::new(|| serde_json::from_str(include_str!("etica/normas.json")).expect("normas.json"));
pub static TEXTOS: LazyLock<Textos> = LazyLock::new(|| serde_json::from_str(include_str!("etica/textos.json")).expect("textos.json"));

/// Lo que la persona ha escrito: grupo → campo → valor.
pub type Plan = BTreeMap<String, BTreeMap<String, String>>;

/// Lo escrito en un campo, sin espacios alrededor.
pub fn valor<'a>(p: &'a Plan, grupo: &str, clave: &str) -> &'a str {
    p.get(grupo).and_then(|g| g.get(clave)).map(|s| s.trim()).unwrap_or("")
}

pub fn leer(con: &Connection, clase: &str) -> rusqlite::Result<Plan> {
    let mut p = Plan::new();
    let mut st = con.prepare("SELECT grupo, clave, valor FROM planes WHERE clase=?")?;
    for f in st.query_map([clase], |r| Ok((r.get::<_, String>(0)?, r.get::<_, String>(1)?, r.get::<_, String>(2)?)))? {
        let (g, c, v) = f?;
        p.entry(g).or_default().insert(c, v);
    }
    Ok(p)
}

fn existe(clase: &str, grupo: &str, clave: &str) -> bool {
    let t = &*TEXTOS;
    let en = |v: &[Campo], k: &str| v.iter().any(|c| c.id == k);
    match (clase, grupo) {
        ("etica", "situaciones") => en(&NORMAS.situaciones, clave),
        ("etica", "campos") => en(&t.apartados, clave),
        ("etica", "estados" | "donde") => NORMAS.exigencias.iter().any(|e| e.id == clave && !e.nota),
        // «comite.UY»: lo que cambia de un país a otro
        ("etica", "hoja") => en(&t.hoja, clave) || clave.split_once('.').is_some_and(|(k, p)| en(&t.hoja_pais, k) && p.len() == 2),
        ("prerregistro", "plantilla") => clave == "id",
        ("prerregistro", g) => t.plantillas.iter().any(|p| p.id == g && p.campos().any(|c| c.id == clave)),
        _ => false,
    }
}

/// Un cambio en un campo. Vacío, se quita.
pub fn poner(con: &Connection, clase: &str, grupo: &str, clave: &str, valor: &str) -> Res<()> {
    let v: String = valor.trim().chars().take(40_000).collect();
    if !existe(clase, grupo, clave) || (grupo == "estados" && !["", "cumple", "no_aplica"].contains(&v.as_str())) || (grupo == "plantilla" && !TEXTOS.plantillas.iter().any(|p| p.id == v)) {
        return Err(malo("Ese campo no existe en el plan."));
    }
    if v.is_empty() {
        con.execute("DELETE FROM planes WHERE clase=? AND grupo=? AND clave=?", [clase, grupo, clave])?;
    } else {
        con.execute("INSERT OR REPLACE INTO planes(clase, grupo, clave, valor, modificado) VALUES (?,?,?,?,?)", params![clase, grupo, clave, v, ahora()])?;
    }
    Ok(())
}

/// Qué se sabe del estudio: lo que se marcó, más lo que ya dice el proyecto.
pub fn situaciones(p: &Proyecto, plan: &Plan) -> BTreeSet<String> {
    let mut s: BTreeSet<String> = plan.get("situaciones").map(|g| g.keys().cloned().collect()).unwrap_or_default();
    if p.datos == "identificables" {
        s.insert("identificables".into());
    }
    if p.paises.len() > 1 {
        s.insert("varios".into());
    }
    s
}

pub fn se_da(si: &[String], s: &BTreeSet<String>) -> bool {
    si.is_empty() || si.iter().any(|x| x.split('+').all(|y| s.contains(y)))
}

/// De dónde sale la lista de un país: `propia`, `ue` (solo la de la Unión) o `ninguna`.
pub fn lista_de(pais: &str) -> &'static str {
    if NORMAS.fuentes.iter().any(|f| f.pais == pais) {
        "propia"
    } else if NORMAS.ue.iter().any(|u| u == pais) {
        "ue"
    } else {
        "ninguna"
    }
}

fn fuente(id: &str) -> &'static Fuente {
    NORMAS.fuentes.iter().find(|f| f.id == id).expect("toda exigencia tiene su fuente")
}

/// Lo que se pide a este estudio: la base internacional, lo de la Unión si toca, y lo de cada país.
pub fn exigencias(p: &Proyecto, plan: &Plan) -> Vec<(&'static Exigencia, &'static Fuente)> {
    let s = situaciones(p, plan);
    let ue = p.paises.iter().any(|x| NORMAS.ue.contains(x));
    let orden = |f: &Fuente| p.paises.iter().position(|x| *x == f.pais).map(|i| i + 2).unwrap_or(if f.pais == "UE" { 1 } else { 0 });
    let mut v: Vec<_> = NORMAS.exigencias.iter().map(|e| (e, fuente(&e.fuente))).filter(|(e, f)| (f.pais == "INT" || (f.pais == "UE" && ue) || p.paises.contains(&f.pais)) && se_da(&e.si, &s)).collect();
    v.sort_by_key(|(_, f)| orden(f));
    v
}

/// Lo que ya está escrito en el plan de tesis y en las revisiones y sirve para un campo vacío.
pub fn sugeridos(con: &Connection, p: &Proyecto) -> Res<BTreeMap<String, String>> {
    let nodos = tesis::nodos(con)?;
    let de = |t: &str| nodos.iter().filter(|n| n.tipo == t).map(|n: &Nodo| if n.texto.is_empty() { n.titulo.clone() } else { format!("{}: {}", n.titulo, n.texto) }).collect::<Vec<_>>().join("\n");
    let (preguntas, objetivos, hipotesis) = (de("pregunta"), de("objetivo"), de("hipotesis"));
    let pregunta = if preguntas.is_empty() { p.pregunta.clone() } else { preguntas };
    let metodo = nodos.iter().find(|n| n.tipo == "metodo");
    // de la ficha de método, los campos que se pidan, cada uno en su línea
    let del_metodo = |claves: &[&str]| {
        let d = |k: &str| metodo.and_then(|m| m.datos.get(k)).map(|x| x.trim()).filter(|x| !x.is_empty());
        claves.iter().filter_map(|k| d(k)).collect::<Vec<_>>().join("\n")
    };
    let diseno = Some(del_metodo(&["enfoque", "diseno", "instrumentos"])).filter(|x| !x.is_empty()).unwrap_or_else(|| p.enfoque.clone());
    let (quienes, analisis) = (del_metodo(&["poblacion", "muestra"]), del_metodo(&["analisis"]));
    let variables = nodos
        .iter()
        .filter(|n| n.tipo == "variable")
        .map(|n| std::iter::once(n.titulo.clone()).chain(tesis::DE_VARIABLE.iter().filter_map(|(k, nombre)| n.datos.get(*k).filter(|x| !x.is_empty()).map(|x| format!("{nombre}: {x}")))).collect::<Vec<_>>().join(" · "))
        .collect::<Vec<_>>()
        .join("\n");
    let juntos = [&pregunta, &objetivos, &hipotesis].into_iter().filter(|x| !x.is_empty()).cloned().collect::<Vec<_>>().join("\n");
    let mut m: BTreeMap<String, String> = [
        ("campos.objetivos", &juntos),
        ("campos.diseno", &diseno),
        ("campos.participantes", &quienes),
        ("campos.analisis", &analisis),
        ("osf.hipotesis", &hipotesis),
        ("osf.diseno", &diseno),
        ("osf.medidas", &variables),
        ("osf.recogida", &quienes),
        ("osf.modelos", &analisis),
        ("cualitativa.preguntas", &pregunta),
        ("cualitativa.objetivos", &objetivos),
        ("cualitativa.diseno", &diseno),
        ("cualitativa.casos", &quienes),
        ("cualitativa.analisis", &analisis),
        ("secundarios.preguntas", &pregunta),
        ("secundarios.hipotesis", &hipotesis),
        ("secundarios.medidas", &variables),
        ("secundarios.modelos", &analisis),
        ("revision.objetivos", &pregunta),
    ]
    .into_iter()
    .map(|(k, v)| (k.to_string(), v.clone()))
    .collect();
    // la última revisión que se tocó
    if let Some((id, nombre, pregunta, incluir, excluir)) = con.query_row("SELECT id, nombre, pregunta, incluir, excluir FROM revisiones ORDER BY id DESC LIMIT 1", [], |r| Ok((r.get::<_, i64>(0)?, r.get::<_, String>(1)?, r.get::<_, String>(2)?, r.get::<_, String>(3)?, r.get::<_, String>(4)?))).optional()? {
        m.insert("revision.titulo".into(), nombre);
        if !pregunta.is_empty() {
            m.insert("revision.objetivos".into(), pregunta);
        }
        // cada lista con su nombre: juntas, «Otra población» se leía como un criterio de inclusión
        m.insert("revision.criterios".into(), [("Se incluye:", incluir), ("Se excluye:", excluir)].iter().filter(|x| !x.1.trim().is_empty()).map(|(n, x)| format!("{n}\n{}", x.trim())).collect::<Vec<_>>().join("\n\n"));
        let (mut bases, mut consultas) = (BTreeSet::new(), vec![]);
        for f in crate::revision::importaciones::listar(con, id)? {
            if !f.consulta.is_empty() {
                consultas.push(format!("{}: {}", f.base, f.consulta));
            }
            bases.insert(f.base);
        }
        m.insert("revision.fuentes".into(), bases.into_iter().collect::<Vec<_>>().join(", "));
        m.insert("revision.busqueda".into(), consultas.join("\n"));
    }
    m.retain(|_, v| !v.trim().is_empty());
    Ok(m)
}

// ------------------------------------------------------------------ versiones

#[derive(Clone, Debug, Serialize)]
pub struct Version {
    pub id: i64,
    pub numero: i64,
    pub huella: String,
    pub nota: String,
    pub enlace: String,
    pub creado: i64,
}

/// Lo que se congela, tal cual: de este texto sale la huella.
#[derive(Clone, Debug, Default, Serialize, Deserialize)]
pub struct Foto {
    pub proyecto: Proyecto,
    pub plan: Plan,
    pub fecha: i64,
}

pub fn versiones(con: &Connection, clase: &str) -> rusqlite::Result<Vec<Version>> {
    con.prepare("SELECT id, ROW_NUMBER() OVER (ORDER BY id), huella, nota, enlace, creado FROM planes_congelados WHERE clase=? ORDER BY id DESC")?
        .query_map([clase], |r| Ok(Version { id: r.get(0)?, numero: r.get(1)?, huella: r.get(2)?, nota: r.get(3)?, enlace: r.get(4)?, creado: r.get(5)? }))?
        .collect()
}

/// El texto congelado de una versión, comprobado contra su huella.
pub fn version(con: &Connection, id: i64) -> Res<(Version, String, Foto)> {
    let (clase, datos): (String, String) = con.query_row("SELECT clase, datos FROM planes_congelados WHERE id=?", [id], |r| Ok((r.get(0)?, r.get(1)?))).optional()?.ok_or_else(|| no_existe("No existe esa versión."))?;
    let v = versiones(con, &clase)?.into_iter().find(|v| v.id == id).ok_or_else(|| no_existe("No existe esa versión."))?;
    if sha256(datos.as_bytes()) != v.huella {
        return Err(malo("Esta versión no coincide con su huella: alguien cambió la base fuera de RAGIS."));
    }
    let foto = serde_json::from_str(&datos).map_err(|e| malo(format!("No se pudo leer la versión: {e}")))?;
    Ok((v, datos, foto))
}

/// Qué cambió entre dos planes: (grupo.campo, antes, después).
pub fn cambios(antes: &Plan, ahora: &Plan) -> Vec<(String, String, String)> {
    let claves: BTreeSet<(String, String)> = [antes, ahora].into_iter().flat_map(|p| p.iter().flat_map(|(g, m)| m.keys().map(move |k| (g.clone(), k.clone())))).collect();
    claves.into_iter().filter(|(g, k)| valor(antes, g, k) != valor(ahora, g, k)).map(|(g, k)| (format!("{g}.{k}"), valor(antes, &g, &k).to_string(), valor(ahora, &g, &k).to_string())).collect()
}

/// Guarda una versión que ya no cambia. Desde la segunda, hay que decir por qué.
pub fn congelar(con: &Connection, clase: &str, p: &Proyecto, nota: &str) -> Res<Version> {
    let plan = leer(con, clase)?;
    if plan.iter().all(|(g, m)| g == "plantilla" || g == "situaciones" || m.values().all(|v| v.trim().is_empty())) {
        return Err(malo("Todavía no hay nada escrito que guardar."));
    }
    let nota: String = nota.trim().chars().take(4000).collect();
    if let Some(u) = versiones(con, clase)?.first() {
        let anterior = version(con, u.id)?.2;
        if cambios(&anterior.plan, &plan).is_empty() && anterior.proyecto == *p {
            return Err(malo("No hay cambios desde la última versión."));
        }
        if nota.is_empty() {
            return Err(malo("Escribe por qué cambia el plan: es lo que después se declara como desviación."));
        }
    }
    let foto = Foto { proyecto: p.clone(), plan, fecha: ahora() };
    let datos = serde_json::to_string_pretty(&foto).unwrap_or_default();
    con.execute("INSERT INTO planes_congelados(clase, datos, huella, nota, creado) VALUES (?,?,?,?,?)", params![clase, datos, sha256(datos.as_bytes()), nota, foto.fecha])?;
    Ok(versiones(con, clase)?.remove(0))
}

/// Dónde quedó publicada una versión: su dirección o su DOI.
pub fn enlazar(con: &Connection, id: i64, enlace: &str) -> Res<()> {
    let e = enlace.trim();
    if !e.is_empty() && !e.starts_with("https://") {
        return Err(malo("Pega la dirección completa, que empieza por https://."));
    }
    if con.execute("UPDATE planes_congelados SET enlace=? WHERE id=?", params![e, id])? == 0 {
        return Err(no_existe("No existe esa versión."));
    }
    Ok(())
}

// ------------------------------------------------------------------ para la interfaz

fn proyecto_corto(p: &Proyecto) -> Value {
    json!({"nombre": p.nombre, "paises": p.paises.iter().map(|x| json!({"codigo": x, "lista": lista_de(x)})).collect::<Vec<_>>(), "datos": p.datos, "tipo": p.tipo})
}

pub fn ver(con: &Connection, p: &Proyecto) -> Res<Value> {
    let plan = leer(con, "etica")?;
    let s = situaciones(p, &plan);
    let v = exigencias(p, &plan);
    let usadas: BTreeSet<&str> = v.iter().map(|x| x.1.id.as_str()).collect();
    let hoja: Vec<&Campo> = TEXTOS.hoja.iter().filter(|c| se_da(&c.si, &s)).collect();
    let anterior = versiones(con, "etica")?;
    let cambia = match anterior.first() {
        Some(u) => !cambios(&version(con, u.id)?.2.plan, &plan).is_empty(),
        None => false,
    };
    Ok(json!({
        "proyecto": proyecto_corto(p), "consultado": NORMAS.consultado, "situaciones": NORMAS.situaciones, "marcadas": s, "apartados": TEXTOS.apartados,
        "hacen_falta": TEXTOS.apartados.iter().map(|a| &a.id).filter(|a| informe::SIEMPRE.contains(&a.as_str()) || v.iter().any(|(e, _)| !e.nota && e.apartado == **a)).collect::<Vec<_>>(),
        "exigencias": v.iter().map(|(e, f)| json!({"id": e.id, "pais": f.pais, "fuente": f.id, "articulo": e.articulo, "apartado": e.apartado, "texto": e.texto, "nota": e.nota})).collect::<Vec<_>>(),
        "fuentes": NORMAS.fuentes.iter().filter(|f| usadas.contains(f.id.as_str())).collect::<Vec<_>>(),
        "hoja": hoja, "hoja_pais": TEXTOS.hoja_pais, "plan": plan, "sugeridos": sugeridos(con, p)?, "versiones": anterior, "cambia": cambia,
    }))
}

/// La plantilla elegida o, si aún no hay, la que va con el tipo de investigación.
pub fn plantilla(p: &Proyecto, plan: &Plan) -> &'static Plantilla {
    let id = match (valor(plan, "plantilla", "id"), p.tipo.as_str()) {
        ("", "cualitativa") => "cualitativa",
        ("", "revision") => "revision",
        ("", _) => "osf",
        (x, _) => x,
    };
    TEXTOS.plantillas.iter().find(|t| t.id == id).unwrap_or(&TEXTOS.plantillas[0])
}

pub fn ver_prerregistro(con: &Connection, p: &Proyecto) -> Res<Value> {
    let plan = leer(con, "prerregistro")?;
    let v = versiones(con, "prerregistro")?;
    let t = plantilla(p, &plan);
    let cambiado: Vec<Value> = match v.first() {
        Some(u) => cambios(&version(con, u.id)?.2.plan, &plan).into_iter().map(|(k, a, b)| json!({"campo": k, "antes": a, "ahora": b})).collect(),
        None => vec![],
    };
    Ok(json!({
        "proyecto": proyecto_corto(p), "plantilla": t, "plantillas": TEXTOS.plantillas.iter().map(|x| json!({"id": x.id, "nombre": x.nombre})).collect::<Vec<_>>(),
        "campos": plan.get(&t.id).cloned().unwrap_or_default(), "sugeridos": sugeridos(con, p)?, "versiones": v, "cambios": cambiado,
        "faltan": t.campos().filter(|c| c.pide == 1 && valor(&plan, &t.id, &c.id).is_empty()).map(|c| &c.id).collect::<Vec<_>>(),
    }))
}

#[cfg(test)]
mod pruebas;
