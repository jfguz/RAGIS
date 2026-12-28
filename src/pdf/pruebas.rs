use super::*;

/// PDF mínimo de varias páginas con texto real (Helvetica), para pruebas sin archivos externos.
pub fn pdf_de_prueba(paginas: &[Vec<(f32, &str)>]) -> Vec<u8> {
    let contenido = |ls: &Vec<(f32, &str)>| {
        let mut y = 760.0;
        let mut c = String::new();
        for (tam, t) in ls {
            y -= tam * 1.25;
            if !t.is_empty() {
                c.push_str(&format!("BT /F1 {tam} Tf 72 {y} Td ({}) Tj ET\n", t.replace('(', "\\(").replace(')', "\\)")));
            }
        }
        c
    };
    pdf_de_contenidos(&paginas.iter().map(contenido).collect::<Vec<_>>())
}

/// PDF con esos contenidos de página, tal cual.
fn pdf_de_contenidos(paginas: &[String]) -> Vec<u8> {
    let mut objetos: Vec<String> = vec!["<< /Type /Catalog /Pages 2 0 R >>".into()];
    let hijos: Vec<String> = (0..paginas.len()).map(|i| format!("{} 0 R", 4 + i * 2)).collect();
    objetos.push(format!("<< /Type /Pages /Kids [{}] /Count {} >>", hijos.join(" "), paginas.len()));
    objetos.push("<< /Type /Font /Subtype /Type1 /BaseFont /Helvetica /Encoding /WinAnsiEncoding >>".into());
    for (i, c) in paginas.iter().enumerate() {
        objetos.push(format!("<< /Type /Page /Parent 2 0 R /MediaBox [0 0 612 792] /Resources << /Font << /F1 3 0 R >> >> /Contents {} 0 R >>", 5 + i * 2));
        objetos.push(format!("<< /Length {} >>\nstream\n{c}endstream", c.len()));
    }
    let mut s = String::from("%PDF-1.4\n");
    let mut pos = vec![];
    for (i, o) in objetos.iter().enumerate() {
        pos.push(s.len());
        s.push_str(&format!("{} 0 obj\n{o}\nendobj\n", i + 1));
    }
    let x = s.len();
    s.push_str(&format!("xref\n0 {}\n0000000000 65535 f \n", objetos.len() + 1));
    pos.iter().for_each(|p| s.push_str(&format!("{p:010} 00000 n \n")));
    s.push_str(&format!("trailer << /Size {} /Root 1 0 R >>\nstartxref\n{x}\n%%EOF", objetos.len() + 1));
    s.into_bytes()
}

/// Artículo de tres páginas con cabecera repetida, secciones y referencias.
pub fn articulo() -> Vec<u8> {
    let cab = (8.0, "Journal of Purpose Studies 12 (2024)");
    pdf_de_prueba(&[
        vec![cab, (18.0, ""), (18.0, "Purpose in life and memory in"), (18.0, "retired adults of Uruguay"), (10.0, ""), (10.0, "https://doi.org/10.5555/proposito.2024.7"), (10.0, ""), (12.0, "Abstract"),
             (10.0, "We studied purpose in life in 304 retired adults during ten years."), (10.0, "Higher purpose predicted better memory scores at follow-up."), (10.0, ""), (12.0, "1. Introduction"),
             (10.0, "Purpose in life is a sense of direction that organizes goals and be-"), (10.0, "haviour across the life span of people.")],
        vec![cab, (18.0, ""), (12.0, "2. Methods"), (10.0, "Participants were 304 retired adults living in Montevideo and Salto."), (10.0, "The Purpose in Life Test showed an alpha of 0.48 in this sample."), (10.0, ""), (12.0, "3. Results"),
             (10.0, "Purpose was not associated with mortality after adjusting for health.")],
        vec![cab, (18.0, ""), (12.0, "References"), (10.0, "Krause, N. (2009). Meaning in life and mortality. Journals of Gerontology."), (10.0, "Frankl, V. (1946). Man's search for meaning. Beacon Press, Boston.")],
    ])
}

#[test]
fn paginas_secciones_titulo_y_sin_cabeceras() {
    assert!(disponible(), "falta .herramientas/pdfium/libpdfium");
    let ps = leer(&articulo()).unwrap();
    assert_eq!(ps.len(), 3);
    let e = estructura(&ps);
    assert_eq!(e.titulo, "Purpose in life and memory in retired adults of Uruguay");
    assert!(e.resumen.starts_with("We studied purpose"), "{}", e.resumen);
    assert!(e.inicio.contains("10.5555/proposito.2024.7"));
    assert!(e.cuerpo.contains("goals and behaviour"), "{}", e.cuerpo);
    assert!(!e.cuerpo.contains("Journal of Purpose Studies"), "{}", e.cuerpo);
    let t = crate::texto::trocear(&e.cuerpo, 900);
    assert!(t.iter().all(|p| p.pagina.is_some() && !p.texto.contains("Krause")), "{:?}", t.iter().map(|p| &p.texto).collect::<Vec<_>>());
    let m = t.iter().find(|p| p.texto.contains("alpha of 0.48")).unwrap();
    assert_eq!((m.pagina, m.seccion.as_str()), (Some(2), "Método"));
    assert!(t.iter().any(|p| p.seccion == "Resultados" && p.pagina == Some(2)));
}

#[test]
fn dibuja_y_localiza() {
    let b = articulo();
    let j = dibujar(&b, 1, 600).unwrap();
    assert_eq!(&j[..2], &[0xff, 0xd8]);
    assert!(dibujar(&b, 9, 600).is_err());
    let z = zonas(&b, 2, "Participants were 304 retired adults living in Montevideo and Salto. The Purpose in Life Test showed an alpha of 0.48").unwrap();
    assert_eq!(z.len(), 2, "{z:?}");
    assert!(z.iter().all(|r| r.x > 0.05 && r.x + r.ancho <= 1.0 && r.y > 0.0 && r.y < 0.4));
    // el final corto del texto («Life») también se marca, y el renglón se lee entero y en su sitio
    let entero = zonas(&b, 2, "Participants were 304 retired adults living").unwrap();
    let r = super::zonas::renglones(&b, 2).unwrap();
    let suyo = r.iter().find(|x| x.t.contains("Participants were 304 retired adults living")).unwrap();
    assert!(entero[0].ancho > suyo.zona.ancho * 0.3 && (entero[0].x - suyo.zona.x).abs() < 0.01 && (entero[0].y - suyo.zona.y).abs() < 0.01, "{entero:?} {suyo:?}");
    assert!(zonas(&b, 2, "texto que no aparece en esta página de ningún modo").unwrap().is_empty());
    assert!(leer(b"no es un pdf").is_err());
}

#[test]
fn nombres_de_seccion() {
    for (t, s) in [("1. Introduction", "Introducción"), ("2 | MATERIALS AND METHODS", "Método"), ("Referencias bibliográficas", "Referencias"), ("IV. Discusión", "Discusión"), ("RESULTS", "Resultados")] {
        assert_eq!(seccion_conocida(t), Some(s), "{t}");
    }
    assert_eq!(seccion_conocida("Results of the first study were clear"), None);
    assert_eq!(cabeza_en_linea("Abstract: We studied it.").unwrap(), ("Resumen", "We studied it."));
    assert!(cabeza_en_linea("Dr. Frankl").is_none());
}

/// Una página con texto en posiciones exactas y líneas horizontales: (x, y desde arriba, tamaño, texto) y (x0, x1, y).
fn pagina_con_tabla(textos: &[(f32, f32, f32, &str)], lineas: &[(f32, f32, f32)]) -> Vec<Pagina> {
    let mut c = String::new();
    for (x, y, tam, t) in textos {
        c.push_str(&format!("BT /F1 {tam} Tf {x} {} Td ({}) Tj ET\n", 792.0 - y, t.replace('(', "\\(").replace(')', "\\)")));
    }
    for (a, b, y) in lineas {
        c.push_str(&format!("0.5 w {a} {0} m {b} {0} l S\n", 792.0 - y));
    }
    leer(&pdf_de_contenidos(&[c])).unwrap()
}

const PROSA: &str = "The sample was followed for ten years and every participant gave written consent before the study.";

#[test]
fn tabla_con_lineas_cabecera_de_dos_pisos_y_nota() {
    let mut t = vec![(72.0, 100.0, 10.0, PROSA), (72.0, 114.0, 10.0, PROSA), (72.0, 140.0, 10.0, "Table 2. Purpose in life and memory"), (230.0, 160.0, 9.0, "Model 1"), (400.0, 160.0, 9.0, "Model 2"),
                     (72.0, 175.0, 9.0, "Predictor"), (200.0, 175.0, 9.0, "HR"), (270.0, 175.0, 9.0, "p"), (370.0, 175.0, 9.0, "HR"), (440.0, 175.0, 9.0, "p")];
    let filas = [("Age", "1.10", "<.001", "1.09", "<.001"), ("Sex (female)", "0.74", ".002", "0.81", ".010"), ("Purpose in life", "0.85", ".030", "0.92", ".210"), ("Education", "0.94", ".040", "0.95", ".050")];
    for (i, f) in filas.iter().enumerate() {
        let y = 192.0 + i as f32 * 13.0;
        t.extend([(72.0, y, 9.0, f.0), (200.0, y, 9.0, f.1), (270.0, y, 9.0, f.2), (370.0, y, 9.0, f.3), (440.0, y, 9.0, f.4)]);
    }
    t.extend([(72.0, 252.0, 8.0, "Note. HR = hazard ratio."), (72.0, 290.0, 10.0, PROSA), (72.0, 304.0, 10.0, PROSA)]);
    let p = pagina_con_tabla(&t, &[(72.0, 500.0, 148.0), (195.0, 320.0, 163.0), (365.0, 490.0, 163.0), (72.0, 500.0, 180.0), (72.0, 500.0, 238.0)]);
    let tabla = &p[0].tablas[0];
    assert_eq!(tabla.leyenda, "Table 2. Purpose in life and memory");
    assert_eq!(tabla.cabecera, ["Predictor", "Model 1 HR", "Model 1 p", "Model 2 HR", "Model 2 p"]);
    assert_eq!(tabla.filas[2], ["Purpose in life", "0.85", ".030", "0.92", ".210"]);
    assert_eq!((tabla.filas.len(), tabla.nota.as_str()), (4, "Note. HR = hazard ratio."));
    // el texto corrido queda sin la tabla, y la tabla va entre los dos párrafos
    assert!(p[0].lineas.iter().all(|l| !l.texto.contains("0.85")));
    let e = estructura(&p);
    let (a, b, c) = (e.cuerpo.find("ten years").unwrap(), e.cuerpo.find("| Purpose in life | 0.85 |").unwrap(), e.cuerpo.rfind("ten years").unwrap());
    assert!(a < b && b < c, "{}", e.cuerpo);
    let v = crate::texto::trocear(&e.cuerpo, 1200);
    let suyo = v.iter().find(|p| p.texto.contains("| 0.85 |")).unwrap();
    assert!(suyo.texto.starts_with("Table 2.") && suyo.texto.ends_with("hazard ratio.") && !suyo.texto.contains("written consent"));
}

#[test]
fn tabla_sin_lineas_y_filas_de_varios_renglones() {
    let mut t = vec![(72.0, 100.0, 10.0, "Tabla 1. Instrumentos utilizados"), (72.0, 122.0, 10.0, "Escala"), (220.0, 122.0, 10.0, "Muestra"), (340.0, 122.0, 10.0, "Alfa")];
    for (i, f) in [("PIL", "304", ".89"), ("MLQ", "210", ".85"), ("Ryff", "998", ".91"), ("SWLS", "120", ".80")].iter().enumerate() {
        let y = 138.0 + i as f32 * 14.0;
        t.extend([(72.0, y, 10.0, f.0), (220.0, y, 10.0, f.1), (340.0, y, 10.0, f.2)]);
    }
    t.extend([(72.0, 230.0, 10.0, PROSA), (72.0, 244.0, 10.0, PROSA), (72.0, 258.0, 10.0, PROSA)]);
    let p = pagina_con_tabla(&t, &[]);
    assert_eq!((p[0].tablas[0].cabecera.join("/"), p[0].tablas[0].filas.len()), ("Escala/Muestra/Alfa".to_string(), 4));
    // «Table 1 shows…» habla de la tabla: no es un título
    assert!(tablas::etiqueta("Table 1 shows the results").is_none() && tablas::etiqueta("Table 3). Then").is_none());
    assert_eq!(tablas::etiqueta("Cuadro IV. Edades"), Some(("IV", "Edades")));
}

#[test]
fn sin_tablas_no_se_inventa_ninguna() {
    assert!(leer(&articulo()).unwrap().iter().all(|p| p.tablas.is_empty()));
    let t: Vec<(f32, f32, f32, &str)> = (0..20).map(|i| (72.0, 100.0 + i as f32 * 14.0, 10.0, if i == 5 { "Table 4 shows that purpose predicted memory in every model that was tested in this study." } else { PROSA })).collect();
    let p = pagina_con_tabla(&t, &[(72.0, 540.0, 90.0), (72.0, 540.0, 400.0)]);
    assert!(p[0].tablas.is_empty(), "{:?}", p[0].tablas);
}
