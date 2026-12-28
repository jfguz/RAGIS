//! Lo que va escondido en el campo de una cita: el JSON de Zotero, que es CSL y está documentado. Con él, Zotero entiende
//! las citas de RAGIS y RAGIS las de Zotero y Mendeley.
use crate::citar::lector::Una;
use crate::estilos::Trozo;
use crate::formatos::{self, Referencia};
use hayagriva::citationberg::taxonomy::Locator;
use serde_json::{json, Value};

pub(super) const PARTES: &[(Locator, &str)] = &[
    (Locator::Page, "page"), (Locator::Chapter, "chapter"), (Locator::Section, "section"), (Locator::Paragraph, "paragraph"), (Locator::Table, "table"), (Locator::Figure, "figure"),
    (Locator::Volume, "volume"), (Locator::Line, "line"), (Locator::Note, "note"), (Locator::Appendix, "appendix"), (Locator::ArticleLocator, "article-locator"), (Locator::Act, "act"),
    (Locator::Book, "book"), (Locator::Canon, "canon"), (Locator::Column, "column"), (Locator::Elocation, "elocation"), (Locator::Equation, "equation"), (Locator::Folio, "folio"),
    (Locator::Issue, "issue"), (Locator::Opus, "opus"), (Locator::Part, "part"), (Locator::Rule, "rule"), (Locator::Scene, "scene"), (Locator::SubVerbo, "sub verbo"),
    (Locator::Supplement, "supplement"), (Locator::Timestamp, "timestamp"), (Locator::TitleLocator, "title-locator"), (Locator::Verse, "verse"),
];

pub fn parte(nombre: &str) -> Locator {
    nombre.parse().unwrap_or(Locator::Page)
}

pub fn nombre_de(l: Locator) -> &'static str {
    PARTES.iter().find(|x| x.0 == l).map_or("page", |x| x.1)
}

/// El código partido en lo que va delante del JSON y el JSON.
pub fn leer(codigo: &str) -> Option<(String, Value)> {
    let i = codigo.find('{')?;
    let v: Value = serde_json::Deserializer::from_str(&codigo[i..]).into_iter::<Value>().next()?.ok()?;
    v["citationItems"].is_array().then(|| (codigo[..i].to_string(), v))
}

pub fn escribir(delante: &str, v: &Value) -> String {
    format!("{delante}{v} ")
}

/// Los datos de una obra tal como van dentro del documento.
pub fn a_csl(r: &Referencia) -> Value {
    let mut f = crate::literatura::ficha::Ficha { referencia: Referencia { resumen: String::new(), ..r.clone() }, ..Default::default() };
    if let Some(u) = r.otro_id.strip_prefix("url:") {
        f.url = u.into();
    } else if let Some(x) = r.otro_id.strip_prefix("pmid:") {
        f.ids.pmid = x.into();
    }
    f.isbn = [r.libro.isbn.clone(), r.otro_id.strip_prefix("isbn:").unwrap_or("").to_string()].into_iter().filter(|x| !x.is_empty()).take(1).collect();
    let mut v = crate::literatura::salida::csl(&f, 0);
    v["id"] = json!(uri(r));
    if !r.clave.is_empty() {
        v["citation-key"] = json!(r.clave);
    }
    if r.anio.is_none() {
        v.as_object_mut().and_then(|o| o.remove("issued"));
    }
    if r.libro.genero == crate::formatos::WEB {
        v["type"] = json!("webpage");
    }
    v
}

/// Con qué se reconoce una obra de RAGIS en cualquier equipo: su DOI o una huella de su título y su año.
pub fn uri(r: &Referencia) -> String {
    let k = formatos::clave(&r.titulo, &r.doi, r.anio);
    k.strip_prefix("doi:").map_or_else(|| format!("urn:ragis:{}", &crate::util::sha256(k.as_bytes())[..16]), |d| format!("https://doi.org/{d}"))
}

/// ¿La puso RAGIS? Las suyas se ponen al día con la biblioteca; las de otro programa llevan sus propios datos.
pub fn es_de_ragis(item: &Value) -> bool {
    item["uris"].as_array().is_some_and(|v| v.iter().any(|u| u.as_str().is_some_and(|u| u.starts_with("urn:ragis:") || u.starts_with("https://doi.org/"))))
}

fn texto(v: &Value) -> String {
    v.as_str().map(String::from).or_else(|| v.as_i64().map(|n| n.to_string())).unwrap_or_default()
}

/// Cómo se cita la obra en este sitio. `en_la_frase` no lo dice el código: lo dice el marcador del nombre.
pub fn una(item: &Value, en_la_frase: bool) -> Una {
    let n = texto(&item["locator"]);
    Una {
        clave: String::new(),
        antes: texto(&item["prefix"]).trim().to_string(),
        parte: (!n.trim().is_empty()).then(|| (parte(item["label"].as_str().unwrap_or("page")), n.trim().replace('–', "-"))),
        despues: texto(&item["suffix"]).trim().trim_start_matches(',').trim().to_string(),
        en_la_frase,
        solo_anio: !en_la_frase && item["suppress-author"] == json!(true),
    }
}

fn item(r: &Referencia, u: &Una) -> Value {
    let datos = a_csl(r);
    let mut v = json!({"id": datos["id"], "uris": [datos["id"]], "itemData": datos});
    if let Some((que, n)) = &u.parte {
        (v["locator"], v["label"]) = (json!(n), json!(nombre_de(*que)));
    }
    if !u.antes.is_empty() {
        v["prefix"] = json!(format!("{} ", u.antes));
    }
    if !u.despues.is_empty() {
        v["suffix"] = json!(format!(", {}", u.despues));
    }
    if u.solo_anio || u.en_la_frase {
        v["suppress-author"] = json!(true);
    }
    v
}

pub const DELANTE: &str = " ADDIN ZOTERO_ITEM CSL_CITATION ";

pub fn nueva(id: &str, obras: &[(&Referencia, &Una)]) -> Value {
    json!({
        "citationID": id,
        "properties": {"formattedCitation": "", "plainCitation": "", "noteIndex": 0},
        "citationItems": obras.iter().map(|(r, u)| item(r, u)).collect::<Vec<_>>(),
        "schema": "https://github.com/citation-style-language/schema/raw/master/csl-citation.json"
    })
}

/// La persona cambió a mano lo que se lee: se sabe porque ya no es lo que se guardó.
pub fn a_mano(v: &Value, visible: &str) -> bool {
    let limpio = |t: &str| t.split_whitespace().collect::<Vec<_>>().join(" ");
    let p = &v["properties"];
    if p["dontUpdate"] == json!(true) || v["mendeley"]["manualFormatting"].as_str().is_some_and(|x| !x.is_empty()) {
        return true;
    }
    let guardado = v["mendeley"]["plainTextFormattedCitation"].as_str().or(p["plainCitation"].as_str());
    guardado.is_some_and(|g| !g.is_empty() && limpio(g) != limpio(visible))
}

/// Apunta en el código lo que se va a leer, que es como Zotero sabe si alguien lo cambió.
pub fn apuntar(v: &mut Value, escrito: &[Trozo], nota: usize) {
    let plano = crate::estilos::plano(escrito);
    let p = &mut v["properties"];
    p["formattedCitation"] = json!(rtf(escrito));
    p["plainCitation"] = json!(plano);
    p["noteIndex"] = json!(nota);
    if let Some(p) = p.as_object_mut() {
        p.remove("dontUpdate");
        p.remove("custom");
    }
    if v["mendeley"].is_object() {
        v["mendeley"] = json!({"formattedCitation": plano, "plainTextFormattedCitation": plano, "previouslyFormattedCitation": plano});
    }
}

/// El RTF que guarda Zotero junto al texto.
fn rtf(v: &[Trozo]) -> String {
    v.iter()
        .map(|t| {
            let mut x = String::new();
            for c in t.texto.chars() {
                match c {
                    '\\' | '{' | '}' => x.extend(['\\', c]),
                    c if c.is_ascii() => x.push(c),
                    c => c.encode_utf16(&mut [0; 2]).iter().for_each(|u| x.push_str(&format!("\\uc0\\u{u}{{}}"))),
                }
            }
            let x = if t.cursiva { format!("{{\\i{{}}{x}}}") } else { x };
            let x = if t.negrita { format!("{{\\b{{}}{x}}}") } else { x };
            if t.volada { format!("\\super {x}\\nosupersub{{}}") } else { x }
        })
        .collect()
}
