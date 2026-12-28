//! Descubrir: a partir de unos artículos semilla, los que están cerca de ellos en la red de citas: lo que citan, quién los
//! cita, los que comparten referencias con ellos y los que se citan a su lado. Sin modelos de IA: todo sale de contar citas, y
//! cada sugerencia lleva sus números. Los datos son de OpenAlex, con las listas de Crossref de respaldo, y quedan guardados.
//! A internet solo salen identificadores (DOI, PMID y los de OpenAlex).
pub mod avisos;
pub mod buscar;
pub mod coleccion;
pub mod pedir;
pub mod puntuar;
pub mod red;
pub mod tablas;

use crate::formatos::Referencia;
use crate::literatura::{Ids, ObraFuente};
use serde::{Deserialize, Serialize};

/// Semillas que puede tener una colección: con más, las sugerencias ya no son de un tema y se agota el cupo de OpenAlex.
pub const MAX_SEMILLAS: usize = 100;

/// Una obra de la red de citas, con lo que hace falta para enseñarla y para compararla con las semillas.
#[derive(Clone, Debug, Default, Serialize, Deserialize)]
#[serde(default)]
pub struct Obra {
    #[serde(flatten)]
    pub referencia: Referencia,
    pub ids: Ids,
    pub citas: i64,
    pub abierto: bool,
    pub url: String,
    pub pdf_url: String,
    pub idioma: String,
    pub retractado: bool,
    pub preprint: bool,
    /// La clase que le da OpenAlex: article, review, book, dataset…
    pub clase: String,
    /// «W123» de OpenAlex, o «doi:10…» y «t:…» si solo se conoce por la lista de otra obra.
    #[serde(skip)]
    pub id: String,
    /// Lo que cita, con los mismos identificadores.
    #[serde(skip)]
    pub refs: Vec<String>,
}

impl From<ObraFuente> for Obra {
    fn from(o: ObraFuente) -> Obra {
        Obra { id: o.ids.openalex.clone(), referencia: o.referencia, ids: o.ids, citas: o.citas, abierto: o.abierto, url: o.url, pdf_url: o.pdf_url, idioma: o.idioma, retractado: o.retractado, preprint: o.preprint, clase: String::new(), refs: vec![] }
    }
}

#[cfg(test)]
mod pruebas;
