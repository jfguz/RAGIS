//! Un texto con sus marcas de página y de sección, partido en pasajes que se pueden buscar y citar.
use super::{normalizar, seccion_excluida, separar_titulos, sin_marcas};

pub struct Pasaje {
    /// Página en la que empieza.
    pub pagina: Option<i64>,
    pub seccion: String,
    pub texto: String,
    /// Dónde pasa de página: desde qué carácter y a cuál.
    pub saltos: Vec<(usize, i64)>,
}

fn marca_pagina(p: &str) -> Option<i64> {
    let p = p.trim();
    let dentro = p.strip_prefix("<!--")?.strip_suffix("-->")?.trim();
    let n = dentro.strip_prefix("página").or_else(|| dentro.strip_prefix("pagina")).or_else(|| dentro.strip_prefix("page"))?;
    n.trim().parse().ok()
}

/// Limpia un párrafo: sin etiquetas <sup>, sin comentarios HTML, espacios simples.
fn limpiar_parrafo(p: &str) -> String {
    let mut s = p.to_string();
    for etiqueta in ["sup", "sub"] {
        while let (Some(a), Some(b)) = (s.find(&format!("<{etiqueta}>")), s.find(&format!("</{etiqueta}>"))) {
            if b < a {
                break;
            }
            s.replace_range(a..b + etiqueta.len() + 3, "");
        }
    }
    // llamadas de nota: «vida[^3]» → «vida»; la nota misma, «[^3]: texto» → «texto»
    while let Some(a) = s.find("[^") {
        let n = s[a + 2..].bytes().take_while(u8::is_ascii_digit).count();
        if n == 0 || s.as_bytes().get(a + 2 + n) != Some(&b']') {
            break;
        }
        let fin = a + 3 + n + usize::from(a == 0 && s.as_bytes().get(a + 3 + n) == Some(&b':'));
        s.replace_range(a..fin, "");
    }
    s.split_whitespace().collect::<Vec<_>>().join(" ").replace("**", "")
}

/// ¿Es una tabla de Markdown? (la mayoría de sus líneas empiezan y terminan con «|»)
fn es_tabla(p: &str) -> bool {
    let lineas: Vec<&str> = p.lines().map(str::trim).filter(|l| !l.is_empty()).collect();
    lineas.len() >= 2 && lineas.iter().filter(|l| l.starts_with('|')).count() * 10 >= lineas.len() * 8
}

/// Filas de una tabla en trozos de hasta ~`maximo` caracteres; cada trozo repite la cabecera (fila de nombres y
/// separador) para que se entienda solo. Una fila nunca se parte.
fn trozos_de_tabla(p: &str, maximo: usize) -> Vec<String> {
    let filas: Vec<String> = p.lines().map(|l| l.split_whitespace().collect::<Vec<_>>().join(" ")).filter(|l| !l.is_empty()).collect();
    let separador = |l: &str| l.starts_with('|') && l.chars().all(|c| matches!(c, '|' | '-' | ':' | ' '));
    let n_cab = match filas.iter().position(|l| separador(l)) {
        Some(i) if i <= 2 => i + 1,
        _ => 0,
    };
    let cabecera = filas[..n_cab].join("\n");
    let mut sal = vec![];
    let mut actual = cabecera.clone();
    for f in &filas[n_cab..] {
        if actual.chars().count() + f.chars().count() > maximo && actual.chars().count() > cabecera.chars().count() {
            sal.push(std::mem::replace(&mut actual, cabecera.clone()));
        }
        if !actual.is_empty() {
            actual.push('\n');
        }
        actual.push_str(f);
    }
    if actual.chars().count() > cabecera.chars().count() {
        sal.push(actual);
    }
    sal
}

/// Trocea por párrafos hasta ~`maximo` caracteres. Recuerda sección y página («<!-- página N -->») y omite las
/// secciones que no son evidencia (referencias, agradecimientos…). Un pasaje nunca mezcla dos secciones, y las
/// tablas van en pasajes propios, partidas por filas y con su cabecera, nunca por la mitad de una celda.
pub fn trocear(cuerpo: &str, maximo: usize) -> Vec<Pasaje> {
    trocear_sin(cuerpo, maximo, 60, &seccion_excluida)
}

/// Lo mismo para un borrador propio: solo se quitan las referencias. La financiación o los conflictos de interés cuentan.
pub fn trocear_borrador(cuerpo: &str, maximo: usize) -> Vec<Pasaje> {
    trocear_sin(cuerpo, maximo, 20, &|s| {
        let s = normalizar(&sin_marcas(s));
        ["referenc", "bibliogra", "works cited", "literature cited"].iter().any(|x| s.trim_start_matches(|c: char| c.is_ascii_digit() || c == '.' || c == ' ').starts_with(x))
    })
}

fn trocear_sin(cuerpo: &str, maximo: usize, minimo: usize, excluida: &dyn Fn(&str) -> bool) -> Vec<Pasaje> {
    let mut salida = Vec::new();
    let (mut seccion, mut pagina) = (String::new(), None::<i64>);
    let (mut actual, mut sec_actual, mut pag_actual) = (String::new(), String::new(), None::<i64>);
    let mut tras_tabla = false;
    let mut saltos: Vec<(usize, i64)> = vec![];
    let cerrar = |actual: &mut String, sec: &str, pag: Option<i64>, saltos: &mut Vec<(usize, i64)>, salida: &mut Vec<Pasaje>| {
        let t = actual.trim();
        let (largo, delante) = (t.chars().count(), actual.chars().take_while(|c| c.is_whitespace()).count());
        let suyos = std::mem::take(saltos).into_iter().map(|(i, n)| (i.saturating_sub(delante), n)).filter(|(i, _)| *i < largo).collect();
        if largo >= minimo {
            salida.push(Pasaje { pagina: pag, seccion: sec.to_string(), texto: t.to_string(), saltos: suyos });
        }
        actual.clear();
    };
    let cuerpo = cuerpo.replace("\r\n", "\n");
    for bruto in separar_titulos(&cuerpo).split("\n\n") {
        let bruto = bruto.trim();
        if bruto.is_empty() {
            continue;
        }
        if let Some(n) = marca_pagina(bruto) {
            pagina = Some(n);
            continue;
        }
        let ultima = |saltos: &[(usize, i64)], pag: Option<i64>| saltos.last().map(|s| s.1).or(pag);
        if bruto.starts_with("<!--") {
            continue;
        }
        if bruto.starts_with('#') && !bruto.contains('\n') {
            cerrar(&mut actual, &sec_actual, pag_actual, &mut saltos, &mut salida);
            seccion = sin_marcas(bruto);
            continue;
        }
        if excluida(&seccion) {
            continue;
        }
        if es_tabla(bruto) {
            // el título de la tabla («Table 2. …», último párrafo antes de ella) se queda con la tabla; el resto del
            // texto anterior se cierra como pasaje propio
            let corte = actual.rfind("\n\n").map(|i| i + 2).unwrap_or(0);
            let ultimo = actual[corte..].trim().to_string();
            let n = normalizar(&ultimo);
            let leyenda = !ultimo.is_empty() && ultimo.chars().count() <= 700 && ["table", "tabla", "tabela", "cuadro", "quadro"].iter().any(|x| n.starts_with(x));
            let prefijo = if leyenda { actual.truncate(corte); ultimo } else { String::new() };
            let (sec, pag) = (seccion.clone(), pagina);
            cerrar(&mut actual, &sec_actual, pag_actual, &mut saltos, &mut salida);
            for (i, t) in trozos_de_tabla(&limpiar_tabla(bruto), maximo * 2).into_iter().enumerate() {
                // cada trozo lleva el título: suelto, «0.92» no dice de qué tabla es
                let titulo = if i == 0 { prefijo.trim().to_string() } else { recortar_titulo(&prefijo) };
                let mut texto = if titulo.is_empty() { t } else { format!("{titulo}\n\n{t}") };
                cerrar(&mut texto, &sec, pag, &mut vec![], &mut salida);
            }
            tras_tabla = true;
            continue;
        }
        let p = limpiar_parrafo(bruto);
        if p.is_empty() {
            continue;
        }
        // la nota al pie va con su tabla: ahí se dice qué significa cada sigla y cada asterisco
        if std::mem::take(&mut tras_tabla) && es_nota_de_tabla(&p) {
            if let Some(u) = salida.last_mut() {
                u.texto.push_str("\n\n");
                u.texto.push_str(&p);
                continue;
            }
        }
        if actual.is_empty() {
            sec_actual = seccion.clone();
            pag_actual = pagina;
        }
        if !actual.is_empty() && actual.chars().count() + p.chars().count() > maximo {
            cerrar(&mut actual, &sec_actual, pag_actual, &mut saltos, &mut salida);
            sec_actual = seccion.clone();
            pag_actual = pagina;
        }
        if p.chars().count() > maximo * 2 {
            // párrafo enorme (PDF sin saltos): se parte por frases
            for frase in por_frases(&p).into_iter().flat_map(|f| por_palabras(f, maximo)) {
                if actual.chars().count() + frase.chars().count() > maximo && !actual.is_empty() {
                    cerrar(&mut actual, &sec_actual, pag_actual, &mut saltos, &mut salida);
                    sec_actual = seccion.clone();
                    pag_actual = pagina;
                }
                if let Some(n) = pagina.filter(|n| !actual.is_empty() && ultima(&saltos, pag_actual) != Some(*n)) {
                    saltos.push((actual.chars().count(), n));
                }
                actual.push_str(frase);
            }
            continue;
        }
        if !actual.is_empty() {
            actual.push_str("\n\n");
            if let Some(n) = pagina.filter(|n| ultima(&saltos, pag_actual) != Some(*n)) {
                saltos.push((actual.chars().count(), n));
            }
        }
        actual.push_str(&p);
    }
    cerrar(&mut actual, &sec_actual, pag_actual, &mut saltos, &mut salida);
    salida
}

/// Un párrafo en trozos que acaban donde acaba una frase, sin perder un carácter: ni «−0.|21» ni «et al.|» son finales.
pub(super) fn por_frases(p: &str) -> Vec<&str> {
    let (mut v, mut inicio) = (vec![], 0);
    let mut c = p.char_indices().peekable();
    while let Some((i, x)) = c.next() {
        if !matches!(x, '.' | '?' | '!') || (x == '.' && abreviatura(&p[inicio..=i])) {
            continue;
        }
        let mut fin = i + 1;
        // lo que cierra la frase va con ella: comillas, paréntesis y la llamada a una nota
        while let Some((j, y)) = c.next_if(|(_, y)| matches!(y, '.' | '?' | '!' | ')' | ']' | '"' | '”' | '’' | '»')) {
            fin = j + y.len_utf8();
        }
        let pegada = c.peek().is_some_and(|(_, y)| y.is_uppercase()) && p[..i].ends_with(char::is_lowercase);
        if pegada || c.peek().is_none_or(|(_, y)| y.is_whitespace()) {
            v.push(&p[inicio..fin]);
            inicio = fin;
        }
    }
    if inicio < p.len() {
        v.push(&p[inicio..]);
    }
    v
}

/// Lo que no tiene finales de frase (una lista de cifras, una bibliografía pegada) se corta en un espacio.
fn por_palabras(mut f: &str, maximo: usize) -> Vec<&str> {
    let mut v = vec![];
    while let Some((tope, _)) = f.char_indices().nth(maximo).filter(|_| f.chars().count() > maximo * 2) {
        let corte = f[..tope].rfind(char::is_whitespace).filter(|x| *x > 0).unwrap_or(tope);
        v.push(&f[..corte]);
        f = &f[corte..];
    }
    v.push(f);
    v
}

fn es_nota_de_tabla(p: &str) -> bool {
    let n = normalizar(p);
    p.chars().count() <= 900 && (["note", "nota", "source", "fuente", "abbreviations", "abreviaturas", "p <", "p<"].iter().any(|x| n.starts_with(x)) || p.starts_with(['*', '†', '‡', '§', '⁎']))
}

/// El título de una tabla en los trozos que siguen al primero: con su número y lo esencial.
fn recortar_titulo(t: &str) -> String {
    let t = t.trim();
    if t.chars().count() <= 140 { t.to_string() } else { format!("{}…", t.chars().take(140).collect::<String>().trim_end()) }
}

/// Como `limpiar_parrafo`, pero conserva los saltos de línea entre filas.
fn limpiar_tabla(p: &str) -> String {
    p.lines().map(limpiar_parrafo).filter(|l| !l.is_empty()).collect::<Vec<_>>().join("\n")
}

/// ¿Termina en una abreviatura, y no en el final de una frase? («et al.», «p.», «Viktor E.»)
pub(crate) fn abreviatura(hasta: &str) -> bool {
    let ultima: String = hasta.trim_end_matches('.').chars().rev().take_while(|c| c.is_alphabetic()).collect::<Vec<_>>().into_iter().rev().collect();
    let antes = hasta.trim_end_matches('.').strip_suffix(ultima.as_str()).and_then(|r| r.chars().next_back());
    // una letra suelta es una inicial («E.»), salvo que cierre paréntesis o fórmula
    let inicial = ultima.chars().count() == 1 && ultima.chars().all(char::is_uppercase) && antes.is_none_or(|c| c == ' ' || c == '.' || c == '(');
    inicial || matches!(normalizar(&ultima).as_str(), "al" | "p" | "pp" | "pag" | "pags" | "cf" | "vs" | "fig" | "figs" | "ej" | "eg" | "ie" | "dr" | "dra" | "ed" | "eds" | "vol" | "num" | "cap" | "trad" | "aprox" | "comp" | "st" | "ee")
}
