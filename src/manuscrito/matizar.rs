//! Cuando una frase del borrador afirma más que la fuente que cita: en qué se pasa y cómo decirlo sin pasarse. La redacción
//! que se propone vuelve al juez con el mismo pasaje; si no lo dice, no se enseña. La persona decide si la usa.
//! La idea de ajustar la fuerza de cada afirmación a su prueba es de claude-scholar (Gaorui Zhang, MIT).
use super::*;
use super::evidencia::sin_citas;
use crate::ia::Ia;

pub const TAREA: &str = "Proponer cómo decir una frase sin afirmar más que su fuente";

#[derive(Serialize, Debug, Clone, Default, PartialEq)]
pub struct Matiz {
    /// causa | certeza | grupo | cifra | contrario | alcance | no_trata
    pub clase: String,
    /// Lo que dice la fuente sobre eso.
    pub fuente: String,
    /// La frase que la fuente sí permite; vacía si no se encontró ninguna que pasara la comprobación.
    pub nueva: String,
    pub apoyo: String,
    pub pagina: Option<i64>,
}

const CLASES: [&str; 7] = ["causa", "certeza", "grupo", "cifra", "contrario", "alcance", "no_trata"];

const REHACER: &str = "Una FRASE de un trabajo académico cita una FUENTE, pero dice más que ella o algo distinto. Compáralas y escribe la frase que la FUENTE sí permite.
«a_fuente»: lo que la FUENTE dice sobre lo mismo, en menos de 25 palabras, con sus propios términos y sus cifras.
«b_clase», en qué se pasa la FRASE:
- causa: dice que algo produce, reduce o mejora otra cosa, y la FUENTE solo vio que van juntas.
- certeza: lo dice de todos, o con más seguridad, y la FUENTE habla del promedio, de algunos o con dudas.
- grupo: lo dice de otras personas, otro país u otro lugar.
- cifra: la cifra no es la de la FUENTE.
- contrario: la FUENTE dice lo opuesto.
- alcance: habla de una variable, un análisis o un detalle que la FUENTE no da.
- no_trata: la FUENTE habla de otra cosa.
«c_nueva»: la FRASE corregida, una sola oración en el idioma de la FRASE. Cambia lo justo para que diga lo que dice la FUENTE: mismas variables, mismas personas, misma dirección y mismas cifras que ella. Si la FUENTE solo vio una relación, usa «se asocia con». No añadas nada de tu cosecha ni expliques qué falta. Si es no_trata, déjala vacía.";

fn forma() -> Value {
    json!({"type": "object", "required": ["a_fuente", "b_clase", "c_nueva"], "properties": {
        "a_fuente": {"type": "string"}, "b_clase": {"type": "string", "enum": CLASES}, "c_nueva": {"type": "string"}}})
}

fn limpia(t: &str) -> String {
    let t = t.split_whitespace().collect::<Vec<_>>().join(" ");
    let t = sin_citas(t.trim_matches(['"', '«', '»', '“', '”'])).trim().to_string();
    if t.is_empty() || t.ends_with(['.', '?', '!']) { t } else { format!("{t}.") }
}

/// En qué se pasa: lo que se puede ver sin preguntar manda sobre lo que diga el modelo.
fn clase(frase: &str, nueva: &str, pasajes: &[&str], modelo: &str) -> String {
    if !juez::cifras_ausentes(frase, pasajes).is_empty() {
        return "cifra".into();
    }
    let cifras = |t: &str| -> std::collections::BTreeSet<String> { juez::cifras(t, false).into_iter().map(|c| c.escrita).collect() };
    if !nueva.is_empty() && !cifras(frase).is_subset(&cifras(nueva)) {
        return "cifra".into();
    }
    if !nueva.is_empty() && juez::es_causal(frase) && !juez::es_causal(nueva) && modelo != "contrario" {
        return "causa".into();
    }
    // «predice» o «se asocia» no afirman una causa, aunque el modelo lo crea; y si la fuente permite decir algo, trata de eso
    let no_vale = (modelo == "causa" && !juez::es_causal(frase)) || (modelo == "no_trata" && !nueva.is_empty());
    if CLASES.contains(&modelo) && !no_vale { modelo } else { "alcance" }.into()
}

/// ¿Hablan de lo mismo? Comparten al menos dos palabras con contenido.
fn del_mismo_asunto(a: &str, b: &str) -> bool {
    let raices = |t: &str| -> std::collections::HashSet<String> { texto::terminos(t).iter().filter(|x| x.chars().count() > 3).map(|x| x.chars().take(5).collect()).collect() };
    raices(a).intersection(&raices(b)).count() >= 2
}

/// La frase que estos pasajes sí permiten. Dos intentos: el segundo sabe por qué no valió el primero; si tampoco vale, lo
/// que el modelo dijo que decía la fuente, si pasa la misma comprobación.
pub async fn matizar(ia: &Ia, frase: &str, pasajes: &[&str], obra: &str) -> Result<Matiz, String> {
    let piezas: Vec<juez::Pieza> = pasajes.iter().map(|t| juez::Pieza { de: obra, texto: t }).collect();
    let frase = limpia(frase);
    let texto = pasajes.join("\n\n");
    let base = format!("FUENTE: {}\n\nFRASE: {frase}", texto.chars().take(5000).collect::<String>());
    let mut m = Matiz::default();
    let mut nota = String::new();
    let mut fuentes: Vec<String> = vec![];
    for _ in 0..2 {
        let v = ia.json_con_forma(REHACER, &format!("{base}{nota}"), 260, forma()).await?;
        let modelo = v["b_clase"].as_str().unwrap_or("");
        let fuente = limpia(v["a_fuente"].as_str().unwrap_or(""));
        let nueva = if modelo == "no_trata" { String::new() } else { limpia(v["c_nueva"].as_str().unwrap_or("")) };
        if m.clase.is_empty() {
            (m.clase, m.fuente) = (clase(&frase, &nueva, pasajes, modelo), fuente.clone());
        }
        fuentes.push(fuente);
        if nueva.is_empty() {
            break;
        }
        if texto::normalizar(&nueva) == texto::normalizar(&frase) {
            nota = "\n\nTu respuesta anterior repetía la FRASE sin cambiarla. Cámbiala.".into();
            continue;
        }
        let j = juez::juzgar(ia, &nueva, &piezas).await?;
        if j.veredicto == Veredicto::Respalda {
            m.clase = clase(&frase, &nueva, pasajes, &m.clase);
            (m.nueva, m.apoyo) = (nueva, j.apoyo);
            return Ok(m);
        }
        nota = format!("\n\nTu respuesta anterior fue «{nueva}» y tampoco vale: {} Escribe otra más prudente.", j.motivo);
    }
    for f in fuentes.into_iter().filter(|f| f.split_whitespace().count() >= 5 && del_mismo_asunto(f, &frase)) {
        let j = juez::juzgar(ia, &f, &piezas).await?;
        if j.veredicto == Veredicto::Respalda {
            m.clase = clase(&frase, &f, pasajes, &m.clase);
            (m.nueva, m.apoyo) = (f, j.apoyo);
            break;
        }
    }
    Ok(m)
}

/// Lo mismo con un documento de la biblioteca: se miran la frase que ya se encontró, el resumen y lo más cercano.
pub async fn con_documento(app: &Arc<App>, frase: &str, doc: i64, apoyo: &str) -> Result<Matiz, String> {
    let suya = sin_citas(frase);
    let r = busqueda::buscar(app, &suya, 6, Some(vec![doc]), 6).await.map_err(|e| e.1)?;
    let todos = app.bd(move |c| Ok(biblioteca::pasajes_de(c, doc)?)).await.map_err(|e| e.1)?;
    let clave = texto::normalizar(apoyo);
    let mut ps: Vec<(String, Option<i64>)> = todos.iter().filter(|p| !clave.is_empty() && texto::normalizar(&p.texto).contains(&clave)).map(|p| (p.texto.clone(), p.pagina)).take(1).collect();
    ps.extend(todos.iter().filter(|p| p.seccion == "Resumen").take(1).map(|p| (p.texto.clone(), p.pagina)));
    ps.extend(r.encontrados.into_iter().map(|e| (e.pasaje.texto, e.pasaje.pagina)));
    let mut vistos = std::collections::HashSet::new();
    ps.retain(|p| vistos.insert(p.0.clone()));
    ps.truncate(4);
    if ps.is_empty() {
        return Err("El documento no tiene texto que mirar.".into());
    }
    let textos: Vec<&str> = ps.iter().map(|p| p.0.as_str()).collect();
    let obra = todos.first().map(|p| juez::obra(&p.titulo, &p.autores, p.anio)).unwrap_or_default();
    let mut m = matizar(&app.ia(TAREA), &suya, &textos, &obra).await?;
    m.pagina = ps.iter().find(|p| !m.apoyo.is_empty() && p.0.contains(&m.apoyo)).and_then(|p| p.1);
    crate::usos::anotar(app, TAREA, &frase.chars().take(120).collect::<String>()).await;
    Ok(m)
}

#[cfg(test)]
mod pruebas {
    use super::*;

    #[test]
    fn lo_que_se_ve_sin_preguntar_manda() {
        let p = ["El propósito se asoció con menor mortalidad (r = .20) en 340 adultos mayores."];
        let f = |frase: &str, nueva: &str, modelo: &str| clase(frase, nueva, &p, modelo);
        assert_eq!(f("El propósito redujo la mortalidad.", "El propósito se asoció con menor mortalidad.", "alcance"), "causa");
        assert_eq!(f("Participaron 500 adultos.", "Participaron 340 adultos mayores.", "grupo"), "cifra");
        assert_eq!(f("El propósito predijo la mortalidad en adolescentes.", "", "grupo"), "grupo");
        assert_eq!(f("Lo que sea.", "", "otra cosa"), "alcance");
        assert_eq!(f("El propósito predijo la mortalidad.", "El propósito se asoció con menor mortalidad.", "causa"), "alcance", "predecir no es causar");
        assert_eq!(f("El 340 era de hombres.", "Participaron adultos mayores.", "grupo"), "cifra");
        assert!(del_mismo_asunto("El propósito y la mortalidad", "Mortalidad según el propósito") && !del_mismo_asunto("Los volcanes son activos", "El propósito en la vida"));
    }

    #[test]
    fn la_frase_sin_comillas_ni_citas() {
        assert_eq!(limpia(" «El propósito se asocia con\n menos mortalidad (Hill, 2014)» "), "El propósito se asocia con menos mortalidad.");
        assert_eq!(limpia(""), "");
    }
}
