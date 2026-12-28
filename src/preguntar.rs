//! Preguntar: respuesta con citas [n] a pasajes de la biblioteca, en el idioma de la pregunta. Cada frase pasa por el
//! verificador (`juez`): las que contradicen a su fuente se reescriben una vez y, si siguen mal, se quitan; y se avisa.
use crate::busqueda::Encontrado;
use crate::ia::Ia;
use crate::juez::{self, Pieza, Veredicto};
use crate::texto;
use crate::util::{ahora, malo, Res};
use rusqlite::{params, Connection, OptionalExtension};
use serde::Serialize;
use serde_json::{json, Value};
use std::sync::OnceLock;

pub(crate) mod ajena;
pub mod cifra;
pub(crate) mod dato;
pub(crate) mod del_total;
mod cita;
pub(crate) mod consigo;
mod contexto;
pub(crate) mod dos;
mod factores;
mod lista;
mod pulir;
pub mod premisa;
pub mod resto;
pub mod segunda;
pub(crate) mod traducir;
pub(crate) mod palabras;
pub(crate) mod tema;
pub(crate) use pulir::{cuantas_medidas, mismas_cifras, mismo_dato, sin_repetir};
pub use contexto::{armar, preparar, sin_pasajes, Contexto};

/// Idioma de la pregunta: «en», «pt» o «es» (si no está claro, español).
pub fn idioma(pregunta: &str) -> &'static str {
    match crate::literatura::consulta::idioma(pregunta) {
        "en" => "en",
        "pt" => "pt",
        _ => "es",
    }
}

/// Frase con la que se abstiene en cada idioma.
pub fn negativa(idioma: &str) -> &'static str {
    match idioma {
        "en" => "The passages in your library do not answer this.",
        "pt" => "Os trechos da sua biblioteca não respondem a isto.",
        _ => "Los pasajes de tu biblioteca no responden esto.",
    }
}

pub fn sistema(idioma: &str) -> String {
    let nombre = match idioma {
        "en" => "inglés (English)",
        "pt" => "portugués",
        _ => "español",
    };
    format!(
        "Eres el asistente de investigación de RAGIS. Responde en {nombre} usando SOLO la información de los pasajes numerados que recibes.
Reglas:
1. Después de cada frase que use información de un pasaje, escribe su número entre corchetes: [1] o [2][3].
2. No inventes datos, cifras, autores ni años. Cada cifra que escribas debe estar en el pasaje que citas.
3. No digas que algo causa, mejora o reduce si el pasaje solo habla de asociación o de predicción.
4. Si los pasajes no responden la pregunta, dilo en una frase («{}») y no completes con conocimiento propio.
5. Empieza por la respuesta y sé breve: de una a tres frases; hasta cinco si la pregunta pide explicar o comparar. Sin títulos ni listas.",
        negativa(idioma)
    )
}

pub fn validar(pregunta: &str) -> Res<String> {
    let p = pregunta.trim();
    if p.chars().count() < 3 {
        return Err(malo("Escribe una pregunta."));
    }
    if p.chars().count() > 2000 {
        return Err(malo("La pregunta es demasiado larga (máximo 2000 caracteres)."));
    }
    Ok(p.to_string())
}

/// ¿Exige recorrer todos los documentos? («¿cuántos estudios usan el PIL?», «¿qué artículos son longitudinales?»).
/// Ocho pasajes no pueden contestarla: se ofrece la matriz.
pub fn exige_recorrer(pregunta: &str) -> bool {
    static RE: OnceLock<regex::Regex> = OnceLock::new();
    let re = RE.get_or_init(|| {
        regex::Regex::new(
            r"\b(cuant[oa]s|que|cuales|en cuantos|todos? los|todas? las|lista(r|me|do)?( de| los| las)?|enumera(r|me)?( los| las)?|compara(r|me)?( los| las| todos los)?|how many|which|what|all( of)? the|list( all)?( the)?|compare( all)?( the)?|quant[oa]s|quais) (de (los|mis|las) )?(estudios?|articulos?|documentos?|trabajos?|investigaciones|obras|autores|studies|articles|papers|documents|authors|estudos|artigos)\b",
        )
        .expect("patrón")
    });
    re.is_match(&texto::normalizar(pregunta))
}

// ---------------------------------------------------------------- hilos

const REFORMULAR: &str = "Recibes una conversación y una pregunta nueva que puede depender de ella. Reescribe la pregunta nueva para que se entienda sola, sin la conversación: cambia «eso», «ellos», «y en…» por aquello a lo que se refieren. Si ya se entiende sola, cópiala igual. No la respondas. Conserva su idioma. Responde solo JSON: {\"pregunta\":\"…\"}";

/// Preguntas y respuestas anteriores del hilo (las tres últimas).
pub fn hilo(con: &Connection, id: i64) -> rusqlite::Result<Vec<(String, String)>> {
    let mut st = con.prepare("SELECT pregunta, respuesta FROM preguntas WHERE id=?1 OR hilo=?1 ORDER BY id DESC LIMIT 3")?;
    let mut v = st.query_map([id], |r| Ok((r.get(0)?, r.get(1)?)))?.collect::<rusqlite::Result<Vec<_>>>()?;
    v.reverse();
    Ok(v)
}

/// La primera pregunta del hilo al que pertenece `id`.
pub fn raiz_del_hilo(con: &Connection, id: i64) -> rusqlite::Result<Option<i64>> {
    con.query_row("SELECT coalesce(hilo, id) FROM preguntas WHERE id=?", [id], |r| r.get(0)).optional()
}

/// Pregunta de seguimiento escrita de forma que se entienda sola. Si el modelo falla, se usa tal cual.
pub async fn reformular(ia: &Ia, anteriores: &[(String, String)], nueva: &str) -> String {
    if anteriores.is_empty() {
        return nueva.to_string();
    }
    let mut m = String::from("Conversación:\n");
    for (p, r) in anteriores {
        m.push_str(&format!("- Pregunta: {p}\n  Respuesta: {}\n", sin_citas(r).chars().take(500).collect::<String>()));
    }
    m.push_str(&format!("\nPregunta nueva: {nueva}"));
    match ia.json_corto(REFORMULAR, &m, 160).await {
        Ok(v) => v["pregunta"].as_str().map(str::trim).filter(|p| (3..=600).contains(&p.chars().count())).unwrap_or(nueva).to_string(),
        Err(_) => nueva.to_string(),
    }
}

// ---------------------------------------------------------------- frases y citas

#[derive(Serialize, Debug, Clone, PartialEq, Default)]
pub struct Frase {
    pub texto: String,
    pub citas: Vec<usize>,
    /// respalda | contradice | no_consta | sin_cita | cita_invalida | aviso | sin_comprobar
    pub estado: String,
    #[serde(skip_serializing_if = "String::is_empty")]
    pub motivo: String,
    /// La frase del pasaje citado que hay que mirar.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub apoyo: Option<Apoyo>,
    /// Dónde está lo que dice, si no es en el pasaje de su fuente: en A fondo la fuente es el artículo entero.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub lugar: Option<Lugar>,
    /// Lo que decía antes de corregirla.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub antes: Option<String>,
    /// Estaba mal y se quitó de la respuesta.
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    pub quitada: bool,
    /// La cita la puso RAGIS: el modelo escribió la frase sin ella.
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    pub cita_anadida: bool,
    /// Lo que dice es de otros estudios, que el artículo citado cuenta.
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    pub de_otros: bool,
    /// Iba al final de un párrafo.
    #[serde(skip)]
    pub corte: bool,
    /// Si dice que algo no está: qué es, para buscarlo de otra manera.
    #[serde(skip)]
    pub falta: Vec<String>,
}

#[derive(Serialize, Debug, Clone, PartialEq)]
pub struct Lugar {
    pub fuente: usize,
    pub pasaje_id: i64,
    pub pagina: Option<i64>,
    pub seccion: String,
    pub texto: String,
}

#[derive(Serialize, Debug, Clone, PartialEq)]
pub struct Apoyo {
    /// Número de la fuente citada [n].
    pub fuente: usize,
    pub texto: String,
}

/// El pasaje puede empezar en una hoja y la frase que se cita estar en la siguiente: la página de la fuente es la de su frase,
/// si todo lo que se toma de ella está en la misma.
fn con_su_pagina(fuentes: &mut [Value], frases: &[Frase], pasajes: &[Encontrado]) {
    for (i, (f, e)) in fuentes.iter_mut().zip(pasajes).enumerate().filter(|(_, x)| !x.1.pasaje.saltos.is_empty()) {
        let mut hojas: Vec<Option<i64>> = frases.iter().filter(|x| !x.quitada).filter_map(|x| x.apoyo.as_ref()).filter(|a| a.fuente == i + 1).map(|a| e.pasaje.pagina_de(&a.texto)).collect();
        hojas.dedup();
        if let [Some(n)] = hojas[..] {
            f["pagina"] = json!(n);
        }
    }
}

/// Números «[1]», «[2, 3]», «[1][4]» de una frase.
pub fn citas(frase: &str) -> Vec<usize> {
    let mut v = Vec::new();
    let mut resto = frase;
    while let Some(a) = resto.find('[') {
        let Some(b) = resto[a..].find(']') else { break };
        let dentro = &resto[a + 1..a + b];
        if !dentro.is_empty() && dentro.chars().all(|c| c.is_ascii_digit() || ", ;".contains(c)) {
            for n in dentro.split([',', ';', ' ']).filter_map(|x| x.trim().parse::<usize>().ok()) {
                if !v.contains(&n) {
                    v.push(n);
                }
            }
        }
        resto = &resto[a + b + 1..];
    }
    v
}

/// Cambia cada número por el que diga `cual`, sin repetirlos: «[2][4]» → «[1]». Los que no tienen otro se quitan.
pub fn renumerar(frase: &str, cual: impl Fn(usize) -> Option<usize>) -> String {
    static RE: OnceLock<regex::Regex> = OnceLock::new();
    let re = RE.get_or_init(|| regex::Regex::new(r"(?:\s*\[[\d,; ]+\])+").expect("patrón"));
    re.replace_all(frase, |c: &regex::Captures| {
        let mut v: Vec<usize> = citas(&c[0]).into_iter().filter_map(&cual).collect();
        v.dedup();
        if v.is_empty() { String::new() } else { format!(" {}", v.iter().map(|n| format!("[{n}]")).collect::<String>()) }
    }).into_owned()
}

pub fn sin_citas(frase: &str) -> String {
    static RE: OnceLock<regex::Regex> = OnceLock::new();
    RE.get_or_init(|| regex::Regex::new(r"\s*\[[\d,; ]+\]").expect("patrón")).replace_all(frase, "").into_owned()
}

fn es_aviso(llana: &str) -> bool {
    ["no responde", "no encuentr", "no encontr", "no mencion", "no se mencion", "no se especific", "no se indic", "not state", "not specify", "no contiene", "no inclu", "no proporcion", "no especific", "not answer", "do not mention", "does not mention", "not contain", "not provide", "nao respond", "nao menciona"]
        .iter()
        .any(|x| llana.contains(x))
        && ["pasaje", "biblioteca", "passage", "library", "trecho"].iter().any(|x| llana.contains(x))
}

/// «se inversamente asoció» → «se asoció inversamente»: el modelo pequeño calca el orden del inglés.
fn en_su_orden(t: &str) -> String {
    static RE: OnceLock<regex::Regex> = OnceLock::new();
    let re = RE.get_or_init(|| regex::Regex::new(r"\b([Ss]e) (\p{Ll}+mente) (\p{Ll}{2,}(?:ó|aron|ieron|aban?|ían?))\b").expect("patrón"));
    re.replace_all(t, "$1 $3 $2").into_owned()
}

/// Parte la respuesta en frases con sus citas, sin juzgarlas todavía.
pub fn frases(respuesta: &str, n_fuentes: usize) -> Vec<Frase> {
    let mut sal: Vec<Frase> = vec![];
    let respuesta = texto::sin_llave_suelta(respuesta);
    for parrafo in respuesta.split('\n').filter(|p| !p.trim().is_empty()) {
        for f in texto::frases(&en_su_orden(parrafo)).into_iter().flat_map(|f| resto::separar(&f).map_or_else(|| vec![f], |(a, b)| vec![a, b])) {
            let cs = citas(&f);
            let llana = texto::normalizar(&f);
            let estado = if cs.iter().any(|&c| c == 0 || c > n_fuentes) {
                "cita_invalida"
            } else if es_aviso(&llana) || (cs.is_empty() && resto::dice_que_falta(&f)) {
                "aviso"
            } else if cs.is_empty() {
                // «En resumen:» o un encabezado no afirman nada
                if texto::terminos(&f).len() >= 3 && !f.trim_end().ends_with(':') { "sin_cita" } else { "aviso" }
            } else {
                "sin_comprobar"
            };
            sal.push(Frase { texto: f, citas: cs, estado: estado.into(), ..Default::default() });
        }
        if let Some(u) = sal.last_mut() {
            u.corte = true;
        }
    }
    sal
}

/// Vuelve a montar el texto con las frases que quedan.
pub fn montar(frases: &[Frase]) -> String {
    let mut s = String::new();
    let mut pendiente = "";
    for f in frases {
        if !f.quitada {
            if !s.is_empty() {
                s.push_str(if pendiente.is_empty() { " " } else { pendiente });
            }
            s.push_str(&f.texto);
            pendiente = "";
        }
        if f.corte {
            pendiente = "\n\n";
        }
    }
    s
}

const CORREGIR: &str = "Una FRASE no coincide con lo que dice su PASAJE. Reescríbela para que diga solo lo que el pasaje dice sobre lo mismo, en una oración, en el mismo idioma de la frase. Si el pasaje no dice nada sobre eso, deja el texto vacío. No añadas citas ni comentarios. Responde solo JSON: {\"frase\":\"…\"}";

/// La frase, reescrita para que diga solo lo que dice el texto; nada si el texto no habla de eso.
pub async fn corregir(ia: &Ia, texto: &str, frase: &str) -> Result<Option<String>, String> {
    let v = ia.json_corto(CORREGIR, &format!("PASAJE: {}\nFRASE: {}", texto.chars().take(3200).collect::<String>(), frase.trim()), 200).await?;
    Ok(Some(sin_citas(v["frase"].as_str().unwrap_or("")).trim().to_string()).filter(|s| s.chars().count() >= 15))
}

/// Comprueba una frase y, si su fuente la contradice (o no trae sus cifras), la corrige una vez o la quita.
pub async fn comprobar(ia: &Ia, f: &mut Frase, fuentes: &[Pieza<'_>]) -> Result<(), String> {
    if f.estado == "sin_cita" {
        return cita::buscar(ia, f, fuentes).await;
    }
    if f.estado != "sin_comprobar" {
        return Ok(());
    }
    let citados: Vec<Pieza> = f.citas.iter().map(|&c| fuentes[c - 1]).collect();
    let textos: Vec<&str> = citados.iter().map(|p| p.texto).collect();
    f.texto = juez::conceptos::en_su_sitio(&f.texto, &citados.iter().flat_map(|p| [p.de, p.texto]).collect::<Vec<_>>().join("\n"));
    let afirmacion = sin_citas(&f.texto);
    let j = juez::juzgar(ia, &afirmacion, &citados).await?;
    f.estado = j.veredicto.id().into();
    f.motivo = j.motivo;
    if j.veredicto == Veredicto::Respalda {
        f.texto = juez::cola::sin_la_suya(ia, &f.texto, &citados, j.pasaje.min(citados.len() - 1), &j.apoyo).await?;
    }
    f.apoyo = Some(Apoyo { fuente: f.citas[j.pasaje.min(f.citas.len() - 1)], texto: j.apoyo });
    let cifra_mala = j.veredicto == Veredicto::NoConsta && !juez::cifras_ausentes(&afirmacion, &textos).is_empty();
    // el dato puede ser bueno y estar en otro pasaje del mismo artículo
    if j.veredicto == Veredicto::NoConsta && cita::cambiar(ia, f, fuentes).await? {
        return Ok(());
    }
    if j.veredicto != Veredicto::Contradice && !cifra_mala {
        return Ok(());
    }
    let marcas: String = f.citas.iter().map(|c| format!("[{c}]")).collect();
    if let Some(nueva) = corregir(ia, &textos.join("\n\n"), &afirmacion).await? {
        let j = juez::juzgar(ia, &nueva, &citados).await?;
        if j.veredicto == Veredicto::Respalda {
            f.antes = Some(std::mem::take(&mut f.texto));
            f.texto = format!("{} {marcas}.", nueva.trim_end_matches(['.', ' ']));
            f.estado = j.veredicto.id().into();
            f.apoyo = Some(Apoyo { fuente: f.citas[j.pasaje.min(f.citas.len() - 1)], texto: j.apoyo });
            return Ok(());
        }
    }
    // una cifra que no consta se queda señalada; lo que la fuente contradice se quita
    if f.estado == "contradice" {
        f.quitada = true;
    }
    Ok(())
}

/// Recuento por estado (las quitadas no cuentan en la respuesta, se informan aparte).
#[derive(Serialize, Debug, Default, Clone, PartialEq)]
pub struct Recuento {
    pub respalda: usize,
    pub contradice: usize,
    pub no_consta: usize,
    pub sin_cita: usize,
    pub corregidas: usize,
    pub quitadas: usize,
}

pub fn contar(frases: &[Frase]) -> Recuento {
    let mut r = Recuento::default();
    for f in frases {
        if f.quitada {
            r.quitadas += 1;
            continue;
        }
        r.corregidas += f.antes.is_some() as usize;
        match f.estado.as_str() {
            "respalda" => r.respalda += 1,
            "contradice" => r.contradice += 1,
            "no_consta" | "cita_invalida" => r.no_consta += 1,
            "sin_cita" => r.sin_cita += 1,
            _ => {}
        }
    }
    r
}

/// Comprueba un texto entero con citas [n] (para el MCP y la evaluación). `alguna` recibe cada frase ya comprobada.
pub async fn verificar(ia: &Ia, respuesta: &str, fuentes: &[Pieza<'_>], alguna: impl Fn(usize, &Frase)) -> Result<Vec<Frase>, String> {
    let mut v = frases(respuesta, fuentes.len());
    for (i, f) in v.iter_mut().enumerate() {
        comprobar(ia, f, fuentes).await?;
        alguna(i, f);
    }
    Ok(v)
}

// ---------------------------------------------------------------- historial

pub struct Respuesta<'a> {
    pub pregunta: &'a str,
    /// Cómo se entendió, si era de seguimiento.
    pub entendida: Option<&'a str>,
    pub respuesta: &'a str,
    pub fuentes: &'a [Encontrado],
    pub frases: &'a [Frase],
    pub segundos: f64,
    pub modelo: &'a str,
    pub hilo: Option<i64>,
    /// Los documentos a los que se limitó la pregunta.
    pub documentos: &'a [i64],
    /// Lo que dijo cada artículo, si se preguntó a fondo.
    pub detalle: Option<&'a Value>,
}

pub fn fuentes_json(fuentes: &[Encontrado]) -> Vec<Value> {
    fuentes
        .iter()
        .enumerate()
        .map(|(i, e)| json!({"n": i + 1, "pasaje_id": e.pasaje.id, "doc_id": e.pasaje.doc_id, "titulo": e.pasaje.titulo, "autores": e.pasaje.autores,
                              "anio": e.pasaje.anio, "pagina": e.pasaje.pagina, "seccion": e.pasaje.seccion, "texto": e.pasaje.texto}))
        .collect()
}

/// Guarda la pregunta y devuelve el objeto final que ve la interfaz.
pub fn guardar(con: &Connection, r: &Respuesta) -> rusqlite::Result<Value> {
    let mut fuentes = fuentes_json(r.fuentes);
    con_su_pagina(&mut fuentes, r.frases, r.fuentes);
    let recuento = contar(r.frases);
    let afirman = recuento.respalda + recuento.contradice + recuento.no_consta + recuento.sin_cita;
    let parte = if afirman == 0 { 0.0 } else { recuento.respalda as f64 / afirman as f64 };
    // se apunta ahora: borrar después la entrevista no borra lo que de ella quedó aquí
    let con_propios: bool = con.query_row(
        "SELECT EXISTS(SELECT 1 FROM documentos WHERE propio=1 AND id IN (SELECT value FROM json_each(?1) UNION SELECT value FROM json_tree(?2) WHERE key='doc_id'))",
        params![json!(r.documentos).to_string(), json!([fuentes, r.detalle]).to_string()],
        |f| f.get(0),
    )?;
    con.execute(
        "INSERT INTO preguntas(fecha, pregunta, respuesta, fuentes, frases, respaldo, segundos, modelo, modo, hilo, detalle, con_propios) VALUES (?,?,?,?,?,?,?,?,'juez',?,?,?)",
        params![ahora(), r.pregunta, r.respuesta, Value::from(fuentes.clone()).to_string(), serde_json::to_string(&r.frases).unwrap_or_default(), parte, r.segundos, r.modelo, r.hilo, r.detalle.map(Value::to_string).unwrap_or_default(), con_propios],
    )?;
    let id = con.last_insert_rowid();
    Ok(json!({"id": id, "pregunta": r.pregunta, "entendida": r.entendida, "respuesta": r.respuesta, "fuentes": fuentes, "frases": r.frases,
              "recuento": recuento, "segundos": r.segundos, "modelo": r.modelo, "hilo": r.hilo.unwrap_or(id), "detalle": r.detalle}))
}

/// Qué preguntas guardadas se piden.
pub enum Guardadas {
    /// Las últimas o, si se da una, las de antes de esa.
    Ultimas(i64, Option<i64>),
    /// La conversación entera de una, por antigua que sea.
    DelHilo(i64),
}

/// Historial, de la más reciente a la más antigua. Las respuestas de versiones anteriores llevaban otro verificador: se
/// muestran con su texto y sus fuentes, sin marcas (`comprobada: false`).
pub fn historial(con: &Connection, cuales: Guardadas) -> rusqlite::Result<Vec<Value>> {
    let (donde, a, b) = match cuales {
        Guardadas::Ultimas(n, antes) => ("id < ?1 ORDER BY id DESC LIMIT ?2", antes.unwrap_or(i64::MAX), n),
        Guardadas::DelHilo(id) => ("coalesce(hilo, id) = (SELECT coalesce(hilo, id) FROM preguntas WHERE id = ?1) ORDER BY id DESC LIMIT ?2", id, 1000),
    };
    let mut st = con.prepare(&format!("SELECT id, fecha, pregunta, respuesta, fuentes, frases, segundos, modelo, modo, coalesce(hilo, id), detalle FROM preguntas WHERE {donde}"))?;
    let filas = st.query_map([a, b], |r| {
        let comprobada = r.get::<_, String>(8)? == "juez";
        let json_de = |i: usize| -> rusqlite::Result<Value> { Ok(serde_json::from_str(&r.get::<_, String>(i)?).unwrap_or_default()) };
        let frases = if comprobada { json_de(5)? } else { json!([]) };
        let de = |e: &str| frases.as_array().into_iter().flatten().filter(|f| f["estado"] == e && f["quitada"] != true).count();
        Ok(json!({"id": r.get::<_, i64>(0)?, "fecha": r.get::<_, i64>(1)?, "pregunta": r.get::<_, String>(2)?, "respuesta": r.get::<_, String>(3)?,
                  "fuentes": json_de(4)?, "comprobada": comprobada,
                  "recuento": {"respalda": de("respalda"), "contradice": de("contradice"), "no_consta": de("no_consta") + de("cita_invalida"), "sin_cita": de("sin_cita")},
                  "frases": frases, "segundos": r.get::<_, f64>(6)?, "modelo": r.get::<_, String>(7)?, "hilo": r.get::<_, i64>(9)?, "detalle": json_de(10)?}))
    })?;
    filas.collect()
}

#[cfg(test)]
mod pruebas {
    use super::*;

    #[test]
    fn citas_y_limpieza() {
        assert_eq!(citas("Algo [1][3] y [2, 4]. Ver [nota]."), vec![1, 3, 2, 4]);
        assert_eq!(sin_citas("Algo [1] importante [2, 3]. Ver [nota]."), "Algo importante. Ver [nota].");
    }

    #[test]
    fn frases_y_montaje() {
        assert_eq!(en_su_orden("El propósito se inversamente asoció con la soledad."), "El propósito se asoció inversamente con la soledad.");
        assert_eq!(en_su_orden("Se asoció inversamente, y se claramente una."), "Se asoció inversamente, y se claramente una.");
        let v = frases("El sentido protege [1]. Otra cosa afirmada sin cita alguna.\nEn resumen:\nAlgo más [7].\n\nLos pasajes de tu biblioteca no responden esto.", 2);
        assert_eq!(v.iter().map(|f| f.estado.as_str()).collect::<Vec<_>>(), vec!["sin_comprobar", "sin_cita", "aviso", "cita_invalida", "aviso"]);
        assert_eq!(montar(&v).matches("\n\n").count(), 3);
        let mut w = v.clone();
        w[0].quitada = true;
        assert!(montar(&w).starts_with("Otra cosa"));
        w[1].quitada = true;
        assert!(montar(&w).starts_with("En resumen:"), "{}", montar(&w));
        assert_eq!(contar(&w), Recuento { no_consta: 1, quitadas: 2, ..Default::default() });
    }

    #[test]
    fn idioma_y_preguntas_que_recorren_todo() {
        assert_eq!((idioma("What is meaning in life?"), idioma("¿Qué es el sentido de vida?")), ("en", "es"));
        for p in ["¿Cuántos estudios usan el PIL?", "¿Qué artículos son longitudinales?", "How many studies used the MLQ?", "Compara los estudios", "¿En cuántos de mis documentos aparece Frankl?"] {
            assert!(exige_recorrer(p), "{p}");
        }
        for p in ["¿Cuántos participantes tuvo el estudio de Steger?", "¿Qué relación hay entre propósito y mortalidad?", "¿Qué dice Frankl del sufrimiento?"] {
            assert!(!exige_recorrer(p), "{p}");
        }
    }
}
