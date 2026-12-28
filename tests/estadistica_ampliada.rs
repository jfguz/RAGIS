//! Los análisis de la segunda tanda con datos difíciles: moderación, medidas repetidas, ANCOVA, precisión de una encuesta y datos
//! perdidos. Sus números frente a R están en `guiones_r.rs`; aquí, lo que pasa cuando los datos no acompañan.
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

#[tokio::test(flavor = "multi_thread")]
async fn moderacion_que_no_lo_es_y_grupos_que_no_dan() {
    let (_app, r) = preparar(false).await;
    if !hay_motor(&r).await {
        return;
    }
    // «curva» depende del cuadrado de x, y m va con x: sin mirar la curva parecería que m modera
    let mut a = Azar(11);
    let t = csv(
        "curva,y,yu,x,xu,m,mu,dos,g,mezcla,sesgado",
        (0..240).map(|i| {
            let (x, m, e) = (a.normal(), a.normal(), a.normal());
            let junto = 0.8 * x + 0.6 * m;
            let y = 0.4 * x + 0.5 * x * junto + e;
            let g = if i < 2 { "corto" } else if i % 2 == 0 { "uno" } else { "otro" };
            [x * x + a.normal(), y, y * 1e-6, x, x * 1e9, junto, 3.0 + junto * 1e-5, f64::from(junto > 0.0)].map(|v| v.to_string()).into_iter().chain([g.into(), (2.0 * x - junto).to_string(), (2.0 * junto).exp().to_string()]).collect()
        }),
    );
    let id = cargar(&r, &t, &[]).await;
    let pide = |y: &str, x: &str, m: &str, c: &[&str]| json!({"tipo": "moderacion", "roles": {"dependiente": y, "independiente": x, "moderador": m, "vars": c}});

    let s = hacer(&r, id, pide("curva", "x", "m", &[])).await.unwrap();
    assert!(s["crudo"]["p"].as_f64().unwrap() < 0.001 && s["crudo"]["p_con_curvas"].as_f64().unwrap() > 0.05, "{}", s["crudo"]);
    dice(&s, &["desaparece si se admite que la relación sea una curva", "la conclusión cambia"], &[]);

    // la de verdad se queda, y las unidades no la cambian
    let s = hacer(&r, id, pide("y", "x", "m", &[])).await.unwrap();
    dice(&s, &["cambia según «m»: se descarta que sea el mismo", "Es una asociación que cambia, no una causa", "Las publicadas suelen ser menores de 0,02"], &["desaparece si se admite", "la conclusión cambia"]);
    let u = hacer(&r, id, pide("yu", "xu", "mu", &[])).await.unwrap();
    for k in ["F", "p", "dR2", "p_con_curvas"] {
        cerca(k, &u["crudo"][k], s["crudo"][k].as_f64().unwrap(), 1e-6 * s["crudo"][k].as_f64().unwrap().abs());
    }
    // en el corte de Johnson-Neyman el intervalo toca el cero: a un lado se distingue y al otro no
    let tramos = s["tablas"].as_array().unwrap().iter().find(|t| t["titulo"] == "Johnson-Neyman").unwrap()["filas"].as_array().unwrap();
    assert!(tramos.len() > 1 && tramos.windows(2).all(|w| w[0][4] != w[1][4] && w[0][1] == w[1][0]), "{tramos:?}");

    // un moderador de 0 y 1 son dos grupos, no una media con sus desviaciones
    let s = hacer(&r, id, pide("y", "x", "dos", &[])).await.unwrap();
    assert_eq!(s["crudo"]["efectos"].as_array().unwrap().len(), 2);
    dice(&s, &[], &["Johnson-Neyman", "−1 DE\",\"0"]);
    // donde no llega nadie, se dice
    dice(&hacer(&r, id, pide("y", "x", "sesgado", &[])).await.unwrap(), &["nadie llega a −1 DE de «sesgado»"], &[]);

    let mal = |x: Result<Value, String>, que: &str| assert!(x.as_ref().is_err_and(|e| e.contains(que)), "{que}: {x:?}");
    mal(hacer(&r, id, pide("y", "x", "g", &[])).await, "En «g: corto» hay 2 casos");
    mal(hacer(&r, id, pide("y", "g", "x", &[])).await, "tiene 3 categorías");
    mal(hacer(&r, id, pide("y", "x", "m", &["mezcla"])).await, "Dos predictores dicen lo mismo");
    mal(hacer(&r, id, pide("mezcla", "x", "m", &[])).await, "sin ningún error");
}

#[tokio::test(flavor = "multi_thread")]
async fn varios_momentos_y_grupos_que_no_empezaron_igual() {
    let (_app, r) = preparar(false).await;
    if !hay_motor(&r).await {
        return;
    }
    let mut a = Azar(5);
    let filas = (0..60).map(|i| {
        let (s, e) = (a.normal() * 2.0, [a.normal(), a.normal(), a.normal()]);
        let g = i % 3;
        let antes = 50.0 + 5.0 * s;
        // en el grupo 2 lo de antes pesa el triple
        let despues = if g == 2 { 3.0 * antes - 90.0 } else { antes } + 3.0 * e[0];
        let hueco = |x: f64, falta: bool| if falta { String::new() } else { format!("{x:.4}") };
        vec![format!("{s:.4}"), format!("{:.4}", s + 1.0), format!("{:.4}", s + 2.5), format!("{:.4}", s + e[0]), hueco(s + 1.5 + e[1], i < 6), format!("{:.4}", s + e[2]), format!("{antes:.4}"), format!("{despues:.4}"), ["c", "o", "t"][g].into(), format!("{}", 3 + g), format!("{}", 2.0 * antes.round() + g as f64)]
    });
    let id = cargar(&r, &csv("i1,i2,i3,m1,m2,m3,antes,despues,g,fijo,exacta", filas), &[("g", "nominal"), ("fijo", "numerica")]).await;
    let momentos = |v: &[&str]| json!({"tipo": "medidas_repetidas", "roles": {"vars": v}});
    let s = hacer(&r, id, momentos(&["m1", "m2", "m3"])).await.unwrap();
    dice(&s, &["No entran 6 personas sin todas las medidas", "6 de 60 quedan fuera (10 %)", "con la corrección de Greenhouse-Geisser"], &["NaN"]);
    // si nadie cambia distinto que los demás, el ruido de la coma flotante no puede dar una F de 10³⁰
    assert!(hacer(&r, id, momentos(&["i1", "i2", "i3"])).await.is_err_and(|e| e.contains("Todas las personas cambian lo mismo")));

    let ancova = |y: &str, x: &str| json!({"tipo": "ancova", "roles": {"dependiente": y, "antes": x, "grupo": "g"}});
    let s = hacer(&r, id, ancova("despues", "antes")).await.unwrap();
    assert!(s["crudo"]["p_pendientes"].as_f64().unwrap() < 0.001);
    dice(&s, &["una sola media ajustada la resume mal", "Si los grupos no se formaron por sorteo"], &[]);
    assert!(hacer(&r, id, ancova("despues", "fijo")).await.is_err_and(|e| e.contains("vale lo mismo dentro de cada grupo")));
}

#[tokio::test(flavor = "multi_thread")]
async fn el_margen_de_una_encuesta_y_lo_que_falta() {
    let (_app, r) = preparar(false).await;
    if !hay_motor(&r).await {
        return;
    }
    let precision = |op: Value| json!({"tipo": "precision", "roles": {}, "opciones": op});
    // Krejcie y Morgan (1970): 5 puntos, 50 %. Ellos redondean; aquí se va siempre a la persona de más
    for (n, esperado) in [("", 385), ("10000", 370), ("1000", 278), ("100", 80)] {
        let s = hacer(&r, 0, precision(json!({"para": "porcentaje", "poblacion": n}))).await.unwrap();
        assert_eq!(s["crudo"]["n"][1], esperado, "población {n}");
    }
    let s = hacer(&r, 0, precision(json!({"para": "ya_hecha", "n": "30", "dijeron": "0"}))).await.unwrap();
    cerca("cero de treinta, hasta", &s["crudo"]["alto"], 0.113_513_393, 1e-8); // prop.test(0, 30, correct = FALSE)
    for (op, que) in [
        (json!({"para": "ya_hecha", "n": "30", "dijeron": "31"}), "de cero a las que contestaron"),
        (json!({"para": "ya_hecha", "n": "30", "dijeron": "4", "poblacion": "30"}), "Contestó toda la población"),
        (json!({"para": "media"}), "Pon la desviación típica que esperas"),
        (json!({"para": "porcentaje", "margen": "0"}), "mayor que cero"),
    ] {
        let x = hacer(&r, 0, precision(op.clone())).await;
        assert!(x.as_ref().is_err_and(|e| e.contains(que)), "{op}: {x:?}");
    }

    // «b» falta cuando «a» es alta; «d» es el doble de «a»
    let mut z = Azar(3);
    let t = csv("a,b,d,s,vacia", (0..80).map(|i| {
        let (a, e) = (z.normal(), z.normal());
        vec![format!("{a:.3}"), if a > 0.6 { String::new() } else { format!("{:.3}", a + e) }, format!("{:.3}", 2.0 * (a * 1000.0).round() / 1000.0), if i % 4 == 0 { "" } else { ["x", "y"][i % 2] }.into(), String::new()]
    }));
    let id = cargar(&r, &t, &[("s", "nominal")]).await;
    let faltan = |v: &[&str]| json!({"tipo": "perdidos", "roles": {"vars": v}});
    let s = hacer(&r, id, faltan(&["a", "b", "s"])).await.unwrap();
    assert!(s["crudo"]["p_little"].as_f64().unwrap() < 0.001);
    dice(&s, &["Quienes no contestaron «b» son distintos en «a»", "descarta que falten por puro azar", "RAGIS no rellena huecos"], &["NaN"]);
    dice(&hacer(&r, id, faltan(&["a", "b", "d"])).await.unwrap(), &["dos dicen lo mismo"], &["Prueba de Little: χ²"]);
    // el efecto del diseño ensancha el intervalo y se avisa cuando no se puso
    let porcentajes = |d: &str| json!({"tipo": "porcentajes", "roles": {"vars": ["s"]}, "opciones": {"diseno": d}});
    let (uno, dos) = (hacer(&r, id, porcentajes("1")).await.unwrap(), hacer(&r, id, porcentajes("2")).await.unwrap());
    let ancho = |s: &Value| s["crudo"]["variables"]["s"][0][3].as_f64().unwrap() - s["crudo"]["variables"]["s"][0][2].as_f64().unwrap();
    assert!(ancho(&dos) > 1.3 * ancho(&uno));
    dice(&uno, &["pon el efecto del diseño", "no contestó el 25 %"], &[]);
}
