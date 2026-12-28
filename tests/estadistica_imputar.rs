//! La imputación múltiple con datos difíciles: que sin huecos dé lo mismo que el análisis de siempre, que la semilla mande, que corrija
//! lo que las filas completas tuercen, y que diga por qué no puede cuando no puede. La unión frente a R, en la guía.
//! Sin un Python con numpy, scipy, pandas y statsmodels, el cálculo se salta y lo dice.
mod comun;
use axum::Router;
use comun::{pedir, preparar, subir};
use serde_json::{json, Value};

async fn hay_motor(r: &Router) -> bool {
    let hay = pedir(r, "GET", "/api/datos/motor", None, None).await.json()["ruta"].is_string();
    if !hay {
        eprintln!("OMITIDA: no hay un Python con los paquetes de cálculo.");
    }
    hay
}

async fn cargar(r: &Router, csv: &str, tipos: &[(&str, &str)]) -> i64 {
    let x = subir(r, "/api/datos", &[("datos.csv", csv)]).await;
    assert_eq!(x.estado, 200, "{}", x.texto);
    let id = x.json()["id"].as_i64().unwrap();
    for (n, tipo) in tipos {
        assert_eq!(pedir(r, "PUT", &format!("/api/datos/{id}/variables/{n}"), Some(json!({"tipo": tipo})), None).await.estado, 200, "{n}");
    }
    id
}

/// El resultado, o el aviso si no se pudo calcular.
async fn hacer(r: &Router, t: i64, pedido: Value) -> Result<Value, String> {
    let x = pedir(r, "POST", &format!("/api/datos/{t}/analisis"), Some(json!({"pedido": pedido, "idioma": "es"})), None).await;
    if x.estado != 200 {
        return Err(x.texto);
    }
    Ok(pedir(r, "GET", &format!("/api/datos/analisis/{}", x.json()["id"]), None, None).await.json()["salida"].clone())
}

fn cerca(que: &str, hallado: &Value, esperado: f64, margen: f64) {
    let x = hallado.as_f64().unwrap_or(f64::NAN);
    assert!((x - esperado).abs() <= margen, "{que}: sale {x} y debía salir {esperado}");
}

fn dice(s: &Value, si: &[&str], no: &[&str]) {
    let t = s.to_string();
    si.iter().for_each(|x| assert!(t.contains(x), "falta «{x}» en {t}"));
    no.iter().for_each(|x| assert!(!t.contains(x), "sobra «{x}» en {t}"));
}

/// Un azar repetible, sin depender de ningún paquete.
struct Azar(u64);
impl Azar {
    fn uno(&mut self) -> f64 {
        self.0 = self.0.wrapping_mul(6364136223846793005).wrapping_add(1442695040888963407);
        (self.0 >> 33) as f64 / (1u64 << 31) as f64
    }
    fn normal(&mut self) -> f64 {
        (0..12).map(|_| self.uno()).sum::<f64>() - 6.0
    }
}

fn csv(nombres: &str, filas: impl IntoIterator<Item = Vec<String>>) -> String {
    filas.into_iter().fold(format!("{nombres}\n"), |s, f| s + &f.join(",") + "\n")
}

/// y sube con x (0.5) y con «sí» (0.6); en `rota`, x falta más cuanto mayor es y: las filas completas engañan.
fn tablas(n: usize) -> (String, String) {
    let mut z = Azar(21);
    let filas: Vec<Vec<String>> = (0..n)
        .map(|i| {
            let (x, si) = (z.normal(), z.uno() < 0.5);
            let y = 1.0 + 0.5 * x + if si { 0.6 } else { 0.0 } + z.normal();
            vec![y.to_string(), x.to_string(), if si { "sí" } else { "no" }.into(), ["a", "b", "c"][i % 3].into(), "5".into(), String::new(), if i % 20 == 7 { "999".into() } else { (i % 5).to_string() }, (x + 0.5 * z.normal()).to_string()]
        })
        .collect();
    let rota = filas.iter().map(|f| {
        let mut f = f.clone();
        if z.uno() < 1.0 / (1.0 + (1.0 - 1.2 * f[0].parse::<f64>().unwrap()).exp()) {
            f[1] = String::new();
        }
        if z.uno() < 0.1 {
            f[2] = String::new();
        }
        f
    });
    let nombres = "y,x,sexo,tres,cte,nada,raro,ayuda";
    let rota = csv(nombres, rota.collect::<Vec<_>>());
    (csv(nombres, filas), rota)
}

fn pide(tipo: &str, roles: Value, mas: Value) -> Value {
    let mut o = json!({"faltan": "imputar", "copias": "20", "vueltas": "5", "semilla": "3"});
    o.as_object_mut().unwrap().extend(mas.as_object().unwrap().clone());
    json!({"tipo": tipo, "roles": roles, "opciones": o})
}

#[tokio::test(flavor = "multi_thread")]
async fn sin_huecos_da_lo_mismo_que_siempre() {
    let (_app, r) = preparar(false).await;
    if !hay_motor(&r).await {
        return;
    }
    let t = cargar(&r, &tablas(200).0, &[]).await;
    let roles = json!({"dependiente": "y", "vars": ["x", "sexo"]});
    let (a, b) = (hacer(&r, t, json!({"tipo": "lineal", "roles": roles.clone()})).await.unwrap(), hacer(&r, t, pide("lineal", roles, json!({}))).await.unwrap());
    for i in 0..3 {
        cerca("coeficiente", &b["crudo"]["q"][i], a["crudo"]["b"][i].as_f64().unwrap(), 1e-9);
        cerca("error", &b["crudo"]["e"][i], a["crudo"]["et_robusto"][i].as_f64().unwrap(), 1e-9);
    }
    cerca("R²", &b["crudo"]["R2"], a["crudo"]["R2"].as_f64().unwrap(), 1e-9);
    dice(&b, &["No falta ningún dato"], &["MAR"]);
    let roles = json!({"dependiente": "y", "grupo": "sexo"});
    let (a, b) = (hacer(&r, t, json!({"tipo": "dos_grupos", "roles": roles.clone()})).await.unwrap(), hacer(&r, t, pide("dos_grupos", roles, json!({}))).await.unwrap());
    cerca("t", &json!(b["crudo"]["q"][0].as_f64().unwrap() / b["crudo"]["e"][0].as_f64().unwrap()), a["crudo"]["t"].as_f64().unwrap(), 1e-9);
    cerca("g", &b["crudo"]["q"][1], a["crudo"]["g"].as_f64().unwrap(), 1e-9);
}

#[tokio::test(flavor = "multi_thread")]
async fn imputar_corrige_lo_que_las_filas_completas_tuercen() {
    let (_app, r) = preparar(false).await;
    if !hay_motor(&r).await {
        return;
    }
    let t = cargar(&r, &tablas(600).1, &[]).await;
    let roles = json!({"dependiente": "y", "vars": ["x", "sexo"]});
    let de = |mas: Value| pide("lineal", roles.clone(), mas);
    let s = hacer(&r, t, de(json!({"numeros": "norm", "ayudan": ["ayuda", "y"]}))).await.unwrap();
    let solas = hacer(&r, t, json!({"tipo": "lineal", "roles": roles.clone()})).await.unwrap();
    let e = |k: usize| s["crudo"]["e"][k].as_f64().unwrap();
    cerca("constante", &s["crudo"]["q"][0], 1.0, 3.0 * e(0));
    cerca("x", &s["crudo"]["q"][1], 0.5, 3.0 * e(1));
    assert!(solas["crudo"]["b"][0].as_f64().unwrap() < 0.7, "con las filas completas la constante sale baja");
    dice(&s, &["Con estos datos no se puede comprobar", "También ayudan a predecir: ayuda.", "Solo filas completas", "semilla 3"], &["Personas parecidas suficientes"]);
    // la semilla manda: con la misma, lo mismo; con otra, parecido
    let igual = hacer(&r, t, de(json!({"numeros": "norm", "ayudan": ["ayuda"]}))).await.unwrap();
    assert_eq!(s["crudo"]["q"], igual["crudo"]["q"]);
    let otra = hacer(&r, t, de(json!({"numeros": "norm", "ayudan": ["ayuda"], "semilla": "4"}))).await.unwrap();
    assert_ne!(s["crudo"]["q"], otra["crudo"]["q"]);
    cerca("otra semilla", &otra["crudo"]["q"][1], s["crudo"]["q"][1].as_f64().unwrap(), e(1));
    // con personas parecidas solo salen valores que alguien dio, y con tanto hueco se avisa
    let s = hacer(&r, t, de(json!({}))).await.unwrap();
    dice(&s, &["Personas parecidas suficientes"], &[]);
    for (tipo, roles) in [("describir", json!({"vars": ["y", "x", "sexo"]})), ("correlaciones", json!({"vars": ["y", "x", "ayuda"]})), ("logistica", json!({"dependiente": "sexo", "vars": ["y", "x"]})), ("dos_grupos", json!({"dependiente": "x", "grupo": "sexo"}))] {
        let s = hacer(&r, t, pide(tipo, roles, json!({}))).await.unwrap_or_else(|e| panic!("{tipo}: {e}"));
        let perdida = s["crudo"]["fmi"].as_array().unwrap().iter().filter_map(Value::as_f64).fold(0.0, f64::max);
        assert!(perdida > 0.05 && perdida < 1.0, "{tipo}: {perdida}");
        dice(&s, &["reglas de Rubin", "copias imputadas"], &["NaN", "nan"]);
    }
}

#[tokio::test(flavor = "multi_thread")]
async fn imputar_dice_por_que_no_puede() {
    let (_app, r) = preparar(false).await;
    if !hay_motor(&r).await {
        return;
    }
    let t = cargar(&r, &tablas(90).1, &[("nada", "numerica"), ("cte", "numerica"), ("raro", "numerica")]).await;
    let lineal = |v: &str| json!({"dependiente": "y", "vars": [v]});
    for (tipo, roles, mas, aviso) in [
        ("lineal", lineal("nada"), json!({}), "no tiene ningún dato"),
        ("lineal", lineal("cte"), json!({}), "no varía"),
        ("lineal", lineal("raro"), json!({}), "declara los códigos"),
        ("lineal", json!({"dependiente": "cte", "vars": ["x"]}), json!({}), "vale lo mismo en todos los casos"),
        ("dos_grupos", json!({"dependiente": "y", "grupo": "tres"}), json!({}), "usa la regresión lineal"),
        ("logistica", json!({"dependiente": "tres", "vars": ["x"]}), json!({}), "debe tener dos valores"),
        ("lineal", lineal("x"), json!({"copias": "3"}), "«Copias» va de 5 a 200"),
        ("lineal", lineal("x"), json!({"semilla": "1.5"}), "sin decimales"),
        ("lineal", lineal("x"), json!({"ayudan": ["no está"]}), "no está"),
    ] {
        let e = hacer(&r, t, pide(tipo, roles, mas)).await.expect_err(aviso);
        assert!(e.contains(aviso), "{aviso}: {e}");
    }
    // una variable que no cambia, entre las que ayudan, no estorba
    assert!(hacer(&r, t, pide("lineal", lineal("x"), json!({"ayudan": ["cte", "tres"]}))).await.is_ok());
}
