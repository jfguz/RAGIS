//! Lo que un artículo cuenta de otros no es lo que ese artículo encontró: a veces lo cita para rebatirlo. Cuando la frase que
//! apoya una respuesta es de esas, se vuelve a leer el artículo sin ellas; si no da nada propio, la respuesta lo dice.
use super::{cifra, contexto, resto, segunda, tema, Contexto, Frase};
use crate::biblioteca::{self, Pasaje};
use crate::busqueda::{self, Encontrado};
use crate::estado::App;
use crate::ia::Ia;
use crate::juez::{self, Veredicto};
use crate::manuscrito::evidencia;
use crate::texto;
use crate::util::{externo, Res};
use regex::Regex;
use std::sync::{Arc, OnceLock};

/// Artículos que se vuelven a leer y pasajes de cada uno.
const ARTICULOS: usize = 2;
const PASAJES: usize = 8;
/// De ellos, los que comparten más palabras con la pregunta: «α = 0.69» está a veces en un párrafo que, por lo demás, habla de otra cosa.
const POR_PALABRAS: usize = 3;

/// La frase cuenta lo que hallaron otros, o está en la introducción hablando de lo que se sabe.
pub(crate) fn es_ajena(frase: &str, seccion: &str) -> bool {
    static SABIDO: OnceLock<Regex> = OnceLock::new();
    let sabido = SABIDO.get_or_init(|| Regex::new(r"\b(se ha (demostrado|encontrado|observado|visto|sugerido|asociado|relacionado)|(ha|have|has) been (shown|found|linked|associated|reported|argued|suggested|identified)|(estudios|investigaciones|autores|studies|researchers|scholars|authors) (\w+ )?(han|have|muestran|sugieren|indican|show|suggest|indicate|argue)|(no )?(hay|existe) (\w+ )?(evidencia|consenso|controversia)|there (is|are) (\w+ ){0,2}(evidence|consensus|agreement))\b").expect("patrón"));
    evidencia::de_otros(frase) || (es_presentacion(seccion) && sabido.is_match(&texto::normalizar(frase)))
}

fn es_presentacion(seccion: &str) -> bool {
    ["introduccion", "marco teorico"].contains(&texto::normalizar(seccion).trim())
}

/// «¿Qué concluyen Sias y Turtle (2026)?»: la introducción plantea el problema y las explicaciones posibles, no lo que concluyen.
fn solo_presenta(f: &Frase, ctx: &Contexto, pregunta: &str) -> bool {
    !f.quitada && !tema::firmantes(pregunta).is_empty() && f.apoyo.as_ref().and_then(|a| ctx.fuentes.get(a.fuente.checked_sub(1)?)).is_some_and(|e| es_presentacion(&e.pasaje.seccion))
}

/// Quien pregunta por lo anterior al estudio, o por lo que dicen otros, quiere justo eso.
pub(super) fn pide_lo_de_otros(pregunta: &str) -> bool {
    static RE: OnceLock<Regex> = OnceLock::new();
    RE.get_or_init(|| Regex::new(r"\b(previ[oa]s?|anterior(es)?|antecedentes?|citan?|citad[oa]s?|otros (estudios|autores|trabajos)|marco teorico|previous(ly)?|prior|earlier|other (studies|authors)|cites?|cited|background)\b").expect("patrón"))
        .is_match(&sin_lo_que_no_pide(pregunta))
}

/// Pide un riesgo o un porcentaje sin decir de qué estudio. El artículo puede dar los dos: el que cuenta de otros y uno suyo de otra
/// cosa («8,4 % en catorce semanas» a quien pregunta por el último año). Se dejan los dos, y se dice de quién es cada uno.
pub(super) fn vale_la_de_otros(pregunta: &str) -> bool {
    static RE: OnceLock<Regex> = OnceLock::new();
    let re = RE.get_or_init(|| Regex::new(r"\b(porcentaje|percentage|proporcion|proportion|prevalenc\w+|incidenc\w+|porcentagem|proporcao|(cuantas|quantas) veces|quantas vezes|how many times|(riesgo|risk|risco) (relativo|de|of))\b").expect("patrón"));
    re.is_match(&texto::normalizar(pregunta)) && tema::firmantes(pregunta).is_empty()
}

/// «… del estudio, no de la validación anterior»: lo que se nombra para dejarlo fuera no es lo que se pide.
fn sin_lo_que_no_pide(pregunta: &str) -> String {
    static RE: OnceLock<Regex> = OnceLock::new();
    RE.get_or_init(|| Regex::new(r"\b(y no|, no|not|rather than|instead of|en vez de|en lugar de)( (in|the|of|from|de|del|la|el|los|las|en|with|con|una?|an?)){0,3} (\w+ ){0,2}\w+").expect("patrón")).replace_all(&texto::normalizar(pregunta), " ").into_owned()
}

fn apoyo_ajeno(f: &Frase, ctx: &Contexto) -> Option<usize> {
    let a = f.apoyo.as_ref().filter(|_| !f.quitada && f.estado == Veredicto::Respalda.id())?;
    let p = &ctx.fuentes.get(a.fuente.checked_sub(1)?)?.pasaje;
    (es_ajena(&a.texto, &p.seccion) && !da_la_cifra_como_suya(f, &a.texto, p)).then_some(a.fuente - 1)
}

/// «Se midió con tres ítems de Ryff [29]. Cada ítem… y el índice (α = .35) se calculó…»: la frase que se enseña cita de dónde sale la escala,
/// pero la cifra que se da está en otra del mismo pasaje, que habla de este estudio.
fn da_la_cifra_como_suya(f: &Frase, apoyo: &str, p: &Pasaje) -> bool {
    let pide = cifra::medidas(&super::sin_citas(&f.texto));
    let las_tiene = |t: &str| { let v = cifra::medidas(t); pide.iter().all(|c| v.iter().any(|x| x.igual(c))) };
    !pide.is_empty() && !las_tiene(apoyo) && texto::frases(&p.texto).iter().any(|x| las_tiene(x) && !es_ajena(x, &p.seccion))
}

/// El pasaje sin las frases que cuentan lo de otros. Las tablas se quedan enteras.
fn lo_propio(p: &Pasaje) -> Option<Pasaje> {
    if p.texto.contains("\n|") {
        return Some(p.clone());
    }
    let t: Vec<String> = texto::frases(&p.texto).into_iter().filter(|f| !es_ajena(f, &p.seccion)).collect();
    let t = t.join(" ");
    (t.chars().count() >= 60).then(|| Pasaje { texto: t, saltos: vec![], ..p.clone() })
}

pub(super) async fn mirar(app: &Arc<App>, ia: &Ia, pregunta: &str, ctx: &mut Contexto, v: &mut Vec<Frase>) -> Res<()> {
    let mut docs: Vec<i64> = vec![];
    for f in v.iter().filter(|f| apoyo_ajeno(f, ctx).is_some() || solo_presenta(f, ctx, pregunta)) {
        let d = ctx.fuentes[f.apoyo.as_ref().map_or(0, |a| a.fuente - 1)].pasaje.doc_id;
        if !docs.contains(&d) {
            docs.push(d);
        }
    }
    if docs.is_empty() || pide_lo_de_otros(pregunta) {
        return Ok(());
    }
    for d in docs.into_iter().take(ARTICULOS) {
        let nuevas = releer(app, ia, pregunta, ctx, d).await?;
        if nuevas.is_empty() {
            continue;
        }
        let es = |f: &Frase, ctx: &Contexto| (apoyo_ajeno(f, ctx).is_some() || solo_presenta(f, ctx, pregunta)) && f.apoyo.as_ref().is_some_and(|a| ctx.fuentes[a.fuente - 1].pasaje.doc_id == d);
        let sitio = v.iter().position(|f| es(f, ctx)).unwrap_or(0);
        v.retain(|f| !es(f, ctx) || (vale_la_de_otros(pregunta) && apoyo_ajeno(f, ctx).is_some() && !cifra::medidas(&super::sin_citas(&f.texto)).is_empty()));
        // la relectura contesta: decir además que los pasajes no lo traen confunde
        let da = |f: &Frase| super::dato::clase_de_cifra(pregunta).is_some_and(|c| c.is_match(&f.texto));
        if nuevas.iter().any(da) {
            v.retain(|f| f.estado != "aviso" || !resto::dice_que_falta(&f.texto));
        }
        let sitio = sitio.min(v.len());
        v.splice(sitio..sitio, nuevas);
    }
    for f in v.iter_mut() {
        if let Some(i) = apoyo_ajeno(f, ctx) {
            f.texto = atribuida(ctx.idioma, &f.texto, i + 1);
            f.de_otros = true;
        }
    }
    let la_da = v.iter().any(|f| f.de_otros && !f.quitada && !cifra::medidas(&super::sin_citas(&f.texto)).is_empty());
    nada_propio(ctx.idioma, la_da && vale_la_de_otros(pregunta), v);
    Ok(())
}

/// Si todo lo que se cuenta es de otros estudios, el artículo no contesta con lo suyo: se dice delante, o parece que sí.
/// Si el dato valía aunque fuera de otros, no se dice que falta: se dice de quién es, y no se vuelve a buscar.
fn nada_propio(idioma: &str, vale: bool, v: &mut Vec<Frase>) {
    let dichas = || v.iter().filter(|f| !f.quitada && f.estado != "aviso");
    if dichas().next().is_none() || !dichas().all(|f| f.de_otros) || v.iter().any(|f| f.estado == "aviso" && resto::dice_que_falta(&f.texto)) {
        return;
    }
    let texto = match idioma {
        "en" if vale => "This figure comes from other studies, cited in this article:",
        "pt" if vale => "O dado é de outros estudos, citados neste artigo:",
        _ if vale => "El dato es de otros estudios, citados en este artículo:",
        "en" => "The passages read do not give this as a result of the cited study itself; what they do say comes from other studies:",
        "pt" => "Os trechos lidos não dão isso como resultado do próprio estudo citado; o que dizem é de outros estudos:",
        _ => "Los pasajes leídos no dan esto como resultado del propio estudio citado; lo que dicen es de otros estudios:",
    };
    v.insert(0, Frase { texto: texto.into(), estado: "aviso".into(), ..Default::default() });
}

/// Lo que ese artículo dice de lo suyo sobre la pregunta, ya confirmado. Sus pasajes pasan a ser fuentes de la respuesta.
async fn releer(app: &Arc<App>, ia: &Ia, pregunta: &str, ctx: &mut Contexto, doc: i64) -> Res<Vec<Frase>> {
    let mut enteros = app.bd(move |c| Ok(contexto::su_resumen(c, doc)?)).await?;
    let todos = app.bd(move |c| Ok(biblioteca::pasajes_de(c, doc)?)).await?;
    enteros.extend(con_sus_palabras(pregunta, todos, POR_PALABRAS));
    let mut puestos = std::collections::HashSet::new();
    enteros.retain(|p| puestos.insert(p.id));
    let hallados = busqueda::por_articulo(app, pregunta, vec![doc], PASAJES).await?;
    for p in hallados.into_iter().flat_map(|a| a.pasajes).chain(ctx.fuentes.iter().map(|e| e.pasaje.clone()).filter(|p| p.doc_id == doc)) {
        if !enteros.iter().any(|x| x.id == p.id) {
            enteros.push(p);
        }
    }
    if !tema::firmantes(pregunta).is_empty() && enteros.iter().any(|p| !es_presentacion(&p.seccion)) {
        enteros.retain(|p| !es_presentacion(&p.seccion));
    }
    let suyos: Vec<Encontrado> = enteros.iter().filter_map(lo_propio).take(PASAJES).map(suelto).collect();
    if suyos.is_empty() {
        return Ok(vec![]);
    }
    let sub = contexto::armar(pregunta, suyos, None, None);
    let mut v = segunda::leer(app, ia, pregunta, &sub, &[], true).await.map_err(externo)?;
    v.retain(|f| f.estado == Veredicto::Respalda.id() && !f.quitada && apoyo_ajeno(f, &sub).is_none());
    for f in &mut v {
        let mut suyos = vec![];
        for &c in &f.citas {
            let id = sub.fuentes[c - 1].pasaje.id;
            let n = ctx.fuentes.iter().position(|e| e.pasaje.id == id).unwrap_or_else(|| {
                let p = enteros.iter().find(|p| p.id == id).expect("sale de aquí").clone();
                ctx.obras.push(juez::obra(&p.titulo, &p.autores, p.anio));
                ctx.fuentes.push(suelto(p));
                ctx.fuentes.len() - 1
            });
            suyos.push((c, n + 1));
        }
        resto::renumerar(f, &suyos);
    }
    Ok(v)
}

/// Los pasajes cuyas frases propias comparten más palabras con la pregunta, y al menos dos.
pub(crate) fn con_sus_palabras(pregunta: &str, todos: Vec<Pasaje>, cuantos: usize) -> Vec<Pasaje> {
    let raices = |t: &str| -> std::collections::HashSet<String> { texto::terminos(t).iter().map(|x| x.chars().take(6).collect()).collect() };
    let suyas = raices(pregunta);
    let mut v: Vec<(usize, Pasaje)> = todos
        .into_iter()
        .filter_map(|p| {
            let n = texto::frases(&p.texto).iter().filter(|f| !es_ajena(f, &p.seccion)).map(|f| { let r = raices(f); suyas.iter().filter(|x| r.contains(*x)).count() }).max()?;
            (n > 1).then_some((n, p))
        })
        .collect();
    v.sort_by_key(|x| std::cmp::Reverse(x.0));
    v.into_iter().take(cuantos).map(|x| x.1).collect()
}

fn suelto(pasaje: Pasaje) -> Encontrado {
    Encontrado { pasaje, puntuacion: 0.0, por_palabras: None, por_significado: None, fragmento: String::new() }
}

/// «La depresión aumenta el riesgo [4].» → «La depresión aumenta el riesgo (de otros estudios, citados en [4]).»
/// La frase sin la coletilla que pone `atribuida`.
pub(super) fn sin_atribuir(t: &str) -> &str {
    [" (from other studies", " (de outros estudos", " (de otros estudios"].iter().find_map(|x| t.rfind(x)).map_or(t, |i| &t[..i])
}

pub(super) fn atribuida(idioma: &str, frase: &str, fuente: usize) -> String {
    let base = super::sin_citas(frase);
    let base = base.trim().trim_end_matches('.').trim_end();
    match idioma {
        "en" => format!("{base} (from other studies, cited in [{fuente}])."),
        "pt" => format!("{base} (de outros estudos, citados em [{fuente}])."),
        _ => format!("{base} (de otros estudios, citados en [{fuente}])."),
    }
}

#[cfg(test)]
mod pruebas {
    use super::*;

    #[test]
    fn lo_que_cuenta_de_otros_y_lo_suyo() {
        for (f, s) in [
            ("Inconsistent with the confounding or mediation explanations, the literature concludes that purpose has a strong independent effect on longevity.", "Discusión"),
            ("The Polish version has previously undergone psychometric evaluation, demonstrating good internal consistency for the subscale (α = 0.86) [22].", "Método"),
            ("La soledad se ha asociado con más ideación suicida en personas mayores.", "Introducción"),
            ("No hay evidencia clara de las relaciones entre género y edad con el sentido de vida.", "Introducción"),
            ("Several studies have shown that depression is a main risk factor.", "Introducción"),
            // un alfa junto a la cita puede ser de quien hizo la escala; y lo que usaron otros es de otros
            ("Anxiety was assessed with the GAD-7 Scale (α = .92; Spitzer et al., 2006).", "Método"),
            ("The Life Regard Index (Battista & Almond, 1973) was used in previous research with students.", "Discusión"),
            ("Purpose was associated with lower mortality in older adults (Hill & Turiano, 2014).", "Discusión"),
        ] {
            assert!(es_ajena(f, s), "{f}");
        }
        for (f, s) in [
            ("The association between purpose and mortality strongly attenuates when using more robust measures of baseline health.", "Resumen"),
            ("Cronbach’s α ranged from 0.55 to 0.94, with the lowest estimates for MLQ Presence of Meaning (0.69).", "Resultados"),
            ("El propósito se asoció con menos riesgo en nuestra muestra.", "Introducción"),
            ("Se ha encontrado una correlación de .42 entre las dos escalas.", "Resultados"),
            // la escala con que se midió lleva la cita de quien la hizo
            ("Depression was measured with the 6-item Kessler Psychological Distress Scale (K6; Kessler et al., 2003).", "Método"),
            ("Se utilizó el Test de Sentido de la Vida PIL (Crumbaugh y Maholick, 1964).", "Método"),
            ("Participants completed the PHQ-9 (Kroenke et al., 2001).", "Método"),
        ] {
            assert!(!es_ajena(f, s), "{f}");
        }
    }

    #[test]
    fn el_pasaje_se_queda_con_lo_suyo() {
        let p = |t: &str| Pasaje { id: 1, doc_id: 1, titulo: String::new(), autores: String::new(), anio: None, pagina: None, seccion: "Discusión".into(), texto: t.into(), saltos: vec![] };
        let r = lo_propio(&p("Previous research has found that purpose protects against mortality in many cohorts. In our sample the association disappeared after adjusting for baseline health.")).unwrap();
        assert_eq!(r.texto, "In our sample the association disappeared after adjusting for baseline health.");
        assert!(lo_propio(&p("Purpose lowers mortality in older adults, as shown before (Hill & Turiano, 2014).")).is_none());
    }

    #[test]
    fn el_dato_esta_en_un_parrafo_que_habla_de_otra_cosa() {
        let p = |id: i64, t: &str| Pasaje { id, doc_id: 1, titulo: String::new(), autores: String::new(), anio: None, pagina: None, seccion: "Resultados".into(), texto: t.into(), saltos: vec![] };
        let v = vec![p(1, "The MLQ measures meaning."), p(2, "The Polish version showed a Cronbach’s α of 0.86 for the MLQ Presence of Meaning [22]."), p(3, "Mean levels were compared. Cronbach’s α ranged from 0.55 to 0.94, with the lowest for MLQ Presence of Meaning (0.69).")];
        let r = con_sus_palabras("What was the Cronbach's alpha of the MLQ Presence of Meaning subscale?", v, 3);
        assert_eq!(r.first().map(|p| p.id), Some(3));
        assert!(!r.iter().any(|p| p.id == 2), "esa lo cuenta de otros");
    }

    #[test]
    fn la_cifra_dice_de_quien_es() {
        let p = Pasaje { seccion: "Método".into(), texto: "Life purpose was assessed using three items from the Ryff Scales [29] and previous work on the MIDUS database used this scale [30]. Each item [29] was rated on a 7-point Likert scale and the overall index (α = .35) was computed by calculating the sum. The original scale had an alpha of .81 [31].".into(), ..Default::default() };
        let f = |t: &str| Frase { texto: t.into(), ..Default::default() };
        let primera = "Life purpose was assessed using three items from the Ryff Scales [29] and previous work on the MIDUS database used this scale [30].";
        assert!(es_ajena(primera, "Método"));
        assert!(da_la_cifra_como_suya(&f("The alpha of the index was .35 [1]."), primera, &p));
        assert!(!da_la_cifra_como_suya(&f("The alpha of the scale was .81 [1]."), primera, &p), "esa sí es de otros");
        assert!(!da_la_cifra_como_suya(&f("Purpose was assessed with items from Ryff [1]."), primera, &p), "sin cifras manda la frase");
    }

    #[test]
    fn se_dice_de_quien_es() {
        assert_eq!(atribuida("es", "La depresión aumenta el riesgo [4].", 4), "La depresión aumenta el riesgo (de otros estudios, citados en [4]).");
        let una = |de_otros| Frase { texto: "Se quitaron cuatro ítems [1].".into(), estado: "respalda".into(), citas: vec![1], de_otros, ..Default::default() };
        let mut v = vec![una(true), una(true)];
        nada_propio("es", false, &mut v);
        assert_eq!((v.len(), v[0].estado.as_str()), (3, "aviso"));
        let mut v = vec![una(true), una(false)];
        nada_propio("es", false, &mut v);
        assert_eq!(v.len(), 2);
        let mut v = vec![Frase { texto: "Un 10,6 % (de otros estudios, citados en [1]).".into(), estado: "respalda".into(), de_otros: true, ..Default::default() }];
        nada_propio("es", true, &mut v);
        assert!(v.len() == 2 && !resto::dice_que_falta(&v[0].texto), "vale, y se dice de quién es");
        assert!(vale_la_de_otros("¿Qué prevalencia de ideación suicida en el último año se estimó?"));
        assert!(vale_la_de_otros("¿Cuántas veces más probabilidad de morir tenían?"));
        assert!(!vale_la_de_otros("¿Qué porcentaje encontraron Sias y Turtle (2026)?") && !vale_la_de_otros("¿Cuántos participantes tuvo?"));
        assert_eq!(super::super::citas(&atribuida("en", "Depression raises the risk [2][4].", 4)), vec![4]);
    }

    #[test]
    fn quien_pregunta_por_lo_anterior() {
        assert!(pide_lo_de_otros("¿Qué alfa tuvo la escala en estudios previos?"));
        assert!(pide_lo_de_otros("Which studies are cited by Howard?"));
        assert!(!pide_lo_de_otros("What was the alpha in the study of 196 Polish adults, not in the earlier validation?"));
        assert!(!pide_lo_de_otros("¿Qué alfa tuvo en este estudio, no en la validación anterior?"));
        assert!(!pide_lo_de_otros("¿Qué concluyen Zuidersma et al. (2025) sobre la ideación suicida?"));
    }
}
