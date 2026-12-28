//! Cuántos estudios apoyan un «sí», cuántos no y cuántos dan de todo. Contar no es pesar: por eso cada número lleva detrás su
//! lista, y no se cuenta con menos de cinco, ni lo retractado, ni dos veces el mismo estudio.
use super::Estudio;
use crate::texto::{normalizar, terminos};
use regex::Regex;
use serde::Serialize;
use serde_json::Value;
use std::sync::OnceLock;

/// Con menos no se cuenta: dos contra uno no dice nada.
pub const MINIMO: usize = 5;

/// Números de los estudios de la lista, según lo que encontraron.
#[derive(Debug, Default, Serialize, PartialEq)]
pub struct Grupo {
    pub total: usize,
    pub apoya: Vec<usize>,
    pub no_apoya: Vec<usize>,
    pub mixto: Vec<usize>,
    pub preprints: Vec<usize>,
    /// ¿Hay bastantes para contar?
    pub bastan: bool,
}

#[derive(Debug, Default, Serialize, PartialEq)]
pub struct Balance {
    pub minimo: usize,
    pub estudios: Grupo,
    /// Las revisiones juntan estudios que quizá ya estén en la otra lista: van aparte.
    pub revisiones: Grupo,
    pub no_responden: Vec<usize>,
    /// (este, el mismo que este otro): cuenta solo el otro.
    pub repetidos: Vec<(usize, usize)>,
    pub retractados: Vec<usize>,
}

/// Lo que hace falta de un estudio para contarlo.
struct Ficha<'a> {
    n: usize,
    postura: &'a str,
    retractado: bool,
    igual_que: Option<usize>,
    revision: bool,
    preprint: bool,
}

pub fn contar(v: &[Estudio]) -> Balance {
    sumar(v.iter().map(|e| Ficha { n: e.n, postura: &e.postura, retractado: e.obra.retractado, igual_que: e.igual_que, revision: e.revision, preprint: e.obra.preprint }))
}

/// De los estudios ya guardados, para volver a contar cuando la persona corrige uno.
pub fn de_lo_guardado(v: &Value) -> Balance {
    let num = |x: &Value| x.as_u64().map(|n| n as usize);
    sumar(v.as_array().into_iter().flatten().filter_map(|e| {
        Some(Ficha { n: num(&e["n"])?, postura: e["postura"].as_str().unwrap_or(""), retractado: e["retractado"] == true, igual_que: num(&e["igual_que"]), revision: e["revision"] == true, preprint: e["preprint"] == true })
    }))
}

fn sumar<'a>(v: impl Iterator<Item = Ficha<'a>>) -> Balance {
    let mut b = Balance { minimo: MINIMO, ..Default::default() };
    for e in v {
        if e.retractado {
            b.retractados.push(e.n);
            continue;
        }
        if let Some(otro) = e.igual_que {
            b.repetidos.push((e.n, otro));
            continue;
        }
        let g = if e.revision { &mut b.revisiones } else { &mut b.estudios };
        match e.postura {
            "apoya" => g.apoya.push(e.n),
            "no_apoya" => g.no_apoya.push(e.n),
            "mixto" => g.mixto.push(e.n),
            "no_responde" => {
                b.no_responden.push(e.n);
                continue;
            }
            _ => continue,
        }
        if e.preprint {
            g.preprints.push(e.n);
        }
        g.total += 1;
        g.bastan = g.total >= MINIMO;
    }
    b
}

/// Señala los que cuentan el mismo estudio que otro: el mismo registro de ensayo, casi el mismo título de la misma persona (la
/// versión previa y la publicada), o la misma muestra de la misma persona. Cuenta el publicado.
pub fn senalar_repetidos(v: &mut [Estudio]) {
    let preferencia = |e: &Estudio| (e.obra.retractado, e.obra.preprint, e.leido != "texto_abierto", e.n);
    let mut orden: Vec<usize> = (0..v.len()).collect();
    orden.sort_by_key(|&i| preferencia(&v[i]));
    for (k, &i) in orden.iter().enumerate() {
        let igual = orden[..k].iter().find(|&&j| v[j].igual_que.is_none() && !v[j].obra.retractado && el_mismo(&v[i], &v[j])).map(|&j| v[j].n);
        v[i].igual_que = igual;
    }
}

fn el_mismo(a: &Estudio, b: &Estudio) -> bool {
    if a.revision != b.revision {
        return false;
    }
    let (ra, rb) = (registros(&a.texto), registros(&b.texto));
    if !ra.is_empty() && ra == rb {
        return true;
    }
    // el mismo resumen con pocos cambios, aunque lo firme otra persona (entre 100 resúmenes de seis temas, el mayor parecido fue 0,33)
    let (pa, pb) = (palabras(&a.obra.referencia.resumen), palabras(&b.obra.referencia.resumen));
    let juntas = pa.intersection(&pb).count();
    if pa.len() >= 30 && juntas * 2 >= pa.len() + pb.len() - juntas {
        return true;
    }
    let (qa, qb) = (primer_apellido(&a.obra.referencia.autores), primer_apellido(&b.obra.referencia.autores));
    if qa.is_empty() || qa != qb {
        return false;
    }
    let (ta, tb) = (terminos(&a.obra.referencia.titulo), terminos(&b.obra.referencia.titulo));
    let comunes = ta.iter().filter(|t| tb.contains(t)).count();
    if comunes * 10 >= 8 * (ta.len() + tb.len() - comunes).max(1) {
        return true;
    }
    let cifra = |m: &str| m.chars().filter(|c| c.is_ascii_digit()).collect::<String>();
    let (ma, mb) = (cifra(&a.muestra), cifra(&b.muestra));
    ma.len() >= 3 && ma == mb && comunes >= 3
}

fn palabras(t: &str) -> std::collections::HashSet<String> {
    normalizar(t).split(|c: char| !c.is_alphanumeric()).filter(|w| w.chars().count() >= 4).map(String::from).collect()
}

/// Números de registro de ensayos y de revisiones que nombra el texto.
fn registros(t: &str) -> Vec<String> {
    static RE: OnceLock<Regex> = OnceLock::new();
    let re = RE.get_or_init(|| Regex::new(r"\b(NCT\d{8}|ISRCTN\d{8}|ACTRN\d{14}|DRKS\d{8}|CRD42\d{6,12}|ChiCTR[-\w]*\d{6,}|IRCT\w*\d{8,}\w*|UMIN\d{9}|NTR\d{3,5})\b").expect("patrón"));
    let mut v: Vec<String> = re.find_iter(t).map(|m| m.as_str().to_uppercase()).collect();
    v.sort();
    v.dedup();
    v
}

fn primer_apellido(autores: &str) -> String {
    normalizar(autores.split([';', ',']).next().unwrap_or("").trim())
}

#[cfg(test)]
mod pruebas {
    use super::*;

    fn e(n: usize, postura: &str, titulo: &str, autores: &str) -> Estudio {
        let mut e = Estudio { n, postura: postura.into(), ..Default::default() };
        e.obra.referencia.titulo = titulo.into();
        e.obra.referencia.autores = autores.into();
        e
    }

    #[test]
    fn el_mismo_resumen_con_otra_firma_es_el_mismo_estudio() {
        let texto: String = (0..40).map(|i| format!("palabra{i} ")).collect();
        let mut v = vec![e(1, "apoya", "Un título", "Uno, A."), e(2, "apoya", "Otro distinto", "Dos, B."), e(3, "apoya", "Tercero", "Tres, C.")];
        v[0].obra.referencia.resumen = texto.clone();
        v[1].obra.referencia.resumen = texto.replace("palabra1 ", "cambiada ");
        v[2].obra.referencia.resumen = texto.replace("palabra", "otracosa");
        senalar_repetidos(&mut v);
        assert_eq!(v.iter().map(|x| x.igual_que).collect::<Vec<_>>(), vec![None, Some(1), None]);
    }

    #[test]
    fn cuenta_aparte_las_revisiones_y_no_cuenta_lo_retractado_ni_lo_repetido() {
        let mut v: Vec<Estudio> = (1..=5).map(|n| e(n, if n < 4 { "apoya" } else { "no_apoya" }, &format!("Título distinto número {n} palabra{n}"), &format!("Autora{n}, A."))).collect();
        v.push(e(6, "mixto", "Una revisión de todo", "Otra, B."));
        v[5].revision = true;
        v.push(e(7, "apoya", "Un estudio retirado", "Mala, C."));
        v[6].obra.retractado = true;
        v.push(e(8, "no_responde", "Nada que ver", "Lejana, D."));
        v[1].obra.preprint = true;
        senalar_repetidos(&mut v);
        let b = contar(&v);
        assert_eq!((b.estudios.total, b.estudios.apoya.clone(), b.estudios.no_apoya.clone(), b.estudios.bastan), (5, vec![1, 2, 3], vec![4, 5], true));
        assert_eq!((b.estudios.preprints.clone(), b.revisiones.mixto.clone(), b.revisiones.bastan), (vec![2], vec![6], false));
        assert_eq!((b.retractados, b.no_responden, b.repetidos), (vec![7], vec![8], vec![]));
    }

    #[test]
    fn el_mismo_estudio_cuenta_una_vez_y_gana_el_publicado() {
        let mut v = vec![
            e(1, "apoya", "Loneliness and mortality in older adults: a cohort study", "Pérez, Ana; Ruiz, B."),
            e(2, "apoya", "Loneliness and mortality in older adults: cohort study", "Perez, A."),
            e(3, "apoya", "Another trial of something", "Gómez, C."),
            e(4, "mixto", "Secondary analysis of moods", "Distinta, D."),
            e(5, "apoya", "Loneliness and mortality in older adults: a cohort study", "Otra, Z."),
        ];
        v[0].obra.preprint = true;
        v[2].texto = "Registered as NCT01234567.".into();
        v[3].texto = "Trial NCT01234567 follow-up.".into();
        senalar_repetidos(&mut v);
        assert_eq!(v.iter().map(|e| e.igual_que).collect::<Vec<_>>(), [Some(2), None, None, Some(3), None]);
        assert_eq!(contar(&v).estudios.total, 3);
        // la misma muestra de la misma persona, con títulos parecidos
        let mut v = vec![e(1, "apoya", "Vitamin D trial effects on mood scores", "Lee, K."), e(2, "apoya", "Vitamin D trial effects upon sleep and mood", "Lee, K.")];
        (v[0].muestra, v[1].muestra) = ("1,204 women".into(), "N = 1204".into());
        senalar_repetidos(&mut v);
        assert_eq!(v[1].igual_que, Some(1));
    }
}
