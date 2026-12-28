//! Diferencias con el protocolo: qué cambió desde que se congeló, cuándo y por qué. PRISMA 2020 lo pide en el punto 24c.
//!
//! El protocolo es la versión del prerregistro, con la plantilla de revisión, que se registró fuera (la primera que tiene dirección) o,
//! si no consta, la primera que se guardó. Los cambios salen de lo que ya está anotado: las versiones siguientes, cada una con su motivo,
//! y los criterios que se cambiaron en la revisión. Lo que no coincide y nadie ha explicado se enseña aparte, para repasarlo.
use super::{importaciones, obtener, Revision};
use crate::etica::{self, Foto, Version};
use crate::util::{fecha, Res};
use crate::word::{exacto, Bloque};
use rusqlite::Connection;
use serde::Serialize;
use serde_json::{json, Value};

const PLANTILLA: &str = "revision";

#[derive(Serialize, Debug, Clone, PartialEq)]
pub struct Cambio {
    pub fecha: i64,
    pub que: etica::Par,
    pub antes: String,
    pub ahora: String,
    pub motivo: String,
    /// Registros que ya tenían decisión cuando cambiaron los criterios de la revisión.
    pub decididos: i64,
}

/// Lo que no coincide con el protocolo y no está explicado en ningún sitio.
#[derive(Serialize, Debug, Default, PartialEq)]
pub struct Repasar {
    /// Criterios de la revisión que el protocolo no dice con esas palabras.
    pub criterios: Vec<String>,
    pub bases: Vec<String>,
    /// El instrumento de riesgo de sesgo, si tiene un nombre propio que buscar.
    pub instrumento: Option<etica::Par>,
    /// Apartados del protocolo cambiados y sin guardar en una versión.
    pub sin_guardar: Vec<etica::Par>,
}

impl Repasar {
    pub fn nada(&self) -> bool {
        *self == Self::default()
    }
}

pub struct Diferencias {
    pub protocolo: Version,
    pub cambios: Vec<Cambio>,
    pub repasar: Repasar,
}

fn de_revision(f: &Foto) -> bool {
    etica::plantilla(&f.proyecto, &f.plan).id == PLANTILLA
}

/// Las versiones congeladas con la plantilla de revisión, desde la que vale como protocolo.
fn versiones(con: &Connection) -> Res<Vec<(Version, Foto)>> {
    let mut v = vec![];
    for x in etica::versiones(con, "prerregistro")?.iter().rev() {
        let (x, _, f) = etica::version(con, x.id)?;
        if de_revision(&f) {
            v.push((x, f));
        }
    }
    let desde = v.iter().position(|x| !x.0.enlace.is_empty()).unwrap_or(0);
    Ok(v.split_off(desde.min(v.len())))
}

/// Cuándo se congeló el protocolo.
pub fn congelado(con: &Connection) -> Res<Option<i64>> {
    Ok(versiones(con)?.first().map(|v| v.0.creado))
}

/// «8. Criterios de elegibilidad» → «Criterios de elegibilidad»: el número es el de PRISMA-P y aquí confunde.
fn apartado(clave: &str) -> Option<etica::Par> {
    let c = etica::TEXTOS.plantillas.iter().find(|t| t.id == PLANTILLA)?.campos().find(|c| clave.strip_prefix(PLANTILLA).and_then(|x| x.strip_prefix('.')) == Some(&c.id))?;
    let sin = |t: &str| t.split_once(". ").map_or(t, |x| x.1).to_string();
    Some(etica::Par { es: sin(&c.nombre.es), en: sin(&c.nombre.en) })
}

fn par(es: &str, en: &str) -> etica::Par {
    etica::Par { es: es.into(), en: en.into() }
}

/// Solo letras y cifras: «RoB 2» y «rob2», o un punto al final, no son una diferencia.
fn llano(t: &str) -> String {
    t.chars().filter(|c| c.is_alphanumeric()).flat_map(char::to_lowercase).collect()
}

fn lineas(t: &str) -> impl Iterator<Item = &str> {
    t.lines().map(str::trim).filter(|l| !l.is_empty())
}

/// Lo que cambió en la pregunta y los criterios de la revisión después de `desde`.
fn de_los_criterios(r: &Revision, desde: i64) -> Vec<Cambio> {
    let mut v = vec![];
    for (i, a) in r.criterios_antes.iter().enumerate().filter(|x| x.1.fecha >= desde) {
        let sigue = r.criterios_antes.get(i + 1).map_or((&r.pregunta, &r.incluir, &r.excluir), |x| (&x.pregunta, &x.incluir, &x.excluir));
        for (que, antes, ahora) in [
            (par("Pregunta de la revisión", "Review question"), &a.pregunta, sigue.0),
            (par("Criterios de inclusión", "Inclusion criteria"), &a.incluir, sigue.1),
            (par("Criterios de exclusión", "Exclusion criteria"), &a.excluir, sigue.2),
        ] {
            if !lineas(antes).eq(lineas(ahora)) {
                v.push(Cambio { fecha: a.fecha, que, antes: antes.clone(), ahora: ahora.clone(), motivo: a.motivo.clone(), decididos: a.decididos });
            }
        }
    }
    v
}

pub fn calcular(con: &Connection, rev: i64) -> Res<Option<Diferencias>> {
    let r = obtener(con, rev)?;
    let v = versiones(con)?;
    let (Some((protocolo, base)), Some((_, ultima))) = (v.first(), v.last()) else { return Ok(None) };
    let mut cambios: Vec<Cambio> = v
        .windows(2)
        .flat_map(|w| {
            let (nueva, foto) = &w[1];
            etica::cambios(&w[0].1.plan, &foto.plan)
                .into_iter()
                .filter_map(|(k, antes, ahora)| Some(Cambio { fecha: nueva.creado, que: apartado(&k)?, antes, ahora, motivo: nueva.nota.clone(), decididos: 0 }))
        })
        .collect();
    cambios.extend(de_los_criterios(&r, protocolo.creado));
    cambios.sort_by_key(|c| c.fecha);

    // se compara con la última versión: lo que se cambió allí ya tiene su motivo; los criterios, también con la primera
    let dice = |k: &str| etica::valor(&ultima.plan, PLANTILLA, k);
    let nombra = |campos: &[&str], que: &str| campos.iter().any(|c| llano(dice(c)).contains(&llano(que)));
    let mut repasar = Repasar::default();
    if !dice("criterios").is_empty() {
        // los que ya se cambiaron con su motivo no se vuelven a preguntar: cuentan los que valían al congelar
        let (incluir, excluir) = r.criterios_antes.iter().find(|a| a.fecha >= protocolo.creado).map_or((&r.incluir, &r.excluir), |a| (&a.incluir, &a.excluir));
        repasar.criterios = lineas(incluir).chain(lineas(excluir)).filter(|l| !nombra(&["criterios"], l) && !llano(etica::valor(&base.plan, PLANTILLA, "criterios")).contains(&llano(l))).map(String::from).collect();
    }
    if !dice("fuentes").is_empty() || !dice("busqueda").is_empty() {
        for i in importaciones::listar(con, rev)? {
            if !i.base.is_empty() && !nombra(&["fuentes", "busqueda"], &i.base) && !repasar.bases.contains(&i.base) {
                repasar.bases.push(i.base);
            }
        }
    }
    if !dice("sesgo").is_empty() {
        repasar.instrumento = crate::sesgo::tabla(con, rev)?.instrumento.filter(|i| i.nombre == i.nombre_en && !nombra(&["sesgo"], i.nombre)).map(|i| par(i.nombre, i.nombre_en));
    }
    repasar.sin_guardar = etica::cambios(&ultima.plan, &etica::leer(con, "prerregistro")?).iter().filter_map(|(k, _, _)| apartado(k)).collect();
    Ok(Some(Diferencias { protocolo: protocolo.clone(), cambios, repasar }))
}

pub fn en_json(d: Option<&Diferencias>) -> Value {
    match d {
        None => json!({"protocolo": null}),
        Some(d) => json!({"protocolo": d.protocolo, "cambios": d.cambios, "repasar": (!d.repasar.nada()).then_some(&d.repasar)}),
    }
}

/// La sección lista para pegar. No dice que no haya diferencias: solo que no hay ninguna anotada.
pub fn documento(d: &Diferencias, en: bool) -> Vec<Bloque> {
    let tr = |es: &str, ing: &str| if en { ing.to_string() } else { es.to_string() };
    let p = &d.protocolo;
    let donde = if p.enlace.is_empty() { String::new() } else { format!(" ({})", p.enlace) };
    let mut b = vec![Bloque::Titulo(2, tr("Diferencias con el protocolo", "Differences from the protocol"))];
    let desde = if en { format!("The protocol was fixed on {}, version {}{donde}.", fecha(p.creado), p.numero) } else { format!("El protocolo quedó fijado el {}, versión {}{donde}.", fecha(p.creado), p.numero) };
    if d.cambios.is_empty() {
        b.push(Bloque::Parrafo(format!("{desde} {}", tr("Desde entonces no hay ningún cambio anotado.", "No changes have been recorded since."))));
        return b;
    }
    b.push(Bloque::Parrafo(format!("{desde} {}", tr("Desde entonces cambió lo siguiente:", "The following has changed since:"))));
    let mut filas = vec![vec![tr("Fecha", "Date"), tr("Qué cambió", "What changed"), tr("Antes", "Before"), tr("Ahora", "Now"), tr("Motivo", "Reason")]];
    let texto = |t: &str| if t.trim().is_empty() { "—".to_string() } else { exacto(t.trim()) };
    for c in &d.cambios {
        let que = match c.decididos {
            0 => c.que.en(en).to_string(),
            n if en => format!("{} ({n} records already screened)", c.que.en),
            n => format!("{} ({n} registros ya decididos)", c.que.es),
        };
        let motivo = if c.motivo.trim().is_empty() { tr("No se anotó.", "Not recorded.") } else { exacto(c.motivo.trim()) };
        filas.push(vec![fecha(c.fecha), que, texto(&c.antes), texto(&c.ahora), motivo]);
    }
    b.push(Bloque::Tabla(filas));
    b
}

#[cfg(test)]
mod pruebas {
    use super::*;
    use crate::proyecto::Proyecto;
    use crate::revision::guardar;
    use crate::word::markdown;

    #[test]
    fn que_cambio_desde_que_se_congelo() {
        let con = crate::db::de_prueba("diferencias");
        let p = Proyecto { tipo: "revision".into(), ..Default::default() };
        let pon = |k: &str, v: &str| etica::poner(&con, "prerregistro", "revision", k, v).unwrap();
        let r = guardar(&con, &Revision { nombre: "R".into(), incluir: "Mayores de 60.\nEn español".into(), ..Default::default() }).unwrap();
        assert!(calcular(&con, r.id).unwrap().is_none());
        // sin protocolo ni nada decidido, los criterios se corrigen sin más
        let mut r = guardar(&con, &Revision { incluir: "Mayores de 60".into(), ..r }).unwrap();
        assert!(r.criterios_antes.is_empty());

        pon("criterios", "Se incluye:\nMAYORES de 60");
        pon("fuentes", "PubMed y Scopus");
        etica::congelar(&con, "prerregistro", &p, "").unwrap();
        let d = calcular(&con, r.id).unwrap().unwrap();
        assert!(d.cambios.is_empty() && d.repasar.nada(), "{:?}", d.repasar);
        assert!(markdown(&documento(&d, false)).contains("no hay ningún cambio anotado"));

        // congelado, cambiarlos pide el motivo aunque nadie haya cribado
        r.incluir = "Mayores de 75".into();
        assert!(guardar(&con, &r).unwrap_err().1.contains("protocolo"));
        r.motivo = "Lo pidió la dirección".into();
        let r = guardar(&con, &r).unwrap();
        pon("fuentes", "PubMed, Scopus y PsycInfo");
        con.execute("INSERT INTO importaciones(revision_id, base, via, archivo, consulta, filtros, fecha, resultados, creada) VALUES (?,'CINAHL','base','','','','',3,0),(?,'Pub Med','base','','','','',3,0)", [r.id, r.id]).unwrap();
        let d = calcular(&con, r.id).unwrap().unwrap();
        assert_eq!(d.repasar.sin_guardar[0].es, "Fuentes de información");
        assert_eq!((d.repasar.bases.clone(), d.repasar.criterios.len()), (vec!["CINAHL".to_string()], 0), "lo explicado no se repite");
        etica::congelar(&con, "prerregistro", &p, "Faltaba una base de psicología").unwrap();
        let d = calcular(&con, r.id).unwrap().unwrap();
        assert!(d.repasar.sin_guardar.is_empty() && d.cambios.len() == 2, "{:?}", d.cambios);
        let md = markdown(&documento(&d, true));
        for x in ["version 1.", "| Inclusion criteria | Mayores de 60 | Mayores de 75 | Lo pidió la dirección |", "| Information sources | PubMed y Scopus | PubMed, Scopus y PsycInfo | Faltaba una base de psicología |"] {
            assert!(md.contains(x), "{x}: {md}");
        }
        // si la que se registró fuera fue la segunda, esa es el protocolo
        let ultima = etica::versiones(&con, "prerregistro").unwrap()[0].id;
        etica::enlazar(&con, ultima, "https://osf.io/abcde").unwrap();
        let d = calcular(&con, r.id).unwrap().unwrap();
        assert!(d.protocolo.numero == 2 && d.cambios.iter().all(|c| c.que.es != "Fuentes de información"));
        // un prerregistro de otra clase no es el protocolo de la revisión
        con.execute("DELETE FROM planes_congelados", []).unwrap();
        etica::poner(&con, "prerregistro", "plantilla", "id", "osf").unwrap();
        etica::congelar(&con, "prerregistro", &p, "").unwrap();
        assert!(calcular(&con, r.id).unwrap().is_none());
    }
}
