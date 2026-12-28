//! La parte que el recorrido dejó sin contestar se pregunta aparte, en modo Agente: busca de varias maneras en toda la biblioteca y
//! comprueba cada frase con su pasaje. Leyendo artículo por artículo, a veces el dato está en uno que no se leyó o en una tabla.
use super::{partes, Aporte, Dicho, Literal, Pedido};
use crate::agente::{self, cubre};
use crate::biblioteca::Pasaje;
use crate::estado::App;
use crate::ia::Ia;
use crate::juez::Veredicto;
use crate::preguntar::{self, Apoyo, Frase, Lugar};
use crate::util::log;
use std::sync::Arc;

/// Contesta lo que pueda de `faltan` y avisa de lo que sigue sin contestar.
pub(super) async fn preguntar(app: &Arc<App>, ia: &Ia, p: &Pedido, faltan: Vec<String>, v: &mut Vec<Aporte>, frases: &mut Vec<Frase>, parar: impl Fn() -> bool) {
    let idioma = preguntar::idioma(&p.pregunta);
    for q in faltan {
        let nuevas = if parar() { vec![] } else { una(app, ia, &q, &p.documentos).await };
        if nuevas.is_empty() {
            frases.push(Frase { texto: partes::sin_contestar(idioma, &q), estado: "aviso".into(), corte: true, ..Default::default() });
            continue;
        }
        for (f, suyos) in nuevas {
            frases.push(con_su_numero(f, suyos, v));
        }
    }
}

/// Las frases confirmadas de la respuesta, con los pasajes que cita cada una. Vacío si no la contesta.
async fn una(app: &Arc<App>, ia: &Ia, q: &str, documentos: &[i64]) -> Vec<(Frase, Vec<Pasaje>)> {
    let pedido = agente::Pedido { pregunta: q.into(), documentos: documentos.to_vec(), agente: true, ..Default::default() };
    let hecho = match agente::contestar(app, ia, &pedido, &agente::Canal::default()).await {
        Ok(Some(h)) => h,
        Ok(None) => return vec![],
        Err(e) => {
            log("AVISO", &format!("A fondo, una parte aparte: {}", e.1));
            return vec![];
        }
    };
    let firme = |f: &Frase| f.estado == Veredicto::Respalda.id();
    // los avisos que hablan de un pasaje («este artículo da dos cifras») van con lo que avisan
    let buenas: Vec<Frase> = hecho.frases.into_iter().filter(|f| !f.quitada && !f.citas.is_empty() && (firme(f) || f.estado == "aviso")).collect();
    let dicho = buenas.iter().filter(|f| firme(f)).map(|f| preguntar::sin_citas(&f.texto)).collect::<Vec<_>>().join(" ");
    if dicho.is_empty() || !cubre(ia, q, &dicho).await {
        return vec![];
    }
    let pasaje = |c: &usize| hecho.fuentes.get(c.checked_sub(1)?).map(|e| e.pasaje.clone());
    buenas.into_iter().map(|f| (f.citas.iter().filter_map(pasaje).collect(), f)).map(|(p, f)| (f, p)).collect()
}

/// En esta respuesta cada número es un artículo, no un pasaje: se cambian los de la frase y, si el artículo no estaba, entra en la lista.
fn con_su_numero(mut f: Frase, pasajes: Vec<Pasaje>, v: &mut Vec<Aporte>) -> Frase {
    let dice = preguntar::sin_citas(&f.texto);
    let apoyo = f.apoyo.take();
    let (mut nuevos, mut primero): (Vec<usize>, Option<(usize, Pasaje)>) = (vec![], None);
    for (vieja, p) in f.citas.iter().zip(&pasajes) {
        let suyo = apoyo.as_ref().filter(|a| a.fuente == *vieja).map(|a| a.texto.clone());
        let literal = Literal { texto: suyo.clone().unwrap_or_else(|| p.texto.chars().take(600).collect()), pagina: suyo.as_ref().and_then(|t| p.pagina_de(t)).or(p.pagina), pasaje_id: p.id, segunda_mano: f.de_otros };
        let n = match v.iter().position(|a| a.doc_id == p.doc_id) {
            Some(i) => {
                let a = &mut v[i];
                a.cerca = false;
                if a.frases.iter().all(|x| x.pasaje_id != p.id) {
                    a.frases.push(literal);
                }
                a.n
            }
            None => {
                let n = v.len() + 1;
                let dicho = Dicho { texto: dice.clone(), ..Default::default() };
                v.push(Aporte { n, doc_id: p.doc_id, cita: crate::mapa::citas::cita(&p.autores, p.anio, &p.titulo), titulo: p.titulo.clone(), dice: dice.clone(), frases: vec![literal], pasaje: Some(p.clone()), dichos: vec![dicho], ..Default::default() });
                n
            }
        };
        if let Some(t) = suyo {
            f.apoyo = Some(Apoyo { fuente: n, texto: t });
            primero = Some((n, p.clone()));
        }
        if primero.is_none() {
            primero = Some((n, p.clone()));
        }
        if !nuevos.contains(&n) {
            nuevos.push(n);
        }
    }
    f.lugar = primero.map(|(fuente, p)| Lugar { fuente, pasaje_id: p.id, pagina: f.apoyo.as_ref().and_then(|a| p.pagina_de(&a.texto)).or(p.pagina), seccion: p.seccion, texto: p.texto });
    f.texto = preguntar::renumerar(&f.texto, |c| f.citas.iter().position(|x| *x == c).and_then(|i| pasajes.get(i)).and_then(|p| v.iter().find(|a| a.doc_id == p.doc_id)).map(|a| a.n));
    f.citas = nuevos;
    f
}

#[cfg(test)]
mod pruebas {
    use super::*;

    #[test]
    fn cada_numero_es_un_articulo() {
        let p = |id: i64, doc_id: i64, texto: &str| Pasaje { id, doc_id, texto: texto.into(), titulo: format!("Obra {doc_id}"), autores: "Pérez, Ana".into(), anio: Some(2020), pagina: Some(id), ..Default::default() };
        let mut v = vec![Aporte { n: 1, doc_id: 7, pasaje: Some(p(1, 7, "Uno.")), ..Default::default() }];
        let f = Frase { texto: "Fueron 107 [2]. El RMSEA fue .06 [2][4].".into(), citas: vec![2, 4], estado: "respalda".into(), apoyo: Some(Apoyo { fuente: 4, texto: "RMSEA = .06".into() }), ..Default::default() };
        let f = con_su_numero(f, vec![p(20, 7, "Otro."), p(30, 9, "Ajuste: RMSEA = .06")], &mut v);
        assert_eq!((f.texto.as_str(), f.citas.clone()), ("Fueron 107 [1]. El RMSEA fue .06 [1][2].", vec![1, 2]));
        assert_eq!((v.len(), v[1].doc_id, v[1].cita.as_str(), v[0].frases[0].pasaje_id), (2, 9, "Pérez, 2020", 20));
        let (a, l) = (f.apoyo.unwrap(), f.lugar.unwrap());
        assert_eq!((a.fuente, l.fuente, l.pasaje_id, l.pagina), (2, 2, 30, Some(30)));
        // dos pasajes del mismo artículo: un solo número
        let f = Frase { texto: "Eran mujeres [1][3].".into(), citas: vec![1, 3], estado: "respalda".into(), ..Default::default() };
        let f = con_su_numero(f, vec![p(41, 9, "A."), p(42, 9, "B.")], &mut v);
        assert_eq!((f.texto.as_str(), f.citas, v[1].frases.len()), ("Eran mujeres [2].", vec![2], 3));
    }
}
