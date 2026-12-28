//! Archivos a texto: Markdown, texto, PDF, Word (.docx), OpenDocument (.odt), EPUB y HTML.
use crate::convertir::{self, entidades, Convertido};
use crate::texto::codificacion::{de_bytes, es_binario};
use aparte::{Taller, TOPE_OCR};
use std::time::Instant;

mod aparte;

pub const FORMATOS: &[&str] = &["md", "markdown", "txt", "text", "pdf", "docx", "odt", "epub", "html", "htm", "xhtml"];

pub fn admitido(nombre: &str) -> bool {
    FORMATOS.contains(&extension(nombre).as_str())
}

fn extension(nombre: &str) -> String {
    nombre.rsplit_once('.').map(|(_, e)| e.to_lowercase()).unwrap_or_default()
}

/// Lo que se saca de un archivo. `texto` lleva las marcas de página y sección que entiende `texto::trocear`.
#[derive(Debug, Default, Clone)]
pub struct Leido {
    pub texto: String,
    /// Título según la maquetación (PDF) o según el propio archivo (EPUB, página web).
    pub titulo: String,
    /// Autores, año, DOI, ISBN y revista que declara el propio archivo.
    pub ficha: Convertido,
    pub resumen: String,
    /// Primeras páginas, para buscar el DOI y comprobar el título.
    pub inicio: String,
    pub aviso: String,
    /// Autores y año leídos en la primera página de un PDF: solo se usan si ninguna base conoce la obra.
    pub firma: (String, Option<i64>),
}

pub fn a_texto(nombre: &str, bytes: &[u8]) -> Result<String, String> {
    leer(nombre, bytes).map(|l| l.texto)
}

pub fn leer(nombre: &str, bytes: &[u8]) -> Result<Leido, String> {
    if bytes.is_empty() {
        return Err("El archivo está vacío.".into());
    }
    let ext = extension(nombre);
    cabe(&ext, bytes)?;
    let simple = |texto: String| Leido { inicio: texto.chars().take(8000).collect(), texto, ..Default::default() };
    let l = match ext.as_str() {
        "md" | "markdown" | "txt" | "text" => {
            let t = de_bytes(bytes);
            if es_binario(&t) {
                return Err("El archivo no es de texto, aunque su nombre lo diga.".into());
            }
            simple(t)
        }
        "pdf" => leer_pdf(bytes)?,
        "docx" => simple(convertir::word::leer(bytes, false)?.markdown), // el título que guarda Word suele ser de otro documento
        "odt" => simple(convertir::odt::leer(bytes, false)?.markdown),
        "epub" => con_ficha(convertir::epub::leer(bytes, false)?),
        "html" | "htm" | "xhtml" => con_ficha(convertir::html::leer(&de_bytes(bytes), false)?),
        _ => return Err(format!("Formato no admitido: .{ext} (admite {})", FORMATOS.join(", "))),
    };
    if l.texto.len() > convertir::TOPE_TEXTO {
        return Err(convertir::DEMASIADO.into());
    }
    if letras(&l.texto) < 40 {
        return Err(if ext == "pdf" && motor_ocr().is_none() {
            format!("El PDF no tiene texto: parece escaneado. Para que RAGIS lea las imágenes, {}", COMO_INSTALAR_OCR)
        } else {
            "No se encontró texto en el archivo.".into()
        });
    }
    Ok(l)
}

/// Lo que ya es texto se lee entero: con tope. Una página web lleva más etiquetas que texto.
fn cabe(ext: &str, bytes: &[u8]) -> Result<(), String> {
    let tope = match ext {
        "md" | "markdown" | "txt" | "text" => convertir::TOPE_TEXTO,
        "html" | "htm" | "xhtml" => 4 * convertir::TOPE_TEXTO,
        _ => return Ok(()),
    };
    if bytes.len() > tope { Err(convertir::DEMASIADO.into()) } else { Ok(()) }
}

/// El archivo trae sus propios datos. El DOI va delante del texto, que es donde se buscan.
fn con_ficha(mut c: Convertido) -> Leido {
    let texto = std::mem::take(&mut c.markdown);
    let inicio = format!("{}\n\n{}", if c.doi.is_empty() { String::new() } else { format!("doi:{}", c.doi) }, texto.chars().take(8000).collect::<String>());
    Leido { titulo: c.titulo.clone(), inicio, texto, ficha: c, ..Default::default() }
}

/// El archivo entero en Markdown, con sus negritas y cursivas: para llevarlo a otro programa.
pub fn a_markdown(nombre: &str, bytes: &[u8]) -> Result<String, String> {
    let ext = extension(nombre);
    cabe(&ext, bytes)?;
    match ext.as_str() {
        "docx" => convertir::word::leer(bytes, true).map(|c| c.markdown),
        "odt" => convertir::odt::leer(bytes, true).map(|c| c.markdown),
        "epub" => convertir::epub::leer(bytes, true).map(|c| c.markdown),
        "html" | "htm" | "xhtml" => convertir::html::leer(&de_bytes(bytes), true).map(|c| c.markdown),
        _ => a_texto(nombre, bytes),
    }
}

/// Caracteres de texto real (sin contar las marcas de página).
fn letras(t: &str) -> usize {
    t.lines().filter(|l| !l.starts_with("<!--")).map(|l| l.trim().chars().count()).sum()
}

fn leer_pdf(bytes: &[u8]) -> Result<Leido, String> {
    let de = |e: crate::pdf::Estructura| Leido { texto: e.cuerpo, titulo: e.titulo, resumen: e.resumen, inicio: e.inicio, ..Default::default() };
    let (leido, vacias, paginas) = if crate::pdf::disponible() {
        let ps = crate::pdf::leer(bytes)?;
        let e = crate::pdf::estructura(&ps);
        let v = e.vacias.len();
        let firma = crate::pdf::firma(&ps, &e.titulo, &ps.first().map(|p| p.declarado.clone()).unwrap_or_default(), crate::util::este_anio());
        (Leido { firma, ..de(e) }, v, ps.len())
    } else {
        // sin PDFium: texto por páginas, sin estructura
        match crate::pdf::solo_texto(bytes) {
            Ok(ps) => {
                let v = ps.iter().filter(|p| p.trim().chars().count() < 25).count();
                let n = ps.len();
                (de(crate::pdf::estructura_de_texto(&ps)), v, n)
            }
            Err(e) if motor_ocr().is_none() => return Err(e),
            Err(_) => (Leido::default(), 1, 1),
        }
    };
    if letras(&leido.texto) >= 40 && vacias * 2 < paginas.max(1) {
        return Ok(leido);
    }
    // PDF escaneado (o la mitad de sus páginas lo está): OCR si está disponible
    match ocr(bytes) {
        Some(Ok(t)) => {
            let ps: Vec<String> = t.split('\u{c}').map(str::to_string).collect();
            let mut l = de(crate::pdf::estructura_de_texto(&ps));
            l.aviso = "Texto leído con OCR: puede tener errores.".into();
            Ok(l)
        }
        Some(Err(_)) if letras(&leido.texto) >= 40 => Ok(leido),
        Some(Err(e)) => Err(e),
        None => Ok(leido),
    }
}

/// Cómo conseguir OCR en este sistema (para los avisos).
#[cfg(target_os = "macos")]
pub const COMO_INSTALAR_OCR: &str = "vuelve a pasar el instalador de RAGIS, que prepara el lector del propio macOS. Los pasos, en docs/INSTALAR.md, «PDF escaneados».";
#[cfg(not(target_os = "macos"))]
pub const COMO_INSTALAR_OCR: &str = "instala Tesseract y Poppler y reinicia RAGIS. Los pasos, en docs/INSTALAR.md, «PDF escaneados».";

/// Motor de OCR disponible: Vision (macOS, `ragis-ocr`) o Tesseract con `pdftoppm` (cualquier sistema).
#[derive(Debug, Clone, PartialEq)]
pub enum MotorOcr {
    Vision(std::path::PathBuf),
    Tesseract { tesseract: std::path::PathBuf, pdftoppm: std::path::PathBuf },
}

impl MotorOcr {
    pub fn nombre(&self) -> &'static str {
        match self {
            MotorOcr::Vision(_) => "Vision (macOS)",
            MotorOcr::Tesseract { .. } => "Tesseract",
        }
    }
}

/// Un programa en el PATH (o en la variable de entorno indicada, para pruebas y rutas no estándar).
fn programa(nombre: &str, variable: &str) -> Option<std::path::PathBuf> {
    if let Some(p) = std::env::var_os(variable) {
        let p = std::path::PathBuf::from(p);
        return p.is_file().then_some(p);
    }
    let path = std::env::var_os("PATH")?;
    std::env::split_paths(&path).map(|d| d.join(nombre)).find(|p| p.is_file())
}

pub fn motor_ocr() -> Option<MotorOcr> {
    if let Some(p) = ruta_ocr() {
        return Some(MotorOcr::Vision(p));
    }
    match (programa("tesseract", "RAGIS_TESSERACT"), programa("pdftoppm", "RAGIS_PDFTOPPM")) {
        (Some(tesseract), Some(pdftoppm)) => Some(MotorOcr::Tesseract { tesseract, pdftoppm }),
        _ => None,
    }
}

/// Idiomas de Tesseract que se piden: español e inglés si están instalados (si no, el de por omisión).
fn idiomas_tesseract(tesseract: &std::path::Path) -> Option<String> {
    let o = std::process::Command::new(tesseract).arg("--list-langs").output().ok()?;
    let lista = String::from_utf8_lossy(&o.stdout).to_string() + &String::from_utf8_lossy(&o.stderr);
    let hay: Vec<&str> = ["spa", "eng"].into_iter().filter(|l| lista.lines().any(|x| x.trim() == *l)).collect();
    (!hay.is_empty()).then(|| hay.join("+"))
}

/// OCR con Tesseract: cada página del PDF a imagen (pdftoppm, 300 ppp) y cada imagen a texto.
fn ocr_tesseract(tesseract: &std::path::Path, pdftoppm: &std::path::Path, taller: &Taller, pdf: &std::path::Path, hasta: Instant) -> Result<String, String> {
    let ultima = crate::pdf::MAX_PAGINAS.to_string();
    taller
        .correr(std::process::Command::new(pdftoppm).args(["-r", "300", "-l", &ultima, "-gray", "-png"]).arg(pdf).arg(taller.ruta().join("p")), hasta)
        .map_err(|e| format!("pdftoppm falló: {e}"))?;
    let mut paginas: Vec<std::path::PathBuf> = std::fs::read_dir(taller.ruta()).map_err(|e| e.to_string())?.flatten().map(|e| e.path())
        .filter(|p| p.extension().is_some_and(|x| x == "png")).collect();
    // p-1.png, p-2.png … p-10.png: por número, no por orden alfabético
    paginas.sort_by_key(|p| p.file_stem().and_then(|s| s.to_str()).and_then(|s| s.rsplit('-').next()).and_then(|n| n.parse::<u32>().ok()).unwrap_or(0));
    let idiomas = idiomas_tesseract(tesseract);
    let mut texto = String::new();
    for (i, img) in paginas.iter().enumerate() {
        let mut c = std::process::Command::new(tesseract);
        c.arg(img).arg("stdout");
        if let Some(l) = &idiomas {
            c.args(["-l", l]);
        }
        let t = taller.correr(&mut c, hasta).map_err(|e| format!("Tesseract falló en la página {}: {e}", i + 1))?;
        if i > 0 {
            texto.push('\u{c}');
        }
        texto.push_str(t.trim_matches('\u{c}'));
    }
    Ok(texto)
}

/// El programa de OCR: RAGIS_OCR, o `ragis-ocr` junto al ejecutable (lo compila ./instalar.sh en macOS con Vision).
pub fn ruta_ocr() -> Option<std::path::PathBuf> {
    if let Some(p) = std::env::var_os("RAGIS_OCR") {
        let p = std::path::PathBuf::from(p);
        return p.is_file().then_some(p);
    }
    let exe = std::env::current_exe().ok()?;
    let p = exe.parent()?.join("ragis-ocr");
    p.is_file().then_some(p)
}

/// OCR de un PDF sin texto. None si no hay ningún motor de OCR.
fn ocr(bytes: &[u8]) -> Option<Result<String, String>> {
    ocr_con(&motor_ocr()?, bytes, TOPE_OCR)
}

fn ocr_con(motor: &MotorOcr, bytes: &[u8], tope: std::time::Duration) -> Option<Result<String, String>> {
    let hasta = Instant::now() + tope;
    let r = Taller::nuevo().and_then(|taller| {
        let pdf = taller.guardar("lee.pdf", bytes)?;
        match motor {
            MotorOcr::Vision(programa) => taller.correr(std::process::Command::new(programa).arg(&pdf), hasta).map_err(|e| format!("El OCR falló: {e}")),
            MotorOcr::Tesseract { tesseract, pdftoppm } => ocr_tesseract(tesseract, pdftoppm, &taller, &pdf, hasta),
        }
    });
    Some(r.and_then(|t| if t.trim().chars().count() < 40 { Err("El OCR no encontró texto legible en el PDF.".into()) } else { Ok(t) }))
}

/// Referencias que Zotero (o Mendeley) guardó dentro de un .docx junto a cada cita, sin repetir.
pub fn referencias_docx(bytes: &[u8]) -> Vec<crate::formatos::Referencia> {
    let mut sal: Vec<crate::formatos::Referencia> = vec![];
    let Ok(mut z) = convertir::abrir_zip(bytes) else { return sal };
    for parte in ["word/document.xml", "word/footnotes.xml"] {
        let Some(xml) = convertir::de_zip(&mut z, parte) else { continue };
        // un código largo va partido en varios <w:instrText> seguidos
        let mut codigos = String::new();
        let mut resto = xml.as_str();
        while let Some(a) = resto.find("<w:instrText") {
            let Some(i) = resto[a..].find('>').map(|i| a + i + 1) else { break };
            let Some(f) = resto[i..].find("</w:instrText>").map(|f| i + f) else { break };
            codigos.push_str(&entidades(&resto[i..f]));
            resto = &resto[f..];
        }
        for trozo in codigos.split("CSL_CITATION").skip(1) {
            let Some(v) = trozo.find('{').and_then(|i| serde_json::Deserializer::from_str(&trozo[i..]).into_iter::<serde_json::Value>().next()).and_then(Result::ok) else { continue };
            for item in v["citationItems"].as_array().into_iter().flatten() {
                let d = &item["itemData"];
                let t = |k: &str| d[k].as_str().unwrap_or("").trim().to_string();
                if t("title").is_empty() {
                    continue;
                }
                let personas = |k: &str| {
                    d[k].as_array()
                        .into_iter()
                        .flatten()
                        .map(|a| match (a["family"].as_str(), a["given"].as_str()) {
                            (Some(f), Some(g)) => format!("{f}, {g}"),
                            (Some(f), None) => f.to_string(),
                            _ => a["literal"].as_str().unwrap_or("").to_string(),
                        })
                        .filter(|a| !a.is_empty())
                        .collect::<Vec<_>>()
                        .join("; ")
                };
                let tipo = match t("type").as_str() {
                    "book" => "book",
                    "chapter" => "chapter",
                    "thesis" => "thesis",
                    "paper-conference" => "conference",
                    "report" => "report",
                    _ => "article",
                };
                let casa = t("publisher");
                let r = crate::formatos::Referencia {
                    titulo: t("title"),
                    tipo: tipo.into(),
                    autores: personas("author"),
                    anio: d["issued"]["date-parts"][0][0].as_i64().or_else(|| d["issued"]["date-parts"][0][0].as_str().and_then(|s| s.parse().ok())),
                    doi: crate::texto::limpiar_doi(&t("DOI")),
                    revista: if matches!(tipo, "book" | "thesis" | "report") && !casa.is_empty() { casa.clone() } else { t("container-title") },
                    libro: if tipo == "article" { Default::default() } else {
                        crate::formatos::Libro { editores: personas("editor"), editorial: if matches!(tipo, "chapter" | "conference") { casa } else { String::new() }, edicion: t("edition"), lugar: t("publisher-place"), genero: t("genre"), isbn: crate::identificar::isbn(&t("ISBN")).unwrap_or_default(), traductores: personas("translator"), anio_original: d["original-date"]["date-parts"][0][0].as_i64().map(|a| a.to_string()).unwrap_or_default(), en_prensa: false }
                    },
                    volumen: t("volume"),
                    numero: t("issue"),
                    paginas: t("page"),
                    otro_id: crate::identificar::elegir(&crate::texto::limpiar_doi(&t("DOI")), &[t("ISBN"), if t("PMID").is_empty() { String::new() } else { format!("PMID {}", t("PMID")) }, t("URL")]),
                    ..Default::default()
                };
                let clave = crate::formatos::clave(&r.titulo, &r.doi, r.anio);
                if !sal.iter().any(|x| crate::formatos::clave(&x.titulo, &x.doi, x.anio) == clave) {
                    sal.push(r);
                }
            }
        }
    }
    sal
}

#[cfg(test)]
mod pruebas {
    use super::*;

    /// Con PDFium o sin él, cada página conserva su número.
    #[test]
    fn el_pdf_conserva_las_paginas() {
        let b = crate::pdf::pruebas::articulo();
        let l = leer("a.pdf", &b).unwrap();
        assert!(l.texto.contains("<!-- página 2 -->") && l.titulo.starts_with("Purpose in life and memory"));
        let ps = crate::pdf::solo_texto(&b).unwrap();
        assert_eq!(ps.len(), 3);
        let e = crate::pdf::estructura_de_texto(&ps);
        let t = crate::texto::trocear(&e.cuerpo, 900);
        assert!(!t.is_empty() && t.iter().all(|p| p.pagina.is_some()));
        assert!(t.iter().any(|p| p.pagina == Some(2) && p.texto.contains("304 retired adults")));
    }

    #[test]
    fn formatos_y_errores() {
        assert!(a_texto("a.md", "texto suficiente para contar como un documento de prueba real".as_bytes()).is_ok());
        assert!(a_texto("a.rtf", b"x").unwrap_err().contains("no admitido") && a_texto("a.odt", b"x").unwrap_err().contains("no es válido"));
        assert!(a_texto("a.pdf", b"no es un pdf").is_err());
        assert!(a_texto("a.md", b"").unwrap_err().contains("vac"));
        assert!(admitido("X.PDF") && !admitido("x.exe"));
    }

    #[test]
    fn docx_con_citas_de_zotero() {
        use std::io::Write;
        let xml = r#"<w:p><w:r><w:t xml:space="preserve">El sentido protege </w:t></w:r><w:r><w:instrText xml:space="preserve"> ADDIN ZOTERO_ITEM CSL_CITATION {&quot;citationItems&quot;:[{&quot;itemData&quot;:{&quot;title&quot;:&quot;The meaning in life</w:instrText></w:r><w:r><w:instrText> questionnaire&quot;,&quot;DOI&quot;:&quot;10.1037/0022-0167.53.1.80&quot;,&quot;author&quot;:[{&quot;family&quot;:&quot;Steger&quot;,&quot;given&quot;:&quot;Michael F.&quot;}],&quot;issued&quot;:{&quot;date-parts&quot;:[[&quot;2006&quot;,1]]}}}]} </w:instrText></w:r><w:r><w:t>(Steger, 2006)</w:t></w:r><w:r><w:delText>borrado</w:delText></w:r><w:r><w:t>.</w:t></w:r></w:p>"#;
        let mut z = zip::ZipWriter::new(std::io::Cursor::new(vec![]));
        z.start_file("word/document.xml", zip::write::SimpleFileOptions::default()).unwrap();
        z.write_all(xml.as_bytes()).unwrap();
        let b = z.finish().unwrap().into_inner();
        assert_eq!(convertir::word::leer(&b, false).unwrap().markdown, "El sentido protege (Steger, 2006).");
        let r = referencias_docx(&b);
        assert_eq!((r.len(), r[0].titulo.as_str(), r[0].anio, r[0].autores.as_str()), (1, "The meaning in life questionnaire", Some(2006), "Steger, Michael F."));
    }

    /// PDF sin capa de texto (una imagen): sin OCR da un error claro; con OCR (Vision con RAGIS_OCR, o Tesseract y
    /// pdftoppm en el PATH, como en la CI de Linux) se lee.
    #[test]
    fn pdf_escaneado() {
        let b = include_bytes!("../tests/datos/escaneado.pdf");
        match motor_ocr() {
            None => assert!(a_texto("escaneado.pdf", b).unwrap_err().contains("escaneado")),
            Some(_) => {
                let t = a_texto("escaneado.pdf", b).unwrap();
                assert!(t.contains("245 estudiantes") && t.contains("allostatic load"), "{t}");
            }
        }
    }

}

#[cfg(all(test, unix))]
mod pruebas_ocr {
    use super::*;
    use std::os::unix::fs::PermissionsExt;

    fn guion(dir: &std::path::Path, nombre: &str, cuerpo: &str) -> std::path::PathBuf {
        let p = dir.join(nombre);
        std::fs::write(&p, format!("#!/bin/sh\n{cuerpo}\n")).unwrap();
        std::fs::set_permissions(&p, std::fs::Permissions::from_mode(0o755)).unwrap();
        p
    }

    /// Tesseract y pdftoppm simulados: las páginas salen en orden numérico y se piden español e inglés.
    #[test]
    fn tesseract_por_paginas() {
        let dir = std::env::temp_dir().join(format!("ragis-tess-{}", crate::util::ahora_ns()));
        std::fs::create_dir_all(&dir).unwrap();
        // pdftoppm <opciones> entrada prefijo: crea 11 páginas vacías
        let pdftoppm = guion(&dir, "pdftoppm", r#"for i in 1 2 3 4 5 6 7 8 9 10 11; do : > "$8-$i.png"; done"#);
        let tesseract = guion(&dir, "tesseract", r#"if [ "$1" = "--list-langs" ]; then printf 'List of available languages (3):\neng\nosd\nspa\n'; exit 0; fi
n=$(basename "$1" .png); echo "Texto reconocido de la página ${n#p-} con idiomas $4 y suficiente longitud."
"#);
        let m = MotorOcr::Tesseract { tesseract, pdftoppm };
        let t = ocr_con(&m, b"%PDF-1.4 falso", TOPE_OCR).unwrap().unwrap();
        let p2 = t.find("página 2 ").unwrap();
        let p10 = t.find("página 10 ").unwrap();
        assert!(t.find("página 1 ").unwrap() < p2 && p2 < p10 && p10 < t.find("página 11 ").unwrap());
        assert!(t.contains("idiomas spa+eng"));
        assert_eq!(m.nombre(), "Tesseract");
        let _ = std::fs::remove_dir_all(&dir);
    }

    /// Un OCR que no acaba se detiene, nadie más puede mirar su carpeta y no queda nada suyo.
    #[test]
    fn el_ocr_tiene_tope_y_carpeta_propia() {
        let dir = std::env::temp_dir().join(format!("ragis-tope-{}", crate::util::unico()));
        std::fs::create_dir_all(&dir).unwrap();
        let nota = dir.join("donde");
        let m = MotorOcr::Vision(guion(&dir, "ocr", &format!(r#"d=$(dirname "$1"); ls -ld "$d" | cut -c1-10 > '{0}'; printf '%s' "$d" >> '{0}'; exec sleep 60"#, nota.display())));
        let antes = Instant::now();
        let e = ocr_con(&m, b"%PDF-1.4 falso", std::time::Duration::from_secs(1)).unwrap().unwrap_err();
        assert!(e.contains("tardó demasiado") && antes.elapsed().as_secs() < 20, "{e}");
        let t = std::fs::read_to_string(&nota).unwrap();
        let (permisos, suya) = t.split_once('\n').unwrap();
        assert_eq!(permisos, "drwx------");
        assert!(!std::path::Path::new(suya).exists(), "{suya}");
        let _ = std::fs::remove_dir_all(&dir);
    }
}
