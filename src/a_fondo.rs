//! Preguntar a fondo: en vez de leer los seis pasajes más cercanos, recorre los artículos uno a uno, dice qué aporta cada
//! uno a la pregunta (con su frase literal y su página) y solo entonces resume. Lo que no dice nada también se cuenta.
use crate::biblioteca::{self, Documento, Pasaje};
use crate::busqueda::Encontrado;
use crate::estado::App;
use crate::ia::{Ia, SIN_FORMATO};
use crate::juez::{self, Pieza, Veredicto};
use crate::preguntar::{self, ajena, dos, palabras, tema};
use crate::tareas::fase;
use crate::texto;
use crate::util::{malo, Res};
use serde_json::{json, Value};
use std::collections::HashSet;
use std::sync::Arc;

mod aporte;
pub mod breve;
mod escala;
mod nombrados;
mod otra;
mod partes;
mod responde;
mod resumen;
mod sueltas;

pub use aporte::{Aporte, Literal};
use aporte::Dicho;

pub const TAREA: &str = "Responder a fondo una pregunta con los artículos de la biblioteca";
/// Cuántos artículos se leen si no se pide más, y cuántos pasajes de cada uno.
pub const ARTICULOS: usize = 40;
const PASAJES: usize = 4;
/// Artículos seguidos sin nada que decir (van del más cercano al más lejano) tras los que se deja de leer.
const SEGUIDOS: usize = 12;
/// Pasajes de más, por las palabras que comparten con la pregunta: el resultado está a veces en un párrafo que se le parece poco.
const POR_PALABRAS: usize = 2;
/// Si ninguno contesta, de cuántos se vuelve a leer el resumen solo.
const RELEER: usize = 3;
/// Con menos frases propias que estas, el artículo se lee entero, también lo que cuenta de otros.
const PROPIAS: usize = 3;

// El modelo contesta los campos por orden alfabético: primero las frases y después el resumen, nunca al revés.
const LEER: &str = "Lees partes de UN artículo científico, en frases numeradas, para contestar una PREGUNTA.
- frases: los números de la frase o frases (de 1 a 3) que la contestan, entera o en parte. Mejor las que cuentan lo que este estudio hizo o encontró que las que citan a otros autores. Tienen que hablar justo de lo que se pregunta, no de algo parecido. Que el estudio no encontrara relación, diferencia o efecto también es una respuesta: elige la frase que lo dice. Si ninguna lo hace, deja la lista vacía: es lo normal en muchos artículos.
- resumen: una sola oración en IDIOMA con lo que dicen esas frases sobre la pregunta, con sus cifras si las hay y con sus condiciones: en quiénes, a qué edad o en qué momento; si el resultado cambia con ellas, di qué pasó en cada caso. No añadas nada que no esté en ellas y no llames efecto a una asociación. Vacío si no hay frases.";

fn en_idioma(p: &str, idioma: &str) -> String {
    p.replace("IDIOMA", match idioma { "en" => "inglés (English)", "pt" => "portugués", _ => "español" })
}

/// Una frase del artículo, con el pasaje del que sale.
struct Numerada<'a> {
    texto: String,
    pasaje: &'a Pasaje,
}

/// `faltan`: solo las frases propias que nombran alguna de esas cosas. Vacío: todas.
fn numerar<'a>(pasajes: &'a [Pasaje], faltan: &[Vec<String>]) -> Vec<Numerada<'a>> {
    let mut vistas = HashSet::new();
    let mut v = vec![];
    // lo que cuenta de otros no es lo que encontró; si no dice otra cosa, se lee y se avisa
    let propias = pasajes.iter().flat_map(|p| juez::frases_de(&p.texto).into_iter().map(|f| ajena::es_ajena(&f, &p.seccion))).filter(|x| !x).count() >= PROPIAS;
    for p in pasajes {
        for f in juez::frases_de(&p.texto) {
            // ni filas de números ni trozos sueltos: no se pueden citar
            let largo = f.split_whitespace().filter(|w| w.chars().any(char::is_alphabetic)).count();
            if largo >= 5 && f.matches(" | ").count() <= 4 && (faltan.is_empty() || palabras::nombra(&f, faltan)) && !((propias || !faltan.is_empty()) && ajena::es_ajena(&f, &p.seccion)) && vistas.insert(texto::normalizar(&f)) {
                v.push(Numerada { texto: f.chars().take(600).collect(), pasaje: p });
            }
        }
    }
    v
}

/// Las frases elegidas, cada una con las dos de antes: «The model showed acceptable fit» no dice qué modelo; la anterior, sí.
fn con_las_de_delante(fs: &[Numerada], cuales: &[usize]) -> String {
    let van: std::collections::BTreeSet<usize> = cuales.iter().flat_map(|&i| (i.saturating_sub(2)..=i).filter(move |&k| fs[k].pasaje.id == fs[i].pasaje.id)).collect();
    van.into_iter().map(|i| fs[i].texto.as_str()).collect::<Vec<_>>().join(" ")
}

fn trozos(t: &str) -> HashSet<String> {
    let t = texto::normalizar(t);
    let w: Vec<&str> = t.split(|c: char| !c.is_alphanumeric()).filter(|w| !w.is_empty()).collect();
    w.windows(3).map(|v| v.join(" ")).collect()
}

/// Los pasajes con el resumen del artículo: ahí están sus resultados, aunque lo más parecido a la pregunta sea la
/// presentación del problema. Por su sección o, si no la tiene, porque repiten el resumen de la ficha.
fn del_resumen(pasajes: Vec<Pasaje>, ficha: &str) -> Vec<Pasaje> {
    let primeros: Vec<Pasaje> = pasajes.into_iter().take(12).collect();
    let marcados: Vec<Pasaje> = primeros.iter().filter(|p| p.seccion == "Resumen").take(3).cloned().collect();
    if !marcados.is_empty() {
        return marcados;
    }
    if ficha.chars().count() < 200 {
        // un texto sin apartados reconocidos ni resumen en su ficha: empieza por él
        return if primeros.iter().all(|p| p.seccion.is_empty()) { primeros.into_iter().filter(|p| p.texto.chars().count() > 200).take(4).collect() } else { vec![] };
    }
    let suyo = trozos(ficha);
    primeros.into_iter().filter(|p| trozos(&p.texto).intersection(&suyo).count() * 6 >= suyo.len()).take(3).collect()
}

/// Los pasajes cercanos a la pregunta más los del resumen, en el orden del artículo.
fn juntar(cercanos: &[Pasaje], resumen: Vec<Pasaje>) -> Vec<Pasaje> {
    let mut v: Vec<Pasaje> = resumen.into_iter().filter(|p| cercanos.iter().all(|c| c.id != p.id)).chain(cercanos.iter().cloned()).collect();
    v.sort_by_key(|p| p.id);
    v
}

/// Con lo que se pregunta delante, el modelo no elegía nada de un artículo que la pregunta nombra por su tema.
const ES_ESTE: &str = "\n(La PREGUNTA habla de este ARTÍCULO: elige las frases con lo que dice él sobre eso.)";

enum Leido {
    Aporta(Box<Aporte>),
    /// No contesta; y, si habla de algo cercano, qué cosas de la pregunta no trata.
    Nada(Vec<String>),
}

impl Leido {
    /// El mismo artículo, leído para otra parte de la pregunta.
    fn unir(self, otro: Leido) -> Leido {
        match (self, otro) {
            (Leido::Aporta(mut a), Leido::Aporta(b)) => {
                a.sumar(*b);
                Leido::Aporta(a)
            }
            (Leido::Aporta(a), _) | (_, Leido::Aporta(a)) => Leido::Aporta(a),
            (Leido::Nada(a), Leido::Nada(b)) => Leido::Nada(if a.is_empty() || !b.is_empty() && b.len() < a.len() { b } else { a }),
        }
    }
}

/// ¿Lo firma alguna de estas personas?
fn firma_una(d: &Documento, firmantes: &[String]) -> bool {
    !firmantes.is_empty() && texto::normalizar(d.firma()).split(|c: char| c.is_whitespace() || c == ',' || c == ';').any(|w| firmantes.iter().any(|f| f == w))
}

/// Para el artículo que nombra la pregunta, si a la primera no da nada.
const LO_CONTRARIO: &str = "\n(La PREGUNTA puede dar por hecho algo que este artículo niega o no encontró. Elige entonces las frases con lo que sí encontró sobre eso y resume lo que encontró, aunque sea lo contrario de lo que da por hecho.)";

/// `nota`: algo más que decirle al modelo sobre este artículo.
async fn leer(ia: &Ia, pregunta: &str, idioma: &str, d: &Documento, fs: Vec<Numerada<'_>>, nota: &str) -> Result<Leido, String> {
    if fs.is_empty() {
        return Ok(Leido::Nada(vec![]));
    }
    let suyas = |f: &Numerada| f.pasaje.seccion != "Introducción";
    let fs: Vec<Numerada> = if partes::pide_hallazgos(pregunta) && fs.iter().filter(|f| suyas(f)).count() >= PROPIAS { fs.into_iter().filter(suyas).collect() } else { fs };
    let lista: Vec<String> = fs.iter().enumerate().map(|(i, f)| format!("[{}] {}", i + 1, f.texto)).collect();
    let titulo: String = d.titulo.chars().take(200).collect();
    let cita = crate::mapa::citas::cita(d.firma(), d.anio, &d.titulo);
    // en «¿en qué se diferencian X y Z?», el artículo de X no habla de Z: sin decirle cuál es, el modelo no elegía ninguna frase
    let nombrado = if firma_una(d, &tema::firmantes(pregunta)) { format!("\n(Este artículo es el de {cita}, uno de los que nombra la PREGUNTA. Elige las frases con lo que concluye él sobre lo que se pregunta.)") } else { String::new() };
    let forma = json!({"type": "object", "required": ["frases", "resumen"], "properties": {"frases": {"type": "array", "items": {"type": "integer"}, "maxItems": 3}, "resumen": {"type": "string"}}});
    let obligada = nota == LO_CONTRARIO && preguntar::premisa::da_por_hecho(pregunta);
    let r = match ia.json_con_forma(&en_idioma(&partes::instruccion(obligada), idioma), &format!("PREGUNTA: {pregunta}{nombrado}{nota}\n\nARTÍCULO: «{titulo}»\n{}", lista.join("\n")), 220, forma).await {
        Err(e) if e == SIN_FORMATO => return Ok(Leido::Nada(vec![])),
        r => r?,
    };
    let mut vistos = HashSet::new();
    let cuales: Vec<usize> = r["frases"].as_array().into_iter().flatten().filter_map(|n| (n.as_u64()? as usize).checked_sub(1)).filter(|&i| i < fs.len() && vistos.insert(i)).take(3).collect();
    let elegidas: Vec<&Numerada> = cuales.iter().map(|&i| &fs[i]).collect();
    if elegidas.is_empty() {
        return Ok(Leido::Nada(vec![]));
    }
    let apoyo = elegidas.iter().map(|f| f.texto.as_str()).collect::<Vec<_>>().join(" ");
    let mut dice = r["resumen"].as_str().unwrap_or("").trim().to_string();
    if obligada && partes::niega(&dice) && !partes::niega(&apoyo) {
        dice.clear();
    }
    let ficha: String = d.resumen.chars().take(500).collect();
    let en_contexto = con_las_de_delante(&fs, &cuales);
    let (falta, trata) = tema::comparar(ia, pregunta, &format!("«{titulo}». {ficha}\n{en_contexto}")).await?;
    if !falta.is_empty() && !(obligada && trata) && nota != ES_ESTE {
        return Ok(Leido::Nada(falta));
    }
    if !dice.is_empty() {
        let (obra, contra) = (juez::obra(&titulo, d.firma(), d.anio), format!("{}\n{en_contexto}", d.resumen.chars().take(800).collect::<String>()));
        let pieza = [Pieza { de: &obra, texto: &contra }];
        dice = juez::conceptos::en_su_sitio(&dice, &format!("{titulo} {contra} {apoyo}"));
        if juez::con_apoyo(ia, &dice, &pieza, 0, apoyo.clone()).await?.veredicto != Veredicto::Respalda {
            // una segunda oportunidad, diciendo solo lo que dicen sus frases
            dice = preguntar::corregir(ia, &en_contexto, &dice).await?.unwrap_or_default();
            if !dice.is_empty() && juez::con_apoyo(ia, &dice, &pieza, 0, apoyo.clone()).await?.veredicto != Veredicto::Respalda {
                dice.clear();
            }
        }
        dice = juez::cola::sin_la_suya(ia, &dice, &pieza, 0, &apoyo).await?;
    }
    dice = texto::sin_llave_suelta(&partes::en_el_suyo(ia, dice, idioma).await?);
    // no se confirmó: hablan las palabras del artículo y, si están en otro idioma, sus frases traducidas. Todas o ninguna: la cifra que se
    // pide puede ir en la segunda
    if dice.is_empty() && preguntar::idioma(&apoyo) != idioma {
        let mut dichas = vec![];
        for f in &elegidas {
            match preguntar::traducir::traducida(ia, f.texto.trim().trim_end_matches('.'), idioma).await? {
                Some(t) => dichas.push(format!("{t}.")),
                None => break,
            }
        }
        if dichas.len() == elegidas.len() {
            dice = dichas.join(" ");
        }
    }
    Ok(Leido::Aporta(Box::new(Aporte {
        doc_id: d.id,
        cita,
        titulo: d.titulo.clone(),
        doi: d.doi.clone(),
        dice,
        frases: elegidas.iter().map(|f| Literal { texto: f.texto.clone(), pagina: f.pasaje.pagina_de(&f.texto), pasaje_id: f.pasaje.id, segunda_mano: ajena::es_ajena(&f.texto, &f.pasaje.seccion) }).collect(),
        pasaje: Some(elegidas[0].pasaje.clone()),
        sin_tratar: falta,
        ..Default::default()
    })))
}

/// Lee un artículo para cada parte de la pregunta por la que salió entre los más cercanos. Con la pregunta entera delante, el modelo
/// no elegía nada aunque la primera página contestara una de las partes.
struct Lector<'a> {
    app: &'a Arc<App>,
    ia: &'a Ia,
    idioma: &'static str,
    nombres: palabras::Nombres,
    /// Se pregunta qué encontró cada estudio: lo dice su resumen, y con todo lo demás delante salía la cifra de un modelo suelto o lo que
    /// la introducción cuenta de otros.
    primero_resumen: bool,
    /// La pregunta dice que es de este artículo.
    nombrado: bool,
}

impl Lector<'_> {
    async fn articulo(&mut self, d: &Documento, pide: &partes::Pide, lecturas: &[(usize, Vec<Pasaje>)]) -> Res<Leido> {
        let id = d.id;
        let todos = self.app.bd(move |c| Ok(biblioteca::pasajes_de(c, id)?)).await?;
        let resumen = del_resumen(todos.clone(), &d.resumen);
        let mut junto = Leido::Nada(vec![]);
        for (parte, pasajes) in lecturas {
            let pregunta = &pide.todo[*parte].pregunta;
            if self.primero_resumen && !resumen.is_empty() {
                let mut a = leer(self.ia, pregunta, self.idioma, d, numerar(&resumen, &[]), if self.nombrado { ES_ESTE } else { "" }).await.map_err(crate::util::externo)?;
                if let Leido::Aporta(a) = &mut a {
                    a.dichos = vec![Dicho::de(*parte, a)];
                    junto = junto.unir(Leido::Aporta(std::mem::take(a)));
                    continue;
                }
            }
            let mut cerca = ajena::con_sus_palabras(pregunta, todos.iter().filter(|p| pasajes.iter().all(|x| x.id != p.id)).cloned().collect(), POR_PALABRAS);
            cerca.extend(pasajes.iter().cloned());
            let mut uno = self.una(d, pregunta, &todos, &juntar(&cerca, resumen.clone())).await.map_err(crate::util::externo)?;
            if let Leido::Aporta(a) = &mut uno {
                a.dichos = vec![Dicho::de(*parte, a)];
            }
            junto = junto.unir(uno);
        }
        Ok(junto)
    }

    /// Los que contestan van primero; detrás, los que solo hablan de algo cercano. Si no contesta ninguno, se queda como estaba.
    async fn ordenar(&mut self, pide: &partes::Pide, docs: &[Documento], v: Vec<Aporte>) -> Result<Vec<Aporte>, String> {
        let (mut si, mut cerca, mut miradas) = (vec![], vec![], 0);
        for mut a in v {
            let (mut sirve, mut suyas) = (false, vec![]);
            for k in a.dichos.iter().map(|x| x.parte).collect::<std::collections::BTreeSet<_>>() {
                let q = &pide.todo[k].pregunta;
                let suyo = self.del_instrumento(q, &a).await;
                // con la fiabilidad de otra escala, el modelo la contaba como la de esta: queda la frase del artículo
                if !suyo && escala::de(q).is_some_and(|e| e.esta_en(&a.dice)) {
                    a.dice.clear();
                    let literales = a.literales();
                    a.dichos.iter_mut().filter(|x| x.parte == k).for_each(|x| (x.texto, x.literal) = (literales.clone(), true));
                }
                sirve = sirve || (suyo && self.contesta(q, &a, true).await?);
                if suyo { suyas.push(k) }
            }
            if !sirve && !suyas.is_empty() && miradas < otra::ARTICULOS {
                miradas += 1;
                if let Some(b) = self.otra_mirada(pide, docs, &a, &suyas).await? {
                    (a, sirve) = (b, true);
                }
            }
            if sirve || a.dichos.is_empty() { si.push(a) } else { a.cerca = true; cerca.push(a) }
        }
        if si.is_empty() {
            cerca.iter_mut().for_each(|a| a.cerca = false);
        }
        si.append(&mut cerca);
        si.iter_mut().enumerate().for_each(|(i, a)| a.n = i + 1);
        Ok(si)
    }

    /// Si la pregunta es de una escala con sus siglas, ¿la nombra el artículo donde da el dato?
    async fn del_instrumento(&self, pregunta: &str, a: &Aporte) -> bool {
        let Some(e) = escala::de(pregunta) else { return true };
        let (id, citados) = (a.doc_id, a.frases.iter().map(|f| f.pasaje_id).collect::<Vec<_>>());
        self.app.bd(move |c| Ok(biblioteca::pasajes_de(c, id)?)).await.map_or(true, |todos| e.nombrada(&todos, &citados))
    }

    async fn una(&mut self, d: &Documento, pregunta: &str, todos: &[Pasaje], pasajes: &[Pasaje]) -> Result<Leido, String> {
        let leido = leer(self.ia, pregunta, self.idioma, d, numerar(pasajes, &[]), "").await?;
        let Leido::Nada(falta) = &leido else { return Ok(leido) };
        // «¿qué ventajas encontró X en Z?», y X encontró lo contrario: sin decirlo, el modelo no elegía ninguna frase
        if falta.is_empty() && firma_una(d, &tema::firmantes(pregunta)) {
            return leer(self.ia, pregunta, self.idioma, d, numerar(pasajes, &[]), LO_CONTRARIO).await;
        }
        // ¿de verdad no lo trata? Se busca en todo el artículo, y si lo nombra se lee solo eso: con el resumen delante, el
        // modelo volvía a elegir las mismas frases. Lo que cuenta de otros en la introducción no es tratarlo.
        let mut faltan = vec![];
        for x in falta {
            faltan.push(self.nombres.de(self.ia, x).await?.to_vec());
        }
        let suyos = palabras::que_lo_nombran(todos, &faltan, 2, PASAJES);
        if self.nombrado && suyos.is_empty() {
            return leer(self.ia, pregunta, self.idioma, d, numerar(pasajes, &[]), ES_ESTE).await;
        }
        if suyos.is_empty() { Ok(leido) } else { leer(self.ia, pregunta, self.idioma, d, numerar(&suyos, &faltan), "").await }
    }
}

pub struct Pedido {
    pub pregunta: String,
    pub documentos: Vec<i64>,
    pub maximo: usize,
}

/// Todo el recorrido. Devuelve la pregunta ya guardada, o `None` si se paró antes de terminar.
pub async fn responder(app: &Arc<App>, p: Pedido, parar: impl Fn() -> bool, avanzar: impl Fn(usize, usize, String)) -> Res<Option<Value>> {
    let inicio = std::time::Instant::now();
    let idioma = preguntar::idioma(&p.pregunta);
    let ia = app.ia(TAREA);
    fase("buscar");
    avanzar(0, 100, "Buscando qué artículos hablan de esto…".into());
    let acotada = !p.documentos.is_empty();
    // «los estudios sobre X y sobre Y»: se leen esos dos, con la pregunta escrita para uno solo
    let suyos = nombrados::buscar(app, &ia, &p.pregunta, &p.documentos).await?;
    let mut pide = match &suyos {
        Some(n) => partes::Pide { todo: vec![crate::agente::plan::Parte { pregunta: n.a_cada_uno.clone(), depende: false }] },
        None => partes::que_pide(&ia, &p.pregunta).await.map_err(crate::util::externo)?,
    };
    let cercanos = partes::cercanos(app, &pide, suyos.as_ref().map_or(&p.documentos, |n| &n.documentos)).await?;
    let docs: Vec<Documento> = app.bd(|c| Ok(biblioteca::listar(c, &Default::default())?)).await?;
    // si nombra obras con su año y están en la biblioteca, se leen esas: lo que digan otras no es lo que se pregunta
    let firmantes = tema::firmantes(&p.pregunta);
    let firma = |id: i64| docs.iter().find(|d| d.id == id).filter(|d| firma_una(d, &firmantes));
    // «Sias y Turtle (2026)» no es la de 2016, si las dos están. Si el año no cuadra con ninguna suya, valen todas: la ficha puede estar mal
    let del_anio = |d: &Documento| d.anio.is_some_and(|a| p.pregunta.contains(&a.to_string()));
    let apellidos = |d: &Documento| crate::mapa::citas::cita(d.firma(), None, "").rsplit_once(", ").map(|x| x.0.to_string());
    let suya = |id: i64| firma(id).is_some_and(|d| del_anio(d) || !cercanos.iter().filter_map(|a| firma(a.doc_id)).any(|x| apellidos(x) == apellidos(d) && del_anio(x)));
    let suyas: HashSet<i64> = cercanos.iter().map(|a| a.doc_id).filter(|&id| suya(id)).collect();
    let nombradas = !acotada && !suyas.is_empty();
    let cercanos: Vec<_> = cercanos.into_iter().filter(|a| !nombradas || suyas.contains(&a.doc_id)).collect();
    let acotada = acotada || nombradas || suyos.is_some();
    // lejos de la pregunta no hay nada que leer, salvo que la persona haya elegido los documentos
    let minimo = app.cfg().parecido_ajeno;
    let (leer_estos, lejos): (Vec<_>, Vec<_>) = cercanos.into_iter().partition(|a| acotada || a.parecido >= minimo);
    let de = leer_estos.len() + lejos.len();
    let total = leer_estos.len().min(p.maximo.clamp(5, 400));
    let ficha = |id: i64| docs.iter().find(|d| d.id == id);
    let nombre = |d: &Documento| json!({"doc_id": d.id, "cita": crate::mapa::citas::cita(d.firma(), d.anio, &d.titulo), "titulo": d.titulo});
    let (mut v, mut sin_nada, mut seguidos): (Vec<Aporte>, Vec<Value>, usize) = (vec![], vec![], 0);
    let mut halladas: HashSet<usize> = HashSet::new();
    let mut lector = Lector { app, ia: &ia, idioma, nombres: palabras::Nombres::default(), primero_resumen: suyos.as_ref().is_some_and(|n| n.por_hallazgos()), nombrado: suyos.is_some() };
    for (i, a) in leer_estos.iter().take(total).enumerate() {
        if parar() {
            return Ok(None);
        }
        if seguidos >= SEGUIDOS && !acotada {
            break;
        }
        // de un estudio concreto, el dato de otro no vale: encontrado, no se busca más
        let lecturas: Vec<_> = a.lecturas.iter().filter(|x| !halladas.contains(&x.0)).cloned().collect();
        if halladas.len() >= pide.todo.len() - pide.dependen().len() {
            break;
        }
        let Some(d) = ficha(a.doc_id).filter(|_| !lecturas.is_empty()) else { continue };
        fase("leer");
        avanzar(i * 90 / total.max(1), 100, format!("Leyendo {} ({} de {total}) · {} con algo que decir", crate::mapa::citas::cita(d.firma(), d.anio, &d.titulo), i + 1, v.len()));
        match lector.articulo(d, &pide, &lecturas).await? {
            Leido::Aporta(x) => {
                halladas.extend(x.dichos.iter().map(|y| y.parte).filter(|&k| suyos.is_none() && partes::de_un_estudio(&pide.todo[k].pregunta)));
                v.push(Aporte { n: v.len() + 1, ..*x });
                seguidos = 0;
            }
            Leido::Nada(falta) => {
                let mut x = nombre(d);
                // si habla de algo cercano, los siguientes aún pueden contestar
                seguidos = if falta.is_empty() { seguidos + 1 } else { 0 };
                x["falta"] = json!(falta);
                sin_nada.push(x);
            }
        }
    }
    // antes de decir que no está: el resumen solo de los más cercanos, si no se sabe de nada que les falte
    if v.is_empty() && suyos.is_none() {
        let sin_falta = |id: i64| sin_nada.iter().any(|x| x["doc_id"] == id && x["falta"].as_array().is_some_and(Vec::is_empty));
        let otra_vez: Vec<_> = leer_estos.iter().take(total).filter(|a| sin_falta(a.doc_id)).take(RELEER).collect();
        for (i, a) in otra_vez.iter().enumerate() {
            if parar() {
                return Ok(None);
            }
            let Some(d) = ficha(a.doc_id) else { continue };
            avanzar(90, 100, format!("Leyendo {} ({} de {}) · {} con algo que decir", crate::mapa::citas::cita(d.firma(), d.anio, &d.titulo), i + 1, otra_vez.len(), v.len()));
            if let Leido::Aporta(x) = lector.solo_su_resumen(d, &pide, &a.lecturas).await? {
                sin_nada.retain(|y| y["doc_id"] != d.id);
                v.push(Aporte { n: v.len() + 1, ..*x });
            }
        }
    }
    // «¿cuántos ítems tiene ese instrumento?»: ya se sabe cuál es, así que se pregunta por su nombre
    for i in pide.dependen() {
        pide.completar(&ia, i, &v).await;
        for (k, a) in partes::por_articulo(app, &pide.todo[i].pregunta, p.documentos.clone()).await?.into_iter().take(partes::CERCA).enumerate() {
            if parar() {
                return Ok(None);
            }
            let Some(d) = ficha(a.doc_id).filter(|_| acotada || a.parecido >= minimo) else { continue };
            avanzar(91, 100, format!("Leyendo {} ({} de {}) · {} con algo que decir", crate::mapa::citas::cita(d.firma(), d.anio, &d.titulo), k + 1, partes::CERCA, v.len()));
            let leido = lector.articulo(d, &pide, &[(i, a.pasajes)]).await?;
            let ya_esta = partes::de_un_estudio(&pide.todo[i].pregunta) && v.iter().any(|y| y.dichos.iter().any(|z| z.parte == i));
            match (leido, v.iter_mut().find(|x| x.doc_id == d.id)) {
                (Leido::Aporta(x), Some(ya)) => ya.sumar(*x),
                (Leido::Aporta(_), None) if ya_esta => {}
                (Leido::Aporta(x), None) => {
                    sin_nada.retain(|x| x["doc_id"] != d.id);
                    v.push(Aporte { n: v.len() + 1, ..*x });
                }
                (Leido::Nada(falta), None) if sin_nada.iter().all(|x| x["doc_id"] != d.id) => {
                    let mut x = nombre(d);
                    x["falta"] = json!(falta);
                    sin_nada.push(x);
                }
                _ => {}
            }
        }
    }
    let leidos = v.len() + sin_nada.len();
    if parar() {
        return Ok(None);
    }
    fase("redactar");
    avanzar(91, 100, "Volviendo a mirar los que solo se acercan…".into());
    let mut v = lector.ordenar(&pide, &docs, v).await.map_err(crate::util::externo)?;
    let contestan = &v[..v.iter().filter(|a| !a.cerca).count()];
    avanzar(92, 100, format!("Resumiendo lo que dicen {} artículos y comprobando cada frase…", contestan.len()));
    let mut frases = if v.is_empty() { vec![] } else { resumen::resumir(&ia, &p.pregunta, idioma, contestan).await.map_err(crate::util::externo)? };
    let faltan = if preguntar::montar(&frases).trim().is_empty() { pide.todo.iter().filter(|_| !v.is_empty()).map(|x| x.pregunta.clone()).collect() } else { partes::lo_que_falta(&ia, &pide, idioma, contestan, &mut frases).await };
    partes::decir_lo_supuesto(idioma, contestan, &mut frases);
    if !faltan.is_empty() {
        avanzar(96, 100, "Preguntando aparte lo que el resumen no contesta…".into());
        sueltas::preguntar(app, &ia, &p, faltan, &mut v, &mut frases, &parar).await;
    }
    if let Some(n) = suyos.filter(|_| !v.is_empty()) {
        let nada: Vec<_> = docs.iter().filter(|d| n.documentos.contains(&d.id) && !v.iter().any(|a| a.doc_id == d.id && frases.iter().any(|f| !f.quitada && f.citas.contains(&a.n)))).map(|d| breve::de_este_nada(d, idioma)).collect();
        frases.extend(nada);
    }
    let respuesta = match (v.is_empty(), preguntar::montar(&frases)) {
        (true, _) => partes::ninguno(idioma, leidos, sin_nada.iter().any(|x| x["falta"].as_array().is_some_and(|f| !f.is_empty()))),
        (_, t) if t.trim().is_empty() => sin_resumen(idioma).to_string(),
        (_, t) => t,
    };
    // cada fuente [n] es un artículo, abierto por la frase que mejor lo dice
    let fuentes: Vec<Encontrado> = v
        .iter()
        .filter_map(|a| {
            Some(Encontrado { pasaje: a.pasaje.clone()?, puntuacion: 0.0, por_palabras: None, por_significado: None, fragmento: String::new() })
        })
        .collect();
    let detalle = json!({"articulos": v, "sin_nada": sin_nada, "leidos": leidos, "de": de, "concretas": halladas.len(), "partes": if pide.todo.len() > 1 { pide.todo.iter().map(|x| x.pregunta.as_str()).collect() } else { vec![] }});
    let segundos = (inicio.elapsed().as_secs_f64() * 10.0).round() / 10.0;
    let (modelo, pregunta, documentos) = (ia.modelo_chat.clone(), p.pregunta, p.documentos);
    let v = app
        .bd(move |c| Ok(preguntar::guardar(c, &preguntar::Respuesta { pregunta: &pregunta, entendida: None, respuesta: &respuesta, fuentes: &fuentes, frases: &frases, segundos, modelo: &modelo, hilo: None, documentos: &documentos, detalle: Some(&detalle) })?))
        .await?;
    Ok(Some(v))
}

/// Hay artículos que dicen algo, pero ninguna frase que los junte se pudo confirmar.
fn sin_resumen(idioma: &str) -> &'static str {
    match idioma {
        "en" => "The articles below say something about this, but no summary sentence could be confirmed. Read what each one contributes.",
        "pt" => "Os artigos abaixo dizem algo sobre isto, mas nenhuma frase do resumo pôde ser confirmada. Leia o que cada um traz.",
        _ => "Los artículos de abajo dicen algo de esto, pero no se pudo confirmar ninguna frase que los resuma. Lee lo que aporta cada uno.",
    }
}

pub fn maximo(n: Option<usize>) -> Res<usize> {
    match n.unwrap_or(ARTICULOS) {
        n @ 5..=400 => Ok(n),
        _ => Err(malo("Elige entre 5 y 400 artículos.")),
    }
}

#[cfg(test)]
mod pruebas;
