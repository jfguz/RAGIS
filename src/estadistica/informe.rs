//! El resultado de un análisis como documento: tablas, lectura, comprobaciones y con qué se calculó.
use super::{decimales, Hecho, Tabla};
use crate::word::{literal, Bloque};
use serde_json::Value;

fn celda(x: &Value) -> String {
    // las cargas altas vienen entre ** **: esas marcas son nuestras; un asterisco suelto (p < .05) es del texto
    let t = x.as_str().unwrap_or("");
    match t.strip_prefix("**").and_then(|r| r.strip_suffix("**")) {
        Some(r) => format!("**{}**", literal(r)),
        None => literal(t),
    }
}

pub fn bloques(h: &Hecho, t: Option<&Tabla>, en: bool, nivel: u8) -> Vec<Bloque> {
    let di = |es: &str, ing: &str| if en { ing } else { es }.to_string();
    let s = &decimales::a_la_vista(&h.salida, &h.guion);
    let lista = |k: &str| s[k].as_array().cloned().unwrap_or_default();
    let mut v = vec![Bloque::Titulo(nivel, literal(&h.titulo))];
    if !h.nota.is_empty() {
        v.push(Bloque::Parrafo(literal(&h.nota)));
    }
    if let Some(a) = s["apa"].as_str().filter(|x| !x.is_empty()) {
        v.push(Bloque::Parrafo(literal(a)));
    }
    v.extend(lista("lectura").iter().filter_map(Value::as_str).map(|x| Bloque::Parrafo(literal(x))));
    for (i, x) in lista("tablas").iter().enumerate() {
        v.push(Bloque::Parrafo(format!("**{} {}.** {}", di("Tabla", "Table"), i + 1, literal(x["titulo"].as_str().unwrap_or("")))));
        let fila = |f: &Value| f.as_array().into_iter().flatten().map(celda).collect::<Vec<_>>();
        v.push(Bloque::Tabla(std::iter::once(fila(&x["columnas"])).chain(x["filas"].as_array().into_iter().flatten().map(fila)).collect()));
        if let Some(n) = x["nota"].as_str().filter(|n| !n.is_empty()) {
            v.push(Bloque::Parrafo(format!("*{}* {}", di("Nota.", "Note."), literal(n))));
        }
    }
    let sup = lista("supuestos");
    if !sup.is_empty() {
        v.push(Bloque::Titulo(nivel + 1, di("Comprobaciones", "Checks")));
        for x in &sup {
            let ojo = if x["bien"] == true { String::new() } else { di(" (revisar)", " (check)") };
            v.push(Bloque::Punto(format!("{}: {}{ojo}.", literal(x["que"].as_str().unwrap_or("")), literal(x["dice"].as_str().unwrap_or("").trim_end_matches('.')))));
        }
    }
    v.push(Bloque::Titulo(nivel + 1, di("Cómo se calculó", "How it was computed")));
    v.push(Bloque::Parrafo(literal(&metodo(h, t, en))));
    v
}

pub fn en_ingles(h: &Hecho) -> bool {
    decimales::en_ingles(&h.guion)
}

pub fn metodo(h: &Hecho, t: Option<&Tabla>, en: bool) -> String {
    let s = &h.salida;
    let con: Vec<String> = s["versiones"].as_object().into_iter().flatten().map(|(k, v)| format!("{k} {}", v.as_str().unwrap_or(""))).collect();
    let (n, fuera) = (s["n"].as_i64().unwrap_or(0), s["fuera"].as_i64().unwrap_or(0));
    let dia = crate::util::fecha(h.creado);
    let mut x = if en { format!("Computed on {dia} with RAGIS {} ({}).", env!("CARGO_PKG_VERSION"), con.join(", ")) } else { format!("Calculado el {dia} con RAGIS {} ({}).", env!("CARGO_PKG_VERSION"), con.join(", ")) };
    if let Some(t) = t {
        x += &if en { format!(" Data: “{}”, {n} cases analysed", t.nombre) } else { format!(" Datos: «{}», {n} casos analizados", t.nombre) };
        if fuera > 0 {
            x += &if en { format!(" and {fuera} left out for missing data") } else { format!(" y {fuera} fuera por tener datos que faltan") };
        }
        x += &if en { format!(". SHA-256 of the data: {}.", h.huella) } else { format!(". Huella SHA-256 de los datos: {}.", h.huella) };
    }
    x
}
