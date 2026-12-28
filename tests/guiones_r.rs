//! Los guiones de R que se exportan, sin necesitar R: se compara cada guion con el que se ejecutó (`tests/datos/guiones-r/*.R`) y
//! los resultados de RAGIS con los que dio R (`valores.json`, con R 4.6.2). Con R y sus paquetes, `scripts/comprobar_guiones_r.sh`
//! repite la comprobación entera; con `--anotar`, guarda además los guiones y los valores nuevos.
mod comun;
use comun::{pedir, preparar, subir};
use rust_ragis::estadistica::{catalogo, r, Casos, Tabla, Tipo, Variable};
use rust_ragis::matriz::tablas;
use rust_ragis::metaanalisis::{calcular, guardados, Entrada, Estudio, Metodo};
use serde_json::{json, Value};
use std::collections::BTreeMap;
use std::path::PathBuf;

/// Lo que R ejecutaría: el guion sin sus textos ni sus comentarios. Como `source()` y RStudio, toma un retorno de carro
/// suelto por un salto de línea. Un texto o un comentario que se cierra antes de tiempo deja ver aquí lo que seguía.
fn codigo(guion: &str) -> String {
    let (mut sal, mut c) = (String::new(), guion.chars().peekable());
    while let Some(x) = c.next() {
        match x {
            '#' => while c.peek().is_some_and(|y| !['\n', '\r'].contains(y)) {
                c.next();
            },
            '"' | '\'' | '`' => {
                sal.push(x);
                loop {
                    match c.next() {
                        Some('\\') => drop(c.next()),
                        Some(y) if y == x => break,
                        Some(_) => {}
                        None => panic!("un texto sin cerrar:\n{guion}"),
                    }
                }
                sal.push(x);
            }
            _ => sal.push(x),
        }
    }
    sal
}

const MALOS: &[&str] = &["a\nMALO()\n#", "a\rMALO()\r#", "a\r\nMALO()", "a\"); MALO(); c(\"", "a\\\"); MALO(); c(\"", "a\\", "a'; MALO(); '", "a`; MALO(); `", "$MALO() %s {0}", "a\u{2028}MALO()\u{85}MALO()\u{0}MALO()"];

fn limpio(que: &str, guion: &str) {
    let c = codigo(guion);
    assert!(!c.contains("MALO()"), "{que}: se ejecutaría lo que escribió la persona\n{c}\n--- guion\n{guion}");
    assert!(!guion.chars().any(|x| (x.is_control() && x != '\n') || ['\u{2028}', '\u{2029}'].contains(&x)), "{que}: caracteres de control sin escapar\n{guion}");
}

fn tabla(variables: &[(&str, Tipo)], filas: &[&[&str]]) -> Tabla {
    let variables = variables.iter().map(|(n, t)| Variable { nombre: n.to_string(), tipo: Some(*t), ..Default::default() }).collect();
    let filas = filas.iter().map(|f| f.iter().map(|x| x.to_string()).collect()).collect();
    Tabla { id: 1, nombre: "t".into(), archivo: "t.csv".into(), variables, filas, huella: String::new(), casos: Casos::default() }
}

fn hacer(t: &Tabla, pedido: Value) -> String {
    r::guion(&catalogo::preparar(Some(t), &pedido, false).unwrap_or_else(|e| panic!("{pedido}: {}", e.1)))
}

#[test]
fn nada_de_lo_que_escribe_la_persona_se_ejecuta() {
    for malo in MALOS {
        // metaanálisis: título, estudios, grupos y lo que se compara
        let s = |i: usize| Estudio { nombre: format!("{malo}{i}"), r: Some(0.1 * i as f64), n: Some(40.0 + i as f64), grupo: if i.is_multiple_of(2) { malo.to_string() } else { "otro".into() }, moderador: Some(i as f64), ..Default::default() };
        let e = Entrada { medida: "r".into(), titulo: malo.to_string(), estudios: (1..7).map(s).collect(), metodo: Metodo::Reml, grupo: malo.to_string(), moderador: malo.to_string() };
        limpio("metaanálisis", &guardados::guion_r(&e));
        // matriz: su nombre
        limpio("matriz", &tablas::guion_r(malo));
        // estadística: variables, etiquetas, códigos, valores perdidos y factores
        let (num, nom) = (Tipo::Numerica, Tipo::Nominal);
        let mut t = tabla(&[("a", num), ("b", num), ("c", num), ("d", num), ("g", nom), ("h", nom)], &[&["1", "2", "1", "3", "x", "u"], &["2", "1", "3", "1", "y", "w"], &["3", "5", "2", "2", "x", "u"], &["4", "4", "5", "5", "y", "w"]]);
        for (i, v) in t.variables.iter_mut().enumerate() {
            v.nombre = format!("{malo}{i}");
            v.etiqueta = malo.to_string();
            v.perdidos = vec![malo.to_string()];
            v.valores = [("x".to_string(), malo.to_string()), (malo.to_string(), malo.to_string())].into();
        }
        let v = |i: usize| format!("{malo}{i}");
        for p in [
            json!({"tipo": "describir", "roles": {"vars": [v(0), v(4)]}}),
            json!({"tipo": "dos_grupos", "roles": {"dependiente": v(0), "grupo": v(4)}}),
            json!({"tipo": "pareado", "roles": {"vars": [v(0), v(1)]}}),
            json!({"tipo": "varios_grupos", "roles": {"dependiente": v(0), "grupo": v(4)}}),
            json!({"tipo": "correlaciones", "roles": {"vars": [v(0), v(1), v(2)]}}),
            json!({"tipo": "tabla_cruzada", "roles": {"vars": [v(4), v(5)]}}),
            json!({"tipo": "lineal", "roles": {"dependiente": v(0), "vars": [v(1), v(4)]}}),
            json!({"tipo": "logistica", "roles": {"dependiente": v(4), "vars": [v(1), v(2)]}}),
            json!({"tipo": "mediacion", "roles": {"independiente": v(0), "mediador": v(1), "dependiente": v(2), "vars": [v(3), v(4)]}}),
            json!({"tipo": "fiabilidad", "roles": {"vars": [v(0), v(1), v(2)]}, "opciones": {"invertidos": [v(1)], "minimo": 1, "maximo": 5}}),
            json!({"tipo": "exploratorio", "roles": {"vars": [v(0), v(1), v(2), v(3)]}}),
            json!({"tipo": "confirmatorio", "opciones": {"modelo": [{"nombre": malo, "items": [v(0), v(1)]}, {"nombre": format!("{malo}2"), "items": [v(2), v(3)]}]}}),
            json!({"tipo": "lineal", "roles": {"dependiente": v(0), "vars": [v(1)]}, "opciones": {"errores": "cr2", "conjunto": v(4)}}),
            json!({"tipo": "lineal", "roles": {"dependiente": v(0), "vars": [v(1)]}, "opciones": {"errores": "cr2", "conjunto": v(4), "faltan": "imputar"}}),
            json!({"tipo": "describir", "roles": {"vars": [v(0), v(4)]}, "opciones": {"faltan": "imputar", "ayudan": [v(5)]}}),
            json!({"tipo": "lineal", "roles": {"dependiente": v(0), "vars": [v(1), v(4)]}, "opciones": {"faltan": "imputar", "ayudan": [v(2), v(5)], "numeros": "norm"}}),
            json!({"tipo": "invarianza", "roles": {"grupo": v(4)}, "opciones": {"modelo": [{"nombre": malo, "items": [v(0), v(1)]}, {"nombre": malo, "items": [v(2), v(3)]}], "parcial": {"interceptos": [v(1)], "cargas": [malo]}}}),
        ] {
            limpio(p["tipo"].as_str().unwrap(), &hacer(&t, p.clone()));
        }
        // un modelo escrito a mano: lo que no se entiende no llega al guion, y lo que se entiende se escribe de nuevo
        let llano: String = malo.chars().filter(|c| !['`', '\n', '\r'].contains(c)).collect();
        for (i, v) in t.variables.iter_mut().enumerate() {
            v.nombre = format!("{llano}{i}");
        }
        let v = |i: usize| format!("`{llano}{i}`");
        let vale = format!("`{llano}F` =~ {} + a*{}\n{} ~ b*`{llano}F` + {}\nind := a*b", v(0), v(1), v(2), v(3));
        limpio("ecuaciones", &hacer(&t, json!({"tipo": "ecuaciones", "opciones": {"ecuaciones": vale}})));
        for texto in [format!("{} ~ {malo}*{}", v(0), v(1)), format!("{malo} ~ {}", v(1)), format!("{} ~ a*{}\n{malo} := a", v(0), v(1)), format!("{} ~ a*{}\nb := a + {malo}", v(0), v(1))] {
            if let Ok(p) = catalogo::preparar(Some(&t), &json!({"tipo": "ecuaciones", "opciones": {"ecuaciones": texto}}), false) {
                limpio("ecuaciones", &r::guion(&p));
            }
        }
    }
}

const DATOS: &str = include_str!("datos/guiones-r/datos.csv");

fn carpeta() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("tests/datos/guiones-r")
}

fn casos() -> Value {
    serde_json::from_str(include_str!("datos/guiones-r/casos.json")).unwrap()
}

/// Lo que dio R en cada caso: {caso: {qué: valor}}.
fn valores_de_r() -> BTreeMap<String, BTreeMap<String, f64>> {
    serde_json::from_str(&std::fs::read_to_string(carpeta().join("valores.json")).unwrap()).unwrap()
}

fn entrada(c: &Value) -> Entrada {
    serde_json::from_value(c["entrada"].clone()).unwrap()
}

/// El guion de un caso, sin la versión de RAGIS, que cambia sola.
fn guion(c: &Value, t: &Tabla) -> String {
    let g = match (c["pedido"].is_object(), c["matriz"].is_object()) {
        (true, _) => hacer(t, c["pedido"].clone()),
        (_, true) => tablas::guion_r(c["matriz"]["nombre"].as_str().unwrap()),
        _ => guardados::guion_r(&entrada(c)),
    };
    g.replace(&format!("RAGIS {}", env!("CARGO_PKG_VERSION")), "RAGIS X.Y.Z")
}

/// La tabla de datos, con sus tipos, etiquetas y valores perdidos.
fn con_variables(app: &Value) -> Tabla {
    let filas: Vec<Vec<&str>> = DATOS.lines().map(|l| l.split(',').collect()).collect();
    let mut t = tabla(&filas[0].iter().map(|n| (*n, Tipo::Texto)).collect::<Vec<_>>(), &filas[1..].iter().map(Vec::as_slice).collect::<Vec<_>>());
    for (n, x) in app["variables"].as_object().unwrap() {
        let v = t.variables.iter_mut().find(|v| v.nombre == *n).unwrap();
        *v = Variable { nombre: n.clone(), ..serde_json::from_value(x.clone()).unwrap() };
    }
    t
}

/// Un número del resultado de RAGIS y hasta dónde llega su precisión. «/tablas/0/filas/0/5#1» es el segundo número de lo que
/// se lee en esa casilla; «max /…», el mayor de una lista sin mirar el signo.
fn de_ragis(v: &Value, donde: &str) -> (f64, f64) {
    if let Some((p, i)) = donde.split_once('#') {
        let texto = v.pointer(p).and_then(Value::as_str).unwrap_or_else(|| panic!("falta {donde}"));
        let n = regex::Regex::new(r"-?\d*\.?\d+").unwrap().find_iter(texto).nth(i.parse().unwrap()).unwrap_or_else(|| panic!("{donde}: {texto}")).as_str().to_string();
        let decimales = n.split_once('.').map_or(0, |x| x.1.len()) as i32;
        return (n.parse().unwrap(), 0.50001 * 10f64.powi(-decimales));
    }
    if let Some(p) = donde.strip_prefix("max ") {
        return (v.pointer(p).unwrap().as_array().unwrap().iter().filter_map(Value::as_f64).fold(0.0, |a, b| a.max(b.abs())), 0.0);
    }
    (v.pointer(donde).and_then(Value::as_f64).unwrap_or_else(|| panic!("falta {donde} en {v}")), 0.0)
}

/// Compara un caso y devuelve lo que no coincide.
fn comparar(c: &Value, ragis: &Value, de_r: &BTreeMap<String, f64>) -> Vec<String> {
    let mut mal = vec![];
    for v in c["valores"].as_array().unwrap() {
        let que = v[0].as_str().unwrap();
        let (x, vista) = de_ragis(ragis, v[1].as_str().unwrap());
        let y = de_r.get(que).copied().unwrap_or(f64::NAN);
        let margen = if vista > 0.0 { vista } else { v[3].as_f64().unwrap() * y.abs().max(1.0) };
        if (x - y).abs() > margen || y.is_nan() {
            mal.push(format!("{} · {que}: RAGIS {x}, R {y}", c["id"].as_str().unwrap()));
        }
    }
    mal
}

fn id(c: &Value) -> &str {
    c["id"].as_str().unwrap()
}

#[test]
fn los_guiones_son_los_que_se_ejecutaron() {
    let todo = casos();
    let t = con_variables(&todo);
    let mut distintos = vec![];
    for c in todo["casos"].as_array().unwrap() {
        let bueno = std::fs::read_to_string(carpeta().join(format!("{}.R", id(c)))).unwrap_or_default();
        let (g, bueno) = (guion(c, &t), bueno.replace("\r\n", "\n"));
        if let Some((n, (a, b))) = g.lines().chain(["(fin)"]).zip(bueno.lines().chain(["(fin)"])).enumerate().find(|(_, (a, b))| a != b) {
            distintos.push(format!("{}, línea {}:\n  ahora:     {a}\n  ejecutado: {b}", id(c), n + 1));
        }
        if c["matriz"].is_object() {
            assert_eq!(tablas::tabla_metafor(&c["matriz"]), std::fs::read_to_string(carpeta().join("matriz-metafor.csv")).unwrap());
        }
    }
    assert!(distintos.is_empty(), "Hay guiones distintos de los que se ejecutaron con R. Compruébalos con scripts/comprobar_guiones_r.sh --anotar.\n{}", distintos.join("\n"));
}

#[test]
fn el_metaanalisis_da_lo_mismo_que_su_guion() {
    let (todo, de_r) = (casos(), valores_de_r());
    let mut mal = vec![];
    for c in todo["casos"].as_array().unwrap().iter().filter(|c| c["entrada"].is_object()) {
        mal.extend(comparar(c, &serde_json::to_value(calcular(&entrada(c)).unwrap()).unwrap(), &de_r[id(c)]));
    }
    assert!(mal.is_empty(), "{}", mal.join("\n"));
}

/// Hace los análisis en RAGIS, por la API. Sin un Python con los paquetes de cálculo, nada.
/// En inglés cambian los comentarios y los avisos, no lo que se calcula.
#[test]
fn el_metaanalisis_en_ingles_hace_lo_mismo() {
    for c in casos()["casos"].as_array().unwrap().iter().filter(|c| c["entrada"].is_object()) {
        let e = entrada(c);
        let (es, en) = (guardados::guion(&e, false), guardados::guion(&e, true));
        assert_eq!(codigo(&es), codigo(&en), "{}", id(c));
        for x in ["Hecho con", "Comprueba", "Hacen falta", "intervalo de", "No entran", "falta ", "Paquetes", "límites"] {
            assert!(!en.contains(x), "{}: «{x}»\n{en}", id(c));
        }
    }
    let (es, en) = (tablas::guion_r("Datos"), tablas::guion("Datos", true));
    assert_eq!(codigo(&es), codigo(&en), "matriz");
    for x in ["Metaanálisis", "carpeta", "ningún", "estudios", "Hacen falta", "iguales", "intervalo de", "Correlaciones", "Razones", "No entran", "Paquetes", "Faltan"] {
        assert!(es.contains(x) && !en.contains(x), "matriz: «{x}»\n{en}");
    }
}

async fn analisis(todo: &Value) -> Option<BTreeMap<String, Value>> {
    let (_app, ruta) = preparar(false).await;
    if !pedir(&ruta, "GET", "/api/datos/motor", None, None).await.json()["ruta"].is_string() {
        eprintln!("OMITIDA: no hay un Python con los paquetes de cálculo.");
        return None;
    }
    let t = subir(&ruta, "/api/datos", &[("datos.csv", DATOS)]).await.json()["id"].as_i64().unwrap();
    for (n, x) in todo["variables"].as_object().unwrap() {
        let n: String = n.bytes().map(|b| if b.is_ascii_alphanumeric() { (b as char).to_string() } else { format!("%{b:02X}") }).collect();
        // primero los perdidos: hasta entonces puede haber valores que no son números
        for k in ["perdidos", "tipo", "etiqueta", "valores"] {
            if !x[k].is_null() {
                let y = pedir(&ruta, "PUT", &format!("/api/datos/{t}/variables/{n}"), Some(json!({k: x[k]})), None).await;
                assert_eq!(y.estado, 200, "{n}: {}", y.texto);
            }
        }
    }
    let mut sal = BTreeMap::new();
    for c in todo["casos"].as_array().unwrap().iter().filter(|c| c["pedido"].is_object()) {
        let x = pedir(&ruta, "POST", &format!("/api/datos/{t}/analisis"), Some(json!({"pedido": c["pedido"], "idioma": "en"})), None).await; // en inglés, los decimales van con punto
        assert_eq!(x.estado, 200, "{}: {}", id(c), x.texto);
        let h = pedir(&ruta, "GET", &format!("/api/datos/analisis/{}", x.json()["id"]), None, None).await.json();
        sal.insert(id(c).to_string(), h["salida"].clone());
    }
    Some(sal)
}

#[tokio::test(flavor = "multi_thread")]
async fn los_analisis_dan_lo_mismo_que_su_guion() {
    let (todo, de_r) = (casos(), valores_de_r());
    let Some(hechos) = analisis(&todo).await else { return };
    let mal: Vec<String> = todo["casos"].as_array().unwrap().iter().filter_map(|c| Some(comparar(c, hechos.get(id(c))?, &de_r[id(c)]))).flatten().collect();
    assert!(mal.is_empty(), "{}", mal.join("\n"));
}

/// La comprobación entera: ejecuta cada guion en una carpeta limpia, como «Source» en RStudio, y compara sus números.
#[tokio::test(flavor = "multi_thread")]
#[ignore = "necesita R: scripts/comprobar_guiones_r.sh"]
async fn con_r_de_verdad() {
    let rscript = std::env::var("RAGIS_RSCRIPT").expect("RAGIS_RSCRIPT: la ruta de Rscript");
    let todo = casos();
    let (t, hechos) = (con_variables(&todo), analisis(&todo).await.unwrap_or_default());
    let (mut mal, mut valores, mut numeros) = (vec![], BTreeMap::new(), 0);
    for c in todo["casos"].as_array().unwrap() {
        let dir = std::env::temp_dir().join(format!("ragis-guion-r-{}-{}", std::process::id(), id(c)));
        std::fs::create_dir_all(&dir).unwrap();
        let en = |n: &str| dir.join(n);
        let g = guion(c, &t);
        std::fs::write(en("guion.R"), &g).unwrap();
        if c["pedido"].is_object() {
            let p = catalogo::preparar(Some(&t), &c["pedido"], false).unwrap_or_else(|e| panic!("{}", e.1));
            std::fs::write(en("datos.csv"), t.a_csv(Some(&p.usadas.iter().map(String::as_str).collect::<Vec<_>>()))).unwrap();
        } else if c["matriz"].is_object() {
            std::fs::write(en("matriz-metafor.csv"), format!("\u{feff}{}", tablas::tabla_metafor(&c["matriz"]))).unwrap();
        }
        let pide: Vec<String> = c["valores"].as_array().unwrap().iter().map(|v| format!("sprintf(\"%.15g\", as.numeric({})[1])", v[2].as_str().unwrap())).collect();
        std::fs::write(en("valores.R"), format!("pdf(NULL)\nsource(\"guion.R\", encoding = \"UTF-8\")\nwriteLines(c({}), \"valores.txt\")\n", pide.join(",\n"))).unwrap();
        let x = std::process::Command::new(&rscript).arg("valores.R").current_dir(&dir).output().unwrap();
        let salida = std::fs::read_to_string(en("valores.txt")).unwrap_or_default();
        let v: BTreeMap<String, f64> = c["valores"].as_array().unwrap().iter().zip(salida.lines()).map(|(v, x)| (v[0].as_str().unwrap().to_string(), x.parse().unwrap_or(f64::NAN))).collect();
        if !x.status.success() {
            mal.push(format!("{}: el guion se para\n{}", id(c), String::from_utf8_lossy(&x.stderr)));
        } else if let Some(r) = hechos.get(id(c)).cloned().or_else(|| c["entrada"].is_object().then(|| serde_json::to_value(calcular(&entrada(c)).unwrap()).unwrap())) {
            mal.extend(comparar(c, &r, &v));
        }
        std::fs::remove_dir_all(&dir).unwrap();
        println!("{}: {} números", id(c), v.len());
        numeros += v.len();
        valores.insert(id(c).to_string(), v);
        if std::env::var("RAGIS_ANOTAR").is_ok() {
            std::fs::write(carpeta().join(format!("{}.R", id(c))), &g).unwrap();
            if c["matriz"].is_object() {
                std::fs::write(carpeta().join("matriz-metafor.csv"), tablas::tabla_metafor(&c["matriz"])).unwrap();
            }
        }
    }
    if std::env::var("RAGIS_ANOTAR").is_ok() {
        std::fs::write(carpeta().join("valores.json"), serde_json::to_string_pretty(&valores).unwrap() + "\n").unwrap();
    }
    println!("{} guiones, {numeros} números, {} fallos", valores.len(), mal.len());
    assert!(mal.is_empty(), "{}", mal.join("\n"));
}
