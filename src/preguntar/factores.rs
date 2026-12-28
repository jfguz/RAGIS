//! «¿Qué ítems forman el factor 2?»: la respuesta es una columna de la tabla de cargas. El modelo suele saltarse alguno o copiar los de otro
//! estudio que el artículo cita, así que la lista se lee de la tabla, sin IA.
use super::{Apoyo, Contexto, Frase};
use crate::analisis::tablas::{celdas, separador};
use crate::biblioteca::{self, Pasaje};
use crate::busqueda::Encontrado;
use crate::estado::App;
use crate::ia::Ia;
use crate::juez::{self, Veredicto};
use crate::texto;
use crate::util::{externo, Res};
use regex::Regex;
use std::collections::BTreeSet;
use std::sync::{Arc, OnceLock};

/// Carga mínima para decir que un ítem es de un factor, si la tabla las da todas.
const CARGA: f64 = 0.3;
/// Filas de ítems que ha de tener una tabla para ser de cargas.
const FILAS: usize = 5;

/// Por qué factor se pregunta: por su número, o por cómo se llama (lo que puede ser su nombre).
#[derive(Debug, PartialEq)]
enum Pide {
    Numero(usize),
    Nombre(Vec<String>),
}

/// El factor por el que se pregunta, si se pregunta por sus ítems.
fn cual(pregunta: &str) -> Option<Pide> {
    static ITEMS: OnceLock<Regex> = OnceLock::new();
    static NUMERO: OnceLock<Regex> = OnceLock::new();
    static ORDEN: OnceLock<Regex> = OnceLock::new();
    let n = texto::normalizar(pregunta);
    if !ITEMS.get_or_init(|| Regex::new(r"\b(items?|itens|reactivos)\b").expect("patrón")).is_match(&n) {
        return None;
    }
    let palabra = |x: &str| match x {
        "1" | "uno" | "one" | "i" | "um" | "primer" | "primero" | "first" | "primeiro" => Some(1),
        "2" | "dos" | "two" | "ii" | "dois" | "segundo" | "second" => Some(2),
        "3" | "tres" | "three" | "iii" | "tercer" | "tercero" | "third" | "terceiro" => Some(3),
        "4" | "cuatro" | "four" | "iv" | "quatro" | "cuarto" | "fourth" | "quarto" => Some(4),
        "5" | "cinco" | "five" | "v" | "quinto" | "fifth" => Some(5),
        "6" | "seis" | "six" | "vi" | "sexto" | "sixth" => Some(6),
        _ => None,
    };
    let numero = NUMERO.get_or_init(|| Regex::new(r"\b(?:factor|fator|componente?|component|dimension)\s+(\w+)\b").expect("patrón"));
    let orden = ORDEN.get_or_init(|| Regex::new(r"\b(\w+)\s+(?:factor|fator|componente?|component|dimension)\b").expect("patrón"));
    if let Some(k) = numero.captures_iter(&n).chain(orden.captures_iter(&n)).find_map(|c| palabra(&c[1])) {
        return Some(Pide::Numero(k));
    }
    // «el factor «propósito»», «el factor de propósito», «the purpose factor»
    static DETRAS: OnceLock<Regex> = OnceLock::new();
    static DELANTE: OnceLock<Regex> = OnceLock::new();
    let detras = DETRAS.get_or_init(|| Regex::new(r"\b(?:factor|fator|dimension|subescala|componente?)\s+(?:(?:de|del|llamad[oa]|called|named)\s+)?[«\x22“‘']?\s*(\w{5,}(?: \w{4,})?)").expect("patrón"));
    let delante = DELANTE.get_or_init(|| Regex::new(r"(\w{5,})[»\x22”’']?\s+(?:factor|dimension|subscale|component)\b").expect("patrón"));
    let v: Vec<String> = detras.captures_iter(&n).chain(delante.captures_iter(&n)).map(|c| c[1].to_string()).collect();
    (!v.is_empty()).then_some(Pide::Nombre(v))
}

/// «Note. Factor 1: Purpose, Factor 2: Acceptance»: cómo llama la tabla a cada uno.
fn llamados(t: &str) -> Vec<(usize, String)> {
    static RE: OnceLock<Regex> = OnceLock::new();
    let re = RE.get_or_init(|| Regex::new(r"(?i)\b(?:factor|fator|componente?|f)\s?(\d)\s?[:=–-]\s?(\p{L}[\p{L} -]{3,60})").expect("patrón"));
    re.captures_iter(t).filter_map(|c| Some((c[1].parse().ok()?, texto::normalizar(c[2].trim())))).collect()
}

/// El número del factor que se llama así, con las palabras de la pregunta o con las del idioma del artículo.
async fn por_nombre(ia: &Ia, pregunta: &str, pedidos: &[String], pasajes: &[Pasaje]) -> Result<Option<usize>, String> {
    let nombres: Vec<(usize, String)> = pasajes.iter().flat_map(|p| llamados(&p.texto)).collect();
    if nombres.is_empty() {
        return Ok(None);
    }
    let raiz = |w: &str| w.chars().take(6).collect::<String>();
    let es = |v: &[String]| nombres.iter().find(|(_, n)| v.iter().any(|x| n.split(' ').any(|w| w.chars().count() >= 4 && x.split(' ').any(|y| raiz(w) == raiz(y))))).map(|x| x.0);
    if let Some(k) = es(pedidos) {
        return Ok(Some(k));
    }
    // el artículo puede llamarlo en otro idioma: se elige entre los suyos
    let mut suyos: Vec<&str> = nombres.iter().map(|x| x.1.as_str()).collect();
    suyos.sort();
    suyos.dedup();
    suyos.push("ninguno");
    let (elegido, _) = ia.elegir("Un artículo llama a los factores de una escala por estos nombres, quizá en otro idioma que la PREGUNTA. Di por cuál se pregunta: el que significa lo mismo. Si no está, «ninguno».", &format!("PREGUNTA: {pregunta}"), "factor", &suyos).await?;
    if let Some(x) = nombres.iter().find(|x| x.1 == elegido) {
        return Ok(Some(x.0));
    }
    Ok(None)
}

/// Los ítems de cada columna de una tabla de cargas, y cuántas filas de ítems tiene. `None`: no es de cargas.
fn cargas(t: &str) -> Option<Vec<BTreeSet<u32>>> {
    static ITEM: OnceLock<Regex> = OnceLock::new();
    static COLUMNA: OnceLock<Regex> = OnceLock::new();
    let item = ITEM.get_or_init(|| Regex::new(r"(?i)^(?:í ?tems?|items?|reactivo|[a-z]{2,6})?[\s.-]*(\d{1,3})(?:[.):\s]|$)").expect("patrón"));
    let columna = COLUMNA.get_or_init(|| Regex::new(r"(?i)^(?:factor|fator|f|componente?|component|dimensi[oó]n)?\s*(\d|i{1,3}|iv|v)$").expect("patrón"));
    let lineas: Vec<&str> = t.lines().map(str::trim).filter(|l| l.starts_with('|')).collect();
    let s = lineas.iter().position(|l| separador(l)).filter(|i| *i > 0)?;
    let rotulos = celdas(lineas[s - 1]);
    let cols: Vec<usize> = (1..rotulos.len()).filter(|&i| columna.is_match(rotulos[i])).collect();
    if cols.is_empty() {
        return None;
    }
    let carga = |x: &str| x.trim_end_matches(['*', 'a', 'b', 'c']).replace(['−', '–'], "-").replace(',', ".").parse::<f64>().ok().filter(|v| v.abs() <= 1.2);
    let mut v = vec![BTreeSet::new(); cols.len()];
    let mut filas = 0;
    for l in &lineas[s + 1..] {
        let c = celdas(l);
        let Some(n) = c.first().and_then(|x| item.captures(x)).and_then(|m| m[1].parse::<u32>().ok()) else { continue };
        let suyas: Vec<(usize, f64)> = cols.iter().enumerate().filter_map(|(k, &i)| Some((k, carga(c.get(i)?)?.abs()))).collect();
        let Some(&(k, mayor)) = suyas.iter().max_by(|a, b| a.1.total_cmp(&b.1)) else { continue };
        filas += 1;
        if suyas.len() == 1 || mayor >= CARGA {
            v[k].insert(n);
        }
    }
    // una matriz de correlaciones tiene tantas columnas como filas
    (filas >= FILAS && filas >= cols.len() * 2).then_some(v)
}

fn dicho(idioma: &str, factor: usize, items: &BTreeSet<u32>, fuente: usize) -> String {
    let v: Vec<String> = items.iter().map(u32::to_string).collect();
    let (ultimo, antes) = v.split_last().expect("hay alguno");
    let lista = |y: &str| if antes.is_empty() { ultimo.clone() } else { format!("{} {y} {ultimo}", antes.join(", ")) };
    match idioma {
        "en" => format!("According to its loadings table, factor {factor} is made up of items {} [{fuente}].", lista("and")),
        "pt" => format!("Segundo a tabela de cargas, o fator {factor} é formado pelos itens {} [{fuente}].", lista("e")),
        _ => format!("Según su tabla de cargas, el factor {factor} lo forman los ítems {} [{fuente}].", lista("y")),
    }
}

/// Si se pregunta por los ítems de un factor y el artículo trae la tabla, la lista sale de ella y ocupa el lugar de las frases que daban otra.
pub(super) async fn mirar(app: &Arc<App>, ia: &Ia, pregunta: &str, ctx: &mut Contexto, v: &mut Vec<Frase>) -> Res<()> {
    let Some(pide) = cual(pregunta) else { return Ok(()) };
    // primero el artículo que se citó; si no, los encontrados por su orden
    let mut docs: Vec<i64> = vec![];
    let citados = v.iter().filter(|f| !f.quitada && f.estado == Veredicto::Respalda.id()).flat_map(|f| f.citas.clone()).filter_map(|c| ctx.fuentes.get(c.wrapping_sub(1)));
    for d in citados.chain(ctx.fuentes.iter()).map(|e| e.pasaje.doc_id) {
        if !docs.contains(&d) {
            docs.push(d);
        }
    }
    let Some(&doc) = docs.first() else { return Ok(()) };
    let todos = app.bd(move |c| Ok(biblioteca::pasajes_de(c, doc)?)).await?;
    let factor = match pide {
        Pide::Numero(k) => k,
        Pide::Nombre(v) => match por_nombre(ia, pregunta, &v, &todos).await.map_err(externo)? {
            Some(k) if k > 0 => k,
            _ => return Ok(()),
        },
    };
    let mut tablas: Vec<(Pasaje, BTreeSet<u32>)> = todos.into_iter().filter_map(|p| { let i = cargas(&p.texto)?.into_iter().nth(factor - 1)?; (!i.is_empty()).then_some((p, i)) }).collect();
    // con dos tablas de cargas distintas no se sabe de cuál se habla
    if tablas.is_empty() || tablas.iter().any(|t| t.1 != tablas[0].1) {
        return Ok(());
    }
    let (p, items) = tablas.swap_remove(0);
    let apoyo: String = p.texto.chars().take(600).collect();
    let n = ctx.fuentes.iter().position(|e| e.pasaje.id == p.id).unwrap_or_else(|| {
        ctx.obras.push(juez::obra(&p.titulo, &p.autores, p.anio));
        ctx.fuentes.push(Encontrado { pasaje: p, puntuacion: 0.0, por_palabras: None, por_significado: None, fragmento: String::new() });
        ctx.fuentes.len() - 1
    }) + 1;
    let suya = Frase { texto: dicho(ctx.idioma, factor, &items, n), citas: vec![n], estado: Veredicto::Respalda.id().into(), apoyo: Some(Apoyo { fuente: n, texto: apoyo }), ..Default::default() };
    v.retain(|f| f.estado != "aviso" && !super::dato::lista_de_items(&f.texto));
    v.insert(0, suya);
    Ok(())
}

#[cfg(test)]
mod pruebas {
    use super::*;

    const MEDIAS: &str = "Tabla 3 Matriz de componentes\n\n| | Factor 1 | Factor 2 |\n|---|---|---|\n| Í tem 3 | .79 | |\n| í tem 5 | .79 | |\n| í tem 20 | .67 | |\n| í tem 7 | .40 | |\n| í tem 12 | | .72 |\n| í tem 11 | | .65 |\n| Ω | .88 | .88 |";
    const ENTERA: &str = "Table 2\n\n| Item | 1 | 2 | 3 |\n|---|---|---|---|\n| Item 9 | .822 | -.082 | .096 |\n| Item 10 | .657 | -.028 | .136 |\n| Item 1 | .465 | .120 | -.055 |\n| Item 15 | -.033 | .815 | -.021 |\n| Item 27 | .112 | .020 | −.555 |\n| Item 30 | .112 | .020 | .155 |";

    #[test]
    fn que_factor_se_pide() {
        assert_eq!(cual("¿Qué ítems forman el factor 1 del PIL en las mujeres uruguayas?"), Some(Pide::Numero(1)));
        assert_eq!(cual("¿Qué ítems del PIL cargan en el tercer factor en la muestra clínica?"), Some(Pide::Numero(3)));
        assert_eq!(cual("Which items load on the second factor?"), Some(Pide::Numero(2)));
        assert_eq!(cual("¿Cuántos factores tiene el PIL?"), None);
        assert_eq!(cual("¿Qué ítems se eliminaron?"), None);
        assert_eq!(cual("¿Qué ítems componen el factor «propósito» en la versión turca revisada?"), Some(Pide::Nombre(vec!["proposito".into()])));
        assert_eq!(cual("Which items make up the purpose factor?"), Some(Pide::Nombre(vec!["purpose".into()])));
        assert_eq!(llamados("Note. Factor 1: Purpose, Factor 2: Acceptance, Factor 3: Efficient Perception of Reality."), [(1, "purpose".into()), (2, "acceptance".into()), (3, "efficient perception of reality".into())]);
    }

    #[test]
    fn los_items_de_cada_columna() {
        let v = |t: &str, i: usize| cargas(t).unwrap()[i].iter().copied().collect::<Vec<_>>();
        assert_eq!((v(MEDIAS, 0), v(MEDIAS, 1)), (vec![3, 5, 7, 20], vec![11, 12]));
        assert_eq!((v(ENTERA, 0), v(ENTERA, 1), v(ENTERA, 2)), (vec![1, 9, 10], vec![15], vec![27]));
        assert!(cargas("| Variable | 1 | 2 | 3 | 4 |\n|---|---|---|---|---|\n| 1. A | 1,00 | .80 | .74 | .78 |\n| 2. B | | 1 | .4 | .3 |\n| 3. C | | | 1 | .2 |\n| 4. D | | | | 1 |\n| 5. E | .1 | .2 | .3 | .4 |").is_none(), "correlaciones");
        // las descriptivas no son cargas, y dos filas no bastan
        assert!(cargas("| | PIL | Factor 1 |\n|---|---|---|\n| n | 950 | 950 |\n| Media | 113.31 | 50.09 |").is_none());
        assert_eq!(dicho("es", 1, &BTreeSet::from([3, 5, 7]), 2), "Según su tabla de cargas, el factor 1 lo forman los ítems 3, 5 y 7 [2].");
    }
}
