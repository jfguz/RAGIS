//! Mientras se escribe: el borrador, frase a frase, con lo que la biblioteca sabe de cada una. Lo ya mirado se recuerda, así
//! que al cambiar una frase solo se vuelve a leer esa. Nada de esto escribe en el borrador.
use super::evidencia::{candidatas, es_afirmacion, sin_citas, una, Afirmacion, Candidata, Fuente, Leidas};
use super::*;
use crate::util::{ahora, Res};
use rusqlite::{params, Connection, OptionalExtension};
use std::collections::HashSet;
use std::path::{Path, PathBuf};

/// Si cambia la manera de juzgar, lo guardado deja de valer.
const VERSION: u32 = 2;
/// Cuántas frases se buscan antes de juzgarlas: buscar y juzgar usan modelos distintos y cambiar de uno a otro cuesta.
const TANDA: usize = 6;
/// Frases ya leídas de la biblioteca que se tienen a mano (unos 100 MB como mucho).
const EN_MEMORIA: usize = 25_000;
/// Por debajo de este parecido, un pasaje ya no trata de lo mismo.
const CERCA: f32 = 0.55;

/// Lo que se está escribiendo: el archivo que se sigue, la tarea que lo mira y lo ya leído de la biblioteca.
#[derive(Default)]
pub struct Taller {
    pub ruta: std::sync::Mutex<Option<PathBuf>>,
    pub tarea: std::sync::Mutex<Option<Arc<crate::tareas::Tarea>>>,
    /// Las frases de su borrador: de lo que se va mirando solo se le enseña lo suyo.
    pub claves: std::sync::Mutex<HashSet<String>>,
    /// Mira una sola tarea cada vez.
    turno: tokio::sync::Mutex<(String, Leidas)>,
}

#[derive(Serialize, Debug, Clone, Default)]
pub struct Citada {
    pub cita: String,
    pub doc_id: Option<i64>,
    pub con_texto: bool,
    /// Lo que no encaja: sin_lista (el texto trae su lista y esta obra no está) | otro_anio (está, con otro año) |
    /// anio_distinto (en la biblioteca esa obra es de otro año) | ficha_mal (igual, pero el registro oficial da la razón al
    /// texto) | «»
    pub falta: &'static str,
    /// Con qué se confunde: la referencia de otro año, o el año que dice la biblioteca.
    pub otra: String,
    /// La referencia del texto, si no está en la biblioteca: se puede comprobar que existe.
    pub referencia: String,
}

#[derive(Serialize, Debug, Clone, Default)]
pub struct Frase {
    pub texto: String,
    /// titulo | afirmacion | otra (lo propio, preguntas, trozos cortos)
    pub clase: &'static str,
    pub parrafo: usize,
    pub citas: Vec<Citada>,
    /// Las cuentas que no salen como están escritas.
    pub cuentas: Vec<crate::repaso::Cuenta>,
    /// Con qué se recuerda lo que se miró de ella.
    pub clave: String,
}

/// Lo que se encontró de una frase.
#[derive(Serialize, Deserialize, Debug, Clone, Default)]
#[serde(default)]
pub struct Mirada {
    #[serde(flatten)]
    pub afirmacion: Afirmacion,
    /// Tratan de lo mismo y no lo afirman ni lo niegan.
    pub cercanas: Vec<Fuente>,
    /// Obras que la frase cita, con su texto en la biblioteca, y que no dicen eso.
    pub dudosas: Vec<Dudosa>,
}

#[derive(Serialize, Deserialize, Debug, Clone, Default)]
#[serde(default)]
pub struct Dudosa {
    pub doc_id: i64,
    pub cita: String,
    pub motivo: String,
    pub apoyo: String,
    pub pagina: Option<i64>,
}

fn huella(x: impl Serialize) -> String {
    format!("{:016x}", crate::db::huella(&[&json!(x).to_string()]))
}

/// El borrador en frases, con sus títulos y sus citas ya buscadas en la biblioteca.
pub fn frases(leido: Leido, docs: &[biblioteca::Documento]) -> Vec<Frase> {
    let Leido { cuerpo, mut entradas } = leido;
    let (con_lista, numeradas) = unir_a_biblioteca(&mut entradas, docs);
    let mut sal = vec![];
    for (parrafo, p) in trozos(&cuerpo).into_iter().enumerate() {
        if p.starts_with('#') {
            sal.push(Frase { texto: p.trim_start_matches('#').trim().to_string(), clase: "titulo", parrafo, ..Default::default() });
            continue;
        }
        for f in texto::frases(&p) {
            let citas: Vec<Citada> = citas_de(&f, numeradas)
                .iter()
                .flat_map(|g| &g.citas)
                .map(|c| {
                    let e = buscar_entrada(c, &entradas).map(|i| &entradas[i]);
                    // una clave que no está en la lista del texto puede ser la que RAGIS le puso a la obra
                    let d = match &c.clase {
                        Clase::Clave(k) if e.is_none() => docs.iter().find(|d| d.clave == *k),
                        _ => None,
                    };
                    let doc_id = e.and_then(|e| e.doc_id).or(d.map(|d| d.id));
                    // si falta en la lista pero está en la biblioteca, se dice que falta y se compara igual
                    let suya = if e.is_none() && d.is_none() { unica_en_biblioteca(c, docs) } else { None };
                    let (falta, otra) = no_encaja(c, e.filter(|_| con_lista), doc_id, &entradas, docs, con_lista);
                    let referencia = e.filter(|e| con_lista && e.doc_id.is_none()).map(|e| e.texto.clone()).unwrap_or_default();
                    Citada { cita: c.visible.clone(), doc_id: doc_id.or(suya.map(|d| d.id)), con_texto: e.is_some_and(|e| e.con_texto) || d.or(suya).is_some_and(|d| d.tipo == "texto"), falta, otra, referencia }
                })
                .collect();
            let afirma = es_afirmacion(&f);
            let cuentas: Vec<_> = crate::repaso::repasar(&f, None).into_iter().filter(|c| c.estado != "ok").collect();
            let algo = !cuentas.is_empty() || citas.iter().any(|c| !c.falta.is_empty() || !c.referencia.is_empty());
            let clave = if afirma || algo { huella((texto::normalizar(&sin_citas(&f)), citas.iter().filter_map(|c| c.doc_id).collect::<Vec<_>>())) } else { String::new() };
            sal.push(Frase { texto: f, clase: if afirma { "afirmacion" } else { "otra" }, parrafo, citas, clave, cuentas });
        }
    }
    sal
}

/// Si el año del texto es el del registro oficial, quien se equivoca es la ficha de la biblioteca, no quien escribe.
/// `oficiales`: lo que da `pendientes::al_citar`.
pub fn culpa_de_la_ficha(frases: &mut [Frase], oficiales: &[Value]) {
    for c in frases.iter_mut().flat_map(|f| &mut f.citas).filter(|c| c.falta == "anio_distinto") {
        let oficial = oficiales.iter().find(|o| o["id"].as_i64() == c.doc_id).and_then(|o| o["anio"].as_i64());
        if oficial.is_some_and(|a| c.cita.contains(&a.to_string())) {
            c.falta = "ficha_mal";
        }
    }
}

/// Una cita que no se corresponde con la lista del texto, o cuyo año no es el de la biblioteca.
fn no_encaja(c: &Cita, e: Option<&Entrada>, doc: Option<i64>, entradas: &[Entrada], docs: &[biblioteca::Documento], con_lista: bool) -> (&'static str, String) {
    if let Some(e) = e {
        let suyo = doc.and_then(|id| docs.iter().find(|d| d.id == id)).and_then(|d| d.anio);
        return match e.anio.zip(suyo) {
            Some((a, b)) if a != b => ("anio_distinto", b.to_string()),
            _ => ("", String::new()),
        };
    }
    if doc.is_some() || !con_lista {
        return ("", String::new());
    }
    if let Clase::AutorAnio(a, y) = &c.clase {
        let suyas = entradas.iter().filter(|e| igual_apellido(&primer_apellido(&e.autores), a)).filter_map(|e| Some(((e.anio? - y).abs(), e)));
        if let Some((_, otra)) = suyas.min_by_key(|x| x.0) {
            return ("otro_anio", otra.texto.clone());
        }
    }
    ("sin_lista", String::new())
}

/// Lee el borrador de un archivo de este equipo. Devuelve también cuándo se guardó.
pub fn de_archivo(ruta: &Path) -> Result<(Leido, i64), String> {
    let nombre = ruta.file_name().map(|x| x.to_string_lossy().into_owned()).unwrap_or_default();
    if !ruta.is_absolute() || !admitido(&nombre) {
        return Err("Escribe la ruta completa de un archivo .docx, .odt, .md, .qmd, .tex, .txt o .pdf.".into());
    }
    let fallo = |e: std::io::Error| match e.kind() {
        std::io::ErrorKind::NotFound => format!("No encuentro el archivo «{}».", ruta.display()),
        std::io::ErrorKind::PermissionDenied => "El sistema no deja que RAGIS lea esa carpeta. En macOS: Ajustes del Sistema → Privacidad y seguridad → Archivos y carpetas.".to_string(),
        _ => format!("No se pudo leer el archivo: {e}"),
    };
    let bytes = std::fs::read(ruta).map_err(fallo)?;
    // un .bib con el mismo nombre, o el único de la carpeta, trae las claves de «[@hill2014]»
    let bib = bib_de(ruta).and_then(|b| std::fs::read_to_string(b).ok());
    Ok((leer(&nombre, &bytes, bib.as_deref())?, guardado(ruta).unwrap_or(0)))
}

fn bib_de(ruta: &Path) -> Option<PathBuf> {
    let mismo = ruta.with_extension("bib");
    if mismo.is_file() {
        return Some(mismo);
    }
    let v: Vec<PathBuf> = std::fs::read_dir(ruta.parent()?).ok()?.flatten().map(|e| e.path()).filter(|p| p.extension().is_some_and(|x| x.eq_ignore_ascii_case("bib"))).take(2).collect();
    (v.len() == 1).then(|| v[0].clone())
}

/// Cuándo se guardó el archivo por última vez, en milésimas.
pub fn guardado(ruta: &Path) -> Option<i64> {
    let t = std::fs::metadata(ruta).ok()?.modified().ok()?;
    i64::try_from(t.duration_since(std::time::UNIX_EPOCH).ok()?.as_millis()).ok()
}

/// El borrador que se pega: vale aunque sea una sola frase.
pub fn de_texto(t: &str) -> Leido {
    let (cuerpo, entradas) = partir(&markdown(t).replace('\u{a0}', " "));
    Leido { cuerpo, entradas }
}

// ---------------------------------------------------------------- lo que ya se miró

/// Cómo está la biblioteca y con qué modelo se juzga: si algo de esto cambia, hay que volver a buscar.
pub fn firma(con: &Connection, modelo: &str) -> rusqlite::Result<String> {
    let n = |sql: &str| con.query_row(sql, [], |r| Ok((r.get::<_, i64>(0)?, r.get::<_, i64>(1)?)));
    let pasajes = n("SELECT count(*), coalesce(max(id), 0) FROM pasajes")?;
    let ideas = n("SELECT count(*), coalesce(max(id), 0) FROM ideas WHERE estado<>'descartada'")?;
    Ok(huella((VERSION, modelo, pasajes, ideas)))
}

#[derive(Serialize, Debug, Clone)]
pub struct Guardada {
    pub id: i64,
    pub clave: String,
    /// Falso: solo se han buscado los pasajes; falta juzgarlos.
    pub completa: bool,
    /// Se miró con la biblioteca de antes.
    pub vieja: bool,
    pub mirada: Mirada,
    #[serde(skip)]
    candidatas: String,
}

const CAMPOS: &str = "SELECT id, clave, completa, firma, datos, candidatas FROM ind.miradas";

fn fila<'a>(firma: &'a str) -> impl Fn(&rusqlite::Row) -> rusqlite::Result<Guardada> + 'a {
    move |r| {
        Ok(Guardada {
            id: r.get(0)?,
            clave: r.get(1)?,
            completa: r.get(2)?,
            vieja: r.get::<_, String>(3)? != firma,
            mirada: serde_json::from_str(&r.get::<_, String>(4)?).unwrap_or_default(),
            candidatas: r.get(5)?,
        })
    }
}

pub fn guardada(con: &Connection, clave: &str, firma: &str) -> rusqlite::Result<Option<Guardada>> {
    con.query_row(&format!("{CAMPOS} WHERE clave=?"), [clave], fila(firma)).optional()
}

/// Lo que se ha ido mirando después de `desde` de esas frases.
pub fn nuevas(con: &Connection, desde: i64, firma: &str, claves: &HashSet<String>) -> rusqlite::Result<Vec<Guardada>> {
    con.prepare(&format!("{CAMPOS} WHERE id>? AND clave IN (SELECT value FROM json_each(?)) ORDER BY id LIMIT 400"))?.query_map(params![desde, serde_json::json!(claves).to_string()], fila(firma))?.collect()
}

pub fn ultima(con: &Connection) -> rusqlite::Result<i64> {
    con.query_row("SELECT coalesce(max(id), 0) FROM ind.miradas", [], |r| r.get(0))
}

fn guardar(con: &Connection, clave: &str, firma: &str, candidatas: &str, completa: bool, m: &Mirada) -> rusqlite::Result<()> {
    // cada vez con un número nuevo: la pantalla pide «lo posterior a…»
    con.execute("DELETE FROM ind.miradas WHERE clave=?", [clave])?;
    con.execute("INSERT INTO ind.miradas(clave, firma, candidatas, completa, datos, creada) VALUES (?,?,?,?,?,?)", params![clave, firma, candidatas, completa, serde_json::to_string(m).unwrap_or_default(), ahora()])?;
    con.execute("DELETE FROM ind.miradas WHERE id <= (SELECT max(id) FROM ind.miradas) - 20000", [])?;
    Ok(())
}

// ---------------------------------------------------------------- lo que decide la persona

/// En vez de un documento: la persona ya miró esa cuenta o esa cita, y está bien así.
const CUENTA: i64 = -1;
const CITA: i64 = -2;

/// «mia»: es una idea propia y no necesita fuente. «si» y «no»: comprobó que ese artículo lo dice o no lo dice.
pub fn decidir(con: &Connection, clave: &str, doc: i64, decision: &str) -> Res<()> {
    if clave.is_empty() || clave.len() > 32 || !(matches!(decision, "" | "si" | "no") && doc > 0 || matches!(decision, "" | "mia") && doc == 0 || matches!(decision, "" | "si") && [CUENTA, CITA].contains(&doc)) {
        return Err(crate::util::malo("Decisión no válida."));
    }
    if decision.is_empty() {
        con.execute("DELETE FROM frases_decisiones WHERE clave=? AND doc_id=?", params![clave, doc])?;
    } else {
        con.execute("INSERT OR REPLACE INTO frases_decisiones(clave, doc_id, decision, creado) VALUES (?,?,?,?)", params![clave, doc, decision, ahora()])?;
    }
    Ok(())
}

pub fn decisiones(con: &Connection) -> rusqlite::Result<HashMap<String, HashMap<i64, String>>> {
    let mut sal: HashMap<String, HashMap<i64, String>> = HashMap::new();
    let mut st = con.prepare("SELECT clave, doc_id, decision FROM frases_decisiones")?;
    for x in st.query_map([], |r| Ok((r.get::<_, String>(0)?, r.get::<_, i64>(1)?, r.get::<_, String>(2)?)))? {
        let (c, d, v) = x?;
        sal.entry(c).or_default().insert(d, v);
    }
    Ok(sal)
}

// ---------------------------------------------------------------- mirar

/// Las que más se acercan y no la respaldan ni la contradicen, una por artículo.
fn cercanas(v: &[Candidata], m: &Mirada, docs: &[biblioteca::Documento], suyos: &[i64]) -> Vec<Fuente> {
    let mut vistos: Vec<i64> = m.afirmacion.respaldos.iter().chain(&m.afirmacion.contrarios).map(|f| f.doc_id).chain(m.dudosas.iter().map(|d| d.doc_id)).collect();
    let mut sal = vec![];
    for c in v.iter().filter(|c| c.parecido >= CERCA) {
        if !vistos.contains(&c.doc) && sal.len() < 4 {
            vistos.push(c.doc);
            sal.push(c.fuente(docs, suyos));
        }
    }
    sal
}

/// Mira las frases que faltan, en su orden, y va guardando cada una en cuanto la tiene.
pub async fn mirar(app: &Arc<App>, mesa: &Taller, pendientes: Vec<Frase>, docs: Arc<Vec<biblioteca::Documento>>, tarea: Arc<crate::tareas::Tarea>) -> Result<usize, String> {
    let mut turno = mesa.turno.lock().await;
    let modelo = app.cfg().destino().1;
    let ia = app.ia("Buscar en la biblioteca respaldo o contradicción para una frase");
    let firma = app.bd(move |c| Ok(firma(c, &modelo)?)).await.map_err(|e| e.1)?;
    if turno.0 != firma || turno.1.cuantas() > EN_MEMORIA {
        *turno = (firma.clone(), Leidas::default());
    }
    let (total, mut hechas) = (pendientes.len(), 0);
    let guarda = |clave: String, cand: String, completa: bool, m: Mirada| {
        let firma = firma.clone();
        app.bd(move |c| Ok(guardar(c, &clave, &firma, &cand, completa, &m)?))
    };
    for grupo in pendientes.chunks(TANDA) {
        let mut buscadas = vec![];
        for f in grupo {
            if tarea.cancelada() {
                return Ok(hechas);
            }
            let (clave, fir) = (f.clave.clone(), firma.clone());
            let antes = app.bd(move |c| Ok(guardada(c, &clave, &fir)?)).await.map_err(|e| e.1)?;
            if antes.as_ref().is_some_and(|a| a.completa && !a.vieja) {
                hechas += 1;
                continue;
            }
            tarea.avanzar(hechas, total, format!("{} de {total} frases", hechas + 1));
            let suyos: Vec<i64> = f.citas.iter().filter_map(|c| c.doc_id).collect();
            let v = candidatas(app, &ia, &mut turno.1, &sin_citas(&f.texto), &suyos, &docs).await?;
            let sello = huella(v.iter().map(|c| (c.doc, &c.frase)).collect::<Vec<_>>());
            if let Some(a) = antes.filter(|a| a.completa && a.candidatas == sello) {
                // la biblioteca creció, pero para esta frase no cambia nada
                guarda(f.clave.clone(), sello, true, a.mirada).await.map_err(|e| e.1)?;
                hechas += 1;
                continue;
            }
            let m = Mirada { cercanas: cercanas(&v, &Mirada::default(), &docs, &suyos), ..Default::default() };
            guarda(f.clave.clone(), sello.clone(), false, m).await.map_err(|e| e.1)?;
            buscadas.push((f, v, suyos, sello));
        }
        for (f, v, suyos, sello) in buscadas {
            if tarea.cancelada() {
                return Ok(hechas);
            }
            tarea.avanzar(hechas, total, format!("{} de {total} frases", hechas + 1));
            let mut m = Mirada { afirmacion: una(&ia, f.texto.clone(), &v, &suyos, &docs).await?, ..Default::default() };
            for c in f.citas.iter().filter(|c| c.con_texto) {
                let Some(doc) = c.doc_id.filter(|d| !m.dudosas.iter().any(|x| x.doc_id == *d) && !m.afirmacion.respaldos.iter().chain(&m.afirmacion.contrarios).any(|x| x.doc_id == *d)) else { continue };
                // lo citado se mira aparte, con su propia búsqueda: la frase puede decir varias cosas de varios artículos
                let r = contra_documento(app, &ia, &afirmacion_citada(&f.texto, &c.cita), doc, None).await?;
                if r.estado == "respalda" {
                    let d = Candidata::citada(doc, r.pagina, r.apoyo);
                    m.afirmacion.respaldos.push(d.fuente(&docs, &suyos));
                } else {
                    m.dudosas.push(Dudosa { doc_id: doc, cita: c.cita.clone(), motivo: r.motivo, apoyo: r.apoyo, pagina: r.pagina });
                }
            }
            m.cercanas = cercanas(&v, &m, &docs, &suyos);
            guarda(f.clave.clone(), sello, true, m).await.map_err(|e| e.1)?;
            hechas += 1;
        }
    }
    if hechas > 0 {
        crate::usos::anotar(app, "Buscar en la biblioteca respaldo o contradicción para una frase", "").await;
    }
    Ok(hechas)
}

/// Lo que la frase le atribuye a esa cita cuando lleva varias en sitios distintos.
fn afirmacion_citada(f: &str, cita: &str) -> String {
    let grupos = citas_de(f, usize::MAX);
    grupos.iter().position(|g| g.citas.iter().any(|c| c.visible == cita)).map_or_else(|| sin_citas(f), |i| afirmacion_de(f, &grupos, i))
}

#[cfg(test)]
mod pruebas {
    use super::*;

    fn doc(id: i64, autores: &str, anio: i64, titulo: &str) -> biblioteca::Documento {
        biblioteca::Documento { id, tipo: "texto".into(), titulo: titulo.into(), autores: autores.into(), anio: Some(anio), ..Default::default() }
    }

    #[test]
    fn el_borrador_en_frases() {
        let docs = [doc(3, "Hill, Patrick L.; Turiano, Nicholas A.", 2014, "Purpose in life as a predictor of mortality across adulthood")];
        let v = frases(de_texto("# Marco teórico\n\nEl propósito en la vida se asocia con menor mortalidad en la edad adulta (Hill & Turiano, 2014). En este capítulo se revisan los estudios.\n\n¿Y en la vejez?"), &docs);
        assert_eq!(v.iter().map(|f| (f.clase, f.parrafo)).collect::<Vec<_>>(), [("titulo", 0), ("afirmacion", 1), ("otra", 1), ("otra", 2)]);
        assert_eq!((v[1].citas[0].doc_id, v[1].citas[0].con_texto), (Some(3), true));
        // cambiar los espacios o las mayúsculas no obliga a mirarla otra vez; cambiar la cita, sí
        let clave = |t: &str| frases(de_texto(t), &docs)[0].clave.clone();
        assert_eq!(clave("el propósito en la vida  se asocia con menor mortalidad en la edad adulta (Hill & Turiano, 2014)."), v[1].clave);
        assert_ne!(clave("El propósito en la vida se asocia con menor mortalidad en la edad adulta."), v[1].clave);
    }

    /// Lo que no cuadra se ve sin preguntar a ningún modelo.
    #[test]
    fn cuentas_y_citas_que_no_encajan() {
        let docs = [doc(3, "Hill, Patrick L.; Turiano, Nicholas A.", 2014, "Purpose in life as a predictor of mortality across adulthood")];
        let t = "Las mujeres puntuaron más alto, t(238) = 1.20, p = .003. El propósito protege la salud (Steger, 2012). Lo contrario dice otro estudio (Nadie, 2001). Se asocia con menor mortalidad (Hill & Turiano, 2015).\n\n# Referencias\n\nSteger, M. F. (2009). Meaning in life across the life span. The Journal of Positive Psychology, 4(1), 43-52.\n\nHill, P. L., & Turiano, N. A. (2015). Purpose in life as a predictor of mortality across adulthood. Psychological Science, 25(7), 1482-1486.";
        let mut v = frases(de_texto(t), &docs);
        assert_eq!((v[0].cuentas[0].estado.as_str(), v[0].clave.is_empty()), ("cambia", false));
        assert!(v[1].citas[0].falta == "otro_anio" && v[1].citas[0].otra.contains("2009"));
        assert_eq!(v[2].citas[0].falta, "sin_lista");
        assert_eq!((v[3].citas[0].falta, v[3].citas[0].otra.as_str(), v[3].citas[0].doc_id), ("anio_distinto", "2014", Some(3)));
        // el registro oficial da la razón al texto: la que está mal es la ficha
        let anio: String = v[3].citas[0].cita.chars().filter(char::is_ascii_digit).collect();
        let oficial = |a: &str| [serde_json::json!({"id": 3, "anio": a.parse::<i64>().unwrap()})];
        culpa_de_la_ficha(&mut v, &oficial("1999"));
        assert_eq!(v[3].citas[0].falta, "anio_distinto");
        culpa_de_la_ficha(&mut v, &oficial(&anio));
        assert_eq!(v[3].citas[0].falta, "ficha_mal");
        // una obra de la lista que no se tiene se puede comprobar, y sin lista no se avisa de nada
        let fuera = frases(de_texto(&t.replace("Steger, 2012", "Steger, 2009")), &docs);
        assert!(fuera[1].citas[0].falta.is_empty() && fuera[1].citas[0].referencia.contains("Meaning in life"));
        assert_eq!(frases(de_texto("El propósito protege la salud (Steger, 2012)."), &docs)[0].citas[0].falta, "");
    }

    #[test]
    fn fuera_de_la_lista_pero_en_la_biblioteca() {
        let docs = [doc(3, "Hill, Patrick L.; Turiano, Nicholas A.", 2014, "Purpose in life as a predictor of mortality across adulthood")];
        let t = "Se asocia con menor mortalidad en la edad adulta (Hill & Turiano, 2014).\n\n# Referencias\n\nSteger, M. F. (2009). Meaning in life. Oxford University Press.\n\nRyff, C. D. (1989). Happiness is everything, or is it? Journal of Personality and Social Psychology, 57, 1069-1081.";
        let c = frases(de_texto(t), &docs)[0].citas[0].clone();
        assert_eq!((c.falta, c.doc_id, c.con_texto), ("sin_lista", Some(3), true));
        // con dos del mismo autor y año no se sabe cuál es
        let dos = [docs[0].clone(), doc(4, "Hill, Patrick L.; Turiano, Nicholas A.", 2014, "Another paper")];
        assert_eq!(frases(de_texto(t), &dos)[0].citas[0].doc_id, None);
    }

    /// Las claves que RAGIS le pone a cada obra valen aunque el texto no traiga un .bib, y también si trae otra lista.
    #[test]
    fn por_la_clave_de_la_biblioteca() {
        let mut d = doc(3, "Hill, Patrick L.; Turiano, Nicholas A.", 2014, "Purpose in life as a predictor of mortality across adulthood");
        d.clave = "hill2014".into();
        let docs = [d];
        let t = "El propósito en la vida se asocia con menor mortalidad en la edad adulta [@hill2014, p. 3; @nadie2020].";
        let citas = |t: &str| frases(de_texto(t), &docs)[0].citas.iter().map(|c| (c.doc_id, c.con_texto)).collect::<Vec<_>>();
        assert_eq!(citas(t), [(Some(3), true), (None, false)]);
        assert!(citas("[@bibliografia]").is_empty(), "marca dónde va la lista");
        assert_eq!(citas(&format!("{t}\n\n# Referencias\n\nSteger, M. F. (2009). Meaning in life across the life span. The Journal of Positive Psychology, 4(1), 43-52.")), [(Some(3), true), (None, false)]);
    }

    #[test]
    fn se_recuerda_y_se_sabe_que_es_de_antes() {
        let c = crate::db::de_prueba("escribir");
        let m = Mirada { cercanas: vec![Fuente { doc_id: 7, apoyo: "x".into(), ..Default::default() }], ..Default::default() };
        guardar(&c, "k", "f1", "s", false, &m).unwrap();
        let antes = ultima(&c).unwrap();
        guardar(&c, "k", "f1", "s", true, &m).unwrap();
        assert!(nuevas(&c, antes, "f2", &HashSet::from(["otra".to_string()])).unwrap().is_empty(), "lo que escribe otra persona no se enseña");
        let n = nuevas(&c, antes, "f2", &HashSet::from(["k".to_string()])).unwrap();
        assert!(n.len() == 1 && n[0].completa && n[0].vieja && n[0].mirada.cercanas[0].doc_id == 7);
        assert!(!guardada(&c, "k", "f1").unwrap().unwrap().vieja);
        assert!(decidir(&c, "k", 0, "si").is_err() && decidir(&c, "k", 7, "mia").is_err());
        decidir(&c, "k", 0, "mia").unwrap();
        decidir(&c, "k", 7, "no").unwrap();
        decidir(&c, "otra", CUENTA, "si").unwrap();
        assert!(decidir(&c, "k", CITA, "no").is_err() && decidir(&c, "k", -3, "si").is_err());
        assert_eq!(decisiones(&c).unwrap()["k"][&7], "no");
        decidir(&c, "k", 7, "").unwrap();
        assert_eq!(decisiones(&c).unwrap()["k"].len(), 1);
    }
}
