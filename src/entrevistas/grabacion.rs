//! La grabación de una entrevista: dónde se guarda, y pasarla a texto. Es un dato de los participantes: se queda en este equipo, con un
//! nombre que no dice de quién es, y se borra con la entrevista.
use super::voz::{self, bajar, bajar::Modelo, Hecho};
use super::{audio, tiempos};
use crate::codigos::propios;
use crate::estado::App;
use crate::tareas::{salvo_que, Tarea};
use crate::util::{ahora, no_existe, solo_dueno, Res};
use rusqlite::{params, Connection, OptionalExtension};
use serde::Serialize;
use serde_json::{json, Value};
use std::path::{Path, PathBuf};
use std::sync::Arc;

/// De uno en uno: dos modelos a la vez no caben en la memoria de un equipo normal.
static TURNO: tokio::sync::Semaphore = tokio::sync::Semaphore::const_new(1);
pub const TAREA: &str = "Pasar a texto la grabación de una entrevista";

pub fn carpeta(datos: &Path) -> PathBuf {
    datos.join("audios")
}

/// Un audio que está llegando o que aún no es de ninguna entrevista: si nadie se lo queda, se borra solo.
pub struct Provisional {
    pub ruta: PathBuf,
    nombre: String,
    suyo: bool,
}

impl Provisional {
    pub fn nuevo(datos: &Path, extension: &str) -> std::io::Result<Provisional> {
        let d = carpeta(datos);
        std::fs::create_dir_all(&d)?;
        solo_dueno(&d, 0o700);
        let nombre = format!("{}.{extension}", &crate::util::sha256(crate::util::unico().as_bytes())[..24]);
        let ruta = d.join(format!("parte-{nombre}"));
        std::fs::File::create(&ruta)?;
        solo_dueno(&ruta, 0o600);
        Ok(Provisional { ruta, nombre, suyo: true })
    }

    /// Pasa a ser de esa entrevista. Si ya tenía otro audio, dice cuál era para borrarlo.
    fn quedarse(mut self, con: &Connection, doc: i64, x: &Guardada) -> Res<Option<String>> {
        let antes = de(con, doc)?.map(|g| g.archivo).filter(|a| !a.is_empty());
        std::fs::rename(&self.ruta, self.ruta.with_file_name(&self.nombre))?;
        self.ruta.set_file_name(&self.nombre);
        con.execute(
            "INSERT INTO entrevista_audios(doc_id, archivo, tipo, duracion, modelo, dudas, creado) VALUES (?,?,?,?,?,?,?)
             ON CONFLICT(doc_id) DO UPDATE SET archivo=excluded.archivo, tipo=excluded.tipo, duracion=excluded.duracion",
            params![doc, self.nombre, audio::tipo(&audio::extension(&self.nombre)), x.duracion, x.modelo, json!(x.dudas).to_string(), ahora()],
        )?;
        self.suyo = false;
        Ok(antes)
    }
}

impl Drop for Provisional {
    fn drop(&mut self) {
        if self.suyo {
            let _ = std::fs::remove_file(&self.ruta);
        }
    }
}

/// Lo que se sabe de la grabación de una entrevista.
#[derive(Serialize, Default, Debug, PartialEq)]
pub struct Guardada {
    /// Vacío: se borró y queda el texto.
    #[serde(skip)]
    pub archivo: String,
    pub tipo: String,
    pub duracion: i64,
    /// Con qué se pasó a texto; vacío: lo escribió una persona.
    pub modelo: String,
    pub revisada: Option<i64>,
    pub quien: String,
    /// Los tramos en los que el modelo dudó, en milésimas.
    pub dudas: Vec<(i64, i64)>,
}

impl Guardada {
    pub fn por_revisar(&self) -> bool {
        !self.modelo.is_empty() && self.revisada.is_none()
    }
}

pub fn de(con: &Connection, doc: i64) -> rusqlite::Result<Option<Guardada>> {
    con.query_row("SELECT archivo, tipo, duracion, modelo, revisada, quien, dudas FROM entrevista_audios WHERE doc_id=?", [doc], |r| {
        Ok(Guardada { archivo: r.get(0)?, tipo: r.get(1)?, duracion: r.get(2)?, modelo: r.get(3)?, revisada: r.get(4)?, quien: r.get(5)?, dudas: serde_json::from_str(&r.get::<_, String>(6)?).unwrap_or_default() })
    })
    .optional()
}

/// Dónde está el archivo. El nombre sale de la base, y una base se puede traer de fuera: nunca sale de su carpeta.
pub fn ruta(datos: &Path, archivo: &str) -> Option<PathBuf> {
    let n = Path::new(archivo).file_name().filter(|n| *n == archivo)?;
    Some(carpeta(datos).join(n)).filter(|p| std::fs::symlink_metadata(p).is_ok_and(|m| m.is_file()))
}

pub fn borrar_archivo(datos: &Path, archivo: &str) -> std::io::Result<()> {
    ruta(datos, archivo).map_or(Ok(()), std::fs::remove_file)
}

/// Quita la grabación y deja el texto.
pub fn quitar(con: &Connection, datos: &Path, doc: i64) -> Res<()> {
    let g = de(con, doc)?.filter(|g| !g.archivo.is_empty()).ok_or_else(|| no_existe("Esta entrevista no tiene audio."))?;
    borrar_archivo(datos, &g.archivo)?;
    con.execute("UPDATE entrevista_audios SET archivo='', tipo='' WHERE doc_id=?", [doc])?;
    con.execute("DELETE FROM entrevista_audios WHERE doc_id=? AND modelo=''", [doc])?;
    Ok(())
}

pub fn revisada(con: &Connection, doc: i64, si: bool, quien: &str) -> Res<()> {
    let n = con.execute("UPDATE entrevista_audios SET revisada=?, quien=? WHERE doc_id=? AND modelo<>''", params![si.then(ahora), if si { quien } else { "" }, doc])?;
    if n == 0 { Err(no_existe("Esa entrevista no la transcribió un programa.")) } else { Ok(()) }
}

/// Las que nadie ha revisado todavía.
pub fn por_revisar(con: &Connection) -> rusqlite::Result<Vec<i64>> {
    con.prepare("SELECT doc_id FROM entrevista_audios WHERE modelo<>'' AND revisada IS NULL")?.query_map([], |r| r.get(0))?.collect()
}

/// Al arrancar: lo que quedó a medias porque el programa se cerró.
pub fn limpiar(datos: &Path) {
    for f in std::fs::read_dir(carpeta(datos)).into_iter().flatten().flatten().filter(|f| f.file_name().to_string_lossy().starts_with("parte-")) {
        let _ = std::fs::remove_file(f.path());
    }
}

/// Une una grabación a una entrevista que ya está: así se escucha al lado del texto.
pub async fn unir(app: &Arc<App>, doc: i64, p: Provisional) -> Res<()> {
    let r = p.ruta.clone();
    let m = tokio::task::spawn_blocking(move || audio::medir(&r, |_| true)).await.map_err(|_| crate::util::malo(ROTO))?.map_err(crate::util::malo)?;
    let antes = app.bd(move |c| {
        crate::biblioteca::obtener(c, doc).ok().filter(|d| d.propio).ok_or_else(|| no_existe("Elige una entrevista u otro dato tuyo."))?;
        p.quedarse(c, doc, &Guardada { duracion: m.ms, ..Default::default() })
    });
    if let Some(a) = antes.await? {
        borrar_archivo(&app.datos, &a)?;
    }
    Ok(())
}

pub struct Encargo {
    pub titulo: String,
    pub etiquetas: String,
    /// Vacío: que lo averigüe.
    pub idioma: String,
    pub modelo: Modelo,
}

const ROTO: &str = "Ese audio ha hecho fallar al programa que lo lee. Guárdalo antes como .m4a o .wav y prueba otra vez.";

/// Pasa la grabación a texto y la guarda como una entrevista por revisar. Si se para o falla, no queda nada, tampoco el audio.
pub async fn pasar(app: Arc<App>, t: Arc<Tarea>, p: Provisional, e: Encargo) {
    match entera(&app, &t, p, e).await {
        Ok(v) => {
            let n = v["quitadas"].as_u64().unwrap_or(0);
            t.terminar(v, if n > 0 { format!("Lista para revisar. Se quitaron {n} frases que el modelo repetía o se inventó en un silencio.") } else { "Lista para revisar.".into() });
        }
        Err(m) => t.fallar(m),
    }
}

async fn entera(app: &Arc<App>, t: &Arc<Tarea>, p: Provisional, e: Encargo) -> Result<Value, String> {
    let para = || t.cancelada();
    t.avanzar(0, 1, "Esperando a que acabe otra…");
    let _turno = salvo_que(&para, TURNO.acquire()).await.ok_or(voz::PARADA)?;
    t.avanzar(0, 1, "Abriendo el modelo de voz…");
    let (t2, ruta, idioma) = (t.clone(), p.ruta.clone(), e.idioma.clone());
    let modelo = bajar::carpeta(&app.datos).join(&e.modelo.id);
    let oido = tokio::task::spawn_blocking(move || {
        let minuto = super::subtitulos::minuto;
        let avanza = |va: i64, dura: i64| {
            t2.avanzar(va as usize, dura as usize, format!("Escuchando: {} de {}", minuto(va), minuto(dura)));
            true
        };
        voz::archivo(&ruta, &modelo, &idioma, avanza, &|| t2.cancelada())
    });
    let (h, dura) = oido.await.map_err(|_| ROTO)??;
    if h.frases.is_empty() {
        return Err("No se entendió ninguna palabra en esa grabación.".into());
    }
    let nombre = e.modelo.nombre.clone();
    let v = json!({"quitadas": h.quitadas, "dudas": h.dudas.len(), "rotos": h.rotos, "idioma": h.idioma, "silencio": h.silencio});
    let id = app.bd(move |c| guardar(c, p, &e, h, dura)).await.map_err(|e| e.1)?;
    crate::usos::anotar_con(app, TAREA, &nombre, "").await;
    app.invalidar_indice();
    app.hay_vectores_pendientes.notify_one();
    let mut v = v;
    v["id"] = json!(id);
    Ok(v)
}

fn guardar(con: &mut Connection, p: Provisional, e: &Encargo, h: Hecho, duracion: i64) -> Res<i64> {
    let tx = con.transaction()?;
    let t = tiempos::componer(&h.frases);
    let id = propios::guardar_con_tiempos(&tx, (&e.titulo, &t.texto, &e.etiquetas), &[], &t)?;
    let ruta = p.ruta.with_file_name(&p.nombre);
    p.quedarse(&tx, id, &Guardada { duracion, modelo: e.modelo.nombre.clone(), dudas: h.dudas, ..Default::default() })?;
    if let Err(e) = tx.commit() {
        let _ = std::fs::remove_file(ruta);
        return Err(e.into());
    }
    Ok(id)
}

#[cfg(test)]
#[path = "grabacion_pruebas.rs"]
mod pruebas;
