//! Cuánto cribado ahorra ordenar los registros por parecido, con listas ya etiquetadas (`scripts/eval_cribado.py` las hace).
use crate::prioridad;
use serde_json::{json, Value};
use std::path::Path;

/// `[{"nombre", "guia", "registros": [{"titulo", "resumen", "incluir"}]}]`
pub fn cribado(archivo: &Path) -> Result<Value, String> {
    let v: Vec<Value> = serde_json::from_str(&std::fs::read_to_string(archivo).map_err(|e| e.to_string())?).map_err(|e| e.to_string())?;
    let de = |x: &Value, k: &str| x[k].as_str().unwrap_or("").to_string();
    Ok(v.iter()
        .map(|caso| {
            let r = caso["registros"].as_array().cloned().unwrap_or_default();
            let textos: Vec<(String, String)> = r.iter().map(|x| (de(x, "titulo"), de(x, "resumen"))).collect();
            let buenos: Vec<bool> = r.iter().map(|x| x["incluir"] == true).collect();
            let (n, si) = (textos.len(), buenos.iter().filter(|b| **b).count());
            let t = std::time::Instant::now();
            let sale = |guia: &str| {
                let p = prioridad::simular(&textos, &buenos, guia, 10);
                // hay que leer hasta el puesto en que aparece el 95 % (y el 100 %) de los que se debían incluir
                let hasta = |parte: f64| p.get(((si as f64 * parte).ceil() as usize).max(1) - 1).copied().unwrap_or(n);
                let en = |parte: f64| p.iter().filter(|x| **x as f64 <= n as f64 * parte).count() as f64 / si.max(1) as f64;
                let r2 = |x: f64| (x * 1000.0).round() / 1000.0;
                json!({"leer_para_95": r2(hasta(0.95) as f64 / n as f64), "leer_para_todos": r2(hasta(1.0) as f64 / n as f64), "hallados_con_el_10": r2(en(0.1)), "hallados_con_el_20": r2(en(0.2)), "trabajo_ahorrado_95": r2(0.95 - hasta(0.95) as f64 / n as f64)})
            };
            json!({"nombre": de(caso, "nombre"), "registros": n, "pertinentes": si, "con_pregunta": sale(&de(caso, "guia")), "sin_pregunta": sale(""), "segundos": t.elapsed().as_secs_f64().round()})
        })
        .collect())
}
