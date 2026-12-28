//! Lo que se pide para un análisis, comprobado, y el guion de Python que sale de ello.
use super::catalogo::{analisis, Analisis, IMPUTADO, NUM, TODAS};
use super::{ecuaciones, Tabla, Tipo, Variable};
use crate::util::{malo, Res};
use serde_json::{json, Map, Value};
use std::collections::BTreeMap;
use Tipo::Numerica;

/// Lo pedido, comprobado: los parámetros del guion y las variables que usa, en orden.
pub struct Pedido {
    pub analisis: &'static Analisis,
    pub parametros: Value,
    pub usadas: Vec<String>,
}

pub fn preparar(t: Option<&Tabla>, pedido: &Value, en: bool) -> Res<Pedido> {
    let a = analisis(pedido["tipo"].as_str().unwrap_or(""))?;
    let mut p = Map::from_iter([("datos".into(), json!("datos.csv")), ("idioma".into(), json!(if en { "en" } else { "es" })), ("vars".into(), json!([]))]);
    let mut usadas: Vec<String> = vec![];
    let mirar = |n: &str, tipos: &[Tipo], para: &str| -> Res<()> {
        let v = t.ok_or_else(|| malo("Falta la tabla de datos."))?.variable(n)?;
        if tipos.contains(&v.tipo()) {
            Ok(())
        } else if tipos.contains(&Numerica) && t.is_some_and(|t| t.posicion(n).is_ok_and(|i| t.datos(i).flatten().all(|x| x.parse::<f64>().is_ok()))) {
            Err(malo(format!("«{n}» está como variable de categorías y en «{para}» hace falta una numérica. Si sus números miden o cuentan algo, o son 0 y 1, cámbiale el tipo a «Numérica» en «Variables».")))
        } else if tipos.contains(&Numerica) {
            Err(malo(format!("«{n}» no es numérica y en «{para}» hace falta que lo sea.")))
        } else {
            Err(malo(format!("«{n}» no es una variable de categorías y en «{para}» hace falta que lo sea. Puedes agruparla en «Variables».")))
        }
    };
    for r in a.roles {
        let v: Vec<String> = match &pedido["roles"][r.id] {
            Value::String(s) if !s.is_empty() => vec![s.clone()],
            Value::Array(v) => v.iter().filter_map(|x| x.as_str().map(String::from)).collect(),
            _ => vec![],
        };
        if v.len() < r.min || v.len() > r.max {
            return Err(malo(match (r.min, r.max) {
                (1, 1) => format!("Elige una variable en «{}».", r.nombre),
                (a, b) if a == b => format!("Elige {a} variables en «{}».", r.nombre),
                (a, _) if v.len() < a => format!("Elige al menos {a} variables en «{}».", r.nombre),
                (_, b) => format!("En «{}» caben {b} variables como mucho.", r.nombre),
            }));
        }
        for n in &v {
            mirar(n, r.tipos, r.nombre)?;
            if usadas.contains(n) {
                return Err(malo(format!("«{n}» está dos veces.")));
            }
            usadas.push(n.clone());
        }
        p.insert(r.id.into(), if r.id == "vars" { json!(v) } else { json!(v[0]) });
    }
    let mut op = Map::new();
    for o in a.opciones {
        // una opción que depende de otra que no se eligió no cuenta
        if o.clase.starts_with("variable") && o.si.is_some_and(|(k, v)| !op.get(k).and_then(Value::as_str).is_some_and(|x| v.contains(&x))) {
            continue;
        }
        let x = &pedido["opciones"][o.id];
        let suelto = x.as_str().map(|s| s.trim().replace(',', ".")).or_else(|| x.as_f64().map(super::leer::numero)).unwrap_or_default();
        match o.clase {
            "eleccion" => {
                let v = if suelto.is_empty() { o.omision } else { &suelto };
                if !o.valores.iter().any(|w| w.0 == v) {
                    return Err(malo(format!("Ese valor no vale en «{}».", o.nombre)));
                }
                op.insert(o.id.into(), json!(v));
            }
            "numero" => {
                let v = if suelto.is_empty() { o.omision } else { &suelto };
                if !v.is_empty() {
                    let n = v.parse::<f64>().ok().filter(|x| x.is_finite()).ok_or_else(|| malo(format!("En «{}» hace falta un número.", o.nombre)))?;
                    op.insert(o.id.into(), json!(n));
                }
            }
            "items" => {
                let v: Vec<&str> = x.as_array().into_iter().flatten().filter_map(Value::as_str).filter(|n| usadas.iter().any(|u| u == n)).collect();
                op.insert(o.id.into(), json!(v));
            }
            "ecuaciones" => {
                let m = ecuaciones::leer(x.as_str().unwrap_or(""))?;
                for n in &m.variables {
                    if t.is_some_and(|t| t.posicion(n).is_err()) {
                        return Err(malo(format!("«{n}» no está en la tabla. Si es un factor, di con qué se mide: {n} =~ a + b + c.")));
                    }
                    mirar(n, NUM, o.nombre)?;
                }
                if let Some(f) = m.factores.iter().find(|f| t.is_some_and(|t| t.posicion(f).is_ok())) {
                    return Err(malo(format!("«{f}» ya es una variable de la tabla: ponle otro nombre al factor.")));
                }
                usadas.extend(m.variables.iter().cloned());
                op.insert(o.id.into(), json!(m));
            }
            "variables" => {
                let v: Vec<String> = x.as_array().into_iter().flatten().filter_map(|x| x.as_str().map(String::from)).filter(|n| !usadas.contains(n)).collect();
                for n in &v {
                    mirar(n, TODAS, o.nombre)?;
                }
                if v.len() > 40 {
                    return Err(malo(format!("En «{}» caben 40 variables.", o.nombre)));
                }
                usadas.extend(v.iter().cloned());
                op.insert(o.id.into(), json!(v));
            }
            "variable" => {
                let n = x.as_str().filter(|n| !n.is_empty()).ok_or_else(|| malo(format!("Elige una variable en «{}».", o.nombre)))?;
                mirar(n, TODAS, o.nombre)?;
                if !usadas.iter().any(|u| u == n) {
                    usadas.push(n.into());
                }
                op.insert(o.id.into(), json!(n));
            }
            "parcial" => {
                let de = |k: &str| x[k].as_array().into_iter().flatten().filter_map(Value::as_str).filter(|n| usadas.iter().any(|u| u == n)).collect::<Vec<_>>();
                op.insert(o.id.into(), json!({"cargas": de("cargas"), "interceptos": de("interceptos"), "residuos": de("residuos")}));
            }
            _ => {
                let mut factores = vec![];
                for (i, f) in x.as_array().into_iter().flatten().enumerate() {
                    let its: Vec<String> = f["items"].as_array().into_iter().flatten().filter_map(|x| x.as_str().map(String::from)).collect();
                    if its.is_empty() {
                        continue;
                    }
                    for n in &its {
                        mirar(n, NUM, o.nombre)?;
                        if usadas.contains(n) {
                            return Err(malo(format!("«{n}» está en dos factores: aquí cada ítem va en uno.")));
                        }
                        usadas.push(n.clone());
                    }
                    let nombre = f["nombre"].as_str().unwrap_or("").trim();
                    factores.push(json!({"nombre": if nombre.is_empty() { format!("F{}", i + 1) } else { nombre.to_string() }, "items": its}));
                }
                if factores.is_empty() {
                    return Err(malo("Marca los ítems de al menos un factor."));
                }
                op.insert(o.id.into(), json!(factores));
            }
        }
    }
    let numero = |k: &str| op.get(k).and_then(Value::as_f64);
    if op.get("invertidos").and_then(Value::as_array).is_some_and(|v| !v.is_empty()) && numero("minimo").zip(numero("maximo")).is_none_or(|(a, b)| a >= b) {
        return Err(malo("Para invertir ítems hace falta la respuesta mínima y la máxima de la escala."));
    }
    if ["factores", "grupos"].iter().any(|k| numero(k).is_some_and(|x| x < 1.0 || x > 50.0 || x.fract() != 0.0)) {
        return Err(malo("El número de factores, grupos o predictores debe ser un entero entre 1 y 50."));
    }
    if op.get("faltan").is_some_and(|x| x == "imputar") {
        for (k, desde, hasta) in [("copias", 5.0, 200.0), ("vueltas", 2.0, 100.0), ("semilla", 0.0, 4e9)] {
            if numero(k).is_none_or(|x| x < desde || x > hasta || x.fract() != 0.0) {
                return Err(malo(format!("«{}» va de {desde} a {hasta}, sin decimales.", a.opciones.iter().find(|o| o.id == k).map_or(k, |o| o.nombre))));
            }
        }
        p.insert("analisis".into(), json!(a.id));
    }
    let variables: BTreeMap<&str, Value> = match t {
        Some(t) => usadas.iter().map(|n| t.variable(n).map(|v| (n.as_str(), describe(v)))).collect::<Res<_>>()?,
        None => BTreeMap::new(),
    };
    p.insert("variables".into(), json!(variables));
    p.insert("opciones".into(), Value::Object(op));
    Ok(Pedido { analisis: a, parametros: Value::Object(p), usadas })
}

fn describe(v: &Variable) -> Value {
    json!({"tipo": v.tipo(), "etiqueta": v.etiqueta, "valores": v.valores, "perdidos": v.perdidos})
}

impl Pedido {
    /// El guion entero: se puede correr fuera de RAGIS con el mismo `datos.csv`.
    pub fn python(&self) -> String {
        let en = self.parametros["idioma"] == "en";
        let piezas = if self.parametros["opciones"]["faltan"] == "imputar" { IMPUTADO } else { self.analisis.piezas };
        let datos = serde_json::to_string_pretty(&self.parametros).unwrap_or_default().replace('\\', "\\\\");
        let nota = if en {
            "# Run it with: python script.py (needs numpy, scipy, pandas, and statsmodels), next to datos.csv\n# Everything that was chosen in RAGIS is in P; the rest is the calculation."
        } else {
            "# Para correrlo: python guion.py (con numpy, scipy, pandas y statsmodels), junto a datos.csv\n# En P está todo lo que se eligió en RAGIS; lo demás es el cálculo."
        };
        format!("# RAGIS {} · {}\n{nota}\nimport json\n\nP = json.loads(\"\"\"{datos}\"\"\")\n\n{}\nterminar()\n", env!("CARGO_PKG_VERSION"), self.analisis.id, piezas.join("\n\n"))
    }
}
