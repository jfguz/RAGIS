//! El mapa de la literatura como lienzo de Obsidian (JSON Canvas 1.0): un marco por tema con las notas de sus artículos, por
//! año, y una flecha de cada artículo al que cita. Al renovarlo solo se añade lo que falta: lo que la persona haya movido,
//! escrito o quitado se queda como lo dejó. La idea del lienzo es de claude-scholar (Gaorui Zhang, MIT).
use serde_json::{json, Value};
use std::collections::HashSet;

const ANCHO: i64 = 320;
const ALTO: i64 = 150;
const HUECO: i64 = 30;
/// Artículos por fila dentro de un tema.
const FILA: usize = 4;

pub(super) struct Ficha {
    pub id: i64,
    /// Desde la raíz de la bóveda: «RAGIS/Artículos/steger2006.md».
    pub ruta: String,
    pub anio: Option<i64>,
}

fn id(partes: &[&str]) -> String {
    format!("{:016x}", crate::db::huella(partes) as u64)
}

fn tarjeta(f: &Ficha, x: i64, y: i64) -> Value {
    json!({"id": id(&["articulo", &f.ruta]), "type": "file", "file": f.ruta, "x": x, "y": y, "width": ANCHO, "height": ALTO})
}

/// Un marco con sus tarjetas en filas. Devuelve los nodos y su tamaño.
fn marco(nombre: &str, color: Option<usize>, v: &[&Ficha], x: i64, y: i64) -> (Vec<Value>, i64, i64) {
    let columnas = v.len().clamp(1, FILA) as i64;
    let filas = v.len().div_ceil(FILA).max(1) as i64;
    let (ancho, alto) = (columnas * (ANCHO + HUECO) + HUECO, filas * (ALTO + HUECO) + HUECO);
    let mut g = json!({"id": id(&["tema", nombre]), "type": "group", "label": nombre, "x": x, "y": y, "width": ancho, "height": alto});
    if let Some(c) = color {
        g["color"] = json!((c % 6 + 1).to_string());
    }
    let mut s = vec![g];
    s.extend(v.iter().enumerate().map(|(i, f)| tarjeta(f, x + HUECO + (i % FILA) as i64 * (ANCHO + HUECO), y + HUECO + (i / FILA) as i64 * (ALTO + HUECO))));
    (s, ancho, alto)
}

/// `temas`: nombre y documentos de cada uno. `citas`: quién cita a quién. `sueltos`: cómo se llama el marco de los que no tienen tema.
pub(super) fn lienzo(fichas: &[Ficha], temas: &[(String, Vec<i64>)], citas: &[(i64, i64)], sueltos: &str) -> String {
    let mut dentro: HashSet<i64> = HashSet::new();
    let mut marcos: Vec<(String, Option<usize>, Vec<&Ficha>)> = vec![];
    for (i, (nombre, docs)) in temas.iter().enumerate() {
        let v: Vec<&Ficha> = fichas.iter().filter(|f| docs.contains(&f.id) && dentro.insert(f.id)).collect();
        marcos.push((nombre.clone(), Some(i), v));
    }
    marcos.push((sueltos.into(), None, fichas.iter().filter(|f| !dentro.contains(&f.id)).collect()));
    marcos.retain(|m| !m.2.is_empty());
    // en dos columnas: el siguiente marco va donde haya menos altura
    let paso = FILA as i64 * (ANCHO + HUECO) + HUECO + 120;
    let mut alturas = [0i64; 2];
    let mut nodos = vec![];
    for (nombre, color, mut v) in marcos {
        v.sort_by_key(|f| (f.anio.unwrap_or(i64::MAX), f.ruta.clone()));
        let c = usize::from(alturas[1] < alturas[0]);
        let (n, _, alto) = marco(&nombre, color, &v, c as i64 * paso, alturas[c]);
        nodos.extend(n);
        alturas[c] += alto + 120;
    }
    let ruta = |x: i64| fichas.iter().find(|f| f.id == x).map(|f| f.ruta.as_str());
    let flechas: Vec<Value> = citas.iter().filter_map(|(a, b)| Some(flecha(ruta(*a)?, ruta(*b)?))).collect();
    escrito(&json!({"nodes": nodos, "edges": flechas}))
}

fn flecha(a: &str, b: &str) -> Value {
    json!({"id": id(&["cita", a, b]), "fromNode": id(&["articulo", a]), "toNode": id(&["articulo", b]), "toEnd": "arrow"})
}

fn escrito(v: &Value) -> String {
    serde_json::to_string_pretty(v).unwrap_or_default()
}

/// El lienzo que ya tenía la persona, con las tarjetas de los artículos nuevos en un marco aparte, a la derecha.
/// `None` si no hay nada que añadir.
pub(super) fn renovar(actual: &str, nuevo: &str, marco_nuevos: &str) -> Result<Option<String>, &'static str> {
    const NO: &str = "no se entiende como lienzo de Obsidian: se deja como está";
    let mut a: Value = if actual.trim().is_empty() { json!({}) } else { serde_json::from_str(actual).map_err(|_| NO)? };
    let b: Value = serde_json::from_str(nuevo).map_err(|_| NO)?;
    if !a.is_object() || ["nodes", "edges"].iter().any(|k| !a[*k].is_null() && !a[*k].is_array()) {
        return Err(NO);
    }
    let lista = |v: &Value, k: &str| v[k].as_array().cloned().unwrap_or_default();
    let (mut nodos, mut flechas) = (lista(&a, "nodes"), lista(&a, "edges"));
    let vacio = nodos.is_empty();
    let tiene: HashSet<String> = nodos.iter().filter_map(|n| n["file"].as_str().map(String::from)).collect();
    let nuevas: Vec<Ficha> = lista(&b, "nodes").iter().filter_map(|n| n["file"].as_str()).filter(|f| !tiene.contains(*f)).map(|f| Ficha { id: 0, ruta: f.into(), anio: None }).collect();
    if nuevas.is_empty() {
        return Ok(None);
    }
    if vacio {
        return Ok(Some(nuevo.into()));
    }
    let de = |n: &Value, k: &str| n[k].as_f64().unwrap_or(0.0);
    let x = nodos.iter().map(|n| de(n, "x") + de(n, "width")).fold(f64::MIN, f64::max) as i64 + 120;
    let y = nodos.iter().map(|n| de(n, "y")).fold(f64::MAX, f64::min) as i64;
    // el marco lleva un id propio de esta tanda: puede haber otro de una vez anterior
    let (mut n, _, _) = marco(marco_nuevos, None, &nuevas.iter().collect::<Vec<_>>(), x, y);
    n[0]["id"] = json!(id(&["nuevos", &nuevas[0].ruta]));
    nodos.extend(n);
    // de cada tarjeta que ya estaba, su id de ahora; las flechas nuevas son solo las que tocan a un artículo nuevo
    let de_ahora = |ruta: &str| nodos.iter().find(|n| n["file"] == ruta).and_then(|n| n["id"].as_str().map(String::from));
    let ruta_de: std::collections::HashMap<String, String> = lista(&b, "nodes").iter().filter_map(|n| Some((n["id"].as_str()?.to_string(), n["file"].as_str()?.to_string()))).collect();
    let recien: HashSet<&str> = nuevas.iter().map(|f| f.ruta.as_str()).collect();
    for e in lista(&b, "edges") {
        let (Some(p), Some(q)) = (e["fromNode"].as_str().and_then(|x| ruta_de.get(x)), e["toNode"].as_str().and_then(|x| ruta_de.get(x))) else { continue };
        if recien.contains(p.as_str()) || recien.contains(q.as_str()) {
            if let (Some(i), Some(j)) = (de_ahora(p), de_ahora(q)) {
                let mut f = flecha(p, q);
                (f["fromNode"], f["toNode"]) = (json!(i), json!(j));
                flechas.push(f);
            }
        }
    }
    a["nodes"] = json!(nodos);
    a["edges"] = json!(flechas);
    Ok(Some(escrito(&a)))
}

#[cfg(test)]
mod pruebas {
    use super::*;

    fn f(id: i64, anio: i64) -> Ficha {
        Ficha { id, ruta: format!("RAGIS/Artículos/a{id}.md"), anio: Some(anio) }
    }
    fn nodos(t: &str) -> Vec<Value> {
        serde_json::from_str::<Value>(t).unwrap()["nodes"].as_array().unwrap().clone()
    }

    #[test]
    fn un_marco_por_tema_sin_que_nada_se_pise() {
        let v: Vec<Ficha> = (1..=11).map(|i| f(i, 2000 - i)).collect();
        let t = lienzo(&v, &[("Mortalidad".into(), (1..=6).collect()), ("Escalas".into(), vec![7, 8, 6])], &[(1, 7), (2, 99)], "Sin tema");
        let n = nodos(&t);
        let marcos: Vec<&Value> = n.iter().filter(|x| x["type"] == "group").collect();
        assert_eq!(marcos.iter().map(|m| m["label"].as_str().unwrap()).collect::<Vec<_>>(), ["Mortalidad", "Escalas", "Sin tema"]);
        let tarjetas: Vec<&Value> = n.iter().filter(|x| x["type"] == "file").collect();
        assert_eq!(tarjetas.len(), 11, "cada artículo, una sola vez");
        // en su tema, primero el más antiguo
        assert_eq!(n[1]["file"], "RAGIS/Artículos/a6.md");
        let caja = |x: &Value| ["x", "y", "width", "height"].map(|k| x[k].as_i64().unwrap());
        let pisa = |a: &Value, b: &Value| { let ([ax, ay, aw, ah], [bx, by, bw, bh]) = (caja(a), caja(b)); ax < bx + bw && bx < ax + aw && ay < by + bh && by < ay + ah };
        for v in [&marcos, &tarjetas] {
            assert!((0..v.len()).all(|i| (0..i).all(|j| !pisa(v[i], v[j]))));
        }
        let e = serde_json::from_str::<Value>(&t).unwrap()["edges"].as_array().unwrap().clone();
        assert_eq!(e.len(), 1, "una cita a algo que no está no dibuja flecha");
        let ids: HashSet<&str> = n.iter().map(|x| x["id"].as_str().unwrap()).collect();
        assert!(ids.len() == n.len() && ids.contains(e[0]["fromNode"].as_str().unwrap()) && ids.contains(e[0]["toNode"].as_str().unwrap()));
    }

    #[test]
    fn al_renovar_se_queda_como_lo_dejo_la_persona() {
        let t = lienzo(&[f(1, 2001), f(2, 2002)], &[], &[(1, 2)], "Sin tema");
        let mut suyo: Value = serde_json::from_str(&t).unwrap();
        suyo["nodes"][1]["x"] = json!(5000);
        suyo["nodes"].as_array_mut().unwrap().push(json!({"id": "mio", "type": "text", "text": "Mi idea", "x": 0, "y": -400, "width": 200, "height": 100}));
        suyo["edges"] = json!([]);
        assert_eq!(renovar(&suyo.to_string(), &t, "Nuevos"), Ok(None), "no se repone la flecha que quitó");
        let mas = lienzo(&[f(1, 2001), f(2, 2002), f(3, 2003)], &[], &[(1, 2), (3, 1)], "Sin tema");
        let r = renovar(&suyo.to_string(), &mas, "Nuevos").unwrap().unwrap();
        let (n, v) = (nodos(&r), serde_json::from_str::<Value>(&r).unwrap());
        assert!(n.iter().any(|x| x["text"] == "Mi idea") && n.iter().any(|x| x["x"] == 5000) && n.iter().any(|x| x["label"] == "Nuevos"));
        assert_eq!(n.iter().filter(|x| x["type"] == "file").count(), 3);
        assert_eq!(v["edges"].as_array().unwrap().len(), 1);
        assert_eq!(renovar(&r, &mas, "Nuevos"), Ok(None));
        assert!(renovar("no es json", &t, "").is_err() && renovar("[]", &t, "").is_err());
        assert_eq!(renovar("", &t, ""), Ok(Some(t.clone())), "Obsidian crea los lienzos vacíos");
    }
}
