//! Certeza de la evidencia de cada resultado de una revisión, con los factores de GRADE, y la tabla de resumen que se publica.
//! PRISMA 2020 la pide en los puntos 15 y 22.
//!
//! Los factores son los de GRADE (gradeworkinggroup.org); las explicaciones son de RAGIS y no sustituyen a su manual. RAGIS
//! enseña las cifras que hay que mirar (riesgo de sesgo, I², intervalos); cuánto baja o sube cada factor lo decide la persona,
//! y tiene que decir por qué.
use crate::formatos::citas_distintas;
use crate::metaanalisis::{self as meta, guardados};
use crate::util::{ahora, malo, no_existe, Res};
use crate::word::{literal, Bloque};
use crate::{revision, sesgo};
use rusqlite::{params, Connection, OptionalExtension};
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};
use std::collections::{BTreeMap, HashSet};

mod absoluto;

pub struct Factor {
    pub id: &'static str,
    pub nombre: &'static str,
    pub nombre_en: &'static str,
    pub mirar: &'static str,
    /// Cuánto puede mover la certeza, además de 0.
    pub niveles: &'static [i64],
}

pub const FACTORES: [Factor; 8] = [
    Factor { id: "sesgo", nombre: "Riesgo de sesgo", nombre_en: "Risk of bias", mirar: "Si los problemas de los estudios que más pesan pueden haber cambiado el resultado.", niveles: &[-1, -2, -3] },
    Factor { id: "inconsistencia", nombre: "Inconsistencia", nombre_en: "Inconsistency", mirar: "Si los estudios dan resultados distintos y no se sabe por qué.", niveles: &[-1, -2] },
    Factor { id: "indirecta", nombre: "Evidencia indirecta", nombre_en: "Indirectness", mirar: "Si las personas, la intervención, la comparación o el resultado no son los de tu pregunta.", niveles: &[-1, -2] },
    Factor { id: "imprecision", nombre: "Imprecisión", nombre_en: "Imprecision", mirar: "Si el intervalo es tan ancho que en cada extremo decidirías algo distinto, o hay poca gente.", niveles: &[-1, -2, -3] },
    Factor { id: "publicacion", nombre: "Sesgo de publicación", nombre_en: "Publication bias", mirar: "Si es probable que falten estudios que no se publicaron por su resultado.", niveles: &[-1] },
    Factor { id: "grande", nombre: "Efecto grande", nombre_en: "Large effect", mirar: "Si el efecto es tan grande que la confusión difícilmente lo explica: un riesgo relativo mayor que 2 o menor que 0,5 sube uno; mayor que 5 o menor que 0,2, dos.", niveles: &[1, 2] },
    Factor { id: "dosis", nombre: "Dosis y respuesta", nombre_en: "Dose-response", mirar: "Si a más exposición, más efecto.", niveles: &[1] },
    Factor { id: "confusion", nombre: "La confusión iría en contra", nombre_en: "Opposing confounding", mirar: "Si lo que no se controló habría reducido el efecto, y aun así se ve.", niveles: &[1] },
];

const ROBINS: &str = "observacionales_robins";
/// (id, español, inglés, de cuántos puntos sale)
pub const DISENOS: [(&str, &str, &str, i64); 3] = [
    ("ensayos", "Ensayos aleatorizados", "Randomised trials", 4),
    ("observacionales", "Estudios observacionales", "Observational studies", 2),
    (ROBINS, "Estudios observacionales valorados con ROBINS-I", "Observational studies assessed with ROBINS-I", 4),
];

/// De muy baja (1) a alta (4): (id, español, inglés, qué quiere decir, en inglés)
pub const NIVELES: [(&str, &str, &str, &str, &str); 4] = [
    ("muy_baja", "Muy baja", "Very low", "Es probable que el efecto real sea bastante distinto del estimado.", "The true effect is probably quite different from the estimate."),
    ("baja", "Baja", "Low", "El efecto real puede ser bastante distinto del estimado.", "The true effect may be quite different from the estimate."),
    ("moderada", "Moderada", "Moderate", "El efecto real probablemente se parece al estimado, aunque podría ser bastante distinto.", "The true effect is probably close to the estimate, though it could be quite different."),
    ("alta", "Alta", "High", "Hay mucha confianza en que el efecto real se parece al estimado.", "There is great confidence that the true effect is close to the estimate."),
];

#[derive(Serialize, Deserialize, Debug, Clone, Default)]
pub struct Ajuste {
    #[serde(default)]
    pub nivel: i64,
    #[serde(default)]
    pub razon: String,
}

#[derive(Serialize, Deserialize, Debug, Clone, Default)]
#[serde(default)]
pub struct Datos {
    pub diseno: String,
    pub estudios: Option<i64>,
    pub participantes: Option<i64>,
    /// Lo que se publica: «g = 0,42 [0,18; 0,66]».
    pub efecto: String,
    /// El metaanálisis guardado del que sale, si lo hay.
    pub meta: Option<i64>,
    pub ajustes: BTreeMap<String, Ajuste>,
    /// De cada 1000 personas sin la intervención, a cuántas les pasa: de ahí sale el efecto absoluto. Lo pone la persona.
    pub basal: Option<f64>,
    pub basal_de: String,
}

#[derive(Serialize, Debug, Clone)]
pub struct Certeza {
    pub id: i64,
    pub resultado: String,
    #[serde(flatten)]
    pub datos: Datos,
}

impl Certeza {
    /// De 1 (muy baja) a 4 (alta).
    pub fn nivel(&self) -> i64 {
        let base = DISENOS.iter().find(|d| d.0 == self.datos.diseno).map_or(4, |d| d.3);
        (base + self.datos.ajustes.values().map(|a| a.nivel).sum::<i64>()).clamp(1, 4)
    }
    /// Los factores que pueden bajarla y de los que nadie ha dicho nada. «No cambia» también se dice: hasta entonces la certeza no
    /// está valorada, y «alta» sería lo que pone RAGIS, no lo que ha juzgado alguien.
    pub fn faltan(&self) -> Vec<&'static Factor> {
        FACTORES.iter().filter(|f| f.niveles[0] < 0 && !self.datos.ajustes.contains_key(f.id)).collect()
    }
    /// Falta algo, y nada de lo dicho la cambia todavía: no hay nivel que enseñar.
    fn sin_valorar(&self) -> bool {
        !self.faltan().is_empty() && self.datos.ajustes.values().all(|a| a.nivel == 0)
    }
    /// «⊕⊕⊕◯ Moderada», «⊕⊕⊕◯ Moderada, sin terminar» o «Sin valorar».
    fn en_la_tabla(&self, en: bool, con_signos: bool) -> String {
        let sin_terminar = !self.faltan().is_empty();
        if self.sin_valorar() {
            return if en { "Not rated" } else { "Sin valorar" }.into();
        }
        let nombre = if en { self.dice().2 } else { self.dice().1 };
        format!("{}{nombre}{}", if con_signos { signos(self.nivel()) + " " } else { String::new() }, if !sin_terminar { "" } else if en { ", unfinished" } else { ", sin terminar" })
    }
    /// Lo que quien lea la tabla va a preguntar y no está contestado. No impide guardar: puede tener su razón.
    pub fn avisos(&self) -> Vec<&'static str> {
        let de = |suben: bool| self.datos.ajustes.values().any(|a| if suben { a.nivel > 0 } else { a.nivel < 0 });
        let sin_motivo = self.datos.ajustes.get("sesgo").is_none_or(|a| a.razon.trim().is_empty());
        let mut v = vec![];
        if self.datos.diseno == ROBINS && self.nivel() == 4 && !self.datos.ajustes.is_empty() && sin_motivo {
            v.push("Queda en «Alta» con ROBINS-I y no has escrito por qué el riesgo de sesgo no la baja: sin asignación al azar es lo primero que se pregunta.");
        }
        if de(true) && de(false) {
            v.push("La has bajado por una razón y subido por otra. Subirla es la excepción: solo cuando ningún sesgo claro explica el efecto.");
        }
        v
    }
    fn dice(&self) -> &'static (&'static str, &'static str, &'static str, &'static str, &'static str) {
        &NIVELES[(self.nivel() - 1) as usize]
    }
}

impl Certeza {
    /// «Certeza ⊕⊕◯◯ baja: 5 estudios, 1200 participantes; HR = 0,83 [0,75; 0,91].»
    pub fn en_una_linea(&self, en: bool) -> String {
        let d = &self.datos;
        let n = |x: Option<i64>, uno: &str, varios: &str| x.map(|x| format!("{x} {}", if x == 1 { uno } else { varios }));
        let quien = if en { [n(d.estudios, "study", "studies"), n(d.participantes, "participant", "participants")] } else { [n(d.estudios, "estudio", "estudios"), n(d.participantes, "participante", "participantes")] };
        let mut resto = vec![quien.into_iter().flatten().collect::<Vec<_>>().join(", ")];
        resto.push(decimales(d.efecto.trim(), en));
        resto.extend(absoluto::calcular(d).map(|a| a.escrito(en)));
        resto.retain(|x| !x.is_empty());
        format!("{} {}{}{}.", if en { "Certainty" } else { "Certeza" }, self.en_la_tabla(en, true).to_lowercase(), if resto.is_empty() { "" } else { ": " }, resto.join("; "))
    }
}

/// «⊕⊕⊕◯»
fn signos(nivel: i64) -> String {
    (1..=4).map(|i| if i <= nivel { '⊕' } else { '◯' }).collect()
}

fn valido(resultado: &str, d: &Datos) -> Res<String> {
    let r = resultado.trim();
    if r.is_empty() || r.chars().count() > 300 {
        return Err(malo("Escribe el resultado que valoras (300 caracteres como mucho)."));
    }
    if !DISENOS.iter().any(|x| x.0 == d.diseno) {
        return Err(malo("Elige qué clase de estudios son."));
    }
    if d.estudios.is_some_and(|n| n < 0) || d.participantes.is_some_and(|n| n < 0) {
        return Err(malo("Los estudios y los participantes no pueden ser negativos."));
    }
    for (id, a) in &d.ajustes {
        let f = FACTORES.iter().find(|f| f.id == id).filter(|f| a.nivel == 0 || f.niveles.contains(&a.nivel)).ok_or_else(|| malo("Ese cambio de certeza no existe en GRADE."))?;
        if a.nivel == 0 {
            continue;
        }
        if a.nivel > 0 && d.diseno == "ensayos" {
            return Err(malo("Los factores que suben la certeza son para estudios observacionales."));
        }
        if a.razon.trim().is_empty() {
            return Err(malo(format!("Di por qué cambia la certeza por «{}»: la tabla lleva esa nota.", f.nombre)));
        }
    }
    absoluto::valido(d)?;
    Ok(r.to_string())
}

pub fn crear(con: &Connection, rev: i64, resultado: &str, d: &Datos) -> Res<i64> {
    revision::obtener(con, rev)?;
    let r = valido(resultado, d)?;
    con.execute(
        "INSERT INTO certezas(revision_id, orden, resultado, datos, creada, modificada) VALUES (?1,(SELECT coalesce(max(orden),0)+1 FROM certezas WHERE revision_id=?1),?2,?3,?4,?4)",
        params![rev, r, json!(d).to_string(), ahora()],
    )?;
    Ok(con.last_insert_rowid())
}

pub fn guardar(con: &Connection, id: i64, resultado: &str, d: &Datos) -> Res<()> {
    let r = valido(resultado, d)?;
    match con.execute("UPDATE certezas SET resultado=?, datos=?, modificada=? WHERE id=?", params![r, json!(d).to_string(), ahora(), id])? {
        0 => Err(no_existe("Ese resultado ya no está en la tabla.")),
        _ => Ok(()),
    }
}

pub fn borrar(con: &Connection, id: i64) -> Res<()> {
    con.execute("DELETE FROM certezas WHERE id=?", [id])?;
    Ok(())
}

pub fn listar(con: &Connection, rev: i64) -> Res<Vec<Certeza>> {
    revision::obtener(con, rev)?;
    Ok(con
        .prepare("SELECT id, resultado, datos FROM certezas WHERE revision_id=? ORDER BY orden, id")?
        .query_map([rev], |r| Ok(Certeza { id: r.get(0)?, resultado: r.get(1)?, datos: serde_json::from_str(&r.get::<_, String>(2)?).unwrap_or_default() }))?
        .collect::<Result<_, _>>()?)
}

fn cifra(x: f64) -> String {
    format!("{x:.2}").replace('.', ",")
}

/// Lo que hay que mirar en cada factor, con las cifras que RAGIS ya tiene. No baja ni sube nada por su cuenta.
pub fn pistas(con: &Connection, rev: i64, d: &Datos) -> Res<Value> {
    let mut v: BTreeMap<&str, Vec<String>> = BTreeMap::new();
    let t = sesgo::tabla_de(con, rev, "")?;
    let guardado = d.meta.map(|m| guardados::leer(con, m)).transpose()?;
    // con un metaanálisis, los suyos: los demás estudios de la revisión no han dado este resultado
    let suyos: Option<HashSet<i64>> = guardado.as_ref().map(|e| e.estudios.iter().filter_map(|x| x.doc_id).collect()).filter(|s: &HashSet<i64>| !s.is_empty());
    let es_suyo = |e: &sesgo::Estudio| suyos.as_ref().is_none_or(|s| e.docs.iter().any(|d| s.contains(d)));
    let valorados: Vec<&str> = t.estudios.iter().filter(|e| es_suyo(e)).filter_map(|e| e.final_()).collect();
    if !valorados.is_empty() {
        let malos = valorados.iter().filter(|j| ["alto", "serio", "critico"].contains(*j)).count();
        v.entry("sesgo").or_default().push(if suyos.is_some() {
            format!("De los estudios de este metaanálisis, con riesgo alto, serio o crítico: {malos} de {} valorados.", valorados.len())
        } else {
            format!("Estudios con riesgo alto, serio o crítico en tu tabla de riesgo de sesgo: {malos} de {} valorados.", valorados.len())
        });
    }
    if let Some(aplica) = t.instrumento.filter(|i| !i.aplica.is_empty()) {
        let malos = t.estudios.iter().filter(|e| es_suyo(e)).filter(|e| e.aplica.iter().flatten().any(|j| j.juicio == "alto")).count();
        v.entry("indirecta").or_default().push(format!("Estudios que se parecen poco a tu pregunta, según {}: {malos}.", aplica.nombre));
    }
    let personas = guardado.as_ref().and_then(gente);
    let hecho = guardado.and_then(|e| meta::calcular(&e).ok());
    let mut propuesto = Value::Null;
    if let Some(r) = &hecho {
        let a = &r.aleatorio;
        let nombre = meta::nombre_medida(&r.medida);
        propuesto = json!({"estudios": r.k, "participantes": personas, "efecto": format!("{nombre} = {} [{}; {}]", cifra(a.estimacion), cifra(a.li), cifra(a.ls))});
        let mut i = format!("I² = {} %, con {} estudios.", r.i2.round(), r.k);
        if let Some((li, ls)) = r.prediccion {
            i += &format!(" En otro estudio parecido el efecto podría ir de {} a {}.", cifra(li), cifra(ls));
        }
        v.entry("inconsistencia").or_default().push(i);
        let nulo = meta::mostrar(&r.medida, 0.0);
        let cruza = a.li <= nulo && nulo <= a.ls;
        v.entry("imprecision").or_default().push(format!("El intervalo va de {} a {} {} incluye la ausencia de efecto.", cifra(a.li), cifra(a.ls), if cruza { "e" } else { "y no" }));
        v.entry("publicacion").or_default().push(match r.egger.as_ref().and_then(|e| e["p"].as_f64()).filter(|_| r.k >= 10) {
            Some(p) => format!("Prueba de Egger: p {}.", meta::p_escrita(p, false)),
            None => format!("Con {} estudios, el embudo y la prueba de Egger dicen muy poco: hacen falta 10.", r.k),
        });
    }
    if let Some(n) = d.participantes.or(personas).filter(|n| *n < 400) {
        v.entry("imprecision").or_default().push(format!("Son {n} participantes. Con menos de 400 en una escala, o de 300 casos en un sí o no, GRADE suele bajar un nivel."));
    }
    Ok(json!({"pistas": v, "propuesto": propuesto, "absoluto": {"es": absoluto::frase(d, false), "en": absoluto::frase(d, true)}}))
}

/// Cuánta gente suman los estudios de un metaanálisis. Nada si de alguno no se sabe.
fn gente(e: &meta::Entrada) -> Option<i64> {
    let uno = |x: &meta::Estudio| match (x.n1, x.n2) {
        (Some(a), Some(b)) => Some(a + b),
        _ => x.n,
    };
    e.estudios.iter().map(uno).sum::<Option<f64>>().filter(|n| *n > 0.0).map(|n| n.round() as i64)
}

pub fn en_json(con: &Connection, rev: i64) -> Res<Value> {
    let v = listar(con, rev)?;
    Ok(json!({
        "resultados": v.iter().map(|c| { let mut x = json!(c); x["certeza"] = json!(c.faltan().is_empty().then_some(c.dice().0)); x["nivel"] = json!((!c.sin_valorar()).then(|| c.nivel())); x["faltan"] = json!(c.faltan().iter().map(|f| f.id).collect::<Vec<_>>()); x["avisos"] = json!(c.avisos()); x["absoluto"] = json!({"es": absoluto::frase(&c.datos, false), "en": absoluto::frase(&c.datos, true)}); x }).collect::<Vec<_>>(),
        "factores": FACTORES.iter().map(|f| json!({"id": f.id, "nombre": f.nombre, "mirar": f.mirar, "niveles": f.niveles})).collect::<Vec<_>>(),
        "disenos": DISENOS.iter().map(|d| json!({"id": d.0, "nombre": d.1, "base": d.3})).collect::<Vec<_>>(),
        "niveles": NIVELES.iter().map(|n| json!({"id": n.0, "nombre": n.1, "quiere": n.3})).collect::<Vec<_>>(),
        "metaanalisis": guardados::listar(con)?,
    }))
}

/// Las notas al pie: una por factor que cambia algo. Las repetidas comparten letra.
fn notas(v: &[Certeza], en: bool) -> (Vec<String>, Vec<String>) {
    let mut todas: Vec<String> = vec![];
    let de_cada = v
        .iter()
        .map(|c| {
            FACTORES
                .iter()
                .filter_map(|f| {
                    // con ROBINS-I, que el riesgo de sesgo no la baje también lleva su nota
                    let a = c.datos.ajustes.get(f.id).filter(|a| a.nivel != 0 || (f.id == "sesgo" && c.datos.diseno == ROBINS && !a.razon.trim().is_empty()))?;
                    let cuanto = match a.nivel {
                        0 => if en { "no change" } else { "no cambia" }.to_string(),
                        n => format!("{}{}", if n > 0 { "+" } else { "−" }, n.abs()),
                    };
                    let texto = format!("{} ({cuanto}): {}", if en { f.nombre_en } else { f.nombre }, a.razon.trim().trim_end_matches('.'));
                    let i = todas.iter().position(|t| *t == texto).unwrap_or_else(|| {
                        todas.push(texto);
                        todas.len() - 1
                    });
                    Some(letra(i))
                })
                .collect::<Vec<_>>()
                .join(", ")
        })
        .collect();
    (de_cada, todas)
}

fn letra(i: usize) -> String {
    let c = (b'a' + (i % 26) as u8) as char;
    if i < 26 { c.to_string() } else { format!("{}{c}", (b'a' + (i / 26 - 1) as u8) as char) }
}

/// La tabla de resumen de resultados, con sus notas y los estudios de donde sale.
pub fn documento(con: &Connection, rev: i64, en: bool) -> Res<Vec<Bloque>> {
    let tr = |es: &str, ing: &str| if en { ing.to_string() } else { es.to_string() };
    let (r, v) = (revision::obtener(con, rev)?, listar(con, rev)?);
    let (letras, todas) = notas(&v, en);
    let mut filas = vec![vec![tr("Resultado", "Outcome"), tr("Estudios (participantes)", "Studies (participants)"), tr("Efecto [IC 95 %]", "Effect [95% CI]"), tr("Certeza", "Certainty"), tr("Qué quiere decir", "What it means")]];
    let absolutos = v.iter().any(|c| c.datos.basal.is_some());
    if absolutos {
        filas[0].insert(3, tr("Efecto absoluto [IC 95 %]", "Absolute effect [95% CI]"));
    }
    for (c, l) in v.iter().zip(&letras) {
        let d = DISENOS.iter().find(|x| x.0 == c.datos.diseno);
        let n = |x: Option<i64>| x.map_or("—".into(), |x| x.to_string());
        let dice = c.dice();
        let faltan: Vec<String> = c.faltan().iter().map(|f| if en { f.nombre_en } else { f.nombre }.to_lowercase()).collect();
        filas.push(vec![
            literal(&c.resultado),
            format!("{} ({}). {}", n(c.datos.estudios), n(c.datos.participantes), d.map_or("", |d| if en { d.2 } else { d.1 })),
            if c.datos.efecto.is_empty() { "—".into() } else { literal(&decimales(&c.datos.efecto, en)) },
            format!("{}{}", c.en_la_tabla(en, true), if l.is_empty() { String::new() } else { format!(" ({l})") }),
            if faltan.is_empty() { if en { dice.4 } else { dice.3 }.to_string() } else { format!("{} {}.", tr("Falta decidir:", "Still to be judged:"), faltan.join(", ")) },
        ]);
        if absolutos {
            let a = absoluto::frase(&c.datos, en).map_or("—".into(), |t| literal(&t));
            filas.last_mut().expect("la que se acaba de poner").insert(3, a);
        }
    }
    let mut b = vec![Bloque::Titulo(1, literal(&format!("{} · {}", tr("Resumen de resultados", "Summary of findings"), r.nombre))), Bloque::Tabla(filas)];
    if !todas.is_empty() {
        b.push(Bloque::Titulo(2, tr("Por qué cambia la certeza", "Why the certainty changes")));
        b.extend(todas.iter().enumerate().map(|(i, t)| Bloque::Parrafo(literal(&format!("{}. {t}.", letra(i))))));
    }
    b.push(Bloque::Parrafo(tr("Certeza valorada con los factores de GRADE. Los ensayos empiezan en alta y los estudios observacionales en baja, salvo que su riesgo de sesgo se valore con ROBINS-I.", "Certainty rated with the GRADE factors. Trials start as high and observational studies as low, unless their risk of bias is assessed with ROBINS-I.")));
    let citas = citas_distintas(&revision::registros(con, rev, "incluidos")?.iter().map(revision::a_referencia).collect::<Vec<_>>());
    if !citas.is_empty() {
        b.push(Bloque::Parrafo(literal(&format!("{} {}.", tr("Estudios incluidos en la revisión:", "Studies included in the review:"), citas.join("; ")))));
    }
    Ok(b)
}

pub fn csv(con: &Connection, rev: i64, en: bool) -> Res<String> {
    let v = listar(con, rev)?;
    let mut filas = vec![["resultado", "diseno", "estudios", "participantes", "efecto"].map(String::from).into_iter().chain(FACTORES.iter().flat_map(|f| [f.id.to_string(), format!("{}_razon", f.id)])).chain(["certeza", "riesgo_de_partida_por_1000", "de_donde", "efecto_absoluto_por_1000", "li", "ls"].map(String::from)).collect::<Vec<_>>()];
    for c in &v {
        let n = |x: Option<i64>| x.map_or(String::new(), |x| x.to_string());
        let d = DISENOS.iter().find(|x| x.0 == c.datos.diseno).map_or("", |d| if en { d.2 } else { d.1 });
        filas.push(
            [c.resultado.clone(), d.into(), n(c.datos.estudios), n(c.datos.participantes), c.datos.efecto.clone()]
                .into_iter()
                .chain(FACTORES.iter().flat_map(|f| c.datos.ajustes.get(f.id).map_or([if f.niveles[0] < 0 { String::new() } else { "0".into() }, String::new()], |a| [a.nivel.to_string(), a.razon.clone()])))
                .chain([c.en_la_tabla(en, false), c.datos.basal.map_or(String::new(), |b| b.to_string()), c.datos.basal_de.clone()])
                .chain(absoluto::calcular(&c.datos).map_or(["".into(), "".into(), "".into()], |a| [a.valor, a.li, a.ls].map(|x| format!("{x:.1}"))))
                .collect(),
        );
    }
    Ok(filas.iter().map(|f| crate::formatos::csv(f)).collect::<Vec<_>>().join("\n") + "\n")
}

/// ¿Hay algún resultado valorado?
pub fn hay(con: &Connection, rev: i64) -> Res<bool> {
    Ok(con.query_row("SELECT 1 FROM certezas WHERE revision_id=? LIMIT 1", [rev], |_| Ok(())).optional()?.is_some())
}

/// Un efecto escrito con coma decimal sale con punto en la tabla en inglés. «1,234» se deja: puede ser un millar.
fn decimales(efecto: &str, en: bool) -> String {
    static RE: std::sync::OnceLock<regex::Regex> = std::sync::OnceLock::new();
    if !en {
        return efecto.to_string();
    }
    RE.get_or_init(|| regex::Regex::new(r"(\d),(\d{1,2})\b").unwrap()).replace_all(efecto, "$1.$2").into_owned()
}

#[cfg(test)]
mod pruebas {
    use super::*;

    fn con(diseno: &str, v: &[(&str, i64)]) -> Certeza {
        Certeza { id: 1, resultado: "Soledad".into(), datos: Datos { diseno: diseno.into(), ajustes: v.iter().map(|(k, n)| (k.to_string(), Ajuste { nivel: *n, razon: "Porque sí.".into() })).collect(), ..Default::default() } }
    }

    #[test]
    fn decimales_segun_el_idioma() {
        assert_eq!(decimales("r = 0,21 [-0,06; 0,45]", true), "r = 0.21 [-0.06; 0.45]");
        assert_eq!(decimales("r = 0,21", false), "r = 0,21");
        assert_eq!(decimales("1,234 personas", true), "1,234 personas");
    }

    #[test]
    fn de_donde_sale_cada_nivel() {
        assert_eq!(con("ensayos", &[]).nivel(), 4);
        assert_eq!(con("ensayos", &[("sesgo", -1), ("imprecision", -1)]).dice().0, "baja");
        assert_eq!(con("ensayos", &[("sesgo", -2), ("imprecision", -2), ("indirecta", -1)]).nivel(), 1, "no baja de muy baja");
        assert_eq!(con("observacionales", &[]).dice().0, "baja");
        assert_eq!(con("observacionales", &[("grande", 2), ("dosis", 1)]).nivel(), 4, "ni sube de alta");
        assert_eq!(con("observacionales_robins", &[("sesgo", -2)]).nivel(), 2);
        assert_eq!(signos(3), "⊕⊕⊕◯");
    }

    /// «Alta» sin que nadie haya mirado nada era lo que salía al guardar un resultado recién creado.
    #[test]
    fn sin_juzgar_no_hay_certeza() {
        let bajan: Vec<(&str, i64)> = FACTORES.iter().filter(|f| f.niveles[0] < 0).map(|f| (f.id, 0)).collect();
        assert_eq!(bajan.len(), 5);
        let nada = con("ensayos", &[]);
        assert_eq!((nada.faltan().len(), nada.en_la_tabla(false, true), nada.en_una_linea(true)), (5, "Sin valorar".into(), "Certainty not rated.".into()));
        // con cuatro de cinco tampoco, y si algo ya la baja, se ve hasta dónde va
        assert_eq!(con("ensayos", &bajan[1..]).en_la_tabla(false, true), "Sin valorar");
        assert_eq!(con("ensayos", &[("sesgo", -1)]).en_la_tabla(false, true), "⊕⊕⊕◯ Moderada, sin terminar");
        // «no cambia», dicho en los cinco, sí es un juicio; los que suben no hacen falta
        assert_eq!(con("ensayos", &bajan).en_la_tabla(false, true), "⊕⊕⊕⊕ Alta");
        assert_eq!(con("observacionales", &bajan).en_una_linea(false), "Certeza ⊕⊕◯◯ baja.");
        assert!(valido("Soledad", &con("ensayos", &[("inventado", 0)]).datos).is_err());
    }

    /// «Alta» con ROBINS-I y subir habiendo bajado son lo primero que discute quien revisa: se avisa, y la nota sale en la tabla.
    #[test]
    fn avisa_de_lo_que_se_va_a_preguntar() {
        let mut c = con(ROBINS, &[("sesgo", 0), ("imprecision", 0)]);
        assert!(c.avisos().is_empty(), "si está escrito por qué, no hay nada que avisar");
        assert!(notas(std::slice::from_ref(&c), false).1[0].starts_with("Riesgo de sesgo (no cambia): "));
        c.datos.ajustes.get_mut("sesgo").unwrap().razon = " ".into();
        assert!(c.avisos()[0].contains("ROBINS-I") && notas(std::slice::from_ref(&c), false).1.is_empty());
        assert!(con(ROBINS, &[("sesgo", -2)]).avisos().is_empty() && con(ROBINS, &[]).avisos().is_empty() && con("ensayos", &[("sesgo", 0)]).avisos().is_empty());
        assert!(con("observacionales", &[("sesgo", -1), ("grande", 1)]).avisos()[0].contains("subido por otra"));
        assert!(con("observacionales", &[("grande", 1)]).avisos().is_empty());
    }

    #[test]
    fn hay_que_decir_por_que() {
        let error = |c: &Certeza| valido(&c.resultado, &c.datos).err().map(|e| e.1);
        assert_eq!(error(&con("ensayos", &[("sesgo", -1)])), None);
        let mut sin_razon = con("ensayos", &[("sesgo", -1)]);
        sin_razon.datos.ajustes.get_mut("sesgo").unwrap().razon.clear();
        assert!(error(&sin_razon).unwrap().contains("Riesgo de sesgo"));
        assert!(error(&con("ensayos", &[("grande", 1)])).unwrap().contains("observacionales"));
        assert!(error(&con("observacionales", &[("dosis", 2)])).is_some());
        assert!(error(&con("otra cosa", &[])).is_some());
        // la misma nota no se repite
        let (l, t) = notas(&[con("ensayos", &[("sesgo", -1)]), con("ensayos", &[("sesgo", -1), ("publicacion", -1)])], false);
        assert_eq!((l, t.len()), (vec!["a".to_string(), "a, b".into()], 2));
        assert_eq!((letra(25), letra(26)), ("z".into(), "aa".into()));
    }
}
