//! Una frase que salió en el idioma del artículo, y no en el de la pregunta, se traduce. La de antes ya estaba confirmada con su
//! pasaje: se comprueba que la traducción diga lo mismo que ella.
use super::{ajena, cifra, idioma, sin_citas, Contexto, Frase};
use crate::ia::{Ia, SIN_FORMATO};
use crate::juez::{self, Pieza, Veredicto};
use serde_json::json;

/// El encargo va en el idioma de destino: pedido en español, el modelo devolvía a veces la frase tal cual.
fn encargo(de: &str, a: &str, frase: &str) -> (&'static str, &'static str, String) {
    let n = |es, en, pt| match de { "es" => es, "pt" => pt, _ => en };
    match a {
        "en" => (
            "You translate one sentence from an academic answer into English. Keep the figures, people's names, acronyms and scale names exactly as they are. Add nothing and leave nothing out.",
            "in_english",
            format!("Translate this {} sentence into English:\n«{frase}»", n("Spanish", "English", "Portuguese")),
        ),
        "pt" => (
            "Traduz para português uma frase de uma resposta académica. Mantém tal e qual os números, os nomes de pessoas, as siglas e os nomes das escalas. Não acrescentes nem retires nada.",
            "em_portugues",
            format!("Traduz esta frase do {} para português:\n«{frase}»", n("espanhol", "inglês", "português")),
        ),
        _ => (
            "Traduces al español una oración de una respuesta académica. Conserva tal cual las cifras, los nombres de personas, las siglas y los nombres de las escalas. No añadas nada ni quites nada.",
            "en_espanol",
            format!("Traduce esta oración del {} al español:\n«{frase}»", n("español", "inglés", "portugués")),
        ),
    }
}

/// Las siglas de tres letras o más («PIL», «MLQ») siguen en la traducción. Las de dos sí cambian: «IC» es «CI».
fn mismas_siglas(a: &str, b: &str) -> bool {
    let de = |t: &str| t.split(|c: char| !c.is_alphanumeric()).filter(|w| w.chars().filter(|c| c.is_uppercase()).count() >= 3).map(String::from).collect::<std::collections::BTreeSet<_>>();
    de(a) == de(b)
}

fn habla_de_asociacion(t: &str) -> bool {
    let t = crate::texto::normalizar(t);
    ["asoci", "associ", "correl", "relacion", "related", "relate", "predi", "vincul", "linked"].iter().any(|x| t.contains(x))
}

/// Frases que se traducen de una respuesta: es raro que haya más de dos.
const MAXIMO: usize = 4;

/// Está confirmada, es de RAGIS (no una cita literal) y no está en el idioma de la pregunta.
fn en_otro(f: &Frase, en: &str) -> bool {
    let t = sin_citas(&f.texto);
    !f.quitada && f.estado == Veredicto::Respalda.id() && f.apoyo.is_some() && !t.contains(['«', '“']) && t.split_whitespace().count() > 6 && idioma(ajena::sin_atribuir(&t)) != en
}

/// `base`, dicha en el idioma `a`. `None` si no se supo traducir sin cambiar una cifra, una sigla o lo que dice.
pub(crate) async fn traducida(ia: &Ia, base: &str, a: &str) -> Result<Option<String>, String> {
    let (sistema, campo, pide) = encargo(idioma(base), a, base);
    let forma = json!({"type": "object", "required": [campo], "properties": {campo: {"type": "string"}}});
    let r = match ia.json_con_forma(sistema, &pide, 300, forma).await {
        Err(e) if e == SIN_FORMATO => return Ok(None),
        r => r?,
    };
    let nueva = crate::texto::sin_llave_suelta(&sin_citas(r[campo].as_str().unwrap_or(""))).trim().trim_matches(['«', '»', '"', '“', '”']).trim_end_matches('.').to_string();
    let (antes, ahora) = (cifra::medidas(base), cifra::medidas(&nueva));
    let iguales = antes.len() == ahora.len() && antes.iter().all(|c| ahora.iter().any(|x| x.igual(c)));
    if nueva.is_empty() || idioma(&nueva) != a || !iguales || !mismas_siglas(base, &nueva) {
        return Ok(None);
    }
    let j = juez::con_apoyo(ia, &nueva, &[Pieza { de: "", texto: base }], 0, base.to_string()).await?;
    // «lo que ha llevado a eliminar ítems» ya lo dice la original: solo importa que la traducción no convierta una asociación en causa
    Ok((j.veredicto == Veredicto::Respalda || (j.motivo == juez::SOLO_ASOCIA && !habla_de_asociacion(base))).then_some(nueva))
}

pub(super) async fn al_idioma(ia: &Ia, ctx: &Contexto, v: &mut [Frase]) -> Result<(), String> {
    for f in v.iter_mut().filter(|f| en_otro(f, ctx.idioma)).take(MAXIMO) {
        let Some(a) = f.apoyo.clone() else { continue };
        let limpia = sin_citas(&f.texto);
        let base = ajena::sin_atribuir(&limpia).trim();
        if let Some(nueva) = traducida(ia, base, ctx.idioma).await? {
            let citas: String = f.citas.iter().map(|c| format!("[{c}]")).collect();
            f.texto = if f.de_otros { ajena::atribuida(ctx.idioma, &nueva, a.fuente) } else { format!("{nueva} {citas}.") };
        }
    }
    Ok(())
}

#[cfg(test)]
mod pruebas {
    use super::*;
    use crate::preguntar::Apoyo;

    #[test]
    fn cual_se_traduce() {
        let f = |t: &str| Frase { texto: t.into(), estado: "respalda".into(), apoyo: Some(Apoyo { fuente: 1, texto: String::new() }), ..Default::default() };
        let es = "Diversas investigaciones han sugerido la modificación de la cantidad de ítems del PIL";
        assert!(en_otro(&f(&format!("{es} [1].")), "en") && !en_otro(&f(&format!("{es} [1].")), "es"));
        // la coletilla está en inglés, y la frase no
        assert!(en_otro(&f(&format!("{es} (from other studies, cited in [1]).")), "en"));
        assert!(!en_otro(&f("The article puts it this way: “Diversas investigaciones han sugerido la modificación de los ítems” [1]."), "en"), "lo literal no se toca");
        assert!(!en_otro(&Frase { estado: "no_consta".into(), ..f(es) }, "en"));
        assert!(!en_otro(&f("α = ,89 en el PIL [1]."), "en"), "tan corta no se sabe");
    }

    #[test]
    fn una_asociacion_no_se_traduce_como_causa() {
        assert!(habla_de_asociacion("El propósito se asoció con menos mortalidad") && habla_de_asociacion("Purpose was linked to longevity"));
        assert!(!habla_de_asociacion("Se ha modificado el número de ítems, lo que ha llevado a eliminar algunos"));
    }

    #[test]
    fn las_siglas_no_cambian() {
        assert!(!mismas_siglas("los ítems del PIL", "the items in the PIS") && mismas_siglas("los ítems del PIL (IC 95 %)", "the PIL items (95% CI)"));
    }
}
