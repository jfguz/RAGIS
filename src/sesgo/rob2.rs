//! Lo que RoB 2 tiene de propio: su algoritmo, y las respuestas de cuando RAGIS hacía menos preguntas.

/// El juicio de un dominio de RoB 2 según su algoritmo (guía del 22 de agosto de 2019, asignación individual, efecto de asignar a
/// la intervención). Las preguntas son las de RAGIS, dichas de forma que «sí» sea lo bueno. En cuanto el camino queda decidido no
/// hacen falta las demás: None es que aún falta alguna.
pub fn juicio(dominio: usize, r: &[String]) -> Option<&'static str> {
    #[derive(PartialEq, Clone, Copy)]
    enum R {
        Si,
        No,
        /// No se dice. Contestar «no procede» a algo por lo que sí se pasa es no saberlo.
        Nd,
    }
    use R::*;
    let x = |i: usize| match r.get(i).map(String::as_str) {
        Some("si" | "prob_si") => Some(Si),
        Some("no" | "prob_no") => Some(No),
        Some("sin_info" | "no_aplica") => Some(Nd),
        _ => None,
    };
    const BAJO: Option<&str> = Some("bajo");
    const DUDAS: Option<&str> = Some("dudas");
    const ALTO: Option<&str> = Some("alto");
    match dominio {
        // 1.1 secuencia al azar, 1.2 ocultación, 1.3 grupos parecidos
        0 => match (x(1)?, x(0), x(2)) {
            (No, ..) => ALTO,
            (Nd, _, Some(No)) => ALTO,
            (Nd, _, c) => c.and(DUDAS),
            (Si, Some(No), _) | (Si, _, Some(No)) => DUDAS,
            (Si, a, c) => a.and(c).and(BAJO),
        },
        // 2.1 y 2.2 nadie lo sabía, 2.3 sin cambios por el estudio, 2.4 no afectaron, 2.5 parejos; 2.6 en su grupo, 2.7 poco efecto
        1 => {
            let cambios = || match x(0)? {
                Si => BAJO,
                _ => match x(1)? {
                    Si => BAJO,
                    Nd => DUDAS,
                    No => if x(2)? == Si || x(3)? == Si { DUDAS } else { ALTO },
                },
            };
            let analisis = || if x(4)? == Si { BAJO } else if x(5)? == Si { DUDAS } else { ALTO };
            match (cambios(), analisis()) {
                (ALTO, _) | (_, ALTO) => ALTO,
                (Some(a), Some(b)) => if a == "bajo" { Some(b) } else { Some(a) },
                _ => None,
            }
        }
        // 3.1 casi todos, 3.2 el resultado se mantiene, 3.3 no depende de él, 3.4 poco probable que dependa
        2 => if x(0)? == Si || x(1)? == Si || x(2)? == Si { BAJO } else if x(3)? == Si { DUDAS } else { ALTO },
        // 4.1 forma de medir, 4.2 igual en los grupos, 4.3 sin saber el grupo, 4.4 no podía cambiar, 4.5 poco probable
        3 => match (x(0), x(1)) {
            (Some(No), _) | (_, Some(No)) => ALTO,
            (Some(_), Some(igual)) => {
                let bien = if igual == Nd { DUDAS } else { BAJO };
                if x(2)? == Si || x(3)? == Si { bien } else if x(4)? == Si { DUDAS } else { ALTO }
            }
            _ => None,
        },
        // 5.1 plan previo, 5.2 no elegido entre medidas, 5.3 ni entre análisis
        4 => match (x(1), x(2)) {
            (Some(No), _) | (_, Some(No)) => ALTO,
            (Some(Si), Some(Si)) => if x(0)? == Si { BAJO } else { DUDAS },
            (Some(_), Some(_)) => DUDAS,
            _ => None,
        },
        _ => None,
    }
}

/// Las respuestas guardadas antes de que RoB 2 tuviera todas las preguntas de su algoritmo, en su sitio de ahora.
pub fn en_su_sitio(ins: &str, dominio: i64, mut r: Vec<String>) -> Vec<String> {
    let huecos: &[usize] = match (ins, dominio, r.len()) {
        ("rob2", 1, 3) => &[2, 3],
        ("rob2", 2, 3) => &[2],
        ("rob2", 3, 4) => &[3],
        _ => &[],
    };
    huecos.iter().for_each(|i| r.insert(*i, String::new()));
    r
}

#[cfg(test)]
mod pruebas {
    use super::super::instrumentos::{instrumento, propuesta};
    use super::en_su_sitio;

    /// Cada camino del algoritmo de RoB 2 (guía del 22 de agosto de 2019), con las respuestas como las pregunta RAGIS: «sí» es lo bueno.
    #[test]
    fn rob_2_sigue_su_algoritmo() {
        let rob = instrumento("rob2").unwrap();
        // s: sí; n: no; ?: no se dice; -: en blanco, porque el camino no pasa por ahí
        let casos: &[(usize, &str, &str, &str)] = &[
            // 1: ocultación (1.2), secuencia (1.1) y diferencias al empezar (1.3)
            (0, "sss", "bajo", "todo bien"),
            (0, "?ss", "bajo", "bien oculto, sin decir cómo se generó la secuencia"),
            (0, "ss?", "bajo", "bien oculto, sin hablar de diferencias"),
            (0, "nss", "dudas", "secuencia que no era al azar"),
            (0, "ssn", "dudas", "diferencias al empezar, con ocultación"),
            (0, "s?s", "dudas", "ocultación no dicha"),
            (0, "s?n", "alto", "ocultación no dicha y grupos distintos"),
            (0, "sns", "alto", "sin ocultación"),
            // 2: cambios por estar en un estudio (2.1 a 2.5) y análisis (2.6 y 2.7)
            (1, "s---s-", "bajo", "nadie sabía el grupo"),
            (1, "ns--s-", "bajo", "psicoterapia: se sabe el grupo, sin cambios y por intención de tratar"),
            (1, "?s--s-", "bajo", "no se dice si se sabía, y sin cambios"),
            (1, "n?--s-", "dudas", "no se dice si hubo cambios"),
            (1, "nns-s-", "dudas", "cambios que no afectan"),
            (1, "nnnss-", "dudas", "cambios que afectan, iguales en los grupos"),
            (1, "nnnns-", "alto", "cambios que afectan y desiguales"),
            (1, "nn??s-", "alto", "sin poder saberlo"),
            (1, "s---ns", "dudas", "análisis inadecuado con poco efecto"),
            (1, "s---nn", "alto", "análisis inadecuado que pesa"),
            (1, "s---??", "alto", "ni lo dice"),
            (1, "n?--nn", "alto", "manda la peor de las dos partes"),
            // 3: datos que faltan
            (2, "s---", "bajo", "están casi todos"),
            (2, "ns--", "bajo", "faltan, pero el resultado se mantiene"),
            (2, "nns-", "bajo", "faltan por algo ajeno al resultado"),
            (2, "nnns", "dudas", "podría depender, y es poco probable"),
            (2, "nnnn", "alto", "es probable que dependa"),
            (2, "?n??", "alto", "no se dice nada"),
            // 4: medición
            (3, "n----", "alto", "forma de medir inadecuada"),
            (3, "sn---", "alto", "medido distinto en cada grupo"),
            (3, "sss--", "bajo", "sin saber el grupo"),
            (3, "?ss--", "bajo", "no se dice nada malo de la medida"),
            (3, "s?s--", "dudas", "no se dice si se midió igual"),
            (3, "ssns-", "bajo", "se sabe el grupo, pero la medida no puede cambiar"),
            (3, "ssnns", "dudas", "cuestionario propio, poco probable que cambie"),
            (3, "ssnnn", "alto", "cuestionario propio, probable que cambie"),
            (3, "ss???", "alto", "no se dice nada"),
            (3, "s?ns-", "dudas", "no se dice si se midió igual, y la medida no puede cambiar"),
            // 5: resultado publicado
            (4, "sss", "bajo", "según un plan previo"),
            (4, "?ss", "dudas", "sin plan previo"),
            (4, "nss", "dudas", "no coincide con el plan"),
            (4, "s?s", "dudas", "no se sabe si se eligió"),
            (4, "sns", "alto", "elegido entre medidas"),
            (4, "-?n", "alto", "elegido entre análisis"),
        ];
        for (d, dicho, sale, que) in casos {
            let v: Vec<String> = dicho.chars().map(|c| match c { 's' => "si", 'n' => "prob_no", '?' => "sin_info", _ => "" }.to_string()).collect();
            assert_eq!(v.len(), rob.dominios[*d].preguntas.len(), "{que}");
            assert_eq!(propuesta(rob, *d, &v), Some(*sale), "dominio {}: {que}", d + 1);
            // y al revés: con el camino a medias no propone nada
            if let Some(ultima) = v.iter().rposition(|x| !x.is_empty()).filter(|_| *d == 2) {
                assert_eq!(propuesta(rob, *d, &v[..ultima]), None, "dominio {}: {que}, a medias", d + 1);
            }
        }
        let antes = |d: i64, v: &[&str]| en_su_sitio("rob2", d, v.iter().map(|x| x.to_string()).collect()).join(",");
        assert_eq!([antes(1, &["no", "si", "si"]), antes(2, &["no", "no", "si"]), antes(3, &["si", "si", "no", "no"]), antes(0, &["si", "si", "si"])], ["no,si,,,si", "no,no,,si", "si,si,no,,no", "si,si,si"]);
    }
}
