//! Un artículo que se contradice a sí mismo: la edad media del resumen que no es la del método, los hombres y las mujeres que suman
//! más gente de la que hay, el porcentaje de una tabla que no sale de su base. Sin ningún modelo: solo se comparan números.
//!
//! Un aviso falso es peor que callar. Por eso dos cifras solo se comparan si las dos frases dicen el mismo número de personas (o si
//! la del resumen no vuelve a salir en todo el texto), si ninguna habla de un grupo, una muestra o un momento que la otra no nombra,
//! y si una es del principio del artículo y la otra de su método o sus resultados: dentro de una misma parte, dos medias de cien
//! personas suelen ser dos grupos de cien.
use super::{interna_tablas as tablas, patrones::frase};
use crate::literatura::consulta;
use crate::biblioteca::Pasaje;
use crate::util::Res;
use regex::Regex;
use serde::Serialize;
use std::collections::{BTreeMap, BTreeSet};
use std::sync::OnceLock;

/// Una de las dos frases, con las palabras que hay que buscar en su página para marcarlas.
#[derive(Serialize, Debug, Clone, PartialEq)]
pub struct Lado {
    pub frase: String,
    pub texto: String,
    pub pagina: Option<i64>,
}

#[derive(Serialize, Debug, Clone, PartialEq)]
pub struct Contradiccion {
    /// edad | desviacion | rango | mujeres | hombres (dos cifras y dos frases) | suma | reparto | base (una frase y lo que sale)
    pub clase: &'static str,
    /// De cuántas personas se habla, si se dice.
    pub n: Option<i64>,
    /// Las cifras, como están escritas.
    pub valores: Vec<String>,
    /// Lo que sale al rehacer la cuenta, si es una cuenta.
    pub sale: String,
    pub lados: Vec<Lado>,
}

/// Lo que se contradice en un documento. Es lo que pueden usar otras partes de RAGIS, como Preguntar: si una respuesta se apoya en
/// una de estas frases, conviene decir también la otra. Vacío en las entrevistas y en lo que no tiene texto.
pub fn de_documento(con: &rusqlite::Connection, id: i64) -> Res<Vec<Contradiccion>> {
    let propio: bool = con.query_row("SELECT propio FROM documentos WHERE id=?", [id], |r| r.get(0))?;
    Ok(if propio { vec![] } else { de_pasajes(&crate::biblioteca::pasajes_de(con, id)?) })
}

// ------------------------------------------------------------------ patrones

pub(super) const ENTERO: &str = r"\d{1,3}(?:[., ]\d{3})+|\d+";
const X: &str = r"\d{1,3}(?:[.,]\d{1,3})?";
const DE: &str = r"(?:SD|DE|DT|D\.\s?E\.|S\.\s?D\.|s\.d\.|desviaci[oó]n (?:t[ií]pica|est[aá]ndar))";
/// Quiénes: «107 participantes», «950 women». Parejas y familias no, que son dos o más.
const GENTE: &str = r"(?:participants?|respondents?|individuals?|adults?|students?|undergraduates?|patients?|subjects?|adolescents?|people|persons?|workers?|employees|nurses|teachers|volunteers|participantes?|personas?|sujetos?|estudiantes?|pacientes?|adult[oa]s?|adolescentes?|universitari[oa]s|alumn[oa]s|trabajador[ae]s|docentes|encuestad[oa]s|voluntari[oa]s|casos)";
/// Los números en letras, en los dos idiomas: una frase suele empezar con «Sixty-one students…».
const LETRAS: &[(&str, i64)] = &[
    ("one", 1), ("two", 2), ("three", 3), ("four", 4), ("five", 5), ("six", 6), ("seven", 7), ("eight", 8), ("nine", 9), ("ten", 10), ("eleven", 11), ("twelve", 12), ("thirteen", 13), ("fourteen", 14), ("fifteen", 15),
    ("sixteen", 16), ("seventeen", 17), ("eighteen", 18), ("nineteen", 19), ("twenty", 20), ("thirty", 30), ("forty", 40), ("fifty", 50), ("sixty", 60), ("seventy", 70), ("eighty", 80), ("ninety", 90), ("hundred", 100), ("thousand", 1000),
    ("uno", 1), ("una", 1), ("un", 1), ("dos", 2), ("tres", 3), ("cuatro", 4), ("cinco", 5), ("seis", 6), ("siete", 7), ("ocho", 8), ("nueve", 9), ("diez", 10), ("once", 11), ("doce", 12), ("trece", 13), ("catorce", 14), ("quince", 15),
    ("veinte", 20), ("treinta", 30), ("cuarenta", 40), ("cincuenta", 50), ("sesenta", 60), ("setenta", 70), ("ochenta", 80), ("noventa", 90), ("cien", 100), ("ciento", 100), ("doscientos", 200), ("doscientas", 200), ("trescientos", 300),
    ("trescientas", 300), ("cuatrocientos", 400), ("cuatrocientas", 400), ("quinientos", 500), ("quinientas", 500), ("mil", 1000),
];
const ELLAS: &str = r"(?:women|females?|girls|mujeres|femenino|chicas|niñas)";
const ELLOS: &str = r"(?:men|males?|boys|hombres|varones|masculino|chicos|niños)";

struct Patrones {
    edad: Vec<Regex>,
    desviacion: Regex,
    rango: Regex,
    porcentaje: [Regex; 2],
    n_dicho: Regex,
    gente: Regex,
    en_letras: Regex,
    ajena: Regex,
    otros: Regex,
    nuestra: Regex,
    marcas: Vec<(&'static str, Regex)>,
    los_dos: Vec<Regex>,
    falta: Regex,
    sexo: Regex,
    compuesta: Regex,
    repartidos: Regex,
    varias: Regex,
}

fn p() -> &'static Patrones {
    static P: OnceLock<Patrones> = OnceLock::new();
    P.get_or_init(|| {
        let re = |r: String| Regex::new(&r).expect("patrón");
        let media_y = format!(r"(?P<x>{X})\s*(?:years|años)?\s*[,;]\s*{DE}\s*[=:]\s*(?P<s>{X})");
        let unidos = r"[\s\d.,–-]*(?:(?:and|to|y|a|years|old|años|los|between|entre|from|de|edad|of age)\b[\s\d.,–-]*)*";
        let pc = |quien: &str| {
            let tras = r"\s*(?:$|[)\].,;:—]|(?:and|y|e|with|con|participated|participaron|were|fueron|of the (?:sample|participants|respondents)|de la (?:muestra|misma|población)|del total)\b)";
            re(format!(
                r"(?i)(?P<x>{X})\s?%\s*[)\]]?\s*(?:(?:of (?:the )?)?{GENTE}\s+)?(?:(?:were|was|identified as|self-identified as|eran|fueron|son|corresponden? al?|al)\s+)?(?:sexo |g[eé]nero )?{quien}\b{tras}|\b{quien}\s*(?:[(\[:=,]\s*(?:(?:n\s*=\s*)?(?:{ENTERO})\s*[,;:(\[]\s*)?|(?:,\s*)?(?:was|were|represent\p{{L}}*|constitu\p{{L}}*|account\p{{L}}* for|made up)\s+(?:el |un |the )?)\s*(?P<y>{X})\s?%\s*[)\]]*{tras}"
            ))
        };
        let quien = |a: &str, b: &str| {
            let cuantos = |k: &str, q: &str| format!(r"(?:n\s*=\s*)?(?P<{k}>{ENTERO})\s*(?:[(\[]\s*(?P<p{k}>{X})\s?%\s*[)\]]\s*)?(?:(?:were|was|eran|fueron|son)\s+)?{q}\b(?:\s*[(\[]\s*(?P<q{k}>{X})\s?%\s*[)\]])?");
            re(format!(r"(?i)\b(?P<n>{ENTERO})\s+(?:\p{{L}}+\s+){{0,2}}?{GENTE}\b(?P<entre>[^.;%]{{0,140}}?)\b{}\s*[,;]?\s*(?:(?:and|y|e|the rest|el resto)\s*[,(]*\s*){{1,2}}{}", cuantos("a", a), cuantos("b", b)))
        };
        Patrones {
            edad: vec![
                re(format!(r"(?i)\b(?:mean|average)\s+(?:[(\[]\s*(?:±\s*)?{DE}\s*[)\]]\s*)?(?:baseline\s+|participant\s+|sample\s+|patient\s+)?age\s*(?:(?:±|and)\s*{DE}\s*)?(?:at baseline\s*)?(?:of (?:the |our )?(?:total |whole |entire |final |study )?(?:participants|sample|respondents|patients|students|adults|subjects)\s*)?(?:\([^)\d]{{0,20}}\)\s*)?(?:was|of|=|:|is|being)?\s*(?:M\s*=\s*)?(?P<x>{X})\b")),
                re(format!(r"\bM\s?_?\{{?\s?(?:age|edad)\s?\}}?\s*[=:]\s*(?P<x>{X})\b")),
                re(format!(r"(?i)\bedad\s+(?:media|promedio)\s*(?:de (?:los|las|la) (?:participantes|muestra|encuestados|pacientes|estudiantes|sujetos)\s*)?(?:fue|era|es|=|:)?\s*(?:de\s*)?(?P<x>{X})\b")),
                re(format!(r"(?i)\b(?:media|promedio) de edad\s*(?:de (?:los|las|la) (?:\p{{L}}+\s+){{1,5}})?(?:fue|era|es|=|:)?\s*(?:de\s*)?(?P<x>{X})\b")),
                re(format!(r"(?i)\b(?:aged|(?:ages?|age range)(?:\s+of\s+(?:the\s+)?{GENTE})?(?:\s+rang\p{{L}}+)?|edad(?:es)?(?:\s+de\s+l[oa]s\s+{GENTE})?(?:\s+(?:comprendidas|oscil\p{{L}}+))?)\b{unidos}[(\[]\s*M\s*[=:]\s*{media_y}")),
                re(format!(r"(?i)\b(?:{ENTERO})\s+{GENTE}\s*años\s*[(\[]\s*M\s*[=:]\s*{media_y}")),
                re(format!(r"(?i)\b(?:{ENTERO})\s+{GENTE}\s*[(\[]\s*M\s*[=:]\s*{media_y}\s*(?:years|años)")),
                re(format!(r"(?i)\b(?:{ENTERO})\s+{GENTE}\s*[(\[]\s*M\s*[=:]\s*(?P<x>{X})\s*(?:years|años)\s*(?:old|of age|de edad)?\s*[,;)\]](?:\s*{DE}\s*[=:]\s*(?P<s>{X}))?")),
                re(format!(r"(?i)\b(?:M|mean)\s*[\[(]\s*{DE}\s*[\])]\s*(?:age\s*,|=)\s*(?P<x>{X})\s*[\[(]\s*(?P<s>{X})\s*[\])]\s*(?:years|años)")),
            ],
            desviacion: re(format!(r"^\s*(?:years|años)?(?: old| of age| de edad)?\s*(?:[,;(\[]\s*)*(?:{DE}\s*(?:=|:|,|de)?\s*|±\s*|(?:and|y|con)\s+(?:a |una )?(?:standard deviation|{DE})\s*(?:of|de)\s*)(?P<s>\d+[.,]\d+)")),
            rango: re(r"(?i)\b(?:(?P<dice>range|rango|min\.?|ranged|ranging|oscil\p{L}+)|aged|ages|edades|de edad|\d+ (?:mujeres|hombres|personas|participantes) de)\b\s*(?:of ages?|de edad|de edades?)?\s*(?:[=:,(]|from|between|entre|de|of|comprendid[ao]s?|was|fue|los|las|the)*(?:\s*(?:from|between|entre|de|los|las|fue|was|ages of|las edades de|comprendidas))*\s*(?P<a>\d{1,2})\s*(?:years|años)?\s*(?:–|-|—|−|\bto\b|\band\b|\ba\b|\by\b|[–-]\s*m[aá]x\.?)\s*(?:los\s+)?(?P<b>\d{2,3})\b".into()),
            porcentaje: [pc(ELLAS), pc(ELLOS)],
            n_dicho: re(format!(r"\b(?P<l>[nN])\s*=\s*(?P<n>{ENTERO})\b(?P<z>[.,]\d|\s?%)?")),
            gente: re(format!(r"(?i)\b(?P<n>{ENTERO})\s+(?:\p{{L}}+\s+){{0,2}}?{GENTE}\b|\b(?:sample|muestra)\b[^.;\d]{{0,25}}\b(?:of|de|por)\s+(?P<m>{ENTERO})\b(?P<z>[.,]\d|\s?%|\s*(?:years|años))?")),
            en_letras: re(format!(r"(?i)\b(?P<n>(?:{0})(?:(?:[ -]|\s(?:and|y)\s)(?:{0}))*)\s+(?:\p{{L}}+\s+){{0,2}}?{GENTE}\b", LETRAS.iter().map(|x| x.0).collect::<Vec<_>>().join("|"))),
            ajena: re(r"(?i)\bet al\b|\([^()]{2,90},?\s*(?:19|20)\d{2}[a-z]?[^()]{0,60}\)|\[\d{1,3}(?:[,–-]\s*\d{1,3})*\]".into()),
            otros: re(r"(?i)\b(?:previous|prior|earlier|other|another) (?:study|studies|research|work|findings)|\b(?:one|two|three|several|some|these) (?:\p{L}+ )?stud(?:y|ies)\b|\bmeta-?an[aá]l|\b(?:otros?|un) estudios?\b|\bprevios?\b".into()),
            nuestra: re(r"(?i)\b(?:we|our|nuestr[oa]s?|(?:present|current|this) study|(?:este|presente) estudio)\b".into()),
            marcas: vec![
                ("grupo", re(r"(?i)\b(?:sub-?)?(?:group|grupo|sample|muestra|cohorte?|arm|condition|condici[oó]n|cluster|conglomerado|perfil|profile|class|clase|study|estudio|experiment[oa]?|phase|fase|site|sede)s?\s+(?:\d\b|[A-D]\b|I{1,3}\b|one\b|two\b|uno\b|dos\b)|\b(?:first|second|third|primer[ao]?|segund[ao]|tercer[ao]?)\s+(?:sample|muestra|study|estudio|group|grupo|cohorte?)|\b(?:sub-?(?:sample|group|muestra|grupo)s?|control(?:es|s)?|groups?|grupos?|arms|intervention|intervenci[oó]n|experimental|placebo|treatment|tratamiento|condition|condici[oó]n|completers|dropouts|per country|por pa[ií]s)\b".into())),
                ("momento", re(r"(?i)\b(?:time|tiempo|wave|ola|round|ronda|year|año|week|semana|month|mes)\s?(?:\d{1,2}|one|two|I{1,3})\b|\b[TYW]\d\b|\bbaseline\b|\bfollow-?ups?\b|\bseguimiento\b|\bl[ií]nea (?:de )?base\b|\bpre-?test\b|\bpost-?test\b".into())),
                ("ellas", re(format!(r"(?i)\b{ELLAS}\b"))),
                ("ellos", re(format!(r"(?i)\b{ELLOS}\b"))),
            ],
            los_dos: vec![quien(ELLAS, ELLOS), quien(ELLOS, ELLAS)],
            falta: re(r"(?i)missing|unknown|undisclosed|other|non-?binary|prefer|transg|did not|didn|not report|declin|\bn/?a\b|sin dato|perdid|otr[oa]s?\b|no binari|no contest|no respond|no indic|no inform|prefiri|intersex|queer|divers|LGB".into()),
            sexo: re(r"(?i)\b(?:gender|sex|g[eé]nero|sexo|identif\p{L}*)\b".into()),
            compuesta: re(r"(?i)\b(?:consist|compris|compos|includ|conform|compuest|formad|integrad|constitu|sample of|muestra de)".into()),
            repartidos: re(r"(?i)\b(?:distribu|divid|assign|asign|allocat|repart|randomi[sz]ed|aleatoriz)".into()),
            varias: re(r"(?i)\b(?:study|estudio|sample|muestra|experiment[oa]?|cohorte?|phase|fase)\s+(?:2|two|dos|II|B)\b|\b(?:second|segund[ao]|two|dos)\s+(?:independent\s+|different\s+)?(?:samples?|muestras?|study|studies|estudios?|cohorts?|cohortes?|experiments?)\b".into()),
        }
    })
}

// ------------------------------------------------------------------ números

pub(super) fn entero(t: &str) -> Option<i64> {
    t.replace(['.', ',', ' '], "").parse().ok()
}

/// «one hundred and seven», «sesenta y uno».
fn de_letras(t: &str) -> i64 {
    let valor = |x: &str| LETRAS.iter().find(|l| l.0 == x).map_or(0, |l| l.1);
    t.to_lowercase().split([' ', '-']).map(valor).filter(|v| *v > 0).fold(0, |suma, v| match v {
        1000 => suma.max(1) * 1000,
        // «two hundred»; «ciento», solo
        100 if suma % 1000 > 0 && suma % 1000 < 10 => suma + suma % 1000 * 99,
        _ => suma + v,
    })
}

/// El valor y cuántos decimales lleva escritos.
pub(super) fn decimal(t: &str) -> Option<(f64, i32)> {
    let t = t.trim().replace(',', ".");
    Some((t.parse().ok()?, t.split('.').nth(1).map_or(0, |d| d.len() as i32)))
}

/// ¿Pueden ser el mismo número, uno con más decimales que otro? Vale redondear y vale cortar.
pub(super) fn iguales((a, da): (f64, i32), (b, db): (f64, i32)) -> bool {
    let (fino, basto, d) = if da >= db { (a, b, db) } else { (b, a, da) };
    let f = 10f64.powi(d);
    let (x, y) = (fino * f, basto * f);
    if da == db { (x - y).abs() < 1e-6 } else { y >= (x + 1e-9).floor() - 1e-6 && y <= (x - 1e-9).ceil() + 1e-6 }
}

// ------------------------------------------------------------------ lo que dice cada frase

#[derive(Clone, Copy, PartialEq, Debug)]
pub(super) enum Zona {
    Cabeza,
    Cuerpo,
}

#[derive(Clone, Debug)]
pub(super) struct Dato {
    pub medida: &'static str,
    pub x: (f64, i32),
    /// El otro extremo, si es un rango.
    pub y: f64,
    /// La desviación que acompaña a una media, o al revés.
    pub con: String,
    pub escrito: String,
    pub n: Option<i64>,
    pub marcas: BTreeSet<String>,
    pub zona: Zona,
    pub ingles: bool,
    /// La frase nombra a más de un número de personas, y no se sabe de cuál es la cifra.
    pub varios: bool,
    /// Para un rango: dice de quiénes es la muestra, o que es el rango que salió.
    pub firme: bool,
    pub lado: Lado,
}

/// La parte del artículo: el principio (el resumen, aunque la extracción lo llame de otro modo) y el método con los resultados. Lo
/// demás no se mira: en la introducción y en la discusión se habla de otros estudios.
fn zonas(ps: &[Pasaje]) -> Vec<Option<Zona>> {
    let suyo = |p: &Pasaje| matches!(p.seccion.as_str(), "Método" | "Resultados" | "Tablas");
    let primero = ps.iter().position(suyo).unwrap_or(ps.len());
    ps.iter().enumerate().map(|(i, p)| if suyo(p) { Some(Zona::Cuerpo) } else { (i < primero && p.pagina.unwrap_or(1) <= 2).then_some(Zona::Cabeza) }).collect()
}

fn limpio(t: &str) -> String {
    crate::analisis::sin_enfasis(t).replace(['\u{a0}', '\u{202f}', '\u{2009}', '\n'], " ").split_whitespace().collect::<Vec<_>>().join(" ")
}

/// La frase, o su trozo alrededor de lo encontrado si es muy larga.
fn recorte(t: &str, f: &str, m: (usize, usize)) -> String {
    if f.chars().count() <= 320 {
        return f.trim().to_string();
    }
    let ini = f.as_ptr() as usize - t.as_ptr() as usize;
    let (mut a, mut b) = (m.0.saturating_sub(140).max(ini), (m.1 + 140).min(ini + f.len()));
    while !t.is_char_boundary(a) || (a > ini && !t[..a].ends_with(' ')) {
        a -= 1;
    }
    while !t.is_char_boundary(b) || (b < ini + f.len() && !t[b..].starts_with(' ')) {
        b += 1;
    }
    format!("{}{}{}", if a > ini { "… " } else { "" }, t[a..b].trim(), if b < ini + f.len() { "…" } else { "" })
}

/// De cuántas personas habla: la «N» si hay una sola, o el único número de personas que se nombra. Una «n» pequeña, solo si está en
/// la misma frase.
fn cuantos(f: &str, misma: bool) -> Option<i64> {
    let unico = |v: BTreeSet<i64>| (v.len() == 1).then(|| *v.iter().next().expect("hay uno")).filter(|n| *n >= 10);
    let de = |letra: &str| unico(p().n_dicho.captures_iter(f).filter(|c| &c["l"] == letra && c.name("z").is_none()).filter_map(|c| entero(&c["n"])).collect());
    de("N").or_else(|| unico(gentes(f))).or_else(|| de("n").filter(|_| misma))
}

/// Los números de personas que nombra una frase, en cifras o en letras.
fn gentes(f: &str) -> BTreeSet<i64> {
    let q = p();
    let cifras = q.gente.captures_iter(f).filter(|c| c.name("z").is_none()).filter_map(|c| entero(c.name("n").or(c.name("m"))?.as_str()));
    cifras.chain(q.en_letras.captures_iter(f).map(|c| de_letras(&c["n"])).filter(|n| *n >= 10)).collect()
}

/// ¿Habla de otro estudio?
fn de_otros(f: &str) -> bool {
    p().ajena.is_match(f) || (p().otros.is_match(f) && !p().nuestra.is_match(f))
}

fn vecinas<'a>(t: &'a str, f: &str) -> [&'a str; 2] {
    let ini = f.as_ptr() as usize - t.as_ptr() as usize;
    let fin = ini + f.len();
    let antes = t[..ini].trim_end();
    let detras = t[fin..].char_indices().nth(2).map(|(i, _)| fin + i);
    [antes.char_indices().last().map_or("", |(i, _)| frase(t, i, antes.len())), detras.map_or("", |a| frase(t, a, a))]
}

/// Los grupos, los momentos y, para la edad, el sexo que nombra la frase. Lo que va detrás de «repartidos en tres grupos» no cuenta:
/// lo de antes es de todos.
fn marcas(f: &str, hasta: usize, con_sexo: bool) -> BTreeSet<String> {
    let q = p();
    let f = q.repartidos.find_at(f, hasta).map_or(f, |m| &f[..m.start()]);
    let mut v: BTreeSet<String> = q.marcas[..2].iter().flat_map(|(k, re)| re.find_iter(f).filter(move |m| !["self-", "self ", "auto-"].iter().any(|x| f[..m.start()].to_lowercase().ends_with(x))).map(move |m| format!("{k}:{}", m.as_str().to_lowercase().replace([' ', '-'], "")))).collect();
    let (ellas, ellos) = (q.marcas[2].1.is_match(f), q.marcas[3].1.is_match(f));
    // «46,7 % mujeres» dice cuántas hay, no que se hable solo de ellas
    if con_sexo && ellas != ellos && !q.porcentaje.iter().any(|re| re.is_match(f)) {
        v.insert(if ellas { "ellas" } else { "ellos" }.into());
    }
    v
}

/// Lo que dice de la muestra un trozo de texto. `(a, b)` son sitios en él.
fn datos(t: &str, pas: &Pasaje, zona: Zona) -> Vec<Dato> {
    let q = p();
    let mut v: Vec<Dato> = vec![];
    let mut anota = |medida: &'static str, x: (usize, usize), y: Option<(usize, usize)>, (a, b): (usize, usize), con: Option<(usize, usize)>| {
        let f = frase(t, a, b);
        let (Some(valor), escrito) = (decimal(&t[x.0..x.1]), t[x.0..x.1].to_string()) else { return };
        if de_otros(f) {
            return;
        }
        let texto = t[a..b].trim().trim_end_matches([',', ';', '.', ':']).to_string();
        v.push(Dato {
            medida,
            x: valor,
            y: y.and_then(|y| decimal(&t[y.0..y.1])).map_or(0.0, |y| y.0),
            con: con.map_or(String::new(), |c| t[c.0..c.1].replace(',', ".")),
            escrito: y.map_or(escrito.clone(), |y| format!("{escrito}–{}", &t[y.0..y.1])),
            n: cuantos(f, true).or_else(|| vecinas(t, f).into_iter().find_map(|f| cuantos(f, false))),
            marcas: marcas(f, b - (f.as_ptr() as usize - t.as_ptr() as usize), matches!(medida, "edad" | "desviacion" | "rango")),
            zona,
            varios: gentes(f).len() > 1,
            ingles: consulta::idioma(f) == "en",
            firme: q.compuesta.is_match(f),
            lado: Lado { frase: recorte(t, f, (a, b)), pagina: pas.pagina_de(&texto), texto },
        });
    };
    let sitio = |m: regex::Match| (m.start(), m.end());
    for c in q.edad.iter().flat_map(|re| re.captures_iter(t)) {
        let (todo, x) = (sitio(c.get(0).expect("todo")), sitio(c.name("x").expect("x")));
        if decimal(&t[x.0..x.1]).is_none_or(|(x, _)| !(8.0..100.0).contains(&x)) {
            continue;
        }
        let detras = q.desviacion.captures(&t[todo.1..]).and_then(|d| d.name("s")).map(|s| (todo.1 + s.start(), todo.1 + s.end()));
        let s = c.name("s").map(sitio).or(detras);
        anota("edad", x, None, todo, s);
        if let Some(s) = s {
            anota("desviacion", s, None, (todo.0, todo.1.max(s.1)), Some(x));
        }
    }
    for c in q.rango.captures_iter(t) {
        let (a, b) = (sitio(c.name("a").expect("a")), sitio(c.name("b").expect("b")));
        let (x, y): (u32, u32) = (t[a.0..a.1].parse().unwrap_or(0), t[b.0..b.1].parse().unwrap_or(0));
        let f = frase(t, a.0, b.1).to_lowercase();
        // el rango que se pedía para entrar no es el que salió
        if x >= 5 && y > x && y <= 110 && ["age", "edad", "años", "years"].iter().any(|k| f.contains(k)) && !["eligib", "elegib", "inclusi", "criteri", "score", "puntu"].iter().any(|k| f.contains(k)) {
            anota("rango", a, Some(b), sitio(c.get(0).expect("todo")), None);
        }
    }
    for (medida, re) in ["mujeres", "hombres"].into_iter().zip(&q.porcentaje) {
        for c in re.captures_iter(t) {
            anota(medida, sitio(c.name("x").or(c.name("y")).expect("uno")), None, sitio(c.get(0).expect("todo")), None);
        }
    }
    v
}

// ------------------------------------------------------------------ comparar

/// ¿Dicen lo mismo? Un rango dentro de otro puede ser el que se pedía y el que salió: solo choca si las dos frases describen la
/// muestra o las dos lo llaman «rango».
fn chocan(a: &Dato, b: &Dato) -> bool {
    if a.medida != "rango" {
        return !iguales(a.x, b.x);
    }
    let dentro = |a: &Dato, b: &Dato| a.x.0 >= b.x.0 && a.y <= b.y;
    let llama = |d: &Dato| ["range", "rango", "min"].iter().any(|k| d.lado.texto.to_lowercase().starts_with(k));
    (a.x.0, a.y) != (b.x.0, b.y) && ((a.firme && b.firme) || (llama(a) && llama(b)) || !(dentro(a, b) || dentro(b, a)))
}

/// ¿Hablan de lo mismo, por lo que nombra cada una? Un momento que solo dice una vale si el sexo o la edad casi no pueden cambiar con él.
fn mismos(a: &Dato, b: &Dato) -> bool {
    let sueltas: Vec<&String> = a.marcas.symmetric_difference(&b.marcas).collect();
    let de_uno = a.marcas.is_subset(&b.marcas) || b.marcas.is_subset(&a.marcas);
    sueltas.is_empty() || (de_uno && sueltas.iter().all(|m| m.starts_with("momento")) && (a.medida != "edad" || (a.x.0 - b.x.0).abs() < 0.5))
}

/// El único valor que dan esas frases; nada si dan varios, porque entonces hablan de más de un grupo.
fn uno<'a>(v: &[&'a Dato]) -> Option<&'a Dato> {
    let d = *v.first()?;
    v.iter().all(|x| !chocan(d, x)).then_some(d)
}

fn dos(a: &Dato, b: &Dato, n: Option<i64>) -> Contradiccion {
    Contradiccion { clase: a.medida, n, valores: vec![a.escrito.clone(), b.escrito.clone()], sale: String::new(), lados: vec![a.lado.clone(), b.lado.clone()] }
}

fn comparar(v: &[Dato], cuerpo: &[String], varias_muestras: bool) -> Vec<Contradiccion> {
    let mut salen = vec![];
    for medida in ["edad", "desviacion", "rango", "mujeres", "hombres"] {
        let todos = |z: Zona| v.iter().filter(move |d| d.medida == medida && d.zona == z);
        let de = |z: Zona| todos(z).filter(|d| !d.varios).collect::<Vec<_>>();
        let (cabeza, resto) = (de(Zona::Cabeza), de(Zona::Cuerpo));
        let mut por_n: BTreeMap<i64, Vec<&Dato>> = BTreeMap::new();
        cabeza.iter().for_each(|d| if let Some(n) = d.n { por_n.entry(n).or_default().push(d) });
        let mut hay = false;
        for (n, en_cabeza) in &por_n {
            let en_cuerpo: Vec<&Dato> = resto.iter().filter(|d| d.n == Some(*n)).copied().collect();
            let par = match (uno(en_cabeza), uno(&en_cuerpo)) {
                (Some(a), Some(b)) if chocan(a, b) => Some((a, b)),
                // el resumen y su traducción
                (None, _) => en_cabeza.iter().filter(|d| d.ingles).copied().collect::<Vec<_>>().first().and_then(|a| Some((*en_cabeza.iter().find(|b| !b.ingles && chocan(a, b))?, *a))).filter(|_| en_cabeza.len() == 2),
                _ => None,
            };
            if let Some((a, b)) = par.filter(|(a, b)| mismos(a, b)) {
                salen.push(dos(a, b, Some(*n)));
                hay = true;
            }
        }
        // en otro sitio que hable de lo mismo: un 32,9 suelto en una tabla de correlaciones no es una edad
        let suyas: &[&str] = if matches!(medida, "edad" | "desviacion") { &["age", "edad", "años", "years"] } else { &["men", "male", "girl", "boy", "mujer", "hombre", "var", "mascul", "femen", "gender", "sex", "género"] };
        let no_vuelve = |a: &Dato| !cuerpo.iter().any(|t| [a.escrito.replace(',', "."), a.escrito.replace('.', ",")].iter().any(|x| tablas::esta(t, x)) && suyas.iter().any(|k| t.to_lowercase().contains(k)));
        // la misma desviación con dos decimales y otra media (o al revés): es el mismo grupo, aunque no se diga de cuántos
        if !hay {
            let hermana = |a: &Dato, b: &Dato| a.con == b.con && decimal(&a.con).is_some_and(|c| c.1 >= 2) && chocan(a, b) && mismos(a, b) && no_vuelve(a);
            if let Some((a, b)) = todos(Zona::Cabeza).find_map(|a| Some((a, todos(Zona::Cuerpo).find(|b| hermana(a, b))?))) {
                salen.push(dos(a, b, a.n.filter(|_| a.n == b.n)));
                hay = true;
            }
        }
        // sin el mismo número de personas en las dos frases, solo si la cifra del resumen no vuelve a salir en ningún sitio
        if !hay && !varias_muestras && medida != "rango" && medida != "desviacion" {
            if let (Some(a), Some(b)) = (uno(&cabeza), uno(&resto)) {
                let otra_n = a.n.is_some() && b.n.is_some() && a.n != b.n;
                if !otra_n && no_vuelve(a) && a.marcas.is_empty() && b.marcas.is_empty() && chocan(a, b) {
                    salen.push(dos(a, b, a.n.or(b.n)));
                }
            }
        }
    }
    salen
}

/// «107 participantes (60 mujeres y 57 hombres)»: que sumen, y que sus porcentajes salgan de ahí.
fn sumas(t: &str, pas: &Pasaje) -> Vec<Contradiccion> {
    let q = p();
    let mut v = vec![];
    for c in q.los_dos.iter().flat_map(|re| re.captures_iter(t)) {
        let numero = |k: &str| c.name(k).and_then(|m| entero(m.as_str()));
        let (Some(n), Some(a), Some(b)) = (numero("n"), numero("a"), numero("b")) else { continue };
        let todo = c.get(0).expect("todo");
        let f = frase(t, todo.start(), todo.end());
        let entre = &c["entre"];
        // otro número de gente por medio: no se sabe de cuál son partes
        if de_otros(f) || n < 10 || a < 3 || b < 3 || q.gente.is_match(entre) || q.marcas[0].1.is_match(entre) || q.falta.is_match(f) {
            continue;
        }
        let texto = todo.as_str().trim().to_string();
        let lado = Lado { frase: recorte(t, f, (todo.start(), todo.end())), pagina: pas.pagina_de(&texto), texto };
        let mal = |clase, valores: Vec<String>, sale: String| Contradiccion { clase, n: Some(n), valores, sale, lados: vec![lado.clone()] };
        let [_, detras] = vecinas(t, f);
        if a + b > n || (a + b < n && entre.trim().chars().all(|c| !c.is_alphanumeric()) && !q.falta.is_match(detras)) {
            v.push(mal("suma", vec![a.to_string(), b.to_string()], (a + b).to_string()));
        } else if a + b == n {
            for (k, cuantos) in [("a", a), ("b", b)] {
                let Some(dicho) = c.name(&format!("p{k}")).or(c.name(&format!("q{k}"))).and_then(|m| decimal(m.as_str())) else { continue };
                let real = 100.0 * cuantos as f64 / n as f64;
                if tablas::lejos(real, dicho) {
                    v.push(mal("reparto", vec![cuantos.to_string(), format!("{} %", dicho.0)], format!("{real:.1} %")));
                    break;
                }
            }
        }
    }
    v
}

pub fn de_pasajes(ps: &[Pasaje]) -> Vec<Contradiccion> {
    let limpios: Vec<String> = ps.iter().map(|p| limpio(&p.texto)).collect();
    let zonas = zonas(ps);
    // cada frase con la de antes; una tabla, entera
    let cuerpo: Vec<String> = zonas.iter().zip(&limpios).filter(|(z, _)| **z != Some(Zona::Cabeza)).flat_map(|(_, t)| {
        let f: Vec<&str> = if t.contains("|---") { vec![t] } else { t.split(". ").collect() };
        (0..f.len()).map(|i| f[i.saturating_sub(1)..=i].join(". ")).collect::<Vec<_>>()
    }).collect();
    let mut v: Vec<Dato> = vec![];
    let mut salen = vec![];
    for ((pas, t), z) in ps.iter().zip(&limpios).zip(&zonas) {
        let Some(z) = z else { continue };
        if pas.texto.contains("|---") {
            v.extend(tablas::edades(pas, *z));
            salen.extend(tablas::bases(pas));
        } else {
            v.extend(datos(t, pas, *z));
            salen.extend(sumas(t, pas));
        }
    }
    // si faltan personas y en algún sitio se dice de quién no se sabe el sexo, ahí están
    let sin_decir = limpios.iter().flat_map(|t| t.split(". ")).any(|f| p().sexo.is_match(f) && p().falta.is_match(f));
    salen.retain(|c| !(sin_decir && c.clase == "suma" && c.sale.parse::<i64>().ok() < c.n));
    let mut todas = comparar(&v, &cuerpo, limpios.iter().zip(&zonas).any(|(t, z)| z.is_some() && p().varias.is_match(t)));
    todas.extend(salen);
    // los pasajes se solapan: lo mismo puede salir dos veces
    let mut vistas = BTreeSet::new();
    todas.retain(|c| vistas.insert((c.clase, c.valores.clone(), c.n)));
    todas
}

#[cfg(test)]
#[path = "interna_pruebas.rs"]
mod pruebas;
