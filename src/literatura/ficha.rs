//! Ficha completa de una obra: todo lo que saben de ella Crossref, PubMed, Europe PMC, OpenAlex, DataCite y arXiv, pedido
//! a la vez y unido. Cada dato se toma de la base más fiable que lo tiene y se anota de cuál salió.
use super::consulta::Identificador;
use super::http::{codificar, ErrorFuente, Fuentes, Pet};
use super::acceso::Contacto;
use super::{abierto, arxiv, crossref, datacite, europepmc, id_final, openalex, openlibrary, pubmed, unpaywall, xml, AvisoEditorial, Cred, EstadoDoi, Fuente, Ids, ObraFuente, ObraFusionada};
use crate::formatos::Referencia;
use crate::texto;
use serde::{Deserialize, Serialize};
use serde_json::Value;
use std::collections::BTreeMap;
use std::time::Duration;

mod bases;
pub use bases::*;

#[derive(Serialize, Deserialize, Default, Clone, Debug, PartialEq)]
#[serde(default)]
pub struct Autor {
    pub nombre: String,
    pub orcid: String,
    pub afiliaciones: Vec<String>,
}

#[derive(Serialize, Deserialize, Default, Clone, Debug, PartialEq)]
#[serde(default)]
pub struct Financiador {
    pub nombre: String,
    pub ayudas: Vec<String>,
}

#[derive(Serialize, Deserialize, Default, Clone, Debug, PartialEq)]
#[serde(default)]
pub struct Enlace {
    pub url: String,
    pub origen: String,
}

#[derive(Serialize, Deserialize, Default, Clone, Debug)]
#[serde(default)]
pub struct Ficha {
    #[serde(flatten)]
    pub referencia: Referencia,
    pub ids: Ids,
    /// «Journal Article; Review», como lo clasifica la base.
    pub clase_publicacion: String,
    pub issn: Vec<String>,
    pub isbn: Vec<String>,
    /// AAAA, AAAA-MM o AAAA-MM-DD: lo que se sepa.
    pub fecha: String,
    pub idioma: String,
    pub licencia: String,
    pub palabras_clave: Vec<String>,
    pub mesh: Vec<String>,
    pub temas: Vec<String>,
    pub autores_detalle: Vec<Autor>,
    /// A quién escribir, si el artículo lo dice.
    pub contactos: Vec<Contacto>,
    pub financiadores: Vec<Financiador>,
    pub citas: i64,
    pub n_referencias: i64,
    pub abierto: bool,
    /// gold | hybrid | bronze | green | diamond | closed | ''
    pub via_abierta: String,
    pub pdfs: Vec<Enlace>,
    pub url: String,
    pub retractado: bool,
    pub avisos: Vec<AvisoEditorial>,
    pub preprint: bool,
    /// Bases que tenían la obra y de cuál salió cada dato.
    pub fuentes: Vec<String>,
    pub procedencia: BTreeMap<String, String>,
    pub sin_respuesta: Vec<String>,
    pub obtenida: i64,
}

impl Ficha {
    fn de(o: ObraFuente) -> Ficha {
        Ficha {
            ids: o.ids,
            citas: o.citas,
            abierto: o.abierto,
            pdfs: if o.pdf_url.is_empty() { vec![] } else { vec![Enlace { url: o.pdf_url, origen: o.fuente.nombre().into() }] },
            url: o.url,
            idioma: o.idioma,
            retractado: o.retractado,
            avisos: o.avisos,
            preprint: o.preprint,
            fuentes: vec![o.fuente.nombre().to_string()],
            referencia: o.referencia,
            ..Default::default()
        }
    }

    /// La misma obra con la forma de un resultado de búsqueda.
    pub fn como_resultado(&self) -> ObraFusionada {
        let anio: i64 = crate::util::fecha(crate::util::ahora())[..4].parse().unwrap_or(2026);
        let cpa = self.citas as f64 / self.referencia.anio.map(|a| (anio - a + 1).max(1) as f64).unwrap_or(5.0);
        let fuentes: Vec<Fuente> = Fuente::TODAS.into_iter().chain([Fuente::DataCite, Fuente::OpenLibrary]).filter(|f| self.fuentes.iter().any(|x| x == f.nombre())).collect();
        let agencia = fuentes.iter().any(|f| matches!(f, Fuente::Crossref | Fuente::DataCite));
        let mut ids = self.ids.clone();
        ids.doi = self.referencia.doi.clone();
        ObraFusionada {
            referencia: self.referencia.clone(),
            ids,
            posiciones: fuentes.iter().map(|f| (*f, 1)).collect(),
            fuentes,
            citas: self.citas,
            citas_por_anio: (cpa * 10.0).round() / 10.0,
            abierto: self.abierto,
            url: self.url.clone(),
            pdf_url: self.pdfs.first().map(|p| p.url.clone()).unwrap_or_default(),
            idioma: self.idioma.clone(),
            retractado: self.retractado,
            avisos: self.avisos.clone(),
            estado_doi: if self.referencia.doi.is_empty() { EstadoDoi::SinDoi } else if agencia { EstadoDoi::Verificado } else { EstadoDoi::SinComprobar },
            preprint: self.preprint,
            puntuacion: 0.0,
            razon: format!("en {}", self.fuentes.join(", ")),
            en_biblioteca: None,
            rangos: vec![],
            cobertura: None,
        }
    }
}

// ---------------------------------------------------------------- unión

fn apellido(n: &str) -> String {
    super::fusion::norm_titulo(n.split(',').next().unwrap_or(""))
}

/// Une las fichas de varias bases (en orden de fiabilidad) y anota de dónde salió cada dato.
pub fn unir(fichas: Vec<Ficha>) -> Option<Ficha> {
    let de = |n: &str| fichas.iter().find(|f| f.fuentes.first().map(|x| x == n).unwrap_or(false));
    let orden = |nombres: &[&str]| -> Vec<&Ficha> {
        let mut v: Vec<&Ficha> = nombres.iter().filter_map(|n| de(n)).collect();
        for f in &fichas {
            if !v.iter().any(|x| std::ptr::eq(*x, f)) {
                v.push(f);
            }
        }
        v
    };
    let mut r = Ficha::default();
    if fichas.is_empty() {
        return None;
    }
    let datos = orden(&["Crossref", "PubMed", "Europe PMC", "DataCite", "OpenAlex", "arXiv"]);
    let resumen = orden(&["PubMed", "Europe PMC", "Crossref", "OpenAlex", "DataCite", "arXiv"]);
    let claves = orden(&["PubMed", "Europe PMC", "OpenAlex"]);
    let mut proc = BTreeMap::new();
    let mut tomar = |campo: &str, v: &[&Ficha], f: &dyn Fn(&Ficha) -> String| -> String {
        for x in v {
            let t = f(x).trim().to_string();
            if !t.is_empty() {
                proc.insert(campo.to_string(), x.fuentes[0].clone());
                return t;
            }
        }
        String::new()
    };
    r.referencia.titulo = tomar("titulo", &datos, &|f| f.referencia.titulo.clone());
    r.referencia.autores = tomar("autores", &datos, &|f| f.referencia.autores.clone());
    r.referencia.anio = tomar("anio", &datos, &|f| f.referencia.anio.map(|a| a.to_string()).unwrap_or_default()).parse().ok();
    r.referencia.doi = tomar("doi", &datos, &|f| texto::limpiar_doi(&f.referencia.doi));
    r.referencia.revista = tomar("revista", &datos, &|f| f.referencia.revista.clone());
    r.referencia.volumen = tomar("volumen", &datos, &|f| f.referencia.volumen.clone());
    r.referencia.numero = tomar("numero", &datos, &|f| f.referencia.numero.clone());
    r.referencia.paginas = tomar("paginas", &datos, &|f| f.referencia.paginas.clone());
    r.referencia.resumen = tomar("resumen", &resumen, &|f| f.referencia.resumen.clone());
    r.referencia.tipo = datos.iter().map(|f| f.referencia.tipo.clone()).find(|t| !t.is_empty() && t != "article").unwrap_or_else(|| "article".into());
    r.referencia.libro.editorial = tomar("editorial", &datos, &|f| f.referencia.libro.editorial.clone());
    r.referencia.libro.editores = tomar("editores", &datos, &|f| f.referencia.libro.editores.clone());
    r.referencia.libro = datos.iter().fold(std::mem::take(&mut r.referencia.libro), |l, f| l.completado(&f.referencia.libro));
    r.fecha = {
        // la más completa de las que coinciden con el año elegido
        let a = r.referencia.anio.map(|a| a.to_string()).unwrap_or_default();
        let mut c: Vec<&&Ficha> = datos.iter().filter(|f| !f.fecha.is_empty() && f.fecha.starts_with(&a)).collect();
        c.sort_by_key(|f| std::cmp::Reverse(f.fecha.len()));
        c.first().map(|f| f.fecha.clone()).unwrap_or(a)
    };
    r.idioma = tomar("idioma", &datos, &|f| f.idioma.clone());
    r.licencia = tomar("licencia", &datos, &|f| f.licencia.clone());
    r.clase_publicacion = tomar("clase_publicacion", &claves, &|f| f.clase_publicacion.clone());
    r.via_abierta = tomar("via_abierta", &datos, &|f| f.via_abierta.clone());
    r.url = datos.iter().map(|f| f.url.clone()).find(|u| !u.is_empty()).unwrap_or_default();
    let mut juntar = |campo: &str, v: &[&Ficha], f: &dyn Fn(&Ficha) -> Vec<String>| -> Vec<String> {
        let x = v.iter().find(|x| !f(x).is_empty());
        if let Some(x) = x {
            proc.insert(campo.to_string(), x.fuentes[0].clone());
        }
        x.map(|x| {
            let mut l: Vec<String> = vec![];
            for y in f(x) {
                if !l.iter().any(|z| z.eq_ignore_ascii_case(&y)) {
                    l.push(y);
                }
            }
            l
        })
        .unwrap_or_default()
    };
    r.issn = juntar("issn", &datos, &|f| f.issn.clone());
    r.isbn = juntar("isbn", &datos, &|f| f.isbn.clone());
    r.palabras_clave = juntar("palabras_clave", &claves, &|f| f.palabras_clave.clone());
    r.mesh = juntar("mesh", &claves, &|f| f.mesh.clone());
    r.temas = juntar("temas", &orden(&["OpenAlex"]), &|f| f.temas.clone());
    for f in &datos {
        for a in &f.autores_detalle {
            for correo in a.afiliaciones.iter().flat_map(|x| super::acceso::correos(x)) {
                if !r.contactos.iter().any(|c| c.correo == correo) {
                    r.contactos.push(Contacto { nombre: a.nombre.clone(), correo, origen: f.fuentes[0].clone() });
                }
            }
        }
    }
    // autores: la lista de la base elegida, con los ORCID y las afiliaciones que tengan las demás
    let base = datos.iter().find(|f| !f.autores_detalle.is_empty());
    if let Some(b) = base {
        r.autores_detalle = b.autores_detalle.clone();
        for (i, a) in r.autores_detalle.iter_mut().enumerate() {
            for o in &datos {
                let igual = o.autores_detalle.len() == b.autores_detalle.len();
                let x = o.autores_detalle.get(i).filter(|x| igual && apellido(&x.nombre) == apellido(&a.nombre)).or_else(|| {
                    let mut m = o.autores_detalle.iter().filter(|x| apellido(&x.nombre) == apellido(&a.nombre));
                    let unico = m.next();
                    if m.next().is_some() { None } else { unico }
                });
                let Some(x) = x else { continue };
                if a.orcid.is_empty() {
                    a.orcid = x.orcid.clone();
                }
                if a.afiliaciones.is_empty() {
                    a.afiliaciones = x.afiliaciones.clone();
                }
            }
        }
    }
    for f in &datos {
        for x in &f.financiadores {
            sumar_financiador(&mut r.financiadores, &x.nombre, "");
            for a in &x.ayudas {
                sumar_financiador(&mut r.financiadores, &x.nombre, a);
            }
        }
        for (dst, src) in [(&mut r.ids.pmid, &f.ids.pmid), (&mut r.ids.pmcid, &f.ids.pmcid), (&mut r.ids.arxiv, &f.ids.arxiv), (&mut r.ids.openalex, &f.ids.openalex)] {
            if dst.is_empty() && !src.is_empty() {
                *dst = src.clone();
            }
        }
        for a in &f.avisos {
            if !r.avisos.iter().any(|x| x.tipo == a.tipo && x.doi_aviso == a.doi_aviso) {
                r.avisos.push(a.clone());
            }
        }
        r.citas = r.citas.max(f.citas);
        r.n_referencias = r.n_referencias.max(f.n_referencias);
        r.abierto |= f.abierto;
        r.retractado |= f.retractado;
    }
    r.ids.doi = r.referencia.doi.clone();
    r.preprint = fichas.iter().all(|f| f.preprint);
    // direcciones de PDF: primero las de repositorios que responden siempre, al final las de la editorial
    let rango = |e: &Enlace| match e.origen.as_str() {
        "Europe PMC" => 0,
        "arXiv" => 1,
        "editorial" => 4,
        _ => 2,
    };
    for e in fichas.iter().flat_map(|f| f.pdfs.iter()) {
        if e.url.starts_with("http") && !r.pdfs.iter().any(|x| x.url == e.url) {
            r.pdfs.push(e.clone());
        }
    }
    r.pdfs.sort_by_key(rango);
    r.fuentes = datos.iter().map(|f| f.fuentes[0].clone()).collect();
    r.procedencia = proc;
    r.obtenida = crate::util::ahora();
    Some(r)
}

// ---------------------------------------------------------------- consulta

const CAMPOS_OPENALEX: &str = "id,doi,title,display_name,publication_year,publication_date,authorships,primary_location,best_oa_location,locations,open_access,type,biblio,is_retracted,is_paratext,language,ids,abstract_inverted_index,cited_by_count,keywords,topics,mesh,funders,awards,referenced_works_count";
const DIAS: i64 = 86_400;

async fn p_crossref(f: &Fuentes, c: &Cred, doi: &str) -> Result<Option<Ficha>, ErrorFuente> {
    let v = f.pedir(&Pet::nueva(Fuente::Crossref, format!("{}/works/{}", f.urls.crossref, codificar(doi, true))).secreto("mailto", &c.correo).vigencia(30 * DIAS)).await?.json()?;
    Ok(de_crossref(&v["message"]))
}

async fn p_openalex(f: &Fuentes, c: &Cred, id: &str) -> Result<Option<Ficha>, ErrorFuente> {
    let pet = Pet::nueva(Fuente::OpenAlex, format!("{}/works/{id}", f.urls.openalex)).param("select", CAMPOS_OPENALEX).secreto("api_key", &c.openalex_clave).vigencia(30 * DIAS);
    Ok(de_openalex(&f.pedir(&pet).await?.json()?))
}

async fn p_europepmc(f: &Fuentes, consulta: String) -> Result<Option<Ficha>, ErrorFuente> {
    let pet = Pet::nueva(Fuente::EuropePmc, format!("{}/search", f.urls.europepmc)).param("query", consulta).param("format", "json").param("resultType", "core").param("pageSize", "1").vigencia(30 * DIAS);
    Ok(f.pedir(&pet).await?.json()?["resultList"]["result"].as_array().and_then(|a| a.first()).and_then(de_europepmc))
}

async fn p_pubmed(f: &Fuentes, c: &Cred, pmid: &str, doi: &str) -> Result<Option<Ficha>, ErrorFuente> {
    let con = |p: Pet| p.param("tool", "ragis").secreto("email", &c.correo).secreto("api_key", &c.ncbi_clave).vigencia(30 * DIAS);
    let pmid = if pmid.is_empty() {
        let r = f.pedir(&con(Pet::nueva(Fuente::PubMed, format!("{}/esearch.fcgi", f.urls.pubmed)).param("db", "pubmed").param("term", format!("\"{doi}\"[aid]")).param("retmode", "json"))).await?.json()?;
        match pubmed::leer_busqueda(&r) {
            (1, ids, _) if ids.len() == 1 => ids[0].clone(),
            _ => return Ok(None),
        }
    } else {
        pmid.to_string()
    };
    let x = f.pedir(&con(Pet::nueva(Fuente::PubMed, format!("{}/efetch.fcgi", f.urls.pubmed)).param("db", "pubmed").param("id", pmid).param("retmode", "xml")).aceptar("application/xml")).await?;
    // PubMed a veces interpreta el DOI como otra cosa: solo vale si el registro lleva ese mismo DOI
    Ok(de_pubmed(&x.texto()).filter(|r| doi.is_empty() || r.referencia.doi.is_empty() || r.referencia.doi == doi))
}

async fn p_arxiv(f: &Fuentes, id: &str) -> Result<Option<Ficha>, ErrorFuente> {
    let x = f.pedir(&Pet::nueva(Fuente::Arxiv, format!("{}/query", f.urls.arxiv)).param("id_list", id).aceptar("application/atom+xml").vigencia(30 * DIAS)).await?;
    Ok(arxiv::convertir(&x.texto(), 0).1.into_iter().next().map(Ficha::de))
}

async fn p_unpaywall(f: &Fuentes, c: &Cred, doi: &str) -> Vec<Enlace> {
    if c.correo.is_empty() {
        return vec![];
    }
    unpaywall::pdfs(f, &c.correo, doi).await.unwrap_or_default().into_iter().map(|url| Enlace { url, origen: "Unpaywall".into() }).collect()
}

/// Tiempo máximo que se espera a cada base para la ficha.
const PLAZO: Duration = Duration::from_secs(12);

async fn con_plazo(x: impl std::future::Future<Output = Result<Option<Ficha>, ErrorFuente>>, f: Fuente) -> (Fuente, Result<Option<Ficha>, ErrorFuente>) {
    (f, tokio::time::timeout(PLAZO, x).await.unwrap_or(Err(ErrorFuente::Tiempo(PLAZO.as_secs()))))
}

async fn nada() -> Result<Option<Ficha>, ErrorFuente> {
    Ok(None)
}

/// Un libro por su ISBN: Crossref, si la editorial lo registró con DOI, y Open Library.
async fn por_isbn(f: &Fuentes, c: &Cred, isbn: &str) -> Result<Ficha, String> {
    let en_crossref = async {
        let pet = Pet::nueva(Fuente::Crossref, format!("{}/works", f.urls.crossref)).param("filter", format!("isbn:{isbn}")).param("rows", "20").secreto("mailto", &c.correo).vigencia(30 * DIAS);
        let v = f.pedir(&pet).await?.json()?;
        // con ese ISBN están también sus capítulos
        Ok(v["message"]["items"].as_array().into_iter().flatten().filter_map(de_crossref).find(|x| x.referencia.tipo == "book"))
    };
    let en_ol = async {
        let (o, editorial) = openlibrary::por_isbn(f, isbn).await?;
        let mut f = Ficha::de(o);
        f.referencia.libro.editorial = editorial;
        Ok(Some(f))
    };
    // Crossref tarda más de diez segundos en buscar por ISBN
    let en_crossref = async { (Fuente::Crossref, tokio::time::timeout(PLAZO * 2, en_crossref).await.unwrap_or(Err(ErrorFuente::Tiempo(PLAZO.as_secs() * 2)))) };
    let (a, b) = tokio::join!(en_crossref, con_plazo(en_ol, Fuente::OpenLibrary));
    let (mut fichas, mut error, mut sin) = (vec![], String::new(), vec![]);
    for (fu, r) in [a, b] {
        match r {
            Ok(x) => fichas.extend(x),
            Err(ErrorFuente::NoEncontrado) => {}
            Err(e) => {
                sin.push(fu.nombre().to_string());
                error = super::mensaje_error(fu, &e, false);
            }
        }
    }
    let Some(mut r) = unir(fichas) else { return Err(if error.is_empty() { SIN_BASE.into() } else { error }) };
    r.sin_respuesta = sin;
    if !r.isbn.iter().any(|x| crate::identificar::isbn(x).as_deref() == Some(isbn)) {
        r.isbn.insert(0, isbn.to_string());
    }
    (r.ids.isbn, r.referencia.tipo) = (isbn.to_string(), "book".into());
    if r.referencia.doi.is_empty() {
        r.referencia.otro_id = format!("isbn:{isbn}");
    }
    Ok(r)
}

/// Lo que se responde cuando todas contestaron y ninguna la tiene.
pub const SIN_BASE: &str = "Ninguna base conoce esa obra.";

/// Ficha completa de una obra por cualquiera de sus identificadores.
pub async fn obtener(f: &Fuentes, c: &Cred, id: &Identificador) -> Result<Ficha, String> {
    if let Identificador::Isbn(i) = id {
        return por_isbn(f, c, i).await;
    }
    let mut fichas: Vec<Ficha> = vec![];
    let mut sin_respuesta: Vec<String> = vec![];
    let mut error = String::new();
    let (doi, pmid, pmcid, axv) = match id {
        Identificador::Doi(d) => (texto::limpiar_doi(d), "", "", ""),
        Identificador::Pmid(p) => (String::new(), p.as_str(), "", ""),
        Identificador::Pmcid(p) => (String::new(), "", p.as_str(), ""),
        Identificador::Arxiv(a) => (String::new(), "", "", a.as_str()),
        Identificador::Isbn(_) => unreachable!("tiene su propia consulta"),
    };
    let ruta_oa = if !doi.is_empty() {
        format!("doi:{}", codificar(&doi, true))
    } else if !pmid.is_empty() {
        format!("pmid:{pmid}")
    } else if !pmcid.is_empty() {
        format!("pmcid:{pmcid}")
    } else {
        format!("doi:10.48550/arxiv.{axv}")
    };
    let consulta_ep = if !doi.is_empty() { format!("DOI:\"{doi}\"") } else if !pmid.is_empty() { format!("EXT_ID:{pmid} AND SRC:MED") } else { format!("PMCID:{pmcid}") };
    let doi1 = doi.clone();
    let (a, b, d, e, g, extra) = tokio::join!(
        con_plazo(async { if doi1.is_empty() { nada().await } else { p_crossref(f, c, &doi1).await } }, Fuente::Crossref),
        con_plazo(p_openalex(f, c, &ruta_oa), Fuente::OpenAlex),
        con_plazo(async { if axv.is_empty() { p_europepmc(f, consulta_ep).await } else { nada().await } }, Fuente::EuropePmc),
        con_plazo(async { if doi1.is_empty() && pmid.is_empty() { nada().await } else { p_pubmed(f, c, pmid, &doi1).await } }, Fuente::PubMed),
        con_plazo(async { if axv.is_empty() { nada().await } else { p_arxiv(f, axv).await } }, Fuente::Arxiv),
        async { if doi1.is_empty() { vec![] } else { tokio::time::timeout(PLAZO, p_unpaywall(f, c, &doi1)).await.unwrap_or_default() } },
    );
    let mut crossref_no_lo_tiene = false;
    for (fu, r) in [a, b, d, e, g] {
        match r {
            Ok(Some(x)) => fichas.push(x),
            Ok(None) => {}
            Err(ErrorFuente::NoEncontrado) => crossref_no_lo_tiene |= fu == Fuente::Crossref,
            Err(e) => {
                sin_respuesta.push(fu.nombre().to_string());
                error = super::mensaje_error(fu, &e, !c.openalex_clave.is_empty());
            }
        }
    }
    // el DOI es de DataCite (tesis, repositorios) o se supo por otra base
    if crossref_no_lo_tiene {
        if let Ok(Ok(o)) = tokio::time::timeout(PLAZO, datacite::obra(f, &doi)).await {
            fichas.insert(0, Ficha::de(o));
        }
    }
    if doi.is_empty() {
        if let Some(d) = fichas.iter().map(|x| x.referencia.doi.clone()).find(|d| !d.is_empty() && !d.starts_with("10.48550/")) {
            if let (_, Ok(Some(x))) = con_plazo(p_crossref(f, c, &d), Fuente::Crossref).await {
                fichas.insert(0, x);
            }
        }
    }
    if !fichas.iter().any(|x| x.fuentes[0] == "PubMed") {
        if let Some(p) = fichas.iter().map(|x| x.ids.pmid.clone()).find(|p| !p.is_empty()) {
            if let (_, Ok(Some(x))) = con_plazo(p_pubmed(f, c, &p, ""), Fuente::PubMed).await {
                fichas.push(x);
            }
        }
    }
    let Some(mut r) = unir(fichas) else {
        return Err(if error.is_empty() { SIN_BASE.into() } else { error });
    };
    for e in extra {
        if !r.pdfs.iter().any(|x| x.url == e.url) {
            let donde = r.pdfs.iter().position(|x| x.origen == "editorial").unwrap_or(r.pdfs.len());
            r.pdfs.insert(donde, e);
        }
    }
    r.sin_respuesta = sin_respuesta;
    Ok(r)
}

/// El identificador más fiable de una obra de la lista de resultados.
pub fn identificador(ids: &Ids) -> Option<Identificador> {
    let doi = texto::limpiar_doi(&ids.doi);
    if let Some(a) = doi.strip_prefix("10.48550/arxiv.") {
        return Some(Identificador::Arxiv(a.to_string()));
    }
    if super::verificar::forma_de_doi(&doi) {
        return Some(Identificador::Doi(doi));
    }
    if !ids.pmid.is_empty() && ids.pmid.chars().all(|c| c.is_ascii_digit()) {
        return Some(Identificador::Pmid(ids.pmid.clone()));
    }
    if !ids.pmcid.is_empty() {
        return Some(Identificador::Pmcid(ids.pmcid.clone()));
    }
    if !ids.arxiv.is_empty() {
        return Some(Identificador::Arxiv(ids.arxiv.clone()));
    }
    crate::identificar::isbn(&ids.isbn).map(Identificador::Isbn)
}

#[cfg(test)]
mod pruebas;
