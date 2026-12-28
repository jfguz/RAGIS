//! De Word, OpenDocument, HTML y EPUB a Markdown: títulos con su nivel, listas, tablas, notas al pie y, si el libro las
//! trae, las páginas de la edición impresa. Sin dependencias: un lector de etiquetas que aguanta el HTML mal cerrado.
use std::io::Read;

pub mod epub;
pub mod html;
pub mod odt;
pub mod word;

/// Lo más que se saca de un archivo, en texto: unas 8000 páginas. Un archivo de pocos kilobytes puede estar hecho para ocupar
/// gigas al abrirse, y un servidor compartido no se puede quedar sin memoria.
pub const TOPE_TEXTO: usize = 20 << 20;
pub const DEMASIADO: &str = "Ese archivo tiene demasiado texto: se leen hasta 20 MB, unas 8000 páginas. Divídelo en partes.";
/// Lo más que ocupa, ya abierto, lo que un documento comprimido tiene que leer.
const TOPE_ABIERTO: u64 = 80 << 20;
pub const MUY_GRANDE: &str = "Ese archivo ocupa demasiado al abrirse (más de 80 MB sin contar las imágenes). Divídelo en partes.";

/// Lo que se saca de un archivo además del texto.
#[derive(Debug, Default, Clone, PartialEq)]
pub struct Convertido {
    pub markdown: String,
    pub titulo: String,
    /// «Apellido, Nombre; …» o tal como venga.
    pub autores: String,
    pub anio: Option<i64>,
    pub doi: String,
    pub isbn: String,
    pub revista: String,
    /// «book» si es un libro; vacío, si no se sabe.
    pub clase: &'static str,
}

impl Convertido {
    /// Lo que declara el propio archivo (EPUB, página web) vale mientras una cabecera YAML no diga otra cosa.
    pub fn completar(&self, m: &mut crate::texto::Metadatos) {
        if m.autores.is_empty() {
            m.autores = self.autores.clone();
            m.anio = m.anio.or(self.anio);
        }
        if m.revista.is_empty() {
            m.revista = self.revista.clone();
        }
    }
}

#[derive(Debug, PartialEq)]
pub enum Pieza<'a> {
    /// Nombre en minúsculas, atributos sin leer, y si se cierra sola (`<x/>`).
    Abre(String, &'a str, bool),
    Cierra(String),
    Texto(&'a str),
}

/// Recorre las etiquetas de un XML o un HTML. Los comentarios y las instrucciones no salen.
pub struct Piezas<'a> {
    resto: &'a str,
    /// Dentro de `<script>` o `<style>` nada es etiqueta hasta su cierre.
    crudo: Option<String>,
    /// Ya pasó la primera etiqueta que no es `<?xml …?>`.
    empezado: bool,
}

pub fn piezas(s: &str) -> Piezas<'_> {
    Piezas { resto: s, crudo: None, empezado: false }
}

impl Piezas<'_> {
    /// Bytes que quedan por leer.
    pub fn faltan(&self) -> usize {
        self.resto.len()
    }
}

fn buscar_sin_caja(s: &str, que: &str) -> Option<usize> {
    let (b, q) = (s.as_bytes(), que.as_bytes());
    (0..(b.len() + 1).saturating_sub(q.len())).find(|&i| b[i..i + q.len()].eq_ignore_ascii_case(q))
}

impl<'a> Iterator for Piezas<'a> {
    type Item = Pieza<'a>;
    fn next(&mut self) -> Option<Pieza<'a>> {
        loop {
            if self.resto.is_empty() {
                return None;
            }
            if let Some(n) = self.crudo.take() {
                let fin = buscar_sin_caja(self.resto, &format!("</{n}")).unwrap_or(self.resto.len());
                self.resto = &self.resto[fin..];
                continue;
            }
            if let Some(r) = self.resto.strip_prefix("<!--") {
                self.resto = r.find("-->").map_or("", |i| &r[i + 3..]);
                continue;
            }
            if let Some(r) = self.resto.strip_prefix("<![CDATA[") {
                let i = r.find("]]>").unwrap_or(r.len());
                let t = &r[..i];
                self.resto = r.get(i + 3..).unwrap_or("");
                return Some(Pieza::Texto(t));
            }
            let sigue = self.resto.as_bytes().get(1).copied().unwrap_or(b' ');
            if self.resto.starts_with('<') && (sigue.is_ascii_alphabetic() || matches!(sigue, b'/' | b'!' | b'?')) {
                // el cierre es el primer «>» fuera de comillas
                let (mut fin, mut comilla) = (self.resto.len(), None);
                // las entidades de «<!DOCTYPE html [ … ]>» llevan sus propios «>»; solo hay uno, y va al principio
                let doctype = !std::mem::replace(&mut self.empezado, sigue != b'?') && sigue == b'!';
                let mut hasta = 0;
                for (i, c) in self.resto.bytes().enumerate().skip(1) {
                    match comilla {
                        Some(q) if c == q => comilla = None,
                        Some(_) => {}
                        None if c == b'"' || c == b'\'' => comilla = Some(c),
                        None if c == b'[' && doctype && hasta == 0 => hasta = self.resto[i..].find(']').filter(|n| self.resto[i + n + 1..].trim_start().starts_with('>')).map_or(1, |n| i + n),
                        None if c == b'>' && i > hasta => {
                            fin = i;
                            break;
                        }
                        None => {}
                    }
                }
                let dentro = &self.resto[1..fin];
                self.resto = self.resto.get(fin + 1..).unwrap_or("");
                if dentro.starts_with(['!', '?']) {
                    continue;
                }
                if let Some(n) = dentro.strip_prefix('/') {
                    return Some(Pieza::Cierra(n.trim().to_ascii_lowercase()));
                }
                let sola = dentro.ends_with('/');
                let dentro = dentro.trim_end_matches('/');
                let corte = dentro.find(char::is_whitespace).unwrap_or(dentro.len());
                let nombre = dentro[..corte].to_ascii_lowercase();
                if !sola && matches!(nombre.as_str(), "script" | "style") {
                    self.crudo = Some(nombre.clone());
                }
                return Some(Pieza::Abre(nombre, &dentro[corte..], sola));
            }
            // el primer carácter ya se sabe que no abre una etiqueta
            let uno = self.resto.chars().next().map_or(1, char::len_utf8);
            let fin = self.resto[uno..].find('<').map_or(self.resto.len(), |i| i + uno);
            let t = &self.resto[..fin];
            self.resto = &self.resto[fin..];
            return Some(Pieza::Texto(t));
        }
    }
}

/// El valor de un atributo, sin distinguir mayúsculas en el nombre.
pub fn atributo(attrs: &str, nombre: &str) -> Option<String> {
    let mut desde = 0;
    while let Some(i) = buscar_sin_caja(&attrs[desde..], nombre).map(|i| i + desde) {
        desde = i + nombre.len();
        let suelto = i == 0 || attrs.as_bytes()[i - 1].is_ascii_whitespace();
        let Some(r) = attrs[desde..].trim_start().strip_prefix('=').filter(|_| suelto) else { continue };
        let r = r.trim_start();
        let v = match r.chars().next() {
            Some(q @ ('"' | '\'')) => r[1..].split(q).next().unwrap_or(""),
            _ => r.split_whitespace().next().unwrap_or(""),
        };
        return Some(entidades(v));
    }
    None
}

/// Las referencias de carácter de XML y las de HTML que salen en español, portugués, francés e inglés.
pub fn entidades(s: &str) -> String {
    if !s.contains('&') {
        return s.to_string();
    }
    const NOMBRES: &[(&str, &str)] = &[
        ("amp", "&"), ("lt", "<"), ("gt", ">"), ("quot", "\""), ("apos", "'"), ("nbsp", " "), ("aacute", "á"), ("eacute", "é"), ("iacute", "í"), ("oacute", "ó"), ("uacute", "ú"), ("ntilde", "ñ"), ("uuml", "ü"),
        ("Aacute", "Á"), ("Eacute", "É"), ("Iacute", "Í"), ("Oacute", "Ó"), ("Uacute", "Ú"), ("Ntilde", "Ñ"), ("Uuml", "Ü"), ("iexcl", "¡"), ("iquest", "¿"), ("laquo", "«"), ("raquo", "»"), ("ldquo", "“"), ("rdquo", "”"),
        ("lsquo", "‘"), ("rsquo", "’"), ("sbquo", "‚"), ("bdquo", "„"), ("ndash", "–"), ("mdash", "—"), ("hellip", "…"), ("middot", "·"), ("bull", "•"), ("deg", "°"), ("ordm", "º"), ("ordf", "ª"), ("copy", "©"), ("reg", "®"), ("trade", "™"),
        ("euro", "€"), ("pound", "£"), ("sect", "§"), ("para", "¶"), ("times", "×"), ("divide", "÷"), ("minus", "−"), ("plusmn", "±"), ("le", "≤"), ("ge", "≥"), ("ne", "≠"), ("asymp", "≈"), ("alpha", "α"), ("beta", "β"), ("gamma", "γ"),
        ("delta", "δ"), ("Delta", "Δ"), ("epsilon", "ε"), ("eta", "η"), ("theta", "θ"), ("kappa", "κ"), ("lambda", "λ"), ("mu", "μ"), ("micro", "µ"), ("pi", "π"), ("rho", "ρ"), ("sigma", "σ"), ("Sigma", "Σ"), ("tau", "τ"), ("phi", "φ"),
        ("chi", "χ"), ("omega", "ω"), ("agrave", "à"), ("egrave", "è"), ("ograve", "ò"), ("acirc", "â"), ("ecirc", "ê"), ("icirc", "î"), ("ocirc", "ô"), ("ucirc", "û"), ("atilde", "ã"), ("otilde", "õ"), ("ccedil", "ç"), ("Ccedil", "Ç"),
        ("auml", "ä"), ("euml", "ë"), ("iuml", "ï"), ("ouml", "ö"), ("Ouml", "Ö"), ("Auml", "Ä"), ("szlig", "ß"), ("aring", "å"), ("oslash", "ø"), ("sup2", "²"), ("sup3", "³"), ("frac12", "½"), ("ensp", " "), ("emsp", " "), ("thinsp", " "),
        ("shy", ""), ("zwnj", ""), ("zwj", ""), ("infin", "∞"), ("rarr", "→"), ("larr", "←"), ("dagger", "†"), ("Dagger", "‡"),
    ];
    let mut sal = String::with_capacity(s.len());
    let mut resto = s;
    while let Some(i) = resto.find('&') {
        sal.push_str(&resto[..i]);
        resto = &resto[i..];
        // solo cerca: buscarlo hasta el final por cada «&» tardaba horas con un archivo hecho de ellos
        let hallado = resto.bytes().skip(1).take(11).position(|b| b == b';').and_then(|n| {
            let nombre = &resto[1..n + 1];
            let c = match nombre.strip_prefix('#') {
                Some(num) => {
                    let c = num.strip_prefix(['x', 'X']).map_or_else(|| num.parse().ok(), |h| u32::from_str_radix(h, 16).ok()).and_then(char::from_u32)?;
                    if c == '\u{a0}' { " ".to_string() } else { c.to_string() }
                }
                None => NOMBRES.iter().find(|x| x.0 == nombre)?.1.to_string(),
            };
            Some((c, n + 2))
        });
        match hallado {
            Some((c, n)) => {
                sal.push_str(&c);
                resto = &resto[n..];
            }
            None => {
                sal.push('&');
                resto = &resto[1..];
            }
        }
    }
    sal + resto
}

/// Markdown que se va escribiendo por bloques.
#[derive(Default)]
pub struct Hoja {
    bloques: Vec<String>,
    actual: String,
    /// Páginas que empiezan dentro del párrafo en curso: se marcan al cerrarlo.
    paginas: Vec<String>,
    /// Tablas abiertas, de fuera adentro: filas y si se está dentro de una celda.
    tablas: Vec<Vec<Vec<String>>>,
    /// Notas al pie pendientes: van detrás de su párrafo, para que conserven su apartado y su página.
    notas: Vec<String>,
    /// Bytes que se llevan escritos, contando las celdas vacías.
    gastado: usize,
}

impl Hoja {
    /// ¿Cabe eso todavía? Pasado el tope no se escribe nada más, y al terminar se dice.
    fn cabe(&mut self, n: usize) -> bool {
        self.gastado = self.gastado.saturating_add(n);
        self.gastado <= TOPE_TEXTO
    }

    pub fn escribir(&mut self, t: &str) {
        if self.cabe(t.len()) {
            self.actual.push_str(t);
        }
    }

    pub fn salto(&mut self) {
        self.escribir("\n");
    }

    /// Cierra el párrafo en curso, con lo que lleve delante («## », «- »…).
    pub fn cerrar(&mut self, delante: &str) {
        let t = self.actual.split('\n').map(|l| l.split_whitespace().collect::<Vec<_>>().join(" ")).filter(|l| !l.is_empty()).collect::<Vec<_>>();
        self.actual.clear();
        if !t.is_empty() {
            if let Some(celda) = self.tablas.last_mut().and_then(|t| t.last_mut()).and_then(|f| f.last_mut()) {
                if !celda.is_empty() {
                    celda.push(' ');
                }
                celda.push_str(&t.join(" "));
            } else {
                let titulo = delante.starts_with('#');
                let es_lista = clase_de_punto(delante).is_some();
                let b = format!("{delante}{}", t.join(if titulo { " " } else { "\n" }));
                // los puntos seguidos de una lista van juntos
                match self.bloques.last_mut() {
                    Some(u) if sigue_lista(u, delante) => {
                        u.push('\n');
                        u.push_str(&b);
                    }
                    _ => {
                        // las notas de un punto esperan a que acabe la lista
                        let (antes, suyas) = self.notas.iter().cloned().partition::<Vec<_>, _>(|n| !b.contains(n.split(':').next().unwrap_or("[^")));
                        self.bloques.extend(antes);
                        self.notas = suyas;
                        self.bloques.push(b);
                    }
                }
                if !es_lista {
                    self.bloques.append(&mut self.notas);
                }
            }
        }
        if self.tablas.is_empty() {
            for p in std::mem::take(&mut self.paginas) {
                self.bloques.push(format!("<!-- página {p} -->"));
            }
        }
    }

    pub fn pagina(&mut self, n: &str) {
        let n: String = n.chars().filter(char::is_ascii_digit).collect();
        if n.is_empty() {
            return;
        }
        if self.actual.trim().is_empty() && self.tablas.is_empty() {
            self.bloques.push(format!("<!-- página {n} -->"));
        } else {
            self.paginas.push(n);
        }
    }

    pub fn abrir_tabla(&mut self) {
        self.cerrar("");
        self.tablas.push(vec![]);
    }

    pub fn fila(&mut self) {
        self.cerrar("");
        if let Some(t) = self.cabe(8).then_some(self.tablas.last_mut()).flatten() {
            t.push(vec![]);
        }
    }

    /// `ancho`: columnas que ocupa.
    pub fn celda(&mut self, ancho: usize) {
        self.cerrar("");
        let ancho = ancho.clamp(1, 50);
        if let Some(t) = self.cabe(8 * ancho).then_some(self.tablas.last_mut()).flatten() {
            if t.is_empty() {
                t.push(vec![]);
            }
            if let Some(f) = t.last_mut() {
                f.extend(std::iter::repeat_n(String::new(), ancho - 1));
                f.push(String::new());
            }
        }
    }

    pub fn cerrar_tabla(&mut self) {
        self.cerrar("");
        let Some(mut t) = self.tablas.pop() else { return };
        t.retain(|f| f.iter().any(|c| !c.is_empty()));
        let n = t.iter().map(Vec::len).max().unwrap_or(0);
        // una tabla dentro de otra se vuelve a escribir en cada celda que la contiene
        if !self.cabe(t.len() * n * 3 + if self.tablas.is_empty() { 0 } else { t.iter().flatten().map(String::len).sum() }) {
            return;
        }
        let texto = if n < 2 || t.len() < 2 {
            // una tabla de una celda o una columna solo coloca texto en la hoja
            t.into_iter().flatten().filter(|c| !c.is_empty()).collect::<Vec<_>>().join("\n\n")
        } else {
            let linea = |f: &[String]| format!("| {} |", (0..n).map(|i| f.get(i).map_or(String::new(), |c| c.replace('|', "\\|"))).collect::<Vec<_>>().join(" | "));
            let mut v = vec![linea(&t[0]), format!("|{}", " --- |".repeat(n))];
            v.extend(t[1..].iter().map(|f| linea(f)));
            v.join("\n")
        };
        if texto.is_empty() {
            return;
        }
        match self.tablas.last_mut().and_then(|t| t.last_mut()).and_then(|f| f.last_mut()) {
            Some(c) => c.push_str(&texto.replace('\n', " ")), // tabla dentro de una celda
            None => {
                self.bloques.push(texto);
                self.bloques.append(&mut self.notas);
            }
        }
    }

    pub fn en_tabla(&self) -> bool {
        !self.tablas.is_empty()
    }

    /// Aparta lo que se esté escribiendo; al volver se recupera con `reponer`.
    pub fn apartar(&mut self) -> String {
        std::mem::take(&mut self.actual)
    }

    /// Lo escrito desde `apartar` pasa a ser la nota `n`, y se sigue donde se estaba.
    pub fn nota(&mut self, antes: String, n: &str) {
        let t = std::mem::replace(&mut self.actual, antes);
        let t = t.split_whitespace().collect::<Vec<_>>().join(" ");
        self.llamada(n, &t);
    }

    /// La llamada de una nota que ya se tiene escrita.
    pub fn llamada(&mut self, n: &str, texto: &str) {
        if !texto.is_empty() && self.cabe(texto.len()) {
            self.actual.push_str(&format!("[^{n}]"));
            self.notas.push(format!("[^{n}]: {texto}"));
        }
    }

    pub fn bloque(&mut self, t: String) {
        self.bloques.push(t);
    }

    pub fn terminar(mut self) -> Result<String, String> {
        if self.gastado > TOPE_TEXTO {
            return Err(DEMASIADO.into());
        }
        while !self.tablas.is_empty() {
            self.cerrar_tabla();
        }
        self.cerrar("");
        self.bloques.append(&mut self.notas);
        Ok(self.bloques.join("\n\n"))
    }
}

/// ¿Es un punto de lista? `true`: numerado.
fn clase_de_punto(l: &str) -> Option<bool> {
    let l = l.trim_start();
    if l.starts_with("- ") {
        return Some(false);
    }
    l.split_once(". ").is_some_and(|(n, _)| !n.is_empty() && n.len() < 4 && n.bytes().all(|c| c.is_ascii_digit())).then_some(true)
}

/// El punto `nuevo` va con la lista `u`: está dentro de uno de sus puntos o es de la misma clase que el primero.
fn sigue_lista(u: &str, nuevo: &str) -> bool {
    match (clase_de_punto(u), clase_de_punto(nuevo)) {
        (Some(a), Some(b)) => a == b || nuevo.starts_with(' '),
        _ => false,
    }
}

/// «  - » o «  3. », según el nivel de la lista.
pub(crate) fn punto(nivel: usize, numero: Option<usize>) -> String {
    format!("{}{}", "  ".repeat(nivel.saturating_sub(1).min(20)), numero.map_or("- ".into(), |n| format!("{n}. ")))
}

/// Un archivo de texto de dentro de un ZIP. Con tope, que lo que `abrir_zip` sumó puede ser mentira: si lo pasa, no se lee.
pub(crate) fn de_zip(z: &mut zip::ZipArchive<std::io::Cursor<&[u8]>>, nombre: &str) -> Option<String> {
    let mut b = vec![];
    z.by_name(nombre).ok()?.take(TOPE_ABIERTO + 1).read_to_end(&mut b).ok()?;
    // hay programas de Windows que escriben el texto en UTF-16
    let de_dos = |de: fn([u8; 2]) -> u16| char::decode_utf16(b[2..].as_chunks::<2>().0.iter().map(|p| de(*p))).map(|c| c.unwrap_or('\u{fffd}')).collect::<String>();
    if b.len() as u64 <= TOPE_ABIERTO {
        match b.get(..2) {
            Some([0xff, 0xfe]) => return Some(de_dos(u16::from_le_bytes)),
            Some([0xfe, 0xff]) => return Some(de_dos(u16::from_be_bytes)),
            _ => {}
        }
    }
    (b.len() as u64 <= TOPE_ABIERTO).then(|| String::from_utf8(b).unwrap_or_else(|e| String::from_utf8_lossy(e.as_bytes()).into_owned()))
}

pub(crate) fn abrir_zip(bytes: &[u8]) -> Result<zip::ZipArchive<std::io::Cursor<&[u8]>>, String> {
    let mut z = zip::ZipArchive::new(std::io::Cursor::new(bytes)).map_err(|_| "El archivo está dañado o no es de ese tipo.".to_string())?;
    // un ZIP puede traer un archivo de texto que al abrirse ocupe gigas; las imágenes no se abren
    let abierto: u64 = (0..z.len()).filter_map(|i| z.by_index_raw(i).ok().filter(|f| [".xml", "html", ".htm"].iter().any(|x| f.name().to_ascii_lowercase().ends_with(x))).map(|f| f.size())).fold(0, u64::saturating_add);
    if abierto > TOPE_ABIERTO {
        return Err(MUY_GRANDE.into());
    }
    Ok(z)
}

/// Lo mismo, diciendo qué archivo no vale; que ocupa demasiado se dice tal cual.
pub(crate) fn abrir_zip_de<'a>(bytes: &'a [u8], no_vale: &str) -> Result<zip::ZipArchive<std::io::Cursor<&'a [u8]>>, String> {
    abrir_zip(bytes).map_err(|e| if e == MUY_GRANDE { e } else { no_vale.into() })
}

#[cfg(test)]
mod pruebas;
