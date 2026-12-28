//! La respuesta con lo que dicen los estudios leídos, en pocas frases con su cita. Cada una se comprueba con el juez contra el
//! texto que se leyó, igual que en Preguntar.
use super::Estudio;
use crate::formatos::cita_corta;
use crate::ia::Ia;
use crate::juez::{self, Pieza, Veredicto};
use crate::preguntar::{self, Frase};

/// Cuántos estudios entran en la respuesta: los que más se parecen a la pregunta y responden.
const ENTRAN: usize = 8;

fn sistema(idioma: &str) -> String {
    let nombre = match idioma {
        "en" => "inglés (English)",
        "pt" => "portugués",
        _ => "español",
    };
    format!(
        "Resumes para una persona que investiga lo que encontraron unos ESTUDIOS numerados. Responde en {nombre}, usando SOLO lo que dice el texto de cada uno.
Reglas:
1. Detrás de cada frase, el número del estudio del que sale, entre corchetes: [3]. Cada frase cuenta lo que encontró un solo estudio, o lo mismo que encontraron varios: [3][5]. Un detalle (una dosis, una cifra, un grupo) lleva solo el número del estudio que lo dice.
2. Di con palabras sencillas qué encontró cada uno y en quiénes. No inventes datos; cada cifra tiene que estar en su texto.
3. Si unos encontraron una cosa y otros la contraria, cuenta las dos.
4. No digas que algo causa, mejora o reduce si el estudio solo habla de asociación.
5. No cuentes cuántos estudios hay ni digas qué concluye «la evidencia». Sin títulos ni listas.
6. Empieza por lo que encontraron las revisiones de estudios, si las hay.
7. De dos a cinco frases."
    )
}

/// Los que se cuentan en la respuesta: responden, no están retractados ni repetidos, y están las distintas posturas.
fn entran(v: &[Estudio]) -> Vec<&Estudio> {
    let mut valen: Vec<&Estudio> = v.iter().filter(|e| !e.obra.retractado && e.igual_que.is_none() && !matches!(e.postura.as_str(), "no_responde" | "")).collect();
    valen.sort_by_key(|e| !e.revision); // primero las revisiones, que reúnen varios estudios
    let mut sal: Vec<&Estudio> = vec![];
    // por turnos, para que una postura con pocos estudios no se quede fuera
    for vuelta in 0..ENTRAN {
        for p in ["apoya", "no_apoya", "mixto", "responde"] {
            if let Some(e) = valen.iter().filter(|e| e.postura == p).nth(vuelta).filter(|_| sal.len() < ENTRAN) {
                sal.push(e);
            }
        }
    }
    sal.sort_by_key(|e| e.n);
    sal
}

pub async fn redactar(ia: &Ia, pregunta: &str, v: &[Estudio], alguna: impl Fn(usize, &Frase)) -> Result<Vec<Frase>, String> {
    let entran = entran(v);
    if entran.is_empty() {
        return Ok(vec![]);
    }
    let mut m = String::from("ESTUDIOS:\n");
    for e in &entran {
        // la frase en que se basa y el final, donde un resumen dice lo que encontró
        let cola: String = { let c: Vec<char> = e.texto.chars().collect(); c[c.len().saturating_sub(700)..].iter().collect() };
        m += &format!("[{}] {}{}\n{} […] {cola}\n\n", e.n, e.obra.referencia.titulo, if e.revision { " (revisión de estudios)" } else { "" }, e.frase);
    }
    m += &format!("Pregunta: {pregunta}");
    let r = ia.responder(&sistema(preguntar::idioma(pregunta)), &m, false).await?;
    let de: Vec<String> = v.iter().map(|e| format!("{}. {}", cita_corta(&e.obra.referencia), e.obra.referencia.titulo)).collect();
    let piezas: Vec<Pieza> = v.iter().zip(&de).map(|(e, de)| Pieza { de, texto: &e.texto }).collect();
    let mut frases = preguntar::frases(&r, piezas.len());
    for (i, f) in frases.iter_mut().enumerate() {
        preguntar::comprobar(ia, f, &piezas).await?;
        cada_cita(ia, f, &piezas).await?;
        // citar uno que no se le dio es inventar la cita
        f.quitada |= f.citas.iter().any(|c| !entran.iter().any(|e| e.n == *c));
        alguna(i, f);
    }
    Ok(frases)
}

/// Con varias citas basta que un estudio sostenga la frase para darla por buena: aquí se quitan las de los que no la sostienen.
async fn cada_cita(ia: &Ia, f: &mut Frase, piezas: &[Pieza<'_>]) -> Result<(), String> {
    let Some(buena) = f.apoyo.as_ref().map(|a| a.fuente).filter(|_| f.estado == "respalda" && f.citas.len() > 1) else { return Ok(()) };
    let afirmacion = preguntar::sin_citas(&f.texto);
    for c in f.citas.clone() {
        if c != buena && juez::juzgar(ia, &afirmacion, &[piezas[c - 1]]).await?.veredicto != Veredicto::Respalda {
            quitar_cita(f, c);
        }
    }
    Ok(())
}

fn quitar_cita(f: &mut Frase, c: usize) {
    f.citas.retain(|x| *x != c);
    f.texto = f.texto.replace(&format!("[{c}]"), "").replace(" .", ".");
}

#[cfg(test)]
mod pruebas {
    use super::*;

    #[test]
    fn se_quita_la_cita_que_no_sostiene_la_frase() {
        let mut f = Frase { texto: "Mejora el sueño [1][12][2].".into(), citas: vec![1, 12, 2], ..Default::default() };
        quitar_cita(&mut f, 12);
        quitar_cita(&mut f, 2);
        assert_eq!((f.texto.as_str(), f.citas), ("Mejora el sueño [1].", vec![1]));
    }

    #[test]
    fn entran_las_distintas_posturas_y_nada_retractado() {
        let e = |n: usize, p: &str| Estudio { n, postura: p.into(), ..Default::default() };
        let mut v: Vec<Estudio> = (1..=12).map(|n| e(n, "apoya")).collect();
        v.extend([e(13, "no_apoya"), e(14, "no_responde"), e(15, "mixto"), e(16, "no_apoya")]);
        v[15].obra.retractado = true;
        v[1].igual_que = Some(1);
        assert_eq!(entran(&v).iter().map(|e| e.n).collect::<Vec<_>>(), [1, 3, 4, 5, 6, 7, 13, 15]);
    }
}
