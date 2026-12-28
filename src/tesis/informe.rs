//! La matriz de consistencia y el plan de la tesis, para verlos o llevarlos a Word.
use super::{CLASES, DE_PREGUNTA, Evidencia, Nodo, DE_METODO, DE_VARIABLE};
use crate::word::{literal, Bloque, Bloque::*};
use rusqlite::Connection;
use serde::Serialize;
use std::collections::BTreeSet;

/// Una fila: la pregunta con lo que se deriva de ella. La primera es la general.
#[derive(Serialize, Debug, Clone, Default, PartialEq)]
pub struct Fila {
    pub general: bool,
    pub preguntas: Vec<i64>,
    pub objetivos: Vec<i64>,
    pub hipotesis: Vec<i64>,
    pub variables: Vec<i64>,
}

/// Cruza preguntas, objetivos, hipótesis y variables siguiendo de qué cuelga cada una. Lo que está suelto va al final.
pub fn consistencia(v: &[Nodo]) -> Vec<Fila> {
    let de = |t: &'static str, padres: Vec<i64>| -> Vec<i64> { v.iter().filter(|n| n.tipo == t && n.padre_id.is_some_and(|p| padres.contains(&p))).map(|n| n.id).collect() };
    let mut usados: BTreeSet<i64> = BTreeSet::new();
    let mut fila = |general: bool, preguntas: Vec<i64>, objetivos: Vec<i64>| {
        let mut hipotesis = de("hipotesis", preguntas.iter().chain(&objetivos).copied().collect());
        hipotesis.dedup();
        let variables = de("variable", hipotesis.iter().chain(&objetivos).copied().collect());
        usados.extend(preguntas.iter().chain(&objetivos).chain(&hipotesis).chain(&variables));
        Fila { general, preguntas, objetivos, hipotesis, variables }
    };
    let mut filas = vec![];
    let raices: Vec<i64> = v.iter().filter(|n| n.tipo == "pregunta" && n.padre_id.is_none()).map(|n| n.id).collect();
    for r in raices {
        let generales = de("objetivo", vec![r]);
        let especificas = de("pregunta", vec![r]);
        let responde = |n: &&Nodo, ps: &[i64]| n.enlaces.iter().any(|p| ps.contains(p));
        let sueltos: Vec<i64> = de("objetivo", generales.clone()).into_iter().filter(|o| v.iter().any(|n| n.id == *o && n.enlaces.is_empty())).collect();
        filas.push(fila(true, vec![r], generales));
        for p in especificas {
            // hasta tres niveles de preguntas caben en la misma fila que la suya
            let mut ps = vec![p];
            let mut i = 0;
            while i < ps.len() {
                ps.extend(de("pregunta", vec![ps[i]]));
                i += 1;
            }
            let mut os = de("objetivo", ps.clone());
            os.extend(v.iter().filter(|n| n.tipo == "objetivo" && responde(n, &ps)).map(|n| n.id));
            os.sort();
            os.dedup();
            filas.push(fila(false, ps, os));
        }
        // objetivos específicos que cuelgan del general, sin pregunta propia
        for o in sueltos {
            filas.push(fila(false, vec![], vec![o]));
        }
    }
    let resto = |t: &str| v.iter().filter(|n| n.tipo == t && !usados.contains(&n.id)).map(|n| n.id).collect::<Vec<_>>();
    let f = Fila { general: false, preguntas: resto("pregunta"), objetivos: resto("objetivo"), hipotesis: resto("hipotesis"), variables: resto("variable") };
    if f != Fila::default() {
        filas.push(f);
    }
    filas
}

/// Los rótulos de los documentos, en inglés.
pub(super) const EN_INGLES: &[(&str, &str)] = &[
    ("Matriz de consistencia", "Consistency matrix"),
    ("Plan de tesis", "Thesis plan"),
    ("Problema", "Problem"),
    ("Objetivos", "Objectives"),
    ("Hipótesis", "Hypotheses"),
    ("Variables", "Variables"),
    ("Metodología", "Methodology"),
    ("General", "General"),
    ("Específico", "Specific"),
    ("Preguntas de investigación", "Research questions"),
    ("Operacionalización de las variables", "Operationalisation of the variables"),
    ("Variable", "Variable"),
    ("Método", "Method"),
    ("Objetivos que trata:", "Objectives it addresses:"),
    ("Referencias", "References"),
    ("(ya no está en RAGIS)", "(no longer in RAGIS)"),
    ("Definición conceptual", "Conceptual definition"),
    ("Definición operacional", "Operational definition"),
    ("Dimensiones", "Dimensions"),
    ("Indicadores", "Indicators"),
    ("Instrumento", "Instrument"),
    ("Escala de medida", "Level of measurement"),
    ("Enfoque", "Approach"),
    ("Diseño", "Design"),
    ("Población", "Population"),
    ("Muestra y muestreo", "Sample and sampling"),
    ("Técnicas e instrumentos", "Techniques and instruments"),
    ("Análisis de datos", "Data analysis"),
    ("Aspectos éticos", "Ethical aspects"),
    ("Para qué es", "Purpose"),
    ("Por qué importa", "Why it matters"),
    ("Qué se sabe ya", "What is already known"),
    ("Qué falta por saber", "What is still unknown"),
    ("Qué resultado la apoyaría", "Which result would support it"),
    ("Qué resultado la refutaría", "Which result would refute it"),
    ("Próximo paso", "Next step"),
    ("Qué decidí", "What I decided"),
    ("Explorar", "Explore"),
    ("Poner a prueba una hipótesis", "Test a hypothesis"),
    ("Comprender una experiencia", "Understand an experience"),
    ("Resolver un problema práctico", "Solve a practical problem"),
];

/// Un rótulo de los de arriba, en el idioma del documento.
pub fn rotulo(es: &str, en: bool) -> &str {
    if en { EN_INGLES.iter().find(|x| x.0 == es).map_or(es, |x| x.1) } else { es }
}

fn de_id(v: &[Nodo], id: i64) -> Option<&Nodo> {
    v.iter().find(|n| n.id == id)
}

fn lista(v: &[Nodo], ids: &[i64]) -> String {
    ids.iter().filter_map(|i| de_id(v, *i)).map(|n| literal(&n.titulo)).collect::<Vec<_>>().join("\n")
}

fn datos(n: &Nodo, campos: &[(&str, &str)], salto: &str, en: bool) -> String {
    campos.iter().filter_map(|(k, nombre)| n.datos.get(*k).map(|x| format!("*{}:* {}", rotulo(nombre, en), literal(x)))).collect::<Vec<_>>().join(salto)
}

pub fn matriz_de_consistencia(v: &[Nodo], en: bool) -> Vec<Bloque> {
    let metodo = v.iter().find(|n| n.tipo == "metodo").map(|n| datos(n, DE_METODO, "\n", en)).unwrap_or_default();
    let mut t = vec![["Problema", "Objetivos", "Hipótesis", "Variables", "Metodología"].map(|x| rotulo(x, en).to_string()).to_vec()];
    for (i, f) in consistencia(v).iter().enumerate() {
        let variables = f
            .variables
            .iter()
            .filter_map(|x| de_id(v, *x))
            .map(|n| {
                let d = datos(n, &DE_VARIABLE[2..], "\n", en);
                format!("**{}**{}{d}", literal(&n.titulo), if d.is_empty() { "" } else { "\n" })
            })
            .collect::<Vec<_>>()
            .join("\n");
        let nivel = |x: String| if x.is_empty() { x } else { format!("**{}**\n{x}", rotulo(if f.general { "General" } else { "Específico" }, en)) };
        t.push(vec![nivel(lista(v, &f.preguntas)), nivel(lista(v, &f.objetivos)), nivel(lista(v, &f.hipotesis)), variables, if i == 0 { metodo.clone() } else { String::new() }]);
    }
    vec![Titulo(1, rotulo("Matriz de consistencia", en).into()), Tabla(t)]
}

/// Una pieza de evidencia en una línea, con su cita.
fn de_evidencia(e: &Evidencia, en: bool) -> String {
    let nota = if e.nota.is_empty() { String::new() } else { format!(" — {}", literal(&e.nota)) };
    let pagina = e.pagina.map(|p| format!(", p. {p}")).unwrap_or_default();
    match e.tipo.as_str() {
        _ if !e.existe => {
            let que = [&e.titulo, &e.texto].into_iter().filter(|x| !x.is_empty()).map(|x| literal(x)).collect::<Vec<_>>().join(": ");
            let cita = if e.cita.is_empty() { String::new() } else { format!(" ({}{pagina})", literal(&e.cita)) };
            format!("{que}{cita} {}{nota}", rotulo("(ya no está en RAGIS)", en)).trim().into()
        }
        "recorte" => format!("«{}» ({}{pagina}){nota}", literal(&e.texto), literal(&e.cita)),
        "documento" => format!("{} ({}){nota}", literal(&e.titulo), literal(&e.cita)),
        "fila" => format!("{}: {}{nota}", literal(&e.cita), literal(&e.texto)),
        _ => format!("**{}** {}{nota}", literal(&e.titulo), literal(&e.texto)),
    }
}

/// El plan entero: planteamiento, variables, método y capítulos con su evidencia, y las obras citadas en APA 7.
pub fn plan(con: &Connection, v: &[Nodo], en: bool) -> rusqlite::Result<Vec<Bloque>> {
    let r = |es| rotulo(es, en);
    let mut s = vec![Titulo(1, r("Plan de tesis").into())];
    let poner = |s: &mut Vec<Bloque>, n: &Nodo| {
        if !n.texto.is_empty() {
            s.push(Parrafo(literal(&n.texto)));
        }
        if n.tipo == "pregunta" {
            s.extend(DE_PREGUNTA.iter().filter_map(|(k, nombre)| n.datos.get(*k).map(|x| (k, nombre, x))).map(|(k, nombre, x)| {
                let x = if *k == "clase" { CLASES.iter().find(|c| c.0 == *x).map_or(x.as_str(), |c| rotulo(c.1, en)) } else { x };
                Parrafo(format!("*{}:* {}", rotulo(nombre, en), literal(x)))
            }));
        }
        s.extend(n.evidencia.iter().map(|e| Punto(de_evidencia(e, en))));
    };
    for (tipo, titulo) in [("pregunta", "Preguntas de investigación"), ("objetivo", "Objetivos"), ("hipotesis", "Hipótesis")] {
        let suyos: Vec<&Nodo> = v.iter().filter(|n| n.tipo == tipo).collect();
        if suyos.is_empty() {
            continue;
        }
        s.push(Titulo(2, r(titulo).into()));
        // primero los generales y, debajo de cada uno, los suyos
        let generales = suyos.iter().filter(|n| !suyos.iter().any(|m| Some(m.id) == n.padre_id));
        for g in generales {
            s.push(Parrafo(format!("**{}**", literal(&g.titulo))));
            poner(&mut s, g);
            for h in suyos.iter().filter(|n| n.padre_id == Some(g.id)) {
                s.push(Parrafo(literal(&h.titulo)));
                poner(&mut s, h);
            }
        }
    }
    let variables: Vec<&Nodo> = v.iter().filter(|n| n.tipo == "variable").collect();
    if !variables.is_empty() {
        s.push(Titulo(2, r("Operacionalización de las variables").into()));
        let mut t = vec![std::iter::once(r("Variable").to_string()).chain(DE_VARIABLE.iter().map(|c| rotulo(c.1, en).to_string())).collect::<Vec<_>>()];
        t.extend(variables.iter().map(|n| std::iter::once(literal(&n.titulo)).chain(DE_VARIABLE.iter().map(|c| literal(n.datos.get(c.0).map(String::as_str).unwrap_or("")))).collect()));
        s.push(Tabla(t));
        variables.iter().filter(|n| !n.evidencia.is_empty()).for_each(|n| {
            s.push(Parrafo(format!("**{}**", literal(&n.titulo))));
            poner(&mut s, n);
        });
    }
    if let Some(m) = v.iter().find(|n| n.tipo == "metodo") {
        s.push(Titulo(2, r("Método").into()));
        s.extend(DE_METODO.iter().filter_map(|(k, nombre)| m.datos.get(*k).map(|x| Parrafo(format!("*{}.* {}", rotulo(nombre, en), literal(x))))));
        poner(&mut s, m);
    }
    fn capitulo(v: &[Nodo], n: &Nodo, nivel: u8, numero: &str, s: &mut Vec<Bloque>, poner: &dyn Fn(&mut Vec<Bloque>, &Nodo), en: bool) {
        s.push(Titulo(nivel, format!("{numero} {}", literal(&n.titulo))));
        let trata: Vec<String> = n.enlaces.iter().filter_map(|o| de_id(v, *o)).map(|o| literal(&o.titulo)).collect();
        if !trata.is_empty() {
            s.push(Parrafo(format!("*{}* {}", rotulo("Objetivos que trata:", en), trata.join("; "))));
        }
        poner(s, n);
        for (i, h) in v.iter().filter(|h| h.tipo == "apartado" && h.padre_id == Some(n.id)).enumerate() {
            capitulo(v, h, (nivel + 1).min(3), &format!("{numero}{}.", i + 1), s, poner, en);
        }
    }
    for (i, c) in v.iter().filter(|n| n.tipo == "capitulo").enumerate() {
        capitulo(v, c, 2, &format!("{}.", i + 1), &mut s, &poner, en);
    }
    let docs: BTreeSet<i64> = v.iter().flat_map(|n| &n.evidencia).filter_map(|e| e.doc_id).collect();
    s.extend(referencias(con, &docs)?.into_iter().map(|b| match b {
        Titulo(n, t) => Titulo(n, rotulo(&t, en).into()),
        b => b,
    }));
    Ok(s)
}

/// Las obras citadas, en APA 7 y por orden. Los datos propios no son bibliografía.
pub fn referencias(con: &Connection, docs: &BTreeSet<i64>) -> rusqlite::Result<Vec<Bloque>> {
    let obras: Vec<_> = docs.iter().filter_map(|d| crate::biblioteca::obtener(con, *d).ok()).filter(|d| !d.propio).map(|d| crate::biblioteca::a_referencia(&d)).collect();
    let mut refs: Vec<String> = crate::formatos::lista_apa(&obras, false).iter().map(|x| sin_html(&x.html)).collect();
    refs.sort_by_key(|r| crate::texto::clave_de_orden(&r.replace('*', ""), false));
    Ok(if refs.is_empty() { vec![] } else { std::iter::once(Titulo(1, "Referencias".into())).chain(refs.into_iter().map(Referencia)).collect() })
}

/// `<em>` pasa a `*…*`; lo demás, a texto.
pub fn sin_html(h: &str) -> String {
    let t = literal(h).replace("<em>", "*").replace("</em>", "*").replace("<i>", "*").replace("</i>", "*");
    let mut s = String::new();
    let mut dentro = false;
    for c in t.chars() {
        match c {
            '<' => dentro = true,
            '>' if dentro => dentro = false,
            c if !dentro => s.push(c),
            _ => {}
        }
    }
    s.replace("&lt;", "<").replace("&gt;", ">").replace("&quot;", "\"").replace("&amp;", "&")
}
