//! La búsqueda, artículo por artículo: sirve para leerlos uno a uno en vez de quedarse con los pasajes más cercanos de todos.
use super::resumenes::Resumenes;
use super::{indice, normalizar, por_palabras};
use crate::biblioteca::{self, Pasaje};
use crate::estado::App;
use crate::texto;
use crate::util::{malo, Res};
use std::collections::{HashMap, HashSet};
use std::sync::Arc;

/// Un artículo con sus pasajes más cercanos a la pregunta, en el orden en que se leen.
pub struct PorArticulo {
    pub doc_id: i64,
    pub parecido: f32,
    pub pasajes: Vec<Pasaje>,
}

/// Los mejores pasajes de un artículo y los que vienen detrás, por orden de cercanía.
struct Elegidos {
    doc: i64,
    parecido: f32,
    ids: Vec<i64>,
    siguen: Vec<i64>,
    repuesto: Vec<i64>,
}

/// Pasajes entre los que se busca con qué llenar el sitio de un resumen repetido en otro idioma.
const REPUESTO: usize = 6;

/// Todos los artículos, del más cercano a la pregunta al más lejano, con sus `n` mejores pasajes.
pub async fn por_articulo(app: &Arc<App>, pregunta: &str, docs: Vec<i64>, n: usize) -> Res<Vec<PorArticulo>> {
    por_articulo_y(app, pregunta, docs, n, 0, |_, _| vec![]).await
}

/// Lo mismo, y además los que `mas` escoja entre los `otros` siguientes de cada artículo: recibe los elegidos y esos, por orden de cercanía.
pub async fn por_articulo_y(app: &Arc<App>, pregunta: &str, docs: Vec<i64>, n: usize, otros: usize, mas: impl Fn(&[Pasaje], Vec<Pasaje>) -> Vec<Pasaje> + Send + 'static) -> Res<Vec<PorArticulo>> {
    let filtro: Option<HashSet<i64>> = if docs.is_empty() { app.bd(|c| Ok(biblioteca::solo_literatura(c)?)).await? } else { Some(docs.into_iter().collect()) };
    let ind = indice(app).await?;
    if ind.is_empty() {
        return Err(malo("Para preguntar a fondo hace falta la búsqueda por significado, y tus documentos aún no están preparados."));
    }
    let mut q = app.ia("").vectores(&[pregunta.to_string()]).await.map_err(crate::util::externo)?.pop().unwrap_or_default();
    normalizar(&mut q);
    if q.len() != ind.dim {
        return Err(malo("Cambió el modelo de búsqueda y tus documentos se están preparando otra vez: prueba en unos minutos."));
    }
    // un nombre o una sigla de la pregunta («PIL») que el significado no ve
    let (fts, f2) = (texto::consulta_exacta(pregunta), filtro.clone());
    let exactos: HashSet<i64> = app.bd(move |c| Ok(por_palabras(c, fts, f2.as_ref())?)).await?.into_iter().collect();
    let duenno: HashMap<i64, i64> = ind.ids.iter().copied().zip(ind.docs.iter().copied()).collect();
    let mut de: HashMap<i64, Vec<(i64, f32)>> = HashMap::new();
    for (id, x) in ind.buscar(&q, ind.len(), filtro.as_ref()) {
        de.entry(duenno[&id]).or_default().push((id, x)); // ya vienen de mayor a menor
    }
    let mut v: Vec<Elegidos> = de
        .into_iter()
        .map(|(doc, ps)| {
            let mut ids: Vec<i64> = ps.iter().take(n).map(|x| x.0).collect();
            if let Some(e) = ps.iter().skip(n).find(|x| exactos.contains(&x.0)) {
                ids.push(e.0);
            }
            let siguen = ps.iter().skip(n).take(otros).map(|x| x.0).filter(|x| !ids.contains(x)).collect();
            let repuesto = ps.iter().skip(n).take(REPUESTO).map(|x| x.0).filter(|x| !ids.contains(x)).collect();
            Elegidos { doc, parecido: ps[0].1, ids, siguen, repuesto }
        })
        .collect();
    v.sort_by(|a, b| b.parecido.total_cmp(&a.parecido).then(a.doc.cmp(&b.doc)));
    app.bd(move |c| {
        let mut sal = vec![];
        for Elegidos { doc: doc_id, parecido, mut ids, mut siguen, repuesto } in v {
            let mut vistos = Resumenes::default();
            let antes = ids.len();
            let sirven = |c: &rusqlite::Connection, ids: &[i64], vistos: &mut Resumenes| -> Res<Vec<i64>> { Ok(biblioteca::pasajes_por_id(c, ids)?.iter().filter(|p| !vistos.repite(p)).map(|p| p.id).collect()) };
            ids = sirven(c, &ids, &mut vistos)?;
            if ids.len() < antes {
                let mas = sirven(c, &repuesto, &mut vistos)?;
                ids.extend(mas.into_iter().take(antes - ids.len()));
                siguen.retain(|x| !ids.contains(x));
            }
            if !siguen.is_empty() {
                let resto = biblioteca::pasajes_por_id(c, &siguen)?.into_iter().filter(|p| !vistos.repite(p)).collect();
                ids.extend(mas(&biblioteca::pasajes_por_id(c, &ids)?, resto).iter().map(|p| p.id));
            }
            ids.sort_unstable(); // en el orden del artículo
            sal.push(PorArticulo { doc_id, parecido, pasajes: biblioteca::pasajes_por_id(c, &ids)? });
        }
        Ok(sal)
    })
    .await
}
