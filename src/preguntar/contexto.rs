//! Los pasajes que se le dan al modelo para contestar, y el mensaje que los lleva.
use super::idioma;
use crate::biblioteca::Pasaje;
use crate::busqueda::{self, Encontrado};
use crate::estado::App;
use crate::juez::{self, Pieza};
use crate::texto;
use crate::util::Res;
use rusqlite::Connection;
use std::collections::HashSet;
use std::sync::Arc;

pub struct Contexto {
    pub fuentes: Vec<Encontrado>,
    /// De qué obra es cada pasaje.
    pub obras: Vec<String>,
    pub mensaje: String,
    pub aviso: Option<String>,
    pub idioma: &'static str,
    /// Mayor parecido entre la pregunta y un pasaje.
    pub parecido: Option<f32>,
}

impl Contexto {
    /// Los pasajes con su obra, como los quiere el juez.
    pub fn piezas(&self) -> Vec<Pieza<'_>> {
        self.fuentes.iter().zip(&self.obras).map(|(e, de)| Pieza { de, texto: &e.pasaje.texto }).collect()
    }
}

/// Busca los pasajes y arma el mensaje para el modelo. Si nada se parece lo bastante a la pregunta, `fuentes` queda
/// vacío y no hace falta llamar al modelo.
pub async fn preparar(app: &Arc<App>, pregunta: &str, docs: Option<Vec<i64>>) -> Res<Contexto> {
    let cfg = app.cfg();
    let acotada = docs.as_ref().is_some_and(|d| !d.is_empty());
    // con los documentos ya elegidos no hay por qué repartir los pasajes
    let por_doc = if docs.as_ref().is_some_and(|d| (1..=2).contains(&d.len())) { 20 } else { 3 };
    let r = busqueda::buscar(app, pregunta, cfg.pasajes_contexto.clamp(2, 20), docs, por_doc).await?;
    let ajena = !acotada && r.parecido.is_some_and(|p| p < cfg.parecido_ajeno) && !r.encontrados.iter().any(|e| e.por_palabras.is_some());
    let mut v = if ajena { vec![] } else { r.encontrados };
    let q = pregunta.to_string();
    if !v.is_empty() {
        let hay: Vec<i64> = v.iter().map(|e| e.pasaje.id).collect();
        let de_al_lado = app.bd(move |c| Ok(vecinos(c, &hay, &q)?)).await?;
        // detrás del suyo, para que se lean seguidos
        for (junto, p) in de_al_lado {
            let i = v.iter().position(|e| e.pasaje.id == junto).map_or(v.len(), |i| i + usize::from(p.id > junto));
            v.insert(i, Encontrado { pasaje: p, puntuacion: 0.0, por_palabras: None, por_significado: None, fragmento: String::new() });
        }
    }
    Ok(armar(pregunta, v, r.aviso, r.parecido))
}

/// Cuántos párrafos de al lado entran.
const VECINOS: usize = 3;
/// Hasta cuántos párrafos de distancia se busca el dato.
const CERCA: i64 = 2;

/// Los párrafos de al lado que hacen falta para leer bien lo encontrado: el siguiente, si el encontrado se corta a media frase (el resto
/// quedó en otra página), y el de antes o el de después, si se pide un dato (un alfa, una correlación, cuántos…) y traen uno de esos.
fn vecinos(con: &Connection, hay: &[i64], pregunta: &str) -> rusqlite::Result<Vec<(i64, Pasaje)>> {
    let raices = |t: &str| -> HashSet<String> { texto::terminos(t).iter().map(|x| x.chars().take(5).collect()).collect() };
    let suyas = raices(pregunta);
    let clase = super::dato::clase_de_cifra(pregunta);
    let mut v: Vec<(usize, i64, Pasaje)> = vec![];
    for (puesto, &id) in hay.iter().enumerate() {
        let (doc, orden): (i64, i64) = con.query_row("SELECT doc_id, orden FROM pasajes WHERE id=?", [id], |r| Ok((r.get(0)?, r.get(1)?)))?;
        let cerca: Vec<(i64, i64)> =
            con.prepare_cached("SELECT id, orden FROM pasajes WHERE doc_id=? AND orden BETWEEN ? AND ? AND id<>? ORDER BY abs(orden - ?)")?.query_map([doc, orden - CERCA, orden + CERCA, id, orden], |r| Ok((r.get(0)?, r.get(1)?)))?.collect::<Result<_, _>>()?;
        let este = crate::biblioteca::pasajes_por_id(con, &[id])?;
        let cortado = este.first().is_some_and(|p| se_corta(&p.texto));
        for (suyo, su_orden) in cerca {
            if hay.contains(&suyo) || v.iter().any(|x| x.2.id == suyo) {
                continue;
            }
            let Some(p) = crate::biblioteca::pasajes_por_id(con, &[suyo])?.pop() else { continue };
            let sigue = cortado && su_orden == orden + 1;
            let comunes = raices(&p.texto).intersection(&suyas).count();
            let trae = clase.is_some_and(|c| comunes > 0 && c.is_match(&p.texto));
            if sigue || trae {
                // primero lo cortado; luego, lo que más se parezca y esté más arriba
                v.push((if sigue { 0 } else { 100 + puesto - 2 * comunes.min(8) }, id, p));
            }
        }
    }
    v.sort_by_key(|x| x.0);
    v.truncate(VECINOS);
    Ok(v.into_iter().map(|x| (x.1, x.2)).collect())
}

/// ¿Se queda el texto a media frase? Las tablas y los títulos sueltos no cuentan.
fn se_corta(t: &str) -> bool {
    let t = t.trim_end();
    !t.contains("|---") && t.chars().count() > 60 && t.chars().last().is_some_and(|c| c.is_alphabetic() || c == ',' || c == '-')
}

/// Los pasajes donde el artículo resume lo suyo: el resumen y las conclusiones; si no los hay, el primero.
pub(super) fn su_resumen(con: &Connection, doc: i64) -> rusqlite::Result<Vec<Pasaje>> {
    let ids: Vec<i64> = con
        .prepare("SELECT id FROM pasajes WHERE doc_id=? AND seccion IN ('Resumen','Conclusiones') ORDER BY seccion='Conclusiones', orden LIMIT 2")?
        .query_map([doc], |r| r.get(0))?
        .collect::<Result<_, _>>()?;
    let ids = if ids.is_empty() { con.prepare("SELECT id FROM pasajes WHERE doc_id=? ORDER BY orden LIMIT 1")?.query_map([doc], |r| r.get(0))?.collect::<Result<_, _>>()? } else { ids };
    crate::biblioteca::pasajes_por_id(con, &ids)
}

/// El mensaje para el modelo con estos pasajes.
pub fn armar(pregunta: &str, fuentes: Vec<Encontrado>, aviso: Option<String>, parecido: Option<f32>) -> Contexto {
    let mut m = String::from("Pasajes de la biblioteca:\n\n");
    for (i, e) in fuentes.iter().enumerate() {
        let p = &e.pasaje;
        let autor = p.autores.split([';', ',']).next().unwrap_or("").trim();
        let mut ref_ = format!("[{}] {}", i + 1, p.titulo);
        if !autor.is_empty() || p.anio.is_some() {
            ref_.push_str(&format!(" ({}{})", autor, p.anio.map(|a| format!(", {a}")).unwrap_or_default()));
        }
        if let Some(pg) = p.pagina {
            ref_.push_str(&format!(", p. {pg}"));
        }
        m.push_str(&format!("{ref_}\n{}\n\n", p.texto));
    }
    m.push_str(&format!("Pregunta: {pregunta}"));
    let i = idioma(pregunta);
    if i == "en" {
        m.push_str("\n(Answer in English.)");
    }
    // si un artículo lleva órdenes para una IA, no se le pasan (`ia.rs`) y se dice cuál es: también importa para citarlo
    let ordena = fuentes.iter().find_map(|e| Some((&e.pasaje.titulo, texto::ordenes::quitar(&e.pasaje.texto).1.into_iter().next()?)));
    let aviso = match ordena {
        Some((de, frase)) => Some(aviso.into_iter().chain([format!("«{de}» lleva un texto escrito para una IA («{frase}»). No se le ha hecho caso.")]).collect::<Vec<_>>().join(" · ")),
        None => aviso,
    };
    let obras = fuentes.iter().map(|e| juez::obra(&e.pasaje.titulo, &e.pasaje.autores, e.pasaje.anio)).collect();
    Contexto { fuentes, obras, mensaje: m, aviso, idioma: i, parecido }
}

pub fn sin_pasajes(idioma: &str) -> &'static str {
    match idioma {
        "en" => "This is not in your library: no passage is close enough to the question. Try other words, or add documents on the topic.",
        "pt" => "Isto não está na sua biblioteca: nenhum trecho se parece o bastante com a pergunta. Tente outras palavras ou adicione documentos sobre o tema.",
        _ => "Esto no está en tu biblioteca: ningún pasaje se parece lo bastante a la pregunta. Prueba con otras palabras o añade documentos sobre el tema.",
    }
}

#[cfg(test)]
mod pruebas {
    use super::*;

    #[test]
    fn el_parrafo_de_al_lado_que_hace_falta() {
        let c = crate::db::de_prueba("vecinos");
        c.execute_batch(
            "INSERT INTO documentos(id,titulo,tipo,creado,modificado) VALUES (1,'A','pdf',0,0),(2,'B','pdf',0,0);
             INSERT INTO pasajes(id,doc_id,orden,pagina,seccion,texto) VALUES
             (1,1,0,3,'','El propósito en la vida se midió con tres ítems de la escala de Ryff (α = .35).'),
             (2,1,1,3,'','En la segunda ola el propósito se midió con la escala de siete ítems (α = .69).'),
             (3,1,2,3,'','El afecto negativo se preguntó por teléfono durante ocho días seguidos.'),
             (4,1,3,4,'','Se calcularon las correlaciones entre la ideación y el sentido de la vida, y encontramos una relación positiva y'),
             (5,1,4,5,'','significativa con los síntomas depresivos (r = .28) y negativa con el sentido.'),
             (6,2,0,1,'','Otra obra cualquiera.');",
        )
        .unwrap();
        let v = |hay: &[i64], q: &str| vecinos(&c, hay, q).unwrap().into_iter().map(|(junto, p)| (junto, p.id)).collect::<Vec<_>>();
        // se pide una cifra: el de antes trata de lo mismo y la trae
        assert_eq!(v(&[2], "¿Qué fiabilidad tuvo la medida de propósito en cada ola?"), [(2, 1)]);
        // no se pide ninguna: no se añade nada
        assert!(v(&[2], "¿Por qué el propósito protege la salud?").is_empty());
        // se corta a media frase: el resto está en la página siguiente, se pida lo que se pida
        assert_eq!(v(&[4], "¿Con qué se asoció la ideación?"), [(4, 5)]);
        // lo que ya estaba no se repite, y no se sale de la obra
        assert!(v(&[4, 5], "¿Con qué se asoció la ideación?").is_empty());
        assert!(v(&[6], "¿Cuántos participantes hubo?").is_empty());
    }
}
