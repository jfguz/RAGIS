//! Cómo está escrita una columna de números: qué signo separa los miles y cuál los decimales. «1.200» son mil doscientos en una
//! tabla en español y uno con dos en una en inglés: leído al revés, cambia todos los resultados.

fn cifras(s: &str) -> bool {
    !s.is_empty() && s.bytes().all(|b| b.is_ascii_digit())
}

/// Lo que dice una columna de su propia forma de escribir.
#[derive(Debug, Default, Clone, Copy, PartialEq)]
struct Miles {
    /// Cuántos valores llevan el separador.
    con: usize,
    /// No puede ser otra cosa: lleva dos separadores, tiene decimales detrás, o convive con números de menos de mil sin separar.
    seguro: bool,
}

/// ¿Separa `m` los miles de toda la columna, con `d` para los decimales?
fn separa(v: &[&str], m: char, d: char) -> Option<Miles> {
    let mut x = Miles::default();
    let (mut menores, mut sin_separar) = (false, false);
    for s in v {
        let s = s.strip_prefix(['-', '+', '−']).unwrap_or(s);
        let (entera, decimal) = s.split_once(d).map_or((s, None), |(a, b)| (a, Some(b)));
        let g: Vec<&str> = entera.split(m).collect();
        if !g.iter().all(|x| cifras(x)) || decimal.is_some_and(|x| !cifras(x)) {
            return None;
        }
        if let [solo] = g[..] {
            menores |= (2..=3).contains(&solo.len()); // un 0 o un 1 sueltos también salen entre decimales
            sin_separar |= solo.len() > 3;
            continue;
        }
        if g[0].len() > 3 || g[0].starts_with('0') || g[1..].iter().any(|x| x.len() != 3) {
            return None;
        }
        x.con += 1;
        x.seguro |= g.len() > 2 || decimal.is_some();
    }
    x.seguro |= menores && !sin_separar;
    (x.con > 0).then_some(x)
}

/// ¿Hay en la columna decimales que no pueden ser miles, escritos con `d`?
fn decimales(v: &[&str], d: char) -> bool {
    let bien = |s: &&str| s.strip_prefix(['-', '+']).unwrap_or(s).split_once(d).map_or(cifras(s), |(a, b)| cifras(a) && cifras(b));
    v.iter().all(bien) && v.iter().any(|s| s.split_once(d).is_some_and(|(a, b)| b.len() != 3 || a.trim_start_matches('-').starts_with('0')))
}

/// Por cada columna, con qué signos está escrita: (el de los miles, el de los decimales). Solo lo que se sabe seguro, por ella
/// misma o por cómo están escritas las demás. `separador`: el que parte las celdas del archivo, si es de texto.
pub fn miles(columnas: &[Vec<&str>], separador: Option<char>) -> Vec<Option<(char, char)>> {
    let hay = |d| columnas.iter().any(|v| decimales(v, d));
    let (coma, punto) = (hay(','), hay('.'));
    columnas
        .iter()
        .map(|v| {
            // en un libro de Excel u OpenDocument los números ya vienen como números: «1.234» es uno con 234 milésimas
            let puntos = || separa(v, '.', ',').filter(|x| (separador.is_some() && (x.seguro || (coma && !punto))) || v.iter().any(|s| s.matches('.').count() > 1 || (s.contains('.') && s.contains(','))));
            let comas = || separa(v, ',', '.').filter(|x| x.seguro || (punto && !coma) || separador == Some(','));
            puntos().map(|_| ('.', ',')).or_else(|| comas().map(|_| (',', '.')))
        })
        .collect()
}

pub fn poner(s: &str, (m, d): (char, char)) -> String {
    s.chars().filter(|c| *c != m).map(|c| if c == d { '.' } else if c == '−' { '-' } else { c }).collect()
}

/// Todos sus valores tienen justo tres decimales: puede que el punto separe los miles y nada en el archivo lo aclare.
pub fn en_duda(v: &[&str]) -> bool {
    separa(v, '.', ',').is_some_and(|x| x.con >= 3 && x.con * 2 >= v.len())
}

#[cfg(test)]
mod pruebas {
    use super::*;

    fn una(v: &[&str], sep: Option<char>) -> Option<(char, char)> {
        miles(&[v.to_vec()], sep)[0]
    }

    #[test]
    fn miles_o_decimales() {
        let (es, en) = (Some(('.', ',')), Some((',', '.')));
        assert_eq!(una(&["1.200", "2.350", "980", "12.400"], Some(';')), es);
        assert_eq!(una(&["1,200", "2,350", "980", "12,400"], Some(';')), en);
        assert_eq!(una(&["1.200,50", "980,25", "12.400,10"], Some(';')), es);
        assert_eq!(una(&["1,200.50", "980.25"], Some(',')), en);
        assert_eq!(una(&["1.234.567", "2.345"], Some(';')), es);
        assert_eq!(una(&["1,200", "2,350"], Some(',')), en, "con coma entre celdas, la de dentro no hace de decimal");
        // decimales de verdad
        for v in [["1.2", "2.35", "980"], ["0.345", "1.234", "2.100"], ["1.234", "2.345", "3"], ["3,5", "4,25", "5"], ["1.200", "2.350", "4.100"], ["-1.5", "2.125", "3.250"]] {
            assert_eq!(una(&v, Some(';')), None, "{v:?}");
        }
        assert_eq!(una(&["1.234", "2.345", "980"], None), None, "en Excel ya son números");
        assert_eq!(una(&["1.234.567", "2.345", "980"], None), es, "salvo que sean texto");
        assert_eq!(una(&["1200", "1.350", "980"], Some(';')), None);
        // lo aclara otra columna
        assert_eq!(miles(&[vec!["1.200", "2.350"], vec!["3,5", "4,25"]], Some(';'))[0], es);
        assert_eq!(miles(&[vec!["1.200", "2.350"], vec!["3.5", "4.25"]], Some(';'))[0], None);
        assert_eq!((poner("1.200,50", ('.', ',')), poner("-1,234,567", (',', '.'))), ("1200.50".into(), "-1234567".into()));
        assert!(en_duda(&["1.200", "2.350", "4.100"]) && !en_duda(&["1.2", "2.350", "4.100"]) && !en_duda(&["0.200", "0.350", "0.100"]));
    }
}
