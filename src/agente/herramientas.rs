//! Lo que el agente puede usar además de leer pasajes: tus matrices, tus análisis ya hechos y, si se le permite, las bases de
//! literatura. Lo encuentra el programa, sin preguntar al modelo ni enseñárselo; va aparte de la respuesta y con su sitio. Un
//! número equivocado dicho con seguridad es peor que ninguno: ante la duda, no se cuenta.
use super::memoria::Hallazgo;
use crate::equipos::participantes;
use crate::estadistica::{decimales, Variable};
use crate::estado::App;
use crate::literatura;
use crate::texto;
use crate::util::Res;
use regex::Regex;
use rusqlite::Connection;
use serde_json::{json, Value};
use std::collections::{BTreeMap, BTreeSet, HashSet};
use std::sync::{Arc, OnceLock};

/// Celdas que se enseñan de una matriz.
const OBRAS: usize = 60;
/// Obras de fuera que se proponen por cada parte sin contestar.
const DE_FUERA: usize = 5;

/// Palabras que dicen que se cuenta o qué se cuenta, no de qué va.
const DE_CONTAR: &[&str] = &[
    "cuantos", "cuantas", "cuales", "todos", "todas", "lista", "listame", "enumera", "compara", "articulo", "articulos", "documento", "documentos", "trabajo", "trabajos", "investigacion", "investigaciones", "obra", "obras",
    "autores", "biblioteca", "mis", "usa", "usan", "uso", "usaron", "utiliza", "utilizan", "utilizaron", "emplea", "emplean", "aplican", "aplicaron", "incluyen", "tiene", "tienen", "hacen", "hicieron", "miden", "midieron", "estan",
    "hechos", "many", "much", "which", "list", "all", "use", "used", "using", "studies", "study", "article", "articles", "paper", "papers", "document", "documents", "library", "authors", "measure", "measured", "did", "quantos",
    "quantas", "quais", "estudos", "artigos", "usam", "usaram", "medem",
];

/// Palabras de la pregunta que solo dicen qué cálculo se busca: el resto tiene que estar en el análisis.
const DE_ANALIZAR: &[&str] = &[
    "datos", "muestra", "participantes", "resultado", "resultados", "analisis", "encuesta", "encuestas", "variable", "variables", "escala", "escalas", "tesis", "base", "hay", "dicen", "salio", "sale", "salen", "encontre", "obtuve",
    "asociacion", "asocia", "asocian", "correlacion", "correlaciones", "correlaciona", "diferencia", "diferencias", "efecto", "influye", "influencia", "predice", "predicen", "grupo", "grupos", "media", "medias", "promedio", "alfa",
    "cronbach", "omega", "significativa", "significativo", "data", "sample", "survey", "results", "result", "participants", "analysis", "analyses", "thesis", "scale", "scales", "say", "show", "between", "relationship", "association",
    "correlation", "difference", "differences", "effect", "group", "groups", "mean", "means", "dados", "amostra", "analise", "analises", "tese", "relacao", "associacao", "diferenca", "diferencas", "efeito", "entre", "meus", "minha",
];

/// Las palabras de las que va la pregunta: como se comparan y como se escribieron.
fn de_que_va(pregunta: &str) -> Vec<(String, String)> {
    let escritas: Vec<&str> = pregunta.split(|c: char| !c.is_alphanumeric()).collect();
    texto::terminos(pregunta)
        .into_iter()
        .filter(|w| !DE_CONTAR.contains(&w.as_str()))
        .map(|w| {
            let escrita = escritas.iter().find(|x| texto::normalizar(x) == w).map_or(w.clone(), |x| x.to_string());
            (forma(&w), escrita)
        })
        .collect()
}

/// La palabra sin su plural ni su género: «longitudinales» y «longitudinal», «universitarias» y «universitario». Más no se
/// recorta: por la raíz, «España» sería también «español» y «estrés», «estructura».
fn forma(palabra: &str) -> String {
    let letras = |t: &str| t.chars().count();
    if letras(palabra) <= 3 {
        return palabra.into();
    }
    let sin = match palabra.strip_suffix("es") {
        Some(r) if letras(r) >= 3 && r.ends_with(['l', 'r', 'n', 'd', 'z', 'j', 's']) => r,
        _ => palabra.strip_suffix('s').unwrap_or(palabra),
    };
    let sin = if letras(sin) > 4 { sin.strip_suffix(['a', 'o']).unwrap_or(sin) } else { sin };
    sin.into()
}

fn formas(t: &str) -> BTreeSet<String> {
    texto::normalizar(t).split(|c: char| !c.is_alphanumeric()).filter(|w| !w.is_empty()).map(forma).collect()
}

const NIEGA: &str = r"\b(no|ni|sin|nunca|tampoco|ningun[oa]?s?|except[oa]?|excluid[oa]s?|not|nor|without|never|neither|except|excluded|nao|nem|sem|nenhum(a)?)\b";

/// Lo que no se puede contestar contando dónde sale una palabra: lo que se niega o se exceptúa, las alternativas («el PIL o el
/// MLQ»), las cifras y las comparaciones («más de 200 participantes»).
fn no_se_cuenta(pregunta: &str) -> bool {
    static RE: OnceLock<[Regex; 4]> = OnceLock::new();
    let [niega, compara, alterna, en_portugues] = RE.get_or_init(|| {
        [
            NIEGA,
            r"(^|[^\w-])\d|\b(salvo|solo|solamente|unicamente|mas|menos|al menos|mayor(es)? (de|que|a)|menor(es)? (de|que|a)|superior(es)?|inferior(es)?|minimo|maximo|only|just|more|less|fewer|over|under|than|least|most|apenas|somente|mais)\b",
            r"\b(o|u|or|ou)\b",
            r"\b(quant[oa]s|quais|estudos|artigos)\b",
        ]
        .map(|r| Regex::new(r).expect("patrón"))
    });
    let llana = texto::normalizar(pregunta);
    if en_portugues.is_match(&llana) {
        // en portugués «o» es «el» y «no» es «en el»
        let sin: String = llana.split_whitespace().filter(|w| !matches!(*w, "o" | "no")).collect::<Vec<_>>().join(" ");
        return niega.is_match(&sin) || compara.is_match(&sin) || alterna.is_match(&sin);
    }
    niega.is_match(&llana) || compara.is_match(&llana) || alterna.is_match(&llana)
}

/// ¿Nombra el texto esa palabra? «Sin grupo de control» la nombra para negarla: eso lo tiene que mirar una persona.
#[derive(Clone, Copy, PartialEq, PartialOrd)]
enum Nombra {
    Nada,
    Dudoso,
    Si,
}

fn nombra(valor: &str, palabra: &str) -> Nombra {
    static RE: OnceLock<Regex> = OnceLock::new();
    let niega = RE.get_or_init(|| Regex::new(NIEGA).expect("patrón"));
    let mut hay = Nombra::Nada;
    for trozo in texto::normalizar(valor).split(['.', ';', ':', '(', ')', '\n']) {
        if formas(trozo).contains(palabra) {
            let este = if niega.is_match(trozo) { Nombra::Dudoso } else { Nombra::Si };
            hay = if este > hay { este } else { hay };
        }
    }
    hay
}

struct Celda {
    doc: i64,
    columna: String,
    valor: String,
    pagina: Option<i64>,
    estado: String,
}

/// «¿Cuántos estudios con adolescentes usan el PIL?»: en qué artículos de una matriz se nombran esas palabras, artículo a
/// artículo. `elegidos`: solo entre esos documentos; vacío, todos los de la matriz.
pub fn en_matrices(con: &Connection, parte: usize, pregunta: &str, elegidos: &[i64]) -> rusqlite::Result<Option<Hallazgo>> {
    let palabras = de_que_va(pregunta);
    if palabras.is_empty() || no_se_cuenta(pregunta) {
        return Ok(None);
    }
    let matrices: Vec<(i64, String, String)> =
        con.prepare(&format!("SELECT id, nombre, columnas FROM matrices WHERE revision_id IS NULL AND id NOT IN ({}) ORDER BY id DESC LIMIT 50", crate::matriz::segunda::a_medias()))?.query_map([], |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?)))?.collect::<rusqlite::Result<_>>()?;
    let mut halladas: Vec<((bool, usize), String, Hallazgo)> = vec![];
    for (id, nombre, columnas) in matrices {
        if let Some((peso, datos)) = contar(con, id, &nombre, &columnas, &palabras, elegidos)? {
            halladas.push((peso, nombre, Hallazgo { herramienta: "matriz", parte, datos, enlace: format!("#matriz/{id}") }));
        }
    }
    // la que tenga alguno y sea más grande; las demás, por su nombre
    let Some(mejor) = (0..halladas.len()).rev().max_by_key(|&i| halladas[i].0) else { return Ok(None) };
    let (_, _, mut h) = halladas.remove(mejor);
    let mut otras: Vec<String> = halladas.into_iter().filter(|x| x.0 .0).map(|x| x.1).collect();
    let mut vistas = HashSet::new();
    otras.retain(|n| vistas.insert(n.clone()));
    otras.truncate(3);
    h.datos["otras"] = json!(otras);
    Ok(Some(h))
}

type Contado = ((bool, usize), Value);

fn contar(con: &Connection, id: i64, nombre: &str, columnas: &str, palabras: &[(String, String)], elegidos: &[i64]) -> rusqlite::Result<Option<Contado>> {
    let docs: BTreeSet<i64> = con
        .prepare_cached("SELECT m.doc_id FROM matriz_documentos m JOIN documentos d ON d.id=m.doc_id WHERE m.matriz_id=?")?
        .query_map([id], |r| r.get(0))?
        .collect::<rusqlite::Result<Vec<i64>>>()?
        .into_iter()
        .filter(|d| elegidos.is_empty() || elegidos.contains(d))
        .collect();
    let cols: BTreeMap<String, String> =
        serde_json::from_str::<Vec<Value>>(columnas).unwrap_or_default().into_iter().filter_map(|c| Some((c["id"].as_str()?.to_string(), c["nombre"].as_str()?.to_string()))).collect();
    let celdas: Vec<Celda> = con
        .prepare_cached("SELECT doc_id, columna, valor, pagina, estado FROM celdas WHERE matriz_id=? AND estado<>'no_consta' AND trim(valor)<>'' ORDER BY doc_id")?
        .query_map([id], |r| Ok(Celda { doc: r.get(0)?, columna: r.get(1)?, valor: r.get(2)?, pagina: r.get(3)?, estado: r.get(4)? }))?
        .collect::<rusqlite::Result<Vec<_>>>()?
        .into_iter()
        .filter(|c| docs.contains(&c.doc) && cols.contains_key(&c.columna))
        .collect();
    let rellena: HashSet<(i64, &str)> = celdas.iter().map(|c| (c.doc, c.columna.as_str())).collect();
    // de cada artículo, lo peor de lo que se sabe de cada palabra; y dónde se vio
    let mut como: BTreeMap<i64, Nombra> = docs.iter().map(|&d| (d, Nombra::Si)).collect();
    let mut puede: BTreeMap<i64, bool> = docs.iter().map(|&d| (d, true)).collect();
    let mut vistas: BTreeMap<usize, bool> = BTreeMap::new();
    let (mut dichas, mut donde): (Vec<&str>, Vec<&str>) = (vec![], vec![]);
    for (w, escrita) in palabras {
        let suyas: Vec<(usize, Nombra)> = celdas.iter().enumerate().map(|(i, c)| (i, nombra(&c.valor, w))).filter(|x| x.1 != Nombra::Nada).collect();
        // «instrumento», «diseño»: el nombre de una columna solo pide que esa casilla diga algo
        let columna: BTreeSet<&str> = if suyas.is_empty() { cols.iter().filter(|(_, n)| formas(n).contains(w)).map(|(c, _)| c.as_str()).collect() } else { suyas.iter().map(|x| celdas[x.0].columna.as_str()).collect() };
        if columna.is_empty() {
            return Ok(None); // la matriz no sabe nada de eso
        }
        for &d in &docs {
            let vacia = columna.iter().any(|c| !rellena.contains(&(d, *c)));
            let este = if suyas.is_empty() {
                if columna.iter().any(|c| rellena.contains(&(d, *c))) { Nombra::Si } else { Nombra::Nada }
            } else {
                suyas.iter().filter(|x| celdas[x.0].doc == d).fold(Nombra::Nada, |a, x| if x.1 > a { x.1 } else { a })
            };
            if este == Nombra::Nada && !vacia {
                puede.insert(d, false);
            }
            como.entry(d).and_modify(|x| *x = if este < *x { este } else { *x });
        }
        for (i, si) in suyas {
            *vistas.entry(i).or_default() |= si == Nombra::Dudoso;
        }
        if !columna.is_empty() && celdas.iter().any(|c| nombra(&c.valor, w) != Nombra::Nada) {
            dichas.push(escrita);
            donde.extend(columna.iter().filter_map(|c| cols.get(*c)).map(String::as_str));
        }
    }
    if dichas.is_empty() {
        return Ok(None);
    }
    let cuantos = |que: Nombra| como.values().filter(|x| **x == que).count();
    let (casan, dudosos) = (cuantos(Nombra::Si), cuantos(Nombra::Dudoso));
    let sin_dato = docs.iter().filter(|d| como[d] == Nombra::Nada && puede[d]).count();
    let suyas: Vec<(&Celda, bool)> = vistas.iter().map(|(&i, &dudosa)| (&celdas[i], dudosa)).filter(|(c, _)| como[&c.doc] != Nombra::Nada).collect();
    let mut obras = vec![];
    for (c, dudosa) in suyas.iter().take(OBRAS) {
        let (titulo, autores, anio): (String, String, Option<i64>) = con.prepare_cached("SELECT titulo, autores, anio FROM documentos WHERE id=?")?.query_row([c.doc], |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?)))?;
        obras.push(json!({"doc_id": c.doc, "titulo": titulo, "autores": autores, "anio": anio, "columna": cols[&c.columna], "valor": c.valor, "pagina": c.pagina, "por_revisar": c.estado == "revisar", "dudosa": dudosa}));
    }
    let mut puestas = HashSet::new();
    donde.retain(|c| puestas.insert(*c));
    let datos = json!({"matriz": nombre, "casan": casan, "dudosos": dudosos, "sin_dato": sin_dato, "total": docs.len(), "palabras": dichas, "columnas": donde, "obras": obras, "mas": suyas.len().saturating_sub(OBRAS)});
    Ok(Some(((casan + dudosos > 0, docs.len()), datos)))
}

/// ¿Pregunta por sus propios datos?
pub fn de_los_suyos(pregunta: &str) -> bool {
    static RE: OnceLock<Regex> = OnceLock::new();
    RE.get_or_init(|| {
        Regex::new(r"\b(mis (datos|participantes|entrevistas|entrevistad[oa]s|resultados|analisis|encuestas?|variables|escalas)|mi (estudio|muestra|encuesta|tesis|analisis|base de datos)|my (data|study|sample|results|surveys?|participants|interviews?|analys[ie]s|thesis)|(meus|minhas?|meu) (dados|resultados|participantes|entrevistas|amostra|estudo|analises?|tese))\b")
            .expect("patrón")
    })
    .is_match(&texto::normalizar(pregunta))
}

/// Las variables que usa un análisis, estén en el papel que estén.
fn variables_de(pedido: &Value) -> Vec<String> {
    fn textos(v: &Value, salen: &mut Vec<String>) {
        match v {
            Value::String(t) if !salen.contains(t) => salen.push(t.clone()),
            Value::Array(a) => a.iter().for_each(|x| textos(x, salen)),
            Value::Object(m) => m.values().for_each(|x| textos(x, salen)),
            _ => {}
        }
    }
    let mut v = vec![];
    for k in ["roles", "variables", "vars"] {
        textos(&pedido[k], &mut v);
    }
    for factor in pedido["opciones"]["modelo"].as_array().into_iter().flatten() {
        textos(&factor["items"], &mut v);
    }
    v
}

/// Los análisis guardados que usan todo lo que se pregunta. Con las cifras, solo los que usan eso y nada más: la correlación más
/// fuerte entre tres variables no es la de las dos que se preguntan. Solo para quien puede ver los datos del estudio.
pub fn en_analisis(con: &Connection, parte: usize, pregunta: &str) -> rusqlite::Result<Vec<Hallazgo>> {
    if participantes::apartados() || !de_los_suyos(pregunta) {
        return Ok(vec![]);
    }
    let palabras: Vec<String> = de_que_va(pregunta).into_iter().filter(|w| !DE_ANALIZAR.contains(&texto::normalizar(&w.1).as_str())).map(|w| w.0).collect();
    if palabras.is_empty() {
        return Ok(vec![]);
    }
    type Fila = (i64, String, String, String, String, bool, String);
    let todos: Vec<Fila> = con
        .prepare("SELECT a.id, a.titulo, a.pedido, a.salida, a.guion, coalesce(t.huella<>a.huella, 0), coalesce(t.variables, '[]') FROM datos_analisis a LEFT JOIN datos_tablas t ON t.id=a.tabla_id ORDER BY a.id DESC LIMIT 500")?
        .query_map([], |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?, r.get(3)?, r.get(4)?, r.get(5)?, r.get(6)?)))?
        .collect::<rusqlite::Result<_>>()?;
    let mut v: Vec<(bool, usize, Hallazgo)> = vec![];
    for (id, titulo, pedido, salida, guion, cambiados, variables) in todos {
        let etiquetas: Vec<Variable> = serde_json::from_str(&variables).unwrap_or_default();
        let suyas: Vec<(String, BTreeSet<String>)> = variables_de(&serde_json::from_str(&pedido).unwrap_or_default())
            .into_iter()
            .map(|n| {
                let titulo = etiquetas.iter().find(|x| x.nombre == n).map_or(n.as_str(), Variable::titulo).to_string();
                // «sentido1», «busca_ayuda»
                let llana = formas(&format!("{n} {titulo}").replace(|c: char| c == '_' || c.is_ascii_digit(), " "));
                (titulo, llana)
            })
            .collect();
        let del_titulo = formas(&titulo);
        if !palabras.iter().all(|w| del_titulo.contains(w) || suyas.iter().any(|x| x.1.contains(w))) {
            continue;
        }
        let justo = suyas.iter().all(|x| palabras.iter().any(|w| x.1.contains(w)));
        let s = decimales::a_la_vista(&serde_json::from_str(&salida).unwrap_or_default(), &guion);
        let lectura: Vec<&str> = s["lectura"].as_array().into_iter().flatten().filter_map(Value::as_str).take(3).filter(|_| justo).collect();
        let apa = s["apa"].as_str().filter(|_| justo).unwrap_or("");
        let nombres: Vec<&str> = suyas.iter().map(|x| x.0.as_str()).collect();
        let datos = json!({"id": id, "titulo": titulo, "apa": apa, "lectura": lectura, "variables": nombres, "justo": justo, "cambiados": cambiados});
        v.push((justo, suyas.len(), Hallazgo { herramienta: "analisis", parte, datos, enlace: format!("#analisis/r/{id}") }));
    }
    let hay_justos = v.iter().any(|x| x.0);
    v.retain(|x| x.0 == hay_justos);
    v.sort_by_key(|x| x.1);
    Ok(v.into_iter().take(3).map(|x| x.2).collect())
}

/// Obras de fuera que podrían contestar lo que tu biblioteca no contesta. Es una propuesta: nadie las ha leído. Se dice qué se
/// consultó y, si no salió nada, si fue porque no lo hay o porque las bases no respondieron.
pub async fn fuera(app: &Arc<App>, parte: usize, pregunta: &str) -> Res<Hallazgo> {
    let b = crate::web::literatura::BuscaLit { q: pregunta.trim_matches(['¿', '?', ' ']).to_string(), ..Default::default() };
    let p = crate::web::literatura::armar(app, &b)?;
    let s = literatura::buscar_en_todas(&app.fuentes, &app.cred(), &p, literatura::Con::nada()).await;
    let obras: Vec<Value> = s
        .obras
        .iter()
        .take(DE_FUERA)
        .map(|o| json!({"titulo": o.referencia.titulo, "autores": o.referencia.autores, "anio": o.referencia.anio, "doi": o.referencia.doi}))
        .collect();
    let (bien, mal): (Vec<_>, Vec<_>) = s.estados.iter().partition(|e| e.estado == "ok");
    let nombres = |v: &[&literatura::EstadoFuente]| v.iter().map(|e| e.nombre).collect::<Vec<_>>();
    let datos = json!({"consulta": b.q, "obras": obras, "bases": nombres(&bien), "fallan": nombres(&mal)});
    Ok(Hallazgo { herramienta: "literatura", parte, enlace: format!("#literatura/{}", b.q), datos })
}

#[cfg(test)]
mod pruebas;
