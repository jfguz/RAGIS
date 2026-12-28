//! El resumen de lo que dicen los artículos: frases cortas, de una sola idea, cada una con los que la dicen. Primero se quitan
//! las citas de los que no la dicen y después el juez lee la frase contra los que quedan. La que no confirma se reescribe una vez;
//! si tampoco vale, en su lugar va lo que ya se comprobó de cada artículo: así no se pierde el hallazgo por decirlo con una palabra
//! de más. Y si uno de los artículos más cercanos a la pregunta, o de los que iban en una frase retirada, no salió en ninguna, se
//! añade lo que dice.
use super::{en_idioma, partes, Aporte, Dicho};
use crate::ia::{Ia, SIN_FORMATO};
use crate::juez::{self, Veredicto};
use crate::manuscrito::evidencia;
use crate::matriz::contradicciones::Hallazgo;
use crate::matriz::redactar::{coinciden, se_oponen, Sabido};
use crate::preguntar::{self, Frase};
use serde_json::{json, Value};
use std::collections::BTreeSet;

const RESUMIR: &str = "Tienes una PREGUNTA y lo que aporta cada artículo de una biblioteca, numerado. Responde en IDIOMA con todos ellos, en frases sueltas.
- articulos: los números de los artículos que dicen lo mismo sobre la PREGUNTA (de uno a seis: los que mejor lo dicen).
- frase: eso que dicen TODOS ellos, en 25 palabras como mucho. Una sola idea: sin «mientras que», sin «pero», sin sumar dos hallazgos. No menciones los números.
Orden: primero la respuesta general, con los que coinciden; después lo que añade o matiza alguno, en frases aparte.
Usa solo lo que aportan, con sus palabras. No digas que algo causa, reduce o mejora si es una asociación. No hables de lo que falta. No repitas la misma idea.";
/// Los primeros artículos son los más cercanos a la pregunta: no pueden faltar.
const PRIMEROS: usize = 4;
const MAXIMO: usize = 8;
/// Hasta cuántos artículos se cuenta lo de cada uno: juntarlos en una frase perdía las cifras y las condiciones de los dos.
const UNO_A_UNO: usize = 7;
/// Parejas que se comparan para ver si dicen lo contrario.
const PAREJAS: usize = 4;
/// Lo más que se le enseña de cada artículo cuando son muchos.
const LARGO: usize = 700;

/// `frase [1][4].`, sin los números que el modelo haya dejado dentro.
fn con_citas(frase: &str, citas: &BTreeSet<usize>) -> String {
    let limpia = preguntar::sin_citas(frase);
    let limpia = if citas.len() == 1 { uno_de_varios(&limpia) } else { limpia };
    format!("{} {}.", limpia.trim().trim_end_matches(['.', ' ', ':']), citas.iter().map(|n| format!("[{n}]")).collect::<String>())
}

/// En un resumen de varios artículos, «El estudio utilizó…» no dice cuál: «Un estudio utilizó…».
fn uno_de_varios(t: &str) -> String {
    const CAMBIOS: [(&str, &str); 6] = [("El estudio ", "Un estudio "), ("El artículo ", "Un artículo "), ("Este estudio ", "Un estudio "), ("The study ", "One study "), ("This study ", "One study "), ("O estudo ", "Um estudo ")];
    let t = t.trim_start();
    CAMBIOS.iter().find_map(|(a, b)| t.strip_prefix(a).map(|r| format!("{b}{r}"))).unwrap_or_else(|| t.to_string())
}

/// Las frases propuestas, con números que existen y sin repetir ninguna.
fn propuestas(r: &Value, articulos: usize) -> Vec<(String, BTreeSet<usize>)> {
    let mut vistas = BTreeSet::new();
    r["frases"]
        .as_array()
        .into_iter()
        .flatten()
        .filter_map(|x| {
            let citas: BTreeSet<usize> = x["articulos"].as_array()?.iter().filter_map(|n| n.as_u64().map(|n| n as usize)).filter(|n| (1..=articulos).contains(n)).collect();
            let t = preguntar::sin_citas(x["frase"].as_str()?).trim().to_string();
            (!citas.is_empty() && t.chars().count() > 10 && vistas.insert(crate::texto::normalizar(&t))).then_some((t, citas))
        })
        .collect()
}

pub(super) async fn resumir(ia: &Ia, pregunta: &str, idioma: &'static str, v: &[Aporte]) -> Result<Vec<Frase>, String> {
    // lo que se comprobó de cada artículo; si no se confirmó su resumen, sus palabras
    let dicen: Vec<String> = v.iter().map(|a| if a.dice.is_empty() { a.literales() } else if a.dichos.len() > 1 || a.frases.len() > 3 { a.texto() } else { a.dice.clone() }).collect();
    if v.len() == 1 && !v[0].dice.is_empty() {
        let mut una = vec![suya(&v[0])];
        con_nombre(&mut una, v, pregunta, idioma);
        primera_mano(&mut una, v, idioma);
        return Ok(una);
    }
    if v.len() <= UNO_A_UNO {
        return de_uno_en_uno(ia, pregunta, idioma, v).await;
    }
    let corto = v.len() > 12;
    let lista: Vec<String> = v.iter().zip(&dicen).map(|(a, t)| format!("[{}] {}: {}", a.n, a.cita, if corto { t.clone() } else { a.texto() }.chars().take(LARGO).collect::<String>())).collect();
    let forma = json!({"type": "object", "required": ["frases"], "properties": {"frases": {"type": "array", "minItems": 1, "maxItems": 8, "items": {
        "type": "object", "required": ["articulos", "frase"], "properties": {
            "articulos": {"type": "array", "items": {"type": "integer", "minimum": 1, "maximum": v.len()}, "minItems": 1, "maxItems": 6},
            "frase": {"type": "string"}}}}}});
    let r = match ia.json_con_forma(&en_idioma(RESUMIR, idioma), &format!("PREGUNTA: {pregunta}\n\n{}", lista.join("\n")), 1100, forma).await {
        Err(e) if e == SIN_FORMATO => Value::Null,
        r => r?,
    };
    crate::tareas::fase("comprobar");
    let c = Comprobar { ia, v, dicen: &dicen };
    let mut frases: Vec<Frase> = vec![];
    for (t, citas) in propuestas(&r, v.len()) {
        let citas = c.los_que_la_dicen(&t, citas).await?;
        let j = c.juicio(&t, &citas).await?;
        if j.veredicto == Veredicto::Respalda {
            let citas = c.cada_uno(&t, citas).await?;
            frases.push(buena(&t, citas));
            continue;
        }
        // con el texto de varios delante el juez puede dudar de lo que uno de ellos dice al pie de la letra
        let solos = if citas.len() > 1 { c.solos(&t, &citas).await? } else { BTreeSet::new() };
        if !solos.is_empty() {
            frases.push(buena(&t, solos));
            continue;
        }
        let f = Frase { texto: con_citas(&t, &citas), citas: citas.iter().copied().collect(), estado: j.veredicto.id().into(), motivo: j.motivo, quitada: true, ..Default::default() };
        // de un solo artículo ya se comprobó una frase que contesta a la pregunta; de varios, se busca lo que sí dicen
        let mut otra = citas.iter().next().filter(|_| citas.len() == 1).map(|&n| &v[n - 1]).filter(|a| !a.dice.is_empty()).map(suya);
        if otra.is_none() {
            if let Some(nueva) = preguntar::corregir(ia, &c.texto(&citas), &t).await? {
                let citas = c.los_que_la_dicen(&nueva, citas).await?;
                if c.juicio(&nueva, &citas).await?.veredicto == Veredicto::Respalda {
                    let citas = c.cada_uno(&nueva, citas).await?;
                    otra = Some(buena(&nueva, citas));
                }
            }
        }
        match otra {
            Some(o) if !repetida(&o, &frases) => frases.push(Frase { antes: Some(f.texto), ..o }),
            _ => frases.push(f),
        }
    }
    completar(&mut frases, v);
    preguntar::sin_repetir(&mut frases, true);
    con_nombre(&mut frases, v, pregunta, idioma);
    primera_mano(&mut frases, v, idioma);
    Ok(frases)
}

/// Con pocos artículos: en qué coinciden y en qué se oponen, preguntándoselo a cada uno, y después lo que dice cada uno, con su nombre y sus
/// cifras. Todo sale de frases que el juez ya confirmó al leerlos.
pub(super) async fn de_uno_en_uno(ia: &Ia, pregunta: &str, idioma: &'static str, v: &[Aporte]) -> Result<Vec<Frase>, String> {
    let sabidos: Vec<Sabido> = v.iter().map(|a| Sabido { dicho: if a.dice.is_empty() { a.literales() } else { a.dice.clone() }, texto: a.texto() }).collect();
    let mut frases = coinciden(ia, idioma, &sabidos).await?;
    let hallazgos: Vec<Hallazgo> = v.iter().map(|a| Hallazgo { doc: a.doc_id, valor: if a.dice.is_empty() { a.literales() } else { a.dice.clone() }, cita: String::new() }).collect();
    frases.extend(se_oponen(ia, idioma, &hallazgos, PAREJAS).await?);
    if let Some(u) = frases.last_mut() {
        u.corte = true;
    }
    frases.append(&mut de_cada_uno(v, pregunta, idioma));
    primera_mano(&mut frases, v, idioma);
    Ok(frases)
}

/// Solo lo que dice cada uno, sin buscar en qué coinciden.
pub(super) fn lo_de_cada_uno(v: &[Aporte], pregunta: &str, idioma: &'static str) -> Vec<Frase> {
    let mut frases = de_cada_uno(v, pregunta, idioma);
    primera_mano(&mut frases, v, idioma);
    frases
}

fn de_cada_uno(v: &[Aporte], pregunta: &str, idioma: &str) -> Vec<Frase> {
    let mut suyas: Vec<Frase> = vec![];
    for a in v {
        match a.dichos.iter().filter(|d| !d.literal).collect::<Vec<_>>().as_slice() {
            [] if a.dice.is_empty() => suyas.extend(a.frases.iter().take(1).map(|f| dicha(a.n, &partes::literal(idioma, &f.texto)))),
            [] | [_] => suyas.push(suya(a)),
            varios => suyas.extend(distintos(varios).into_iter().map(|d| de_un_dicho(a, d, &d.texto))),
        }
    }
    preguntar::sin_repetir(&mut suyas, true);
    nombrar(&mut suyas, v, pregunta, idioma, true);
    suyas
}

/// Leído para dos partes de la pregunta, un artículo cuenta dos veces lo mismo: queda la que trae más cifras.
fn distintos<'a>(dichos: &[&'a Dicho]) -> Vec<&'a Dicho> {
    let mut orden: Vec<usize> = (0..dichos.len()).collect();
    orden.sort_by_key(|&i| std::cmp::Reverse(preguntar::cuantas_medidas(&dichos[i].texto)));
    let mut quedan: Vec<usize> = vec![];
    for i in orden {
        if !quedan.iter().any(|&j| preguntar::mismo_dato(&dichos[i].texto, &dichos[j].texto) || preguntar::mismas_cifras(&dichos[i].texto, &dichos[j].texto)) {
            quedan.push(i);
        }
    }
    quedan.sort();
    quedan.into_iter().map(|i| dichos[i]).collect()
}

/// «Hill et al. (2024)», para decirlo dentro de una frase.
fn narrada(cita: &str, idioma: &str) -> Option<String> {
    let (quien, anio) = cita.rsplit_once(", ")?;
    let y = match idioma { "en" => " and ", "pt" => " e ", _ => " y " };
    (!quien.starts_with(['“', '"', '«'])).then(|| format!("{} ({anio})", quien.replace(" & ", y)))
}

/// Lo que dice un solo artículo lleva su nombre: «Un estudio encontró…» obliga a buscar cuál, y si la pregunta compara a dos, no se sabe quién
/// dice qué.
fn con_nombre(frases: &mut [Frase], v: &[Aporte], pregunta: &str, idioma: &str) {
    nombrar(frases, v, pregunta, idioma, !preguntar::tema::firmantes(pregunta).is_empty());
}

/// `todas`: también las que no empiezan por «Un estudio».
fn nombrar(frases: &mut [Frase], v: &[Aporte], pregunta: &str, idioma: &str, todas: bool) {
    const UNO: [(&str, &str); 4] = [("Un estudio ", "El estudio de "), ("Un artículo ", "El artículo de "), ("One study ", "The study by "), ("Um estudo ", "O estudo de ")];
    let mut antes = 0;
    // «The study found that social exclusion…»: escrita con minúscula en el artículo, no es un nombre propio
    let en_medio = |t: &str, a: &Aporte| preguntar::segunda::en_medio(t, &format!("{pregunta} {} {}", a.dice, a.literales()));
    for f in frases.iter_mut().filter(|f| !f.quitada) {
        let seguida = f.citas.len() == 1 && f.citas[0] == antes;
        antes = if f.citas.len() == 1 { f.citas[0] } else { 0 };
        if antes == 0 {
            continue;
        }
        let Some(a) = v.iter().find(|a| a.n == f.citas[0]) else { continue };
        let Some(quien) = narrada(&a.cita, idioma) else { continue };
        if f.texto.contains(quien.split([' ', ',']).next().unwrap_or("")) {
            continue;
        }
        if let Some((uno, de)) = UNO.iter().find(|x| f.texto.starts_with(x.0)) {
            f.texto = format!("{de}{quien} {}", &f.texto[uno.len()..]);
        } else if todas && seguida {
            let mismo = match idioma { "en" => "In the same study", "pt" => "No mesmo estudo", _ => "En ese mismo estudio" };
            f.texto = format!("{mismo}, {}", en_medio(&f.texto, a));
        } else if todas {
            let segun = match idioma { "en" => "According to", "pt" => "Segundo", _ => "Según" };
            // «Según Soler et al. (2025): «se encontraron dos factores…»»
            f.texto = match f.texto.strip_prefix(partes::al_pie_de_la_letra(idioma)) {
                Some(suyas) => format!("{segun} {quien}: {suyas}"),
                None => format!("{segun} {quien}, {}", en_medio(&f.texto, a)),
            };
        }
    }
}

fn buena(t: &str, citas: BTreeSet<usize>) -> Frase {
    Frase { texto: con_citas(t, &citas), citas: citas.into_iter().collect(), estado: Veredicto::Respalda.id().into(), ..Default::default() }
}

struct Comprobar<'a> {
    ia: &'a Ia,
    v: &'a [Aporte],
    dicen: &'a [String],
}

impl Comprobar<'_> {
    fn texto(&self, citas: &BTreeSet<usize>) -> String {
        citas.iter().map(|&n| self.dicen[n - 1].as_str()).collect::<Vec<_>>().join("\n")
    }

    async fn juicio(&self, t: &str, citas: &BTreeSet<usize>) -> Result<juez::Juicio, String> {
        juez::con_apoyo(self.ia, t, &[self.texto(citas).as_str().into()], 0, String::new()).await
    }

    /// De los artículos citados, los que tratan de la frase; todos si no se distingue ninguno (el juez decide con todos delante).
    async fn los_que_la_dicen(&self, t: &str, citas: BTreeSet<usize>) -> Result<BTreeSet<usize>, String> {
        if citas.len() < 2 {
            return Ok(citas);
        }
        let orden: Vec<usize> = citas.iter().copied().collect();
        let lineas: Vec<String> = orden.iter().map(|&n| format!("«{}»: {}", self.v[n - 1].titulo.chars().take(160).collect::<String>(), self.dicen[n - 1])).collect();
        let (si, _) = evidencia::cuales(self.ia, t, &lineas).await?;
        Ok(if si.is_empty() { citas } else { si.into_iter().map(|i| orden[i]).collect() })
    }

    /// Una frase cierta con todos delante puede no decirla cada uno: se quedan los que la dicen por sí solos.
    async fn cada_uno(&self, t: &str, citas: BTreeSet<usize>) -> Result<BTreeSet<usize>, String> {
        if citas.len() < 2 {
            return Ok(citas);
        }
        let solos = self.solos(t, &citas).await?;
        // si ninguno la dice entero, es que la dicen entre varios
        Ok(if solos.is_empty() { citas } else { solos })
    }

    async fn solos(&self, t: &str, citas: &BTreeSet<usize>) -> Result<BTreeSet<usize>, String> {
        let mut solos = BTreeSet::new();
        for &n in citas {
            if self.juicio(t, &BTreeSet::from([n])).await?.veredicto == Veredicto::Respalda {
                solos.insert(n);
            }
        }
        Ok(solos)
    }
}

/// ¿Dice lo mismo que otra que ya está, y de los mismos artículos?
fn repetida(f: &Frase, otras: &[Frase]) -> bool {
    let palabras = |f: &Frase| super::trozos(&preguntar::sin_citas(&f.texto));
    let a = palabras(f);
    otras.iter().filter(|o| !o.quitada && f.citas.iter().all(|c| o.citas.contains(c))).any(|o| {
        let b = palabras(o);
        a.intersection(&b).count() * 10 >= a.len().min(b.len()) * 6
    })
}

/// Lo que dicen los más cercanos a la pregunta, y los de las frases retiradas, que no salieron en ninguna otra; sin alargar el resumen
/// más de la cuenta.
fn completar(frases: &mut Vec<Frase>, v: &[Aporte]) {
    let citados: BTreeSet<usize> = frases.iter().filter(|f| !f.quitada).flat_map(|f| f.citas.iter().copied()).collect();
    let caben = MAXIMO.saturating_sub(frases.iter().filter(|f| !f.quitada).count());
    let retirados: BTreeSet<usize> = frases.iter().filter(|f| f.quitada).flat_map(|f| f.citas.iter().copied()).collect();
    let faltan: Vec<Frase> = v.iter().enumerate().filter(|(i, a)| *i < PRIMEROS || retirados.contains(&a.n)).map(|(_, a)| a).filter(|a| !a.dice.is_empty() && !citados.contains(&a.n)).take(caben).map(suya).collect();
    frases.extend(faltan);
}

/// Una frase la sostienen los artículos que lo encontraron, no los que cuentan en su introducción lo que encontraron otros. Si solo
/// hay de estos, se dice: antes de citarla hay que ir al original.
fn primera_mano(frases: &mut [Frase], v: &[Aporte], idioma: &str) {
    let de_otros = |n: &usize| v.iter().find(|a| a.n == *n).is_some_and(|a| !a.frases.is_empty() && a.frases.iter().all(|f| f.segunda_mano));
    for f in frases.iter_mut().filter(|f| !f.quitada) {
        let propias: BTreeSet<usize> = f.citas.iter().copied().filter(|n| !de_otros(n)).collect();
        if propias.len() == f.citas.len() {
            continue;
        }
        if propias.is_empty() {
            let aviso = match idioma { "en" => "citing other studies", "pt" => "citando outros estudos", _ => "citando otros estudios" };
            f.texto = format!("{} ({aviso}).", f.texto.trim_end_matches('.'));
        } else {
            f.texto = con_citas(&f.texto, &propias);
            f.citas = propias.into_iter().collect();
        }
    }
}

/// Lo que dice un artículo, como frase del resumen: sin el «El estudio encontró que» del principio.
pub(super) fn suya(a: &Aporte) -> Frase {
    match a.dichos.first() {
        Some(d) => de_un_dicho(a, d, &a.dice),
        None => dicha(a.n, &a.dice),
    }
}

/// Con su sitio: leído para dos partes de la pregunta, la cita de la segunda abría el pasaje de la primera.
pub(super) fn de_un_dicho(a: &Aporte, d: &Dicho, texto: &str) -> Frase {
    let otro = d.pasaje.as_ref().filter(|p| a.pasaje.as_ref().is_none_or(|x| x.id != p.id));
    let lugar = otro.map(|p| preguntar::Lugar { fuente: a.n, pasaje_id: p.id, pagina: p.pagina_de(&d.apoyo).or(p.pagina), seccion: p.seccion.clone(), texto: p.texto.clone() });
    let apoyo = (!d.apoyo.is_empty()).then(|| preguntar::Apoyo { fuente: a.n, texto: d.apoyo.clone() });
    Frase { apoyo, lugar, ..dicha(a.n, texto) }
}

pub(super) fn dicha(n: usize, dice: &str) -> Frase {
    static RE: std::sync::OnceLock<regex::Regex> = std::sync::OnceLock::new();
    let re = RE.get_or_init(|| regex::Regex::new(r"(?i)^(?:(?:el|este) (?:estudio|artículo|trabajo)|los autores|(?:the|this) (?:study|article|paper)|o (?:estudo|artigo)) (?:encontr(?:ó|aron|ou)|mostró|halló|hallaron|concluye|señala|indica|found|showed|shows|reports?|concluded|mostrou) (?:que|that) ").unwrap());
    let corta = re.replace(dice, "");
    // «Según Pérez (2024), en nuestra muestra…» parece la de quien lee
    let corta = [("n our sample", "n their sample"), ("n our study", "n that study"), ("n nuestra muestra", "n su muestra"), ("n nuestro estudio", "n ese estudio"), ("m nossa amostra", "m sua amostra")].iter().fold(corta.into_owned(), |t, (a, b)| if t.contains('«') || t.contains('“') { t } else { t.replace(a, b) });
    let mut letras = corta.chars();
    let texto = letras.next().map(|c| c.to_uppercase().collect::<String>() + letras.as_str()).unwrap_or_default();
    Frase { texto: con_citas(&texto, &BTreeSet::from([n])), citas: vec![n], estado: Veredicto::Respalda.id().into(), ..Default::default() }
}

#[cfg(test)]
mod pruebas {
    use super::*;

    #[test]
    fn solo_frases_con_articulos_que_existen_y_sin_repetir() {
        let r = json!({"frases": [
            {"articulos": [4, 1, 9], "frase": "El propósito se asocia con menor mortalidad [1]."},
            {"articulos": [9], "frase": "De un artículo que no existe."},
            {"articulos": [2], "frase": "El propósito se asocia con menor mortalidad."},
            {"articulos": [2], "frase": "Predice menos carga alostática"}]});
        let v = propuestas(&r, 4);
        assert_eq!(v.iter().map(|(t, c)| con_citas(t, c)).collect::<Vec<_>>(), ["El propósito se asocia con menor mortalidad [1][4].", "Predice menos carga alostática [2]."]);
        assert!(propuestas(&Value::Null, 4).is_empty());
    }

    #[test]
    fn lo_encontrado_por_otros_no_se_cita_como_propio() {
        let a = |n: usize, otros: &[bool]| Aporte { n, frases: otros.iter().map(|x| super::super::Literal { segunda_mano: *x, ..Default::default() }).collect(), ..Default::default() };
        let v = [a(1, &[false]), a(2, &[true]), a(3, &[true, true]), a(4, &[true, false])];
        let f = |t: &str, c: &[usize]| Frase { texto: t.into(), citas: c.to_vec(), ..Default::default() };
        let mut x = vec![f("Protege la memoria [1][2][4].", &[1, 2, 4]), f("Baja el riesgo [2][3].", &[2, 3]), f("Atenúa la relación [1].", &[1])];
        primera_mano(&mut x, &v, "es");
        assert_eq!(x.iter().map(|f| f.texto.as_str()).collect::<Vec<_>>(), ["Protege la memoria [1][4].", "Baja el riesgo [2][3] (citando otros estudios).", "Atenúa la relación [1]."]);
        assert_eq!(x[0].citas, [1, 4]);
    }

    #[test]
    fn se_dice_que_estudio_lo_encontro() {
        let a = |n: usize, cita: &str| Aporte { n, cita: cita.into(), ..Default::default() };
        let v = [a(1, "Sias & Turtle, 2026"), a(2, "Hill et al., 2024"), a(3, "“Una obra sin…”, 2020")];
        let f = |t: &str, c: &[usize]| Frase { texto: t.into(), citas: c.to_vec(), ..Default::default() };
        let di = |t: &str, c: &[usize], q: &str, i: &str| { let mut x = [f(t, c)]; con_nombre(&mut x, &v, q, i); x[0].texto.clone() };
        assert_eq!(di("Un estudio encontró que baja [1].", &[1], "¿Qué se sabe?", "es"), "El estudio de Sias y Turtle (2026) encontró que baja [1].");
        assert_eq!(di("La relación se atenúa [1].", &[1], "¿En qué se diferencian Sias y Turtle (2026) y Hill et al. (2024)?", "es"), "Según Sias y Turtle (2026), la relación se atenúa [1].");
        assert_eq!(di("One study reports high reliability [2].", &[2], "What do papers report?", "en"), "The study by Hill et al. (2024) reports high reliability [2].");
        assert_eq!(di("Con las palabras del artículo: «Se hallaron dos factores.» [1].", &[1], "¿Qué ventajas encontraron Sias y Turtle (2026)?", "es"), "Según Sias y Turtle (2026): «Se hallaron dos factores.» [1].");
        for (t, c) in [("La relación se atenúa [1].", &[1][..]), ("Un estudio lo encontró [3].", &[3]), ("Un estudio y otro lo dicen [1][2].", &[1, 2])] {
            assert_eq!(di(t, c, "¿Qué se sabe?", "es"), t);
        }
    }

    #[test]
    fn un_estudio_no_dice_lo_mismo_dos_veces() {
        let (a, b, c) = (
            "El propósito en la vida medido a los 63 y 70 años se asoció con una menor probabilidad de demencia a los 80 años (aproximadamente un 20% de reducción por cada desviación estándar), mientras que el propósito medido a los 52 años no mostró asociación significativa con la demencia a los 80 años.",
            "El propósito en la vida medido a los 63 y 70 años se asoció con una menor probabilidad de demencia y mejor función cognitiva global a los 80 años, mientras que el propósito medido a los 52 años no mostró asociación significativa con la demencia a los 80 años.",
            "El propósito en la vida medido a los 52 años no se asoció con el riesgo de demencia a los 80, pero el propósito medido a los 63 y 70 años estuvo asociado con un 20% menor probabilidad de desarrollar demencia entre 8 y 17 años después.",
        );
        fn quedan<'a>(v: &[&'a str]) -> Vec<&'a str> {
            let dichos: Vec<Dicho> = v.iter().map(|t| Dicho { texto: t.to_string(), ..Default::default() }).collect();
            let son: Vec<String> = distintos(&dichos.iter().collect::<Vec<_>>()).into_iter().map(|d| d.texto.clone()).collect();
            v.iter().copied().filter(|t| son.iter().any(|s| s == t)).collect()
        }
        assert_eq!(quedan(&[b, a, c]), [a]);
        let (h, i) = (
            "En una cohorte de 13,765 participantes, aquellos con mayor PiL tuvieron un riesgo significativamente menor (HR = 0.72) para desarrollar deterioro cognitivo y una edad de aparición más tardía en comparación con aquellos con menor PiL, tras ajustar por género, edad basal, nivel educativo, puntuación promedio de síntomas depresivos, raza/etnia y el gen APOE E4.",
            "Los participantes con un propósito de vida más alto tenían un riesgo significativamente menor (HR = 0.72) y un inicio más tardío de deterioro cognitivo o demencia en comparación con aquellos con menor propósito, incluso después de ajustar por factores genéticos como el alelo APOE E4.",
        );
        assert_eq!(quedan(&[h, i]), [h], "la misma medida del mismo artículo");
        // las tres de una respuesta de verdad
        let (x, y, z) = (
            "El propósito en la vida medido a los 52 años no se relacionaba con la demencia a los 80, pero sí mostraba una asociación inversa (menor probabilidad de demencia) cuando se evaluaba a los 63 o 70 años.",
            "El propósito en la vida medido a los 52 años no se relacionaba con el deterioro cognitivo o demencia a los 80, pero sí mostraba una asociación inversa (menor riesgo de demencia) cuando se midió a los 63 y 70 años.",
            "El propósito en la vida medido a los 52 años no se relacionaba con la demencia a los 80, pero sí que un mayor propósito a los 63 o 70 años reducía aproximadamente un 20% la probabilidad de tener demencia a los 80.",
        );
        assert_eq!(quedan(&[x, y, z]), [z], "las tres edades son las mismas: con una basta");
        let (d, e) = ("El alfa de la escala de presencia de sentido fue de 0,86.", "El alfa de la escala de búsqueda de sentido fue de 0,87.");
        assert_eq!(quedan(&[d, e]), [d, e]);
        let v = [Aporte { n: 1, cita: "Hill et al., 2024".into(), dice: "The study found that social exclusion hurts. PIL scores fell.".into(), ..Default::default() }];
        for (t, sale) in [("Social exclusion hurts", "According to Hill et al. (2024), social exclusion hurts [1]."), ("PIL scores fell", "According to Hill et al. (2024), PIL scores fell [1].")] {
            let mut x = [dicha(1, t)];
            nombrar(&mut x, &v, "What do studies find?", "en", true);
            assert_eq!(x[0].texto, sale);
        }
        let mut x = [dicha(1, d), dicha(1, e)];
        nombrar(&mut x, &v, "¿Qué fiabilidad tiene?", "es", true);
        assert_eq!(x[1].texto, "En ese mismo estudio, el alfa de la escala de búsqueda de sentido fue de 0,87 [1].");
    }

    #[test]
    fn los_mas_cercanos_no_faltan() {
        let a = |n: usize, dice: &str| Aporte { n, doc_id: n as i64, cita: String::new(), titulo: String::new(), doi: String::new(), dice: dice.into(), frases: vec![], ..Default::default() };
        let v = [a(1, "El estudio encontró que la relación se atenúa."), a(2, ""), a(3, "Predice menos carga."), a(4, "The study found that purpose predicts it"), a(5, "Otra cosa.")];
        assert_eq!(suya(&a(2, "El estudio utilizó tres ítems.")).texto, "Un estudio utilizó tres ítems [2].");
        let mut frases = vec![Frase { texto: "Una quitada [1].".into(), citas: vec![1], quitada: true, ..Default::default() }, Frase { texto: "Predice menos carga [3].".into(), citas: vec![3], ..Default::default() }];
        completar(&mut frases, &v);
        // ni el que no se pudo confirmar, ni el que ya salió, ni los lejanos
        assert_eq!(frases[2..].iter().map(|f| f.texto.as_str()).collect::<Vec<_>>(), ["La relación se atenúa [1].", "Purpose predicts it [4]."]);
        // pero sí el lejano que iba en una frase retirada: no se pierde con ella
        let mut frases = vec![Frase { texto: "Reduce la depresión [3][5].".into(), citas: vec![3, 5], quitada: true, ..Default::default() }];
        completar(&mut frases, &v);
        assert_eq!(frases[1..].iter().map(|f| f.citas[0]).collect::<Vec<_>>(), [1, 3, 4, 5]);
        let mut largas: Vec<Frase> = (0..MAXIMO).map(|_| Frase { citas: vec![9], ..Default::default() }).collect();
        completar(&mut largas, &v);
        assert_eq!(largas.len(), MAXIMO);
    }
}
