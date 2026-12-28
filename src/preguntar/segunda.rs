//! Lo último antes de dar la respuesta. Si se abstuvo, una segunda lectura: el modelo dice «los pasajes no responden» también
//! cuando sí hablan del tema pero no como la pregunta lo da por hecho («¿por qué previene…?», «¿causa…?»). Si alguno de los
//! artículos cercanos trata de todo lo que nombra la pregunta, se cuenta lo que de verdad dicen y qué es lo que no dicen; si
//! ninguno, qué falta. Y si dio una cifra, que sea la que se pide.
use super::{ajena, cifra, consigo, del_total, es_aviso, exige_recorrer, factores, lista, frases, negativa, palabras, premisa, pulir, resto, tema, traducir, Contexto, Frase};
use crate::biblioteca::Pasaje;
use crate::estado::App;
use crate::ia::{Ia, SIN_FORMATO};
use crate::juez::{self, Veredicto};
use crate::texto;
use crate::util::{externo, Res};
use regex::Regex;
use serde_json::json;
use std::sync::{Arc, OnceLock};

// Los campos van en orden alfabético porque el modelo los rellena en ese orden.
const LEER: &str = "Los pasajes numerados tratan de lo que se pregunta, aunque quizá no como la pregunta lo da por hecho. Usa SOLO lo que dicen.
- a_supone: lo que la pregunta da por cierto o quiere confirmar (que una cosa causa, previene o mejora otra, que algo pasó), como una afirmación completa en IDIOMA, con las palabras de la pregunta y sin nombrar autores. Vacío si solo pide un dato.
- b_dicen: de una a tres frases en IDIOMA. Cada una cuenta un solo hallazgo de los pasajes sobre eso y acaba con el número de su pasaje entre corchetes: [1] o [2][3]. Cada cifra tiene que estar en el pasaje que citas. No digas que algo causa, mejora o previene si el pasaje solo habla de asociación, y no comentes lo que no demuestran.
- c_contesta: true si b_dicen da justo lo que se pregunta; false si solo habla de algo cercano.";

/// Todo lo que va detrás de comprobar cada frase.
pub async fn terminar(app: &Arc<App>, ia: &Ia, pregunta: &str, ctx: &mut Contexto, v: &mut Vec<Frase>) -> Res<()> {
    let abstencion = se_abstuvo(v);
    if !abstencion {
        resto::completar(app, ia, pregunta, ctx, v).await?;
    }
    let confirmada = |v: &[Frase]| v.iter().any(|f| !f.quitada && f.estado == Veredicto::Respalda.id());
    let nada = !confirmada(v);
    rematar(app, ia, pregunta, ctx, v).await.map_err(externo)?;
    // lo de la segunda lectura también puede ser cierto y no dar el dato
    if nada && !abstencion && confirmada(v) {
        resto::completar(app, ia, pregunta, ctx, v).await?;
    }
    ajena::mirar(app, ia, pregunta, ctx, v).await?;
    if !abstencion {
        premisa::avisar(ia, pregunta, ctx, v).await.map_err(externo)?;
    }
    factores::mirar(app, ia, pregunta, ctx, v).await?;
    lista::mirar(ia, pregunta, ctx, v).await.map_err(externo)?;
    sin_nada_detras(v, ctx.idioma);
    pulir::pulir(v, pregunta, ctx.idioma);
    traducir::al_idioma(ia, ctx, v).await.map_err(externo)?;
    del_total::aclarar(ctx, v);
    consigo::avisar(app, ctx, v).await
}

async fn rematar(app: &Arc<App>, ia: &Ia, pregunta: &str, ctx: &Contexto, v: &mut Vec<Frase>) -> Result<(), String> {
    if se_abstuvo(v) {
        *v = leer(app, ia, pregunta, ctx, &[], false).await?;
        return Ok(());
    }
    // nada de lo que dijo se pudo confirmar: se lee otra vez, y solo se cambia por algo confirmado
    if !v.iter().any(|f| !f.quitada && f.estado == Veredicto::Respalda.id()) {
        let nuevas = leer(app, ia, pregunta, ctx, v, false).await?;
        if nuevas.iter().any(|f| f.estado == Veredicto::Respalda.id()) {
            *v = nuevas;
        }
    }
    // «… se asoció con menos riesgo [1]. Los pasajes no responden esto.»: si algo contestó, lo segundo sobra
    let base = texto::normalizar(negativa(ctx.idioma));
    if v.iter().any(|f| !f.quitada && !f.citas.is_empty()) {
        v.retain(|f| f.estado != "aviso" || texto::normalizar(&f.texto).trim() != base.trim());
    }
    if exige_recorrer(pregunta) {
        contar_no_basta(v);
    }
    cifra::la_que_se_pide(ia, pregunta, ctx.idioma, v, &ctx.piezas()).await?;
    Ok(())
}

/// Todo lo que dice va sin cita, y al buscársela no se halló en las fuentes nada que lo diga. Así salió, muy seguro, lo contrario de lo que
/// concluía un artículo. No se enseña como respuesta.
fn sin_nada_detras(v: &mut Vec<Frase>, idioma: &str) {
    if v.iter().any(|f| !f.quitada && !f.citas.is_empty()) || !v.iter().any(|f| !f.quitada && f.estado == "sin_cita") {
        return;
    }
    v.iter_mut().filter(|f| f.estado == "sin_cita").for_each(|f| f.quitada = true);
    if !v.iter().any(|f| !f.quitada && f.estado == "aviso") {
        v.extend(explicada(idioma, &[]));
    }
}

/// ¿Se abstuvo del todo, o se quitó todo lo que dijo?
fn se_abstuvo(v: &[Frase]) -> bool {
    v.iter().all(|f| f.quitada || f.estado == "aviso") && v.iter().any(|f| f.quitada || es_aviso(&texto::normalizar(&f.texto)))
}

/// «Tres artículos de tu biblioteca usan el PIL»: con seis pasajes delante no se puede saber.
fn contar_no_basta(v: &mut [Frase]) {
    static RE: OnceLock<Regex> = OnceLock::new();
    let re = RE.get_or_init(|| Regex::new(r"\b(\d+|un|una|uno|dos|tres|cuatro|cinco|seis|siete|ocho|nueve|diez|one|two|three|four|five|six|seven|eight|nine|ten|dois|duas) (de los |de las |of the )?(\w+ )?(articulos?|estudios?|trabajos?|documentos?|investigaciones|articles?|stud(y|ies)|papers?|documents?|artigos?|estudos?)\b").expect("patrón"));
    for f in v.iter_mut().filter(|f| f.estado == Veredicto::Respalda.id() && re.is_match(&texto::normalizar(&f.texto))) {
        f.estado = Veredicto::NoConsta.id().into();
        f.motivo = "Solo se leyeron los pasajes más cercanos: para contar en toda la biblioteca hace falta una matriz.".into();
    }
}

/// Si la pregunta nombra a quien firma alguna de las obras encontradas, solo cuentan esas: lo de otros no es lo suyo.
fn nombradas(pregunta: &str, obras: &[String]) -> Vec<bool> {
    let en_pregunta: Vec<String> = pregunta.split(|c: char| !c.is_alphanumeric()).skip(1).filter(|w| w.chars().count() >= 4 && w.starts_with(char::is_uppercase)).map(texto::normalizar).collect();
    let v: Vec<bool> = obras
        .iter()
        .map(|o| o.rsplit_once('»').is_some_and(|(_, firma)| texto::normalizar(firma).split(|c: char| !c.is_alphanumeric()).any(|w| w.chars().count() >= 4 && en_pregunta.iter().any(|p| p == w))))
        .collect();
    if v.contains(&true) { v } else { vec![true; obras.len()] }
}

/// `primera`: lo que dijo la primera lectura, si no se abstuvo.
pub(super) async fn leer(app: &Arc<App>, ia: &Ia, pregunta: &str, ctx: &Contexto, primera: &[Frase], del_tema: bool) -> Result<Vec<Frase>, String> {
    let suyas = nombradas(pregunta, &ctx.obras);
    let mut docs: Vec<i64> = vec![];
    for (i, e) in ctx.fuentes.iter().enumerate() {
        if suyas[i] && !docs.contains(&e.pasaje.doc_id) {
            docs.push(e.pasaje.doc_id);
        }
    }
    let (mut tratan, mut faltan): (Vec<i64>, Vec<Vec<String>>) = (vec![], vec![]);
    let mut nombres = palabras::Nombres::default();
    for &d in &docs {
        let i: Vec<usize> = (0..ctx.fuentes.len()).filter(|&i| ctx.fuentes[i].pasaje.doc_id == d).collect();
        let t: String = i.iter().map(|&i| ctx.fuentes[i].pasaje.texto.as_str()).collect::<Vec<_>>().join("\n").chars().take(3000).collect();
        // si ya contestó una vez, trata del tema
        let falta = if del_tema { vec![] } else { tema::falta(ia, pregunta, &format!("{}\n{t}", ctx.obras[i[0]])).await? };
        // antes de decir que no habla de algo, se busca también con las palabras de su idioma
        let mut dichos = vec![];
        for x in &falta {
            dichos.push(nombres.de(ia, x).await?.to_vec());
        }
        let suyos: Vec<Pasaje> = i.iter().map(|&i| ctx.fuentes[i].pasaje.clone()).collect();
        // «tres oleadas» puede no estar en los pasajes leídos y sí en el resumen, o más de una vez en el resto del artículo
        let entero = if falta.is_empty() { vec![] } else { app.bd(move |c| Ok(crate::biblioteca::pasajes_de(c, d)?)).await.map_err(|e| e.1)? };
        let resumen: Vec<Pasaje> = entero.iter().filter(|p| p.seccion == "Resumen").cloned().collect();
        if falta.is_empty() || !palabras::que_lo_nombran(&suyos, &dichos, 1, 1).is_empty() || !palabras::que_lo_nombran(&entero, &dichos, 2, 1).is_empty() || !palabras::que_lo_nombran(&resumen, &dichos, 1, 1).is_empty() {
            tratan.push(d);
        } else {
            faltan.push(falta);
        }
    }
    faltan.sort_by_key(Vec::len);
    let falta = if tratan.is_empty() { faltan.into_iter().next().unwrap_or_default() } else { vec![] };
    if tratan.is_empty() {
        // si pregunta por lo que dijo alguien y esa obra está aquí, se le puede decir que no lo dijo, y qué dijo
        if !suyas.contains(&false) {
            return Ok(explicada(ctx.idioma, &falta));
        }
        tratan = docs;
    }
    // los números son los de siempre: la interfaz ya enseña las fuentes
    let mut m = String::from("Pasajes de la biblioteca:\n\n");
    let leidos: Vec<usize> = (0..ctx.fuentes.len()).filter(|&i| suyas[i] && tratan.contains(&ctx.fuentes[i].pasaje.doc_id)).collect();
    for &i in &leidos {
        m.push_str(&format!("[{}] {}\n{}\n\n", i + 1, ctx.obras[i], ctx.fuentes[i].pasaje.texto));
    }
    m.push_str(&format!("Pregunta: {pregunta}"));
    let nombre = match ctx.idioma { "en" => "inglés (English)", "pt" => "portugués", _ => "español" };
    let forma = json!({"type": "object", "required": ["a_supone", "b_dicen", "c_contesta"], "properties": {"a_supone": {"type": "string"}, "b_dicen": {"type": "array", "items": {"type": "string"}, "minItems": 1, "maxItems": 3}, "c_contesta": {"type": "boolean"}}});
    let r = match ia.json_con_forma(&LEER.replace("IDIOMA", nombre), &m, 420, forma).await {
        Err(e) if e == SIN_FORMATO => return Ok(explicada(ctx.idioma, &falta)),
        r => r?,
    };
    let piezas = ctx.piezas();
    let mut v: Vec<Frase> = r["b_dicen"].as_array().into_iter().flatten().filter_map(|x| x.as_str()).flat_map(|x| frases(&de_corrido(x), ctx.fuentes.len())).filter(|f| super::sin_citas(&f.texto).chars().any(char::is_alphabetic)).collect();
    for f in &mut v {
        super::comprobar(ia, f, &piezas).await?;
    }
    // aquí solo vale lo confirmado, o la misma cifra que ya dio la primera lectura: esa se queda con su duda
    let mut suelta = false;
    v.retain(|f| {
        let queda = !f.quitada && (f.estado == Veredicto::Respalda.id() || repite(f, primera)) && !(suelta && se_apoya_en_la_anterior(&f.texto));
        suelta = !queda;
        queda
    });
    // si está escrito en la pregunta, tal cual: el modelo lo adorna
    let suyo = || r["a_supone"].as_str().unwrap_or("").trim().trim_matches(['.', '«', '»', '"', '¿', '?', ' ']).to_string();
    let supone = premisa::escrita(pregunta).unwrap_or_else(suyo);
    // que ninguno lo dice se comprueba igual que lo demás: preguntándoselo al juez pasaje a pasaje
    let mut lo_dicen = pide_dato(pregunta) || supone.chars().count() < 12 || !tema::sale_de(&supone, pregunta);
    for &i in leidos.iter().take(premisa::CUANTOS) {
        lo_dicen = lo_dicen || juez::juzgar(ia, &supone, &piezas[i..=i]).await?.veredicto == Veredicto::Respalda;
    }
    if !v.is_empty() && !lo_dicen {
        // si una frase confirmada ya dice que no, esa es la respuesta: va la primera y el aviso sobra
        match v.iter().position(|f| f.estado == Veredicto::Respalda.id() && lo_niega(&f.texto, &supone)) {
            Some(i) => v[..=i].rotate_right(1),
            None => v.insert(0, no_dicen(ctx.idioma, &supone, pregunta)),
        }
        return Ok(v);
    }
    Ok(if v.is_empty() || r["c_contesta"] != true { explicada(ctx.idioma, &falta) } else { v })
}

/// «… de los participantes... (n = 18.923) [2]»: los puntos suspensivos con los que el modelo salta algo no acaban la frase.
fn de_corrido(t: &str) -> String {
    static RE: OnceLock<Regex> = OnceLock::new();
    RE.get_or_init(|| Regex::new(r"\s*(?:\.{3,}|…)\s*([(\[\p{Ll}\d])").expect("patrón")).replace_all(t, " $1").into_owned()
}

/// «Los cambios en la esperanza no predijeron el crecimiento» contesta a «¿predijeron los cambios en la esperanza el crecimiento?».
/// Tiene que negarlo sin peros y nombrar casi todo lo que se da por hecho. Si se pregunta por una causa y la frase habla de
/// asociación, no contesta: el aviso se queda.
fn lo_niega(frase: &str, supone: &str) -> bool {
    static RE: OnceLock<Regex> = OnceLock::new();
    let re = RE.get_or_init(|| Regex::new(r"\b(no|not|nao|ni|tampoco|ningun[oa]?|neither|none)\b").expect("patrón"));
    let raices = |t: &str| -> std::collections::HashSet<String> { texto::terminos(t).into_iter().filter(|w| w.chars().count() > 3).map(|w| w.chars().take(5).collect()).collect() };
    let (suyas, dichas) = (raices(supone), raices(frase));
    static A_MEDIAS: OnceLock<Regex> = OnceLock::new();
    static CAUSA: OnceLock<Regex> = OnceLock::new();
    let a_medias = A_MEDIAS.get_or_init(|| Regex::new(r"\b(solo|only|pero|aunque|salvo|excepto|sin embargo|but|although|though|except|however|mas|embora|exceto|so)\b").expect("patrón"));
    let causa = CAUSA.get_or_init(|| Regex::new(r"^(caus|prev|prot|evit|reduc|redu|alarg|cura|provo|produ)").expect("patrón"));
    let llana = texto::normalizar(frase);
    re.is_match(&llana) && !a_medias.is_match(&llana) && suyas.iter().filter(|w| causa.is_match(w)).all(|w| dichas.contains(w)) && suyas.len() > 1 && suyas.iter().filter(|w| dichas.contains(*w)).count() * 4 >= suyas.len() * 3
}

/// ¿Dan las dos lecturas las mismas cifras? Quitarla dejaría sin contestar lo que se pregunta.
fn repite(f: &Frase, primera: &[Frase]) -> bool {
    let suyas = cifra::medidas(&super::sin_citas(&f.texto));
    let en = |g: &Frase| { let v = cifra::medidas(&super::sin_citas(&g.texto)); suyas.iter().all(|c| v.iter().any(|x| x.igual(c))) };
    !suyas.is_empty() && f.estado == Veredicto::NoConsta.id() && primera.iter().any(|g| !g.quitada && g.estado == Veredicto::NoConsta.id() && en(g))
}

/// «Ambos caminos pueden contribuir» no se entiende si se quitó la frase que decía cuáles.
fn se_apoya_en_la_anterior(frase: &str) -> bool {
    static RE: OnceLock<Regex> = OnceLock::new();
    let re = RE.get_or_init(|| Regex::new(r"\b(amb[oa]s|est[oa]s dos|dich[oa]s?|both (of )?(these|those|paths|ways|factors)|these two|the latter|the former|est[ea]s dois|estas duas)\b").expect("patrón"));
    re.is_match(&texto::normalizar(frase))
}

/// «¿Qué porcentaje…?», «¿Cuál tuvo más…?» piden un dato y no dan nada por hecho; «¿Qué evidencia hay de que…?», sí.
fn pide_dato(pregunta: &str) -> bool {
    static RE: OnceLock<Regex> = OnceLock::new();
    let re = RE.get_or_init(|| Regex::new(r"^[^a-z]*(y |and )?((en|de|con|a|para|in|of|from|at|em|com) )?(que|cual|cuales|cuant[oa]s?|quien|quienes|donde|cuando|what|which|who|where|when|how (many|much|large|long|old|big)|qual|quais|quant[oa]s?|quem|onde)\b").expect("patrón"));
    static ACUERDO: OnceLock<Regex> = OnceLock::new();
    let n = texto::normalizar(pregunta);
    // «¿Coinciden Sutin y Howard en…?»: se contesta con lo que dice cada uno
    if ACUERDO.get_or_init(|| Regex::new(r"\b(coinciden|difieren|discrepan|estan de acuerdo|(do|does|did) .*\b(agree|disagree|differ)|concordam)\b").expect("patrón")).is_match(&n) {
        return true;
    }
    re.is_match(&n) && !["evidencia", "prueba", "evidence", "proof", "evidencias", "a que se debe", "que explica"].iter().any(|x| n.contains(x))
}

/// «Estos pasajes no dicen que el propósito cause menos mortalidad.»
pub(super) fn no_dicen(idioma: &str, supone: &str, pregunta: &str) -> Frase {
    // «¿Es verdad que…?» deja a veces su «que», y «Do they agree…?», su «Do»
    let supone = ["Que ", "que ", "That ", "that ", "Do ", "Does ", "Did "].iter().find_map(|x| supone.strip_prefix(x)).unwrap_or(supone);
    let minuscula = en_medio(supone, pregunta);
    let texto = match idioma {
        "en" => format!("These passages do not say that {minuscula}."),
        "pt" => format!("Estes trechos não dizem que {minuscula}."),
        _ => format!("Estos pasajes no dicen que {minuscula}."),
    };
    Frase { texto, estado: "aviso".into(), ..Default::default() }
}

/// La frase tal como va dentro de otra: «La relación…» → «la relación…», pero «PIL…» y «Hill…» se quedan igual.
pub(crate) fn en_medio(supone: &str, pregunta: &str) -> String {
    // una sigla o un nombre propio se quedan como están: solo se baja lo que seguro que no lo es
    let primera = supone.split(' ').next().unwrap_or("").to_lowercase();
    let comun = ["el", "la", "los", "las", "lo", "en", "al", "entre", "para", "tras", "among", "in", "after", "for", "each", "cada", "un", "una", "unos", "unas", "más", "menos", "mayor", "menor", "tener", "hay", "the", "a", "an", "there", "higher", "lower", "having", "o", "os", "as", "um", "uma", "ter"].contains(&primera.as_str())
        || pregunta.split(|c: char| !c.is_alphanumeric()).any(|w| w == primera);
    if comun { format!("{primera}{}", &supone[supone.find(' ').unwrap_or(supone.len())..]) } else { supone.to_string() }
}

/// «Los pasajes de tu biblioteca no responden esto. Lo más cercano no parece hablar de: sertralina.»
fn explicada(idioma: &str, falta: &[String]) -> Vec<Frase> {
    let (base, que) = (negativa(idioma), falta.join(", "));
    let texto = match idioma {
        _ if falta.is_empty() => base.to_string(),
        "en" => format!("{base} The closest ones do not seem to cover: {que}."),
        "pt" => format!("{base} O mais próximo não parece falar de: {que}."),
        _ => format!("{base} Lo más cercano no parece hablar de: {que}."),
    };
    vec![Frase { texto, estado: "aviso".into(), falta: falta.to_vec(), ..Default::default() }]
}

/// ¿Es la frase que avisa de que los pasajes no dicen lo que la pregunta da por hecho? Con ella la pregunta queda contestada.
pub(crate) fn es_premisa(t: &str) -> bool {
    ["Estos pasajes no dicen que ", "These passages do not say that ", "Estes trechos não dizem que "].iter().any(|x| t.starts_with(x))
}

#[cfg(test)]
mod pruebas {
    use super::*;

    #[test]
    fn una_respuesta_entera_sin_citas_no_se_ensena() {
        let f = |t: &str, e: &str, c: &[usize]| Frase { texto: t.into(), estado: e.into(), citas: c.to_vec(), ..Default::default() };
        let mut v = vec![f("El estudio argumenta que la relación persiste.", "sin_cita", &[])];
        sin_nada_detras(&mut v, "es");
        assert!(v[0].quitada && se_abstuvo(&v));
        assert_eq!(super::super::montar(&v).trim(), "Los pasajes de tu biblioteca no responden esto.");
        let mut v = vec![f("Una cosa sin cita.", "sin_cita", &[]), f("Otra con ella [1].", "respalda", &[1])];
        sin_nada_detras(&mut v, "es");
        assert!(!v[0].quitada && v.len() == 2);
    }

    #[test]
    fn la_misma_cifra_en_las_dos_lecturas_se_queda() {
        let f = |t: &str, e: &str| Frase { texto: t.into(), estado: e.into(), ..Default::default() };
        let antes = [f("El alfa de la búsqueda fue 0,89 [2].", "no_consta")];
        assert!(repite(&f("El alfa de MLQ-S en la medición inicial fue 0.89 [2].", "no_consta"), &antes));
        assert!(!repite(&f("El alfa fue 0.90 [2].", "no_consta"), &antes), "otra cifra");
        assert!(!repite(&f("El alfa fue 0.89 [2].", "contradice"), &antes), "lo que el pasaje contradice no vuelve");
        assert!(!repite(&f("El alfa fue alto [2].", "no_consta"), &antes), "sin cifras no hay nada que repetir");
        assert!(!repite(&f("El alfa fue 0.89 [2].", "no_consta"), &[]));
    }

    #[test]
    fn la_frase_que_dice_que_no_es_la_respuesta() {
        let supone = "Los cambios en la esperanza predijeron la mejora del crecimiento postraumático";
        assert!(lo_niega("Los cambios en la esperanza no fueron predictores significativos del crecimiento postraumático en el modelo de regresión [1].", supone));
        assert!(!lo_niega("Los cambios en la esperanza predijeron el crecimiento postraumático [1].", supone), "no niega nada");
        assert!(!lo_niega("La esperanza no cambió [1].", supone), "habla de otra cosa");
        assert!(!lo_niega("Los cambios en la dignidad no predijeron el bienestar espiritual [1].", supone), "son otras variables");
        let causa = "El propósito causa menos mortalidad en mayores";
        assert!(!lo_niega("El propósito se asoció con menos mortalidad en mayores, no en jóvenes [1].", causa), "asociación, no causa");
        assert!(!lo_niega("El propósito causa menos mortalidad en mayores, pero no en jóvenes [1].", causa), "no lo niega del todo");
        assert!(lo_niega("El propósito no causa menos mortalidad en los mayores [1].", causa));
        assert!(lo_niega("Purpose did not prevent dementia in older adults [2].", "Purpose prevents dementia"));
    }

    #[test]
    fn los_puntos_suspensivos_no_parten_la_frase() {
        let v = frases(&de_corrido("Se obtuvo en parte de los participantes... (n = 18.923) [2]"), 3);
        assert!(v.len() == 1 && v[0].citas == [2] && v[0].texto.contains("participantes (n = 18.923)"), "{v:?}");
        assert_eq!(de_corrido("Acaba así… Y sigue."), "Acaba así… Y sigue.");
    }

    #[test]
    fn abstenerse_del_todo_o_a_medias() {
        assert!(se_abstuvo(&frases("Los pasajes de tu biblioteca no responden esto.", 6)));
        assert!(!se_abstuvo(&frases("El propósito se asoció con menos mortalidad [1]. Los pasajes no responden si la causa.", 6)));
        assert!(!se_abstuvo(&frases("El propósito se asoció con menos mortalidad en mayores.", 6)));
        assert!(!se_abstuvo(&[]));
        let quitada = Frase { texto: "Algo que el pasaje contradice [1].".into(), citas: vec![1], estado: "contradice".into(), quitada: true, ..Default::default() };
        assert!(se_abstuvo(&[quitada]), "si se quitó todo, no queda respuesta");
        let v = explicada("es", &["dosis de sertralina".into()]);
        assert!(se_abstuvo(&v), "sigue siendo una abstención");
        let t = &v[0].texto;
        assert!(t.starts_with(negativa("es")) && t.ends_with("no parece hablar de: dosis de sertralina."), "{t}");
    }

    #[test]
    fn quien_pide_un_dato_no_da_nada_por_hecho() {
        for q in ["¿Qué estudio tuvo más participantes, el de Howard o el de Sutin?", "¿Cuántos factores tuvo?", "In adolescents, what was the hazard ratio?", "What was the hazard ratio?", "¿Con qué programas se hizo?"] {
            assert_eq!(pide_dato(q), !q.starts_with("In adol"), "{q}");
        }
        for q in ["¿El propósito causa menos mortalidad?", "¿Qué evidencia hay de que el propósito alargue la vida?", "¿Cómo previene el propósito la demencia?", "Does purpose prevent dementia?"] {
            assert!(!pide_dato(q), "{q}");
        }
    }

    #[test]
    fn de_quien_se_pregunta() {
        let obras = ["«The importance of baseline health» (Sias, Turtle, 2026)".to_string(), "«Loneliness predicts mortality» (Hill y otros, 2026)".into()];
        assert_eq!(nombradas("¿Por qué concluyen Sias y Turtle que previene la enfermedad?", &obras), [true, false]);
        assert_eq!(nombradas("¿El propósito causa menor mortalidad?", &obras), [true, true]);
        assert_eq!(nombradas("Loneliness, ¿predice la mortalidad?", &obras), [true, true], "una palabra del título no es quien firma");
    }

    #[test]
    fn contar_con_seis_pasajes_no_basta() {
        let f = |t: &str| Frase { texto: t.into(), estado: "respalda".into(), citas: vec![1], ..Default::default() };
        let mut v = [f("Tres artículos de tu biblioteca usan el PIL [1]."), f("Hill usó el PIL [1].")];
        contar_no_basta(&mut v);
        assert_eq!((v[0].estado.as_str(), v[1].estado.as_str()), ("no_consta", "respalda"));
        assert_eq!(no_dicen("es", "El propósito causa menos mortalidad", "").texto, "Estos pasajes no dicen que el propósito causa menos mortalidad.");
        assert_eq!(no_dicen("es", "Sias y Turtle concluyen algo", "¿Qué concluyen Sias y Turtle?").texto, "Estos pasajes no dicen que Sias y Turtle concluyen algo.");
        assert_eq!(no_dicen("es", "Se eliminó el ítem 15", "¿Por qué se eliminó el ítem 15?").texto, "Estos pasajes no dicen que se eliminó el ítem 15.");
        assert_eq!(no_dicen("en", "ACT prevents burnout", "Does ACT prevent burnout?").texto, "These passages do not say that ACT prevents burnout.");
    }
}
