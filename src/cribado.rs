//! Ida y vuelta con los programas de cribado (ASReview y Rayyan) y elegibilidad a texto completo.
//!
//! Salen los registros por RIS o CSV, se criban allí y se vuelven a leer las decisiones. Las de aquí nunca se pisan sin
//! permiso, y RAGIS no propone decisiones propias.
use crate::biblioteca;
use crate::equipos::{ciegas, personas::Quien};
use crate::formatos::{self, Referencia};
use crate::literatura::fusion::{norm_titulo, similitud};
use crate::matriz::{self, Columna};
use crate::revision::{self, Registro};
use crate::texto;
use crate::util::{malo, Res};
use rusqlite::{params, Connection, OptionalExtension};
use serde_json::{json, Value};

/// RIS con las notas que ASReview entiende («ASReview_relevant»…); Rayyan las conserva como notas.
pub fn exportar_ris(regs: &[Registro]) -> String {
    let mut s = String::new();
    for r in regs {
        let nota = match r.decision_ta.as_str() {
            "incluir" => "ASReview_relevant",
            "excluir" => "ASReview_irrelevant",
            _ => "ASReview_not_seen",
        };
        let ris = formatos::escribir_ris(&[revision::a_referencia(r)]);
        s.push_str(&ris.replace("ER  - ", &format!("ID  - RAGIS-{}\nN1  - {nota}\nER  - ", r.id)));
    }
    s
}

pub fn exportar_csv(regs: &[Registro]) -> String {
    let mut s = String::from("record_id,title,authors,year,journal,doi,abstract,included\n");
    for r in regs {
        let d = match r.decision_ta.as_str() {
            "incluir" => "1",
            "excluir" => "0",
            _ => "",
        };
        s += &(formatos::csv(&[format!("RAGIS-{}", r.id), r.titulo.clone(), r.autores.clone(), r.anio.map(|a| a.to_string()).unwrap_or_default(), r.revista.clone(), r.doi.clone(), r.resumen.clone(), d.into()]) + "\n");
    }
    s
}

#[derive(Debug, Clone, PartialEq)]
struct Decidido {
    id: Option<i64>,
    referencia: Referencia,
    /// Some(true) incluir, Some(false) excluir.
    decision: Option<bool>,
    razon: String,
}

/// La decisión que va en una nota: de ASReview («ASReview_relevant») o de Rayyan
/// («RAYYAN-INCLUSION: {"Ana"=>"Included"} | RAYYAN-EXCLUSION-REASONS: wrong population»).
fn de_nota(n: &str) -> (Option<bool>, String) {
    let bajo = n.to_lowercase();
    if bajo.contains("asreview_relevant") {
        return (Some(true), String::new());
    }
    if bajo.contains("asreview_irrelevant") {
        return (Some(false), String::new());
    }
    let Some(i) = bajo.find("rayyan-inclusion") else { return (None, String::new()) };
    let votos = bajo[i..].split('|').next().unwrap_or("");
    let (si, no) = (votos.matches("\"included\"").count(), votos.matches("\"excluded\"").count());
    let razon = bajo.find("rayyan-exclusion-reasons:").map(|j| n.get(j + 25..).unwrap_or("").split('|').next().unwrap_or("").trim().to_string()).unwrap_or_default();
    // con votos de los dos lados hay conflicto: lo resuelve la persona
    (if si > 0 && no == 0 { Some(true) } else if no > 0 && si == 0 { Some(false) } else { None }, razon)
}

fn id_de(t: &str) -> Option<i64> {
    t.trim().strip_prefix("RAGIS-").and_then(|x| x.parse().ok())
}

fn leer_decisiones(nombre: &str, contenido: &str) -> Result<Vec<Decidido>, String> {
    if nombre.to_lowercase().ends_with(".csv") || nombre.to_lowercase().ends_with(".tsv") {
        let (cab, filas) = formatos::leer_csv(contenido);
        let col = |n: &[&str]| n.iter().find_map(|x| cab.iter().position(|c| c == x));
        let Some(titulo) = col(&["title", "titulo", "primary_title"]) else { return Err("Al CSV le falta la columna del título («title»).".into()) };
        let (rid, doi, anio, notas, razon) = (col(&["record_id", "id", "key"]), col(&["doi"]), col(&["year", "anio", "publication_year"]), col(&["notes", "asreview_label_note"]), col(&["exclusion_reason", "razon"]));
        let dicho = col(&["asreview_label", "included", "label_included", "final_included", "decision"]);
        if dicho.is_none() && notas.is_none() {
            return Err("El CSV no trae decisiones: se busca una columna «included» o «asreview_label» (ASReview), o «notes» (Rayyan).".into());
        }
        return Ok(filas
            .iter()
            .map(|f| {
                let v = |c: Option<usize>| c.and_then(|i| f.get(i)).map(|x| x.trim().to_string()).unwrap_or_default();
                let mut decision = match v(dicho).to_lowercase().as_str() {
                    "1" | "1.0" | "true" | "incluir" | "included" | "relevant" => Some(true),
                    "0" | "0.0" | "false" | "excluir" | "excluded" | "irrelevant" => Some(false),
                    _ => None,
                };
                let mut motivo = v(razon);
                if decision.is_none() {
                    let (d, r) = de_nota(&v(notas));
                    decision = d;
                    if motivo.is_empty() {
                        motivo = r;
                    }
                }
                Decidido { id: id_de(&v(rid)), referencia: Referencia { titulo: v(Some(titulo)), doi: texto::limpiar_doi(&v(doi)), anio: texto::primer_anio(&v(anio)), ..Default::default() }, decision, razon: motivo }
            })
            .collect());
    }
    // RIS: las notas van en N1 y el identificador en ID
    let mut sal = vec![];
    for bloque in contenido.replace('\r', "").split("\nER  -") {
        let Some(r) = formatos::leer_ris(&format!("{bloque}\nER  - \n")).into_iter().next() else { continue };
        let (mut decision, mut razon, mut id) = (None, String::new(), None);
        for l in bloque.lines() {
            if let Some(n) = l.strip_prefix("N1  - ") {
                let (d, r) = de_nota(n);
                decision = decision.or(d);
                if !r.is_empty() {
                    razon = r;
                }
            } else if let Some(n) = l.strip_prefix("ID  - ") {
                id = id.or(id_de(n));
            }
        }
        sal.push(Decidido { id, referencia: r, decision, razon });
    }
    if sal.is_empty() {
        return Err("No se encontraron registros en el archivo.".into());
    }
    Ok(sal)
}

/// Un registro de la revisión, si se incluye y la razón.
pub type Pareja = (Registro, bool, String);

/// Las decisiones de un archivo con su registro de aquí: (parejas, cuántos venían sin decidir, títulos que no están).
pub fn emparejar(con: &Connection, rev: i64, nombre: &str, contenido: &str) -> Res<(Vec<Pareja>, usize, Vec<String>)> {
    let lista = leer_decisiones(nombre, contenido).map_err(malo)?;
    let regs = revision::registros(con, rev, "todos")?;
    let (mut parejas, mut sin_decision, mut sin_pareja) = (vec![], 0, vec![]);
    for d in lista {
        let clave = formatos::clave(&d.referencia.titulo, "", d.referencia.anio);
        let reg = d
            .id
            .and_then(|i| regs.iter().find(|r| r.id == i))
            .or_else(|| (!d.referencia.doi.is_empty()).then(|| regs.iter().find(|r| r.doi.eq_ignore_ascii_case(&d.referencia.doi))).flatten())
            .or_else(|| regs.iter().find(|r| formatos::clave(&r.titulo, "", r.anio) == clave));
        match (reg, d.decision) {
            (None, _) => sin_pareja.push(d.referencia.titulo),
            (_, None) => sin_decision += 1,
            (Some(r), Some(si)) => parejas.push((r.clone(), si, d.razon)),
        }
    }
    Ok((parejas, sin_decision, sin_pareja))
}

/// Aplica las decisiones de título y resumen de un archivo de ASReview o Rayyan. Sin `sobrescribir`, lo que ya se
/// decidió aquí se respeta.
pub fn importar_decisiones(con: &mut Connection, rev: i64, nombre: &str, contenido: &str, sobrescribir: bool, quien: Option<&Quien>) -> Res<Value> {
    revision::obtener(con, rev)?;
    let (parejas, sin_decision, sin_pareja) = emparejar(con, rev, nombre, contenido)?;
    let tx = con.transaction()?;
    let (mut incluidos, mut excluidos, mut respetados) = (0, 0, 0);
    for (r, si, razon) in parejas {
        let nueva = if si { "incluir" } else { "excluir" };
        if !r.decision_ta.is_empty() && r.decision_ta != nueva && !sobrescribir {
            respetados += 1;
            continue;
        }
        if r.decision_ta != nueva {
            // en un servidor de equipos, un archivo tampoco pasa por encima de lo que decidió otra persona
            if quien.is_some_and(|q| ciegas::como_primera(&tx, r.id, "ta", nueva, q).is_err()) {
                respetados += 1;
                continue;
            }
            revision::decidir(&tx, r.id, "ta", nueva, &razon)?;
            if let Some(q) = quien {
                ciegas::firmar(&tx, r.id, "ta", &q.persona.nombre)?;
            }
        }
        if si {
            incluidos += 1;
        } else {
            excluidos += 1;
        }
    }
    tx.commit()?;
    Ok(json!({"incluidos": incluidos, "excluidos": excluidos, "sin_decision": sin_decision, "respetados": respetados, "sin_pareja": sin_pareja}))
}

// ---------------------------------------------------------------- elegibilidad

/// Un criterio por línea (o separados por «;»).
fn criterios(t: &str) -> Vec<String> {
    t.split(['\n', ';']).map(|x| x.trim().trim_start_matches(['-', '•', '*', ' ']).trim_end_matches('.').trim().to_string()).filter(|x| x.chars().count() >= 3).collect()
}

/// «Estudio 1» y «Estudio 2», «… en hombres» y «… en mujeres»: casi el mismo título y otro artículo. Una errata, el inglés
/// de otro país («centred», «centered») o que a uno le falte el subtítulo no lo hacen otro.
fn otro_titulo(a: &str, b: &str) -> bool {
    let solo = |x: &str, y: &str| {
        let otras: std::collections::HashSet<&str> = y.split(' ').collect();
        x.split(' ').filter(|p| !otras.contains(p)).map(String::from).collect::<Vec<_>>()
    };
    let (sa, sb) = (solo(a, b), solo(b, a));
    let numero = |v: &[String]| v.iter().any(|x| x.contains(|c: char| c.is_ascii_digit()) || matches!(x.as_str(), "i" | "ii" | "iii" | "iv"));
    let errata = |x: &String| sb.iter().any(|y| x.chars().count() > 4 && crate::citar::erratas(x, y) <= 1 + usize::from(x.chars().count() > 6));
    numero(&sa) || numero(&sb) || (!sb.is_empty() && !sa.iter().all(errata))
}

/// Documento de la biblioteca de un registro: por DOI o, si no lo tienen los dos, por el título que más se parece.
pub fn documento_de(docs: &[biblioteca::Documento], r: &Registro) -> Option<i64> {
    if let Some(d) = docs.iter().find(|d| !r.doi.is_empty() && d.doi.eq_ignore_ascii_case(&r.doi)) {
        return Some(d.id);
    }
    let quien = |a: &str| crate::texto::normalizar(&crate::formatos::apellido_cita(a.split(';').next().unwrap_or("")));
    let (suyo, firma) = (norm_titulo(&r.titulo), quien(&r.autores));
    let valen = docs.iter().filter(|d| d.anio == r.anio || d.anio.is_none() || r.anio.is_none()).filter_map(|d| {
        let titulo = norm_titulo(&d.titulo);
        let s = if titulo == suyo { 2.0 } else { similitud(&d.titulo, &r.titulo) };
        let otra = quien(&d.autores);
        let misma = firma == otra;
        // con dos DOI distintos solo pueden ser el preprint y su artículo, que se llaman igual
        let dos_doi = !d.doi.is_empty() && !r.doi.is_empty();
        (s >= 0.9 && (!dos_doi || (misma && titulo == suyo)) && !otro_titulo(&titulo, &suyo) && (misma || firma.is_empty() || otra.is_empty())).then_some((d.id, s, misma, d.anio == r.anio))
    });
    valen.max_by(|a, b| a.1.total_cmp(&b.1).then((a.2, a.3).cmp(&(b.2, b.3))).then(b.0.cmp(&a.0))).map(|x| x.0)
}

/// Registros pendientes de decidir a texto completo con lo que se sabe de cada criterio. Crea la matriz de elegibilidad
/// la primera vez y la pone al día después.
pub fn elegibilidad(con: &mut Connection, rev: i64, preparar: bool) -> Res<Value> {
    let r = revision::obtener(con, rev)?;
    let docs = biblioteca::listar(con, &biblioteca::Filtro::default())?;
    let regs: Vec<Registro> = revision::registros(con, rev, "incluidos_ta")?;
    let columna = |c: String, incluir: bool| Columna {
        id: String::new(),
        nombre: format!("{} {c}", if incluir { "Incluir:" } else { "Excluir:" }),
        pregunta: format!("¿cumple el estudio este criterio: «{c}»?"),
        tipo: "criterio".into(),
    };
    let mut columnas: Vec<Columna> = criterios(&r.incluir).into_iter().map(|c| columna(c, true)).collect();
    columnas.extend(criterios(&r.excluir).into_iter().map(|c| columna(c, false)));
    let pares: Vec<(i64, Option<i64>, bool)> = regs
        .iter()
        .map(|x| {
            let d = documento_de(&docs, x);
            (x.id, d, d.is_some_and(|i| docs.iter().any(|y| y.id == i && y.tipo == "texto")))
        })
        .collect();
    let mut id: Option<i64> = con.query_row("SELECT id FROM matrices WHERE revision_id=? ORDER BY id DESC LIMIT 1", [rev], |f| f.get(0)).optional()?;
    if preparar {
        if columnas.is_empty() {
            return Err(malo("Escribe primero los criterios de la revisión, uno por línea."));
        }
        let columnas = matriz::limpiar_columnas(columnas)?;
        let con_texto: Vec<i64> = pares.iter().filter(|p| p.2).filter_map(|p| p.1).collect();
        match id {
            None => id = Some(matriz::crear(con, &format!("Elegibilidad: {}", r.nombre), &columnas, &con_texto, Some(rev))?),
            Some(m) => {
                // si cambiaron los criterios, lo que ya no se pregunta se quita y lo demás se conserva
                for a in matriz::columnas(con, m)? {
                    if columnas.iter().all(|n| n.id != a.id || n.pregunta != a.pregunta) {
                        con.execute("DELETE FROM celdas WHERE matriz_id=? AND columna=?", params![m, a.id])?;
                        matriz::segunda::olvidar(con, m, None, Some(&a.id))?;
                    }
                }
                con.execute("UPDATE matrices SET columnas=? WHERE id=?", params![serde_json::to_string(&columnas).unwrap_or_default(), m])?;
                matriz::poner_documentos(con, m, &con_texto)?;
            }
        }
    }
    let m = id.map(|i| matriz::completa(con, i)).transpose()?;
    let celdas = |doc: Option<i64>| -> Value {
        let filas = m.as_ref().and_then(|m| m["filas"].as_array());
        filas.into_iter().flatten().find(|f| f["id"].as_i64() == doc && doc.is_some()).map(|f| f["celdas"].clone()).unwrap_or(json!({}))
    };
    let lista: Vec<Value> = regs
        .iter()
        .zip(&pares)
        .map(|(x, p)| {
            let mut v = serde_json::to_value(x).unwrap_or_default();
            v["doc_id"] = json!(p.1);
            v["con_texto"] = json!(p.2);
            v["celdas"] = celdas(p.1);
            v
        })
        .collect();
    Ok(json!({"matriz": id, "criterios": m.as_ref().map(|m| m["columnas"].clone()).unwrap_or(json!([])), "registros": lista,
              "con_texto": pares.iter().filter(|p| p.2).count(), "total": m.as_ref().map(|m| m["total"].clone()), "hechas": m.as_ref().map(|m| m["hechas"].clone())}))
}

#[cfg(test)]
mod pruebas {
    use super::*;
    use crate::revision::Revision;

    fn con_tres() -> (Connection, i64) {
        let mut con = crate::db::de_prueba("cribado");
        let rev = revision::guardar(&con, &Revision { nombre: "R".into(), incluir: "Adultos mayores\n- Mide sentido de vida".into(), excluir: "Muestra clínica".into(), ..Default::default() }).unwrap().id;
        let r = |t: &str, d: &str, a: i64| Referencia { titulo: t.into(), doi: d.into(), anio: Some(a), autores: "Li, A.; Ro, B.".into(), ..Default::default() };
        revision::importar(&mut con, rev, &[r("Purpose in life and mortality in older adults", "10.1/a", 2020), r("Meaning, loneliness and health", "", 2021), r("Tres", "10.1/c", 2022)], "RIS").unwrap();
        (con, rev)
    }

    #[test]
    fn ida_y_vuelta() {
        let (mut con, rev) = con_tres();
        let regs = revision::registros(&con, rev, "todos").unwrap();
        let ris = exportar_ris(&regs);
        assert!(ris.contains("ID  - RAGIS-") && ris.matches("ASReview_not_seen").count() == 3);
        let vuelta = ris.replacen("ASReview_not_seen", "ASReview_relevant", 1).replacen("ASReview_not_seen", "ASReview_irrelevant", 1);
        let v = importar_decisiones(&mut con, rev, "asreview.ris", &vuelta, false, None).unwrap();
        assert_eq!((v["incluidos"].as_i64(), v["excluidos"].as_i64(), v["sin_decision"].as_i64()), (Some(1), Some(1), Some(1)), "{v}");
        // CSV de ASReview: lo decidido aquí se respeta
        let csv = exportar_csv(&revision::registros(&con, rev, "todos").unwrap());
        assert_eq!(csv.lines().count(), 4);
        let c2 = "title,year,asreview_label\nPurpose in life and mortality in older adults,2020,0\n\"Meaning, loneliness and health\",2021,0\nOtro,2000,1\n";
        let v = importar_decisiones(&mut con, rev, "x.csv", c2, false, None).unwrap();
        assert_eq!((v["respetados"].as_i64(), v["excluidos"].as_i64(), v["sin_pareja"][0].as_str()), (Some(1), Some(1), Some("Otro")), "{v}");
        // Rayyan, con su motivo y un conflicto
        let ry = "key,title,year,doi,notes\n1,Tres,2022,10.1/c,\"RAYYAN-INCLUSION: {\"\"Ana\"\"=>\"\"Excluded\"\"} | RAYYAN-EXCLUSION-REASONS: wrong population\"\n2,\"Meaning, loneliness and health\",2021,,\"RAYYAN-INCLUSION: {\"\"Ana\"\"=>\"\"Excluded\"\", \"\"Luis\"\"=>\"\"Included\"\"}\"\n";
        let v = importar_decisiones(&mut con, rev, "rayyan.csv", ry, true, None).unwrap();
        assert_eq!((v["excluidos"].as_i64(), v["sin_decision"].as_i64()), (Some(1), Some(1)), "{v}");
        assert_eq!(revision::registros(&con, rev, "todos").unwrap()[2].razon_ta, "wrong population");
        assert!(importar_decisiones(&mut con, rev, "x.csv", "title\nUno\n", false, None).is_err());
    }

    #[test]
    fn elegibilidad_con_criterios() {
        let (mut con, rev) = con_tres();
        con.execute("INSERT INTO documentos(id, titulo, doi, tipo, creado, modificado) VALUES (5,'Purpose in Life and Mortality in Older Adults','10.1/A','texto',0,0)", []).unwrap();
        for r in revision::registros(&con, rev, "todos").unwrap() {
            revision::decidir(&con, r.id, "ta", "incluir", "").unwrap();
        }
        assert!(elegibilidad(&mut con, rev, false).unwrap()["matriz"].is_null());
        let v = elegibilidad(&mut con, rev, true).unwrap();
        assert_eq!((v["criterios"].as_array().unwrap().len(), v["con_texto"].as_i64(), v["total"].as_i64()), (3, Some(1), Some(3)), "{v}");
        assert_eq!(v["registros"][0]["doc_id"], 5);
        let otra = elegibilidad(&mut con, rev, true).unwrap();
        assert_eq!(v["matriz"], otra["matriz"]);
    }

    /// El más parecido, no el primero que se parece bastante.
    #[test]
    fn cada_registro_con_su_documento() {
        let d = |id: i64, t: &str, a: &str, anio: i64, doi: &str| biblioteca::Documento { id, titulo: t.into(), autores: a.into(), anio: Some(anio), doi: doi.into(), ..Default::default() };
        let docs = [
            d(1, "Purpose in life and mortality in older adults: a cohort study in men", "Soler, Ana", 2020, ""),
            d(2, "Purpose in life and mortality in older adults: a cohort study in women", "Soler, Ana", 2020, ""),
            d(3, "Meaning-centred groups for older adults living in nursing homes: Study 1", "Paz, Luis", 2019, ""),
            d(4, "Sentido de la vida y salud", "Duarte, Inés", 2018, "10.1/pre"),
            d(5, "Loneliness, purpose and depressive symptoms in later life", "Rossi, Carla", 2021, ""),
        ];
        let r = |t: &str, a: &str, anio: i64, doi: &str| documento_de(&docs, &Registro { titulo: t.into(), autores: a.into(), anio: Some(anio), doi: doi.into(), ..Default::default() });
        assert_eq!(r("Purpose in Life and Mortality in Older Adults: A Cohort Study in Women.", "Soler A", 2020, ""), Some(2));
        assert_eq!(r("Purpose in life and mortality in older adults: a cohort study in men", "", 2020, "10.1/x"), Some(1));
        assert_eq!(r("Meaning-centred groups for older adults living in nursing homes: Study 2", "Paz, Luis", 2019, ""), None);
        assert_eq!(r("Loneliness, purpose and depressive symptoms in later life", "Verdi, Marco", 2021, ""), None);
        // sin el suyo en la biblioteca, el de los hombres no vale por el de las mujeres; una errata sí
        assert_eq!(documento_de(&docs[..1], &Registro { titulo: docs[1].titulo.clone(), ..Default::default() }), None);
        assert_eq!(r("Meaning-centered groups for older adults living in nursing homes: Study 1", "Paz, Luis", 2019, ""), Some(3));
        assert_eq!(r("Purpose in life and mortality in older adults", "Soler, Ana", 2020, ""), Some(1));
        // el preprint y su artículo tienen cada uno su DOI
        assert_eq!(r("Sentido de la vida y salud", "Duarte, Inés", 2018, "10.1/art"), Some(4));
        assert_eq!(r("Otro título del todo", "", 2000, "10.1/PRE"), Some(4));
    }
}
