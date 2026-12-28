//! Huecos: dos características de los estudios cruzadas (por ejemplo, población y país), para ver qué combinaciones no
//! ha estudiado ningún trabajo de la biblioteca. Una casilla solo se da por vacía si ningún documento, ni siquiera por
//! una mención en su resumen o en su método, podría ir en ella.
use super::categorias::{self as cat, Categoria, Patron};
use crate::matriz;
use crate::util::{ahora, no_existe, Res};
use rusqlite::{params, Connection, OptionalExtension};
use serde::Serialize;
use serde_json::{json, Value};
use std::collections::{BTreeMap, BTreeSet, HashMap};

/// Ejes que se pueden usar sin matriz, con el título y el resumen de cada documento.
pub const EJES: &[(&str, &str)] = &[("poblacion", "Población"), ("diseno", "Diseño"), ("pais", "País")];

struct Fila {
    id: i64,
    titulo: String,
    cita: String,
    /// Lo que se clasifica en cada eje.
    a: String,
    b: String,
    /// Todo lo que se sabe del documento, para no dar por vacía una casilla que no lo está.
    todo: String,
}

#[derive(Serialize, Debug, Default)]
pub struct Casilla {
    pub documentos: Vec<i64>,
    /// Documentos que mencionan las dos cosas pero no están clasificados en esta casilla.
    pub por_mirar: Vec<i64>,
}

#[derive(Serialize, Debug)]
pub struct Cruce {
    pub eje_a: String,
    pub eje_b: String,
    pub filas: Vec<Categoria>,
    pub columnas: Vec<Categoria>,
    pub casillas: Vec<Vec<Casilla>>,
    pub documentos: BTreeMap<i64, Value>,
    /// Los que no encajan en ninguna categoría de un eje: podrían llenar cualquier casilla.
    pub sin_clasificar: Vec<i64>,
    pub total: usize,
    pub vacias: usize,
}

fn nombre_eje(id: &str) -> String {
    EJES.iter().find(|e| e.0 == id).map(|e| e.1.to_string()).unwrap_or_else(|| id.to_string())
}

/// Título, resumen y los pasajes de resumen y método de cada documento.
fn sabido(con: &Connection) -> rusqlite::Result<HashMap<i64, String>> {
    let mut m: HashMap<i64, String> = HashMap::new();
    let mut st = con.prepare("SELECT id, titulo || '. ' || resumen || '. ' || etiquetas FROM documentos WHERE propio=0")?;
    for f in st.query_map([], |r| Ok((r.get::<_, i64>(0)?, r.get::<_, String>(1)?)))? {
        let (id, t) = f?;
        m.insert(id, t);
    }
    let mut st = con.prepare("SELECT doc_id, texto FROM pasajes WHERE seccion IN ('Resumen','Método','Palabras clave') OR orden<4")?;
    for f in st.query_map([], |r| Ok((r.get::<_, i64>(0)?, r.get::<_, String>(1)?)))? {
        let (id, t) = f?;
        if let Some(x) = m.get_mut(&id) {
            x.push('\n');
            x.push_str(&t);
        }
    }
    Ok(m)
}

fn filas(con: &Connection, id_matriz: Option<i64>, a: &str, b: &str) -> Res<(Vec<Fila>, String, String)> {
    let sabido = sabido(con)?;
    if let Some(id) = id_matriz {
        let m = matriz::completa(con, id)?;
        let columna = |c: &str| m["columnas"].as_array().into_iter().flatten().find(|x| x["id"] == c).and_then(|x| x["nombre"].as_str()).map(String::from).ok_or_else(|| no_existe("Esa columna no está en la matriz."));
        let (na, nb) = (columna(a)?, columna(b)?);
        let v = m["filas"].as_array().into_iter().flatten().map(|f| {
            let celda = |c: &str| f["celdas"][c]["valor"].as_str().unwrap_or("").to_string();
            let d = f["id"].as_i64().unwrap_or(0);
            let celdas: String = f["celdas"].as_object().into_iter().flatten().filter_map(|(_, x)| x["valor"].as_str()).collect::<Vec<_>>().join(". ");
            Fila { id: d, titulo: f["titulo"].as_str().unwrap_or("").into(), cita: super::citas::cita(f["autores"].as_str().unwrap_or(""), f["anio"].as_i64(), f["titulo"].as_str().unwrap_or("")), a: celda(a), b: celda(b), todo: cat::plano(&format!("{celdas}. {}", sabido.get(&d).map(String::as_str).unwrap_or(""))) }
        });
        return Ok((v.collect(), na, nb));
    }
    let mut st = con.prepare("SELECT id, titulo, autores, anio, titulo || '. ' || resumen || '. ' || etiquetas FROM documentos WHERE propio=0 ORDER BY id")?;
    let v = st
        .query_map([], |r| {
            let (id, titulo, autores, anio, t): (i64, String, String, Option<i64>, String) = (r.get(0)?, r.get(1)?, r.get(2)?, r.get(3)?, r.get(4)?);
            Ok(Fila { id, cita: super::citas::cita(&autores, anio, &titulo), titulo, a: t.clone(), b: t, todo: cat::plano(sabido.get(&id).map(String::as_str).unwrap_or("")) })
        })?
        .collect::<Result<_, _>>()?;
    Ok((v, nombre_eje(a), nombre_eje(b)))
}

fn clave(id_matriz: Option<i64>, eje: &str) -> String {
    id_matriz.map(|m| format!("{m}:{eje}")).unwrap_or_else(|| format!("biblioteca:{eje}"))
}

/// Las categorías de un eje: las que puso la persona; si no, las de serie; si no, los valores que se repiten.
fn categorias(con: &Connection, id_matriz: Option<i64>, eje: &str, valores: &[String]) -> rusqlite::Result<(Vec<Categoria>, bool)> {
    let suyas: Option<String> = con.query_row("SELECT datos FROM informes WHERE tipo='categorias' AND nombre=? ORDER BY id DESC", [clave(id_matriz, eje)], |r| r.get(0)).optional()?;
    if let Some(v) = suyas.and_then(|s| serde_json::from_str::<Vec<Categoria>>(&s).ok()).filter(|v| !v.is_empty()) {
        return Ok((v, true));
    }
    Ok((
        match eje {
            "diseno" => cat::de_lista(cat::DISENO),
            "poblacion" => cat::de_lista(cat::POBLACION),
            "pais" => cat::de_lista(cat::PAIS),
            _ => cat::de_valores(valores),
        },
        false,
    ))
}

pub fn guardar_categorias(con: &Connection, id_matriz: Option<i64>, eje: &str, texto: &str) -> rusqlite::Result<usize> {
    let c = clave(id_matriz, eje);
    con.execute("DELETE FROM informes WHERE tipo='categorias' AND nombre=?", [&c])?;
    let v = cat::leer(texto);
    if !v.is_empty() {
        con.execute("INSERT INTO informes(tipo, nombre, datos, creado) VALUES ('categorias',?,?,?)", params![c, serde_json::to_string(&v).unwrap_or_default(), ahora()])?;
    }
    Ok(v.len())
}

pub fn cruzar(con: &Connection, id_matriz: Option<i64>, a: &str, b: &str) -> Res<Cruce> {
    let (filas, eje_a, eje_b) = filas(con, id_matriz, a, b)?;
    let valores = |f: fn(&Fila) -> &String| filas.iter().map(|x| f(x).clone()).collect::<Vec<_>>();
    let (ca, suyas_a) = categorias(con, id_matriz, a, &valores(|f| &f.a))?;
    let (cb, suyas_b) = categorias(con, id_matriz, b, &valores(|f| &f.b))?;
    let (pa, pb): (Vec<Patron>, Vec<Patron>) = (ca.iter().map(Patron::de).collect(), cb.iter().map(Patron::de).collect());
    let clasificar = |ps: &[Patron], t: &str| ps.iter().enumerate().filter(|(_, p)| p.esta_en(t)).map(|(i, _)| i).collect::<BTreeSet<usize>>();
    // de cada documento: sus categorías seguras (lo que dice la celda) y las posibles (todo lo que se sabe de él)
    let datos: Vec<_> = filas
        .iter()
        .map(|f| {
            let (x, y) = (clasificar(&pa, &cat::plano(&f.a)), clasificar(&pb, &cat::plano(&f.b)));
            let (mut mx, mut my) = (clasificar(&pa, &f.todo), clasificar(&pb, &f.todo));
            mx.extend(&x);
            my.extend(&y);
            (f, x, y, mx, my)
        })
        .collect();
    // las categorías de serie que no tiene ningún documento sobran en la tabla; las que puso la persona, no
    let hay = |i: usize, cual: u8| datos.iter().any(|d| if cual == 0 { d.1.contains(&i) } else { d.2.contains(&i) });
    let ia: Vec<usize> = (0..ca.len()).filter(|i| suyas_a || hay(*i, 0)).collect();
    let ib: Vec<usize> = (0..cb.len()).filter(|i| suyas_b || hay(*i, 1)).collect();
    let mut casillas: Vec<Vec<Casilla>> = vec![];
    let mut vacias = 0;
    for i in &ia {
        let mut linea = vec![];
        for j in &ib {
            let mut c = Casilla::default();
            for (f, x, y, mx, my) in &datos {
                if x.contains(i) && y.contains(j) {
                    c.documentos.push(f.id);
                } else if mx.contains(i) && my.contains(j) {
                    c.por_mirar.push(f.id);
                }
            }
            vacias += usize::from(c.documentos.is_empty() && c.por_mirar.is_empty());
            linea.push(c);
        }
        casillas.push(linea);
    }
    let sin_clasificar = datos.iter().filter(|(_, x, y, ..)| x.is_empty() || y.is_empty()).map(|d| d.0.id).collect();
    Ok(Cruce {
        eje_a,
        eje_b,
        filas: ia.iter().map(|i| ca[*i].clone()).collect(),
        columnas: ib.iter().map(|i| cb[*i].clone()).collect(),
        casillas,
        documentos: filas.iter().map(|f| (f.id, json!({"titulo": f.titulo, "cita": f.cita}))).collect(),
        sin_clasificar,
        total: filas.len(),
        vacias,
    })
}

pub fn a_csv(c: &Cruce) -> String {
    let nombres = |v: &[i64]| v.iter().filter_map(|d| c.documentos[d]["cita"].as_str()).collect::<Vec<_>>().join("; ");
    let mut s = format!("\u{feff}{}\n", crate::formatos::csv(&[format!("{} \\ {}", c.eje_a, c.eje_b)].into_iter().chain(c.columnas.iter().map(|x| x.nombre.clone())).collect::<Vec<_>>()));
    for (f, linea) in c.filas.iter().zip(&c.casillas) {
        let celdas = linea.iter().map(|x| if !x.documentos.is_empty() { format!("{}: {}", x.documentos.len(), nombres(&x.documentos)) } else if !x.por_mirar.is_empty() { format!("por mirar: {}", nombres(&x.por_mirar)) } else { "0".into() });
        s.push_str(&crate::formatos::csv(&[f.nombre.clone()].into_iter().chain(celdas).collect::<Vec<_>>()));
        s.push('\n');
    }
    s
}

#[cfg(test)]
mod pruebas {
    use super::*;

    #[test]
    fn solo_es_hueco_lo_que_nadie_menciona() {
        let con = crate::db::de_prueba("huecos");
        for (id, t, r) in [(1, "Purpose in life in older adults: a longitudinal study", "Data from Japan."), (2, "Sentido de vida en universitarios: estudio transversal", "Participaron 200 estudiantes universitarios de Lima, Perú."), (3, "Meaning in retirement", "A cross-sectional survey of retirees in Uruguay."), (4, "Ensayo sobre Frankl", "")] {
            con.execute("INSERT INTO documentos(id,tipo,titulo,resumen,autores,anio,creado,modificado) VALUES (?,'texto',?,?,'Uno, A.',2020,0,0)", params![id, t, r]).unwrap();
        }
        // el método del 2 menciona adolescentes: no se puede decir que «adolescentes × transversal» esté vacía
        con.execute("INSERT INTO pasajes(doc_id,orden,pagina,seccion,texto) VALUES (2,9,3,'Método','También respondieron 40 adolescentes.')", []).unwrap();
        con.execute("INSERT INTO pasajes(doc_id,orden,pagina,seccion,texto) VALUES (1,9,3,'Discusión','Unlike adolescents, …')", []).unwrap();
        let c = cruzar(&con, None, "poblacion", "diseno").unwrap();
        let f = |n: &str| c.filas.iter().position(|x| x.nombre == n);
        let k = |n: &str| c.columnas.iter().position(|x| x.nombre == n).unwrap();
        assert_eq!(c.casillas[f("Personas mayores").unwrap()][k("Longitudinal")].documentos, [1]);
        assert_eq!(c.casillas[f("Jubilados").unwrap()][k("Transversal")].documentos, [3]);
        assert!(c.casillas[f("Jubilados").unwrap()][k("Longitudinal")].documentos.is_empty() && c.vacias > 0);
        assert!(f("Adolescentes").is_none(), "nadie los estudia: no hace falta la fila");
        assert_eq!(c.sin_clasificar, [4]);
        guardar_categorias(&con, None, "poblacion", "Adolescentes: adolescen\nMayores: older, retire").unwrap();
        let c = cruzar(&con, None, "poblacion", "diseno").unwrap();
        assert_eq!(c.filas.len(), 2);
        let t = c.columnas.iter().position(|x| x.nombre == "Transversal").unwrap();
        assert!(c.casillas[0][t].documentos.is_empty() && c.casillas[0][t].por_mirar == [2]);
        assert!(a_csv(&c).contains("por mirar: Uno, 2020"));
        guardar_categorias(&con, None, "poblacion", "").unwrap();
        assert!(cruzar(&con, None, "poblacion", "pais").unwrap().filas.len() > 2);
        assert!(cruzar(&con, Some(9), "n", "pais").is_err());
    }
}
