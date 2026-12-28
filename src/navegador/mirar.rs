//! Antes de guardar: qué obra es la de la página, qué dice de ella el registro y si ya está en la biblioteca. No guarda nada.
use super::obra::{self, Vista};
use crate::biblioteca::Lote;
use crate::estado::App;
use crate::formatos::Referencia;
use crate::literatura::{ficha, fusion, proponer, verificar, EstadoDoi, Ids};
use crate::texto;
use serde_json::{json, Value};
use std::sync::Arc;

/// El título, quién firma y el año, como los escribe el registro: para ponerlos al lado de lo que dice la página.
fn en_breve(r: &Referencia) -> Value {
    json!({"titulo": r.titulo, "autores": r.autores, "anio": r.anio, "revista": r.revista, "doi": r.doi})
}

fn primer_apellido(r: &Referencia) -> String {
    fusion::norm_titulo(r.autores.split([';', ',']).next().unwrap_or(""))
}

/// ¿La misma obra, aunque el registro escriba el título en otro idioma? Mismo primer autor y mismo año, y el DOI lo da la
/// propia página.
fn traducida(mia: &Referencia, oficial: &Referencia) -> bool {
    let (a, b) = (primer_apellido(mia), primer_apellido(oficial));
    let anios = matches!((mia.anio, oficial.anio), (Some(x), Some(y)) if (x - y).abs() <= 1);
    anios && !a.is_empty() && !b.is_empty() && (a.contains(&b) || b.contains(&a))
}

/// Una obra: la referencia que se propone guardar y lo que conviene saber de ella.
pub async fn una(app: &Arc<App>, v: &Vista) -> Value {
    let mut r = v.referencia();
    let ids = v.ids();
    let mut estado = if r.doi.is_empty() { EstadoDoi::SinDoi } else { EstadoDoi::SinComprobar };
    let (mut registro, mut propuesta, mut aviso) = (Value::Null, Value::Null, "");
    let (mut retractado, mut abierta, mut sin_respuesta) = (false, false, app.fuentes.sin_red());
    let mut consultar = ids.clone();
    if v.tipo != "book" {
        consultar.isbn.clear(); // el ISBN de un capítulo es el de su libro
    }
    if ficha::identificador(&consultar).is_some() && !sin_respuesta {
        match crate::web::obras::pedir_ficha(app, &consultar).await {
            Ok(f) => {
                let o = &f.referencia;
                let (mut e, diferencias, _) = verificar::comparar(&r, o);
                if r.titulo.is_empty() {
                    e = EstadoDoi::Verificado;
                }
                if e == EstadoDoi::Discrepante && v.doi_de != "texto" && traducida(&r, o) {
                    e = EstadoDoi::Verificado;
                }
                if e == EstadoDoi::Discrepante && v.doi_de == "texto" {
                    // el DOI que se vio escrito en la página era de otra obra: el de una cita, el de la portada…
                    r = Vista { doi: String::new(), ..v.clone() }.referencia();
                    estado = EstadoDoi::SinDoi;
                } else {
                    if e == EstadoDoi::Discrepante {
                        aviso = "otra_obra";
                    } else {
                        r = obra::completar(&r, o);
                    }
                    if e == EstadoDoi::Discrepante || (!diferencias.is_empty() && !v.titulo.is_empty()) {
                        registro = en_breve(o);
                    }
                    // que un DOI existe solo lo puede decir quien lo registra
                    let lo_dice = f.fuentes.iter().any(|x| x == "Crossref" || x == "DataCite");
                    estado = if r.doi.is_empty() { EstadoDoi::SinDoi } else if lo_dice { e } else { EstadoDoi::SinComprobar };
                    (retractado, abierta) = (f.retractado, f.abierto || !f.pdfs.is_empty());
                }
            }
            Err(e) => sin_respuesta = !e.1.contains(ficha::SIN_BASE),
        }
    }
    if estado == EstadoDoi::SinComprobar && !app.fuentes.sin_red() {
        estado = match verificar::existen(&app.fuentes, std::slice::from_ref(&r.doi)).await.remove(&r.doi) {
            Some(Ok(verificar::Existe::Si(_))) => EstadoDoi::SinMetadatos,
            Some(Ok(verificar::Existe::No)) => EstadoDoi::NoExiste,
            _ => { sin_respuesta = true; EstadoDoi::SinComprobar }
        };
    }
    if estado == EstadoDoi::SinDoi && !r.titulo.is_empty() && !app.fuentes.sin_red() && r.tipo == "article" {
        if let Some(a) = r.anio {
            let linea = format!("{} ({a}). {}. {}", r.autores, r.titulo, r.revista);
            if let Ok(Some(p)) = proponer::proponer_doi(&app.fuentes, &app.cred(), &linea, &r.titulo, a).await {
                // si coincide todo se pone, dicho; si no, se propone
                propuesta = json!({"doi": texto::limpiar_doi(&p.doi), "seguro": p.aviso.is_empty(), "obra": en_breve(&p.obra)});
            }
        }
    }
    let r2 = r.clone();
    let ya = app.bd(move |c| Lote::leer(c)?.misma(c, &r2)).await.ok().flatten().map(|x| x.0);
    json!({"referencia": r, "ids": Ids { doi: r.doi.clone(), ..ids }, "doi_estado": estado, "aviso": aviso, "registro": registro, "propuesta": propuesta, "retractado": retractado, "abierta": abierta, "ya_esta": ya, "sin_respuesta": sin_respuesta, "apa": crate::formatos::apa(&r).0})
}
