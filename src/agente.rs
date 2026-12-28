//! Preguntar como agente. El ciclo lo lleva el programa: reparte la pregunta si pide varias cosas, elige dónde buscar cada una,
//! mira si lo encontrado la contesta, vuelve a buscar de otra manera si no y dice qué parte no está. El modelo solo decide cosas
//! pequeñas (cómo repartirla, con qué otras palabras buscar), y cada frase pasa por el mismo juez de siempre. Una pregunta
//! sencilla que se contesta a la primera hace exactamente lo mismo que Rápida.
pub mod canal;
mod herramientas;
mod junta;
pub mod memoria;
mod pistas;
pub mod plan;
pub mod vueltas;

use crate::a_fondo;
use crate::busqueda::{self, Encontrado};
use crate::estado::App;
use crate::ia::{Ia, SIN_FORMATO};
use crate::juez::Veredicto;
use crate::preguntar::{self, Frase};
use crate::util::{externo, log, malo, Res};
pub use canal::Canal;
use junta::Junta;
use memoria::{Memoria, Resuelta};
use plan::Parte;
use serde_json::{json, Value};
use std::collections::HashMap;
use std::sync::Arc;
use vueltas::{basta, Leida, Marcha, Trabajo};

#[derive(Default)]
pub struct Pedido {
    pub pregunta: String,
    pub documentos: Vec<i64>,
    /// Falso: una sola búsqueda, sin repartir ni repetir (Rápida).
    pub agente: bool,
    /// El plan que corrigió la persona; vacío, lo hace el agente.
    pub plan: Vec<String>,
    /// Buscar en las bases de literatura lo que la biblioteca no conteste.
    pub fuera: bool,
    /// La conversación lleva algo de los participantes: no sale a internet.
    pub privada: bool,
}

pub struct Hecho {
    pub fuentes: Vec<Encontrado>,
    pub frases: Vec<Frase>,
    pub respuesta: String,
    /// Lo que conviene saber de cómo se contestó, unido con « · ».
    pub aviso: Option<String>,
    pub parecido: Option<f32>,
    /// El plan, los pasos y lo que no sale de los pasajes, si hay algo que contar.
    pub detalle: Option<Value>,
    pub marcha: Marcha,
}

/// Un plan escrito a mano: de una a cuatro preguntas, sin repetir.
pub fn plan_dado(v: &[String]) -> Res<Vec<String>> {
    let mut plan: Vec<String> = vec![];
    for p in v.iter().map(|p| p.trim()).filter(|p| !p.is_empty()) {
        if !plan.iter().any(|x| crate::texto::normalizar(x) == crate::texto::normalizar(p)) {
            plan.push(preguntar::validar(p)?);
        }
    }
    if plan.len() > plan::PARTES {
        return Err(malo("El plan puede tener cuatro partes como mucho."));
    }
    Ok(plan)
}

/// `Ok(None)`: quien escuchaba se fue.
pub async fn contestar(app: &Arc<App>, ia: &Ia, p: &Pedido, canal: &Canal) -> Res<Option<Hecho>> {
    let mut m = Marcha::nueva();
    let mut mem = Memoria::default();
    let partes = if !p.plan.is_empty() {
        p.plan.iter().enumerate().map(|(i, x)| Parte { pregunta: x.clone(), depende: i > 0 && se_apoya(x) }).collect()
    } else if p.agente {
        plan::repartir(ia, &p.pregunta).await.unwrap_or_else(|e| {
            log("AVISO", &format!("Preguntar, plan: {e}"));
            vec![Parte { pregunta: p.pregunta.clone(), depende: false }]
        })
    } else {
        vec![Parte { pregunta: p.pregunta.clone(), depende: false }]
    };
    let en_directo = partes.len() == 1;
    // «¿qué estudios encontraron…?»: se dice qué encontró cada uno, por su nombre. Si no se saca nada, se busca como siempre
    let lectura = if p.agente && p.plan.is_empty() { a_fondo::breve::que_leer(app, ia, &p.pregunta, &p.documentos, en_directo).await? } else { None };
    if let Some(lectura) = lectura {
        let desde = std::time::Instant::now();
        if !canal.decir("paso", json!({"parte": 0, "vuelta": 1, "herramienta": "uno_a_uno"})).await {
            return Ok(None);
        }
        let sigue = || canal.fase("leer", 0, 1);
        let b = a_fondo::breve::uno_a_uno(app, ia, &lectura, sigue).await?;
        if !sigue().await {
            return Ok(None);
        }
        if let Some(b) = b {
            let segundos = (desde.elapsed().as_secs_f64() * 10.0).round() / 10.0;
            let paso = memoria::Paso { herramienta: "uno_a_uno", vuelta: 1, encontrados: b.pasajes, leidos: b.leidos, sirvio: true, segundos, ..Default::default() };
            canal.decir("hecho", json!(paso)).await;
            mem.pasos.push(paso);
            mem.plan.push(Resuelta { pregunta: p.pregunta.clone(), contestada: true, buscada: true });
            let no_salio = usar_herramientas(app, p, &partes, canal, &mut mem).await;
            let aviso = avisos(None, &m, no_salio);
            return Ok(Some(Hecho { respuesta: preguntar::montar(&b.frases), fuentes: b.fuentes, frases: b.frases, aviso, parecido: None, detalle: detalle(&mem), marcha: m }));
        }
    }
    let t = Trabajo { app, ia, canal, docs: &p.documentos, cerca: &[], vueltas: if p.agente { vueltas::VUELTAS } else { 1 }, en_directo };
    if en_directo {
        let Some(l) = t.contestar(0, &partes[0].pregunta, &mut m, &mut mem).await? else { return Ok(None) };
        mem.plan.push(Resuelta { pregunta: partes[0].pregunta.clone(), contestada: basta(&l.frases), buscada: l.terminada });
        let respuesta = if l.frases.is_empty() { l.texto } else { preguntar::montar(&l.frases) };
        let respuesta = if respuesta.trim().is_empty() { preguntar::negativa(l.ctx.idioma).to_string() } else { respuesta };
        let no_salio = usar_herramientas(app, p, &partes, canal, &mut mem).await;
        let aviso = avisos(l.ctx.aviso, &m, no_salio);
        return Ok(Some(Hecho { fuentes: l.ctx.fuentes, frases: l.frases, respuesta, aviso, parecido: l.ctx.parecido, detalle: detalle(&mem), marcha: m }));
    }
    let mut junta = Junta::default();
    let mut dichas: Vec<(String, String)> = vec![];
    mem.plan = partes.iter().map(|x| Resuelta { pregunta: x.pregunta.clone(), ..Default::default() }).collect();
    if !canal.decir("plan", json!({"plan": mem.plan})).await {
        return Ok(None);
    }
    let (mut sueltas, mut fallo) = (vec![], None);
    // lo que se contestó de varias a la vez y no pareció bastar para ninguna, por si luego no se puede preguntar una a una
    let mut reserva: Option<Leida> = None;
    let mut su_articulo: HashMap<usize, Vec<i64>> = HashMap::new();
    // lo que contesta el mismo artículo se pregunta de una vez («¿cuántos eran y qué edad tenían?»); después, solo lo que falte
    for grupo in agrupar(app, &partes, &p.documentos).await? {
        if grupo.len() == 1 {
            sueltas.push(grupo[0]);
            continue;
        }
        let entera = grupo.len() == partes.len() && p.plan.is_empty();
        let pregunta = if entera { p.pregunta.clone() } else { grupo.iter().map(|&i| partes[i].pregunta.as_str()).collect::<Vec<_>>().join(" ") };
        if !canal.decir("parte", json!({"partes": grupo})).await {
            return Ok(None);
        }
        let una = Trabajo { vueltas: 1, ..t };
        let antes = mem.pasos.len();
        let l = match una.contestar(grupo[0], &pregunta, &mut m, &mut mem).await {
            Ok(Some(l)) => l,
            Ok(None) => return Ok(None),
            Err(e) => {
                fallo = Some(e);
                break;
            }
        };
        mem.pasos[antes..].iter_mut().for_each(|x| x.juntas = grupo[1..].to_vec());
        if !l.comprobada {
            // sin comprobador, preguntarlas una a una daría lo mismo: se enseña lo que dijo, sin comprobar
            junta.anadir(l, true);
        } else {
            let dicho = confirmado(&l);
            for &i in &grupo {
                let si = !dicho.is_empty() && cubre(ia, &partes[i].pregunta, &dicho).await;
                (mem.plan[i].contestada, mem.plan[i].buscada) = (si, si);
                if !si {
                    sueltas.push(i);
                    su_articulo.insert(i, citados(&l));
                }
            }
            if grupo.iter().any(|&i| mem.plan[i].contestada) {
                junta.anadir(l, grupo.iter().all(|&i| mem.plan[i].contestada));
                dichas.push((pregunta, dicho));
            } else if !dicho.is_empty() {
                reserva = Some(l);
            }
        }
        if !canal.decir("avance", avance(&mem, &junta)).await {
            return Ok(None);
        }
    }
    sueltas.sort_unstable();
    for i in sueltas {
        if fallo.is_some() {
            break;
        }
        let suya = &partes[i];
        let pregunta = if suya.depende && !dichas.is_empty() { preguntar::reformular(ia, &dichas, &suya.pregunta).await } else { suya.pregunta.clone() };
        if !canal.decir("parte", json!({"partes": [i]})).await {
            return Ok(None);
        }
        let cerca = su_articulo.remove(&i).unwrap_or_default();
        let suyo = Trabajo { cerca: &cerca, ..t };
        let l = match suyo.contestar(i, &pregunta, &mut m, &mut mem).await {
            Ok(Some(l)) => l,
            Ok(None) => return Ok(None),
            Err(e) => {
                fallo = Some(e);
                break;
            }
        };
        let dicho = confirmado(&l);
        // confirmar otra cosa no es contestar
        let contestada = basta(&l.frases) && (!l.comprobada || cubre(ia, &pregunta, &dicho).await);
        (mem.plan[i].contestada, mem.plan[i].buscada) = (contestada, l.terminada);
        if !dicho.is_empty() || (!l.comprobada && junta::afirma_algo(&l.frases)) {
            junta.anadir(l, mem.plan[i].contestada);
        } else {
            junta.sin_nada(l);
        }
        if !dicho.is_empty() {
            dichas.push((pregunta, dicho));
        }
        if !canal.decir("avance", avance(&mem, &junta)).await {
            return Ok(None);
        }
    }
    if let Some(e) = fallo {
        if let Some(l) = reserva.filter(|_| !junta::afirma_algo(&junta.frases)) {
            junta.anadir(l, false);
        }
        // lo que ya se contestó no se pierde porque el modelo se caiga después
        if !junta::afirma_algo(&junta.frases) {
            return Err(e);
        }
        log("AVISO", &format!("Preguntar, se queda a medias: {}", e.1));
        m.cortada = Some(e.1);
    }
    let idioma = preguntar::idioma(&if p.plan.is_empty() { p.pregunta.clone() } else { p.plan.join(" ") });
    if !junta::afirma_algo(&junta.frases) && mem.plan.iter().all(|x| x.buscada) {
        junta.frases.insert(0, Frase { texto: preguntar::negativa(idioma).into(), estado: "aviso".into(), corte: true, ..Default::default() });
    }
    for x in mem.plan.iter().filter(|x| !x.contestada) {
        junta.falta(idioma, &x.pregunta, x.buscada, !p.documentos.is_empty());
    }
    junta.cerrar();
    let respuesta = preguntar::montar(&junta.frases);
    let no_salio = usar_herramientas(app, p, &partes, canal, &mut mem).await;
    let aviso = avisos(junta.aviso, &m, no_salio);
    Ok(Some(Hecho { respuesta, aviso, detalle: detalle(&mem), fuentes: junta.fuentes, frases: junta.frases, parecido: junta.parecido, marcha: m }))
}

fn avance(mem: &Memoria, junta: &Junta) -> Value {
    json!({"plan": mem.plan, "fuentes": preguntar::fuentes_json(&junta.fuentes), "frases": junta.frases})
}

/// Todo lo que hay que avisar: ninguno tapa a otro.
fn avisos(de_la_busqueda: Option<String>, m: &Marcha, no_salio: Option<&str>) -> Option<String> {
    let v: Vec<String> = de_la_busqueda
        .into_iter()
        .chain(m.cortada.iter().map(|e| format!("No se pudo terminar de buscar: {e}")))
        .chain(m.sin_juez.iter().map(|e| format!("No se pudo terminar de comprobar la respuesta: {e}")))
        .chain(no_salio.map(String::from))
        .collect();
    (!v.is_empty()).then(|| v.join(" · "))
}

const NO_SALE: &str = "No se buscó en las bases de literatura: esta conversación es sobre tus documentos elegidos o los datos de tu estudio, y la pregunta habría salido a internet.";
const SIN_RED: &str = "No se buscó en las bases de literatura: el modo sin red está activado en Ajustes.";

/// Lo que no sale de leer pasajes. Si algo falla, la respuesta vale igual. Devuelve por qué no se buscó fuera, si se pidió.
async fn usar_herramientas(app: &Arc<App>, p: &Pedido, partes: &[Parte], canal: &Canal, mem: &mut Memoria) -> Option<&'static str> {
    if !p.agente {
        return None;
    }
    let mut no_salio = None;
    for (i, parte) in partes.iter().enumerate() {
        let (q, docs) = (parte.pregunta.clone(), p.documentos.clone());
        let propias = app
            .bd(move |c| {
                let mut v = herramientas::en_analisis(c, i, &q)?;
                if preguntar::exige_recorrer(&q) {
                    v.extend(herramientas::en_matrices(c, i, &q, &docs)?);
                }
                Ok(v)
            })
            .await;
        match propias {
            Ok(v) => mem.hallazgos.extend(v),
            Err(e) => log("AVISO", &format!("Preguntar, herramientas: {}", e.1)),
        }
        // fuera solo si se pidió y se terminó de buscar dentro
        if !p.fuera || mem.plan[i].contestada || !mem.plan[i].buscada {
            continue;
        }
        // y nunca lo que se preguntó de documentos elegidos, que pueden ser entrevistas, ni de los datos del estudio
        if p.privada || !p.documentos.is_empty() || herramientas::de_los_suyos(&format!("{} {}", p.pregunta, parte.pregunta)) {
            no_salio = Some(NO_SALE);
        } else if app.cfg().modo_sin_red {
            no_salio = Some(SIN_RED);
        } else {
            canal.fase("fuera", i, 0).await;
            match herramientas::fuera(app, i, &parte.pregunta).await {
                Ok(v) => mem.hallazgos.push(v),
                Err(e) => log("AVISO", &format!("Preguntar, literatura: {}", e.1)),
            }
        }
    }
    no_salio
}

fn detalle(mem: &Memoria) -> Option<Value> {
    mem.hay_que_contar().then(|| json!({"agente": mem}))
}

/// «¿Y cuántos ítems tiene ese instrumento?»
pub(crate) fn se_apoya(pregunta: &str) -> bool {
    static RE: std::sync::OnceLock<regex::Regex> = std::sync::OnceLock::new();
    // con sus tildes: «está» no es «esta»; y «studies that used…» no se apoya en nada
    let re = RE.get_or_init(|| regex::Regex::new(r"(?i)\b(es[aeo]s?|est[aeo]s?|dich[oa]s?|ell[oa]s?|this|these|those|its|their|ess[ae]s?|dele|dela)\b").expect("patrón"));
    re.is_match(pregunta)
}

/// Las partes cuyo pasaje más cercano es del mismo artículo van juntas, y la que depende de otra, con ella.
async fn agrupar(app: &Arc<App>, partes: &[Parte], docs: &[i64]) -> Res<Vec<Vec<usize>>> {
    let mut grupos: Vec<(Option<i64>, Vec<usize>)> = vec![];
    for (i, p) in partes.iter().enumerate() {
        let r = busqueda::buscar(app, &p.pregunta, 1, Some(docs.to_vec()), 1).await?;
        let suyo = r.encontrados.first().map(|e| e.pasaje.doc_id);
        let cual = if p.depende { grupos.iter().position(|g| g.1.contains(&(i.wrapping_sub(1)))) } else { grupos.iter().position(|g| suyo.is_some() && g.0 == suyo) };
        match cual {
            Some(g) => grupos[g].1.push(i),
            None => grupos.push((suyo, vec![i])),
        }
    }
    Ok(grupos.into_iter().map(|g| g.1).collect())
}

/// Lo que se confirmó, sin citas.
fn confirmado(l: &Leida) -> String {
    l.frases.iter().filter(|f| !f.quitada && f.estado == Veredicto::Respalda.id()).map(|f| preguntar::sin_citas(&f.texto)).collect::<Vec<_>>().join(" ")
}

/// Los artículos que sostienen lo confirmado, sin repetir.
fn citados(l: &Leida) -> Vec<i64> {
    let mut v = vec![];
    for c in l.frases.iter().filter(|f| !f.quitada && f.estado == Veredicto::Respalda.id()).flat_map(|f| &f.citas) {
        if let Some(d) = c.checked_sub(1).and_then(|i| l.ctx.fuentes.get(i)).map(|e| e.pasaje.doc_id).filter(|d| !v.contains(d)) {
            v.push(d);
        }
    }
    v
}

const CUBRE: &str = "Recibes una PREGUNTA y una RESPUESTA ya comprobada. Di si la RESPUESTA da lo que la PREGUNTA pide.
- a_dato: las palabras de la RESPUESTA que lo dan, copiadas tal cual. Vacío si no lo da.
- b_lo_da: true solo si ese dato es justo el que pide, del mismo estudio, escala o tema.";

/// Lo que se ve sin modelo: «¿qué ítems la forman?» no lo contesta «la forman 5 ítems», ni «¿cuántos eran?» una respuesta sin números.
fn es_de_la_clase_que_pide(parte: &str, respuesta: &str) -> bool {
    static RE: std::sync::OnceLock<[regex::Regex; 4]> = std::sync::OnceLock::new();
    let [cuales, lista, cuantos, numero] = RE.get_or_init(|| {
        [
            r"\b(?:que|cuales|which|what|quais)(?: (?:son|are|sao))?(?: (?:los|the|os))? (?:\w+ )?itens?\b|\b(?:que|cuales|which|what|quais)(?: (?:son|are|sao))?(?: (?:los|the|os))? (?:\w+ )?items\b",
            r"\d{1,3}\s*(?:[,;]|y|e|and|&|-|–|a|to)\s*\d{1,3}|[«“]|\bitem\w* \d|\b(?:ningun|ninguno|none|nenhum|todos|all)\b",
            r"\b(?:cuant[oa]s|how many|quant[oa]s)\b",
            r"\d|\b(?:un|una|uno|dos|tres|cuatro|cinco|seis|siete|ocho|nueve|diez|once|doce|ningun|ninguno|ninguna|one|two|three|four|five|six|seven|eight|nine|ten|eleven|twelve|none|no|um|uma|dois|duas|quatro|sete|oito|nove|dez|nenhum|nenhuma)\b",
        ]
        .map(|p| regex::Regex::new(p).expect("patrón"))
    });
    let (p, r) = (crate::texto::normalizar(parte), crate::texto::normalizar(respuesta));
    (!cuales.is_match(&p) || lista.is_match(&r)) && (!cuantos.is_match(&p) || numero.is_match(&r))
}

/// ¿Da la respuesta lo que pide esta parte? Si no se entiende lo que dice el modelo, no: se pregunta por su cuenta.
pub(crate) async fn cubre(ia: &Ia, parte: &str, respuesta: &str) -> bool {
    if !es_de_la_clase_que_pide(parte, respuesta) {
        return false;
    }
    let forma = json!({"type": "object", "required": ["a_dato", "b_lo_da"], "properties": {"a_dato": {"type": "string"}, "b_lo_da": {"type": "boolean"}}});
    match ia.json_con_forma(CUBRE, &format!("PREGUNTA: {parte}\nRESPUESTA: {respuesta}"), 160, forma).await {
        Ok(v) => {
            let llano = |t: &str| crate::texto::normalizar(t).split(|c: char| !c.is_alphanumeric()).filter(|w| !w.is_empty()).collect::<Vec<_>>().join(" ");
            let dato = llano(v["a_dato"].as_str().unwrap_or(""));
            // «41,8 %, 29,7 % y 28,5 %»: el dato es una lista y sus cifras no van seguidas en la respuesta
            let (suyas, dichas) = (crate::juez::cifras(v["a_dato"].as_str().unwrap_or(""), false), crate::juez::cifras(respuesta, false));
            let todas = suyas.len() > 1 && suyas.iter().all(|c| dichas.iter().any(|x| x.igual(c)));
            v["b_lo_da"] == true && !dato.is_empty() && (todas || llano(respuesta).contains(&dato))
        }
        Err(e) => {
            if e != SIN_FORMATO {
                log("AVISO", &format!("Preguntar, ¿basta?: {}", externo(e).1));
            }
            false
        }
    }
}

#[cfg(test)]
mod pruebas {
    use super::*;

    #[test]
    fn un_plan_a_mano() {
        let plan = |v: &[&str]| plan_dado(&v.iter().map(|x| x.to_string()).collect::<Vec<_>>());
        assert_eq!(plan(&["  ¿Qué es el PIL? ", "", "¿Qué es el PIL?", "¿que es el pil?"]).ok().unwrap(), vec!["¿Qué es el PIL?"], "sin huecos ni repetidas");
        assert!(plan(&["Pregunta 1", "Pregunta 2", "Pregunta 3", "Pregunta 4", "Pregunta 5"]).is_err());
        assert!(plan(&["¿Qué es el PIL?", "a"]).is_err() && plan(&[&"a".repeat(2001)]).is_err());
        assert!(se_apoya("¿Cuántos ítems tiene ese instrumento?") && !se_apoya("¿Cuántos ítems tiene el PIL?"));
        assert!(!se_apoya("¿Con qué está asociado el propósito?") && !se_apoya("Which studies that used the PIL were longitudinal?"));
    }

    #[test]
    fn una_cuenta_no_es_una_lista() {
        let q = "¿Qué ítems del MLQ forman la subescala de presencia de sentido?";
        assert!(!es_de_la_clase_que_pide(q, "La subescala de presencia del MLQ está formada por 5 ítems."));
        assert!(es_de_la_clase_que_pide(q, "La forman los ítems 1, 4, 5, 6 y 9.") && es_de_la_clase_que_pide(q, "Son «Mi vida tiene un propósito» y otros cuatro."));
        assert!(es_de_la_clase_que_pide("Which items were removed?", "Items 12 and 15 were removed.") && !es_de_la_clase_que_pide("Which items were removed?", "Some items were removed."));
        assert!(!es_de_la_clase_que_pide("¿Cuántos participantes tuvo?", "Participaron estudiantes de Medicina.") && es_de_la_clase_que_pide("¿Cuántos factores tiene?", "Tiene dos factores."));
        assert!(es_de_la_clase_que_pide("¿Qué ítem se invirtió?", "Se invirtió un ítem.") && es_de_la_clase_que_pide("¿Qué encontró sobre los ítems?", "Funcionan bien."));
    }

    #[test]
    fn ningun_aviso_tapa_a_otro() {
        let m = Marcha { cortada: Some("se cayó".into()), sin_juez: Some("no responde".into()), ..Marcha::nueva() };
        let a = avisos(Some("Sin vectores.".into()), &m, Some(SIN_RED)).unwrap();
        assert!(["Sin vectores.", "terminar de buscar: se cayó", "comprobar la respuesta: no responde", "modo sin red"].iter().all(|x| a.contains(x)), "{a}");
        assert_eq!(avisos(None, &Marcha::nueva(), None), None);
    }
}
