//! Búsqueda a la vez en todas las bases elegidas: cada una con su plazo, fusión sin repetidos, orden y avisos.
use super::consulta::{self, Consulta, Entrada, Identificador};
use super::http;
use super::*;
use futures_util::future::{BoxFuture, Shared};
use futures_util::stream::{self, FuturesUnordered, StreamExt};

/// Lo que devuelve una búsqueda: el estado de cada base y las obras fusionadas.
#[derive(Default)]
pub struct Salida {
    pub estados: Vec<EstadoFuente>,
    pub obras: Vec<ObraFusionada>,
    /// La búsqueda en inglés que se usó en las bases que indexan en ese idioma.
    pub en_ingles: Option<String>,
    /// Identificadores pedidos que ninguna base conoce.
    pub no_encontradas: Vec<String>,
    /// Aviso para quien busca (p. ej. «no encontré esa referencia exacta»).
    pub aviso: Option<String>,
}

/// Función que recibe la lista fusionada hasta el momento.
pub type Parcial<'a> = dyn Fn(&[ObraFusionada]) + Sync + 'a;
/// Traducción al inglés de la búsqueda, que puede estar aún haciéndose: solo la esperan las bases que la necesitan.
pub type Traduccion = Shared<BoxFuture<'static, Option<String>>>;

/// Lo que acompaña a una búsqueda: a quién avisar y la traducción.
#[derive(Clone, Copy)]
pub struct Con<'a> {
    pub alerta: &'a (dyn Fn(&EstadoFuente) + Sync),
    pub parcial: Option<&'a Parcial<'a>>,
    pub traduccion: Option<&'a Traduccion>,
}

impl Con<'_> {
    pub fn nada() -> Con<'static> {
        Con { alerta: &|_| {}, parcial: None, traduccion: None }
    }
}

type Pedido<'a> = BoxFuture<'a, Result<ResFuente, http::ErrorFuente>>;

/// Plazo de las listas que acompañan a la principal de una base.
const PLAZO_EXTRA: Duration = Duration::from_secs(12);

async fn una_fuente(f: &http::Fuentes, c: &Cred, p: &Peticion, fu: Fuente, tr: Option<&Traduccion>) -> Result<ResFuente, http::ErrorFuente> {
    // las listas de apoyo solo tienen sentido en la primera página del orden «Mejores»
    let apoyo = p.orden == Orden::Mejores && p.pagina == 1;
    match fu {
        Fuente::OpenAlex => {
            let mut extra: Vec<Pedido> = vec![];
            if apoyo && openalex::pedir_lista_por_citas(c) {
                extra.push(Box::pin(openalex::buscar_citas(f, c, p)));
            }
            let idioma = consulta::idioma(&p.q);
            let vale = p.idiomas.is_empty() || p.idiomas.iter().any(|i| i == idioma);
            if apoyo && matches!(idioma, "es" | "pt") && vale {
                extra.push(Box::pin(openalex::buscar_idioma(f, c, p, idioma)));
            }
            if !p.paises.is_empty() {
                extra.push(Box::pin(openalex::buscar_revistas_del_pais(f, c, p)));
            }
            extra.extend(tr.filter(|_| apoyo && p.dos_idiomas).map(|t| en_ingles(f, c, p, fu, t)));
            con_listas(openalex::buscar(f, c, p), extra, PLAZO_EXTRA).await
        }
        Fuente::Crossref => {
            let mut extra: Vec<Pedido> = if apoyo { vec![Box::pin(crossref::buscar_citas(f, c, p))] } else { vec![] };
            extra.extend(tr.filter(|_| apoyo).map(|t| en_ingles(f, c, p, fu, t)));
            con_listas(crossref::buscar(f, c, p), extra, PLAZO_EXTRA).await
        }
        // con la búsqueda en español no encuentran casi nada: se les pide en inglés
        _ if fu.en_ingles() => {
            let en = match tr {
                Some(t) => t.clone().await,
                None => None,
            };
            let traducida = en.map(|q| Peticion { q, ..p.clone() });
            let q = traducida.as_ref().unwrap_or(p);
            let plazo = fu.tiempo();
            let r = tokio::time::timeout(plazo, async {
                match fu {
                    Fuente::PubMed => pubmed::buscar(f, c, q).await,
                    Fuente::EuropePmc => europepmc::buscar(f, c, q).await,
                    Fuente::Scopus => scopus::buscar(f, c, q).await,
                    Fuente::Wos => wos::buscar(f, c, q).await,
                    _ => arxiv::buscar(f, c, q).await,
                }
            });
            let mut r = r.await.unwrap_or(Err(http::ErrorFuente::Tiempo(plazo.as_secs())))?;
            if traducida.is_some() {
                r.obras.iter_mut().for_each(|o| o.lista = Lista::Ingles);
            }
            Ok(r)
        }
        Fuente::Doaj => con_listas(doaj::buscar(f, c, p), tr.filter(|_| p.dos_idiomas).map(|t| en_ingles(f, c, p, fu, t)).into_iter().collect(), PLAZO_EXTRA).await,
        Fuente::Scielo | Fuente::Redalyc | Fuente::SaludRegional => regional::buscar(f, c, p, fu).await,
        _ => Err(http::ErrorFuente::Respuesta("no es una base de búsqueda".into())),
    }
}

/// La misma búsqueda en inglés, como lista de apoyo: lo publicado en inglés no aparece con las palabras en español.
fn en_ingles<'a>(f: &'a http::Fuentes, c: &'a Cred, p: &'a Peticion, fu: Fuente, t: &'a Traduccion) -> Pedido<'a> {
    Box::pin(async move {
        let q = t.clone().await.ok_or(http::ErrorFuente::NoEncontrado)?;
        let p = Peticion { q, ..p.clone() };
        let mut r = match fu {
            Fuente::OpenAlex => openalex::buscar(f, c, &p).await?,
            Fuente::Doaj => doaj::buscar(f, c, &p).await?,
            _ => crossref::buscar(f, c, &p).await?,
        };
        r.obras.iter_mut().for_each(|o| o.lista = Lista::Ingles);
        Ok(r)
    })
}

/// Pide a la vez la lista principal de una base y las de apoyo. Si falla una de apoyo no pasa nada: son un extra y tienen
/// su propio plazo para que nunca estropeen la principal.
async fn con_listas(principal: impl std::future::Future<Output = Result<ResFuente, http::ErrorFuente>>, apoyo: Vec<Pedido<'_>>, plazo: Duration) -> Result<ResFuente, http::ErrorFuente> {
    let apoyo = futures_util::future::join_all(apoyo.into_iter().map(|x| tokio::time::timeout(plazo, x)));
    let (a, b) = tokio::join!(principal, apoyo);
    let mut r = a?;
    for x in b.into_iter().flatten().flatten() {
        r.estado.consulta_enviada = format!("{} | {}", r.estado.consulta_enviada, x.estado.consulta_enviada);
        r.obras.extend(x.obras);
    }
    r.estado.recibidos = r.obras.len();
    Ok(r)
}

/// Consulta una base con su tiempo máximo; nunca falla: el error queda en el estado.
pub async fn consultar(f: &http::Fuentes, c: &Cred, p: &Peticion, fu: Fuente, tr: Option<&Traduccion>) -> (EstadoFuente, Vec<ObraFuente>) {
    let con_clave = !c.openalex_clave.is_empty();
    // las que indexan en inglés esperan la traducción; su tiempo empieza a contar después
    if let Some(t) = tr.filter(|_| fu.en_ingles() && c.vale(fu)) {
        t.clone().await;
    }
    let inicio = std::time::Instant::now();
    // donde el acceso abierto no se puede filtrar, se dice en vez de devolver resultados sin filtrar
    let no_sabe = if p.abierto && matches!(fu, Fuente::Crossref | Fuente::Wos) {
        "si una obra es de acceso abierto"
    } else if !p.paises.is_empty() && !regional::sabe_el_pais(fu) {
        "de qué país es una obra"
    } else {
        ""
    };
    if !no_sabe.is_empty() {
        let mut e = EstadoFuente::nuevo(fu);
        e.estado = "desactivada".into();
        e.mensaje = format!("{} no indica {no_sabe}; no se consulta con ese filtro.", fu.nombre());
        return (e, vec![]);
    }
    let plazo = fu.tiempo() + if tr.is_some() && (fu == Fuente::Crossref || p.dos_idiomas) { PLAZO_EXTRA } else { Duration::ZERO };
    let r = match tokio::time::timeout(plazo, una_fuente(f, c, p, fu, tr)).await {
        Ok(r) => r,
        Err(_) => Err(http::ErrorFuente::Tiempo(plazo.as_secs())),
    };
    let ms = inicio.elapsed().as_millis() as u64;
    match r {
        Ok(mut r) => {
            r.estado.ms = ms;
            // Crossref, DOAJ y arXiv no entienden comillas, NOT o los campos: se comprueba aquí lo que se pidió
            if matches!(fu, Fuente::Crossref | Fuente::Doaj) {
                let q = Consulta::leer(&p.q);
                r.obras.retain(|o| o.lista == Lista::Ingles || q.cumple(&o.referencia.titulo, &o.referencia.resumen, &o.referencia.autores, &o.referencia.revista));
                r.estado.recibidos = r.obras.len();
            }
            (r.estado, r.obras)
        }
        Err(e) => {
            let mut est = EstadoFuente::nuevo(fu);
            est.estado = e.estado().into();
            est.mensaje = mensaje_error(fu, &e, con_clave);
            est.ms = ms;
            (est, vec![])
        }
    }
}

/// Todos los resultados de una base, página a página, hasta `max`. `avance(van, total)` devuelve false para parar.
/// Si una página falla se intenta otra vez; si vuelve a fallar, se queda con lo que haya y el estado lo dice.
pub async fn traer_todo(f: &http::Fuentes, c: &Cred, p: &Peticion, fu: Fuente, tr: Option<&Traduccion>, max: usize, avance: &(dyn Fn(usize, usize) -> bool + Sync)) -> (EstadoFuente, Vec<Referencia>) {
    // por relevancia: el orden «Mejores» mezcla listas de apoyo que no son la búsqueda
    let mut p = Peticion { orden: Orden::Relevancia, por_fuente: if fu == Fuente::EuropePmc { 15 } else { 50 }, pagina: 1, sin_cache: true, ..p.clone() };
    let mut estado = EstadoFuente::nuevo(fu);
    let mut listas = vec![vec![]];
    let mut vistas = std::collections::HashSet::new();
    loop {
        let (mut e, mut obras) = consultar(f, c, &p, fu, tr).await;
        if e.estado != "ok" && e.estado != "desactivada" {
            tokio::time::sleep(Duration::from_secs(2)).await;
            (e, obras) = consultar(f, c, &p, fu, tr).await;
        }
        let bien = e.estado == "ok";
        if p.pagina == 1 {
            estado = e;
        } else if !bien {
            estado.mensaje = format!("Se paró en la página {}: {}", p.pagina, e.mensaje);
        }
        let vacia = obras.is_empty() && !matches!(fu, Fuente::Crossref | Fuente::Doaj); // estas dos filtran aquí
        for o in obras {
            if vistas.insert((o.referencia.doi.clone(), fusion::norm_titulo(&o.referencia.titulo))) {
                listas[0].push(o);
            }
        }
        let hasta = (estado.total as usize).min(max);
        let pedidos = p.pagina as usize * p.por_fuente;
        if !bien || vacia || pedidos >= hasta || !avance(listas[0].len().min(hasta), hasta) {
            break;
        }
        p.pagina += 1;
    }
    filtrar(&mut listas, &p);
    let mut refs: Vec<Referencia> = listas.remove(0).into_iter().filter(|o| !p.abierto || o.abierto).map(|o| o.referencia).collect();
    refs.truncate(max);
    estado.recibidos = refs.len();
    (estado, refs)
}

/// Espera máxima a las bases lentas cuando ya respondieron tres.
const GRACIA: Duration = Duration::from_secs(6);

/// Filtros que algunas bases no aplican por sí mismas (años e idioma).
fn filtrar(listas: &mut [Vec<ObraFuente>], p: &Peticion) {
    for l in listas.iter_mut() {
        l.retain(|o| {
            let anio_ok = o.referencia.anio.map(|a| p.desde.map(|d| a >= d).unwrap_or(true) && p.hasta.map(|h| a <= h).unwrap_or(true)).unwrap_or(true);
            // Crossref no dice el idioma: se ve en el título, si está claro
            let suyo = if o.idioma.is_empty() && o.fuente == Fuente::Crossref { consulta::idioma(&o.referencia.titulo) } else { &o.idioma };
            let idioma_ok = p.idiomas.is_empty() || suyo.is_empty() || p.idiomas.iter().any(|i| i.eq_ignore_ascii_case(suyo));
            anio_ok && idioma_ok
        });
    }
}

/// Une las listas, mide cuánto de la búsqueda hay en cada obra y las ordena.
fn componer(listas: &[Vec<ObraFuente>], p: &Peticion, terminos: &[Vec<String>]) -> Vec<ObraFusionada> {
    let mut copia = listas.to_vec();
    filtrar(&mut copia, p);
    let mut v = fusion::fusionar(copia, p.orden, crate::util::este_anio());
    for o in v.iter_mut() {
        // en el idioma de la búsqueda o en inglés, el que mejor encaje
        o.cobertura = terminos.iter().filter(|t| !t.is_empty()).map(|t| consulta::cobertura(t, &o.referencia.titulo, &o.referencia.resumen)).reduce(f64::max);
    }
    if p.abierto {
        v.retain(|o| o.abierto);
    }
    fusion::reordenar(&mut v, p.orden, crate::util::este_anio());
    v
}

/// Busca a la vez en las bases de `p.fuentes`, fusiona y ordena. `con.alerta` se llama cada vez que una base responde y
/// `con.parcial`, con la lista fusionada hasta ese momento (la interfaz la muestra sin esperar a la base más lenta).
pub async fn buscar_en_todas(f: &http::Fuentes, c: &Cred, p: &Peticion, con: Con<'_>) -> Salida {
    let mut pendientes: FuturesUnordered<_> = p.fuentes.iter().map(|&fu| consultar(f, c, p, fu, con.traduccion)).collect();
    let mut estados: Vec<EstadoFuente> = vec![];
    let mut listas: Vec<Vec<ObraFuente>> = vec![];
    let mut terminos = vec![Consulta::leer(&p.q).terminos()];
    let mut en_ingles = None;
    loop {
        // con 3 bases ya respondidas no se espera más de GRACIA a las lentas (Europe PMC y arXiv tardan 10–30 s): se
        // muestran sin ellas y su estado lo dice
        let siguiente = if estados.len() >= 3 && !p.sin_gracia {
            match tokio::time::timeout(GRACIA, pendientes.next()).await {
                Ok(x) => x,
                Err(_) => {
                    let faltan: Vec<Fuente> = p.fuentes.iter().copied().filter(|fu| !estados.iter().any(|e| e.fuente == *fu)).collect();
                    for fu in faltan {
                        let mut e = EstadoFuente::nuevo(fu);
                        e.estado = "error".into();
                        e.mensaje = format!("{} tardó más de {} s y se muestran los resultados sin ella.", fu.nombre(), GRACIA.as_secs());
                        e.ms = GRACIA.as_millis() as u64;
                        (con.alerta)(&e);
                        estados.push(e);
                    }
                    break;
                }
            }
        } else {
            pendientes.next().await
        };
        let Some((e, obras)) = siguiente else { break };
        (con.alerta)(&e);
        estados.push(e);
        listas.push(obras);
        if en_ingles.is_none() {
            en_ingles = con.traduccion.and_then(|t| t.peek().cloned().flatten());
            if let Some(q) = &en_ingles {
                terminos.push(Consulta::leer(q).terminos());
            }
        }
        if let Some(parcial) = con.parcial {
            if !pendientes.is_empty() {
                parcial(&componer(&listas, p, &terminos));
            }
        }
    }
    drop(pendientes);
    estados.sort_by_key(|e| e.fuente);
    let mut obras = componer(&listas, p, &terminos);
    let (de_crossref, inexistentes) = tokio::join!(lo_de_crossref(f, c, &obras), no_registrados(f, &obras));
    aplicar(&mut obras, de_crossref);
    for o in obras.iter_mut().take(PRIMERAS) {
        if inexistentes.contains(&o.referencia.doi) {
            o.estado_doi = EstadoDoi::NoExiste;
        }
    }
    // las citas que se completaron cambian el impacto: se reordena (las retractadas siguen al final)
    fusion::reordenar(&mut obras, p.orden, crate::util::este_anio());
    Salida { estados, obras, en_ingles, ..Default::default() }
}

/// Obras de las que se completan avisos y existencia del DOI antes de mostrar la lista.
const PRIMERAS: usize = 25;

/// Las bases a veces listan DOI que no están registrados (en la evaluación, unos 3 de cada 1000). Para las primeras obras
/// con DOI sin comprobar se pregunta a doi.org (una petición por cada 20 DOI, caché de 30 días). Es un extra: si doi.org
/// no responde, no se dice nada (nunca se marca «no existe» por un fallo).
async fn no_registrados(f: &http::Fuentes, obras: &[ObraFusionada]) -> Vec<String> {
    let dois: Vec<String> = obras.iter().take(PRIMERAS).filter(|o| o.estado_doi == EstadoDoi::SinComprobar && !o.referencia.doi.is_empty()).map(|o| o.referencia.doi.clone()).collect();
    if dois.is_empty() {
        return vec![];
    }
    let Ok(r) = tokio::time::timeout(Duration::from_secs(6), verificar::existen(f, &dois)).await else { return vec![] };
    r.into_iter().filter(|(_, e)| matches!(e, Ok(verificar::Existe::No))).map(|(d, _)| d).collect()
}

/// Las obras que Crossref no entregó (PubMed, Europe PMC, DOAJ, arXiv, OpenAlex) se consultan en Crossref, que trae las
/// retractaciones de Retraction Watch, el número de citas y el apellido de cada autor: una sola petición para las primeras. Es un extra: si falla, no
/// pasa nada y nunca se espera más de 8 s.
async fn lo_de_crossref(f: &http::Fuentes, c: &Cred, obras: &[ObraFusionada]) -> Vec<crossref::DeCrossref> {
    let dois: Vec<String> = obras.iter().take(2 * PRIMERAS).filter(|o| !o.referencia.doi.is_empty() && !o.fuentes.contains(&Fuente::Crossref)).map(|o| o.referencia.doi.clone()).collect();
    match tokio::time::timeout(Duration::from_secs(8), crossref::completar(f, c, &dois)).await {
        Ok(Ok(v)) => v,
        _ => vec![],
    }
}

fn aplicar(obras: &mut [ObraFusionada], datos: Vec<crossref::DeCrossref>) {
    for x in datos {
        let Some(o) = obras.iter_mut().find(|o| o.referencia.doi == x.doi) else { continue };
        o.citas = o.citas.max(x.citas);
        if !x.autores.is_empty() && fusion::similitud(&o.referencia.titulo, &x.titulo) >= 0.85 {
            o.referencia.autores = x.autores;
        }
        for a in x.avisos {
            if !o.avisos.iter().any(|x| x.tipo == a.tipo && x.doi_aviso == a.doi_aviso) {
                o.retractado |= a.tipo == "retraction" || a.tipo == "withdrawal";
                o.avisos.push(a);
            }
        }
    }
}

// ---------------------------------------------------------------- identificadores y referencias pegadas

/// Obras de una lista de DOI, PMID, PMCID o arXiv, en el orden en que se escribieron.
pub async fn buscar_identificadores(f: &http::Fuentes, c: &Cred, ids: &[Identificador]) -> Salida {
    let ids: Vec<Identificador> = ids.iter().take(100).cloned().collect();
    let r: Vec<_> = stream::iter(ids).map(|i| async move { (ficha::obtener(f, c, &i).await, i) }).buffered(4).collect().await;
    let mut s = Salida::default();
    for (x, i) in r {
        match x {
            Ok(fi) => s.obras.push(fi.como_resultado()),
            Err(e) => s.no_encontradas.push(format!("{}: {e}", escrito(&i))),
        }
    }
    s
}

fn escrito(i: &Identificador) -> String {
    match i {
        Identificador::Doi(d) => d.clone(),
        Identificador::Pmid(p) => format!("PMID {p}"),
        Identificador::Pmcid(p) => p.clone(),
        Identificador::Arxiv(a) => format!("arXiv:{a}"),
        Identificador::Isbn(i) => format!("ISBN {i}"),
    }
}

/// Cuánto se parece una obra a la referencia escrita: título, año y primer autor (de 0 a 1).
fn parecido_a_cita(cita: &str, r: &Referencia) -> f64 {
    let llano = fusion::norm_titulo(cita);
    let pegado = llano.replace(' ', "");
    let palabras: Vec<String> = fusion::norm_titulo(&r.titulo).split_whitespace().filter(|p| p.chars().count() > 3).map(String::from).collect();
    if palabras.is_empty() {
        return 0.0;
    }
    let t = palabras.iter().filter(|p| pegado.contains(p.as_str())).count() as f64 / palabras.len() as f64;
    // un título que está entero dentro de otro más largo («Life») no basta: cuenta cuánto de la cita explica
    let seguido = llano.contains(&fusion::norm_titulo(&r.titulo)) && palabras.len() >= 3;
    let anio = r.anio.map(|a| cita.contains(&a.to_string())).unwrap_or(false);
    let ap = fusion::norm_titulo(r.autores.split([',', ';']).next().unwrap_or(""));
    let autor = !ap.is_empty() && llano.contains(&ap);
    0.6 * t * if seguido || palabras.len() >= 4 { 1.0 } else { 0.6 } + 0.2 * f64::from(u8::from(anio)) + 0.2 * f64::from(u8::from(autor))
}

/// Busca la obra de una referencia completa (en cualquier estilo): Crossref por el texto entero y, si no aparece,
/// OpenAlex por el título.
pub async fn buscar_cita(f: &http::Fuentes, c: &Cred, cita: &str, con: Con<'_>) -> Salida {
    const BUENO: f64 = 0.75;
    let texto: String = cita.chars().take(400).collect();
    let pet = http::Pet::nueva(Fuente::Crossref, format!("{}/works", f.urls.crossref))
        .param("query.bibliographic", texto)
        .param("rows", "15")
        .param("select", crossref::SELECCION)
        .secreto("mailto", &c.correo)
        .vigencia(7 * 86_400);
    let mut s = Salida::default();
    let mut listas = vec![];
    let mut e = EstadoFuente::nuevo(Fuente::Crossref);
    e.consulta_enviada = pet.enviada();
    match f.pedir(&pet).await.and_then(|r| r.json()) {
        Ok(v) => {
            let (_, obras) = crossref::convertir(&v, true, 0);
            e.recibidos = obras.len();
            e.total = obras.len() as u64;
            listas.push(obras);
        }
        Err(x) => {
            e.estado = x.estado().into();
            e.mensaje = x.mensaje("Crossref");
        }
    }
    (con.alerta)(&e);
    s.estados.push(e);
    let hay = |l: &[Vec<ObraFuente>]| l.iter().flatten().any(|o| parecido_a_cita(cita, &o.referencia) >= BUENO);
    if !hay(&listas) {
        if let Some(t) = verificar::titulo_apa(cita) {
            let p = Peticion { q: format!("título:\"{t}\""), por_fuente: 10, fuentes: vec![Fuente::OpenAlex], orden: Orden::Relevancia, ..Default::default() };
            let (e, obras) = consultar(f, c, &p, Fuente::OpenAlex, None).await;
            (con.alerta)(&e);
            s.estados.push(e);
            listas.push(obras);
        }
    }
    let exacta = hay(&listas);
    s.obras = fusion::fusionar(listas, Orden::Relevancia, crate::util::este_anio());
    s.obras.sort_by(|a, b| parecido_a_cita(cita, &b.referencia).total_cmp(&parecido_a_cita(cita, &a.referencia)));
    if exacta {
        s.obras.retain(|o| parecido_a_cita(cita, &o.referencia) >= BUENO);
    } else if !s.obras.is_empty() {
        s.obras.truncate(10);
        s.aviso = Some("No encontré esa referencia exacta: estas obras son las que más se le parecen.".into());
    }
    s
}

/// Punto de entrada: según lo escrito, va directo a la obra, busca la referencia o hace una búsqueda por temas.
pub async fn buscar(f: &http::Fuentes, c: &Cred, p: &Peticion, con: Con<'_>) -> Salida {
    match consulta::reconocer(&p.q) {
        Entrada::Identificadores(v) => buscar_identificadores(f, c, &v).await,
        Entrada::Cita(t) => buscar_cita(f, c, &t, con).await,
        Entrada::Temas => buscar_en_todas(f, c, p, con).await,
    }
}

#[cfg(test)]
mod pruebas;
