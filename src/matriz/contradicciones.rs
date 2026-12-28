//! Contradicciones entre estudios: se comparan de dos en dos las filas cuyo dato se parece y se proponen las que responden
//! a la misma pregunta con respuestas contrarias. Una propuesta solo cuenta si la persona la acepta, y al lado se enseña en
//! qué se diferencian los estudios: muchas veces no se contradicen, sino que miraron a otra gente o con otra escala.
use super::*;

const COMPARAR: &str = "Comparas lo que concluyen dos estudios distintos. Mira solo si responden a la MISMA pregunta (la misma relación entre las mismas cosas, o la misma propiedad de la misma escala) y, si es así, si la respuesta es la contraria.
- pregunta_a: la pregunta que responde el estudio A, en pocas palabras (sin la respuesta).
- pregunta_b: la que responde el estudio B.
- relacion:
  «opuestas»: misma pregunta y respuestas incompatibles: uno encuentra el efecto y el otro no, o en sentido contrario.
  «coinciden»: misma pregunta y misma respuesta, aunque cambien las cifras, el tamaño del efecto (pequeño, moderado, grande) o las palabras, y también si dicen lo mismo del revés («con más A hay más B» y «con menos A hay menos B»).
  «distintas»: la pregunta es otra: otra variable, otro resultado, otro grupo de personas o condición, otra escala, o uno solo describe, propone o comenta.";

const PREGUNTAR: &str = "Conviertes la conclusión de un estudio en una pregunta de sí o no sobre lo mismo, siempre en afirmativo («¿el café reduce…?», «¿las mujeres tienen más… que los hombres?», «¿la escala tiene dos factores?»), aunque el estudio responda que no. La pregunta nombra lo que se compara o relaciona, en qué sentido y, si la conclusión se limita a un grupo, país o condición, también eso. Sin cifras ni tamaños: no preguntes si el efecto es pequeño, grande o fuerte, sino si existe y en qué sentido.";

const RESPONDER: &str = "Lees la conclusión de un estudio y una pregunta de sí o no. Di qué respuesta da ese estudio a la pregunta:
- «sí»: lo que encontró significa que sí, aunque lo diga del revés (si los hombres tienen menos, las mujeres tienen más; si con menos horas empeora, con más horas mejora) o con otras palabras.
- «no»: encontró que no pasa, que no hay diferencia o relación, o que pasa lo contrario.
- «no lo dice»: habla de otra cosa, de otro grupo, país, edad, condición, resultado o escala, o la conclusión no basta para saberlo.
Primero escribe en «razon» la comparación, en pocas palabras.";

/// Cuántos vecinos de cada fila se comparan y desde qué parecido merece la pena.
const VECINOS: usize = 6;
const PARECIDO: f32 = 0.5;

#[derive(Debug, Clone, PartialEq)]
pub struct Hallazgo {
    pub doc: i64,
    pub valor: String,
    pub cita: String,
}

impl Hallazgo {
    fn texto(&self) -> String {
        if self.cita.is_empty() {
            self.valor.clone()
        } else {
            format!("{}. «{}»", self.valor.trim_end_matches('.'), self.cita)
        }
    }
}

/// Pide un objeto al modelo; si no sabe darlo, `null`: una pareja que no se entiende no se propone.
async fn pedir(ia: &Ia, sistema: &str, usuario: &str, maximo: u32, forma: Value) -> Result<Value, String> {
    match ia.json_con_forma(sistema, usuario, maximo, forma).await {
        Err(e) if e == crate::ia::SIN_FORMATO => Ok(Value::Null),
        r => r,
    }
}

/// La pregunta a la que los dos estudios responden lo contrario, si la hay. Son dos filtros distintos: primero el modelo
/// compara las conclusiones en los dos órdenes; si las ve opuestas, se hace una misma pregunta de sí o no a cada estudio por
/// separado (la pregunta sale primero de uno y luego del otro), y solo vale si uno dice sí y el otro no. Así no pasa lo mismo
/// dicho al revés.
pub async fn se_contradicen(ia: &Ia, a: &Hallazgo, b: &Hallazgo) -> Result<Option<String>, String> {
    let texto = |p: &str| json!({"type": "object", "required": [p], "properties": {p: {"type": "string"}}});
    let opuestas = json!({"type": "object", "required": ["pregunta_a", "pregunta_b", "relacion"], "properties": {
        "pregunta_a": {"type": "string"}, "pregunta_b": {"type": "string"}, "relacion": {"type": "string", "enum": ["opuestas", "coinciden", "distintas"]}}});
    let respuesta = json!({"type": "object", "required": ["razon", "respuesta"], "properties": {"razon": {"type": "string"}, "respuesta": {"type": "string", "enum": ["sí", "no", "no lo dice"]}}});
    let (ta, tb) = (a.texto(), b.texto());
    if mismo_sentido(&ta, &tb) {
        return Ok(None);
    }
    for (x, y) in [(&ta, &tb), (&tb, &ta)] {
        if pedir(ia, COMPARAR, &format!("Estudio A: {x}\n\nEstudio B: {y}"), 220, opuestas.clone()).await?["relacion"] != "opuestas" {
            return Ok(None);
        }
    }
    for x in [&ta, &tb] {
        let r = pedir(ia, PREGUNTAR, &format!("Conclusión: {x}"), 120, texto("pregunta")).await?;
        let pregunta = r["pregunta"].as_str().unwrap_or("").trim();
        // dos porcentajes distintos en dos muestras no se contradicen
        if pregunta.is_empty() || pregunta.contains('%') {
            continue;
        }
        let mut dicen = vec![];
        for y in [&ta, &tb] {
            let r = pedir(ia, RESPONDER, &format!("Pregunta: {pregunta}\n\nConclusión del estudio: {y}"), 160, respuesta.clone()).await?;
            dicen.push(r["respuesta"].as_str().unwrap_or("").to_string());
        }
        if dicen == ["sí", "no"] || dicen == ["no", "sí"] {
            return Ok(Some(mayuscula(pregunta)));
        }
    }
    Ok(None)
}

/// Los dos dan la misma medida con el mismo signo y ninguno dice que no haya efecto: cambia el tamaño, no la respuesta.
pub fn mismo_sentido(a: &str, b: &str) -> bool {
    let nulo = |t: &str| {
        let n = format!(" {} ", texto::normalizar(t));
        [" no ", " not ", " sin ", " unrelated", " n.s", " ns ", " ningun", " neither ", "p > ", "p = .1", "p = .2", "p = .3", "p = .4", "p = .5", "p = .6", "p = .7", "p = .8", "p = .9"].iter().any(|x| n.contains(x))
    };
    // correlaciones y diferencias, frente a 0; razones, frente a 1
    let sentido = |t: &str| {
        let e = efecto(t);
        let v = e.valor.or(e.r)?;
        let centro = if ["or", "rr", "hr"].contains(&e.medida.to_lowercase().as_str()) { 1.0 } else { 0.0 };
        (v != centro).then_some((e.medida, v > centro))
    };
    !nulo(a) && !nulo(b) && matches!((sentido(a), sentido(b)), (Some(x), Some(y)) if x == y)
}

/// «¿el café reduce…?» → «¿El café reduce…?»
fn mayuscula(p: &str) -> String {
    let i = p.find(|c: char| c.is_alphabetic()).unwrap_or(0);
    let mut resto = p[i..].chars();
    format!("{}{}{}", &p[..i], resto.next().map(|c| c.to_uppercase().to_string()).unwrap_or_default(), resto.as_str())
}

/// Las parejas que merece la pena comparar: cada fila con las que más se le parecen, sin repetir.
pub fn parejas(vectores: &[Vec<f32>]) -> Vec<(usize, usize)> {
    let punto = |a: &[f32], b: &[f32]| {
        let n = |v: &[f32]| v.iter().map(|x| x * x).sum::<f32>().sqrt().max(1e-9);
        a.iter().zip(b).map(|(x, y)| x * y).sum::<f32>() / (n(a) * n(b))
    };
    let mut v: Vec<(f32, usize, usize)> = vec![];
    for i in 0..vectores.len() {
        let mut suyos: Vec<(f32, usize)> = (0..vectores.len()).filter(|j| *j != i).map(|j| (punto(&vectores[i], &vectores[j]), j)).filter(|x| x.0 >= PARECIDO).collect();
        suyos.sort_by(|a, b| b.0.total_cmp(&a.0));
        v.extend(suyos.into_iter().take(VECINOS).map(|(p, j)| (p, i.min(j), i.max(j))));
    }
    v.sort_by(|a, b| b.0.total_cmp(&a.0).then((a.1, a.2).cmp(&(b.1, b.2))));
    let mut vistas = HashSet::new();
    v.into_iter().filter(|x| vistas.insert((x.1, x.2))).map(|x| (x.1, x.2)).collect()
}

fn hallazgos(con: &Connection, id: i64, columna: &str) -> Res<Vec<Hallazgo>> {
    if !columnas(con, id)?.iter().any(|c| c.id == columna) {
        return Err(malo("Esa columna no está en la matriz."));
    }
    Ok(con
        .prepare("SELECT doc_id, valor, cita FROM celdas WHERE matriz_id=? AND columna=? AND estado IN ('comprobada','corregida') AND valor<>'' ORDER BY doc_id")?
        .query_map(params![id, columna], |r| Ok(Hallazgo { doc: r.get(0)?, valor: r.get(1)?, cita: r.get(2)? }))?
        .collect::<Result<_, _>>()?)
}

/// Compara las filas de una columna y guarda las propuestas. Lo que la persona ya decidió no se vuelve a preguntar.
pub async fn buscar(app: &Arc<App>, id: i64, columna: String, parar: impl Fn() -> bool, avanzar: impl Fn(usize, usize, usize)) -> Result<(usize, usize), String> {
    let col = columna.clone();
    let (v, ya) = app
        .bd(move |c| {
            let ya: HashSet<(i64, i64)> = c.prepare("SELECT doc_a, doc_b FROM contradicciones WHERE matriz_id=? AND tema=?")?.query_map(params![id, col], |r| Ok((r.get(0)?, r.get(1)?)))?.collect::<Result<_, _>>()?;
            Ok((hallazgos(c, id, &col)?, ya))
        })
        .await
        .map_err(|e| e.1)?;
    if v.len() < 2 {
        return Err("Hacen falta al menos dos estudios con ese dato comprobado.".into());
    }
    let ia = app.ia("Proponer contradicciones entre estudios");
    let vectores = ia.vectores(&v.iter().map(|h| h.valor.clone()).collect::<Vec<_>>()).await?;
    let pares: Vec<(usize, usize)> = parejas(&vectores).into_iter().filter(|(a, b)| !ya.contains(&(v[*a].doc, v[*b].doc))).collect();
    let (mut halladas, mut hechas) = (0, 0);
    for (a, b) in &pares {
        if parar() {
            break;
        }
        avanzar(hechas, pares.len(), halladas);
        if let Some(p) = se_contradicen(&ia, &v[*a], &v[*b]).await? {
            let (da, db, tema) = (v[*a].doc, v[*b].doc, columna.clone());
            let detalle = json!({"pregunta": p}).to_string();
            app.bd(move |c| Ok(c.execute("INSERT OR IGNORE INTO contradicciones(matriz_id, tema, doc_a, doc_b, relacion, detalle, fecha) VALUES (?,?,?,?,'opuestas',?,?)", params![id, tema, da, db, detalle, ahora()])?)).await.map_err(|e| e.1)?;
            halladas += 1;
        }
        hechas += 1;
    }
    if hechas > 0 {
        crate::usos::anotar(app, "Proponer contradicciones entre estudios", &format!("{hechas} parejas")).await;
    }
    Ok((hechas, halladas))
}

/// Datos del estudio que pueden explicar una respuesta distinta.
const EXPLICAN: [&str; 6] = ["diseno", "n", "poblacion", "pais", "instrumentos", "analisis"];

/// Las propuestas y lo ya decidido, con las dos celdas y en qué se diferencian los estudios.
pub fn listar(con: &Connection, id: i64) -> Res<Vec<Value>> {
    let m = completa(con, id)?;
    let fila = |doc: i64| m["filas"].as_array().and_then(|v| v.iter().find(|f| f["id"] == doc));
    let nombre = |c: &str| m["columnas"].as_array().and_then(|v| v.iter().find(|x| x["id"] == c)).map(|x| x["nombre"].clone());
    let filas: Vec<(i64, String, i64, i64, String, String)> = con
        .prepare("SELECT id, tema, doc_a, doc_b, detalle, estado FROM contradicciones WHERE matriz_id=? ORDER BY estado='rechazada', estado='aceptada', id")?
        .query_map([id], |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?, r.get(3)?, r.get(4)?, r.get(5)?)))?
        .collect::<Result<_, _>>()?;
    Ok(filas
        .into_iter()
        .filter_map(|(id, tema, a, b, detalle, estado)| {
            let (fa, fb, columna) = (fila(a)?, fila(b)?, nombre(&tema)?);
            let lado = |f: &Value| json!({"doc_id": f["id"], "titulo": f["titulo"], "cita": crate::mapa::citas::cita(f["autores"].as_str().unwrap_or(""), f["anio"].as_i64(), f["titulo"].as_str().unwrap_or("")), "celda": f["celdas"][&tema]});
            let diferencias: Vec<Value> = EXPLICAN
                .iter()
                .filter(|c| **c != tema)
                .filter_map(|c| {
                    let (x, y) = (fa["celdas"][*c]["valor"].as_str()?, fb["celdas"][*c]["valor"].as_str()?);
                    (!x.is_empty() && !y.is_empty() && texto::normalizar(x) != texto::normalizar(y)).then(|| json!({"que": nombre(c), "a": x, "b": y}))
                })
                .collect();
            let d: Value = serde_json::from_str(&detalle).unwrap_or_default();
            Some(json!({"id": id, "columna": columna, "estado": estado, "pregunta": d["pregunta"], "nota": d["nota"].as_str().unwrap_or(""), "a": lado(fa), "b": lado(fb), "diferencias": diferencias}))
        })
        .collect())
}

pub fn decidir(con: &Connection, id: i64, estado: &str, nota: Option<&str>) -> Res<()> {
    if !["propuesta", "aceptada", "rechazada"].contains(&estado) {
        return Err(malo("Estado no válido."));
    }
    let detalle: String = con.query_row("SELECT detalle FROM contradicciones WHERE id=?", [id], |r| r.get(0)).optional()?.ok_or_else(|| no_existe("Ya no existe."))?;
    let mut d: Value = serde_json::from_str(&detalle).unwrap_or_else(|_| json!({}));
    if let Some(n) = nota {
        d["nota"] = json!(n.trim().chars().take(4000).collect::<String>());
    }
    con.execute("UPDATE contradicciones SET estado=?, detalle=? WHERE id=?", params![estado, d.to_string(), id])?;
    Ok(())
}
