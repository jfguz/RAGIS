//! Las tablas de las entrevistas con tiempos. Se puede pasar las veces que haga falta.
use rusqlite::Connection;

pub fn preparar(con: &Connection) -> rusqlite::Result<()> {
    con.execute_batch(
        "CREATE TABLE IF NOT EXISTS entrevista_tiempos(      -- cuándo se dice cada frase; quién la dice está escrito en el propio texto
    doc_id INTEGER NOT NULL REFERENCES documentos(id) ON DELETE CASCADE,
    desde INTEGER NOT NULL, hasta INTEGER NOT NULL,          -- en el texto de la entrevista, en caracteres
    inicio INTEGER NOT NULL, fin INTEGER NOT NULL,           -- en milésimas de segundo
    voz INTEGER NOT NULL DEFAULT 0);                         -- su renglón empieza por quién habla: «Ana: …»
CREATE INDEX IF NOT EXISTS entrevista_tiempos_doc ON entrevista_tiempos(doc_id, desde);
CREATE TABLE IF NOT EXISTS entrevista_audios(
    doc_id INTEGER PRIMARY KEY REFERENCES documentos(id) ON DELETE CASCADE,
    archivo TEXT NOT NULL,                                   -- en datos/audios/; vacío: se borró y queda el texto
    tipo TEXT NOT NULL DEFAULT '', duracion INTEGER NOT NULL DEFAULT 0,
    modelo TEXT NOT NULL DEFAULT '',                         -- con qué se pasó a texto; vacío: lo escribió una persona
    dudas TEXT NOT NULL DEFAULT '[]',                        -- dónde no estaba seguro: [[desde, hasta]] en milésimas
    revisada INTEGER, quien TEXT NOT NULL DEFAULT '',        -- cuándo se dio por revisada, y quién
    creado INTEGER NOT NULL);",
    )
}
