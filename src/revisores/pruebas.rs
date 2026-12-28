use super::*;

const CARTA: &str = "Reviewer 1\n1. The sample is small (n = 48).\n2. The authors claim that purpose reduces mortality, but the design is cross-sectional.\n3. Cite Steger.\n\nReviewer 2\nThe scale is not described.";

fn base() -> (Connection, i64) {
    let mut con = crate::db::de_prueba("revisores");
    let id = crear(&mut con, "Propósito y mortalidad", "en", CARTA).unwrap();
    (con, id)
}

fn claves(con: &Connection, id: i64) -> Vec<String> {
    comentarios(con, id).unwrap().iter().map(Comentario::clave).collect()
}

#[test]
fn se_corrige_como_quedo_partida() {
    let (mut con, id) = base();
    assert_eq!(claves(&con, id), ["R1.1", "R1.2", "R1.3", "R2.1"]);
    let v = comentarios(&con, id).unwrap();
    arreglar(&mut con, v[1].id, "partir", "but the design").unwrap();
    assert_eq!(claves(&con, id), ["R1.1", "R1.2", "R1.3", "R1.4", "R2.1"]);
    let v = comentarios(&con, id).unwrap();
    assert_eq!(v[2].texto, "but the design is cross-sectional.");
    arreglar(&mut con, v[2].id, "juntar", "").unwrap();
    arreglar(&mut con, v[4].id, "revisor", "R1").unwrap();
    assert_eq!(claves(&con, id), ["R1.1", "R1.2", "R1.3", "R1.4"]);
    assert!(comentarios(&con, id).unwrap()[1].texto.contains("mortality,\n\nbut the design"));
    assert!(arreglar(&mut con, v[0].id, "juntar", "").is_err() && arreglar(&mut con, v[0].id, "revisor", "X9").is_err() && arreglar(&mut con, v[0].id, "partir", "1. The").is_err());
    // con respuesta no se junta: se perdería
    let mut c = comentarios(&con, id).unwrap().remove(1);
    c.respuesta = "We rephrased it.".into();
    guardar(&con, c.id, &c).unwrap();
    assert!(arreglar(&mut con, c.id, "juntar", "").is_err());
    assert!(crear(&mut con, "x", "en", "  ").is_err());
}

#[test]
fn lo_que_falta_en_cada_respuesta() {
    let (con, id) = base();
    let mut c = comentarios(&con, id).unwrap().remove(1);
    let que = |c: &Comentario, d: &str| faltas(c, d).into_iter().map(|x| x.0).collect::<Vec<_>>();
    assert_eq!(que(&c, ""), ["sin_respuesta", "sin_accion"]);
    c.accion = "suavizar".into();
    c.propuesta = "We rephrased the claim.".into();
    assert_eq!(que(&c, ""), ["propuesta_sin_aceptar", "cambio_sin_senalar"]);
    c.respuesta = "We rephrased the claim; the association held in 312 participants.".into();
    c.cambios = vec![Cambio { apartado: "Discussion".into(), antes: "Purpose reduces mortality.".into(), despues: "Purpose was associated with lower mortality.".into() }];
    assert_eq!(faltas(&c, "# Discussion\nPurpose was associated with lower mortality."), [("cifra_sin_origen", "312".to_string())]);
    c.respuesta = "We rephrased the claim.".into();
    assert!(que(&c, "Purpose was associated with lower mortality.").is_empty());
    assert_eq!(que(&c, "Purpose may lower mortality."), ["cambio_que_ya_no_esta"]);
    c.accion = "cita".into();
    assert_eq!(que(&c, ""), ["cita_sin_articulo"]);
    c.accion = "no".into();
    assert_eq!(que(&c, ""), ["desacuerdo_sin_razon"]);
    c.accion = "inventada".into();
    assert!(guardar(&con, c.id, &c).is_err());
}

#[test]
fn la_carta_lleva_cada_comentario_entero() {
    let (con, id) = base();
    let mut v = comentarios(&con, id).unwrap();
    v[1].accion = "suavizar".into();
    v[1].respuesta = "We now describe an *association*.".into();
    v[1].cambios = vec![Cambio { apartado: "Discussion".into(), antes: "a".into(), despues: "Purpose was associated with lower mortality.".into() }];
    let r = ronda(&con, id).unwrap();
    let t = crate::word::markdown(&carta::carta(&con, &r, &v).unwrap());
    for x in ["# Reviewer 1", "## R1.2", "*2. The authors claim that purpose reduces mortality, but the design is cross-sectional.*", "**Response:** We now describe an", "**Revised text** (Discussion)**:**", "> Purpose was associated with lower mortality.", "[Response missing]", "# Reviewer 2"] {
        assert!(t.contains(x), "falta {x} en\n{t}");
    }
    // un cambio que no está en la versión nueva se marca, y la carta dice que es un borrador
    assert!(t.contains("[DRAFT. Do not send it yet: still to be finished:"), "{t}");
    let mut nueva = ronda(&con, id).unwrap();
    nueva.despues = "# Discussion\nPurpose was associated with lower mortality. More studies are needed.".into();
    let con_el = crate::word::markdown(&carta::carta(&con, &nueva, &v).unwrap());
    assert!(!con_el.contains("[CHECK"), "{con_el}");
    nueva.despues = "# Discussion\nMore studies are needed.".into();
    let sin_el = crate::word::markdown(&carta::carta(&con, &nueva, &v).unwrap());
    assert!(sin_el.contains("**Revised text** (Discussion)**:** [CHECK: this text is not in the revised version]"), "{sin_el}");
    let s = crate::word::markdown(&carta::tabla(&r, &v));
    assert!(s.contains("| R1.2 |") && s.contains("Claim softened") && s.contains("Ready") && s.contains("Pending"), "{s}");
}

#[test]
fn con_notas_vacias_solo_se_dice_la_opcion_elegida() {
    let c = |accion: &str, hecho: &str| Comentario { texto: "Report the omega coefficient.".into(), accion: accion.into(), hecho: hecho.into(), ..Default::default() };
    for (a, h) in [("fuera", "Out of scope."), ("fuera", "Queda fuera de este estudio."), ("fuera", "This is out of the scope of this study."), ("no", "We prefer to keep it as it is."), ("texto", "Revised that paragraph."), ("texto", "Reescribí la discusión."), ("aclarar", "It was already in the text."), ("parcial", "Only the first part was done."), ("suavizar", "Changed as suggested."), ("cita", "Added. Thank you."), ("cita", "Lo hemos añadido, gracias."), ("aclarar", "They were already cited.")] {
        assert!(!redactar::dice_algo(&c(a, h)), "{h}");
        assert!(redactar::escueta(&c(a, h), "en").is_some_and(|b| b.escueto && !b.texto.contains("omega")), "{a}");
    }
    for (a, h) in [("analisis", "Añadimos omega."), ("no", "Alpha is enough for a one-factor scale of this length."), ("texto", "Ahora son 48."), ("parcial", "La tabla 2 se queda en el texto.")] {
        assert!(redactar::dice_algo(&c(a, h)), "{h}");
    }
    let con_cambio = Comentario { cambios: vec![Cambio { despues: "Purpose was associated with mortality.".into(), ..Default::default() }], ..c("texto", "Revised that paragraph.") };
    assert!(redactar::dice_algo(&con_cambio));
    // hay una frase fija para cada opción
    assert!(ACCIONES.iter().all(|a| redactar::escueta(&c(a.0, ""), "es").is_some()));
}

#[test]
fn el_borrador_no_dice_lo_que_nadie_anoto() {
    let mut c = Comentario { texto: "The sample is small (n = 48).".into(), hecho: "Añadimos la potencia: 0,80.".into(), accion: "texto".into(), ..Default::default() };
    assert!(redactar::se_puede(&c));
    let (t, fuera) = redactar::sin_inventos("We added a power analysis (0.80). See page 7, line 120. Recruitment reached 312 people. The sample of 48 is acknowledged as a limitation.", &c);
    assert_eq!((t.as_str(), fuera), ("We added a power analysis (0.80). The sample of 48 is acknowledged as a limitation.", 2));
    let p = redactar::peticion(&c, &[], "en");
    assert!(p.contains("QUÉ HICIERON: Cambié el texto. Añadimos la potencia") && p.contains("CAMBIOS:\n(ninguno)") && p.ends_with("en inglés."));
    c.hecho.clear();
    assert!(!redactar::se_puede(&c));
}
