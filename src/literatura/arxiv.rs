//! arXiv: preprints de informática, física, matemáticas y métodos. Respuesta en Atom (XML). arXiv pide una petición cada 3 s.
use super::http::{ErrorFuente, Fuentes, Pet};
use super::consulta::Consulta;
use super::xml;
use super::{Cred, EstadoFuente, Fuente, ObraFuente, Orden, Peticion, ResFuente};
use crate::formatos::{invertir_nombre, Referencia};

/// Palabras que arXiv trata como ruido: unidas con AND dejan casi sin resultados.
const PALABRAS_VACIAS: &[&str] = &["the", "and", "for", "with", "from", "into", "that", "this", "del", "las", "los", "con", "por", "para", "una", "uno", "que"];

/// Palabras de la consulta unidas con AND sobre todos los campos: `all:meaning AND all:life`.
pub fn consulta(p: &Peticion) -> String {
    let c = Consulta::leer(&p.q);
    let mut palabras: Vec<String> = c
        .plana()
        .split_whitespace()
        .map(|w| w.chars().filter(|c| c.is_alphanumeric() || *c == '-').collect::<String>())
        .filter(|w| w.chars().count() > 2 && !PALABRAS_VACIAS.contains(&w.to_lowercase().as_str()))
        .map(|w| format!("all:{w}"))
        .collect();
    let campo = |sigla: &str, v: &[String]| v.iter().flat_map(|x| x.split_whitespace().map(|w| format!("{sigla}:{}", w.replace(['"', '(', ')', ':'], ""))).collect::<Vec<_>>()).collect::<Vec<_>>();
    palabras.extend(campo("au", &c.autor));
    palabras.extend(campo("ti", &c.titulo));
    palabras.extend(campo("jr", &c.revista));
    let mut q = palabras.join(" AND ");
    if p.desde.is_some() || p.hasta.is_some() {
        q.push_str(&format!(" AND submittedDate:[{}01010000 TO {}12312359]", p.desde.unwrap_or(1991), p.hasta.unwrap_or(2100)));
    }
    q
}

pub fn pedido(f: &Fuentes, _c: &Cred, p: &Peticion) -> Pet {
    let n = p.por_fuente.clamp(1, 100);
    Pet::nueva(Fuente::Arxiv, format!("{}/query", f.urls.arxiv))
        .param("search_query", consulta(p))
        .param("start", ((p.pagina.max(1) - 1) as usize * n).to_string())
        .param("max_results", n.to_string())
        .param("sortBy", if p.orden == Orden::Recientes { "submittedDate" } else { "relevance" })
        .param("sortOrder", "descending")
        .aceptar("application/atom+xml")
        .vigencia(86_400)
}

/// «http://arxiv.org/abs/2101.00001v3» → «2101.00001» (y «hep-th/9901001v2» → «hep-th/9901001»).
pub fn id_sin_version(url: &str) -> String {
    let r = url.trim().split("/abs/").nth(1).unwrap_or(url.trim());
    match r.rfind('v') {
        Some(i) if i > 0 && r[i + 1..].chars().all(|c| c.is_ascii_digit()) && i + 1 < r.len() => r[..i].to_string(),
        _ => r.to_string(),
    }
}

pub fn convertir(x: &str, desplazamiento: u32) -> (u64, Vec<ObraFuente>) {
    let total = xml::texto(x, "opensearch:totalResults").parse().unwrap_or(0);
    let mut obras = vec![];
    for (_, e) in xml::bloques(x, "entry") {
        let titulo = super::titulo_limpio(&xml::texto(e, "title"));
        if titulo.is_empty() {
            continue;
        }
        let id = id_sin_version(&xml::texto(e, "id"));
        let autores = xml::bloques(e, "author").iter().map(|(_, a)| xml::texto(a, "name")).filter(|n| !n.is_empty()).map(|n| invertir_nombre(&n)).collect::<Vec<_>>().join("; ");
        let doi = crate::texto::limpiar_doi(&xml::texto(e, "arxiv:doi"));
        let revista_pub = xml::texto(e, "arxiv:journal_ref");
        let referencia = Referencia {
            titulo,
            autores,
            anio: crate::texto::primer_anio(&xml::texto(e, "published")),
            doi,
            revista: if revista_pub.is_empty() { "arXiv".into() } else { revista_pub },
            resumen: xml::texto(e, "summary"),
            volumen: String::new(),
            numero: String::new(),
            paginas: String::new(),
            tipo: "article".into(),
            ..Default::default()
        };
        let mut o = ObraFuente::nueva(Fuente::Arxiv, referencia);
        o.ids.arxiv = id.clone();
        o.preprint = true;
        o.abierto = true;
        o.idioma = "en".into();
        o.url = format!("https://arxiv.org/abs/{id}");
        o.pdf_url = xml::simples(e, "link").into_iter().find(|a| xml::atributo(a, "title") == "pdf").map(|a| xml::atributo(a, "href")).unwrap_or_else(|| format!("https://arxiv.org/pdf/{id}"));
        obras.push(o);
    }
    for (i, o) in obras.iter_mut().enumerate() {
        o.puesto = desplazamiento + i as u32 + 1;
    }
    (total, obras)
}

pub async fn buscar(f: &Fuentes, c: &Cred, p: &Peticion) -> Result<ResFuente, ErrorFuente> {
    if consulta(p).is_empty() {
        return Err(ErrorFuente::Respuesta("la consulta no tiene palabras que buscar".into()));
    }
    let mut pet = pedido(f, c, p);
    if p.sin_cache {
        pet.vigencia = 0;
    }
    let r = f.pedir(&pet).await?;
    let (total, obras) = convertir(&r.texto(), (p.pagina.max(1) - 1) * p.por_fuente as u32);
    let mut e = EstadoFuente::nuevo(Fuente::Arxiv);
    e.total = total;
    e.recibidos = obras.len();
    e.consulta_enviada = pet.enviada();
    e.desde_cache = r.de_cache;
    Ok(ResFuente { estado: e, obras })
}

#[cfg(test)]
mod pruebas {
    use super::*;

    #[test]
    fn ids_sin_version() {
        assert_eq!(id_sin_version("http://arxiv.org/abs/2101.00001v3"), "2101.00001");
        assert_eq!(id_sin_version("http://arxiv.org/abs/hep-th/9901001v2"), "hep-th/9901001");
        assert_eq!(id_sin_version("http://arxiv.org/abs/2101.00001"), "2101.00001");
    }

    #[test]
    fn arma_la_consulta() {
        let p = Peticion { q: "Meaning  of the life: a study!".into(), desde: Some(2020), hasta: Some(2024), ..Default::default() };
        assert_eq!(consulta(&p), "all:Meaning AND all:life AND all:study AND submittedDate:[202001010000 TO 202412312359]");
        assert_eq!(consulta(&Peticion { q: "?".into(), ..Default::default() }), "");
    }

    #[test]
    fn convierte_la_muestra() {
        let (total, obras) = convertir(include_str!("../../tests/datos/fuentes/arxiv.xml"), 0);
        assert_eq!((total, obras.len()), (268741, 2));
        let o = &obras[0];
        assert_eq!(o.referencia.titulo, "Un preprint inventado & su resumen");
        assert_eq!(o.referencia.autores, "Ejemplo, Ana; Prueba, Luis");
        assert_eq!((o.ids.arxiv.as_str(), o.referencia.anio, o.referencia.doi.as_str(), o.preprint, o.abierto), ("2501.00001", Some(2025), "10.5555/ragis.ax.1", true, true));
        assert_eq!(o.pdf_url, "https://arxiv.org/pdf/2501.00001v2");
        assert_eq!(o.referencia.revista, "Revista Imaginaria de Prueba 3 (2025)");
        assert_eq!(obras[1].referencia.revista, "arXiv");
        assert!(obras[1].referencia.doi.is_empty());
    }
}
