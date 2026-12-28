//! Comprobación real de DOI: ¿existe? (doi.org), ¿qué agencia lo registró?, ¿corresponde a la obra citada?
//! (metadatos de Crossref o DataCite) y ¿tiene avisos de retractación o corrección?
//! Un fallo de red nunca se presenta como «no existe»: queda como `sin_comprobar`.
use super::fusion::similitud;
use super::http::{codificar, ErrorFuente, Fuentes, Pet};
use super::{crossref, datacite, openalex, AvisoEditorial, Cred, EstadoDoi, Fuente};
use crate::formatos::Referencia;
use crate::texto;
use futures_util::StreamExt;
use regex::Regex;
use serde::Serialize;
use std::collections::HashMap;

#[derive(Serialize, Clone, Debug)]
pub struct ResultadoDoi {
    pub doi: String,
    pub estado: EstadoDoi,
    /// Crossref, DataCite u otra agencia (según doi.org).
    pub agencia: String,
    /// Metadatos oficiales de la agencia (para comparar y para guardar).
    pub oficial: Option<Referencia>,
    pub diferencias: Vec<String>,
    pub avisos: Vec<AvisoEditorial>,
    pub retractado: bool,
    pub citas: i64,
    pub nota: String,
    /// La referencia pegada por el usuario, si el DOI venía dentro de una.
    #[serde(skip_serializing_if = "String::is_empty")]
    pub linea: String,
}

impl ResultadoDoi {
    fn vacio(doi: &str, estado: EstadoDoi, nota: &str) -> ResultadoDoi {
        ResultadoDoi { doi: doi.to_string(), estado, agencia: String::new(), oficial: None, diferencias: vec![], avisos: vec![], retractado: false, citas: 0, nota: nota.to_string(), linea: String::new() }
    }
}

#[derive(Clone, Debug)]
pub struct Entrada {
    pub doi: String,
    pub referencia: Option<Referencia>,
}

#[derive(Clone, Debug, PartialEq)]
pub enum Existe {
    Si(String),
    No,
}

/// Lo mismo para una obra sin DOI: se pide por su ISBN, PMID, PMCID o arXiv y se compara con lo que se tiene.
pub async fn por_otro(f: &Fuentes, c: &Cred, u: &Referencia) -> ResultadoDoi {
    let nombre = crate::identificar::nombre(&u.otro_id);
    let mut r = ResultadoDoi::vacio(&nombre, EstadoDoi::SinMetadatos, "");
    let Some(id) = super::ficha::identificador(&crate::identificar::ids("", &u.otro_id)) else {
        r.nota = "una dirección no se puede comprobar sola: ábrela y mira que sea esta obra".into();
        return r;
    };
    match super::ficha::obtener(f, c, &id).await {
        Err(e) if e == super::ficha::SIN_BASE => {
            // de un libro que no está en Open Library no se sabe nada; un PMID que PubMed no tiene no existe
            (r.estado, r.nota) = if u.otro_id.starts_with("isbn:") {
                (EstadoDoi::SinMetadatos, "el ISBN está bien escrito, pero ninguna base abierta tiene ese libro".into())
            } else {
                (EstadoDoi::NoExiste, format!("{nombre} no existe"))
            };
        }
        Err(e) => (r.estado, r.nota) = (EstadoDoi::SinComprobar, e),
        Ok(x) => {
            // un capítulo se identifica con el ISBN de su libro: se compara el libro
            let libro = u.tipo == "chapter" && u.otro_id.starts_with("isbn:");
            let mio = if libro { Referencia { titulo: u.revista.clone(), anio: u.anio, ..Default::default() } } else { u.clone() };
            (r.estado, r.diferencias, r.nota) = comparar(&mio, &x.referencia);
            r.nota = r.nota.replace("el DOI existe", &format!("{nombre} existe"));
            (r.agencia, r.avisos, r.retractado, r.citas) = (x.fuentes.join(", "), x.avisos, x.retractado, x.citas);
            r.oficial = (!libro).then_some(x.referencia);
        }
    }
    r
}

/// ¿Tiene forma de DOI? («10.», 4 a 9 dígitos, «/», algo más).
pub fn forma_de_doi(d: &str) -> bool {
    Regex::new(r"^10\.\d{4,9}/\S+$").map(|r| r.is_match(d)).unwrap_or(false)
}

/// Todos los DOI de un texto, en orden y sin repetir (minúsculas, sin puntuación final).
pub fn extraer_dois(t: &str) -> Vec<String> {
    static DOI: std::sync::LazyLock<Regex> = std::sync::LazyLock::new(|| Regex::new(r#"10\.\d{4,9}/[^\s"<>]+"#).expect("expresión fija"));
    let mut v: Vec<String> = vec![];
    for m in DOI.find_iter(t) {
        let d = texto::limpiar_doi(m.as_str());
        if forma_de_doi(&d) && !v.contains(&d) {
            v.push(d);
        }
    }
    v
}

/// ¿Existen estos DOI? Consulta por lotes de 20 a doi.org/ra; si el lote falla, de uno en uno por el servicio de «handles».
pub async fn existen(f: &Fuentes, dois: &[String]) -> HashMap<String, Result<Existe, ErrorFuente>> {
    let mut sal = HashMap::new();
    for lote in dois.chunks(20) {
        let lista: Vec<String> = lote.iter().map(|d| codificar(d, true)).collect();
        let pet = Pet::nueva(Fuente::DoiOrg, format!("{}/ra/{}", f.urls.doiorg, lista.join(","))).vigencia(30 * 86_400);
        let r = match f.pedir(&pet).await {
            Ok(r) => r.json().ok(),
            Err(_) => None,
        };
        let mut hecho = false;
        if let Some(arr) = r.as_ref().and_then(|v| v.as_array()) {
            for x in arr {
                let d = texto::limpiar_doi(x["DOI"].as_str().unwrap_or(""));
                if d.is_empty() {
                    continue;
                }
                hecho = true;
                match (x["RA"].as_str(), x["status"].as_str()) {
                    (Some(ra), _) => sal.insert(d, Ok(Existe::Si(ra.to_string()))),
                    (None, Some(s)) if s.to_lowercase().contains("does not exist") => sal.insert(d, Ok(Existe::No)),
                    _ => None,
                };
            }
        }
        if hecho && lote.iter().all(|d| sal.contains_key(d)) {
            continue;
        }
        // respaldo: uno a uno (no se pierde el resultado de los que ya llegaron)
        let faltan: Vec<&String> = lote.iter().filter(|d| !sal.contains_key(*d)).collect();
        for d in faltan {
            let pet = Pet::nueva(Fuente::DoiOrg, format!("{}/api/handles/{}", f.urls.doiorg, codificar(d, true))).vigencia(30 * 86_400);
            let res = match f.pedir(&pet).await {
                Ok(r) => match r.json() {
                    Ok(v) if v["responseCode"].as_i64() == Some(1) => Ok(Existe::Si(String::new())),
                    Ok(v) if v["responseCode"].as_i64() == Some(100) => Ok(Existe::No),
                    Ok(_) => Err(ErrorFuente::Respuesta("respuesta inesperada de doi.org".into())),
                    Err(e) => Err(e),
                },
                Err(ErrorFuente::NoEncontrado) => Ok(Existe::No),
                Err(e) => Err(e),
            };
            sal.insert(d.clone(), res);
        }
    }
    sal
}

fn apellido(a: &str) -> String {
    texto::normalizar(a.split(';').next().unwrap_or("").split(',').next().unwrap_or("")).chars().filter(|c| c.is_alphanumeric()).collect()
}

/// ¿Saldrían otros apellidos en la cita? El primero siempre cuenta; los demás, si son las mismas personas en número (una
/// lista más corta no dice que los nombres estén mal). «de Mendoza» y «Mendoza» son lo mismo; «Abad» y «Zamora», no.
pub fn otros_apellidos(mios: &str, oficiales: &str) -> bool {
    let lista = |t: &str| -> Vec<String> {
        let uno = |a: &str| {
            let n = super::fusion::norm_titulo(&crate::formatos::apellido_cita(a));
            let sin: Vec<&str> = n.split(' ').filter(|p| !matches!(*p, "de" | "del" | "la" | "las" | "los" | "da" | "do" | "dos" | "van" | "von" | "der" | "den" | "di" | "du" | "le")).collect();
            if sin.is_empty() { n.replace(' ', "") } else { sin.concat() }
        };
        t.split(';').map(str::trim).filter(|a| !a.is_empty()).map(uno).collect()
    };
    let (a, b) = (lista(mios), lista(oficiales));
    match (a.first(), b.first()) {
        (Some(x), Some(y)) => x != y || a.len() == b.len() && a != b,
        _ => false,
    }
}

/// Compara lo que tiene el usuario con lo que dice la agencia. Devuelve (estado, diferencias, nota).
pub fn comparar(usuario: &Referencia, oficial: &Referencia) -> (EstadoDoi, Vec<String>, String) {
    let sim = similitud(&usuario.titulo, &oficial.titulo);
    let dy = match (usuario.anio, oficial.anio) {
        (Some(a), Some(b)) => (a - b).abs(),
        _ => 0,
    };
    let (au, ao) = (apellido(&usuario.autores), apellido(&oficial.autores));
    let autor_igual = au.is_empty() || ao.is_empty() || au == ao;
    let mut dif = vec![];
    if sim < 0.95 {
        dif.push(format!("título: «{}» en tu referencia, «{}» en el registro", usuario.titulo, oficial.titulo));
    }
    if dy > 0 {
        dif.push(format!("año: {} en tu referencia, {} en el registro", usuario.anio.unwrap_or(0), oficial.anio.unwrap_or(0)));
    }
    if !autor_igual {
        dif.push(format!("primer autor: «{}» en tu referencia, «{}» en el registro", usuario.autores.split(';').next().unwrap_or("").trim(), oficial.autores.split(';').next().unwrap_or("").trim()));
    }
    if sim < 0.60 || dy > 3 {
        return (EstadoDoi::Discrepante, dif, "el DOI existe pero corresponde a otra obra".into());
    }
    if sim >= 0.85 && dy <= 1 {
        return (EstadoDoi::Verificado, dif, String::new());
    }
    // mismo título y mismo primer autor con 2 o 3 años de diferencia: es la misma obra (publicación en línea antes del número)
    if sim >= 0.95 && autor_igual && dy <= 3 {
        return (EstadoDoi::Verificado, dif, "el año difiere (suele ser la publicación en línea frente al número impreso)".into());
    }
    if dy <= 1 && autor_igual {
        return (EstadoDoi::Verificado, dif, "título parecido, revísalo".into());
    }
    (EstadoDoi::Discrepante, dif, "el DOI existe pero título, año o autor no coinciden".into())
}

/// Cada DOI con la referencia en la que está. Si la línea trae solo el DOI (texto cortado por un PDF), se le suman las
/// líneas de encima hasta la referencia anterior.
pub fn dois_con_linea(t: &str) -> Vec<(String, String)> {
    let con_letras = |l: &str| l.split_whitespace().filter(|p| !p.contains("10.") && !p.contains("doi") && p.chars().any(char::is_alphabetic)).count();
    let lineas: Vec<&str> = t.lines().map(str::trim).collect();
    let mut v: Vec<(String, String)> = vec![];
    for (i, l) in lineas.iter().enumerate() {
        for d in extraer_dois(l) {
            let mut junto = l.to_string();
            let mut j = i;
            while con_letras(&junto) < 6 && j > 0 && i - j < 4 {
                j -= 1;
                if lineas[j].is_empty() || !extraer_dois(lineas[j]).is_empty() {
                    break;
                }
                junto = format!("{} {junto}", lineas[j]);
            }
            let linea = if con_letras(&junto) < 4 { String::new() } else { junto };
            if !v.iter().any(|x| x.0 == d && (x.1 == linea || linea.is_empty())) {
                v.push((d, linea));
            }
        }
    }
    v
}

/// ¿La referencia escrita es la obra de ese DOI? Busca el título, el primer autor y el año del registro **dentro** de la
/// línea, así que sirve para cualquier estilo de cita. Solo cambia lo que el registro ha podido leer.
pub fn cotejar_linea(r: &mut ResultadoDoi, linea: &str) {
    r.linea = linea.trim().to_string();
    let Some(o) = r.oficial.clone().filter(|o| !o.titulo.trim().is_empty()) else { return };
    let norm = |t: &str| super::fusion::norm_titulo(t);
    let fichas = |t: &str| norm(t).split(' ').filter(|x| x.chars().count() > 2).map(String::from).collect::<std::collections::HashSet<_>>();
    let l = norm(linea);
    let (en_linea, del_titulo) = (fichas(linea), fichas(&o.titulo));
    let palabras = l.split(' ').filter(|x| x.chars().all(char::is_alphabetic) && !["https", "http", "doi", "org", "dx", "www"].contains(x)).count();
    if palabras < 4 || del_titulo.is_empty() {
        return;
    }
    // apellido compuesto en cualquier orden («von Elm», «Elm E von»); sin coma no se sabe cuál es el apellido y basta una parte
    let primero = o.autores.split(';').next().unwrap_or("");
    let partes: Vec<String> = norm(primero.split(',').next().unwrap_or("")).split(' ').filter(|x| x.chars().count() > 1).map(String::from).collect();
    let en_l = |x: &String| l.split(' ').any(|y| y == x);
    let autor_ok = partes.is_empty() || if primero.contains(',') { partes.iter().all(en_l) } else { partes.iter().any(en_l) };
    let anios: Vec<i64> = Regex::new(r"\b(?:1[5-9]|20)\d{2}\b").expect("regex").find_iter(linea).filter_map(|m| m.as_str().parse().ok()).collect();
    let dy = o.anio.and_then(|a| anios.iter().map(|x| (x - a).abs()).min()).unwrap_or(0);
    let comunes = del_titulo.iter().filter(|x| en_linea.contains(*x)).count() as f64 / del_titulo.len() as f64;
    let entero = l.contains(&norm(&o.titulo));
    // sin el subtítulo, que a menudo no se escribe
    let corto = norm(o.titulo.split([':', '.', '?']).next().unwrap_or(""));
    let principal = corto.split(' ').count() >= 2 && l.contains(&corto);
    let titulo_ok = (entero && del_titulo.len() >= 3) || (comunes >= 0.8 && del_titulo.len() >= 4) || ((entero || principal) && autor_ok && dy <= 1);
    r.diferencias.clear();
    if !titulo_ok {
        r.diferencias.push(format!("en el registro el título es «{}»", o.titulo));
    }
    if !autor_ok {
        r.diferencias.push(format!("el primer autor es {}", o.autores.split(';').next().unwrap_or("").trim()));
    }
    if dy > 0 {
        r.diferencias.push(format!("el año es {}", o.anio.unwrap_or(0)));
    }
    (r.estado, r.nota) = match (titulo_ok, autor_ok, dy) {
        (true, true, 0 | 1) => (EstadoDoi::Verificado, String::new()),
        (true, true, 2 | 3) => (EstadoDoi::Verificado, "el año difiere (suele ser la publicación en línea frente al número impreso)".into()),
        (true, true, _) => (EstadoDoi::Discrepante, "el año no coincide: puede ser otra edición".into()),
        (true, false, 0 | 1) => (EstadoDoi::Verificado, "revisa el autor".into()),
        (true, false, _) => (EstadoDoi::Discrepante, "coincide el título, pero no el autor ni el año".into()),
        (false, true, 0 | 1) => (EstadoDoi::Discrepante, "coinciden el autor y el año, pero no el título: puede ser una traducción u otra obra suya".into()),
        (false, ..) => (EstadoDoi::Discrepante, "el DOI existe pero corresponde a otra obra".into()),
    };
}

/// `avance(hechos, total)`
pub type Avance<'a> = dyn Fn(usize, usize) + Send + Sync + 'a;

async fn procesar(f: &Fuentes, c: &Cred, e: &Entrada, existencia: &HashMap<String, Result<Existe, ErrorFuente>>, avance: &Avance<'_>, hechos: &std::sync::atomic::AtomicUsize, total: usize) -> ResultadoDoi {
    let d = texto::limpiar_doi(&e.doi);
    let r = if e.doi.trim().is_empty() {
        ResultadoDoi::vacio("", EstadoDoi::SinDoi, "la referencia no tiene DOI")
    } else if !forma_de_doi(&d) {
        ResultadoDoi::vacio(&d, EstadoDoi::NoExiste, "no tiene forma de DOI (debe empezar por «10.», tener un prefijo de 4 a 9 cifras y una «/»)")
    } else {
        match existencia.get(&d) {
            Some(Ok(Existe::No)) => ResultadoDoi::vacio(&d, EstadoDoi::NoExiste, "doi.org no conoce este DOI"),
            Some(Ok(Existe::Si(ra))) => una(f, c, &d, ra, e.referencia.as_ref()).await,
            Some(Err(err)) => ResultadoDoi::vacio(&d, EstadoDoi::SinComprobar, &err.mensaje("doi.org")),
            None => ResultadoDoi::vacio(&d, EstadoDoi::SinComprobar, "doi.org no devolvió este DOI"),
        }
    };
    avance(hechos.fetch_add(1, std::sync::atomic::Ordering::Relaxed) + 1, total);
    r
}

/// Verifica una lista (en paralelo, respetando los límites de cada servicio). `avance(hechos, total)` se llama al terminar cada una.
pub async fn verificar(f: &Fuentes, c: &Cred, entradas: &[Entrada], avance: &Avance<'_>) -> Vec<ResultadoDoi> {
    let mut unicos: Vec<String> = entradas.iter().map(|e| texto::limpiar_doi(&e.doi)).filter(|d| forma_de_doi(d)).collect();
    unicos.sort();
    unicos.dedup();
    let existencia = existen(f, &unicos).await;
    let total = entradas.len();
    let hechos = std::sync::atomic::AtomicUsize::new(0);
    let existencia = &existencia;
    let hechos = &hechos;
    futures_util::stream::iter(0..total).map(move |i| procesar(f, c, &entradas[i], existencia, avance, hechos, total)).buffered(4).collect().await
}

async fn una(f: &Fuentes, c: &Cred, doi: &str, agencia: &str, usuario: Option<&Referencia>) -> ResultadoDoi {
    let agencia = if agencia.is_empty() { "Crossref".to_string() } else { agencia.to_string() };
    let mut r = ResultadoDoi::vacio(doi, EstadoDoi::SinMetadatos, "");
    r.agencia = agencia.clone();
    let oficial = match agencia.as_str() {
        "Crossref" => Some(crossref::obra(f, c, doi).await),
        "DataCite" => Some(datacite::obra(f, doi).await),
        _ => None,
    };
    match oficial {
        None => r.nota = format!("el DOI existe (registrado en {agencia}), pero RAGIS no puede leer sus datos"),
        Some(Err(ErrorFuente::NoEncontrado)) => r.nota = format!("el DOI existe, pero {agencia} no tiene la ficha"),
        Some(Err(e)) => {
            r.estado = EstadoDoi::SinComprobar;
            r.nota = e.mensaje(&agencia);
        }
        Some(Ok(o)) => {
            r.avisos = o.avisos.clone();
            r.retractado = o.retractado;
            r.citas = o.citas;
            r.estado = EstadoDoi::Verificado;
            if let Some(u) = usuario.filter(|u| !u.titulo.trim().is_empty()) {
                let (e, dif, nota) = comparar(u, &o.referencia);
                r.estado = e;
                r.diferencias = dif;
                r.nota = nota;
            }
            r.oficial = Some(o.referencia);
        }
    }
    // OpenAlex también marca las retractadas (a veces antes que Crossref); si no responde, no es un error
    if matches!(r.estado, EstadoDoi::Verificado | EstadoDoi::Discrepante | EstadoDoi::SinMetadatos) {
        if let Ok(Some((retractada, citas))) = openalex::retractada(f, c, doi).await {
            if retractada && !r.retractado {
                r.retractado = true;
                r.avisos.push(AvisoEditorial { tipo: "retraction".into(), doi_aviso: String::new(), fecha: String::new(), fuente: "openalex".into() });
            }
            r.citas = r.citas.max(citas);
        }
    }
    r
}

/// Título de una referencia en formato APA: lo que sigue a «(2020). » hasta el siguiente «. ».
pub fn titulo_apa(linea: &str) -> Option<String> {
    let re = Regex::new(r"\((?:19|20)\d{2}[a-z]?(?:,[^)]*)?\)\.\s*(.+?)(?:\.\s|\.$|\?\s|\?$)").ok()?;
    re.captures(linea).map(|c| c[1].trim().trim_matches(['*', '_']).to_string()).filter(|t| t.chars().count() >= 8)
}

/// Líneas que parecen referencias APA y no traen DOI: (línea, título, año).
pub fn referencias_sin_doi(t: &str) -> Vec<(String, String, i64)> {
    let anio = Regex::new(r"\(((?:19|20)\d{2})[a-z]?[,)]").expect("regex");
    t.lines()
        .map(str::trim)
        .filter(|l| l.chars().count() > 30 && extraer_dois(l).is_empty())
        .filter_map(|l| {
            let a: i64 = anio.captures(l)?[1].parse().ok()?;
            Some((l.to_string(), titulo_apa(l)?, a))
        })
        .collect()
}

#[cfg(test)]
mod pruebas {
    use super::*;

    fn r(t: &str, a: &str, y: i64) -> Referencia {
        Referencia { titulo: t.into(), autores: a.into(), anio: Some(y), ..Default::default() }
    }

    #[test]
    fn extrae_dois_de_ocho_formas() {
        let t = "Ver https://doi.org/10.1037/0022-0167.53.1.80. También doi:10.1016/S0140-6736(97)11096-0, y (10.5555/ABC.1); \
                 <a href=\"https://dx.doi.org/10.5555/xyz-2\">x</a> o DOI: 10.5555/uno.dos; [10.5555/corchetes] \
                 repetido 10.5555/ABC.1 y 10.5555/co(mple)jo) y 10.123/corto 10.5555/";
        let v = extraer_dois(t);
        assert_eq!(v, vec!["10.1037/0022-0167.53.1.80", "10.1016/s0140-6736(97)11096-0", "10.5555/abc.1", "10.5555/xyz-2", "10.5555/uno.dos", "10.5555/corchetes", "10.5555/co(mple)jo"]);
    }

    #[test]
    fn coteja_la_linea_en_cualquier_estilo() {
        let oficial = Referencia { titulo: "Un cuestionario inventado sobre el sentido: validación en jubilados".into(), autores: "Pruebález, Marta; Otra, Ana".into(), anio: Some(2006), ..Default::default() };
        let estado = |linea: &str| {
            let mut x = ResultadoDoi::vacio("10.5555/x", EstadoDoi::Verificado, "");
            x.oficial = Some(oficial.clone());
            cotejar_linea(&mut x, linea);
            x.estado
        };
        for buena in [
            "Pruebález, M., & Otra, A. (2006). Un cuestionario inventado sobre el sentido: Validación en jubilados. Revista, 1, 2-3. https://doi.org/10.5555/x",
            "3. Pruebalez M, Otra A. Un cuestionario inventado sobre el sentido. Rev Imag. 2006;1:2-3. doi:10.5555/x",
            "Pruebález, Marta y Ana Otra. «Un cuestionario inventado sobre el sentido». Revista Imaginaria 1 (2007): 2-3. 10.5555/x",
        ] {
            assert_eq!(estado(buena), EstadoDoi::Verificado, "{buena}");
        }
        for mala in [
            "Hicks, J. A., & King, L. A. (2009). Ánimo positivo y relaciones como información. The Journal of Positive Psychology, 4(6), 471-482. 10.5555/x",
            "Pruebález, M. (2006). Otro trabajo distinto de la misma persona. Revista, 1, 5-9. 10.5555/x",
            "Pruebález, M. (1990). Un cuestionario inventado sobre el sentido. Revista, 1, 5-9. 10.5555/x",
        ] {
            assert_eq!(estado(mala), EstadoDoi::Discrepante, "{mala}");
        }
        // un DOI suelto no se puede cotejar con nada
        assert_eq!(estado("https://doi.org/10.5555/x"), EstadoDoi::Verificado);
    }

    #[test]
    fn cada_doi_con_su_linea() {
        let t = "Autora, A. (2001). Sin identificador ninguno. Revista, 1, 2.\nOtro, B. (2002). Una obra cortada\npor el PDF. Revista, 3, 4.\nhttps://doi.org/10.5555/dos\n\n10.5555/solo\nTercero, C. (2003). Entera en una línea. Rev, 1. doi:10.5555/tres";
        let v = dois_con_linea(t);
        assert_eq!(v.iter().map(|x| x.0.as_str()).collect::<Vec<_>>(), ["10.5555/dos", "10.5555/solo", "10.5555/tres"]);
        assert!(v[0].1.contains("por el PDF") && v[1].1.is_empty() && v[2].1.starts_with("Tercero"), "{v:?}");
    }

    #[test]
    fn forma() {
        assert!(forma_de_doi("10.1037/abc") && forma_de_doi("10.99999/x"));
        assert!(!forma_de_doi("10.12/abc") && !forma_de_doi("11.1234/abc") && !forma_de_doi("10.1234/") && !forma_de_doi("10.1234abc"));
    }

    #[test]
    fn clasifica_los_estados() {
        let of = r("The Meaning in Life Questionnaire: Assessing the presence of and search for meaning in life", "Steger, Michael F.; Frazier, Patricia", 2006);
        // igual
        let (e, d, _) = comparar(&r("The meaning in life questionnaire", "Steger, M. F.", 2006), &of);
        assert_eq!(e, EstadoDoi::Verificado, "{d:?}");
        // un año de diferencia: verificado, con la diferencia anotada
        let (e, d, _) = comparar(&r("The meaning in life questionnaire", "Steger, M. F.", 2005), &of);
        assert_eq!(e, EstadoDoi::Verificado);
        assert!(d.iter().any(|x| x.starts_with("año: 2005 en tu referencia, 2006 en el registro")));
        // otra obra
        let (e, _, n) = comparar(&r("Aprendizaje automático en finanzas", "Pérez, J.", 2006), &of);
        assert_eq!(e, EstadoDoi::Discrepante);
        assert!(n.contains("otra obra"));
        // mismo título y autor con 2 años de diferencia (en línea frente a impreso): es la misma obra
        let (e, _, n) = comparar(&r("The meaning in life questionnaire: assessing the presence of and search for meaning in life", "Steger, M. F.", 2008), &of);
        assert_eq!(e, EstadoDoi::Verificado);
        assert!(n.contains("publicación en línea"), "{n}");
        // con otro primer autor, 2 años no bastan
        assert_eq!(comparar(&r("The meaning in life questionnaire: assessing the presence of and search for meaning in life", "Otro, X", 2008), &of).0, EstadoDoi::Discrepante);
        // mismo título pero 4 años de diferencia
        assert_eq!(comparar(&r("The meaning in life questionnaire", "Steger, M. F.", 2010), &of).0, EstadoDoi::Discrepante);
        // título intermedio con mismo autor y año: verificado con nota; con otro autor: discrepante
        let medio = r("Meaning in life questionnaire presence of and search for meaning in life revised version", "Steger, M", 2006);
        let (e, _, n) = comparar(&medio, &of);
        assert_eq!((e, n.as_str()), (EstadoDoi::Verificado, "título parecido, revísalo"), "sim={}", similitud(&medio.titulo, &of.titulo));
        let medio2 = r("Meaning in life questionnaire presence of and search for meaning in life revised version", "Otro, X", 2006);
        assert_eq!(comparar(&medio2, &of).0, EstadoDoi::Discrepante);
    }

    #[test]
    fn titulo_de_una_referencia_apa() {
        assert_eq!(titulo_apa("Steger, M. F., & Frazier, P. (2006). The meaning in life questionnaire. Journal of Counseling Psychology, 53(1), 80-93.").as_deref(), Some("The meaning in life questionnaire"));
        assert_eq!(titulo_apa("Soler, M. (2021a). ¿Qué es el sentido de la vida? Revista X, 3, 1-9.").as_deref(), Some("¿Qué es el sentido de la vida"));
        assert_eq!(titulo_apa("Sin año en esta línea de texto cualquiera que no es una referencia"), None);
        let t = "Texto libre.\nSteger, M. F. (2006). The meaning in life questionnaire. J Couns Psychol, 53, 80.\nOtra con DOI Ruiz, A. (2020). Un trabajo con DOI. Rev, 1, 2. https://doi.org/10.5555/x1";
        let v = referencias_sin_doi(t);
        assert_eq!(v.len(), 1);
        assert_eq!((v[0].1.as_str(), v[0].2), ("The meaning in life questionnaire", 2006));
    }
}
