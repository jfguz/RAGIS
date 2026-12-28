//! La respuesta contesta una parte y dice que la otra no está («… y no se mencionan factores en los pasajes»). Esa parte se busca
//! otra vez, ya en los artículos que sí contestaron: suele estar en otra página o en su resumen.
use super::{citas, comprobar, frases, texto, Contexto, Frase};
use crate::biblioteca::Pasaje;
use crate::busqueda::{self, Encontrado};
use crate::estado::App;
use crate::ia::{Ia, SIN_FORMATO};
use crate::juez::{self, Pieza, Veredicto};
use crate::util::{externo, Res};
use regex::Regex;
use serde_json::json;
use std::sync::{Arc, OnceLock};

/// Pasajes que se vuelven a mirar de cada artículo.
const CUANTOS: usize = 6;

// Los campos van en orden alfabético porque el modelo los rellena en ese orden.
const RESTO: &str = "Alguien preguntó algo y solo se contestó una parte. Busca en los pasajes numerados lo que falta.
- a_falta: qué parte de la PREGUNTA no contesta la RESPUESTA, en pocas palabras.
- b_frase: una sola oración en IDIOMA que da justo eso, con las cifras tal como están en el pasaje, y acaba con el número de su pasaje entre corchetes: [1]. No repitas lo ya contestado. Vacía si ningún pasaje lo dice.";

/// ¿Dice la frase que los pasajes no traen algo? Aunque lo diga a la vez que otra cosa.
pub fn dice_que_falta(frase: &str) -> bool {
    static RE: OnceLock<Regex> = OnceLock::new();
    let re = RE.get_or_init(|| {
        Regex::new(
            r"\bno (se |lo |la |los |las )?(responde|menciona|contiene|incluye|proporciona|especifica|indica|detalla|explica|informa|aporta|dice|da|dan|consta|encuentr|encontr)|\bno (esta|estan|aparecen?|figuran?|vienen?) (\w+ )?(mencionad|especificad|indicad|detallad|descrit|explicad|dich|en )|\b(do|does|did|is|are|was|were) not (explicitly |directly |specifically )?(answer|mention|state|specify|specified|stated|mentioned|report|provide|contain|indicate|give|explain)|\bnao (se )?(responde|menciona|especifica|indica)",
        )
        .expect("patrón")
    });
    let n = texto::normalizar(frase);
    re.is_match(&n) && ["pasaje", "biblioteca", "fragmento", "texto proporcionado", "textos proporcionados", "passage", "library", "provided text", "excerpt", "trecho"].iter().any(|x| n.contains(x))
}

/// «El alfa fue de 0,71 [1] y no se mencionan factores en los pasajes.» son dos frases: una se comprueba y la otra solo avisa.
pub(super) fn separar(frase: &str) -> Option<(String, String)> {
    static RE: OnceLock<Regex> = OnceLock::new();
    let re = RE.get_or_init(|| Regex::new(r"\][,;]?\s+(?:y|e|pero|aunque|and|but|although|though|mas|embora)\s+").expect("patrón"));
    let mayuscula = |t: &str| {
        let mut c = t.chars();
        c.next().map(|x| x.to_uppercase().chain(c).collect::<String>())
    };
    if let Some(m) = re.find_iter(frase).last() {
        let (antes, despues) = (&frase[..m.start() + 1], &frase[m.end()..]);
        if dice_que_falta(despues) && !dice_que_falta(antes) && citas(despues).is_empty() {
            return Some((format!("{antes}."), mayuscula(despues)?));
        }
    }
    // «Se usó el método X, aunque no se especifica en los pasajes [2]»: lo primero lo afirma, y con cita: se comprueba como lo demás
    static SIN: OnceLock<Regex> = OnceLock::new();
    let m = SIN.get_or_init(|| Regex::new(r",\s+(?:aunque|pero|although|though|but|embora|mas)\s+").expect("patrón")).find_iter(frase).last()?;
    let (antes, despues) = (frase[..m.start()].trim(), &frase[m.end()..]);
    let (suyas, sus) = (citas(antes), citas(despues));
    if !dice_que_falta(despues) || dice_que_falta(antes) || !suyas.is_empty() || sus.is_empty() || antes.split_whitespace().count() < 4 {
        return None;
    }
    let marcas: String = sus.iter().map(|n| format!("[{n}]")).collect();
    let resto = format!("{}.", super::sin_citas(despues).trim().trim_end_matches('.').trim());
    Some((format!("{antes} {marcas}."), mayuscula(&resto)?))
}

/// «El método fue X. Este no se especifica en los pasajes.»: si X no se confirmó, el propio modelo reconoce que se lo inventó. Se
/// quita, y queda dicho que falta.
pub(super) fn quitar_lo_inventado(v: &mut [Frase], idioma: &str) {
    static RE: OnceLock<Regex> = OnceLock::new();
    let re = RE.get_or_init(|| Regex::new(r"^(est[aeo]s?|es[aeo]|ello|it|this|that|these|isto|isso)\b").expect("patrón"));
    for i in 1..v.len() {
        let suyo = v[i].estado == "aviso" && dice_que_falta(&v[i].texto) && re.is_match(&texto::normalizar(&v[i].texto));
        if suyo && !v[i - 1].quitada && !v[i - 1].citas.is_empty() && v[i - 1].estado != Veredicto::Respalda.id() {
            v[i - 1].quitada = true;
            v[i].texto = match idioma {
                "en" => "The passages do not state the rest of what you ask.",
                "pt" => "Os trechos não dizem o resto do que perguntas.",
                _ => "Los pasajes no dicen el resto de lo que preguntas.",
            }
            .into();
        }
    }
}

/// ¿Vuelve a contar lo ya dicho? Quitando las palabras de la pregunta, buena parte de lo que queda (dos quintos) ya estaba. Entonces no es lo
/// que faltaba, y el aviso de que falta se queda.
fn repite(nueva: &str, dicho: &str, pregunta: &str) -> bool {
    let de = |t: &str| -> std::collections::BTreeSet<String> { texto::terminos(&super::sin_citas(t)).into_iter().map(|w| w.chars().take(6).collect()).collect() };
    let (suyas, dichas, pedidas) = (de(nueva), de(dicho), de(pregunta));
    let propias: Vec<_> = suyas.difference(&pedidas).collect();
    propias.is_empty() || propias.iter().filter(|w| dichas.contains(**w)).count() * 5 >= propias.len() * 2
}

/// Los artículos que contestaron algo, como mucho dos.
fn que_contestaron(v: &[Frase], ctx: &Contexto) -> Vec<i64> {
    let mut docs = vec![];
    for f in v.iter().filter(|f| !f.quitada && f.estado == Veredicto::Respalda.id()) {
        for d in f.citas.iter().filter_map(|&c| ctx.fuentes.get(c.wrapping_sub(1))).map(|e| e.pasaje.doc_id) {
            if !docs.contains(&d) && docs.len() < 2 {
                docs.push(d);
            }
        }
    }
    docs
}

/// Busca lo que faltaba y, si está y se confirma, lo pone en el lugar del aviso. Sus pasajes se añaden a las fuentes.
pub async fn completar(app: &Arc<App>, ia: &Ia, pregunta: &str, ctx: &mut Contexto, v: &mut Vec<Frase>) -> Res<()> {
    quitar_lo_inventado(v, ctx.idioma);
    let falta = |f: &Frase| !f.quitada && f.estado != Veredicto::Respalda.id() && dice_que_falta(&f.texto);
    let docs = que_contestaron(v, ctx);
    // también si no da lo que se pide, aunque no lo reconozca
    let sin_dato = if v.iter().any(falta) { None } else { super::dato::sin_dar(pregunta, v, &ctx.fuentes.iter().map(|e| &e.pasaje).collect::<Vec<_>>()) };
    if docs.is_empty() || (sin_dato.is_none() && !v.iter().any(falta)) {
        return Ok(());
    }
    let mut ps: Vec<Pasaje> = busqueda::por_articulo(app, pregunta, docs, CUANTOS).await?.into_iter().flat_map(|a| a.pasajes).collect();
    // lo que ya se leyó de ellos también: a veces estaba delante
    let faltan: Vec<Pasaje> = ctx.fuentes.iter().map(|e| &e.pasaje).filter(|p| ps.iter().any(|x| x.doc_id == p.doc_id) && !ps.iter().any(|x| x.id == p.id)).cloned().collect();
    ps.extend(faltan);
    let obras: Vec<String> = ps.iter().map(|p| juez::obra(&p.titulo, &p.autores, p.anio)).collect();
    let mut m = String::from("Pasajes:\n\n");
    for (i, p) in ps.iter().enumerate() {
        m.push_str(&format!("[{}] {}\n{}\n\n", i + 1, obras[i], p.texto));
    }
    let dicho: Vec<&str> = v.iter().filter(|f| !f.quitada).map(|f| f.texto.as_str()).collect();
    m.push_str(&format!("PREGUNTA: {pregunta}\nRESPUESTA: {}", super::sin_citas(&dicho.join(" "))));
    let nombre = match ctx.idioma { "en" => "inglés (English)", "pt" => "portugués", _ => "español" };
    let forma = json!({"type": "object", "required": ["a_falta", "b_frase"], "properties": {"a_falta": {"type": "string"}, "b_frase": {"type": "string"}}});
    let r = match ia.json_con_forma(&RESTO.replace("IDIOMA", nombre), &m, 220, forma).await {
        Err(e) if e == SIN_FORMATO => return Ok(()),
        r => r.map_err(externo)?,
    };
    let piezas: Vec<Pieza> = ps.iter().zip(&obras).map(|(p, de)| Pieza { de, texto: &p.texto }).collect();
    let mut nuevas = frases(r["b_frase"].as_str().unwrap_or(""), ps.len());
    for f in &mut nuevas {
        comprobar(ia, f, &piezas).await.map_err(externo)?;
    }
    nuevas.retain(|f| !f.quitada && !f.citas.is_empty() && f.estado == Veredicto::Respalda.id() && !dice_que_falta(&f.texto) && match sin_dato {
        Some(p) => super::dato::lo_da(&f.texto, pregunta, p),
        None => !repite(&f.texto, &dicho.join(" "), pregunta),
    });
    if nuevas.is_empty() {
        return Ok(());
    }
    // cada pasaje citado toma su número entre las fuentes de la respuesta
    for f in &mut nuevas {
        let mut suyos = vec![];
        for &c in &f.citas {
            let p = &ps[c - 1];
            let n = ctx.fuentes.iter().position(|e| e.pasaje.id == p.id).unwrap_or_else(|| {
                ctx.fuentes.push(Encontrado { pasaje: p.clone(), puntuacion: 0.0, por_palabras: None, por_significado: None, fragmento: String::new() });
                ctx.obras.push(obras[c - 1].clone());
                ctx.fuentes.len() - 1
            });
            suyos.push((c, n + 1));
        }
        renumerar(f, &suyos);
    }
    // el dato que se pide va delante de lo demás
    let sitio = v.iter().position(falta).unwrap_or(0);
    v.retain(|f| !falta(f));
    let sitio = sitio.min(v.len());
    v.splice(sitio..sitio, nuevas);
    Ok(())
}

pub(super) fn renumerar(f: &mut Frase, suyos: &[(usize, usize)]) {
    let de = |c: usize| suyos.iter().find(|x| x.0 == c).map_or(c, |x| x.1);
    let marcas: String = f.citas.iter().map(|&c| format!("[{}]", de(c))).collect();
    f.texto = format!("{} {marcas}.", super::sin_citas(&f.texto).trim_end_matches(['.', ' ']));
    f.citas = f.citas.iter().map(|&c| de(c)).collect();
    if let Some(a) = &mut f.apoyo {
        a.fuente = de(a.fuente);
    }
}

#[cfg(test)]
mod pruebas {
    use super::*;

    #[test]
    fn repetir_no_es_contestar() {
        let q = "¿Con qué programas y qué método de extracción se hizo el análisis factorial exploratorio del PIL?";
        let dicho = "El análisis factorial exploratorio se realizó con los programas estadísticos JASP (0.18.3) y Jamovi [2].";
        assert!(repite("Los datos fueron procesados con los programas estadísticos abiertos JASP (0.18.3) y Jamovi [2].", dicho, q));
        assert!(!repite("El método de extracción fue máxima verosimilitud con rotación oblimin [4].", dicho, q));
        let q = "¿Qué alfa y cuántos factores tuvo la versión española de la escala de autocompetencia?";
        assert!(!repite("La versión española de la escala de autocompetencia mostró una estructura de cinco factores [7].", "La versión española de la escala de autocompetencia obtuvo un alfa de 0,71 [1].", q));
    }

    #[test]
    fn lo_que_falta_se_separa_de_lo_que_se_dice() {
        let (a, b) = separar("La escala tiene un alfa de 0,71 [1] y no se mencionan factores en los pasajes proporcionados.").unwrap();
        assert_eq!((a.as_str(), b.as_str()), ("La escala tiene un alfa de 0,71 [1].", "No se mencionan factores en los pasajes proporcionados."));
        assert!(separar("El alfa fue de 0,71 [1] y el omega de 0,75 [2].").is_none());
        // afirma algo y añade que no consta: lo que afirma se comprueba con su cita
        let (a, b) = separar("El método de extracción fue el valor propio principal, aunque este no se especifica explícitamente en los pasajes proporcionados [2].").unwrap();
        assert_eq!((a.as_str(), b.as_str()), ("El método de extracción fue el valor propio principal [2].", "Este no se especifica explícitamente en los pasajes proporcionados."));
        assert!(separar("La muestra fue de 304 personas, aunque solo 280 terminaron [2].").is_none());
        // lo que se dice del estudio, y no de los pasajes, se comprueba como todo lo demás
        assert!(separar("El programa redujo la ansiedad [1] pero no se menciona en las guías clínicas.").is_none());
        for t in ["The provided passages do not state the median follow-up; they only mention biennial assessments [4].", "El pasaje no explica por qué ocurre [5].", "Este dato no se especifica explícitamente en el texto proporcionado [2]."] {
            assert!(dice_que_falta(t), "{t}");
        }
        for t in ["El estudio no indica efectos adversos [1].", "La biblioteca escolar mejoró la lectura [2]."] {
            assert!(!dice_que_falta(t), "{t}");
        }
    }

    #[test]
    fn lo_que_el_modelo_reconoce_no_haber_leido_se_quita() {
        let mut v = frases("Se hizo con JASP [2]. El método de extracción fue la componente principal, aunque este no está explícitamente mencionado en el texto proporcionado [2].", 3);
        assert_eq!(v.iter().map(|f| f.estado.as_str()).collect::<Vec<_>>(), ["sin_comprobar", "sin_comprobar", "aviso"]);
        v[0].estado = "respalda".into();
        let mut cierta = v.clone();
        cierta[1].estado = "respalda".into();
        quitar_lo_inventado(&mut cierta, "es");
        assert!(!cierta[1].quitada, "si se confirmó, se queda");
        v[1].estado = "no_consta".into();
        quitar_lo_inventado(&mut v, "es");
        assert!(!v[0].quitada && v[1].quitada);
        assert!(dice_que_falta(&v[2].texto) && v[2].texto.starts_with("Los pasajes no dicen"));
    }

    #[test]
    fn las_citas_toman_su_numero() {
        let mut f = Frase { texto: "Tuvo cinco factores [2][3].".into(), citas: vec![2, 3], apoyo: Some(super::super::Apoyo { fuente: 3, texto: "x".into() }), ..Default::default() };
        renumerar(&mut f, &[(2, 7), (3, 1)]);
        assert_eq!((f.texto.as_str(), f.citas.clone(), f.apoyo.unwrap().fuente), ("Tuvo cinco factores [7][1].", vec![7, 1], 1));
    }
}
