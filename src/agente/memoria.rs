//! Lo que el agente recuerda mientras trabaja: qué buscó, con qué, qué encontró y si sirvió. Se guarda con la respuesta y se ve
//! en pantalla. Los pasajes ya leídos no se vuelven a leer.
use crate::busqueda::Encontrado;
use serde::Serialize;

/// Un artículo del que se leyó algo en un paso.
#[derive(Serialize, Debug, Clone, Default, PartialEq)]
pub struct Leido {
    pub doc_id: i64,
    pub cita: String,
    pub titulo: String,
    pub paginas: Vec<i64>,
}

/// De qué artículos son estos pasajes, en su orden, con sus páginas.
pub fn de_que(v: &[Encontrado]) -> Vec<Leido> {
    let mut sal: Vec<Leido> = vec![];
    for p in v.iter().map(|e| &e.pasaje) {
        let i = sal.iter().position(|x| x.doc_id == p.doc_id).unwrap_or_else(|| {
            sal.push(Leido { doc_id: p.doc_id, cita: crate::mapa::citas::cita(&p.autores, p.anio, &p.titulo), titulo: p.titulo.clone(), paginas: vec![] });
            sal.len() - 1
        });
        let paginas = &mut sal[i].paginas;
        if let Some(n) = p.pagina.filter(|n| !paginas.contains(n)) {
            paginas.push(n);
            paginas.sort_unstable();
        }
    }
    sal
}

#[derive(Serialize, Debug, Clone, Default, PartialEq)]
pub struct Paso {
    /// De qué parte de la pregunta (desde 0).
    pub parte: usize,
    /// Las otras partes que se preguntaron a la vez.
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub juntas: Vec<usize>,
    pub vuelta: usize,
    /// biblioteca | nombres | otras_palabras | articulo | matriz | analisis | literatura
    pub herramienta: &'static str,
    /// Lo que se buscó.
    pub busca: Vec<String>,
    /// Pasajes (o fichas) que trajo y que no se habían leído.
    pub encontrados: usize,
    /// Los artículos de esos pasajes.
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub leidos: Vec<Leido>,
    /// ¿Contestó con esto?
    pub sirvio: bool,
    /// Lo que tardó, de buscar a comprobar.
    pub segundos: f64,
}

/// Lo que no sale de leer pasajes: un recuento de una matriz, un resultado ya calculado o una obra de fuera. Va aparte de la
/// respuesta, con su sitio.
#[derive(Serialize, Debug, Clone, PartialEq)]
pub struct Hallazgo {
    pub herramienta: &'static str,
    pub parte: usize,
    /// En la interfaz se traduce: «{casan} de {total}…».
    pub datos: serde_json::Value,
    /// A dónde lleva («#matriz/3»).
    pub enlace: String,
}

#[derive(Serialize, Debug, Clone, Default)]
pub struct Resuelta {
    pub pregunta: String,
    pub contestada: bool,
    /// ¿Se terminó de buscar y de comprobar? Si no, no se puede decir que no esté.
    pub buscada: bool,
}

#[derive(Serialize, Debug, Default)]
pub struct Memoria {
    pub plan: Vec<Resuelta>,
    pub pasos: Vec<Paso>,
    pub hallazgos: Vec<Hallazgo>,
}

impl Memoria {
    /// ¿Hizo algo más que buscar una vez y contestar? Si no, no hay nada que contar.
    pub fn hay_que_contar(&self) -> bool {
        self.plan.len() > 1 || self.pasos.len() > 1 || self.pasos.iter().any(|p| p.herramienta == "uno_a_uno") || !self.hallazgos.is_empty()
    }
}
