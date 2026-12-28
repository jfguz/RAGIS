//! Archivos de SPSS (.sav y .zsav): datos, etiquetas de variables y de valores, perdidos y nivel de medida.
//! El formato es el que documenta el proyecto PSPP.
use super::leer::{dia_y_hora, numero, windows, Leida};
use super::{nombre_libre, Tipo, Variable};
use std::collections::{BTreeMap, BTreeSet, HashMap};
use std::io::Read;

struct Lector<'a> {
    b: &'a [u8],
    i: usize,
    grande: bool,
}

const CORTO: &str = "El archivo .sav está incompleto o dañado.";

impl<'a> Lector<'a> {
    fn toma(&mut self, n: usize) -> Result<&'a [u8], String> {
        let v = self.i.checked_add(n).and_then(|f| self.b.get(self.i..f)).ok_or(CORTO)?;
        self.i += n;
        Ok(v)
    }
    fn i32(&mut self) -> Result<i32, String> {
        let x: [u8; 4] = self.toma(4)?.try_into().map_err(|_| CORTO)?;
        Ok(if self.grande { i32::from_be_bytes(x) } else { i32::from_le_bytes(x) })
    }
    fn i64(&mut self) -> Result<i64, String> {
        let x: [u8; 8] = self.toma(8)?.try_into().map_err(|_| CORTO)?;
        Ok(if self.grande { i64::from_be_bytes(x) } else { i64::from_le_bytes(x) })
    }
    fn n(&mut self) -> Result<usize, String> {
        usize::try_from(self.i32()?).map_err(|_| CORTO.into())
    }
}

fn real(b: &[u8], grande: bool) -> f64 {
    let x: [u8; 8] = b.try_into().unwrap_or_default();
    if grande { f64::from_be_bytes(x) } else { f64::from_le_bytes(x) }
}

/// Una variable tal como la guarda SPSS.
#[derive(Default)]
struct Cruda {
    corto: Vec<u8>,
    /// 0: número; si no, letras.
    ancho: usize,
    etiqueta: Vec<u8>,
    perdidos: Vec<[u8; 8]>,
    rango: Option<([u8; 8], [u8; 8])>,
    /// Tipo de formato: 20 y siguientes son fechas.
    formato: i32,
    valores: Vec<([u8; 8], Vec<u8>)>,
}

pub fn leer(b: &[u8]) -> Result<Leida, String> {
    if b.len() < 176 || !(b.starts_with(b"$FL2") || b.starts_with(b"$FL3")) {
        return Err("Eso no es un archivo de SPSS (.sav).".into());
    }
    let grande = !matches!(i32::from_le_bytes([b[64], b[65], b[66], b[67]]), 2 | 3);
    let mut l = Lector { b, i: 72, grande };
    let compresion = l.i32()?;
    l.i32()?; // variable de ponderación
    let casos = l.i32()?;
    let sesgo = real(l.toma(8)?, grande);
    l.i = 176;
    let mut vars: Vec<Cruda> = vec![];
    // posición en el diccionario (cuentan las continuaciones) → variable
    let mut lugar: Vec<Option<usize>> = vec![];
    let (mut largos, mut codificacion, mut medidas, mut tramos): (Vec<u8>, String, Vec<i32>, Vec<u8>) = (vec![], String::new(), vec![], vec![]);
    let mut pendientes: Vec<([u8; 8], Vec<u8>)> = vec![];
    loop {
        match l.i32()? {
            2 => {
                let ancho = l.i32()?;
                let (con_etiqueta, perdidos) = (l.i32()? == 1, l.i32()?);
                let formato = l.i32()?;
                l.i32()?;
                let corto = l.toma(8)?.to_vec();
                let mut v = Cruda { corto, ancho: ancho.max(0) as usize, formato: formato >> 16 & 0xFF, ..Default::default() };
                if con_etiqueta {
                    let n = l.n()?;
                    v.etiqueta = l.toma(n)?.to_vec();
                    l.toma((4 - n % 4) % 4)?;
                }
                let mut p: Vec<[u8; 8]> = vec![];
                for _ in 0..perdidos.unsigned_abs().min(3) {
                    p.push(l.toma(8)?.try_into().map_err(|_| CORTO)?);
                }
                if perdidos <= -2 && p.len() >= 2 {
                    v.rango = Some((p[0], p[1]));
                    p.drain(..2);
                }
                v.perdidos = p;
                if ancho < 0 {
                    lugar.push(None);
                } else {
                    lugar.push(Some(vars.len()));
                    vars.push(v);
                }
            }
            3 => {
                pendientes.clear();
                for _ in 0..l.n()? {
                    let v: [u8; 8] = l.toma(8)?.try_into().map_err(|_| CORTO)?;
                    let n = l.toma(1)?[0] as usize;
                    pendientes.push((v, l.toma(n)?.to_vec()));
                    l.toma((8 - (n + 1) % 8) % 8)?;
                }
            }
            4 => {
                for _ in 0..l.n()? {
                    let i = l.n()?;
                    if let Some(v) = i.checked_sub(1).and_then(|i| lugar.get(i).copied().flatten()) {
                        vars[v].valores = pendientes.clone();
                    }
                }
            }
            6 => {
                let n = l.n()?;
                l.toma(n.checked_mul(80).ok_or(CORTO)?)?;
            }
            7 => {
                let (clase, tam, cuantos) = (l.i32()?, l.n()?, l.n()?);
                let d = l.toma(tam.checked_mul(cuantos).ok_or(CORTO)?)?;
                match clase {
                    11 => medidas = d.as_chunks::<4>().0.iter().map(|x| if grande { i32::from_be_bytes(*x) } else { i32::from_le_bytes(*x) }).collect(),
                    13 => largos = d.to_vec(),
                    14 => tramos = d.to_vec(),
                    20 => codificacion = String::from_utf8_lossy(d).trim().to_uppercase(),
                    _ => {}
                }
            }
            999 => {
                l.i32()?;
                break;
            }
            _ => return Err(CORTO.into()),
        }
    }
    let letras = |b: &[u8]| -> String {
        let s = if codificacion.is_empty() || codificacion.starts_with("UTF") { super::leer::texto(b) } else { windows(b) };
        s.trim_end_matches([' ', '\0']).to_string()
    };
    if !["", "UTF-8", "UTF8", "WINDOWS-1252", "ISO-8859-1", "ISO-8859-15", "US-ASCII", "ASCII"].contains(&codificacion.as_str()) {
        return Err(format!("El archivo usa la codificación {codificacion}: guárdalo en SPSS como Unicode (UTF-8)."));
    }
    let datos = &b[l.i..];
    let filas = match compresion {
        0 => casillas_sin_comprimir(datos, &vars, casos, grande)?,
        1 => casillas(datos, &vars, casos, sesgo, grande)?,
        2 => casillas(&inflar(b, l.i, grande)?, &vars, casos, sesgo, grande)?,
        _ => return Err("Esa compresión de .sav no se conoce.".into()),
    };
    // la cabecera dice cuántos hay: si faltan, el archivo se cortó al copiarlo o al bajarlo
    if usize::try_from(casos).is_ok_and(|n| filas.len() < n.min(super::leer::FILAS + 1)) {
        return Err(format!("El archivo .sav está cortado: dice que tiene {casos} casos y solo se leen {}. Vuelve a copiarlo o a guardarlo desde SPSS.", filas.len()));
    }
    // «V1=nombre_largo\tV2=…»
    let pares = |b: &[u8]| -> HashMap<String, String> { letras(b).split('\t').filter_map(|p| p.split_once('=')).map(|(a, b)| (a.to_uppercase(), b.trim_end_matches('\0').to_string())).collect() };
    let (largos, tramos) = (pares(&largos), pares(&tramos));
    let con_medida = medidas.len() == vars.len() * 3;
    let mut usados = BTreeSet::new();
    let (mut variables, mut columnas): (Vec<Variable>, Vec<Vec<usize>>) = (vec![], vec![]);
    let mut i = 0;
    while i < vars.len() {
        let v = &vars[i];
        let corto = letras(&v.corto);
        // un texto de más de 255 letras viene en varios tramos
        let n = tramos.get(&corto.to_uppercase()).and_then(|x| x.trim().parse::<usize>().ok()).map_or(1, |w| w.div_ceil(252)).clamp(1, vars.len() - i);
        let clave = |x: &[u8; 8]| if v.ancho == 0 { numero(real(x, grande)) } else { letras(x) };
        let mut perdidos: BTreeSet<String> = v.perdidos.iter().map(clave).collect();
        if let Some((a, z)) = v.rango.filter(|_| v.ancho == 0) {
            let (a, z) = (real(&a, grande), real(&z, grande));
            perdidos.extend(filas.iter().map(|f| &f[i]).filter(|x| x.parse::<f64>().is_ok_and(|x| x >= a && x <= z)).cloned());
        }
        variables.push(Variable {
            nombre: nombre_libre(largos.get(&corto.to_uppercase()).unwrap_or(&corto), &mut usados),
            etiqueta: letras(&v.etiqueta),
            tipo: match if con_medida { medidas[i * 3] } else { 0 } {
                _ if v.ancho > 0 && v.valores.is_empty() => None,
                _ if es_fecha(v.formato) => Some(Tipo::Texto),
                1 => Some(Tipo::Nominal),
                2 => Some(Tipo::Ordinal),
                3 => Some(Tipo::Numerica),
                _ => None,
            },
            valores: v.valores.iter().map(|(x, e)| (clave(x), letras(e))).collect::<BTreeMap<_, _>>(),
            perdidos: perdidos.into_iter().collect(),
            ..Default::default()
        });
        columnas.push((i..i + n).collect());
        i += n;
    }
    let filas = filas.into_iter().map(|f| columnas.iter().map(|c| c.iter().map(|&i| f[i].as_str()).collect::<String>().trim().to_string()).collect()).collect();
    Ok(Leida { variables, filas, ..Default::default() })
}

fn es_fecha(f: i32) -> bool {
    matches!(f, 20 | 22 | 23 | 24 | 38 | 39)
}

/// Lo que se lee de una casilla de ocho en ocho bytes.
fn casilla(v: &Cruda, b: &[u8], grande: bool) -> String {
    if v.ancho > 0 {
        let b = &b[..v.ancho.min(b.len())];
        return std::str::from_utf8(b).map(String::from).unwrap_or_else(|_| windows(b)).trim_end_matches([' ', '\0']).to_string();
    }
    let x = real(b, grande);
    if x <= -f64::MAX || !x.is_finite() {
        return String::new();
    }
    if es_fecha(v.formato) {
        let s = x.round() as i64; // segundos desde el 14-10-1582
        return dia_y_hora(s.div_euclid(86_400) - 141_428, s.rem_euclid(86_400));
    }
    numero(x)
}

fn bloques_de(v: &Cruda) -> usize {
    v.ancho.max(1).div_ceil(8)
}

fn casillas_sin_comprimir(d: &[u8], vars: &[Cruda], casos: i32, grande: bool) -> Result<Vec<Vec<String>>, String> {
    let ancho = vars.iter().map(bloques_de).sum::<usize>() * 8;
    if ancho == 0 {
        return Ok(vec![]);
    }
    // sin decir cuántos casos son, un caso a medias es la única señal de que se cortó
    if casos < 0 && !d.len().is_multiple_of(ancho) {
        return Err(CORTO.into());
    }
    let tope = if casos < 0 { usize::MAX } else { casos as usize };
    Ok(d.chunks_exact(ancho).take(tope).map(|f| fila(f, vars, grande)).collect())
}

fn fila(f: &[u8], vars: &[Cruda], grande: bool) -> Vec<String> {
    let mut i = 0;
    vars.iter()
        .map(|v| {
            let n = bloques_de(v) * 8;
            i += n;
            casilla(v, &f[i - n..i], grande)
        })
        .collect()
}

/// Cada byte de orden vale por ocho: un entero pequeño, blancos, «sin dato» o «lo que sigue va tal cual».
fn casillas(d: &[u8], vars: &[Cruda], casos: i32, sesgo: f64, grande: bool) -> Result<Vec<Vec<String>>, String> {
    let ancho = vars.iter().map(bloques_de).sum::<usize>() * 8;
    let (mut filas, mut f, mut i): (Vec<Vec<String>>, Vec<u8>, usize) = (vec![], Vec::with_capacity(ancho), 0);
    let tope = if casos < 0 { usize::MAX } else { casos as usize };
    let suelto = |x: f64| if grande { x.to_be_bytes() } else { x.to_le_bytes() };
    'todo: while ancho > 0 && filas.len() < tope.min(super::leer::FILAS + 1) {
        let Some(ordenes) = d.get(i..i + 8) else { break };
        i += 8;
        for &o in ordenes {
            match o {
                0 => continue,
                252 => break 'todo,
                253 => {
                    f.extend(d.get(i..i + 8).ok_or(CORTO)?);
                    i += 8;
                }
                254 => f.extend(b"        "),
                255 => f.extend(suelto(-f64::MAX)),
                n => f.extend(suelto(f64::from(n) - sesgo)),
            }
            if f.len() == ancho {
                filas.push(fila(&f, vars, grande));
                f.clear();
                if filas.len() >= tope {
                    break 'todo;
                }
            }
        }
    }
    if casos < 0 && !f.is_empty() {
        return Err(CORTO.into());
    }
    Ok(filas)
}

/// Lo que puede ocupar un .zsav ya abierto. Un archivo de kilobytes puede decir que son gigas.
const TOPE: usize = 120 << 20;
const MUY_GRANDE: &str = "El archivo .zsav ocupa demasiado al abrirse (más de 120 MB). Guárdalo en SPSS con menos variables o menos casos.";

/// Los bloques comprimidos de un .zsav.
fn inflar(b: &[u8], i: usize, grande: bool) -> Result<Vec<u8>, String> {
    let mut l = Lector { b, i, grande };
    l.i64()?;
    l.i = usize::try_from(l.i64()?).map_err(|_| CORTO)?;
    l.toma(16)?;
    l.i32()?;
    let mut v = vec![];
    for _ in 0..l.n()? {
        l.i64()?;
        let desde = usize::try_from(l.i64()?).map_err(|_| CORTO)?;
        let (grande_, chico) = (l.n()?, l.n()?);
        let trozo = desde.checked_add(chico).and_then(|f| b.get(desde..f)).ok_or(CORTO)?;
        let antes = v.len();
        // se mira antes de descomprimir, y nunca se saca más de lo que el bloque dice que trae
        if grande_ > TOPE - antes {
            return Err(MUY_GRANDE.into());
        }
        flate2::read::ZlibDecoder::new(trozo).take(grande_ as u64).read_to_end(&mut v).map_err(|_| CORTO)?;
        if v.len() - antes != grande_ {
            return Err(CORTO.into());
        }
    }
    Ok(v)
}
