//! El paquete reproducible: lo que otra persona necesita para entender la investigación, repetir los cálculos y comprobar
//! que nada cambió. Sirve para depositarlo en OSF, Zenodo o el repositorio de una universidad; lo sube la persona.
//! Lo que puede llevar a alguien concreto no entra si no se pide, y siempre se dice qué se dejó fuera.
use crate::biblioteca::{self, Filtro};
use crate::codigos;
use crate::estadistica::{self as est, catalogo, informe as papel, r as en_r, Tabla};
use crate::formatos::{self, csv};
use crate::proyecto::Proyecto;
use crate::util::{malo, Res};
use crate::word::markdown;
use crate::{auditoria, etica, matriz, metaanalisis as meta, revision, tesis, usos};
use rusqlite::Connection;
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};
use std::collections::BTreeSet;

pub mod ficha;
pub use ficha::{Autor, Firma, LICENCIAS};

/// Qué se puede incluir: clave, nombre y qué lleva.
pub const PARTES: &[(&str, &str, &str)] = &[
    ("proyecto", "Protocolo, prerregistro y plan", "Cada versión congelada, con su texto exacto y su huella."),
    ("literatura", "Literatura", "Referencias, matrices, metaanálisis, búsquedas y cribado. Los artículos no: tienen sus derechos."),
    ("datos", "Datos del estudio", "Cada tabla en CSV, con su diccionario de variables."),
    ("analisis", "Análisis", "Cada guion con sus datos y su resultado, y un programa que los repite y compara."),
    ("codigos", "Libro de códigos", "Los códigos, qué significan y cuántas veces aparecen en cada documento."),
    ("citas", "Lo que dijeron las personas", "Los recortes de entrevistas y documentos, palabra por palabra, con sus códigos."),
    ("ia", "Uso de la IA", "Cada consulta: tarea, modelo, parámetros, fecha y huella de lo enviado y lo recibido."),
    ("auditoria", "Archivo de auditoría", "Cada acción, en orden y encadenada a la anterior."),
    ("textos", "Textos de la IA y de la auditoría", "Lo que la IA recibió y respondió y lo que se escribió en cada acción, palabra por palabra."),
];

/// Las que pueden llevar a una persona concreta: piden que los datos estén declarados.
const DELICADAS: [&str; 3] = ["datos", "citas", "textos"];

#[derive(Deserialize, Default, Debug, Clone)]
#[serde(default)]
pub struct Opciones {
    pub partes: BTreeSet<String>,
    /// Incluir también las variables que parecen identificar a alguien.
    pub identifican: bool,
    pub idioma: String,
}

#[derive(Serialize, Clone)]
pub struct Pieza {
    pub ruta: String,
    pub que: String,
    #[serde(skip)]
    pub datos: Vec<u8>,
}

#[derive(Default)]
pub struct Paquete {
    pub piezas: Vec<Pieza>,
    pub avisos: Vec<String>,
    /// Lo que se dejó fuera y por qué.
    pub fuera: Vec<String>,
    /// Carpeta de cada análisis, y si lleva sus datos.
    pub analisis: Vec<(String, bool)>,
    /// Las versiones de Python con que se calcularon.
    python: BTreeSet<String>,
    en: bool,
}

impl Paquete {
    fn d<'a>(&self, es: &'a str, en: &'a str) -> &'a str {
        if self.en { en } else { es }
    }
    fn pon(&mut self, ruta: String, que: &str, datos: impl Into<Vec<u8>>) {
        let ruta = if self.en { en_ingles(&ruta) } else { ruta };
        self.piezas.push(Pieza { ruta, que: que.to_string(), datos: datos.into() });
    }
}

/// Los nombres fijos de archivo, en inglés. `datos.csv` no cambia: es el que abren los guiones.
fn en_ingles(ruta: &str) -> String {
    const NOMBRES: [(&str, &str); 19] = [
        ("consistencia.", "consistency."), ("referencias.", "references."), ("dos-extracciones-", "two-extractions-"), ("matriz-", "matrix-"), ("metaanalisis-", "meta-analysis-"), ("criterios.", "criteria."), ("decisiones.", "decisions."), ("segunda-persona.", "second-screener."),
        ("busquedas.", "searches."), ("guion.", "script."), ("resultado.", "result."), ("sin-datos.", "no-data."), ("comprobar.", "check."), ("libro-de-codigos.", "codebook."), ("codigos-por-documento.", "codes-by-document."),
        ("recortes.", "excerpts."), ("registro.", "log."), ("declaracion.", "statement."), ("auditoria.", "audit."),
    ];
    let (carpeta, archivo) = ruta.rsplit_once('/').unwrap_or(("", ruta));
    let archivo = NOMBRES.iter().find_map(|(es, en)| archivo.strip_prefix(es).map(|resto| format!("{en}{resto}"))).unwrap_or_else(|| archivo.replace("sello.txt", "seal.txt"));
    if carpeta.is_empty() { archivo } else { format!("{carpeta}/{archivo}") }
}

/// Lo que conviene marcar de entrada según los datos que maneja el proyecto.
pub fn de_entrada(datos: &str) -> Vec<&'static str> {
    PARTES.iter().map(|p| p.0).filter(|p| match *p {
        "citas" | "textos" => false,
        "datos" | "analisis" => matches!(datos, "anonimos" | "ninguno"),
        _ => true,
    }).collect()
}

/// Nombre de archivo que vale en cualquier sistema y en una dirección web.
pub fn llano(s: &str) -> String {
    let t: String = crate::texto::normalizar(s).chars().map(|c| if c.is_ascii_alphanumeric() { c } else { '-' }).collect();
    let t = t.split('-').filter(|x| !x.is_empty()).collect::<Vec<_>>().join("-");
    let t: String = t.chars().take(50).collect();
    if t.is_empty() { "sin-nombre".into() } else { t.trim_end_matches('-').to_string() }
}

const MARCA: &str = "\u{feff}"; // para que Excel lea los acentos

pub fn reunir(con: &Connection, p: &Proyecto, o: &Opciones) -> Res<Paquete> {
    let mut q = Paquete { en: o.idioma == "en", ..Default::default() };
    let hay = |x: &str| o.partes.contains(x);
    if p.datos.is_empty() && DELICADAS.iter().any(|x| hay(x)) {
        return Err(malo("Antes declara qué datos maneja la investigación, en «Datos del proyecto»."));
    }
    let identificables = p.datos == "identificables";
    if identificables && DELICADAS.iter().any(|x| hay(x)) {
        q.avisos.push("El proyecto tiene datos identificables. No publiques este paquete sin revisarlo y sin que lo permitan el consentimiento y el comité de ética.".into());
    }
    if hay("proyecto") {
        proyecto(con, &mut q)?;
    }
    if hay("literatura") {
        literatura(con, &mut q)?;
    }
    if hay("datos") || hay("analisis") {
        estudio(con, &mut q, o)?;
    }
    if hay("codigos") || hay("citas") {
        cualitativo(con, &mut q, hay("codigos"), hay("citas"), identificables)?;
    }
    let textos = hay("textos");
    let carpeta = |q: &Paquete, n: usize, es: &str, en: &str| format!("{n}_{}", q.d(es, en));
    if hay("ia") {
        let c = carpeta(&q, 6, "ia", "ai");
        q.pon(format!("{c}/registro.csv"), q.d("Cada consulta a un modelo de IA", "Each request to an AI model"), format!("{MARCA}{}", crate::ia::registro::en_csv(con, textos)?));
        q.pon(format!("{c}/declaracion.txt"), q.d("Declaración de uso de IA", "AI use statement"), usos::declaracion(con, q.en)? + "\n");
    }
    if hay("auditoria") {
        let e = auditoria::comprobar(con)?;
        if let Some(n) = e.rota_en {
            q.avisos.push(format!("El archivo de auditoría no cuadra desde la anotación {n}: alguien cambió la base fuera de RAGIS."));
        }
        let c = carpeta(&q, 7, "auditoria", "audit");
        q.pon(format!("{c}/auditoria.csv"), q.d("Cada acción hecha en RAGIS, encadenada a la anterior", "Each action in RAGIS, chained to the previous one"), format!("{MARCA}{}", auditoria::en_csv(con, textos)?));
        if textos {
            q.pon(format!("{c}/comprobar.py"), q.d("Comprueba que nadie quitó ni cambió una anotación", "Checks that no entry was removed or changed"), include_str!("auditoria.py"));
        }
        q.pon(format!("{c}/sello.txt"), q.d("La última huella de la cadena", "The last hash of the chain"), format!("{} {}\n", e.sello, e.total));
    }
    for (k, n, _) in PARTES.iter().filter(|x| !hay(x.0)) {
        let ingles = ficha::EN.iter().find(|x| x.0 == *k).map_or(*n, |x| x.1);
        q.fuera.push(q.d(n, ingles).to_string());
    }
    Ok(q)
}

fn proyecto(con: &Connection, q: &mut Paquete) -> Res<()> {
    let (en, c) = (q.en, format!("1_{}", q.d("proyecto", "project")));
    for (clase, nombre, que) in [("etica", q.d("protocolo", "protocol"), q.d("Protocolo de ética", "Ethics protocol")), ("prerregistro", q.d("prerregistro", "preregistration"), q.d("Prerregistro", "Preregistration"))] {
        let todas = etica::versiones(con, clase)?;
        for (i, v) in todas.iter().enumerate() {
            let (v, exacto, f) = etica::version(con, v.id)?;
            let antes = todas.get(i + 1).map(|a| etica::version(con, a.id).map(|x| (x.0, x.2))).transpose()?;
            let b = if clase == "etica" { etica::informe::todo(&f.proyecto, &f.plan, Some(&v), antes.as_ref(), en) } else { etica::informe::prerregistro(&f.proyecto, &f.plan, Some(&v), antes.as_ref(), en) };
            q.pon(format!("{c}/{nombre}-v{}.md", v.numero), que, markdown(&b));
            q.pon(format!("{c}/{nombre}-v{}.json", v.numero), &format!("{que}: {} {}", q.d("texto exacto del que sale la huella", "exact text behind the hash"), v.huella), exacto);
        }
        if todas.is_empty() && !etica::leer(con, clase)?.values().all(|g| g.values().all(|v| v.is_empty())) {
            q.avisos.push(format!("«{que}» está escrito pero no tiene ninguna versión congelada, y no entra. Congélala en su pestaña."));
        }
    }
    let nodos = tesis::nodos_en(con, en)?;
    if !nodos.is_empty() {
        q.pon(format!("{c}/plan.md"), q.d("Preguntas, objetivos, hipótesis y variables", "Questions, aims, hypotheses, and variables"), markdown(&tesis::informe::plan(con, &nodos, en)?));
        q.pon(format!("{c}/consistencia.md"), q.d("Matriz de consistencia", "Consistency matrix"), markdown(&tesis::informe::matriz_de_consistencia(&nodos, en)));
    }
    Ok(())
}

/// Lo que se envió a cada base, sin correos ni claves.
fn sin_credenciales(enviado: &str) -> String {
    const FUERA: [&str; 6] = ["mailto=", "email=", "api_key=", "apikey=", "key=", "insttoken="];
    let una = |url: &str| {
        let Some((base, consulta)) = url.split_once('?') else { return url.to_string() };
        let v: Vec<&str> = consulta.split('&').filter(|x| !FUERA.iter().any(|k| x.to_lowercase().starts_with(k))).collect();
        format!("{base}?{}", v.join("&"))
    };
    // a veces son varias peticiones seguidas
    enviado.split(" | ").map(una).collect::<Vec<_>>().join(" | ")
}

fn literatura(con: &Connection, q: &mut Paquete) -> Res<()> {
    let c = format!("2_{}", q.d("literatura", "literature"));
    let docs = biblioteca::listar(con, &Filtro::default())?;
    if !docs.is_empty() {
        // los resúmenes son de las editoriales: no se reparten
        let refs: Vec<_> = docs.iter().map(biblioteca::a_referencia).map(|r| formatos::Referencia { resumen: String::new(), ..r }).collect();
        q.pon(format!("{c}/referencias.bib"), q.d("La bibliografía, en BibTeX", "The bibliography, in BibTeX"), formatos::escribir_bibtex(&refs));
        let mut s = format!("{MARCA}{}\n", csv(&["clave", "titulo", "autores", "anio", "revista", "doi", "doi_estado", "retractado"].map(String::from)));
        for d in &docs {
            s += &(csv(&[d.clave.clone(), d.titulo.clone(), d.autores.clone(), d.anio.map(|a| a.to_string()).unwrap_or_default(), d.revista.clone(), d.doi.clone(), d.doi_estado.clone(), if d.retractado { "si" } else { "" }.into()]) + "\n");
        }
        q.pon(format!("{c}/referencias.csv"), q.d("Cada referencia, con lo que se comprobó de su DOI", "Each reference, with what was checked about its DOI"), s);
        let sin = docs.iter().filter(|d| d.retractado).count();
        if sin > 0 {
            q.avisos.push(format!("Artículos retractados en la bibliografía: {sin}."));
        }
    }
    for m in matriz::listar(con)? {
        let id = m["id"].as_i64().unwrap_or(0);
        let x = matriz::completa(con, id)?;
        let nombre = x["nombre"].as_str().unwrap_or("").to_string();
        let faltan = x["filas"].as_array().into_iter().flatten().flat_map(|f| f["celdas"].as_object().into_iter().flatten()).filter(|(_, k)| k["estado"] == "revisar").count();
        if faltan > 0 {
            q.avisos.push(format!("La matriz «{nombre}» tiene celdas por revisar: {faltan}."));
        }
        q.pon(format!("{c}/matriz-{id}-{}.csv", llano(&nombre)), &format!("{}: {nombre}", q.d("Matriz de evidencia", "Evidence matrix")), format!("{MARCA}{}", matriz::tablas::tabla_csv(&x, q.en)));
        // quién es la otra persona no hace falta para repetir la revisión
        for (i, a) in matriz::segunda::todas(con, id)?.iter().enumerate() {
            let cual = if i == 0 { String::new() } else { format!("-{}", i + 2) };
            q.pon(format!("{c}/dos-extracciones-{id}{cual}-{}.csv", llano(&nombre)), &format!("{}: {nombre}. {}", q.d("Lo que extrajeron dos personas por separado y cómo se resolvió", "What two people extracted independently and how it was settled"), matriz::segunda::salida::frase(a, q.en)), format!("{MARCA}{}", matriz::segunda::salida::csv(a, q.en)));
        }
    }
    for m in meta::guardados::listar(con)? {
        let id = m["id"].as_i64().unwrap_or(0);
        let e = meta::guardados::leer(con, id)?;
        let base = format!("{c}/metaanalisis-{id}-{}", llano(&e.titulo));
        q.pon(format!("{base}.R"), &format!("{}: {}", q.d("Metaanálisis en R, con sus datos", "Meta-analysis in R, with its data"), e.titulo), meta::guardados::guion(&e, q.en));
        if let Ok(r) = meta::calcular(&e) {
            q.pon(format!("{base}.svg"), &format!("{}: {}", q.d("Gráfico de bosque", "Forest plot"), e.titulo), meta::bosque_svg(&r, &e.titulo, q.en));
            q.pon(format!("{base}.json"), &format!("{}: {}", q.d("Datos y resultado", "Data and result"), e.titulo), serde_json::to_string_pretty(&json!({"entrada": e, "resultado": r})).unwrap_or_default());
        }
    }
    for r in revision::listar(con)? {
        let id = r["revision"]["id"].as_i64().unwrap_or(0);
        let r = revision::obtener(con, id)?;
        let base = format!("{c}/{}-{id}-{}", q.d("revision", "review"), llano(&r.nombre));
        // con qué criterios se decidió, y qué cambió por el camino
        let texto = format!("# {}\n\n{}", r.nombre, crate::word::markdown(&revision::criterios::documento(&r, q.en)));
        q.pon(format!("{base}/criterios.md"), q.d("Pregunta y criterios de la revisión", "Review question and criteria"), texto);
        if let Some(d) = revision::diferencias::calcular(con, id)? {
            q.pon(format!("{base}/{}.md", q.d("diferencias-con-el-protocolo", "differences-from-protocol")), q.d("Qué cambió desde que se congeló el protocolo, cuándo y por qué", "What changed since the protocol was fixed, when and why"), crate::word::markdown(&revision::diferencias::documento(&d, q.en)));
        }
        q.pon(format!("{base}/decisiones.csv"), q.d("Cada registro, con cada decisión y su razón", "Each record, with each decision and its reason"), format!("{MARCA}{}", revision::csv(con, id)?));
        let p = revision::prisma(con, id)?;
        q.pon(format!("{base}/{}.md", q.d("busqueda", "search")), q.d("Qué se buscó en cada base, cuándo, cuánto había y cuánto se trajo", "What was searched in each source, when, how many results it had and how many were retrieved"), crate::word::markdown(&revision::importaciones::documento(&revision::importaciones::listar(con, id)?, &r.nombre, q.en)));
        q.pon(format!("{base}/prisma.svg"), q.d("Diagrama de flujo PRISMA", "PRISMA flow diagram"), revision::prisma_svg(&p, &r.nombre, q.en));
        let sesgo = crate::sesgo::tabla(con, id)?;
        if let Some(svg) = crate::sesgo::salida::svg(&sesgo, q.en).filter(|_| sesgo.estudios.iter().any(|e| e.juicios.iter().any(Option::is_some))) {
            q.pon(format!("{base}/{}.svg", q.d("riesgo-de-sesgo", "risk-of-bias")), q.d("Riesgo de sesgo de cada estudio", "Risk of bias of each study"), svg);
            q.pon(format!("{base}/{}.md", q.d("riesgo-de-sesgo", "risk-of-bias")), q.d("Cada juicio con su razón y su cita", "Each judgement with its reason and quote"), crate::word::markdown(&crate::sesgo::salida::documento(&sesgo, &r.nombre, q.en)));
        }
        if crate::certeza::hay(con, id)? {
            q.pon(format!("{base}/{}.md", q.d("resumen-de-resultados", "summary-of-findings")), q.d("La certeza de la evidencia de cada resultado (GRADE)", "The certainty of the evidence for each outcome (GRADE)"), crate::word::markdown(&crate::certeza::documento(con, id, q.en)?));
            q.pon(format!("{base}/certeza.csv"), q.d("Cuánto baja o sube cada factor, y por qué", "How much each factor lowers or raises it, and why"), format!("{MARCA}{}", crate::certeza::csv(con, id, q.en)?));
        }
        q.pon(format!("{base}/prisma.json"), q.d("Los números del diagrama", "The numbers in the diagram"), serde_json::to_string_pretty(&p).unwrap_or_default());
        let segundas: Vec<[String; 6]> = con
            .prepare("SELECT d.registro_id, d.revisor, d.fase, d.decision, d.razon, d.como FROM decisiones d JOIN registros r ON r.id=d.registro_id WHERE r.revision_id=? ORDER BY 1,2,3")?
            .query_map([id], |r| Ok([r.get::<_, i64>(0)?.to_string(), r.get(1)?, r.get(2)?, r.get(3)?, r.get(4)?, r.get(5)?]))?
            .collect::<Result<_, _>>()?;
        if !segundas.is_empty() {
            // quién es la otra persona no hace falta para repetir la revisión
            let quienes: Vec<String> = segundas.iter().map(|x| x[1].clone()).filter(|x| !["", "="].contains(&x.as_str())).collect::<BTreeSet<_>>().into_iter().collect();
            let mut s = format!("{MARCA}{}\n", csv(&["registro", "persona", "fase", "decision", "razon", "como"].map(String::from)));
            for mut x in segundas {
                // la primera persona, lo que se acordó, y las demás por su número
                x[1] = match x[1].as_str() {
                    "" => "1".into(),
                    "=" => q.d("acordado", "agreed").into(),
                    _ => (quienes.iter().position(|q| *q == x[1]).unwrap_or(0) + 2).to_string(),
                };
                s += &(csv(&x) + "\n");
            }
            q.pon(format!("{base}/segunda-persona.csv"), q.d("Las decisiones de la segunda persona que cribó", "The decisions of the second screener"), s);
        }
    }
    let busquedas: Vec<(i64, Option<i64>, String, String, String)> =
        con.prepare("SELECT creada, revision_id, consulta, fuentes, filtros FROM estrategias ORDER BY id")?.query_map([], |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?, r.get(3)?, r.get(4)?)))?.collect::<Result<_, _>>()?;
    if !busquedas.is_empty() {
        let mut s = format!("{MARCA}{}\n", csv(&["fecha_utc", "revision", "consulta", "filtros", "base", "consulta_enviada", "resultados", "estado"].map(String::from)));
        for (creada, rev, consulta, fuentes, filtros) in busquedas {
            for f in serde_json::from_str::<Value>(&fuentes).unwrap_or_default().as_array().into_iter().flatten() {
                let t = |k: &str| f[k].as_str().unwrap_or("").to_string();
                s += &(csv(&[crate::util::fecha_hora(creada), rev.map(|r| r.to_string()).unwrap_or_default(), consulta.clone(), filtros.clone(), t("nombre"), sin_credenciales(&t("consulta_enviada")), f["total"].as_i64().map(|x| x.to_string()).unwrap_or_default(), t("estado")]) + "\n");
            }
        }
        for base in ["Scopus", "Web of Science"].into_iter().filter(|b| s.contains(&format!(",{b},"))) {
            q.avisos.push(format!("Usaste {base}: nómbrala en tu trabajo con la fecha de las búsquedas, y mira en sus condiciones qué datos suyos puedes publicar."));
        }
        q.pon(format!("{c}/busquedas.csv"), q.d("Cada búsqueda: qué se envió a cada base, cuándo y cuántos resultados dio", "Each search: what was sent to each database, when, and how many results it gave"), s);
    }
    Ok(())
}

fn estudio(con: &Connection, q: &mut Paquete, o: &Opciones) -> Res<()> {
    let (con_datos, con_analisis) = (o.partes.contains("datos"), o.partes.contains("analisis"));
    let (cd, ca) = (format!("3_{}", q.d("datos", "data")), format!("4_{}", q.d("analisis", "analysis")));
    let mut tablas: Vec<(i64, Option<Tabla>, Vec<String>)> = vec![(0, None, vec![])];
    for x in est::listar(con)? {
        let t = est::obtener(con, x["id"].as_i64().unwrap_or(0))?;
        let quien = if o.identifican { vec![] } else { est::quien_es(&t) };
        tablas.push((t.id, Some(t), quien));
    }
    for (_, t, quien) in &tablas {
        let Some(t) = t.as_ref().filter(|_| con_datos) else { continue };
        let base = format!("{cd}/{}-{}", t.id, llano(&t.nombre));
        let van: Vec<&str> = t.variables.iter().map(|v| v.nombre.as_str()).filter(|n| !quien.iter().any(|x| x == n)).collect();
        q.pon(format!("{base}.csv"), &format!("{}: {}", q.d("Datos", "Data"), t.nombre), t.a_csv(Some(&van)));
        q.pon(format!("{base}-{}.csv", q.d("diccionario", "codebook")), &format!("{}: {}", q.d("Qué es cada variable y qué significan sus códigos", "What each variable is and what its codes mean"), t.nombre), diccionario(t, &van));
        if !quien.is_empty() {
            let que = q.d("variables que parecen identificar a alguien", "variables that seem to identify someone");
            q.fuera.push(format!("{} ({que}): {}", t.nombre, quien.join(", ")));
        }
        if let Some((cuales, n)) = est::unicos(t, quien) {
            q.avisos.push(format!("En «{}», {n} de {} casos tienen una combinación única de {}: quien conozca a esas personas podría reconocerlas. Agrupa valores (la edad, en tramos) o quita alguna.", t.nombre, t.filas.len(), cuales.join(", ")));
        }
    }
    if !con_analisis {
        return Ok(());
    }
    let mut paquetes: BTreeSet<String> = BTreeSet::new();
    let desde = q.piezas.len();
    for (id, t, quien) in &tablas {
        for x in est::hechos(con, *id)?.iter().rev() {
            let h = est::hecho(con, x["id"].as_i64().unwrap_or(0))?;
            let base = format!("{ca}/{:03}-{}", h.id, llano(&h.titulo));
            let pedido = catalogo::preparar(t.as_ref(), &h.pedido, q.en).ok();
            let usadas: Vec<&str> = pedido.iter().flat_map(|p| &p.usadas).map(String::as_str).collect();
            // sin los datos, la nube de puntos tampoco: cada punto es una persona
            let lleva = t.is_none() || (con_datos && pedido.is_some() && !usadas.iter().any(|u| quien.iter().any(|x| x == u)));
            let mut salida = h.salida.clone();
            if !lleva {
                if let Some(g) = salida["graficos"].as_array_mut() {
                    g.retain(|g| g["tipo"] != "dispersion");
                }
            }
            q.pon(format!("{base}/{}.md", q.d("informe", "report")), &h.titulo, markdown(&papel::bloques(&h, t.as_ref(), papel::en_ingles(&h), 1)));
            q.pon(format!("{base}/guion.py"), &format!("{}: {}", q.d("El guion que se corrió", "The script that was run"), h.titulo), h.guion.clone());
            q.pon(format!("{base}/resultado.json"), &format!("{}: {}", q.d("Lo que salió", "What came out"), h.titulo), serde_json::to_string_pretty(&salida).unwrap_or_default());
            if let Some(p) = &pedido {
                q.pon(format!("{base}/guion.R"), &format!("{}: {}", q.d("El mismo análisis en R", "The same analysis in R"), h.titulo), en_r::guion(p));
            }
            if let Some(t) = t.as_ref().filter(|_| lleva) {
                q.pon(format!("{base}/datos.csv"), &format!("{}: {}", q.d("Los datos que usa", "The data it uses"), h.titulo), t.a_csv(Some(&usadas)));
                if t.huella != h.huella {
                    q.avisos.push(format!("«{}» se calculó antes de cambiar la tabla: repítelo, o no saldrá lo mismo.", h.titulo));
                }
            }
            if !lleva {
                q.pon(format!("{base}/sin-datos.txt"), q.d("Por qué no están sus datos", "Why its data are not here"), q.d("Los datos de este análisis no se publican: pídelos a quien firma el paquete.\n", "The data for this analysis are not published: ask the authors of this package.\n"));
            }
            q.python.extend(h.salida["versiones"]["Python"].as_str().map(String::from));
            for (k, v) in h.salida["versiones"].as_object().into_iter().flatten().filter(|(k, _)| *k != "Python") {
                paquetes.insert(format!("{k}=={}", v.as_str().unwrap_or("")));
            }
            q.analisis.push((base, lleva));
        }
    }
    q.piezas[desde..].sort_by(|a, b| a.ruta.cmp(&b.ruta));
    q.analisis.sort();
    if !q.analisis.is_empty() {
        q.pon(format!("{ca}/comprobar.py"), q.d("Repite cada análisis y lo compara con lo guardado", "Repeats each analysis and compares it with what was saved"), include_str!("comprobar.py"));
        q.pon(format!("{ca}/requirements.txt"), q.d("Los paquetes de Python, con su versión", "The Python packages, with their versions"), paquetes.into_iter().collect::<Vec<_>>().join("\n") + "\n");
    }
    Ok(())
}

fn diccionario(t: &Tabla, van: &[&str]) -> String {
    let mut s = format!("{MARCA}{}\n", csv(&["variable", "etiqueta", "tipo", "valores", "sin_dato", "de_donde_sale"].map(String::from)));
    for v in t.variables.iter().filter(|v| van.contains(&v.nombre.as_str())) {
        let valores = v.valores.iter().map(|(k, n)| format!("{k} = {n}")).collect::<Vec<_>>().join("; ");
        let receta = v.receta.as_ref().map(|r| serde_json::to_string(r).unwrap_or_default()).unwrap_or_default();
        let tipo = json!(v.tipo()).as_str().unwrap_or("").to_string();
        s += &(csv(&[v.nombre.clone(), v.etiqueta.clone(), tipo, valores, v.perdidos.join("; "), receta]) + "\n");
    }
    s
}

fn cualitativo(con: &Connection, q: &mut Paquete, libro: bool, citas: bool, sin_titulos: bool) -> Res<()> {
    let c = format!("5_{}", q.d("codigos", "codes"));
    let todos = codigos::codigos(con)?;
    if todos.is_empty() {
        return Ok(());
    }
    if libro {
        let rutas = codigos::rutas(&todos);
        let mut s = format!("{MARCA}{}\n", csv(&["codigo", "que_significa", "recortes", "documentos"].map(String::from)));
        for k in &todos {
            s += &(csv(&[rutas[&k.id].clone(), k.descripcion.clone(), k.recortes.to_string(), k.documentos.to_string()]) + "\n");
        }
        q.pon(format!("{c}/libro-de-codigos.csv"), q.d("Los códigos y qué significan", "The codes and what they mean"), s);
        let mut t = codigos::tabla_csv(con, "")?;
        if sin_titulos {
            // el título de una entrevista suele llevar un nombre
            let filas = formatos::filas_csv(t.trim_start_matches(MARCA));
            let cabeza: Vec<String> = filas[0].iter().enumerate().map(|(i, x)| if i == 0 { x.clone() } else { format!("documento {i}") }).collect();
            t = MARCA.to_string() + &std::iter::once(&cabeza).chain(&filas[1..]).map(|f| csv(f) + "\n").collect::<String>();
        }
        q.pon(format!("{c}/codigos-por-documento.csv"), q.d("Cuántas veces aparece cada código en cada documento", "How many times each code appears in each document"), t);
    }
    if citas {
        q.pon(format!("{c}/recortes.csv"), q.d("Cada recorte, palabra por palabra, con sus códigos", "Each excerpt, verbatim, with its codes"), codigos::a_csv(con, &codigos::Filtro::default())?);
        q.avisos.push("Los recortes llevan lo que dijeron las personas: comprueba que no haya nombres, lugares ni hechos por los que se las reconozca.".into());
    }
    Ok(())
}

#[cfg(test)]
mod pruebas;
