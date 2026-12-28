//! El tribunal: preguntas difíciles sobre un capítulo, cada una pegada a la frase que la provoca. RAGIS pregunta; las
//! respuestas las escribe quien defiende.
use super::*;
use crate::juez;

const PREGUNTAR: &str = "Formas parte de un tribunal de tesis exigente y justo. Lees un fragmento del trabajo y preparas las preguntas más difíciles que le harías a quien lo defiende. Recuerda el método que siguió: muchas debilidades están en concluir más de lo que ese método permite.
- cita: la frase del fragmento que te hace dudar, COPIADA LETRA POR LETRA, de 6 a 40 palabras.
- tipo:
  «evidencia»: afirma más de lo que prueba, habla de causa sin un experimento o da una cifra sin decir de dónde sale.
  «metodo»: la muestra, el diseño, la medida o el análisis no bastan o no se justifican.
  «concepto»: un término sin definir, o usado con dos sentidos.
  «alternativa»: hay otra explicación o teoría que no menciona.
  «alcance»: generaliza a personas, países o épocas que no estudió.
  «aporte»: no se ve qué añade a lo que ya se sabía.
- pregunta: concreta, sobre esa frase y nombrando de qué trata, que no se responda con sí o no, de 45 palabras como mucho, tratando de usted.
- prepara: qué dato, fuente o argumento habría que llevar preparado para responder, en 25 palabras como mucho.
Si la frase lleva una cita, cuenta lo que hizo otro estudio: no preguntes por su muestra o su escala como si fueran de quien defiende, sino por qué se apoya en él y qué se puede concluir. Si el trabajo ya reconoce un límite, no se lo preguntes como si no lo supiera. Como mucho dos preguntas por fragmento, y ninguna si no hay nada discutible. No preguntes por erratas ni por el formato. No inventes datos, autores ni estudios.";

pub const TIPOS: [&str; 6] = ["evidencia", "metodo", "concepto", "alternativa", "alcance", "aporte"];

/// Desde qué parecido merece la pena leer una frase de otro artículo.
const CERCA: f32 = 0.66;

pub(super) struct Pregunta {
    pub tipo: String,
    pub pregunta: String,
    pub prepara: String,
    pub cita: String,
    pub pasaje: usize,
}

/// En un texto corto se lee cada fragmento varias veces, cada vez atento a una cosa: de una sola lectura salen pocas preguntas.
type Mirada = (&'static str, &'static [&'static str]);
const MIRADAS: [Mirada; 3] = [
    ("Esta vez fíjate solo en las afirmaciones: cifras sin fuente, causas sin experimento, frases rotundas («ningún estudio», «confirma», «demuestra») y otras explicaciones posibles.", &["evidencia", "alternativa"]),
    ("Esta vez fíjate solo en el método y en lo que se concluye de él: a quién y a cuántos se estudió, cómo se eligieron, si la escala sirve para esa población, cómo se analizó y a quién se aplican las conclusiones.", &["metodo", "alcance"]),
    ("Esta vez fíjate solo en los conceptos y en la aportación: términos que se confunden o no se definen, y qué añade el trabajo.", &["concepto", "aporte"]),
];

/// Fragmentos de tamaño parecido, sin partir un pasaje.
fn fragmentos(ps: &[Pasaje], maximo: usize) -> Vec<Vec<usize>> {
    let mut v: Vec<Vec<usize>> = vec![];
    let mut largo = 0;
    for (i, p) in ps.iter().enumerate().skip(1).filter(|(_, p)| !texto::seccion_excluida(&p.seccion)) {
        let n = p.texto.chars().count();
        if v.is_empty() || largo + n > maximo {
            v.push(vec![]);
            largo = 0;
        }
        largo += n;
        v.last_mut().expect("hay uno").push(i);
    }
    v
}

/// Reparte entre tipos para que no pregunten doce veces por la muestra, y devuelve las elegidas en el orden del texto.
fn repartir(v: Vec<Pregunta>, cuantas: usize) -> Vec<Pregunta> {
    let mut por_tipo: Vec<Vec<Pregunta>> = TIPOS.iter().map(|_| vec![]).collect();
    for p in v {
        por_tipo[TIPOS.iter().position(|t| *t == p.tipo).unwrap_or(0)].push(p);
    }
    por_tipo.iter_mut().for_each(|x| x.reverse());
    // en la primera vuelta, una pregunta por frase; si faltan, se repite frase con otro tipo de pregunta, y nunca más de dos
    let mut sal: Vec<Pregunta> = vec![];
    let misma = |a: &str, b: &str| texto::frases(a).iter().any(|f| b.contains(f.as_str())) || texto::frases(b).iter().any(|f| a.contains(f.as_str()));
    for repetir in [false, true] {
        let mut hubo = true;
        while hubo && sal.len() < cuantas {
            hubo = false;
            for x in por_tipo.iter_mut() {
                if sal.len() < cuantas {
                    if let Some(i) = x.iter().rposition(|p| sal.iter().filter(|q| misma(&q.cita, &p.cita)).count() <= usize::from(repetir)) {
                        sal.push(x.remove(i));
                        hubo = true;
                    }
                }
            }
        }
    }
    sal.sort_by_key(|p| p.pasaje);
    sal
}

pub async fn tribunal(app: &Arc<App>, archivo: &str, cuerpo: &str, cuantas: usize, ingles: bool, parar: impl Fn() -> bool, avanzar: impl Fn(usize, usize, &str)) -> Result<Value, String> {
    let ia = app.ia("Proponer preguntas de tribunal sobre un texto");
    let ps = pasajes(cuerpo);
    // hacen falta más candidatas que preguntas, para poder elegir
    let hacen_falta = cuantas * 3 / 2;
    let trozos = fragmentos(&ps, 3600);
    let varias = trozos.len() * 2 < hacen_falta;
    let trozos = if varias { fragmentos(&ps, (cuerpo.chars().count() * 6 / hacen_falta).clamp(900, 3600)) } else { trozos };
    let pasadas: Vec<(&Vec<usize>, Option<&Mirada>)> = trozos.iter().flat_map(|t| if varias { MIRADAS.iter().map(|m| (t, Some(m))).collect::<Vec<_>>() } else { vec![(t, None)] }).collect();
    let metodo: String = ps.iter().skip(1).filter(|p| { let s = texto::normalizar(&p.seccion); s.contains("metod") || s.contains("method") || s.contains("diseno") }).map(|p| p.texto.as_str()).collect::<Vec<_>>().join(" ").chars().take(900).collect();
    let texto = json!({"type": "string"});
    let forma = |tipos: &[&str]| json!({"type": "object", "required": ["preguntas"], "properties": {"preguntas": {"type": "array", "maxItems": 2, "items": {"type": "object", "required": ["cita", "tipo", "pregunta", "prepara"], "properties": {
        "cita": texto, "tipo": {"type": "string", "enum": tipos}, "pregunta": texto, "prepara": texto}}}}});
    let titulo: String = ps[0].texto.chars().take(200).collect();
    let sistema = format!("{PREGUNTAR}\nEscribe «pregunta» y «prepara» en {}. La cita, en el idioma del texto.", if ingles { "inglés" } else { "español" });
    let mut v = reglas::preguntas(&ps, ingles);
    let mut leidas = 0;
    for (i, (trozo, mirada)) in pasadas.iter().enumerate() {
        if parar() {
            break;
        }
        avanzar(i, pasadas.len() + 1, &format!("Lectura {} de {}", i + 1, pasadas.len()));
        let dentro: Vec<&Pasaje> = trozo.iter().map(|x| &ps[*x]).collect();
        let t: Vec<String> = dentro.iter().map(|p| if p.seccion.is_empty() { p.texto.clone() } else { format!("({}) {}", p.seccion, p.texto) }).collect();
        let Some(r) = crate::tareas::salvo_que(&parar, ia.json_con_forma(&format!("{sistema}\n{}", mirada.map_or("", |m| m.0)), &format!("Así empieza el trabajo: {titulo}…\n\nLo que dice de su método: {}\n\nFRAGMENTO:\n{}", if metodo.is_empty() { "nada en un apartado propio" } else { &metodo }, t.join("\n\n")), 420, forma(mirada.map_or(&TIPOS[..], |m| m.1)))).await else { break };
        leidas = i + 1;
        let r = match r {
            Err(e) if e == crate::ia::SIN_FORMATO => continue,
            r => r?,
        };
        for q in r["preguntas"].as_array().into_iter().flatten() {
            let s = |k: &str| q[k].as_str().unwrap_or("").trim().to_string();
            let cita = s("cita").trim_matches(['"', '«', '»', '“', '”']).to_string();
            // una pregunta sobre algo que el texto no dice no sirve: la cita tiene que estar
            let Some(cita) = dentro.iter().any(|p| matriz::literal(&cita, &p.texto)).then_some(cita.clone()).or_else(|| matriz::frase_cercana(&cita, &dentro).map(|x| x.0)) else { continue };
            let pasaje = trozo.iter().copied().find(|x| matriz::literal(&cita, &ps[*x].texto)).unwrap_or(trozo[0]);
            let nueva = Pregunta { tipo: s("tipo"), pregunta: s("pregunta"), prepara: s("prepara"), cita, pasaje };
            if s("pregunta").split_whitespace().count() >= 6 && !v.iter().any(|p| p.cita == nueva.cita && p.tipo == nueva.tipo) {
                v.extend(reglas::justa(nueva, cuerpo, &ps[pasaje], ingles));
            }
        }
    }
    if v.is_empty() {
        return Err("No salió ninguna pregunta: el borrador es muy corto o se canceló.".into());
    }
    avanzar(pasadas.len(), pasadas.len() + 1, "Buscando en tu biblioteca con qué responder");
    // dos preguntas casi iguales son una
    let mut vs = ia.vectores(&v.iter().map(|p| p.pregunta.clone()).collect::<Vec<_>>()).await?;
    vs.iter_mut().for_each(|x| busqueda::normalizar(x));
    let mut quedan: Vec<usize> = vec![];
    for i in 0..v.len() {
        if !quedan.iter().any(|j| vs[i].iter().zip(&vs[*j]).map(|(a, b)| a * b).sum::<f32>() > 0.9) {
            quedan.push(i);
        }
    }
    let v: Vec<Pregunta> = v.into_iter().enumerate().filter(|(i, _)| quedan.contains(i)).map(|x| x.1).collect();
    let mut sal = vec![];
    for p in repartir(v, cuantas) {
        let r = busqueda::buscar(app, &p.cita, 8, None, 1).await.map_err(|e| e.1)?;
        let mut cerca = vec![];
        for e in r.encontrados.iter().take(6) {
            cerca.push((e, juez::frases_de(&e.pasaje.texto)));
        }
        // de cada artículo, la frase más cercana; si ninguna lo está de verdad, mejor no proponer nada
        let mut textos = vec![p.cita.clone()];
        textos.extend(cerca.iter().flat_map(|c| c.1.iter().map(|f| f.chars().take(500).collect::<String>())));
        let mut vs = ia.vectores(&textos).await?;
        vs.iter_mut().for_each(|x| busqueda::normalizar(x));
        let (mut k, mut lecturas) = (1, vec![]);
        for (e, frases) in cerca {
            let n_frases = frases.len();
            let mejor = frases.into_iter().enumerate().map(|(n, f)| (vs[0].iter().zip(&vs[k + n]).map(|(a, b)| a * b).sum::<f32>(), f, n)).fold((0.0, String::new(), 0), |a, b| { if b.0 > a.0 { b } else { a } });
            k += n_frases;
            if mejor.0 >= CERCA {
                lecturas.push((mejor.0, json!({"doc_id": e.pasaje.doc_id, "cita": crate::mapa::citas::cita(&e.pasaje.autores, e.pasaje.anio, &e.pasaje.titulo), "titulo": e.pasaje.titulo, "pagina": e.pasaje.pagina, "apoyo": mejor.1, "parecido": mejor.0})));
            }
        }
        lecturas.sort_by(|a, b| b.0.total_cmp(&a.0));
        lecturas.truncate(2);
        let lecturas: Vec<Value> = lecturas.into_iter().map(|x| x.1).collect();
        let (seccion, pagina) = donde(&p.cita, &ps);
        sal.push(json!({"tipo": p.tipo, "pregunta": p.pregunta, "prepara": p.prepara, "cita": p.cita, "seccion": seccion, "pagina": pagina, "lecturas": lecturas, "respuesta": ""}));
    }
    crate::usos::anotar(app, "Proponer preguntas de tribunal sobre un texto", archivo).await;
    Ok(json!({"archivo": archivo, "fecha": ahora(), "idioma": if ingles { "en" } else { "es" }, "leidas": leidas, "lecturas": pasadas.len(), "preguntas": sal}))
}

#[cfg(test)]
mod pruebas {
    use super::*;

    #[test]
    fn reparte_entre_tipos_y_respeta_el_orden() {
        let p = |tipo: &str, n: usize| Pregunta { tipo: tipo.into(), pregunta: String::new(), prepara: String::new(), cita: format!("frase {n}."), pasaje: n };
        let v = repartir(vec![p("metodo", 1), p("metodo", 2), p("metodo", 3), p("alcance", 9), p("evidencia", 4)], 4);
        assert_eq!(v.iter().map(|x| x.pasaje).collect::<Vec<_>>(), [1, 2, 4, 9]);
        // dos preguntas sobre la misma frase solo si no hay otra
        let v = repartir(vec![p("metodo", 1), p("concepto", 1), p("alcance", 2), p("alcance", 3)], 3);
        assert_eq!(v.iter().map(|x| x.pasaje).collect::<Vec<_>>(), [1, 2, 3]);
    }
}
