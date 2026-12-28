//! Agrupa los puntos de una red en comunidades (método de Lovaina) y nombra cada grupo con sus términos más propios.
use std::collections::{BTreeMap, HashMap};

/// Comunidades de una red con pesos. Devuelve el grupo de cada nodo, numerados de mayor a menor. `resolucion` más alta
/// da más grupos y más pequeños.
pub fn comunidades(n: usize, aristas: &[(usize, usize, f64)], resolucion: f64) -> Vec<usize> {
    let mut de: Vec<usize> = (0..n).collect();
    let mut red: Vec<BTreeMap<usize, f64>> = vec![BTreeMap::new(); n];
    for &(a, b, p) in aristas.iter().filter(|x| x.0 != x.1) {
        *red[a].entry(b).or_default() += p;
        *red[b].entry(a).or_default() += p;
    }
    loop {
        let (grupo, cambio) = una_pasada(&red, resolucion);
        // cada grupo pasa a ser un nodo, y se repite
        let mut numero: BTreeMap<usize, usize> = BTreeMap::new();
        for g in &grupo {
            let k = numero.len();
            numero.entry(*g).or_insert(k);
        }
        let grupo: Vec<usize> = grupo.iter().map(|g| numero[g]).collect();
        de.iter_mut().for_each(|d| *d = grupo[*d]);
        if !cambio || numero.len() == red.len() {
            break;
        }
        let mut nueva: Vec<BTreeMap<usize, f64>> = vec![BTreeMap::new(); numero.len()];
        for (i, vecinos) in red.iter().enumerate() {
            for (j, p) in vecinos {
                // los de dentro quedan como lazo, contados una vez por extremo
                *nueva[grupo[i]].entry(grupo[*j]).or_default() += p;
            }
        }
        red = nueva;
    }
    ordenar(&mut de);
    de
}

fn una_pasada(red: &[BTreeMap<usize, f64>], resolucion: f64) -> (Vec<usize>, bool) {
    let grado: Vec<f64> = red.iter().map(|v| v.values().sum()).collect();
    let total: f64 = grado.iter().sum::<f64>().max(1e-9);
    let mut grupo: Vec<usize> = (0..red.len()).collect();
    let mut suma = grado.clone();
    let mut hubo = false;
    for _ in 0..40 {
        let mut movidos = 0;
        for i in 0..red.len() {
            let suyo = grupo[i];
            suma[suyo] -= grado[i];
            let mut hacia: BTreeMap<usize, f64> = BTreeMap::new();
            for (j, p) in red[i].iter().filter(|(j, _)| **j != i) {
                *hacia.entry(grupo[*j]).or_default() += p;
            }
            let gana = |g: usize, enlaces: f64| enlaces - resolucion * suma[g] * grado[i] / total;
            let mut mejor = (suyo, gana(suyo, hacia.get(&suyo).copied().unwrap_or(0.0)));
            for (g, e) in &hacia {
                let v = gana(*g, *e);
                if v > mejor.1 + 1e-9 {
                    mejor = (*g, v);
                }
            }
            suma[mejor.0] += grado[i];
            if mejor.0 != suyo {
                grupo[i] = mejor.0;
                movidos += 1;
                hubo = true;
            }
        }
        if movidos == 0 {
            break;
        }
    }
    (grupo, hubo)
}

/// Renumera los grupos: 0 es el mayor.
fn ordenar(de: &mut [usize]) {
    let mut tam: BTreeMap<usize, usize> = BTreeMap::new();
    de.iter().for_each(|g| *tam.entry(*g).or_default() += 1);
    let mut v: Vec<(usize, usize)> = tam.into_iter().collect();
    v.sort_by(|a, b| b.1.cmp(&a.1).then(a.0.cmp(&b.0)));
    let nuevo: HashMap<usize, usize> = v.iter().enumerate().map(|(i, (g, _))| (*g, i)).collect();
    de.iter_mut().for_each(|g| *g = nuevo[g]);
}

/// Los grupos de menos de `minimo` se unen al grupo con el que más enlaces tienen.
pub fn unir_pequenos(de: &mut [usize], aristas: &[(usize, usize, f64)], minimo: usize) {
    for _ in 0..de.len() {
        let mut tam: BTreeMap<usize, usize> = BTreeMap::new();
        de.iter().for_each(|g| *tam.entry(*g).or_default() += 1);
        let candidato = tam.iter().filter(|(_, n)| **n < minimo).filter_map(|(g, n)| {
            let mut hacia: BTreeMap<usize, f64> = BTreeMap::new();
            for &(a, b, p) in aristas {
                match (de[a] == *g, de[b] == *g) {
                    (true, false) => *hacia.entry(de[b]).or_default() += p,
                    (false, true) => *hacia.entry(de[a]).or_default() += p,
                    _ => {}
                }
            }
            hacia.into_iter().max_by(|x, y| x.1.total_cmp(&y.1).then(y.0.cmp(&x.0))).map(|(h, _)| (*n, *g, h))
        }).min();
        let Some((_, g, h)) = candidato else { break };
        de.iter_mut().filter(|x| **x == g).for_each(|x| *x = h);
    }
    ordenar(de);
}

const GENERALES: &[&str] = &["study", "studies", "results", "among", "between", "using", "used", "associated", "association", "associations", "effect", "effects", "research", "analysis", "data", "sample", "participants", "examined", "significant",
    "significantly", "higher", "lower", "across", "within", "however", "findings", "also", "more", "than", "its", "may", "not", "but", "can", "has", "had", "been", "were", "who", "when", "while", "our", "their", "they", "other", "both", "each", "one", "two", "three",
    "relationship", "relationships", "role", "based", "model", "models", "measure", "measures", "paper", "article", "present", "aim", "method", "methods", "conclusion", "conclusions", "background", "objective", "total", "years", "age", "well", "being",
    "estudio", "resultados", "objetivo", "metodo", "conclusiones", "muestra", "participantes", "analisis", "datos", "investigacion", "traves", "partir", "mediante", "asi", "dos", "tres", "mayor", "menor", "nivel", "niveles", "presente", "articulo", "partir",
    "significativa", "significativas", "significativo", "encontro", "relaciones", "efecto", "forma", "ello", "ante", "cada", "otros", "otras", "otra", "otro", "tambien", "bajo", "alta", "alto", "new", "use", "such", "most", "some", "all", "any", "about", "over", "through", "after", "before", "during", "whether", "toward", "towards", "via", "versus", "sobre", "desde", "hasta", "uno", "una", "assess", "assessed", "including", "included", "psychology", "psychological", "psicologia", "psicologico", "journal", "review", "current", "different", "general", "important", "related", "show", "showed", "shown", "suggest", "suggests", "provide", "further", "future", "need", "needs", "level", "levels", "high", "low", "number", "group", "groups", "factor", "factors", "variables", "variable", "scale", "test", "university"];

/// Palabras y parejas de palabras de un texto, sin repetir, para nombrar grupos.
fn expresiones(t: &str) -> std::collections::HashSet<String> {
    let mut v = std::collections::HashSet::new();
    for frase in crate::texto::normalizar(t).split(['.', ',', ';', ':', '(', ')', '?', '!']) {
        let p: Vec<&str> = frase.split(|c: char| !c.is_alphanumeric() && c != '-').filter(|x| !x.is_empty()).collect();
        let vale = |x: &str| x.chars().count() >= 4 && x.chars().any(char::is_alphabetic) && !GENERALES.contains(&x) && !crate::texto::es_vacia(x);
        for x in p.iter().filter(|x| vale(x)) {
            v.insert(x.to_string());
        }
        for w in p.windows(2).filter(|w| vale(w[0]) && vale(w[1])) {
            v.insert(w.join(" "));
        }
        // «sentido de vida», «meaning in life»: dos palabras con sentido y una partícula en medio
        for w in p.windows(3).filter(|w| vale(w[0]) && vale(w[2]) && w[1].chars().count() <= 3) {
            v.insert(w.join(" "));
        }
    }
    v
}

/// Los términos más propios de cada grupo: frecuentes dentro y raros fuera.
pub fn terminos(textos: &[String], de: &[usize], cuantos: usize) -> Vec<Vec<String>> {
    let n_grupos = de.iter().max().map(|m| m + 1).unwrap_or(0);
    let mut dentro: Vec<HashMap<String, f64>> = vec![HashMap::new(); n_grupos];
    let mut fuera: HashMap<String, f64> = HashMap::new();
    let mut tam = vec![0.0f64; n_grupos];
    for (t, g) in textos.iter().zip(de) {
        tam[*g] += 1.0;
        for e in expresiones(t) {
            *fuera.entry(e.clone()).or_default() += 1.0;
            *dentro[*g].entry(e).or_default() += 1.0;
        }
    }
    let total = textos.len() as f64;
    dentro
        .iter()
        .enumerate()
        .map(|(g, m)| {
            let mut v: Vec<(&String, f64)> = m
                .iter()
                .filter(|(_, k)| **k >= 2.0 || tam[g] < 4.0)
                .map(|(e, k)| {
                    let (en, en_todos) = (k / tam[g], fuera[e] / total);
                    (e, en * (en / en_todos).ln().max(0.0) * if e.contains(' ') { 1.35 } else { 1.0 })
                })
                .collect();
            v.sort_by(|a, b| b.1.total_cmp(&a.1).then(a.0.cmp(b.0)));
            let mut sal: Vec<String> = vec![];
            for (e, _) in v {
                // «older adults» y «adults»: basta el más largo. Se cuentan letras, no bytes: en ruso, árabe o chino una letra ocupa varios
                let raiz = |x: &str| (x.chars().count() > 3).then(|| x.chars().take(5).collect::<String>());
                let repite = sal.iter().any(|s| s.split(' ').filter_map(raiz).any(|x| e.split(' ').filter_map(raiz).any(|y| x == y)));
                if !repite {
                    sal.push(e.clone());
                }
                if sal.len() == cuantos {
                    break;
                }
            }
            sal
        })
        .collect()
}

#[cfg(test)]
mod pruebas {
    use super::*;

    #[test]
    fn separa_dos_comunidades_unidas_por_un_hilo() {
        let mut a = vec![];
        for g in [0, 5] {
            for i in 0..5 {
                for j in 0..i {
                    a.push((g + i, g + j, 1.0));
                }
            }
        }
        a.push((4, 5, 0.5));
        a.push((10, 0, 0.4)); // uno suelto, pegado al primer grupo
        let mut g = comunidades(12, &a, 1.0);
        unir_pequenos(&mut g, &a, 3);
        assert!(g[..5].iter().all(|x| *x == g[0]) && g[5..10].iter().all(|x| *x == g[5]) && g[0] != g[5]);
        assert_eq!(g[10], g[0]);
        assert_eq!(g[0], 0, "el mayor es el 0: {g:?}");
    }

    #[test]
    fn terminos_en_otros_alfabetos() {
        let t: Vec<String> = ["Смысл жизни и благополучие пожилых людей", "Смысл жизни у пожилых: обзор", "معنى الحياة والرفاه النفسي لدى المسنين", "معنى الحياة عند كبار السن", "生命意义与老年人主观幸福感研究", "生命意义与心理健康", "高齢者の生きがいと幸福感", "Νόημα ζωής και ευεξία ηλικιωμένων", "Sentido de vida 🙂🙂🙂🙂🙂 y bienestar"].iter().map(|s| s.to_string()).collect();
        let v = terminos(&t, &[0, 0, 1, 1, 2, 2, 2, 3, 3], 4);
        assert!(v.iter().all(|x| !x.is_empty()) && v[0].iter().any(|x| x.contains("жизни")), "{v:?}");
    }

    #[test]
    fn terminos_propios() {
        let t: Vec<String> = ["Meaning in life and mortality in older adults", "Mortality risk of older adults with purpose", "Purpose and mortality: older adults", "Factor analysis of the PIL questionnaire", "Questionnaire validation: confirmatory factor analysis", "Reliability of the questionnaire"].iter().map(|s| s.to_string()).collect();
        let v = terminos(&t, &[0, 0, 0, 1, 1, 1], 3);
        assert!(v[0].contains(&"older adults".to_string()) && v[0].contains(&"mortality".to_string()), "{v:?}");
        assert!(v[1].contains(&"questionnaire".to_string()), "{v:?}");
    }
}
