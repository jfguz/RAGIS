//! Texto: normalización, metadatos, título, troceado en pasajes (con página y sección) y consultas.
use std::collections::HashSet;
use unicode_normalization::UnicodeNormalization;

/// Minúsculas y sin acentos («Sentído» → «sentido»).
pub fn normalizar(s: &str) -> String {
    s.nfkd().filter(|c| !unicode_normalization::char::is_combining_mark(*c)).collect::<String>().to_lowercase()
}

/// Las letras por las que se ordena: sin tildes ni mayúsculas, y la ñ detrás de la n («Nuñez» va después de «Nunzio»). `en`: en
/// una lista en inglés la ñ es una n.
fn letras_de_orden(s: &str, en: bool) -> impl Iterator<Item = char> + '_ {
    let mut antes = ' ';
    s.nfkd()
        .filter_map(move |c| match std::mem::replace(&mut antes, c) {
            'n' | 'N' if c == '\u{303}' && !en => Some('ÿ'), // va detrás de la z y, descompuesta, no sale en ningún otro sitio
            _ => (!unicode_normalization::char::is_combining_mark(c)).then_some(c),
        })
        .flat_map(char::to_lowercase)
}

pub fn clave_de_orden(s: &str, en: bool) -> String {
    letras_de_orden(s, en).collect()
}

/// Para poner en orden alfabético, como en un diccionario en español. En la base es la ordenación «ES».
pub fn comparar(a: &str, b: &str) -> std::cmp::Ordering {
    letras_de_orden(a, false).cmp(letras_de_orden(b, false)).then_with(|| a.cmp(b))
}

const VACIAS: &[&str] = &[
    "que", "los", "las", "del", "con", "por", "para", "una", "uno", "unos", "unas", "como", "mas", "pero", "sus", "este",
    "esta", "estos", "estas", "entre", "sobre", "hay", "son", "ser", "fue", "han", "the", "and", "for", "with", "that",
    "this", "are", "was", "from", "what", "which", "cual", "cuales", "relacion", "existe", "segun", "donde", "cuando",
    "tiene", "tienen", "puede", "pueden", "muy", "sin", "tambien", "dice", "dicen", "how", "does", "there", "have", "has",
    "into", "their", "these", "those", "about", "qué", "cómo", "estudios", "estudio",
];

/// ¿Es una palabra sin contenido propio (artículos, preposiciones…)? La palabra va ya normalizada.
pub fn es_vacia(palabra: &str) -> bool {
    VACIAS.contains(&palabra)
}

/// «Autocontrol» → «autocontrol», para seguir una frase.
pub fn minuscula(t: &str) -> String {
    let mut c = t.chars();
    c.next().map(|x| x.to_lowercase().chain(c).collect()).unwrap_or_default()
}

/// Palabras útiles de un texto (sin acentos, 3+ letras, sin palabras vacías, sin repetir).
pub fn terminos(texto: &str) -> Vec<String> {
    let mut vistos = HashSet::new();
    normalizar(texto)
        .split(|c: char| !c.is_alphanumeric())
        .filter(|t| t.chars().count() >= 3 && !VACIAS.contains(t))
        .filter(|t| vistos.insert(t.to_string()))
        .map(String::from)
        .collect()
}

/// Consulta FTS5: cada término entre comillas y con prefijo, unidos con OR (bm25 ordena).
pub fn consulta_fts(consulta: &str) -> Option<String> {
    let t = terminos(consulta);
    if t.is_empty() {
        return None;
    }
    Some(t.iter().take(24).map(|x| format!("\"{}\"*", x.replace('"', ""))).collect::<Vec<_>>().join(" OR "))
}

#[derive(Default, Debug, Clone, PartialEq)]
pub struct Metadatos {
    pub titulo: String,
    pub autores: String,
    pub anio: Option<i64>,
    pub doi: String,
    pub revista: String,
    pub etiquetas: String,
}

/// Lee el bloque YAML inicial («---» … «---») y devuelve (metadatos, cuerpo sin el bloque).
/// Consulta FTS solo con lo que conviene buscar al pie de la letra: lo que va entre comillas, siglas («PIL», «MLQ-S»),
/// cifras y nombres propios en mitad de la frase («Steger»). `None` si no hay nada de eso.
pub fn consulta_exacta(consulta: &str) -> Option<String> {
    let mut sal: Vec<String> = vec![];
    let mut resto = consulta.to_string();
    for (a, b) in [('"', '"'), ('«', '»'), ('“', '”')] {
        while let Some(i) = resto.find(a) {
            let dentro_ini = i + a.len_utf8();
            let Some(j) = resto[dentro_ini..].find(b) else { break };
            let frase: Vec<String> = normalizar(&resto[dentro_ini..dentro_ini + j]).split(|c: char| !c.is_alphanumeric()).filter(|x| !x.is_empty()).map(String::from).collect();
            if !frase.is_empty() {
                sal.push(format!("\"{}\"", frase.join(" ")));
            }
            resto.replace_range(i..dentro_ini + j + b.len_utf8(), " ");
        }
    }
    let palabras: Vec<&str> = resto.split(|c: char| !(c.is_alphanumeric() || c == '-')).map(|p| p.trim_matches('-')).filter(|p| !p.is_empty()).collect();
    for (i, p) in palabras.iter().enumerate() {
        let letras: Vec<char> = p.chars().filter(|c| c.is_alphabetic()).collect();
        let sigla = letras.len() >= 2 && letras.iter().filter(|c| c.is_uppercase()).count() * 2 > letras.len();
        let cifra = p.chars().filter(|c| c.is_ascii_digit()).count() >= 2;
        let propio = i > 0 && letras.len() >= 4 && letras[0].is_uppercase() && letras[1..].iter().all(|c| c.is_lowercase());
        if sigla || cifra || propio {
            let partes: Vec<String> = normalizar(p).split(|c: char| !c.is_alphanumeric()).filter(|x| !x.is_empty()).map(String::from).collect();
            sal.push(format!("\"{}\"", partes.join(" ")));
        }
    }
    sal.dedup();
    (!sal.is_empty()).then(|| sal.join(" OR "))
}

pub fn separar_frontmatter(texto: &str) -> (Metadatos, String) {
    let t = texto.trim_start_matches('\u{feff}');
    let mut m = Metadatos::default();
    let Some(resto) = t.strip_prefix("---\n").or_else(|| t.strip_prefix("---\r\n")) else { return (m, t.to_string()) };
    let Some(fin) = resto.find("\n---") else { return (m, t.to_string()) };
    let cabecera = &resto[..fin];
    let cuerpo = resto[fin + 4..].trim_start_matches(['-', '\r', '\n']).to_string();
    let limpio = |v: &str| v.trim().trim_matches('"').trim_matches('\'').trim().to_string();
    let lineas: Vec<&str> = cabecera.lines().collect();
    for (i, linea) in lineas.iter().enumerate() {
        let Some((clave, valor)) = linea.split_once(':') else { continue };
        let clave = clave.trim().to_lowercase();
        let valor = valor.trim();
        match clave.as_str() {
            "title" | "titulo" | "título" => m.titulo = limpio(valor),
            "doi" => m.doi = limpiar_doi(&limpio(valor)),
            "year" | "anio" | "año" | "date" | "fecha" => m.anio = primer_anio(valor),
            "journal" | "revista" | "container-title" => m.revista = limpio(valor),
            "tags" | "etiquetas" | "keywords" => {
                m.etiquetas = valor.trim_matches(['[', ']']).split(',').map(limpio).filter(|x| !x.is_empty()).collect::<Vec<_>>().join(", ")
            }
            "author" | "authors" | "autores" | "autor" => {
                let mut lista: Vec<String> = if valor.is_empty() {
                    // lista YAML en las líneas siguientes («- Apellido, Nombre»)
                    lineas[i + 1..].iter().take_while(|l| l.trim_start().starts_with("- ")).map(|l| limpio(&l.trim_start()[2..])).collect()
                } else {
                    valor.trim_matches(['[', ']']).split(';').map(limpio).collect()
                };
                lista.retain(|x| !x.is_empty());
                m.autores = lista.join("; ");
            }
            _ => {}
        }
    }
    (m, cuerpo)
}

pub fn primer_anio(s: &str) -> Option<i64> {
    let b = s.as_bytes();
    (0..b.len().saturating_sub(3)).find_map(|i| {
        let trozo = &s.get(i..i + 4)?;
        let antes = i == 0 || !b[i - 1].is_ascii_digit();
        let despues = i + 4 >= b.len() || !b[i + 4].is_ascii_digit();
        let n: i64 = trozo.parse().ok()?;
        (antes && despues && (1500..=2100).contains(&n)).then_some(n)
    })
}

/// «https://doi.org/10.1/X.» → «10.1/x»
pub fn limpiar_doi(s: &str) -> String {
    let s = s.trim();
    let s = s.find("10.").map(|i| &s[i..]).unwrap_or("");
    // se quita la puntuación final; un «)» solo si sobra (el de «…(97)11096-0» es parte del DOI)
    let mut t = s.to_string();
    loop {
        let largo = t.len();
        t = t.trim_end_matches(['.', ',', ';', ']', '"', '\'']).to_string();
        if t.ends_with(')') && t.matches(')').count() > t.matches('(').count() {
            t.pop();
        }
        if t.len() == largo {
            break;
        }
    }
    t.to_lowercase()
}

/// Primer DOI que aparezca en el texto.
pub fn buscar_doi(texto: &str) -> Option<String> {
    let mut desde = 0;
    while let Some(i) = texto[desde..].find("10.") {
        let ini = desde + i;
        let resto = &texto[ini..];
        let fin = resto.find(|c: char| c.is_whitespace() || c == '<' || c == '>').unwrap_or(resto.len());
        let candidato = &resto[..fin];
        if let Some((pref, suf)) = candidato.split_once('/') {
            let n = &pref[3..];
            if (4..=9).contains(&n.len()) && n.chars().all(|c| c.is_ascii_digit() || c == '.') && suf.len() >= 2 {
                return Some(limpiar_doi(candidato));
            }
        }
        desde = ini + 3;
    }
    None
}

/// Quita marcas de Markdown y HTML sencillo («**Resultados**», «x<sup>1</sup>»).
pub fn sin_marcas(s: &str) -> String {
    let mut sal = String::with_capacity(s.len());
    let mut dentro = false;
    for (i, c) in s.char_indices() {
        match c {
            // «menores de < 5 años» no es una etiqueta
            '<' if s[i + 1..].starts_with(|c: char| c.is_ascii_alphabetic() || "/!?".contains(c)) => dentro = true,
            '>' if dentro => dentro = false,
            _ if !dentro => sal.push(c),
            _ => {}
        }
    }
    sal.replace("**", "").replace("__", "").replace('\\', "").trim().trim_matches(['*', '_', ' ', ':', '#']).trim().to_string()
}

/// Secciones que no son evidencia: referencias, bibliografía, agradecimientos, financiación…
pub fn seccion_excluida(seccion: &str) -> bool {
    let s = normalizar(&sin_marcas(seccion));
    let s = s.trim_start_matches(|c: char| c.is_ascii_digit() || c == '.' || c == ' ');
    [
        "references", "referencias", "bibliografia", "bibliography", "referencias bibliograficas", "acknowledgments",
        "acknowledgements", "acknowledgment", "agradecimientos", "literature cited", "works cited", "conflict of interest",
        "conflicts of interest", "conflicto de intereses", "funding", "financiamiento", "financiacion", "declaration of competing interest",
    ]
    .iter()
    .any(|x| s == *x || s.starts_with(&format!("{x} ")))
}

/// Frases de una respuesta (para comprobar el respaldo de cada una). Las citas que siguen al punto («. [2]») quedan
/// con su frase; «3.5» no corta.
pub fn frases(texto: &str) -> Vec<String> {
    let cs: Vec<char> = texto.chars().collect();
    let mut sal = Vec::new();
    let mut actual = String::new();
    let mut i = 0;
    let empujar = |actual: &mut String, sal: &mut Vec<String>| {
        let t = actual.split_whitespace().collect::<Vec<_>>().join(" ");
        if !t.is_empty() {
            sal.push(t);
        }
        actual.clear();
    };
    while i < cs.len() {
        let c = cs[i];
        actual.push(c);
        i += 1;
        if !matches!(c, '.' | '?' | '!' | '\n') || (c == '.' && abreviatura(&actual)) {
            continue;
        }
        loop {
            let mut k = i;
            while k < cs.len() && cs[k] == ' ' {
                k += 1;
            }
            if k < cs.len() && cs[k] == '[' {
                if let Some(off) = cs[k..].iter().position(|&x| x == ']') {
                    let dentro: String = cs[k + 1..k + off].iter().collect();
                    if !dentro.is_empty() && dentro.chars().all(|x| x.is_ascii_digit() || ", ;".contains(x)) {
                        actual.push(' ');
                        actual.extend(&cs[k..=k + off]);
                        i = k + off + 1;
                        continue;
                    }
                }
            }
            break;
        }
        if i >= cs.len() || cs[i].is_whitespace() {
            empujar(&mut actual, &mut sal);
        }
    }
    empujar(&mut actual, &mut sal);
    sal
}

pub mod codificacion;
pub mod ordenes;
/// «… (IC del 95 % = 1.43, 4.68) }.»: la llave con que el modelo cierra su JSON, dentro del texto. Las emparejadas se quedan.
pub fn sin_llave_suelta(t: &str) -> String {
    if !t.contains('}') || t.matches('{').count() >= t.matches('}').count() {
        return t.to_string();
    }
    t.replace(" }", "").replace("\"}", "").replace('}', "")
}

#[cfg(test)]
mod pruebas;
mod titulos;
mod trozos;
pub use titulos::{separar_titulos, sin_codigo, titulo};
pub(crate) use trozos::abreviatura;
pub use trozos::{trocear, trocear_borrador, Pasaje};
