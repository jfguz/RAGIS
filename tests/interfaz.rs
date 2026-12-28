//! La interfaz se sirve tal cual, sin compilar: estas pruebas cuidan lo que un compilador habría visto.
use std::collections::BTreeSet;
use std::path::Path;

fn archivos(carpeta: &str, ext: &str) -> Vec<(String, String)> {
    let mut v: Vec<(String, String)> = std::fs::read_dir(Path::new(env!("CARGO_MANIFEST_DIR")).join("web").join(carpeta))
        .unwrap()
        .flatten()
        .filter(|e| e.path().extension().is_some_and(|x| x == ext))
        .map(|e| (format!("{carpeta}/{}", e.file_name().to_string_lossy()), std::fs::read_to_string(e.path()).unwrap()))
        .collect();
    v.sort();
    v
}

fn todo_js() -> Vec<(String, String)> {
    let mut v = archivos("js", "js");
    v.extend(archivos("vistas", "js"));
    v
}

#[test]
fn todo_texto_de_la_interfaz_tiene_traduccion() {
    let en: serde_json::Value = serde_json::from_str(include_str!("../web/idiomas/en.json")).unwrap();
    let uno = regex::Regex::new(r"(?:^|[^\w.])t\(\s*'((?:[^'\\\n]|\\.)*)'").unwrap();
    let dos = regex::Regex::new(r"(?:^|[^\w.])tn\((?:[^,()]|\([^()]*\))+,\s*'((?:[^'\\\n]|\\.)*)',\s*'((?:[^'\\\n]|\\.)*)'").unwrap();
    // lo que llega a t() por una variable: rótulos con mayúscula inicial o de varias palabras, y los de ['tipo', 'rótulo']
    let cadena = regex::Regex::new(r"'((?:[^'\\\n]|\\.)*)'").unwrap();
    let pareja = regex::Regex::new(r"\['[a-z]*',\s*'([^'\\]+)'\]").unwrap();
    let rotulo = regex::Regex::new(r"^[A-ZÁÉÍÓÚÑ¿][a-záéíóúñü]{2,}(?:[ ,.:].*)?$|^[a-záéíóúñü]+,? [a-záéíóúñü]+(?:[ ,(].*)?$|^[A-Z]{2,} [a-z]{3}").unwrap();
    const NO_SON: &[&str] = &["AbortError", "Enter", "Escape", "Arrow", "Home", "End", "checkbox", "input, select, textarea", "Files", "Content-Type", "Crossref", "Scopus", "Web of Science", "Open Library", "Europe PMC", "Embase", "Redalyc", "Dialnet", "Google Scholar", "Cochrane CENTRAL", "Pandoc, Zotero", "Zotero, Mendeley, EndNote, Rayyan", "PRISMA", "chapter conference", "chapter conference thesis", "book chapter", "book chapter report", "book chapter conference report", "book chapter thesis conference report", "thesis report", "en curso", "contenido entrada", "btn mini", "btn primario", "btn mini fantasma", "btn mini fantasma icono", "btn icono sin-borde", "Helvetica, Arial, sans-serif", "Shift",
                              "sentido de vida en adultos mayores", "meaning in life in older adults",
                              // nombres propios de los créditos; la bienvenida ofrece cada idioma en ese idioma
                              "Leer esto en español", "Read this in English", "Candle, Tokenizers", "Citation Style Language", "Corporation for Digital Scholarship", "Zotero", "Consensus", "Elicit", "Florian Höller", "Gaorui Zhang", "Hayagriva", "Hugging Face", "Jeff Muizelaar", "Lukas Jung", "Luke McGuinness", "Philip Deljanov", "Stylianos Serghiou", "Python, NumPy, SciPy, statsmodels", "Symphonia", "Tesseract", "Tesseract OCR", "The PDFium Authors (Google)", "Tokio Contributors", "Tokio, Axum", "Typst", "Unpaywall", "Web", "Yves Rosseel"];
    let mut faltan = BTreeSet::new();
    for (f, s) in todo_js() {
        let sueltos = cadena.captures_iter(&s).map(|c| c[1].to_string()).filter(|x| rotulo.is_match(x) && !x.contains(['<', '#', '=']) && !x.starts_with("Frankl, V. E.") && !NO_SON.contains(&x.as_str()));
        for x in sueltos.chain(pareja.captures_iter(&s).map(|c| c[1].to_string()).filter(|x| x.chars().count() > 4 && !matches!(x.as_str(), "conference" | "alerta" | "reloj" | "recortes" | "apartado" | "objetivo" | "operacional") && x.chars().all(|c| c.is_alphabetic() || c == ' '))) {
            let clave = x.replace("\\'", "'").replace("\\n", "\n");
            if en.get(&clave).is_none() {
                faltan.insert(format!("{f}: {clave}"));
            }
        }
        for c in uno.captures_iter(&s).chain(dos.captures_iter(&s)) {
            for m in c.iter().skip(1).flatten() {
                let clave = m.as_str().replace("\\'", "'").replace("\\n", "\n");
                if en.get(&clave).is_none() {
                    faltan.insert(format!("{f}: {clave}"));
                }
            }
        }
    }
    assert!(faltan.is_empty(), "sin traducir en web/idiomas/en.json:\n{}", faltan.into_iter().collect::<Vec<_>>().join("\n"));
}

/// Las columnas de serie de la matriz las pone el servidor y las traduce la interfaz.
#[test]
fn las_columnas_de_la_matriz_tienen_traduccion() {
    let en: serde_json::Value = serde_json::from_str(include_str!("../web/idiomas/en.json")).unwrap();
    for c in rust_ragis::matriz::columnas_de_serie() {
        assert!(en.get(&c.nombre).is_some(), "{}", c.nombre);
    }
    use rust_ragis::mapa::categorias::{de_lista, DISENO, PAIS, POBLACION};
    for c in [DISENO, POBLACION, PAIS].into_iter().flat_map(de_lista) {
        assert!(en.get(&c.nombre).is_some(), "{}", c.nombre);
    }
    for (_, x) in rust_ragis::tesis::DE_VARIABLE.iter().chain(rust_ragis::tesis::DE_METODO) {
        assert!(en.get(*x).is_some(), "{x}");
    }
    for p in rust_ragis::matriz::plantillas() {
        for x in [p.nombre, p.nota].into_iter().map(String::from).chain(p.columnas.into_iter().map(|c| c.nombre)) {
            assert!(en.get(&x).is_some(), "{x}");
        }
    }
    // por qué un estudio no entra en el metaanálisis
    use rust_ragis::metaanalisis::{efecto, guardados::MEDIDAS, Estudio};
    let (v, n) = (Some(1.0), None);
    for m in MEDIDAS {
        for e in [Estudio::default(), Estudio { r: Some(0.1), n: v, n1: v, estimacion: v, li: n, ..Default::default() }, Estudio { n1: v, n2: v, li: v, estimacion: v, ..Default::default() }, Estudio { d: v, n1: v, n2: v, m1: v, estimacion: Some(9.0), li: v, ls: v, ee: Some(0.0), ..Default::default() }, Estudio { m1: v, m2: v, n1: v, n2: v, a: Some(-1.0), b: v, c: v, d2: v, ..Default::default() }] {
            if let Err(x) = efecto(m, &e) {
                assert!(en.get(&x).is_some(), "{m}: {x}");
            }
        }
    }
    // el proyecto, los modelos y lo que se anota en la auditoría
    use rust_ragis::{auditoria, ia::proveedores::PROVEEDORES, proyecto::{DATOS, TIPOS}};
    let textos = TIPOS.iter().map(|x| x.1).chain(DATOS.iter().flat_map(|x| [x.1, x.2])).chain(auditoria::ACCIONES.iter().map(|x| x.2)).chain([auditoria::POR_MCP]);
    // lo que se lee en los formularios de análisis
    let analisis = rust_ragis::estadistica::catalogo::ANALISIS.iter().flat_map(|a| {
        let opciones = a.opciones.iter().flat_map(|o| [o.nombre, o.ayuda].into_iter().chain(o.valores.iter().map(|v| v.1)));
        [a.grupo, a.nombre, a.para].into_iter().chain(a.roles.iter().flat_map(|r| [r.nombre, r.ayuda])).chain(opciones)
    });
    use rust_ragis::paquete::{LICENCIAS, PARTES};
    let paquete = PARTES.iter().flat_map(|p| [p.1, p.2]).chain(LICENCIAS.iter().map(|l| l.1));
    let revisores = rust_ragis::revisores::ACCIONES.iter().map(|a| a.1).chain(rust_ragis::revisores::TIPOS.iter().map(|t| t.1));
    let revisores = revisores.chain([rust_ragis::tesis::DE_PREGUNTA, rust_ragis::tesis::CLASES].into_iter().flatten().map(|x| x.1));
    let sesgo = rust_ragis::sesgo::instrumentos::INSTRUMENTOS.iter().flat_map(|i| [i.nombre, i.para].into_iter().chain(i.dominios.iter().flat_map(|d| [d.nombre, d.mirar].into_iter().chain(d.preguntas.iter().map(|p| p.0))).chain(i.aplica.iter().map(|a| a.0)))).chain(rust_ragis::sesgo::instrumentos::JUICIOS.iter().map(|j| j.1)).chain(rust_ragis::sesgo::instrumentos::RESPUESTAS.iter().map(|r| r.1));
    use rust_ragis::certeza::{DISENOS, FACTORES, NIVELES};
    let certeza = FACTORES.iter().flat_map(|f| [f.nombre, f.mirar]).chain(DISENOS.iter().map(|d| d.1)).chain(NIVELES.iter().flat_map(|n| [n.1, n.3]));
    use rust_ragis::equipos::{permisos::{PERMISOS, ROLES}, servidor::ANOTADAS};
    let equipos = PERMISOS.iter().flat_map(|p| [p.1, p.2]).chain(ROLES.iter().map(|r| r.1)).chain(ANOTADAS).chain(rust_ragis::equipos::choques::AVISOS);
    let faltan: Vec<&str> = textos.chain(equipos).chain(analisis).chain(PROVEEDORES.iter().flat_map(|p| [p.nombre, p.condiciones])).chain(paquete).chain(revisores).chain(sesgo).chain(certeza).filter(|x| !x.is_empty() && en.get(*x).is_none()).collect();
    assert!(faltan.is_empty(), "sin traducir:\n{}", faltan.join("\n"));
    // lo que responde el servidor de equipos cuando no deja hacer algo
    let re = regex::Regex::new(r#"(?:malo|no_existe|no|Fallo)\((?:StatusCode::\w+, )?"([^"{]+)""#).unwrap();
    for x in ["mod", "personas", "miembros", "servidor", "puerta", "choques", "freno"].iter().flat_map(|a| re.captures_iter(&std::fs::read_to_string(format!("{}/src/equipos/{a}.rs", env!("CARGO_MANIFEST_DIR"))).unwrap()).map(|c| c[1].to_string()).collect::<Vec<_>>()) {
        assert!(en.get(&x).is_some(), "sin traducir: {x}");
    }
    for (x, ingles) in rust_ragis::usos::TAREAS {
        assert_eq!(en.get(*x).and_then(|v| v.as_str()), Some(*ingles), "{x}");
    }
}

#[test]
fn las_traducciones_conservan_los_huecos() {
    let en: serde_json::Map<String, serde_json::Value> = serde_json::from_str(include_str!("../web/idiomas/en.json")).unwrap();
    let re = regex::Regex::new(r"\{\w+\}").unwrap();
    for (es, v) in &en {
        let huecos = |s: &str| re.find_iter(s).map(|m| m.as_str().to_string()).collect::<BTreeSet<_>>();
        assert_eq!(huecos(es), huecos(v.as_str().unwrap()), "{es}");
    }
}

#[test]
fn ningun_archivo_pasa_de_500_lineas_ni_lleva_estilos_o_codigo_en_linea() {
    let mut v = todo_js();
    v.extend(archivos("estilos", "css"));
    v.push(("index.html".into(), include_str!("../web/index.html").into()));
    v.push(("equipos.html".into(), include_str!("../web/equipos.html").into()));
    for (f, s) in &v {
        assert!(s.lines().count() <= 500, "{f} tiene {} líneas", s.lines().count());
    }
    let mut carpetas = vec![std::path::PathBuf::from(concat!(env!("CARGO_MANIFEST_DIR"), "/src"))];
    while let Some(c) = carpetas.pop() {
        for e in std::fs::read_dir(c).unwrap().flatten().map(|e| e.path()) {
            if e.is_dir() {
                carpetas.push(e);
            } else if e.extension().is_some_and(|x| x == "rs") {
                let n = std::fs::read_to_string(&e).unwrap().lines().count();
                assert!(n <= 500, "{} tiene {n} líneas", e.display());
            }
        }
    }
    // la política de seguridad los bloquearía sin avisar
    let malo = regex::Regex::new(r#"(?i)[\s"']style="|\son(click|change|submit|input|load|error)="#).unwrap();
    for (f, s) in todo_js().iter().chain(&[("index.html".to_string(), include_str!("../web/index.html").to_string())]) {
        assert!(!malo.is_match(s), "{f}: {:?}", malo.find(s).map(|m| m.as_str()));
    }
}

#[test]
fn todo_boton_tiene_quien_lo_atienda() {
    let todo: String = todo_js().into_iter().map(|x| x.1).collect::<Vec<_>>().join("\n") + include_str!("../web/index.html");
    let usa = regex::Regex::new(r#"data-accion="([\w-]+)""#).unwrap();
    let define = regex::Regex::new(r#"(?m)(?:^|[\s{(,])'?([\w-]+)'?\s*(?::|\(b|\(\))|acciones(?:\.(\w+)|\['([\w-]+)'\])\s*="#).unwrap();
    let hay: BTreeSet<&str> = define.captures_iter(&todo).flat_map(|c| c.iter().skip(1).flatten().map(|m| m.as_str()).collect::<Vec<_>>()).collect();
    let faltan: BTreeSet<&str> = usa.captures_iter(&todo).map(|c| c.get(1).unwrap().as_str()).filter(|a| !hay.contains(a)).collect();
    assert!(faltan.is_empty(), "botones sin acción: {faltan:?}");
}

/// Las dos páginas cargan las mismas piezas: los huecos donde estas escriben tienen que estar en las dos.
#[test]
fn las_dos_paginas_tienen_los_huecos_comunes() {
    for (f, s) in [("index.html", include_str!("../web/index.html")), ("equipos.html", include_str!("../web/equipos.html"))] {
        for id in ["vista", "dialogo", "avisos", "anuncio"] {
            assert!(s.contains(&format!("id=\"{id}\"")), "{f}: falta #{id}");
        }
    }
}

#[test]
fn todo_icono_existe() {
    let html = include_str!("../web/index.html");
    let re = regex::Regex::new(r"ico\('([\w-]+)'").unwrap();
    for (f, s) in todo_js() {
        for c in re.captures_iter(&s) {
            assert!(html.contains(&format!("id=\"i-{}\"", &c[1])), "{f}: falta el icono «{}»", &c[1]);
        }
    }
}

/// Lo que una pantalla usa de otro archivo tiene que importarlo, y el otro tiene que ofrecerlo. El navegador solo se queja al llegar a
/// esa línea, a veces detrás de un botón que casi nunca se pulsa.
#[test]
fn lo_que_se_usa_esta_importado() {
    let re = |x: &str| regex::Regex::new(x).unwrap();
    let (comentario, ofrece, trae) = (re(r"(?s:/\*.*?\*/)|(?m:^\s*//.*$)"), re(r"export\s+(?:async\s+)?(?:const|let|function\*?|class)\s+([\w$]+)"), re(r"import\s+(?:\w+\s*,\s*)?\{([^}]*)\}\s*from\s*'[./]*(?:js/|vistas/)?([\w-]+\.js)'"));
    let js: Vec<(String, String)> = todo_js().into_iter().map(|(f, s)| (f.rsplit('/').next().unwrap().to_string(), comentario.replace_all(&s, "").into_owned())).collect();
    let mut ofrecen = std::collections::BTreeMap::<&str, BTreeSet<&str>>::new();
    for (f, s) in &js {
        // hay dos con el mismo nombre (js/codigos.js y vistas/codigos.js): cuentan los dos
        ofrecen.entry(f).or_default().extend(ofrece.captures_iter(s).map(|c| c.get(1).unwrap().as_str()));
    }
    let todos: BTreeSet<&str> = ofrecen.values().flatten().copied().collect();
    assert!(todos.len() > 100, "solo {} nombres: ¿ha cambiado la forma de exportar?", todos.len());
    let mut mal = vec![];
    for (f, s) in &js {
        let mut traidos = BTreeSet::new();
        for c in trae.captures_iter(s) {
            for x in c[1].split(',').map(str::trim).filter(|x| !x.is_empty()) {
                let (de, aqui) = x.split_once(" as ").unwrap_or((x, x));
                if ofrecen.get(&c[2]).is_some_and(|v| !v.contains(de.trim())) {
                    mal.push(format!("{f}: {} no ofrece «{de}»", &c[2]));
                }
                traidos.insert(aqui.trim().to_string());
            }
        }
        let cuerpo = trae.replace_all(s, "");
        for n in todos.iter().filter(|n| !traidos.contains(**n) && !ofrecen[f.as_str()].contains(*n) && cuerpo.contains(**n)) {
            let n = regex::escape(n);
            // una función se ve por su paréntesis; una constante en mayúsculas, por su nombre: «${IDIOMA}» dejó el Mapa sin abrir
            let constante = n.len() > 3 && n.chars().all(|c| c.is_ascii_uppercase() || c == '_');
            let usa = re(&if constante { format!(r#"(?:^|[^\w.$'"`#-]){n}(?:[^\w'"`:-]|$)"#) } else { format!(r#"(?:^|[^\w.$'"`-]){n}\s*\("#) }).is_match(&cuerpo);
            let suyo = re(&format!(r"(?:const|let|function\*?|class)\s+{n}\b|(?:const|let)\s*[\[{{][^=]*\b{n}\b[^=]*=|[(,]\s*{n}\s*[,)=]|\b{n}\s*=>")).is_match(&cuerpo);
            if usa && !suyo {
                mal.push(format!("{f} usa «{n}» sin importarlo"));
            }
        }
    }
    assert!(mal.is_empty(), "{mal:#?}");
}

/// Todas las pantallas comparten el mismo registro de acciones: si dos usan el mismo nombre, gana la última que se abrió y el
/// botón de la otra hace algo que no es lo suyo.
#[test]
fn ninguna_accion_se_define_en_dos_pantallas() {
    let define = regex::Regex::new(r"(?:^|[\s{,])'([a-z][\w-]*)'\s*:\s*(?:async\s*)?(?:\([^)]*\)|\w+)\s*(?:=>|,|\n)|acciones\['([\w-]+)'\]\s*=[^=]").unwrap();
    let mut de = std::collections::BTreeMap::<String, BTreeSet<String>>::new();
    for (f, s) in todo_js() {
        for parte in s.split("Object.assign(acciones, {").skip(1) {
            for c in define.captures_iter(parte) {
                let nombre = c.get(1).or(c.get(2)).unwrap().as_str().to_string();
                de.entry(nombre).or_default().insert(f.clone());
            }
        }
    }
    assert!(de.len() > 250, "solo {} acciones: ¿ha cambiado la forma de declararlas?", de.len());
    let repetidas: Vec<_> = de.iter().filter(|(_, v)| v.len() > 1).collect();
    assert!(repetidas.is_empty(), "acciones con el mismo nombre en dos pantallas: {repetidas:?}");
}

/// Los errores, los avisos y el avance de las tareas los escribe el servidor en español: la interfaz busca aquí su inglés.
#[test]
fn lo_que_responde_el_servidor_esta_traducido() {
    let en: serde_json::Value = serde_json::from_str(&std::fs::read_to_string(concat!(env!("CARGO_MANIFEST_DIR"), "/web/idiomas/en.json")).unwrap()).unwrap();
    let hueco = regex::Regex::new(r"\{[^}]*\}").unwrap();
    let forma = |s: &str| hueco.replace_all(s, "{}").into_owned();
    let hay: std::collections::HashSet<String> = en.as_object().unwrap().keys().map(|k| forma(k)).collect();
    // el texto que va dentro de un error, del nombre de una tarea, de su avance o de su final
    let re = regex::Regex::new(r#"(?:\b(?:malo|no_existe|externo|conflicto|prohibido|fallar|nueva)|\bErr|\bavanzar\([^"]{0,80}|\bterminar\([^"]{0,60})\(?\s*(?:format!\(\s*)?"((?:[^"\\]|\\.)+)""#).unwrap();
    let (mut faltan, mut n) = (vec![], 0);
    let mut carpetas = vec![std::path::PathBuf::from(concat!(env!("CARGO_MANIFEST_DIR"), "/src"))];
    while let Some(c) = carpetas.pop() {
        for a in std::fs::read_dir(c).unwrap().map(|x| x.unwrap().path()) {
            let nombre = a.file_name().unwrap().to_string_lossy().into_owned();
            // lo que se lee en la terminal o lo lee otro programa no pasa por la interfaz
            if a.is_dir() {
                carpetas.push(a);
            } else if nombre.ends_with(".rs") && !["main.rs", "ordenes.rs", "mcp.rs", "eval.rs", "calibracion.rs"].contains(&nombre.as_str()) && !nombre.ends_with("pruebas.rs") {
                let t = std::fs::read_to_string(&a).unwrap();
                for x in re.captures_iter(t.split("#[cfg(test)]").next().unwrap()) {
                    let m = x[1].replace("\\\"", "\"").replace("\\\\", "\\");
                    n += 1;
                    // sin espacios no es una frase, y sin letras no hay nada que traducir
                    if m.contains(' ') && m.starts_with(|c: char| c.is_alphanumeric() || "«{;".contains(c)) && hueco.replace_all(&m, "").chars().filter(|c| c.is_alphabetic()).count() > 1 && !m.starts_with("Ollama: ") && !hay.contains(&forma(&m)) {
                        faltan.push(format!("{nombre}: {m}"));
                    }
                }
            }
        }
    }
    // en qué no coincide una referencia con su registro
    let suelto = regex::Regex::new(r#"(?:format!\(|, )"((?:[^"\\]|\\.)+)"(?:\.into\(\)|,)"#).unwrap();
    for t in [include_str!("../src/literatura/verificar.rs"), include_str!("../src/literatura/proponer.rs")] {
        for x in suelto.captures_iter(t.split("#[cfg(test)]").next().unwrap()).filter(|x| x[1].contains(' ') && x[1].starts_with(char::is_alphabetic) && !hay.contains(&forma(&x[1]))) {
            faltan.push(format!("referencias: {}", &x[1]));
        }
    }
    assert!(n > 300, "solo se miraron {n}");
    assert!(faltan.is_empty(), "sin traducir:\n{}", faltan.join("\n"));
}

/// Lo que el servidor cuenta dentro de una respuesta correcta («aviso», «mensaje», «motivo»…) también llega en español: si se
/// pinta tal cual, quien usa RAGIS en inglés lee media pantalla en cada idioma. Los errores ya los traduce `api()`.
#[test]
fn los_avisos_del_servidor_se_pintan_traducidos() {
    let crudo = regex::Regex::new(r"(?:esc|aviso|avisar|vacio)\((?:\w+\??\.)+(?:mensaje|aviso|motivo|veto|nota_servidor|error_modelos)\s*(?:\)|,|\|\|)").unwrap();
    let motivo = regex::Regex::new(r"\bt\((?:\w+\??\.)+(?:mensaje|aviso|motivos?)\b").unwrap();
    // `cfg.error` y el error de una anotación de la IA vienen del servidor; los demás `x.error` son de una petición fallida
    let suelto = regex::Regex::new(r"esc\((?:cfg|x)\.error\)").unwrap();
    let mut mal = vec![];
    for (f, s) in todo_js() {
        for (i, l) in s.lines().enumerate().filter(|(_, l)| !l.contains("b.dataset.aviso")) {
            // `data-aviso` lo escribe la propia pantalla, ya traducido
            let hallado = crudo.find(l).or_else(|| if f.ends_with("preguntar.js") || f.ends_with("verificar.js") { None } else { motivo.find(l) }).or_else(|| if f.ends_with("modelos.js") || f.ends_with("proyecto.js") { suelto.find(l) } else { None });
            if let Some(m) = hallado {
                mal.push(format!("{f}:{}: {}", i + 1, m.as_str()));
            }
        }
    }
    assert!(mal.is_empty(), "sin pasar por tServidor():\n{}", mal.join("\n"));
}

fn ingles() -> std::collections::BTreeMap<String, String> {
    serde_json::from_str(include_str!("../web/idiomas/en.json")).unwrap()
}

fn vista(nombre: &str) -> String {
    todo_js().into_iter().find(|(f, _)| f == nombre).unwrap_or_else(|| panic!("no existe {nombre}")).1
}

/// Sin Ollama no hay nada que hacer, y quien empieza no sabe qué es: cada pantalla que lo necesita dice cómo ponerlo, con la misma
/// explicación, tenga o no documentos.
#[test]
fn lo_que_le_falta_al_modelo_se_explica_donde_hace_falta() {
    let comun = vista("js/compartido.js");
    for x in ["https://ollama.com/download", "Copiar la línea", "Avisa a quien administra el servidor."] {
        assert!(comun.contains(x), "faltaModelo() ya no dice «{x}»");
    }
    for f in ["vistas/inicio.js", "vistas/puesta.js", "vistas/modelos.js", "vistas/preguntar.js", "js/app.js"] {
        assert!(vista(f).contains("faltaModelo("), "{f} no dice qué le falta al modelo");
    }
    // en Inicio, tanto en la bienvenida como en lo pendiente
    let inicio = vista("vistas/inicio.js");
    assert_eq!(inicio.matches("faltaModelo(").count(), 2, "Inicio lo dice al empezar y también después");
    assert!(vista("vistas/modelos.js").contains(": no ? no.corto : t('En uso')"), "un modelo que no responde no está «en uso»");
}

/// Con la biblioteca sin textos, el servidor contesta que el tema «no está en tu biblioteca»: es verdad a medias y no ayuda.
#[test]
fn sin_textos_no_se_pregunta_ni_se_busca() {
    let p = vista("vistas/preguntar.js");
    for f in ["async function enviar(", "async function aFondo("] {
        let cuerpo = &p[p.find(f).unwrap()..];
        let (mira, pide) = (cuerpo.find("sinTexto(pregunta)").unwrap(), cuerpo.find("s.turnos").unwrap());
        assert!(mira < pide, "{f} tiene que mirar si hay algo que leer antes de preguntar");
    }
    assert!(vista("vistas/buscar.js").contains("nadaQueLeer()"));
}

/// El botón de preguntar es también el de parar, y mientras se contesta el campo está vacío: si el navegador exigiera rellenarlo,
/// no se podría parar nunca. Y seguir escribiendo no tira la respuesta.
#[test]
fn se_puede_parar_con_el_campo_vacio() {
    let p = vista("vistas/preguntar.js");
    let form = &p[p.find("<form id=\"form-preg\"").unwrap()..];
    assert!(form[..form.find('>').unwrap()].contains("novalidate"), "con «required» y el campo vacío, «Parar» no hace nada");
    assert!(p.contains("if (!s.control) f.requestSubmit()"), "Intro mientras contesta la pararía");
}

/// Al corregir una entrevista, el texto de la izquierda también se vuelve a pintar: seguía a la vista el nombre recién quitado.
#[test]
fn al_corregir_una_entrevista_se_repinta_su_texto() {
    let d = vista("vistas/documento.js");
    let accion = &d[d.find("async function guardarCorreccion").unwrap()..];
    let accion = &accion[..accion.find("\n}").unwrap()];
    assert!(accion.find("pintarPropio()") > accion.find("await refrescar()"), "{accion}");
}

/// Las acciones anulan el clic: en una casilla, se vería siempre como estaba aunque por dentro hubiera cambiado. La de buscar en
/// internet se quedaba encendida pareciendo apagada.
#[test]
fn ninguna_casilla_es_una_accion() {
    let casilla = regex::Regex::new(r#"<input[^>]*type="(?:checkbox|radio)"[^>]*>"#).unwrap();
    let mal: Vec<String> = todo_js().into_iter().flat_map(|(f, s)| casilla.find_iter(&s).filter(|m| m.as_str().contains("data-accion")).map(|m| format!("{f}: {}", m.as_str())).collect::<Vec<_>>()).collect();
    assert!(mal.is_empty(), "{mal:#?}");
}

/// «No sale de tu equipo» es verdad solo si quien responde está en él. La frase vive en pocos sitios, y en todos se mira antes.
#[test]
fn no_se_promete_que_el_texto_no_sale_sin_mirarlo() {
    let promesa = regex::Regex::new(r"(?:no sale de (?:tu|este) equipo|no salen (?:de este|del) equipo|[Nn]ada sale)").unwrap();
    // citar: no usa ningún modelo. app: el cálculo de Python es local. puesta: lo identificable no sale sin permiso
    const MIRADAS: &[&str] = &["js/compartido.js", "vistas/ajustes.js", "vistas/citar.js", "js/app.js", "vistas/puesta.js", "vistas/analisis.js"];
    let mal: Vec<String> = todo_js().into_iter().filter(|(f, s)| !MIRADAS.contains(&f.as_str()) && promesa.is_match(s)).map(|x| x.0).collect();
    assert!(mal.is_empty(), "prometen que el texto no sale sin mirar quién responde: {mal:?}");
    for f in ["vistas/verificar.js", "vistas/borradores.js", "vistas/escribir.js"] {
        assert!(vista(f).contains("adondeVa()"), "{f} no dice adónde va el texto");
    }
}

/// En un servidor de equipos el programa no está en el aparato de quien lee: `t()` cambia «este equipo» por «el servidor», y para que
/// el inglés cambie igual su traducción tiene que decir «computer».
#[test]
fn en_un_servidor_de_equipos_se_dice_el_servidor() {
    assert!(vista("js/base.js").contains("return donde(textos[es] || es)"), "t() ya no mira dónde está el programa");
    assert!(vista("js/base.js").contains("d.propio ? d.titulo : autoria(d)"), "la cita de una entrevista es su título: no tiene autor");
    let (es, en) = (regex::Regex::new(r"\b(?:[Ee]ste|tu|mi) equipo\b").unwrap(), regex::Regex::new(r"(?i)\b(?:this|your|my) computer\b").unwrap());
    let mal: Vec<_> = ingles().into_iter().filter(|(k, v)| es.is_match(k) && !en.is_match(v)).map(|x| x.0).collect();
    assert!(mal.is_empty(), "en inglés no dicen «computer»: {mal:#?}");
    // «tu equipo» son también las personas: con «servidor» en la misma frase saldría «el servidor del servidor»
    let doble: Vec<_> = ingles().into_keys().filter(|k| k.contains("servidor de tu equipo")).collect();
    assert!(doble.is_empty(), "{doble:#?}");
}

/// La explicación de una pregunta se pinta como HTML: el título de un artículo, que viene de fuera, tiene que ir por `esc`.
#[test]
fn las_preguntas_no_pintan_textos_de_fuera_sin_limpiar() {
    let r = regex::Regex::new(r"(esc\()?`[^`]*\$\{\w\.(titulo|autores|nombre|revista|resumen|texto|cita|nota|persona)\b[^`]*`").unwrap();
    for (f, s) in todo_js() {
        for l in s.lines().filter(|l| l.contains("confirmar(") || l.contains("descripcion: `")) {
            for m in r.captures_iter(l) {
                assert!(m.get(1).is_some() || m[0].contains("esc("), "{f}: {}", &m[0]);
            }
        }
    }
}
