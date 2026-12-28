//! Los mismos bloques que `word`, en LaTeX: un `.tex` y su `.bib` juntos en un ZIP. Las citas de obras de la biblioteca
//! salen como `\parencite`, para que la lista de referencias la escriba BibLaTeX.
use crate::formatos::{self, Referencia};
use crate::word::{comprimir, lineas, pesos, Bloque, Bloque::*, Hoja};
use std::collections::{BTreeSet, HashMap};

/// Texto que LaTeX entiende con cualquiera de sus motores.
fn escapar(t: &str) -> String {
    let mut s = String::with_capacity(t.len() + 16);
    for c in t.chars() {
        let mates = |m: &str| format!("\\ensuremath{{{m}}}");
        match c {
            '\\' => s.push_str("\\textbackslash{}"),
            '&' | '%' | '$' | '#' | '_' | '{' | '}' => s.extend(['\\', c]),
            '~' => s.push_str("\\textasciitilde{}"),
            '^' => s.push_str("\\textasciicircum{}"),
            '<' => s.push_str("\\textless{}"),
            '>' => s.push_str("\\textgreater{}"),
            '|' => s.push_str("\\textbar{}"),
            '"' => s.push_str("\\textquotedbl{}"),
            // un corchete o un asterisco al empezar una fila, detrás de \\, se tomarían por una opción
            '*' | crate::word::ASTERISCO => s.push_str(if s.is_empty() { "{*}" } else { "*" }),
            '[' => s.push_str("{[}"),
            ']' => s.push_str("{]}"),
            '\u{a0}' | '\u{202f}' | '\u{2009}' => s.push('~'),
            '\u{ad}' | '\u{200b}' | '\u{200c}' | '\u{200d}' | '\u{feff}' => {}
            '–' => s.push_str("--"),
            '—' => s.push_str("---"),
            '…' => s.push_str("\\ldots{}"),
            '‑' => s.push('-'),
            '•' => s.push_str("\\textbullet{}"),
            _ => match simbolo(c) {
                Some(m) => s.push_str(&mates(m)),
                None => s.push(c),
            },
        }
    }
    s
}

fn simbolo(c: char) -> Option<&'static str> {
    Some(match c {
        '≤' => "\\leq", '≥' => "\\geq", '≠' => "\\neq", '≈' => "\\approx", '−' => "-", '×' => "\\times", '÷' => "\\div", '±' => "\\pm", '∗' => "\\ast", '√' => "\\surd", '∞' => "\\infty", '∑' => "\\sum", '∆' | 'Δ' => "\\Delta",
        '→' => "\\rightarrow", '←' => "\\leftarrow", '↔' => "\\leftrightarrow", '↑' => "\\uparrow", '↓' => "\\downarrow", '′' => "'", '✓' => "\\surd",
        'α' => "\\alpha", 'β' => "\\beta", 'γ' => "\\gamma", 'δ' => "\\delta", 'ε' => "\\varepsilon", 'ζ' => "\\zeta", 'η' => "\\eta", 'θ' => "\\theta", 'ι' => "\\iota", 'κ' => "\\kappa", 'λ' => "\\lambda", 'μ' | 'µ' => "\\mu", 'ν' => "\\nu",
        'ξ' => "\\xi", 'π' => "\\pi", 'ρ' => "\\rho", 'σ' | 'ς' => "\\sigma", 'τ' => "\\tau", 'υ' => "\\upsilon", 'φ' => "\\varphi", 'ϕ' => "\\phi", 'χ' => "\\chi", 'ψ' => "\\psi", 'ω' => "\\omega", 'Γ' => "\\Gamma", 'Θ' => "\\Theta",
        'Λ' => "\\Lambda", 'Σ' => "\\Sigma", 'Φ' => "\\Phi", 'Ψ' => "\\Psi", 'Ω' => "\\Omega", '²' => "^2", '³' => "^3", '¹' => "^1", '₀' => "_0", '₁' => "_1", '₂' => "_2", '₃' => "_3",
        _ => return None,
    })
}

/// Las citas del texto que son de obras de la biblioteca.
struct Citas {
    /// «Steger et al., 2006» → clave. Vacía si dos obras se citan igual.
    claves: HashMap<String, String>,
    grupo: regex::Regex,
    parte: regex::Regex,
    /// Referencia en APA, sin formato → clave.
    lista: HashMap<String, String>,
}

impl Citas {
    fn de(refs: &[Referencia]) -> Self {
        let mut claves: HashMap<String, String> = HashMap::new();
        let mut lista = HashMap::new();
        for r in refs.iter().filter(|r| !r.clave.is_empty()) {
            let corta = formatos::cita_corta(r);
            let corta = corta.trim_start_matches('(').trim_end_matches(')').to_string();
            claves.entry(corta).and_modify(|k| k.clear()).or_insert_with(|| r.clave.clone());
            lista.insert(formatos::apa(r).0, r.clave.clone());
        }
        let expresion = |e: &str| regex::Regex::new(e).expect("expresión fija");
        Citas { claves, lista, grupo: expresion(r"\(([^()]{5,600})\)"), parte: expresion(r"^(.*?)(?:, pp?\. ([\d–\-, ]+))?$") }
    }

    /// «Steger et al., 2006, p. 5; Frankl, 2000» → `\parencites[5]{steger2006}{frankl2000}`
    fn orden(&self, dentro: &str) -> Option<(String, Vec<&str>)> {
        let mut v = vec![];
        for p in dentro.split(';') {
            let m = self.parte.captures(p.trim())?;
            let clave = self.claves.get(&m[1]).filter(|k| !k.is_empty())?;
            v.push((clave.as_str(), m.get(2).map_or(String::new(), |x| x.as_str().trim().replace('–', "--"))));
        }
        let cuerpo: String = v.iter().map(|(k, p)| if p.is_empty() { format!("{{{k}}}") } else { format!("[{p}]{{{k}}}") }).collect();
        Some((format!("\\{}{cuerpo}", if v.len() > 1 { "parencites" } else { "parencite" }), v.into_iter().map(|x| x.0).collect()))
    }

    fn texto(&self, t: &str) -> String {
        let (mut s, mut desde) = (String::new(), 0);
        for m in self.grupo.captures_iter(t) {
            let todo = m.get(0).expect("siempre está");
            if let Some((orden, _)) = self.orden(&m[1]) {
                s.push_str(&escapar(&t[desde..todo.start()]));
                s.push_str(&orden);
                desde = todo.end();
            }
        }
        s + &escapar(&t[desde..])
    }

    fn con_formato(&self, t: &str, salto: &str) -> String {
        lineas(t)
            .into_iter()
            .map(|l| {
                l.into_iter()
                    .map(|(x, negrita, cursiva)| {
                        let x = self.texto(&x);
                        let x = if cursiva { format!("\\emph{{{x}}}") } else { x };
                        if negrita { format!("\\textbf{{{x}}}") } else { x }
                    })
                    .collect::<String>()
            })
            .collect::<Vec<_>>()
            .join(salto)
    }
}

pub fn tex(titulo: &str, bloques: &[Bloque], hoja: Hoja, refs: &[Referencia], en: bool) -> String {
    let c = Citas::de(refs);
    let mut s = String::new();
    let mut sin_citar: BTreeSet<String> = BTreeSet::new();
    let (mut en_lista, mut lista_puesta) = (false, false);
    let mut sueltas: Vec<String> = vec![];
    // el título del documento va en \maketitle: si es el único de primer nivel, los demás suben uno
    let con_titulo = matches!(bloques.first(), Some(Titulo(1, t)) if t == titulo);
    let sube = usize::from(con_titulo && bloques.iter().filter(|b| matches!(b, Titulo(1, _))).count() == 1);
    let cerrar_sueltas = |s: &mut String, sueltas: &mut Vec<String>| {
        if !sueltas.is_empty() {
            s.push_str(&format!("\\begin{{hangparas}}{{1.27cm}}{{1}}\n{}\n\\end{{hangparas}}\n\n", std::mem::take(sueltas).join("\n\n")));
        }
    };
    for (i, b) in bloques.iter().enumerate() {
        let punto = matches!(b, Punto(_));
        if punto != en_lista {
            s.push_str(if punto { "\\begin{itemize}\n" } else { "\\end{itemize}\n\n" });
            en_lista = punto;
        }
        if !matches!(b, Referencia(_)) {
            cerrar_sueltas(&mut s, &mut sueltas);
        }
        match b {
            Titulo(..) if i == 0 && con_titulo => {}
            Titulo(k, t) => s.push_str(&format!("\\{}{{{}}}\n\n", ["section", "section", "subsection", "subsubsection"][usize::from(*k).min(3) - sube], c.con_formato(t, " "))),
            Parrafo(t) => s.push_str(&format!("{}\n\n", c.con_formato(t, "\\\\\n"))),
            Punto(t) => s.push_str(&format!("  \\item {}\n", c.con_formato(t, "\\\\\n"))),
            Cita(t) => s.push_str(&format!("\\begin{{quote}}\n{}\n\\end{{quote}}\n\n", c.con_formato(t, "\\\\\n"))),
            Codigo(t) => s.push_str(&format!("\\begin{{quote}}\\ttfamily\\raggedright\n{}\n\\end{{quote}}\n\n", t.lines().map(escapar).collect::<Vec<_>>().join("\\\\\n"))),
            Salto => s.push_str("\\clearpage\n\n"),
            Tabla(f) if !f.is_empty() => s.push_str(&tabla(f, &c)),
            Tabla(_) => {}
            Referencia(t) => match c.lista.get(&lineas(t).concat().into_iter().map(|x| x.0).collect::<String>()) {
                Some(k) => {
                    sin_citar.insert(k.clone());
                    if !std::mem::replace(&mut lista_puesta, true) {
                        s.push_str("\\printbibliography[heading=none]\n\n");
                    }
                }
                None => sueltas.push(c.con_formato(t, " ")),
            },
        }
    }
    if en_lista {
        s.push_str("\\end{itemize}\n\n");
    }
    cerrar_sueltas(&mut s, &mut sueltas);
    // si se cita algo y el documento no traía su lista, se pone al final
    if !lista_puesta && s.contains("\\parencite") {
        s.push_str("\\printbibliography\n\n");
    }
    let idioma = if en { "english" } else { "spanish,es-noshorthands,es-tabla" };
    let nocite = if sin_citar.is_empty() { String::new() } else { format!("\\nocite{{{}}}\n", sin_citar.into_iter().collect::<Vec<_>>().join(",")) };
    format!(
        "% {}\n\\documentclass[12pt{}]{{article}}\n\\usepackage{{iftex}}\n\\ifPDFTeX\n  \\usepackage[utf8]{{inputenc}}\n  \\usepackage[T1]{{fontenc}}\n  \\usepackage{{textcomp}}\n\\else\n  \\usepackage{{fontspec}}\n\\fi\n\\usepackage[{idioma}]{{babel}}\n\\usepackage{{csquotes}}\n\\usepackage[{},margin=2.54cm]{{geometry}}\n\\usepackage{{array,booktabs,longtable,hanging}}\n\\usepackage[style=apa,backend=biber]{{biblatex}}\n\\addbibresource{{referencias.bib}}\n\\usepackage[hidelinks]{{hyperref}}\n\\setcounter{{secnumdepth}}{{0}}\n\n\\title{{{}}}\n\\author{{}}\n\\date{{}}\n\n\\begin{{document}}\n\\maketitle\n{nocite}\n{s}\\end{{document}}\n",
        if en { "Compile with: latexmk -pdf document.tex (biber is needed for the references)" } else { "Para compilarlo: latexmk -pdf documento.tex (hace falta biber para las referencias)" },
        if hoja.apaisado { ",landscape" } else { "" },
        if hoja.carta { "letterpaper" } else { "a4paper" },
        escapar(titulo),
    )
}

fn tabla(f: &[Vec<String>], c: &Citas) -> String {
    let p = pesos(f);
    let total: f64 = p.iter().sum();
    let columnas: String = p.iter().map(|x| format!(">{{\\raggedright\\arraybackslash}}p{{\\dimexpr {:.3}\\linewidth-2\\tabcolsep\\relax}}", x / total)).collect();
    let fila = |v: &Vec<String>, negrita: bool| {
        let celdas: Vec<String> = (0..p.len())
            .map(|i| {
                let t = c.con_formato(v.get(i).map_or("", String::as_str), "\\newline ");
                if negrita && !t.is_empty() { format!("\\textbf{{{t}}}") } else { t }
            })
            .collect();
        format!("{} \\\\\n", celdas.join(" & "))
    };
    format!("{{\\small\n\\begin{{longtable}}{{{columnas}}}\n\\toprule\n{}\\midrule\n\\endhead\n{}\\bottomrule\n\\end{{longtable}}}}\n\n", fila(&f[0], true), f[1..].iter().map(|x| fila(x, false)).collect::<Vec<_>>().join("\\addlinespace\n"))
}

/// El ZIP que se sube tal cual a Overleaf.
pub fn paquete(titulo: &str, bloques: &[Bloque], hoja: Hoja, refs: &[Referencia], en: bool) -> Result<Vec<u8>, String> {
    let t = tex(titulo, bloques, hoja, refs, en);
    // solo las obras que el documento usa
    let usada = |k: &str| t.contains(&format!("{{{k}}}")) || t.lines().find(|l| l.starts_with("\\nocite{")).is_some_and(|l| l[8..].trim_end_matches('}').split(',').any(|x| x == k));
    let v: Vec<Referencia> = refs.iter().filter(|r| !r.clave.is_empty() && usada(&r.clave)).cloned().collect();
    comprimir(&[(if en { "document.tex" } else { "documento.tex" }.into(), t), ("referencias.bib".into(), formatos::escribir_bibtex(&v))])
}

#[cfg(test)]
mod pruebas {
    use super::*;

    fn refs() -> Vec<Referencia> {
        let r = |t: &str, a: &str, n: i64, k: &str| Referencia { titulo: t.into(), autores: a.into(), anio: Some(n), revista: "Revista Imaginaria".into(), clave: k.into(), ..Default::default() };
        vec![r("Sentido", "Prueba, Ana; Otra, Eva; Más, Luz", 2006, "prueba2006"), r("Hábito", "Ejemplo, Luis", 2010, "ejemplo2010"), r("Uno", "Doble, Eva", 2011, "doble2011"), r("Dos", "Doble, Eva", 2011, "doble2011a")]
    }

    #[test]
    fn citas_y_lista() {
        let r = refs();
        let v = [
            Titulo(1, "Mi 50 % & yo".into()),
            Titulo(2, "Marco".into()),
            Parrafo("El *sentido* protege (Prueba et al., 2006, p. 5; Ejemplo, 2010) y χ² ≤ .05 (n = 30) (Doble, 2011).".into()),
            Punto("a_b".into()),
            Tabla(vec![vec!["A".into(), "B".into()], vec!["[1]".into(), "x\ny".into()]]),
            Titulo(2, "Referencias".into()),
            Referencia(crate::estilos::en_marcas(&formatos::apa(&r[0]).1)),
            Referencia("Ajena, A. (1999). *Otra cosa*.".into()),
        ];
        let t = tex("Mi 50 % & yo", &v, Hoja { apaisado: true, carta: true }, &r, false);
        assert!(t.contains("[letterpaper,margin=2.54cm]{geometry}"), "{t}");
        assert!(t.contains("\\title{Mi 50 \\% \\& yo}") && t.contains("\\section{Marco}") && !t.contains("\\section{Mi 50"), "{t}");
        assert!(t.contains("El \\emph{sentido} protege \\parencites[5]{prueba2006}{ejemplo2010} y \\ensuremath{\\chi}\\ensuremath{^2} \\ensuremath{\\leq} .05 (n = 30) (Doble, 2011)."), "{t}");
        assert!(t.contains("\\nocite{prueba2006}") && t.contains("\\printbibliography[heading=none]") && t.contains("\\begin{hangparas}{1.27cm}{1}\nAjena, A. (1999). \\emph{Otra cosa}."), "{t}");
        assert!(t.contains("  \\item a\\_b\n\\end{itemize}") && t.contains("{[}1{]} & x\\newline y \\\\"), "{t}");
        // cada entorno que se abre se cierra, y las llaves cuadran
        for e in ["document", "itemize", "longtable", "hangparas"] {
            assert_eq!(t.matches(&format!("\\begin{{{e}}}")).count(), t.matches(&format!("\\end{{{e}}}")).count(), "{e}");
        }
        let sin = t.replace("\\{", "").replace("\\}", "");
        assert_eq!(sin.matches('{').count(), sin.matches('}').count());
        let b = paquete("Mi 50 % & yo", &v, Hoja::default(), &r, false).unwrap();
        let mut z = zip::ZipArchive::new(std::io::Cursor::new(&b[..])).unwrap();
        let bib = std::io::read_to_string(z.by_name("referencias.bib").unwrap()).unwrap();
        assert!(bib.contains("prueba2006") && bib.contains("ejemplo2010") && !bib.contains("doble2011"), "{bib}");
    }
}
