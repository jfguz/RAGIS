//! «¿Qué patrones se identificaron y en qué proporción?»: el artículo los enumera en una frase, «A (41,8 %), B (29,7 %) y C (28,5 %)», y el
//! modelo contaba uno solo, o ninguno, sin decir que había más. Si la respuesta se deja alguno, se da la frase entera.
use super::{ajena, dato, sin_citas, traducir, Apoyo, Contexto, Frase};
use crate::ia::Ia;
use crate::juez::{self, Cifra, Veredicto};
use crate::texto;
use regex::Regex;
use std::collections::HashSet;
use std::sync::OnceLock;

/// ¿Pide que se digan todos los que hay?
fn pide_todos(pregunta: &str) -> bool {
    static RE: OnceLock<Regex> = OnceLock::new();
    RE.get_or_init(|| Regex::new(r"\b(patrones|perfiles|clases|grupos|trayectorias|tipos|factores|categorias|temas|dimensiones|subescalas|componentes|niveles|padroes|perfis|trajetorias|fatores|patterns|profiles|classes|groups|trajectories|types|factors|categories|themes|dimensions|subscales|components|levels)\b").expect("patrón"))
        .is_match(&texto::normalizar(pregunta))
}

/// Las cifras que una frase da entre paréntesis detrás de cada cosa, si enumera al menos tres.
fn enumera(frase: &str) -> Vec<Cifra> {
    static RE: OnceLock<Regex> = OnceLock::new();
    let re = RE.get_or_init(|| Regex::new(r"\p{L}[\p{L}’'-]*\s*\((?:n\s*=\s*)?(\d[^()]{0,30})\)").expect("patrón"));
    let v: Vec<Cifra> = re.captures_iter(frase).filter_map(|c| juez::cifras(&c[1], false).into_iter().next()).collect();
    if v.len() < 3 || frase.contains('|') { vec![] } else { v }
}

fn raices(t: &str) -> HashSet<String> {
    texto::terminos(t).iter().map(|x| x.chars().take(5).collect()).collect()
}

const CONTESTA: &str = "¿Da la FRASE lo que pide la PREGUNTA? «sí»: enumera justo las cosas por las que se pregunta, del mismo estudio y las mismas personas. «no»: enumera otras.";

pub(super) async fn mirar(ia: &Ia, pregunta: &str, ctx: &Contexto, v: &mut Vec<Frase>) -> Result<(), String> {
    if !pide_todos(pregunta) {
        return Ok(());
    }
    let dichas: Vec<Cifra> = v.iter().filter(|f| !f.quitada).flat_map(|f| juez::cifras(&sin_citas(&f.texto), false)).collect();
    let clase = dato::clase_de_cifra(pregunta);
    let suyas = raices(pregunta);
    let mut mejor: Option<(usize, usize, String, Vec<Cifra>)> = None;
    for (i, e) in ctx.fuentes.iter().enumerate() {
        for f in texto::frases(&e.pasaje.texto).into_iter().filter(|f| !ajena::es_ajena(f, &e.pasaje.seccion)) {
            let todas = enumera(&f);
            let dadas = todas.iter().filter(|c| dichas.iter().any(|d| d.igual(c))).count();
            // que falte alguna; y que sea de lo que se hablaba: ya dio otra de la misma lista, o se pedía esa clase de cifra
            if todas.is_empty() || dadas == todas.len() || dadas == 0 && !clase.is_some_and(|c| c.is_match(&f)) {
                continue;
            }
            let puntos = dadas * 10 + raices(&f).intersection(&suyas).count();
            if mejor.as_ref().is_none_or(|m| puntos > m.1) {
                mejor = Some((i + 1, puntos, f, todas));
            }
        }
    }
    let Some((n, _, frase, todas)) = mejor else { return Ok(()) };
    if ia.elegir(CONTESTA, &format!("PREGUNTA: {pregunta}\nFRASE: {frase}"), "respuesta", &["sí", "no"]).await?.0 != "sí" {
        return Ok(());
    }
    let limpia = frase.trim().trim_end_matches('.');
    let suya = if super::idioma(limpia) == ctx.idioma { Some(limpia.to_string()) } else { traducir::traducida(ia, limpia, ctx.idioma).await? };
    let texto = match suya {
        Some(t) => format!("{} [{n}].", t.trim_end_matches('.')),
        None => super::cifra::al_pie(ctx.idioma, limpia, n),
    };
    // lo que solo contaba una parte de la lista ya está dicho; y si se había abstenido, ya no
    let negativa = texto::normalizar(super::negativa(ctx.idioma));
    for f in v.iter_mut() {
        let c = juez::cifras(&sin_citas(&f.texto), false);
        if texto::normalizar(&f.texto).trim() == negativa.trim() || !c.is_empty() && c.iter().all(|x| todas.iter().any(|t| t.igual(x))) {
            f.quitada = true;
        }
    }
    v.insert(0, Frase { texto, citas: vec![n], estado: Veredicto::Respalda.id().into(), apoyo: Some(Apoyo { fuente: n, texto: frase }), ..Default::default() });
    Ok(())
}

#[cfg(test)]
mod pruebas {
    use super::*;

    #[test]
    fn enumera_con_su_cifra() {
        let f = "Three patterns were identified: a high pattern (41.8%), a moderate pattern with slight decline (29.7%), and a low stable pattern (28.5%).";
        assert_eq!(enumera(f).len(), 3);
        assert_eq!(enumera("Hubo tres grupos: alto (n = 66), medio (n = 47) y bajo (n = 45).").len(), 3);
        for no in ["El 41,8 % mejoró (p < .05).", "Smith (2019), Jones (2020) y Li (2021) lo vieron | a | b", "Dos: alto (40 %) y bajo (60 %)."] {
            assert!(enumera(no).is_empty(), "{no}");
        }
    }

    #[test]
    fn cuando_se_piden_todos() {
        assert!(pide_todos("¿Qué patrones de adherencia se identificaron?") && pide_todos("Which profiles were found?"));
        assert!(!pide_todos("¿Cuántos participantes hubo?"));
    }
}
