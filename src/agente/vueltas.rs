//! Contestar una parte: buscar, redactar, comprobar cada frase y mirar si basta. Si no basta, otra vuelta que busca de otra
//! manera: lo que falta por sus otros nombres, la pregunta con otras palabras y dentro de los artículos más cercanos. Una vuelta
//! solo sustituye a la anterior si confirma más que ella.
use super::memoria::{de_que, Memoria, Paso};
use super::{pistas, Canal};
use crate::biblioteca::{self, Pasaje};
use crate::busqueda::{self, Encontrado};
use crate::estado::App;
use crate::ia::{self, Ia, Metricas, SIN_FORMATO};
use crate::juez::Veredicto;
use crate::preguntar::{self, armar, palabras, resto, segunda, Contexto, Frase};
use crate::texto;
use crate::util::{externo, log, Res};
use rusqlite::{params_from_iter, Connection};
use serde_json::{json, Value};
use std::collections::{BTreeSet, HashSet};
use std::future::Future;
use std::sync::Arc;
use std::time::{Duration, Instant};
use tokio::sync::mpsc;

/// Vueltas por parte, contando la primera.
pub const VUELTAS: usize = 3;
/// Artículos en los que se busca por dentro.
const DENTRO: usize = 2;
/// Párrafos siguientes a lo ya leído que entran seguro en la tercera vuelta.
const SIGUIENTES: usize = 3;

/// Lo que se va midiendo de todo el recorrido.
pub struct Marcha {
    pub inicio: Instant,
    pub busqueda_s: f64,
    pub verificacion_s: f64,
    pub primera: Option<f64>,
    pub metricas: Metricas,
    pub reintentos: u32,
    pub sin_juez: Option<String>,
    /// Por qué no se pudo terminar de buscar, si el modelo falló con algo ya contestado.
    pub cortada: Option<String>,
}

impl Marcha {
    pub fn nueva() -> Self {
        Marcha { inicio: Instant::now(), busqueda_s: 0.0, verificacion_s: 0.0, primera: None, metricas: Metricas::default(), reintentos: 0, sin_juez: None, cortada: None }
    }
}

pub struct Leida {
    pub ctx: Contexto,
    pub frases: Vec<Frase>,
    /// Lo que se dice si no hay frases que comprobar.
    pub texto: String,
    /// ¿Pasaron todas las frases por el comprobador?
    pub comprobada: bool,
    /// ¿Se buscó hasta el final? Si no, lo que falte no se sabe si está.
    pub terminada: bool,
}

/// ¿Contesta del todo? Algo confirmado y nada que diga que falta. Avisar de que nadie dice lo que se daba por hecho es contestar.
pub fn basta(v: &[Frase]) -> bool {
    let vivas = || v.iter().filter(|f| !f.quitada);
    confirmadas(v) > 0 && !vivas().any(|f| f.estado != Veredicto::Respalda.id() && (resto::dice_que_falta(&f.texto) || !f.falta.is_empty()) && !segunda::es_premisa(&f.texto))
}

fn confirmadas(v: &[Frase]) -> usize {
    v.iter().filter(|f| !f.quitada && f.estado == Veredicto::Respalda.id()).count()
}

#[derive(Clone, Copy)]
pub struct Trabajo<'a> {
    pub app: &'a Arc<App>,
    pub ia: &'a Ia,
    pub canal: &'a Canal,
    /// Los documentos a los que se limita la pregunta; vacío, toda la biblioteca.
    pub docs: &'a [i64],
    /// Los artículos donde es más probable que esté: el que ya contestó otra cosa de lo que se preguntó junto.
    pub cerca: &'a [i64],
    pub vueltas: usize,
    /// Con una sola parte se va enseñando el texto según llega.
    pub en_directo: bool,
}

impl Trabajo<'_> {
    /// `Ok(None)`: quien escuchaba se fue.
    pub async fn contestar(&self, parte: usize, pregunta: &str, m: &mut Marcha, mem: &mut Memoria) -> Res<Option<Leida>> {
        let t = Instant::now();
        if !self.canal.fase("buscar", parte, 1).await {
            return Ok(None);
        }
        let ctx = preguntar::preparar(self.app, pregunta, Some(self.docs.to_vec())).await?;
        m.busqueda_s += t.elapsed().as_secs_f64();
        let mut vistos: HashSet<i64> = ctx.fuentes.iter().map(|e| e.pasaje.id).collect();
        let mut paso = Paso { parte, vuelta: 1, herramienta: "biblioteca", busca: vec![pregunta.to_string()], encontrados: ctx.fuentes.len(), leidos: de_que(&ctx.fuentes), ..Default::default() };
        let Some(mut mejor) = self.vuelta(ctx, pregunta, &mut paso, m).await? else { return Ok(None) };
        let mut listo = paso.sirvio;
        if !self.apuntar(mem, paso, t).await {
            return Ok(None);
        }
        // si se sabe de qué artículo se habla, se lee por dentro antes de buscar con otras palabras
        let cerca = if listo || self.vueltas < 2 { vec![] } else { self.de_que_articulo(pregunta).await };
        let por_dentro_en = if cerca.is_empty() { 3 } else { 2 };
        let mut fallo: Option<String> = None;
        // sin juez no se puede saber si otra vuelta mejora
        for vuelta in 2..=self.vueltas {
            if listo || m.sin_juez.is_some() {
                break;
            }
            let t = Instant::now();
            if !self.canal.fase("buscar", parte, vuelta).await {
                return Ok(None);
            }
            let nueva = if vuelta == por_dentro_en { self.por_dentro(pregunta, &cerca, &mejor, &vistos).await } else { self.de_otra_manera(pregunta, &mejor, &vistos).await };
            m.busqueda_s += t.elapsed().as_secs_f64();
            // si el modelo o la búsqueda fallan aquí, se prueba lo siguiente y, si no, vale lo que ya había
            let (mut paso, encontrados, seguir) = match nueva {
                Ok(x) => x,
                Err(e) => {
                    log("AVISO", &format!("Preguntar, vuelta {vuelta}: {}", e.1));
                    fallo = Some(e.1);
                    continue;
                }
            };
            (paso.parte, paso.vuelta, paso.encontrados, paso.leidos) = (parte, vuelta, encontrados.len(), de_que(&encontrados));
            if encontrados.is_empty() {
                if !self.apuntar(mem, paso, t).await {
                    return Ok(None);
                }
                if seguir { continue } else { break }
            }
            vistos.extend(encontrados.iter().map(|e| e.pasaje.id));
            if !self.canal.decir("paso", json!(paso)).await {
                return Ok(None);
            }
            let ctx = armar(pregunta, encontrados, mejor.ctx.aviso.clone(), mejor.ctx.parecido);
            let leida = match self.vuelta(ctx, pregunta, &mut paso, m).await {
                Ok(Some(x)) => x,
                Ok(None) => return Ok(None),
                // lo que ya se contestó y se comprobó no se tira porque falle la vuelta siguiente
                Err(e) => {
                    log("AVISO", &format!("Preguntar, vuelta {vuelta}: {}", e.1));
                    if !self.apuntar(mem, paso, t).await {
                        return Ok(None);
                    }
                    fallo = Some(e.1);
                    break;
                }
            };
            if !leida.comprobada {
                mejor.terminada = false;
            }
            if paso.sirvio || confirmadas(&leida.frases) > confirmadas(&mejor.frases) {
                (listo, mejor) = (paso.sirvio, leida);
            }
            if !self.apuntar(mem, paso, t).await {
                return Ok(None);
            }
        }
        if let Some(e) = fallo.filter(|_| !listo) {
            (m.cortada, mejor.terminada) = (Some(e), false);
        }
        Ok(Some(mejor))
    }

    /// El paso ha terminado: se recuerda con lo que tardó y se cuenta.
    async fn apuntar(&self, mem: &mut Memoria, mut paso: Paso, desde: Instant) -> bool {
        paso.segundos = (desde.elapsed().as_secs_f64() * 10.0).round() / 10.0;
        let sigue = self.canal.decir("hecho", json!(paso)).await;
        mem.pasos.push(paso);
        sigue
    }

    /// Redactar con estos pasajes, comprobar cada frase y mirarlo todo otra vez antes de abstenerse.
    async fn vuelta(&self, mut ctx: Contexto, pregunta: &str, paso: &mut Paso, m: &mut Marcha) -> Res<Option<Leida>> {
        let mudo = Canal::default();
        let canal = if self.en_directo { self.canal } else { &mudo };
        let inicial = json!({"fuentes": preguntar::fuentes_json(&ctx.fuentes), "aviso": ctx.aviso, "parecido": ctx.parecido, "vuelta": paso.vuelta});
        if !canal.decir("fuentes", inicial).await {
            return Ok(None);
        }
        if ctx.fuentes.is_empty() {
            let texto = preguntar::sin_pasajes(ctx.idioma).to_string();
            return Ok(canal.decir("texto", json!({"t": texto})).await.then_some(Leida { ctx, frases: vec![], texto, comprobada: true, terminada: true }));
        }
        let (parte, n) = (paso.parte, paso.vuelta);
        if !self.canal.fase("leer", parte, n).await {
            return Ok(None);
        }
        let Some(borrador) = redactar(self.ia, &ctx, canal, m, || self.canal.fase("redactar", parte, n)).await? else { return Ok(None) };
        let t = Instant::now();
        if !self.canal.fase("comprobar", parte, n).await {
            return Ok(None);
        }
        let mut frases = preguntar::frases(&borrador, ctx.fuentes.len());
        if !canal.decir("frases", json!({"frases": frases})).await {
            return Ok(None);
        }
        let piezas = ctx.piezas();
        let mut comprobada = true;
        for (i, f) in frases.iter_mut().enumerate() {
            if let Err(e) = preguntar::comprobar(self.ia, f, &piezas).await {
                log("AVISO", &format!("Verificador: {e}"));
                (m.sin_juez, comprobada) = (Some(e), false);
                break;
            }
            if !canal.decir("frase", json!({"i": i, "frase": f})).await {
                return Ok(None);
            }
        }
        if comprobada && !frases.is_empty() {
            if let Err(e) = segunda::terminar(self.app, self.ia, pregunta, &mut ctx, &mut frases).await {
                log("AVISO", &format!("Segunda lectura: {}", e.1));
            }
            if !canal.decir("frases", json!({"frases": frases})).await {
                return Ok(None);
            }
        }
        m.verificacion_s += t.elapsed().as_secs_f64();
        paso.sirvio = basta(&frases);
        Ok(Some(Leida { ctx, frases, texto: borrador, comprobada, terminada: comprobada }))
    }

    /// Segunda vuelta. Si se sabe qué falta, se buscan los pasajes que lo nombran, en cualquiera de los tres idiomas; si ninguno
    /// lo nombra, no está, y no hace falta seguir. Si no se sabe, la misma pregunta con otras palabras.
    async fn de_otra_manera(&self, pregunta: &str, antes: &Leida, vistos: &HashSet<i64>) -> Res<(Paso, Vec<Encontrado>, bool)> {
        let k = self.app.cfg().pasajes_contexto.clamp(2, 20);
        let faltan: BTreeSet<String> = antes.frases.iter().filter(|f| !f.quitada).flat_map(|f| f.falta.iter().cloned()).collect();
        if !faltan.is_empty() {
            let mut nombres = palabras::Nombres::default();
            let mut dichos = vec![];
            for x in &faltan {
                dichos.push(nombres.de(self.ia, x).await.map_err(externo)?.to_vec());
            }
            let docs = self.que_lo_nombran(dichos).await?;
            let paso = Paso { herramienta: "nombres", busca: faltan.into_iter().collect(), ..Default::default() };
            if docs.is_empty() {
                return Ok((paso, vec![], false));
            }
            let r = busqueda::buscar(self.app, pregunta, k + vistos.len(), Some(docs), 6).await?;
            return Ok((paso, sin_leer(r.encontrados, vistos, k), true));
        }
        let otras = otras_palabras(self.ia, pregunta).await.map_err(externo)?;
        let mut listas = vec![];
        for q in &otras {
            listas.push(busqueda::buscar(self.app, q, k + vistos.len(), Some(self.docs.to_vec()), 3).await?.encontrados);
        }
        let paso = Paso { herramienta: "otras_palabras", busca: otras, ..Default::default() };
        Ok((paso, sin_leer(alternar(listas), vistos, k), true))
    }

    /// El artículo del autor que se nombra; si no se nombra a nadie, el que contestó lo que se preguntó junto.
    async fn de_que_articulo(&self, pregunta: &str) -> Vec<i64> {
        let (q, docs) = (pregunta.to_string(), self.docs.to_vec());
        let suyos = self.app.bd(move |c| pistas::por_autor(c, &q, &docs)).await.unwrap_or_default();
        if suyos.is_empty() { self.cerca.iter().copied().take(DENTRO).collect() } else { suyos }
    }

    /// Lo que no se ha leído del artículo del que se habla o, si no se sabe, de los que más se acercan. Primero, lo que va justo
    /// antes y después de lo ya leído: el dato suele estar en el párrafo siguiente, y a menudo no se parece a la pregunta.
    async fn por_dentro(&self, pregunta: &str, cerca: &[i64], antes: &Leida, vistos: &HashSet<i64>) -> Res<(Paso, Vec<Encontrado>, bool)> {
        let k = self.app.cfg().pasajes_contexto.clamp(2, 20);
        let mut docs = cerca.to_vec();
        for e in &antes.ctx.fuentes {
            if cerca.is_empty() && docs.len() < DENTRO && !docs.contains(&e.pasaje.doc_id) {
                docs.push(e.pasaje.doc_id);
            }
        }
        let mut paso = Paso { herramienta: "articulo", ..Default::default() };
        if docs.is_empty() {
            return Ok((paso, vec![], true));
        }
        let leidos: Vec<(i64, i64)> = antes.ctx.fuentes.iter().filter(|e| docs.contains(&e.pasaje.doc_id)).map(|e| (e.pasaje.doc_id, e.pasaje.id)).collect();
        let (siguientes, anteriores) = self.app.bd(move |c| junto_a(c, &leidos)).await?;
        let mut v = sin_leer(siguientes.into_iter().map(suelto).collect(), vistos, SIGUIENTES);
        // sin vectores no se puede buscar por dentro, pero lo que va al lado se lee igual
        let articulos = busqueda::por_articulo(self.app, pregunta, docs, k + 4).await.unwrap_or_else(|e| {
            log("AVISO", &format!("Preguntar, dentro del artículo: {}", e.1));
            vec![]
        });
        for p in articulos.iter().flat_map(|a| a.pasajes.first()).chain(v.iter().map(|e| &e.pasaje)) {
            if !paso.busca.contains(&p.titulo) {
                paso.busca.push(p.titulo.clone());
            }
        }
        let mut listas = vec![anteriores.into_iter().map(suelto).collect()];
        listas.extend(articulos.into_iter().map(|a| a.pasajes.into_iter().map(suelto).collect::<Vec<_>>()));
        v.extend(alternar(listas));
        let mut puestos = HashSet::new();
        v.retain(|e| puestos.insert(e.pasaje.id));
        Ok((paso, sin_leer(v, vistos, k), true))
    }

    /// Los documentos que nombran todo lo que faltaba, cada cosa por cualquiera de sus nombres.
    async fn que_lo_nombran(&self, faltan: Vec<Vec<String>>) -> Res<Vec<i64>> {
        let elegidos: HashSet<i64> = self.docs.iter().copied().collect();
        self.app
            .bd(move |c| {
                let mut quedan: Option<HashSet<i64>> = if elegidos.is_empty() { biblioteca::solo_literatura(c)? } else { Some(elegidos) };
                for nombres in &faltan {
                    let q: Vec<String> = nombres.iter().map(|n| n.replace('"', " ")).filter(|n| n.chars().any(char::is_alphanumeric)).map(|n| format!("\"{}\"", n.trim())).collect();
                    if q.is_empty() {
                        continue;
                    }
                    let mut st = c.prepare("SELECT DISTINCT p.doc_id FROM pasajes_fts JOIN pasajes p ON p.id=pasajes_fts.rowid WHERE pasajes_fts MATCH ?")?;
                    let suyos: HashSet<i64> = st.query_map(params_from_iter([q.join(" OR ")]), |r| r.get(0))?.collect::<rusqlite::Result<_>>()?;
                    quedan = Some(match quedan {
                        Some(x) => x.intersection(&suyos).copied().collect(),
                        None => suyos,
                    });
                }
                Ok(quedan.unwrap_or_default().into_iter().collect())
            })
            .await
    }
}

/// Los pasajes siguientes y los anteriores a cada uno de estos (documento, pasaje), en su orden y sin repetir.
fn junto_a(con: &Connection, leidos: &[(i64, i64)]) -> Res<(Vec<Pasaje>, Vec<Pasaje>)> {
    let (mut siguientes, mut anteriores): (Vec<Pasaje>, Vec<Pasaje>) = Default::default();
    for (doc, id) in leidos {
        let suyos = biblioteca::pasajes_de(con, *doc)?;
        let Some(i) = suyos.iter().position(|p| p.id == *id) else { continue };
        for (p, v) in [(suyos.get(i + 1), &mut siguientes), (i.checked_sub(1).and_then(|j| suyos.get(j)), &mut anteriores)] {
            if let Some(p) = p.filter(|p| !v.iter().any(|x| x.id == p.id) && !leidos.iter().any(|(_, x)| *x == p.id)) {
                v.push(p.clone());
            }
        }
    }
    Ok((siguientes, anteriores))
}

fn suelto(pasaje: Pasaje) -> Encontrado {
    Encontrado { fragmento: String::new(), puntuacion: 0.0, por_palabras: None, por_significado: None, pasaje }
}

/// Uno de cada lista, por turnos, sin repetir.
fn alternar(listas: Vec<Vec<Encontrado>>) -> Vec<Encontrado> {
    let mut colas: Vec<_> = listas.into_iter().map(Vec::into_iter).collect();
    let (mut sal, mut puestos) = (vec![], HashSet::new());
    loop {
        let antes = sal.len();
        let mut quedaba = false;
        for c in &mut colas {
            if let Some(e) = c.next() {
                quedaba = true;
                if puestos.insert(e.pasaje.id) {
                    sal.push(e);
                }
            }
        }
        if !quedaba && sal.len() == antes {
            return sal;
        }
    }
}

fn sin_leer(v: Vec<Encontrado>, vistos: &HashSet<i64>, k: usize) -> Vec<Encontrado> {
    v.into_iter().filter(|e| !vistos.contains(&e.pasaje.id)).take(k).collect()
}

const OTRAS: &str = "Una búsqueda en artículos científicos no encontró la respuesta a la PREGUNTA. Escribe otras dos formas de buscarla:
- a_ingles: como lo diría un artículo en inglés, con los términos técnicos.
- b_espanol: en español, con sinónimos distintos de los de la PREGUNTA.
Cada una es una frase corta que afirma o nombra lo que se busca. Conserva los nombres propios, las siglas y las cifras. No inventes la respuesta.";

/// «PIL» se vuelve «PIB» o «Perceived Inadequacy of Life» al reformular, y se acaba buscando otra cosa: las siglas son las de la pregunta.
fn con_sus_siglas(pregunta: &str, otra: &str) -> String {
    let siglas = |t: &str| -> Vec<String> {
        t.split(|c: char| !c.is_alphanumeric() && c != '-').filter(|w| w.chars().filter(|c| c.is_uppercase()).count() >= 2 && w.chars().count() >= 3 && !w.chars().any(char::is_lowercase)).map(str::to_string).collect()
    };
    let suyas = siglas(pregunta);
    let mut t = otra.to_string();
    let inventadas: Vec<String> = siglas(otra).into_iter().filter(|s| !suyas.contains(s)).collect();
    let mut faltan = suyas.iter().filter(|s| !siglas(otra).contains(s));
    if !suyas.is_empty() {
        for mala in inventadas {
            t = t.replace(&mala, faltan.next().map_or("", String::as_str));
        }
    }
    for s in faltan {
        t.push_str(&format!(" {s}"));
    }
    t
}

async fn otras_palabras(ia: &Ia, pregunta: &str) -> Result<Vec<String>, String> {
    let forma = json!({"type": "object", "required": ["a_ingles", "b_espanol"], "properties": {"a_ingles": {"type": "string"}, "b_espanol": {"type": "string"}}});
    let r = match ia.json_con_forma(OTRAS, &format!("PREGUNTA: {pregunta}"), 160, forma).await {
        Err(e) if e == SIN_FORMATO => Value::Null,
        r => r?,
    };
    let dada = texto::normalizar(pregunta);
    Ok(["a_ingles", "b_espanol"].iter().filter_map(|k| r[*k].as_str()).map(|x| con_sus_siglas(pregunta, x.trim()).chars().take(400).collect::<String>()).filter(|x| x.chars().count() >= 3 && texto::normalizar(x) != dada).collect())
}

/// Redacta contando el texto según llega. Hasta 3 intentos ante fallos pasajeros de Ollama; cada reintento se anuncia
/// («reintento») y la interfaz borra el texto a medias. `empieza`: ha acabado de leer y llega la primera palabra.
async fn redactar<F: Future<Output = bool>>(ia: &Ia, ctx: &Contexto, canal: &Canal, m: &mut Marcha, empieza: impl Fn() -> F) -> Res<Option<String>> {
    const INTENTOS: u32 = 3;
    let sistema = preguntar::sistema(ctx.idioma);
    let mut intento = 1;
    loop {
        let (ttx, mut trx) = mpsc::channel::<String>(64);
        let (o, s, men) = (ia.clone(), sistema.clone(), ctx.mensaje.clone());
        // un `JoinSet` se para solo al soltarlo: si quien preguntó se va, el modelo deja de escribir
        let mut generar = tokio::task::JoinSet::new();
        generar.spawn(async move { o.responder_flujo(&s, &men, ttx).await });
        let mut primero = true;
        while let Some(trozo) = trx.recv().await {
            if std::mem::take(&mut primero) && !empieza().await {
                return Ok(None);
            }
            m.primera.get_or_insert_with(|| m.inicio.elapsed().as_secs_f64());
            if !canal.decir("texto", json!({"t": trozo})).await {
                return Ok(None);
            }
        }
        match generar.join_next().await.expect("acaba de empezar").map_err(|e| externo(e.to_string()))? {
            Ok((t, x)) => {
                m.metricas.carga_s += x.carga_s;
                m.metricas.lectura_s += x.lectura_s;
                m.metricas.redaccion_s += x.redaccion_s;
                m.metricas.tokens += x.tokens;
                return Ok(Some(t));
            }
            Err(e) if intento < INTENTOS && ia::reintentable(&e) => {
                log("AVISO", &format!("Preguntar: intento {intento} fallido ({e}); se reintenta"));
                let espera = if intento == 1 { 3 } else { 8 };
                m.reintentos += 1;
                if !canal.decir("reintento", json!({"intento": intento + 1, "de": INTENTOS, "motivo": e, "espera_s": espera})).await {
                    return Ok(None);
                }
                if e.contains("Compute error") {
                    ia.descargar(&ia.modelo_chat).await;
                }
                tokio::time::sleep(Duration::from_secs(espera)).await;
                intento += 1;
            }
            Err(e) => return Err(externo(if intento > 1 { format!("{e} (tras {intento} intentos)") } else { e })),
        }
    }
}

#[cfg(test)]
mod pruebas {
    use super::*;

    fn f(t: &str, estado: &str) -> Frase {
        Frase { texto: t.into(), estado: estado.into(), citas: vec![1], ..Default::default() }
    }

    #[test]
    fn las_siglas_son_las_de_la_pregunta() {
        assert_eq!(con_sus_siglas("¿Qué cambio hubo en el PIL?", "¿Cuál fue la variación del PIB?"), "¿Cuál fue la variación del PIL?");
        assert_eq!(con_sus_siglas("¿Qué alfa tuvo el PIL?", "alpha of the Perceived Inadequacy of Life"), "alpha of the Perceived Inadequacy of Life PIL");
        assert_eq!(con_sus_siglas("¿Qué alfa tuvo el MLQ-P?", "reliability of the MLQ-P"), "reliability of the MLQ-P");
        assert_eq!(con_sus_siglas("¿Qué cohorte se usó?", "cohort HRS"), "cohort HRS");
    }

    #[test]
    fn cuando_basta_y_cuando_no() {
        let bien = f("El alfa fue 0,82 [1].", "respalda");
        assert!(basta(std::slice::from_ref(&bien)));
        assert!(!basta(&[]));
        assert!(!basta(&[f("El alfa fue 0,82 [1].", "no_consta")]), "nada confirmado");
        assert!(!basta(&[bien.clone(), f("Los pasajes no mencionan el RMSEA.", "aviso")]), "falta una parte");
        assert!(basta(&[f("Estos pasajes no dicen que el propósito cause menos mortalidad.", "aviso"), bien.clone()]), "avisar de lo que se daba por hecho es contestar");
        let quitada = Frase { quitada: true, ..f("Los pasajes no mencionan el RMSEA.", "aviso") };
        assert!(basta(&[bien, quitada]));
    }

    #[test]
    fn lo_de_al_lado() {
        let con = crate::db::de_prueba("junto");
        con.execute_batch(
            "INSERT INTO documentos(id,titulo,creado,modificado) VALUES (1,'Uno',0,0),(2,'Dos',0,0);
             INSERT INTO pasajes(id,doc_id,orden,texto) VALUES (10,1,0,'a'),(12,1,1,'b'),(11,1,2,'c'),(13,1,3,'d'),(20,2,0,'solo');",
        )
        .unwrap();
        let ids = |l: &[(i64, i64)]| {
            let (s, a) = junto_a(&con, l).unwrap();
            (s.iter().map(|p| p.id).collect::<Vec<_>>(), a.iter().map(|p| p.id).collect::<Vec<_>>())
        };
        assert_eq!(ids(&[(1, 12), (2, 20)]), (vec![11], vec![10]), "el siguiente y el anterior por su orden, no por su número");
        assert_eq!(ids(&[(1, 12), (1, 11)]), (vec![13], vec![10]), "sin lo ya leído ni repetidos");
        assert_eq!(ids(&[(1, 99)]), (vec![], vec![]));
    }

    #[test]
    fn por_turnos_y_sin_repetir() {
        let e = |id: i64| suelto(Pasaje { id, ..Default::default() });
        let v = alternar(vec![vec![e(1), e(2), e(3)], vec![e(2), e(4)], vec![]]);
        assert_eq!(v.iter().map(|x| x.pasaje.id).collect::<Vec<_>>(), vec![1, 2, 4, 3]);
        let v = sin_leer(v, &HashSet::from([1, 4]), 1);
        assert_eq!(v.iter().map(|x| x.pasaje.id).collect::<Vec<_>>(), vec![2]);
    }
}
