//! Lo que sale del riesgo de sesgo: la figura (tabla de semáforos y barras), el anexo con las razones y el CSV.
//!
//! La idea de las figuras es de robvis (McGuinness, MIT); el código es propio.
use super::instrumentos::{por_resultado, Dominio, Instrumento, JUICIOS, RESPUESTAS};
use super::{Estudio, Juicio, Tabla};
use crate::formatos::{esc, figura};
use crate::word::Bloque;

/// Una columna de la figura: un dominio, si el estudio sirve para la pregunta (solo QUADAS-2) o el estudio entero.
enum Columna {
    Dominio(usize),
    Aplica(usize),
    Total,
}

impl Columna {
    fn todas(ins: &Instrumento) -> Vec<Columna> {
        (0..ins.dominios.len()).map(Columna::Dominio).chain((0..ins.aplica.len()).map(Columna::Aplica)).chain([Columna::Total]).collect()
    }
    fn siglas(&self, en: bool) -> String {
        match self {
            Columna::Dominio(i) => format!("D{}", i + 1),
            Columna::Aplica(i) => format!("A{}", i + 1),
            Columna::Total => if en { "Overall" } else { "Total" }.into(),
        }
    }
    fn nombre(&self, ins: &Instrumento, en: bool) -> String {
        match self {
            Columna::Dominio(i) => dominio(&ins.dominios[*i], en).into(),
            Columna::Aplica(i) => format!("{}: {}", if en { "Applicability" } else { "Aplicabilidad" }, dominio(&ins.dominios[*i], en).to_lowercase()),
            Columna::Total => if en { "Overall" } else { "Total" }.into(),
        }
    }
    fn juicio<'a>(&self, e: &'a Estudio) -> Option<&'a str> {
        match self {
            Columna::Dominio(i) => e.juicios[*i].as_ref().map(|j| j.juicio.as_str()),
            Columna::Aplica(i) => e.aplica[*i].as_ref().map(|j| j.juicio.as_str()),
            Columna::Total => e.final_(),
        }
    }
}

fn dominio(d: &Dominio, en: bool) -> &'static str {
    if en { d.nombre_en } else { d.nombre }
}

fn de(id: &str) -> &'static (&'static str, &'static str, &'static str, &'static str, &'static str) {
    JUICIOS.iter().find(|j| j.0 == id).unwrap_or(&JUICIOS[JUICIOS.len() - 1])
}

/// La tabla de semáforos y, debajo, cuánto hay de cada juicio en cada dominio. El signo va dentro: se lee sin ver el color.
pub fn svg(t: &Tabla, en: bool) -> Option<String> {
    let ins = t.instrumento?;
    let tr = |es: &'static str, ing: &'static str| if en { ing } else { es };
    let (izq, paso, alto_fila) = (230, 58, 34);
    let columnas = Columna::todas(ins);
    let ancho = (izq + paso * columnas.len() as i32 + 30).max(760);
    let cabeza = if t.resultado.is_empty() { 76 } else { 96 };
    let mut s = String::new();
    let titulo = |x: i32, y: i32, t: &str, extra: &str| format!("<text x=\"{x}\" y=\"{y}\"{extra}>{}</text>", esc(t));
    s += &titulo(20, 30, &format!("{} · {}", tr("Riesgo de sesgo", "Risk of bias"), if en { ins.nombre_en } else { ins.nombre }), " font-size=\"16\" font-weight=\"bold\"");
    if !t.resultado.is_empty() {
        s += &titulo(20, 50, &recortar(&format!("{} {}", tr("Resultado:", "Outcome:"), t.resultado), 90), "");
    }
    for (i, col) in columnas.iter().enumerate() {
        let x = izq + paso * i as i32 + paso / 2;
        s += &titulo(x, cabeza - 12, &col.siglas(en), " text-anchor=\"middle\" font-weight=\"600\"");
    }
    let mut y = cabeza;
    for (k, e) in t.estudios.iter().enumerate() {
        if k % 2 == 0 {
            s += &format!("<rect x=\"14\" y=\"{y}\" width=\"{}\" height=\"{alto_fila}\" fill=\"#f4f6fa\"/>", ancho - 28);
        }
        s += &titulo(20, y + 22, &recortar(&e.cita, 30), "");
        for (i, col) in columnas.iter().enumerate() {
            let (cx, cy) = (izq + paso * i as i32 + paso / 2, y + alto_fila / 2);
            match col.juicio(e) {
                Some(j) => s += &format!("<circle cx=\"{cx}\" cy=\"{cy}\" r=\"12\" fill=\"{}\"/><text x=\"{cx}\" y=\"{}\" text-anchor=\"middle\" fill=\"#fff\" font-weight=\"bold\" font-size=\"15\">{}</text>", de(j).4, cy + 5, de(j).3),
                None => s += &format!("<circle cx=\"{cx}\" cy=\"{cy}\" r=\"11\" fill=\"none\" stroke=\"#b5bdca\" stroke-dasharray=\"3 3\"/>"),
            }
        }
        y += alto_fila;
    }
    y += 34;
    let (x0, largo) = (330, ancho - 330 - 40);
    for col in &columnas {
        let total = matches!(col, Columna::Total);
        let nombre = if total { col.nombre(ins, en) } else { format!("{} · {}", col.siglas(en), col.nombre(ins, en)) };
        s += &titulo(20, y + 16, &recortar(&nombre, 46), if total { " font-weight=\"600\"" } else { "" });
        let todos: Vec<&str> = t.estudios.iter().filter_map(|e| col.juicio(e)).collect();
        let mut x = f64::from(x0);
        s += &format!("<rect x=\"{x0}\" y=\"{y}\" width=\"{largo}\" height=\"22\" fill=\"#eceff4\"/>");
        for id in ins.juicios {
            let c = todos.iter().filter(|j| *j == id).count();
            if c > 0 {
                let w = f64::from(largo) * c as f64 / t.estudios.len() as f64;
                s += &format!("<rect x=\"{x:.1}\" y=\"{y}\" width=\"{w:.1}\" height=\"22\" fill=\"{}\" stroke=\"#fff\"/>", de(id).4);
                if w > 18.0 {
                    s += &format!("<text x=\"{:.1}\" y=\"{}\" text-anchor=\"middle\" fill=\"#fff\" font-weight=\"600\" font-size=\"12\">{c}</text>", x + w / 2.0, y + 15);
                }
                x += w;
            }
        }
        y += 30;
    }
    y += 14;
    let mut x = 20;
    for id in ins.juicios {
        let j = de(id);
        let nombre = if en { j.2 } else { j.1 };
        s += &format!("<circle cx=\"{}\" cy=\"{y}\" r=\"10\" fill=\"{}\"/><text x=\"{}\" y=\"{}\" text-anchor=\"middle\" fill=\"#fff\" font-weight=\"bold\">{}</text>", x + 10, j.4, x + 10, y + 5, j.3);
        s += &titulo(x + 26, y + 5, nombre, "");
        x += 50 + 8 * nombre.chars().count() as i32;
    }
    y += 26;
    let s = format!("<svg xmlns=\"http://www.w3.org/2000/svg\" width=\"{ancho}\" height=\"{y}\" viewBox=\"0 0 {ancho} {y}\" font-family=\"-apple-system, Helvetica, Arial, sans-serif\" font-size=\"13\" fill=\"#1d2738\"><rect width=\"{ancho}\" height=\"{y}\" fill=\"#fff\"/>{s}</svg>");
    // lo que dice cada círculo, estudio por estudio
    let llave: Vec<String> = columnas.iter().filter(|c| !matches!(c, Columna::Total)).map(|c| format!("{}: {}", c.siglas(en), c.nombre(ins, en))).collect();
    let mut dice = format!("{}. ", llave.join("; "));
    for e in &t.estudios {
        let v: Vec<String> = columnas.iter().map(|c| format!("{} {}", c.siglas(en), c.juicio(e).map_or(tr("sin valorar", "not assessed").into(), |j| if en { de(j).2 } else { de(j).1 }.to_lowercase()))).collect();
        dice += &format!("{}: {}. ", e.cita, v.join(", "));
    }
    Some(figura(s, &format!("{} · {}", tr("Riesgo de sesgo", "Risk of bias"), if en { ins.nombre_en } else { ins.nombre }), &dice))
}

fn recortar(s: &str, n: usize) -> String {
    if s.chars().count() <= n { s.into() } else { s.chars().take(n - 1).collect::<String>() + "…" }
}

/// Para el anexo: la tabla con los juicios y, estudio por estudio, las razones con su cita.
pub fn documento(t: &Tabla, revision: &str, en: bool) -> Vec<Bloque> {
    let tr = |es: &str, ing: &str| if en { ing.to_string() } else { es.to_string() };
    let l = |s: &str| crate::word::literal(s);
    let Some(ins) = t.instrumento else { return vec![] };
    let columnas = Columna::todas(ins);
    let nombre = |j: &str| if en { de(j).2 } else { de(j).1 };
    let mut v = vec![Bloque::Titulo(1, l(&format!("{} · {revision}", tr("Riesgo de sesgo", "Risk of bias")))), Bloque::Parrafo(l(&format!("{} {} ({}).", tr("Instrumento:", "Tool:"), if en { ins.nombre_en } else { ins.nombre }, if en { ins.para_en } else { ins.para })))];
    let mut filas = vec![std::iter::once(tr("Estudio", "Study")).chain(columnas.iter().map(|c| c.nombre(ins, en))).collect::<Vec<_>>()];
    filas.extend(t.estudios.iter().map(|e| std::iter::once(e.cita.clone()).chain(columnas.iter().map(|c| c.juicio(e).map_or("—", nombre).to_string())).collect()));
    v.push(Bloque::Tabla(filas));
    if por_resultado(ins) {
        v.insert(2, Bloque::Parrafo(l(&if t.resultado.is_empty() { tr("Falta decir de qué resultado son los juicios.", "The outcome these judgements are about is missing.") } else { format!("{} {}.", tr("Resultado valorado:", "Outcome assessed:"), t.resultado.trim_end_matches('.')) })));
    }
    if let Some(a) = &t.acuerdo {
        v.push(Bloque::Parrafo(l(&a.frase(en))));
    }
    // lo que salió de la regla y no ha confirmado nadie no puede leerse como un juicio
    let lista = |f: &dyn Fn(&Estudio) -> bool| t.estudios.iter().filter(|e| f(e)).map(|e| e.cita.as_str()).collect::<Vec<_>>().join("; ");
    let solos = lista(&|e| e.global.is_none() && e.propuesto().is_some());
    if !solos.is_empty() {
        v.push(Bloque::Parrafo(l(&format!("{} {solos}.", tr("Total propuesto por la regla (el peor dominio), sin confirmar:", "Overall judgement proposed by the rule (worst domain), not confirmed:")))));
    }
    let dudas = lista(&|e| e.varias_dudas(ins));
    if !dudas.is_empty() {
        v.push(Bloque::Parrafo(l(&format!("{} {dudas}.", tr("Con algunas dudas en varios dominios, falta decidir si juntas suman «alto»:", "Some concerns in several domains; whether together they amount to “high” is still to be decided:")))));
    }
    v.push(Bloque::Titulo(2, tr("Razones", "Reasons")));
    for e in &t.estudios {
        let con_razon: Vec<(String, &Juicio, &[_])> = columnas
            .iter()
            .filter_map(|c| {
                Some(match c {
                    Columna::Dominio(i) => (c.nombre(ins, en), e.juicios[*i].as_ref()?, ins.dominios[*i].preguntas),
                    Columna::Aplica(i) => (c.nombre(ins, en), e.aplica[*i].as_ref()?, &[][..]),
                    Columna::Total => (c.nombre(ins, en), e.global.as_ref()?, &[][..]),
                })
            })
            .filter(|(_, j, _)| !j.razon.is_empty() || !j.cita.is_empty() || !j.respuestas.is_empty())
            .collect();
        if con_razon.is_empty() {
            continue;
        }
        v.push(Bloque::Titulo(3, l(&format!("{}. {}", e.cita, e.titulo))));
        for (d, j, preguntas) in con_razon {
            let cita = if j.cita.is_empty() { String::new() } else { format!(" «{}»{}", l(&j.cita), j.pagina.map(|p| format!(" ({} {p})", tr("p.", "p."))).unwrap_or_default()) };
            let contestado: Vec<String> = preguntas.iter().zip(&j.respuestas).filter_map(|(p, r)| RESPUESTAS.iter().find(|x| x.0 == r).map(|x| if en { format!("{} {}", p.1, x.2.to_lowercase()) } else { format!("{} {}", p.0, x.1.to_lowercase()) })).collect();
            let contestado = if contestado.is_empty() { String::new() } else { format!(" [{}]", l(&contestado.join("; "))) };
            v.push(Bloque::Punto(format!("**{d}: {}.** {}{cita}{contestado}", nombre(&j.juicio).to_lowercase(), l(&j.razon))));
        }
    }
    v
}

pub fn csv(t: &Tabla) -> String {
    let Some(ins) = t.instrumento else { return String::new() };
    // con las columnas que espera robvis (estudio, D1…Dn, total) y, detrás, lo que robvis no usa. Los juicios van en inglés en los
    // dos idiomas: son los nombres que robvis reconoce
    let nombre = |j: Option<&str>| j.map_or(String::new(), |j| de(j).2.to_string());
    let (aplica, resto): (Vec<Columna>, Vec<Columna>) = Columna::todas(ins).into_iter().partition(|c| matches!(c, Columna::Aplica(_)));
    let columnas: Vec<Columna> = resto.into_iter().chain(aplica).collect();
    let mut filas = vec![std::iter::once("Study".to_string()).chain(columnas.iter().map(|c| c.siglas(true))).collect::<Vec<_>>()];
    filas.extend(t.estudios.iter().map(|e| std::iter::once(e.cita.clone()).chain(columnas.iter().map(|c| nombre(c.juicio(e)))).collect()));
    filas.iter().map(|f| crate::formatos::csv(f)).collect::<Vec<_>>().join("\n") + "\n"
}
