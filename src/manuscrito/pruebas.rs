use super::*;

fn clases(f: &str, n: usize) -> Vec<(String, Option<i64>)> {
    citas_de(f, n)
        .into_iter()
        .flat_map(|g| g.citas)
        .map(|c| {
            (
                match c.clase {
                    Clase::Clave(k) => k,
                    Clase::Numero(n) => n.to_string(),
                    Clase::AutorAnio(a, y) => format!("{a} {y}"),
                },
                c.pagina,
            )
        })
        .collect()
}

#[test]
fn reconoce_las_formas_de_citar() {
    let s = |v: &[&str]| v.iter().map(|x| (x.to_string(), None)).collect::<Vec<_>>();
    assert_eq!(clases("El sentido protege (Steger et al., 2006; García-López & Ryff, 1989a).", 0), s(&["steger 2006", "garcia-lopez 1989"]));
    assert_eq!(clases("Steger et al. (2006) hallaron que Frankl (1946/2004) tenía razón.", 0), s(&["steger 2006", "frankl 2004"]));
    assert_eq!(clases("Ya estaba (Montaigne, 1580/2007, p. 12; Aristóteles, ca. 350 a. C./1995).", 0), vec![("montaigne 2007".into(), Some(12)), ("aristoteles 1995".into(), None)]);
    assert_eq!(leer_entrada("Frankl, V. E. (1946/2004). El hombre en busca de sentido. Herder.").unwrap().anio, Some(2004));
    assert_eq!(clases("Lo dice De la Cruz y Pérez (2010, p. 34).", 0), vec![("de la cruz".to_string() + " 2010", Some(34))]);
    assert_eq!(clases("Es así (véase Wong, 2012, pp. 3-5).", 0), vec![("wong 2012".into(), Some(3))]);
    assert_eq!(clases("Protege [@steger2006, p. 4; @ryff_1989] y @frankl1946 lo dijo.", 0), vec![("steger2006".into(), Some(4)), ("ryff_1989".into(), None), ("frankl1946".into(), None)]);
    assert_eq!(clases("Según Frankl (1946), es la motivación principal.", 0), s(&["frankl 1946"]));
    assert_eq!(citas_de("Según Frankl (1946), es la motivación principal.", 0)[0].citas[0].visible, "Frankl (1946)");
    assert_eq!(clases("Protege [1,3-5].", 9), s(&["1", "3", "4", "5"]));
    assert!(clases("El rango fue amplio [1, 3] y en 2006 (n = 2006) cambió.", 0).is_empty());
    assert!(clases("La muestra (N = 304, 2019) era pequeña.", 0).is_empty(), "{:?}", clases("La muestra (N = 304, 2019) era pequeña.", 0));
}

#[test]
fn cada_cita_con_su_tramo() {
    let f = "El propósito reduce la mortalidad en mayores (Hill, 2014), mientras que la soledad la aumenta de forma clara (Luo, 2012).";
    let g = citas_de(f, 0);
    assert_eq!(afirmacion_de(f, &g, 0), "El propósito reduce la mortalidad en mayores");
    assert_eq!(afirmacion_de(f, &g, 1), "mientras que la soledad la aumenta de forma clara.");
    // con apóstrofo, y con las tildes sueltas que deja un archivo de Mac
    for f in ["El propósito fue una vía indirecta entre la soledad y la muerte (O'Súilleabháin et al., 2026).", "El propósito fue una vía indirecta entre la soledad y la muerte (O’Su\u{301}illeabha\u{301}in et al., 2026)."] {
        assert_eq!(afirmacion_de(f, &citas_de(f, 0), 0), "El propósito fue una vía indirecta entre la soledad y la muerte.");
    }
    let f = "Steger et al. (2006) validaron el MLQ en estudiantes.";
    assert_eq!(afirmacion_de(f, &citas_de(f, 0), 0), "el estudio validaron el MLQ en estudiantes.");
}

#[test]
fn lista_de_referencias_y_emparejado() {
    let t = format!(
        "# Introducción\n\n{}\n\n# Referencias\n\nFrankl, V. E. (2004). El hombre en busca de sentido. Herder.\n\nSteger, M. F., Frazier, P., Oishi, S., & Kaler, M. (2006). The meaning in life questionnaire: Assessing the presence of and search for meaning in life. *Journal of Counseling Psychology*, 53(1), 80-93. https://doi.org/10.1037/0022-0167.53.1.80\n\n# Anexo\n\nTexto del anexo.",
        "El sentido de vida protege la salud (Steger et al., 2006). ".repeat(6)
    );
    let l = leer("tesis.md", t.as_bytes(), None).unwrap();
    assert_eq!(l.entradas.len(), 2);
    assert!(l.cuerpo.contains("Texto del anexo") && !l.cuerpo.contains("Herder"));
    assert_eq!(l.entradas[1].doi, "10.1037/0022-0167.53.1.80");
    let cita = |a: &str, y: i64| Cita { clase: Clase::AutorAnio(a.into(), y), pagina: None, visible: String::new() };
    assert_eq!(buscar_entrada(&cita("steger", 2006), &l.entradas), Some(1));
    assert_eq!(buscar_entrada(&cita("steger", 2007), &l.entradas), None);
    // apóstrofos y guiones: se escriben de muchas maneras
    let irlandes = leer_entrada("O’Súilleabháin, P. S., & García-López, A. (2026). Loneliness predicts mortality risk.").unwrap();
    assert_eq!(buscar_entrada(&cita("o'suilleabhain", 2026), &[irlandes]), Some(0));
    let g = leer_entrada("García-López, A. (2020). Un título cualquiera de prueba.").unwrap();
    assert_eq!(buscar_entrada(&cita("garcia lopez", 2020), &[g]), Some(0));
    // el título sin subtítulo basta si coinciden autor y año
    let doc = |id, titulo: &str, autores: &str, anio| biblioteca::Documento { id, titulo: titulo.into(), autores: autores.into(), anio: Some(anio), ..Default::default() };
    let docs = [doc(1, "Life story narrative intervention to enhance dignity, hope, and growth among patients receiving palliative care", "Ibrahim, Ateya", 2026), doc(2, "Otro artículo", "Ibrahim, Ateya", 2026)];
    let e = leer_entrada("Ibrahim, A. (2026). Life story narrative intervention to enhance dignity. Revista.").unwrap();
    assert_eq!(en_biblioteca(&e, &docs), Some(1));
    assert_eq!(en_biblioteca(&Entrada { anio: Some(2019), ..e }, &docs), None);
    // Vancouver
    let e = leer_entrada("3. Steger MF, Frazier P. The meaning in life questionnaire. J Couns Psychol. 2006;53(1):80-93.").unwrap();
    assert_eq!((e.clave.as_str(), e.autores.as_str(), e.anio, e.titulo.as_str()), ("3", "Steger", Some(2006), "The meaning in life questionnaire"));
}

#[test]
fn latex_y_markdown() {
    let t = latex("\\documentclass{article}\\begin{document}\\section{Método} % nota\nEl \\emph{propósito} protege \\citep[p.~4]{steger2006,ryff1989}. \\textcite{frankl1946} lo dijo: un 50\\% más.\\end{document}");
    assert!(t.contains("# Método") && t.contains("El propósito protege [@steger2006; @ryff1989, p. 4]. @frankl1946 lo dijo: un 50% más."), "{t}");
    assert!(!markdown("---\ntitle: x\n---\nHola\n```r\n@noes\n```\nfin").contains("noes"));
    assert!(pide_cita("Numerosos estudios han demostrado que el sentido protege."));
    assert!(pide_cita("El tiempo de seguimiento fue de más de veinte años en todos los estudios citados."));
    assert!(pide_cita("Most of the studies were cross-sectional."));
    for f in ["En este estudio participaron 30 personas.", "Todos los participantes firmaron el consentimiento.", "La mayoría de las personas de la muestra trabajaba."] {
        assert!(!pide_cita(f), "{f}");
    }
    assert!(admitido("Tesis.DOCX") && admitido("x.odt") && !admitido("x.rtf"));
}

#[test]
fn separa_lo_que_afirma_algo_de_lo_que_cuenta_el_trabajo() {
    use evidencia::{afirmaciones, es_afirmacion as es};
    assert!(es("El propósito en la vida se asocia con menor mortalidad en personas mayores (Hill, 2014)."));
    assert!(es("Purpose in life declines after retirement in most longitudinal cohorts [3]."));
    assert!(!es("En este capítulo se describe la muestra y el procedimiento seguido en detalle."));
    assert!(!es("Our sample was made up of retired adults living in two cities."));
    assert!(!es("¿Disminuye el propósito en la vida de las personas después de la jubilación?"));
    assert!(!es("Así lo afirman algunos (Hill, 2014; Boyle, 2010; Cohen, 2016)."));
    let v = afirmaciones("# Marco\n\nEl propósito en la vida reduce la mortalidad de las personas mayores. Sí.\n\n| a | b |\n\n- La soledad aumenta el riesgo de depresión en la vejez avanzada.");
    assert_eq!(v.len(), 2, "{v:?}");
}

#[test]
fn cuaderno_de_evidencia() {
    let v = json!({"archivo": "capitulo.docx", "fecha": 1_797_632_182i64,
        "citas": [{"estado": "respalda", "frase": "El propósito protege (Hill, 2014).", "cita": "Hill, 2014", "apoyo": "Purpose predicted lower mortality.", "pagina": 3, "doc_id": 1}, {"estado": "no_consta", "frase": "Sube siempre (Hill, 2014).", "cita": "Hill, 2014", "apoyo": "", "pagina": null, "doc_id": 1}],
        "afirmaciones": [{"frase": "El propósito protege (Hill, 2014).", "respaldos": [{"doc_id": 1, "cita": "Hill, 2014", "apoyo": "x", "pagina": 3, "citada": true}, {"doc_id": 2, "cita": "Boyle, 2010", "apoyo": "Lower risk.", "pagina": 5, "citada": false}], "contrarios": []},
            {"frase": "La soledad no importa nada en la vejez.", "respaldos": [], "contrarios": [{"doc_id": 2, "cita": "Boyle, 2010", "apoyo": "Loneliness matters.", "pagina": 6, "citada": false}]}]});
    let docs = [(1, "Hill, P.", "Purpose"), (2, "Boyle, P.", "Risk"), (3, "Otro, O.", "Nada")].map(|(id, a, t)| biblioteca::Documento { id, autores: a.into(), titulo: t.into(), anio: Some(2014), ..Default::default() });
    let m = crate::word::markdown(&cuaderno(&v, &docs, false));
    for x in ["Purpose predicted lower mortality.", "p. del PDF 3", "Boyle, 2010", "Loneliness matters.", "Sin respaldo encontrado", "Sube siempre"] {
        assert!(m.contains(x), "falta «{x}» en {m}");
    }
    let sin = m.split("Sin respaldo encontrado").nth(1).unwrap();
    assert!(sin.contains("La soledad no importa") && !sin.contains("El propósito protege") && !m.contains("Otro, O."));
    assert!(crate::word::markdown(&cuaderno(&v, &docs, true)).contains("No support found"));
}

#[test]
fn lo_que_un_articulo_cuenta_de_otros() {
    for f in [
        "Purpose was measured with the Ryff scale (α = .70) [29].",
        "Meaning is discovered, not given (May, 1953).", "Así lo sostuvo May (1953) en su obra.", "La búsqueda no siempre angustia (Marco et al., 2016).",
        "Smith et al. (2019) proposed a threshold of .70 (Nunnally, 1978) and found that purpose predicted mortality (Hill, 2014).","Higher purpose is associated with lower mortality (Hill & Turiano, 2014).", "Purpose predicts lower mortality in older [1] and younger adults [2, 5].", "Higher levels are associated with lower mortality.1–16", "Purpose lowers risk,3,4 as expected", "2016 meta-analysis reported a relative risk of 0.83 (P < 0.01).17 Although", "Un metaanálisis de 2016 encontró un riesgo relativo de 0,83.", "People with purpose have a lower mortality rate8 and better health.", "It protects against decline12,13 in later life.", "Extant work demonstrates a positive relation between life purpose and mortality.", "Los estudios previos han mostrado que el propósito protege."] {
        assert!(evidencia::de_otros(f), "{f}");
    }
    for f in [
        "The study is based on data collected at baseline (BL: March to April 2020, N=1239) and year 3 follow-up (Y3: March to May 2023, N=286).", "Los datos se recogieron en dos momentos (de marzo a mayo de 2021).", "Data were collected in the spring (May 2020) and at Baseline (2006).",
        "Each item, which is linked to the definition of life purpose [29], was rated on a 7-point scale and the overall index (α = .35) was computed by summing these values.",
        "El propósito se evaluó con el PIL (Crumbaugh y Maholick, 1964), con un alfa de 0,88 en esta muestra.",
        "For the overall scale, Cronbach’s alpha was .82, which remained above the commonly accepted threshold of .70 (Nunnally, 1978).",
        "El alfa fue de 0,76, por encima del punto de corte recomendado [12].","The association was significant (r = .42, p < .001).", "Participaron 304 personas de 65,5 años de media.", "La escala tiene 20 ítems [IC 95 %: 0,81; 0,90].", "Our findings agree with previous studies on purpose.", "Purpose at wave2 predicted depression at wave3 (β = .12).", "Se eliminó el ítem15 y el modelo2 ajustó mejor.", "The PIL10 and GAD7 scores were related.", "As shown in Table 3 (Model 1),2 purpose at Wave 1 was inversely associated with allostatic load (95% CI: −0.15383, −0.03217).", "In line with previous studies, we found lower mortality.", "Our results extend prior work showing that purpose matters."] {
        assert!(!evidencia::de_otros(f), "{f}");
    }
}

#[test]
fn el_segundo_apellido_dice_cual_es() {
    let v = [citas::leer_entrada("Liu, Y., Yan, Q., et al. (2026). Mindfulness for children with ADHD. Frontiers in Psychology."), citas::leer_entrada("Liu, C., Zhang, H., et al. (2026). Screws fixation of femoral neck fracture. PloS one.")].map(Option::unwrap);
    let cual = |t: &str| buscar_entrada(&citas::partes_autor(t)[0], &v);
    assert_eq!((cual("Liu, Zhang et al., 2026"), cual("Liu, Yan et al., 2026"), cual("Liu et al., 2026"), cual("Liu et al., 2025")), (Some(1), Some(0), Some(0), None));
}
