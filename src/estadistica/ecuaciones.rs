//! El modelo que se escribe con la sintaxis de lavaan (`F =~ a + b`, `y ~ F`, `a ~~ b`, `ind := a*b`), leído y comprobado. De
//! aquí salen piezas, no texto: ni Python ni R ejecutan nunca lo que se escribió.
use crate::util::{malo, Res};
use serde::Serialize;
use std::collections::{BTreeMap, BTreeSet};

#[derive(Debug, Clone, Serialize)]
pub struct Fila {
    pub izq: String,
    pub op: &'static str,
    pub der: String,
    pub etiqueta: Option<String>,
    pub fijo: Option<f64>,
    /// `NA*x`: que no se fije aunque sea la primera de su factor.
    pub libre: bool,
}

#[derive(Debug, Clone, Serialize)]
pub struct Definido {
    pub nombre: String,
    /// En orden de cálculo: («num», 2), («et», a), («op», *).
    pub rpn: Vec<(&'static str, String)>,
}

#[derive(Debug, Clone, Default, Serialize)]
pub struct Modelo {
    pub texto: String,
    pub factores: Vec<String>,
    /// Las variables observadas, en el orden en que aparecen.
    pub variables: Vec<String>,
    pub filas: Vec<Fila>,
    pub define: Vec<Definido>,
    pub efectos: Vec<Efecto>,
    /// Las flechas vuelven al mismo sitio, o hay demasiados recorridos: no se pueden contar los efectos indirectos.
    pub circulo: bool,
    /// Las variables que solo predicen se toman como son (`fixed.x` de lavaan), salvo que se escriba algo de ellas.
    pub x_fijas: bool,
}

/// Un efecto indirecto o total: por qué recorridos va, cada uno con los números de sus filas.
#[derive(Debug, Clone, Serialize)]
pub struct Efecto {
    pub de: String,
    pub a: String,
    /// uno (un recorrido) | indirecto (todos los de dos flechas o más) | total
    pub clase: &'static str,
    pub caminos: Vec<Vec<usize>>,
}

const MAX_VARIABLES: usize = 60;

#[derive(Debug, Clone, PartialEq)]
enum Pieza {
    Nombre(String),
    Numero(f64),
    Signo(&'static str),
}
use Pieza::{Nombre, Numero, Signo};

const SIGNOS: [&str; 11] = ["=~", "~~", ":=", "~", "+", "*", "-", "/", "(", ")", "^"];

fn piezas(s: &str, linea: usize) -> Res<Vec<Pieza>> {
    let mut v = vec![];
    let mut r = s.trim_start();
    while let Some(c) = r.chars().next() {
        if c == '`' {
            let fin = r[1..].find('`').ok_or_else(|| malo(format!("Línea {linea}: falta cerrar una comilla `.")))?;
            v.push(Nombre(r[1..=fin].trim().to_string()));
            r = &r[fin + 2..];
        } else if c.is_ascii_digit() || (c == '.' && r[1..].starts_with(|c: char| c.is_ascii_digit())) {
            let mut fin = r.find(|c: char| !c.is_ascii_digit() && c != '.').unwrap_or(r.len());
            let b = r.as_bytes();
            if b.get(fin).is_some_and(|x| *x == b'e' || *x == b'E') {
                let k = fin + 1 + usize::from(matches!(b.get(fin + 1), Some(b'+' | b'-')));
                let n = r[k..].bytes().take_while(u8::is_ascii_digit).count();
                fin = if n > 0 { k + n } else { fin };
            }
            v.push(Numero(r[..fin].parse().ok().filter(|x: &f64| x.is_finite()).ok_or_else(|| malo(format!("Línea {linea}: no se entiende el número «{}».", &r[..fin])))?));
            r = &r[fin..];
        } else if c.is_alphabetic() || c == '_' || c == '.' {
            let fin = r.find(|c: char| !c.is_alphanumeric() && c != '_' && c != '.').unwrap_or(r.len());
            v.push(Nombre(r[..fin].to_string()));
            r = &r[fin..];
        } else if let Some(x) = SIGNOS.iter().find(|x| r.starts_with(**x)) {
            v.push(Signo(x));
            r = &r[x.len()..];
        } else {
            return Err(malo(format!("Línea {linea}: «{c}» no se entiende. Sirven =~, ~, ~~ y :=; un nombre con espacios o signos va entre comillas `así`.")));
        }
        r = r.trim_start();
    }
    Ok(v)
}

fn partir<'a>(l: &'a str, signos: &'a [char]) -> impl Iterator<Item = &'a str> {
    let mut dentro = false;
    l.split(move |c| {
        dentro ^= c == '`';
        !dentro && signos.contains(&c)
    })
}

/// Las fórmulas, cada una con el número de su línea: una que acaba en «+» o en su operador sigue en la siguiente.
fn formulas(texto: &str) -> Vec<(usize, String)> {
    let mut v: Vec<(usize, String)> = vec![];
    for (i, l) in texto.lines().enumerate() {
        // un nombre `entre comillas` puede llevar «#» o «;»
        let l = partir(l, &['#', '!']).next().unwrap_or("");
        for (j, s) in partir(l, &[';']).map(str::trim).enumerate().filter(|(_, s)| !s.is_empty()) {
            match v.last_mut() {
                Some((_, u)) if j == 0 && (u.ends_with(['+', '~', '*', '=']) || s.starts_with(['+', '*'])) => {
                    u.push(' ');
                    u.push_str(s);
                }
                _ => v.push((i + 1, s.to_string())),
            }
        }
    }
    v
}

pub fn leer(texto: &str) -> Res<Modelo> {
    let mut m = Modelo { texto: texto.trim().to_string(), ..Modelo::default() };
    if texto.chars().count() > 20_000 {
        return Err(malo("El modelo es demasiado largo."));
    }
    let mut sueltas = vec![];
    for (n, s) in formulas(texto) {
        let p = piezas(&s, n)?;
        let ops: Vec<usize> = p.iter().enumerate().filter(|(_, x)| matches!(x, Signo("=~" | "~~" | ":=" | "~"))).map(|(i, _)| i).collect();
        let [i] = ops[..] else {
            return Err(malo(format!("Línea {n}: cada línea lleva un solo =~, ~, ~~ o :=.")));
        };
        let Signo(op) = p[i] else { continue };
        if op == ":=" {
            let [Nombre(x)] = &p[..i] else { return Err(malo(format!("Línea {n}: delante de := va un nombre."))) };
            sueltas.push((n, x.clone(), p[i + 1..].to_vec()));
            continue;
        }
        let izqs: Vec<String> = p[..i].split(|x| *x == Signo("+")).map(|x| if let [Nombre(a)] = x { Ok(a.clone()) } else { Err(malo(format!("Línea {n}: delante de {op} va un nombre."))) }).collect::<Res<_>>()?;
        for t in p[i + 1..].split(|x| *x == Signo("+")) {
            let f = termino(t, n)?;
            for izq in &izqs {
                let (op, der) = match &f.0 {
                    Nombre(x) => (op, x.clone()),
                    // «x ~ 1» es su media, o lo que queda cuando todo lo demás vale cero
                    _ if op == "~" => ("~1", String::new()),
                    _ => return Err(malo(format!("Línea {n}: el 1 solo va detrás de ~."))),
                };
                m.filas.push(Fila { izq: izq.clone(), op, der, etiqueta: f.1.clone(), fijo: f.2, libre: f.3 });
            }
        }
    }
    comprobar(&mut m)?;
    definir(&mut m, sueltas)?;
    let en = |op: &str, der: bool, x: &String| m.filas.iter().any(|f| f.op == op && x == if der { &f.der } else { &f.izq });
    let solo_predice = |x: &String| m.variables.contains(x) && en("~", true, x) && !en("~", false, x) && !en("=~", true, x);
    m.x_fijas = !m.filas.iter().any(|f| matches!(f.op, "~~" | "~1") && (solo_predice(&f.izq) || solo_predice(&f.der)));
    match efectos(&m.filas) {
        Some(v) => m.efectos = v,
        None => m.circulo = true,
    }
    Ok(m)
}

const MAX_EFECTOS: usize = 40;

/// Todos los recorridos de dos flechas o más, de cada origen a cada destino.
fn efectos(filas: &[Fila]) -> Option<Vec<Efecto>> {
    fn andar<'a>(filas: &'a [Fila], de: &'a str, pasos: &mut Vec<usize>, visto: &mut Vec<&'a str>, sale: &mut Vec<(&'a str, Vec<usize>)>) -> bool {
        for (i, f) in filas.iter().enumerate().filter(|(_, f)| f.op == "~" && f.der == de) {
            if visto.contains(&f.izq.as_str()) || sale.len() > 400 {
                return false;
            }
            pasos.push(i);
            visto.push(&f.izq);
            sale.push((&f.izq, pasos.clone()));
            if !andar(filas, &f.izq, pasos, visto, sale) {
                return false;
            }
            visto.pop();
            pasos.pop();
        }
        true
    }
    let mut v = vec![];
    let mut origenes: Vec<&str> = vec![];
    filas.iter().filter(|f| f.op == "~").for_each(|f| if !origenes.contains(&f.der.as_str()) { origenes.push(&f.der) });
    for de in origenes {
        let mut sale = vec![];
        if !andar(filas, de, &mut vec![], &mut vec![de], &mut sale) {
            return None;
        }
        let mut destinos: Vec<&str> = vec![];
        sale.iter().for_each(|x| if !destinos.contains(&x.0) { destinos.push(x.0) });
        for a in destinos {
            let todos: Vec<Vec<usize>> = sale.iter().filter(|x| x.0 == a).map(|x| x.1.clone()).collect();
            let largos: Vec<Vec<usize>> = todos.iter().filter(|c| c.len() > 1).cloned().collect();
            let mut poner = |clase, caminos| v.push(Efecto { de: de.into(), a: a.into(), clase, caminos });
            if largos.is_empty() {
                continue;
            }
            largos.iter().for_each(|c| poner("uno", vec![c.clone()]));
            if largos.len() > 1 {
                poner("indirecto", largos.clone());
            }
            if todos.len() > largos.len() {
                poner("total", todos);
            }
        }
    }
    v.truncate(MAX_EFECTOS);
    Some(v)
}

type Termino = (Pieza, Option<String>, Option<f64>, bool);

/// `a*x`, `1*x`, `-1*x`, `NA*x` o `x`: qué es, su etiqueta, su valor fijo y si se deja libre.
fn termino(t: &[Pieza], n: usize) -> Res<Termino> {
    let mal = || malo(format!("Línea {n}: detrás del operador van nombres separados por +, con un número o una etiqueta delante si hace falta (1*x, a*x)."));
    let (t, signo) = if let [Signo("-"), r @ ..] = t { (r, -1.0) } else { (t, 1.0) };
    let vale = |x: &Pieza| matches!(x, Nombre(_)) || *x == Numero(1.0);
    match t {
        [x] if vale(x) && signo > 0.0 => Ok((x.clone(), None, None, false)),
        [Numero(k), Signo("*"), x] if vale(x) => Ok((x.clone(), None, Some(signo * k), false)),
        [Nombre(e), Signo("*"), x] if vale(x) && signo > 0.0 => {
            if e == "NA" {
                return Ok((x.clone(), None, None, true));
            }
            if !etiqueta_vale(e) {
                return Err(malo(format!("Línea {n}: «{e}» no sirve de etiqueta: solo letras sin tilde, números y _.")));
            }
            Ok((x.clone(), Some(e.clone()), None, false))
        }
        [Nombre(e), Signo("("), ..] => Err(malo(format!("Línea {n}: «{e}(…)» no se puede usar aquí. Para que dos valores sean iguales, ponles la misma etiqueta (a*x, a*z)."))),
        _ => Err(mal()),
    }
}

/// Las etiquetas pasan tal cual al guion de R: nada que no sea una palabra llana.
fn etiqueta_vale(e: &str) -> bool {
    e.len() <= 40 && e.starts_with(|c: char| c.is_ascii_alphabetic()) && e.chars().all(|c| c.is_ascii_alphanumeric() || c == '_') && !super::r::reservada(e)
}

fn comprobar(m: &mut Modelo) -> Res<()> {
    if !m.filas.iter().any(|f| matches!(f.op, "=~" | "~")) {
        return Err(malo("Escribe al menos un factor (F =~ a + b + c) o una regresión (y ~ x)."));
    }
    let mut factores = BTreeSet::new();
    for f in m.filas.iter().filter(|f| f.op == "=~") {
        if factores.insert(f.izq.clone()) {
            m.factores.push(f.izq.clone());
        }
    }
    let (mut vistas, mut dichas) = (BTreeSet::new(), BTreeSet::new());
    for f in &m.filas {
        if f.izq.is_empty() || (f.der.is_empty() && f.op != "~1") {
            return Err(malo("Hay un nombre vacío en el modelo."));
        }
        if f.izq == f.der && f.op != "~~" {
            return Err(malo(format!("«{}» no puede ir a los dos lados.", f.izq)));
        }
        let (a, b) = if f.op == "~~" && f.der < f.izq { (&f.der, &f.izq) } else { (&f.izq, &f.der) };
        if !dichas.insert((f.op, a.clone(), b.clone())) {
            return Err(malo(format!("La relación entre «{}» y «{}» está dos veces.", f.izq, if f.der.is_empty() { "1" } else { &f.der })));
        }
        for x in [&f.izq, &f.der] {
            if !x.is_empty() && !factores.contains(x) && vistas.insert(x.clone()) {
                m.variables.push(x.clone());
            }
        }
    }
    if m.variables.len() < 2 {
        return Err(malo("El modelo necesita al menos dos variables de la tabla."));
    }
    if m.variables.len() > MAX_VARIABLES || m.filas.len() > 400 {
        return Err(malo(format!("El modelo tiene {} variables: caben {MAX_VARIABLES}.", m.variables.len())));
    }
    Ok(())
}

/// Las cuentas de `:=`, puestas en el orden en que se hacen.
fn definir(m: &mut Modelo, sueltas: Vec<(usize, String, Vec<Pieza>)>) -> Res<()> {
    let mut hay: BTreeSet<String> = m.filas.iter().filter_map(|f| f.etiqueta.clone()).collect();
    for (n, nombre, p) in sueltas {
        if !etiqueta_vale(&nombre) || hay.contains(&nombre) {
            return Err(malo(format!("Línea {n}: «{nombre}» no sirve: hace falta un nombre nuevo, con letras sin tilde, números y _.")));
        }
        let mal = || malo(format!("Línea {n}: no se entiende la cuenta de «{nombre}». Sirven etiquetas, números y + - * / ^ ( )."));
        let (mut sale, mut pila, mut espera): (Vec<(&'static str, String)>, Vec<&'static str>, bool) = (vec![], vec![], true);
        let fuerza = |o: &str| match o {
            "+" | "-" => 1,
            "*" | "/" => 2,
            "neg" => 3,
            "^" => 4,
            _ => 0,
        };
        for x in p {
            match x {
                Numero(k) if espera => sale.push(("num", super::leer::numero(k))),
                Nombre(e) if espera => {
                    if !hay.contains(&e) {
                        return Err(malo(format!("Línea {n}: ninguna flecha lleva la etiqueta «{e}». Pónsela así: y ~ {e}*x.")));
                    }
                    sale.push(("et", e));
                }
                Signo("(") if espera => {
                    pila.push("(");
                    continue;
                }
                Signo("-") if espera => {
                    pila.push("neg");
                    continue;
                }
                Signo(")") if !espera => {
                    while let Some(o) = pila.pop_if(|o| *o != "(") {
                        sale.push(("op", o.into()));
                    }
                    pila.pop().ok_or_else(mal)?;
                    continue;
                }
                Signo(o @ ("+" | "-" | "*" | "/" | "^")) if !espera => {
                    while let Some(q) = pila.pop_if(|q| fuerza(q) > fuerza(o) || (fuerza(q) == fuerza(o) && o != "^")) {
                        sale.push(("op", q.into()));
                    }
                    pila.push(o);
                    espera = true;
                    continue;
                }
                _ => return Err(mal()),
            }
            espera = false;
        }
        while let Some(o) = pila.pop() {
            if o == "(" {
                return Err(mal());
            }
            sale.push(("op", o.into()));
        }
        if espera {
            return Err(mal());
        }
        hay.insert(nombre.clone());
        m.define.push(Definido { nombre, rpn: sale });
    }
    Ok(())
}

/// El modelo en la sintaxis de lavaan, con los nombres que R acepta. Se escribe de nuevo, pieza a pieza.
pub fn para_lavaan(m: &Modelo, n: &BTreeMap<String, String>) -> String {
    let de = |x: &str| n.get(x).cloned().unwrap_or_default();
    let usadas: BTreeSet<usize> = m.efectos.iter().flat_map(|e| e.caminos.iter().flatten().copied()).collect();
    let mias: BTreeSet<&String> = m.filas.iter().filter_map(|f| f.etiqueta.as_ref()).chain(m.define.iter().map(|d| &d.nombre)).collect();
    let nueva = |base: &str, i: usize| {
        let mut e = format!("{base}{}", i + 1);
        while mias.contains(&e) {
            e.push('_');
        }
        e
    };
    // lo que multiplica cada flecha en los efectos: su etiqueta o su valor fijo
    let vale = |i: usize| m.filas[i].fijo.map(super::leer::numero).or_else(|| m.filas[i].etiqueta.clone()).unwrap_or_else(|| nueva("p", i));
    let mut s = String::new();
    let mut antes = None;
    for (i, f) in m.filas.iter().enumerate() {
        let pone = match (&f.etiqueta, f.fijo) {
            (None, None) if usadas.contains(&i) => format!("{}*", vale(i)),
            _ if f.libre => "NA*".into(),
            (Some(e), _) => format!("{e}*"),
            (_, Some(k)) => format!("{}*", super::leer::numero(k)),
            _ => String::new(),
        };
        let (op, der) = if f.op == "~1" { ("~", "1".into()) } else { (f.op, de(&f.der)) };
        if antes == Some((&f.izq, f.op)) {
            s += &format!(" + {pone}{der}");
        } else {
            s += &format!("{}  {} {op} {pone}{der}", if s.is_empty() { "" } else { "\n" }, de(&f.izq));
        }
        antes = Some((&f.izq, f.op));
    }
    for d in &m.define {
        let mut pila: Vec<String> = vec![];
        for (c, x) in &d.rpn {
            match (*c, x.as_str()) {
                ("op", "neg") => {
                    let a = pila.pop().unwrap_or_default();
                    pila.push(format!("(-{a})"));
                }
                ("op", o) => {
                    let (b, a) = (pila.pop().unwrap_or_default(), pila.pop().unwrap_or_default());
                    pila.push(format!("({a}{o}{b})"));
                }
                _ => pila.push(x.clone()),
            }
        }
        s += &format!("\n  {} := {}", d.nombre, pila.pop().unwrap_or_default());
    }
    for (i, e) in m.efectos.iter().enumerate() {
        let suma: Vec<String> = e.caminos.iter().map(|c| c.iter().map(|z| vale(*z)).collect::<Vec<_>>().join("*")).collect();
        s += &format!("\n  {} := {}", nueva("efecto", i), suma.join(" + "));
    }
    s
}

#[cfg(test)]
mod pruebas {
    use super::*;

    #[test]
    fn se_lee_como_en_lavaan() {
        let m = leer("# medida\nF =~ a + b +\n  c ; `Mi factor` =~ NA*d + 0.5*`una variable` + e\ny ~ p*F + q*`Mi factor` ! nota\nd ~~ e\ny ~ 1\nind := p*(q - 2)^2/-1").unwrap_or_else(|e| panic!("{}", e.1));
        assert_eq!(m.factores, ["F", "Mi factor"]);
        assert_eq!(m.variables, ["a", "b", "c", "d", "una variable", "e", "y"]);
        assert_eq!(m.filas.iter().map(|f| f.op).collect::<Vec<_>>(), ["=~", "=~", "=~", "=~", "=~", "=~", "~", "~", "~~", "~1"]);
        assert!(m.filas[3].libre && m.filas[4].fijo == Some(0.5) && m.filas[6].etiqueta.as_deref() == Some("p"));
        let r: String = m.define[0].rpn.iter().map(|x| format!("{} ", x.1)).collect();
        assert_eq!(r, "p q 2 - 2 ^ * 1 neg / ");
        let n = m.variables.iter().chain(&m.factores).map(|x| (x.clone(), x.replace(' ', "_"))).collect();
        assert_eq!(para_lavaan(&m, &n), "  F =~ a + b + c\n  Mi_factor =~ NA*d + 0.5*una_variable + e\n  y ~ p*F + q*Mi_factor\n  d ~~ e\n  y ~ 1\n  ind := ((p*((q-2)^2))/(-1))");
    }

    #[test]
    fn los_recorridos_se_encuentran_solos() {
        let m = leer("y ~ m + k + x\nm ~ 2*x\nk ~ p1*m").unwrap_or_else(|e| panic!("{}", e.1));
        let v: Vec<_> = m.efectos.iter().map(|e| (e.de.as_str(), e.a.as_str(), e.clase, e.caminos.len())).collect();
        assert_eq!(v, [("m", "y", "uno", 1), ("m", "y", "total", 2), ("x", "y", "uno", 1), ("x", "y", "uno", 1), ("x", "y", "indirecto", 2), ("x", "y", "total", 3), ("x", "k", "uno", 1)]);
        let n = m.variables.iter().map(|x| (x.clone(), x.clone())).collect();
        let s = para_lavaan(&m, &n);
        assert!(s.starts_with("  y ~ p1_*m + p2*k + p3*x\n  m ~ 2*x\n  k ~ p1*m\n  efecto1 := p1*p2\n"), "{s}");
        assert!(leer("a ~ b\nb ~ a").is_ok_and(|m| m.circulo && m.efectos.is_empty()));
    }

    #[test]
    fn lo_que_no_se_entiende_se_dice() {
        for (s, que) in [
            ("", "al menos un factor"),
            ("a ~~ b", "al menos un factor"),
            ("F =~ a + b\ny ~ x ~ z", "Línea 2"),
            ("F =~ a + b + a", "dos veces"),
            ("a ~~ b\nb ~~ a\ny ~ a", "dos veces"),
            ("F =~ F + b", "a los dos lados"),
            ("y ~ c(a,b)*x", "«,» no se entiende"),
            ("y ~ start(1)*x", "no se puede usar aquí"),
            ("y ~ a*x\nk := system", "ninguna flecha"),
            ("y ~ a*x\nk := a*(2", "no se entiende la cuenta"),
            ("y ~ a*x\nk := a 2", "no se entiende la cuenta"),
            ("y ~ x; system('ls')", "no se entiende"),
            ("F <~ a + b", "«<» no se entiende"),
            ("y ~ `x", "cerrar una comilla"),
            ("y ~ if*x", "no sirve de etiqueta"),
            ("y ~", "van nombres"),
        ] {
            let e = leer(s).err().unwrap_or_else(|| panic!("«{s}» se aceptó"));
            assert!(e.1.contains(que), "«{s}»: {}", e.1);
        }
    }
}
