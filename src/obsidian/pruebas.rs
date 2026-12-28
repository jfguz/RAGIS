use super::*;

fn nota(cuerpo: &str) -> Nota {
    Nota {
        ruta: "Artículos/steger2006.md".into(),
        propiedades: vec![("title", Valor::Texto("El «sentido»: \"medida\" y\nescala".into())), ("year", Valor::Numero(2006)), ("tags", Valor::Lista(vec!["artículo".into(), "escalas".into()]))],
        cuerpo: cuerpo.into(),
        al_final: "## Mis notas\n".into(),
        solo_crear: false,
    }
}

#[test]
fn renovar_respeta_lo_de_la_persona() {
    let a = nueva(&nota("# Uno\n\nVersión primera"));
    assert!(a.starts_with("---\ntitle: \"El «sentido»: \\\"medida\\\" y\\nescala\"\nyear: 2006\ntags:\n  - \"artículo\"\n"), "{a}");
    // sin cambios en RAGIS ni en la nota, el archivo queda igual
    assert_eq!(renovar(&a, &nota("# Uno\n\nVersión primera"), "2026-12-23").unwrap(), a);
    // la persona añade una propiedad, una etiqueta y sus notas, y cambia el orden
    let suya = a.replace("year: 2006\n", "year: 2006\nmi_valoracion: 5\n").replace("  - \"escalas\"\n", "  - \"escalas\"\n  - tesis\n").replace("## Mis notas", "## Mis notas\n\nEsto es mío, y enlaza a [[otra]].");
    let b = renovar(&suya, &nota("# Uno\n\nVersión segunda"), "2026-12-23").unwrap();
    assert!(b.contains("mi_valoracion: 5\n") && b.contains("  - \"tesis\"\n") && b.contains("Esto es mío, y enlaza a [[otra]]."), "{b}");
    assert!(b.contains("Versión segunda") && !b.contains("Versión primera") && !b.contains("Lo que cambiaste"));
    assert_eq!(b.matches(INICIO).count(), 1);
    assert_eq!(renovar(&b, &nota("# Uno\n\nVersión segunda"), "2026-12-23").unwrap(), b);
}

#[test]
fn lo_escrito_dentro_no_se_pierde() {
    let a = nueva(&nota("Texto de RAGIS")).replace("Texto de RAGIS", "Texto de RAGIS\ny una frase de la persona");
    let b = renovar(&a, &nota("Texto nuevo"), "2026-12-23").unwrap();
    assert!(b.contains("## Lo que cambiaste dentro de la parte de RAGIS (2026-12-23)") && b.contains("y una frase de la persona") && b.contains("Texto nuevo"));
    // la segunda vez ya no se repite
    assert_eq!(renovar(&b, &nota("Texto nuevo"), "2026-12-24").unwrap(), b);
}

#[test]
fn lo_ajeno_no_se_toca() {
    assert!(renovar("# Una nota de la persona con el mismo nombre", &nota("x"), "").is_err());
    let rota = nueva(&nota("x")).replace(FIN, "");
    assert!(renovar(&rota, &nota("y"), "").is_err());
    // con los finales de línea de Windows también se reconoce
    assert!(renovar(&nueva(&nota("x")).replace('\n', "\r\n"), &nota("y"), "").unwrap().contains("\ny\n"));
}

#[test]
fn escribe_en_la_carpeta_y_no_borra_nada() {
    let raiz = std::env::temp_dir().join(format!("rr-obsidian-{}", crate::util::unico()));
    std::fs::create_dir_all(&raiz).unwrap();
    let ajena = Nota { ruta: "Artículos/frankl1946.md".into(), ..nota("b") };
    let tabla = Nota { ruta: "Artículos.base".into(), cuerpo: "views: []".into(), solo_crear: true, ..Default::default() };
    assert_eq!(a_carpeta(&raiz, &[nota("a"), ajena.clone(), tabla.clone()], "").unwrap().nuevas, 3);
    std::fs::write(raiz.join("RAGIS/Artículos/frankl1946.md"), "nota de la persona").unwrap();
    std::fs::write(raiz.join("RAGIS/Artículos.base"), "views: [mía]").unwrap();
    let i = a_carpeta(&raiz, &[nota("a2"), ajena, tabla.clone()], "").unwrap();
    assert_eq!((i.nuevas, i.renovadas, i.iguales, i.saltadas.len()), (0, 1, 1, 1));
    assert_eq!(std::fs::read_to_string(raiz.join("RAGIS/Artículos/frankl1946.md")).unwrap(), "nota de la persona");
    let otra = Nota { ruta: "Artículos/hill2014.md".into(), ..nota("c") };
    assert_eq!(a_carpeta(&raiz, &[otra, tabla], "").unwrap().sobran, ["Artículos/steger2006.md"]);
    assert!(raiz.join("RAGIS/Artículos/steger2006.md").exists());
    assert!(a_carpeta(Path::new("relativa"), &[], "").is_err());
    std::fs::remove_dir_all(&raiz).unwrap();
}

#[test]
fn nombres_y_etiquetas_validos() {
    assert_eq!(contenido::nombre("Sentido: ¿qué es? [a/b]"), "Sentido ¿qué es a b");
    assert_eq!(contenido::nombre("///"), "sin nombre");
    assert_eq!(contenido::etiqueta(" salud mental, 2ª "), Some("salud-mental-2ª".into()));
    assert_eq!(contenido::etiqueta("2024"), None);
}

/// Lo que escribe un artículo se lee como texto: ni imágenes de internet, ni HTML, ni código para un complemento.
#[test]
fn un_articulo_no_mete_marcas_en_la_nota() {
    let c = crate::db::de_prueba("obsidian-marcas");
    let malo = r#"<img src="https://malo.invalid/a.png"> ![](https://malo.invalid/b.png) \![x](https://malo.invalid/c) \<iframe src=x> [clic](obsidian://malo) ```dataviewjs alert(1)``` `= 1+1` ~~~js %%% [[Otra]] ![[Otra]] p < .05 y n <30"#;
    c.execute("INSERT INTO documentos(id,tipo,titulo,autores,resumen,propio,creado,modificado,notas) VALUES (1,'texto',?1,?1,?1,0,0,0,'')", [malo]).unwrap();
    c.execute("INSERT INTO recortes(id,doc_id,pagina,texto,nota,creado) VALUES (1,1,4,?1,'',0)", [malo]).unwrap();
    c.execute("INSERT INTO ideas(doc_id,tipo,idea,cita,pagina,estado,creada) VALUES (1,'hallazgo',?1,?1,7,'aceptada',0)", [malo]).unwrap();
    let v = notas(&c, "bge-m3", "http://127.0.0.1:19991/", false).unwrap();
    let cuerpo = &v[0].cuerpo;
    assert!(cuerpo.matches("malo.invalid").count() >= 12, "{cuerpo}");
    // lo que quede sin escapar: se quitan los pares «\x», que Obsidian enseña tal cual
    let mut suelto = String::new();
    let mut x = cuerpo.chars();
    while let Some(k) = x.next() {
        if k == '\\' { x.next(); } else { suelto.push(k); }
    }
    for marca in ["<img", "<iframe", "![", "](h", "](o", "`", "~~", "%%", "[[Otra"] {
        let suyo = marca == "](h" || marca == "![";
        let n = suelto.matches(marca).count();
        assert!(n == 0 || suyo && suelto.matches("](http://127.0.0.1:19991/#documento/1)").count() + suelto.matches("> [!").count() >= n, "queda {marca}: {cuerpo}");
    }
    assert!(cuerpo.contains("p < .05 y n <30"));
}

#[test]
fn la_biblioteca_entera() {
    let c = crate::db::de_prueba("obsidian");
    c.execute_batch(
        "INSERT INTO documentos(id,tipo,titulo,autores,anio,doi,doi_estado,etiquetas,propio,creado,modificado,notas) VALUES
         (1,'texto','Uno','Paz, Ana',2019,'10.1/a','verificado','salud mental, tesis',0,0,0,'Leer otra vez'),(2,'referencia','Dos','Paz, Ana',2019,'','','',0,0,0,''),(3,'texto','Entrevista a P1','',NULL,'','','',1,0,0,'');
         UPDATE documentos SET libro='{\"traductores\":\"Cortés, Helena\",\"anio_original\":\"1946\"}' WHERE id=1;
         INSERT INTO recortes(id,doc_id,pagina,texto,nota,creado) VALUES (1,1,4,'Una frase subrayada.','mi nota',0),(2,3,1,'Lo que dijo P1.','',0);
         INSERT INTO codigos(id,nombre,descripcion,color,creado) VALUES (1,'Soledad','Qué es','0',0);
         INSERT INTO recorte_codigos(recorte_id,codigo_id) VALUES (1,1),(2,1);
         INSERT INTO ideas(doc_id,tipo,idea,cita,pagina,estado,creada) VALUES (1,'hallazgo','Va con menos soledad.','Se asocia con menos soledad.',7,'aceptada',0);",
    )
    .unwrap();
    let v = notas(&c, "bge-m3", "http://127.0.0.1:19991/", false).unwrap();
    let rutas: Vec<&str> = v.iter().map(|n| n.ruta.as_str()).collect();
    assert_eq!(rutas, ["Artículos/paz2019.md", "Artículos/paz2019a.md", "Códigos/Soledad.md", "Índice.md", "Artículos.base", "Mapa de la literatura.canvas"]);
    let t = nueva(&v[0]);
    for x in ["translators: \"Cortés, Helena\"", "original_year: \"1946\"", "citekey: \"paz2019\"", "identifier: \"doi-verificado\"", "  - \"salud-mental\"", "> «Se asocia con menos soledad.» (p. 7)", "Códigos: [[Soledad]]", "mi nota", "#documento/1", "Leer otra vez"] {
        assert!(t.contains(x), "falta {x} en {t}");
    }
    assert!(nueva(&v[1]).contains("Sin DOI ni otro identificador comprobable."));
    // los datos propios no salen, ni siquiera por el código que comparten
    assert!(v.iter().all(|n| !nueva(n).contains("P1")));
    // las claves no cambian aunque se corrija el año
    c.execute("UPDATE documentos SET anio=2020 WHERE id=1", []).unwrap();
    assert_eq!(notas(&c, "bge-m3", "", true).unwrap()[0].ruta, "Articles/paz2019.md");
    assert!(a_zip(&v).unwrap().len() > 500);
}
