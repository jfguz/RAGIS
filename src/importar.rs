//! Importación: del archivo al documento con pasajes, páginas y metadatos.
//! Pasos: leer el archivo (`extraer`), guardar una copia propia del original en `datos/originales`, trocear y guardar, y
//! completar título, autores, año y revista con el DOI (Crossref, DataCite u OpenAlex), comprobando que el título del
//! registro aparece de verdad en las primeras páginas: un DOI citado no puede dar los datos de otro artículo.
use crate::biblioteca::{self, Resultado as Importado};
use crate::estado::App;
use crate::extraer::{self, Leido};
use crate::formatos::Referencia;
use crate::literatura::{self, fusion, verificar};
use crate::util::{al_escribir, log, sha256, Fallo, Res};
use rusqlite::{params, Connection, OptionalExtension};
use serde_json::{json, Value};
use std::path::{Path, PathBuf};
use std::sync::Arc;

/// Nombre de archivo seguro, de 160 bytes como mucho, que conserva la extensión.
pub fn limpiar_nombre(n: &str) -> String {
    let base = n.rsplit(['/', '\\']).next().unwrap_or(n);
    let limpio: String = base.chars().filter(|c| !c.is_control() && !"<>:\"|?*".contains(*c)).collect();
    let limpio = limpio.trim().trim_start_matches('.').to_string();
    if limpio.is_empty() {
        return "archivo".into();
    }
    const MAX: usize = 160;
    if limpio.len() <= MAX {
        return limpio;
    }
    let (nombre, ext) = match limpio.rsplit_once('.') {
        Some((a, e)) if e.len() <= 10 && !a.is_empty() => (a, format!(".{e}")),
        _ => (limpio.as_str(), String::new()),
    };
    let mut corte = MAX - ext.len();
    while !nombre.is_char_boundary(corte) {
        corte -= 1;
    }
    format!("{}{ext}", nombre[..corte].trim_end())
}

pub fn ruta_original(datos: &Path, nombre: &str, bytes: &[u8]) -> PathBuf {
    datos.join("originales").join(format!("{}-{}", &sha256(bytes)[..12], limpiar_nombre(nombre)))
}

/// Guarda la copia propia del original (si ya está, no la repite).
pub fn guardar_original(datos: &Path, nombre: &str, bytes: &[u8]) -> Result<PathBuf, String> {
    let destino = ruta_original(datos, nombre, bytes);
    if !destino.is_file() {
        // nombre propio: dos subidas a la vez del mismo archivo no escriben en el mismo sitio
        let tmp = destino.with_extension(format!("{}.parcial", crate::util::unico()));
        std::fs::write(&tmp, bytes).and_then(|_| std::fs::rename(&tmp, &destino)).map_err(|e| {
            let _ = std::fs::remove_file(&tmp); // lo escrito a medias ocuparía el poco sitio que quede
            al_escribir("No se pudo guardar el original", &e)
        })?;
    }
    Ok(destino)
}

/// Guarda el original y después el documento. En ese orden: si algo se corta en medio sobra un archivo; al revés, la
/// biblioteca prometía un PDF que no estaba, y volver a subirlo solo decía «repetido».
fn con_original(app: &App, nombre: &str, bytes: &[u8], guardar: impl FnOnce(&mut Connection, &str) -> Res<Importado>) -> Result<Importado, String> {
    let mut con = app.conexion().map_err(|e| Fallo::from(e).1)?;
    let destino = guardar_original(&app.datos, nombre, bytes)?;
    let r = guardar(&mut con, &destino.to_string_lossy());
    if matches!(r, Ok(Importado::Nuevo { .. } | Importado::Completado { .. })) {
        // otra subida del mismo archivo pudo creer que sobraba
        guardar_original(&app.datos, nombre, bytes)?;
    } else {
        quitar_si_sobra(&mut con, &destino);
    }
    r.map_err(|e| e.1)
}

/// El original de algo que al final no entró. Con el turno de escribir cogido: nadie lo apunta mientras se mira.
fn quitar_si_sobra(con: &mut Connection, destino: &Path) {
    let ruta = destino.to_string_lossy().into_owned();
    let corta = crate::db::apuntar(con, &ruta);
    let Ok(tx) = con.transaction() else { return };
    if let Ok(false) = tx.query_row("SELECT EXISTS(SELECT 1 FROM documentos WHERE archivo IN (?,?))", [&ruta, &corta], |r| r.get::<_, bool>(0)) {
        let _ = std::fs::remove_file(destino);
    }
}

/// El documento que ya tiene este mismo texto, con su original puesto si se había perdido (y si hubo que ponerlo).
fn ya_esta(app: &App, nombre: &str, bytes: &[u8], leido: &Leido) -> Result<Option<(Importado, bool)>, String> {
    let con = app.conexion().map_err(|e| Fallo::from(e).1)?;
    let hash = biblioteca::huella_de(&con, &leido.texto).map_err(|e| Fallo::from(e).1)?;
    let d = con.query_row("SELECT id, titulo, original(archivo) FROM documentos WHERE hash=?", [&hash], |r| Ok((r.get(0)?, r.get(1)?, r.get::<_, String>(2)?))).optional();
    let Some((id, titulo, original)) = d.map_err(|e| Fallo::from(e).1)? else { return Ok(None) };
    let falta = !Path::new(&original).is_file();
    if falta {
        let destino = guardar_original(&app.datos, nombre, bytes)?;
        con.execute("UPDATE documentos SET archivo=? WHERE id=?", params![crate::db::apuntar(&con, &destino.to_string_lossy()), id]).map_err(|e| Fallo::from(e).1)?;
    }
    Ok(Some((Importado::Repetido { id, titulo }, falta)))
}

/// Convierte y guarda un archivo con su copia propia, y completa sus metadatos.
pub async fn archivo(app: &Arc<App>, nombre: &str, bytes: Vec<u8>, origen: &str) -> Value {
    let (app2, n, o) = (app.clone(), nombre.to_string(), origen.to_string());
    let r = tokio::task::spawn_blocking(move || -> Result<(Importado, bool, Leido), String> {
        if bytes.get(..400).or(Some(&bytes)).is_some_and(|b| crate::formatos::es_markdown(&String::from_utf8_lossy(b))) {
            return Err("Son tus notas y subrayados, sacados de RAGIS: tráelos con «Añadir» → «Referencias».".into());
        }
        let leido = extraer::leer(&n, &bytes)?;
        if let Some((r, repuesto)) = ya_esta(&app2, &n, &bytes, &leido)? {
            return Ok((r, repuesto, leido));
        }
        let r = con_original(&app2, &n, &bytes, |c, destino| {
            let r = biblioteca::guardar_leido(c, destino, &leido, &o)?;
            if let Importado::Nuevo { id, .. } = r {
                // completar sus datos tarda lo que tarden las bases: si se corta ahí, que se vea que falta
                c.execute("UPDATE documentos SET meta_estado='pendiente' WHERE id=?", [id])?;
            }
            Ok(r)
        });
        match r {
            Ok(r) => Ok((r, false, leido)),
            // otra subida del mismo archivo llegó antes
            Err(e) => ya_esta(&app2, &n, &bytes, &leido)?.map(|(r, repuesto)| (r, repuesto, leido)).ok_or(e),
        }
    })
    .await;
    match r {
        Ok(Ok((res, repuesto, leido))) => {
            let mut v = serde_json::to_value(&res).unwrap_or_default();
            if let Importado::Nuevo { id, .. } = res {
                let m = completar_metadatos(app, id, &leido).await;
                v["metadatos"] = json!(m.estado);
                if let Some(t) = m.titulo {
                    v["titulo"] = json!(t);
                }
            }
            if repuesto {
                v["aviso"] = json!("Ya estaba, pero le faltaba el archivo original: ahora lo tiene.");
            } else if !leido.aviso.is_empty() {
                v["aviso"] = json!(leido.aviso);
            }
            v["archivo"] = json!(nombre);
            v
        }
        Ok(Err(e)) => json!({"estado": "error", "archivo": nombre, "error": e}),
        Err(e) => json!({"estado": "error", "archivo": nombre, "error": format!("Fallo interno al convertir: {e}")}),
    }
}

/// Añade el archivo de una referencia que ya está en la biblioteca: pasa a tener texto y conserva sus metadatos.
pub async fn adjuntar(app: &Arc<App>, id: i64, nombre: &str, bytes: Vec<u8>) -> Result<Value, String> {
    let (app2, n) = (app.clone(), nombre.to_string());
    let r = tokio::task::spawn_blocking(move || -> Result<Value, String> {
        let leido = extraer::leer(&n, &bytes)?;
        let r = con_original(&app2, &n, &bytes, |c, destino| biblioteca::completar_texto(c, id, destino, &leido))?;
        Ok(serde_json::to_value(r).unwrap_or_default())
    })
    .await
    .map_err(|e| e.to_string())??;
    app.invalidar_indice();
    app.hay_vectores_pendientes.notify_one();
    Ok(r)
}

// ---------------------------------------------------------------- metadatos

pub struct Meta {
    /// completo | revisar | pendiente | propio
    pub estado: &'static str,
    pub titulo: Option<String>,
}

/// ¿Aparece el título en el texto, seguido? Parte de sus grupos de tres palabras consecutivas que están en las primeras
/// páginas. Con palabras sueltas no basta: un artículo sobre el mismo tema las contiene casi todas.
pub fn titulo_en_texto(titulo: &str, inicio: &str) -> f64 {
    let llano: String = fusion::norm_titulo(inicio).replace(' ', "");
    let t = fusion::norm_titulo(titulo);
    let palabras: Vec<&str> = t.split_whitespace().collect();
    if palabras.is_empty() {
        return 0.0;
    }
    let grupos: Vec<String> = palabras.windows(3.min(palabras.len())).map(|g| g.concat()).collect();
    grupos.iter().filter(|g| llano.contains(g.as_str())).count() as f64 / grupos.len() as f64
}

fn corresponde(oficial: &Referencia, leido: &Leido) -> bool {
    if !leido.titulo.is_empty() && fusion::similitud(&oficial.titulo, &leido.titulo) >= 0.6 {
        return true;
    }
    let n = fusion::norm_titulo(&oficial.titulo).split_whitespace().count();
    // un título corto («Editorial») está en cualquier texto: se exige también el primer apellido
    let apellido = fusion::norm_titulo(oficial.autores.split([';', ',']).next().unwrap_or(""));
    let autor = !apellido.is_empty() && fusion::norm_titulo(&leido.inicio).contains(&apellido);
    titulo_en_texto(&oficial.titulo, &leido.inicio) >= 0.7 && (n >= 6 || autor)
}

/// Completa los datos bibliográficos de un documento recién importado.
pub async fn completar_metadatos(app: &Arc<App>, id: i64, leido: &Leido) -> Meta {
    let Ok(d) = app.bd(move |c| biblioteca::obtener(c, id)).await else { return Meta { estado: "revisar", titulo: None } };
    // con DOI en la cabecera de la página se comprueba igual: puede traer mejores datos. Lo leído en la primera página no cuenta
    if !d.autores.is_empty() && d.autores != leido.firma.0 && d.anio.is_some() && leido.ficha.doi.is_empty() {
        let _ = app.bd(move |c| Ok(c.execute("UPDATE documentos SET meta_estado='propio' WHERE id=?", [id])?)).await;
        return Meta { estado: "propio", titulo: None }; // ya los traía el archivo (cabecera YAML)
    }
    if app.fuentes.sin_red() {
        proponer_firma(app, id, leido).await;
        let _ = app.bd(move |c| Ok(c.execute("UPDATE documentos SET meta_estado='pendiente' WHERE id=?", [id])?)).await;
        return Meta { estado: "pendiente", titulo: None };
    }
    let (f, cred) = (&app.fuentes, app.cred());
    let mut dois = verificar::extraer_dois(&leido.inicio);
    if !d.doi.is_empty() && !dois.contains(&d.doi) {
        dois.insert(0, d.doi.clone());
    }
    let mut hallada: Option<Referencia> = None;
    let mut sin_respuesta = false;
    for doi in dois.iter().take(5) {
        match literatura::por_doi(f, &cred, doi).await {
            Ok(r) if corresponde(&r, leido) => {
                hallada = Some(r);
                break;
            }
            Ok(_) => {}
            Err(_) => sin_respuesta = true,
        }
    }
    if hallada.is_none() && leido.titulo.split_whitespace().count() >= 4 {
        hallada = buscar_por_titulo(app, leido).await;
    }
    // un libro sin DOI: por el ISBN que lleva escrito
    if hallada.is_none() && d.otro_id.starts_with("isbn:") {
        if let Some(i) = literatura::ficha::identificador(&crate::identificar::ids("", &d.otro_id)) {
            hallada = literatura::ficha::obtener(f, &cred, &i).await.ok().map(|x| x.referencia).filter(|r| corresponde(r, leido));
        }
    }
    match hallada {
        Some(r) => {
            let titulo = r.titulo.clone();
            match app.bd(move |c| aplicar(c, id, &r)).await {
                Ok(()) => Meta { estado: "completo", titulo: Some(titulo) },
                Err(e) => {
                    log("AVISO", &format!("Metadatos del documento {id}: {}", e.1));
                    marcar(app, id, "revisar", false).await;
                    Meta { estado: "revisar", titulo: None }
                }
            }
        }
        None => {
            // un DOI que existe pero es de otra obra no se queda en el documento
            let ajeno = !sin_respuesta && !d.doi.is_empty();
            proponer_firma(app, id, leido).await;
            marcar(app, id, if sin_respuesta { "pendiente" } else { "revisar" }, ajeno).await;
            Meta { estado: if sin_respuesta { "pendiente" } else { "revisar" }, titulo: None }
        }
    }
}

/// Ninguna base la conoce: mejor lo que dice su primera página, por comprobar, que «Sin autor (s. f.)».
async fn proponer_firma(app: &Arc<App>, id: i64, leido: &Leido) {
    let (a, anio) = leido.firma.clone();
    if !a.is_empty() || anio.is_some() {
        let _ = app.bd(move |c| Ok(c.execute("UPDATE documentos SET autores=CASE WHEN autores='' THEN ? ELSE autores END, anio=coalesce(anio, ?) WHERE id=?", params![a, anio, id])?)).await;
    }
}

async fn marcar(app: &Arc<App>, id: i64, estado: &'static str, quitar_doi: bool) {
    let _ = app
        .bd(move |c| {
            c.execute("UPDATE documentos SET meta_estado=?, doi=CASE WHEN ? THEN '' ELSE doi END WHERE id=?", params![estado, quitar_doi, id])?;
            Ok(())
        })
        .await;
}

/// Sin DOI en el texto: Crossref por el título de la maquetación, solo si coincide de verdad.
async fn buscar_por_titulo(app: &Arc<App>, leido: &Leido) -> Option<Referencia> {
    use literatura::{crossref, http::Pet, Fuente};
    let f = &app.fuentes;
    let pet = Pet::nueva(Fuente::Crossref, format!("{}/works", f.urls.crossref))
        .param("query.bibliographic", leido.titulo.chars().take(300).collect::<String>())
        .param("rows", "4")
        .param("select", crossref::SELECCION)
        .secreto("mailto", &app.cred().correo)
        .vigencia(7 * 86_400);
    let v = f.pedir(&pet).await.ok()?.json().ok()?;
    let (_, obras) = crossref::convertir(&v, true, 0);
    let inicio = fusion::norm_titulo(&leido.inicio);
    obras.into_iter().map(|o| o.referencia).find(|r| {
        let ap = fusion::norm_titulo(r.autores.split([';', ',']).next().unwrap_or(""));
        fusion::similitud(&r.titulo, &leido.titulo) >= 0.85 && (ap.is_empty() || inicio.contains(&ap))
    })
}

/// Guarda los datos oficiales. Si otra ficha sin texto tiene ese DOI, se unen (se conservan sus notas y etiquetas).
pub fn aplicar(con: &mut Connection, id: i64, r: &Referencia) -> Res<()> {
    let doi = crate::texto::limpiar_doi(&r.doi);
    let tx = con.transaction()?;
    if !doi.is_empty() {
        let otro: Option<(i64, String)> =
            tx.query_row("SELECT id, tipo FROM documentos WHERE lower(doi)=? AND id<>?", params![doi, id], |f| Ok((f.get(0)?, f.get(1)?))).optional()?;
        match otro {
            Some((o, t)) if t == "referencia" => {
                tx.execute(
                    "UPDATE documentos SET notas=trim(notas || char(10) || (SELECT notas FROM documentos WHERE id=?1)),
                     etiquetas=CASE WHEN etiquetas='' THEN (SELECT etiquetas FROM documentos WHERE id=?1) ELSE etiquetas END,
                     favorito=max(favorito, (SELECT favorito FROM documentos WHERE id=?1)) WHERE id=?2",
                    params![o, id],
                )?;
                biblioteca::fundir(&tx, o, id)?;
            }
            Some((o, _)) => return Err(Fallo(axum::http::StatusCode::CONFLICT, format!("Ese DOI ya está en el documento {o}."))),
            None => {}
        }
    }
    let libro = r.libro.completado(&crate::formatos::Libro::de_texto(&tx.query_row("SELECT libro FROM documentos WHERE id=?", [id], |f| f.get::<_, String>(0))?));
    tx.execute(
        "UPDATE documentos SET titulo=?, autores=?, anio=coalesce(?, anio), doi=?, revista=?, volumen=?, numero=?, paginas=?, clase=?,
         resumen=CASE WHEN ?='' THEN resumen ELSE ? END, meta_estado='completo', doi_estado=CASE WHEN ?='' THEN doi_estado ELSE 'verificado' END,
         otro_id=CASE WHEN ?='' THEN otro_id ELSE ? END, doi_comprobado=?, modificado=?, libro=? WHERE id=?",
        params![r.titulo.trim(), r.autores.trim(), r.anio, doi, r.revista.trim(), r.volumen, r.numero, r.paginas, biblioteca::clase_valida(&r.tipo),
                r.resumen.trim(), r.resumen.trim(), if doi.is_empty() { &r.otro_id } else { &doi }, r.otro_id, r.otro_id, crate::util::ahora(), crate::util::ahora(), libro.a_texto(), id],
    )?;
    tx.commit()?;
    Ok(())
}

/// Vuelve a leer el original de un documento (tras mejorar el lector) y sustituye sus pasajes.
pub async fn releer(app: &Arc<App>, id: i64) -> Result<Value, String> {
    let d = app.bd(move |c| biblioteca::obtener(c, id)).await.map_err(|e| e.1)?;
    let ruta = PathBuf::from(&d.archivo);
    let nombre = ruta.file_name().map(|x| x.to_string_lossy().into_owned()).unwrap_or_default();
    let bytes = tokio::fs::read(&ruta).await.map_err(|_| "El archivo original no está disponible.".to_string())?;
    let leido = tokio::task::spawn_blocking(move || extraer::leer(&nombre, &bytes)).await.map_err(|e| e.to_string())??;
    let l2 = leido.clone();
    let n = app.bd(move |c| biblioteca::sustituir_texto(c, id, &l2)).await.map_err(|e| e.1)?;
    app.invalidar_indice();
    app.hay_vectores_pendientes.notify_one();
    let meta = completar_metadatos(app, id, &leido).await;
    Ok(json!({"id": id, "pasajes": n, "metadatos": meta.estado}))
}

/// Vuelve a leer en segundo plano los PDF que se leyeron con un lector anterior, para que ganen lo que ahora sabe hacer.
/// No toca los metadatos, las notas, los recortes ni las matrices. Si la lectura nueva saca bastante menos texto que la
/// que había, se deja la que había.
pub async fn releer_antiguos(app: Arc<App>) {
    let pendientes: Vec<(i64, String, String, i64)> = app
        .bd(|c| {
            let mut st = c.prepare("SELECT id, original(archivo), titulo, caracteres FROM documentos WHERE tipo='texto' AND lector<? AND lower(archivo) LIKE '%.pdf' ORDER BY id")?;
            let v = st.query_map([crate::pdf::LECTOR], |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?, r.get(3)?)))?.collect::<Result<_, _>>()?;
            Ok(v)
        })
        .await
        .unwrap_or_default();
    if pendientes.is_empty() {
        return;
    }
    let tarea = app.tareas.nueva("Volver a leer tus PDF para reconocer sus tablas");
    let total = pendientes.len();
    let (mut hechos, mut iguales) = (0, 0);
    for (i, (id, ruta, titulo, antes)) in pendientes.into_iter().enumerate() {
        if tarea.cancelada() {
            break;
        }
        tarea.avanzar(i, total, titulo);
        let leido = match tokio::fs::read(&ruta).await {
            Ok(b) => tokio::task::spawn_blocking(move || extraer::leer(&ruta, &b)).await.ok().and_then(Result::ok),
            Err(_) => None, // el original ya no está: se queda como estaba
        };
        let vale = leido.filter(|l| l.texto.chars().count() as i64 * 10 >= antes * 8);
        let guardado = match vale {
            Some(l) => app.bd(move |c| biblioteca::sustituir_texto(c, id, &l)).await.is_ok(),
            None => false,
        };
        if guardado {
            hechos += 1;
        } else {
            iguales += 1;
            let _ = app.bd(move |c| Ok(c.execute("UPDATE documentos SET lector=? WHERE id=?", params![crate::pdf::LECTOR, id])?)).await;
        }
    }
    app.invalidar_indice();
    app.hay_vectores_pendientes.notify_one();
    let nota = format!("{hechos} documentos leídos de nuevo{}", if iguales > 0 { format!("; {iguales} se quedan como estaban") } else { String::new() });
    log("INFO", &nota);
    tarea.terminar(json!({"leidos": hechos, "iguales": iguales}), nota);
}

#[cfg(test)]
mod pruebas {
    use super::*;

    #[test]
    fn nombres_largos_conservan_la_extension() {
        let n = limpiar_nombre(&format!("{}ción.pdf", "Suárez_et_al_2026_".repeat(20)));
        assert!(n.ends_with(".pdf") && n.len() <= 160, "{n}");
        assert!(extraer::admitido(&n));
        assert_eq!(limpiar_nombre("../../etc/.pasa: do?.md"), "pasa do.md");
        assert_eq!(limpiar_nombre(""), "archivo");
    }

    #[test]
    fn solo_vale_el_doi_de_este_articulo() {
        let l = Leido { titulo: "Purpose in life and memory".into(), inicio: "Purpose in life and memory in retired adults. N. Krause. As shown by Frankl".into(), ..Default::default() };
        let r = |t: &str, a: &str| Referencia { titulo: t.into(), autores: a.into(), ..Default::default() };
        assert!(corresponde(&r("Purpose in Life and Memory in Retired Adults", "Krause, N."), &l));
        assert!(!corresponde(&r("Assessment of the link between life purpose and health", "Sias, R."), &l));
        assert!(!corresponde(&r("Editorial", "Pérez, A."), &l));
        // las palabras del título, sueltas en la introducción de otro artículo, no bastan
        let otro = Leido { titulo: "Boredom and social media".into(), inicio: "Positive affect was high. King reported that the experience of meaning in daily life shapes boredom.".into(), ..Default::default() };
        assert!(!corresponde(&r("Positive affect and the experience of meaning in life", "King, L. A."), &otro));
    }
}
