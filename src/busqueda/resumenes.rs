//! El mismo resumen en español, inglés y portugués, como lo publican muchas revistas: las tres versiones se parecen por igual a la
//! pregunta, cuentan lo mismo y le quitan el sitio al cuerpo del artículo.
use crate::biblioteca::Pasaje;
use crate::literatura::consulta::idioma;
use std::collections::HashMap;

/// En qué idioma va el resumen que ya se eligió de cada documento.
#[derive(Default)]
pub(super) struct Resumenes(HashMap<i64, &'static str>);

impl Resumenes {
    /// ¿Es el resumen en otro idioma de un documento del que ya se cogió uno? Hay que pasarle los pasajes del mejor al peor.
    pub fn repite(&mut self, p: &Pasaje) -> bool {
        if p.seccion != "Resumen" || p.texto.chars().count() < 200 {
            return false;
        }
        let este = idioma(&p.texto);
        *self.0.entry(p.doc_id).or_insert(este) != este
    }
}

#[cfg(test)]
mod pruebas {
    use super::*;

    #[test]
    fn el_resumen_en_otro_idioma_no_ocupa_dos_sitios() {
        let es = "El presente trabajo estudia el sentido de la vida en los estudiantes de la universidad y su relación con el bienestar en una muestra de adultos. ".repeat(2);
        let en = "The present work examines meaning in life among students of the university and the relationship with well-being in a sample of adults. ".repeat(2);
        let p = |doc_id: i64, seccion: &str, texto: &str| Pasaje { doc_id, seccion: seccion.into(), texto: texto.into(), ..Default::default() };
        let mut r = Resumenes::default();
        let v: Vec<bool> = [p(1, "Resumen", &en), p(1, "Resumen", &es), p(1, "Método", &es), p(1, "Resumen", &en), p(2, "Resumen", &es), p(1, "Resumen", "Palabras clave: sentido de la vida")].iter().map(|x| r.repite(x)).collect();
        assert_eq!(v, [false, true, false, false, false, false]);
    }
}
