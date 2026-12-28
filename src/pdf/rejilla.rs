//! De las letras de una tabla a sus celdas: renglones, columnas (por los trazos cortados en cada borde o por los huecos
//! que comparten todas las filas), cabecera de uno o varios pisos y celdas de varios renglones.
use super::tablas::{Caja, Regla};
use super::Letra;

/// Letras seguidas, sin un hueco ancho en medio.
#[derive(Debug, Clone)]
pub(super) struct Trozo {
    pub texto: String,
    pub izq: f32,
    pub der: f32,
}

#[derive(Debug, Clone)]
pub(super) struct Fila {
    pub trozos: Vec<Trozo>,
    /// Palabras sueltas con su posición, para repartirlas en columnas.
    palabras: Vec<Trozo>,
    pub arriba: f32,
    pub abajo: f32,
    pub tam: f32,
}

impl Fila {
    pub fn texto(&self) -> String {
        self.palabras.iter().map(|t| t.texto.as_str()).collect::<Vec<_>>().join(" ")
    }
    /// El hueco más ancho entre dos trozos.
    pub fn hueco(&self) -> f32 {
        self.trozos.windows(2).map(|w| w[1].izq - w[0].der).fold(0.0, f32::max)
    }
}

/// Agrupa letras en renglones por su altura (los superíndices van con su línea) y en palabras por sus huecos.
pub(super) fn filas<'a>(ls: impl Iterator<Item = &'a Letra>) -> Vec<Fila> {
    let mut v: Vec<&Letra> = ls.filter(|l| !l.c.is_whitespace() && l.der > l.izq).collect();
    let centro = |l: &Letra| (l.arriba + l.abajo) / 2.0;
    v.sort_by(|a, b| centro(a).total_cmp(&centro(b)));
    // letras y las sumas de su borde de arriba, de abajo y de su tamaño: el renglón es la media de las suyas
    let mut grupos: Vec<(Vec<&Letra>, [f32; 3])> = vec![];
    for l in v {
        let cabe = grupos.last().is_some_and(|(g, s)| {
            let [a, b, t] = s.map(|x| x / g.len() as f32);
            let comun = b.min(l.abajo) - a.max(l.arriba);
            (centro(l) - (a + b) / 2.0).abs() < t.max(l.tam) * 0.55 || comun > (b - a).min(l.abajo - l.arriba) * 0.6
        });
        if !cabe {
            grupos.push((vec![], [0.0; 3]));
        }
        if let Some((g, s)) = grupos.last_mut() {
            g.push(l);
            for (x, y) in s.iter_mut().zip([l.arriba, l.abajo, l.tam]) {
                *x += y;
            }
        }
    }
    grupos.into_iter().map(|(g, _)| fila(g)).filter(|f| !f.palabras.is_empty()).collect()
}

fn fila(mut g: Vec<&Letra>) -> Fila {
    g.sort_by(|a, b| a.izq.total_cmp(&b.izq));
    let mut tams: Vec<f32> = g.iter().map(|l| l.tam).collect();
    tams.sort_by(f32::total_cmp);
    let tam = tams[tams.len() / 2];
    let tildes = super::componer_tildes(&mut g);
    let mut palabras: Vec<Trozo> = vec![];
    for (i, l) in g.iter().enumerate() {
        let mut s = String::new();
        super::limpiar_letra(tildes.get(&i).copied().unwrap_or(l.c), &mut s);
        // si van seguidas en el texto del PDF, manda el espacio escrito; si no, el hueco
        let previa = i.checked_sub(1).map(|k| g[k]);
        let seguida = previa.is_some_and(|a| l.orden > a.orden && l.orden - a.orden <= 1);
        let limite = if l.espacio && l.c.is_alphanumeric() { -0.25 } else if seguida { 0.5 } else { 0.17 };
        match palabras.last_mut() {
            Some(p) if l.izq - p.der < tam * limite => {
                p.texto.push_str(&s);
                p.der = p.der.max(l.der);
            }
            _ => palabras.push(Trozo { texto: s, izq: l.izq, der: l.der }),
        }
    }
    // los puntos que guían la vista de una columna a otra no son texto
    palabras.retain(|p| !p.texto.trim().is_empty() && !(p.texto.len() > 5 && p.texto.chars().all(|c| matches!(c, '.' | '·' | '…'))));
    let mut trozos: Vec<Trozo> = vec![];
    for p in &palabras {
        match trozos.last_mut() {
            Some(t) if p.izq - t.der < tam * 0.62 => {
                t.texto.push(' ');
                t.texto.push_str(&p.texto);
                t.der = p.der;
            }
            _ => trozos.push(p.clone()),
        }
    }
    let m = |f: fn(f32, f32) -> f32, x: fn(&Letra) -> f32, i: f32| g.iter().map(|l| x(l)).fold(i, f);
    Fila { trozos, palabras, arriba: m(f32::min, |l| l.arriba, f32::MAX), abajo: m(f32::max, |l| l.abajo, f32::MIN), tam }
}

pub(super) fn es_cifra(t: &str) -> bool {
    let n = t.chars().filter(char::is_ascii_digit).count();
    let letras = t.chars().filter(|c| c.is_alphabetic()).count();
    // «P75)» o «M (P25, P75)» nombran una columna; «b.001» es «<.001» con el signo mal leído
    let empieza = t.chars().find(|c| c.is_alphanumeric()).is_some_and(|c| c.is_ascii_digit()) || t.contains('=') || t.starts_with("b.");
    n > 0 && empieza && letras <= n.max(2) || matches!(t.trim(), "–" | "—" | "-" | "−" | "ns" | "n.s.")
}

/// Bordes entre columnas (posiciones x), de izquierda a derecha.
fn bordes(filas: &[Fila], caja: &Caja, reglas: &[Vec<Regla>], tam: f32) -> Vec<f32> {
    let cruza = |x: f32| filas.iter().filter(|f| f.trozos.iter().any(|t| t.izq + 1.5 < x && t.der - 1.5 > x)).count();
    // 1) trazos cortados en el borde de cada celda, iguales en varios niveles
    let mut veces: Vec<(f32, usize)> = vec![];
    for n in reglas {
        let mut r = n.clone();
        r.sort_by(|a, b| a.izq.total_cmp(&b.izq));
        for w in r.windows(2).filter(|w| w[1].izq - w[0].der < 14.0) {
            // los trazos que se pisan llevan espacios de sobra a la derecha: el borde es donde empieza el siguiente
            let x = if w[0].der - w[1].izq > 4.0 { w[1].izq + 1.0 } else { (w[0].der + w[1].izq) / 2.0 };
            match veces.iter_mut().find(|v| (v.0 - x).abs() < 5.0) {
                Some(v) => v.1 += 1,
                None => veces.push((x, 1)),
            }
        }
    }
    let tope = (filas.len() / 8).max(1);
    let mut firmes: Vec<f32> = veces.iter().filter(|v| v.1 >= 2 && cruza(v.0) <= tope).map(|v| v.0).collect();
    firmes.sort_by(f32::total_cmp);
    let niveles_con_cortes = reglas.iter().filter(|n| n.len() >= 2).count();
    // 2) franjas verticales que ninguna fila (o casi ninguna) pisa
    let utiles: Vec<&Fila> = filas.iter().filter(|f| f.trozos.len() >= 2).collect();
    let permitidas = if utiles.len() >= 12 { utiles.len() / 12 } else { 0 };
    let mut huecos: Vec<f32> = vec![];
    let en = |t: &Trozo, x: f32| t.izq <= x && t.der >= x;
    let mut ini: Option<f32> = None;
    let mut x = caja.izq;
    while !utiles.is_empty() && x <= caja.der + 1.0 {
        let libre = utiles.iter().filter(|f| f.palabras.iter().any(|t| en(t, x))).count() <= permitidas;
        match (libre, ini) {
            (true, None) => ini = Some(x),
            (false, Some(a)) => {
                let m = (a + x) / 2.0;
                // filas en que el hueco es solo el espacio entre dos palabras: vale si lo que sigue es una cifra
                let pegadas: Vec<&&Fila> = utiles.iter().filter(|f| f.trozos.iter().any(|t| en(t, m))).collect();
                let con_cifra = pegadas.iter().filter(|f| f.palabras.iter().find(|p| p.izq > m).is_some_and(|p| es_cifra(&p.texto))).count();
                // o una columna de texto alineada a la izquierda: casi todas las filas empiezan palabra justo ahí
                let tras: Vec<f32> = utiles.iter().filter_map(|f| f.palabras.iter().find(|p| p.izq > m)).map(|p| p.izq).collect();
                let alineadas = tras.len() >= 6 && tras.iter().filter(|i| (**i - x).abs() < 1.6).count() * 10 >= tras.len() * 9;
                let claras = alineadas || pegadas.len() <= permitidas || (pegadas.len() * 10 <= utiles.len() * 5 && con_cifra * 10 >= pegadas.len() * 8);
                if a > caja.izq + 2.0 && claras && x - a >= tam * if pegadas.is_empty() { 0.45 } else { 0.22 } {
                    huecos.push(m);
                }
                ini = None;
            }
            _ => {}
        }
        x += 0.5;
    }
    // cada franja separa dos columnas con algo dentro
    huecos.retain(|h| utiles.iter().filter(|f| f.trozos.iter().any(|t| t.der < *h + 1.0)).count() >= 1);
    if firmes.len() >= 2 && niveles_con_cortes >= 3 {
        // la rejilla dibujada manda; se añade un hueco solo si parte en dos una columna de cifras
        let extra: Vec<f32> = huecos.into_iter().filter(|h| firmes.iter().all(|f| (f - h).abs() > tam * 1.6) && dos_cifras(&utiles, *h, &firmes, caja)).collect();
        firmes.extend(extra);
        firmes.sort_by(f32::total_cmp);
        return firmes;
    }
    for f in firmes {
        if huecos.iter().all(|h| (h - f).abs() > tam * 1.2) && cruza(f) == 0 {
            huecos.push(f);
        }
    }
    huecos.sort_by(f32::total_cmp);
    huecos
}

/// ¿Hay algo a la izquierda de `h` y una cifra a su derecha, dentro de la misma columna dibujada, en la mitad de las filas?
fn dos_cifras(utiles: &[&Fila], h: f32, firmes: &[f32], caja: &Caja) -> bool {
    let a = firmes.iter().copied().filter(|f| *f < h).fold(caja.izq, f32::max);
    let b = firmes.iter().copied().filter(|f| *f > h).fold(caja.der, f32::min);
    let en = |f: &Fila, x0: f32, x1: f32| f.palabras.iter().any(|t| t.izq >= x0 - 2.0 && t.der <= x1 + 2.0 && es_cifra(&t.texto));
    let algo = |f: &Fila, x0: f32, x1: f32| f.palabras.iter().any(|t| t.izq >= x0 - 2.0 && t.der <= x1 + 2.0);
    utiles.iter().filter(|f| algo(f, a, h) && en(f, h, b)).count() * 10 >= utiles.len() * 5
}

/// Un renglón repartido en columnas. Un trozo que cruza un borde se queda entero en la columna donde empieza.
fn repartir(f: &Fila, bordes: &[f32]) -> Vec<String> {
    let mut v = vec![String::new(); bordes.len() + 1];
    let col = |x: f32| bordes.iter().filter(|b| **b < x).count();
    let mut poner = |c: usize, t: &str| {
        if !v[c].is_empty() {
            v[c].push(' ');
        }
        v[c].push_str(t);
    };
    for t in &f.trozos {
        let suyas = f.palabras.iter().filter(|p| p.izq >= t.izq - 0.1 && p.der <= t.der + 0.1);
        for p in suyas {
            let c = col((p.izq + p.der) / 2.0);
            // la palabra que pisa el borde va con el resto de su trozo
            let partida = bordes.iter().any(|b| p.izq + 1.0 < *b && p.der - 1.0 > *b);
            poner(if partida { col(p.izq + 1.0) } else { c }, &p.texto);
        }
    }
    v
}

/// Cuántos renglones forman la cabecera.
fn renglones_de_cabecera(filas: &[Fila], repartidas: &[Vec<String>], caja: &Caja, reglas: &[Vec<Regla>]) -> usize {
    let ancho = caja.der - caja.izq;
    let cifras = |f: &[String]| {
        let r: Vec<&String> = f.iter().skip(1).filter(|c| !c.is_empty()).collect();
        let tamano = |c: &str| c.trim_start_matches('(').to_lowercase().starts_with("n") && c.contains('='); // «(N = 675)»
        !(f[0].is_empty() && r.iter().all(|c| tamano(c))) && !r.is_empty() && r.iter().filter(|c| es_cifra(c)).count() * 2 > r.len()
    };
    let primera_con_datos = repartidas.iter().position(|f| cifras(f)).unwrap_or(usize::MAX);
    // la primera línea completa por debajo de la de arriba cierra la cabecera
    for n in reglas.iter().skip(1) {
        let largo: f32 = n.iter().map(|r| r.der - r.izq).sum();
        if largo < ancho * 0.72 {
            continue;
        }
        let antes = filas.iter().filter(|f| (f.arriba + f.abajo) / 2.0 < n[0].y).count();
        if antes == 0 {
            continue;
        }
        if antes <= 7 && antes * 2 <= filas.len().max(2) + 1 && antes <= primera_con_datos {
            // otra línea completa uno o dos renglones más abajo, sin datos en medio: era el primer piso
            let otra = reglas.iter().filter(|m| m[0].y > n[0].y + 2.0 && m.iter().map(|r| r.der - r.izq).sum::<f32>() >= ancho * 0.72).map(|m| filas.iter().filter(|f| (f.arriba + f.abajo) / 2.0 < m[0].y).count()).find(|k| *k > antes);
            if let Some(k) = otra.filter(|k| *k <= antes + 2 && *k <= primera_con_datos && *k * 2 < filas.len() && repartidas[..antes].iter().all(|r| r[0].is_empty())) {
                return k;
            }
            return antes + pisos_sin_nombre(&repartidas[antes..]);
        }
        break;
    }
    pisos_sin_nombre(repartidas).max(primera_con_datos.clamp(1, 4))
}

/// Renglones de arriba sin nombre de fila («(n = 1191)», «β · SE · p»): son otro piso de la cabecera.
fn pisos_sin_nombre(f: &[Vec<String>]) -> usize {
    let n = f.iter().take_while(|r| r[0].is_empty() && r.iter().filter(|c| !c.is_empty()).count() >= 2).count();
    let con_letra = |r: &Vec<String>| r.iter().any(|c| c.chars().any(char::is_alphabetic));
    if n <= 3 && n < f.len() && f[..n].iter().all(con_letra) && f[n..].iter().take(4).filter(|r| !r[0].is_empty()).count() >= f.len().saturating_sub(n).min(3) { n } else { 0 }
}

/// Une los pisos de la cabecera: un rótulo que abarca varias columnas se repite en cada una («Modelo 1 · HR»).
fn cabecera(filas: &[Fila], bordes: &[f32], caja: &Caja, reglas: &[Vec<Regla>]) -> Vec<String> {
    let n = bordes.len() + 1;
    let lado = |i: usize| (if i == 0 { caja.izq } else { bordes[i - 1] }, if i == n - 1 { caja.der } else { bordes[i] });
    let mut sal = vec![String::new(); n];
    for (i, f) in filas.iter().enumerate() {
        if i + 1 == filas.len() {
            // el piso pegado a los datos: cada palabra, con su columna
            for (c, t) in repartir(f, bordes).into_iter().enumerate().filter(|(_, t)| !t.is_empty()) {
                sal[c].push(' ');
                sal[c].push_str(&t);
            }
            break;
        }
        for t in &f.trozos {
            // trazo corto justo debajo: dice exactamente qué columnas abarca el rótulo
            let bajo = filas.get(i + 1).map(|s| s.abajo).unwrap_or(caja.abajo);
            let trazo = reglas.iter().filter(|n| n[0].y > f.abajo - 3.0 && n[0].y < bajo).flatten().find(|r| {
                let (c, w) = ((t.izq + t.der) / 2.0, r.der - r.izq);
                r.izq - 2.0 <= c && c <= r.der + 2.0 && w < (caja.der - caja.izq) * 0.8
            });
            let (a, b) = trazo.map(|r| (r.izq.min(t.izq), r.der.max(t.der))).unwrap_or((t.izq, t.der));
            let mut cols: Vec<usize> = (0..n).filter(|&c| { let (x0, x1) = lado(c); let m = (x1.min(b) - x0.max(a)).max(0.0); m > (x1 - x0) * 0.5 || m > (b - a) * 0.55 }).collect();
            // centrado sobre el borde de dos columnas: es de las dos
            for (k, x) in bordes.iter().enumerate().filter(|(_, x)| a + (b - a) * 0.25 < **x && b - (b - a) * 0.25 > **x) {
                for c in [k, k + 1] {
                    let libre = f.trozos.iter().all(|o| (o.izq - t.izq).abs() < 0.1 || { let (x0, x1) = lado(c); let m = (o.izq + o.der) / 2.0; m < x0 || m > x1 });
                    if !cols.contains(&c) && libre && (c > 0 || t.izq < *x - (x - caja.izq) * 0.5) {
                        cols.push(c);
                    }
                }
            }
            if cols.is_empty() {
                cols = vec![bordes.iter().filter(|x| **x < (a + b) / 2.0).count()];
            }
            // sin trazo, el rótulo de arriba cubre también las columnas vecinas que no tienen el suyo
            if trazo.is_none() && i + 1 < filas.len() {
                let centro = (a + b) / 2.0;
                // los rótulos vecinos, también los de los otros pisos que no están encima ni debajo de este
                let vecinos = filas[..filas.len() - 1].iter().flat_map(|g| &g.trozos).filter(|o| o.der < a || o.izq > b);
                let otros: Vec<f32> = vecinos.map(|o| (o.izq + o.der) / 2.0).collect();
                let debajo: Vec<usize> = (1..n).filter(|&c| { let (x0, x1) = lado(c); filas[i + 1..].iter().any(|g| g.trozos.iter().any(|t| { let m = (t.izq + t.der) / 2.0; m > x0 && m < x1 })) }).collect();
                for &c in &debajo {
                    let (x0, x1) = lado(c);
                    let m = (x0 + x1) / 2.0;
                    let cerca = (m - centro).abs();
                    let simetrica = debajo.iter().any(|&o| { let (y0, y1) = lado(o); ((y0 + y1) / 2.0 - centro) * (m - centro) <= 0.0 });
                    if !cols.contains(&c) && cols.len() >= 2 && simetrica && cerca < (b - a) * 1.6 && otros.iter().all(|o| (o - m).abs() > cerca) {
                        cols.push(c);
                    }
                }
            }
            for c in cols {
                if !sal[c].is_empty() {
                    sal[c].push(' ');
                }
                sal[c].push_str(&t.texto);
            }
        }
    }
    sal.into_iter().map(|s| s.split_whitespace().collect::<Vec<_>>().join(" ")).collect()
}

fn anexar(a: &mut [String], b: Vec<String>) {
    for (x, y) in a.iter_mut().zip(b) {
        if !y.is_empty() {
            super::pegar(x, &y);
        }
    }
}

/// Junta los renglones de una misma fila: por los trazos entre filas, por el espacio entre ellas o porque el renglón
/// solo continúa un texto.
fn juntar(filas: &[Fila], repartidas: Vec<Vec<String>>, reglas: &[Vec<Regla>], ancho: f32) -> Vec<Vec<String>> {
    let cortes: Vec<f32> = reglas.iter().filter(|n| n.iter().map(|r| r.der - r.izq).sum::<f32>() > ancho * 0.6).map(|n| n[0].y).collect();
    let dentro: Vec<f32> = cortes.iter().copied().filter(|y| filas.first().is_some_and(|f| *y > f.arriba) && filas.last().is_some_and(|f| *y < f.arriba)).collect();
    let numerica = repartidas.iter().filter(|f| f.iter().skip(1).any(|c| es_cifra(c))).count() * 10 >= repartidas.len() * 6;
    let franja = |f: &Fila| dentro.iter().filter(|y| **y < (f.arriba + f.abajo) / 2.0).count();
    let mut saltos: Vec<f32> = filas.windows(2).map(|w| w[1].arriba - w[0].arriba).collect();
    saltos.sort_by(f32::total_cmp);
    let normal = saltos.get(saltos.len() / 4).copied().unwrap_or(0.0);
    let con_datos = repartidas.iter().filter(|f| !f[0].is_empty() && f.iter().skip(1).any(|c| es_cifra(c))).count();
    // renglones pegados y filas separadas: vale si así no se juntan varias filas de datos en una
    let anchos = saltos.iter().filter(|s| **s > normal * 1.28).count();
    let bimodal = !numerica && anchos >= 1 && (anchos + 1) * 10 >= con_datos * 7;
    if dentro.len() >= 2 {
        // filas entre trazos: cada franja es una fila, salvo que dentro haya varias
        let frase_con_cifra = |r: &[String]| r.iter().skip(1).any(|c| c.chars().filter(|x| x.is_alphabetic()).count() >= 3 && c.chars().any(|x| x.is_ascii_digit()));
        let franjas: Vec<Vec<usize>> = (0..=dentro.len()).map(|k| (0..filas.len()).filter(|&i| franja(&filas[i]) == k).collect()).filter(|v: &Vec<usize>| !v.is_empty()).collect();
        let datos = |v: &[usize]| v.iter().filter(|&&i| !repartidas[i][0].is_empty() && repartidas[i].iter().skip(1).any(|c| es_cifra(c))).count();
        if franjas.iter().all(|v| datos(v) <= 1) {
            let mut sal = vec![];
            for v in franjas {
                let mut una = vec![String::new(); repartidas[0].len()];
                if v.iter().filter(|&&i| frase_con_cifra(&repartidas[i])).count() >= 2 {
                    // un nombre a la izquierda y varias líneas de datos a la derecha: el nombre se repite en cada una
                    let nombre = v.iter().map(|&i| repartidas[i][0].as_str()).filter(|t| !t.is_empty()).collect::<Vec<_>>().join(" ");
                    let mut suyas: Vec<Vec<String>> = vec![];
                    for &i in &v {
                        let mut r = repartidas[i].clone();
                        r[0] = nombre.clone();
                        if frase_con_cifra(&repartidas[i]) || suyas.is_empty() {
                            suyas.push(r);
                        } else if let Some(u) = suyas.last_mut() {
                            r[0].clear();
                            anexar(u, r);
                        }
                    }
                    sal.extend(suyas);
                    continue;
                }
                v.into_iter().for_each(|i| anexar(&mut una, repartidas[i].clone()));
                sal.push(una);
            }
            return sal;
        }
    }
    let mut sal: Vec<Vec<String>> = vec![];
    for (i, r) in repartidas.into_iter().enumerate() {
        let llenas = r.iter().filter(|c| !c.is_empty()).count();
        let sigue = i > 0 && {
            let (a, b) = (&filas[i - 1], &filas[i]);
            let salto = b.arriba - a.arriba;
            let previa: &Vec<String> = sal.last().expect("hay fila anterior");
            let solo_nombre = |f: &[String]| !f[0].is_empty() && f.iter().skip(1).all(String::is_empty);
            let nexo = |t: &str| {
                let u = t.rsplit(' ').next().unwrap_or("");
                ["and", "of", "or", "the", "to", "in", "for", "with", "on", "by", "from", "y", "de", "la", "el", "en", "con", "para", "por", "del", "los", "las", "que", "e", "o", "un", "una", "al"].contains(&u) && t.len() > u.len()
            };
            let minuscula = |t: &str| t.starts_with(|c: char| c.is_lowercase() || c == ')' || c == '=');
            let abierto = |t: &str| t.matches(['(', '[']).count() > t.matches([')', ']']).count() || t.ends_with(['-', '×', '/', ',', '&', '+', '=']);
            let con_cifras = |f: &[String]| f.iter().skip(1).any(|c| es_cifra(c));
            if franja(a) != franja(b) || salto > normal * 1.6 {
                false
            } else if r.iter().zip(previa).any(|(c, p)| abierto(p) && es_cifra(p) && c.contains([')', ']'])) {
                true // «[-0.41,» sigue abajo con «−0.29]»
            } else if con_cifras(previa) && con_cifras(&r) && !r[0].is_empty() && !minuscula(&r[0]) {
                false // las dos llevan datos: son dos filas
            } else if (nexo(&previa[0]) && !r[0].is_empty()) || (r.iter().zip(previa).any(|(c, p)| !c.is_empty() && abierto(p)) && (r[0].is_empty() || abierto(&previa[0]) || minuscula(&r[0]))) {
                true
            } else if numerica {
                // «Race 2 (White or» / «AA/Black) 0.833…»: el nombre de la fila sigue en el renglón de abajo
                (solo_nombre(previa) && minuscula(&r[0])) || (solo_nombre(&r) && minuscula(&r[0])) || (r[0].is_empty() && llenas > 0 && r.iter().all(|c| c.is_empty() || !es_cifra(c) || c.starts_with(['(', '['])))
            } else if bimodal {
                salto <= normal * 1.28
            } else {
                r[0].is_empty() || minuscula(&r[0])
            }
        };
        match sal.last_mut() {
            Some(u) if sigue => anexar(u, r),
            _ => sal.push(r),
        }
    }
    sal
}

/// Quita los bordes que parten por la mitad un intervalo: «[−0.17,» en una columna y «−0.05]» en la siguiente.
fn sin_partir(filas: &[Fila], mut b: Vec<f32>) -> Vec<f32> {
    let falta = |t: &str| t.matches(['(', '[']).count() > t.matches([')', ']']).count();
    let mut c = 0;
    while c < b.len() {
        let r: Vec<Vec<String>> = filas.iter().filter(|f| f.trozos.len() >= 2).map(|f| repartir(f, &b)).collect();
        let llenas = r.iter().filter(|f| !f[c].is_empty() && !f[c + 1].is_empty()).count();
        // «<» o «−» en una columna y su cifra en la siguiente
        let signo = |a: &str, b: &str| a.ends_with(['<', '>', '=', '−', '≤', '≥']) && b.starts_with(|c: char| c.is_ascii_digit() || c == '.');
        let partidas = r.iter().filter(|f| signo(&f[c], &f[c + 1]) || falta(&f[c]) && f[c + 1].contains([')', ']']) && !f[c + 1].starts_with(['(', '['])).count();
        let solo_signos = partidas > 0 && r.iter().all(|f| f[c].is_empty() || f[c].chars().all(|c| matches!(c, '<' | '>' | '=' | '−' | '≤' | '≥')));
        if partidas >= 2 && partidas * 2 > llenas || solo_signos {
            b.remove(c);
        } else {
            c += 1;
        }
    }
    b
}

/// Cabecera y filas de una tabla, o nada si no se le ven columnas claras.
pub(super) fn celdas(filas: &[Fila], caja: &Caja, reglas: &[Vec<Regla>], cuerpo: f32) -> Option<(Vec<String>, Vec<Vec<String>>)> {
    if filas.len() < 2 {
        return None;
    }
    let tam = filas.iter().map(|f| f.tam).sum::<f32>() / filas.len() as f32;
    // la cabecera no cuenta para buscar columnas: sus rótulos cruzan varias
    let desde = reglas.iter().skip(1).map(|n| filas.iter().filter(|f| (f.arriba + f.abajo) / 2.0 < n[0].y).count()).find(|n| *n > 0).filter(|n| *n * 2 <= filas.len()).unwrap_or(1.min(filas.len() - 1));
    let mut b = bordes(&filas[desde..], caja, reglas, tam.min(cuerpo));
    b = sin_partir(&filas[desde..], b);
    if b.is_empty() || b.len() > 24 {
        return None;
    }
    let mut repartidas: Vec<Vec<String>> = filas.iter().map(|f| repartir(f, &b)).collect();
    // un rótulo suelto que cruza columnas («Change in purpose in life») encabeza las filas de debajo
    let en_columna: Vec<f32> = b.iter().filter_map(|x| {
        let v: Vec<f32> = filas[desde..].iter().filter_map(|f| f.palabras.iter().find(|p| p.izq > *x)).map(|p| p.izq).collect();
        v.iter().copied().find(|a| v.iter().filter(|o| (*o - a).abs() < 1.6).count() * 2 > v.len())
    }).collect();
    for (f, r) in filas.iter().zip(&mut repartidas).skip(desde) {
        let empieza = |p: &Trozo| en_columna.iter().any(|x| (x - p.izq).abs() < 1.6);
        let mut huecos: Vec<f32> = f.palabras.windows(2).map(|w| w[1].izq - w[0].der).collect();
        huecos.sort_by(f32::total_cmp);
        let normal = huecos.get(huecos.len() / 2).copied().unwrap_or(0.0);
        if if r[0].is_empty() { empieza(&f.palabras[0]) } else { f.palabras.windows(2).any(|w| w[1].izq - w[0].der > normal * 1.2 && empieza(&w[1])) } {
            continue; // tiene una palabra justo donde empieza otra columna: son celdas de verdad
        }
        if f.trozos.len() == 1 && r.iter().filter(|c| !c.is_empty()).count() >= 2 && !es_cifra(&f.trozos[0].texto) && !r.iter().skip(1).any(|c| es_cifra(c)) {
            let t = &f.trozos[0].texto;
            *r = std::iter::once(if r[0].is_empty() { format!("{t}:") } else { t.clone() }).chain(vec![String::new(); r.len() - 1]).collect();
        }
    }
    let n_cab = renglones_de_cabecera(filas, &repartidas, caja, reglas).min(filas.len() - 1);
    let mut cab = cabecera(&filas[..n_cab], &b, caja, reglas);
    let cuerpo_filas = juntar(&filas[n_cab..], repartidas[n_cab..].to_vec(), reglas, caja.der - caja.izq);
    let mut sal: Vec<Vec<String>> = cuerpo_filas.into_iter().map(|f| f.into_iter().map(|c| c.split_whitespace().collect::<Vec<_>>().join(" ")).collect()).collect();
    // columnas vacías: márgenes dibujados, o la mitad sobrante de un rótulo repetido
    for c in (0..cab.len()).rev() {
        let repetida = cab.get(c + 1) == Some(&cab[c]) || c > 0 && cab[c - 1] == cab[c];
        if (cab[c].is_empty() || repetida) && sal.iter().all(|f: &Vec<String>| f[c].is_empty()) {
            cab.remove(c);
            sal.iter_mut().for_each(|f| {
                f.remove(c);
            });
        }
    }
    let llenas = sal.iter().filter(|f| f.iter().filter(|c| !c.is_empty()).count() >= 2).count();
    (cab.len() >= 2 && !sal.is_empty() && llenas * 10 >= sal.len() * 4).then_some((cab, sal))
}
