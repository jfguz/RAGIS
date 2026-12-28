//! Cómo se escriben los resultados en los artículos: el estadístico con sus grados de libertad y, detrás, su valor p.
use regex::Regex;
use std::sync::OnceLock;

pub(super) const X: &str = r"[-−–+]?\s?\d*[.,]?\d+(?:[.,]\d+)*";
const GL: &str = r"\d+(?:[.,]\d+)*";
/// «p = .021», «valor p de 0,03», «p = 2.2e-02», «p < 1 × 10-5»
pub(super) const PE: &str = r"(?:valor\s+)?[pP](?:[- ]?(?:valor|value))?\s*(?P<op>[<>=≤≥:]|&lt;|&gt;|\bde\b|\bof\b)\s*(?P<p>\d*[.,]?\d+(?:\s?[eE]\s?[-−–]\s?\d+|\s*[×xX·*]\s*10\s*\^?\s*[-−–]\s?\d+)?)";

/// Los subíndices y sus paréntesis, a su altura: «t₂₈» → «t28». Un carácter por otro, para no perder el sitio.
pub(super) fn a_su_altura(t: &str) -> String {
    t.chars()
        .map(|c| match c {
            '₀'..='₉' => char::from(b'0' + (c as u32 - '₀' as u32) as u8),
            '₍' => '(',
            '₎' => ')',
            c => c,
        })
        .collect()
}

pub(super) fn patrones() -> &'static Vec<(&'static str, Regex)> {
    static P: OnceLock<Vec<(&'static str, Regex)>> = OnceLock::new();
    P.get_or_init(|| {
        // entre el estadístico y su valor p puede ir el tamaño del efecto o el intervalo
        let entre = r"\s*[\])]?\s*(?:[,;]?\s*[^,;=<>()\n]{1,28}\s*[=:]\s*[-−–]?\s?\d*[.,]?\d+\s*){0,2}[,;:(\[]?\s*(?:(?:con|with|y|and)\s+(?:una?\s+)?)?";
        let ns = r"(?:[pP]\s*[=:]\s*)?(?P<ns>[nN]\.\s?[sS]\.?|\b[nN][sS]\b|no significativ[oa]s?\b|(?:not |non-?)significant\b)";
        // los grados de libertad antes del valor, detrás, con su nombre o con todas las letras
        let gl = |letra: &str, pegados: &str| {
            let n = r"(?:\s*[,;]\s*[nN]\s*=\s*[\d., ]+)?";
            let g = r"(?:(?:df|gl|g\.l\.)\s*=?\s*)?";
            let libres = r"(?:grados\s+de\s+libertad|degrees\s+of\s+freedom|gl|g\.l\.|df)\b";
            let pegados = if pegados.is_empty() { String::new() } else { format!(r"|\s?(?P<g4>{pegados})\s*=\s*(?P<x4>{X})") };
            format!(
                r"{letra}(?:\s*\(\s*{g}(?P<g1>{GL}){n}\s*\)\s*[=:]\s*(?P<x1>{X})|\s*[=:]\s*(?P<x2>{X})\s*[,;]?\s*\(\s*{g}(?P<g2>{GL}){n}\s*\)|\s*[=:]\s*(?P<x3>{X})\s*[,;]?\s*(?:df|gl|g\.l\.)\s*=?\s*(?P<g3>{GL})|\s*(?:[=:]|\bde\b|\bof\b)\s*(?P<x5>{X})\s*,?\s*\(?\s*(?:con|with)\s+(?P<g5>{GL})\s*{libres}{pegados})"
            )
        };
        let chi = r"(?:(?:[χΧ𝜒]|\bX|\bchi|\bji)[- ]?\s*(?:[²2]|cuadrado|squared?)(?:\s*de Pearson)?)";
        let f = format!(r"(?:\b|Δ)F(?:\s*\(\s*(?P<g1>{GL})\s*[,;]\s*(?P<h1>{GL})\s*\)\s*[=:]\s*(?P<x1>{X})|\s*[=:]\s*(?P<x2>{X})\s*\(\s*(?P<g2>{GL})\s*[,;]\s*(?P<h2>{GL})\s*\)|\s?(?P<g3>\d{{1,3}})\s?,\s?(?P<h3>\d{{1,5}}(?:\.\d+)?)\s*=\s*(?P<x3>{X}))");
        let erre = r"\b(?:r|rho|rs|ρ)";
        [
            // «t28 = 1.80» viene de un subíndice; con una sola cifra puede ser el nombre de una medida («t1»)
            ("t", gl(r"\bt", r"\d{2,4}(?:\.\d+)?")),
            ("F", f),
            ("chi2", gl(chi, r"\d{1,3}")),
            ("H", gl(r"\bH", "")),
            ("Q", gl(r"\bQ", "")),
            ("r", gl(erre, "")),
            // «r = .45, n = 30» y «r(n = 30) = .45»: los grados de libertad son n − 2
            ("r", format!(r"{erre}\s*(?:[=:]\s*(?P<x1>{X})\s*[,;]?\s*\(?\s*[nN]\s*=\s*(?P<n1>{GL})\s*\)?|\(\s*[nN]\s*=\s*(?P<n2>{GL})\s*\)\s*[=:]\s*(?P<x2>{X}))")),
            ("z", format!(r"\b[zZ]\s*[=:]\s*(?P<x1>{X})")),
        ]
        .into_iter()
        .map(|(n, r)| (n, Regex::new(&format!("{r}{entre}(?:{PE}|{ns})")).expect("patrón")))
        .collect()
    })
}

/// La frase que rodea a un resultado.
pub(super) fn frase(t: &str, desde: usize, hasta: usize) -> &str {
    static FIN: OnceLock<Regex> = OnceLock::new();
    let fin = FIN.get_or_init(|| Regex::new(r"[.!?]\s+[\p{Lu}¿¡]").expect("patrón"));
    let a = fin.find_iter(&t[..desde]).last().map_or(0, |m| m.start() + 1);
    let b = fin.find(&t[hasta..]).map_or(t.len(), |m| hasta + m.start() + 1);
    &t[a..b]
}

/// ¿Dice esta frase que la prueba es de una cola? «Atrofia unilateral» o «relación bidireccional» no lo dicen.
pub(super) fn una_cola(frase: &str) -> bool {
    static P: OnceLock<Regex> = OnceLock::new();
    let p = P.get_or_init(|| {
        let prueba = r"(?:pruebas?|contrastes?|tests?|hip[oó]tesis|significaci[oó]n|p|comparaci(?:[oó]n|ones))";
        Regex::new(&format!(
            r"(?i)\bone[- ](?:tailed|sided)\b|\buna (?:sola )?cola\b|\bdirectional (?:hypothes[ie]s|t[- ]tests?|tests?)\b|\bhip[oó]tesis direccional(?:es)?\b|\b{prueba}(?:\s+(?:fue|fueron|es|son|era|eran|estad[ií]stic[oa]s?|t|z|de\s+t|de\s+Student))*\s+unilateral(?:es)?\b|\bunilateral\s+(?:tests?|t[- ]tests?|p|hypothes[ie]s)\b|\bp\s*[<>=]\s*\d*[.,]\d+\s*[,;]?\s*\(?\s*unilateral\b"
        ))
        .expect("patrón")
    });
    p.is_match(frase) && !dos_colas(frase)
}

fn dos_colas(t: &str) -> bool {
    static P: OnceLock<Regex> = OnceLock::new();
    P.get_or_init(|| Regex::new(r"(?i)\btwo[- ](?:tailed|sided)\b|\bbilateral(?:es)?\b|\bdos colas\b").expect("patrón")).is_match(t)
}

/// ¿Dice el texto que todas sus pruebas son de una cola?
pub(super) fn todas_de_una_cola(t: &str) -> bool {
    static P: OnceLock<Regex> = OnceLock::new();
    P.get_or_init(|| {
        Regex::new(r"(?i)\b(?:all|every|todas|todos)\s+(?:\p{L}+\s+){0,3}(?:tests?|analys[ei]s|hypothes[ie]s|comparisons|p[- ]values|pruebas|contrastes|hip[oó]tesis|comparaciones|an[aá]lisis|valores p)\b[^.;]{0,60}\b(?:one[- ](?:tailed|sided)|una (?:sola )?cola|unilateral(?:es)?)\b|\bone[- ](?:tailed|sided) tests? (?:\p{L}+ ){0,3}throughout\b").expect("patrón")
    })
    .find_iter(t)
    .any(|m| !dos_colas(m.as_str()))
}

/// ¿Dice la frase que el valor p está corregido por hacer varias comparaciones? Entonces no se puede rehacer sin saber cuántas.
pub(super) fn corregida(frase: &str) -> bool {
    static P: OnceLock<Regex> = OnceLock::new();
    P.get_or_init(|| {
        Regex::new(r"(?i)bonferroni|\bholm\b|[sš]id[aá]k|tukey|scheff[eé]|games[- ]howell|dunnett|\bfdr\b|benjamini|multiple comparisons|comparaciones m[uú]ltiples|\bp(?:[- ]values?)?\s+(?:ajustad|corregid|adjusted|corrected)|\b(?:adjusted|corrected|ajustad[oa]s?|corregid[oa]s?)\s+(?:valor(?:es)?\s+)?p\b").expect("patrón")
    })
    .is_match(frase)
}

/// Cuántos ítems dice la frase que se promedian: `Some(0)` si habla de ítems sin decir cuántos.
pub(super) fn items(frase: &str) -> Option<f64> {
    static P: OnceLock<Regex> = OnceLock::new();
    let p = P.get_or_init(|| Regex::new(r"(?i)(?:\b(\d{1,3}|\p{L}+)[- ])?(?:[ií]tems?|preguntas|questions|reactivos|afirmaciones|statements)\b").expect("patrón"));
    let c = p.captures(frase)?;
    let letra = ["dos", "tres", "cuatro", "cinco", "seis", "siete", "ocho", "nueve", "diez", "once", "doce"];
    let word = ["two", "three", "four", "five", "six", "seven", "eight", "nine", "ten", "eleven", "twelve"];
    let n = c.get(1).map(|m| m.as_str().to_lowercase()).unwrap_or_default();
    Some(n.parse().ok().or_else(|| [letra, word].iter().find_map(|l| l.iter().position(|x| *x == n)).map(|i| i as f64 + 2.0)).unwrap_or(if ["un", "one", "single", "solo", "único"].contains(&n.as_str()) { 1.0 } else { 0.0 }))
}
