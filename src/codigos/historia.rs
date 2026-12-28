//! La historia del libro de códigos, para el rastro de auditoría: qué códigos se crearon, cambiaron, unieron, dividieron o borraron,
//! cuándo, quién y por qué. Aquí están esas operaciones; las de `codigos` no dejan rastro.
use super::Ficha;
use crate::util::{ahora, malo, no_existe, Res};
use rusqlite::{params, Connection};
use serde_json::{json, Value};

pub const TABLA: &str = "
CREATE TABLE IF NOT EXISTS codigos_historia(        -- sin borrar en cascada: también cuenta lo de los que ya no están
    id INTEGER PRIMARY KEY AUTOINCREMENT, fecha INTEGER NOT NULL, persona TEXT NOT NULL DEFAULT '',
    codigo_id INTEGER NOT NULL, codigo TEXT NOT NULL, -- con su ruta de entonces: «Pérdidas › Viudez»
    que TEXT NOT NULL,                              -- creado | nombre | definicion | sitio | unido | dividido | borrado
    antes TEXT NOT NULL DEFAULT '', despues TEXT NOT NULL DEFAULT '', recortes INTEGER NOT NULL DEFAULT 0, porque TEXT NOT NULL DEFAULT '');
";

/// Quién lo hace (vacío en el modo personal) y por qué, si lo dice.
#[derive(Default, Clone)]
pub struct Quien {
    pub persona: String,
    pub porque: String,
}

fn ruta(con: &Connection, id: i64) -> Res<String> {
    super::rutas(&super::codigos(con)?).remove(&id).ok_or_else(|| no_existe("No existe ese código."))
}

fn definicion(con: &Connection, id: i64) -> rusqlite::Result<(String, i64)> {
    con.query_row("SELECT descripcion, (SELECT count(*) FROM recorte_codigos WHERE codigo_id=c.id) FROM codigos c WHERE id=?", [id], |r| Ok((r.get(0)?, r.get(1)?)))
}

#[allow(clippy::too_many_arguments)]
fn anotar(con: &Connection, q: &Quien, id: i64, codigo: &str, que: &str, antes: &str, despues: &str, recortes: i64) -> Res<()> {
    let porque: String = q.porque.trim().chars().take(1000).collect();
    con.execute("INSERT INTO codigos_historia(fecha, persona, codigo_id, codigo, que, antes, despues, recortes, porque) VALUES (?,?,?,?,?,?,?,?,?)", params![ahora(), q.persona, id, codigo, que, antes, despues, recortes, porque])?;
    Ok(())
}

pub fn guardar(con: &mut Connection, id: Option<i64>, f: &Ficha, q: &Quien) -> Res<i64> {
    let tx = con.transaction()?;
    let n = guardar_en(&tx, id, f, q)?;
    tx.commit()?;
    Ok(n)
}

/// Lo mismo, dentro de algo más grande que se guarda entero o no se guarda.
pub(super) fn guardar_en(tx: &Connection, id: Option<i64>, f: &Ficha, q: &Quien) -> Res<i64> {
    let antes = id.map(|i| Ok::<_, crate::util::Fallo>((ruta(tx, i)?, definicion(tx, i)?.0))).transpose()?;
    let n = super::guardar(tx, id, f)?;
    let (ahora, dice) = (ruta(tx, n)?, definicion(tx, n)?.0);
    match antes {
        None => anotar(tx, q, n, &ahora, "creado", "", &dice, 0)?,
        Some((era, decia)) => {
            let partes = |r: &str| r.rsplit_once(" › ").map_or((String::new(), r.to_string()), |(p, n)| (p.to_string(), n.to_string()));
            let ((padre_a, nombre_a), (padre_b, nombre_b)) = (partes(&era), partes(&ahora));
            for (que, a, b) in [("nombre", nombre_a, nombre_b), ("sitio", padre_a, padre_b), ("definicion", decia, dice)] {
                if a != b {
                    anotar(tx, q, n, &ahora, que, &a, &b, 0)?;
                }
            }
        }
    }
    Ok(n)
}

pub fn borrar(con: &mut Connection, id: i64, q: &Quien) -> Res<()> {
    let tx = con.transaction()?;
    let (era, (decia, n)) = (ruta(&tx, id)?, definicion(&tx, id)?);
    super::borrar(&tx, id)?;
    super::segunda::al_cambiar(&tx, id, None)?;
    anotar(&tx, q, id, &era, "borrado", &decia, "", n)?;
    Ok(tx.commit()?)
}

pub fn unir(con: &mut Connection, de: i64, a: i64, q: &Quien) -> Res<()> {
    let (era, (decia, n), con_cual) = (ruta(con, de)?, definicion(con, de)?, ruta(con, a)?);
    super::unir(con, de, a)?;
    anotar(con, q, de, &era, "unido", &decia, &con_cual, n)
}

/// Saca de un código otro nuevo, al lado, con los recortes que se elijan.
pub fn dividir(con: &mut Connection, id: i64, f: &Ficha, recortes: &[i64], q: &Quien) -> Res<i64> {
    let era = ruta(con, id)?;
    let tx = con.transaction()?;
    let (padre, color): (Option<i64>, String) = tx.query_row("SELECT padre_id, color FROM codigos WHERE id=?", [id], |r| Ok((r.get(0)?, r.get(1)?)))?;
    let n = super::guardar(&tx, None, &Ficha { nombre: f.nombre.clone(), descripcion: f.descripcion.clone(), color, padre_id: padre })?;
    let mut pasan = 0;
    for r in recortes {
        // si ya llevara los dos, no hay nada que mover
        pasan += tx.execute("UPDATE OR IGNORE recorte_codigos SET codigo_id=? WHERE codigo_id=? AND recorte_id=?", [n, id, *r])? as i64;
    }
    if pasan == 0 {
        return Err(malo("Elige qué recortes pasan al código nuevo."));
    }
    anotar(&tx, q, id, &era, "dividido", "", &ruta(&tx, n)?, pasan)?;
    tx.commit()?;
    Ok(n)
}

/// De lo último a lo primero. De los códigos de antes de que hubiera historia se sabe cuándo se crearon.
pub fn listar(con: &Connection) -> rusqlite::Result<Vec<Value>> {
    con.prepare(
        "SELECT fecha, persona, codigo_id, codigo, que, antes, despues, recortes, porque, id FROM codigos_historia
         UNION ALL SELECT creado, '', c.id, c.nombre, 'creado', '', '', 0, '', 0 FROM codigos c
           WHERE NOT EXISTS(SELECT 1 FROM codigos_historia h WHERE (h.codigo_id=c.id AND h.que='creado') OR (h.que='dividido' AND h.fecha=c.creado AND (h.despues=c.nombre OR h.despues LIKE '% › ' || c.nombre)))
         ORDER BY 1 DESC, 10 DESC, 3 DESC",
    )?
    .query_map([], |r| {
        Ok(json!({"fecha": r.get::<_, i64>(0)?, "persona": r.get::<_, String>(1)?, "codigo_id": r.get::<_, i64>(2)?, "codigo": r.get::<_, String>(3)?, "que": r.get::<_, String>(4)?,
            "antes": r.get::<_, String>(5)?, "despues": r.get::<_, String>(6)?, "recortes": r.get::<_, i64>(7)?, "porque": r.get::<_, String>(8)?}))
    })?
    .collect()
}
