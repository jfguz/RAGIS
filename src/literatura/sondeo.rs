//! Sondeo de las bases: una consulta mínima a cada una y la comprobación de doi.org con un DOI real y uno inventado.
//! Lo usan `rust-ragis fuentes`, el botón «Probar fuentes» de Ajustes y la comprobación de Salud.
use super::http::Fuentes;
use super::verificar::{existen, Existe};
use super::{consultar, Cred, Fuente, Peticion};
use serde::Serialize;

#[derive(Serialize, Clone, Debug)]
pub struct Sondeo {
    pub fuente: String,
    pub nombre: String,
    /// ok | error | limitada | sin_clave | desactivada
    pub estado: String,
    pub ms: u64,
    pub total: u64,
    pub detalle: String,
}

/// DOI real y estable (se usa solo para comprobar que doi.org responde).
pub const DOI_REAL: &str = "10.1037/0022-0167.53.1.80";

pub async fn sondear(f: &Fuentes, c: &Cred, fuentes: &[Fuente]) -> Vec<Sondeo> {
    use futures_util::stream::{FuturesUnordered, StreamExt};
    let p = Peticion { q: "education".into(), por_fuente: 1, sin_cache: true, ..Default::default() };
    let mut pend: FuturesUnordered<_> = fuentes.iter().map(|&fu| consultar(f, c, &p, fu, None)).collect();
    let mut v: Vec<Sondeo> = vec![];
    while let Some((e, _)) = pend.next().await {
        v.push(Sondeo {
            fuente: e.fuente.id().into(),
            nombre: e.nombre.into(),
            detalle: if e.estado == "ok" { format!("{} resultados en total", e.total) } else { e.mensaje.clone() },
            estado: e.estado,
            ms: e.ms,
            total: e.total,
        });
    }
    drop(pend);
    v.sort_by_key(|s| Fuente::desde_id(&s.fuente));
    // doi.org: uno real y uno inventado (el inventado debe salir como «no existe»)
    let inicio = std::time::Instant::now();
    let falso = format!("10.5555/ragis-no-existe-{}", crate::util::unico());
    let r = existen(f, &[DOI_REAL.to_string(), falso.clone()]).await;
    let ms = inicio.elapsed().as_millis() as u64;
    let (real, inventado) = (r.get(DOI_REAL), r.get(&falso));
    let (estado, detalle) = match (real, inventado) {
        (Some(Ok(Existe::Si(ra))), Some(Ok(Existe::No))) => ("ok", format!("un DOI real existe (agencia {ra}) y uno inventado no")),
        (Some(Err(e)), _) | (_, Some(Err(e))) => (e.estado(), e.mensaje("doi.org")),
        _ => ("error", "doi.org no distinguió un DOI real de uno inventado".to_string()),
    };
    v.push(Sondeo { fuente: "doiorg".into(), nombre: "doi.org".into(), estado: estado.into(), ms, total: 0, detalle });
    v
}
