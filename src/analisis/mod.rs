//! Análisis sin IA: estadísticos de un documento (en el texto y en sus tablas) y documentos relacionados.
pub(crate) mod tablas;
use crate::biblioteca::Pasaje;
use crate::busqueda::Indice;
use regex::Regex;
use serde::Serialize;
use serde_json::{json, Value};
use std::collections::{BTreeMap, HashSet};
use std::sync::OnceLock;

// ---------------------------------------------------------------- estadísticos

#[derive(Serialize, Debug, Clone, PartialEq)]
pub struct Estadistico {
    pub tipo: String,
    pub nombre: String,
    pub texto: String,
    pub valor: Option<f64>,
    /// Para intervalos: límite superior (el inferior va en `valor`).
    pub hasta: Option<f64>,
    pub pagina: Option<i64>,
    pub pasaje_id: i64,
    pub contexto: String,
}

struct Patron {
    tipo: &'static str,
    nombre: &'static str,
    re: Regex,
}

const NUM: &str = r"[-−–]?\s?(?:\d+(?:[.,]\d+)?|[.,]\d+)";

fn patrones() -> &'static [Patron] {
    static P: OnceLock<Vec<Patron>> = OnceLock::new();
    P.get_or_init(|| {
        let defs: Vec<(&str, &str, String)> = vec![
            ("n", "Tamaño de muestra", r"\b[nN]\s*=\s*(?P<v>\d{1,3}(?:[.,\u{a0} ]\d{3})+|\d+)\b".into()),
            ("media", "Media", format!(r"(?:\bM|\bMedia|\bmedia|\bMean|\bmean|x̄)(?:\s*(?:age|edad))?\s*=\s*(?P<v>{NUM})")),
            ("de", "Desviación típica", format!(r"(?:\bDE|\bSD|\bDT|\bD\.E\.|\bS\.D\.)\s*=\s*(?P<v>{NUM})")),
            ("r", "Correlación r", format!(r"\br\s*(?:\(\s*\d+\s*\))?\s*=\s*(?P<v>{NUM})")),
            ("rho", "Rho de Spearman", format!(r"(?:ρ|\brho|\brs)\s*=\s*(?P<v>{NUM})")),
            ("p", "Valor p", format!(r"\bp\s*(?P<op>[<>=≤≥])\s*(?P<v>{NUM})(?:\s*[×x·]\s*10\s*\^?\s*(?P<e>[-−–]\s?\d+)|[eE](?P<e2>[-−–]?\d+))?")),
            ("t", "Prueba t", format!(r"\bt\s*(?:\(\s*\d+(?:[.,]\d+)?\s*\))?\s*=\s*(?P<v>{NUM})")),
            ("F", "ANOVA (F)", format!(r"\bF\s*\(\s*\d+\s*[,;]\s*\d+(?:[.,]\d+)?\s*\)\s*=\s*(?P<v>{NUM})")),
            ("chi2", "Chi cuadrado", format!(r"(?:χ\s?2|χ²|\bchi2|\bChi2|chi-cuadrado|\bX2|X²)\s*(?:\([^)]{{1,20}}\))?\s*=\s*(?P<v>{NUM})")),
            ("d", "Tamaño del efecto (d, g)", format!(r"\b[dg]\s*=\s*(?P<v>{NUM})")),
            ("or", "Razón (OR, RR, HR)", r"\b(?:a?OR|RR|HR|IRR)\s*=?\s*(?P<v>\d+(?:[.,]\d+)?)".into()),
            ("ic", "Intervalo de confianza 95 %", format!(r"(?:(?:\bIC|\bCI)\s*(?:del\s*)?95\s*%|\b95\s*%\s*(?:CI|IC))\s*[:=,]?\s*[\[(]?\s*(?P<v>{NUM})\s*(?:[,;–—]|-|\ba\b|\bto\b)\s*(?P<b>{NUM})")),
            ("beta", "Coeficiente β", format!(r"(?:β|\bbeta)\s*=\s*(?P<v>{NUM})")),
            ("r2", "R²", format!(r"(?:\bR\s?2|\bR²|\bR\^2)\s*=\s*(?P<v>{NUM})")),
            // «α = .89», «alfa de Cronbach fue de 0,71», «alpha coefficients of .77», «α coefficient of the scale was
            // 0.871», «alpha values ranging from 0.90 to 0.95» (se toma el primero); hasta 5 palabras entre medias
            ("alfa", "Alfa de Cronbach", format!(r"(?:α|\balfa|\balpha)(?:\s+de\s+Cronbach)?(?:\s+[\p{{L}}'’]+){{0,5}}?\s*(?:=|\bwas\b|\bwere\b|\bof\b|\bfue\b|\bfueron\b|\bde\b|\bwas\s+of\b|\bfue\s+de\b|\branging\s+from\b|\bentre\b)\s*(?P<v>{NUM})")),
            ("omega", "Omega de McDonald", format!(r"(?:ω|\bomega)(?:\s+de\s+McDonald)?\s*=\s*(?P<v>{NUM})")),
            ("eta2", "Eta cuadrado", format!(r"(?:η\s?p?\s?2|η²|ηp²|\beta2)\s*=\s*(?P<v>{NUM})")),
            ("ajuste", "Índice de ajuste", format!(r"\b(?:CFI|TLI|RMSEA|SRMR|GFI|AGFI|NFI)\s*=\s*(?P<v>{NUM})")),
            ("kmo", "KMO", format!(r"\bKMO\s*=\s*(?P<v>{NUM})")),
            ("phi", "Coeficiente φ (V de Cramér)", format!(r"(?:φ|ϕ|\b[Pp]hi(?:\s+coefficient)?|\bCram[eé]r(?:'s|’s)?\s+V|\bV\s+de\s+Cram[eé]r)\s*=\s*(?P<v>{NUM})")),
            ("ee", "Error típico", format!(r"(?:\bEE|\bSE|\bSEM|\bE\.E\.|\bS\.E\.)\s*[=:]\s*(?P<v>{NUM})")),
            ("gl", "Grados de libertad", r"(?:\bgl|\bdf|\bg\.l\.|\bd\.f\.)\s*=\s*(?P<v>\d+(?:[.,]\d+)?)".into()),
        ];
        defs.into_iter()
            .map(|(tipo, nombre, re)| Patron { tipo, nombre, re: Regex::new(&re).expect("patrón válido") })
            .collect()
    })
}

/// «−0,45» → -0.45; «.001» → 0.001; «1.234» (tamaño de muestra) → 1234.
pub fn numero(s: &str, entero: bool) -> Option<f64> {
    let mut t: String = s.chars().filter(|c| !c.is_whitespace() && *c != '\u{a0}').collect();
    t = t.replace(['−', '–'], "-");
    if entero {
        t = t.replace(['.', ','], "");
    } else {
        t = t.replace(',', ".");
    }
    if t.starts_with('.') {
        t.insert(0, '0');
    } else if t.starts_with("-.") {
        t.insert(1, '0');
    }
    t.parse().ok()
}

fn abajo(s: &str, mut i: usize) -> usize {
    while i > 0 && !s.is_char_boundary(i) {
        i -= 1;
    }
    i
}

fn arriba(s: &str, mut i: usize) -> usize {
    while i < s.len() && !s.is_char_boundary(i) {
        i += 1;
    }
    i.min(s.len())
}

fn contexto(t: &str, a: usize, b: usize) -> String {
    let ini = abajo(t, a.saturating_sub(90));
    let fin = arriba(t, (b + 90).min(t.len()));
    let mut c = t[ini..fin].split_whitespace().collect::<Vec<_>>().join(" ");
    if ini > 0 {
        c.insert(0, '…');
    }
    if fin < t.len() {
        c.push('…');
    }
    c
}

/// Quita el énfasis Markdown de los símbolos (_p_, *t*, **F**, _χ_ ²) que dejan algunas conversiones de PDF,
/// para que «_p_ < .001» se lea como «p < .001».
pub(crate) fn sin_enfasis(t: &str) -> std::borrow::Cow<'_, str> {
    static R: std::sync::OnceLock<regex::Regex> = std::sync::OnceLock::new();
    static SUP: std::sync::OnceLock<regex::Regex> = std::sync::OnceLock::new();
    static PREVIAS: std::sync::OnceLock<Vec<(regex::Regex, &'static str)>> = std::sync::OnceLock::new();
    if !t.contains('_') && !t.contains('*') && !t.contains('η') {
        return std::borrow::Cow::Borrowed(t);
    }
    let previas = PREVIAS.get_or_init(|| {
        [
            (r"(\d)\s*_\._\s*(\d)", "$1.$2"),              // «0 _._ 431788» → «0.431788»
            (r"_([\p{L}]{1,4})\s*([<>=≤≥])_", "$1 $2"),    // «_p <_ .001» → «p < .001»
            (r"_([<>=≤≥])_", "$1"),                         // «p _<_ .001» → «p < .001»
        ]
        .into_iter()
        .map(|(a, b)| (regex::Regex::new(a).expect("patrón"), b))
        .collect()
    });
    let mut a = t.to_string();
    for (re, por) in previas {
        a = re.replace_all(&a, *por).into_owned();
    }
    let r = R.get_or_init(|| regex::Regex::new(r"(?:\*\*|__|\*|_)([\p{L}\p{Greek}]{1,4}[²2]?)(?:\*\*|__|\*|_)").expect("patrón"));
    let sup = SUP.get_or_init(|| regex::Regex::new(r"([χη]|R) ([²2])").expect("patrón"));
    static ETAP: std::sync::OnceLock<regex::Regex> = std::sync::OnceLock::new();
    let etap = ETAP.get_or_init(|| regex::Regex::new(r"η\s?[²2]\s?p\b").expect("patrón"));
    let a = r.replace_all(&a, "$1");
    let a = sup.replace_all(&a, "$1$2");
    // «η2 p = .94» es eta cuadrado parcial, no un valor p
    std::borrow::Cow::Owned(etap.replace_all(&a, "ηp²").into_owned())
}

/// Estadísticos que aparecen en el texto de los pasajes (n, medias, r, p, t, F, χ², d, OR, IC, β, R², α, ω, η²…).
pub fn estadisticos(pasajes: &[Pasaje]) -> Vec<Estadistico> {
    let mut v = Vec::new();
    let mut vistos = HashSet::new();
    for p in pasajes {
        v.extend(tablas::estadisticos(p));
        let limpio = sin_enfasis(&p.texto);
        for pat in patrones() {
            for c in pat.re.captures_iter(&limpio) {
                let todo = c.get(0).expect("coincidencia");
                let texto = todo.as_str().trim().to_string();
                if !vistos.insert((p.id, pat.tipo, texto.clone(), todo.start())) {
                    continue;
                }
                let mut valor = c.name("v").and_then(|x| numero(x.as_str(), pat.tipo == "n"));
                // notación científica: «2.4 × 10−7», «1.2e-5»
                if let (Some(v), Some(e)) = (valor, c.name("e").or(c.name("e2")).and_then(|x| numero(x.as_str(), false))) {
                    valor = Some(v * 10f64.powf(e));
                }
                if pat.tipo == "p" && valor.is_some_and(|v| v > 1.0) {
                    continue; // no es un valor p
                }
                // coeficientes que no pueden pasar de 1: «α = 87» es una errata del artículo, no un dato
                if matches!(pat.tipo, "alfa" | "omega" | "kmo" | "r" | "rho" | "r2" | "eta2" | "phi") && valor.is_some_and(|v| v.abs() > 1.0) {
                    continue;
                }
                // «alpha level was .05» es el nivel de significación, no un alfa de Cronbach
                if pat.tipo == "alfa" && ["level", "nivel", "signific"].iter().any(|x| texto.to_lowercase().contains(x)) {
                    continue;
                }
                let hasta = c.name("b").and_then(|x| numero(x.as_str(), false));
                let pagina = p.pagina_de(&texto);
                v.push(Estadistico {
                    tipo: pat.tipo.into(),
                    nombre: pat.nombre.into(),
                    texto,
                    valor,
                    hasta,
                    pagina,
                    pasaje_id: p.id,
                    contexto: contexto(&limpio, todo.start(), todo.end()),
                });
            }
        }
    }
    v
}

pub fn resumen_estadisticos(v: &[Estadistico]) -> Value {
    let mut por_tipo: BTreeMap<&str, usize> = BTreeMap::new();
    for e in v {
        *por_tipo.entry(e.tipo.as_str()).or_default() += 1;
    }
    let n_max = v.iter().filter(|e| e.tipo == "n").filter_map(|e| e.valor).fold(None, |m: Option<f64>, x| Some(m.map_or(x, |m| m.max(x))));
    let significativos = v.iter().filter(|e| e.tipo == "p" && e.valor.map(|x| x < 0.05).unwrap_or(false) && !e.texto.contains('>')).count();
    json!({"total": v.len(), "por_tipo": por_tipo, "n_mayor": n_max, "p_menores_005": significativos})
}

// ---------------------------------------------------------------- relacionados

fn punto(a: &[f32], b: &[f32]) -> f32 {
    a.iter().zip(b).map(|(x, y)| x * y).sum()
}

/// Documentos más parecidos a uno (por el vector medio de sus pasajes).
pub fn relacionados(ind: &Indice, doc: i64, k: usize) -> Vec<(i64, f32)> {
    let c = ind.centroides();
    let Some((_, v)) = c.iter().find(|(d, _)| *d == doc) else { return vec![] };
    let mut r: Vec<(i64, f32)> = c.iter().filter(|(d, _)| *d != doc).map(|(d, w)| (*d, punto(v, w))).collect();
    r.sort_by(|a, b| b.1.total_cmp(&a.1));
    r.truncate(k);
    r
}

#[cfg(test)]
mod pruebas {
    use super::*;

    fn pasaje(id: i64, t: &str) -> Pasaje {
        Pasaje { id, doc_id: 1, titulo: "x".into(), autores: String::new(), anio: None, pagina: Some(id), seccion: String::new(), texto: t.into(), saltos: vec![] }
    }

    #[test]
    fn extrae_estadisticos() {
        let p = [
            pasaje(1, "Participaron N = 1.234 personas (M = 45,3; DE = 12,1). La correlación fue r = .45, p < .001, IC 95 % [0,30; 0,58]."),
            pasaje(2, "Se halló t(98) = −2,31, p = 0,023, d = 0.46; F(2, 120) = 5,6; χ2(3) = 12,4. El modelo explicó R2 = .31 con β = −0,22."),
            pasaje(3, "La escala mostró α = .89 y ω = 0,91. CFI = .96, RMSEA = .045, KMO = .87; OR = 2,4. El grupo por = 3 no cuenta."),
        ];
        let v = estadisticos(&p);
        let de = |t: &str| v.iter().filter(|e| e.tipo == t).map(|e| e.valor.unwrap_or(f64::NAN)).collect::<Vec<_>>();
        assert_eq!(de("n"), vec![1234.0]);
        assert_eq!(de("media"), vec![45.3]);
        assert_eq!(de("de"), vec![12.1]);
        assert_eq!(de("r"), vec![0.45]);
        assert_eq!(de("p"), vec![0.001, 0.023]);
        assert_eq!(de("t"), vec![-2.31]);
        assert_eq!(de("d"), vec![0.46]);
        assert_eq!(de("F"), vec![5.6]);
        assert_eq!(de("chi2"), vec![12.4]);
        assert_eq!(de("r2"), vec![0.31]);
        assert_eq!(de("beta"), vec![-0.22]);
        assert_eq!(de("alfa"), vec![0.89]);
        assert_eq!(de("omega"), vec![0.91]);
        assert_eq!(de("ajuste"), vec![0.96, 0.045]);
        assert_eq!(de("kmo"), vec![0.87]);
        assert_eq!(de("or"), vec![2.4]);
        let ic = v.iter().find(|e| e.tipo == "ic").unwrap();
        assert_eq!((ic.valor, ic.hasta), (Some(0.30), Some(0.58)));
        assert_eq!(resumen_estadisticos(&v)["p_menores_005"], 2);
        assert!(v.iter().all(|e| !e.contexto.is_empty()));
        // énfasis Markdown alrededor de los símbolos (conversiones de PDF a Markdown)
        let p = [pasaje(4, "La prueba de Bartlett fue significativa (_χ_ ² (190) = 4497,68; _p_ < .001) y _t_(40) = 2,5.")];
        let v = estadisticos(&p);
        let de = |t: &str| v.iter().filter(|e| e.tipo == t).map(|e| e.valor.unwrap_or(f64::NAN)).collect::<Vec<_>>();
        assert_eq!(de("p"), vec![0.001]);
        assert_eq!(de("chi2"), vec![4497.68]);
        assert_eq!(de("t"), vec![2.5]);
    }

    /// Casos reales del muestreo de 2026-12 (fragmentos de artículos convertidos de PDF) que antes fallaban.
    #[test]
    fn muestreo_de_articulos() {
        let p = [
            pasaje(1, "older ( _t_ = − 30.24, _df_ = 8349, _p <_ .001, _d_ = − 0.95)"),
            pasaje(2, "correlation with the PIL score ( _r_ = 0 _._ 431788, _p <_ 0 _._ 000001)"),
            pasaje(3, "(HR = 0.87, 95% CI = [0.82, 0.92], p = 2.4 × 10−7 , n=13,765; Table 2)"),
            pasaje(4, "( _F_ (3, 387) = 2153.87, _p <_ 0.001, _η_2 _p_ = 0.943, very large effect size)"),
            pasaje(5, "For the overall scale, Cronbach’s alpha was .82, which was lower"),
            pasaje(6, "estimate = 0.108, 95 % CI, 0.084, 0.131, _p <_ .001. Also 9.3 (1.9) p _<_ .001."),
            pasaje(7, "inversely associated (95% CI: − 0.15383, −0.03217), and (HR = 1.18; 95% CI = 1.11, 1.25)"),
        ];
        let v = estadisticos(&p);
        let de = |id: i64, t: &str| v.iter().filter(|e| e.pasaje_id == id && e.tipo == t).map(|e| e.valor.unwrap_or(f64::NAN)).collect::<Vec<_>>();
        let ic = |id: i64| v.iter().filter(|e| e.pasaje_id == id && e.tipo == "ic").map(|e| (e.valor.unwrap(), e.hasta.unwrap())).collect::<Vec<_>>();
        assert_eq!(de(1, "t"), vec![-30.24]);
        assert_eq!(de(1, "p"), vec![0.001]);
        assert_eq!(de(2, "r"), vec![0.431788]);
        assert_eq!(de(2, "p"), vec![0.000001]);
        assert_eq!(ic(3), vec![(0.82, 0.92)]);
        assert!((de(3, "p")[0] - 2.4e-7).abs() < 1e-15);
        assert_eq!(de(4, "p"), vec![0.001]);
        assert_eq!(de(4, "eta2"), vec![0.943]);
        assert_eq!(de(5, "alfa"), vec![0.82]);
        assert_eq!(ic(6), vec![(0.084, 0.131)]);
        assert_eq!(de(6, "p"), vec![0.001, 0.001]);
        assert_eq!(ic(7), vec![(-0.15383, -0.03217), (1.11, 1.25)]);
    }

    /// φ, errores típicos, grados de libertad sueltos y alfas en plural (pendientes del primer muestreo).
    #[test]
    fn phi_ee_gl_y_alfas() {
        let p = [
            pasaje(1, "La asociación fue pequeña (χ2 = 4,1; φ = .21) y la V de Cramér = 0,18; phi = -.05."),
            pasaje(2, "Meaning predicted wellbeing (B = 0.32, SE = 0.08, p < .001); EE = 0,11; df = 412; gl = 3."),
            pasaje(3, "Cronbach's alpha coefficients of .77 and .81; los coeficientes alfa fueron .80; t(98) = 2,1."),
            pasaje(4, "El SEM: 1,2 puntos. Defined = 5 no es nada; self = 2 tampoco."),
        ];
        let v = estadisticos(&p);
        let de = |t: &str| v.iter().filter(|e| e.tipo == t).map(|e| e.valor.unwrap_or(f64::NAN)).collect::<Vec<_>>();
        assert_eq!(de("phi"), vec![0.21, 0.18, -0.05]);
        assert_eq!(de("ee"), vec![0.08, 0.11, 1.2]);
        assert_eq!(de("gl"), vec![412.0, 3.0]);
        assert_eq!(de("alfa"), vec![0.77, 0.80]);
        // segundo muestreo (40 pasajes reales, 2026-12-12)
        let p = [
            pasaje(5, "El coeficiente alfa de Cronbach fue de 0,71 para los 16 ítems. Cronbach's alpha values ranging from 0.90 to 0.95."),
            pasaje(6, "the overall Cronbach’s α coefficient of the scale was 0.871. Reliability ( _α_ = 87 and _α_ = 0.77). The alpha level was .05."),
            pasaje(7, "ages ranging from 18 to 45 years (M age = 22.51, SD = 4.06); r = 1.7 no es una correlación."),
        ];
        let v = estadisticos(&p);
        let de = |t: &str| v.iter().filter(|e| e.tipo == t).map(|e| e.valor.unwrap_or(f64::NAN)).collect::<Vec<_>>();
        assert_eq!(de("alfa"), vec![0.71, 0.90, 0.871, 0.77]);
        assert_eq!(de("media"), vec![22.51]);
        assert!(de("r").is_empty());
    }
}
