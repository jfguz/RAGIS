//! Qué puede escribir Whisper en cada momento, y cómo se parte lo que escribe en frases con su tiempo. Son las reglas del programa
//! original de OpenAI (Radford y otros, 2023), sin las que el modelo se salta los tiempos o se queda dando vueltas.

/// Los símbolos del modelo que no son palabras.
#[derive(Debug, Clone, Default)]
pub struct Fichas {
    pub inicio: u32,
    pub fin: u32,
    pub escribir: u32,
    pub sin_tiempos: u32,
    pub sin_voz: u32,
    /// «<|0.00|>»; cada uno de los siguientes son dos centésimas más.
    pub tiempo: u32,
    pub idiomas: Vec<(String, u32)>,
    /// Los que no salen nunca: notas de música, corchetes…
    pub callar: Vec<u32>,
    /// Con los que no se empieza: un espacio, el final.
    pub callar_inicio: Vec<u32>,
}

/// Milésimas de segundo de cada símbolo de tiempo.
const SALTO: i64 = 20;
/// La primera frase empieza en el primer segundo.
const PRIMERO: u32 = 50;

pub fn en_logaritmo(l: &[f32]) -> Vec<f32> {
    let alto = l.iter().copied().fold(f32::NEG_INFINITY, f32::max);
    if !alto.is_finite() {
        return l.to_vec();
    }
    let suma = l.iter().map(|x| (x - alto).exp()).sum::<f32>().ln() + alto;
    l.iter().map(|x| x - suma).collect()
}

/// Deja en `l` solo lo que puede seguir a `dichas`.
pub fn aplicar(l: &mut [f32], dichas: &[u32], f: &Fichas) {
    const NO: f32 = f32::NEG_INFINITY;
    let t = f.tiempo as usize;
    if l.len() <= t {
        return;
    }
    for i in f.callar.iter().chain(if dichas.is_empty() { f.callar_inicio.iter() } else { [].iter() }) {
        if let Some(x) = l.get_mut(*i as usize) {
            *x = NO;
        }
    }
    // los idiomas y las órdenes van entre el fin y los tiempos
    l[f.fin as usize + 1..t].fill(NO);
    let es = |x: &u32| *x >= f.tiempo;
    let ultimo = dichas.last().is_some_and(es);
    let penultimo = dichas.len() < 2 || es(&dichas[dichas.len() - 2]);
    if ultimo && penultimo {
        // ya se cerró una frase y se abrió otra: ahora, palabras
        l[t..].fill(NO);
    } else if ultimo {
        // tras el final de una frase, el principio de otra o el fin de todo
        l[..f.fin as usize].fill(NO);
    }
    if let Some(u) = dichas.iter().rev().find(|x| es(x)) {
        // el tiempo no va hacia atrás, y una frase dura algo
        let hasta = (if ultimo && !penultimo { *u } else { *u + 1 } as usize).min(l.len());
        l[t..hasta].fill(NO);
    }
    if dichas.is_empty() {
        l[..t].fill(NO);
        let ultimo = (t + PRIMERO as usize + 1).min(l.len());
        l[ultimo..].fill(NO);
    }
    // si entre todos los tiempos suman más que cualquier palabra, toca un tiempo
    let p = en_logaritmo(l);
    let alto = p[t..].iter().copied().fold(NO, f32::max);
    if alto.is_finite() {
        let suma = p[t..].iter().map(|x| (x - alto).exp()).sum::<f32>().ln() + alto;
        if suma > p[..t].iter().copied().fold(NO, f32::max) {
            l[..t].fill(NO);
        }
    }
}

/// Frases (principio, fin, símbolos) y dónde sigue la ventana siguiente, en milésimas.
pub fn partir(dichas: &[u32], f: &Fichas, dura: i64) -> (Vec<(i64, i64, Vec<u32>)>, i64) {
    let es = |x: &u32| *x >= f.tiempo;
    let ms = |x: u32| (x - f.tiempo) as i64 * SALTO;
    let palabras = |v: &[u32]| v.iter().copied().filter(|x| *x < f.fin).collect::<Vec<_>>();
    let mut cortes: Vec<usize> = (1..dichas.len()).filter(|i| es(&dichas[i - 1]) && es(&dichas[*i])).collect();
    // acaba en un solo tiempo: detrás no habla nadie
    let cerrada = dichas.len() >= 2 && es(&dichas[dichas.len() - 1]) && !es(&dichas[dichas.len() - 2]);
    if cortes.is_empty() {
        let tiempos: Vec<i64> = dichas.iter().filter(|x| es(x)).map(|x| ms(*x)).collect();
        let hasta = tiempos.last().copied().filter(|x| *x > 0).unwrap_or(dura).min(dura);
        let desde = if tiempos.len() > 1 || (tiempos.len() == 1 && dichas.first().is_some_and(es)) { tiempos[0].min(hasta) } else { 0 };
        let hasta = if tiempos.len() == 1 && desde == hasta { dura } else { hasta };
        return (vec![(desde, hasta, palabras(dichas))].into_iter().filter(|x| !x.2.is_empty()).collect(), dura);
    }
    if cerrada {
        cortes.push(dichas.len());
    }
    let (mut v, mut a) = (vec![], 0);
    for c in &cortes {
        let trozo = &dichas[a..*c];
        let (desde, hasta) = (trozo.first().filter(|x| es(x)).map_or(0, |x| ms(*x)), trozo.last().filter(|x| es(x)).map_or(dura, |x| ms(*x)));
        v.push((desde.min(dura), hasta.min(dura), palabras(trozo)));
        a = *c;
    }
    v.retain(|x| !x.2.is_empty());
    let avance = if cerrada { dura } else { ms(dichas[a - 1]).min(dura) };
    (v, avance)
}

/// ¿Repite lo mismo sin parar? Cuántas veces sale cada grupo de tres palabras, de media.
pub fn atascada(t: &str) -> bool {
    let p: Vec<&str> = t.split_whitespace().collect();
    if p.len() < 12 {
        return false;
    }
    let distintos: std::collections::HashSet<&[&str]> = p.windows(3).collect();
    (p.len() - 2) as f32 / distintos.len() as f32 > 2.4
}
