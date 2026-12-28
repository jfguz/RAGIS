//! El efecto absoluto: cuántas personas de cada 1000 cambian, a partir de una razón (OR, RR o HR) y del riesgo de quien no recibe la
//! intervención, que lo pone la persona. Se calcula de las cifras que se publican, para que quien lea la tabla pueda repetirlo. Como
//! en GRADE, el riesgo de partida se toma como exacto: el intervalo solo lleva la incertidumbre de la razón.
use super::Datos;
use crate::matriz;
use crate::util::{malo, Res};

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Absoluto {
    /// De cada 1000, cuántas más (o menos, si es negativo), y entre qué valores.
    pub valor: f64,
    pub li: f64,
    pub ls: f64,
}

/// El riesgo con la intervención, de cada 1000.
fn riesgo(medida: &str, basal: f64, razon: f64) -> f64 {
    let p = basal / 1000.0;
    1000.0
        * match medida {
            "OR" => razon * p / (1.0 - p + razon * p),
            "HR" => 1.0 - (1.0 - p).powf(razon),
            _ => (razon * p).min(1.0),
        }
}

pub fn calcular(d: &Datos) -> Option<Absoluto> {
    let basal = d.basal.filter(|b| *b > 0.0 && *b < 1000.0)?;
    let e = matriz::efecto(&d.efecto);
    let (v, (li, ls)) = (e.valor?, e.intervalo?);
    let de = |x: f64| riesgo(&e.medida, basal, x) - basal;
    ["OR", "RR", "HR"].contains(&e.medida.as_str()).then(|| Absoluto { valor: de(v), li: de(li), ls: de(ls) })
}

pub fn valido(d: &Datos) -> Res<()> {
    if d.basal_de.chars().count() > 300 {
        return Err(malo("Di en menos de 300 caracteres de dónde sale el riesgo de partida."));
    }
    match d.basal {
        None => Ok(()),
        Some(b) if !(b > 0.0 && b < 1000.0) => Err(malo("El riesgo de partida va de cada 1000 personas: un número entre 0 y 1000.")),
        Some(_) if calcular(d).is_none() => Err(malo("El efecto absoluto sale de un OR, un RR o un HR con su intervalo. Escríbelo así: RR = 0,71 [0,58; 0,87], o quita el riesgo de partida.")),
        Some(_) => Ok(()),
    }
}

fn numero(x: f64, en: bool) -> String {
    let t = if x.fract().abs() < 1e-9 { format!("{x:.0}") } else { format!("{x:.1}") };
    if en { t } else { t.replace('.', ",") }
}

impl Absoluto {
    /// «58 menos de cada 1000 [84 menos; 26 menos]»
    pub fn escrito(&self, en: bool) -> String {
        // con diferencias pequeñas, sin decimales se perdería el resultado
        let paso = if [self.valor, self.li, self.ls].iter().all(|x| x.abs() < 10.0) { 10.0 } else { 1.0 };
        let uno = |x: f64| {
            let r = (x * paso).round() / paso;
            let que = match (r < 0.0, r > 0.0, en) {
                (true, _, false) => " menos",
                (true, _, true) => " fewer",
                (_, true, false) => " más",
                (_, true, true) => " more",
                _ => "",
            };
            format!("{}{que}", numero(r.abs(), en))
        };
        let sep = if en { ", " } else { "; " };
        let ic = format!("[{}{sep}{}]", uno(self.li), uno(self.ls));
        if en { format!("{} per 1000 {ic}", uno(self.valor)) } else { format!("{} de cada 1000 {ic}", uno(self.valor)) }
    }
}

/// «58 menos de cada 1000 [84 menos; 26 menos], con un riesgo de partida de 200 de cada 1000 (grupos de control)»
pub fn frase(d: &Datos, en: bool) -> Option<String> {
    let (a, basal) = (calcular(d)?, numero(d.basal?, en));
    let de = if d.basal_de.trim().is_empty() { String::new() } else { format!(" ({})", d.basal_de.trim().trim_end_matches('.')) };
    Some(if en { format!("{}, with a baseline risk of {basal} per 1000{de}", a.escrito(en)) } else { format!("{}, con un riesgo de partida de {basal} de cada 1000{de}", a.escrito(en)) })
}

#[cfg(test)]
mod pruebas {
    use super::*;

    #[test]
    fn de_cada_1000() {
        let d = |efecto: &str, basal: f64| Datos { efecto: efecto.into(), basal: Some(basal), ..Default::default() };
        let di = |efecto: &str, basal: f64| calcular(&d(efecto, basal)).map(|a| a.escrito(false));
        // 200 × 0,71 = 142
        assert_eq!(di("RR = 0,71 [0,58; 0,87]", 200.0).unwrap(), "58 menos de cada 1000 [84 menos; 26 menos]");
        // 0,71 × 0,2 / (0,8 + 0,71 × 0,2) = 0,15074
        assert_eq!(di("OR = 0,71 [0,58; 0,87]", 200.0).unwrap(), "49 menos de cada 1000 [73 menos; 21 menos]");
        // 1 − 0,8^0,83 = 0,16907
        assert_eq!(di("HR = 0,83 [0,65; 1,10]", 200.0).unwrap(), "31 menos de cada 1000 [65 menos; 18 más]");
        assert_eq!(calcular(&d("RR = 1.20 [1.00, 1.50]", 5.0)).unwrap().escrito(true), "1 more per 1000 [0, 2.5 more]");
        // un riesgo no pasa de 1000, y sin intervalo o con otra medida no hay cuenta que hacer
        assert_eq!(di("RR = 3,00 [2,00; 4,00]", 400.0).unwrap(), "600 más de cada 1000 [400 más; 600 más]");
        for x in ["RR = 0,71", "g = 0,42 [0,18; 0,66]", ""] {
            assert!(di(x, 200.0).is_none() && valido(&d(x, 200.0)).is_err(), "{x}");
        }
        assert!(valido(&d("RR = 0,71 [0,58; 0,87]", 1000.0)).is_err() && valido(&Datos::default()).is_ok());
    }
}
