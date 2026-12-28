//! Los análisis con datos difíciles: pocos casos, columnas constantes, unidades diminutas, muchas comparaciones, miles con punto.
//! Los números de referencia salen de R 4.6.2 (stats, effectsize, lavaan) o de una cuenta a mano, nunca de RAGIS.
//! Sin un Python con numpy, scipy, pandas y statsmodels, la parte del cálculo se salta y lo dice.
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
async fn de_muchas_correlaciones_alguna_sale_por_azar() {
    let (_app, r) = preparar(false).await;
    if !hay_motor(&r).await {
        return;
    }
    // doce columnas sin relación: siempre hay algún par con p < 0,05 entre los 66
    let vars: Vec<String> = (1..=12).map(|i| format!("v{i}")).collect();
    let mut vistas = 0;
    for semilla in 1..5 {
        let mut a = Azar(semilla);
        let t = cargar(&r, &csv(&vars.join(","), (0..40).map(|_| (0..12).map(|_| format!("{:.4}", a.normal())).collect())), &[]).await;
        let s = hacer(&r, t, json!({"tipo": "correlaciones", "roles": {"vars": vars}})).await.unwrap();
        let sueltas = s["crudo"]["pares"].as_array().unwrap().iter().filter(|p| p[3].as_f64().unwrap() < 0.05).count();
        let holm = s["tablas"][1]["filas"].as_array().unwrap().iter().any(|f| f[5].as_str().unwrap().starts_with('<') || f[5].as_str().unwrap().replace(',', ".").parse::<f64>().unwrap() < 0.05);
        if sueltas > 0 && !holm {
            vistas += 1;
            dice(&s, &["puede salir por azar", "0 se sostienen", "corregida por Holm entre 66 pares"], &["de la varianza"]);
        }
    }
    assert!(vistas >= 2, "la prueba no llegó a probar nada: {vistas}");
}

#[tokio::test(flavor = "multi_thread")]
async fn con_pocos_casos_manda_la_prueba_exacta() {
    let (_app, r) = preparar(false).await;
    if !hay_motor(&r).await {
        return;
    }
    let tabla = |m: &[&[usize]]| csv("a,b", m.iter().enumerate().flat_map(|(i, f)| f.iter().enumerate().flat_map(move |(j, n)| (0..*n).map(move |_| vec![format!("a{i}"), format!("b{j}")]))));
    let nominal = &[("a", "nominal"), ("b", "nominal")];
    let pide = json!({"tipo": "tabla_cruzada", "roles": {"vars": ["a", "b"]}});
    // R: chisq.test(correct = FALSE) da 0,028 y fisher.test 0,1429
    let t = cargar(&r, &tabla(&[&[3, 0], &[1, 4]]), nominal).await;
    let s = hacer(&r, t, pide.clone()).await.unwrap();
    cerca("ji cuadrado", &s["crudo"]["p"], 0.02845974, 1e-8);
    cerca("Fisher", &s["crudo"]["p_fisher"], 0.1428571, 1e-7);
    dice(&s, &["no se puede descartar que las dos variables", "se sumó 0,5"], &["se descarta que las dos"]);
    assert_eq!(s["apa"], "Prueba exacta de Fisher (N = 8), p = 0,143, V = 0,77.");
    // R: chisq.test(m, simulate.p.value = TRUE, B = 200000) da 0,0536; con 9999 tablas, el error típico es de 0,0023
    let t = cargar(&r, &tabla(&[&[4, 0, 1, 1], &[1, 2, 1, 2], &[0, 3, 5, 1]]), nominal).await;
    let s = hacer(&r, t, pide.clone()).await.unwrap();
    cerca("simulada", &s["crudo"]["p_simulada"], 0.0536, 0.009);
    dice(&s, &["por simulación"], &[]);
    // con casos de sobra, la ji cuadrado de siempre
    let t = cargar(&r, &tabla(&[&[30, 20], &[15, 35]]), nominal).await;
    let s = hacer(&r, t, pide).await.unwrap();
    assert_eq!(s["apa"], "χ²(1, N = 100) = 9,09, p = 0,003, V = 0,30.");
}

#[tokio::test(flavor = "multi_thread")]
async fn cuantas_personas_con_niveles_exigentes() {
    let (_app, r) = preparar(false).await;
    if !hay_motor(&r).await {
        return;
    }
    // R: power.t.test(delta, power = c(.8, .9, .95), sig.level = .001, strict = TRUE), por dos en el caso de dos grupos
    for (para, d, n) in [("dos_grupos", 0.5, [280, 340, 396]), ("dos_grupos", 0.2, [1714, 2096, 2442]), ("dos_grupos", 0.3, [766, 936, 1088]), ("dos_grupos", 1.2, [54, 64, 74]), ("pareado", 0.5, [74, 90, 103]), ("pareado", 0.9, [27, 32, 36])] {
        let s = hacer(&r, 0, json!({"tipo": "potencia", "opciones": {"para": para, "efecto": d, "alfa": "0,001"}})).await.unwrap();
        assert_eq!(s["crudo"]["n"], json!({"0.8": n[0], "0.9": n[1], "0.95": n[2]}), "{para} {d}");
        assert!(s["graficos"][0]["series"][0]["valores"].as_array().unwrap().iter().all(Value::is_number), "{para} {d}: la curva tiene huecos");
        dice(&s, &["α = 0,001"], &[]);
    }
    dice(&hacer(&r, 0, json!({"tipo": "potencia", "opciones": {"para": "regresion", "efecto": 0.004}})).await.unwrap(), &["un efecto de 0,004"], &[]);
    for (para, x) in [("correlacion", json!({"para": "correlacion", "efecto": 1.5})), ("grupos", json!({"para": "varios_grupos", "efecto": 0.25, "grupos": 1})), ("abandono", json!({"para": "pareado", "efecto": 0.5, "perdida": 120}))] {
        assert!(hacer(&r, 0, json!({"tipo": "potencia", "opciones": x})).await.is_err(), "{para}");
    }
}

#[tokio::test(flavor = "multi_thread")]
async fn grupos_pequenos_constantes_y_en_unidades_diminutas() {
    let (_app, r) = preparar(false).await;
    if !hay_motor(&r).await {
        return;
    }
    let a = [10.0, 10.9, 9.2, 7.3, 8.6, 7.0, 10.2, 14.0, 8.5, 8.1, 11.5, 11.1, 10.3, 7.2];
    let b = [12.9, 16.5, 6.3, 10.7, 3.5, 6.6, 3.8, 11.8, 6.7];
    let dos = |k: f64| csv("y,g", a.iter().map(|x| (x, "1")).chain(b.iter().map(|x| (x, "2"))).map(|(x, g)| vec![(x * k).to_string(), g.to_string()]));
    let pide = json!({"tipo": "dos_grupos", "roles": {"dependiente": "y", "grupo": "g"}});
    let t = cargar(&r, &dos(1.0), &[]).await;
    let s = hacer(&r, t, pide.clone()).await.unwrap();
    // R: effectsize::hedges_g(a, b)
    for (k, x) in [("g", 0.2478925706), ("g_bajo", -0.5655078232), ("g_alto", 1.05547628)] {
        cerca(k, &s["crudo"][k], x, 1e-7);
    }
    // en kilos en vez de decigramos las medias no pueden salir 0,00
    let t = cargar(&r, &dos(1e-4), &[]).await;
    let s = hacer(&r, t, pide.clone()).await.unwrap();
    dice(&s, &["M = 0,00096", "0,00008 puntos mayor"], &["0,00 puntos"]);
    let t = cargar(&r, &csv("y,g", (0..12).map(|i| vec![if i < 6 { "5" } else { "9" }.into(), (i / 6).to_string()])), &[("y", "numerica")]).await;
    assert!(hacer(&r, t, pide.clone()).await.unwrap_err().contains("sin variación no hay prueba"));
    let t = cargar(&r, &csv("y,g", ["1", "2", "3", "1", "2", "3"].iter().enumerate().map(|(i, x)| vec![x.to_string(), (i / 3).to_string()])), &[("y", "numerica")]).await;
    dice(&hacer(&r, t, pide).await.unwrap(), &["tienen la misma media", "con 3 casos no se puede comprobar", "el menor tiene 3 casos"], &["puntos mayor"]);
    // un grupo de una persona no se compara: se dice, y no se cuenta. El orden es 1, 2, 10
    let g = ["1", "1", "1", "10", "10", "10", "2", "2", "2", "11"];
    let t = cargar(&r, &csv("y,g", g.iter().enumerate().map(|(i, g)| vec![format!("{}.5", (i * 7) % 5), g.to_string()])), &[("y", "numerica"), ("g", "nominal")]).await;
    let s = hacer(&r, t, json!({"tipo": "varios_grupos", "roles": {"dependiente": "y", "grupo": "g"}})).await.unwrap();
    assert_eq!((&s["n"], &s["fuera"]), (&json!(9), &json!(1)));
    dice(&s, &["un solo caso, que no se pueden comparar: 11"], &[]);
    assert_eq!(s["tablas"][0]["filas"].as_array().unwrap().iter().map(|f| f[0].as_str().unwrap()).collect::<Vec<_>>(), ["1", "2", "10"]);
    // 52,3 − 50,1 y 62,4 − 60,2 son la misma diferencia. R, con las diferencias redondeadas: W = 5, p = 0,171875
    let (x, y) = ([50.1, 60.2, 45.3, 70.4, 55.5, 61.6, 48.7, 52.8], [52.3, 62.4, 44.2, 73.7, 55.5, 62.7, 49.8, 51.7]);
    let t = cargar(&r, &csv("x,y", x.iter().zip(y).map(|(a, b)| vec![a.to_string(), b.to_string()])), &[]).await;
    let s = hacer(&r, t, json!({"tipo": "pareado", "roles": {"vars": ["x", "y"]}})).await.unwrap();
    for (k, v) in [("W", 5.0), ("p_w", 0.171875), ("gz", 0.5331393969), ("gz_bajo", -0.1559886879), ("gz_alto", 1.191362081)] {
        cerca(k, &s["crudo"][k], v, 1e-6);
    }
}

#[tokio::test(flavor = "multi_thread")]
async fn regresiones_con_escalas_muy_distintas() {
    let (_app, r) = preparar(false).await;
    if !hay_motor(&r).await {
        return;
    }
    // el PIB de un país y una tasa: la misma regresión en billones y en unidades
    let mut a = Azar(3);
    let filas: Vec<[f64; 3]> = (0..60).map(|_| (4.0 + a.normal(), 0.05 + 0.02 * a.normal(), a.normal())).map(|(p, t, e)| [p + 30.0 * t + e, p, t]).collect();
    let tabla = |k: f64| csv("y,pib,tasa,sexo", filas.iter().enumerate().map(|(i, f)| vec![f[0].to_string(), (f[1] * k).to_string(), f[2].to_string(), if i % 2 == 0 { "m" } else { "h" }.into()]));
    let (en, sin) = (cargar(&r, &tabla(1.0), &[]).await, cargar(&r, &tabla(1e14), &[]).await);
    let pide = json!({"tipo": "lineal", "roles": {"dependiente": "y", "vars": ["pib", "tasa", "sexo"]}});
    let (x, y) = (hacer(&r, en, pide.clone()).await.unwrap(), hacer(&r, sin, pide).await.unwrap());
    let n = |s: &Value, i: usize| s["crudo"]["b"][i].as_f64().unwrap();
    assert!((n(&y, 1) * 1e14 / n(&x, 1) - 1.0).abs() < 1e-9 && (n(&y, 2) / n(&x, 2) - 1.0).abs() < 1e-9, "{} {}", x["crudo"], y["crudo"]);
    assert!(!x["lectura"].to_string().contains("unidad más de «sexo"));
    let constante = json!({"tipo": "lineal", "roles": {"dependiente": "k", "vars": ["x"]}});
    let t = cargar(&r, &csv("k,x", (0..20).map(|i| vec!["3".into(), i.to_string()])), &[("k", "numerica")]).await;
    assert!(hacer(&r, t, constante).await.unwrap_err().contains("vale lo mismo en todos los casos"));
    // un 0/1 leído como categorías: se dice qué hacer
    let t = cargar(&r, &csv("trata,m,y", (0..20).map(|i| vec![(i % 2).to_string(), (i * 7 % 13).to_string(), (i * 5 % 11).to_string()])), &[]).await;
    let e = hacer(&r, t, json!({"tipo": "mediacion", "roles": {"independiente": "trata", "mediador": "m", "dependiente": "y"}})).await.unwrap_err();
    assert!(e.contains("cámbiale el tipo a «Numérica»"), "{e}");
}

#[tokio::test(flavor = "multi_thread")]
async fn factores_que_no_se_pueden_comprobar() {
    let (_app, r) = preparar(false).await;
    if !hay_motor(&r).await {
        return;
    }
    let mut a = Azar(11);
    let vars = |n: usize| (0..n).map(|i| format!("i{i}")).collect::<Vec<_>>();
    // seis ítems de un factor
    let t = cargar(&r, &csv(&vars(6).join(","), (0..200).map(|_| { let f = a.normal(); (0..6).map(|_| (3.0 + 0.8 * f + 0.8 * a.normal()).round().clamp(1.0, 5.0).to_string()).collect() })), &[]).await;
    let un_factor = |s: &Value| s["supuestos"].as_array().unwrap().iter().find(|x| x["que"] == "Un solo factor").unwrap()["bien"].clone();
    let s = hacer(&r, t, json!({"tipo": "fiabilidad", "roles": {"vars": vars(6)}})).await.unwrap();
    assert_eq!(un_factor(&s), true);
    let s = hacer(&r, t, json!({"tipo": "fiabilidad", "roles": {"vars": vars(3)}})).await.unwrap();
    assert_eq!(un_factor(&s), false, "con 3 ítems el modelo tiene 0 grados de libertad");
    dice(&s, &["con 3 ítems un factor siempre encaja"], &["RMSEA = 0,000"]);
    let e = hacer(&r, t, json!({"tipo": "fiabilidad", "roles": {"vars": vars(6)}, "opciones": {"invertidos": ["i3"], "minimo": 1, "maximo": 4}})).await.unwrap_err();
    assert!(e.contains("se invierten mal"), "{e}");
    // ocho ítems sin nada en común
    let t = cargar(&r, &csv(&vars(8).join(","), (0..150).map(|_| (0..8).map(|_| format!("{:.3}", a.normal())).collect())), &[]).await;
    let s = hacer(&r, t, json!({"tipo": "exploratorio", "roles": {"vars": vars(8)}})).await.unwrap();
    assert_eq!(s["crudo"]["sugeridos"], 0);
    dice(&s, &["no encuentra ningún factor", "no se debe interpretar"], &[]);
    let s = hacer(&r, t, json!({"tipo": "fiabilidad", "roles": {"vars": vars(8)}})).await.unwrap();
    assert_eq!(un_factor(&s), false);
}

/// Con 1 grado de libertad y ji cuadrado de 2,3 a 2,7, el intervalo del RMSEA se quedaba sin sitio donde buscar.
#[tokio::test(flavor = "multi_thread")]
async fn confirmatorio_con_un_grado_de_libertad() {
    let (_app, r) = preparar(false).await;
    if !hay_motor(&r).await {
        return;
    }
    let (mut a, mut en_el_hueco) = (Azar(5), 0);
    for _ in 0..40 {
        let t = cargar(&r, &csv("a1,a2,b1,b2", (0..200).map(|_| { let (f, e) = (a.normal(), a.normal()); let g = 0.6 * f + 0.8 * e; [f, f, g, g].iter().map(|x| format!("{:.3}", 0.8 * x + 0.6 * a.normal())).collect() })), &[]).await;
        let s = hacer(&r, t, json!({"tipo": "confirmatorio", "opciones": {"modelo": [{"nombre": "A", "items": ["a1", "a2"]}, {"nombre": "B", "items": ["b1", "b2"]}]}})).await.unwrap_or_else(|e| panic!("{e}"));
        let chi = s["crudo"]["chi"].as_f64().unwrap();
        if (2.31..2.70).contains(&chi) {
            // el límite de arriba del intervalo del 90 % cumple P(χ²(1, λ) ≤ ji cuadrado) = 0,05, con λ = n·gl·RMSEA²
            let l = 200.0 * s["crudo"]["rmsea_ic"][1].as_f64().unwrap().powi(2);
            let phi = |z: f64| 0.5 * (1.0 + (1.0 - (-2.0 * z * z / std::f64::consts::PI).exp()).sqrt() * z.signum());
            assert!((phi(chi.sqrt() - l.sqrt()) - phi(-chi.sqrt() - l.sqrt()) - 0.05).abs() < 0.004, "{chi} {l}");
            en_el_hueco += 1;
        }
    }
    assert!(en_el_hueco > 0, "ninguna muestra cayó en el hueco");
}

#[tokio::test(flavor = "multi_thread")]
async fn los_miles_no_se_leen_como_decimales() {
    let (_app, r) = preparar(false).await;
    let ficha = async |csv: &str| {
        let x = subir(&r, "/api/datos", &[("d.csv", csv)]).await.json();
        let f = pedir(&r, "GET", &format!("/api/datos/{}", x["id"]), None, None).await.json();
        (x["miles"].clone(), f["variables"][1].clone())
    };
    // la media de los nueve ingresos, a mano: 27 949 / 9
    for t in ["id;ingreso\n1;1.200\n2;2.350\n3;980\n4;12.400\n5;3.100\n6;870\n7;1.050\n8;4.000\n9;1.999\n", "id,ingreso\n1,\"1,200\"\n2,\"2,350\"\n3,980\n4,\"12,400\"\n5,\"3,100\"\n6,870\n7,\"1,050\"\n8,\"4,000\"\n9,\"1,999\"\n"] {
        let (miles, v) = ficha(t).await;
        assert_eq!(miles, json!(["ingreso"]), "{t}");
        cerca("media", &v["media"], 27_949.0 / 9.0, 1e-9);
    }
    let (miles, v) = ficha("id;ingreso\n1;1.200,50\n2;980,25\n3;12.400,10\n").await;
    assert_eq!((&miles, &v["maximo"]), (&json!(["ingreso"]), &json!(12400.1)));
    // decimales de verdad: se quedan; y si no se puede saber, se pregunta
    let (miles, v) = ficha("id;t\n1;1.2\n2;0.345\n3;980\n").await;
    assert_eq!((&miles, &v["miles"], &v["minimo"]), (&json!([]), &json!(false), &json!(0.345)));
    let (miles, v) = ficha("id;t\n1;1.200\n2;2.350\n3;4.100\n").await;
    assert_eq!((&miles, &v["miles"], &v["minimo"]), (&json!([]), &json!(true), &json!(1.2)));
}

/// 9 = «no contesta» en una escala de 1 a 7, y ninguna alarma en una de 0 a 10.
#[tokio::test(flavor = "multi_thread")]
async fn el_nueve_de_no_contesta() {
    let (_app, r) = preparar(false).await;
    if !hay_motor(&r).await {
        return;
    }
    let t = cargar(&r, &csv("siete,diez", (0..70).map(|i| vec![if i > 67 { 9 } else { i % 7 + 1 }.to_string(), (i % 10).to_string()])), &[]).await;
    dice(&hacer(&r, t, json!({"tipo": "describir", "roles": {"vars": ["siete", "diez"]}})).await.unwrap(), &["Mira «siete»: 2 casos tienen el valor 9, y los demás van de 1 a 7"], &["Mira «diez»"]);
}
