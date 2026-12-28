//! Una pregunta que pide varias cosas. Cada una puede estar en un artículo distinto: se busca por separado, vale el artículo que
//! trate una, y al final se dice cuál quedó sin contestar.
use super::{resumen, Aporte, Dicho, PASAJES};
use crate::agente::plan::{self, Parte};
use crate::agente::{cubre, se_apoya};
use crate::biblioteca::Pasaje;
use crate::busqueda::{self, PorArticulo};
use crate::estado::App;
use crate::ia::Ia;
use crate::juez::Veredicto;
use crate::preguntar::{self, Frase};
use crate::util::Res;
use regex::Regex;
use std::collections::HashMap;
use std::sync::{Arc, OnceLock};

/// Entre los primeros de una parte: el artículo se lee también para ella.
pub(super) const CERCA: usize = 5;
/// Cuántos pasajes más de cada artículo se miran para encontrar sus resultados.
const SIGUIENTES: usize = 16;

pub(super) struct Pide {
    /// Todo lo que pide. Lo que no depende de otra respuesta se busca desde el principio.
    pub todo: Vec<Parte>,
}

/// Un artículo, y para qué partes de la pregunta se lee, cada una con sus pasajes.
pub(super) struct Cercano {
    pub doc_id: i64,
    pub parecido: f32,
    pub lecturas: Vec<(usize, Vec<Pasaje>)>,
}

pub(super) async fn que_pide(ia: &Ia, pregunta: &str) -> Result<Pide, String> {
    let todo: Vec<Parte> = plan::repartir(ia, pregunta).await?.into_iter().map(|x| Parte { depende: x.depende && no_se_entiende_sola(&x.pregunta), ..x }).collect();
    Ok(Pide { todo: if todo.len() > 1 && todo.iter().any(|x| !x.depende) { todo } else { vec![Parte { pregunta: pregunta.into(), depende: false }] } })
}

/// El modelo dice que depende de otra más veces de la cuenta, y entonces se buscaría tarde: «¿cuántos ítems tiene ese instrumento?»,
/// «¿qué edad tenían sus participantes?» y «¿cuántos ítems tiene?» sí; «¿cómo predijo la exclusión el sentido de la vida?», no.
fn no_se_entiende_sola(p: &str) -> bool {
    let palabras: Vec<String> = p.split(|c: char| !c.is_alphanumeric()).filter(|w| !w.is_empty()).map(str::to_lowercase).collect();
    se_apoya(p) || palabras.len() <= 5 || palabras.iter().any(|w| matches!(w.as_str(), "su" | "sus" | "seu" | "sua" | "seus" | "suas" | "it" | "they" | "them"))
}

impl Pide {
    pub fn dependen(&self) -> Vec<usize> {
        (0..self.todo.len()).filter(|&i| self.todo[i].depende).collect()
    }

    /// Escribe entera una parte que dependía de otras, con lo que ya se encontró; si no se encontró nada, se queda como estaba.
    pub async fn completar(&mut self, ia: &Ia, i: usize, v: &[Aporte]) {
        let dichas: Vec<(String, String)> = (0..i)
            .map(|k| (self.todo[k].pregunta.clone(), v.iter().flat_map(|a| &a.dichos).filter(|x| x.parte == k).map(|x| x.texto.as_str()).take(3).collect::<Vec<_>>().join(" ")))
            .filter(|x| !x.1.is_empty())
            .collect();
        self.todo[i].pregunta = preguntar::reformular(ia, &dichas, &self.todo[i].pregunta).await;
    }
}

/// Los artículos del más cercano al más lejano; si se piden varias cosas, por turnos: el más cercano a cada una, y así.
pub(super) async fn cercanos(app: &Arc<App>, pide: &Pide, docs: &[i64]) -> Res<Vec<Cercano>> {
    let mut listas = vec![];
    for (i, q) in pide.todo.iter().enumerate().filter(|x| !x.1.depende) {
        listas.push((i, por_articulo(app, &q.pregunta, docs.to_vec()).await?));
    }
    Ok(por_turnos(listas))
}

/// Los pasajes de cada artículo que se leen: los más cercanos y, de los que siguen, los que traen lo que encontró.
pub(super) async fn por_articulo(app: &Arc<App>, pregunta: &str, docs: Vec<i64>) -> Res<Vec<PorArticulo>> {
    let q = pregunta.to_string();
    busqueda::por_articulo_y(app, pregunta, docs, PASAJES, SIGUIENTES, move |ya, resto| con_resultados(&q, ya, resto)).await
}

/// La introducción se parece a la pregunta más que los resultados: «el puntaje va incrementándose según aumenta la edad» salía en el puesto
/// quince de su artículo y no se leía. Hasta dos pasajes de resultados y, si se pide un alfa o una correlación, hasta dos que traigan alguna.
fn con_resultados(pregunta: &str, ya: &[Pasaje], resto: Vec<Pasaje>) -> Vec<Pasaje> {
    let cifra = preguntar::dato::clase_de_cifra(pregunta);
    let trae = |p: &Pasaje| cifra.is_some_and(|c| c.is_match(&p.texto));
    let (mut caben, mut cifras) = (2 - ya.iter().filter(|p| p.seccion == "Resultados").count().min(2), 2 - ya.iter().filter(|p| trae(p)).count().min(2));
    resto
        .into_iter()
        .filter(|p| {
            let (r, c) = (p.seccion == "Resultados" && caben > 0, trae(p) && cifras > 0);
            caben -= usize::from(r);
            cifras -= usize::from(c);
            r || c
        })
        .collect()
}

/// «¿Qué encontró cada uno?» no lo contesta la introducción, que cuenta lo que se sabía antes: si hay de dónde elegir, no se ofrece.
pub(super) fn pide_hallazgos(pregunta: &str) -> bool {
    static RE: std::sync::OnceLock<regex::Regex> = std::sync::OnceLock::new();
    RE.get_or_init(|| regex::Regex::new(r"\b(encontr\w+|hall(o|aron|azgos?)|resultados?|conclu\w+|found|findings?|results?|achados?)\b").expect("patrón")).is_match(&crate::texto::normalizar(pregunta))
}

fn por_turnos(listas: Vec<(usize, Vec<PorArticulo>)>) -> Vec<Cercano> {
    let (mut v, mut puesto): (Vec<Cercano>, HashMap<i64, usize>) = (vec![], HashMap::new());
    let largo = listas.iter().map(|x| x.1.len()).max().unwrap_or(0);
    let mut listas: Vec<_> = listas.into_iter().map(|(i, x)| (i, x.into_iter())).collect();
    for turno in 0..largo {
        for (parte, a) in listas.iter_mut().filter_map(|(i, x)| Some((*i, x.next()?))) {
            match puesto.get(&a.doc_id) {
                None => {
                    puesto.insert(a.doc_id, v.len());
                    v.push(Cercano { doc_id: a.doc_id, parecido: a.parecido, lecturas: vec![(parte, a.pasajes)] });
                }
                Some(&i) => {
                    v[i].parecido = v[i].parecido.max(a.parecido);
                    if turno < CERCA {
                        v[i].lecturas.push((parte, a.pasajes));
                    }
                }
            }
        }
    }
    v
}

/// Lo que el resumen no contesta de una pregunta que pedía varias cosas: si un artículo lo decía, se añade; si no, se devuelve.
pub(super) async fn lo_que_falta(ia: &Ia, pide: &Pide, idioma: &str, v: &[Aporte], frases: &mut Vec<Frase>) -> Vec<String> {
    let mut faltan = vec![];
    if pide.todo.len() < 2 {
        return faltan;
    }
    let dicho = frases.iter().filter(|f| !f.quitada && f.estado == Veredicto::Respalda.id()).map(|f| preguntar::sin_citas(&f.texto)).collect::<Vec<_>>().join(" ");
    for (i, q) in pide.todo.iter().enumerate() {
        let q = q.pregunta.trim();
        if dicho.is_empty() || !cubre(ia, q, &dicho).await {
            let mut suya = None;
            let suyos: Vec<(&Aporte, &Dicho)> = v.iter().flat_map(|a| a.dichos.iter().filter(|x| x.parte == i && x.texto.chars().count() <= 500).map(move |x| (a, x))).take(2).collect();
            for (a, d) in suyos {
                if cubre(ia, q, &d.texto).await {
                    suya = Some(resumen::de_un_dicho(a, d, &if d.literal { literal(idioma, &d.texto) } else { d.texto.clone() }));
                    break;
                }
            }
            // si ya estaba dicho, el que se equivocó es quien miró si faltaba
            if suya.as_ref().is_some_and(|f: &Frase| frases.iter().any(|y| !y.quitada && y.citas.contains(&f.citas[0]) && preguntar::mismo_dato(&f.texto, &y.texto))) {
                continue;
            }
            if let Some(f) = suya {
                frases.push(f);
                continue;
            }
            faltan.push(q.to_string());
        }
    }
    faltan
}

pub(super) fn sin_contestar(idioma: &str, q: &str) -> String {
    match idioma {
        "en" => format!("The summary does not answer this: “{q}” Check what each paper says."),
        "pt" => format!("O resumo não responde a isto: «{q}» Veja o que diz cada artigo."),
        _ => format!("El resumen no contesta esto: «{q}» Mira qué dice cada artículo."),
    }
}

pub(super) fn literal(idioma: &str, t: &str) -> String {
    let (abre, cierra) = if idioma == "en" { ("“", "”") } else { ("«", "»") };
    format!("{}{abre}{t}{cierra}", al_pie_de_la_letra(idioma))
}

/// A veces cuenta el artículo en español y se preguntó en inglés: se traduce, y si no se puede sin cambiar nada, no vale.
pub(super) async fn en_el_suyo(ia: &Ia, dice: String, idioma: &str) -> Result<String, String> {
    if dice.split_whitespace().count() < 7 || preguntar::idioma(&dice) == idioma {
        return Ok(dice);
    }
    Ok(preguntar::traducir::traducida(ia, dice.trim_end_matches('.'), idioma).await?.map(|t| format!("{t}.")).unwrap_or_default())
}

/// Lo que va delante de una frase copiada del artículo.
pub(super) fn al_pie_de_la_letra(idioma: &str) -> &'static str {
    match idioma {
        "en" => "In the paper’s own words: ",
        "pt" => "Nas palavras do artigo: ",
        _ => "Con las palabras del artículo: ",
    }
}

/// ¿Pide un dato de un estudio concreto? «¿Qué edad media tenían los participantes del estudio que relaciona…?». Entonces el dato de
/// otro estudio no contesta. «¿Cómo ha cambiado el estudio de la soledad?» pregunta por un campo, no por un artículo.
pub(super) fn de_un_estudio(pregunta: &str) -> bool {
    static RE: OnceLock<(Regex, Regex)> = OnceLock::new();
    let (cual, dato) = RE.get_or_init(|| {
        let r = |t: &str| Regex::new(t).expect("patrón");
        (
            r(r"(?i)\b(?:(?:el|del|al) (?:estudio|ensayo|artículo|trabajo|metaanálisis)|(?:o|do|no|ao) (?:estudo|ensaio|artigo)|the (?:[\w-]+ ){0,4}(?:study|trial|paper|article|meta-analysis))\b"),
            r(r"(?i)\b(?:cu[aá]nt[oa]s?|quant[oa]s?|porcentaje|porcentagem|proporci[oó]n|edad|idade|valor|alfa|entropía|rmsea|dosis|muestra|qué (?:escala|instrumento|cuestionario|prueba|gen|programa|media)|how (?:many|much|old|large|long)|percentage|proportion|mean|age|alpha|entropy|dose|sample|(?:which|what) (?:scale|instrument|questionnaire|test|gene|software))\b"),
        )
    });
    cual.is_match(pregunta) && dato.is_match(pregunta)
}

/// Se leyeron artículos cercanos y ninguno sirve: no es lo mismo que no tener nada del tema. `falta`: se sabe qué no trata alguno.
pub(super) fn ninguno(idioma: &str, leidos: usize, falta: bool) -> String {
    let (dice, abajo) = match (idioma, leidos) {
        (i, 0) => return preguntar::sin_pasajes(i).into(),
        ("en", 1) => ("The paper that was read does not answer this question.".into(), " What it leaves out is below."),
        ("en", n) => (format!("None of the {n} papers that were read answers this question."), " What each one leaves out is below."),
        ("pt", 1) => ("O artigo lido não responde a esta pergunta.".into(), " Abaixo está o que lhe falta."),
        ("pt", n) => (format!("Nenhum dos {n} artigos lidos responde a esta pergunta."), " Abaixo está o que falta a cada um."),
        (_, 1) => ("El artículo que se leyó no contesta esta pregunta.".to_string(), " Abajo está de qué no habla."),
        (_, n) => (format!("Ninguno de los {n} artículos que se leyeron contesta esta pregunta."), " Abajo está de qué no habla cada uno."),
    };
    format!("{dice}{}", if falta { abajo } else { "" })
}

/// La pregunta da por hecho algo que no se encontró en el artículo que nombra: se dice delante, y detrás va lo que sí encontró.
pub(super) fn decir_lo_supuesto(idioma: &str, v: &[Aporte], frases: &mut Vec<Frase>) {
    for a in v.iter().filter(|a| !a.sin_tratar.is_empty()).rev() {
        let cosas = a.sin_tratar.iter().map(|x| format!("«{}»", x.trim())).collect::<Vec<_>>().join(", ");
        let texto = match idioma {
            "en" => format!("The question takes {cosas} for granted, but it was not found in what was read of {} [{}]. This is what the paper does say:", a.cita, a.n),
            "pt" => format!("A pergunta dá por certo {cosas}, mas não foi encontrado no que se leu de {} [{}]. O que o artigo diz é isto:", a.cita, a.n),
            _ => format!("La pregunta da por hecho {cosas}, y no se encontró en lo que se leyó de {} [{}]. Lo que sí dice el artículo es esto:", a.cita, a.n),
        };
        frases.insert(0, Frase { texto, estado: "aviso".into(), citas: vec![a.n], ..Default::default() });
    }
}

/// Cómo leer un artículo. `obligada`: es el que nombra la pregunta y esta puede dar por hecho algo falso; con permiso para no elegir nada, el
/// modelo no elegía nada, aunque tuviera delante lo que el artículo encontró.
pub(super) fn instruccion(obligada: bool) -> String {
    if obligada { super::LEER.replace(PUEDE_NO_HABER, "").replace(" Vacío si no hay frases.", "") } else { super::LEER.into() }
}

const PUEDE_NO_HABER: &str = " Si ninguna lo hace, deja la lista vacía: es lo normal en muchos artículos.";

/// «El estudio no encontró…»: obligado a contestar, el modelo lo dice también de lo que el artículo ni miró. Solo vale si lo dicen sus frases.
pub(super) fn niega(t: &str) -> bool {
    static RE: std::sync::OnceLock<regex::Regex> = std::sync::OnceLock::new();
    RE.get_or_init(|| regex::Regex::new(r"\b(no|not|nao|sin|sem|without|ningun[oa]?|nenhuma?|ni|nor|neither|tampoco|nulo|nula|null)\b").expect("patrón")).is_match(&crate::texto::normalizar(t))
}

#[cfg(test)]
mod pruebas {
    use super::*;

    #[test]
    fn se_leen_los_resultados_aunque_se_parezcan_menos() {
        let p = |id: i64, seccion: &str, t: &str| Pasaje { id, seccion: seccion.into(), texto: t.into(), ..Default::default() };
        let ids = |v: Vec<Pasaje>| v.iter().map(|p| p.id).collect::<Vec<_>>();
        let intro = [p(1, "Introducción", "Se cree que la edad influye."), p(2, "Resumen", "Se estudió la edad.")];
        let resto = || vec![p(3, "Introducción", "Otros dicen."), p(4, "Resultados", "El puntaje aumenta con la edad."), p(5, "Método", "La escala tuvo α = .89."), p(6, "Resultados", "No hubo más."), p(7, "Resultados", "Ni más.")];
        assert_eq!(ids(con_resultados("¿El sentido de vida cambia con la edad?", &intro, resto())), [4, 6]);
        assert_eq!(ids(con_resultados("¿Qué consistencia interna tiene la escala?", &intro, resto())), [4, 5, 6]);
        let ya = [p(8, "Resultados", "α = .9"), p(9, "Resultados", "ω = .8")];
        assert!(con_resultados("¿Qué fiabilidad tiene?", &ya, resto()).is_empty());
    }

    #[test]
    fn se_alterna_lo_cercano_a_cada_cosa() {
        let a = |doc_id: i64, parecido: f32, ids: &[i64]| PorArticulo { doc_id, parecido, pasajes: ids.iter().map(|&id| Pasaje { id, doc_id, ..Default::default() }).collect() };
        let muchos = |de: i64| (0..6).map(|i| a(de + i, 0.5, &[(de + i) * 10])).collect::<Vec<_>>();
        let v = por_turnos(vec![(0, vec![a(1, 0.9, &[11, 12]), a(2, 0.8, &[21]), a(3, 0.2, &[31])]), (2, vec![a(3, 0.7, &[33]), a(1, 0.6, &[10]), a(4, 0.1, &[41])])]);
        assert_eq!(v.iter().map(|x| x.doc_id).collect::<Vec<_>>(), [1, 3, 2, 4], "el mejor de cada una va delante");
        let partes = |x: &Cercano| x.lecturas.iter().map(|l| (l.0, l.1.iter().map(|p| p.id).collect::<Vec<_>>())).collect::<Vec<_>>();
        assert_eq!(partes(&v[0]), [(0, vec![11, 12]), (2, vec![10])], "cerca de las dos: se lee para las dos, con los pasajes de cada una");
        assert_eq!((v[1].parecido, partes(&v[3])), (0.7, vec![(2, vec![41])]));
        // el sexto de una parte que ya se leyó para otra no se lee otra vez
        let mut otra = muchos(101);
        otra.push(a(1, 0.1, &[10]));
        let v = por_turnos(vec![(0, muchos(1)), (1, otra)]);
        assert_eq!((v.len(), v[0].lecturas.len()), (12, 1));
    }

    #[test]
    fn cual_depende_de_otra() {
        for p in ["¿Cuántos ítems tiene ese instrumento?", "¿Qué edad media tenían sus participantes?", "¿Cuántos ítems tiene?", "How many items does it have in total?"] {
            assert!(no_se_entiende_sola(p), "{p}");
        }
        for p in ["¿Cómo predijo la exclusión social el sentido de la vida?", "What dose of sertraline is recommended for older adults?"] {
            assert!(!no_se_entiende_sola(p), "{p}");
        }
    }

    #[test]
    fn un_dato_de_un_estudio_o_un_campo() {
        for p in ["¿Qué edad media tenían los participantes del estudio que relaciona la soledad con la mortalidad?", "¿Cuántas personas tuvo el estudio de CrossFit?", "How many adults were in the 28-year Wisconsin study?"] {
            assert!(de_un_estudio(p), "{p}");
        }
        for p in ["¿Cómo ha cambiado el estudio de la soledad?", "¿Cuántos estudios miden el propósito?", "¿Qué se sabe del sentido de la vida en estudiantes universitarios?", "What instruments measure meaning in life?"] {
            assert!(!de_un_estudio(p), "{p}");
        }
    }

    #[test]
    fn leer_sin_hallar_no_es_no_tener() {
        assert!(ninguno("es", 0, false).contains("no está en tu biblioteca") && !ninguno("es", 1, false).contains("Abajo") && ninguno("es", 1, true).contains("Abajo"));
        for i in ["es", "en", "pt"] {
            assert!(ninguno(i, 12, true).contains("12") && ninguno(i, 1, true) != ninguno(i, 0, true));
        }
    }

    #[test]
    fn obligado_a_elegir() {
        let (libre, obligada) = (instruccion(false), instruccion(true));
        assert!(libre.contains("lista vacía") && !obligada.contains("vacía") && !obligada.contains("Vacío") && obligada.len() + 90 < libre.len());
        assert!(niega("El estudio no encontró ventajas") && niega("There was no difference") && !niega("Se encontraron dos factores que explican el 50 % de la varianza"));
    }
}
