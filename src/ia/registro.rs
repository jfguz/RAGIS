//! El libro de la IA: cada llamada, con su modelo, sus parámetros, lo que recibió y lo que respondió. Escribe un solo hilo,
//! para que nadie espere. Los textos se guardan una vez, comprimidos: muchas llamadas comparten las mismas instrucciones.
use crate::util::sha256;
use rusqlite::{params, Connection, OptionalExtension};
use serde_json::{json, Value};
use std::io::{Read, Write};
use std::sync::mpsc::{channel, Sender};

#[derive(Clone, Debug, Default)]
pub struct Llamada {
    pub fecha: i64,
    pub tarea: String,
    pub proveedor: String,
    pub modelo: String,
    /// Huella del modelo instalado, o el nombre exacto que devolvió el servicio.
    pub version: String,
    pub externo: bool,
    pub parametros: String,
    pub sistema: String,
    pub entrada: String,
    pub salida: String,
    pub tokens_entrada: u64,
    pub tokens_salida: u64,
    pub segundos: f64,
    pub error: String,
    /// Guardar la huella de cada texto, pero no el texto.
    pub sin_textos: bool,
}

enum Orden {
    Anotar(Box<Llamada>),
    /// Contesta cuando ya está escrito todo lo anterior.
    AlDia(Sender<()>),
}

#[derive(Clone)]
pub struct Libro(Sender<Orden>);

impl Libro {
    pub fn abrir(ruta: std::path::PathBuf, paso: std::sync::Arc<crate::paso::Paso>) -> Libro {
        let (tx, rx) = channel::<Orden>();
        let _ = std::thread::Builder::new().name("registro-ia".into()).spawn(move || {
            let mut con = None;
            for o in rx {
                match o {
                    Orden::Anotar(l) => {
                        let _dentro = paso.entrar();
                        if con.is_none() {
                            con = crate::db::abrir(&ruta).ok();
                        }
                        if let Some(Err(e)) = con.as_ref().map(|c| escribir(c, &l)) {
                            crate::util::log("AVISO", &format!("No se pudo anotar una llamada a la IA: {e}"));
                        }
                    }
                    Orden::AlDia(tx) => drop(tx.send(())),
                }
            }
        });
        Libro(tx)
    }

    pub fn anotar(&self, l: Llamada) {
        let _ = self.0.send(Orden::Anotar(Box::new(l)));
    }

    /// Espera a que esté escrito todo lo anotado hasta ahora (bloquea: fuera de los hilos asíncronos).
    pub fn al_dia(&self) {
        let (tx, rx) = channel();
        if self.0.send(Orden::AlDia(tx)).is_ok() {
            let _ = rx.recv_timeout(std::time::Duration::from_secs(20));
        }
    }
}

fn guardar_texto(con: &Connection, t: &str, solo_huella: bool) -> rusqlite::Result<String> {
    if t.is_empty() {
        return Ok(String::new());
    }
    let h = sha256(t.as_bytes());
    if solo_huella {
        return Ok(h);
    }
    let mut c = flate2::write::ZlibEncoder::new(Vec::new(), flate2::Compression::default());
    let _ = c.write_all(t.as_bytes());
    con.prepare_cached("INSERT OR IGNORE INTO ia_textos(huella, datos) VALUES (?,?)")?.execute(params![h, c.finish().unwrap_or_default()])?;
    Ok(h)
}

/// El texto que corresponde a una huella. `None` si se borró o nunca se guardó.
pub fn texto(con: &Connection, huella: &str) -> rusqlite::Result<Option<String>> {
    let d: Option<Vec<u8>> = con.prepare_cached("SELECT datos FROM ia_textos WHERE huella=?")?.query_row([huella], |r| r.get(0)).optional()?;
    Ok(d.and_then(|d| {
        let mut t = String::new();
        flate2::read::ZlibDecoder::new(d.as_slice()).read_to_string(&mut t).ok().map(|_| t)
    }))
}

pub fn escribir(con: &Connection, l: &Llamada) -> rusqlite::Result<()> {
    let tx = con.unchecked_transaction()?;
    let (s, e, r) = (guardar_texto(&tx, &l.sistema, false)?, guardar_texto(&tx, &l.entrada, l.sin_textos)?, guardar_texto(&tx, &l.salida, l.sin_textos)?);
    tx.prepare_cached(
        "INSERT INTO ia_llamadas(fecha, tarea, proveedor, modelo, version, externo, parametros, sistema, entrada, salida, tokens_entrada, tokens_salida, segundos, error)
         VALUES (?,?,?,?,?,?,?,?,?,?,?,?,?,?)",
    )?
    .execute(params![l.fecha, l.tarea, l.proveedor, l.modelo, l.version, l.externo, l.parametros, s, e, r, l.tokens_entrada as i64, l.tokens_salida as i64, l.segundos, l.error])?;
    tx.commit()
}

// ------------------------------------------------------------------ leerlo

pub const COLUMNAS: &str = "id, fecha, tarea, proveedor, modelo, version, externo, parametros, tokens_entrada, tokens_salida, segundos, error, sistema, entrada, salida";

pub fn fila(r: &rusqlite::Row) -> rusqlite::Result<Value> {
    Ok(json!({"id": r.get::<_, i64>(0)?, "fecha": r.get::<_, i64>(1)?, "tarea": r.get::<_, String>(2)?, "proveedor": super::proveedores::nombre(&r.get::<_, String>(3)?), "modelo": r.get::<_, String>(4)?, "version": r.get::<_, String>(5)?,
              "externo": r.get::<_, bool>(6)?, "parametros": serde_json::from_str::<Value>(&r.get::<_, String>(7)?).unwrap_or_default(), "tokens_entrada": r.get::<_, i64>(8)?, "tokens_salida": r.get::<_, i64>(9)?,
              "segundos": r.get::<_, f64>(10)?, "error": r.get::<_, String>(11)?, "sistema": r.get::<_, String>(12)?, "entrada": r.get::<_, String>(13)?, "salida": r.get::<_, String>(14)?}))
}

/// Pone los textos en lugar de sus huellas; las huellas quedan aparte.
pub fn con_textos(c: &Connection, mut v: Value) -> rusqlite::Result<Value> {
    for k in ["sistema", "entrada", "salida"] {
        let h = v[k].as_str().unwrap_or("").to_string();
        v[format!("huella_{k}")] = json!(h);
        v[k] = json!(texto(c, &h)?);
    }
    Ok(v)
}

/// Todas, en orden. Con `textos`, lo que se envió y lo que volvió; sin ellos, sus huellas.
pub fn todas(c: &Connection, textos: bool) -> rusqlite::Result<Vec<Value>> {
    let v: Vec<Value> = c.prepare(&format!("SELECT {COLUMNAS} FROM ia_llamadas ORDER BY id"))?.query_map([], fila)?.collect::<Result<_, _>>()?;
    if textos { v.into_iter().map(|x| con_textos(c, x)).collect() } else { Ok(v) }
}

pub fn en_csv(c: &Connection, textos: bool) -> rusqlite::Result<String> {
    let col: Vec<&str> = COLUMNAS.split(", ").collect();
    let linea = |v: Vec<String>| crate::formatos::csv(&v) + "\n";
    let mut s = linea(col.iter().map(|k| if *k == "fecha" { "fecha_utc".into() } else { k.to_string() }).collect());
    for x in todas(c, textos)? {
        s += &linea(col.iter().map(|k| match (*k, &x[*k]) {
            ("fecha", n) => crate::util::fecha_hora(n.as_i64().unwrap_or(0)),
            (_, Value::String(t)) => t.clone(),
            (_, Value::Null) => String::new(),
            (_, n) => n.to_string(),
        }).collect());
    }
    Ok(s)
}

#[cfg(test)]
mod pruebas {
    use super::*;

    #[test]
    fn guarda_cada_texto_una_vez() {
        let con = crate::db::de_prueba("registro-ia");
        let l = Llamada { fecha: 1, tarea: "T".into(), modelo: "m".into(), sistema: "Eres un asistente. ".repeat(40), entrada: "¿Qué dice Frankl?".into(), salida: "Que el sentido…".into(), ..Default::default() };
        escribir(&con, &l).unwrap();
        escribir(&con, &Llamada { entrada: "Otra".into(), ..l.clone() }).unwrap();
        let n: i64 = con.query_row("SELECT count(*) FROM ia_textos", [], |r| r.get(0)).unwrap();
        assert_eq!(n, 4); // instrucciones, dos preguntas y una respuesta
        let (s, tam): (String, i64) = con.query_row("SELECT sistema, length(datos) FROM ia_llamadas JOIN ia_textos ON huella=sistema LIMIT 1", [], |r| Ok((r.get(0)?, r.get(1)?))).unwrap();
        assert_eq!(texto(&con, &s).unwrap().unwrap(), l.sistema);
        assert!(tam < 100, "{tam}");
        assert!(texto(&con, "nada").unwrap().is_none());
        // con datos de personas queda la huella, no el texto
        escribir(&con, &Llamada { entrada: "Entrevista a Ana".into(), sin_textos: true, ..l }).unwrap();
        let h: String = con.query_row("SELECT entrada FROM ia_llamadas ORDER BY id DESC LIMIT 1", [], |r| r.get(0)).unwrap();
        assert!(h == sha256("Entrevista a Ana".as_bytes()) && texto(&con, &h).unwrap().is_none());
    }
}
