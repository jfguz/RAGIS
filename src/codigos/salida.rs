//! El libro de códigos y los memos, para el anexo de la tesis: en Word, OpenDocument, Markdown, LaTeX o CSV.
use super::{codigos, memos, recortes, rutas, Filtro, Recorte};
use crate::formatos::csv;
use crate::mapa::citas::cita as cita_breve;
use crate::texto::normalizar;
use crate::util::{fecha, Res};
use crate::word::{literal, Bloque};
use rusqlite::Connection;
use std::collections::{BTreeSet, HashMap};

/// Lo que dice la descripción de un código. Todo es definición, salvo lo que va detrás de «Cuándo se usa:», «Cuándo no:» o «Ejemplo:».
#[derive(Debug, Default, Clone, PartialEq)]
pub struct Partes {
    pub definicion: String,
    pub usar: String,
    pub no_usar: String,
    pub ejemplo: String,
}

const ROTULOS: &str = r"(?i)(^|[.;!?…»”)\]]\s+|\n\s*)(?:(cu[aá]ndo no(?: se usa| usarlo)?|no se usa|no usar|no entra|no incluye|excluye|exclusi[oó]n|when not to use(?: it)?|do not use|excludes?|exclusion)|(cu[aá]ndo(?: s[ií])?(?: se usa| usarlo)?|se usa|usar|entra|incluye|inclusi[oó]n|when to use(?: it)?|use when|includes?|inclusion)|(ejemplos?|examples?)|(definici[oó]n|qu[eé] es|definition))\s*:\s*";

pub fn partes(descripcion: &str) -> Partes {
    let mut p = Partes::default();
    let (mut cual, mut desde) = (0, 0);
    let mut pon = |cual: usize, t: &str| {
        let t = t.trim();
        let d = match cual {
            1 => &mut p.no_usar,
            2 => &mut p.usar,
            3 => &mut p.ejemplo,
            _ => &mut p.definicion,
        };
        if !t.is_empty() {
            d.push_str(if d.is_empty() { "" } else { "\n" });
            d.push_str(t);
        }
    };
    for c in regex::Regex::new(ROTULOS).expect("expresión fija").captures_iter(descripcion) {
        pon(cual, &descripcion[desde..c.get(1).map_or(desde, |m| m.end())]);
        cual = (2..6).find(|i| c.get(*i).is_some()).map_or(0, |i| i - 1);
        desde = c.get(0).map_or(desde, |m| m.end());
    }
    pon(cual, &descripcion[desde..]);
    p
}

/// Una fila del libro de códigos.
pub struct Entrada {
    /// «Padre › Hijo»
    pub codigo: String,
    pub partes: Partes,
    /// El de la descripción o, si no lo trae, el primer recorte breve; y de dónde es.
    pub ejemplo: (String, String),
    pub recortes: usize,
    /// Contando los de los códigos que cuelgan de él.
    pub con_los_de_dentro: usize,
    pub documentos: usize,
}

fn de_donde(r: &Recorte) -> String {
    let quien = if r.propio { r.titulo.clone() } else { cita_breve(&r.autores, r.anio, &r.titulo) };
    format!("{quien}{}", r.lugar().map(|l| format!(", {l}")).unwrap_or_default())
}

/// Ni tan corto que no diga nada ni tan largo que no quepa en una tabla.
fn ejemplo(v: &[&Recorte]) -> (String, String) {
    let Some(r) = v.iter().find(|r| (40..=300).contains(&r.texto.chars().count())).or(v.first()) else { return Default::default() };
    let mut t = r.texto.split_whitespace().collect::<Vec<_>>().join(" ");
    if t.chars().count() > 300 {
        t = t.chars().take(300).collect();
        t.truncate(t.rfind(' ').unwrap_or(t.len()));
        t += " […]";
    }
    (t, de_donde(r))
}

/// Los códigos con lo que significan, cada uno detrás del que lo contiene.
pub fn libro(con: &Connection, ambito: &str) -> Res<Vec<Entrada>> {
    let todos = codigos(con)?;
    let nombres = rutas(&todos);
    let padres: HashMap<i64, Option<i64>> = todos.iter().map(|c| (c.id, c.padre_id)).collect();
    let v = recortes(con, &Filtro { ambito: ambito.into(), ..Default::default() })?;
    let mut suyos: HashMap<i64, Vec<&Recorte>> = HashMap::new();
    let mut dentro: HashMap<i64, BTreeSet<i64>> = HashMap::new();
    for r in &v {
        for c in &r.codigos {
            suyos.entry(*c).or_default().push(r);
            let mut p = Some(*c);
            while let Some(x) = p {
                dentro.entry(x).or_default().insert(r.id);
                p = padres.get(&x).copied().flatten();
            }
        }
    }
    let mut filas: Vec<_> = todos.iter().map(|c| (nombres[&c.id].split(" › ").map(normalizar).collect::<Vec<_>>(), c)).collect();
    filas.sort_by(|a, b| a.0.cmp(&b.0));
    Ok(filas
        .into_iter()
        .map(|(_, c)| {
            let (partes, v) = (partes(&c.descripcion), suyos.remove(&c.id).unwrap_or_default());
            Entrada {
                codigo: nombres[&c.id].clone(),
                ejemplo: if partes.ejemplo.is_empty() { ejemplo(&v) } else { (partes.ejemplo.clone(), String::new()) },
                partes,
                recortes: v.len(),
                con_los_de_dentro: dentro.get(&c.id).map_or(0, BTreeSet::len),
                documentos: v.iter().map(|r| r.doc_id).collect::<BTreeSet<_>>().len(),
            }
        })
        .collect())
}

pub fn libro_csv(v: &[Entrada], en: bool) -> String {
    let cabeza = if en { ["code", "definition", "when_to_use", "when_not_to_use", "example", "example_from", "excerpts", "excerpts_with_subcodes", "documents"] } else { ["codigo", "definicion", "cuando_se_usa", "cuando_no", "ejemplo", "ejemplo_de", "fragmentos", "fragmentos_con_los_de_dentro", "documentos"] };
    let mut s = format!("\u{feff}{}\n", csv(&cabeza.map(String::from)));
    for e in v {
        let (p, x) = (&e.partes, &e.ejemplo);
        s += &(csv(&[e.codigo.clone(), p.definicion.clone(), p.usar.clone(), p.no_usar.clone(), x.0.clone(), x.1.clone(), e.recortes.to_string(), e.con_los_de_dentro.to_string(), e.documentos.to_string()]) + "\n");
    }
    s
}

pub fn libro_en_bloques(v: &[Entrada], en: bool) -> Vec<Bloque> {
    let tr = |es: &str, ing: &str| if en { ing.to_string() } else { es.to_string() };
    let mut b = vec![Bloque::Titulo(1, tr("Libro de códigos", "Codebook"))];
    if v.is_empty() {
        b.push(Bloque::Parrafo(tr("Aún no hay códigos.", "There are no codes yet.")));
        return b;
    }
    // una columna que nadie ha rellenado no se pone
    let (usar, no_usar) = (v.iter().any(|e| !e.partes.usar.is_empty()), v.iter().any(|e| !e.partes.no_usar.is_empty()));
    let fila = |x: [String; 7]| x.into_iter().enumerate().filter(|(i, _)| (*i != 2 || usar) && (*i != 3 || no_usar)).map(|x| x.1).collect::<Vec<_>>();
    let mut t = vec![fila([tr("Código", "Code"), tr("Definición", "Definition"), tr("Cuándo se usa", "When to use"), tr("Cuándo no", "When not to use"), tr("Ejemplo", "Example"), tr("Fragmentos", "Excerpts"), tr("Documentos", "Documents")])];
    let l = |t: &str| if t.is_empty() { "—".to_string() } else { literal(t) };
    let (abre, cierra) = if en { ("“", "”") } else { ("«", "»") };
    for e in v {
        let (texto, de) = &e.ejemplo;
        let ejemplo = if de.is_empty() { l(texto) } else { format!("{abre}{}{cierra} ({})", literal(texto), literal(de)) };
        let n = if e.con_los_de_dentro > e.recortes { format!("{} ({})", e.recortes, e.con_los_de_dentro) } else { e.recortes.to_string() };
        t.push(fila([l(&e.codigo), l(&e.partes.definicion), l(&e.partes.usar), l(&e.partes.no_usar), ejemplo, n, e.documentos.to_string()]));
    }
    b.push(Bloque::Tabla(t));
    let mut nota = vec![];
    if v.iter().any(|e| e.con_los_de_dentro > e.recortes) {
        nota.push(tr("Entre paréntesis, los fragmentos contando también los de los códigos que cuelgan de él.", "In parentheses, excerpts including those of the codes nested under it."));
    }
    if v.iter().any(|e| !e.ejemplo.1.is_empty()) {
        nota.push(tr("Si la descripción del código no trae un ejemplo, se pone su primer fragmento breve.", "When the code description has no example, its first short excerpt is shown."));
    }
    if !nota.is_empty() {
        b.push(Bloque::Parrafo(format!("*{}* {}", tr("Nota.", "Note."), nota.join(" "))));
    }
    b
}

/// Del más antiguo al más reciente: así se lee cómo fue cambiando el análisis.
fn por_fecha(con: &Connection) -> Res<Vec<(super::Memo, String)>> {
    let nombres = rutas(&codigos(con)?);
    let mut v = memos(con)?;
    v.sort_by_key(|m| (m.creado, m.id));
    Ok(v.into_iter().map(|m| { let c = m.codigo_id.and_then(|c| nombres.get(&c)).cloned().unwrap_or_default(); (m, c) }).collect())
}

pub fn memos_csv(con: &Connection, en: bool) -> Res<String> {
    let cabeza = if en { ["date", "modified", "title", "code", "document", "text"] } else { ["fecha", "modificado", "titulo", "codigo", "documento", "texto"] };
    let mut s = format!("\u{feff}{}\n", csv(&cabeza.map(String::from)));
    for (m, codigo) in por_fecha(con)? {
        s += &(csv(&[fecha(m.creado), fecha(m.modificado), m.titulo, codigo, m.documento, m.texto]) + "\n");
    }
    Ok(s)
}

pub fn memos_en_bloques(con: &Connection, en: bool) -> Res<Vec<Bloque>> {
    let tr = |es: &str, ing: &str| if en { ing.to_string() } else { es.to_string() };
    let mut b = vec![Bloque::Titulo(1, tr("Memos del análisis", "Analytic memos"))];
    for (m, codigo) in por_fecha(con)? {
        b.push(Bloque::Titulo(2, literal(&m.titulo)));
        let mut d = vec![fecha(m.creado)];
        if fecha(m.modificado) != d[0] {
            d.push(format!("{} {}", tr("cambiado el", "changed on"), fecha(m.modificado)));
        }
        d.extend((!codigo.is_empty()).then(|| format!("{}: {}", tr("código", "code"), literal(&codigo))));
        d.extend((!m.documento.is_empty()).then(|| format!("{}: {}", tr("documento", "document"), literal(&m.documento))));
        b.push(Bloque::Parrafo(format!("*{}*", d.join(" · "))));
        b.extend(m.texto.lines().map(str::trim).filter(|l| !l.is_empty()).map(|l| Bloque::Parrafo(literal(l))));
    }
    if b.len() == 1 {
        b.push(Bloque::Parrafo(tr("Aún no hay memos.", "There are no memos yet.")));
    }
    Ok(b)
}

#[cfg(test)]
mod pruebas {
    use super::super::{guardar, guardar_memo, poner, Ficha, Memo};
    use super::*;

    #[test]
    fn la_descripcion_se_reparte_por_sus_rotulos() {
        let p = partes("Lo que da peso a la vida. Cuándo se usa: si la persona lo dice de sí misma. Cuándo no: si habla de otros; tampoco de oídas.\nEjemplo: «mis nietos»");
        assert_eq!((p.definicion.as_str(), p.usar.as_str(), p.no_usar.as_str(), p.ejemplo.as_str()), ("Lo que da peso a la vida.", "si la persona lo dice de sí misma.", "si habla de otros; tampoco de oídas.", "«mis nietos»"));
        let p = partes("Definition: weight. When to use: always. When not to use: never. Example: yes");
        assert_eq!((p.definicion.as_str(), p.usar.as_str(), p.no_usar.as_str(), p.ejemplo.as_str()), ("weight.", "always.", "never.", "yes"));
        // sin rótulos, todo es definición; y una palabra en mitad de la frase no es un rótulo
        for t in ["Pérdidas y duelos", "Lo que se usa: a veces", "Habla de cuándo no: raro", ""] {
            assert_eq!(partes(t), Partes { definicion: t.into(), ..Default::default() });
        }
    }

    fn base() -> Connection {
        let con = crate::db::de_prueba("libro-de-codigos");
        con.execute_batch(
            "INSERT INTO documentos(id,tipo,titulo,autores,anio,propio,creado,modificado) VALUES (1,'texto','Sentido y jubilación','Soto, Ana; Paz, Luis',2020,0,0,0), (2,'texto','Entrevista 1','',NULL,1,0,0);
             INSERT INTO recortes(id,doc_id,pagina,texto,nota,creado) VALUES (1,1,3,'corto','',10), (2,1,4,'Los nietos dan alegría y compañía a quien se jubila.','',11), (3,2,NULL,'me siento útil','',13);",
        )
        .unwrap();
        let nuevo = |n: &str, d: &str, p| guardar(&con, None, &Ficha { nombre: n.into(), descripcion: d.into(), padre_id: p, ..Default::default() }).unwrap();
        let a = nuevo("Fuentes", "Lo que da sentido. Cuándo no: si es de otros", None);
        let b = nuevo("Nietos", "Con * dentro", Some(a));
        nuevo("Árbol", "", None);
        poner(&con, 1, &[b]).unwrap();
        poner(&con, 2, &[a, b]).unwrap();
        poner(&con, 3, &[a]).unwrap();
        let m = |t: &str, x: &str, c, d| guardar_memo(&con, None, &Memo { titulo: t.into(), texto: x.into(), codigo_id: c, doc_id: d, ..Default::default() }).unwrap();
        m("Primero", "Una idea\n\nY otra con *", Some(b), Some(2));
        m("Segundo", "=1+1", None, None);
        con
    }

    #[test]
    fn el_libro_dice_que_es_cada_codigo_y_cuanto_hay() {
        let con = base();
        let v = libro(&con, "").unwrap();
        assert_eq!(v.iter().map(|e| (e.codigo.as_str(), e.recortes, e.con_los_de_dentro, e.documentos)).collect::<Vec<_>>(), [("Árbol", 0, 0, 0), ("Fuentes", 2, 3, 2), ("Fuentes › Nietos", 2, 2, 1)]);
        assert_eq!(v[2].ejemplo, ("Los nietos dan alegría y compañía a quien se jubila.".into(), "Soto & Paz, 2020, p. 4".into()));
        let md = crate::word::markdown(&libro_en_bloques(&v, false));
        assert!(md.contains("| Código | Definición | Cuándo no | Ejemplo | Fragmentos | Documentos |"), "{md}");
        assert!(md.contains("| Fuentes | Lo que da sentido. | si es de otros | «Los nietos") && md.contains("| 2 (3) | 2 |") && md.contains("Con \\* dentro") && md.contains("| Árbol | — | — | — | 0 | 0 |"), "{md}");
        assert!(crate::word::docx("Libro", &libro_en_bloques(&v, false), Default::default(), false).is_ok());
        let c = crate::formatos::filas_csv(&libro_csv(&v, false));
        assert_eq!((c.len(), c[0][3].as_str(), c[2][6].as_str(), c[2][7].as_str()), (4, "cuando_no", "2", "3"));
        // solo las entrevistas
        let v = libro(&con, "propios").unwrap();
        assert_eq!((v[1].recortes, v[2].recortes, v[1].ejemplo.1.as_str()), (1, 0, "Entrevista 1"));
    }

    #[test]
    fn los_memos_salen_en_orden_y_sin_formulas() {
        let con = base();
        let md = crate::word::markdown(&memos_en_bloques(&con, false).unwrap());
        assert!(md.contains("## Primero\n") && md.contains("código: Fuentes › Nietos · documento: Entrevista 1*") && md.contains("Y otra con \\*") && md.find("Primero") < md.find("Segundo"), "{md}");
        let c = memos_csv(&con, true).unwrap();
        let f = crate::formatos::filas_csv(&c);
        assert_eq!((f.len(), f[1][3].as_str(), f[1][5].as_str()), (3, "Fuentes › Nietos", "Una idea\n\nY otra con *"));
        assert!(!c.contains(",=1+1"), "{c}");
    }
}
