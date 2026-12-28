//! «El 10 % corresponde a mujeres con vacío existencial», leído de una tabla que reparte el 21 % del total entre hombres, mujeres y otros: ese
//! 10 % es de toda la muestra, y dentro del grupo son casi la mitad. La cuenta la hace el programa y la dice detrás de la frase.
use super::{sin_citas, Contexto, Frase};
use crate::analisis::tablas::{celdas, separador};
use crate::juez::Veredicto;
use crate::texto;
use regex::Regex;
use std::collections::HashSet;
use std::sync::OnceLock;

/// Una casilla que es parte del total de su fila.
#[derive(Debug, Clone, PartialEq)]
struct Parte {
    fila: String,
    parte: f64,
    total: f64,
}

fn porcentaje(t: &str) -> Option<f64> {
    t.trim().strip_suffix('%')?.trim().replace(',', ".").parse().ok()
}

fn raices(t: &str) -> HashSet<String> {
    texto::terminos(t).into_iter().map(|w| w.chars().take(6).collect()).collect()
}

/// Las filas en que las demás columnas suman la del total. Si cada columna fuera por su cuenta («de las mujeres, el 10 %»), no sumarían.
fn partes(t: &str) -> Vec<Parte> {
    static TOTAL: OnceLock<Regex> = OnceLock::new();
    let total = TOTAL.get_or_init(|| Regex::new(r"\b(total|totales|all|overall|global|geral)\b").expect("patrón"));
    let l: Vec<&str> = t.lines().map(str::trim).filter(|l| !l.is_empty()).collect();
    let Some(s) = l.iter().position(|l| separador(l)).filter(|i| *i > 0) else { return vec![] };
    let rotulos = celdas(l[s - 1]);
    let Some(k) = (1..rotulos.len()).find(|&i| total.is_match(&texto::normalizar(rotulos[i]))) else { return vec![] };
    let mut v = vec![];
    for f in l[s + 1..].iter().take_while(|l| l.starts_with('|')).map(|l| celdas(l)).filter(|f| f.len() == rotulos.len() && f.len() >= 4) {
        let Some(todo) = porcentaje(f[k]).filter(|x| (3.0..=95.0).contains(x)) else { continue };
        let otras: Option<Vec<f64>> = (1..f.len()).filter(|&i| i != k).map(|i| porcentaje(f[i]).or_else(|| matches!(f[i].trim(), "0" | "-" | "–" | "").then_some(0.0))).collect();
        let Some(otras) = otras else { continue };
        if (otras.iter().sum::<f64>() - todo).abs() <= 0.5 * (otras.len() + 1) as f64 && otras.iter().filter(|x| **x > 0.0).count() >= 2 {
            v.extend(otras.into_iter().filter(|x| *x > 0.0 && *x < todo).map(|parte| Parte { fila: f[0].trim().into(), parte, total: todo }));
        }
    }
    v
}

/// La parte de la que habla la frase: da su cifra, no la del total, y nombra su fila.
fn de_la_frase(f: &str, ps: &[Parte]) -> Option<Parte> {
    static RE: OnceLock<Regex> = OnceLock::new();
    let re = RE.get_or_init(|| Regex::new(r"(\d+(?:[.,]\d+)?)\s*%").expect("patrón"));
    let f = sin_citas(f);
    let dice: Vec<f64> = re.captures_iter(&f).filter_map(|c| c[1].replace(',', ".").parse().ok()).collect();
    let palabras = raices(&f);
    let nombra = |p: &Parte| { let suyas = raices(&p.fila); !suyas.is_empty() && suyas.iter().filter(|w| palabras.contains(*w)).count() * 2 > suyas.len() };
    ps.iter().find(|p| dice.contains(&p.parte) && !dice.contains(&p.total) && nombra(p)).cloned()
}

fn nota(idioma: &str, fuente: usize, p: &Parte) -> Frase {
    let n = |x: f64| { let t = format!("{x}"); if idioma == "en" { t } else { t.replace('.', ",") } };
    let (parte, total, dentro, fila) = (n(p.parte), n(p.total), (100.0 * p.parte / p.total).round(), &p.fila);
    let texto = match idioma {
        "en" => format!("That {parte}% is of the whole sample, not only of “{fila}” ({total}%): within that group it is about {dentro}%. RAGIS worked this out from the table [{fuente}]."),
        "pt" => format!("Esses {parte} % são de toda a amostra, não só de «{fila}» ({total} %): dentro desse grupo são cerca de {dentro} %. A conta é do RAGIS, com a tabela [{fuente}]."),
        _ => format!("Ese {parte} % es de toda la muestra, no solo de «{fila}» ({total} %): dentro de ese grupo es cerca del {dentro} %. La cuenta la hace RAGIS con la tabla [{fuente}]."),
    };
    Frase { texto, estado: "aviso".into(), citas: vec![fuente], ..Default::default() }
}

/// ¿Es una de estas notas? Al juntar las partes de una pregunta, se queda.
pub(crate) fn es(t: &str) -> bool {
    ["es de toda la muestra, no solo de", "is of the whole sample, not only of", "são de toda a amostra, não só de"].iter().any(|x| t.contains(x))
}

pub(super) fn aclarar(ctx: &Contexto, v: &mut Vec<Frase>) {
    let mut dichas: Vec<Parte> = vec![];
    let mut i = 0;
    while i < v.len() {
        let f = &v[i];
        i += 1;
        let Some(fuente) = f.apoyo.as_ref().map(|a| a.fuente).filter(|_| !f.quitada && f.estado == Veredicto::Respalda.id()) else { continue };
        let Some(e) = fuente.checked_sub(1).and_then(|k| ctx.fuentes.get(k)) else { continue };
        if let Some(p) = de_la_frase(&f.texto, &partes(&e.pasaje.texto)).filter(|p| !dichas.contains(p)) {
            v.insert(i, nota(ctx.idioma, fuente, &p));
            dichas.push(p);
            i += 1;
        }
    }
}

#[cfg(test)]
mod pruebas {
    use super::*;

    const TABLA: &str = "Tabla 1 Resultados generales y por género, PIL\n\n| Criterio | Proporción total | Hombres | Mujeres | LGBTQ+ |\n|---|---|---|---|---|\n| Vacío existencial | 21% | 10% | 10% | 1% |\n| Incertidumbre | 18% | 10% | 7% | 0 |\n| Sentido de vida claro | 61% | 32% | 29% | 1% |\n\nNota: elaboración propia";

    #[test]
    fn la_parte_y_su_total() {
        let ps = partes(TABLA);
        let p = de_la_frase("El 10% corresponde a mujeres en el criterio de vacío existencial [7].", &ps).unwrap();
        assert_eq!((p.parte, p.total), (10.0, 21.0));
        let t = nota("es", 7, &p).texto;
        assert_eq!(t, "Ese 10 % es de toda la muestra, no solo de «Vacío existencial» (21 %): dentro de ese grupo es cerca del 48 %. La cuenta la hace RAGIS con la tabla [7].");
        assert!(["es", "en", "pt"].iter().all(|i| es(&nota(i, 7, &p).texto)));
        // la misma cifra en otra fila tiene otro total
        assert_eq!(de_la_frase("El 10 % de los hombres estaba en incertidumbre [7].", &ps).unwrap().total, 18.0);
        // da el total, da los dos, o no dice de qué fila
        for t in ["El vacío existencial alcanza un 21% [7].", "Del 21 % con vacío existencial, el 10 % eran mujeres [7].", "El 10 % eran mujeres [7]."] {
            assert_eq!(de_la_frase(t, &ps), None, "{t}");
        }
    }

    #[test]
    fn si_no_suman_no_son_partes() {
        // cada columna es por su cuenta: de los hombres, el 20 %; de las mujeres, el 22 %
        assert!(partes("| Criterio | Total | Hombres | Mujeres |\n|---|---|---|---|\n| Vacío existencial | 21% | 20% | 22% |").is_empty());
        assert!(partes("| Criterio | Hombres | Mujeres | Otros |\n|---|---|---|---|\n| Vacío | 10% | 10% | 1% |").is_empty(), "sin columna del total");
        assert!(partes("Un párrafo con 10 % y 21 %.").is_empty());
    }
}
