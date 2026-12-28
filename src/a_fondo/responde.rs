//! ¿Lo leído contesta la pregunta, o solo habla de algo cercano? «Quien tenía más propósito a los 63 tuvo menos demencia» no dice
//! si el propósito cambia con la edad.
use super::*;

const CONTESTA: &str = "Te doy una PREGUNTA y lo que dice un ARTÍCULO. Di si lo que dice contesta la PREGUNTA.
- a_pregunta: lo que se quiere saber, en pocas palabras: qué cosa y según qué, o de qué escala o grupo.
- b_articulo: lo que informa el artículo, igual de corto: qué cosa y según qué.
- c_contesta: «sí» si informa de eso mismo, entero o en parte, aunque diga que no hay relación, use otras palabras u otro idioma. «no» si relaciona otras cosas, si la cosa preguntada solo aparece como causa o como dato de paso, si es de otra escala, o si solo cuenta qué quiso estudiar.";

// Preguntarle si relaciona A con B le hacía decir que sí a casi todo (13 de 24). Que escriba qué relaciona, y lo compara el programa (19 de 24).
const PAREJAS: &str = "Te doy lo que DICE un artículo científico. Escribe en «parejas» qué resultados cuenta (de uno a tres), cada uno como una pareja de cosas:
- a_que: lo que se midió y resulta distinto, igual o asociado. Con las palabras del texto, corto y sin cifras.
- b_segun: aquello según lo cual cambia, se compara o se asocia: otra variable, unos grupos, el paso del tiempo o de los años, un tratamiento. Con las palabras del texto, corto y sin cifras. Vacío si no compara nada.
No cuentes de quiénes era la muestra, en qué momento se midió ni por qué se ajustó.";

/// Las parejas (qué, según qué): ¿alguna es la de la pregunta, en cualquier orden?
pub(super) fn son_esas(parejas: &[(String, String)], cosas: &[Vec<String>]) -> bool {
    let [a, b] = cosas else { return true };
    parejas.is_empty() || parejas.iter().any(|(x, y)| (dos::la_nombra(x, a) && dos::la_nombra(y, b)) || (dos::la_nombra(x, b) && dos::la_nombra(y, a)))
}

impl Lector<'_> {
    /// Las cosas que junta la pregunta, cada una con todos sus nombres.
    pub(super) async fn cosas_de(&mut self, pregunta: &str) -> Result<Vec<Vec<String>>, String> {
        let mut v = vec![];
        for x in self.nombres.cosas(self.ia, pregunta).await? {
            v.push(self.nombres.de(self.ia, &x).await?.iter().cloned().chain(tema::equivalentes(&x)).collect());
        }
        Ok(v)
    }

    /// Lo que dice, ¿contesta la pregunta? `mira_parejas`: también si relaciona las dos cosas por las que se pregunta.
    pub(super) async fn contesta(&mut self, pregunta: &str, a: &Aporte, mira_parejas: bool) -> Result<bool, String> {
        let dice = if a.dice.is_empty() { a.literales() } else { a.dice.clone() };
        let forma = json!({"type": "object", "required": ["a_pregunta", "b_articulo", "c_contesta"], "properties": {"a_pregunta": {"type": "string"}, "b_articulo": {"type": "string"}, "c_contesta": {"type": "string", "enum": ["sí", "no"]}}});
        let dudosa = match self.ia.json_con_forma(CONTESTA, &format!("PREGUNTA: {pregunta}\nARTÍCULO: «{}». Dice: {}", a.titulo.chars().take(200).collect::<String>(), dice.chars().take(900).collect::<String>()), 200, forma).await {
            Err(e) if e == SIN_FORMATO => return Ok(true),
            r => r?["c_contesta"] == "no",
        };
        if dudosa && !mira_parejas {
            return Ok(false);
        }
        let mut cosas = self.cosas_de(pregunta).await?;
        // «más propósito se asoció con menos soledad de la esperada» habla de soledad y propósito, aunque el modelo se quede con el
        // título («… mitiga la desconexión digital») y diga que no: si la frase une las dos cosas, deciden las parejas
        if dudosa && !otra::las_une(&dice, &cosas) {
            return Ok(false);
        }
        if cosas.len() != 2 || !mira_parejas {
            return Ok(!dudosa);
        }
        let id = a.doc_id;
        let entero = texto::normalizar(&self.app.bd(move |c| Ok(biblioteca::pasajes_de(c, id)?)).await.unwrap_or_default().iter().map(|p| p.texto.as_str()).collect::<Vec<_>>().join(" "));
        cosas.iter_mut().for_each(|n| n.extend(otra::siglas(&entero, n)));
        let pareja = json!({"type": "object", "required": ["a_que", "b_segun"], "properties": {"a_que": {"type": "string"}, "b_segun": {"type": "string"}}});
        let forma = json!({"type": "object", "required": ["parejas"], "properties": {"parejas": {"type": "array", "minItems": 1, "maxItems": 3, "items": pareja}}});
        let r = match self.ia.json_con_forma(PAREJAS, &format!("DICE: {}", dice.chars().take(900).collect::<String>()), 260, forma).await {
            Err(e) if e == SIN_FORMATO => return Ok(!dudosa),
            r => r?,
        };
        let campo = |x: &Value, k: &str| x[k].as_str().unwrap_or("").to_string();
        let v: Vec<(String, String)> = r["parejas"].as_array().into_iter().flatten().map(|x| (campo(x, "a_que"), campo(x, "b_segun"))).collect();
        Ok(son_esas(&v, &cosas) && !(dudosa && v.is_empty()))
    }
}

#[cfg(test)]
mod pruebas {
    use super::*;

    #[test]
    fn solo_vale_si_relaciona_lo_que_se_pregunta() {
        let cosas = [vec!["sentido de vida".to_string(), "purpose in life".into(), "loss of meaning".into()], vec!["edad".to_string(), "age".into(), "ciclo vital".into()]];
        let p = |v: &[(&str, &str)]| son_esas(&v.iter().map(|(a, b)| (a.to_string(), b.to_string())).collect::<Vec<_>>(), &cosas);
        assert!(p(&[("el nivel de sentido de vida", "el ciclo vital")]) && p(&[("la edad", "purpose")]));
        assert!(!p(&[("el sentido de vida (pérdida de significado)", "tras la remisión de la depresión"), ("persistía", "en el tiempo (a los 2 y 6 años)")]));
        assert!(!p(&[("sentido de vida", "desconexión digital"), ("soledad residual", "mayor propósito")]));
        assert!(p(&[]) && son_esas(&[("x".into(), "y".into())], &cosas[..1]), "sin dos cosas no hay nada que comparar");
    }
}
