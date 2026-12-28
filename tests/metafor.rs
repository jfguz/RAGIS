//! Regresión frente a R metafor 5.2.1 (tests/datos/metafor.json, generado con tests/datos/metafor.R).
//! Se compara con efectos fijos (method = "FE"), DerSimonian-Laird ("DL") y REML. Lo de Knapp-Hartung se compara con una
//! cuenta independiente en SciPy 1.18.1, que maximiza la verosimilitud restringida, y con el error típico de metafor.
use rust_ragis::metaanalisis::{calcular, mostrar, Entrada, Estudio, Metodo};
use serde_json::Value;

fn referencia() -> Value {
    serde_json::from_str(include_str!("datos/metafor.json")).unwrap()
}

fn cerca(que: &str, a: f64, b: f64, tol: f64) {
    assert!((a - b).abs() <= tol * b.abs().max(1.0), "{que}: RAGIS {a} frente a metafor {b}");
}

fn f(v: &Value, k: &str) -> f64 {
    v[k].as_f64().unwrap_or_else(|| panic!("falta {k}"))
}

fn comparar(r: &Value, e: Entrada, tol: f64) {
    let m = e.medida.clone();
    let res = calcular(&e).unwrap();
    assert_eq!(res.k as u64, r["k"].as_u64().unwrap());
    // los efectos de cada estudio, en la escala de análisis
    for (i, est) in res.estudios.iter().enumerate() {
        cerca("yi", f(est, "y"), r["yi"][i].as_f64().unwrap(), tol);
        cerca("vi", f(est, "v"), r["vi"][i].as_f64().unwrap(), tol);
    }
    for (nombre, ragis, mf) in [("fijo", &res.fijo, &r["FE"]), ("aleatorio", &res.aleatorio, &r["DL"])] {
        cerca(&format!("{nombre} estimación"), ragis.estimacion, mostrar(&m, f(mf, "estimacion")), tol);
        cerca(&format!("{nombre} EE"), ragis.ee, f(mf, "ee"), tol);
        cerca(&format!("{nombre} IC inf"), ragis.li, mostrar(&m, f(mf, "li")), tol);
        cerca(&format!("{nombre} IC sup"), ragis.ls, mostrar(&m, f(mf, "ls")), tol);
        cerca(&format!("{nombre} z"), ragis.z, f(mf, "z"), tol);
        cerca(&format!("{nombre} p"), ragis.p, f(mf, "p"), 1e-6_f64.max(tol));
    }
    let dl = &r["DL"];
    cerca("Q", res.q, f(dl, "q"), tol);
    cerca("p de Q", res.p_q, f(dl, "p_q"), 1e-6_f64.max(tol));
    cerca("tau²", res.tau2, f(dl, "tau2"), tol);
    cerca("I²", res.i2, f(dl, "i2"), tol);
    reml(r, &e);
    // Egger: misma prueba que regtest(model = "lm")
    let eg = res.egger.expect("Egger");
    cerca("Egger t", f(&eg, "t"), f(&r["egger"], "z"), tol);
    cerca("Egger p", f(&eg, "p"), f(&r["egger"], "p"), 1e-6_f64.max(tol));
}

/// REML con Knapp-Hartung. metafor para sus iteraciones cuando τ² cambia menos de 1e-5; de ahí la tolerancia.
fn reml(r: &Value, e: &Entrada) {
    let (m, mf) = (e.medida.as_str(), &r["REML"]);
    let res = calcular(&Entrada { metodo: Metodo::Reml, ..e.clone() }).unwrap();
    cerca("REML tau²", res.tau2, f(mf, "tau2"), 2e-6);
    cerca("REML I²", res.i2, f(mf, "i2"), 5e-5);
    cerca("REML estimación", res.aleatorio.estimacion, mostrar(m, f(mf, "estimacion")), 1e-6);
    // quitado el ajuste de Knapp-Hartung queda el error típico de metafor
    let (gl, y) = (res.gl, res.aleatorio.z * res.aleatorio.ee);
    let s2: f64 = res.estudios.iter().map(|x| (f(x, "y") - y).powi(2) / (f(x, "v") + res.tau2)).sum::<f64>() / gl;
    cerca("REML EE", res.aleatorio.ee / s2.sqrt(), f(mf, "ee"), 2e-6);
    // SciPy: t, p, intervalo de confianza e intervalo de predicción (t con k − 1, como predict() de metafor)
    let (t, p, li, ls, pli, pls) = match m {
        "rr" => (-3.9522398865, 0.0019200151, -1.1084437137, -0.3206209706, -1.996016834, 0.5669521497),
        "smd" => (-1.7366091399, 0.1206645321, -1.2503222093, 0.176105692, -2.7083070126, 1.6340904953),
        _ => (4.574860863, 0.0003647291, 0.0800700323, 0.2197642645, -0.0543399924, 0.3541742892),
    };
    let a = &res.aleatorio;
    assert_eq!(a.gl, Some(gl));
    let pi = res.prediccion.unwrap();
    for (que, x, y) in [("t", a.z, t), ("p", a.p, p), ("IC inf", a.li, mostrar(m, li)), ("IC sup", a.ls, mostrar(m, ls)), ("IP inf", pi.0, mostrar(m, pli)), ("IP sup", pi.1, mostrar(m, pls))] {
        cerca(&format!("Knapp-Hartung {que}"), x, y, 1e-5);
    }
    assert_eq!(res.otro.gl, None);
}

/// El caso de la revisión independiente: con tres estudios, el intervalo normal daba p = .0008 y el del guion de R, p = .077.
#[test]
fn pocos_estudios_no_dan_certezas() {
    let estudios = [(0.32, 120.0), (0.12, 150.0), (0.20, 100.0)].iter().map(|&(r, n)| Estudio { r: Some(r), n: Some(n), ..Default::default() }).collect();
    let r = calcular(&Entrada { medida: "r".into(), estudios, titulo: String::new(), metodo: Default::default(), ..Default::default() }).unwrap();
    assert_eq!(r.metodo, Metodo::Reml);
    cerca("p", r.aleatorio.p, 0.0767857737, 1e-6);
    assert!(r.aleatorio.li < 0.0 && r.otro.li > 0.0 && !r.mas_estrecho);
}

#[test]
fn bcg_riesgo_relativo_desde_tablas() {
    let r = &referencia()["bcg"];
    let estudios = r["datos"].as_array().unwrap().iter().map(|d| Estudio {
        nombre: format!("{} ({})", d["author"].as_str().unwrap(), d["year"]),
        a: d["tpos"].as_f64(), b: d["tneg"].as_f64(), c: d["cpos"].as_f64(), d2: d["cneg"].as_f64(),
        ..Default::default()
    }).collect();
    comparar(r, Entrada { medida: "rr".into(), estudios, titulo: String::new(), metodo: Metodo::Dl, ..Default::default() }, 1e-9);
}

#[test]
fn normand_diferencia_de_medias_estandarizada() {
    // g de Hedges con la corrección exacta por la función gamma, como metafor
    let r = &referencia()["normand"];
    let estudios = r["datos"].as_array().unwrap().iter().map(|d| Estudio {
        nombre: d["source"].as_str().unwrap().into(),
        n1: d["n1i"].as_f64(), m1: d["m1i"].as_f64(), de1: d["sd1i"].as_f64(),
        n2: d["n2i"].as_f64(), m2: d["m2i"].as_f64(), de2: d["sd2i"].as_f64(),
        ..Default::default()
    }).collect();
    comparar(r, Entrada { medida: "smd".into(), estudios, titulo: String::new(), metodo: Metodo::Dl, ..Default::default() }, 1e-9);
}

#[test]
fn molloy_correlaciones() {
    let r = &referencia()["molloy"];
    let estudios = r["datos"].as_array().unwrap().iter().map(|d| Estudio {
        nombre: format!("{} ({})", d["authors"].as_str().unwrap(), d["year"]),
        r: d["ri"].as_f64(), n: d["ni"].as_f64(),
        ..Default::default()
    }).collect();
    comparar(r, Entrada { medida: "r".into(), estudios, titulo: String::new(), metodo: Metodo::Dl, ..Default::default() }, 1e-9);
}

// ---------------------------------------------------------------- casos límite (tests/datos/metafor-limites.R)

fn limites() -> Value {
    serde_json::from_str(include_str!("datos/metafor-limites.json")).unwrap()
}

fn generico(yi: &Value, vi: &Value) -> Entrada {
    let estudios = yi.as_array().unwrap().iter().zip(vi.as_array().unwrap()).enumerate().map(|(i, (y, v))| Estudio {
        nombre: format!("E{}", i + 1), estimacion: y.as_f64(), ee: Some(v.as_f64().unwrap().sqrt()), ..Default::default()
    }).collect();
    Entrada { medida: "generico".into(), estudios, titulo: String::new(), metodo: Metodo::Dl, ..Default::default() }
}

fn comparar_basico(caso: &Value) -> rust_ragis::metaanalisis::Resultado {
    let res = calcular(&generico(&caso["yi"], &caso["vi"])).unwrap();
    for (nombre, ragis, mf) in [("fijo", &res.fijo, &caso["FE"]), ("aleatorio", &res.aleatorio, &caso["DL"])] {
        cerca(&format!("{nombre} estimación"), ragis.estimacion, f(mf, "estimacion"), 1e-9);
        cerca(&format!("{nombre} EE"), ragis.ee, f(mf, "ee"), 1e-9);
        cerca(&format!("{nombre} IC inf"), ragis.li, f(mf, "li"), 1e-9);
        cerca(&format!("{nombre} p"), ragis.p, f(mf, "p"), 1e-6);
    }
    let dl = &caso["DL"];
    cerca("Q", res.q, f(dl, "q"), 1e-9);
    cerca("p de Q", res.p_q, f(dl, "p_q"), 1e-6);
    cerca("tau²", res.tau2, f(dl, "tau2"), 1e-12);
    cerca("I²", res.i2, f(dl, "i2"), 1e-9);
    // intervalo de predicción: RAGIS usa t con k − 2 gl (metafor usa z por omisión; se compara con el de t)
    match res.prediccion {
        Some((a, b)) => {
            cerca("PI inf (t)", a, f(dl, "pi_li_t"), 1e-9);
            cerca("PI sup (t)", b, f(dl, "pi_ls_t"), 1e-9);
        }
        None => assert!(dl.get("pi_li_t").is_none(), "metafor tiene PI con t y RAGIS no"),
    }
    res
}

#[test]
fn dos_estudios() {
    let res = comparar_basico(&limites()["casos"]["k2"]);
    assert!(res.prediccion.is_none() && res.egger.is_none());
    // con dos estudios tampoco tiene sentido quitar uno
    assert!(res.sin_uno.is_empty());
}

#[test]
fn tres_estudios_intervalo_t_muy_ancho() {
    let res = comparar_basico(&limites()["casos"]["k3"]);
    // t(1) = 12,71: el intervalo de predicción abarca de −3,9 a 4,7
    let (a, b) = res.prediccion.unwrap();
    assert!(a < -3.0 && b > 4.0);
    // mucho más ancho que el intervalo de confianza del efecto combinado
    assert!(b - a > 5.0 * (res.aleatorio.ls - res.aleatorio.li));
    assert_eq!(res.sin_uno.len(), 3);
}

#[test]
fn sin_heterogeneidad_y_efectos_identicos() {
    for c in ["homogeneo", "identicos"] {
        let res = comparar_basico(&limites()["casos"][c]);
        assert_eq!(res.tau2, 0.0);
        assert_eq!((res.fijo.estimacion, res.fijo.ee), (res.aleatorio.estimacion, res.aleatorio.ee));
    }
}

#[test]
fn varianza_cero() {
    // metafor rechaza el conjunto («Division by zero…»); RAGIS descarta el estudio con su motivo y analiza el resto,
    // que coincide con metafor sin ese estudio
    let l = limites();
    assert!(l["casos"]["varianza_cero"]["FE"]["error"].as_str().unwrap().contains("Division by zero"));
    let c = &l["casos"]["varianza_cero"];
    let res = calcular(&generico(&c["yi"], &c["vi"])).unwrap();
    assert_eq!(res.k, 2);
    assert!(res.descartados[0]["motivo"].as_str().unwrap().contains("varianza cero"));
    let sin = &l["casos"]["varianza_cero_sin"];
    cerca("aleatorio sin el estudio", res.aleatorio.estimacion, f(&sin["DL"], "estimacion"), 1e-9);
    cerca("Q sin el estudio", res.q, f(&sin["DL"], "q"), 1e-9);
}

// ---------------------------------------------------------------- por qué difieren los estudios

/// BCG otra vez: la latitud (metarregresión) y cómo se asignó (grupos). Las cifras son de una cuenta independiente en SciPy 1.18.1
/// que maximiza la verosimilitud restringida; coinciden con las que publica la documentación de metafor (τ² = 0.0764,
/// b = −0.0291, EE = 0.0072, R² = 75.6 %; aleatorizados: −0.9710, EE = 0.2760).
#[test]
fn bcg_por_que_difieren() {
    let r = &referencia()["bcg"];
    let latitud = [44.0, 55.0, 42.0, 52.0, 13.0, 44.0, 19.0, 13.0, 27.0, 42.0, 18.0, 33.0, 33.0];
    let reparto = ["Al azar", "al azar", "Al azar ", "Al azar", "Alterno", "Alterno", "Al azar", "Al azar", "Al azar", "Sistemático", "Sistemático", "Sistemático", "Sistemático"];
    let estudios: Vec<Estudio> = r["datos"].as_array().unwrap().iter().zip(latitud).zip(reparto).map(|((d, x), g)| Estudio {
        a: d["tpos"].as_f64(), b: d["tneg"].as_f64(), c: d["cpos"].as_f64(), d2: d["cneg"].as_f64(), moderador: Some(x), grupo: g.into(),
        ..Default::default()
    }).collect();
    let e = |metodo| Entrada { medida: "rr".into(), estudios: estudios.clone(), metodo, grupo: "Reparto".into(), moderador: "Latitud".into(), ..Default::default() };
    for (metodo, tau2, r2, b0, b, ee, p, medias, q, pq) in [
        (Metodo::Reml, 0.0763479656, 75.6266211698, 0.2514682100, -0.0291017200, 0.0082014174, 0.0045650517, [-0.9709647033, -0.5407929619, -0.4242073923], 1.8614449560, 0.3942687569),
        (Metodo::Dl, 0.0633005024, 79.4984944502, 0.2595437100, -0.0292287400, 0.0067330100, 0.0000141765, [-1.0041613540, -0.5407929618, -0.4393465800], 1.5367688721, 0.4637617001),
    ] {
        let res = calcular(&e(metodo)).unwrap();
        let g = res.regresion.unwrap();
        assert_eq!((g.k, g.gl.is_some()), (13, metodo == Metodo::Reml));
        for (que, x, y) in [("tau²", g.tau2, tau2), ("R²", g.r2.unwrap() / 100.0, r2 / 100.0), ("constante", g.constante, b0), ("b", g.b, b), ("EE", g.ee, ee), ("p", g.p, p)] {
            cerca(&format!("metarregresión {que}"), x, y, 1e-6);
        }
        // la recta, en la escala de los RR: a 13 grados la vacuna protege poco, y a 55 mucho
        cerca("recta", g.recta[0].1, (b0 + 13.0 * b).exp(), 1e-6);
        assert!(g.recta[0].3 > 1.0 && g.recta[24].3 < 0.5);
        let s = res.subgrupos.unwrap();
        assert_eq!(s.grupos.iter().map(|g| (g.nombre.as_str(), g.k)).collect::<Vec<_>>(), [("Al azar", 7), ("Alterno", 2), ("Sistemático", 4)]);
        for (g, m) in s.grupos.iter().zip(medias) {
            cerca(&g.nombre, g.efecto.estimacion, mostrar("rr", m), 1e-6);
        }
        cerca("Q entre grupos", s.q, q, 1e-6);
        cerca("p entre grupos", s.p, pq, 1e-6);
    }
    // con años (2015, 2016…) la cuenta no pierde cifras
    let mut otra = e(Metodo::Reml);
    otra.estudios.iter_mut().for_each(|s| s.moderador = s.moderador.map(|x| x + 1_000_000.0));
    cerca("b lejos del cero", calcular(&otra).unwrap().regresion.unwrap().b, -0.02910172, 1e-6);
    // lo que falta no entra, y sin nada que comparar no se compara
    otra.estudios[0].grupo.clear();
    assert_eq!(calcular(&otra).unwrap().subgrupos.unwrap().sin_grupo, [0]);
    otra.estudios.iter_mut().for_each(|s| (s.moderador, s.grupo) = (Some(3.0), "Uno".into()));
    let res = calcular(&otra).unwrap();
    assert!(res.subgrupos.is_none() && res.regresion.is_none());
}

// ---------------------------------------------------------------- lo que encontró la revisión independiente

fn correlaciones(v: &[(f64, f64)]) -> Entrada {
    Entrada { medida: "r".into(), estudios: v.iter().map(|&(r, n)| Estudio { r: Some(r), n: Some(n), ..Default::default() }).collect(), ..Default::default() }
}

/// Entre qué valores puede estar I²: `confint(rma(…))` de metafor 5.2.1 (perfil de Q). Con tres estudios, casi cualquiera.
#[test]
fn limites_de_i2() {
    let bcg = referencia()["bcg"]["datos"].as_array().unwrap().iter().map(|d| Estudio { a: d["tpos"].as_f64(), b: d["tneg"].as_f64(), c: d["cpos"].as_f64(), d2: d["cneg"].as_f64(), ..Default::default() }).collect();
    for (e, li, ls) in [(Entrada { medida: "rr".into(), estudios: bcg, ..Default::default() }, 81.917723, 97.678090), (correlaciones(&[(0.32, 120.0), (0.12, 150.0), (0.20, 100.0)]), 0.0, 98.116341)] {
        let r = calcular(&e).unwrap();
        cerca("I² inf", r.i2_ic.unwrap().0, li, 1e-4);
        cerca("I² sup", r.i2_ic.unwrap().1, ls, 1e-4);
    }
    // estudios más parecidos de lo que cabe esperar: metafor avisa de que el intervalo está vacío
    assert_eq!(calcular(&correlaciones(&[(0.30, 60.0), (0.30, 90.0)])).unwrap().i2_ic, None);
}

/// Con el mismo efecto en todos, Egger daba t = 0,314 y p = 0,806: el ruido de la coma flotante.
#[test]
fn egger_no_mide_el_ruido() {
    assert!(calcular(&correlaciones(&[(0.3, 40.0), (0.3, 90.0), (0.3, 160.0)])).unwrap().egger.is_none());
}

/// La diferencia de medias en los puntos de la escala. metafor: escalc(measure = "MD") y rma(test = "knha").
#[test]
fn normand_en_dias() {
    let estudios: Vec<Estudio> = referencia()["normand"]["datos"].as_array().unwrap().iter().map(|d| Estudio {
        n1: d["n1i"].as_f64(), m1: d["m1i"].as_f64(), de1: d["sd1i"].as_f64(), n2: d["n2i"].as_f64(), m2: d["m2i"].as_f64(), de2: d["sd2i"].as_f64(), ..Default::default()
    }).collect();
    let e = |metodo| Entrada { medida: "md".into(), estudios: estudios.clone(), metodo, ..Default::default() };
    let r = calcular(&e(Metodo::Reml)).unwrap();
    for (i, (y, v)) in [(-20.0, 40.50802315963606), (-2.0, 2.08064516129032), (-55.0, 15.69840375586855)].iter().enumerate() {
        cerca("yi", f(&r.estudios[i], "y"), *y, 1e-12);
        cerca("vi", f(&r.estudios[i], "v"), *v, 1e-12);
    }
    for (que, x, y) in [("media", r.aleatorio.estimacion, -15.1060274744), ("inf", r.aleatorio.li, -36.3187490843), ("sup", r.aleatorio.ls, 6.10669413551), ("p", r.aleatorio.p, 0.139184037253), ("tau²", r.tau2, 684.646152882)] {
        cerca(que, x, y, 1e-6);
    }
    let r = calcular(&e(Metodo::Dl)).unwrap();
    cerca("DL", r.aleatorio.estimacion, -13.981721817, 1e-9);
    cerca("I² DL", r.i2, 96.6515401508, 1e-9);
}

/// Una g que ya viene corregida no se corrige otra vez. metafor, con di = 0,5 y 10 personas por grupo, da 0,478823213512.
#[test]
fn la_g_no_se_corrige_dos_veces() {
    let s = |corregida| Estudio { d: Some(0.5), n1: Some(10.0), n2: Some(10.0), corregida, ..Default::default() };
    let y = |c| rust_ragis::metaanalisis::efecto("smd", &s(c)).unwrap();
    cerca("d", y(false).0, 0.478823213512, 1e-12);
    cerca("v de d", y(false).1, 0.205731791745, 1e-12);
    // 1/10 + 1/10 + 0,5²/40
    cerca("g dada", y(true).0, 0.5, 1e-15);
    cerca("v de g dada", y(true).1, 0.20625, 1e-12);
    // con una persona en un grupo no hay desviación que valga
    for medida in ["smd", "md"] {
        let s = Estudio { m1: Some(3.0), de1: Some(1.0), n1: Some(1.0), m2: Some(2.0), de2: Some(1.0), n2: Some(30.0), ..Default::default() };
        assert!(rust_ragis::metaanalisis::efecto(medida, &s).unwrap_err().contains("2 personas"));
    }
}
