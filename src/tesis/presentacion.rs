//! Las láminas de una presentación o un póster, con lo que ya está en «Mi tesis»: la ficha de cada pregunta, sus objetivos, el
//! método, lo que dice la literatura y los análisis. No se escribe nada nuevo: lo que falta se dice, y de dónde sale cada cosa va
//! en las notas de su lámina.
use super::{Evidencia, Nodo, DE_METODO};
use crate::diapositivas::Lamina;
use crate::estilos::Estilo;
use crate::util::{fecha, Res};
use crate::word::{literal, Bloque, Bloque::*};
use rusqlite::{Connection, OptionalExtension};
use serde_json::Value;
use std::collections::BTreeSet;

#[derive(Debug, Default)]
pub struct Presentacion {
    pub titulo: String,
    pub firma: String,
    pub laminas: Vec<Lamina>,
    /// Lo que la persona tiene que poner: aquí no se inventa.
    pub faltan: Vec<&'static str>,
    /// En una charla corta solo salen las preguntas y los objetivos generales, y hay más.
    pub solo_generales: bool,
}

/// Lo que cabe en una lámina sin que nadie tenga que leerla en voz alta.
const POR_LAMINA: usize = 5;
const FILAS: usize = 9;
const METODO_EN: [&str; 7] = ["Approach", "Design", "Population", "Sample and sampling", "Techniques and instruments", "Data analysis", "Ethics"];

/// «Pérez, Ana» → «Ana Pérez».
fn derecho(n: &str) -> String {
    n.split_once(',').map_or_else(|| n.trim().to_string(), |(a, b)| format!("{} {}", b.trim(), a.trim()))
}

fn corto(t: &str, palabras: usize) -> String {
    let v: Vec<&str> = t.split_whitespace().collect();
    if v.len() <= palabras { v.join(" ") } else { format!("{}…", v[..palabras].join(" ").trim_end_matches([',', ';', ':', '.'])) }
}

fn dato<'a>(n: &'a Nodo, k: &str) -> Option<&'a str> {
    n.datos.get(k).map(|x| x.trim()).filter(|x| !x.is_empty())
}

struct Textos {
    en: bool,
}

impl Textos {
    fn t(&self, es: &'static str, en: &'static str) -> &'static str {
        if self.en { en } else { es }
    }
    fn pagina(&self, p: Option<i64>) -> String {
        p.map(|p| format!(", {} {p}", self.t("p.", "p."))).unwrap_or_default()
    }
}

/// De una respuesta guardada, solo las frases que se comprobaron, con autor y año en vez de [n].
fn de_respuesta(con: &Connection, id: &str, docs: &mut BTreeSet<i64>) -> rusqlite::Result<Vec<(String, String)>> {
    let Some((frases, fuentes)) = con.query_row("SELECT frases, fuentes FROM preguntas WHERE id=?", [id], |r| Ok((r.get::<_, String>(0)?, r.get::<_, String>(1)?))).optional()? else { return Ok(vec![]) };
    let (frases, fuentes): (Vec<Value>, Vec<Value>) = (serde_json::from_str(&frases).unwrap_or_default(), serde_json::from_str(&fuentes).unwrap_or_default());
    let mut v = vec![];
    for f in frases.iter().filter(|f| f["estado"] == "respalda") {
        let (mut citas, mut notas) = (vec![], vec![]);
        for n in f["citas"].as_array().into_iter().flatten().filter_map(Value::as_u64) {
            let Some(x) = fuentes.get(n as usize - 1) else { continue };
            let cita = crate::mapa::citas::cita(x["autores"].as_str().unwrap_or(""), x["anio"].as_i64(), x["titulo"].as_str().unwrap_or(""));
            docs.extend(x["doc_id"].as_i64());
            if !citas.contains(&cita) {
                notas.push(format!("{cita}{}", x["pagina"].as_i64().map(|p| format!(", p. {p}")).unwrap_or_default()));
                citas.push(cita);
            }
        }
        let texto = crate::preguntar::sin_citas(f["texto"].as_str().unwrap_or(""));
        let citadas = if citas.len() > 3 { format!("{} (+{})", citas[..3].join("; "), citas.len() - 3) } else { citas.join("; ") };
        let texto = texto.trim().trim_end_matches('.');
        v.push((if citadas.is_empty() { format!("{texto}.") } else { format!("{texto} ({citadas}).") }, notas.join("; ")));
    }
    Ok(v)
}

/// Lo que dice una pieza de evidencia de la literatura, y de dónde sale.
fn de_literatura(con: &Connection, x: &Textos, e: &Evidencia, docs: &mut BTreeSet<i64>) -> rusqlite::Result<Vec<(String, String)>> {
    if !e.existe {
        return Ok(vec![]);
    }
    Ok(match e.tipo.as_str() {
        "pregunta" => de_respuesta(con, &e.referencia, docs)?,
        // un artículo entero, sin decir qué se toma de él, no da para una lámina
        "idea" | "recorte" | "fila" => {
            let propio: bool = e.doc_id.map(|d| con.query_row("SELECT propio FROM documentos WHERE id=?", [d], |r| r.get(0)).optional()).transpose()?.flatten().unwrap_or(false);
            if propio {
                return Ok(vec![]); // las palabras de quien participó no salen solas a una pantalla
            }
            docs.extend(e.doc_id);
            // de una idea, la idea; sus palabras exactas van a las notas. Lo subrayado, entre comillas: son palabras del artículo
            let (dice, literal) = match e.tipo.as_str() {
                "idea" => e.texto.split_once(" «").map_or((e.texto.clone(), ""), |(a, b)| (a.to_string(), b.trim_end_matches('»'))),
                "recorte" => (format!("«{}»", corto(&e.texto, 32)), e.texto.as_str()),
                _ => (corto(&e.texto, 32), ""),
            };
            let mut de = format!("{}{}", e.cita, x.pagina(e.pagina));
            if !literal.is_empty() {
                de.push_str(&format!(": «{literal}»"));
            }
            if !e.nota.trim().is_empty() {
                de.push_str(&format!("\n{}: {}", x.t("Tu nota", "Your note"), e.nota.trim()));
            }
            vec![(format!("{} ({}).", dice.trim_end_matches('.'), e.cita), de)]
        }
        "revision" | "certeza" | "metaanalisis" => {
            let que = match e.tipo.as_str() {
                "revision" => x.t("Mi revisión", "My review"),
                "certeza" => x.t("Certeza de la evidencia en mi revisión (GRADE)", "Certainty of the evidence in my review (GRADE)"),
                _ => x.t("Mi metaanálisis", "My meta-analysis"),
            };
            vec![(format!("{}: {}", e.titulo.trim_end_matches('.'), e.texto), que.to_string())]
        }
        _ => vec![],
    })
}

/// Una lámina por análisis unido: qué salió, su tabla y, en las notas, los números y lo que no se cumplió.
fn de_analisis(con: &Connection, x: &Textos, n: &Nodo, e: &Evidencia, avisos: &mut Vec<String>) -> rusqlite::Result<Option<Lamina>> {
    let Some((titulo, salida, guion)) = con.query_row("SELECT titulo, salida, guion FROM datos_analisis WHERE id=?", [&e.referencia], |r| Ok((r.get::<_, String>(0)?, r.get::<_, String>(1)?, r.get::<_, String>(2)?))).optional()? else { return Ok(None) };
    let s = crate::estadistica::decimales::a_la_vista(&serde_json::from_str(&salida).unwrap_or_default(), &guion);
    let texto = |v: &Value| v.as_str().unwrap_or("").to_string();
    let mut puntos: Vec<String> = s["lectura"].as_array().into_iter().flatten().map(texto).take(3).collect();
    let apa = texto(&s["apa"]);
    if !apa.is_empty() {
        puntos.push(apa);
    }
    let t = &s["tablas"][0];
    let fila = |v: &Value| v.as_array().into_iter().flatten().map(|c| c.as_str().map_or_else(|| c.to_string(), String::from)).collect::<Vec<_>>();
    let mut tabla: Vec<Vec<String>> = vec![];
    if fila(&t["columnas"]).len() <= 8 {
        tabla.push(fila(&t["columnas"]));
        tabla.extend(t["filas"].as_array().into_iter().flatten().take(FILAS - 1).map(fila));
    }
    if tabla.len() < 2 {
        tabla.clear();
    }
    let mut notas = vec![format!("{}: {} · n = {}", x.t("Análisis", "Analysis"), titulo, s["n"])];
    if t["filas"].as_array().is_some_and(|f| f.len() >= FILAS) {
        notas.push(x.t("La tabla entera está en RAGIS, en ese análisis.", "The full table is in RAGIS, in that analysis.").into());
    }
    for q in s["supuestos"].as_array().into_iter().flatten().filter(|q| q["bien"] == false) {
        let a = format!("{titulo}: {} ({})", texto(&q["que"]), texto(&q["dice"]));
        notas.push(format!("{}: {a}", x.t("No se cumple", "Not met")));
        avisos.push(a);
    }
    Ok(Some(Lamina { titulo: n.titulo.clone(), puntos, tabla, notas, ..Default::default() }))
}

/// Una lámina, o varias si no cabe en una.
fn repartir(titulo: &str, puntos: Vec<(String, String)>) -> Vec<Lamina> {
    let trozos: Vec<&[(String, String)]> = puntos.chunks(POR_LAMINA).collect();
    let n = trozos.len();
    trozos
        .into_iter()
        .enumerate()
        .map(|(i, v)| Lamina {
            titulo: if n > 1 { format!("{titulo} ({}/{n})", i + 1) } else { titulo.into() },
            puntos: v.iter().map(|p| p.0.clone()).collect(),
            notas: v.iter().enumerate().filter(|(_, p)| !p.1.is_empty()).map(|(i, p)| format!("{}. {}", i + 1, p.1)).collect(),
            ..Default::default()
        })
        .collect()
}

fn sin_fuente(v: impl IntoIterator<Item = String>) -> Vec<(String, String)> {
    v.into_iter().map(|t| (t, String::new())).collect()
}

/// Lo que dura la exposición, en minutos: cuanto más corta, menos se cuenta de cada cosa. En un póster cabe lo que en una charla
/// corta, pero con todas las preguntas y los objetivos.
pub const POSTER: usize = 0;

pub fn preparar(con: &Connection, v: &[Nodo], estilo: &Estilo, minutos: usize, en: bool) -> Res<Presentacion> {
    let x = Textos { en };
    let de = |t: &str| v.iter().filter(|n| n.tipo == t).collect::<Vec<&Nodo>>();
    let (p, firma) = (crate::proyecto::leer(con)?, crate::proyecto::firma(con)?);
    let (preguntas, objetivos, hipotesis) = (de("pregunta"), de("objetivo"), de("hipotesis"));
    let mut s = Presentacion::default();
    let mut docs = BTreeSet::new();
    let mut avisos = vec![];
    let cuantos = match minutos {
        0..=12 => 3,
        13..=25 => 5,
        _ => 10,
    };

    s.titulo = [firma.titulo.as_str(), p.nombre.as_str(), preguntas.first().map_or("", |n| n.titulo.as_str())].into_iter().find(|t| !t.trim().is_empty()).unwrap_or(x.t("Mi investigación", "My research")).to_string();
    let autores: Vec<String> = firma.autores.iter().map(|a| if a.filiacion.is_empty() { derecho(&a.nombre) } else { format!("{} · {}", derecho(&a.nombre), a.filiacion) }).collect();
    if autores.is_empty() {
        s.faltan.push("Quién firma: se pone en Proyecto → Paquete reproducible.");
    }
    s.firma = autores.join("; ");
    s.laminas.push(Lamina { titulo: s.titulo.clone(), puntos: autores.into_iter().chain([crate::util::mes(&fecha(crate::util::ahora()), en)]).collect(), portada: true, ..Default::default() });

    let porque: Vec<String> = preguntas.iter().filter_map(|n| dato(n, "porque")).map(|t| corto(t, 40)).collect();
    let falta: Vec<String> = preguntas.iter().filter_map(|n| dato(n, "falta")).map(|t| corto(t, 40)).collect();
    if porque.is_empty() && falta.is_empty() {
        s.faltan.push("Por qué importa y qué falta por saber: se escribe en la ficha de cada pregunta.");
    }
    s.laminas.extend(repartir(x.t("El problema", "The problem"), sin_fuente(porque.into_iter().chain(falta))));

    let generales = |v: &[&Nodo]| -> Vec<String> {
        let g: Vec<String> = v.iter().filter(|n| !v.iter().any(|m| Some(m.id) == n.padre_id)).map(|n| n.titulo.clone()).collect();
        if minutos > 12 || minutos == POSTER { v.iter().map(|n| n.titulo.clone()).collect() } else { g }
    };
    if generales(&preguntas).len() < preguntas.len() || generales(&objetivos).len() < objetivos.len() {
        s.solo_generales = true;
    }
    if preguntas.is_empty() {
        s.faltan.push("La pregunta de investigación.");
    }
    s.laminas.extend(repartir(x.t("Preguntas", "Questions"), sin_fuente(generales(&preguntas))));
    s.laminas.extend(repartir(x.t("Objetivos", "Aims"), sin_fuente(generales(&objetivos))));

    // lo que dice la literatura, sin repetir una frase unida en dos sitios
    let mut dicho = BTreeSet::new();
    let mut sabido = vec![];
    for n in v.iter().filter(|n| n.tipo != "metodo") {
        let mut suyas = vec![];
        for e in &n.evidencia {
            suyas.extend(de_literatura(con, &x, e, &mut docs)?.into_iter().filter(|p| dicho.insert(p.0.clone())));
        }
        let fuera = suyas.len().saturating_sub(cuantos);
        suyas.truncate(cuantos);
        if let (Some(u), true) = (suyas.last_mut(), fuera > 0) {
            u.1.push_str(&format!("\n{} {fuera} {}", x.t("Quedan", "There are"), x.t("más en «Mi tesis».", "more in «My thesis».")));
        }
        sabido.extend(suyas);
    }
    if sabido.is_empty() {
        s.faltan.push("Lo que dice la literatura: une ideas, recortes o respuestas a tus preguntas y apartados.");
    }
    s.laminas.extend(repartir(x.t("Qué se sabe", "What is known"), sabido));

    s.laminas.extend(repartir(
        x.t("Hipótesis", "Hypotheses"),
        sin_fuente(hipotesis.iter().map(|n| n.titulo.clone()).chain(preguntas.iter().filter_map(|n| dato(n, "refutaria")).map(|t| format!("{} {}", x.t("La refutaría:", "It would be refuted by:"), corto(t, 30))))),
    ));

    let metodo = v.iter().find(|n| n.tipo == "metodo");
    let filas: Vec<String> = metodo.map(|m| DE_METODO.iter().zip(METODO_EN).filter_map(|((k, es), ingles)| dato(m, k).map(|t| format!("{}: {}", if en { ingles } else { es }, corto(t, 30)))).collect()).unwrap_or_default();
    if filas.is_empty() {
        s.faltan.push("El método.");
    } else {
        s.laminas.push(Lamina { titulo: x.t("Método", "Method").into(), puntos: filas, ..Default::default() });
    }

    let mut resultados = 0;
    for n in v {
        for e in n.evidencia.iter().filter(|e| e.tipo == "analisis") {
            if let Some(l) = de_analisis(con, &x, n, e, &mut avisos)? {
                s.laminas.push(l);
                resultados += 1;
            }
        }
    }
    if resultados == 0 {
        s.faltan.push("Los resultados: une tus análisis de datos a la hipótesis o al objetivo que contestan.");
    }

    let decidido: Vec<String> = preguntas.iter().filter_map(|n| dato(n, "decision")).map(|t| corto(t, 40)).collect();
    if decidido.is_empty() {
        s.faltan.push("Las conclusiones: se escriben en la ficha de cada pregunta, en «Qué decidí».");
    }
    s.laminas.extend(repartir(x.t("Conclusiones", "Conclusions"), sin_fuente(decidido)));
    s.faltan.push("Los límites del estudio, con tus palabras.");
    if !avisos.is_empty() {
        s.laminas.push(Lamina { titulo: x.t("Límites", "Limitations").into(), puntos: avisos.into_iter().take(POR_LAMINA).collect(), notas: vec![x.t("Son los supuestos que no se cumplieron en los análisis. Añade los demás límites.", "These are the assumptions the analyses did not meet. Add the other limitations.").into()], ..Default::default() });
    }

    let refs: Vec<_> = crate::biblioteca::listar(con, &Default::default())?.iter().filter(|d| docs.contains(&d.id)).map(crate::biblioteca::a_referencia).collect();
    if !refs.is_empty() {
        let lista: Vec<String> = estilo.lista(&refs, if en { "en" } else { "es" }).into_iter().map(|r| r.0).collect();
        s.laminas.extend(repartir(x.t("Referencias", "References"), sin_fuente(lista)));
    }
    Ok(s)
}

/// Para el póster: cada apartado una sola vez, sin la portada.
pub fn apartados(v: &[Lamina]) -> Vec<Lamina> {
    let base = |t: &str| t.rsplit_once(" (").filter(|(_, n)| n.ends_with(')') && n.contains('/') && n.len() <= 7).map_or(t, |x| x.0).to_string();
    let mut s: Vec<Lamina> = vec![];
    for l in v.iter().filter(|l| !l.portada) {
        let titulo = base(&l.titulo);
        match s.last_mut().filter(|u| u.titulo == titulo && l.tabla.is_empty() && u.tabla.is_empty()) {
            Some(u) => {
                u.puntos.extend(l.puntos.iter().cloned());
                u.notas.extend(l.notas.iter().cloned());
            }
            None => s.push(Lamina { titulo, ..l.clone() }),
        }
    }
    s
}

/// El guion para quien habla: cada lámina con lo que enseña y de dónde sale.
pub fn guion(p: &Presentacion) -> Vec<Bloque> {
    let mut s = vec![Titulo(1, literal(&p.titulo))];
    for (i, l) in p.laminas.iter().enumerate().skip(1) {
        s.push(Titulo(2, format!("{}. {}", i + 1, literal(&l.titulo))));
        s.extend(l.puntos.iter().map(|t| Punto(literal(t))));
        if !l.tabla.is_empty() {
            s.push(Tabla(l.tabla.iter().map(|f| f.iter().map(|c| literal(c)).collect()).collect()));
        }
        s.extend(l.notas.iter().map(|t| Cita(literal(t))));
    }
    s
}

#[cfg(test)]
mod pruebas {
    use super::*;

    #[test]
    fn solo_lo_comprobado_y_lo_que_falta() {
        let mut c = crate::db::de_prueba("presentacion");
        c.execute_batch(
            r#"INSERT INTO documentos(id,tipo,titulo,autores,anio,propio,creado,modificado) VALUES (1,'texto','Propósito y salud','Paz, Ana',2019,0,0,0),(2,'texto','Entrevista a P1','',NULL,1,0,0);
            INSERT INTO recortes(id,doc_id,pagina,texto,nota,creado) VALUES (1,2,1,'Lo que dijo P1.','',0);
            INSERT INTO ideas(id,doc_id,tipo,idea,cita,pagina,estado,creada) VALUES (1,1,'hallazgo','El propósito va con menos soledad','Purpose was associated with less loneliness.',7,'aceptada',0);
            INSERT INTO preguntas(id,fecha,pregunta,respuesta,fuentes,frases,segundos,modelo) VALUES (1,0,'¿?','x','[{"n":1,"doc_id":1,"autores":"Paz, Ana","anio":2019,"titulo":"Propósito y salud","pagina":3}]',
              '[{"texto":"El propósito predice la salud [1].","citas":[1],"estado":"respalda"},{"texto":"Cura la gripe [1].","citas":[1],"estado":"no_consta"}]',1,'m');
            INSERT INTO datos_analisis(id,tabla_id,tipo,titulo,pedido,guion,salida,creado) VALUES (1,1,'correlaciones','Correlaciones','{}','','{"apa":"r(238) = .54, p < .001.","lectura":["Van juntas."],"n":240,"tablas":[{"columnas":["Variable","M"],"filas":[["Sentido","4.11"]]}],"supuestos":[{"bien":false,"que":"Normalidad","dice":"asimetría 2.10"},{"bien":true,"que":"Otra","dice":""}]}',0);"#,
        )
        .unwrap();
        let mut nuevo = |tipo: &str, padre: Option<i64>, titulo: &str, datos: &[(&str, &str)]| {
            super::super::guardar(&mut c, None, &Nodo { tipo: tipo.into(), padre_id: padre, titulo: titulo.into(), datos: datos.iter().map(|(a, b)| (a.to_string(), b.to_string())).collect(), ..Default::default() }).unwrap()
        };
        let p = nuevo("pregunta", None, "¿Va el sentido con la salud?", &[("porque", "Casi nadie lo mira"), ("decision", "Van juntos")]);
        let h = nuevo("hipotesis", Some(p), "A más sentido, más salud", &[]);
        nuevo("pregunta", Some(p), "¿Y en jubilados?", &[]);
        nuevo("metodo", None, "Método", &[("diseno", "Transversal")]);
        for (n, tipo, r) in [(p, "pregunta", "1"), (p, "idea", "1"), (p, "recorte", "1"), (h, "analisis", "1")] {
            super::super::unir(&c, n, tipo, r, "").unwrap();
        }
        let estilo = crate::estilos::abrir(std::path::Path::new("/no"), "apa").unwrap();
        let v = super::super::nodos(&c).unwrap();
        let s = preparar(&c, &v, &estilo, 15, false).unwrap();
        let de = |t: &str| s.laminas.iter().find(|l| l.titulo == t).unwrap_or_else(|| panic!("falta «{t}»: {:?}", s.laminas));
        assert_eq!(s.laminas.iter().map(|l| l.titulo.as_str()).collect::<Vec<_>>(), ["¿Va el sentido con la salud?", "El problema", "Preguntas", "Qué se sabe", "Hipótesis", "Método", "A más sentido, más salud", "Conclusiones", "Límites", "Referencias"]);
        assert_eq!(de("Qué se sabe").puntos, ["El propósito predice la salud (Paz, 2019).", "El propósito va con menos soledad (Paz, 2019)."]);
        assert_eq!(de("Qué se sabe").notas, ["1. Paz, 2019, p. 3", "2. Paz, 2019, p. 7: «Purpose was associated with less loneliness.»"]);
        assert_eq!((de("A más sentido, más salud").tabla.len(), de("Límites").puntos.len(), de("Método").puntos[0].as_str()), (2, 1, "Diseño: Transversal"));
        assert!(!format!("{:?}", s.laminas).contains("P1"), "lo que dijo quien participó no sale solo");
        assert_eq!(s.faltan.len(), 2, "quién firma y los límites: {:?}", s.faltan);
        assert!(crate::word::markdown(&guion(&s)).contains("## 7. A más sentido, más salud"));
        // la segunda pregunta sale siempre en el póster; en una charla corta no, y se dice
        let preguntas = |minutos: usize| {
            let s = preparar(&c, &v, &estilo, minutos, false).unwrap();
            (s.laminas.iter().find(|l| l.titulo == "Preguntas").unwrap().puntos.len(), s.solo_generales)
        };
        assert_eq!([preguntas(POSTER), preguntas(10), preguntas(15)], [(2, false), (1, true), (2, false)]);
        // sin nada escrito se dice qué falta y no se inventa
        let vacia = preparar(&crate::db::de_prueba("presentacion-vacia"), &[], &estilo, 10, true).unwrap();
        assert_eq!((vacia.laminas.len(), vacia.titulo.as_str(), vacia.faltan.len()), (1, "My research", 8));
    }

    #[test]
    fn el_poster_junta_lo_que_se_partio() {
        let l = |t: &str, p: &str| Lamina { titulo: t.into(), puntos: vec![p.into()], ..Default::default() };
        let v = [Lamina { portada: true, ..l("Título", "yo") }, l("Qué se sabe (1/2)", "a"), l("Qué se sabe (2/2)", "b"), l("Método", "c")];
        assert_eq!(apartados(&v).iter().map(|l| (l.titulo.as_str(), l.puntos.len())).collect::<Vec<_>>(), [("Qué se sabe", 2), ("Método", 1)]);
        assert_eq!((derecho("Pérez, Ana").as_str(), crate::util::mes("2026-12-23", false).as_str(), crate::util::mes("2027-01-02", true).as_str()), ("Ana Pérez", "diciembre de 2026", "January 2027"));
    }
}
