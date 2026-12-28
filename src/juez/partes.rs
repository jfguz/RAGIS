//! «El de Howard tuvo 13.765 participantes, mientras que el de Sutin tuvo 4.632 [4][5]»: cada mitad sale de un artículo, y
//! ningún pasaje dice las dos. Se comprueba cada una por su lado, y la frase vale si valen las dos.
use super::{con_apoyo, localizar, Juicio, Pieza, Veredicto};
use crate::ia::Ia;
use regex::Regex;
use std::sync::OnceLock;

/// Las dos mitades de una frase que contrapone dos cosas, si cada una se entiende sola.
fn mitades(frase: &str) -> Option<[String; 2]> {
    static RE: OnceLock<Regex> = OnceLock::new();
    let re = RE.get_or_init(|| Regex::new(r"(?i)\s*[,;]\s*(?:mientras que|en tanto que|en cambio,?|whereas|while|enquanto|ao passo que)\s+").expect("patrón"));
    let mut cortes = re.find_iter(frase);
    let m = cortes.next()?;
    // con tres partes ya no se sabe qué se compara con qué
    if cortes.next().is_some() {
        return None;
    }
    let v = [frase[..m.start()].trim(), frase[m.end()..].trim()];
    // «…, mientras que el segundo no» necesita la otra mitad para entenderse
    let sola = |t: &str| t.split_whitespace().count() >= 4 && t.chars().any(|c| c.is_ascii_digit());
    v.iter().all(|t| sola(t)).then(|| v.map(|t| format!("{}.", t.trim_end_matches('.'))))
}

/// ¿Dice algún pasaje cada mitad?
pub(super) async fn por_mitades(ia: &Ia, afirmacion: &str, pasajes: &[Pieza<'_>]) -> Result<Option<Juicio>, String> {
    let Some(ms) = mitades(afirmacion) else { return Ok(None) };
    let mut primero = None;
    for m in &ms {
        let mut vale = None;
        for (i, p) in pasajes.iter().enumerate().take(3) {
            let (_, apoyo) = localizar(ia, m, &[p.texto]).await;
            let j = con_apoyo(ia, m, std::slice::from_ref(p), 0, apoyo).await?;
            if j.veredicto == Veredicto::Respalda {
                vale = Some(Juicio { pasaje: i, ..j });
                break;
            }
        }
        match vale {
            None => return Ok(None),
            Some(j) => primero = primero.or(Some(j)),
        }
    }
    Ok(primero)
}

#[cfg(test)]
mod pruebas {
    use super::mitades;

    #[test]
    fn solo_se_parte_lo_que_se_entiende_solo() {
        let [a, b] = mitades("El estudio de Howard incluyó a 13.765 participantes en total, mientras que el estudio de Sutin incluyó a 4.632 participantes.").unwrap();
        assert_eq!((a.as_str(), b.as_str()), ("El estudio de Howard incluyó a 13.765 participantes en total.", "el estudio de Sutin incluyó a 4.632 participantes."));
        assert!(mitades("Howard's study included 13,765 people, whereas Sutin's study included 4,632.").is_some());
        for t in ["El 61 % tenía sentido de vida, mientras que el resto no.", "El alfa fue de 0,71 y el omega de 0,75.", "Fue de 10 en el grupo A, mientras que en el B fue de 12, mientras que en el C fue de 14."] {
            assert!(mitades(t).is_none(), "{t}");
        }
    }
}
