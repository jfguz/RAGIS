//! Los modelos con factores (ecuaciones estructurales e invarianza) cuando los datos no acompañan: sin identificar, con copias, con
//! soluciones imposibles, con grupos de ocho personas y con casi la mitad de los datos perdidos. Sus números frente a lavaan están
//! en `guiones_r.rs`. Sin un Python con numpy, scipy, pandas y statsmodels, el cálculo se salta y lo dice.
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

/// Dos factores (a, b, c y d, e, h) que van juntos, y lo que cada prueba necesita además.
fn tabla(n: usize, semilla: u64) -> String {
    let mut z = Azar(semilla);
    csv(
        "a,b,c,d,e,h,y,cte,suma,grande,chica,negativa,g,ocho",
        (0..n).map(|i| {
            let f = z.normal();
            let k = 0.5 * f + 0.9 * z.normal();
            let mut de = |x: f64| x + 0.8 * z.normal();
            let v = [de(f), de(0.8 * f), de(0.9 * f), de(k), de(0.7 * k), de(k), de(0.4 * f + 0.4 * k)];
            let mas = [5.0, v[0] + v[1], v[0] * 1e6, v[1] * 1e-5, v[1] + v[2] + 0.05 * de(0.0)];
            let mut fila: Vec<String> = v.iter().chain(&mas).map(f64::to_string).collect();
            fila.push(if i % 2 == 0 { "uno" } else { "dos" }.into());
            fila.push(if i % (n / 8).max(1) == 0 && i / (n / 8).max(1) < 8 { "pocos" } else { "resto" }.into());
            fila
        }),
    )
}

fn ecuaciones(modelo: &str, mas: Value) -> Value {
    let mut o = json!({"ecuaciones": modelo, "remuestras": "0"});
    o.as_object_mut().unwrap().extend(mas.as_object().unwrap().clone());
    json!({"tipo": "ecuaciones", "opciones": o})
}

#[tokio::test(flavor = "multi_thread")]
async fn ecuaciones_que_no_se_pueden_calcular_lo_dicen() {
    let (_app, r) = preparar(false).await;
    if !hay_motor(&r).await {
        return;
    }
    let t = cargar(&r, &tabla(160, 5), &[]).await;
    for (modelo, aviso) in [
        ("F =~ a + b\nG =~ NA*d + e\ny ~ F + G", "no está identificado"),
        ("F =~ a + b + c\na ~ F", "no está identificado"),
        ("F =~ a + b + cte\ny ~ F", "«cte» vale lo mismo en todos los casos"),
        ("F =~ a + b + c\ny ~ F + suma", "Una es copia, suma o resta"),
        ("F =~ a + b + nada", "«nada» no está en la tabla"),
        ("y =~ a + b + c", "«y» ya es una variable de la tabla"),
        ("F =~ a + b + c\ny ~ F + g", "numérica"),
        ("y ~ a\nind := b1*2", "ninguna flecha lleva la etiqueta «b1»"),
        ("y ~ system(1)", "Línea 1"),
        ("", "Escribe al menos un factor"),
    ] {
        let e = hacer(&r, t, ecuaciones(modelo, json!({}))).await.expect_err(modelo);
        assert!(e.contains(aviso), "{modelo}: {e}");
    }
    let m = "F =~ a + b + c\nG =~ d + e + h\ny ~ F + G";
    let e = hacer(&r, cargar(&r, &tabla(7, 5), &[]).await, ecuaciones(m, json!({}))).await.expect_err("siete personas y siete variables");
    assert!(e.contains("más"), "{e}");
    match hacer(&r, cargar(&r, &tabla(8, 5), &[]).await, ecuaciones(m, json!({}))).await {
        Ok(s) => dice(&s, &["8 casos"], &[]),
        Err(e) => assert!(e.contains("no llegó a una solución"), "{e}"),
    }
}

#[tokio::test(flavor = "multi_thread")]
async fn ecuaciones_con_datos_dificiles() {
    let (_app, r) = preparar(false).await;
    if !hay_motor(&r).await {
        return;
    }
    let t = cargar(&r, &tabla(200, 5), &[]).await;
    let m = "F =~ a + b + c\nG =~ d + e + h\nG ~ p*F\ny ~ q*G + F\nind := p*q";
    let s = hacer(&r, t, ecuaciones(m, json!({"remuestras": "1000"}))).await.unwrap();
    dice(&s, &["no los datos", "remuestra"], &["«ind» no"]);
    let c = &s["crudo"];
    assert_eq!((&c["vale"], &c["indices"]["gl"]), (&json!(true), &json!(12)));
    let (ind, camino) = (c["efectos"].as_array().unwrap().iter().find(|e| e[0] == "ind").unwrap(), &c["efectos"][0]);
    cerca("lo definido y el recorrido son lo mismo", &ind[1], camino[1].as_f64().unwrap(), 1e-9);
    cerca("p·q", &ind[1], c["filas"][6][3].as_f64().unwrap() * c["filas"][7][3].as_f64().unwrap(), 1e-9);
    assert!(ind[3].as_f64() < ind[1].as_f64() && ind[1].as_f64() < ind[4].as_f64(), "{ind}");
    // con una variable en millones y otra en cienmilésimas, el ajuste es el mismo
    let x = hacer(&r, t, ecuaciones(&m.replace("a + b", "grande + chica"), json!({}))).await.unwrap();
    for k in ["chi", "chi_c", "cfi", "rmsea_r", "srmr"] {
        cerca(k, &x["crudo"]["indices"][k], c["indices"][k].as_f64().unwrap(), 1e-6);
    }
    // «negativa» es casi la suma de otras dos: su varianza de error sale por debajo de cero
    let s = hacer(&r, t, ecuaciones("F =~ negativa + b + c", json!({}))).await.unwrap();
    assert_eq!(s["crudo"]["vale"], json!(false));
    dice(&s, &["caso Heywood", "no se interpretan"], &["van en la misma dirección"]);
}

#[tokio::test(flavor = "multi_thread")]
async fn ecuaciones_con_la_mitad_de_los_datos_perdidos() {
    let (_app, r) = preparar(false).await;
    if !hay_motor(&r).await {
        return;
    }
    // dos de cada cinco casillas de los ítems, vacías
    let mut z = Azar(9);
    let entera = tabla(400, 5);
    let rota = entera.lines().enumerate().fold(String::new(), |s, (i, l)| s + &l.split(',').enumerate().map(|(j, x)| if i > 0 && j < 6 && z.uno() < 0.4 { "" } else { x }).collect::<Vec<_>>().join(",") + "\n");
    let (t, u) = (cargar(&r, &entera, &[]).await, cargar(&r, &rota, &[]).await);
    let m = "F =~ a + b + c\nG =~ d + e + h\nG ~ F";
    let todo = hacer(&r, t, ecuaciones(m, json!({}))).await.unwrap();
    let s = hacer(&r, u, ecuaciones(m, json!({"faltan": "fiml"}))).await.unwrap();
    dice(&s, &["no se puede comprobar"], &[]);
    assert!(s["crudo"]["n"].as_i64().unwrap() > 390, "se usan todas las personas con algún dato");
    let (b, ee) = (todo["crudo"]["filas"][6][3].as_f64().unwrap(), s["crudo"]["filas"][6][4].as_f64().unwrap());
    cerca("la relación entre los factores se recupera", &s["crudo"]["filas"][6][3], b, 2.0 * ee);
    assert!(ee > todo["crudo"]["filas"][6][4].as_f64().unwrap(), "con menos datos, más error");
}

#[tokio::test(flavor = "multi_thread")]
async fn invarianza_entre_grupos() {
    let (_app, r) = preparar(false).await;
    if !hay_motor(&r).await {
        return;
    }
    let base = tabla(400, 5);
    // en «dos», el ítem b sale más alto para quien está igual en el factor
    let movida = base.lines().enumerate().fold(String::new(), |s, (i, l)| {
        let mut v: Vec<String> = l.split(',').map(String::from).collect();
        if i > 0 && v[12] == "dos" {
            v[1] = (v[1].parse::<f64>().unwrap() + 0.9).to_string();
        }
        s + &v.join(",") + "\n"
    });
    let (t, u) = (cargar(&r, &base, &[]).await, cargar(&r, &movida, &[]).await);
    let pedido = |g: &str, parcial: Value| json!({"tipo": "invarianza", "roles": {"grupo": g}, "opciones": {"modelo": [{"nombre": "F", "items": ["a", "b", "c"]}, {"nombre": "G", "items": ["d", "e", "h"]}], "parcial": parcial}});
    let s = hacer(&r, t, pedido("g", json!({}))).await.unwrap();
    assert_eq!(s["crudo"]["llega"], json!(3), "{}", s["apa"]);
    dice(&s, &["estricta"], &["parcial"]);
    let s = hacer(&r, u, pedido("g", json!({}))).await.unwrap();
    assert_eq!(s["crudo"]["llega"], json!(1), "{}", s["apa"]);
    // dice qué ítem cambia, pero no lo libera por su cuenta
    dice(&s, &["pero no sus medias"], &["porque lo pediste"]);
    assert_eq!(s["crudo"]["items"][0][0], json!("b"));
    let s = hacer(&r, u, pedido("g", json!({"interceptos": ["b"]}))).await.unwrap();
    assert_eq!(s["crudo"]["llega"], json!(3), "{}", s["apa"]);
    dice(&s, &["(parcial)", "porque lo pediste"], &[]);
    // ocho personas en un grupo: o no llega a una solución, o avisa de que son pocas
    match hacer(&r, t, pedido("ocho", json!({}))).await {
        Ok(s) => dice(&s, &["«pocos», tiene 8"], &[]),
        Err(e) => assert!(e.contains("pocos") && e.contains("n = 8"), "{e}"),
    }
    let e = hacer(&r, cargar(&r, &tabla(40, 5), &[]).await, pedido("ocho", json!({}))).await.err().unwrap_or_default();
    assert!(!e.contains("Traceback") && !e.contains("El cálculo falló"), "{e}");
}

/// Seis aulas desiguales: los errores de siempre cuentan a cada persona como si fuera suelta.
#[tokio::test(flavor = "multi_thread")]
async fn errores_por_grupos_con_pocos_grupos() {
    let (_app, r) = preparar(false).await;
    if !hay_motor(&r).await {
        return;
    }
    let mut z = Azar(3);
    let (de_aula, u): (Vec<usize>, Vec<f64>) = ([4, 30, 12, 9, 25, 40].iter().enumerate().flat_map(|(k, n)| vec![k; *n]).collect(), (0..6).map(|_| 0.8 * z.normal()).collect());
    let filas = de_aula.iter().enumerate().map(|(i, k)| {
        let x = z.normal();
        let trata = (k % 2) as f64;
        vec![(1.0 + 0.4 * x + u[*k] + z.normal()).to_string(), x.to_string(), trata.to_string(), format!("aula {k}"), format!("persona {i}"), if *k < 3 { "p" } else { "q" }.into(), if i % 7 == 0 { String::new() } else { x.to_string() }]
    });
    let t = cargar(&r, &csv("y,x,trata,aula,cada,dos,rota", filas), &[("trata", "numerica"), ("cada", "nominal")]).await;
    let pide = |vars: Value, juntos: &str, mas: Value| {
        let mut o = json!({"errores": "cr2", "conjunto": juntos});
        o.as_object_mut().unwrap().extend(mas.as_object().unwrap().clone());
        json!({"tipo": "lineal", "roles": {"dependiente": "y", "vars": vars}, "opciones": o})
    };
    let s = hacer(&r, t, pide(json!(["x", "trata"]), "aula", json!({}))).await.unwrap();
    let suelto = hacer(&r, t, json!({"tipo": "lineal", "roles": {"dependiente": "y", "vars": ["x", "trata"]}})).await.unwrap();
    // lo que cambia de un aula a otra tiene, como mucho, tantos grados de libertad como aulas menos dos
    assert!(s["crudo"]["gl"][2].as_f64().unwrap() < 4.0, "{}", s["crudo"]["gl"]);
    assert!(s["crudo"]["et_robusto"][2].as_f64() > suelto["crudo"]["et_robusto"][2].as_f64());
    dice(&s, &["6 grupos, de 4 a 40 personas", "su p no es de fiar", "CR2, 6 grupos"], &["HC3"]);
    // las propias aulas como predictor: su error no existe, y se dice en vez de dar un cero
    let s = hacer(&r, t, pide(json!(["x", "aula"]), "aula", json!({}))).await.unwrap();
    assert!(s["crudo"]["et_robusto"][1].is_number() && s["crudo"]["et_robusto"][2].is_null());
    dice(&s, &["solo distinguen unos grupos de otros"], &[]);
    for (vars, juntos, aviso) in [(json!(["x"]), "cada", "varias personas en alguno"), (json!(["x"]), "dos", "al menos 3 grupos"), (json!(["aula"]), "aula", "no queda con qué estimar"), (json!(["x"]), "", "Elige una variable"), (json!(["x"]), "otra", "otra")] {
        let e = hacer(&r, t, pide(vars, juntos, json!({}))).await.expect_err(aviso);
        assert!(e.contains(aviso), "{aviso}: {e}");
    }
    // y junto con la imputación, que avisa de que no mira los grupos
    let s = hacer(&r, t, pide(json!(["rota", "trata"]), "aula", json!({"faltan": "imputar"}))).await.unwrap();
    dice(&s, &["rellena sin mirar «aula»", "CR2, 6 grupos"], &["NaN"]);
    assert!(s["crudo"]["gl"][2].as_f64().unwrap() < 5.0, "{}", s["crudo"]["gl"]);
}
