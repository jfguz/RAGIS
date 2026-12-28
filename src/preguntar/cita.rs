//! La frase es cierta y la cita está al lado: pone una cifra que no está en el pasaje citado, pero sí en otro del mismo artículo.
//! Se cambia la cita, no la frase. Y a la frase sin cita se le busca la suya.
use super::{sin_citas, Apoyo, Frase};
use crate::ia::Ia;
use crate::juez::{self, Pieza, Veredicto};
use crate::texto;
use std::collections::HashSet;

/// Los pasajes que traen todas las cifras de la frase, el que más se le parece delante. Vacío si la frase no da ninguna.
fn con_las_cifras(afirmacion: &str, fuentes: &[Pieza<'_>], vale: impl Fn(usize) -> bool) -> Vec<usize> {
    // contra nada, las que faltan son todas las que tiene
    if juez::cifras_ausentes(afirmacion, &[]).is_empty() {
        return vec![];
    }
    let raices = |t: &str| -> HashSet<String> { texto::terminos(t).into_iter().map(|w| w.chars().take(5).collect()).collect() };
    let suyas = raices(afirmacion);
    let mut v: Vec<(usize, usize)> = fuentes
        .iter()
        .enumerate()
        .filter(|(i, p)| vale(*i) && juez::cifras_ausentes(afirmacion, &[p.texto]).is_empty())
        .map(|(i, p)| (i, raices(p.texto).intersection(&suyas).count()))
        .collect();
    v.sort_by_key(|(i, n)| (std::cmp::Reverse(*n), *i));
    v.into_iter().map(|(i, _)| i).collect()
}

/// Otro pasaje de los mismos artículos que dé esas cifras y diga la frase.
pub(super) async fn cambiar(ia: &Ia, f: &mut Frase, fuentes: &[Pieza<'_>]) -> Result<bool, String> {
    let afirmacion = sin_citas(&f.texto);
    // solo del mismo artículo: lo que dice otro no arregla esta cita
    let suya = |i: usize| !f.citas.contains(&(i + 1)) && !fuentes[i].de.is_empty() && f.citas.iter().any(|&c| fuentes[c - 1].de == fuentes[i].de);
    let otras = con_las_cifras(&afirmacion, fuentes, suya);
    for i in otras.into_iter().take(2) {
        let j = juez::juzgar(ia, &afirmacion, &[fuentes[i]]).await?;
        if j.veredicto == Veredicto::Respalda {
            f.texto = format!("{} [{}].", afirmacion.trim_end_matches(['.', ' ']), i + 1);
            f.citas = vec![i + 1];
            f.estado = j.veredicto.id().into();
            f.motivo = String::new();
            f.apoyo = Some(Apoyo { fuente: i + 1, texto: j.apoyo });
            return Ok(true);
        }
    }
    Ok(false)
}

/// Frase sin cita: se busca entre las fuentes la que da sus cifras o, si no da ninguna, la que más se le parece. Si la respalda, se le
/// pone la cita.
pub(super) async fn buscar(ia: &Ia, f: &mut Frase, fuentes: &[Pieza<'_>]) -> Result<(), String> {
    if fuentes.is_empty() {
        return Ok(());
    }
    let i = match con_las_cifras(&f.texto, fuentes, |_| true).first() {
        Some(&i) => i,
        None => juez::localizar(ia, &f.texto, &fuentes.iter().map(|p| p.texto).collect::<Vec<_>>()).await.0,
    };
    let j = juez::juzgar(ia, &f.texto, &[fuentes[i]]).await?;
    if j.veredicto == Veredicto::Respalda {
        f.texto = format!("{} [{}].", f.texto.trim_end_matches(['.', ' ']), i + 1);
        f.citas = vec![i + 1];
        f.estado = j.veredicto.id().into();
        f.cita_anadida = true;
        f.apoyo = Some(Apoyo { fuente: i + 1, texto: j.apoyo });
    }
    Ok(())
}

#[cfg(test)]
mod pruebas {
    use super::*;

    #[test]
    fn el_pasaje_que_da_todas_las_cifras() {
        let de = "«Sentido» (Pérez, 2024)";
        let fuentes = [
            Pieza { de, texto: "El 61% de los estudiantes identifica su sentido de vida y el 18% está en la incertidumbre." },
            Pieza { de: "«Otro» (Lee, 2020)", texto: "El 61%, el 18% y el 21% de los estudiantes, con sentido de vida, incertidumbre y vacío existencial." },
            Pieza { de, texto: "Tabla: 21% | 18% | 61%" },
            Pieza { de, texto: "El 61% de los estudiantes tiene sentido de vida, el 18% incertidumbre y el 21% vacío existencial." },
        ];
        let a = "El 61% tiene sentido de vida, el 18% está en la incertidumbre y el 21% en el vacío existencial.";
        assert_eq!(con_las_cifras(a, &fuentes, |i| fuentes[i].de == de), vec![3, 2]);
        assert!(con_las_cifras("Los estudiantes tienen sentido de vida.", &fuentes, |_| true).is_empty());
        assert!(con_las_cifras("El 62% tiene sentido de vida.", &fuentes, |_| true).is_empty());
    }
}
