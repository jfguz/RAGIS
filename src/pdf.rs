//! Lectura y dibujo de PDF con PDFium (la biblioteca de Chromium), que se carga de `bin/` al arrancar.
//! De cada página saca las líneas con su tamaño de letra y posición, y con eso: quita cabeceras y pies repetidos,
//! reconoce los títulos de sección, aparta la lista de referencias y conserva el número de página.
//! Sin PDFium, `extraer.rs` usa `pdf-extract` (texto por páginas, sin estructura ni vista previa).
use aparte::{pedir, Pide};
use pdfium_render::prelude::*;
use serde::{Deserialize, Serialize};
use std::collections::HashMap;
use std::path::PathBuf;
use std::sync::OnceLock;

mod aparte;
mod estructura;
mod firma;
mod rejilla;
mod tablas;
mod zonas;
pub use aparte::{leer_si_es_lo_que_se_pide, solo_texto, MUY_PESADO};
pub use estructura::*;
pub use firma::firma;
pub use tablas::Tabla;
pub use zonas::*;

/// Versión del lector. Al subirla, RAGIS vuelve a leer en segundo plano los PDF que se leyeron con una anterior.
/// 1: hasta 0.4. 2: reconoce las tablas y no parte un párrafo largo por el decimal de una cifra.
pub const LECTOR: i64 = 2;

/// Páginas que se leen como mucho de un PDF (un libro muy largo no debe bloquear la importación).
pub(crate) const MAX_PAGINAS: usize = 1500;

static PDFIUM: OnceLock<Option<Pdfium>> = OnceLock::new();

fn candidatas() -> Vec<PathBuf> {
    let nombre = Pdfium::pdfium_platform_library_name();
    let mut v = vec![];
    if let Some(p) = std::env::var_os("RAGIS_PDFIUM") {
        v.push(PathBuf::from(p));
    }
    if let Some(d) = std::env::current_exe().ok().and_then(|e| e.parent().map(PathBuf::from)) {
        v.push(d.join(&nombre));
    }
    if let Some(r) = std::env::var_os("RAGIS_RAIZ") {
        v.push(PathBuf::from(r).join("bin").join(&nombre));
    }
    // al probar desde el código, cargo dice dónde está el proyecto
    if let Some(r) = std::env::var_os("CARGO_MANIFEST_DIR") {
        v.push(PathBuf::from(r).join(".herramientas/pdfium").join(&nombre));
    }
    v
}

fn motor() -> Option<&'static Pdfium> {
    PDFIUM
        .get_or_init(|| candidatas().into_iter().filter(|p| p.is_file()).find_map(|p| Pdfium::bind_to_library(&p).ok()).map(Pdfium::new))
        .as_ref()
}

/// ¿Está PDFium? (sin él no hay vista previa ni secciones)
pub fn disponible() -> bool {
    motor().is_some()
}

const NO_SE_LEE: &str = "No se pudo leer el PDF (dañado o formato no admitido).";

fn abrir(bytes: &[u8]) -> Result<PdfDocument<'static>, String> {
    let m = motor().ok_or("Falta la biblioteca PDFium (bin/libpdfium): vuelve a ejecutar ./instalar.sh.")?;
    m.load_pdf_from_byte_vec(bytes.to_vec(), None).map_err(|e| match e {
        PdfiumError::PdfiumLibraryInternalError(PdfiumInternalError::PasswordError) => "El PDF está protegido con contraseña.".to_string(),
        _ => NO_SE_LEE.to_string(),
    })
}

/// Una línea de texto de la página. Las medidas van en puntos, con el origen arriba a la izquierda.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Linea {
    pub texto: String,
    pub tam: f32,
    pub negrita: bool,
    pub izq: f32,
    pub der: f32,
    pub arriba: f32,
    pub abajo: f32,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct Pagina {
    pub ancho: f32,
    pub alto: f32,
    pub lineas: Vec<Linea>,
    pub tablas: Vec<Tabla>,
    /// Quién dice el archivo que lo escribió. Solo en la primera.
    #[serde(default)]
    pub declarado: String,
}

#[derive(Clone, Copy)]
struct Letra {
    c: char,
    izq: f32,
    der: f32,
    arriba: f32,
    abajo: f32,
    tam: f32,
    negrita: bool,
    girada: bool,
    /// Lugar en el texto del PDF, y si delante había un espacio.
    orden: u32,
    espacio: bool,
}

fn letras(p: &PdfPage<'_>) -> Vec<Letra> {
    let alto = p.height().value;
    let Ok(t) = p.text() else { return vec![] };
    let mut espacio = false;
    t.chars()
        .iter()
        .enumerate()
        .filter_map(|(i, c)| {
            let ch = c.unicode_char()?;
            let tras = std::mem::replace(&mut espacio, ch.is_whitespace());
            let b = c.loose_bounds().ok();
            let (izq, der, sup, inf) = b.map(|b| (b.left().value, b.right().value, b.top().value, b.bottom().value)).unwrap_or((0.0, 0.0, 0.0, 0.0));
            let peso = matches!(
                c.font_weight(),
                Some(PdfFontWeight::Weight600 | PdfFontWeight::Weight700Bold | PdfFontWeight::Weight800 | PdfFontWeight::Weight900)
            ) || c.font_is_bold_reenforced()
                || {
                    let n = c.font_name().to_lowercase();
                    n.contains("bold") || n.contains("black") || n.contains("semibold") || n.contains("heavy")
                };
            let giro = c.angle_degrees().unwrap_or(0.0);
            let girada = giro > 8.0 && giro < 352.0;
            // en el texto girado PDFium no da el tamaño: se toma de la caja de la letra
            let tam = Some(c.scaled_font_size().value).filter(|t| *t > 1.0).unwrap_or(if girada { der - izq } else { sup - inf } / 1.1);
            Some(Letra { c: ch, izq, der, arriba: alto - sup, abajo: alto - inf, tam, negrita: peso, girada, orden: i as u32, espacio: tras })
        })
        .collect()
}

/// Letras unidas en una sola («ﬁ») y caracteres de relleno de algunas fuentes.
fn limpiar_letra(c: char, s: &mut String) {
    match c {
        'ﬁ' => s.push_str("fi"),
        'ﬂ' => s.push_str("fl"),
        'ﬀ' => s.push_str("ff"),
        'ﬃ' => s.push_str("ffi"),
        'ﬄ' => s.push_str("ffl"),
        '\u{ad}' | '\u{2}' | '\u{fffe}' => s.push('-'), // guion de fin de línea
        '\u{a0}' | '\t' => s.push(' '),
        c if c.is_control() || ('\u{e000}'..='\u{f8ff}').contains(&c) => {}
        c => s.push(c),
    }
}

/// Tildes que el PDF dibuja aparte («espan˜ol», «espanol ˜»): se unen a la letra que tienen debajo.
fn componer_tildes(g: &mut Vec<&Letra>) -> HashMap<usize, char> {
    let mut cambios: HashMap<usize, char> = HashMap::new();
    let mut quitar = vec![];
    for (i, l) in g.iter().enumerate() {
        let marca = match l.c {
            '˜' => '\u{303}',
            '´' => '\u{301}',
            '`' => '\u{300}',
            '¨' => '\u{308}',
            'ˆ' => '\u{302}',
            '¸' => '\u{327}',
            _ => continue,
        };
        let centro = (l.izq + l.der) / 2.0;
        let debajo = g.iter().enumerate().find(|(k, x)| *k != i && x.c.is_alphabetic() && x.izq <= centro && centro <= x.der);
        if let Some((k, x)) = debajo {
            let base = match x.c {
                'ı' => 'i',
                c => c,
            };
            if let Some(c) = unicode_normalization::char::compose(base, marca) {
                cambios.insert(k, c);
                quitar.push(i);
            }
        }
    }
    // los índices de `cambios` se refieren a la lista ya sin las tildes sueltas
    let mut nuevos = HashMap::new();
    for (k, c) in cambios {
        nuevos.insert(k - quitar.iter().filter(|q| **q < k).count(), c);
    }
    for q in quitar.into_iter().rev() {
        g.remove(q);
    }
    nuevos
}

fn lineas(ls: &[Letra]) -> Vec<Linea> {
    // una tabla apaisada ocupa la página entera: entonces el texto girado es el contenido, no un sello del margen
    let (giradas, todas) = ls.iter().filter(|l| !l.c.is_whitespace()).fold((0, 0), |a, l| (a.0 + l.girada as usize, a.1 + 1));
    let pagina_girada = giradas * 10 > todas * 6;
    let mut sal: Vec<Linea> = vec![];
    let mut grupo: Vec<&Letra> = vec![];
    let cerrar = |g: &mut Vec<&Letra>, sal: &mut Vec<Linea>| {
        let mut texto = String::new();
        let tildes = componer_tildes(g);
        for (i, l) in g.iter().enumerate() {
            limpiar_letra(tildes.get(&i).copied().unwrap_or(l.c), &mut texto);
        }
        let texto = texto.split_whitespace().collect::<Vec<_>>().join(" ");
        let visibles: Vec<&&Letra> = g.iter().filter(|l| !l.c.is_whitespace() && l.der > l.izq).collect();
        if !texto.is_empty() && !visibles.is_empty() && (pagina_girada || visibles.iter().filter(|l| l.girada).count() * 2 < visibles.len()) {
            let mut tams: Vec<f32> = visibles.iter().map(|l| l.tam).collect();
            tams.sort_by(f32::total_cmp);
            let m = |f: fn(f32, f32) -> f32, x: fn(&Letra) -> f32, i: f32| visibles.iter().map(|l| x(l)).fold(i, f);
            sal.push(Linea {
                texto,
                tam: tams[tams.len() / 2],
                negrita: visibles.iter().filter(|l| l.negrita).count() * 10 >= visibles.len() * 8,
                izq: m(f32::min, |l| l.izq, f32::MAX),
                der: m(f32::max, |l| l.der, f32::MIN),
                arriba: m(f32::min, |l| l.arriba, f32::MAX),
                abajo: m(f32::max, |l| l.abajo, f32::MIN),
            });
        }
        g.clear();
    };
    for l in ls {
        if l.c == '\n' || l.c == '\r' {
            cerrar(&mut grupo, &mut sal);
        } else {
            grupo.push(l);
            // PDFium marca así el guion de fin de línea y sigue sin salto
            if matches!(l.c, '\u{2}' | '\u{fffe}') {
                cerrar(&mut grupo, &mut sal);
            }
        }
    }
    cerrar(&mut grupo, &mut sal);
    sal
}

/// Lee todas las páginas. Las que no tienen texto (escaneadas) quedan sin líneas.
pub fn leer(bytes: &[u8]) -> Result<Vec<Pagina>, String> {
    pedir(Pide::Leer, bytes)
}

fn leer_aqui(bytes: &[u8]) -> Result<Vec<Pagina>, String> {
    let doc = abrir(bytes)?;
    let mut trazos: Vec<_> = doc.pages().iter().take(MAX_PAGINAS).map(|p| reglas(&p)).collect();
    quitar_repetidos(&mut trazos);
    let mut sal: Vec<Pagina> = vec![];
    for (p, (r, verticales)) in doc.pages().iter().zip(trazos) {
        let (ancho, alto) = (p.width().value, p.height().value);
        let ls = letras(&p);
        let anterior = sal.last().and_then(|a: &Pagina| a.tablas.last());
        let mut tablas = tablas::detectar(&ls, &r, ancho, alto, anterior);
        tablas.extend(tablas::giradas(&ls, &verticales, ancho, alto));
        let resto = if tablas.is_empty() { ls } else { tablas::apartar(ls, &mut tablas) };
        sal.push(Pagina { ancho, alto, lineas: lineas(&resto), tablas, declarado: String::new() });
    }
    if let (Some(p), Some(a)) = (sal.first_mut(), doc.metadata().get(PdfDocumentMetadataTagType::Author)) {
        p.declarado = a.value().trim().chars().take(500).collect();
    }
    Ok(sal)
}

/// Las líneas que están en el mismo sitio en muchas páginas son de la cabecera o del pie, no de una tabla.
fn quitar_repetidos(trazos: &mut [(Vec<tablas::Regla>, Vec<tablas::Regla>)]) {
    let clave = |r: &tablas::Regla| (r.izq.round() as i32, r.der.round() as i32, r.y.round() as i32);
    let mut veces: HashMap<(i32, i32, i32), usize> = HashMap::new();
    for t in trazos.iter() {
        for k in t.0.iter().map(clave).collect::<std::collections::HashSet<_>>() {
            *veces.entry(k).or_default() += 1;
        }
    }
    let tope = (trazos.len() / 3).max(3);
    for t in trazos.iter_mut() {
        t.0.retain(|r| veces[&clave(r)] < tope);
    }
}

/// Trazos dibujados en la página (bordes de tabla): los horizontales y los verticales.
fn reglas(p: &PdfPage<'_>) -> (Vec<tablas::Regla>, Vec<tablas::Regla>) {
    let alto = p.height().value;
    let (mut h, mut v) = (vec![], vec![]);
    for b in p.objects().iter().filter(|o| o.object_type() == PdfPageObjectType::Path).filter_map(|o| o.bounds().ok()) {
        let (izq, der, arriba, abajo) = (b.left().value, b.right().value, alto - b.top().value, alto - b.bottom().value);
        if abajo - arriba < 2.5 && der - izq > 14.0 {
            h.push(tablas::Regla { izq, der, y: (arriba + abajo) / 2.0 });
        } else if der - izq < 2.5 && abajo - arriba > 14.0 {
            v.push(tablas::Regla { izq: arriba, der: abajo, y: (izq + der) / 2.0 });
        }
    }
    (h, v)
}

pub fn numero_de_paginas(bytes: &[u8]) -> Result<usize, String> {
    pedir(Pide::Paginas, bytes)
}

fn paginas_aqui(bytes: &[u8]) -> Result<usize, String> {
    Ok(abrir(bytes)?.pages().len() as usize)
}

/// Página dibujada en JPEG (`ancho` en píxeles).
pub fn dibujar(bytes: &[u8], pagina: usize, ancho: u32) -> Result<Vec<u8>, String> {
    pedir(Pide::Dibujar(pagina, ancho), bytes)
}

fn dibujar_aqui(bytes: &[u8], pagina: usize, ancho: u32) -> Result<Vec<u8>, String> {
    let doc = abrir(bytes)?;
    let n = doc.pages().len() as usize;
    if pagina == 0 || pagina > n {
        return Err(format!("El PDF tiene {n} páginas."));
    }
    let p = doc.pages().get((pagina - 1) as _).map_err(|e| e.to_string())?;
    let cfg = PdfRenderConfig::new().set_target_width(ancho.clamp(120, 2400) as i32).set_maximum_height(6000).render_form_data(false);
    let img = p.render_with_config(&cfg).and_then(|b| b.as_image()).map_err(|e| format!("No se pudo dibujar la página: {e}"))?;
    let mut sal = vec![];
    image::codecs::jpeg::JpegEncoder::new_with_quality(&mut sal, 86).encode_image(&img.to_rgb8()).map_err(|e| e.to_string())?;
    Ok(sal)
}

#[cfg(test)]
pub mod pruebas;
