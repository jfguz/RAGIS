//! RIS: leer y escribir.
use super::*;

pub fn leer_ris(texto: &str) -> Vec<Referencia> {
    leer_ris_con_avisos(texto).0
}

/// Y lo que no se pudo leer bien: (de qué registro, qué le pasa).
pub fn leer_ris_con_avisos(texto: &str) -> (Vec<Referencia>, Avisos) {
    let (mut sal, mut avisos) = (Vec::new(), Vec::new());
    let mut campos: Vec<(String, String)> = Vec::new();
    // la norma son dos espacios delante del guion; hay programas que ponen uno
    let guion = if texto.contains("TY  -") || !texto.contains("TY -") { "  -" } else { " -" };
    let mut cerrar = |campos: &mut Vec<(String, String)>, entero: bool| {
        let c = std::mem::take(campos);
        if c.is_empty() {
            return;
        }
        let r = de_ris(&c);
        match &r {
            None => avisos.push((format!("{}", sal.len() + 1), "No tiene título.".to_string())),
            Some(r) if !entero => avisos.push((r.titulo.clone(), "Le falta el final («ER»): puede estar cortada.".into())),
            _ => {}
        }
        sal.extend(r);
    };
    // saltos de línea de Windows, de Unix y de los Mac antiguos
    for linea in texto.trim_start_matches('\u{feff}').split(['\n', '\r']) {
        if linea.trim().is_empty() {
            continue;
        }
        match linea.split_once(guion).filter(|(e, _)| e.len() == 2 && e.chars().all(|c| c.is_ascii_alphanumeric())) {
            Some(("TY", v)) => {
                cerrar(&mut campos, false);
                campos = vec![("TY".into(), v.trim().into())];
            }
            Some(("ER", _)) => cerrar(&mut campos, true),
            Some((e, v)) => campos.push((e.into(), v.trim().into())),
            // línea de continuación (resúmenes largos)
            _ => {
                if let Some((_, v)) = campos.last_mut() {
                    v.push(' ');
                    v.push_str(linea.trim());
                }
            }
        }
    }
    cerrar(&mut campos, false);
    (sal, avisos)
}

/// Un registro. Qué quiere decir cada etiqueta depende del tipo de obra: en un capítulo, A2 son los editores del libro.
fn de_ris(campos: &[(String, String)]) -> Option<Referencia> {
    let todos = |e: &[&str]| campos.iter().filter(|(k, v)| e.contains(&k.as_str()) && !v.is_empty()).map(|x| x.1.trim().to_string()).collect::<Vec<_>>();
    let uno = |e: &[&str]| e.iter().find_map(|k| todos(&[k]).into_iter().next()).unwrap_or_default();
    let ty = uno(&["TY"]).to_uppercase();
    let tipo = match ty.as_str() {
        "BOOK" | "EBOOK" | "EDBOOK" => "book",
        "CHAP" | "ECHAP" => "chapter",
        "THES" => "thesis",
        "CONF" | "CPAPER" => "conference",
        "RPRT" | "GOVDOC" | "STAND" => "report",
        _ => "article",
    };
    let titulo = match tipo {
        "book" => uno(&["TI", "T1", "BT"]),
        _ => uno(&["TI", "T1"]),
    };
    if titulo.is_empty() {
        return None;
    }
    let titulo = personas::entre_llaves(&titulo).unwrap_or(&titulo).to_string();
    let gente = |v: Vec<String>| v.iter().map(|x| persona(x)).collect::<Vec<_>>().join("; ");
    let grupo = |v: &[&str]| gente(v.iter().map(|k| todos(&[k])).find(|x| !x.is_empty()).unwrap_or_default());
    let mut autores = gente(todos(&["AU", "A1"]));
    if autores.is_empty() && tipo == "article" {
        autores = grupo(&["A2"]); // hay bases que solo usan esa
    }
    let mut editores = match tipo {
        "chapter" | "conference" => grupo(&["A2", "ED", "A3"]),
        "book" | "report" => grupo(&["ED", "A3", "A2"]),
        _ => String::new(), // en una tesis, A2 y A3 son quien la dirige
    };
    if ty == "EDBOOK" && editores.is_empty() {
        editores = std::mem::take(&mut autores);
    }
    let casa = uno(&["PB"]);
    // en el manual de RIS, A4 es quien traduce y OP la publicación original; Zotero escribe lo mismo
    let traductores = if tipo == "thesis" { String::new() } else { grupo(&["A4", "TA"]) };
    let revista = match tipo {
        "book" | "thesis" | "report" => casa.clone(),
        "chapter" => uno(&["BT", "T2", "JF", "JO"]),
        "conference" => uno(&["BT", "C3", "T2", "JF", "JO"]),
        _ => uno(&["JF", "T2", "JO", "JA", "J2"]),
    };
    let direcciones = todos(&["UR", "L3"]);
    let doi = [texto::limpiar_doi(&uno(&["DO"]))].into_iter().chain(direcciones.iter().filter_map(|u| texto::buscar_doi(u))).find(|d| !d.is_empty()).unwrap_or_default();
    let sn = todos(&["SN"]);
    let paginas = match (uno(&["SP"]), uno(&["EP"])) {
        (a, b) if a.is_empty() || b.is_empty() || a == b || a.contains('-') => a,
        (a, b) => format!("{a}-{b}"),
    };
    let genero = uno(&["M3"]);
    let libro = if tipo == "article" {
        Libro { genero: if matches!(ty.as_str(), "ELEC" | "WEB" | "BLOG") { WEB.into() } else { String::new() }, ..Default::default() }
    } else {
        Libro {
            editores,
            editorial: if matches!(tipo, "chapter" | "conference") { casa } else if tipo == "thesis" { uno(&["DB"]) } else { String::new() },
            edicion: uno(&["ET"]),
            lugar: uno(&["CY"]),
            genero: if matches!(tipo, "thesis" | "report") && !genero.starts_with("10.") { genero } else { String::new() },
            isbn: sn.iter().find_map(|x| identificar::isbn(x)).unwrap_or_default(),
            traductores,
            anio_original: anio_original(&uno(&["OP"])),
            en_prensa: false,
        }
    };
    Some(Referencia {
        titulo,
        autores,
        anio: ["PY", "Y1", "DA"].iter().find_map(|k| texto::primer_anio(&uno(&[k]))),
        otro_id: identificar::elegir(&doi, &sn.into_iter().chain(direcciones).collect::<Vec<_>>()),
        doi,
        revista,
        resumen: uno(&["AB", "N2"]),
        volumen: uno(&["VL"]),
        numero: uno(&["IS"]),
        paginas,
        tipo: tipo.into(),
        libro,
        apuntes: apuntes::de_trozos(&todos(&["N1"]).join(" ")),
        ..Default::default()
    }.con_prensa(&[&uno(&["PY"]), &uno(&["Y1"]), &uno(&["DA"])]))
}

/// El ISBN sin su prefijo; lo demás, como dirección.
pub(super) fn sin_prefijo(id: &str) -> String {
    id.strip_prefix("isbn:").map(String::from).unwrap_or_else(|| identificar::enlace(id))
}

/// Una institución sale como la escribe EndNote, con su coma, aunque aquí se tecleara entre llaves.
fn al_reves(a: &str) -> String {
    if personas::entre_llaves(a).is_some() { institucion(a) } else { a.trim().to_string() }
}

/// «45-62» → («45», «62»). Lo que no sea un intervalo se queda entero.
fn extremos(p: &str) -> (String, String) {
    let p = p.replace("--", "-").replace('–', "-");
    match p.split_once('-') {
        Some((a, b)) if !a.trim().is_empty() && !b.trim().is_empty() && !b.contains(['-', ',']) => (a.trim().into(), b.trim().into()),
        _ => (p.trim().into(), String::new()),
    }
}

pub fn escribir_ris(refs: &[Referencia]) -> String {
    let mut s = String::new();
    for r in refs {
        let ty = match r.tipo.as_str() {
            "book" => "BOOK",
            "chapter" => "CHAP",
            "thesis" => "THES",
            "conference" => "CONF",
            "report" => "RPRT",
            _ if es_web(r) => "ELEC",
            _ => "JOUR",
        };
        let mut poner = |etq: &str, v: &str| {
            let v = v.split_whitespace().collect::<Vec<_>>().join(" ");
            if !v.is_empty() {
                s.push_str(&format!("{etq}  - {v}\n"));
            }
        };
        poner("TY", ty);
        poner("TI", &r.titulo);
        r.autores.split(';').for_each(|a| poner("AU", &al_reves(a)));
        poner("PY", &if r.anio.is_some() || r.en_prensa() { r.fecha(true) } else { String::new() });
        let (desde, hasta) = extremos(&r.paginas);
        let suelta = r.tipo == "article" || r.tipo.is_empty();
        if suelta || r.es_parte() {
            poner("T2", &r.revista);
        }
        if !suelta {
            r.libro.editores.split(';').for_each(|a| poner(if r.es_parte() { "A2" } else { "ED" }, &al_reves(a)));
            r.libro.traductores.split(';').for_each(|a| poner("A4", &al_reves(a)));
            poner("OP", &r.libro.anio_original);
            poner("DB", if r.tipo == "thesis" { &r.libro.editorial } else { "" });
            poner("PB", if r.tipo == "thesis" { &r.revista } else { r.casa() });
            poner("CY", &r.libro.lugar);
            poner("ET", &r.libro.edicion);
            poner("M3", &r.libro.genero);
        }
        for (etq, v) in [("VL", &r.volumen), ("IS", &r.numero), ("SP", &desde), ("EP", &hasta), ("DO", &r.doi)] {
            poner(etq, v);
        }
        let es_isbn = r.otro_id.starts_with("isbn:");
        poner(if es_isbn { "SN" } else { "UR" }, &sin_prefijo(&r.otro_id));
        if !es_isbn {
            poner("SN", &r.libro.isbn);
        }
        poner("AB", &r.resumen);
        r.etiquetas.split(',').for_each(|e| poner("KW", e));
        apuntes::en_trozos(&r.apuntes, false).iter().for_each(|x| poner("N1", x));
        s.push_str("ER  - \n\n");
    }
    s
}
