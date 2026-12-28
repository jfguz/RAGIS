//! Lo que se le pregunta a un borrador propio: si trae lo que pide una guía de reporte y qué le preguntaría un tribunal.
//! El borrador se lee y no se guarda; se guarda el informe, con las decisiones y las respuestas de la persona.
mod coreq;
pub mod guias;
mod informe;
mod reglas;
mod tribunal;
pub use informe::bloques;
pub use tribunal::tribunal;

use crate::biblioteca::Pasaje;
use crate::estado::App;
use crate::matriz::{self, Celda, Columna};
use crate::util::{ahora, no_existe, Res};
use crate::{busqueda, texto};
use rusqlite::{params, Connection};
use serde_json::{json, Value};
use std::collections::HashMap;
use std::sync::{Arc, Mutex};

/// Los pasajes del borrador, numerados desde 1. El 1 es siempre el principio: ahí están el título y el resumen.
fn pasajes(cuerpo: &str) -> Vec<Pasaje> {
    let v = texto::trocear_borrador(cuerpo, 1400);
    let principio: String = cuerpo.chars().take(1200).collect();
    let mut p = vec![Pasaje { id: 1, texto: texto::sin_marcas(&principio), seccion: "Resumen".into(), pagina: v.first().and_then(|x| x.pagina), ..Default::default() }];
    p.extend(v.into_iter().enumerate().map(|(i, x)| Pasaje { id: i as i64 + 2, texto: x.texto, seccion: x.seccion, pagina: x.pagina, ..Default::default() }));
    p
}

/// Dónde está una cita dentro del borrador: apartado y página, sin contar el principio repetido.
fn donde(cita: &str, ps: &[Pasaje]) -> (String, Option<i64>) {
    ps.iter().skip(1).find(|p| matriz::literal(cita, &p.texto)).map(|p| (p.seccion.clone(), p.pagina_de(cita))).unwrap_or_default()
}

/// La frase que lleva más palabras de las que suelen anunciar un punto. Con una sola palabra corta no basta.
fn por_pistas(pistas: &[&str], ps: &[Pasaje]) -> Option<String> {
    let mut mejor: Option<(usize, String)> = None;
    for (seccion, i, f) in ps.iter().skip(1).flat_map(|p| texto::frases(&p.texto).into_iter().enumerate().map(move |(i, f)| (&p.seccion, i, f))) {
        let palabras = f.split_whitespace().count();
        if !(4..=90).contains(&palabras) || f.contains('|') {
            continue;
        }
        // el nombre del apartado cuenta para su primera frase: «Financiación. Ninguna entidad…»
        let n = texto::normalizar(&if i == 0 { format!("{seccion} {f}") } else { f.clone() });
        let puntos: usize = pistas.iter().filter(|x| n.contains(**x)).map(|x| x.chars().count().min(24)).sum();
        if puntos >= 7 && mejor.as_ref().is_none_or(|m| puntos > m.0) {
            mejor = Some((puntos, f));
        }
    }
    mejor.map(|m| m.1)
}

async fn vectores_de(ia: &crate::ia::Ia, ps: &[Pasaje]) -> Result<HashMap<i64, Vec<f32>>, String> {
    let mut v = ia.vectores(&ps.iter().map(|p| p.texto.clone()).collect::<Vec<_>>()).await?;
    v.iter_mut().for_each(|x| busqueda::normalizar(x));
    Ok(ps.iter().map(|p| p.id).zip(v).collect())
}

/// Busca en el borrador cada punto de la guía. Decir si basta con lo que hay le toca a quien escribe.
pub async fn con_guia(app: &Arc<App>, archivo: &str, cuerpo: &str, guia: &str, parar: impl Fn() -> bool + Sync, avanzar: impl Fn(usize, usize, &str) + Sync) -> Result<Value, String> {
    let g = guias::guia(guia).ok_or("Elige una guía de la lista.")?;
    let ia = app.ia("Localizar en un manuscrito lo que pide una guía de reporte");
    let ps = pasajes(cuerpo);
    let vectores = vectores_de(&ia, &ps).await?;
    let id = |n: &str| format!("g_{}_{n}", g.id);
    let columnas: Vec<Columna> = g.puntos.iter().map(|p| Columna { id: id(p.0), nombre: p.0.into(), pregunta: format!("¿en qué frase habla el texto de esto, aunque sea solo de una parte: {}? «sí» si alguna frase lo cuenta, aunque no esté completo", p.2), tipo: "criterio".into() }).collect();
    let halladas: Mutex<HashMap<String, Celda>> = Mutex::new(HashMap::new());
    let total = columnas.len();
    avanzar(0, total, "Leyendo el borrador");
    matriz::de_un_borrador(app, &ia, ps.clone(), vectores, &columnas, &parar, &|c, x| {
        let mut h = halladas.lock().unwrap_or_else(|e| e.into_inner());
        h.insert(c.to_string(), x);
        avanzar(h.len(), total, &format!("{} de {total} puntos", h.len()));
        Ok(())
    })
    .await?;
    let halladas = halladas.into_inner().unwrap_or_else(|e| e.into_inner());
    if halladas.is_empty() {
        return Err("Se canceló antes de mirar ningún punto.".into());
    }
    let puntos: Vec<Value> = g
        .puntos
        .iter()
        .map(|p| {
            let c = halladas.get(&id(p.0));
            // sin una frase del texto que lo enseñe, no cuenta como encontrado
            let hay = c.filter(|c| c.valor == "sí" && !c.cita.is_empty());
            // lo que el modelo no vio puede estar anunciado con las palabras de siempre: se enseña como «puede que aquí»
            let quiza = if hay.is_none() { por_pistas(p.4, &ps) } else { None };
            let cita = hay.map(|c| c.cita.clone()).or(quiza.clone()).unwrap_or_default();
            let (seccion, pagina) = if cita.is_empty() { Default::default() } else { donde(&cita, &ps) };
            let estado = if hay.is_some() { "encontrado" } else if quiza.is_some() { "quiza" } else if c.is_some() { "no_encontrado" } else { "sin_mirar" };
            json!({"n": p.0, "estado": estado, "cita": cita, "seccion": seccion, "pagina": pagina, "decision": "", "nota": ""})
        })
        .collect();
    crate::usos::anotar(app, "Localizar en un manuscrito lo que pide una guía de reporte", g.nombre).await;
    Ok(json!({"archivo": archivo, "fecha": ahora(), "guia": g.id, "puntos": puntos}))
}

// ---------------------------------------------------------------- lo guardado

pub fn listar(con: &Connection) -> rusqlite::Result<Vec<Value>> {
    let mut st = con.prepare("SELECT id, tipo, nombre, datos, creado FROM informes WHERE tipo IN ('guia','tribunal') ORDER BY creado DESC, id DESC")?;
    let v = st.query_map([], |r| {
        let d: Value = serde_json::from_str(&r.get::<_, String>(3)?).unwrap_or_default();
        let cuenta = |lista: &str, f: &dyn Fn(&Value) -> bool| d[lista].as_array().map_or(0, |v| v.iter().filter(|x| f(x)).count());
        let tipo: String = r.get(1)?;
        let (total, hechas) = if tipo == "guia" {
            (cuenta("puntos", &|_| true), cuenta("puntos", &|x| x["decision"] != ""))
        } else {
            (cuenta("preguntas", &|_| true), cuenta("preguntas", &|x| x["respuesta"].as_str().is_some_and(|s| !s.trim().is_empty())))
        };
        Ok(json!({"id": r.get::<_, i64>(0)?, "tipo": tipo, "nombre": r.get::<_, String>(2)?, "guia": d["guia"], "creado": r.get::<_, i64>(4)?, "total": total, "hechas": hechas}))
    })?;
    v.collect()
}

pub fn leer(con: &Connection, id: i64) -> Res<(String, Value)> {
    con.query_row("SELECT tipo, datos, nombre FROM informes WHERE id=? AND tipo IN ('guia','tribunal')", [id], |r| Ok((r.get::<_, String>(0)?, r.get::<_, String>(1)?)))
        .map(|(t, d)| (t, serde_json::from_str(&d).unwrap_or_default()))
        .map_err(|_| no_existe("No existe ese informe."))
}

pub fn guardar(con: &Connection, tipo: &str, datos: &Value) -> Res<i64> {
    con.execute("INSERT INTO informes(tipo, nombre, datos, creado) VALUES (?,?,?,?)", params![tipo, datos["archivo"].as_str().unwrap_or(""), datos.to_string(), ahora()])?;
    Ok(con.last_insert_rowid())
}

/// Lo que decide o escribe la persona en un punto o en una pregunta. Lo demás del informe no se puede cambiar.
pub fn anotar(con: &Connection, id: i64, i: usize, cambios: &Value) -> Res<Value> {
    let (tipo, mut d) = leer(con, id)?;
    let (lista, campos): (&str, &[&str]) = if tipo == "guia" { ("puntos", &["decision", "nota"]) } else { ("preguntas", &["respuesta"]) };
    let x = d[lista].get_mut(i).ok_or_else(|| no_existe("No existe ese punto."))?;
    for c in campos {
        if let Some(v) = cambios[*c].as_str() {
            if *c == "decision" && !["", "si", "parte", "no", "na"].contains(&v) {
                return Err(crate::util::malo("Decisión no válida."));
            }
            x[*c] = json!(v.chars().take(8000).collect::<String>());
        }
    }
    let x = x.clone();
    con.execute("UPDATE informes SET datos=? WHERE id=?", params![d.to_string(), id])?;
    Ok(x)
}

pub fn borrar(con: &Connection, id: i64) -> Res<()> {
    match con.execute("DELETE FROM informes WHERE id=? AND tipo IN ('guia','tribunal')", [id])? {
        0 => Err(no_existe("No existe ese informe.")),
        _ => Ok(()),
    }
}

#[cfg(test)]
mod pruebas {
    use super::*;

    #[test]
    fn se_anota_solo_lo_que_toca() {
        let c = crate::db::de_prueba("borrador");
        let id = guardar(&c, "guia", &json!({"archivo": "a.docx", "guia": "strobe", "puntos": [{"n": "1a", "estado": "encontrado", "cita": "x", "decision": "", "nota": ""}]})).unwrap();
        let x = anotar(&c, id, 0, &json!({"decision": "parte", "nota": "falta la fecha", "cita": "otra"})).unwrap();
        assert_eq!((x["decision"].as_str(), x["cita"].as_str()), (Some("parte"), Some("x")));
        assert!(anotar(&c, id, 0, &json!({"decision": "quizás"})).is_err() && anotar(&c, id, 7, &json!({})).is_err());
        let l = listar(&c).unwrap();
        assert_eq!((l[0]["total"].as_i64(), l[0]["hechas"].as_i64()), (Some(1), Some(1)));
        borrar(&c, id).unwrap();
        assert!(leer(&c, id).is_err());
    }

    #[test]
    fn cada_cita_con_su_sitio() {
        let ps = pasajes("# Sentido de vida en jubilados\n\n## Método\n\nParticiparon 304 personas jubiladas de tres ciudades distintas del país.\n\n## Financiación\n\nEste trabajo no recibió financiación de ninguna entidad pública ni privada.");
        assert_eq!(ps[0].id, 1);
        assert_eq!(donde("Participaron 304 personas jubiladas", &ps).0, "Método");
        assert_eq!(por_pistas(&["funding", "financiacion"], &ps).as_deref(), Some("Este trabajo no recibió financiación de ninguna entidad pública ni privada."));
        assert!(por_pistas(&["invarianza"], &ps).is_none() && por_pistas(&["tres"], &ps).is_none());
    }
}
