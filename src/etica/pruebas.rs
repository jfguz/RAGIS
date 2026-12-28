use super::hoja::{self, Quien};
use super::*;
use crate::word::{markdown, Bloque};

fn proyecto(paises: &[&str], datos: &str) -> Proyecto {
    Proyecto { nombre: "Sentido de vida".into(), tipo: "mixta".into(), paises: paises.iter().map(|x| x.to_string()).collect(), datos: datos.into(), ..Default::default() }
}

fn plan(pares: &[(&str, &str, &str)]) -> Plan {
    let mut p = Plan::new();
    pares.iter().for_each(|(g, k, v)| drop(p.entry(g.to_string()).or_default().insert(k.to_string(), v.to_string())));
    p
}

#[test]
fn cada_exigencia_tiene_su_fuente_y_su_articulo() {
    let (n, t) = (&*NORMAS, &*TEXTOS);
    let conocidas: BTreeSet<&str> = n.situaciones.iter().map(|s| s.id.as_str()).chain(["identificables", "varios"]).collect();
    let mut ids = BTreeSet::new();
    for e in &n.exigencias {
        let f = n.fuentes.iter().find(|f| f.id == e.fuente).unwrap_or_else(|| panic!("{} no tiene fuente", e.id));
        assert!(f.url.starts_with("https://"), "{}", f.id);
        assert!(!e.articulo.is_empty() && !e.texto.es.is_empty() && !e.texto.en.is_empty(), "{}", e.id);
        assert!(t.apartados.iter().any(|a| a.id == e.apartado), "{}: no existe el apartado {}", e.id, e.apartado);
        assert!(!e.si.is_empty() && e.si.iter().flat_map(|x| x.split('+')).all(|x| conocidas.contains(x)), "{}: {:?}", e.id, e.si);
        assert!(ids.insert(&e.id), "{} está dos veces", e.id);
    }
    assert!(n.fuentes.iter().all(|f| n.exigencias.iter().any(|e| e.fuente == f.id)), "hay una fuente sin usar");
    for p in &t.plantillas {
        let ids: BTreeSet<&str> = p.campos().map(|c| c.id.as_str()).collect();
        assert_eq!(ids.len(), p.campos().count(), "{}", p.id);
    }
}

#[test]
fn se_pide_lo_que_toca_a_cada_pais_y_a_cada_estudio() {
    let ids = |p: &Proyecto, plan: &Plan| exigencias(p, plan).into_iter().map(|x| x.0.id.as_str()).collect::<Vec<_>>();
    let uy_ar = proyecto(&["UY", "AR"], "anonimos");
    assert!(ids(&uy_ar, &Plan::new()).is_empty(), "sin marcar nada no se pide nada");
    let encuesta = plan(&[("situaciones", "personas", "si"), ("situaciones", "linea", "si")]);
    let v = ids(&uy_ar, &encuesta);
    for x in ["uy-comite", "uy-sin-firma", "ar-linea", "ar-comite", "cioms-linea", "hel-comite", "hel-varios"] {
        assert!(v.contains(&x), "falta {x}");
    }
    // ni menores, ni datos sensibles de personas identificables, ni otros países
    assert!(v.iter().all(|x| !["ar-menores", "uy-sensibles", "uy-datos", "br-comite", "ue-info"].contains(x)), "{v:?}");
    let con_salud = plan(&[("situaciones", "personas", "si"), ("situaciones", "salud", "si")]);
    assert!(!ids(&uy_ar, &con_salud).contains(&"uy-sensibles") && ids(&proyecto(&["UY"], "identificables"), &con_salud).contains(&"uy-sensibles"));
    // Francia trae lo de la Unión y nada de España; Perú, solo la base internacional
    let fr = ids(&proyecto(&["FR"], "identificables"), &con_salud);
    assert!(fr.contains(&"ue-base") && !fr.iter().any(|x| x.starts_with("es-")));
    assert!(ids(&proyecto(&["PE"], "identificables"), &con_salud).iter().all(|x| x.starts_with("hel-") || x.starts_with("cioms-")));
    assert_eq!([lista_de("UY"), lista_de("FR"), lista_de("PE")], ["propia", "ue", "ninguna"]);
    // el orden es internacional, Unión y los países como se declararon
    let orden: Vec<&str> = exigencias(&proyecto(&["ES", "UY"], "identificables"), &con_salud).iter().map(|x| x.1.pais.as_str()).collect();
    let mut sin_repetir = orden.clone();
    sin_repetir.dedup();
    assert_eq!(sin_repetir, ["INT", "UE", "ES", "UY"]);
}

#[test]
fn la_hoja_dice_lo_que_hay_y_marca_lo_que_falta() {
    let p = proyecto(&["UY", "CO"], "anonimos");
    let plan = plan(&[("situaciones", "personas", "si"), ("hoja", "tareas", "Contestar una encuesta"), ("hoja", "duracion", "20 minutos"), ("hoja", "comite.UY", "Comité de ejemplo, dictamen 12")]);
    let md = |x: &str, q: Quien, en: bool| markdown(&hoja::consentimiento(&p, &plan, x, q, en));
    let uy = md("UY", Quien::Participante, false);
    assert!(uy.contains("Contestar una encuesta. Duración: 20 minutos.") && uy.contains("Comité de ejemplo, dictamen 12") && uy.contains("[completar: Quién dirige la investigación]"), "{uy}");
    assert!(uy.contains("son anónimas") && !uy.contains("Unidad Reguladora") && uy.contains("No se paga por participar") && !uy.contains("Testigo"));
    // en Colombia firman dos testigos, y su comité sigue sin escribir
    let co = md("CO", Quien::Participante, false);
    assert!(co.contains("Testigo 2") && co.contains("[completar: Comité de ética que lo aprueba]") && !co.contains("dictamen 12"));
    assert!(md("UY", Quien::Representante, false).contains("Representante y parentesco"));
    let en = md("UY", Quien::Participante, true);
    assert!(en.contains("Taking part is voluntary") && en.contains("[to complete: Who leads the research]") && !en.contains("completar"));
    // con datos identificables: no son anónimos, hay derechos y ante quién reclamar
    let p2 = proyecto(&["UY"], "identificables");
    let t = markdown(&hoja::consentimiento(&p2, &plan, "UY", Quien::Participante, false));
    assert!(t.contains("no anónimos") && t.contains("Unidad Reguladora y de Control"));
    // en línea no se firma: se acepta
    let mut en_linea = plan.clone();
    en_linea.get_mut("situaciones").unwrap().insert("linea".into(), "si".into());
    let t = markdown(&hoja::consentimiento(&p, &en_linea, "CO", Quien::Participante, false));
    assert!(t.contains("☐ No acepto") && !t.contains("Firma |") && t.contains("Datos técnicos:"));
    assert!(markdown(&hoja::asentimiento(&p, &plan, false)).contains("tú puedes decir que no"));
    let f = hoja::faltan(&p, &plan);
    assert!(f.contains(&"comite.CO".to_string()) && !f.contains(&"comite.UY".to_string()) && !f.contains(&"tareas".to_string()) && !f.contains(&"ia".to_string()));
}

#[test]
fn el_protocolo_lleva_requisitos_normas_y_anexos() {
    let p = proyecto(&["AR", "PE"], "identificables");
    let plan = plan(&[("situaciones", "personas", "si"), ("situaciones", "menores", "si"), ("campos", "objetivos", "Saber algo\n- uno\n- dos"), ("estados", "ar-comite", "cumple"), ("donde", "ar-comite", "Anexo 2")]);
    let b = informe::todo(&p, &plan, None, None, false);
    let md = markdown(&b);
    assert!(md.contains("## Preguntas, objetivos e hipótesis") && md.contains("- uno\n- dos") && md.contains("## Personas que necesitan más protección"));
    assert!(!md.contains("## Uso de inteligencia artificial"), "lo que no se usa no se pregunta");
    assert!(md.contains("| Cumple | Anexo 2 |") && md.contains("Pendiente") && md.contains("Confirma cada punto con el comité local"));
    assert!(md.contains("## Perú") && md.contains("no tiene una lista comprobada"));
    assert!(md.contains("leídas en su fuente el 2026-12-23") && md.contains("https://www.argentina.gob.ar/"));
    assert!(md.contains("# Anexo: información y consentimiento · Argentina") && md.contains("Anexo: asentimiento del menor") && md.contains("Anexo: consentimiento de quien representa · Perú"));
    // cada tipo de investigación tiene nombre en inglés
    for t in crate::proyecto::TIPOS.iter().filter(|t| t.0 != "otra") {
        let v = informe::portada(&Proyecto { tipo: t.0.into(), ..Default::default() }, None, true, "");
        assert!(matches!(&v[2], Bloque::Tabla(f) if f[1][1] != "Not declared"), "{}", t.0);
    }
}

#[test]
fn una_version_congelada_no_cambia_y_la_siguiente_dice_por_que() {
    let con = crate::db::de_prueba("etica");
    let p = proyecto(&["UY"], "anonimos");
    assert!(congelar(&con, "prerregistro", &p, "").is_err(), "vacío no se congela");
    assert!(poner(&con, "prerregistro", "osf", "no_existe", "x").is_err() && poner(&con, "etica", "estados", "uy-comite", "quizá").is_err() && poner(&con, "etica", "estados", "uy-alcance", "cumple").is_err());
    poner(&con, "prerregistro", "osf", "hipotesis", " A predice B ").unwrap();
    let v1 = congelar(&con, "prerregistro", &p, "").unwrap();
    let (_, datos, foto) = version(&con, v1.id).unwrap();
    assert!(v1.numero == 1 && v1.huella == sha256(datos.as_bytes()) && valor(&foto.plan, "osf", "hipotesis") == "A predice B");
    assert!(congelar(&con, "prerregistro", &p, "porque sí").is_err(), "sin cambios no hay versión nueva");
    poner(&con, "prerregistro", "osf", "muestra", "300").unwrap();
    assert!(congelar(&con, "prerregistro", &p, " ").is_err(), "falta el motivo");
    let v2 = congelar(&con, "prerregistro", &p, "Se recalculó la muestra").unwrap();
    let (a, _, f1) = version(&con, v1.id).unwrap();
    let (b, _, f2) = version(&con, v2.id).unwrap();
    let md = markdown(&informe::prerregistro(&p, &f2.plan, Some(&b), Some(&(a, f1)), false));
    assert!(md.contains("Cambios respecto de la versión 1") && md.contains("Se recalculó la muestra") && md.contains("| Tamaño de la muestra |  | 300 |") && md.contains(&v2.huella), "{md}");
    assert!(md.contains("### Hipótesis (Hypotheses)"));
    assert!(enlazar(&con, v2.id, "osf.io/x").is_err() && enlazar(&con, v2.id, "https://osf.io/abcde").is_ok() && enlazar(&con, 99, "").is_err());
    // lo que se toca por fuera se nota
    con.execute("UPDATE planes_congelados SET datos=replace(datos, 'A predice B', 'B predice A') WHERE id=?", [v1.id]).unwrap();
    assert!(version(&con, v1.id).unwrap_err().1.contains("no coincide con su huella"));
}
