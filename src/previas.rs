//! Vista previa del PDF de un artículo que aún no está en la biblioteca: se busca una copia de acceso abierto, se guarda
//! en `datos/previas` y se enseña página a página. Si se añade el artículo, se usa esa misma copia.
use crate::estado::App;
use crate::literatura::{self, abierto, ficha, ficha::Enlace, Ids};
use crate::{extraer, importar, pdf, util};
use serde::{Deserialize, Serialize};
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::time::{Duration, Instant};

/// Lo que se sabe de la obra que se quiere ver.
#[derive(Deserialize, Default, Clone, Debug)]
#[serde(default)]
pub struct Obra {
    pub titulo: String,
    pub doi: String,
    pub ids: Ids,
    pub pdf_url: String,
}

#[derive(Serialize, Deserialize, Default, Clone, Debug)]
#[serde(default)]
pub struct Previa {
    pub clave: String,
    pub paginas: usize,
    pub bytes: u64,
    pub origen: String,
    pub url: String,
    /// ¿Está el título de la obra en las primeras páginas? Si no, puede ser otro documento (un suplemento, un índice…).
    pub coincide: bool,
    pub obtenida: i64,
}

const MAX_BYTES: u64 = 500 * 1024 * 1024;
const MAX_DIAS: i64 = 30;
/// Tiempo total que se dedica a probar copias.
const PLAZO: Duration = Duration::from_secs(75);

pub fn carpeta(app: &App) -> PathBuf {
    app.datos.join("previas")
}

fn clave_de(o: &Obra, ids: &Ids) -> Option<String> {
    let base = match ficha::identificador(ids) {
        Some(i) => format!("{i:?}"),
        None if !o.pdf_url.is_empty() => o.pdf_url.clone(),
        None => return None,
    };
    Some(util::sha256(base.to_lowercase().as_bytes())[..24].to_string())
}

/// Ruta del PDF de una clave (solo si tiene forma de clave y existe).
pub fn ruta(app: &App, clave: &str) -> Option<PathBuf> {
    let vale = clave.len() == 24 && clave.chars().all(|c| c.is_ascii_hexdigit() && !c.is_ascii_uppercase());
    let p = carpeta(app).join(format!("{clave}.pdf"));
    (vale && p.is_file()).then_some(p)
}

fn leer_ficha(p: &Path) -> Option<Previa> {
    serde_json::from_slice(&std::fs::read(p.with_extension("json")).ok()?).ok()
}

/// La copia que ya se bajó de una obra, si la hay.
pub fn guardada(app: &App, o: &Obra) -> Option<Previa> {
    let mut ids = o.ids.clone();
    if ids.doi.is_empty() {
        ids.doi = o.doi.clone();
    }
    leer_ficha(&ruta(app, &clave_de(o, &ids)?)?)
}

struct Candidatas {
    vistas: Vec<String>,
    cola: std::collections::VecDeque<Enlace>,
}

impl Candidatas {
    fn poner(&mut self, url: &str, origen: &str) {
        if url.starts_with("http") && !self.vistas.iter().any(|v| v == url) {
            self.vistas.push(url.to_string());
            self.cola.push_back(Enlace { url: url.into(), origen: origen.into() });
        }
    }
}

/// Busca una copia abierta y la deja lista para verla. Prueba, en este orden: la que dio la búsqueda, los repositorios
/// que constan en la ficha (Europe PMC, arXiv, OpenAlex, Unpaywall), lo que declare la página de la revista y, al final,
/// los enlaces de la editorial.
pub async fn obtener(app: &Arc<App>, o: &Obra) -> Result<Previa, String> {
    if let Some(p) = guardada(app, o) {
        return Ok(p);
    }
    if app.fuentes.sin_red() {
        return Err("Modo sin red activado en Ajustes: no se descarga nada.".into());
    }
    let inicio = Instant::now();
    let mut ids = o.ids.clone();
    if ids.doi.is_empty() {
        ids.doi = crate::texto::limpiar_doi(&o.doi);
    }
    let clave = clave_de(o, &ids).ok_or("Esta obra no tiene un identificador (DOI, PMID o arXiv) con el que buscar su PDF.")?;
    let mut c = Candidatas { vistas: vec![], cola: Default::default() };
    c.poner(&o.pdf_url, "la búsqueda");
    if !ids.arxiv.is_empty() {
        c.poner(&format!("https://arxiv.org/pdf/{}", ids.arxiv), "arXiv");
    }
    let mut error = String::new();
    let mut paso = 0;
    while inicio.elapsed() < PLAZO {
        let Some(e) = c.cola.pop_front() else {
            paso += 1;
            match paso {
                1 => {
                    if let Some(i) = ficha::identificador(&ids) {
                        match ficha::obtener(&app.fuentes, &app.cred(), &i).await {
                            Ok(f) => {
                                if ids.doi.is_empty() {
                                    ids.doi = f.referencia.doi.clone();
                                }
                                f.pdfs.iter().filter(|e| e.origen != "editorial").for_each(|e| c.poner(&e.url, &e.origen));
                            }
                            Err(e) => error = e,
                        }
                    }
                }
                2 if !ids.doi.is_empty() => {
                    for u in abierto::pdfs_de_doi(&app.fuentes, &ids.doi, app.descargas_locales).await {
                        c.poner(&u, "la página de la revista");
                    }
                }
                3 => {
                    if let Some(i) = ficha::identificador(&ids) {
                        if let Ok(f) = ficha::obtener(&app.fuentes, &app.cred(), &i).await {
                            f.pdfs.iter().filter(|e| e.origen == "editorial").take(2).for_each(|e| c.poner(&e.url, "la editorial"));
                        }
                    }
                }
                4 => break,
                _ => {}
            }
            continue;
        };
        match tokio::time::timeout(Duration::from_secs(45), literatura::descargar_pdf(&e.url, app.descargas_locales)).await {
            Ok(Ok(bytes)) => match guardar(app, &clave, &o.titulo, &e, bytes).await {
                Ok(p) => return Ok(p),
                Err(x) => error = x,
            },
            Ok(Err(x)) => error = x,
            Err(_) => error = "El sitio tardó demasiado en entregar el PDF.".into(),
        }
    }
    Err(match (c.vistas.len(), error.is_empty()) {
        (0, _) => "No encontré una copia de acceso abierto de este artículo.".into(),
        (n, false) => format!("Encontré {n} {} del PDF, pero no se pudo descargar: {error}", if n == 1 { "copia" } else { "copias" }),
        _ => "No se pudo descargar el PDF.".into(),
    })
}

async fn guardar(app: &Arc<App>, clave: &str, titulo: &str, e: &Enlace, bytes: Vec<u8>) -> Result<Previa, String> {
    let (dir, clave, titulo, e) = (carpeta(app), clave.to_string(), titulo.to_string(), e.clone());
    tokio::task::spawn_blocking(move || {
        let paginas = pdf::numero_de_paginas(&bytes)?;
        let coincide = match extraer::leer("previa.pdf", &bytes) {
            Ok(l) => titulo.is_empty() || importar::titulo_en_texto(&titulo, &l.inicio) >= 0.7,
            Err(_) => false, // escaneado sin texto: no se puede comprobar
        };
        let p = Previa { clave: clave.clone(), paginas, bytes: bytes.len() as u64, origen: e.origen, url: e.url, coincide, obtenida: util::ahora() };
        let ruta = dir.join(format!("{clave}.pdf"));
        let tmp = dir.join(format!("{clave}.parcial"));
        let fallo = |x: std::io::Error| format!("No se pudo guardar la vista previa: {x}");
        std::fs::write(&tmp, &bytes).map_err(fallo)?;
        std::fs::rename(&tmp, &ruta).map_err(fallo)?;
        std::fs::write(ruta.with_extension("json"), serde_json::to_vec(&p).unwrap_or_default()).map_err(fallo)?;
        limpiar(&dir, MAX_BYTES, MAX_DIAS, &clave);
        Ok(p)
    })
    .await
    .map_err(|x| x.to_string())?
}

/// Borra las previas de más de `dias` días y, si juntas pasan de `max` bytes, las más viejas (nunca la de `salvo`).
pub fn limpiar(dir: &Path, max: u64, dias: i64, salvo: &str) {
    let Ok(l) = std::fs::read_dir(dir) else { return };
    let mut v: Vec<(std::time::SystemTime, u64, PathBuf)> = l
        .flatten()
        .filter(|e| e.path().extension().map(|x| x == "pdf" || x == "parcial").unwrap_or(false) && e.path().file_stem().map(|s| s != salvo).unwrap_or(false))
        .filter_map(|e| e.metadata().ok().and_then(|m| Some((m.modified().ok()?, m.len(), e.path()))))
        .collect();
    v.sort();
    let limite = std::time::SystemTime::now() - Duration::from_secs(dias.max(0) as u64 * 86_400);
    let mut total: u64 = v.iter().map(|x| x.1).sum();
    for (fecha, n, p) in v {
        if fecha >= limite && total <= max {
            break;
        }
        let _ = std::fs::remove_file(&p);
        let _ = std::fs::remove_file(p.with_extension("json"));
        total -= n;
    }
}

#[cfg(test)]
mod pruebas {
    use super::*;

    #[test]
    fn la_clave_depende_de_la_obra_y_no_de_como_se_escriba() {
        let o = |doi: &str, url: &str| Obra { doi: doi.into(), ids: Ids { doi: doi.into(), ..Default::default() }, pdf_url: url.into(), ..Default::default() };
        let c = |o: &Obra| clave_de(o, &o.ids);
        assert_eq!(c(&o("10.5555/ABC", "")), c(&o("https://doi.org/10.5555/abc", "https://x.org/y.pdf")));
        assert_ne!(c(&o("10.5555/abc", "")), c(&o("10.5555/abd", "")));
        assert!(c(&o("", "https://x.org/y.pdf")).is_some() && c(&o("", "")).is_none());
    }

    #[test]
    fn limpia_las_mas_viejas() {
        let dir = std::env::temp_dir().join(format!("rr-previas-{}", util::unico()));
        std::fs::create_dir_all(&dir).unwrap();
        for n in ["a", "b", "c"] {
            std::fs::write(dir.join(format!("{n}.pdf")), vec![0u8; 1000]).unwrap();
            std::fs::write(dir.join(format!("{n}.json")), b"{}").unwrap();
            std::thread::sleep(Duration::from_millis(20));
        }
        limpiar(&dir, 2500, 30, "");
        assert!(!dir.join("a.pdf").exists() && !dir.join("a.json").exists() && dir.join("b.pdf").exists());
        limpiar(&dir, 100, 30, "b");
        assert!(dir.join("b.pdf").exists() && !dir.join("c.pdf").exists());
    }
}
