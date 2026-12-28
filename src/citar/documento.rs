//! El XML de un Word o de un OpenDocument visto como párrafos de texto, para cambiar solo unas letras y dejar igual todo
//! lo demás.
use crate::convertir::{atributo, entidades, piezas, Pieza};
use crate::estilos::Trozo;
use crate::word::{con_enlaces, destino};
use crate::word::xml as escapar;

#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Clase {
    Word,
    Odt,
}

/// Un trozo de texto seguido. Posiciones en bytes dentro del XML.
#[derive(Debug, Default)]
pub struct Nodo {
    pub desde: usize,
    pub hasta: usize,
    /// Donde empieza su etiqueta `<w:t>`.
    pub etiqueta: usize,
    pub texto: String,
    /// El formato de su letra, en Word.
    pub letra: String,
}

#[derive(Debug, Default)]
pub struct Parrafo {
    pub desde: usize,
    pub hasta: usize,
    pub nodos: Vec<Nodo>,
    /// Word: lo de dentro de `<w:pPr>`. OpenDocument: el nombre de su estilo.
    pub formato: String,
    /// Nota al pie a la que pertenece.
    pub nota: Option<String>,
}

impl Parrafo {
    pub fn texto(&self) -> String {
        self.nodos.iter().map(|n| n.texto.as_str()).collect()
    }
    pub fn letra(&self) -> &str {
        self.nodos.first().map_or("", |n| &n.letra)
    }
}

pub fn parrafos(xml: &str, clase: Clase) -> Vec<Parrafo> {
    let mut hechos = vec![];
    // un cuadro de texto es un párrafo dentro de otro
    let mut abiertos: Vec<Parrafo> = vec![];
    let (mut en_texto, mut saltar, mut etiqueta) = (clase == Clase::Odt, 0usize, 0);
    let (mut ppr, mut rpr) = (None::<usize>, None::<usize>);
    // el formato de antes de un cambio va dentro del de ahora: ese no cuenta
    let mut de_antes = false;
    let mut letra = String::new();
    let mut nota: Option<String> = None;
    let mut it = piezas(xml);
    loop {
        let antes = xml.len() - it.faltan();
        let Some(p) = it.next() else { break };
        let ahora = xml.len() - it.faltan();
        match p {
            Pieza::Abre(n, a, false) => match (clase, n.as_str()) {
                (Clase::Word, "w:p") | (Clase::Odt, "text:p" | "text:h") => {
                    letra.clear();
                    abiertos.push(Parrafo { desde: antes, formato: atributo(a, "text:style-name").unwrap_or_default(), nota: nota.clone(), ..Default::default() });
                }
                (Clase::Word, "w:footnote" | "w:endnote") => nota = Some(format!("{}{}", &n[2..3], atributo(a, "w:id").unwrap_or_default())),
                (Clase::Word, "w:pprchange" | "w:rprchange") => de_antes = true,
                (Clase::Word, "w:ppr" | "w:rpr") if de_antes => {}
                (Clase::Word, "w:ppr") => ppr = Some(ahora),
                (Clase::Word, "w:r") => letra.clear(),
                (Clase::Word, "w:rpr") if ppr.is_none() => rpr = Some(ahora),
                (Clase::Word, "w:t") => (en_texto, etiqueta) = (true, antes),
                (Clase::Odt, "text:note-citation" | "office:annotation" | "text:tracked-changes") => saltar += 1,
                _ => {}
            },
            // los espacios que ODF escribe aparte también son texto
            Pieza::Abre(n, a, true) if clase == Clase::Odt && n == "text:s" && saltar == 0 => {
                if let Some(p) = abiertos.last_mut() {
                    let cuantos = atributo(a, "text:c").and_then(|x| x.parse().ok()).unwrap_or(1usize).min(200);
                    p.nodos.push(Nodo { desde: antes, hasta: ahora, texto: " ".repeat(cuantos), ..Default::default() });
                }
            }
            Pieza::Abre(..) => {}
            Pieza::Cierra(n) => match (clase, n.as_str()) {
                (Clase::Word, "w:p") | (Clase::Odt, "text:p" | "text:h") => {
                    if let Some(mut p) = abiertos.pop() {
                        p.hasta = ahora;
                        hechos.push(p);
                    }
                }
                (Clase::Word, "w:footnote" | "w:endnote") => nota = None,
                (Clase::Word, "w:pprchange" | "w:rprchange") => de_antes = false,
                (Clase::Word, "w:ppr" | "w:rpr") if de_antes => {}
                (Clase::Word, "w:ppr") => {
                    if let (Some(d), Some(p)) = (ppr.take(), abiertos.last_mut()) {
                        p.formato = xml[d..antes].to_string();
                    }
                }
                (Clase::Word, "w:rpr") => {
                    if let Some(d) = rpr.take() {
                        letra = sin(&xml[d..antes], "w:rPrChange").0;
                    }
                }
                (Clase::Word, "w:t") => en_texto = false,
                (Clase::Odt, "text:note-citation" | "office:annotation" | "text:tracked-changes") => saltar = saltar.saturating_sub(1),
                _ => {}
            },
            Pieza::Texto(t) if en_texto && saltar == 0 => {
                if let Some(p) = abiertos.last_mut() {
                    let desde = t.as_ptr() as usize - xml.as_ptr() as usize;
                    p.nodos.push(Nodo { desde, hasta: desde + t.len(), etiqueta, texto: entidades(t), letra: letra.clone() });
                }
            }
            Pieza::Texto(_) => {}
        }
    }
    hechos.sort_by_key(|p| p.desde);
    hechos
}

/// Un cambio en el XML: lo que va de `desde` a `hasta` pasa a ser `nuevo`.
pub struct Cambio {
    pub desde: usize,
    pub hasta: usize,
    pub nuevo: String,
}

pub fn aplicar(xml: &str, mut cambios: Vec<Cambio>) -> String {
    cambios.sort_by_key(|c| (c.desde, c.hasta));
    let (mut s, mut i) = (String::with_capacity(xml.len() + 4096), 0);
    for c in cambios {
        // un cambio dentro de un párrafo que ya se sustituyó entero no cuenta
        if c.desde < i {
            continue;
        }
        s.push_str(&xml[i..c.desde]);
        s.push_str(&c.nuevo);
        i = c.hasta;
    }
    s + &xml[i..]
}

/// Lo de dentro de `<w:rPr>`, en el orden que manda su norma.
const LETRA: &[&str] = &["rStyle", "rFonts", "b", "bCs", "i", "iCs", "caps", "smallCaps", "strike", "dstrike", "outline", "shadow", "emboss", "imprint", "noProof", "snapToGrid", "vanish", "webHidden", "color", "spacing", "w", "kern", "position", "sz", "szCs", "highlight", "u", "effect", "bdr", "shd", "fitText", "vertAlign", "rtl", "cs", "em", "lang", "eastAsianLayout", "specVanish", "oMath"];

/// Añade a una letra una etiqueta suya, en su sitio. Si ya la tenía, la cambia.
pub fn con_letra(base: &str, etiqueta: &str) -> String {
    let nombre = |t: &str| t.strip_prefix("<w:").map_or(String::new(), |x| x.chars().take_while(|c| c.is_ascii_alphanumeric()).collect::<String>());
    let puesto = |t: &str| LETRA.iter().position(|x| *x == nombre(t)).unwrap_or(LETRA.len());
    let (base, _) = sin(base, &format!("w:{}", nombre(etiqueta)));
    let i = base.match_indices("<w:").map(|x| x.0).find(|i| puesto(&base[*i..]) > puesto(etiqueta)).unwrap_or(base.len());
    format!("{}{etiqueta}{}", &base[..i], &base[i..])
}

fn letra_de(t: &Trozo, base: &str) -> String {
    let marcas = [(t.negrita, "<w:b/>"), (t.cursiva, "<w:i/>"), (t.volada, "<w:vertAlign w:val=\"superscript\"/>")];
    format!("<w:rPr>{}</w:rPr>", marcas.iter().filter(|m| m.0).fold(base.to_string(), |b, m| con_letra(&b, m.1)))
}

/// Un texto en tramos de Word. Las direcciones se pueden pulsar: como campo, que no obliga a tocar otras partes del documento.
pub fn tramos(v: &[Trozo], letra: &str, enlaces: bool) -> String {
    v.iter().flat_map(|t| if enlaces { con_enlaces(&t.texto) } else { vec![(t.texto.as_str(), false)] }.into_iter().map(|(x, enlace)| {
        let r = format!("<w:r>{}<w:t xml:space=\"preserve\">{}</w:t></w:r>", if letra.is_empty() && sin_formato(t) { String::new() } else { letra_de(t, letra) }, escapar(x));
        if enlace { format!("<w:fldSimple w:instr=\" HYPERLINK &quot;{}&quot; \">{r}</w:fldSimple>", escapar(&destino(x))) } else { r }
    }).collect::<Vec<_>>()).collect()
}

fn sin_formato(t: &Trozo) -> bool {
    !(t.cursiva || t.negrita || t.volada)
}

fn tramo_odt(v: &[Trozo]) -> String {
    v.iter()
        .map(|t| {
            let x: String = con_enlaces(&t.texto).into_iter().map(|(x, enlace)| {
                let y = escapar(x).replace("  ", " <text:s/>");
                if enlace { format!("<text:a xmlns:xlink=\"http://www.w3.org/1999/xlink\" xlink:type=\"simple\" xlink:href=\"{}\">{y}</text:a>", escapar(&destino(x))) } else { y }
            }).collect();
            let e = if t.volada { "RagisV" } else { ["", "RagisC", "RagisN", "RagisNC"][usize::from(t.cursiva) + 2 * usize::from(t.negrita)] };
            if e.is_empty() { x } else { format!("<text:span text:style-name=\"{e}\">{x}</text:span>") }
        })
        .collect()
}

/// De dónde a dónde del texto de un párrafo (bytes de `Parrafo::texto`), y lo que va en su lugar.
pub type Puesto = (usize, usize, Vec<Trozo>);

/// Cambia trozos del texto de un párrafo, en orden y sin que se pisen.
pub fn en_parrafo(p: &Parrafo, trozos: &[Puesto], clase: Clase) -> Vec<Cambio> {
    let mut v = vec![];
    let mut base = 0;
    for n in &p.nodos {
        let (d, h) = (base, base + n.texto.len());
        base = h;
        let suyos: Vec<_> = trozos.iter().filter(|(a, z, _)| *a < h && *z > d).collect();
        if suyos.is_empty() {
            continue;
        }
        let (mut s, mut i) = (String::new(), 0);
        for (a, z, nuevo) in suyos {
            let (la, lz) = (a.saturating_sub(d), (*z).min(h) - d);
            s.push_str(&escapar(&n.texto[i..la]));
            // la cita se escribe donde empieza; en los demás trozos solo se borra
            if *a >= d {
                match clase {
                    Clase::Odt => s.push_str(&tramo_odt(nuevo)),
                    Clase::Word => {
                        for t in nuevo {
                            let x = escapar(&t.texto);
                            s.push_str(&if sin_formato(t) { x } else { format!("</w:t></w:r><w:r>{}<w:t xml:space=\"preserve\">{x}</w:t></w:r><w:r><w:rPr>{}</w:rPr><w:t xml:space=\"preserve\">", letra_de(t, &n.letra), n.letra) });
                        }
                    }
                }
            }
            i = lz;
        }
        s.push_str(&escapar(&n.texto[i..]));
        v.push(match clase {
            Clase::Word => Cambio { desde: n.etiqueta, hasta: n.hasta, nuevo: format!("<w:t xml:space=\"preserve\">{s}") },
            Clase::Odt => Cambio { desde: n.desde, hasta: n.hasta, nuevo: s },
        });
    }
    v
}

/// Quita un elemento, con contenido o sin él.
pub fn sin(xml: &str, nombre: &str) -> (String, String) {
    let Some(a) = xml.match_indices(&format!("<{nombre}")).map(|x| x.0).find(|i| xml[i + nombre.len() + 1..].starts_with([' ', '>', '/'])) else { return (xml.into(), String::new()) };
    let fin = xml[a..].find('>').map_or(xml.len(), |i| a + i + 1);
    let fin = if xml[a..fin].ends_with("/>") { fin } else { xml[a..].find(&format!("</{nombre}>")).map_or(fin, |i| a + i + nombre.len() + 3) };
    (format!("{}{}", &xml[..a], &xml[fin..]), xml[a..fin].to_string())
}

/// Lo que en `<w:pPr>` va detrás de la sangría: el orden importa.
const TRAS_SANGRIA: &[&str] = &["contextualSpacing", "mirrorIndents", "suppressOverlap", "jc", "textDirection", "textAlignment", "textboxTightWrap", "outlineLvl", "divId", "cnfStyle", "rPr", "sectPr", "pPrChange"];

pub fn con_sangria(formato: &str, sangria: &str) -> String {
    let i = TRAS_SANGRIA.iter().filter_map(|n| formato.find(&format!("<w:{n}"))).min().unwrap_or(formato.len());
    format!("{}{sangria}{}", &formato[..i], &formato[i..])
}

/// La lista de referencias con el aspecto del párrafo `como`. `titulo`: si hay que ponerle su encabezado.
pub fn lista(refs: &[Vec<Trozo>], como: &Parrafo, titulo: Option<&str>, clase: Clase) -> String {
    match clase {
        Clase::Word => {
            let (formato, seccion) = sin(&como.formato, "w:sectPr");
            let (formato, _) = sin(&formato, "w:numPr");
            let francesa = |f: &str| if f.contains("<w:ind ") { f.to_string() } else { con_sangria(f, "<w:ind w:left=\"720\" w:hanging=\"720\"/>") };
            let tramo = |v: &[Trozo]| tramos(v, como.letra(), true);
            // con título propio el párrafo es prestado: su sangría no sirve para la lista
            let formato = if titulo.is_some() { sin(&formato, "w:ind").0 } else { formato };
            let mut s = String::new();
            if let Some(t) = titulo {
                let (f, _) = sin(&formato, "w:jc");
                let f = con_sangria(&f, "<w:jc w:val=\"center\"/>");
                s.push_str(&format!("<w:p><w:pPr>{f}</w:pPr>{}</w:p>", tramo(&[Trozo { texto: t.into(), negrita: true, ..Default::default() }])));
            }
            for (i, v) in refs.iter().enumerate() {
                let fin = if i + 1 == refs.len() { seccion.as_str() } else { "" };
                let f = francesa(&formato);
                // el corte de sección va casi al final
                let f = if fin.is_empty() { f } else { f.find("<w:pPrChange").map_or(format!("{f}{fin}"), |i| format!("{}{fin}{}", &f[..i], &f[i..])) };
                s.push_str(&format!("<w:p><w:pPr>{f}</w:pPr>{}</w:p>", tramo(v)));
            }
            s
        }
        Clase::Odt => {
            let cabeza = titulo.map_or(String::new(), |t| format!("<text:p text:style-name=\"RagisT\">{}</text:p>", escapar(t)));
            cabeza + &refs.iter().map(|v| format!("<text:p text:style-name=\"RagisR\">{}</text:p>", tramo_odt(v))).collect::<String>()
        }
    }
}

/// OpenDocument: los estilos que usan las citas y la lista. `como`: el párrafo al que se parecen.
pub fn estilos_odt(xml: &str, como: &Parrafo) -> String {
    // un estilo automático no puede ser padre de otro: se busca el suyo
    let mut padre = como.formato.clone();
    for p in piezas(xml) {
        let Pieza::Abre(n, a, _) = p else { continue };
        if n == "office:body" {
            break;
        }
        if n == "style:style" && atributo(a, "style:name").as_deref() == Some(padre.as_str()) && atributo(a, "style:family").as_deref() == Some("paragraph") {
            padre = atributo(a, "style:parent-style-name").unwrap_or_else(|| "Standard".into());
            break;
        }
    }
    let padre = escapar(if padre.is_empty() { "Standard" } else { &padre });
    let nuevos = format!(
        "{}<style:style style:name=\"RagisR\" style:family=\"paragraph\" style:parent-style-name=\"{padre}\"><style:paragraph-properties fo:margin-left=\"1.27cm\" fo:margin-right=\"0cm\" fo:text-indent=\"-1.27cm\" style:auto-text-indent=\"false\"/></style:style><style:style style:name=\"RagisT\" style:family=\"paragraph\" style:parent-style-name=\"{padre}\"><style:paragraph-properties fo:text-align=\"center\" fo:text-indent=\"0cm\" style:auto-text-indent=\"false\"/><style:text-properties fo:font-weight=\"bold\"/></style:style>",
        crate::odt::LETRAS
    );
    if xml.contains("style:name=\"RagisR\"") {
        return xml.into(); // ya pasó por aquí
    }
    if let Some(i) = xml.find("</office:automatic-styles>") {
        format!("{}{nuevos}{}", &xml[..i], &xml[i..])
    } else if let Some(i) = xml.find("<office:automatic-styles/>") {
        format!("{}<office:automatic-styles>{nuevos}</office:automatic-styles>{}", &xml[..i], &xml[i + 26..])
    } else {
        let i = xml.find("<office:body").unwrap_or(0);
        format!("{}<office:automatic-styles>{nuevos}</office:automatic-styles>{}", &xml[..i], &xml[i..])
    }
}

/// Dónde acaba el texto del documento, para añadir algo al final.
pub fn final_del_texto(xml: &str, clase: Clase) -> usize {
    match clase {
        Clase::Odt => xml.rfind("</office:text>").unwrap_or(xml.len()),
        Clase::Word => {
            let fin = xml.rfind("</w:body>").unwrap_or(xml.len());
            // la última sección del documento va detrás de todo
            match xml[..fin].rfind("<w:sectPr") {
                Some(a) if !xml[a..fin].contains("</w:p>") => a,
                _ => fin,
            }
        }
    }
}
