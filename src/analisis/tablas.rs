//! Cifras que están en las celdas de una tabla: qué es cada una lo dice el nombre de su columna, y de qué, el de su fila.
use super::{numero, Estadistico};
use crate::biblioteca::Pasaje;

/// Tipo y nombre del dato según el rótulo de la columna.
fn columna(rotulo: &str) -> Option<(&'static str, &'static str)> {
    let r = rotulo.trim();
    // «Model 1 HR», «Total sample M (SD)»: decide lo último
    let fin = r.rsplit(' ').next().unwrap_or(r).trim_matches(|c: char| matches!(c, '(' | ')' | '.' | ','));
    let n = crate::texto::normalizar(r);
    let hay = |x: &str| n.split(|c: char| !c.is_alphanumeric()).any(|p| p == x);
    Some(match fin {
        "p" | "P" => ("p", "Valor p"),
        "HR" | "OR" | "RR" | "IRR" | "aOR" | "aHR" => ("or", "Razón (OR, RR, HR)"),
        "β" | "Beta" | "beta" | "ß" => ("beta", "Coeficiente β"),
        "B" | "b" => ("b", "Coeficiente b"),
        "r" => ("r", "Correlación r"),
        "SE" | "EE" => ("ee", "Error típico"),
        "SD" | "DE" | "DT" => ("de", "Desviación típica"),
        "M" | "Mean" | "Media" => ("media", "Media"),
        "n" | "N" => ("n", "Tamaño de muestra"),
        "t" => ("t", "Prueba t"),
        "α" | "Alpha" | "alpha" | "Alfa" | "alfa" => ("alfa", "Alfa de Cronbach"),
        "ω" | "Omega" | "omega" => ("omega", "Omega de McDonald"),
        _ if n.contains("cronbach") => ("alfa", "Alfa de Cronbach"),
        _ if n.contains("mcdonald") => ("omega", "Omega de McDonald"),
        _ if n.contains("95") && (hay("ci") || hay("ic") || n.contains("confidence interval")) && !hay("or") && !hay("hr") => ("ic", "Intervalo de confianza 95 %"),
        _ if n.ends_with("p-value") || n.ends_with("p value") || n.ends_with("valor p") => ("p", "Valor p"),
        _ => return None,
    })
}

pub(crate) fn celdas(l: &str) -> Vec<&str> {
    l.trim().trim_start_matches('|').trim_end_matches('|').split('|').map(str::trim).collect()
}

pub(crate) fn separador(l: &str) -> bool {
    l.starts_with('|') && l.contains("---") && l.chars().all(|c| matches!(c, '|' | '-' | ':' | ' '))
}

pub(super) fn estadisticos(p: &Pasaje) -> Vec<Estadistico> {
    let lineas: Vec<&str> = p.texto.lines().map(str::trim).filter(|l| !l.is_empty()).collect();
    let Some(s) = lineas.iter().position(|l| separador(l)).filter(|i| *i > 0) else { return vec![] };
    let rotulos: Vec<&str> = celdas(lineas[s - 1]);
    let titulo: String = lineas[..s - 1].join(" ").chars().take(120).collect();
    let mut v = vec![];
    // los rótulos de apartado («Modelo ajustado») encabezan las filas que siguen
    let mut apartado = String::new();
    for l in lineas[s + 1..].iter().take_while(|l| l.starts_with('|')) {
        let c = celdas(l);
        if c.iter().skip(1).all(|x| x.is_empty()) {
            apartado = c.first().map(|x| x.trim_end_matches(':').to_string()).unwrap_or_default();
            continue;
        }
        for (i, valor) in c.iter().enumerate().skip(1).filter(|(_, x)| !x.is_empty()) {
            let Some(rotulo) = rotulos.get(i) else { continue };
            let Some((tipo, nombre)) = columna(rotulo) else { continue };
            let limpio: String = valor.chars().filter(|c| c.is_ascii_digit() || matches!(c, '.' | ',' | '−' | '–' | '-')).collect();
            let (desde, hasta) = if tipo == "ic" {
                let Some((a, b)) = intervalo(valor) else { continue };
                (Some(a), Some(b))
            } else {
                // «0.35 (0.03)», «0.74***»: vale el primer número
                let primero = valor.split([' ', '(', '[', '*', '†', '⁎']).find(|x| x.chars().any(|c| c.is_ascii_digit())).unwrap_or(&limpio);
                let x = numero(primero.trim_start_matches(['<', '>', '=', '≤', '≥', 'b']), tipo == "n");
                if x.is_none() {
                    continue;
                }
                (x, None)
            };
            let imposible = desde.is_some_and(|x| (tipo == "p" && !(0.0..=1.0).contains(&x)) || (matches!(tipo, "alfa" | "omega" | "r") && x.abs() > 1.0));
            if imposible {
                continue;
            }
            let signo = if tipo == "p" && valor.starts_with(['<', '>', '≤', '≥']) { " " } else { " = " };
            let fila = [apartado.as_str(), c[0]].iter().filter(|x| !x.is_empty()).copied().collect::<Vec<_>>().join(" · ");
            v.push(Estadistico {
                tipo: tipo.into(),
                nombre: nombre.into(),
                texto: format!("{rotulo}{signo}{valor}"),
                valor: desde,
                hasta,
                pagina: p.pagina,
                pasaje_id: p.id,
                contexto: format!("{fila} — {titulo}"),
            });
        }
    }
    v
}

/// «[−0.41, −0.29]», «(0.86–0.97)», «0.30 a 0.58» → sus dos extremos.
pub(crate) fn intervalo(t: &str) -> Option<(f64, f64)> {
    static RE: std::sync::OnceLock<regex::Regex> = std::sync::OnceLock::new();
    let re = RE.get_or_init(|| regex::Regex::new(r"([-−–]?\s?\d*[.,]?\d+)\s*(?:,|;|–|—|-|\ba\b|\bto\b|\s)\s*([-−–]?\s?\d*[.,]?\d+)").expect("patrón"));
    let c = re.captures(t.trim().trim_matches(|c| matches!(c, '(' | ')' | '[' | ']')))?;
    let (a, b) = (numero(&c[1], false)?, numero(&c[2], false)?);
    (a <= b).then_some((a, b))
}

#[cfg(test)]
mod pruebas {
    use super::*;

    #[test]
    fn lee_las_celdas_con_su_fila_y_su_columna() {
        let t = "Table 2. Purpose and memory\n\n| Predictor | Model 1 HR | Model 1 95% CI | Model 1 p | Escala α |\n|---|---|---|---|---|\n| Ajustado |  |  |  |  |\n| Purpose | 0.85*** | (0.74–0.97) | <.001 | .91 |\n| Edad | 1.10 | [−0.2, 0.4] | 1.4 | 3 |";
        let p = Pasaje { id: 9, doc_id: 1, titulo: "x".into(), autores: String::new(), anio: None, pagina: Some(4), seccion: String::new(), texto: t.into(), saltos: vec![] };
        let v = estadisticos(&p);
        let de = |x: &str| v.iter().filter(|e| e.tipo == x).map(|e| (e.valor.unwrap(), e.hasta)).collect::<Vec<_>>();
        assert_eq!(de("or"), [(0.85, None), (1.10, None)]);
        assert_eq!(de("ic"), [(0.74, Some(0.97)), (-0.2, Some(0.4))]);
        assert_eq!(de("p"), [(0.001, None)]); // «1.4» no puede ser un valor p
        assert_eq!(de("alfa"), [(0.91, None)]);
        assert_eq!(v[0].contexto, "Ajustado · Purpose — Table 2. Purpose and memory");
        assert_eq!((v[0].texto.as_str(), v[2].texto.as_str()), ("Model 1 HR = 0.85***", "Model 1 p <.001"));
        assert!(estadisticos(&Pasaje { texto: "sin tabla".into(), ..p }).is_empty());
    }
}
