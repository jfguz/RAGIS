//! Quién firma un artículo y de qué año es, leídos en su primera página: para los que no llevan DOI y ninguna base conoce.
//! Es una propuesta, y así se dice: con dudas no se propone nada.
use super::Pagina;
use crate::formatos;
use crate::literatura::fusion::norm_titulo;
use regex::Regex;
use std::sync::LazyLock;

/// Lo que nunca está en un nombre de persona, aunque empiece con mayúscula.
const NO_ES_NOMBRE: &str = " resumen abstract resumo keywords palabras clave introduccion introduction introducao background original article articulo research revista journal volumen volume numero issue vol autor autores author authors received accepted published recibido aceptado publicado edited reviewed editor correspondence correspondencia email doi open access review revision universidad university hospital calle street avenue spain espana mexico argentina uruguay chile colombia brasil brazil usa uk china en in of the and para por con sobre un una los las el la ";
const PARTICULAS: &str = " de del la las los da do dos das di du van von der den le el al bin ibn ter ten y e ";

/// (autores como «Apellido, Nombre; …», año). Vacíos si no está claro.
pub fn firma(ps: &[Pagina], titulo: &str, declarado: &str, este_anio: i64) -> (String, Option<i64>) {
    let Some(p) = ps.first() else { return Default::default() };
    let en_espanol = matches!(crate::literatura::consulta::idioma(&ps.iter().take(2).flat_map(|p| &p.lineas).map(|l| l.texto.as_str()).take(80).collect::<Vec<_>>().join(" ")), "es");
    (autores(p, titulo, declarado, en_espanol), anio(p, este_anio))
}

fn autores(p: &Pagina, titulo: &str, declarado: &str, en_espanol: bool) -> String {
    // «Sandra Pérez Rodríguez» firma con los dos también en una revista en inglés
    let hispano = |n: &str| n.chars().any(|c| "áéíóúñÁÉÍÓÚÑ".contains(c)) || n.split(' ').any(|w| w.len() > 3 && w.ends_with("ez"));
    let poner = |v: Vec<String>| {
        let casi_todos = v.iter().filter(|n| hispano(n)).count() * 2 >= v.len();
        let uno = |n: &String| if n.contains(',') { formatos::persona(n) } else if en_espanol || casi_todos || hispano(n) { formatos::invertir_con_dos_apellidos(n, en_espanol) } else { formatos::invertir_nombre(n) };
        v.iter().map(uno).collect::<Vec<_>>().join("; ")
    };
    let debajo = bajo_el_titulo(p, titulo, declarado);
    if !debajo.is_empty() {
        return poner(debajo);
    }
    // lo que declara el archivo, si esas personas están escritas en la página. Un solo nombre no vale: suele ser quien lo guardó, o
    // solo la primera firma
    let pagina = norm_titulo(&p.lineas.iter().map(|l| l.texto.as_str()).collect::<Vec<_>>().join(" "));
    let v = nombres(declarado, declarado);
    let esta = |n: &String| norm_titulo(n).split(' ').filter(|w| w.len() > 2).all(|w| pagina.contains(w));
    if v.len() > 1 && v.iter().all(esta) { poner(v) } else { String::new() }
}

struct Renglon {
    arriba: f32,
    izq: f32,
    der: f32,
    tam: f32,
    texto: String,
}

/// Los renglones de la página, de arriba abajo: el PDF parte uno en varios trozos cada vez que cambia el tamaño de la letra. Lo que
/// queda lejos a la derecha es de otra columna.
fn renglones<'a>(ls: impl Iterator<Item = &'a super::Linea>) -> Vec<Renglon> {
    let mut ls: Vec<_> = ls.filter(|l| l.texto.chars().any(char::is_alphabetic) || l.texto.contains([',', ';'])).collect();
    ls.sort_by(|a, b| a.arriba.total_cmp(&b.arriba));
    let mut filas: Vec<Vec<&super::Linea>> = vec![];
    for l in ls {
        match filas.last_mut() {
            Some(f) if l.arriba - f[0].arriba <= 4.0 => f.push(l),
            _ => filas.push(vec![l]),
        }
    }
    let mut v: Vec<Renglon> = vec![];
    for mut f in filas {
        f.sort_by(|a, b| a.izq.total_cmp(&b.izq));
        let arriba = f[0].arriba;
        let desde = v.len();
        for l in f {
            match v[desde..].last_mut() {
                Some(r) if l.izq - r.der < 15.0 => (r.der, r.tam, r.texto) = (l.der, r.tam.max(l.tam), juntar(&r.texto, &l.texto)),
                _ => v.push(Renglon { arriba, izq: l.izq, der: l.der, tam: l.tam, texto: l.texto.clone() }),
            }
        }
    }
    v
}

/// Dos firmas una al lado o debajo de la otra son dos; un nombre partido, uno.
fn juntar(a: &str, b: &str) -> String {
    // «…Pereira²; Rose Mary» y debajo «Costa Rosa Andrade Silva³»: si las demás llevan su llamada, a la última le falta el resto
    let entera = !LLAMADAS.is_match(a) || LLAMADAS.find_iter(a).last().is_some_and(|m| a[m.end()..].trim().is_empty());
    let dos = entera && !a_medias(a) && !b.trim_start().starts_with([',', ';', '*']) && !nombres(a, "").is_empty() && !nombres(b, "").is_empty();
    if a.is_empty() { b.to_string() } else if dos { format!("{a} ; {b}") } else if a.ends_with('-') { format!("{a}{b}") } else { format!("{a} {b}") }
}

/// Quienes firman debajo del título: seguidos, o cada uno con su afiliación. Si la lista se corta a medias o algo no se entiende, nada.
fn bajo_el_titulo(p: &Pagina, titulo: &str, declarado: &str) -> Vec<String> {
    let t = norm_titulo(titulo);
    let suyo = |x: &str| {
        let x = norm_titulo(x);
        x.len() > 3 && t.contains(&x)
    };
    let Some(tam) = p.lineas.iter().filter(|l| suyo(&l.texto)).map(|l| l.tam).max_by(f32::total_cmp) else { return vec![] };
    let del_titulo: Vec<_> = p.lineas.iter().filter(|l| l.tam > tam - 0.5 && suyo(&l.texto)).collect();
    let (izq, fin) = del_titulo.iter().fold((f32::MAX, 0.0f32), |a, l| (a.0.min(l.izq), a.1.max(l.abajo)));
    // lo que va en una columna a la izquierda del título es de la revista
    let filas = renglones(p.lineas.iter().filter(|l| l.arriba >= fin - 2.0 && l.der > izq));
    let (mut v, mut junto): (Vec<String>, String) = (vec![], String::new());
    let mut hasta = 0.0f32;
    for (k, f) in filas.iter().enumerate() {
        let l = f.texto.as_str();
        // el resumen puede ir en otra columna, a la derecha de las firmas
        let al_lado = f.izq > izq + 60.0 && (EMPIEZA_EL_TEXTO.is_match(l) || !junto.is_empty() && f.izq > hasta + 10.0);
        if f.arriba > fin + 220.0 || !al_lado && EMPIEZA_EL_TEXTO.is_match(l) {
            break;
        }
        let con = juntar(&junto, l);
        let suyos = nombres(&con, declarado);
        if !suyos.is_empty() {
            (v, junto, hasta) = (suyos, con, hasta.max(f.der));
        } else if al_lado {
            continue;
        } else if v.is_empty() {
            // un subtítulo o el título en otro idioma pueden ir en medio
            let ts = trozos(l);
            if ts.len() == 1 && es_nombre(&ts[0]) && con_lo_suyo(&filas, k) {
                return uno_a_uno(&filas[k + 1..], ts[0].clone(), f.tam, declarado);
            }
            if !junto.is_empty() || ts.iter().any(|x| es_nombre(x) && se_conoce(x, declarado)) {
                (junto, hasta) = (con, hasta.max(f.der));
            }
        } else if v.len() == 1 && de_alguien(l) {
            return uno_a_uno(&filas[k..], v.remove(0), filas[k - 1].tam, declarado);
        } else if a_medias(&junto) && !de_alguien(l) || empieza_a_medias(l) {
            return vec![];
        } else {
            break;
        }
    }
    // «Olmedoa»: la llamada quedó pegada al apellido y no hay forma de saber dónde acaba
    let pegadas = !LETRAS.is_match(&junto) && filas.iter().any(|f| f.texto.starts_with("a ") && f.texto[2..].starts_with(char::is_uppercase) && AFILIACION.is_match(&f.texto));
    if pegadas { vec![] } else { v }
}

/// ¿Lleva debajo su correo o su identificador?
fn con_lo_suyo(filas: &[Renglon], k: usize) -> bool {
    filas.iter().skip(k + 1).take(3).any(|f| f.texto.contains('@') || f.texto.contains("orcid.org/"))
}

/// Cada persona con su correo y su universidad debajo. Tienen que salir tantas como correos o identificadores.
fn uno_a_uno(filas: &[Renglon], primera: String, tam: f32, declarado: &str) -> Vec<String> {
    let mut v = vec![primera];
    let (mut correos, mut orcid, mut sitios) = (0, 0, 0);
    for (k, f) in filas.iter().enumerate() {
        let l = f.texto.as_str();
        if EMPIEZA_EL_TEXTO.is_match(l) {
            break;
        }
        correos += l.contains('@') as usize;
        orcid += l.contains("orcid.org/") as usize;
        sitios += formatos::es_institucion(l) as usize;
        if (f.tam - tam).abs() > 0.6 || de_alguien(l) {
            continue;
        }
        let ts = trozos(l);
        if ts.len() == 1 && es_nombre(&ts[0]) && (se_conoce(&ts[0], declarado) || con_lo_suyo(filas, k)) {
            v.extend(ts);
        }
    }
    // un autor puede dar dos correos, pero tiene un solo ORCID
    let cuantas = if orcid > 0 { orcid } else { correos };
    if v.len() == cuantas || cuantas <= 1 && v.len() <= sitios.max(1) { v } else { vec![] }
}

/// Un correo, un identificador o el sitio donde trabaja: lo que va debajo de quien firma.
fn de_alguien(l: &str) -> bool {
    static NOTA: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"^\s*(?:[\d*†‡]+|[a-h])\s*\p{Lu}").expect("expresión fija"));
    l.contains('@') || l.to_lowercase().contains("orcid") || formatos::es_institucion(l) || NOTA.is_match(l) || AFILIACION.is_match(l)
}

/// ¿Queda alguien por nombrar?
fn a_medias(t: &str) -> bool {
    let t = LLAMADAS.replace_all(t, "");
    let t = t.trim_end();
    t.ends_with([',', ';', '-', '&', '·', '•', '|', '●']) || [" and", " y", " e"].iter().any(|x| t.ends_with(x))
}

fn empieza_a_medias(t: &str) -> bool {
    ["and ", "y ", "& ", ", "].iter().any(|x| t.starts_with(x))
}

static EMPIEZA_EL_TEXTO: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"(?i)^\s*(?:resumen|abstract|resumo|r[ée]sum[ée]|summary|introducci[óo]n|introduction|introdução|palabras clave|keywords|article info|highlights|background|objetivos?|objectives?)\b").expect("expresión fija"));
static AFILIACION: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"(?i)\b(?:universi|facult|depart|school|hospital|institut|college|centro|center|centre|laborator|escuela)").expect("expresión fija"));
static LLAMADAS: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"[\d¹²³⁴⁵⁶⁷⁸⁹⁰ªº*⁎∗†‡§¶#✉\]]+(?:\s*,\s*[\d¹²³⁴⁵⁶⁷⁸⁹⁰*⁎∗†‡§¶#✉]+)*").expect("expresión fija"));
/// «Samuele Zilioli a,»: la llamada a la afiliación, suelta.
static LETRAS: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"\s[a-h](?:\s*,\s*[a-h*⁎∗])*(\s*(?:[,;|*⁎∗†‡§]|$)|\s+(?:and|y|e|&)\s)").expect("expresión fija"));

/// Los trozos de un renglón entre comas, puntos y «y», sin llamadas ni títulos académicos.
fn trozos(linea: &str) -> Vec<String> {
    static ENTRE: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"\s*[;,·•●|]\s*(?:(?:y|e|and|&)\s)?\s*|\s+(?:y|e|and|&)\s+").expect("expresión fija"));
    static TITULOS: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"(?i)^(?:by|por|autor(?:es|a|as)?|authors?)\s*:?\s+|,?\s*\b(?:Ph\.?\s?D|M\.?\s?D|M\.?Sc|B\.?Sc|MPH|MSW|RN|Dr|Dra|Prof|Lic|Mg)\b\.?").expect("expresión fija"));
    static GRADOS: LazyLock<Regex> = LazyLock::new(|| Regex::new(r",\s*(?:MA|MS|BA|BS|EdD|PsyD|DPhil|FRCP|FAAN|LCSW)\b").expect("expresión fija"));
    static MARIA: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"\bM\.?ª\.?").expect("expresión fija"));
    let t = MARIA.replace_all(linea, "María");
    let t = LETRAS.replace_all(&t, " ,$1 ");
    let t = LLAMADAS.replace_all(&t, " , ");
    let t = GRADOS.replace_all(&t, " ");
    let t = TITULOS.replace_all(&t, " ");
    let t = t.trim().trim_start_matches("and ").trim_start_matches("y ").trim_start_matches("& ");
    let t = ["and", "y", "&"].iter().find_map(|x| t.strip_suffix(x).filter(|r| r.ends_with([' ', ',']))).unwrap_or(t);
    ENTRE.split(t).map(|x| x.trim_matches(|c: char| !c.is_alphanumeric() && c != '.').split_whitespace().map(separar).collect::<Vec<_>>().join(" ")).filter(|x| x.chars().any(char::is_alphabetic)).collect()
}

/// «Clara Olmedo¹ y Julián Prat²*» → las dos personas. Vacío si algún trozo no parece el nombre de nadie.
fn nombres(linea: &str, declarado: &str) -> Vec<String> {
    // «Olmedo, Clara; Prat, Julián»
    let por_punto: Vec<&str> = linea.split(';').map(str::trim).filter(|x| !x.is_empty()).collect();
    if por_punto.len() > 1 && por_punto.iter().all(|x| x.split(", ").count() == 2) {
        let del_reves: Vec<String> = por_punto.iter().filter_map(|x| x.split_once(", ").map(|(a, n)| format!("{} {}", n.trim(), a.trim()))).collect();
        if del_reves.iter().all(|x| es_nombre(x) && x.chars().any(char::is_lowercase)) && del_reves.iter().any(|x| se_conoce(x, declarado)) {
            return por_punto.iter().map(|x| x.split_whitespace().collect::<Vec<_>>().join(" ")).collect();
        }
    }
    let trozos = trozos(linea);
    if trozos.is_empty() || trozos.len() > 60 {
        return vec![];
    }
    // «Olmedo, C.» partido por la coma: se vuelve a juntar si todos los trozos pares son iniciales
    let iniciales = |x: &str| x.split([' ', '-']).all(|w| w.trim_end_matches('.').chars().count() <= 2 && w.starts_with(char::is_uppercase));
    if trozos.len().is_multiple_of(2) && trozos.chunks(2).all(|c| iniciales(&c[1]) && !iniciales(&c[0]) && c[0].chars().all(|x| x.is_alphabetic() || " -'’\u{2010}".contains(x))) {
        return trozos.chunks(2).map(|c| format!("{}, {}", c[0], c[1])).collect();
    }
    // un nombre corriente, una inicial o varias llamadas a la afiliación dicen que son personas y no un rótulo con mayúsculas
    let conocidos = trozos.iter().filter(|x| se_conoce(x, declarado)).count();
    let llamadas = LLAMADAS.is_match(linea) || LETRAS.is_match(linea);
    static TITULADO: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"\b(?:P[Hh]\.?\s?D|MD|M\.D|Dr|Dra|Prof|MSc)\b").expect("expresión fija"));
    if (conocidos * 3 >= trozos.len() || TITULADO.is_match(linea) || llamadas && (conocidos > 0 || trozos.len() > 1)) && trozos.iter().all(|x| es_nombre(x)) {
        trozos.into_iter().map(|x| if x.chars().any(char::is_lowercase) { x } else { con_minusculas(&x) }).collect()
    } else {
        vec![]
    }
}

fn es_nombre(x: &str) -> bool {
    let w: Vec<&str> = x.split(' ').collect();
    let en = |lista: &str, p: &str| lista.contains(&format!(" {} ", crate::texto::normalizar(p.trim_end_matches('.'))));
    (2..=6).contains(&w.iter().filter(|p| p.starts_with(char::is_uppercase)).count())
        && !x.contains([':', '@', '/', '(', '"', '“', '«', '?'])
        && !formatos::es_institucion(x)
        && w.iter().all(|p| en(PARTICULAS, p) || p.starts_with(char::is_uppercase) && p.chars().all(|c| c.is_alphabetic() || matches!(c, '.' | '-' | '\'' | '’' | '\u{2010}')))
        && !w.iter().any(|p| p.starts_with(char::is_uppercase) && p.chars().count() > 1 && en(NO_ES_NOMBRE, p) && !en(PARTICULAS, p))
        && w.last().is_some_and(|p| p.starts_with(char::is_uppercase) && p.chars().filter(|c| c.is_alphabetic()).count() > 1)
}

fn se_conoce(x: &str, declarado: &str) -> bool {
    let w: Vec<&str> = x.split(' ').collect();
    w.iter().any(|p| p.trim_end_matches('.').chars().count() == 1) || crate::codigos::nombres::puede_ser_de_pila(w[0].split(['-', '\u{2010}']).next().unwrap_or("")) || !declarado.is_empty() && norm_titulo(declarado).contains(&norm_titulo(x))
}

/// «YichenWang»: el PDF perdió el espacio. «McGeehan» y «VanderWeele» son así.
fn separar(p: &str) -> String {
    match p.char_indices().skip(1).find(|(_, c)| c.is_uppercase()) {
        Some((i, _)) if p[..i].chars().all(char::is_alphabetic) && p[..i].chars().any(char::is_lowercase) && p[..i].chars().count() > 3 && !matches!(&p[..i], "Vander" | "Vanden" | "Della" | "Fitz") => format!("{} {}", &p[..i], &p[i..]),
        _ => p.to_string(),
    }
}

fn con_minusculas(x: &str) -> String {
    x.split(' ').map(|p| if p.contains('.') && p.chars().count() < 5 { p.to_string() } else {
        let mut sal = String::new();
        let mut mayuscula = !PARTICULAS.contains(&format!(" {} ", p.to_lowercase()));
        for c in p.chars() {
            if mayuscula { sal.push(c) } else { sal.extend(c.to_lowercase()) }
            mayuscula = !c.is_alphabetic();
        }
        sal
    }).collect::<Vec<_>>().join(" ")
}

/// El año en que salió. Las fechas de recepción y las de los trabajos citados no valen.
fn anio(p: &Pagina, este: i64) -> Option<i64> {
    static ANIO: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"\b(19[5-9]\d|20\d\d)\b").expect("expresión fija"));
    static SALIO: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"(?i)©|\(c\)\s*(?:19|20)|copyright|publi(?:shed|cad[oa]|cación|cation)|available online|en línea|\bvol\b|\bvol\.|volumen|volume|\bn(?:úm|um|o|º)\b\.?|\bissn\b|\bpp\b").expect("expresión fija"));
    static OTRA: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"(?i)received|recibido|recebido|submitted|enviado|revised|revisado").expect("expresión fija"));
    static CUADERNO: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"(?:19|20)\d\d\s*[;,:]\s*\d+\s*[(:,]|\d+\s*\(\d+\)[^)]*\((?:19|20)\d\d\)|\((?:19|20)\d\d\)[,:]?\s*\d+\s*[(:,]").expect("expresión fija"));
    let borde = |l: &super::Linea| l.abajo < p.alto * 0.18 || l.arriba > p.alto * 0.85;
    let de = |t: &str| ANIO.find_iter(t).filter_map(|m| m.as_str().parse::<i64>().ok()).filter(|a| *a <= este + 1).max();
    let el_mayor = |vale: &dyn Fn(&super::Linea) -> bool| p.lineas.iter().filter(|l| !OTRA.is_match(&l.texto) && vale(l)).filter_map(|l| de(&l.texto)).max();
    el_mayor(&|l| borde(l) && CUADERNO.is_match(&l.texto)).or_else(|| el_mayor(&|l| borde(l) && SALIO.is_match(&l.texto))).or_else(|| el_mayor(&|l| SALIO.is_match(&l.texto))).or_else(|| el_mayor(&borde))
}

#[cfg(test)]
mod pruebas {
    use super::*;
    use crate::pdf::Linea;

    fn pagina(v: &[(&str, f32, f32)]) -> Vec<Pagina> {
        vec![Pagina { ancho: 595.0, alto: 842.0, lineas: v.iter().map(|(t, tam, y)| Linea { texto: t.to_string(), tam: *tam, negrita: false, izq: 56.0, der: 500.0, arriba: *y, abajo: y + tam }).collect(), tablas: vec![], declarado: String::new() }]
    }

    #[test]
    fn quien_firma_y_cuando() {
        let t = "Cubierta de veza y erosión en viñedos de ladera: un ensayo de tres años";
        let p = pagina(&[("Cuadernos de Suelo y Viña, 11(2), 45-58 (2019)", 9.0, 40.0), ("Cubierta de veza y erosión en viñedos", 16.0, 70.0), ("de ladera: un ensayo de tres años", 16.0, 90.0), ("Clara Olmedo1 y Julián Prat Soler2*", 10.0, 120.0), ("1 Universidad de la República", 8.0, 135.0), ("Resumen", 12.0, 160.0), ("Bravo (2012) dice que el suelo de los viñedos es otro.", 10.0, 300.0)]);
        assert_eq!(firma(&p, t, "", 2026), ("Olmedo, Clara; Prat Soler, Julián".into(), Some(2019)));
        // sin nombres debajo: lo que declara el archivo, si está escrito en la página
        let q = pagina(&[("Agua y vid", 16.0, 70.0), ("Se estudió el agua de dieciséis parcelas durante años.", 10.0, 120.0), ("Correspondencia con Inés Terán en su despacho", 8.0, 800.0)]);
        assert_eq!(firma(&q, "Agua y vid", "Inés Terán; Mapa Dieciséis", 2026).0, "");
        assert_eq!(firma(&q, "Agua y vid", "Inés Terán", 2026).0, "", "uno solo suele ser quien guardó el archivo");
        // la lista sigue y no se entiende: a medias no se propone
        let r = pagina(&[("Agua y vid", 16.0, 70.0), ("Clara Olmedo, Julián Prat,", 10.0, 100.0), ("con la gente de la viña", 10.0, 115.0)]);
        assert_eq!(firma(&r, "Agua y vid", "", 2026).0, "");
        let r = pagina(&[("Agua y vid", 16.0, 70.0), ("Clara Olmedo, Julián", 10.0, 100.0), ("Prat and Milou Fredrix", 10.0, 115.0), ("Universidad de la República", 10.0, 130.0)]);
        assert_eq!(firma(&r, "Agua y vid", "", 2026).0, "Olmedo, Clara; Prat, Julián; Fredrix, Milou");
        assert_eq!(firma(&q, "Agua y vid", "Usuario de Windows", 2026), (String::new(), None));
        // cada una con lo suyo debajo
        let u = |otro: &str| pagina(&[("Agua y vid", 16.0, 70.0), ("Clara Olmedo", 11.0, 100.0), ("clara@uni.example", 11.0, 112.0), ("Universidad de Chiapas", 11.0, 124.0), (otro, 11.0, 150.0), ("prat@uni.example", 11.0, 162.0), ("Riobamba, Ecuador", 11.0, 174.0), ("Resumen", 11.0, 200.0), ("Julio Verne", 11.0, 220.0)]);
        assert_eq!(firma(&u("Julián Prat"), "Agua y vid", "", 2026).0, "Olmedo, Clara; Prat, Julián");
        assert_eq!(firma(&u("Equipo de la viña"), "Agua y vid", "", 2026).0, "", "falta una: no se propone una lista incompleta");
    }

    #[test]
    fn lo_que_parece_un_nombre() {
        for (l, bien) in [
            ("Clara Olmedo, Julián Prat y Marta de la Fuente", vec!["Clara Olmedo", "Julián Prat", "Marta de la Fuente"]),
            ("CLARA OLMEDO GARCÍA¹, JULIÁN PRAT²", vec!["Clara Olmedo García", "Julián Prat"]),
            ("Michael F. Steger, Ph.D., and Patricia Frazier, Ph.D.", vec!["Michael F. Steger", "Patricia Frazier"]),
            ("Olmedo, Clara; Prat Soler, Julián", vec!["Olmedo, Clara", "Prat Soler, Julián"]),
            ("Samuele Zilioli a, *, Richard B. Slatcher a , Anthony D. Ong b", vec!["Samuele Zilioli", "Richard B. Slatcher", "Anthony D. Ong"]),
            ("Tomasz Krzysztyniak 1 , Katarzyna Stachnik 2,3 and", vec!["Tomasz Krzysztyniak", "Katarzyna Stachnik"]),
            ("Olga Vallès-Fructuosoa,b, Antoni Ruz-Peña c", vec![]),
            ("YichenWang, MA1 and Anthony D. Ong, PhD1,2, *,", vec!["Yichen Wang", "Anthony D. Ong"]),
            ("Olmedo, C., Prat, J. M.", vec!["Olmedo, C.", "Prat, J. M."]),
            ("Universidad de la República, Montevideo", vec![]),
            ("Life Satisfaction and Meaning", vec![]),
            ("Background: The purpose of this study", vec![]),
            ("Se comparó una cubierta de veza", vec![]),
        ] {
            assert_eq!(nombres(l, ""), bien, "{l}");
        }
    }

    #[test]
    fn el_anio_no_sale_de_lo_citado() {
        let de = |v: &[(&str, f32, f32)]| firma(&pagina(v), "T", "", 2026).1;
        assert_eq!(de(&[("Received: 3 May 2018 / Accepted: 9 March 2020 / Published online: 2 April 2020", 8.0, 60.0)]), None, "mezcladas en un renglón, no se sabe");
        assert_eq!(de(&[("© The Author(s) 2021", 8.0, 800.0), ("Según Frankl (1946) y Steger (2024)", 10.0, 400.0)]), Some(2021));
        assert_eq!(de(&[("Según Frankl (1946)", 10.0, 400.0)]), None);
    }
}
