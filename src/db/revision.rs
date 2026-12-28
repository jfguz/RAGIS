//! Lo que se añadió a la 16 para revisar entre dos y valorar resultado a resultado. Se comprueba en cada arranque.
use rusqlite::Connection;

const TABLAS: &str = "
CREATE TABLE IF NOT EXISTS celdas_segundas(         -- lo que extrae otra persona. revisor '': lo que decía la primera al compararse; '=': lo acordado
    matriz_id INTEGER NOT NULL REFERENCES matrices(id) ON DELETE CASCADE, doc_id INTEGER NOT NULL REFERENCES documentos(id) ON DELETE CASCADE,
    columna TEXT NOT NULL, revisor TEXT NOT NULL, valor TEXT NOT NULL, cita TEXT NOT NULL DEFAULT '', pagina INTEGER, fecha INTEGER NOT NULL,
    como TEXT NOT NULL DEFAULT '',                  -- «vista»: ya se comparó; en '=', quién lo resolvió; en '', el estado de la celda
    quien TEXT NOT NULL DEFAULT '', razon TEXT NOT NULL DEFAULT '', PRIMARY KEY(matriz_id, doc_id, columna, revisor));
CREATE TABLE IF NOT EXISTS matriz_extractores(      -- quién hace de segunda persona, y cuántas celdas de otras había ya cuando empezó
    matriz_id INTEGER NOT NULL REFERENCES matrices(id) ON DELETE CASCADE, revisor TEXT NOT NULL, desde INTEGER NOT NULL, habia INTEGER NOT NULL DEFAULT 0,
    a_ciegas INTEGER NOT NULL DEFAULT 0,            -- en un servidor de equipos: 1 mientras no se le enseñe lo de las demás; 0, lo dejó
    PRIMARY KEY(matriz_id, revisor));
";

pub(super) fn ampliar(con: &Connection) -> rusqlite::Result<()> {
    crate::migrar::anadir(con, "celdas", &[("quien", "TEXT NOT NULL DEFAULT ''")])?;
    crate::migrar::anadir(con, "revisiones", &[("fuera_antes", "TEXT NOT NULL DEFAULT '{}'")])?; // JSON: registros quitados antes de traerlos a RAGIS
    con.execute_batch(TABLAS)
}
