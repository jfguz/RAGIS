//! Nombres de personas y de instituciones. Se guardan como «Apellido, Nombre»; una institución va tal cual, sin coma. Si por
//! su nombre no se nota que lo es, lleva una coma detrás, como en EndNote: «Acme Salud,»; y si dentro lleva una coma, esa va
//! doble: «Department of Health,, Education, and Welfare». Escrita entre llaves, como en BibTeX, también se entiende.
use super::*;

/// Partículas que forman parte del apellido cuando van en minúscula justo antes de él («van», «de la»).
pub(super) const PARTICULAS: &[&str] = &["van", "von", "der", "den", "de", "del", "della", "di", "da", "du", "le", "la", "las", "los", "dos", "das", "ter", "ten", "zu"];

/// Palabras que solo llevan las organizaciones, estén donde estén.
const DE_ORGANIZACION: &[&str] = &[
    "association", "asociacion", "associacao", "associazione", "organization", "organisation", "organizacion", "organizacao", "organismo", "council", "consejo", "conselho",
    "society", "sociedad", "sociedade", "institute", "instituto", "institut", "ministry", "ministerio", "university", "universidad", "universidade", "universite", "universitat",
    "committee", "comite", "group", "grupo", "agency", "agencia", "department", "departamento", "foundation", "fundacion", "fundacao", "commission", "comision", "comissao",
    "office", "oficina", "national", "nacional", "world", "mundial", "international", "internacional", "federation", "federacion", "confederation", "confederacion", "centre", "center",
    "centro", "collaboration", "consortium", "consorcio", "network", "academy", "academia", "nations", "naciones", "nacoes", "government", "gobierno", "governo", "presidencia",
    "secretaria", "subsecretaria", "intendencia", "municipalidad", "ayuntamiento", "superintendencia", "administracion", "administration", "observatorio", "observatory", "laboratorio",
    "laboratory", "facultad", "faculty", "faculdade", "parlamento", "parliament", "tribunal", "corporation", "corporacion", "company", "inc", "ltd", "llc", "gmbh", "bureau", "alliance",
    "alianza", "initiative", "iniciativa", "investigators", "trialists", "authority", "autoridad", "statistics", "estadistica", "unesco", "unicef", "oecd", "ocde", "cepal", "who", "oms",
];
/// Las que dicen lo mismo solo al principio: al final serían un apellido («Álex de la Iglesia», «Ana Plan»).
const AL_PRINCIPIO: &[&str] = &[
    "banco", "union", "uniao", "camara", "colegio", "escuela", "escola", "hospital", "clinica", "junta", "direccion", "servicio", "servicos", "sistema", "programa", "proyecto", "projeto",
    "corte", "suprema", "congreso", "senado", "poder", "republica", "estados", "united", "comunidad", "fondo", "fundo", "caja", "archivo", "biblioteca", "museo", "museu", "editorial",
    "equipo", "movimiento", "partido", "sindicato", "cooperativa", "coordinadora", "defensoria", "fiscalia", "contraloria", "the", "el", "los", "las",
];
/// Y solo al final: «Deutsche Bank», «Save the Children Union».
const AL_FINAL: &[&str] = &["bank", "union", "college", "school", "team", "trust", "project", "program", "programme", "service", "services", "system", "force", "unidas"];
/// Entre dos palabras de un nombre de persona no van.
const ENLACES: &[&str] = &["for", "of", "the", "and", "on", "in", "against", "para", "sin", "sobre", "contra", "por", "en", "con", "pour", "sur", "des", "fur", "fuer"];

/// Autor institucional (APA 7, 9.11): lo dicen su coma final o sus llaves, unas siglas entre paréntesis, una palabra propia de
/// organizaciones o una de enlace («Médicos sin Fronteras»). Se escribe tal cual, sin invertir ni abreviar.
pub fn es_institucion(a: &str) -> bool {
    let a = a.trim();
    if entre_llaves(a).is_some() || a.contains(",,") || (a.len() > 1 && a.ends_with(',')) {
        return true;
    }
    if a.is_empty() || a.contains(',') {
        return false;
    }
    let palabras: Vec<String> = a.split_whitespace().map(|w| texto::normalizar(w.trim_matches(|c: char| !c.is_alphanumeric()))).filter(|w| !w.is_empty()).collect();
    let (Some(una), Some(ultima)) = (palabras.first(), palabras.last()) else { return false };
    // «y» no cuenta: «José Ortega y Gasset» es una persona
    let enlace = a.split_whitespace().skip(1).any(|w| ENLACES.contains(&texto::normalizar(w).as_str()) && w.starts_with(char::is_lowercase));
    // «Smith & Nephew»: dos personas van separadas con punto y coma
    a.contains('(')
        || a.contains(" & ")
        || (palabras.len() >= 3 && enlace)
        || palabras.iter().any(|w| DE_ORGANIZACION.contains(&w.as_str()))
        || (palabras.len() >= 2 && (AL_PRINCIPIO.contains(&una.as_str()) || AL_FINAL.contains(&ultima.as_str())))
        || (palabras.len() >= 3 && (una == "red" || una == "real"))
}

/// Lo que hay dentro, si unas mismas llaves lo encierran todo.
pub(super) fn entre_llaves(a: &str) -> Option<&str> {
    let dentro = a.trim().strip_prefix('{')?.strip_suffix('}')?;
    let mut nivel = 0i32;
    for c in dentro.chars() {
        nivel += i32::from(c == '{') - i32::from(c == '}');
        if nivel < 0 {
            return None;
        }
    }
    (nivel == 0).then(|| dentro.trim())
}

/// El nombre como se lee: sin las comas o las llaves que dicen que es una institución.
pub fn sin_marca(a: &str) -> String {
    match entre_llaves(a) {
        Some(x) => x.to_string(),
        None if a.contains(",,") => a.trim().trim_end_matches(',').replacen(",,", ",", 1),
        None => a.trim().trim_end_matches(',').trim_end().to_string(),
    }
}

/// Como se guarda una institución que ya se sabe que lo es: con marca solo si su nombre no basta para reconocerla.
pub fn institucion(n: &str) -> String {
    let n = sin_marca(n).replace(';', ",").replace(['{', '}'], "").split_whitespace().collect::<Vec<_>>().join(" ");
    let n = n.trim_end_matches(',').to_string();
    if n.contains(',') {
        n.replacen(',', ",,", 1)
    } else if n.split(' ').count() < 2 || es_institucion(&n) {
        n
    } else {
        n + ","
    }
}

/// «María José Soler» → «Soler, María José»; «Ludwig van Beethoven» → «van Beethoven, Ludwig»;
/// «María de la Fuente» → «de la Fuente, María». Solo se juntan las partículas pegadas al último apellido:
/// «Juan de Dios Pérez» queda «Pérez, Juan de Dios». Una institución se queda como está. Si acaba en iniciales («Duarte I»,
/// «García López MJ», como en PubMed), el apellido es lo de delante.
pub fn invertir_nombre(n: &str) -> String {
    let partes: Vec<&str> = n.split_whitespace().collect();
    match partes.len() {
        0 => String::new(),
        1 => partes[0].into(),
        _ if es_institucion(n) => partes.join(" "),
        k if !es_sufijo(partes[k - 1]) && persona(n).contains(',') => persona(n),
        k if es_sufijo(partes[k - 1]) && k > 2 => format!("{}, {}", invertir_nombre(&partes[..k - 1].join(" ")), partes[k - 1]),
        k => {
            let mut j = k - 1;
            // «José Ortega y Gasset»: los dos apellidos van juntos
            if j > 2 && matches!(partes[j - 1], "y" | "e" | "i") {
                j -= 2;
            }
            while j > 1 && PARTICULAS.contains(&partes[j - 1]) {
                j -= 1;
            }
            format!("{}, {}", partes[j..].join(" "), partes[..j].join(" "))
        }
    }
}

/// ¿Es un sufijo de nombre (Jr., Sr., II, III)?
pub(super) fn es_sufijo(s: &str) -> bool {
    matches!(s.trim().trim_end_matches('.').to_lowercase().as_str(), "jr" | "sr" | "ii" | "iii" | "iv" | "2nd" | "3rd" | "4th" | "hijo" | "filho" | "neto")
}

/// «MF», «M.F.», «M. F.», «J-P»: las iniciales sueltas de un nombre, separadas. `None` si es otra cosa.
fn iniciales(t: &str) -> Option<String> {
    let letras: Vec<char> = t.chars().filter(|c| c.is_alphabetic()).collect();
    let bien = !letras.is_empty() && letras.len() <= 4 && letras.iter().all(|c| c.is_uppercase()) && t.chars().all(|c| c.is_alphabetic() || matches!(c, '.' | '-' | ' '));
    bien.then(|| {
        let mut s = String::new();
        for c in t.chars().filter(|c| c.is_alphabetic() || *c == '-') {
            if c == '-' {
                s.push('-');
            } else {
                if !s.is_empty() && !s.ends_with('-') {
                    s.push(' ');
                }
                s.push_str(&format!("{c}."));
            }
        }
        s
    })
}

/// Un nombre de una base de datos. «Steger MF» y «Steger M.F.» → «Steger, M. F.»; «Acme Salud,» (así las escribe EndNote) es
/// una institución. Lo demás se queda como viene.
pub fn persona(n: &str) -> String {
    let n = n.split_whitespace().collect::<Vec<_>>().join(" ");
    if entre_llaves(&n).is_some() || n.contains(",,") || n.ends_with(',') {
        return institucion(&n);
    }
    if let Some((ap, no)) = n.split_once(',') {
        return match iniciales(no.trim()) {
            Some(i) => format!("{}, {i}", ap.trim()),
            None => format!("{}, {}", ap.trim(), no.trim()),
        };
    }
    if !es_institucion(&n) {
        // PubMed: «Smith J Jr»
        if let Some((resto, suf)) = n.rsplit_once(' ').filter(|(r, s)| es_sufijo(s) && r.contains(' ')) {
            let p = persona(resto);
            if p.contains(',') {
                return format!("{p}, {suf}");
            }
        }
        if let Some((ap, i)) = n.rsplit_once(' ').and_then(|(ap, no)| Some((ap, iniciales(no)?))) {
            // «J. P. MORGAN»: todo en mayúsculas no dice cuál es el apellido
            if ap.chars().any(char::is_lowercase) {
                return format!("{ap}, {i}");
            }
        }
    }
    n
}

/// La celda de autores de una tabla: separados por «;», por «and» o por comas («Steger MF, Frazier P»; «Pérez, A., Soto, E.»).
pub fn personas_de_celda(t: &str) -> String {
    let t = t.trim().trim_end_matches(['.', ';']).trim();
    let muchos = |v: Vec<&str>| v.into_iter().map(persona).filter(|x| !x.is_empty()).collect::<Vec<_>>().join("; ");
    if t.contains(';') {
        return muchos(t.split(';').collect());
    }
    if t.contains(" and ") && !es_institucion(t) {
        return muchos(t.split(" and ").collect());
    }
    let unido = [", & ", " & ", ", y ", " y "].iter().fold(t.to_string(), |s, x| s.replace(x, ", "));
    let y_otros = |x: &str| matches!(texto::normalizar(x).trim_end_matches('.'), "et al" | "y otros" | "y cols" | "and others");
    let trozos: Vec<&str> = unido.split(',').map(str::trim).filter(|x| !x.is_empty() && !y_otros(x)).collect();
    // «Steger MF, WHO Group»: con el nombre de un grupo entre los demás
    let pubmed = |x: &str| persona(x).contains(',');
    if trozos.len() > 1 && trozos.iter().any(|x| pubmed(x)) && trozos.iter().all(|x| pubmed(x) || (x.contains(' ') && iniciales(x).is_none())) {
        return muchos(trozos);
    }
    // «Marta Soler, Luis Paz»: enteros y en su orden. Dos solos pueden ser «García Pérez, María José»
    let de_pila = |x: Option<&str>| x.is_some_and(crate::codigos::nombres::es_de_pila);
    if trozos.iter().all(|x| x.contains(' ') && iniciales(x).is_none()) && (trozos.len() > 2 || (trozos.len() == 2 && de_pila(trozos[0].split(' ').next()) && !de_pila(trozos[1].split(' ').next_back()))) {
        return trozos.into_iter().map(invertir_nombre).collect::<Vec<_>>().join("; ");
    }
    if trozos.len() > 2 && trozos.len().is_multiple_of(2) && trozos.iter().skip(1).step_by(2).all(|x| iniciales(x).is_some()) {
        return trozos.chunks(2).map(|p| persona(&p.join(", "))).collect::<Vec<_>>().join("; ");
    }
    persona(t)
}

#[cfg(test)]
mod pruebas {
    use super::*;

    #[test]
    fn instituciones_y_personas() {
        for i in [
            "Banco de Previsión Social", "Naciones Unidas", "Real Academia Española", "Gobierno de Chile", "Presidencia de la República", "Médicos sin Fronteras", "Save the Children", "Unión Europea",
            "Intendencia de Montevideo", "American Psychological Association", "Deutsche Bank", "United Nations", "Colegio de Psicólogos", "El País", "Red de Atención Primaria", "{Acme Salud}", "Acme Salud,",
        ] {
            assert!(es_institucion(i), "{i}");
            assert_eq!(autor_apa(i), sin_marca(i));
            assert_eq!(invertir_nombre(i), i);
        }
        for (p, apa) in [
            ("José Ortega y Gasset", "Ortega y Gasset, J."), ("María del Carmen López", "López, M. C."), ("Álex de la Iglesia", "de la Iglesia, Á."), ("Ana Banco", "Banco, A."), ("Leonardo da Vinci", "da Vinci, L."),
            ("Duarte I", "Duarte, I."), ("García López MJ", "García López, M. J."), ("ANA PAZ", "PAZ, A."), ("Frankl, Viktor Emil", "Frankl, V. E."), ("Martin Luther King Jr.", "King, M. L., Jr."),
        ] {
            assert!(!es_institucion(p), "{p}");
            assert_eq!(autor_apa(p), apa);
        }
    }

    #[test]
    fn la_marca_solo_cuando_hace_falta() {
        assert_eq!(institucion("Naciones Unidas"), "Naciones Unidas");
        assert_eq!(institucion("{Acme Salud}"), "Acme Salud,");
        assert_eq!(institucion("Department of Health, Education, and Welfare"), "Department of Health,, Education, and Welfare");
        assert_eq!(sin_marca("Department of Health,, Education, and Welfare"), "Department of Health, Education, and Welfare");
        assert_eq!(institucion("UNESCO"), "UNESCO");
        let r = Referencia { titulo: "T".into(), autores: "Acme Salud,; Paz, Ana".into(), anio: Some(2020), ..Default::default() };
        assert_eq!((apa(&r).0.as_str(), cita_corta(&r).as_str()), ("Acme Salud, & Paz, A. (2020). T.", "(Acme Salud & Paz, 2020)"));
        assert_eq!((clave_de_cita("{Dep of Health, Education}", Some(2020)), clave_de_cita("Acme Salud,; Paz, Ana", Some(2020))), ("depofhealtheducation2020".into(), "acmesalud2020".into()));
        // «(Duarte, 2020)», no «(I, 2020)»; y el mismo apellido que en la lista
        assert_eq!(["Duarte I", "Ludwig van Beethoven", "José Ortega y Gasset", "Ana Paz", "UNESCO"].map(apellido_cita), ["Duarte", "van Beethoven", "Ortega y Gasset", "Paz", "UNESCO"]);
        assert_eq!((entre_llaves("{a} y {b}"), entre_llaves("{a {b}}")), (None, Some("a {b}")));
    }

    #[test]
    fn nombres_de_las_bases() {
        for (t, bien) in [
            ("Steger MF", "Steger, M. F."), ("van der Berg H", "van der Berg, H."), ("Garcia-Diaz J.-P.", "Garcia-Diaz, J.-P."), ("Vega, A.B.", "Vega, A. B."), ("Vega, Ana", "Vega, Ana"), ("University of St Andrews,", "University of St Andrews"),
            ("Acme Salud,", "Acme Salud,"), ("{Acme Salud}", "Acme Salud,"), ("Department of Education,, Northern Territory", "Department of Education,, Northern Territory"), ("UNESCO", "UNESCO"), ("Ana Pérez", "Ana Pérez"), ("King, Martin Luther, Jr.", "King, Martin Luther, Jr."),
        ] {
            assert_eq!(persona(t), bien, "{t}");
        }
        for (t, bien) in [
            ("Steger MF, Frazier P, Oishi S.", "Steger, M. F.; Frazier, P.; Oishi, S."), ("Vega A.; Soler M.J.", "Vega, A.; Soler, M. J."), ("Pérez, A., Gómez, L. M. y Soto, E.", "Pérez, A.; Gómez, L. M.; Soto, E."),
            ("Steger, M. F. and Frazier, Patricia", "Steger, M. F.; Frazier, Patricia"), ("Steger, Michael F.; Frazier, Patricia", "Steger, Michael F.; Frazier, Patricia"), ("Frankl, Viktor", "Frankl, Viktor"),
            ("Centers for Disease Control and Prevention", "Centers for Disease Control and Prevention"), ("", ""), ("Pérez, A.", "Pérez, A."),
        ] {
            assert_eq!(personas_de_celda(t), bien, "{t}");
        }
    }

    #[test]
    fn listas_de_autores_en_una_celda() {
        for (celda, bien) in [
            ("Smith J Jr, Soler A, Paz L.", "Smith, J., Jr.; Soler, A.; Paz, L."),
            ("Soler MJ, Smith J 3rd, WHO Study Group, et al.", "Soler, M. J.; Smith, J., 3rd; WHO Study Group"),
            ("Marta Soler, Luis Paz", "Soler, Marta; Paz, Luis"),
            ("Marta Soler, Luis Paz y Ana Duarte", "Soler, Marta; Paz, Luis; Duarte, Ana"),
            ("Marta Soler y Luis Paz", "Soler, Marta; Paz, Luis"),
            ("García Pérez, María José", "García Pérez, María José"),
            ("Santiago Cruz, Ana Laura", "Santiago Cruz, Ana Laura"),
            ("Frankl, Viktor Emil", "Frankl, Viktor Emil"),
            ("Pérez, A., Soto, E.", "Pérez, A.; Soto, E."),
        ] {
            assert_eq!(personas_de_celda(celda).replace("Jr;", "Jr.;"), bien, "{celda}");
        }
    }
}
