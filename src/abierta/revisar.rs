//! La clasificación la propone un modelo, que se equivoca unas 3 de cada 10: la persona la confirma o la cambia en cada estudio, y se
//! vuelve a contar. Lo que dijo el modelo no se pierde.
use super::balance;
use crate::util::{malo, no_existe, Res};
use rusqlite::{params, Connection, OptionalExtension};
use serde_json::{json, Value};

/// Cambia un estudio dentro de lo guardado. Sin postura, vuelve a lo que dijo el modelo.
fn cambiar(d: &mut Value, n: u64, postura: &str) -> Res<()> {
    let si_no = d["si_no"] == true;
    let e = d["estudios"].as_array_mut().into_iter().flatten().find(|e| e["n"].as_u64() == Some(n)).ok_or_else(|| no_existe("No existe ese estudio."))?;
    if e["retractado"] == true || e["postura"].as_str().unwrap_or("").is_empty() {
        return Err(malo("Ese estudio no se leyó: no hay nada que comprobar."));
    }
    let valen: &[&str] = if si_no { &["apoya", "no_apoya", "mixto", "no_responde"] } else { &["responde", "no_responde"] };
    if postura.is_empty() {
        if let Some(p) = e.as_object_mut().and_then(|o| o.remove("postura_modelo")) {
            e["postura"] = p;
        }
        e["revisado"] = json!(false);
    } else if valen.contains(&postura) {
        if e["postura_modelo"].is_null() {
            e["postura_modelo"] = e["postura"].clone();
        }
        (e["postura"], e["revisado"]) = (json!(postura), json!(true));
    } else {
        return Err(malo("Ese resultado no vale para esta pregunta."));
    }
    if si_no {
        d["balance"] = json!(balance::de_lo_guardado(&d["estudios"]));
    }
    Ok(())
}

pub fn guardar(con: &Connection, id: i64, n: u64, postura: &str) -> Res<()> {
    let d: Option<String> = con.query_row("SELECT detalle FROM abiertas WHERE id=?", [id], |r| r.get(0)).optional()?;
    let mut d: Value = serde_json::from_str(&d.ok_or_else(|| no_existe("No existe esa pregunta."))?).unwrap_or_default();
    cambiar(&mut d, n, postura)?;
    con.execute("UPDATE abiertas SET detalle=? WHERE id=?", params![d.to_string(), id])?;
    Ok(())
}

/// (comprobados por la persona, de ellos cambiados, los que se leyeron)
pub fn cuantos(v: &Value) -> (usize, usize, usize) {
    let leidos: Vec<&Value> = v["estudios"].as_array().into_iter().flatten().filter(|e| e["retractado"] != true && !e["postura"].as_str().unwrap_or("").is_empty()).collect();
    let suyos = || leidos.iter().filter(|e| e["revisado"] == true);
    (suyos().count(), suyos().filter(|e| e["postura"] != e["postura_modelo"]).count(), leidos.len())
}

#[cfg(test)]
mod pruebas {
    use super::*;

    #[test]
    fn la_persona_corrige_y_se_vuelve_a_contar() {
        let e = |n: u64, p: &str| json!({"n": n, "postura": p, "revision": false, "retractado": false, "igual_que": null, "preprint": n == 2});
        let mut d = json!({"si_no": true, "estudios": [e(1, "apoya"), e(2, "apoya"), e(3, "apoya"), e(4, "no_apoya"), e(5, "mixto"), {"n": 6, "postura": "", "retractado": true}]});
        cambiar(&mut d, 4, "no_responde").unwrap();
        assert!(d["balance"]["estudios"]["bastan"] == false && d["balance"]["no_responden"] == json!([4]), "con cuatro ya no se cuenta: {}", d["balance"]);
        cambiar(&mut d, 4, "mixto").unwrap();
        cambiar(&mut d, 1, "apoya").unwrap();
        assert_eq!((d["estudios"][3]["postura_modelo"].as_str(), cuantos(&d)), (Some("no_apoya"), (2, 1, 5)), "queda lo que dijo el modelo");
        cambiar(&mut d, 4, "").unwrap();
        assert!(d["estudios"][3]["postura"] == "no_apoya" && d["balance"]["estudios"]["bastan"] == true && d["balance"]["estudios"]["preprints"] == json!([2]));
        assert!(cambiar(&mut d, 6, "apoya").is_err() && cambiar(&mut d, 1, "responde").is_err() && cambiar(&mut d, 9, "apoya").is_err());
    }
}
