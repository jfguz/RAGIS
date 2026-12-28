//! Elegir entre unas opciones, con la seguridad del modelo: a veces dice «no» por muy poco, y la palabra sola no lo cuenta.
use super::{json_de, reintentable, Ia, Pedido, SIN_FORMATO};
use serde_json::{json, Value};
use std::time::Duration;

/// Cuánto más probable ve el modelo la primera opción que todas las demás juntas (logaritmo de la razón: 0 es empate).
/// `d` son las letras que fue escribiendo, cada una con las que pudo haber escrito. `None` si el servicio no lo dice.
pub(super) fn ventaja(d: &Value, clave: &str, opciones: &[&str]) -> Option<f64> {
    let mut escrito = String::new();
    for x in d.as_array()? {
        let sin: String = escrito.chars().filter(|c| !c.is_whitespace()).collect();
        if sin.ends_with(&format!("\"{clave}\":\"")) {
            let mut p = vec![0.0; opciones.len()];
            for y in x["top_logprobs"].as_array()? {
                let (t, l) = (y["token"].as_str()?.trim(), y["logprob"].as_f64()?);
                // «s» y «sí» empiezan igual: suman
                if let Some(i) = opciones.iter().position(|o| !t.is_empty() && (o.starts_with(t) || t.starts_with(o))) {
                    p[i] += l.exp();
                }
            }
            let resto: f64 = p[1..].iter().sum();
            return (p[0] + resto > 0.0).then(|| (p[0].max(1e-6) / resto.max(1e-6)).ln());
        }
        escrito.push_str(x["token"].as_str()?);
    }
    None
}

impl Ia {
    /// Una de `opciones`, y la ventaja de la primera (`None` si quien contesta no da probabilidades).
    pub async fn elegir(&self, sistema: &str, usuario: &str, clave: &str, opciones: &[&str]) -> Result<(String, Option<f64>), String> {
        let forma = json!({"type": "object", "properties": {clave: {"type": "string", "enum": opciones}}, "required": [clave]});
        for intento in 0..2 {
            let p = Pedido { sistema, usuario, temperatura: 0.0, maximo: Some(24), forma: Some(forma.clone()), insistir: intento > 0, puntuar: true };
            match self.pedir(p, None).await {
                Ok(d) => {
                    if let Some(x) = json_de(&d.texto).and_then(|j| j[clave].as_str().map(String::from)) {
                        return Ok((x, ventaja(&d.probabilidades, clave, opciones)));
                    }
                }
                Err(e) if intento == 0 && reintentable(&e) => tokio::time::sleep(Duration::from_secs(2)).await,
                Err(e) => return Err(e),
            }
        }
        Err(SIN_FORMATO.into())
    }
}

#[cfg(test)]
mod pruebas {
    use super::*;

    #[test]
    fn la_ventaja_se_lee_en_la_primera_letra_del_valor() {
        let t = |s: &str, top: &[(&str, f64)]| json!({"token": s, "logprob": -0.1, "top_logprobs": top.iter().map(|(a, b)| json!({"token": a, "logprob": b})).collect::<Vec<_>>()});
        // en el primer sitio también hay un «no» muy probable: no cuenta
        let d = json!([t("{\"", &[("no", -0.1)]), t("respuesta", &[]), t("\":", &[]), t(" \"", &[("no", -0.2)]), t("no", &[("no", -0.7), ("sí", -0.82), ("el", -2.82), ("s", -5.2)])]);
        let v = ventaja(&d, "respuesta", &["sí", "no", "el texto no lo dice"]).unwrap();
        assert!((v + 0.23).abs() < 0.02, "{v}");
        assert!(ventaja(&json!([]), "respuesta", &["sí", "no"]).is_none() && ventaja(&Value::Null, "respuesta", &["sí", "no"]).is_none());
    }
}
