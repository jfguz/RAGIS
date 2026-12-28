//! Lo que sobra en una respuesta ya comprobada: la frase que repite otra, la dudosa que solo repite lo confirmado y la que se quedó en otro idioma.
use super::{cifra, dato, idioma, resto, sin_citas, Frase};
use crate::juez::Veredicto;
use crate::texto;
use regex::Regex;
use std::collections::HashSet;
use std::sync::OnceLock;

fn raices(t: &str) -> HashSet<String> {
    texto::terminos(&sin_citas(t)).into_iter().map(|w| w.chars().take(6).collect()).collect()
}

fn numeros(t: &str) -> HashSet<String> {
    sin_citas(t).split(|c: char| !c.is_ascii_digit() && c != '.' && c != ',').map(|x| x.trim_matches(['.', ',']).replace(',', ".")).filter(|x| !x.is_empty()).collect()
}

/// «… se asoció con menos riesgo de demencia» y «… se asoció con menos riesgo de depresión»: cambia una sola palabra y es otra cosa.
fn es_otra_cosa(f: &str, de: &str) -> bool {
    let (a, b) = (raices(f), raices(de));
    a.difference(&b).count() == 1 && b.difference(&a).count() == 1
}

/// Los números sin los años: en «el umbral de ≥13 (Kessler et al., 2003)», 2003 no es un dato.
fn sin_anios(t: &str) -> HashSet<String> {
    numeros(t).into_iter().filter(|n| !(n.len() == 4 && (n.starts_with("19") || n.starts_with("20")))).collect()
}

/// Las dos se apoyan en la misma frase del artículo y dicen casi lo mismo: «puntaje de corte ≥13», «puntuación umbral ≥13». Si además
/// dan la misma cifra, basta con que compartan menos palabras.
fn misma_frase(f: &Frase, de: &Frase) -> bool {
    if !mismo_apoyo(f, de) {
        return false;
    }
    let (suyas, otras, mias, ya) = (raices(&f.texto), raices(&de.texto), sin_anios(&f.texto), sin_anios(&de.texto));
    let hacen_falta = if !mias.is_empty() && mias == ya { 4 } else { 7 };
    suyas.len() > 2 && mias.is_subset(&ya) && suyas.intersection(&otras).count() * 10 >= suyas.len() * hacen_falta
}

fn mismo_apoyo(f: &Frase, de: &Frase) -> bool {
    matches!((&f.apoyo, &de.apoyo), (Some(a), Some(b)) if a.fuente == b.fuente && a.texto == b.texto)
}

/// Casi todo lo que dice `f` lo dice ya `de`, y ninguna cifra es nueva.
fn dicho_ya(f: &str, raices_de: &HashSet<String>, numeros_de: &HashSet<String>) -> bool {
    let suyas = raices(f);
    suyas.len() > 2 && numeros(f).is_subset(numeros_de) && suyas.iter().filter(|w| raices_de.contains(*w)).count() * 5 >= suyas.len() * 4
}

pub(crate) fn cuantas_medidas(t: &str) -> usize {
    cifra::medidas(&sin_citas(t)).len()
}

/// ¿Dice `f` lo mismo que `de`, los dos del mismo artículo? Tres cuartos de sus palabras y ninguna medida nueva; con la misma medida, basta algo más de la mitad.
pub(crate) fn mismo_dato(f: &str, de: &str) -> bool {
    let (suyas, otras) = (raices(f), raices(de));
    let (mias, ya) = (cifra::medidas(&sin_citas(f)), numeros(de));
    let nueva = mias.iter().any(|c| !numeros(&c.escrita).is_subset(&ya));
    let comunes = suyas.iter().filter(|w| otras.contains(*w)).count() * 100;
    !suyas.is_empty() && !nueva && comunes >= suyas.len() * if mias.is_empty() { 75 } else { 58 }
}

/// Todas las cifras de `f`, las edades también, están ya en `de`, y comparten la mitad de las palabras: «a los 52 no se relacionaba, a los
/// 63 y a los 70 sí», contado de otra manera. Solo vale para dos frases del mismo artículo.
pub(crate) fn mismas_cifras(f: &str, de: &str) -> bool {
    let (suyas, otras, mias) = (raices(f), raices(de), sin_anios(f));
    // con la misma medida («HR = 0,72») o tres cifras iguales, un artículo está contando lo mismo aunque lo diga con otras palabras
    let hacen_falta = if cuantas_medidas(f) > 0 || mias.len() > 2 { 35 } else { 50 };
    !mias.is_empty() && mias.is_subset(&sin_anios(de)) && suyas.intersection(&otras).count() * 100 >= suyas.len() * hacen_falta
}

/// Quita las frases que repiten otra. `mismas_citas`: solo si no aporta ningún artículo más.
pub(crate) fn sin_repetir(v: &mut Vec<Frase>, mismas_citas: bool) {
    let firme = |f: &Frase| !f.quitada && f.estado == Veredicto::Respalda.id();
    let mut quita = HashSet::new();
    for i in 0..v.len() {
        if v[i].quitada || v[i].estado == "aviso" {
            continue;
        }
        // una dudosa que repite lo confirmado, esté donde esté; una confirmada, solo si repite otra que se queda
        for j in (0..v.len()).filter(|j| *j != i && firme(&v[*j]) && (!mismas_citas || v[i].citas.iter().all(|c| v[*j].citas.contains(c)))) {
            // la de detrás dice lo mismo, con la misma frase del artículo, y añade una cifra: sobra la primera
            let ampliada = j > i && mismo_apoyo(&v[i], &v[j]) && sin_anios(&v[i].texto).len() < sin_anios(&v[j].texto).len();
            let gana = !firme(&v[i]) || (j < i || ampliada) && !quita.contains(&j);
            if gana && (dicho_ya(&v[i].texto, &raices(&v[j].texto), &numeros(&v[j].texto)) || misma_frase(&v[i], &v[j])) && !(firme(&v[i]) && es_otra_cosa(&v[i].texto, &v[j].texto)) && cifra::medidas(&sin_citas(&v[i].texto)).len() <= cifra::medidas(&sin_citas(&v[j].texto)).len() {
                quita.insert(i);
                break;
            }
        }
    }
    let mut i = 0;
    v.retain(|_| { i += 1; !quita.contains(&(i - 1)) });
}

/// «El estudio no encontró un efecto sobre la mortalidad», y lo que cita no niega nada: no lo miró. Decirlo así sería dar un resultado que
/// no existe, así que se dice lo que se sabe.
fn sin_medir(v: &mut [Frase], en: &str) {
    static NULO: OnceLock<Regex> = OnceLock::new();
    static NIEGA: OnceLock<Regex> = OnceLock::new();
    let nulo = NULO.get_or_init(|| Regex::new(r"\b(?:no (?:se )?(?:encontr|hall|observ|detect|hubo|mostr)\w*|nao (?:se )?(?:encontr|observ|detect|houve|mostr)\w*|did not (?:find|show|observe|detect)|found no|there was no)\b[^.;,]{0,40}\b(?:efect|efeit|effect|relaci|relac|relation|asociac|associa|diferenc|differen|impact|influ)").expect("patrón"));
    let niega = NIEGA.get_or_init(|| Regex::new(r"\b(?:no|not|nor|none|neither|without|sin|ni|nao|sem|ningun\w*|nenhum\w*|non)\b").expect("patrón"));
    for f in v.iter_mut().filter(|f| !f.quitada && f.estado == Veredicto::NoConsta.id()) {
        let apoyo = f.apoyo.as_ref().map(|a| texto::normalizar(&a.texto)).unwrap_or_default();
        if nulo.is_match(&texto::normalizar(&f.texto)) && !niega.is_match(&apoyo) {
            f.estado = "aviso".into();
            f.apoyo = None;
            f.texto = match en {
                "en" => "What was read does not say that this was measured: do not take it as “no effect”.",
                "pt" => "O que foi lido não diz que isto tenha sido medido: não o tome por «sem efeito».",
                _ => "En lo que se leyó no consta que se midiera eso: no lo tomes por «no hay efecto».",
            }
            .into();
        }
    }
}

/// «Sin embargo, el texto no valida explícitamente…»: habla del texto, no del asunto, y no trae cita. Con algo confirmado, sobra.
fn habla_del_texto(t: &str) -> bool {
    static RE: OnceLock<Regex> = OnceLock::new();
    RE.get_or_init(|| Regex::new(r"\b(?:the (?:provided )?(?:text|passages?|excerpts?)|el texto|los (?:pasajes|textos|fragmentos)|o texto|os trechos)\b(?: \w+){0,2} (?:does|do|did|no|nao)\b").expect("patrón")).is_match(&texto::normalizar(t))
}

pub(super) fn pulir(v: &mut Vec<Frase>, pregunta: &str, en: &str) {
    sin_medir(v, en);
    if v.iter().any(|f| !f.quitada && f.estado == Veredicto::Respalda.id()) {
        v.retain(|f| f.quitada || f.estado != "sin_cita" || !habla_del_texto(&f.texto));
    }
    sin_repetir(v, false);
    let firme = |f: &Frase| !f.quitada && f.estado == Veredicto::Respalda.id();
    // «Los pasajes no dan el alfa. Solo dicen que fue de ,35.»: si se pide una sola cosa y está, lo primero confunde
    let una = pregunta.matches('?').count() < 2 && texto::normalizar(pregunta).split(|c: char| !c.is_alphanumeric()).filter(|w| ["que", "cual", "cuales", "cuanto", "cuanta", "cuantos", "cuantas", "what", "which", "how", "qual", "quais", "quantos", "quantas"].contains(w)).count() < 2;
    if una && dato::clase_de_cifra(pregunta).is_some_and(|c| v.iter().any(|f| firme(f) && !resto::dice_que_falta(&f.texto) && c.is_match(&sin_citas(&f.texto)))) {
        v.retain(|f| f.quitada || !resto::dice_que_falta(&f.texto));
    }
    // copiada del artículo sin traducir, si ya hay otra que contesta en el idioma de la pregunta
    let ajena = |f: &Frase| { let t = sin_citas(&f.texto); t.split_whitespace().count() > 6 && idioma(&t) != en };
    if v.iter().any(|f| firme(f) && !ajena(f)) {
        v.retain(|f| f.quitada || f.estado == "aviso" || !ajena(f));
    }
}

#[cfg(test)]
mod pruebas {
    use super::*;

    #[test]
    fn lo_repetido_sobra() {
        let f = |t: &str, e: &str| Frase { texto: t.into(), estado: e.into(), ..Default::default() };
        let quedan = |mut v: Vec<Frase>| { pulir(&mut v, "¿Qué se sabe?", "es"); v.into_iter().map(|f| f.texto).collect::<Vec<_>>() };
        let a = "El estudio usó el método de ejes principales con rotación varimax en el análisis del PIL [2].";
        assert_eq!(quedan(vec![f(a, "respalda"), f("El análisis del PIL usó el método de ejes principales con rotación varimax [2].", "respalda")]), [a]);
        assert_eq!(quedan(vec![f("El método del PIL usó varimax con ejes principales [2].", "no_consta"), f(a, "respalda")]), [a]);
        // otra cifra u otra cosa: se quedan
        let b = "Al final quedaron 1056 respondientes en la muestra tras las tres oleadas [1].";
        assert_eq!(quedan(vec![f(b, "respalda"), f("Al principio había 1313 respondientes en la muestra, y tras las tres oleadas quedaron 1056 [1].", "respalda")]).len(), 2);
        assert_eq!(quedan(vec![f(b, "respalda"), f("Las mujeres eran más de la mitad de la muestra [2].", "respalda")]).len(), 2);
        // cambia una palabra, y es otro resultado
        assert_eq!(quedan(vec![f("El propósito se asoció con menor riesgo de demencia [1].", "respalda"), f("El propósito se asoció con menor riesgo de depresión [2].", "respalda")]).len(), 2);
        // la misma frase del artículo contada dos veces
        let g = |t: &str| Frase { apoyo: Some(crate::preguntar::Apoyo { fuente: 1, texto: "The threshold score of ≥13 was used.".into() }), ..f(t, "respalda") };
        let d = "Se utilizó un puntaje recortado ≥13 para clasificar a los participantes con malestar elevado indicativo de depresión [1].";
        assert_eq!(quedan(vec![g(d), g("Se utilizó un puntaje de corte establecido de ≥13 para clasificar a los participantes con distrés elevado indicativo de depresión [1].")]), [d]);
        // la de detrás dice lo mismo y algo más; y la misma cifra contada con otras palabras
        let h = |t: &str, a: &str| Frase { apoyo: Some(crate::preguntar::Apoyo { fuente: 1, texto: a.into() }), ..f(t, "respalda") };
        let e = "Se midió la frecuencia de experimentar seis aspectos de malestar (nervios, tristeza y valía) en el último mes, con una escala de 1 a 5 [1].";
        let preguntaron = "Participants were asked about six aspects of distress.";
        assert_eq!(quedan(vec![h("Se midió la frecuencia de experimentar seis aspectos de malestar (nervios, tristeza y valía) en el último mes [1].", preguntaron), g(d), h(e, preguntaron), g("Se clasificó como depresión elevada o no elevada utilizando el umbral establecido de ≥13 puntos según Kessler et al., 2003 [1].")]), [d, e]);
        // en inglés sin venir a cuento; si es lo único que hay, se queda
        let c = "The link between life purpose and longevity is not new in the scientific literature [2].";
        assert_eq!(quedan(vec![f(a, "respalda"), f(c, "respalda")]), [a]);
        assert_eq!(quedan(vec![f(c, "respalda")]), [c]);
        // el dato está: decir además que no está confunde. Si se pedían dos cosas, puede faltar la otra
        let dos = || vec![f("The passages do not provide the Cronbach's alpha of the measure.", "aviso"), f("The overall index alpha was .35 at that wave of the study [3].", "respalda")];
        let mut v = dos();
        pulir(&mut v, "What is the Cronbach's alpha of the three-item measure at Wave 1?", "en");
        assert!(v.len() == 1 && v[0].citas.is_empty() && v[0].texto.contains(".35"), "{v:?}");
        let mut v = dos();
        pulir(&mut v, "What is the alpha and how many items does it have?", "en");
        assert_eq!(v.len(), 2);
    }

    #[test]
    fn no_medido_no_es_sin_efecto() {
        let f = |t: &str, estado: &str, apoyo: &str| Frase { texto: t.into(), estado: estado.into(), citas: vec![1], apoyo: Some(crate::preguntar::Apoyo { fuente: 1, texto: apoyo.into() }), ..Default::default() };
        let mut v = vec![f("El estudio no encontró un efecto directo del propósito sobre la mortalidad [1].", "no_consta", "The aim was to investigate purpose and allostatic load."), f("Un mayor propósito predice menos carga [1].", "respalda", "Greater purpose predicted lower load.")];
        v.push(Frase { texto: "However, the text does not explicitly validate that for older adults.".into(), estado: "sin_cita".into(), ..Default::default() });
        pulir(&mut v, "¿Qué efecto tuvo sobre la mortalidad?", "es");
        assert!(v.len() == 2 && v[0].estado == "aviso" && v[0].texto.contains("no consta que se midiera") && v[0].citas == [1], "{v:?}");
        let mut v = vec![f("No se encontró relación con la edad [1].", "no_consta", "Age was not related to purpose.")];
        pulir(&mut v, "¿Hay relación con la edad?", "es");
        assert_eq!(v[0].estado, "no_consta");
    }
}
