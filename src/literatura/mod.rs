//! Literatura mundial: búsqueda a la vez en varias bases reales (OpenAlex, Crossref, PubMed, Europe PMC, DOAJ, arXiv,
//! y, para comprobar DOI, DataCite), fusión sin repetidos, comprobación de DOI y avisos de retractación.
//! No se envía ningún dato personal: solo la consulta, los DOI y, si el usuario los pone, su clave y su correo
//! (y solo a la base que los pide).
pub mod abierto;
pub mod acceso;
pub mod arxiv;
pub mod cache;
pub mod consulta;
pub mod crossref;
pub mod datacite;
pub mod doaj;
pub mod europepmc;
pub mod ficha;
pub mod fusion;
pub mod http;
pub mod motor;
pub mod openalex;
pub mod openlibrary;
pub mod proponer;
pub mod pubmed;
pub mod regional;
pub mod salida;
pub mod scopus;
pub mod sondeo;
pub mod unpaywall;
pub mod verificar;
pub mod wos;
pub mod xml;

pub use abierto::{descargar_pdf, pdfs_abiertos};
pub use motor::{buscar, buscar_en_todas, consultar, Con, Salida, Traduccion};

use crate::formatos::{invertir_nombre, Referencia};
use crate::texto;
use serde::{Deserialize, Serialize};
use serde_json::Value;
use std::time::Duration;

mod por_doi;
pub use por_doi::*;

/// Cada base que RAGIS sabe consultar.
#[derive(Serialize, Deserialize, Clone, Copy, PartialEq, Eq, Hash, Debug, PartialOrd, Ord)]
#[serde(rename_all = "lowercase")]
pub enum Fuente {
    OpenAlex,
    Crossref,
    PubMed,
    EuropePmc,
    Doaj,
    Arxiv,
    /// Las latinoamericanas, a través de OpenAlex (ver `regional`).
    Scielo,
    Redalyc,
    SaludRegional,
    /// Con la clave de cada persona (la da su institución).
    Scopus,
    Wos,
    /// Auxiliares (no se eligen para buscar): metadatos de DOI, PDF abiertos y comprobación de DOI.
    DataCite,
    Unpaywall,
    DoiOrg,
    OpenLibrary,
}

impl Fuente {
    pub const TODAS: [Fuente; 11] =
        [Fuente::OpenAlex, Fuente::Crossref, Fuente::PubMed, Fuente::EuropePmc, Fuente::Doaj, Fuente::Arxiv, Fuente::Scielo, Fuente::Redalyc, Fuente::SaludRegional, Fuente::Scopus, Fuente::Wos];

    pub fn id(&self) -> &'static str {
        match self {
            Fuente::OpenAlex => "openalex",
            Fuente::Crossref => "crossref",
            Fuente::PubMed => "pubmed",
            Fuente::EuropePmc => "europepmc",
            Fuente::Doaj => "doaj",
            Fuente::Arxiv => "arxiv",
            Fuente::Scielo => "scielo",
            Fuente::Redalyc => "redalyc",
            Fuente::SaludRegional => "saludregional",
            Fuente::Scopus => "scopus",
            Fuente::Wos => "wos",
            Fuente::DataCite => "datacite",
            Fuente::Unpaywall => "unpaywall",
            Fuente::DoiOrg => "doiorg",
            Fuente::OpenLibrary => "openlibrary",
        }
    }
    pub fn nombre(&self) -> &'static str {
        match self {
            Fuente::OpenAlex => "OpenAlex",
            Fuente::Crossref => "Crossref",
            Fuente::PubMed => "PubMed",
            Fuente::EuropePmc => "Europe PMC",
            Fuente::Doaj => "DOAJ",
            Fuente::Arxiv => "arXiv",
            Fuente::Scielo => "SciELO (por OpenAlex)",
            Fuente::Redalyc => "Redalyc (por OpenAlex)",
            Fuente::SaludRegional => "Salud, América Latina (por OpenAlex)",
            Fuente::Scopus => "Scopus",
            Fuente::Wos => "Web of Science",
            Fuente::DataCite => "DataCite",
            Fuente::Unpaywall => "Unpaywall",
            Fuente::DoiOrg => "doi.org",
            Fuente::OpenLibrary => "Open Library",
        }
    }
    pub fn sigla(&self) -> &'static str {
        match self {
            Fuente::OpenAlex => "OA",
            Fuente::Crossref => "CR",
            Fuente::PubMed => "PM",
            Fuente::EuropePmc => "EP",
            Fuente::Doaj => "DJ",
            Fuente::Arxiv => "AX",
            Fuente::Scielo => "SE",
            Fuente::Redalyc => "RE",
            Fuente::SaludRegional => "SL",
            Fuente::Scopus => "SC",
            Fuente::Wos => "WS",
            Fuente::DataCite => "DC",
            Fuente::Unpaywall => "UP",
            Fuente::DoiOrg => "DO",
            Fuente::OpenLibrary => "OL",
        }
    }
    pub fn desde_id(s: &str) -> Option<Fuente> {
        Fuente::TODAS.into_iter().find(|f| f.id() == s.trim().to_lowercase())
    }
    /// ¿Se consulta si el usuario no ha elegido otra cosa?
    pub fn por_defecto(&self) -> bool {
        matches!(self, Fuente::OpenAlex | Fuente::Crossref | Fuente::PubMed)
    }
    /// Se consulta con OpenAlex: gasta de su mismo cupo.
    pub fn por_openalex(&self) -> bool {
        matches!(self, Fuente::OpenAlex | Fuente::Scielo | Fuente::Redalyc | Fuente::SaludRegional)
    }
    /// Solo responde a quien tiene clave.
    pub fn necesita_clave(&self) -> bool {
        matches!(self, Fuente::Scopus | Fuente::Wos)
    }
    /// Indexa en inglés: con la búsqueda en español no encuentra casi nada.
    pub fn en_ingles(&self) -> bool {
        matches!(self, Fuente::PubMed | Fuente::EuropePmc | Fuente::Arxiv | Fuente::Scopus | Fuente::Wos)
    }
    /// Tiempo máximo de cada petición (Europe PMC es más lenta).
    pub fn tiempo(&self) -> Duration {
        Duration::from_secs(if *self == Fuente::EuropePmc { 30 } else { 20 })
    }
    /// Separación mínima entre peticiones (ms), según lo que pide cada servicio.
    pub fn intervalo_ms(&self) -> u64 {
        match self {
            Fuente::OpenAlex | Fuente::Scielo | Fuente::Redalyc | Fuente::SaludRegional => 125,
            Fuente::Crossref => 350,
            Fuente::PubMed => 340,
            Fuente::EuropePmc => 200,
            Fuente::Doaj => 500,
            Fuente::Arxiv => 3000,
            Fuente::Scopus => 125,
            Fuente::Wos => 1000,
            Fuente::DataCite => 200,
            Fuente::Unpaywall => 200,
            Fuente::DoiOrg => 200,
            Fuente::OpenLibrary => 1000,
        }
    }
}

/// Claves y correo del usuario (de Ajustes). Vacío = no se usa.
#[derive(Clone, Default, Debug)]
pub struct Cred {
    pub openalex_clave: String,
    pub ncbi_clave: String,
    pub scopus_clave: String,
    /// «Insttoken»: lo da Elsevier a la institución para usar la clave fuera de su red.
    pub scopus_institucion: String,
    pub wos_clave: String,
    pub correo: String,
}

impl Cred {
    /// ¿Tiene lo que pide esa base?
    pub fn vale(&self, f: Fuente) -> bool {
        match f {
            Fuente::Scopus => !self.scopus_clave.is_empty(),
            Fuente::Wos => !self.wos_clave.is_empty(),
            _ => true,
        }
    }
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Orden {
    Mejores,
    Relevancia,
    Citas,
    Recientes,
}

impl Orden {
    pub fn desde(s: &str) -> Orden {
        match s {
            "relevancia" => Orden::Relevancia,
            "citas" => Orden::Citas,
            "recientes" => Orden::Recientes,
            _ => Orden::Mejores,
        }
    }
}

#[derive(Clone, Debug)]
pub struct Peticion {
    pub q: String,
    pub fuentes: Vec<Fuente>,
    pub desde: Option<i64>,
    pub hasta: Option<i64>,
    pub abierto: bool,
    pub idiomas: Vec<String>,
    /// Códigos de país («UY»): de quien firma o de la revista, según lo que sepa cada base.
    pub paises: Vec<String>,
    /// Buscar además en inglés en las bases generales (OpenAlex, DOAJ), con la traducción.
    pub dos_idiomas: bool,
    /// "" | article | review
    pub tipo: String,
    pub preprints: bool,
    pub orden: Orden,
    pub por_fuente: usize,
    pub pagina: u32,
    /// No leer ni guardar la caché (comprobaciones en vivo).
    pub sin_cache: bool,
    /// Esperar a todas las bases (para evaluar): sin el plazo de gracia.
    pub sin_gracia: bool,
}

impl Default for Peticion {
    fn default() -> Self {
        Peticion { q: String::new(), fuentes: vec![], desde: None, hasta: None, abierto: false, idiomas: vec![], paises: vec![], dos_idiomas: false, tipo: String::new(), preprints: false, orden: Orden::Mejores, por_fuente: 25, pagina: 1, sin_cache: false, sin_gracia: false }
    }
}

#[derive(Serialize, Deserialize, Clone, Default, Debug, PartialEq)]
#[serde(default)]
pub struct Ids {
    pub doi: String,
    pub pmid: String,
    pub pmcid: String,
    pub arxiv: String,
    pub openalex: String,
    #[serde(skip_serializing_if = "String::is_empty")]
    pub isbn: String,
}

#[derive(Serialize, Deserialize, Clone, Default, Debug, PartialEq)]
#[serde(default)]
pub struct AvisoEditorial {
    /// retraction | correction | expression_of_concern | withdrawal
    pub tipo: String,
    pub doi_aviso: String,
    pub fecha: String,
    pub fuente: String,
}

/// A una misma base se le pueden pedir varias listas: cada una cuenta por separado al ordenar.
#[derive(Serialize, Clone, Copy, PartialEq, Eq, Debug, Hash, PartialOrd, Ord)]
#[serde(rename_all = "lowercase")]
pub enum Lista {
    Relevancia,
    Citas,
    /// En el idioma de la búsqueda (español o portugués), por citas.
    Idioma,
    /// La búsqueda traducida al inglés.
    Ingles,
    /// En revistas del país pedido.
    Pais,
}

/// Una obra tal como la entrega una sola base.
#[derive(Clone, Debug)]
pub struct ObraFuente {
    pub referencia: Referencia,
    pub ids: Ids,
    pub fuente: Fuente,
    /// Puesto en la lista de esa base (1 = primero).
    pub puesto: u32,
    /// De cuál de las listas pedidas a esa base viene (por relevancia, por citas, en español…).
    pub lista: Lista,
    pub citas: i64,
    pub abierto: bool,
    pub url: String,
    pub pdf_url: String,
    pub idioma: String,
    pub retractado: bool,
    pub avisos: Vec<AvisoEditorial>,
    pub preprint: bool,
}

impl ObraFuente {
    pub fn nueva(fuente: Fuente, referencia: Referencia) -> ObraFuente {
        ObraFuente {
            ids: Ids { doi: referencia.doi.clone(), ..Default::default() },
            referencia,
            fuente,
            puesto: 0,
            lista: Lista::Relevancia,
            citas: 0,
            abierto: false,
            url: String::new(),
            pdf_url: String::new(),
            idioma: String::new(),
            retractado: false,
            avisos: vec![],
            preprint: false,
        }
    }
}

#[derive(Serialize, Clone, Debug)]
pub struct EstadoFuente {
    pub fuente: Fuente,
    pub nombre: &'static str,
    /// ok | error | limitada | sin_clave | desactivada
    pub estado: String,
    pub total: u64,
    pub recibidos: usize,
    pub ms: u64,
    pub mensaje: String,
    /// Cómo entendió la base la consulta (PubMed la traduce a términos MeSH).
    pub consulta_traducida: String,
    /// La cadena exacta que se envió (sin claves ni correo), para el registro de la estrategia.
    pub consulta_enviada: String,
    pub desde_cache: bool,
}

impl EstadoFuente {
    pub fn nuevo(f: Fuente) -> EstadoFuente {
        EstadoFuente { fuente: f, nombre: f.nombre(), estado: "ok".into(), total: 0, recibidos: 0, ms: 0, mensaje: String::new(), consulta_traducida: String::new(), consulta_enviada: String::new(), desde_cache: false }
    }
}

/// Resultado de consultar una base.
pub struct ResFuente {
    pub estado: EstadoFuente,
    pub obras: Vec<ObraFuente>,
}

#[derive(Serialize, Clone, Copy, PartialEq, Eq, Debug, Default)]
#[serde(rename_all = "snake_case")]
pub enum EstadoDoi {
    Verificado,
    Discrepante,
    NoExiste,
    SinMetadatos,
    SinComprobar,
    #[default]
    SinDoi,
}

#[derive(Serialize, Clone, Debug, Default)]
pub struct ObraFusionada {
    #[serde(flatten)]
    pub referencia: Referencia,
    pub ids: Ids,
    pub fuentes: Vec<Fuente>,
    pub posiciones: Vec<(Fuente, u32)>,
    pub citas: i64,
    pub citas_por_anio: f64,
    pub abierto: bool,
    pub url: String,
    pub pdf_url: String,
    pub idioma: String,
    pub retractado: bool,
    pub avisos: Vec<AvisoEditorial>,
    pub estado_doi: EstadoDoi,
    pub preprint: bool,
    pub puntuacion: f64,
    pub razon: String,
    pub en_biblioteca: Option<i64>,
    /// Puesto en cada lista en la que apareció (para ordenar).
    #[serde(skip)]
    pub rangos: Vec<(Fuente, Lista, u32)>,
    /// Parte de los términos de la búsqueda que están en el título o el resumen (0 a 1).
    #[serde(skip_serializing_if = "Option::is_none")]
    pub cobertura: Option<f64>,
}

// ---------------------------------------------------------------- utilidades de los conectores

/// «Steger MF» → «Steger, M. F.»; «van der Berg AB» → «van der Berg, A. B.»; sin iniciales se deja igual.
pub fn autor_apellido_iniciales(n: &str) -> String {
    let n = n.trim().trim_end_matches('.');
    let partes: Vec<&str> = n.split_whitespace().collect();
    if partes.len() < 2 {
        return n.to_string();
    }
    let ult = partes[partes.len() - 1];
    let son_iniciales = ult.len() <= 3 && ult.chars().all(|c| c.is_uppercase());
    if !son_iniciales {
        return n.to_string();
    }
    let ini = ult.chars().map(|c| format!("{c}.")).collect::<Vec<_>>().join(" ");
    format!("{}, {ini}", partes[..partes.len() - 1].join(" "))
}

/// Lo que sigue a la última «/» («https://openalex.org/W1» → «W1»).
pub fn id_final(url: &str) -> String {
    url.trim().trim_end_matches('/').rsplit('/').next().unwrap_or("").to_string()
}

/// Título limpio: sin marcas ni punto final (PubMed lo pone).
pub fn titulo_limpio(t: &str) -> String {
    texto::sin_marcas(t.trim()).trim().trim_end_matches('.').trim().to_string()
}

/// «123-30» → «123-130» (PubMed abrevia el final del intervalo).
pub fn expandir_paginas(p: &str) -> String {
    let p = p.trim();
    match p.split_once('-') {
        Some((a, b)) if !a.is_empty() && !b.is_empty() && a.chars().all(|c| c.is_ascii_digit()) && b.chars().all(|c| c.is_ascii_digit()) && b.len() < a.len() => {
            format!("{a}-{}{b}", &a[..a.len() - b.len()])
        }
        _ => p.to_string(),
    }
}

/// Texto de la consulta tal cual lo escribió el usuario, sin saltos de línea.
pub fn consulta_limpia(q: &str) -> String {
    q.split_whitespace().collect::<Vec<_>>().join(" ")
}

/// Mensaje claro para una base que falló.
pub fn mensaje_error(f: Fuente, e: &http::ErrorFuente, con_clave: bool) -> String {
    match (f, e) {
        (f, http::ErrorFuente::Limitada { .. }) if f.por_openalex() && !con_clave => {
            "OpenAlex: se agotó el cupo diario gratuito (se comparte entre todas las búsquedas de tu red). Añade tu clave gratuita en Ajustes → Bases científicas.".into()
        }
        (Fuente::Scopus | Fuente::Wos, http::ErrorFuente::Respuesta(m)) if m.starts_with("acceso denegado (401") => format!("{} no aceptó la clave: revísala en Ajustes → Bases científicas.", f.nombre()),
        (Fuente::Scopus | Fuente::Wos, http::ErrorFuente::Respuesta(m)) if m.starts_with("acceso denegado (403") => {
            format!("{} conoce tu clave, pero no te da acceso desde aquí. Prueba desde la red o la VPN de tu universidad, o pregunta en su biblioteca.", f.nombre())
        }
        _ => e.mensaje(f.nombre()),
    }
}

#[cfg(test)]
mod pruebas;
