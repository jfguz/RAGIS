//! La carta de respuesta: cada comentario entero, qué se hizo, el texto nuevo y dónde está. Con la lista de lo que falta si
//! todavía no está lista.
use super::{cambios, Comentario, Ronda, ACCIONES};
use crate::tesis::informe;
use crate::word::{literal, Bloque, Bloque::*};
use rusqlite::Connection;
use std::collections::BTreeSet;

fn quien(revisor: &str, en: bool) -> String {
    match revisor.strip_prefix('R') {
        Some(n) if en => format!("Reviewer {n}"),
        Some(n) => format!("Revisor/a {n}"),
        None if en => "Editor".into(),
        None => "Comentarios editoriales".into(),
    }
}

/// El comentario, en cursiva y párrafo a párrafo.
fn cita(t: &str) -> String {
    t.split("\n\n").map(|p| format!("*{}*", literal(p.trim()))).collect::<Vec<_>>().join("\n")
}

pub fn carta(con: &Connection, r: &Ronda, v: &[Comentario]) -> rusqlite::Result<Vec<Bloque>> {
    let en = r.idioma == "en";
    let d = |es: &str, ing: &str| if en { ing.to_string() } else { es.to_string() };
    let mut b = vec![
        Titulo(1, d("Respuesta a los comentarios", "Response to the comments")),
        Parrafo(format!("**{}** {}", d("Manuscrito:", "Manuscript:"), literal(&r.titulo))),
        Parrafo(d(
            "Agradecemos los comentarios. Abajo va cada uno completo, en cursiva, seguido de nuestra respuesta y del texto que cambió.",
            "We thank the editor and the reviewers for their comments. Each comment appears below in full, in italics, followed by our response and the text that changed.",
        )),
    ];
    // con algo a medias no es la carta: es su borrador, y lo dice arriba del todo
    let faltan: Vec<String> = v.iter().filter(|c| !super::faltas(c, &r.despues).is_empty()).map(Comentario::clave).collect();
    if !faltan.is_empty() {
        b.insert(1, Parrafo(format!("**{}** {}", d("[BORRADOR. No la envíes todavía: falta terminar", "[DRAFT. Do not send it yet: still to be finished:"), literal(&format!("{}]", faltan.join(", "))))));
    }
    let mut docs = BTreeSet::new();
    let mut ultimo = "";
    for c in v {
        if c.revisor != ultimo {
            b.push(Titulo(1, quien(&c.revisor, en)));
            ultimo = &c.revisor;
        }
        b.push(Titulo(2, c.clave()));
        b.push(Cita(cita(&c.texto)));
        b.push(Parrafo(format!("**{}** {}", d("Respuesta:", "Response:"), if c.respuesta.trim().is_empty() { d("[Falta la respuesta]", "[Response missing]") } else { literal(c.respuesta.trim()) })));
        for x in &c.cambios {
            let donde = if x.apartado.is_empty() { String::new() } else { format!(" ({})", literal(&x.apartado)) };
            let (rotulo, texto) = if x.despues.is_empty() { (d("Texto quitado", "Text removed"), &x.antes) } else if x.antes.is_empty() { (d("Texto añadido", "Text added"), &x.despues) } else { (d("Texto nuevo", "Revised text"), &x.despues) };
            let no_esta = !r.despues.is_empty() && !cambios::sigue(x, &r.despues);
            let ojo = if !no_esta { String::new() } else if x.despues.is_empty() { d(" [OJO: este texto sigue en la versión nueva]", " [CHECK: this text is still in the revised version]") } else { d(" [OJO: este texto no está en la versión nueva]", " [CHECK: this text is not in the revised version]") };
            b.push(Parrafo(format!("**{rotulo}**{donde}**:**{ojo}")));
            b.push(Cita(literal(texto)));
        }
        let citas: Vec<String> = c
            .apoyos
            .iter()
            .filter_map(|a| {
                let o = crate::biblioteca::obtener(con, a.doc_id).ok()?;
                docs.insert(a.doc_id);
                let pagina = a.pagina.filter(|_| !a.frase.is_empty()).map(|p| format!(", p. {p}")).unwrap_or_default();
                Some(format!("{}{pagina}", crate::mapa::citas::cita(&o.autores, o.anio, &o.titulo)))
            })
            .collect();
        if !citas.is_empty() {
            b.push(Parrafo(format!("**{}** {}", d("Apoyo:", "Supporting sources:"), literal(&citas.join("; ")))));
        }
    }
    b.extend(informe::referencias(con, &docs)?);
    Ok(b)
}

/// La tabla de seguimiento: qué se hizo con cada comentario y qué falta.
pub fn tabla(r: &Ronda, v: &[Comentario]) -> Vec<Bloque> {
    let en = r.idioma == "en";
    let d = |es: &str, ing: &str| if en { ing.to_string() } else { es.to_string() };
    let hecho = |k: &str| ACCIONES.iter().find(|a| a.0 == k).map(|a| if en { accion_en(a.0) } else { a.1 }).unwrap_or("—").to_string();
    let filas = v.iter().map(|c| {
        let corto: String = c.texto.chars().take(220).collect();
        vec![
            c.clave(),
            literal(&if corto.len() < c.texto.len() { format!("{}…", corto.trim_end()) } else { corto }),
            hecho(&c.accion),
            literal(&c.cambios.iter().map(|x| x.apartado.clone()).collect::<BTreeSet<_>>().into_iter().filter(|x| !x.is_empty()).collect::<Vec<_>>().join("; ")),
            if super::faltas(c, &r.despues).is_empty() { d("Lista", "Ready") } else { d("Pendiente", "Pending") },
        ]
    });
    vec![
        Titulo(1, d("Seguimiento de los comentarios", "Comment tracker")),
        Tabla(std::iter::once(vec![d("N.º", "No."), d("Comentario", "Comment"), d("Qué se hizo", "Action"), d("Dónde", "Where"), d("Estado", "Status")]).chain(filas).collect()),
    ]
}

fn accion_en(k: &str) -> &'static str {
    match k {
        "texto" => "Text changed",
        "analisis" => "New analysis",
        "figura" => "Table or figure changed",
        "cita" => "References added",
        "suavizar" => "Claim softened",
        "parcial" => "Partly done",
        "aclarar" => "Already there: clarified",
        "no" => "We disagree",
        _ => "Outside this study",
    }
}
