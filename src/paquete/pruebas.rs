use super::*;
use crate::estadistica::{Casos, Tipo, Variable};
use crate::util::{ahora, sha256};
use rusqlite::params;

fn opciones(partes: &[&str]) -> Opciones {
    Opciones { partes: partes.iter().map(|x| x.to_string()).collect(), ..Default::default() }
}

fn proyecto_con(datos: &str) -> Proyecto {
    Proyecto { nombre: "Sentido".into(), datos: datos.into(), ..Default::default() }
}

fn tabla(con: &Connection) -> Tabla {
    let v = |n: &str, t| Variable { nombre: n.into(), tipo: Some(t), ..Default::default() };
    let filas = (0..30).map(|i| vec![format!("p{i}@ejemplo.org"), (20 + i).to_string(), (i % 2).to_string(), (i * 2 + i % 3).to_string()]).collect();
    let mut t = Tabla { id: 0, nombre: "Encuesta 1".into(), archivo: "e.csv".into(), variables: vec![v("correo", Tipo::Texto), v("edad", Tipo::Numerica), v("sexo", Tipo::Nominal), v("bien", Tipo::Numerica)], filas, huella: String::new(), casos: Casos::default() };
    t.id = est::guardar(con, &t).unwrap();
    est::obtener(con, t.id).unwrap()
}

fn de<'a>(q: &'a Paquete, fin: &str) -> Option<&'a Pieza> {
    q.piezas.iter().find(|p| p.ruta.ends_with(fin))
}

#[test]
fn nada_que_lleve_a_alguien_sin_pedirlo() {
    let con = crate::db::de_prueba("paquete1");
    let t = tabla(&con);
    let puntos = json!({"n": 30, "crudo": {"r": 1}, "graficos": [{"tipo": "dispersion", "x": [1], "y": [2]}, {"tipo": "calor"}], "versiones": {"Python": "3", "numpy": "2.0"}});
    for v in ["edad", "correo"] {
        est::anotar(&con, t.id, &json!({"tipo": "describir", "roles": {"vars": [v]}, "opciones": {}}), &format!("Con {v}"), "print(1)", &puntos, &t.huella).unwrap();
    }
    // sin declarar, los datos no salen; lo demás sí
    assert!(reunir(&con, &proyecto_con(""), &opciones(&["datos"])).is_err());
    assert!(reunir(&con, &proyecto_con(""), &opciones(&["auditoria"])).is_ok());
    assert!(!de_entrada("identificables").contains(&"datos") && de_entrada("anonimos").contains(&"datos") && !de_entrada("anonimos").contains(&"citas"));

    let q = reunir(&con, &proyecto_con("anonimos"), &opciones(&["datos", "analisis"])).unwrap();
    let texto = |p: &Pieza| String::from_utf8_lossy(&p.datos).to_string();
    assert!(q.piezas.iter().all(|p| !texto(p).contains("@ejemplo.org")));
    assert!(texto(de(&q, "encuesta-1.csv").unwrap()).starts_with("edad,sexo,bien\n20,0,0\n"));
    assert!(q.fuera.iter().any(|x| x.contains("correo")));
    assert!(q.avisos.iter().any(|a| a.contains("30 de 30 casos") && a.contains("edad, sexo")), "{:?}", q.avisos);
    // el que usa el correo va sin datos, sin la nube de puntos y dicho
    assert!(de(&q, "con-edad/datos.csv").is_some() && de(&q, "con-correo/datos.csv").is_none() && de(&q, "con-correo/sin-datos.txt").is_some());
    let nubes = |r: &str| texto(de(&q, r).unwrap()).contains("dispersion");
    assert!(nubes("con-edad/resultado.json") && !nubes("con-correo/resultado.json"));
    assert_eq!(texto(de(&q, "requirements.txt").unwrap()), "numpy==2.0\n");

    // con los análisis pero sin los datos, tampoco van dentro de cada análisis
    let q = reunir(&con, &proyecto_con("identificables"), &opciones(&["analisis"])).unwrap();
    assert!(q.piezas.iter().all(|p| !p.ruta.ends_with("datos.csv")));
    // y pidiéndolo, entra todo, con su aviso
    let q = reunir(&con, &proyecto_con("identificables"), &Opciones { identifican: true, ..opciones(&["datos"]) }).unwrap();
    assert!(texto(de(&q, "encuesta-1.csv").unwrap()).contains("p3@ejemplo.org") && q.avisos[0].contains("identificables"));
}

#[test]
fn cada_archivo_esta_en_la_ficha_y_su_huella_cuadra() {
    let con = crate::db::de_prueba("paquete2");
    let t = tabla(&con);
    est::anotar(&con, t.id, &json!({"tipo": "describir", "roles": {"vars": ["edad"]}, "opciones": {}}), "Edad: ¿cómo es?", "print(1)", &json!({"n": 30}), "otra").unwrap();
    let firma = Firma { autores: vec![Autor { nombre: "Pérez, Ana".into(), orcid: "0000-0002-1825-0097".into(), filiacion: "U \"X\"".into() }], licencia: "CC-BY-4.0".into(), ..Default::default() }.revisada().unwrap();
    let p = proyecto_con("anonimos");
    let mut q = reunir(&con, &p, &opciones(&["datos", "analisis", "ia", "auditoria"])).unwrap();
    assert!(q.avisos.iter().any(|a| a.contains("se calculó antes de cambiar la tabla")));
    ficha::acompanar(&mut q, &p, &firma, "2026-12-23");
    let rutas: BTreeSet<&str> = q.piezas.iter().map(|p| p.ruta.as_str()).collect();
    assert_eq!(rutas.len(), q.piezas.len(), "rutas repetidas");
    assert!(rutas.iter().all(|r| r.chars().all(|c| c.is_ascii_alphanumeric() || "/-_.".contains(c))), "{rutas:?}");
    // las huellas cubren todo menos su propio archivo
    let h = String::from_utf8(de(&q, "SHA256SUMS").unwrap().datos.clone()).unwrap();
    assert_eq!(h.lines().count(), q.piezas.len() - 1);
    for l in h.lines() {
        let (huella, ruta) = l.split_once("  ").unwrap();
        assert_eq!(huella, sha256(&q.piezas.iter().find(|p| p.ruta == ruta).unwrap().datos));
    }
    // la ficha: todo lo que nombra existe, y cada análisis dice con qué y de qué salió
    let c = ficha::json_de(&q, "ro-crate-metadata.json");
    let g = c["@graph"].as_array().unwrap();
    let ids: BTreeSet<&str> = g.iter().filter_map(|x| x["@id"].as_str()).collect();
    let raiz = g.iter().find(|x| x["@id"] == "./").unwrap();
    for x in raiz["hasPart"].as_array().unwrap().iter().chain(raiz["author"].as_array().unwrap()).chain([&raiz["license"]]) {
        assert!(ids.contains(x["@id"].as_str().unwrap()), "{x}");
    }
    let hecho = g.iter().find(|x| x["@type"] == "CreateAction").unwrap();
    assert!(["instrument", "object", "result"].iter().all(|k| rutas.contains(hecho[*k]["@id"].as_str().unwrap())));
    let cff = String::from_utf8(de(&q, "CITATION.cff").unwrap().datos.clone()).unwrap();
    assert!(cff.contains("affiliation: \"U \\\"X\\\"\"") && cff.contains("license: \"CC-BY-4.0\""));
}

#[test]
fn ni_correos_ni_claves_en_lo_que_se_envio() {
    let u = "https://a.org/w?query=x&mailto=ana@b.org&rows=5 | https://b.org/?api_key=123&q=y | https://c.org/z";
    assert_eq!(sin_credenciales(u), "https://a.org/w?query=x&rows=5 | https://b.org/?q=y | https://c.org/z");
    let con = crate::db::de_prueba("paquete3");
    let fuentes = json!([{"nombre": "A", "consulta_enviada": u, "total": 3, "estado": "ok"}]).to_string();
    con.execute("INSERT INTO estrategias(consulta, fuentes, creada) VALUES ('x', ?1, ?2)", params![fuentes, ahora()]).unwrap();
    let q = reunir(&con, &proyecto_con(""), &opciones(&["literatura"])).unwrap();
    let s = String::from_utf8(de(&q, "busquedas.csv").unwrap().datos.clone()).unwrap();
    assert!(s.contains("rows=5") && !s.contains("mailto") && !s.contains("123"));
}

#[test]
fn orcid_y_nombres() {
    for (o, si) in [("0000-0002-1825-0097", true), ("0000-0002-1694-233X", true), ("0000-0002-1825-0098", false), ("0000000218250097", false), ("0000-0002-1825-009", false)] {
        assert_eq!(ficha::orcid_valido(o), si, "{o}");
    }
    assert_eq!(llano("Bienestar por país: ¿sí? (1)"), "bienestar-por-pais-si-1");
    assert_eq!(llano("¿?"), "sin-nombre");
    // guardar el proyecto no borra quién firma
    let con = crate::db::de_prueba("paquete4");
    crate::proyecto::guardar_firma(&con, Firma { version: "2".into(), ..Default::default() }).unwrap();
    crate::proyecto::guardar(&con, Proyecto { guardar_textos: Some(false), ..proyecto_con("anonimos") }).unwrap();
    assert_eq!(crate::proyecto::firma(&con).unwrap().version, "2");
    assert_eq!(crate::proyecto::leer(&con).unwrap().guardar_textos, Some(false));
}

#[test]
fn en_ingles_los_archivos_se_llaman_en_ingles() {
    assert_eq!(en_ingles("4_analysis/001-x/guion.py"), "4_analysis/001-x/script.py");
    assert_eq!(en_ingles("2_literature/matriz-3-datos.csv"), "2_literature/matrix-3-datos.csv");
    assert_eq!(en_ingles("7_audit/sello.txt"), "7_audit/seal.txt");
    assert_eq!(en_ingles("4_analysis/001-x/datos.csv"), "4_analysis/001-x/datos.csv");
}
