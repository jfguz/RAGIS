//! De qué artículo habla una pregunta que nombra a su autor («la cohorte de Howard y colegas», «Frankl, 1946»). La búsqueda compara
//! textos, y el nombre de quien lo escribió casi nunca está en el pasaje que contesta.
use crate::texto::normalizar;
use crate::util::Res;
use rusqlite::Connection;
use std::collections::HashSet;

/// Con más artículos del mismo apellido, el nombre no dice cuál es.
const MUCHOS: usize = 3;

/// Los artículos con texto de quien se nombra en la pregunta; ninguno si no se nombra a nadie o si no queda claro.
pub fn por_autor(con: &Connection, pregunta: &str, elegidos: &[i64]) -> Res<Vec<i64>> {
    let nombres: HashSet<String> = pregunta
        .split(|c: char| !c.is_alphanumeric() && c != '-' && c != '\'' && c != '’')
        .filter(|w| w.chars().count() >= 4 && w.chars().next().is_some_and(char::is_uppercase) && w.chars().any(char::is_lowercase))
        .map(normalizar)
        .collect();
    if nombres.is_empty() {
        return Ok(vec![]);
    }
    let mut suyos: Vec<(i64, Option<i64>)> = vec![];
    let mut st = con.prepare_cached("SELECT d.id, d.autores, d.anio FROM documentos d WHERE d.propio=0 AND d.autores<>'' AND EXISTS(SELECT 1 FROM pasajes p WHERE p.doc_id=d.id) ORDER BY d.id")?;
    let mut filas = st.query([])?;
    while let Some(f) = filas.next()? {
        let (id, autores): (i64, String) = (f.get(0)?, f.get(1)?);
        if (elegidos.is_empty() || elegidos.contains(&id)) && autores.split(';').take(2).any(|a| es_suyo(a, &nombres)) {
            suyos.push((id, f.get(2)?));
        }
    }
    // «Howard (2025)»: si se dice el año, manda
    let anios: Vec<i64> = pregunta.split(|c: char| !c.is_ascii_digit()).filter(|n| n.len() == 4).filter_map(|n| n.parse().ok()).collect();
    if suyos.iter().any(|(_, a)| a.is_some_and(|a| anios.contains(&a))) {
        suyos.retain(|(_, a)| a.is_some_and(|a| anios.contains(&a)));
    }
    Ok(if suyos.len() > MUCHOS { vec![] } else { suyos.into_iter().map(|s| s.0).collect() })
}

/// «García-Álvarez, Diego», por el apellido entero o por el primero; «Viktor Frankl», por el último.
fn es_suyo(autor: &str, nombres: &HashSet<String>) -> bool {
    let apellido = match autor.split_once(',') {
        Some((a, _)) => a.trim(),
        None => autor.trim().rsplit(' ').next().unwrap_or(""),
    };
    let entero = normalizar(apellido);
    let primero = entero.split([' ', '-']).next().unwrap_or("");
    nombres.contains(&entero) || (primero.chars().count() >= 4 && nombres.contains(primero))
}

#[cfg(test)]
mod pruebas {
    use super::*;

    #[test]
    fn por_el_apellido_y_el_anio() {
        let con = crate::db::de_prueba("pistas");
        con.execute_batch(
            "INSERT INTO documentos(id,titulo,autores,anio,propio,creado,modificado) VALUES (1,'A','Howard, Jeffrey; Pérez Rodríguez, Ana',2025,0,0,0), (2,'B','Howard, Jeffrey',2019,0,0,0),
               (3,'C','García-Álvarez, Diego; Soto, Eva; Zapata, Luz',2025,0,0,0), (4,'D','Viktor Frankl',1946,0,0,0), (5,'Entrevista','Moreno, Juana',2025,1,0,0), (6,'Sin texto','Sutin, Angelina',2024,0,0,0);
             INSERT INTO pasajes(doc_id,orden,texto) VALUES (1,0,'a'),(2,0,'b'),(3,0,'c'),(4,0,'d'),(5,0,'e');",
        )
        .unwrap();
        let de = |q: &str| por_autor(&con, q, &[]).unwrap();
        assert_eq!(de("What was the median follow-up in the cohort of Howard and colleagues?"), [1, 2]);
        assert_eq!(de("¿Qué dice Howard (2025) del seguimiento?"), [1]);
        assert_eq!((de("¿Qué halló Pérez en 2025?"), de("¿Qué escala usó García-Álvarez?"), de("¿Qué escala usó García?"), de("¿Cómo define Frankl el sentido?")), (vec![1], vec![3], vec![3], vec![4]));
        assert!(de("¿Qué relación hay entre el propósito y la mortalidad?").is_empty(), "no se nombra a nadie");
        assert!(de("¿Qué dijo Moreno en su entrevista?").is_empty(), "una entrevista no es literatura");
        assert!(de("¿Qué encontró Sutin?").is_empty() && de("¿Qué encontró Zapata?").is_empty(), "sin texto, o ya muy atrás en la lista");
        assert!(de("el howard del texto").is_empty(), "en minúscula no es un nombre");
        assert_eq!(por_autor(&con, "¿Qué dice Howard?", &[2]).unwrap(), [2], "solo entre los elegidos");
        con.execute_batch("INSERT INTO documentos(id,titulo,autores,propio,creado,modificado) VALUES (7,'E','Howard, B.',0,0,0),(8,'F','Howard, C.',0,0,0); INSERT INTO pasajes(doc_id,orden,texto) VALUES (7,0,'f'),(8,0,'g');").unwrap();
        assert!(de("¿Qué dice Howard?").is_empty(), "cuatro Howard no dicen cuál");
    }
}
