//! Cómo se rellena cada celda: qué pasajes se leen, qué se pregunta y qué se comprueba.
use super::*;

// ---------------------------------------------------------------- extracción

pub(super) const EXTRAER: &str = "Extraes datos de un artículo científico para una tabla. Recibes pasajes numerados de UN artículo y la lista de datos que hacen falta.
Para cada dato responde:
- valor: breve, en español, 25 palabras como mucho. Las cifras, tal como aparecen.
- cita: el fragmento del pasaje que lo demuestra, COPIADO LETRA POR LETRA en su idioma original, de 5 a 30 palabras. No traduzcas ni resumas la cita.
- pasaje: el número del pasaje del que sale la cita.
Si el dato no está en los pasajes, {\"valor\":null}. No deduzcas ni completes con lo que sepas.
Los datos son del estudio que presenta este artículo, no de otros estudios que cita.
Responde solo JSON, con una entrada por dato: {\"id_del_dato\":{\"valor\":\"…\",\"cita\":\"…\",\"pasaje\":3}}";

pub(super) const CRITERIO: &str = " (contesta en «valor» solo «sí» o «no»; si los pasajes no permiten saberlo, null)";

/// Pasajes de un grupo: los que mejor responden a cada columna y el resumen del artículo.
pub(super) const POR_COLUMNA: usize = 4;
pub(super) const MAX_CARACTERES: usize = 8500;

pub(super) struct Documento {
    /// 0 si es un borrador.
    id: i64,
    pasajes: Vec<Pasaje>,
    /// Los de un borrador: no está en la biblioteca y sus vectores no están en el índice.
    vectores: Option<HashMap<i64, Vec<f32>>>,
}

pub(super) fn consulta_de(c: &Columna) -> String {
    SERIE.iter().find(|s| s.0 == c.id).map(|s| s.3.to_string()).or_else(|| plantillas::consulta(c)).unwrap_or_else(|| format!("{}. {}", c.nombre, c.pregunta))
}

/// Palabras con las que un artículo anuncia cada dato, y si el resumen suele traerlo. Los pasajes que las tienen van
/// primero: la búsqueda por significado no distingue «limitaciones» de cualquier otra frase de la discusión.
pub(super) fn pistas(id: &str) -> (&'static [&'static str], bool) {
    match id {
        "n" | "poblacion" => (&["final sample", "analytic sample", "study included", "participants were", "a total of", "muestra estuvo", "la muestra", "participantes:", "participaron", "muestra final"], true),
        "resultado" => (&["in conclusion", "findings suggest", "results showed", "en conclusion", "los resultados muestran", "se encontro", "findings indicate"], true),
        "efecto" => (&["95% ci", "95 % ci", "odds ratio", "hazard ratio", "effect size", "tamano del efecto", "cohen", "indirect effect"], true),
        "limitaciones" => (&["limitation", "limitacion", "future research should", "futuras investigaciones"], false),
        _ => (plantillas::pistas(id), false),
    }
}

/// Los pasajes de una columna, con los que llevan sus pistas delante (como mucho dos: el resto, por parecido).
pub(super) fn con_pistas(c: &Columna, orden: Vec<i64>, d: &Documento) -> Vec<i64> {
    let (palabras, _) = pistas(&c.id);
    if palabras.is_empty() {
        return orden;
    }
    let mut con: Vec<(usize, usize, i64)> = d
        .pasajes
        .iter()
        .enumerate()
        .filter_map(|(i, p)| {
            let t = texto::normalizar(&p.texto);
            let n = palabras.iter().filter(|x| t.contains(**x)).count();
            (n > 0).then(|| (n, orden.iter().position(|id| *id == p.id).unwrap_or(100 + i), p.id))
        })
        .collect();
    con.sort_by(|a, b| b.0.cmp(&a.0).then(a.1.cmp(&b.1)));
    let mut v: Vec<i64> = con.into_iter().take(2).map(|x| x.2).collect();
    v.extend(orden.into_iter().filter(|id| !v.contains(id)).collect::<Vec<_>>());
    v
}

pub(super) fn grupos(cols: &[Columna]) -> Vec<Vec<Columna>> {
    let mut v: Vec<Vec<Columna>> = vec![];
    for g in 0..3u8 {
        let c: Vec<Columna> = cols.iter().filter(|c| SERIE.iter().any(|s| s.0 == c.id && s.4 == g)).cloned().collect();
        if !c.is_empty() {
            v.push(c);
        }
    }
    let propias: Vec<Columna> = cols.iter().filter(|c| !SERIE.iter().any(|s| s.0 == c.id)).cloned().collect();
    v.extend(propias.chunks(3).map(|x| x.to_vec()));
    v
}

/// Orden de los pasajes del documento para una columna (los de referencias y agradecimientos no cuentan).
pub(super) fn por_parecido(ind: Option<&busqueda::Indice>, vector: Option<&Vec<f32>>, doc: i64, d: &Documento) -> Vec<i64> {
    if let (Some(v), Some(propios)) = (vector, &d.vectores) {
        let puntos = |id: &i64| propios.get(id).map_or(-1.0, |x| x.iter().zip(v).map(|(a, b)| a * b).sum::<f32>());
        let mut ids: Vec<i64> = d.pasajes.iter().map(|p| p.id).collect();
        ids.sort_by(|a, b| puntos(b).total_cmp(&puntos(a)));
        return ids;
    }
    if let (Some(v), Some(ind)) = (vector, ind) {
        let son: HashSet<i64> = d.pasajes.iter().map(|p| p.id).collect();
        let cerca: Vec<i64> = ind.buscar(v, 60, Some(&HashSet::from([doc]))).into_iter().map(|x| x.0).filter(|id| son.contains(id)).collect();
        if !cerca.is_empty() {
            return cerca;
        }
    }
    d.pasajes.iter().map(|p| p.id).collect() // sin vectores: por orden de lectura
}

/// Extrae las columnas que faltan de un documento. `lista(columna, celda)` recibe cada celda en cuanto está.
/// `escala`: la que evalúa el estudio, si ya se sabe.
pub(super) async fn documento(app: &Arc<App>, ia: &Ia, doc: i64, faltan: &[Columna], escala: Option<String>, parar: &(dyn Fn() -> bool + Sync), lista: &(dyn Fn(&str, Celda) -> Res<()> + Sync)) -> Result<(), String> {
    let d = leidos(app, doc).await?;
    extraer_de(app, ia, d, faltan, escala, parar, lista).await
}

/// Lo mismo con un texto que no está en la biblioteca: recibe sus pasajes y el vector de cada uno.
pub async fn de_un_borrador(app: &Arc<App>, ia: &Ia, pasajes: Vec<Pasaje>, vectores: HashMap<i64, Vec<f32>>, faltan: &[Columna], parar: &(dyn Fn() -> bool + Sync), lista: &(dyn Fn(&str, Celda) -> Res<()> + Sync)) -> Result<(), String> {
    extraer_de(app, ia, Documento { id: 0, pasajes, vectores: Some(vectores) }, faltan, None, parar, lista).await
}

async fn leidos(app: &Arc<App>, doc: i64) -> Result<Documento, String> {
    Ok(Documento { id: doc, pasajes: app.bd(move |c| Ok(biblioteca::pasajes_de(c, doc)?)).await.map_err(|e| e.1)?.into_iter().filter(|p| !texto::seccion_excluida(&p.seccion)).collect(), vectores: None })
}

/// Lo mismo leyendo solo los pasajes que hablan de algo, los de al lado y el principio del artículo.
pub async fn de_los_que_hablan_de(app: &Arc<App>, ia: &Ia, doc: i64, habla: &(dyn Fn(&str) -> bool + Sync), faltan: &[Columna], parar: &(dyn Fn() -> bool + Sync), lista: &(dyn Fn(&str, Celda) -> Res<()> + Sync)) -> Result<(), String> {
    let mut d = leidos(app, doc).await?;
    let si: Vec<bool> = d.pasajes.iter().map(|p| habla(&p.texto)).collect();
    let mut i = 0usize;
    d.pasajes.retain(|_| {
        i += 1;
        i <= 3 || si[(i - 1).saturating_sub(1)..(i + 1).min(si.len())].contains(&true)
    });
    extraer_de(app, ia, d, faltan, None, parar, lista).await
}

/// Un artículo suele usar varias escalas: los datos se piden de la que evalúa, por su nombre, para no mezclarlas.
pub(super) fn con_escala(grupo: Vec<Columna>, escala: Option<&str>) -> Vec<Columna> {
    let Some(e) = escala else { return grupo };
    grupo.into_iter().map(|c| if plantillas::de_la_escala(&c.id) { Columna { pregunta: format!("{} (solo de «{e}»; si el dato es de otra escala o cuestionario del artículo, null)", c.pregunta), ..c } } else { c }).collect()
}

/// ¿Hay un índice de ajuste con su cifra?
fn es_ajuste(valor: &str) -> bool {
    static RE: std::sync::OnceLock<regex::Regex> = std::sync::OnceLock::new();
    RE.get_or_init(|| regex::Regex::new(r"(?i)(?:\b(?:cfi|tli|nnfi|rmsea|srmr|a?gfi|ifi|nfi|x2)\b|[χχ]\s?[²2]|chi[- ]?(?:cuadrado|square)).{0,25}?\d").expect("patrón")).is_match(valor)
}

async fn extraer_de(app: &Arc<App>, ia: &Ia, d: Documento, faltan: &[Columna], mut escala: Option<String>, parar: &(dyn Fn() -> bool + Sync), lista: &(dyn Fn(&str, Celda) -> Res<()> + Sync)) -> Result<(), String> {
    let ind = if d.vectores.is_none() { Some(busqueda::indice(app).await.map_err(|e| e.1)?) } else { None };
    // la escala, la primera: las demás columnas se preguntan sobre ella
    let (primera, resto): (Vec<Columna>, Vec<Columna>) = faltan.iter().cloned().partition(|c| c.id == "p_escala");
    let orden_grupos: Vec<Vec<Columna>> = Some(primera).filter(|v| !v.is_empty()).into_iter().chain(grupos(&resto)).collect();
    for grupo in orden_grupos {
        if parar() {
            return Ok(());
        }
        let mut grupo = con_escala(grupo, escala.as_deref());
        // los instrumentos son una lista: se leen aparte, con todo el método delante
        if let Some(i) = grupo.iter().position(|c| c.id == "instrumentos") {
            crate::tareas::fase("leer");
            if let Some(x) = usados::celda(ia, &d.pasajes, parar).await? {
                lista("instrumentos", x).map_err(|e| e.1)?;
                grupo.remove(i);
            }
            if grupo.is_empty() {
                continue;
            }
        }
        crate::tareas::fase("buscar");
        let consultas: Vec<String> = grupo.iter().map(consulta_de).collect();
        let vectores = ia.vectores(&consultas).await.ok();
        let orden: Vec<Vec<i64>> = (0..grupo.len()).map(|i| con_pistas(&grupo[i], por_parecido(ind.as_deref(), vectores.as_ref().map(|v| &v[i]), d.id, &d), &d)).collect();
        let mut vistos: HashSet<i64> = HashSet::new();
        let mut quedan = grupo.clone();
        // segunda vuelta, con otros pasajes, para lo que no apareció en la primera
        for vuelta in 0..2 {
            let elegidos = elegir(&d, &grupo, &quedan, &orden, &vistos, vuelta == 0 || quedan.iter().any(|c| pistas(&c.id).1));
            if elegidos.is_empty() {
                break;
            }
            crate::tareas::fase("leer");
            let Some(r) = preguntar_o_una_a_una(ia, &quedan, &elegidos).await? else {
                // ninguna respuesta con el formato pedido: la celda se queda vacía y se puede volver a pedir
                quedan.clear();
                break;
            };
            crate::tareas::fase("comprobar");
            vistos.extend(elegidos.iter().map(|p| p.id));
            let mut sin = vec![];
            for c in quedan {
                if r.get(&c.id).is_none() && r.get(FALLARON).is_some_and(|f| f.as_array().is_some_and(|f| f.contains(&Value::from(c.id.as_str())))) {
                    continue;
                }
                // el dato de la escala de al lado no vale: se busca otra vez y, si no aparece, no consta
                let de_otra = |x: &Celda| c.id != "p_validez" && plantillas::de_la_escala(&c.id) && escala.as_deref().is_some_and(|e| instrumentos::es_de_otra(&x.valor, &x.cita, e, &d.pasajes));
                match celda(&c, &r[&c.id], &elegidos, &d.pasajes).filter(|x| !de_otra(x)) {
                    Some(mut x) => {
                        x = arreglos::arreglada(ia, &c, x, &d.pasajes).await?;
                        if x.valor != x.cita {
                            x.valor = juez::conceptos::en_su_sitio(&x.valor, &x.cita);
                        }
                        if x.estado == "comprobada" && !lo_dice(ia, &c, &x, &d.pasajes).await? {
                            x.estado = "revisar".into();
                        }
                        if c.id == "p_escala" {
                            escala = Some(x.valor.clone());
                        }
                        lista(&c.id, x).map_err(|e| e.1)?
                    }
                    None => sin.push(c),
                }
            }
            quedan = sin;
            if quedan.is_empty() || parar() {
                break;
            }
        }
        for c in &quedan {
            lista(&c.id, Celda { estado: "no_consta".into(), ..Default::default() }).map_err(|e| e.1)?;
        }
    }
    Ok(())
}

/// Que la cita esté en el artículo no basta: una conclusión puede decir más que ella. Lo que se cuenta con palabras lo lee también el juez,
/// contra el pasaje de la cita y el siguiente. Los datos sueltos (una muestra, un país) ya se comprueban por sus cifras y sus palabras.
async fn lo_dice(ia: &Ia, c: &Columna, x: &Celda, pasajes: &[Pasaje]) -> Result<bool, String> {
    if c.tipo == "criterio" || x.valor.split_whitespace().count() < 7 || SERIE.iter().any(|s| s.0 == c.id && !["resultado", "limitaciones"].contains(&s.0)) || plantillas::de_la_escala(&c.id) {
        return Ok(true);
    }
    let Some(i) = pasajes.iter().position(|p| literal(&x.cita, &p.texto)) else { return Ok(false) };
    let contra = pasajes[i..(i + 2).min(pasajes.len())].iter().map(|p| p.texto.as_str()).collect::<Vec<_>>().join("\n");
    Ok(juez::con_apoyo(ia, &x.valor, &[contra.as_str().into()], 0, x.cita.clone()).await?.veredicto == juez::Veredicto::Respalda)
}

pub(super) fn elegir<'a>(d: &'a Documento, grupo: &[Columna], quedan: &[Columna], orden: &[Vec<i64>], vistos: &HashSet<i64>, con_resumen: bool) -> Vec<&'a Pasaje> {
    let mut ids: Vec<i64> = vec![];
    if con_resumen {
        ids.extend(d.pasajes.iter().filter(|p| p.seccion == "Resumen").take(2).map(|p| p.id));
        if ids.is_empty() {
            // sin un resumen señalado, lo que hay en la primera página (sin la línea de autores, que es corta)
            ids.extend(d.pasajes.iter().take(6).filter(|p| p.pagina.is_none_or(|n| n <= 2) && p.texto.chars().count() > 250).take(3).map(|p| p.id));
        }
    }
    // por turnos, para que ninguna columna se quede sin los suyos si no caben todos
    for k in 0..POR_COLUMNA {
        for (i, c) in grupo.iter().enumerate() {
            if !quedan.contains(c) {
                continue;
            }
            if let Some(id) = orden[i].iter().filter(|id| !vistos.contains(id)).nth(k) {
                if !ids.contains(id) {
                    ids.push(*id);
                }
            }
        }
    }
    let mut total = 0;
    let caben: HashSet<i64> = ids
        .into_iter()
        .filter(|id| {
            let n = d.pasajes.iter().find(|p| p.id == *id).map(|p| p.texto.chars().count()).unwrap_or(0);
            total += n;
            n > 0 && total <= MAX_CARACTERES
        })
        .collect();
    d.pasajes.iter().filter(|p| caben.contains(&p.id)).collect()
}

/// Clave con la que se devuelven las columnas que el modelo no supo contestar con el formato pedido.
pub(super) const FALLARON: &str = "\u{0}fallaron";

/// Pide todas las columnas juntas y, si la respuesta no tiene el formato, una a una. `None`: no salió ninguna.
pub(super) async fn preguntar_o_una_a_una(ia: &Ia, cols: &[Columna], pasajes: &[&Pasaje]) -> Result<Option<Value>, String> {
    match preguntar(ia, cols, pasajes).await {
        Ok(v) => return Ok(Some(v)),
        Err(e) if e != crate::ia::SIN_FORMATO => return Err(e),
        Err(_) => {}
    }
    let (mut v, mut fallaron) = (serde_json::Map::new(), vec![]);
    for c in cols {
        match preguntar(ia, std::slice::from_ref(c), pasajes).await {
            Ok(r) => {
                v.insert(c.id.clone(), r.get(&c.id).cloned().unwrap_or(r));
            }
            Err(e) if e == crate::ia::SIN_FORMATO => fallaron.push(Value::from(c.id.as_str())),
            Err(e) => return Err(e),
        }
    }
    if v.is_empty() {
        return Ok(None);
    }
    v.insert(FALLARON.into(), Value::Array(fallaron));
    Ok(Some(Value::Object(v)))
}

/// La forma de la respuesta: una entrada por dato. Sin ella el modelo contesta a veces «id_del_dato» o un solo dato.
pub(super) fn forma(cols: &[Columna]) -> Value {
    let dato = json!({"type": "object", "required": ["cita", "pasaje", "valor"], "properties": {
        "cita": {"type": ["string", "null"]}, "pasaje": {"type": ["integer", "null"]}, "valor": {"type": ["string", "null"]}}});
    let ids: Vec<&str> = cols.iter().map(|c| c.id.as_str()).collect();
    json!({"type": "object", "required": ids, "properties": ids.iter().map(|id| (id.to_string(), dato.clone())).collect::<serde_json::Map<_, _>>()})
}

pub(super) async fn preguntar(ia: &Ia, cols: &[Columna], pasajes: &[&Pasaje]) -> Result<Value, String> {
    let mut m = String::from("Pasajes del artículo:\n\n");
    for (i, p) in pasajes.iter().enumerate() {
        m.push_str(&format!("[{}]{} {}\n\n", i + 1, if p.seccion.is_empty() { String::new() } else { format!(" ({})", p.seccion) }, p.texto));
    }
    m.push_str("Datos que hacen falta:\n");
    for c in cols {
        m.push_str(&format!("- {}: {}{}\n", c.id, c.pregunta, if c.tipo == "criterio" { CRITERIO } else { "" }));
    }
    ia.json_con_forma(EXTRAER, &m, 140 * cols.len() as u32 + 60, forma(cols)).await
}

pub(super) fn palabras(t: &str) -> Vec<String> {
    texto::normalizar(t).split(|c: char| !c.is_alphanumeric()).filter(|x| !x.is_empty()).map(String::from).collect()
}

/// ¿Está la cita en el pasaje palabra por palabra? (sin contar acentos, signos ni espacios)
pub fn literal(cita: &str, pasaje: &str) -> bool {
    let c = palabras(cita).concat();
    c.chars().count() >= 12 && palabras(pasaje).concat().contains(&c)
}

/// La frase del documento que comparte casi todas sus palabras con una cita que el modelo no copió bien.
pub fn frase_cercana(cita: &str, pasajes: &[&Pasaje]) -> Option<(String, Option<i64>)> {
    let propias: HashSet<String> = palabras(cita).into_iter().filter(|p| p.chars().count() > 2).collect();
    if propias.len() < 4 {
        return None;
    }
    let mut mejor: Option<(f64, String, Option<i64>)> = None;
    for p in pasajes {
        for f in juez::frases_de(&p.texto) {
            let hay: HashSet<String> = palabras(&f).into_iter().collect();
            let parte = propias.iter().filter(|x| hay.contains(*x)).count() as f64 / propias.len() as f64;
            if parte >= 0.75 && mejor.as_ref().is_none_or(|m| parte > m.0) {
                mejor = Some((parte, f.clone(), p.pagina_de(&f)));
            }
        }
    }
    mejor.map(|m| (m.1, m.2))
}

/// La frase que da el tamaño de la muestra: lleva la primera cifra del valor y habla de personas.
pub(super) fn frase_con_muestra(valor: &str, pasajes: &[&Pasaje]) -> Option<(String, Option<i64>)> {
    let cifra = valor.split(|c: char| !(c.is_ascii_digit() || matches!(c, '.' | ','))).map(|x| x.trim_matches(['.', ','])).find(|x| x.chars().any(|c| c.is_ascii_digit()))?;
    const PERSONAS: [&str; 18] = ["participant", "adult", "patient", "pacient", "student", "estudiante", "sample", "muestra", "sujeto", "persona", "women", "mujeres", "adolescent", "casos", "individual", "respondent", "nurse", "estudios"];
    pasajes.iter().find_map(|p| {
        juez::frases_de(&p.texto).into_iter().find(|f| juez::cifras_ausentes(cifra, &[f]).is_empty() && { let t = texto::normalizar(f); PERSONAS.iter().any(|x| t.contains(x)) }).map(|f| { let n = p.pagina_de(&f); (f, n) })
    })
}

/// ¿Hay un tamaño del efecto con su cifra? Un estadístico con nombre («r = .45», «OR = 0.71»); ni la p sola ni un alfa.
pub(super) fn es_efecto(valor: &str) -> bool {
    static RE: std::sync::OnceLock<regex::Regex> = std::sync::OnceLock::new();
    RE.get_or_init(|| {
        let nombres = r"r|rs|rho|ρ|β|beta|b|γ|a?or|a?hr|rr|irr|d|g|v|f|η|eta|ω|δ|dif\w*|cohen|hedges|efecto\w*|effects?|ratio|correlaci[oó]n|regresi[oó]n|razón de momios|diferencia de medias";
        let apellidos = r"[²2ₚp*’'\s]{0,4}(?:indirecto|directo|total|medio|media|estandarizad\w+|de cohen|de hedges)?";
        // con su nombre; o un valor con signo o con su intervalo, que solo puede ser un efecto
        regex::Regex::new(&format!(r"(?i)(?:^|[^\p{{L}}])(?:{nombres}){apellidos}\s*(?:=|≈|:|de|fue)\s*[−–-]?\s*[0-9]*[.,]?[0-9]+|[0-9]+\s?% (?:de la asociaci[oó]n|del efecto|of the (?:association|effect)|mediad)|^[−–-]\s?0?[.,][0-9]+|^[−–-]?[0-9]*[.,][0-9]+\s*[\[(]")).expect("patrón")
    })
    .is_match(valor)
}

/// La frase habla de lo que midieron otros («has previously undergone…», «en la versión original») y no de este estudio.
pub(super) fn de_otro_estudio(cita: &str) -> bool {
    let t = texto::normalizar(cita);
    let hay = |v: &[&str]| v.iter().any(|x| t.contains(x));
    hay(&["previous", "prior stud", "original version", "original stud", "original scale", "has been reported", "have reported", "previos", "previas", "previamente", "anteriores", "version original", "estudio original", "escala original"])
        && !hay(&["our sample", "our stud", "in this stud", "present stud", "current stud", "present sample", "this sample", "este estudio", "presente estudio", "esta muestra", "nuestra", "nuestro", "esta investigacion"])
}

/// «The sample we approached consisted of 975 students. Of them, 718…»: a cuántos se invitó no es la muestra.
pub(super) fn solo_invitados(cita: &str) -> bool {
    static RE: std::sync::OnceLock<regex::Regex> = std::sync::OnceLock::new();
    RE.get_or_init(|| regex::Regex::new(r"\b(approached|(were|was) (invited|contacted|screened)|we (invited|contacted|screened)|assessed for eligibility|(fueron|se) (invit|contact)\w*|foram (convid|contact)\w*)\b").expect("patrón")).is_match(&texto::normalizar(cita))
}

/// El idioma de la escala lo tiene que decir el texto: el modelo pone a veces el del propio artículo.
fn idiomas_nombrados(valor: &str, texto_del_pasaje: &str) -> bool {
    const IDIOMAS: [&[&str]; 12] = [&["ingles", "english"], &["espanol", "spanish", "castellan"], &["portugues", "portuguese"], &["frances", "french"], &["italian"], &["aleman", "german"], &["chin", "mandarin"], &["japones", "japanese"], &["arabe", "arabic"], &["turc", "turk"], &["polac", "polish"], &["corean", "korean"]];
    let (v, t) = (texto::normalizar(valor), texto::normalizar(texto_del_pasaje));
    IDIOMAS.iter().filter(|i| i.iter().any(|x| v.contains(x))).all(|i| i.iter().any(|x| t.contains(x)))
}

/// Convierte lo que dijo el modelo en una celda comprobada contra el texto. `None`: dice que no consta.
pub(super) fn celda(c: &Columna, v: &Value, pasajes: &[&Pasaje], todos: &[Pasaje]) -> Option<Celda> {
    let texto_de = |x: &Value| match x {
        Value::String(s) => s.trim().to_string(),
        Value::Number(n) => n.to_string(),
        Value::Array(a) => a.iter().filter_map(|y| y.as_str().map(str::trim).map(String::from).or_else(|| y.is_number().then(|| y.to_string()))).collect::<Vec<_>>().join("; "),
        _ => String::new(),
    };
    let mut valor = texto_de(if v.is_object() { &v["valor"] } else { v });
    let llano = texto::normalizar(&valor);
    if valor.is_empty() || ["null", "no consta", "no especificado", "no se especifica", "no disponible", "no se menciona", "n/a", "ninguno"].contains(&llano.trim_end_matches('.')) {
        return None;
    }
    if c.id == "efecto" && !es_efecto(&valor) {
        return None; // «menor riesgo» o «fiabilidad > .80» no son un tamaño del efecto: se busca otra vez
    }
    // «no se reportan índices» es una forma de decir que no consta
    if ["no se report", "no report", "no se inform", "no se indic", "no se mencion", "no aparece"].iter().any(|x| llano.starts_with(x)) || (c.id == "p_ajuste" && !es_ajuste(&valor)) || (c.id == "p_factores" && !["factor", "dimens", "component"].iter().any(|x| llano.contains(x))) {
        return None;
    }
    if c.tipo == "criterio" {
        valor = if llano.starts_with("si") { "sí".into() } else if llano.starts_with("no") { "no".into() } else { valor };
    }
    let cita = texto_de(&v["cita"]).trim_matches(['"', '«', '»', '“', '”']).to_string();
    let elegido = v["pasaje"].as_u64().or_else(|| v["pasaje"].as_str().and_then(|s| s.trim_matches(['[', ']', ' ']).parse().ok())).and_then(|n| pasajes.get((n as usize).wrapping_sub(1)));
    // primero en el pasaje que dijo; si no, en los que leyó; si no, en todo el documento
    let donde = elegido
        .into_iter()
        .copied()
        .chain(pasajes.iter().copied())
        .chain(todos.iter())
        .find(|p| literal(&cita, &p.texto))
        .map(|p| (cita.clone(), p.pagina_de(&cita)))
        .or_else(|| {
            // a veces une dos trozos con puntos suspensivos: vale el más largo que esté tal cual
            let mut trozos: Vec<&str> = cita.split(['…', ';']).flat_map(|t| t.split("...")).flat_map(|t| t.split(". ")).map(str::trim).collect();
            trozos.sort_by_key(|t| std::cmp::Reverse(t.chars().count()));
            trozos.into_iter().filter(|t| t.split_whitespace().count() >= 4).find_map(|t| pasajes.iter().find(|p| literal(t, &p.texto)).map(|p| (t.to_string(), p.pagina_de(t))))
        })
        .or_else(|| frase_cercana(&cita, pasajes));
    // «n»: si la cifra no está en la cita, la frase que la da junto a «participantes», «adults»…
    let donde = match donde {
        d if c.id != "n" || d.as_ref().is_some_and(|(q, _)| juez::cifras_ausentes(&valor, &[q]).is_empty()) => d,
        d => frase_con_muestra(&valor, pasajes).or(d),
    };
    let Some((cita, pagina)) = donde else {
        return Some(Celda { valor, cita: String::new(), pagina: None, estado: "revisar".into() });
    };
    // las cifras del valor tienen que estar en la propia cita o, al menos, en el pasaje de donde sale
    let pasaje = todos.iter().find(|p| p.pagina_de(&cita) == pagina && literal(&cita, &p.texto)).map(|p| p.texto.as_str()).unwrap_or("");
    let cifras_bien = juez::cifras_ausentes(&valor, &[&cita, pasaje]).is_empty();
    // en la columna «n» el número tiene que estar en la cita misma
    let n_bien = c.id != "n" || juez::cifras_ausentes(&valor, &[&cita]).is_empty() && !solo_invitados(&cita);
    // la fiabilidad se confunde con la que obtuvieron otros: tiene que decirla la propia cita, y hablar de este estudio
    let propia = c.id != "p_fiabilidad" || (juez::cifras_ausentes(&valor, &[&cita]).is_empty() && !de_otro_estudio(&cita));
    // que algo falte en un artículo no lo demuestra ninguna frase suya: «K6; no se reporta fiabilidad en esta muestra»
    let sin_faltas = !["no se report", "no se inform", "no se indic", "no se mencion", "no se especific", "no consta", "not reported"].iter().any(|x| llano.contains(x));
    let idioma = c.id != "p_idioma" || idiomas_nombrados(&valor, &format!("{cita} {pasaje}"));
    Some(Celda { valor, cita, pagina, estado: if cifras_bien && n_bien && propia && idioma && sin_faltas { "comprobada" } else { "revisar" }.into() })
}

/// Rellena las celdas que faltan de toda la matriz, documento a documento. Devuelve cuántas celdas hizo.
pub async fn completar(app: &Arc<App>, id: i64, solo: Option<i64>, parar: impl Fn() -> bool + Sync, avanzar: impl Fn(usize, usize, &str) + Sync) -> Result<usize, String> {
    let pend = app.bd(move |c| pendientes(c, id)).await.map_err(|e| e.1)?;
    let pend: Vec<_> = pend.into_iter().filter(|p| solo.is_none_or(|d| d == p.0)).collect();
    let total: usize = pend.iter().map(|p| p.2.len()).sum();
    let hechas = std::sync::atomic::AtomicUsize::new(0);
    let ia = app.ia("Extraer datos de los artículos a una matriz de evidencia");
    for (doc, titulo, faltan) in &pend {
        if parar() {
            break;
        }
        let n = || hechas.load(std::sync::atomic::Ordering::Relaxed);
        avanzar(n(), total, titulo);
        let guardar = |col: &str, x: Celda| -> Res<()> {
            let con = app.conexion()?;
            guardar_celda(&con, id, *doc, col, &x, &ia.modelo_chat)?;
            hechas.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
            avanzar(n(), total, titulo);
            Ok(())
        };
        let de = *doc;
        let escala = app.bd(move |c| Ok(c.query_row("SELECT valor FROM celdas WHERE matriz_id=? AND doc_id=? AND columna='p_escala' AND valor<>''", [id, de], |r| r.get::<_, String>(0)).ok())).await.map_err(|e| e.1)?;
        documento(app, &ia, *doc, faltan, escala, &parar, &guardar).await?;
    }
    Ok(hechas.into_inner())
}
