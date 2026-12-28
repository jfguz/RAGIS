//! Repasar lo que hay en una pantalla: qué está bien, qué hay que mirar y qué está mal. Sin modelo: son reglas sobre lo mismo que recibe
//! la pantalla, así que aquí no entra nada que la persona no pueda ver.
use serde::Serialize;
use serde_json::Value;

#[derive(Serialize, Debug, PartialEq)]
pub struct Punto {
    /// bien | mirar | mal
    pub nivel: &'static str,
    pub texto: String,
    /// La pantalla o el botón donde se arregla.
    #[serde(skip_serializing_if = "String::is_empty")]
    pub ir: String,
    #[serde(skip_serializing_if = "str::is_empty")]
    pub pulsa: &'static str,
}

/// Qué hay en una pantalla («matriz/meta/4») y su número.
pub fn de_ruta(ruta: &str) -> (&'static str, Option<i64>) {
    let v: Vec<&str> = ruta.trim_start_matches('#').split('/').collect();
    let id = |i: usize| v.get(i).and_then(|x| x.parse::<i64>().ok());
    match (v[0], v.get(1).copied().unwrap_or("")) {
        ("preguntar", _) if id(1).is_some() => ("respuesta", id(1)),
        ("matriz", "meta") if id(2).is_some() => ("meta", id(2)),
        ("matriz", _) if id(1).is_some() => ("matriz", id(1)),
        ("revision", _) if id(1).is_some() => ("revision", id(1)),
        ("verificar", "manuscrito") if id(2).is_some() => ("manuscrito", id(2)),
        ("investigacion", "" | "plan" | "consistencia") => ("plan", None),
        _ => ("todo", None),
    }
}

struct Lista {
    en: bool,
    v: Vec<Punto>,
}

impl Lista {
    fn nueva(en: bool) -> Lista {
        Lista { en, v: vec![] }
    }
    fn pon(&mut self, nivel: &'static str, es: impl Into<String>, en: impl Into<String>) -> &mut Punto {
        self.v.push(Punto { nivel, texto: if self.en { en.into() } else { es.into() }, ir: String::new(), pulsa: "" });
        self.v.last_mut().expect("recién puesto")
    }
    /// Con su número delante y en singular o plural. Nada si es cero.
    fn cuenta(&mut self, nivel: &'static str, n: i64, es: [&str; 2], en: [&str; 2]) -> Option<&mut Punto> {
        let i = (n != 1) as usize;
        (n > 0).then(|| self.pon(nivel, format!("{n} {}", es[i]), format!("{n} {}", en[i])))
    }
    /// Lo malo primero.
    fn fin(mut self) -> Vec<Punto> {
        self.v.sort_by_key(|p| ["mal", "mirar", "bien"].iter().position(|x| *x == p.nivel));
        self.v
    }
}

fn n(v: &Value) -> i64 {
    v.as_i64().unwrap_or(0)
}

fn lista(v: &Value) -> impl Iterator<Item = &Value> {
    v.as_array().into_iter().flatten()
}

/// Una respuesta de Preguntar, con sus frases ya comprobadas.
pub fn respuesta(p: &Value, en: bool) -> Vec<Punto> {
    let mut l = Lista::nueva(en);
    let con = |e: &str| lista(&p["frases"]).filter(|f| f["estado"] == e && f["quitada"] != true).count() as i64;
    let marca = |k: &str| lista(&p["frases"]).filter(|f| f[k] == true).count() as i64;
    l.cuenta("bien", con("respalda"), ["frase respaldada por la página que cita", "frases respaldadas por la página que citan"], ["sentence supported by the page it cites", "sentences supported by the page they cite"]);
    l.cuenta("mal", con("contradice"), ["frase dice lo contrario que su fuente: no la uses", "frases dicen lo contrario que su fuente: no las uses"], ["sentence says the opposite of its source: do not use it", "sentences say the opposite of their source: do not use them"]);
    l.cuenta("mirar", con("no_consta") + con("cita_invalida"), ["frase que su fuente no respalda", "frases que su fuente no respalda"], ["sentence not supported by its source", "sentences not supported by their source"]);
    l.cuenta("mirar", con("sin_cita"), ["frase sin cita: no la uses como un dato", "frases sin cita: no las uses como un dato"], ["sentence without a citation: do not use it as a fact", "sentences without a citation: do not use them as facts"]);
    l.cuenta("mirar", con("sin_comprobar"), ["frase sin comprobar", "frases sin comprobar"], ["unchecked sentence", "unchecked sentences"]);
    l.cuenta("mirar", marca("de_otros"), ["frase cuenta lo que dijeron otros estudios: busca el original antes de citarla", "frases cuentan lo que dijeron otros estudios: busca el original antes de citarlas"], ["sentence reports what other studies said: find the original before citing it", "sentences report what other studies said: find the original before citing them"]);
    l.cuenta("bien", marca("quitada"), ["frase falsa que RAGIS quitó de la respuesta", "frases falsas que RAGIS quitó de la respuesta"], ["false sentence that RAGIS removed from the answer", "false sentences that RAGIS removed from the answer"]);
    if con("aviso") > 0 {
        l.pon("mirar", "Una parte de tu pregunta no tiene respuesta en tu biblioteca.", "Part of your question has no answer in your library.").ir = "#literatura".into();
    }
    let docs: std::collections::BTreeSet<i64> = lista(&p["fuentes"]).filter_map(|f| f["doc_id"].as_i64()).collect();
    if docs.len() == 1 && con("respalda") > 0 {
        l.pon("mirar", "Todo sale de un solo documento.", "Everything comes from a single document.");
    }
    if con("respalda") > 0 {
        l.pon("mirar", "Pulsa cada número y lee la página antes de citarla: RAGIS comprueba la frase, no la calidad del estudio.", "Press each number and read the page before citing it: RAGIS checks the sentence, not the quality of the study.");
    }
    l.fin()
}

/// Una matriz con sus celdas.
pub fn matriz(m: &Value, en: bool) -> Vec<Punto> {
    let mut l = Lista::nueva(en);
    let celdas = || lista(&m["filas"]).flat_map(|f| f["celdas"].as_object().into_iter().flat_map(|o| o.values()));
    let con = |e: &str| celdas().filter(|c| c["estado"] == e).count() as i64;
    let falta = n(&m["total"]) - n(&m["hechas"]);
    l.cuenta("bien", con("comprobada") + con("corregida"), ["celda con su dato encontrado en la cita", "celdas con su dato encontrado en la cita"], ["cell whose value was found in its quote", "cells whose value was found in their quote"]);
    l.cuenta("mirar", con("revisar"), ["celda por revisar: el dato no se encontró tal cual en su cita", "celdas por revisar: el dato no se encontró tal cual en su cita"], ["cell to review: the value was not found as such in its quote", "cells to review: the value was not found as such in their quote"]);
    l.cuenta("mirar", con("no_consta"), ["celda en «no consta»: puede estar en una tabla que no se leyó", "celdas en «no consta»: pueden estar en una tabla que no se leyó"], ["cell marked “not stated”: it may be in a table that was not read", "cells marked “not stated”: they may be in a table that was not read"]);
    if let Some(p) = l.cuenta("mirar", falta, ["celda sin rellenar", "celdas sin rellenar"], ["empty cell", "empty cells"]) {
        p.pulsa = "mat-rellenar";
    }
    // una columna que casi nadie tiene no sirve para comparar
    let filas = lista(&m["filas"]).count();
    for c in lista(&m["columnas"]) {
        let vacias = lista(&m["filas"]).filter(|f| f["celdas"][c["id"].as_str().unwrap_or("")]["estado"] == "no_consta").count();
        let t = c["nombre"].as_str().unwrap_or("");
        if filas > 1 && vacias == filas {
            l.pon("mirar", format!("Ningún documento da «{t}»: esa columna sobra, o hay que buscarla con otras palabras."), format!("No document gives “{t}”: that column is not needed, or it must be searched for in other words."));
        } else if filas >= 4 && vacias * 4 >= filas * 3 {
            l.pon("mirar", format!("«{t}» falta en {vacias} de {filas} documentos: con tan pocos no se puede comparar."), format!("“{t}” is missing in {vacias} of {filas} documents: with so few you cannot compare."));
        }
    }
    l.fin()
}

/// Un metaanálisis con su resultado, si lo tiene.
pub fn meta(m: &Value, en: bool) -> Vec<Punto> {
    let mut l = Lista::nueva(en);
    let r = &m["resultado"];
    if r.is_null() {
        l.pon("mal", "Todavía no combina nada: hacen falta al menos dos estudios con sus cifras completas.", "It does not combine anything yet: it needs at least two studies with complete figures.").pulsa = "meta-mas";
        return l.fin();
    }
    let k = n(&r["k"]);
    l.pon("bien", format!("Combina {k} estudios."), format!("It combines {k} studies."));
    if k < 5 {
        l.pon("mirar", "Con menos de cinco estudios, el resultado cambia mucho con cada uno. Preséntalo como exploratorio.", "With fewer than five studies, each one changes the result a lot. Present it as exploratory.");
    }
    let i2 = r["i2"].as_f64().unwrap_or(0.0);
    if i2 >= 50.0 {
        l.pon("mirar", format!("Los estudios difieren mucho entre sí (I² = {i2:.0} %): mira por qué antes de dar un solo número."), format!("The studies differ a lot from each other (I² = {i2:.0}%): look into why before giving a single number.")).pulsa = "meta-comparar";
    }
    if k < 10 {
        l.pon("mirar", "Con menos de diez estudios no se puede saber si faltan los no publicados.", "With fewer than ten studies you cannot tell whether unpublished ones are missing.");
    }
    l.cuenta("mirar", lista(&r["descartados"]).count() as i64, ["estudio fuera por falta de cifras", "estudios fuera por falta de cifras"], ["study left out for lack of figures", "studies left out for lack of figures"]);
    l.cuenta("mirar", lista(&r["avisos"]).count() as i64, ["aviso en la pantalla sobre las cifras", "avisos en la pantalla sobre las cifras"], ["warning on the screen about the figures", "warnings on the screen about the figures"]);
    l.fin()
}

/// Una revisión con su recuento PRISMA.
pub fn revision(v: &Value, en: bool) -> Vec<Punto> {
    let mut l = Lista::nueva(en);
    let (r, p) = (&v["revision"], &v["prisma"]);
    let vacio = |k: &str| r[k].as_str().is_none_or(|t| t.trim().is_empty());
    if vacio("pregunta") || vacio("incluir") {
        l.pon("mal", "Faltan la pregunta o los criterios. Escríbelos antes de cribar.", "The question or the criteria are missing. Write them before screening.").pulsa = "rev-editar";
    }
    if n(&p["identificados"]) == 0 {
        l.pon("mal", "Todavía no hay registros: tráelos de las bases.", "There are no records yet: bring them from the databases.");
        return l.fin();
    }
    if v["congelado"] == false {
        l.pon("mirar", "No hay un protocolo guardado con fecha: así no se puede mostrar qué cambió por el camino.", "There is no protocol saved with a date: you cannot show what changed along the way.").ir = "#proyecto/prerregistro".into();
    }
    l.cuenta("mirar", n(&p["pendientes_ta"]), ["registro sin cribar por título y resumen", "registros sin cribar por título y resumen"], ["record not screened by title and abstract", "records not screened by title and abstract"]);
    l.cuenta("mirar", n(&p["pendientes_ft"]), ["texto completo por decidir", "textos completos por decidir"], ["full text to decide", "full texts to decide"]);
    l.cuenta("mal", n(&p["sin_acordar"]), ["desacuerdo sin resolver entre las dos personas", "desacuerdos sin resolver entre las dos personas"], ["unsettled disagreement between the two people", "unsettled disagreements between the two people"]);
    l.cuenta("mirar", n(&p["no_recuperados"]), ["texto que no se consiguió: se cuenta en el diagrama", "textos que no se consiguieron: se cuentan en el diagrama"], ["text that could not be obtained: it is counted in the diagram", "texts that could not be obtained: they are counted in the diagram"]);
    if n(&p["pendientes_ta"]) + n(&p["pendientes_ft"]) == 0 {
        let k = n(&p["incluidos"]);
        l.pon("bien", format!("El cribado está terminado, con {k} incluidos."), format!("Screening is finished, with {k} included."));
    }
    l.fin()
}

/// El plan de la investigación: qué no está unido con qué.
pub fn plan(v: &Value, en: bool) -> Vec<Punto> {
    let mut l = Lista::nueva(en);
    let con = |q: &str| lista(&v["faltas"]).filter(|f| f["que"] == q).count() as i64;
    if con("sin_pregunta") > 0 {
        l.pon("mal", "Falta tu pregunta de investigación: todo lo demás cuelga de ella.", "Your research question is missing: everything else hangs from it.").pulsa = "tesis-nuevo";
        return l.fin();
    }
    l.cuenta("mal", con("evidencia_perdida"), ["punto del plan se apoya en algo que ya no está en RAGIS", "puntos del plan se apoyan en algo que ya no está en RAGIS"], ["item of the plan rests on something no longer in RAGIS", "items of the plan rest on something no longer in RAGIS"]);
    l.cuenta("mirar", con("pregunta_sin_objetivo") + con("objetivo_sin_pregunta") + con("hipotesis_suelta"), ["pregunta, objetivo o hipótesis suelta", "preguntas, objetivos o hipótesis sueltas"], ["loose question, aim or hypothesis", "loose questions, aims or hypotheses"]);
    l.cuenta("mirar", con("objetivo_sin_evidencia") + con("capitulo_sin_evidencia"), ["objetivo o apartado sin evidencia", "objetivos o apartados sin evidencia"], ["aim or section without evidence", "aims or sections without evidence"]);
    l.cuenta("mirar", con("objetivo_sin_capitulo"), ["objetivo que ningún apartado trata", "objetivos que ningún apartado trata"], ["aim that no section covers", "aims that no section covers"]);
    l.cuenta("mirar", con("pregunta_sin_refutar"), ["pregunta que pone a prueba una hipótesis sin decir qué la refutaría", "preguntas que ponen a prueba una hipótesis sin decir qué la refutaría"], ["question that tests a hypothesis without saying what would refute it", "questions that test a hypothesis without saying what would refute it"]);
    l.cuenta("mirar", con("variable_sin_instrumento") + con("variable_sin_definicion"), ["variable sin definición o sin instrumento", "variables sin definición o sin instrumento"], ["variable without a definition or instrument", "variables without a definition or instrument"]);
    if l.v.is_empty() {
        l.pon("bien", "Todo está unido: cada pregunta tiene su objetivo, su evidencia y su apartado.", "Everything is connected: each question has its aim, its evidence and its section.");
    }
    l.fin()
}

/// Un manuscrito con sus citas comprobadas.
pub fn manuscrito(v: &Value, en: bool) -> Vec<Punto> {
    let mut l = Lista::nueva(en);
    let r = |k: &str| n(&v["resumen"][k]);
    l.cuenta("bien", r("respalda"), ["cita respaldada por su fuente", "citas respaldadas por su fuente"], ["citation supported by its source", "citations supported by their source"]);
    l.cuenta("mal", r("contradice"), ["cita dice lo contrario que su fuente", "citas dicen lo contrario que su fuente"], ["citation says the opposite of its source", "citations say the opposite of their source"]);
    l.cuenta("mal", r("retractadas"), ["referencia retractada", "referencias retractadas"], ["retracted reference", "retracted references"]);
    l.cuenta("mal", r("sin_referencia"), ["cita que no está en tu lista de referencias", "citas que no están en tu lista de referencias"], ["citation missing from your reference list", "citations missing from your reference list"]);
    l.cuenta("mirar", r("no_consta"), ["cita que su fuente no respalda", "citas que su fuente no respalda"], ["citation not supported by its source", "citations not supported by their source"]);
    l.cuenta("mirar", r("sin_texto"), ["cita sin comprobar porque no tienes el artículo", "citas sin comprobar porque no tienes el artículo"], ["citation not checked because you do not have the article", "citations not checked because you do not have the article"]);
    l.cuenta("mirar", r("frases_sin_cita"), ["frase que parece necesitar una cita", "frases que parecen necesitar una cita"], ["sentence that seems to need a citation", "sentences that seem to need a citation"]);
    l.cuenta("mirar", r("no_citadas"), ["referencia que no citas en el texto", "referencias que no citas en el texto"], ["reference you do not cite in the text", "references you do not cite in the text"]);
    l.cuenta("mirar", r("doi_mal"), ["DOI que no corresponde a su referencia", "DOI que no corresponden a su referencia"], ["DOI that does not match its reference", "DOIs that do not match their reference"]);
    l.fin()
}

/// Un análisis estadístico: lo que avisa y los supuestos que no se cumplen.
pub fn analisis(v: &Value, en: bool) -> Vec<Punto> {
    let mut l = Lista::nueva(en);
    let s = if v["salida"].is_object() { &v["salida"] } else { v };
    let (mal, bien): (Vec<&Value>, Vec<&Value>) = lista(&s["supuestos"]).partition(|x| x["bien"] == false);
    for x in &mal {
        let (q, d) = (x["que"].as_str().unwrap_or(""), x["dice"].as_str().unwrap_or(""));
        l.pon("mirar", format!("{q}: {d}. No se cumple; mira la alternativa que propone la pantalla."), format!("{q}: {d}. Not met; see the alternative the screen suggests."));
    }
    l.cuenta("bien", bien.len() as i64, ["supuesto se cumple", "supuestos se cumplen"], ["assumption is met", "assumptions are met"]);
    if v["datos_cambiados"] == true {
        l.pon("mal", "Los datos cambiaron después de hacer este análisis: repítelo.", "The data changed after this analysis was run: run it again.").pulsa = "hecho-repetir";
    }
    let casos = n(&s["n"]);
    if casos > 0 && casos < 30 {
        l.pon("mirar", format!("Son {casos} casos: con tan pocos, un resultado que no sale no prueba que no haya relación."), format!("There are {casos} cases: with so few, a non-significant result does not prove there is no relationship."));
    }
    l.cuenta("mirar", n(&s["fuera"]), ["caso quedó fuera por faltarle un dato: dilo en el texto", "casos quedaron fuera por faltarles un dato: dilo en el texto"], ["case was left out for missing data: say so in the text", "cases were left out for missing data: say so in the text"]);
    l.fin()
}

/// Lo pendiente en toda la investigación.
pub fn todo(p: &Value, en: bool) -> Vec<Punto> {
    let mut l = Lista::nueva(en);
    let largo = |k: &str| lista(&p[k]).count() as i64;
    let mut a = |nivel: &'static str, cuantos: i64, es: [&str; 2], ing: [&str; 2], ir: &str| {
        if let Some(x) = l.cuenta(nivel, cuantos, es, ing) {
            x.ir = ir.into();
        }
    };
    a("mal", largo("retractados"), ["artículo retractado en tu biblioteca", "artículos retractados en tu biblioteca"], ["retracted article in your library", "retracted articles in your library"], "#inicio");
    a("mal", largo("doi_mal"), ["DOI que no existe o es de otra obra", "DOI que no existen o son de otra obra"], ["DOI that does not exist or belongs to another work", "DOIs that do not exist or belong to another work"], "#inicio");
    a("mirar", largo("distintos"), ["referencia distinta de la oficial", "referencias distintas de la oficial"], ["reference that differs from the official one", "references that differ from the official one"], "#inicio");
    a("mirar", largo("por_revisar"), ["ficha por revisar", "fichas por revisar"], ["record to review", "records to review"], "#biblioteca");
    a("mirar", n(&p["sin_texto"]), ["referencia sin su texto: RAGIS no puede leerla", "referencias sin su texto: RAGIS no puede leerlas"], ["reference without its text: RAGIS cannot read it", "references without their text: RAGIS cannot read them"], "#biblioteca");
    for r in lista(&p["revisiones"]) {
        let (nombre, k) = (r["nombre"].as_str().unwrap_or(""), n(&r["pendientes_ta"]) + n(&r["pendientes_ft"]));
        l.pon("mirar", format!("Revisión «{nombre}»: {k} por decidir."), format!("Review “{nombre}”: {k} to decide.")).ir = format!("#revision/{}", r["id"]);
    }
    for m in lista(&p["matrices"]) {
        let (nombre, k) = (m["nombre"].as_str().unwrap_or(""), n(&m["celdas"]) - n(&m["hechas"]) + n(&m["por_revisar"]));
        l.pon("mirar", format!("Matriz «{nombre}»: {k} celdas por rellenar o revisar."), format!("Matrix “{nombre}”: {k} cells to fill in or review.")).ir = format!("#matriz/{}", m["id"]);
    }
    if l.v.is_empty() {
        l.pon("bien", "No hay nada pendiente.", "Nothing is pending.");
    }
    l.fin()
}

#[cfg(test)]
mod pruebas {
    use super::*;
    use serde_json::json;

    fn hay(v: &[Punto], nivel: &str, trozo: &str) -> bool {
        v.iter().any(|p| p.nivel == nivel && p.texto.contains(trozo))
    }

    #[test]
    fn se_sabe_que_hay_en_la_pantalla() {
        for (r, q, i) in [("#preguntar/162", "respuesta", Some(162)), ("preguntar", "todo", None), ("matriz/3/segunda", "matriz", Some(3)), ("matriz/meta/2", "meta", Some(2)), ("matriz/escalas", "todo", None), ("investigacion", "plan", None), ("investigacion/codigos", "todo", None), ("verificar/manuscrito/17", "manuscrito", Some(17)), ("", "todo", None)] {
            assert_eq!(de_ruta(r), (q, i), "{r}");
        }
    }

    #[test]
    fn una_respuesta_con_de_todo() {
        let f = |e: &str| json!({"estado": e});
        let p = json!({"frases": [f("respalda"), f("respalda"), f("contradice"), f("sin_cita"), f("aviso"), {"estado": "respalda", "de_otros": true}, {"estado": "contradice", "quitada": true}], "fuentes": [{"doc_id": 3}, {"doc_id": 3}]});
        let v = respuesta(&p, false);
        assert_eq!(v[0].nivel, "mal", "lo malo va primero: {v:?}");
        assert!(hay(&v, "mal", "1 frase dice lo contrario") && hay(&v, "bien", "3 frases respaldadas") && hay(&v, "mirar", "1 frase sin cita") && hay(&v, "mirar", "un solo documento") && hay(&v, "bien", "RAGIS quitó"));
        assert!(hay(&respuesta(&p, true), "bien", "3 sentences supported"));
    }

    #[test]
    fn matriz_meta_y_analisis() {
        let c = |e: &str| json!({"m": {"estado": e}});
        let m = json!({"total": 6, "hechas": 5, "columnas": [{"id": "m", "nombre": "Muestra"}], "filas": [{"celdas": c("comprobada")}, {"celdas": c("no_consta")}, {"celdas": c("no_consta")}, {"celdas": c("no_consta")}, {"celdas": c("revisar")}]});
        let v = matriz(&m, false);
        assert!(hay(&v, "mirar", "1 celda por revisar") && hay(&v, "mirar", "1 celda sin rellenar") && !hay(&v, "mirar", "«Muestra» falta"), "3 de 5 no llega: {v:?}");
        let v = meta(&json!({"resultado": {"k": 3, "i2": 78.2, "avisos": [], "descartados": []}}), false);
        assert!(hay(&v, "mirar", "I² = 78 %") && hay(&v, "mirar", "menos de cinco"));
        assert!(hay(&meta(&json!({"resultado": null}), true), "mal", "at least two studies"));
        let v = analisis(&json!({"salida": {"n": 12, "fuera": 1, "supuestos": [{"que": "Normalidad", "dice": "p = .001", "bien": false}, {"que": "Varianzas", "dice": "p = .5", "bien": true}]}}), false);
        assert!(hay(&v, "mirar", "Normalidad: p = .001") && hay(&v, "bien", "1 supuesto se cumple") && hay(&v, "mirar", "Son 12 casos") && hay(&v, "mirar", "1 caso quedó fuera"));
    }

    #[test]
    fn revision_plan_y_lo_pendiente() {
        let v = revision(&json!({"revision": {"pregunta": "¿?", "incluir": ""}, "prisma": {"identificados": 9, "pendientes_ta": 2, "sin_acordar": 1}, "congelado": false}), false);
        assert!(hay(&v, "mal", "Faltan la pregunta o los criterios") && hay(&v, "mal", "1 desacuerdo") && hay(&v, "mirar", "2 registros sin cribar"));
        assert!(hay(&plan(&json!({"faltas": []}), false), "bien", "Todo está unido"));
        assert_eq!(plan(&json!({"faltas": [{"que": "sin_pregunta"}, {"que": "objetivo_sin_evidencia"}]}), false).len(), 1);
        let v = todo(&json!({"retractados": [1], "matrices": [{"id": 4, "nombre": "Escalas", "celdas": 10, "hechas": 8, "por_revisar": 3}]}), false);
        assert!(hay(&v, "mal", "1 artículo retractado") && v.iter().any(|p| p.ir == "#matriz/4" && p.texto.contains("5 celdas")));
        assert!(hay(&todo(&json!({}), true), "bien", "Nothing is pending"));
    }
}
