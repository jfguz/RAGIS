//! Acceso abierto: direcciones de PDF de un artículo y su descarga segura (nunca hacia este equipo ni la red local).
use super::http;
use super::{arxiv, europepmc, mensaje_error, unpaywall, Cred, Fuente};
use crate::texto;
use serde_json::Value;
use std::time::Duration;

/// ¿Es una dirección de este equipo o de una red privada? (no se descargan archivos de ahí)
pub fn host_privado(host: &str) -> bool {
    let h = host.trim_start_matches('[').trim_end_matches(']').to_lowercase();
    if h == "localhost" || h.ends_with(".localhost") || h.ends_with(".local") || h.ends_with(".internal") {
        return true;
    }
    h.parse::<std::net::IpAddr>().map(ip_privada).unwrap_or(false)
}

/// Todo lo que no es una dirección pública de internet, según los registros de IANA para usos especiales.
fn ip_privada(ip: std::net::IpAddr) -> bool {
    match ip {
        std::net::IpAddr::V4(ip) => {
            let [a, b, c, _] = ip.octets();
            matches!((a, b, c), (0 | 10 | 127 | 224.., _, _) | (100, 64..128, _) | (169, 254, _) | (172, 16..32, _) | (192, 168, _) | (192, 0, 0 | 2) | (198, 18 | 19, _) | (198, 51, 100) | (203, 0, 113))
        }
        std::net::IpAddr::V6(ip) => {
            let s = ip.segments();
            let dentro = |a: u16, b: u16| ip_privada(std::net::Ipv4Addr::from(((a as u32) << 16) | b as u32).into());
            match s {
                // una dirección IPv4 escrita como IPv6: tal cual, por NAT64 (RFC 6052) o por 6to4
                [0, 0, 0, 0, 0, 0 | 0xffff, a, b] | [0x64, 0xff9b, 0, 0, 0, 0, a, b] | [0x2002, a, b, ..] => dentro(a, b),
                [0x64, 0xff9b, ..] | [0x2001, 0..=0x1ff | 0xdb8, ..] => true,
                // lo público es 2000::/3
                _ => s[0] & 0xe000 != 0x2000,
            }
        }
    }
}

/// Direcciones de PDF de acceso abierto de un DOI, sin repetir: Europe PMC, OpenAlex, Unpaywall (solo con correo) y
/// arXiv. Devuelve (dirección, origen) con la mejor primero. Falla solo si ninguna base respondió.
pub async fn pdfs_abiertos(f: &http::Fuentes, c: &Cred, doi: &str) -> Result<Vec<(String, &'static str)>, String> {
    let doi = texto::limpiar_doi(doi);
    if doi.is_empty() {
        return Err("La referencia no tiene DOI.".into());
    }
    let mut urls: Vec<(String, &'static str)> = vec![];
    let mut poner = |u: &str, origen: &'static str| {
        if u.starts_with("http") && !urls.iter().any(|(x, _)| x == u) {
            urls.push((u.to_string(), origen));
        }
    };
    let mut respondio = false;
    let mut error = String::new();
    match europepmc::pdfs(f, &doi).await {
        Ok(v) => {
            respondio = true;
            v.iter().for_each(|u| poner(u, "Europe PMC"));
        }
        Err(e) => error = e.mensaje("Europe PMC"),
    }
    let ruta = format!("{}/works/doi:{}", f.urls.openalex, http::codificar(&doi, true));
    match f.pedir(&http::Pet::nueva(Fuente::OpenAlex, ruta).secreto("api_key", &c.openalex_clave).vigencia(7 * 86_400)).await {
        Ok(r) => match r.json() {
            Ok(v) => {
                respondio = true;
                pdfs_de_openalex(&v).iter().for_each(|(u, o)| poner(u, o));
            }
            Err(e) => error = e.mensaje("OpenAlex"),
        },
        Err(e) => error = mensaje_error(Fuente::OpenAlex, &e, !c.openalex_clave.is_empty()),
    }
    if !c.correo.is_empty() {
        if let Ok(v) = unpaywall::pdfs(f, &c.correo, &doi).await {
            respondio = true;
            v.iter().for_each(|u| poner(u, "Unpaywall"));
        }
    }
    if !respondio {
        return Err(if error.is_empty() { "Ninguna base respondió.".into() } else { error });
    }
    Ok(urls)
}

/// Direcciones de PDF abierto de un registro de OpenAlex: (dirección, origen), la mejor primero.
pub fn pdfs_de_openalex(v: &Value) -> Vec<(String, &'static str)> {
    let mut urls: Vec<(String, &'static str)> = vec![];
    let mut poner = |u: &str, origen: &'static str| {
        if u.starts_with("http") && !urls.iter().any(|(x, _)| x == u) {
            urls.push((u.to_string(), origen));
        }
    };
    poner(v["best_oa_location"]["pdf_url"].as_str().unwrap_or(""), "OpenAlex");
    for l in v["locations"].as_array().into_iter().flatten() {
        if l["is_oa"].as_bool().unwrap_or(false) {
            poner(l["pdf_url"].as_str().unwrap_or(""), "OpenAlex");
        }
        // un repositorio de arXiv: su PDF está siempre en la misma dirección
        if let Some(id) = l["landing_page_url"].as_str().and_then(|u| u.split("arxiv.org/abs/").nth(1)) {
            poner(&format!("https://arxiv.org/pdf/{}", arxiv::id_sin_version(&format!("/abs/{id}"))), "arXiv");
        }
    }
    let oa = v["open_access"]["oa_url"].as_str().unwrap_or("");
    if oa.to_lowercase().contains("pdf") {
        poner(oa, "OpenAlex");
    }
    urls
}

// ---------------------------------------------------------------- descarga

/// Resuelve nombres descartando las direcciones de este equipo y de redes privadas: una dirección pública de una base
/// externa no puede llevar a RAGIS a pedir algo a tu red.
struct SoloPublicas;

impl reqwest::dns::Resolve for SoloPublicas {
    fn resolve(&self, nombre: reqwest::dns::Name) -> reqwest::dns::Resolving {
        Box::pin(async move {
            let v: Vec<std::net::SocketAddr> = tokio::net::lookup_host((nombre.as_str(), 0)).await?.filter(|a| !ip_privada(a.ip())).collect();
            if v.is_empty() {
                return Err("la dirección lleva a una red privada".into());
            }
            Ok(Box::new(v.into_iter()) as reqwest::dns::Addrs)
        })
    }
}

fn cliente_descargas(permitir_local: bool, tiempo: Duration) -> Result<reqwest::Client, String> {
    let politica = reqwest::redirect::Policy::custom(move |a| {
        let privado = !permitir_local && host_privado(a.url().host_str().unwrap_or(""));
        if privado || a.previous().len() > 8 { a.stop() } else { a.follow() }
    });
    let mut b = reqwest::Client::builder()
        .user_agent(concat!("RAGIS/", env!("CARGO_PKG_VERSION"), " (local research library)"))
        .redirect(politica)
        .cookie_store(true)
        .connect_timeout(Duration::from_secs(12))
        .timeout(tiempo);
    if !permitir_local {
        b = b.dns_resolver(std::sync::Arc::new(SoloPublicas));
    }
    b.build().map_err(|e| e.to_string())
}

fn direccion(url: &str, permitir_local: bool) -> Result<reqwest::Url, String> {
    let u = reqwest::Url::parse(url).map_err(|_| "Dirección no válida.".to_string())?;
    if !matches!(u.scheme(), "http" | "https") || (!permitir_local && host_privado(u.host_str().unwrap_or(""))) {
        return Err("Dirección no permitida.".into());
    }
    Ok(u)
}

/// Lee el cuerpo hasta `max` bytes; `parar_en_max`: si lo pasa, devuelve lo leído en vez de fallar.
async fn cuerpo(r: reqwest::Response, max: usize, parar_en_max: bool) -> Result<Vec<u8>, String> {
    use futures_util::StreamExt;
    let pasa = || format!("El archivo pasa de {} MB.", max / 1024 / 1024);
    if !parar_en_max && r.content_length().map(|n| n as usize > max).unwrap_or(false) {
        return Err(pasa());
    }
    let mut datos = Vec::new();
    let mut flujo = r.bytes_stream();
    while let Some(t) = flujo.next().await {
        datos.extend_from_slice(&t.map_err(|e| format!("Descarga interrumpida: {}", e.without_url()))?);
        if datos.len() > max {
            return if parar_en_max { Ok(datos) } else { Err(pasa()) };
        }
    }
    Ok(datos)
}

const MAX_PDF: usize = 80 * 1024 * 1024;

/// Descarga un PDF (hasta 80 MB) sin ir nunca a este equipo ni a la red local. Si la dirección lleva a la página del
/// artículo y esa página declara dónde está su PDF (`citation_pdf_url`, como hacen SciELO, Redalyc u OJS), va a ese.
pub async fn descargar_pdf(url: &str, permitir_local: bool) -> Result<Vec<u8>, String> {
    let cliente = cliente_descargas(permitir_local, Duration::from_secs(90))?;
    let (datos, donde) = pedir_pdf(&cliente, url, permitir_local).await?;
    if datos.starts_with(b"%PDF") {
        return Ok(datos);
    }
    for u in pdfs_de_pagina(&String::from_utf8_lossy(&datos), &donde) {
        if let Ok((d, _)) = pedir_pdf(&cliente, &u, permitir_local).await {
            if d.starts_with(b"%PDF") {
                return Ok(d);
            }
        }
    }
    Err("El sitio no entregó un PDF (suele pedir abrirlo en el navegador).".into())
}

async fn pedir_pdf(cliente: &reqwest::Client, url: &str, permitir_local: bool) -> Result<(Vec<u8>, reqwest::Url), String> {
    let destino = direccion(url, permitir_local)?;
    let r = cliente.get(destino).header("accept", "application/pdf,text/html;q=0.8,*/*;q=0.5").send().await.map_err(|e| format!("No se pudo descargar: {}", e.without_url()))?;
    if !r.status().is_success() {
        return Err(match r.status().as_u16() {
            401..=403 => "El sitio no deja descargarlo a un programa (ábrelo en el navegador).".into(),
            404 | 410 => "El PDF ya no está en esa dirección.".into(),
            _ => format!("El sitio respondió {}.", r.status()),
        });
    }
    let donde = r.url().clone();
    Ok((cuerpo(r, MAX_PDF, false).await?, donde))
}

/// Direcciones de PDF que declara la página de un artículo, completas y sin repetir (dos como mucho).
pub fn pdfs_de_pagina(html: &str, base: &reqwest::Url) -> Vec<String> {
    static META: std::sync::LazyLock<regex::Regex> = std::sync::LazyLock::new(|| regex::Regex::new(r"(?is)<meta\b([^>]*)>").expect("expresión válida"));
    let inicio = html.get(..html.len().min(600_000)).unwrap_or(html);
    let mut v: Vec<String> = vec![];
    for m in META.captures_iter(inicio) {
        let nombre = [super::xml::atributo(&m[1], "name"), super::xml::atributo(&m[1], "property")].concat().to_lowercase();
        if nombre == "citation_pdf_url" || nombre == "eprints.document_url" || nombre == "bepress_citation_pdf_url" {
            if let Ok(u) = base.join(super::xml::atributo(&m[1], "content").trim()) {
                let u = u.to_string();
                if u.starts_with("http") && !v.contains(&u) {
                    v.push(u);
                }
            }
        }
    }
    v.truncate(2);
    v
}

/// PDF que declara la página de un DOI (la editorial a la que lleva doi.org).
pub async fn pdfs_de_doi(f: &http::Fuentes, doi: &str, permitir_local: bool) -> Vec<String> {
    let url = format!("{}/{}", f.urls.doiorg, http::codificar(doi, true));
    let (Ok(cliente), Ok(destino)) = (cliente_descargas(permitir_local, Duration::from_secs(15)), direccion(&url, permitir_local)) else { return vec![] };
    let Ok(r) = cliente.get(destino).header("accept", "text/html").send().await else { return vec![] };
    if !r.status().is_success() {
        return vec![];
    }
    let donde = r.url().clone();
    match cuerpo(r, 2 * 1024 * 1024, true).await {
        Ok(b) => pdfs_de_pagina(&String::from_utf8_lossy(&b), &donde),
        Err(_) => vec![],
    }
}

#[cfg(test)]
mod pruebas {
    use super::*;

    #[test]
    fn direcciones_privadas() {
        for h in ["127.0.0.1", "localhost", "10.1.2.3", "192.168.0.10", "172.16.5.4", "[::1]", "169.254.1.1", "fd00::1", "100.64.0.1", "nas.local"] {
            assert!(host_privado(h), "{h}");
        }
        for h in ["arxiv.org", "8.8.8.8", "[2606:4700::1111]", "www.scielo.org"] {
            assert!(!host_privado(h), "{h}");
        }
    }

    #[test]
    fn encuentra_el_pdf_declarado_en_la_pagina() {
        let b = reqwest::Url::parse("https://revista.org/articulo/12").unwrap();
        let h = r#"<head><meta name="citation_title" content="T"><META content='/files/12.pdf?a=1&amp;b=2' name='citation_pdf_url' /><meta name="citation_pdf_url" content="https://revista.org/files/12.pdf?a=1&amp;b=2"></head>"#;
        assert_eq!(pdfs_de_pagina(h, &b), vec!["https://revista.org/files/12.pdf?a=1&b=2"]);
        assert!(pdfs_de_pagina("<p>sin nada</p>", &b).is_empty());
        assert!(pdfs_de_pagina(r#"<meta name="citation_pdf_url" content="javascript:alert(1)">"#, &b).is_empty());
    }

    #[test]
    fn solo_direcciones_publicas() {
        for ip in ["0.0.0.0", "0.1.2.3", "10.0.0.1", "100.64.0.1", "127.9.9.9", "169.254.169.254", "172.16.0.1", "172.31.255.1", "192.0.0.1", "192.0.2.1", "192.168.1.1", "198.18.0.1", "198.19.255.1", "224.0.0.251", "255.255.255.255",
            "::", "::1", "::127.0.0.1", "::ffff:10.0.0.1", "64:ff9b::a00:1", "64:ff9b:1::1", "2002:a00:1::1", "2001::1", "2001:db8::1", "fc00::1", "fe80::1", "fec0::1", "ff02::fb"] {
            assert!(host_privado(ip), "{ip}");
        }
        for ip in ["8.8.8.8", "100.63.0.1", "100.128.0.1", "172.32.0.1", "192.0.1.1", "198.20.0.1", "223.255.255.1", "2606:4700::1111", "2001:4860:4860::8888", "2a00:1450::1", "::ffff:8.8.8.8", "64:ff9b::808:808", "2002:808:808::1"] {
            assert!(!host_privado(ip), "{ip}");
        }
    }

    #[tokio::test]
    async fn no_descarga_de_la_red_local() {
        for u in ["http://127.0.0.1:1/x.pdf", "http://localhost/x.pdf", "file:///etc/passwd", "http://[::ffff:10.0.0.1]/x.pdf"] {
            assert!(descargar_pdf(u, false).await.unwrap_err().contains("no permitida"), "{u}");
        }
    }
}
