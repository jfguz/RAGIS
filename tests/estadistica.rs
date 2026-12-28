//! Los análisis, por la API y con Python de verdad, frente a resultados publicados: ejemplos de R (sleep, PlantGrowth,
//! mtcars, attitude, ability.cov), de lavaan (Holzinger y Swineford, 1939), del NIST (Longley) y de G*Power.
//! Sin un Python con numpy, scipy, pandas y statsmodels (o `RAGIS_PYTHON`), la parte del cálculo se salta y lo dice.
mod comun;
use axum::Router;
use comun::{pedir, preparar, subir};
use serde_json::{json, Value};

async fn cargar(r: &Router, nombre: &str, csv: &str) -> i64 {
    let x = subir(r, "/api/datos", &[(nombre, csv)]).await;
    assert_eq!(x.estado, 200, "{}", x.texto);
    x.json()["id"].as_i64().unwrap()
}

async fn hacer(r: &Router, t: i64, pedido: Value) -> Value {
    let x = pedir(r, "POST", &format!("/api/datos/{t}/analisis"), Some(json!({"pedido": pedido, "idioma": "es"})), None).await;
    assert_eq!(x.estado, 200, "{pedido}: {}", x.texto);
    let id = x.json()["id"].as_i64().unwrap();
    let mut h = pedir(r, "GET", &format!("/api/datos/analisis/{id}"), None, None).await.json();
    h["numero"] = json!(id);
    h
}

fn cerca(que: &str, hallado: &Value, esperado: f64, margen: f64) {
    let x = hallado.as_f64().unwrap_or(f64::NAN);
    assert!((x - esperado).abs() <= margen, "{que}: sale {x} y debía salir {esperado}");
}

fn columnas(nombres: &str, cs: &[&[f64]]) -> String {
    let filas: Vec<String> = (0..cs[0].len()).map(|i| cs.iter().map(|c| c[i].to_string()).collect::<Vec<_>>().join(",")).collect();
    format!("{nombres}\n{}\n", filas.join("\n"))
}

const SUENO: [[f64; 10]; 2] = [[0.7, -1.6, -0.2, -1.2, -0.1, 3.4, 3.7, 0.8, 0.0, 2.0], [1.9, 0.8, 1.1, 0.1, -0.1, 4.4, 5.5, 1.6, 4.6, 3.4]];
const PLANTAS: [f64; 30] = [
    4.17, 5.58, 5.18, 6.11, 4.50, 4.61, 5.17, 4.53, 5.33, 5.14, 4.81, 4.17, 4.41, 3.59, 5.87, 3.83, 6.03, 4.89, 4.32, 4.69, 6.31, 5.12, 5.54, 5.50, 5.37, 5.29, 4.92, 6.15, 5.80, 5.26,
];
const MPG: [f64; 32] = [
    21.0, 21.0, 22.8, 21.4, 18.7, 18.1, 14.3, 24.4, 22.8, 19.2, 17.8, 16.4, 17.3, 15.2, 10.4, 10.4, 14.7, 32.4, 30.4, 33.9, 21.5, 15.5, 15.2, 13.3, 19.2, 27.3, 26.0, 30.4, 15.8, 19.7, 15.0, 21.4,
];
const PESO: [f64; 32] = [
    2.62, 2.875, 2.32, 3.215, 3.44, 3.46, 3.57, 3.19, 3.15, 3.44, 3.44, 4.07, 3.73, 3.78, 5.25, 5.424, 5.345, 2.2, 1.615, 1.835, 2.465, 3.52, 3.435, 3.84, 3.845, 1.935, 2.14, 1.513, 3.17, 2.77, 3.57, 2.78,
];
const LONGLEY: &str = "y,x1,x2,x3,x4,x5,x6
60323,83,234289,2356,1590,107608,1947
61122,88.5,259426,2325,1456,108632,1948
60171,88.2,258054,3682,1616,109773,1949
61187,89.5,284599,3351,1650,110929,1950
63221,96.2,328975,2099,3099,112075,1951
63639,98.1,346999,1932,3594,113270,1952
64989,99,365385,1870,3547,115094,1953
63761,100,363112,3578,3350,116219,1954
66019,101.2,397469,2904,3048,117388,1955
67857,104.6,419180,2822,2857,118734,1956
68169,108.4,442769,2936,2798,120445,1957
66513,110.8,444546,4681,2637,121950,1958
68655,112.6,482704,3813,2552,123366,1959
69564,114.2,502601,3931,2514,125368,1960
69331,115.7,518173,4806,2572,127852,1961
70551,116.9,554894,4007,2827,130081,1962
";
const ACTITUD: &str = "rating,complaints,privileges,learning,raises,critical,advance
43,51,30,39,61,92,45\n63,64,51,54,63,73,47\n71,70,68,69,76,86,48\n61,63,45,47,54,84,35\n81,78,56,66,71,83,47\n43,55,49,44,54,49,34\n58,67,42,56,66,68,35\n71,75,50,55,70,66,41\n72,82,72,67,71,83,31\n67,61,45,47,62,80,41
64,53,53,58,58,67,34\n67,60,47,39,59,74,41\n69,62,57,42,55,63,25\n68,83,83,45,59,77,35\n77,77,54,72,79,77,46\n81,90,50,72,60,54,36\n74,85,64,69,79,79,63\n65,60,65,75,55,80,60\n65,70,46,57,75,85,46\n50,58,68,54,64,78,52
50,40,33,34,43,64,33\n64,61,52,62,66,80,41\n53,66,52,50,63,80,37\n40,37,42,58,50,57,49\n63,54,42,48,66,75,33\n66,77,66,63,88,76,72\n78,75,58,74,80,78,49\n48,57,44,45,51,83,38\n85,85,71,71,77,74,55\n82,82,39,59,64,78,39
";

#[tokio::test(flavor = "multi_thread")]
async fn los_analisis_dan_lo_publicado() {
    let (app, r) = preparar(false).await;
    let m = pedir(&r, "GET", "/api/datos/motor", None, None).await.json();
    if !m["ruta"].is_string() {
        eprintln!("OMITIDA: no hay un Python con los paquetes de cálculo.");
        return;
    }
    let grupo: Vec<f64> = (0..20).map(|i| f64::from(i / 10 + 1)).collect();
    let sueno = cargar(&r, "sueno.csv", &columnas("horas,grupo", &[&SUENO.concat(), &grupo])).await;
    let par = cargar(&r, "par.csv", &columnas("a,b", &[&SUENO[0], &SUENO[1]])).await;
    let trata: Vec<f64> = (0..30).map(|i| f64::from(i / 10 + 1)).collect();
    let plantas = cargar(&r, "plantas.csv", &columnas("peso,trata", &[&PLANTAS, &trata])).await;
    let manual: Vec<f64> = (0..32).map(|i| f64::from(u8::from(i < 3 || (17..20).contains(&i) || i > 24))).collect();
    let autos = cargar(&r, "autos.csv", &columnas("mpg,wt,am", &[&MPG, &PESO, &manual])).await;
    let longley = cargar(&r, "longley.csv", LONGLEY).await;
    let actitud = cargar(&r, "actitud.csv", ACTITUD).await;
    let hs = cargar(&r, "hs.csv", include_str!("datos/holzinger.csv")).await;
    let ability = cargar(&r, "ability.csv", include_str!("datos/ability.csv")).await;

    // R: t.test(extra ~ group, sleep)
    let h = hacer(&r, sueno, json!({"tipo": "dos_grupos", "roles": {"dependiente": "horas", "grupo": "grupo"}})).await;
    let c = &h["salida"]["crudo"];
    cerca("t", &c["t"], -1.8608, 1e-4);
    cerca("gl", &c["gl"], 17.776, 1e-3);
    cerca("p", &c["p"], 0.07939, 1e-5);
    cerca("ic", &c["bajo"], -3.3654832, 1e-6);
    let numero = h["numero"].as_i64().unwrap();
    // R: t.test(…, paired = TRUE)
    let h = hacer(&r, par, json!({"tipo": "pareado", "roles": {"vars": ["a", "b"]}})).await;
    cerca("t pareada", &h["salida"]["crudo"]["t"], 4.0621, 1e-4);
    cerca("p pareada", &h["salida"]["crudo"]["p"], 0.002833, 1e-6);
    // R: PlantGrowth
    let h = hacer(&r, plantas, json!({"tipo": "varios_grupos", "roles": {"dependiente": "peso", "grupo": "trata"}})).await;
    let c = &h["salida"]["crudo"];
    cerca("F", &c["F"], 4.846, 1e-3);
    cerca("F de Welch", &c["Fw"], 5.181, 1e-3);
    cerca("p de Welch", &c["pw"], 0.01739, 1e-5);
    cerca("H", &c["H"], 7.9882, 1e-4);
    // R: effectsize::omega_squared(aov(…)) y, con la F de Welch, gl1 (F − 1) / (gl1 (F − 1) + N)
    cerca("ω² clásica", &c["omega2"], 0.2041, 1e-4);
    cerca("ω² de Welch", &c["omega2_welch"], 2.0 * 4.181 / (2.0 * 4.181 + 30.0), 1e-4);
    assert!(h["salida"]["apa"].as_str().unwrap().ends_with("ω² = 0,22."), "{}", h["salida"]["apa"]);
    // R: cor.test(mpg, wt) y glm(am ~ wt)
    for (metodo, r_) in [("pearson", -0.8676594), ("spearman", -0.886422)] {
        let h = hacer(&r, autos, json!({"tipo": "correlaciones", "roles": {"vars": ["mpg", "wt"]}, "opciones": {"metodo": metodo}})).await;
        cerca(metodo, &h["salida"]["crudo"]["pares"][0][2], r_, 1e-6);
    }
    let h = hacer(&r, autos, json!({"tipo": "logistica", "roles": {"dependiente": "am", "vars": ["wt"]}})).await;
    cerca("b de la logística", &h["salida"]["crudo"]["b"][1], -4.024, 1e-3);
    cerca("ET de la logística", &h["salida"]["crudo"]["et"][1], 1.436, 1e-3);
    // NIST: Longley
    let h = hacer(&r, longley, json!({"tipo": "lineal", "roles": {"dependiente": "y", "vars": ["x1", "x2", "x3", "x4", "x5", "x6"]}, "opciones": {"errores": "clasico"}})).await;
    let c = &h["salida"]["crudo"];
    for (i, (b, m)) in [(-3482258.63459582, 1.0), (15.0618722713733, 1e-4), (-0.0358191792925910, 1e-6), (-2.02022980381683, 1e-5), (-1.03322686717359, 1e-5), (-0.0511041056535807, 1e-6), (1829.15146461355, 1e-3)].iter().enumerate() {
        cerca("Longley", &c["b"][i], *b, *m);
    }
    cerca("R² de Longley", &c["R2"], 0.995479004577296, 1e-9);
    // R: psych::alpha(attitude)
    let h = hacer(&r, actitud, json!({"tipo": "fiabilidad", "roles": {"vars": ["rating", "complaints", "privileges", "learning", "raises", "critical", "advance"]}})).await;
    cerca("alfa", &h["salida"]["crudo"]["alfa"], 0.8431428, 1e-6);
    // lavaan: el ejemplo de cfa()
    let f = |n: &str, d: usize| json!({"nombre": n, "items": (d..d + 3).map(|i| format!("x{i}")).collect::<Vec<_>>()});
    let h = hacer(&r, hs, json!({"tipo": "confirmatorio", "opciones": {"modelo": [f("visual", 1), f("textual", 4), f("speed", 7)]}})).await;
    let c = &h["salida"]["crudo"];
    cerca("χ²", &c["chi"], 85.306, 0.15);
    for (k, x) in [("cfi", 0.931), ("tli", 0.896), ("rmsea", 0.092)] {
        cerca(k, &c[k], x, 1e-3);
    }
    cerca("srmr", &c["srmr"], 0.065, 1.5e-3);
    let distingue = |h: &Value| h["salida"]["supuestos"].as_array().unwrap().iter().find(|s| s["que"] == "Los factores se distinguen entre sí").unwrap()["bien"].clone();
    assert_eq!(distingue(&h), true);
    for (i, x) in [0.772, 0.424, 0.581, 0.852, 0.855, 0.838, 0.570, 0.723, 0.665].iter().enumerate() {
        cerca("carga", &c["cargas"][i], *x, 1.5e-3);
    }
    for (i, x) in [0.055, 0.060, 0.055, 0.023, 0.022, 0.023, 0.053, 0.051, 0.051].iter().enumerate() {
        cerca("ET de la carga", &c["ee"][i], *x, 1.5e-3);
    }
    // R: factanal(factors = 2, covmat = ability.cov)
    let h = hacer(&r, ability, json!({"tipo": "exploratorio", "roles": {"vars": ["general", "picture", "blocks", "maze", "reading", "vocab"]}, "opciones": {"factores": "2", "rotacion": "varimax"}})).await;
    for (i, u) in [0.455, 0.589, 0.218, 0.769, 0.052, 0.334].iter().enumerate() {
        cerca("unicidad", &json!(1.0 - h["salida"]["crudo"]["comunalidad"][i].as_f64().unwrap()), *u, 1e-3);
    }
    cerca("χ² del exploratorio", &h["salida"]["crudo"]["chi"], 6.11, 0.01);
    // el efecto total es la suma del directo y el indirecto
    let h = hacer(&r, hs, json!({"tipo": "mediacion", "roles": {"independiente": "x1", "mediador": "x4", "dependiente": "x9", "vars": ["x7"]}, "opciones": {"remuestras": "1000"}})).await;
    let c = &h["salida"]["crudo"];
    cerca("total", &c["c"], c["directo"].as_f64().unwrap() + c["indirecto"].as_f64().unwrap(), 1e-9);
    // G*Power 3.1
    for (para, e, n) in [("dos_grupos", "0.5", 128), ("pareado", "0.5", 34), ("varios_grupos", "0.25", 159), ("regresion", "0.15", 77)] {
        let h = hacer(&r, 0, json!({"tipo": "potencia", "opciones": {"para": para, "efecto": e}})).await;
        assert_eq!(h["salida"]["n"], n, "{para}");
    }
    // nada de lo que se calculó se queda en la carpeta de trabajo
    assert_eq!(std::fs::read_dir(app.datos.join("calculo")).unwrap().count(), 0);

    // un aviso del guion llega entero a la persona
    let x = pedir(&r, "POST", &format!("/api/datos/{plantas}/analisis"), Some(json!({"pedido": {"tipo": "dos_grupos", "roles": {"dependiente": "peso", "grupo": "trata"}}})), None).await;
    assert!(x.estado == 400 && x.texto.contains("tiene 3 grupos y aquí hacen falta 2"), "{}", x.texto);

    // el informe, el guion con sus datos, la nota, y el aviso de que los datos ya no son los mismos
    for f in ["docx", "odt", "md", "tex", "guion"] {
        assert_eq!(pedir(&r, "GET", &format!("/api/datos/analisis/{numero}/exportar?formato={f}"), None, None).await.estado, 200, "{f}");
    }
    let md = pedir(&r, "GET", &format!("/api/datos/analisis/{numero}/exportar?formato=md"), None, None).await.texto;
    assert!(md.contains("t(17,8) = -1,86, p = 0,079") && md.contains("Huella SHA-256") && md.contains("scipy"), "{md}");
    assert_eq!(pedir(&r, "GET", &format!("/api/datos/analisis/{numero}"), None, None).await.json()["datos_cambiados"], false);
    let x = pedir(&r, "POST", &format!("/api/datos/{sueno}/variables"), Some(json!({"nombre": "mucho", "receta": {"como": "grupos", "de": ["horas"], "cortes": [2]}})), None).await;
    assert_eq!(x.estado, 200, "{}", x.texto);
    assert_eq!(pedir(&r, "GET", &format!("/api/datos/analisis/{numero}"), None, None).await.json()["datos_cambiados"], true);
    assert_eq!(pedir(&r, "GET", &format!("/api/datos/{sueno}/analisis"), None, None).await.json()["analisis"].as_array().unwrap().len(), 1);
    assert_eq!(pedir(&r, "DELETE", &format!("/api/datos/{sueno}"), None, None).await.estado, 200);
    assert_eq!(pedir(&r, "GET", &format!("/api/datos/analisis/{numero}"), None, None).await.estado, 404);
}

#[tokio::test(flavor = "multi_thread")]
async fn entrevistas_y_encuesta_juntas() {
    let (app, r) = preparar(false).await;
    let t = cargar(&r, "encuesta.csv", "id,sexo,sentido\n1,M,30\n2,H,12\n3,M,28\n4,H,15\n5,M,20\n").await;
    // cinco entrevistas: las tres primeras, codificadas; la cuarta aún no, y la última no es de nadie de la encuesta
    app.bd(|c| {
        for (i, n) in ["Entrevista 01", "E2 - parque", "P-003", "P-004", "Diario de campo"].iter().enumerate() {
            c.execute("INSERT INTO documentos(titulo,tipo,propio,creado,modificado) VALUES(?1,'texto',1,0,0)", [n])?;
            let d = c.last_insert_rowid();
            if i < 3 {
                c.execute("INSERT INTO recortes(doc_id,texto,creado) VALUES(?1,?2,0)", (d, format!("lo que dijo {i}")))?;
            }
        }
        let k = rust_ragis::codigos::guardar(c, None, &rust_ragis::codigos::Ficha { nombre: "Familia".into(), ..Default::default() })?;
        let otro = rust_ragis::codigos::guardar(c, None, &rust_ragis::codigos::Ficha { nombre: "Trabajo".into(), ..Default::default() })?;
        c.execute("INSERT INTO recorte_codigos(recorte_id,codigo_id) SELECT id, CASE WHEN texto='lo que dijo 2' THEN ?2 ELSE ?1 END FROM recortes", [k, otro])?;
        Ok(())
    })
    .await
    .map_err(|e| e.1)
    .unwrap();
    let u = format!("/api/datos/{t}");
    assert_eq!(pedir(&r, "GET", &format!("{u}/conjunta?por=sexo"), None, None).await.estado, 400, "sin decir qué caso es cada una");
    assert_eq!(pedir(&r, "PUT", &format!("{u}/casos"), Some(json!({"variable": "sexo"})), None).await.estado, 400);
    let f = pedir(&r, "PUT", &format!("{u}/casos"), Some(json!({"variable": "id"})), None).await.json();
    assert_eq!(f["casos"]["de"].as_object().unwrap().values().map(|x| x.as_str().unwrap()).collect::<Vec<_>>(), ["1", "2", "3", "4"]);
    let j = pedir(&r, "GET", &format!("{u}/conjunta?por=sexo"), None, None).await.json();
    assert_eq!((&j["documentos"], &j["sin_caso"], j["grupos"].as_array().unwrap().len()), (&json!(3), &json!(1), 2));
    // la que no se ha codificado no dice que el código falte: no está en «de», ni pasa a la encuesta como un 0
    assert_eq!(j["sin_codificar"], 1);
    let g = &j["codigos"][0]["grupos"];
    assert_eq!((&g[0]["documentos"], &g[0]["de"], &g[1]["documentos"], &g[1]["de"]), (&json!(1), &json!(1), &json!(1), &json!(2)));
    let j = pedir(&r, "GET", &format!("{u}/conjunta?por=sentido"), None, None).await.json();
    assert_eq!((&j["numerica"], &j["codigos"][0]["con"]["media"], &j["codigos"][0]["sin"]["media"]), (&json!(false), &Value::Null, &Value::Null), "con 5 valores se toma por ordinal");
    pedir(&r, "PUT", &format!("{u}/variables/sentido"), Some(json!({"tipo": "numerica"})), None).await;
    let j = pedir(&r, "GET", &format!("{u}/conjunta?por=sentido"), None, None).await.json();
    assert_eq!((&j["codigos"][0]["con"]["media"], &j["codigos"][0]["sin"]["media"]), (&json!(21.0), &json!(28.0)));
    let x = pedir(&r, "POST", &format!("{u}/codigos"), Some(json!({"codigos": [j["codigos"][0]["id"]]})), None).await.json();
    assert_eq!(x["nuevas"], json!(["cod_Familia"]));
    let v = pedir(&r, "GET", &format!("{u}/filas"), None, None).await.json();
    assert_eq!(v["filas"].as_array().unwrap().iter().map(|f| f[3].as_str().unwrap()).collect::<Vec<_>>(), ["1", "1", "0", "", ""]);
    assert_eq!(pedir(&r, "DELETE", &format!("{u}/variables/sexo"), None, None).await.estado, 200);
    assert!(pedir(&r, "GET", &format!("{u}/csv"), None, None).await.texto.starts_with("id,sentido,cod_Familia\n1,30,1\n"));
}

/// Un ajuste perfecto con dos factores que son el mismo, y un predictor en unidades enormes: hay que decirlo.
#[tokio::test(flavor = "multi_thread")]
async fn lo_que_los_numeros_solos_esconden() {
    let (_app, r) = preparar(false).await;
    if !pedir(&r, "GET", "/api/datos/motor", None, None).await.json()["ruta"].is_string() {
        eprintln!("OMITIDA: no hay un Python con los paquetes de cálculo.");
        return;
    }
    let mut azar = 7u64;
    let mut normal = || (0..12).map(|_| { azar = azar.wrapping_mul(6364136223846793005).wrapping_add(1442695040888963407); (azar >> 33) as f64 / (1u64 << 31) as f64 }).sum::<f64>() - 6.0;
    let mut filas = String::from("a1,a2,a3,b1,b2,b3,ingresos,bienestar\n");
    for _ in 0..400 {
        let (g, e) = (normal(), normal());
        let v: Vec<String> = (0..6).map(|_| format!("{:.4}", 0.6 * g + 0.8 * normal())).collect();
        filas += &format!("{},{:.0},{:.4}\n", v.join(","), 1_500_000.0 + 400_000.0 * e, 3.0 - 0.8 * e + normal());
    }
    let t = cargar(&r, "juntos.csv", &filas).await;
    let h = hacer(&r, t, json!({"tipo": "confirmatorio", "opciones": {"modelo": [{"nombre": "A", "items": ["a1", "a2", "a3"]}, {"nombre": "B", "items": ["b1", "b2", "b3"]}]}})).await;
    let s = h["salida"].to_string();
    assert!(s.contains("El modelo ajusta bien") && s.contains("apenas se distinguen «A» y «B»") && s.contains("AVE por debajo de 0,50"), "{s}");
    let h = hacer(&r, t, json!({"tipo": "lineal", "roles": {"dependiente": "bienestar", "vars": ["ingresos"]}})).await;
    let fila = h["salida"]["tablas"][0]["filas"][1].to_string();
    assert!(fila.contains("× 10⁻⁶") && !fila.contains("0,000"), "{fila}");
    assert!(h["salida"]["lectura"].to_string().contains("unidades mayores"));
}
