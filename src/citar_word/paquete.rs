//! Lo que el documento sabe de sus citas y no va en el texto: en qué estilo están. Se guarda en sus propiedades, donde lo
//! guarda Zotero, para que cualquiera de los dos siga donde lo dejó el otro.
use crate::convertir::{atributo, entidades};
use crate::estilos::Estilo;
use crate::word::xml as escapar;

pub const RUTA: &str = "docProps/custom.xml";
pub const NUESTRA: &str = "RAGIS";

/// Lo que se apunta en la propiedad `NUESTRA`.
pub fn nuestra(estilo: &Estilo, idioma: &str) -> String {
    format!("estilo={};idioma={idioma}", estilo.id)
}
const DE_ZOTERO: &str = "ZOTERO_PREF_";
const VACIO: &str = r#"<?xml version="1.0" encoding="UTF-8" standalone="yes"?>
<Properties xmlns="http://schemas.openxmlformats.org/officeDocument/2006/custom-properties" xmlns:vt="http://schemas.openxmlformats.org/officeDocument/2006/docPropsVTypes"></Properties>"#;

/// Las propiedades de texto del documento: (nombre, valor), con el sitio de cada una.
fn propiedades(xml: &str) -> Vec<(String, String, usize, usize)> {
    let mut v = vec![];
    let mut i = 0;
    while let Some(a) = xml[i..].find("<property ").map(|a| a + i) {
        let Some(z) = xml[a..].find("</property>").map(|z| a + z + 11) else { break };
        let abre = xml[a..z].find('>').map_or(z, |x| a + x);
        let valor = xml[abre..z].find("<vt:lpwstr>").and_then(|x| xml[abre + x + 11..z].split("</vt:lpwstr>").next()).unwrap_or("");
        v.push((atributo(&xml[a + 9..abre], "name").unwrap_or_default(), entidades(valor), a, z));
        i = z;
    }
    v
}

/// El estilo en que están las citas, si lo dice: (clave de RAGIS, idioma).
#[derive(Debug, Default, PartialEq, Clone)]
pub struct Actual {
    pub estilo: String,
    pub idioma: String,
    /// La dirección del estilo según Zotero.
    pub zotero: String,
    /// El estilo de Zotero pone las citas en notas al pie.
    pub en_notas: bool,
    pub de_ragis: bool,
}

pub fn actual(custom: Option<&str>) -> Actual {
    let v = propiedades(custom.unwrap_or(""));
    let nuestra = v.iter().find(|p| p.0 == NUESTRA).map(|p| p.1.clone()).unwrap_or_default();
    let dato = |k: &str| nuestra.split(';').find_map(|x| x.strip_prefix(k)).unwrap_or("").to_string();
    let datos = de_zotero(&v);
    let de = |etiqueta: &str, a: &str| datos.split(etiqueta).nth(1).and_then(|x| atributo(x.split('>').next()?, a)).unwrap_or_default();
    Actual {
        estilo: dato("estilo="),
        idioma: Some(dato("idioma=")).filter(|x| !x.is_empty()).unwrap_or_else(|| de("<style ", "locale").chars().take(2).collect()),
        zotero: de("<style ", "id"),
        en_notas: datos.contains(r#"name="noteType" value="1""#) || datos.contains(r#"name="noteType" value="2""#),
        de_ragis: !nuestra.is_empty(),
    }
}

fn de_zotero(v: &[(String, String, usize, usize)]) -> String {
    let mut p: Vec<(usize, &str)> = v.iter().filter_map(|p| Some((p.0.strip_prefix(DE_ZOTERO)?.parse().ok()?, p.1.as_str()))).collect();
    p.sort();
    p.into_iter().map(|x| x.1).collect()
}

/// Cambia el valor de un atributo de la primera etiqueta `etiqueta` de un XML.
fn con_atributo(xml: &str, etiqueta: &str, nombre: &str, valor: &str) -> String {
    let Some(a) = xml.find(etiqueta) else { return xml.into() };
    let fin = xml[a..].find('>').map_or(xml.len(), |z| a + z);
    let Some(d) = xml[a..fin].find(&format!("{nombre}=\"")).map(|i| a + i + nombre.len() + 2) else { return xml.into() };
    let h = xml[d..].find('"').map_or(d, |z| d + z);
    format!("{}{}{}", &xml[..d], escapar(valor), &xml[h..])
}

/// Las propiedades con el estilo nuevo. Las de Zotero que ya hubiera se conservan, salvo el estilo.
pub fn con_estilo(custom: Option<&str>, estilo: &Estilo, idioma: &str, sesion: &str) -> String {
    let xml = custom.filter(|x| x.contains("</Properties>")).unwrap_or(VACIO);
    let v = propiedades(xml);
    let antes = de_zotero(&v);
    let nota = if estilo.de_notas() { "1" } else { "0" };
    let locale = if idioma == "en" { "en-US" } else { "es-ES" };
    let datos = if antes.contains("<style ") {
        let d = con_atributo(&con_atributo(&antes, "<style ", "id", &estilo.direccion()), "<style ", "locale", locale);
        con_atributo(&d, "<pref name=\"noteType\"", "value", nota)
    } else {
        format!(r#"<data data-version="3" zotero-version="7.0.0"><session id="{sesion}"/><style id="{}" locale="{locale}" hasBibliography="1" bibliographyStyleHasBeenSet="1"/><prefs><pref name="fieldType" value="Field"/><pref name="noteType" value="{nota}"/></prefs></data>"#, escapar(&estilo.direccion()))
    };
    // Word no admite propiedades de más de 255 letras
    let letras: Vec<char> = datos.chars().collect();
    let mut nuevas = vec![(NUESTRA.to_string(), nuestra(estilo, idioma))];
    nuevas.extend(letras.chunks(255).enumerate().map(|(i, c)| (format!("{DE_ZOTERO}{}", i + 1), c.iter().collect())));
    // cada una en su sitio; las que falten, al final
    let (mut s, mut i) = (String::new(), 0);
    let mut mayor = 1;
    for (n, _, a, z) in &v {
        mayor = mayor.max(atributo(&xml[*a + 9..*z], "pid").and_then(|x| x.parse::<i64>().ok()).unwrap_or(1));
        s.push_str(&xml[i..*a]);
        i = *z;
        if n == NUESTRA || n.starts_with(DE_ZOTERO) {
            let Some(k) = nuevas.iter().position(|x| x.0 == *n) else { continue };
            let (_, valor) = nuevas.remove(k);
            let pid = atributo(&xml[*a + 9..*z], "pid").unwrap_or_default();
            s.push_str(&propiedad(n, &valor, &pid));
        } else {
            s.push_str(&xml[*a..*z]);
        }
    }
    let fin = xml.rfind("</Properties>").unwrap_or(xml.len());
    s.push_str(&xml[i..fin]);
    for (n, valor) in nuevas {
        mayor += 1;
        s.push_str(&propiedad(&n, &valor, &mayor.to_string()));
    }
    s + &xml[fin..]
}

fn propiedad(nombre: &str, valor: &str, pid: &str) -> String {
    format!("<property fmtid=\"{{D5CDD505-2E9C-101B-9397-08002B2CF9AE}}\" pid=\"{pid}\" name=\"{nombre}\"><vt:lpwstr>{}</vt:lpwstr></property>", escapar(valor))
}

/// Dice en `[Content_Types].xml` de qué tipo es una parte nueva.
pub fn con_tipo(tipos: &str, ruta: &str, tipo: &str) -> String {
    let ruta = format!("/{ruta}");
    if tipos.contains(&format!("PartName=\"{ruta}\"")) {
        return tipos.into();
    }
    antes_de(tipos, "</Types>", &format!("<Override PartName=\"{ruta}\" ContentType=\"application/vnd.openxmlformats-officedocument.{tipo}+xml\"/>"))
}

/// Une una parte nueva a su dueña en el archivo `.rels`.
pub fn con_relacion(rels: Option<&str>, clase: &str, destino: &str) -> String {
    let rels = rels.unwrap_or(r#"<?xml version="1.0" encoding="UTF-8" standalone="yes"?>
<Relationships xmlns="http://schemas.openxmlformats.org/package/2006/relationships"></Relationships>"#);
    let tipo = format!("http://schemas.openxmlformats.org/officeDocument/2006/relationships/{clase}");
    if rels.contains(&format!("\"{tipo}\"")) {
        return rels.into();
    }
    let abierto = rels.replacen("/relationships\"/>", "/relationships\"></Relationships>", 1);
    let id = (1..).map(|i| format!("rIdRagis{i}")).find(|x| !rels.contains(x.as_str())).unwrap_or_default();
    antes_de(&abierto, "</Relationships>", &format!("<Relationship Id=\"{id}\" Type=\"{tipo}\" Target=\"{destino}\"/>"))
}

fn antes_de(xml: &str, fin: &str, que: &str) -> String {
    let i = xml.rfind(fin).unwrap_or(xml.len());
    format!("{}{que}{}", &xml[..i], &xml[i..])
}

/// Las notas al pie vacías de un documento que no tenía ninguna: Word pide las dos rayas que las separan.
pub fn sin_notas(cuerpo: &str) -> String {
    // con los mismos nombres que el documento
    let raiz = cuerpo.find("<w:document").map_or("", |a| cuerpo[a + 11..].split('>').next().unwrap_or(""));
    let raya = |id: i32, clase: &str, que: &str| format!("<w:footnote w:type=\"{clase}\" w:id=\"{id}\"><w:p><w:pPr><w:spacing w:after=\"0\" w:line=\"240\" w:lineRule=\"auto\"/></w:pPr><w:r><w:{que}/></w:r></w:p></w:footnote>");
    format!("<?xml version=\"1.0\" encoding=\"UTF-8\" standalone=\"yes\"?>\n<w:footnotes{raiz}>{}{}</w:footnotes>", raya(-1, "separator", "separator"), raya(0, "continuationSeparator", "continuationSeparator"))
}

/// Los estilos de Word de una nota al pie, con el nombre que tengan en su idioma: (el de su llamada, el de su texto).
pub fn estilos_de_nota(estilos: Option<&str>) -> (Option<String>, Option<String>) {
    let xml = estilos.unwrap_or("");
    let de = |nombre: &str| {
        let i = xml.to_ascii_lowercase().find(&format!("<w:name w:val=\"{nombre}\""))?;
        let a = xml[..i].rfind("<w:style ")?;
        atributo(&xml[a + 9..i], "w:styleId")
    };
    (de("footnote reference"), de("footnote text"))
}
