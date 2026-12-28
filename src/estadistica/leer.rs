//! De CSV, Excel, OpenDocument y SPSS a una tabla de textos con sus variables.
use super::{Tipo, Variable};
pub(super) use crate::texto::codificacion::{de_bytes as texto, windows};
use crate::convertir::{abrir_zip_de, atributo, de_zip, entidades, piezas, Pieza};
use std::collections::{BTreeSet, HashMap};

/// Hasta aquí se lee: más allá, el navegador y la base se resienten.
pub const FILAS: usize = 200_000;
pub const COLUMNAS: usize = 2_000;
/// Y entre todas, estas celdas: unas y otras a la vez no caben en la memoria.
const CELDAS: usize = 5_000_000;
const MUCHAS: &str = "La tabla es demasiado grande: caben 5 millones de celdas, por ejemplo 50 000 filas de 100 columnas.";

#[derive(Debug, Default, Clone, PartialEq)]
pub struct Leida {
    pub variables: Vec<Variable>,
    pub filas: Vec<Vec<String>>,
    /// Las hojas del libro y la que se leyó.
    pub hojas: Vec<String>,
    pub hoja: String,
    /// Las variables que traían los miles separados: «1.200» se guardó como 1200.
    pub miles: Vec<String>,
    /// Las columnas con datos y sin nombre en la primera fila: casi siempre, filas con una coma de más.
    pub sin_nombre: Vec<String>,
}

fn muy_grande() -> String {
    format!("La tabla es demasiado grande: caben {FILAS} filas y {COLUMNAS} columnas.")
}

pub fn leer(nombre: &str, bytes: &[u8], hoja: &str) -> Result<Leida, String> {
    let ext = nombre.rsplit_once('.').map(|x| x.1.to_lowercase()).unwrap_or_default();
    let mut l = match ext.as_str() {
        "sav" | "zsav" => super::sav::leer(bytes)?,
        "xlsx" | "xlsm" => libro(xlsx(bytes, hoja)?)?,
        "ods" => libro(ods(bytes, hoja)?)?,
        "csv" | "tsv" | "txt" | "tab" => de_csv(bytes)?,
        "zip" => super::diccionario::leer(bytes)?,
        "xls" => return Err("El formato .xls es antiguo: ábrelo en Excel o LibreOffice y guárdalo como .xlsx.".into()),
        "rds" | "rdata" | "dta" | "sas7bdat" | "jasp" | "omv" => return Err("Ese formato no se lee aquí: expórtalo a .csv o a .sav.".into()),
        _ => return Err("Formatos admitidos: .csv, .tsv, .xlsx, .ods, .sav y el .zip de datos con diccionario.".into()),
    };
    if l.filas.is_empty() {
        return Err("El archivo no tiene filas de datos debajo de los nombres.".into());
    }
    if l.filas.len() > FILAS || l.variables.len() > COLUMNAS {
        return Err(muy_grande());
    }
    let de_texto = matches!(ext.as_str(), "csv" | "tsv" | "txt" | "tab").then(|| crate::formatos::separador(&texto(bytes)));
    if !matches!(ext.as_str(), "sav" | "zsav" | "zip") {
        quitar_miles(&mut l, de_texto);
    }
    inferir(&mut l);
    Ok(l)
}

pub(super) fn de_csv(bytes: &[u8]) -> Result<Leida, String> {
    let t = texto(bytes);
    if crate::texto::codificacion::es_binario(&t) {
        return Err("El archivo no es de texto, aunque lo diga su nombre: ábrelo en su programa y guárdalo como .csv.".into());
    }
    let (mut filas, rota) = crate::formatos::csv_revisado(&t);
    if let Some(n) = rota {
        return Err(format!("En la línea {n} se abren unas comillas que no se cierran y se perderían filas: corrígelo en el archivo y vuelve a subirlo."));
    }
    // el apóstrofo que protege una fórmula no es del dato
    filas.iter_mut().flatten().filter(|c| c.starts_with('\'')).for_each(|c| *c = crate::formatos::sin_apostrofo(c).to_string());
    libro((filas, vec![], String::new()))
}

type Hoja = (Vec<Vec<String>>, Vec<String>, String);

/// La primera fila son los nombres. Los que faltan o se repiten se completan.
fn libro((mut filas, hojas, hoja): Hoja) -> Result<Leida, String> {
    filas.retain(|f| f.iter().any(|c| !c.trim().is_empty()));
    if filas.is_empty() {
        return Err("El archivo está vacío.".into());
    }
    let ancho = filas.iter().map(Vec::len).max().unwrap_or(0);
    let mut cabecera = filas.remove(0);
    cabecera.resize(ancho, String::new());
    // Qualtrics pone la pregunta entera en la segunda fila y sus claves en la tercera: ninguna es de un caso
    let de_qualtrics = filas.get(1).is_some_and(|f| f.iter().all(|c| c.trim().is_empty() || c.trim_start().starts_with("{\"ImportId\"")));
    let preguntas = if de_qualtrics { filas.drain(..2).next().unwrap_or_default() } else { vec![] };
    // las columnas sin nombre y sin datos son restos del formato
    let sirve: Vec<usize> = (0..ancho).filter(|&i| !cabecera[i].trim().is_empty() || filas.iter().any(|f| f.get(i).is_some_and(|c| !c.trim().is_empty()))).collect();
    // cada fila se completa hasta la más ancha
    if filas.len().saturating_mul(sirve.len()) > CELDAS {
        return Err(MUCHAS.into());
    }
    let mut usados = BTreeSet::new();
    let variables = sirve
        .iter()
        .map(|&i| {
            let largo = cabecera[i].split_whitespace().collect::<Vec<_>>().join(" ");
            // un encabezado que es la pregunta entera (formularios) pasa a ser la etiqueta
            let (n, etiqueta) = if largo.chars().count() > 40 { (format!("v{}", i + 1), largo) } else { (if largo.is_empty() { format!("v{}", i + 1) } else { largo }, String::new()) };
            let pregunta = preguntas.get(i).map(|p| p.split_whitespace().collect::<Vec<_>>().join(" ")).filter(|p| !p.is_empty() && *p != n);
            let etiqueta = pregunta.unwrap_or(etiqueta);
            Variable { nombre: super::nombre_libre(&n, &mut usados), etiqueta, ..Default::default() }
        })
        .collect::<Vec<_>>();
    let filas = filas.into_iter().map(|f| sirve.iter().map(|&i| f.get(i).map(|c| c.trim().to_string()).unwrap_or_default()).collect()).collect();
    let sin_nombre = sirve.iter().zip(&variables).filter(|(i, _)| cabecera[**i].trim().is_empty()).map(|(_, v)| v.nombre.clone()).collect();
    Ok(Leida { variables, filas, hojas, hoja, miles: vec![], sin_nombre })
}

fn columna(r: &str) -> Option<usize> {
    let l: String = r.chars().take_while(|c| c.is_ascii_alphabetic()).collect();
    (!l.is_empty() && l.len() <= 3).then(|| l.bytes().fold(0, |n, b| n * 26 + (b.to_ascii_uppercase() - b'A') as usize + 1) - 1)
}

/// La hoja pedida o la primera que tenga algo.
fn elegir(hojas: &[String], hoja: &str) -> Result<Vec<usize>, String> {
    if hoja.is_empty() {
        return Ok((0..hojas.len()).collect());
    }
    hojas.iter().position(|h| h == hoja).map(|i| vec![i]).ok_or_else(|| "Esa hoja no está en el libro.".into())
}

fn xlsx(bytes: &[u8], hoja: &str) -> Result<Hoja, String> {
    const MAL: &str = "El archivo de Excel no es válido.";
    let mut z = abrir_zip_de(bytes, MAL)?;
    let libro = sin_prefijo(de_zip(&mut z, "xl/workbook.xml").ok_or(MAL)?);
    let rels = de_zip(&mut z, "xl/_rels/workbook.xml.rels").unwrap_or_default();
    let destinos: HashMap<String, String> = abiertas(&rels, "relationship").filter_map(|a| Some((atributo(a, "Id")?, atributo(a, "Target")?))).collect();
    let (hojas, rutas): (Vec<String>, Vec<String>) = abiertas(&libro, "sheet")
        .filter_map(|a| {
            let r = destinos.get(&atributo(a, "r:id")?)?;
            Some((entidades(&atributo(a, "name")?), if let Some(x) = r.strip_prefix('/') { x.to_string() } else { format!("xl/{r}") }))
        })
        .unzip();
    let desde_1904 = abiertas(&libro, "workbookpr").any(|a| matches!(atributo(a, "date1904").as_deref(), Some("1" | "true")));
    let comunes = de_zip(&mut z, "xl/sharedStrings.xml").map(|x| compartidas(&sin_prefijo(x))).unwrap_or_default();
    let fechas = de_zip(&mut z, "xl/styles.xml").map(|x| estilos_de_fecha(&sin_prefijo(x))).unwrap_or_default();
    for i in elegir(&hojas, hoja)? {
        // una hoja que no se abre o que se corta antes del final entraría a medias sin decirlo
        let xml = de_zip(&mut z, &rutas[i]).map(sin_prefijo).filter(|x| ["</worksheet>", "</chartsheet>", "</dialogsheet>"].iter().any(|f| x.contains(f)));
        let xml = xml.ok_or_else(|| format!("El archivo de Excel está dañado: la hoja «{}» no se puede leer entera. Ábrelo en Excel, guárdalo otra vez y vuelve a subirlo.", hojas[i]))?;
        let filas = celdas(&xml, &comunes, &fechas, desde_1904)?;
        if !hoja.is_empty() || filas.iter().flatten().any(|c| !c.trim().is_empty()) {
            return Ok((filas, hojas.clone(), hojas[i].clone()));
        }
    }
    Err("El libro no tiene datos.".into())
}

/// Hay programas que escriben «<x:row>» donde Excel pone «<row>».
fn sin_prefijo(xml: String) -> String {
    if xml.contains("<x:") { xml.replace("<x:", "<").replace("</x:", "</") } else { xml }
}

fn abiertas<'a>(xml: &'a str, nombre: &'static str) -> impl Iterator<Item = &'a str> {
    piezas(xml).filter_map(move |p| match p {
        Pieza::Abre(n, a, _) if n == nombre => Some(a),
        _ => None,
    })
}

fn compartidas(xml: &str) -> Vec<String> {
    let (mut v, mut t, mut en_t, mut fonetica) = (vec![], String::new(), false, false);
    for p in piezas(xml) {
        match p {
            Pieza::Abre(n, _, sola) => match n.as_str() {
                "si" => {
                    t.clear();
                    if sola {
                        v.push(String::new());
                    }
                }
                "t" => en_t = !sola,
                "rph" => fonetica = !sola,
                _ => {}
            },
            Pieza::Cierra(n) => match n.as_str() {
                "si" => v.push(std::mem::take(&mut t)),
                "t" => en_t = false,
                "rph" => fonetica = false,
                _ => {}
            },
            Pieza::Texto(x) if en_t && !fonetica => t.push_str(&entidades(x)),
            _ => {}
        }
    }
    v
}

/// Por cada estilo de celda, ¿es una fecha?
fn estilos_de_fecha(xml: &str) -> Vec<bool> {
    let propios: HashMap<String, bool> = abiertas(xml, "numfmt")
        .filter_map(|a| {
            let f = atributo(a, "formatCode")?.to_lowercase();
            // fuera lo que va entre comillas o corchetes: «"días"» o «[Red]» no hacen de esto una fecha
            let (mut limpio, mut dentro) = (String::new(), false);
            for c in entidades(&f).chars() {
                match c {
                    '"' | '[' | ']' => dentro = if c == '"' { !dentro } else { c == '[' },
                    c if !dentro => limpio.push(c),
                    _ => {}
                }
            }
            Some((atributo(a, "numFmtId")?, limpio.contains(['d', 'y']) || limpio.contains("mm:") || limpio.contains("h:")))
        })
        .collect();
    let (mut v, mut dentro) = (vec![], false);
    for p in piezas(xml) {
        match p {
            Pieza::Abre(n, _, _) if n == "cellxfs" => dentro = true,
            Pieza::Cierra(n) if n == "cellxfs" => break,
            Pieza::Abre(n, a, _) if n == "xf" && dentro => {
                let id = atributo(a, "numFmtId").unwrap_or_default();
                v.push(propios.get(&id).copied().unwrap_or_else(|| id.parse::<u32>().is_ok_and(|x| (14..=22).contains(&x) || (45..=47).contains(&x))));
            }
            _ => {}
        }
    }
    v
}

fn celdas(xml: &str, comunes: &[String], fechas: &[bool], desde_1904: bool) -> Result<Vec<Vec<String>>, String> {
    let mut filas: Vec<Vec<String>> = vec![];
    let (mut col, mut clase, mut estilo, mut valor, mut leyendo) = (0usize, String::new(), 0usize, String::new(), false);
    for p in piezas(xml) {
        match p {
            Pieza::Abre(n, a, sola) => match n.as_str() {
                "row" => {
                    filas.push(vec![]);
                    col = 0;
                }
                "c" => {
                    col = atributo(a, "r").and_then(|r| columna(&r)).unwrap_or(col);
                    clase = atributo(a, "t").unwrap_or_default();
                    estilo = atributo(a, "s").and_then(|s| s.parse().ok()).unwrap_or(0);
                    valor.clear();
                    col += usize::from(sola);
                }
                "v" | "t" => leyendo = !sola,
                _ => {}
            },
            Pieza::Texto(x) if leyendo => valor.push_str(&entidades(x)),
            Pieza::Cierra(n) if n == "v" || n == "t" => leyendo = false,
            Pieza::Cierra(n) if n == "c" => {
                let v = match clase.as_str() {
                    "s" if valor.trim().is_empty() => String::new(),
                    "s" => valor.trim().parse::<usize>().ok().and_then(|i| comunes.get(i)).cloned().ok_or("El archivo de Excel está dañado: le faltan textos de algunas celdas. Ábrelo en Excel, guárdalo otra vez y vuelve a subirlo.")?,
                    "e" => String::new(), // #N/D, #DIV/0!…
                    "" | "n" if fechas.get(estilo) == Some(&true) => valor.trim().parse().map(|d| dia_de_excel(d, desde_1904)).unwrap_or_default(),
                    "" | "n" => valor.trim().parse::<f64>().map(numero).unwrap_or_else(|_| valor.clone()),
                    _ => valor.clone(),
                };
                if col >= COLUMNAS && !v.is_empty() {
                    return Err(muy_grande());
                }
                if let Some(f) = filas.last_mut().filter(|_| !v.is_empty()) {
                    f.resize(f.len().max(col + 1), String::new());
                    f[col] = v;
                }
                col += 1;
            }
            _ => {}
        }
    }
    Ok(filas)
}

fn ods(bytes: &[u8], hoja: &str) -> Result<Hoja, String> {
    let mal = || "El archivo .ods no es válido.".to_string();
    let mut z = abrir_zip_de(bytes, &mal())?;
    let xml = de_zip(&mut z, "content.xml").filter(|x| x.contains("</office:document-content>")).ok_or_else(mal)?;
    let mut todas: Vec<(String, Vec<Vec<String>>)> = vec![];
    let (mut fila, mut veces, mut parrafos, mut nota): (Vec<String>, usize, Vec<String>, usize) = (vec![], 1, vec![], 0);
    let mut celda: Option<(usize, Option<String>)> = None;
    // una celda y una fila pueden decir que se repiten un millón de veces: se cuenta lo que ocupan ya repetidas
    let mut queda = CELDAS * 24;
    // ninguna hoja de cálculo pasa de 16 384 columnas
    let caben = |fila: &[String], n: usize| n.min(16_384usize.saturating_sub(fila.len()));
    let repite = |a: &str, n: &str| atributo(a, n).and_then(|x| x.parse::<usize>().ok()).unwrap_or(1).max(1);
    for p in piezas(&xml) {
        match p {
            Pieza::Abre(n, a, sola) => match n.as_str() {
                "table:table" => todas.push((entidades(&atributo(a, "table:name").unwrap_or_default()), vec![])),
                "table:table-row" => (fila, veces) = (vec![], repite(a, "table:number-rows-repeated")),
                "table:table-cell" | "table:covered-table-cell" => {
                    let v = match atributo(a, "office:value-type").as_deref() {
                        Some("float" | "percentage" | "currency") => atributo(a, "office:value").and_then(|x| x.parse().ok()).map(numero),
                        Some("date") => atributo(a, "office:date-value").map(|d| d.trim_end_matches("T00:00:00").to_string()),
                        Some("boolean") => atributo(a, "office:boolean-value").map(|b| if b == "true" { "1" } else { "0" }.to_string()),
                        _ => None,
                    };
                    let n = repite(a, "table:number-columns-repeated").min(COLUMNAS);
                    if sola {
                        let v = v.unwrap_or_default();
                        let n = caben(&fila, n);
                        queda = queda.checked_sub(v.len() * n).ok_or(MUCHAS)?;
                        fila.extend(std::iter::repeat_n(v, n));
                    } else {
                        celda = Some((n, v));
                        parrafos.clear();
                    }
                }
                "office:annotation" if !sola => nota += 1,
                "text:p" if nota == 0 => parrafos.push(String::new()),
                _ => {}
            },
            Pieza::Texto(x) if celda.is_some() && nota == 0 => {
                if let Some(u) = parrafos.last_mut() {
                    u.push_str(&entidades(x));
                }
            }
            Pieza::Cierra(n) => match n.as_str() {
                "office:annotation" => nota = nota.saturating_sub(1),
                "table:table-cell" | "table:covered-table-cell" => {
                    if let Some((n, v)) = celda.take() {
                        let v = v.unwrap_or_else(|| parrafos.join(" "));
                        let n = caben(&fila, n);
                        queda = queda.checked_sub(v.len() * n).ok_or(MUCHAS)?;
                        fila.extend(std::iter::repeat_n(v, n));
                    }
                }
                "table:table-row" => {
                    while fila.last().is_some_and(String::is_empty) {
                        fila.pop();
                    }
                    if let Some(t) = todas.last_mut().filter(|_| !fila.is_empty()) {
                        let veces = veces.min(FILAS + 1);
                        queda = queda.checked_sub(fila.iter().map(|c| c.len() + 24).sum::<usize>().saturating_mul(veces)).ok_or(MUCHAS)?;
                        t.1.extend(std::iter::repeat_n(std::mem::take(&mut fila), veces));
                    }
                }
                _ => {}
            },
            _ => {}
        }
    }
    let hojas: Vec<String> = todas.iter().map(|x| x.0.clone()).collect();
    for i in elegir(&hojas, hoja)? {
        if !hoja.is_empty() || !todas[i].1.is_empty() {
            return Ok((std::mem::take(&mut todas[i].1), hojas.clone(), hojas[i].clone()));
        }
    }
    Err("El libro no tiene datos.".into())
}

/// Un número como texto: los enteros, sin decimales.
pub fn numero(x: f64) -> String {
    if !x.is_finite() {
        String::new()
    } else if x == x.trunc() && x.abs() < 1e15 {
        format!("{x:.0}").replace("-0", if x == 0.0 { "0" } else { "-0" })
    } else {
        // Excel guarda 0.1+0.2 con 17 cifras: con 15 se recupera lo que se escribió
        let corto = format!("{x:.14e}").parse::<f64>().unwrap_or(x);
        format!("{corto}")
    }
}

/// Días desde el 1-1-1970 → «2026-12-23».
pub(super) fn dia(dias: i64) -> String {
    let z = dias + 719_468;
    let era = z.div_euclid(146_097);
    let d = z.rem_euclid(146_097);
    let a = (d - d / 1460 + d / 36_524 - d / 146_096) / 365;
    let del_anio = d - (365 * a + a / 4 - a / 100);
    let m = (5 * del_anio + 2) / 153;
    let (mes, dd) = (if m < 10 { m + 3 } else { m - 9 }, del_anio - (153 * m + 2) / 5 + 1);
    format!("{:04}-{mes:02}-{dd:02}", a + era * 400 + i64::from(mes <= 2))
}

/// Día y, si la hay, la hora.
pub(super) fn dia_y_hora(dias: i64, segundos: i64) -> String {
    if segundos == 0 {
        dia(dias)
    } else {
        format!("{} {:02}:{:02}:{:02}", dia(dias), segundos / 3600, segundos / 60 % 60, segundos % 60)
    }
}

fn dia_de_excel(d: f64, desde_1904: bool) -> String {
    let total = (d * 86_400.0).round() as i64;
    let (dias, seg) = (total.div_euclid(86_400), total.rem_euclid(86_400));
    // Excel cree que 1900 fue bisiesto: antes del 1 de marzo hay un día de más
    let base = if desde_1904 { -24_107 } else { -25_569 + i64::from(dias < 60) };
    dia_y_hora(dias + base, seg)
}

/// Los números con los miles separados, sin separar y con punto decimal.
fn quitar_miles(l: &mut Leida, separador: Option<char>) {
    let columnas: Vec<Vec<&str>> = (0..l.variables.len()).map(|i| l.filas.iter().map(|f| f[i].as_str()).filter(|x| !x.is_empty() && !es_hueco(x)).collect()).collect();
    let forma = super::cifras::miles(&columnas, separador);
    for (i, signos) in forma.into_iter().enumerate().filter_map(|(i, x)| Some((i, x?))) {
        l.filas.iter_mut().filter(|f| !es_hueco(&f[i])).for_each(|f| f[i] = super::cifras::poner(&f[i], signos));
        l.miles.push(l.variables[i].nombre.clone());
    }
}

/// «3,5» → «3.5», si toda la columna está escrita así.
fn con_coma(v: &[&str]) -> bool {
    let forma = |s: &str| s.strip_prefix('-').unwrap_or(s).split_once(',').map_or(s.parse::<f64>().is_ok(), |(a, b)| !a.is_empty() && !b.is_empty() && (a.to_string() + b).bytes().all(|x| x.is_ascii_digit()));
    v.iter().any(|s| s.contains(',')) && v.iter().all(|s| forma(s))
}

/// Lo que el archivo no dice de cada variable, por la forma de sus valores.
pub(super) fn inferir(l: &mut Leida) {
    for (i, v) in l.variables.iter_mut().enumerate() {
        let coma = con_coma(&l.filas.iter().map(|f| f[i].as_str()).filter(|x| !x.is_empty() && !es_hueco(x)).collect::<Vec<_>>());
        for f in &mut l.filas {
            if coma {
                f[i] = f[i].replace(',', ".");
            } else if es_hueco(&f[i]) {
                f[i].clear();
            }
        }
        if v.tipo.is_some() {
            continue;
        }
        let vistos: BTreeSet<&str> = l.filas.iter().map(|f| f[i].as_str()).filter(|x| !x.is_empty()).collect();
        let numeros: Vec<f64> = vistos.iter().filter_map(|x| x.parse::<f64>().ok().filter(|n| n.is_finite())).collect();
        let hay = l.filas.iter().filter(|f| !f[i].is_empty()).count();
        v.tipo = Some(if vistos.is_empty() {
            Tipo::Texto
        } else if numeros.len() == vistos.len() {
            match vistos.len() {
                2 => Tipo::Nominal,
                3..=7 if numeros.iter().all(|x| x.fract() == 0.0) => Tipo::Ordinal,
                _ => Tipo::Numerica,
            }
        } else if vistos.len() <= 30 && vistos.len() * 2 <= hay.max(4) {
            Tipo::Nominal
        } else {
            Tipo::Texto
        });
    }
}

/// Las maneras corrientes de escribir «no hay dato».
fn es_hueco(x: &str) -> bool {
    matches!(x, "NA" | "N/A" | "NaN" | "nan" | "null" | "NULL" | "#N/A" | "#N/D" | "#NULL!" | "#¡NULO!" | ".")
}
