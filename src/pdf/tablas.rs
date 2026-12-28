//! Tablas de un PDF. Se parte del título («Table 2», «Tabla 3») y de las líneas dibujadas en la página: entre la primera
//! y la última está la tabla. Sin líneas, se siguen las filas que tienen huecos anchos hasta que vuelve el texto corrido.
//! `rejilla.rs` reparte después las letras de esa zona en filas y columnas.
use super::rejilla::{self, Fila};
use super::*;

/// Un trazo horizontal: el borde de una tabla o de una de sus celdas.
#[derive(Debug, Clone, Copy, PartialEq)]
pub(super) struct Regla {
    pub izq: f32,
    pub der: f32,
    pub y: f32,
}

#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct Tabla {
    pub leyenda: String,
    /// Las primeras `cabecera` filas nombran las columnas.
    pub cabecera: Vec<String>,
    pub filas: Vec<Vec<String>>,
    pub nota: String,
    /// Línea de la página antes de la que va (el resto del texto se lee sin ella).
    pub antes_de: usize,
    pub(super) caja: Caja,
}

#[derive(Debug, Clone, Copy, Default, PartialEq, Serialize, Deserialize)]
pub(super) struct Caja {
    pub izq: f32,
    pub der: f32,
    pub arriba: f32,
    pub abajo: f32,
}

impl Caja {
    fn tiene(&self, l: &Letra) -> bool {
        let (x, y) = ((l.izq + l.der) / 2.0, (l.arriba + l.abajo) / 2.0);
        x >= self.izq - 3.0 && x <= self.der + 3.0 && y >= self.arriba && y <= self.abajo
    }
}

impl Tabla {
    /// En Markdown, con su título delante y la nota detrás.
    pub fn markdown(&self) -> String {
        let fila = |c: &[String]| format!("| {} |", c.iter().map(|x| x.replace('|', "/")).collect::<Vec<_>>().join(" | "));
        let mut s = format!("{}\n\n{}\n|{}\n", self.leyenda, fila(&self.cabecera), "---|".repeat(self.cabecera.len()));
        for f in &self.filas {
            s.push_str(&fila(f));
            s.push('\n');
        }
        if !self.nota.is_empty() {
            s.push_str(&format!("\n{}\n", self.nota));
        }
        s
    }
}

/// «Table 2», «Tabla 3.», «Cuadro IV»: qué queda después de la etiqueta y su número, o nada si no es un título.
pub(super) fn etiqueta(t: &str) -> Option<(&str, &str)> {
    static RE: OnceLock<regex::Regex> = OnceLock::new();
    let re = RE.get_or_init(|| regex::Regex::new(r"^\s*(?i:table|tabla|cuadro|quadro|tabela)\s*((?:[A-Z]\.?)?\d{1,3}[a-z]?|[IVX]{1,5})\b").expect("patrón"));
    let c = re.captures(t)?;
    let resto = &t[c.get(0)?.end()..];
    let limpio = resto.trim_start_matches(['.', ':', '|', '-', '–', '—', ' ']);
    // «Table 3 shows…», «Table 2). Adjusting…»: habla de la tabla, no es su título
    let frase = resto.starts_with([')', ',', ';']) || limpio.starts_with(|c: char| c.is_lowercase()) || limpio.starts_with([')', ',']);
    (!frase).then_some((c.get(1)?.as_str(), limpio))
}

/// Trazos a la misma altura.
fn niveles(reglas: &[Regla]) -> Vec<Vec<Regla>> {
    let mut r = reglas.to_vec();
    r.sort_by(|a, b| a.y.total_cmp(&b.y));
    let mut v: Vec<Vec<Regla>> = vec![];
    for x in r {
        match v.last_mut() {
            Some(n) if x.y - n[0].y < 2.0 => n.push(x),
            _ => v.push(vec![x]),
        }
    }
    v
}

fn extremos(n: &[Regla]) -> (f32, f32) {
    (n.iter().map(|r| r.izq).fold(f32::MAX, f32::min), n.iter().map(|r| r.der).fold(f32::MIN, f32::max))
}

/// Dónde se separan las dos columnas de texto de la página, si las hay.
fn canal(lineas: &[Linea], ancho: f32) -> Option<f32> {
    let largas: Vec<&Linea> = lineas.iter().filter(|l| l.der - l.izq > ancho * 0.25).collect();
    let izq: Vec<f32> = largas.iter().filter(|l| l.der < ancho * 0.53 && l.izq < ancho * 0.3).map(|l| l.der).collect();
    let der: Vec<f32> = largas.iter().filter(|l| l.izq > ancho * 0.47).map(|l| l.izq).collect();
    if izq.len() < 6 && der.len() < 6 || (izq.len() + der.len()) * 10 < largas.len() * 5 {
        return None;
    }
    let a = izq.iter().copied().fold(f32::MIN, f32::max);
    let b = der.iter().copied().fold(f32::MAX, f32::min);
    Some(if izq.is_empty() { b - 6.0 } else if der.is_empty() { a + 6.0 } else { (a + b) / 2.0 })
}

/// ¿La mayoría de las filas son renglones de texto corrido?
fn es_prosa(filas: &[&Fila], caja: &Caja) -> bool {
    let ancho = caja.der - caja.izq;
    let llenas = filas.iter().filter(|f| f.trozos.len() == 1 && f.trozos[0].izq < caja.izq + ancho * 0.08 && f.trozos[0].der > caja.der - ancho * 0.22 && f.trozos[0].texto.split(' ').count() > 4).count();
    // o texto en dos columnas: cada trozo es media página de palabras
    let dobles = filas.iter().filter(|f| f.trozos.len() == 2 && f.trozos.iter().all(|t| t.der - t.izq > ancho * 0.36 && t.texto.split(' ').count() > 4)).count();
    filas.len() >= 3 && (llenas * 10 >= filas.len() * 6 || dobles * 10 >= filas.len() * 6)
}

/// ¿Tiene celdas? Varios trozos, y no son dos columnas de texto.
fn es_fila(f: &Fila, caja: &Caja) -> bool {
    f.trozos.len() >= 2 && f.trozos.iter().any(|t| t.der - t.izq < (caja.der - caja.izq) * 0.3)
}

fn es_nota(t: &str) -> bool {
    let n = crate::texto::normalizar(t);
    ["note", "nota", "source", "fuente", "abbreviations", "abreviaturas"].iter().any(|x| n.starts_with(x)) || t.starts_with(['*', '†', '‡', '§'])
}

struct Contexto<'a> {
    ls: &'a [Letra],
    niveles: Vec<Vec<Regla>>,
    canal: Option<f32>,
    ancho: f32,
    alto: f32,
    cuerpo: f32,
}

impl Contexto<'_> {
    fn filas(&self, c: &Caja) -> Vec<Fila> {
        rejilla::filas(self.ls.iter().filter(|l| c.tiene(l)))
    }

    /// Trazos de ese nivel que son de la misma tabla: los del lado de la página donde está el título.
    fn del_lado(&self, n: &[Regla], x: f32) -> Vec<Regla> {
        let Some(g) = self.canal else { return n.to_vec() };
        // trazos seguidos, cortados solo en el borde de cada celda, cuentan como uno
        let mut o = n.to_vec();
        o.sort_by(|a, b| a.izq.total_cmp(&b.izq));
        let mut seguidos: Vec<(f32, f32)> = vec![];
        for r in &o {
            match seguidos.last_mut() {
                Some(s) if r.izq - s.1 < 13.0 => s.1 = s.1.max(r.der),
                _ => seguidos.push((r.izq, r.der)),
            }
        }
        if seguidos.iter().any(|r| r.0 < g - 8.0 && r.1 > g + 8.0) {
            return n.to_vec();
        }
        n.iter().filter(|r| ((r.izq + r.der) / 2.0 < g) == (x < g)).copied().collect()
    }

    /// Zona de la tabla a partir de las líneas dibujadas bajo su título.
    fn por_reglas(&self, desde: f32, x: f32, tope: f32) -> Option<(Caja, Vec<Vec<Regla>>)> {
        let mut caja: Option<Caja> = None;
        let mut usados: Vec<Vec<Regla>> = vec![];
        for n in self.niveles.iter().filter(|n| n[0].y > desde - 2.0 && n[0].y < tope) {
            let r = self.del_lado(n, x);
            if r.is_empty() {
                continue;
            }
            let ((a, b), y) = (extremos(&r), r[0].y);
            match &mut caja {
                None => {
                    if y - desde > self.cuerpo * 9.0 {
                        return None;
                    }
                    caja = Some(Caja { izq: a, der: b, arriba: y, abajo: y });
                }
                Some(c) => {
                    if b < c.izq + 5.0 || a > c.der - 5.0 {
                        continue;
                    }
                    if a < c.izq - 14.0 && b > c.der + 14.0 {
                        break; // más ancha por los dos lados: ya es de otra cosa
                    }
                    let entre = Caja { izq: c.izq.min(a), der: c.der.max(b), arriba: c.abajo, abajo: y };
                    let filas = self.filas(&entre);
                    if y - c.abajo > self.alto * 0.75 || filas.iter().filter(|f| self.sale(f, &entre)).count() * 10 > filas.len() * 4 || es_prosa(&filas.iter().collect::<Vec<_>>(), &entre) || filas.iter().any(|f| etiqueta(&f.texto()).is_some_and(|e| !f.texto().is_empty() && f.trozos.len() == 1 && (e.1.is_empty() || e.1.starts_with(char::is_uppercase)))) {
                        break;
                    }
                    *c = Caja { arriba: c.arriba, ..entre };
                }
            }
            usados.push(r);
        }
        let mut c = caja?;
        // sin línea de cierre (solo las de la cabecera), la tabla sigue hasta que vuelve el texto
        let debajo = self.filas(&Caja { arriba: c.abajo, abajo: (c.abajo + self.cuerpo * 3.0).min(tope), ..c });
        if debajo.first().is_some_and(|f| f.trozos.len() >= 2 && f.hueco() > self.cuerpo && !es_nota(&f.texto()) && !self.sale(f, &c)) || self.filas(&c).len() < 2 {
            c.abajo = self.hasta_la_prosa(&c, c.abajo, tope);
        }
        (c.abajo - c.arriba > self.cuerpo * 1.5).then_some((c, usados))
    }

    /// ¿El renglón de esa altura sigue fuera de la tabla? (entonces es texto de la página)
    fn sale(&self, f: &Fila, c: &Caja) -> bool {
        let entero = self.filas(&Caja { izq: 0.0, der: self.ancho, arriba: f.arriba - 0.5, abajo: f.abajo + 0.5 });
        entero.iter().flat_map(|f| &f.trozos).any(|t| (t.izq < c.izq - 6.0 && t.der > c.izq + 6.0) || (t.izq < c.der - 6.0 && t.der > c.der + 6.0))
    }

    /// Hasta dónde siguen las filas con aspecto de tabla.
    fn hasta_la_prosa(&self, c: &Caja, desde: f32, tope: f32) -> f32 {
        let filas = self.filas(&Caja { arriba: desde, abajo: tope, ..*c });
        let mut fin = desde;
        let mut previa = desde;
        for (i, f) in filas.iter().enumerate() {
            let sigue: Vec<&Fila> = filas[i..].iter().take(3).collect();
            if f.arriba - previa > self.cuerpo * 3.2 || es_nota(&f.texto()) || (es_prosa(&sigue, c) && !es_fila(f, c)) || self.sale(f, c) || (sigue.len() < 3 && sigue.iter().all(|f| f.trozos.len() == 1)) {
                break;
            }
            fin = f.abajo + 1.0;
            previa = f.abajo;
        }
        fin
    }

    /// Tabla a todo el ancho en una página de dos columnas, con la cabecera sombreada y solo la línea de cierre.
    fn por_cierre(&self, l: &Linea, tope: f32) -> Option<(Caja, Vec<Vec<Regla>>)> {
        let g = self.canal?;
        let n = self.niveles.iter().find(|n| {
            let (a, b) = extremos(n);
            n[0].y > l.abajo + self.cuerpo * 3.0 && n[0].y < tope && a < g - 60.0 && b > g + 60.0
        })?;
        let (izq, der) = extremos(n);
        let c = Caja { izq, der, arriba: l.abajo + 1.0, abajo: n[0].y };
        let filas = self.filas(&c);
        let con_columnas = filas.iter().filter(|f| f.trozos.len() >= 3).count();
        let dentro = self.niveles.iter().filter(|m| m[0].y > c.arriba && m[0].y <= c.abajo).cloned().collect();
        (filas.len() >= 3 && con_columnas * 10 >= filas.len() * 5 && !es_prosa(&filas.iter().collect::<Vec<_>>(), &c)).then_some((c, dentro))
    }

    /// Sin líneas dibujadas: filas con huecos anchos justo debajo del título.
    fn por_huecos(&self, l: &Linea, tope: f32) -> Option<Caja> {
        let (izq, der) = match self.canal {
            Some(g) if l.der < g + 6.0 && l.izq < g => (0.0, g),
            Some(g) if l.izq > g - 6.0 => (g, self.ancho),
            _ => (0.0, self.ancho),
        };
        let mut c = Caja { izq, der, arriba: l.abajo - 1.0, abajo: tope };
        let filas = self.filas(&c);
        // el título puede seguir uno o dos renglones antes de la primera fila con columnas
        let ini = filas.iter().take(6).position(|f| f.trozos.len() >= 2 && f.hueco() > self.cuerpo)?;
        c.izq = filas[ini..].iter().take(12).flat_map(|f| f.trozos.first()).map(|t| t.izq).fold(f32::MAX, f32::min);
        c.der = filas[ini..].iter().take(12).flat_map(|f| f.trozos.last()).map(|t| t.der).fold(f32::MIN, f32::max);
        c.arriba = filas[ini].arriba - 1.0;
        c.abajo = self.hasta_la_prosa(&c, c.arriba, tope);
        let dentro = self.filas(&c);
        let con_columnas = dentro.iter().filter(|f| f.trozos.len() >= 2).count();
        (dentro.len() >= 3 && con_columnas * 10 >= dentro.len() * 6).then_some(c)
    }

    /// La nota al pie de la tabla: letra pequeña o «Note.», pegada a ella.
    fn nota(&self, c: &Caja, tope: f32) -> (String, f32) {
        let (mut t, mut fin) = (String::new(), c.abajo);
        for (i, f) in self.filas(&Caja { arriba: c.abajo, abajo: (c.abajo + self.cuerpo * 14.0).min(tope), ..*c }).iter().enumerate() {
            let pequena = f.tam < self.cuerpo - 0.7;
            let texto = f.texto();
            if texto.chars().all(|c| c.is_ascii_digit()) {
                break; // el número de la página
            }
            if f.arriba - fin > self.cuerpo * 1.6 || i > 9 || !(es_nota(&texto) || (pequena && (i == 0 || !t.is_empty())) || (!t.is_empty() && f.tam < self.cuerpo - 0.3)) || etiqueta(&texto).is_some() {
                break;
            }
            pegar(&mut t, &texto);
            fin = f.abajo;
        }
        (t, fin)
    }
}

/// Tablas de una página. `anterior`: la última de la página de antes, por si sigue en esta sin repetir el título.
pub(super) fn detectar(ls: &[Letra], reglas: &[Regla], ancho: f32, alto: f32, anterior: Option<&Tabla>) -> Vec<Tabla> {
    // el texto girado (un sello en el margen) no es de estas tablas
    let ls = &ls.iter().filter(|l| !l.girada).copied().collect::<Vec<_>>()[..];
    let lineas = super::lineas(ls);
    let mut tams: Vec<f32> = lineas.iter().filter(|l| l.der - l.izq > ancho * 0.2).map(|l| l.tam).collect();
    tams.sort_by(f32::total_cmp);
    let cuerpo = tams.get(tams.len() / 2).copied().unwrap_or(10.0).clamp(6.0, 14.0);
    // una línea sola que cruza la cabecera o el pie de la página no es de una tabla
    let margen = |r: &Regla| r.y < alto * 0.03 || r.y > alto * 0.97;
    let ctx = Contexto { ls, niveles: niveles(&reglas.iter().filter(|r| !margen(r)).copied().collect::<Vec<_>>()), canal: canal(&lineas, ancho), ancho, alto, cuerpo };
    let titulos: Vec<&Linea> = lineas.iter().filter(|l| etiqueta(&l.texto).is_some()).collect();
    let mut sal: Vec<Tabla> = vec![];
    if let Some(t) = anterior.and_then(|a| continuacion(&ctx, a, &titulos)) {
        sal.push(t);
    }
    for l in &titulos {
        if sal.iter().any(|t| t.caja.arriba <= l.arriba && t.caja.abajo >= l.abajo && t.caja.izq <= l.izq + 5.0 && t.caja.der >= l.izq) {
            continue;
        }
        // no se pasa de la tabla siguiente que empiece en la misma columna
        let tope = titulos.iter().filter(|o| o.arriba > l.abajo + 2.0 && (ctx.canal.is_none_or(|g| (o.izq < g) == (l.izq < g)))).map(|o| o.arriba - 1.0).fold(alto * 0.965, f32::min);
        let x = l.izq + 4.0;
        let hallada = ctx.por_reglas(l.abajo, x, tope).or_else(|| ctx.por_cierre(l, tope)).or_else(|| ctx.por_huecos(l, tope).map(|c| (c, vec![])));
        let Some((mut caja, usados)) = hallada else { continue };
        // la primera línea puede ir debajo del primer piso de la cabecera
        for f in ctx.filas(&Caja { arriba: l.abajo - 1.0, abajo: caja.arriba, ..caja }).iter().rev().take(3) {
            if f.trozos.len() < 2 || f.hueco() < cuerpo * 1.4 || (f.arriba - l.arriba).abs() < cuerpo * 0.6 {
                break;
            }
            caja.arriba = f.arriba - 1.0;
        }
        let Some((cabecera, filas)) = rejilla::celdas(&ctx.filas(&caja), &caja, &usados, cuerpo) else { continue };
        // el título puede ser más ancho que la tabla, sin pasarse a la otra columna de texto
        let (a, b) = match ctx.canal {
            Some(g) if caja.der < g + 8.0 && l.der < g + 8.0 => (0.0, g),
            Some(g) if caja.izq > g - 8.0 => (g, ancho),
            _ => (0.0, ancho),
        };
        let renglones = ctx.filas(&Caja { arriba: l.arriba - 1.0, abajo: caja.arriba, izq: a, der: b });
        let entre = Caja {
            arriba: l.arriba - 1.0,
            abajo: caja.arriba,
            izq: renglones.iter().flat_map(|f| f.trozos.first()).map(|t| t.izq).fold(caja.izq, f32::min),
            der: renglones.iter().flat_map(|f| f.trozos.last()).map(|t| t.der).fold(caja.der, f32::max),
        };
        let leyenda = renglones.iter().fold(String::new(), |mut s, f| {
            pegar(&mut s, &f.texto());
            s
        });
        if leyenda.chars().count() > 700 {
            continue; // entre el título y la primera línea había texto normal: no era su título
        }
        let (nota, fin) = ctx.nota(&caja, tope);
        sal.push(Tabla { leyenda, cabecera, filas, nota, antes_de: 0, caja: Caja { arriba: entre.arriba, abajo: fin.max(caja.abajo), izq: entre.izq, der: entre.der } });
    }
    sal
}

/// La tabla de la página anterior llegaba abajo del todo y esta empieza con otra igual de ancha y sin título: es la misma.
fn continuacion(ctx: &Contexto, a: &Tabla, titulos: &[&Linea]) -> Option<Tabla> {
    if a.caja.abajo < ctx.alto * 0.72 {
        return None;
    }
    let primero = ctx.niveles.iter().find(|n| n[0].y > ctx.alto * 0.05)?;
    let (izq, der) = extremos(primero);
    if primero[0].y > ctx.alto * 0.24 || (izq - a.caja.izq).abs() > 8.0 && (der - izq - (a.caja.der - a.caja.izq)).abs() > 12.0 {
        return None;
    }
    let tope = titulos.iter().map(|l| l.arriba - 1.0).filter(|y| *y > primero[0].y).fold(ctx.alto * 0.965, f32::min);
    if titulos.iter().any(|l| l.abajo < primero[0].y + 2.0 && l.izq < der) {
        return None;
    }
    let (caja, usados) = ctx.por_reglas(primero[0].y - 1.0, izq + 4.0, tope)?;
    let (cabecera, mut filas) = rejilla::celdas(&ctx.filas(&caja), &caja, &usados, ctx.cuerpo)?;
    // sin cabecera propia, vale la de la página anterior
    let igual = cabecera.len() == a.cabecera.len();
    let repetida = igual && cabecera.iter().zip(&a.cabecera).filter(|(x, y)| x == y).count() * 2 >= cabecera.len();
    let cab = if igual && !repetida {
        if cabecera.iter().any(|c| !c.is_empty()) {
            filas.insert(0, cabecera);
        }
        a.cabecera.clone()
    } else {
        cabecera
    };
    let base = a.leyenda.trim_end_matches(" (continuación)");
    let (nota, fin) = ctx.nota(&caja, tope);
    Some(Tabla { leyenda: format!("{base} (continuación)"), cabecera: cab, filas, nota, antes_de: 0, caja: Caja { abajo: fin.max(caja.abajo), ..caja } })
}

/// Tablas apaisadas: el texto va de abajo arriba (o de arriba abajo). Se giran las letras y se buscan igual.
pub(super) fn giradas(ls: &[Letra], verticales: &[Regla], ancho: f32, alto: f32) -> Vec<Tabla> {
    let g: Vec<&Letra> = ls.iter().filter(|l| l.girada && l.der > l.izq).collect();
    if g.len() < 80 {
        return vec![];
    }
    let sube = g.windows(2).filter(|w| w[1].orden <= w[0].orden + 3 && (w[1].izq - w[0].izq).abs() < 1.0).map(|w| if w[1].arriba < w[0].arriba { 1i32 } else { -1 }).sum::<i32>() > 0;
    let punto = |x: f32, y: f32| if sube { (alto - y, x) } else { (y, ancho - x) };
    let letras: Vec<Letra> = ls
        .iter()
        .filter(|l| l.girada || l.c.is_whitespace())
        .map(|l| {
            let ((a, b), (c, d)) = (punto(l.izq, l.arriba), punto(l.der, l.abajo));
            // PDFium parte el texto girado letra a letra: aquí los espacios se ven por el hueco
            Letra { izq: a.min(c), der: a.max(c), arriba: b.min(d), abajo: b.max(d), girada: false, espacio: false, orden: l.orden * 2, ..*l }
        })
        .collect();
    let reglas: Vec<Regla> = verticales
        .iter()
        .map(|r| {
            let ((a, y), (b, _)) = (punto(r.y, r.izq), punto(r.y, r.der));
            Regla { izq: a.min(b), der: a.max(b), y }
        })
        .collect();
    let mut v = detectar(&letras, &reglas, alto, ancho, None);
    for t in &mut v {
        // la caja, otra vez en las medidas de la página
        let c = t.caja;
        t.caja = if sube { Caja { izq: c.arriba, der: c.abajo, arriba: alto - c.der, abajo: alto - c.izq } } else { Caja { izq: ancho - c.abajo, der: ancho - c.arriba, arriba: c.izq, abajo: c.der } };
    }
    v
}

/// Aparta de la página las letras que están en sus tablas; en cada tabla queda anotado antes de qué línea iba.
pub(super) fn apartar(ls: Vec<Letra>, tablas: &mut [Tabla]) -> Vec<Letra> {
    let de = |l: &Letra| tablas.iter().position(|t| !l.c.is_whitespace() && t.caja.tiene(l));
    let donde: Vec<Option<usize>> = ls.iter().map(de).collect();
    let primeras: Vec<usize> = (0..tablas.len()).map(|t| donde.iter().position(|d| *d == Some(t)).unwrap_or(ls.len())).collect();
    let mut resto: Vec<Letra> = vec![];
    let mut cortes: Vec<usize> = vec![0; tablas.len()];
    for (i, l) in ls.into_iter().enumerate() {
        for (t, p) in primeras.iter().enumerate() {
            if *p == i {
                cortes[t] = resto.len();
            }
        }
        if donde[i].is_none() {
            resto.push(l);
        } else if resto.last().is_some_and(|u: &Letra| u.c != '\n') {
            // lo de antes y lo de después de la tabla no son la misma línea
            resto.push(Letra { c: '\n', ..l });
        }
    }
    for (t, c) in tablas.iter_mut().zip(cortes) {
        t.antes_de = super::lineas(&resto[..c]).len();
    }
    resto
}
