//! Un borrador de la respuesta a un comentario, hecho solo con lo que la persona ha anotado: qué hizo, los cambios que
//! señaló y los artículos que unió. La IA no sabe nada más del estudio, y lo que añada por su cuenta se descarta aquí.
use super::{Comentario, ACCIONES};
use crate::juez;
use serde_json::json;

pub const TAREA: &str = "Redactar un borrador de la respuesta a un comentario de revisión";
/// Por encima, la frase sale de lo anotado (medido con 45 frases: ver `docs/VALIDACION.md`).
const DUDA: f64 = -0.25;

const PROMPT: &str = "Escribes la respuesta de los autores a un COMENTARIO de quien revisa su artículo. Solo sabes lo que pone en QUÉ HICIERON, CAMBIOS y APOYOS.
- Responde a lo que pide el comentario, sin rodeos, en primera persona del plural y con respeto. De 1 a 4 frases cortas.
- Cuenta solo lo que está en QUÉ HICIERON, CAMBIOS y APOYOS. No añadas análisis, datos, cifras, páginas, líneas ni promesas.
- No repitas el comentario ni copies los cambios enteros: van debajo de la respuesta.
- Nada de halagos ni de «gracias por su valioso comentario».
- Si no están de acuerdo, di la razón que dan y nada más.";

const ANOTADO: &str = "Quien firma un artículo anotó cómo respondió a un comentario de revisión. Las NOTAS son todo lo que se sabe. Te doy una FRASE que se va a enviar en su nombre.
¿Todo lo que afirma la FRASE sale de las NOTAS?
- «sí»: las NOTAS lo dicen, aunque sea con otras palabras o en otro idioma. Nombrar lo que pedía el COMENTARIO no añade nada.
- «no»: la FRASE cuenta un cambio, un análisis, un motivo, un acuerdo o una promesa que las NOTAS no dicen. Que el COMENTARIO lo pida no quiere decir que se hiciera.";

/// Lo único que se puede decir cuando solo se sabe la opción elegida: (clave, en español, en inglés).
const ESCUETAS: &[(&str, &str, &str)] = &[
    ("texto", "Hemos cambiado el texto a raíz de este comentario.", "We have revised the text in response to this comment."),
    ("analisis", "Hemos hecho otro análisis a raíz de este comentario.", "We have carried out a further analysis in response to this comment."),
    ("figura", "Hemos cambiado las tablas o las figuras a raíz de este comentario.", "We have revised the tables or figures in response to this comment."),
    ("cita", "Hemos añadido bibliografía a raíz de este comentario.", "We have added references in response to this comment."),
    ("suavizar", "Hemos rebajado lo que afirmábamos.", "We have toned down this claim."),
    ("parcial", "Hemos atendido este comentario en parte.", "We have addressed this comment in part."),
    ("aclarar", "Esto ya estaba en el manuscrito.", "This was already in the manuscript."),
    ("no", "No estamos de acuerdo con esta sugerencia.", "We respectfully disagree with this suggestion."),
    ("fuera", "Esto queda fuera del alcance de este estudio.", "This falls outside the scope of the present study."),
];

/// Palabras que no cuentan qué se hizo: «Revised that paragraph», «Queda fuera de este estudio», «Solo la primera parte».
const VACIAS: &[&str] = &[
    "queda", "fuera", "alcance", "estudio", "trabajo", "articulo", "manuscrito", "texto", "parrafo", "seccion", "apartado", "frase", "parte", "primera", "segunda", "solo", "hecho", "hecha", "hice", "hicimos", "cambie", "cambio",
    "cambiamos", "cambiado", "revise", "revisamos", "revisado", "reescribi", "reescribimos", "reescrito", "corregi", "corregimos", "corregido", "arreglado", "arreglamos", "modificado", "modificamos", "modifique", "estaba", "esta",
    "acuerdo", "estamos", "estoy", "preferimos", "prefiero", "dejar", "dejarlo", "dejamos", "como", "igual", "asi", "introduccion", "metodo", "metodos", "resultados", "discusion", "conclusion", "conclusiones", "comentario",
    "sugerencia", "pide", "pedia", "segun", "sus", "este", "ese", "esa", "eso", "esto", "todo", "nada", "que", "los", "las", "una", "del", "con", "por", "para", "nos", "nuestro", "ahora", "hemos", "sugerido", "pedido", "propuesto", "gracias", "añadido", "anadido", "añadimos", "anadimos", "añadi", "anadi", "incluido", "incluimos", "informacion", "posible", "estaban", "citados", "citado", "aqui", "alli", "tal",
    "out", "scope", "this", "that", "the", "study", "paper", "manuscript", "text", "paragraph", "section", "sentence", "part", "first", "second", "only", "was", "were", "done", "did", "changed", "change", "changes", "revised", "revise",
    "rewrote", "rewritten", "reworded", "corrected", "fixed", "modified", "edited", "updated", "already", "there", "agree", "disagree", "not", "prefer", "keep", "leave", "same", "introduction", "method", "methods", "results",
    "discussion", "conclusions", "comment", "suggestion", "reviewer", "requested", "asked", "suggested", "thank", "thanks", "you", "added", "add", "included", "information", "possible", "they", "them", "cited", "accordingly", "all", "have", "has", "been", "and", "for", "with", "our", "now", "here", "beyond", "outside", "falls",
];

#[derive(Debug, Default, PartialEq)]
pub struct Borrador {
    pub texto: String,
    pub quitadas: usize,
    /// Con lo anotado solo se podía decir la opción elegida.
    pub escueto: bool,
}

/// ¿Dice lo anotado algo más que la opción elegida? Si no, el modelo rellenaría el hueco con lo que pedía el comentario.
pub(super) fn dice_algo(c: &Comentario) -> bool {
    !c.cambios.is_empty() || !c.apoyos.is_empty() || crate::texto::normalizar(&c.hecho).split(|x: char| !x.is_alphanumeric()).any(|w| (w.chars().count() > 2 || w.chars().any(|x| x.is_ascii_digit())) && !VACIAS.contains(&w))
}

pub(super) fn escueta(c: &Comentario, idioma: &str) -> Option<Borrador> {
    let e = ESCUETAS.iter().find(|e| e.0 == c.accion)?;
    Some(Borrador { texto: if idioma == "en" { e.2 } else { e.1 }.into(), quitadas: 0, escueto: true })
}

/// De dónde puede salir una cifra de la respuesta.
pub fn fuentes(c: &Comentario) -> Vec<String> {
    let mut v = vec![c.texto.clone(), c.hecho.clone()];
    v.extend(c.cambios.iter().flat_map(|x| [x.apartado.clone(), x.antes.clone(), x.despues.clone()]));
    v.extend(c.apoyos.iter().map(|a| format!("{} {}", a.frase, a.pagina.map(|p| p.to_string()).unwrap_or_default())));
    v
}

/// ¿Hay algo de lo que hablar? Sin nada anotado, un borrador sería inventado.
pub fn se_puede(c: &Comentario) -> bool {
    !c.accion.is_empty() && (c.hecho.trim().chars().count() >= 12 || !c.cambios.is_empty())
}

/// Lo que se sabe de cómo se respondió: la opción, lo que contó la persona, los cambios y los artículos.
fn notas(c: &Comentario, citas: &[String]) -> [String; 3] {
    let accion = ACCIONES.iter().find(|a| a.0 == c.accion).map(|a| a.1).unwrap_or("");
    let cambios = c.cambios.iter().map(|x| {
        let (que, texto) = if x.despues.is_empty() { ("quitaron", &x.antes) } else { ("ahora dice", &x.despues) };
        format!("- {}{que}: «{}»", if x.apartado.is_empty() { String::new() } else { format!("en «{}» ", x.apartado) }, texto.chars().take(700).collect::<String>())
    });
    let apoyos = c.apoyos.iter().zip(citas).map(|(a, cita)| format!("- ({cita}){}", if a.frase.is_empty() { String::new() } else { format!(": «{}»", a.frase) }));
    let o_nada = |v: Vec<String>| if v.is_empty() { "(ninguno)".to_string() } else { v.join("\n") };
    [format!("{accion}. {}", c.hecho.trim()), o_nada(cambios.collect()), o_nada(apoyos.collect())]
}

/// Lo que se le enseña al modelo. `citas`: cómo se cita cada artículo unido.
pub fn peticion(c: &Comentario, citas: &[String], idioma: &str) -> String {
    let [hecho, cambios, apoyos] = notas(c, citas);
    let comentario: String = c.texto.chars().take(3000).collect();
    format!("COMENTARIO: {comentario}\n\nQUÉ HICIERON: {hecho}\n\nCAMBIOS:\n{cambios}\n\nAPOYOS:\n{apoyos}\n\nEscribe la respuesta en {}.", if idioma == "en" { "inglés" } else { "español" })
}

/// Quita las frases con cifras que nadie anotó: el modelo no puede saberlas.
pub fn sin_inventos(texto: &str, c: &Comentario) -> (String, usize) {
    let f = fuentes(c);
    let f: Vec<&str> = f.iter().map(String::as_str).collect();
    let v = crate::texto::frases(texto);
    let buenas: Vec<&String> = v.iter().filter(|x| juez::cifras_ausentes(x, &f).is_empty() && !promete_lugar(x, &f)).collect();
    (buenas.iter().map(|x| x.as_str()).collect::<Vec<_>>().join(" "), v.len() - buenas.len())
}

/// «página 3», «line 120»: un lugar que la persona no ha dicho.
fn promete_lugar(f: &str, fuentes: &[&str]) -> bool {
    static RE: std::sync::OnceLock<regex::Regex> = std::sync::OnceLock::new();
    let re = RE.get_or_init(|| regex::Regex::new(r"(?i)\b(?:p[áa]g(?:ina)?s?\.?|l[íi]neas?|pages?|lines?|pp?\.)\s*(\d+)").expect("patrón"));
    let n: Vec<String> = re.captures_iter(f).map(|m| m[1].to_string()).collect();
    n.iter().any(|x| !fuentes.iter().any(|t| re.captures_iter(t).any(|m| m[1] == **x)))
}

/// Quita las frases que cuentan algo que nadie anotó: un cambio que no se hizo, un motivo, una promesa.
async fn sin_lo_no_anotado(ia: &crate::ia::Ia, texto: &str, c: &Comentario, citas: &[String]) -> Result<(String, usize), String> {
    let [hecho, cambios, apoyos] = notas(c, citas);
    let mut sabido = format!("COMENTARIO: {}\nNOTAS: {hecho}\n", c.texto.chars().take(1500).collect::<String>());
    if !c.cambios.is_empty() {
        sabido.push_str(&format!("CAMBIOS:\n{cambios}\n"));
    }
    if !c.apoyos.is_empty() {
        sabido.push_str(&format!("ARTÍCULOS QUE APOYAN LA RESPUESTA:\n{apoyos}\n"));
    }
    let (mut buenas, mut fuera) = (vec![], 0);
    for f in crate::texto::frases(texto) {
        let (dice, ventaja) = ia.elegir(ANOTADO, &format!("{sabido}FRASE: {f}"), "respuesta", &["sí", "no"]).await?;
        if ventaja.map_or(dice == "sí", |v| v > DUDA) { buenas.push(f) } else { fuera += 1 }
    }
    Ok((buenas.join(" "), fuera))
}

pub async fn borrador(ia: &crate::ia::Ia, c: &Comentario, citas: &[String], idioma: &str) -> Result<Borrador, String> {
    if !dice_algo(c) {
        return escueta(c, idioma).ok_or_else(|| "Elige qué hiciste.".to_string());
    }
    let forma = json!({"type": "object", "required": ["respuesta"], "properties": {"respuesta": {"type": "string"}}});
    let r = ia.json_con_forma(PROMPT, &peticion(c, citas, idioma), 320, forma).await?;
    let (t, con_cifras) = sin_inventos(r["respuesta"].as_str().unwrap_or("").trim(), c);
    let (texto, inventadas) = sin_lo_no_anotado(ia, &t, c, citas).await?;
    let quitadas = con_cifras + inventadas;
    match escueta(c, idioma) {
        Some(e) if texto.is_empty() => Ok(Borrador { quitadas, ..e }),
        _ if texto.is_empty() => Err("El modelo no pudo escribir una respuesta solo con lo que has anotado. Cuenta un poco más qué hiciste.".into()),
        _ => Ok(Borrador { texto, quitadas, escueto: false }),
    }
}
