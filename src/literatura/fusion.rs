//! Fusión de los resultados de varias bases: quita los repetidos (mismo DOI, PMID, PMCID, arXiv o mismo título,
//! año y primer autor), mezcla los campos de cada obra y la ordena con una fórmula visible.
use super::{AvisoEditorial, EstadoDoi, Fuente, Ids, Lista, ObraFuente, ObraFusionada, Orden};
use crate::texto;
use std::collections::{HashMap, HashSet};

/// «arXiv:2101.00001v2» → «2101.00001».
pub fn norm_arxiv(a: &str) -> String {
    let a = a.trim().to_lowercase();
    let a = a.trim_start_matches("arxiv:").to_string();
    match a.rfind('v') {
        Some(i) if i > 0 && i + 1 < a.len() && a[i + 1..].chars().all(|c| c.is_ascii_digit()) => a[..i].to_string(),
        _ => a,
    }
}

/// Título para comparar: sin etiquetas, tildes ni signos, con espacios simples.
pub fn norm_titulo(t: &str) -> String {
    let limpio = super::xml::sin_etiquetas(t);
    texto::normalizar(&limpio).chars().map(|c| if c.is_alphanumeric() { c } else { ' ' }).collect::<String>().split_whitespace().collect::<Vec<_>>().join(" ")
}

fn trigramas(s: &str) -> HashSet<[char; 3]> {
    let c: Vec<char> = s.chars().collect();
    c.windows(3).map(|w| [w[0], w[1], w[2]]).collect()
}

fn jaccard(a: &HashSet<[char; 3]>, b: &HashSet<[char; 3]>) -> f64 {
    if a.is_empty() || b.is_empty() {
        return 0.0;
    }
    let i = a.intersection(b).count() as f64;
    i / (a.len() as f64 + b.len() as f64 - i)
}

/// Parecido de dos títulos (0 a 1): Jaccard de trigramas de caracteres; si uno tiene subtítulo y el otro no, se
/// compara también la parte anterior a «:».
pub fn similitud(a: &str, b: &str) -> f64 {
    let (na, nb) = (norm_titulo(a), norm_titulo(b));
    let mut mejor = jaccard(&trigramas(&na), &trigramas(&nb));
    let cabeza = |t: &str| norm_titulo(t.split(':').next().unwrap_or(t));
    let (ca, cb) = (cabeza(a), cabeza(b));
    if (ca != na || cb != nb) && !ca.is_empty() && !cb.is_empty() {
        mejor = mejor.max(jaccard(&trigramas(&ca), &trigramas(&cb)));
    }
    mejor
}

fn primer_apellido(autores: &str) -> String {
    let a = autores.split(';').next().unwrap_or("").trim();
    texto::normalizar(a.split(',').next().unwrap_or("")).chars().filter(|c| c.is_alphanumeric()).collect()
}

struct Uf {
    p: Vec<usize>,
}

impl Uf {
    fn nuevo(n: usize) -> Uf {
        Uf { p: (0..n).collect() }
    }
    fn raiz(&mut self, mut x: usize) -> usize {
        while self.p[x] != x {
            self.p[x] = self.p[self.p[x]];
            x = self.p[x];
        }
        x
    }
    fn unir(&mut self, a: usize, b: usize) {
        let (ra, rb) = (self.raiz(a), self.raiz(b));
        if ra != rb {
            self.p[rb.max(ra)] = ra.min(rb);
        }
    }
}

/// Prioridad de cada base para los metadatos (menor = antes).
fn rango_meta(f: Fuente) -> u8 {
    match f {
        Fuente::Crossref => 0,
        Fuente::PubMed => 1,
        Fuente::EuropePmc => 2,
        f if f.por_openalex() => 3,
        Fuente::Doaj => 4,
        Fuente::DataCite => 5,
        Fuente::Wos => 5,
        Fuente::Scopus => 6,
        Fuente::Arxiv => 6,
        _ => 9,
    }
}

fn rango_autores(f: Fuente) -> u8 {
    match f {
        Fuente::Crossref => 0,
        Fuente::PubMed => 1,
        f if f.por_openalex() => 2,
        Fuente::EuropePmc => 3,
        Fuente::Doaj => 4,
        Fuente::DataCite => 5,
        Fuente::Wos => 5,
        Fuente::Arxiv => 7,
        // Scopus solo da el primero
        _ => 9,
    }
}

fn rango_resumen(f: Fuente) -> u8 {
    match f {
        Fuente::PubMed => 0,
        Fuente::EuropePmc => 1,
        Fuente::Crossref => 2,
        f if f.por_openalex() => 3,
        Fuente::Doaj => 5,
        Fuente::DataCite => 6,
        Fuente::Arxiv => 7,
        _ => 9,
    }
}

fn rango_pdf(f: Fuente) -> u8 {
    match f {
        Fuente::EuropePmc => 0,
        f if f.por_openalex() => 1,
        Fuente::Arxiv => 2,
        Fuente::Doaj => 4,
        _ => 9,
    }
}

/// ¿Son la misma obra por título, año y primer autor? (se usa cuando no comparten ningún identificador)
fn mismo_trabajo(a: &ObraFuente, b: &ObraFuente, ta: &(String, HashSet<[char; 3]>), tb: &(String, HashSet<[char; 3]>)) -> bool {
    if a.preprint != b.preprint {
        return false; // un preprint y su versión publicada no se unen sin un identificador común: no se adivina
    }
    if let (Some(x), Some(y)) = (a.referencia.anio, b.referencia.anio) {
        if (x - y).abs() > 1 {
            return false;
        }
    }
    let (aa, ab) = (primer_apellido(&a.referencia.autores), primer_apellido(&b.referencia.autores));
    if !aa.is_empty() && !ab.is_empty() && aa != ab {
        return false;
    }
    let palabras = ta.0.split_whitespace().count().min(tb.0.split_whitespace().count());
    if palabras <= 2 && (aa.is_empty() || ab.is_empty()) {
        return false; // títulos genéricos («Editorial», «Introduction»): solo con el mismo primer autor
    }
    let parecido = ta.0 == tb.0 || jaccard(&ta.1, &tb.1) >= 0.92;
    parecido && !ta.0.is_empty()
}

/// Une las listas de cada base en obras únicas y las ordena.
pub fn fusionar(listas: Vec<Vec<ObraFuente>>, orden: Orden, anio_actual: i64) -> Vec<ObraFusionada> {
    let obras: Vec<ObraFuente> = listas.into_iter().flatten().collect();
    let n = obras.len();
    let mut uf = Uf::nuevo(n);
    // 1) identificadores
    let mut vistos: HashMap<(&'static str, String), usize> = HashMap::new();
    for (i, o) in obras.iter().enumerate() {
        let claves = [("doi", texto::limpiar_doi(&o.referencia.doi)), ("pmid", o.ids.pmid.trim().to_string()), ("pmcid", o.ids.pmcid.trim().to_uppercase()), ("arxiv", norm_arxiv(&o.ids.arxiv))];
        for (k, v) in claves {
            if v.is_empty() {
                continue;
            }
            if let Some(&j) = vistos.get(&(k, v.clone())) {
                uf.unir(i, j);
            } else {
                vistos.insert((k, v), i);
            }
        }
    }
    // 2) título, año y primer autor (con la garantía de no juntar dos DOI distintos)
    let tit: Vec<(String, HashSet<[char; 3]>)> = obras.iter().map(|o| {
        let t = norm_titulo(&o.referencia.titulo);
        let g = trigramas(&t);
        (t, g)
    }).collect();
    let mut dois: HashMap<usize, HashSet<String>> = HashMap::new();
    for (i, o) in obras.iter().enumerate() {
        let r = uf.raiz(i);
        let d = texto::limpiar_doi(&o.referencia.doi);
        if !d.is_empty() {
            dois.entry(r).or_default().insert(d);
        }
    }
    // todos los pares (como mucho unos cientos de obras): las comprobaciones baratas descartan casi todos
    let mut pares: Vec<(usize, usize)> = vec![];
    for i in 0..n {
        for j in i + 1..n {
            pares.push((i, j));
        }
    }
    for (i, j) in pares {
        let (ri, rj) = (uf.raiz(i), uf.raiz(j));
        if ri == rj {
            continue;
        }
        if !mismo_trabajo(&obras[i], &obras[j], &tit[i], &tit[j]) {
            continue;
        }
        let vacio = HashSet::new();
        let (di, dj) = (dois.get(&ri).unwrap_or(&vacio), dois.get(&rj).unwrap_or(&vacio));
        if di.union(dj).count() > 1 {
            continue;
        }
        let mut u = di.clone();
        u.extend(dj.iter().cloned());
        uf.unir(i, j);
        let r = uf.raiz(i);
        dois.remove(&ri);
        dois.remove(&rj);
        if !u.is_empty() {
            dois.insert(r, u);
        }
    }
    // 3) grupos en el orden de aparición
    let mut grupos: Vec<Vec<usize>> = vec![];
    let mut indice: HashMap<usize, usize> = HashMap::new();
    for i in 0..n {
        let r = uf.raiz(i);
        let g = *indice.entry(r).or_insert_with(|| {
            grupos.push(vec![]);
            grupos.len() - 1
        });
        grupos[g].push(i);
    }
    let mut fusionadas: Vec<ObraFusionada> = grupos.iter().map(|g| mezclar(&g.iter().map(|&i| &obras[i]).collect::<Vec<_>>(), anio_actual)).collect();
    puntuar(&mut fusionadas, orden);
    fusionadas
}

fn primero<T: AsRef<str>>(v: &[&ObraFuente], rango: fn(Fuente) -> u8, campo: impl Fn(&ObraFuente) -> T) -> String {
    let mut orden: Vec<&&ObraFuente> = v.iter().collect();
    orden.sort_by_key(|o| rango(o.fuente));
    orden.into_iter().map(|o| campo(o).as_ref().trim().to_string()).find(|s| !s.is_empty()).unwrap_or_default()
}

fn mezclar(g: &[&ObraFuente], anio_actual: i64) -> ObraFusionada {
    let anio = {
        let mut o: Vec<&&ObraFuente> = g.iter().collect();
        o.sort_by_key(|x| rango_meta(x.fuente));
        o.iter().find_map(|x| x.referencia.anio)
    };
    let mut ids = Ids::default();
    for o in g {
        for (dst, src) in [(&mut ids.doi, &o.ids.doi), (&mut ids.pmid, &o.ids.pmid), (&mut ids.pmcid, &o.ids.pmcid), (&mut ids.arxiv, &o.ids.arxiv), (&mut ids.openalex, &o.ids.openalex)] {
            if dst.is_empty() && !src.is_empty() {
                *dst = src.clone();
            }
        }
    }
    let doi = primero(g, rango_meta, |o| texto::limpiar_doi(&o.referencia.doi));
    ids.doi = doi.clone();
    let mut posiciones: Vec<(Fuente, u32)> = g.iter().map(|o| (o.fuente, o.puesto)).collect();
    posiciones.sort_by_key(|(f, p)| (rango_meta(*f), *p));
    posiciones.dedup_by_key(|(f, _)| *f);
    let mut rangos: Vec<(Fuente, Lista, u32)> = g.iter().map(|o| (o.fuente, o.lista, o.puesto)).collect();
    rangos.sort();
    rangos.dedup_by_key(|(f, l, _)| (*f, *l));
    let fuentes: Vec<Fuente> = posiciones.iter().map(|(f, _)| *f).collect();
    let tipo = primero(g, rango_meta, |o| if o.referencia.tipo == "article" { String::new() } else { o.referencia.tipo.clone() });
    let mut avisos: Vec<AvisoEditorial> = vec![];
    for o in g {
        for a in &o.avisos {
            if !avisos.iter().any(|x| x.tipo == a.tipo && x.doi_aviso == a.doi_aviso) {
                avisos.push(a.clone());
            }
        }
    }
    let citas = g.iter().map(|o| o.citas).max().unwrap_or(0);
    let url = if !doi.is_empty() { crate::formatos::enlace_doi(&doi) } else { primero(g, rango_meta, |o| o.url.clone()) };
    let cpa = citas as f64 / anio.map(|a| (anio_actual - a + 1).max(1) as f64).unwrap_or(5.0);
    let tiene_doi_de_agencia = g.iter().any(|o| matches!(o.fuente, Fuente::Crossref | Fuente::DataCite));
    ObraFusionada {
        referencia: crate::formatos::Referencia {
            titulo: primero(g, rango_meta, |o| o.referencia.titulo.clone()),
            autores: primero(g, rango_autores, |o| o.referencia.autores.clone()),
            anio,
            doi: doi.clone(),
            revista: primero(g, rango_meta, |o| o.referencia.revista.clone()),
            resumen: primero(g, rango_resumen, |o| o.referencia.resumen.clone()),
            volumen: primero(g, rango_meta, |o| o.referencia.volumen.clone()),
            numero: primero(g, rango_meta, |o| o.referencia.numero.clone()),
            paginas: primero(g, rango_meta, |o| o.referencia.paginas.clone()),
            tipo: if tipo.is_empty() { "article".into() } else { tipo },
            libro: g.iter().fold(Default::default(), |l: crate::formatos::Libro, o| l.completado(&o.referencia.libro)),
            ..Default::default()
        },
        ids,
        fuentes,
        posiciones,
        citas,
        citas_por_anio: (cpa * 10.0).round() / 10.0,
        abierto: g.iter().any(|o| o.abierto),
        url,
        pdf_url: primero(g, rango_pdf, |o| o.pdf_url.clone()),
        idioma: primero(g, rango_meta, |o| o.idioma.clone()),
        retractado: g.iter().any(|o| o.retractado),
        avisos,
        estado_doi: if doi.is_empty() { EstadoDoi::SinDoi } else if tiene_doi_de_agencia { EstadoDoi::Verificado } else { EstadoDoi::SinComprobar },
        preprint: g.iter().all(|o| o.preprint),
        puntuacion: 0.0,
        razon: String::new(),
        en_biblioteca: None,
        rangos,
        cobertura: None,
    }
}

// Pesos ajustados con `eval/literatura-oro.json` (30 búsquedas, 85 obras imprescindibles); ver docs/VALIDACION.md.
/// Parte de la puntuación que dan las citas por año (la otra parte la dan los puestos en las bases).
const PESO_IMPACTO: f64 = 0.4;
/// Parte que da cuántas de las palabras buscadas tiene la obra.
const PESO_COBERTURA: f64 = 0.1;
/// Citas por año a partir de las que una obra se considera muy citada, aunque en la búsqueda no haya otra más.
const CITAS_REFERENCIA: f64 = 50.0;

/// Peso de cada lista al ordenar.
fn peso(l: Lista) -> f64 {
    match l {
        Lista::Relevancia | Lista::Idioma | Lista::Ingles | Lista::Pais => 1.0,
        Lista::Citas => 1.5,
    }
}

/// Fusión por rango recíproco: aparecer en más listas y arriba suma.
fn rrf(o: &ObraFusionada) -> f64 {
    o.rangos.iter().map(|(_, l, p)| peso(*l) / (60.0 + *p as f64)).sum()
}

/// Cuánto cuentan las citas según lo que la obra trata de lo buscado: nada si apenas comparte palabras, todo si comparte
/// bastantes. A lo que solo aparece en una lista «por citas» se le pide más: ahí caen obras famosas de otros temas.
fn puerta(cobertura: f64, solo_citas: bool) -> f64 {
    let (desde, hasta) = if solo_citas { (0.25, 0.5) } else { (0.2, 0.4) };
    ((cobertura - desde) / (hasta - desde)).clamp(0.0, 1.0)
}

fn impacto(o: &ObraFusionada) -> f64 {
    (1.0 + o.citas_por_anio).ln()
}

/// Vuelve a calcular las citas por año, la puntuación y el orden (cuando se completaron las citas de algunas obras).
pub fn reordenar(v: &mut [ObraFusionada], orden: Orden, anio_actual: i64) {
    for o in v.iter_mut() {
        let anios = o.referencia.anio.map(|a| (anio_actual - a + 1).max(1) as f64).unwrap_or(5.0);
        o.citas_por_anio = (o.citas as f64 / anios * 10.0).round() / 10.0;
    }
    puntuar(v, orden);
}

fn puntuar(v: &mut [ObraFusionada], orden: Orden) {
    let max_rrf = v.iter().map(rrf).fold(0.0, f64::max).max(f64::MIN_POSITIVE);
    let max_imp = v.iter().map(impacto).fold(0.0, f64::max).max((1.0 + CITAS_REFERENCIA).ln());
    for o in v.iter_mut() {
        let c = o.cobertura.unwrap_or(1.0);
        let puerta = puerta(c, o.rangos.iter().all(|(_, l, _)| *l == Lista::Citas));
        o.puntuacion = (((1.0 - PESO_IMPACTO - PESO_COBERTURA) * rrf(o) / max_rrf + PESO_IMPACTO * puerta * impacto(o) / max_imp + PESO_COBERTURA * c) * 1000.0).round() / 1000.0;
        o.razon = razon(o);
    }
    let clave = |o: &ObraFusionada| match orden {
        Orden::Mejores => o.puntuacion,
        Orden::Relevancia => rrf(o),
        Orden::Citas => o.citas as f64,
        Orden::Recientes => o.referencia.anio.unwrap_or(0) as f64 + rrf(o) / 10.0,
    };
    v.sort_by(|a, b| {
        // las retractadas, siempre al final de «Mejores» y «Relevancia» (se muestran, nunca se ocultan)
        let ra = matches!(orden, Orden::Mejores | Orden::Relevancia) && a.retractado;
        let rb = matches!(orden, Orden::Mejores | Orden::Relevancia) && b.retractado;
        // y las que no tienen ninguna de las palabras buscadas, detrás de las demás
        ra.cmp(&rb)
            .then(ajena(a).cmp(&ajena(b)))
            .then(clave(b).partial_cmp(&clave(a)).unwrap_or(std::cmp::Ordering::Equal))
            .then(rrf(b).partial_cmp(&rrf(a)).unwrap_or(std::cmp::Ordering::Equal))
            .then(b.citas.cmp(&a.citas))
            .then(a.referencia.titulo.cmp(&b.referencia.titulo))
    });
}

/// Ni el título ni el resumen tienen una sola palabra de la búsqueda.
fn ajena(o: &ObraFusionada) -> bool {
    o.cobertura == Some(0.0)
}

fn razon(o: &ObraFusionada) -> String {
    let nombres: Vec<&str> = o.fuentes.iter().map(|f| f.nombre()).collect();
    let n = nombres.len();
    let mut p = vec![format!("en {n} {} ({})", if n == 1 { "base" } else { "bases" }, nombres.join(", "))];
    if o.citas > 0 {
        let c = o.citas_por_anio;
        p.push(if c >= 10.0 { format!("{c:.0} citas/año") } else { format!("{c:.1} citas/año").replace('.', ",") });
    }
    if let Some(a) = o.referencia.anio {
        p.push(a.to_string());
    }
    if o.abierto {
        p.push("acceso abierto".into());
    }
    if o.retractado {
        p.push("RETRACTADA".into());
    }
    if ajena(o) {
        p.push("su título y su resumen no tienen las palabras buscadas".into());
    }
    p.join(" · ")
}

#[cfg(test)]
mod pruebas;
