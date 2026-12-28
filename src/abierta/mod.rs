//! Preguntar a la literatura abierta: una pregunta se contesta con tu biblioteca y, aparte, con lo que dicen los resúmenes de las
//! bases públicas. Nada sale sin que se vea y se acepte; de cada estudio se dice si se leyó su resumen o su texto abierto.
pub mod balance;
pub mod consulta;
pub mod leer;
pub mod matriz;
pub mod redactar;
pub mod revisar;
pub mod salida;
pub mod tablas;
pub mod texto;

use crate::estado::App;
use crate::literatura::{ObraFusionada, Peticion};
use crate::proyecto::Proyecto;
use serde::Serialize;

pub const TAREA: &str = "Leer estudios de las bases abiertas para una pregunta";

/// Un estudio de la literatura abierta y lo que se sacó de él.
#[derive(Debug, Clone, Default, Serialize)]
pub struct Estudio {
    /// Su número en la lista, el mismo que en las citas [n].
    pub n: usize,
    #[serde(flatten)]
    pub obra: ObraFusionada,
    /// resumen | texto_abierto
    pub leido: String,
    /// apoya | no_apoya | mixto | no_responde (en las preguntas que no son de sí o no: responde | no_responde)
    pub postura: String,
    /// La frase del texto en que se basa, tal cual.
    pub frase: String,
    pub diseno: String,
    pub revision: bool,
    /// A cuántos se estudió, tal como lo escribe el texto.
    pub muestra: String,
    /// Es el mismo estudio que otro de la lista: no se cuenta dos veces.
    pub igual_que: Option<usize>,
    /// Lo que se leyó. No va en la respuesta: el resumen ya va con la obra.
    #[serde(skip)]
    pub texto: String,
}

/// Por qué la pregunta no puede salir de este equipo. `None`: puede.
pub fn cerrada(p: &Proyecto, sin_red: bool) -> Option<&'static str> {
    if sin_red {
        Some("Está puesto el modo sin red: solo se pregunta a tu biblioteca. Se quita en «Ajustes».")
    } else if p.datos == "identificables" && !p.externos {
        Some("El proyecto tiene datos identificables de participantes: solo se usan tu biblioteca y el modelo de este equipo. Si está autorizado, se cambia en «Proyecto».")
    } else {
        None
    }
}

/// Los más parecidos a la pregunta, por su significado, entre los que traen un resumen. El orden de las bases premia las citas;
/// aquí importa que el estudio responda.
pub async fn elegir(app: &App, pregunta: &str, afirmacion: &str, obras: Vec<ObraFusionada>, cuantos: usize) -> Vec<ObraFusionada> {
    let mut v: Vec<ObraFusionada> = obras.into_iter().filter(|o| o.referencia.resumen.chars().count() >= texto::MINIMO).take(PARECIDO).collect();
    let mut textos = vec![format!("{pregunta} {afirmacion}").trim().to_string()];
    textos.extend(v.iter().map(|o| format!("{}. {}", o.referencia.titulo, o.referencia.resumen.chars().take(700).collect::<String>())));
    let mut puntos = vec![];
    for trozo in textos.chunks(16) {
        match app.ia("").vectores(trozo).await {
            Ok(x) => puntos.extend(x),
            Err(_) => break, // sin vectores vale el orden de las bases
        }
    }
    if puntos.len() == textos.len() {
        let coseno = |a: &[f32], b: &[f32]| {
            let (p, x, y) = a.iter().zip(b).fold((0f32, 0f32, 0f32), |(p, x, y), (i, j)| (p + i * j, x + i * i, y + j * j));
            p / (x.sqrt() * y.sqrt()).max(1e-6)
        };
        let mut con: Vec<(f32, ObraFusionada)> = v.into_iter().zip(&puntos[1..]).map(|(o, x)| (coseno(&puntos[0], x), o)).collect();
        con.sort_by(|a, b| b.0.total_cmp(&a.0));
        v = con.into_iter().map(|(_, o)| o).collect();
    }
    v.truncate(cuantos);
    v
}

/// De cuántos se compara el parecido con la pregunta: los primeros de la lista de las bases.
const PARECIDO: usize = 96;

/// Las bases y la consulta exacta que recibiría cada una, sin enviar nada.
pub async fn previstas(app: &App, p: &Peticion, en: &str) -> Result<Vec<crate::literatura::http::Prevista>, String> {
    use futures_util::FutureExt;
    let f = app.fuentes.en_ensayo()?;
    let cred = app.cred();
    let en = en.trim().to_string();
    let tr: Option<crate::literatura::Traduccion> = (!en.is_empty()).then(|| async move { Some(en) }.boxed().shared());
    futures_util::future::join_all(p.fuentes.iter().map(|&fu| crate::literatura::motor::consultar(&f, &cred, p, fu, tr.as_ref()))).await;
    let mut v = f.previstas();
    // las regionales se piden a OpenAlex, pero son bases distintas para quien pregunta
    v.dedup();
    Ok(v)
}

#[cfg(test)]
mod pruebas {
    use super::*;

    #[test]
    fn con_datos_de_participantes_o_sin_red_no_sale_nada() {
        let p = |datos: &str, externos: bool| Proyecto { datos: datos.into(), externos, ..Default::default() };
        assert!(cerrada(&p("identificables", false), false).is_some());
        assert!(cerrada(&p("identificables", true), false).is_none(), "autorizado");
        assert!(cerrada(&p("ninguno", false), false).is_none() && cerrada(&p("", false), false).is_none());
        assert!(cerrada(&p("ninguno", false), true).is_some());
    }
}
