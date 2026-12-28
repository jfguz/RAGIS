//! Antes de decir que un artículo «no habla de» algo se busca en todo su texto, también con las palabras de su idioma: los
//! pasajes más parecidos a la pregunta pueden no nombrar la mortalidad aunque el artículo la mida.
use crate::biblioteca::Pasaje;
use crate::ia::Ia;
use crate::texto;
use serde_json::json;
use std::collections::HashMap;

const COMO_SE_DICE: &str = "Te doy algo que se estudia en artículos científicos. Escribe con qué palabras puede aparecer en ellos: en inglés, en español y en portugués, con sus sinónimos habituales y, si la tiene, la forma contraria con la que también se mide (para la mortalidad, «survival» y «longevity»). Solo nombres de una a tres palabras, sin explicaciones ni conceptos que solo suelan ir unidos.";

/// Cómo se puede llamar cada cosa, preguntado una sola vez por recorrido.
#[derive(Default)]
pub struct Nombres(HashMap<String, Vec<String>>, HashMap<String, Vec<String>>);

impl Nombres {
    /// Los temas de una pregunta, también una sola vez.
    pub async fn cosas(&mut self, ia: &Ia, pregunta: &str) -> Result<Vec<String>, String> {
        if !self.1.contains_key(pregunta) {
            self.1.insert(pregunta.into(), super::dos::temas(ia, pregunta).await?);
        }
        Ok(self.1[pregunta].clone())
    }

    pub async fn de(&mut self, ia: &Ia, cosa: &str) -> Result<&[String], String> {
        let clave = llano(cosa);
        if !self.0.contains_key(&clave) {
            let forma = json!({"type": "object", "required": ["nombres"], "properties": {"nombres": {"type": "array", "items": {"type": "string"}, "minItems": 1, "maxItems": 12}}});
            let r = match ia.json_con_forma(COMO_SE_DICE, cosa, 160, forma).await {
                Err(e) if e == crate::ia::SIN_FORMATO => json!({}),
                r => r?,
            };
            let mut v = vec![clave.clone()];
            v.extend(r["nombres"].as_array().into_iter().flatten().filter_map(|x| x.as_str()).map(llano).filter(|x| x.chars().count() >= 4 && x.split(' ').count() <= 4));
            v.sort();
            v.dedup();
            self.0.insert(clave.clone(), v);
        }
        Ok(&self.0[&clave])
    }
}

/// Sin tildes, mayúsculas, signos ni artículos delante.
fn llano(t: &str) -> String {
    let n = texto::normalizar(t);
    let w: Vec<&str> = n.split(|c: char| !c.is_alphanumeric()).filter(|w| !w.is_empty()).collect();
    let sobran = w.iter().take_while(|w| ["el", "la", "los", "las", "un", "una", "the", "o", "a", "de", "del", "su", "menor", "mayor"].contains(*w)).count();
    w[sobran.min(w.len().saturating_sub(1))..].join(" ")
}

/// Cuántas veces nombra un texto alguna de estas palabras (al principio de palabra: «mortality» y «mortalityrate» no).
fn veces(texto_llano: &str, nombres: &[String]) -> usize {
    // «tres oleadas» y «three-wave»: el plural no cambia de qué se habla
    let singular = |n: &String| if n.len() > 5 { n.strip_suffix('s').unwrap_or(n).to_string() } else { n.clone() };
    nombres.iter().map(singular).map(|n| texto_llano.match_indices(n.as_str()).filter(|(i, _)| {
        let detras = texto_llano[i + n.len()..].chars().next();
        (*i == 0 || texto_llano[..*i].ends_with(' ')) && detras.is_none_or(|c| c == ' ' || c == 's')
    }).count()).sum()
}

/// ¿Nombra este texto alguna de las cosas que faltaban?
pub fn nombra(texto: &str, faltan: &[Vec<String>]) -> bool {
    let t = llano(texto);
    faltan.iter().any(|n| veces(&t, n) > 0)
}

/// Los pasajes que hablan de lo que faltaba, si cada cosa sale en al menos `menciones` (en un artículo entero hacen falta dos:
/// una mención suelta en la introducción no es hablar de ello).
pub fn que_lo_nombran(pasajes: &[Pasaje], faltan: &[Vec<String>], menciones: usize, cuantos: usize) -> Vec<Pasaje> {
    let llanos: Vec<String> = pasajes.iter().map(|p| llano(&p.texto)).collect();
    if faltan.is_empty() || faltan.iter().any(|n| llanos.iter().filter(|t| veces(t, n) > 0).count() < menciones) {
        return vec![];
    }
    // primero los que nombran más cosas de las que faltaban, y más veces
    let mut v: Vec<(usize, usize, usize)> = llanos.iter().enumerate().map(|(i, t)| {
        let n: Vec<usize> = faltan.iter().map(|x| veces(t, x)).collect();
        (n.iter().filter(|x| **x > 0).count(), n.iter().sum::<usize>().min(6), i)
    }).filter(|x| x.0 > 0).collect();
    v.sort_by_key(|x| (std::cmp::Reverse((x.0, x.1)), x.2));
    v.truncate(cuantos);
    v.sort_by_key(|x| x.2);
    v.into_iter().map(|x| pasajes[x.2].clone()).collect()
}

#[cfg(test)]
mod pruebas {
    use super::*;

    fn p(id: i64, texto: &str) -> Pasaje {
        Pasaje { id, doc_id: 1, titulo: String::new(), autores: String::new(), anio: None, pagina: Some(1), seccion: String::new(), texto: texto.into(), saltos: vec![] }
    }

    #[test]
    fn el_plural_no_cambia_de_que_se_habla() {
        assert!(nombra("Participants completed a three-wave survey.", &[vec!["tres oleadas".into(), "three waves".into()]]));
        assert!(nombra("Se hizo en tres oleadas.", &[vec!["tres oleadas".into()]]));
        assert!(!nombra("The waves were three meters high.", &[vec!["three waves".into()]]));
    }

    #[test]
    fn se_busca_en_el_idioma_del_articulo() {
        let v = [p(1, "Purpose in life predicts mortality."), p(2, "Mortality risk: all-cause mortality fell."), p(3, "Sleep was measured."), p(4, "Immortality is another matter.")];
        let mortalidad = vec!["mortalidad".to_string(), "mortality".into()];
        assert_eq!(que_lo_nombran(&v, std::slice::from_ref(&mortalidad), 2, 4).iter().map(|x| x.id).collect::<Vec<_>>(), [1, 2]);
        assert_eq!(que_lo_nombran(&v, std::slice::from_ref(&mortalidad), 2, 1).iter().map(|x| x.id).collect::<Vec<_>>(), [2], "el que más lo nombra");
        // una sola mención no basta, y tienen que estar todas las cosas
        assert!(que_lo_nombran(&v, &[vec!["sleep".into()]], 2, 4).is_empty());
        assert!(que_lo_nombran(&v, &[mortalidad, vec!["sleep".into()]], 2, 4).is_empty());
        assert_eq!(llano("La menor mortalidad"), "mortalidad");
    }
}
