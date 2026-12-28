//! Vincular: une los archivos de una carpeta (normalmente los PDF) con los documentos que ya están en la biblioteca.
//! Sirve cuando el texto entró por otro camino (un Markdown convertido fuera, otro programa) y falta el original, y con
//! él las páginas. Conserva título, notas, etiquetas, recortes y preguntas; solo cambia el texto troceado.
use crate::biblioteca;
use crate::estado::App;
use crate::extraer::{self, Leido};
use crate::importar;
use crate::literatura::{fusion, verificar};
use serde_json::{json, Value};
use std::path::{Path, PathBuf};
use std::sync::Arc;

pub fn archivos_de(dir: &Path, sub: bool, sal: &mut Vec<PathBuf>) {
    let Ok(l) = std::fs::read_dir(dir) else { return };
    let mut entradas: Vec<_> = l.flatten().collect();
    entradas.sort_by_key(|e| e.file_name());
    for e in entradas {
        let nombre = e.file_name().to_string_lossy().into_owned();
        if nombre.starts_with('.') || sal.len() >= 5000 {
            continue;
        }
        let p = e.path();
        // a una carpeta enlazada no se entra: puede llevar a otra parte del disco o dar vueltas sin fin
        if p.is_dir() {
            if sub && !e.file_type().is_ok_and(|t| t.is_symlink()) {
                archivos_de(&p, sub, sal);
            }
        } else if extraer::admitido(&nombre) {
            sal.push(p);
        }
    }
}

struct Ficha {
    id: i64,
    titulo: String,
    autores: String,
    doi: String,
    /// Ya tiene su original legible y sus pasajes llevan página.
    completo: bool,
}

/// Documento al que corresponde un archivo, con la seguridad de la pareja (0–1).
fn pareja<'a>(leido: &Leido, fichas: &'a [Ficha]) -> Option<(&'a Ficha, f64)> {
    let inicio = fusion::norm_titulo(&leido.inicio);
    let dois = verificar::extraer_dois(&leido.inicio);
    let mut puntos: Vec<(&Ficha, f64)> = fichas
        .iter()
        .map(|f| {
            let por_titulo = if leido.titulo.is_empty() { 0.0 } else { fusion::similitud(&f.titulo, &leido.titulo) };
            let n = fusion::norm_titulo(&f.titulo).split_whitespace().count();
            let ap = fusion::norm_titulo(f.autores.split([';', ',']).next().unwrap_or(""));
            let autor = !ap.is_empty() && inicio.contains(&ap);
            // el título entero en la primera página; si es corto, además el primer apellido
            let en_texto = if n >= 5 || autor { importar::titulo_en_texto(&f.titulo, &leido.inicio) } else { 0.0 };
            let doi = !f.doi.is_empty() && dois.iter().any(|d| d.eq_ignore_ascii_case(&f.doi));
            let p = por_titulo.max(en_texto) + if doi { 0.5 } else { 0.0 } + if autor { 0.1 } else { 0.0 };
            (f, p)
        })
        .collect();
    puntos.sort_by(|a, b| b.1.total_cmp(&a.1));
    let (mejor, p) = *puntos.first()?;
    let segundo = puntos.get(1).map(|x| x.1).unwrap_or(0.0);
    // clara, y mejor que cualquier otra
    (p >= 0.8 && p - segundo >= 0.1).then_some((mejor, p.min(1.0)))
}

/// Vincula los archivos de `carpeta`. `avanzar(i, total, nombre)` devuelve falso para parar.
pub async fn carpeta(app: &Arc<App>, carpeta: &Path, avanzar: impl Fn(usize, usize, &str) -> bool) -> Result<Value, String> {
    if !carpeta.is_dir() {
        return Err(format!("No encuentro la carpeta «{}».", carpeta.display()));
    }
    let mut archivos = vec![];
    archivos_de(carpeta, true, &mut archivos);
    if archivos.is_empty() {
        return Err(format!("No hay archivos admitidos en la carpeta ({}).", extraer::FORMATOS.join(", ")));
    }
    let (total, mut unidos, mut ya, mut sin_pareja, mut errores) = (archivos.len(), vec![], 0, vec![], vec![]);
    for (i, ruta) in archivos.iter().enumerate() {
        let nombre = ruta.file_name().map(|x| x.to_string_lossy().into_owned()).unwrap_or_default();
        if !avanzar(i, total, &nombre) {
            break;
        }
        match uno(app, ruta, &nombre).await {
            Ok(Uno::Unido(v)) => unidos.push(v),
            Ok(Uno::YaEstaba) => ya += 1,
            Ok(Uno::SinPareja(titulo)) => sin_pareja.push(json!({"archivo": nombre, "titulo": titulo, "ruta": ruta})),
            Err(e) => errores.push(json!({"archivo": nombre, "error": e})),
        }
    }
    app.invalidar_indice();
    app.hay_vectores_pendientes.notify_one();
    Ok(json!({"archivos": total, "unidos": unidos, "ya_estaban": ya, "sin_pareja": sin_pareja, "errores": errores}))
}

fn es_pdf(a: &str) -> bool {
    a.to_lowercase().ends_with(".pdf") && Path::new(a).is_file()
}

enum Uno {
    Unido(Value),
    YaEstaba,
    SinPareja(String),
}

async fn uno(app: &Arc<App>, ruta: &Path, nombre: &str) -> Result<Uno, String> {
    let bytes = tokio::fs::read(ruta).await.map_err(|e| e.to_string())?;
    let (n, b) = (nombre.to_string(), bytes.clone());
    let leido = tokio::task::spawn_blocking(move || extraer::leer(&n, &b)).await.map_err(|e| e.to_string())??;
    let destino = importar::ruta_original(&app.datos, nombre, &bytes);
    let (l, d, datos, n) = (leido.clone(), destino.to_string_lossy().into_owned(), app.datos.clone(), nombre.to_string());
    let r = app
        .bd(move |c| {
            let propios = datos.join("originales");
            let fichas: Vec<Ficha> = {
                let mut st = c.prepare("SELECT id, titulo, autores, doi, original(archivo), EXISTS(SELECT 1 FROM pasajes p WHERE p.doc_id=d.id AND p.pagina IS NOT NULL) FROM documentos d")?;
                let v = st.query_map([], |r| Ok(Ficha { id: r.get(0)?, titulo: r.get(1)?, autores: r.get(2)?, doi: r.get(3)?, completo: r.get::<_, bool>(5)? && Path::new(&r.get::<_, String>(4)?).starts_with(&propios) && es_pdf(&r.get::<_, String>(4)?) }))?.collect::<Result<_, _>>()?;
                v
            };
            let Some((f, seguridad)) = pareja(&l, &fichas) else { return Ok(Uno::SinPareja(l.titulo.clone())) };
            if f.completo {
                return Ok(Uno::YaEstaba);
            }
            let pasajes = biblioteca::sustituir_texto(c, f.id, &l)?;
            importar::guardar_original(&datos, &n, &bytes).map_err(crate::util::malo)?;
            c.execute("UPDATE documentos SET archivo=? WHERE id=?", rusqlite::params![crate::db::apuntar(c, &d), f.id])?;
            Ok(Uno::Unido(json!({"id": f.id, "titulo": f.titulo, "archivo": n, "pasajes": pasajes, "seguridad": (seguridad * 100.0).round() / 100.0})))
        })
        .await
        .map_err(|e| e.1)?;
    if let Uno::Unido(v) = &r {
        importar::completar_metadatos(app, v["id"].as_i64().unwrap_or(0), &leido).await;
    }
    Ok(r)
}

#[cfg(test)]
mod pruebas {
    use super::*;

    #[cfg(unix)]
    #[test]
    fn no_entra_en_carpetas_enlazadas() {
        use std::os::unix::fs::symlink;
        let dir = std::env::temp_dir().join(format!("rr-enlaces-{}", crate::util::unico()));
        let (dentro, fuera) = (dir.join("dentro"), dir.join("fuera"));
        std::fs::create_dir_all(dentro.join("sub")).unwrap();
        std::fs::create_dir_all(&fuera).unwrap();
        for r in [dentro.join("a.txt"), dentro.join("sub/b.txt"), fuera.join("ajeno.txt")] {
            std::fs::write(r, "x").unwrap();
        }
        symlink(&dentro, dentro.join("vuelta1")).unwrap();
        symlink(&dentro, dentro.join("sub/vuelta2")).unwrap();
        symlink(&fuera, dentro.join("otra")).unwrap();
        symlink(fuera.join("ajeno.txt"), dentro.join("enlazado.txt")).unwrap();
        let mut v = vec![];
        archivos_de(&dentro, true, &mut v);
        let nombres: Vec<_> = v.iter().map(|p| p.strip_prefix(&dentro).unwrap().to_string_lossy().into_owned()).collect();
        assert_eq!(nombres, ["a.txt", "enlazado.txt", "sub/b.txt"]);
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn solo_une_cuando_esta_claro() {
        let f = |id, t: &str, a: &str, doi: &str| Ficha { id, titulo: t.into(), autores: a.into(), doi: doi.into(), completo: false };
        let fichas = [
            f(1, "Purpose in life and memory in retired adults", "Krause, N.", ""),
            f(2, "Purpose in life and health in retired adults", "Ryff, C.", "10.1/abc"),
            f(3, "Editorial", "Pérez, A.", ""),
        ];
        let l = |t: &str, i: &str| Leido { titulo: t.into(), inicio: i.into(), ..Default::default() };
        assert_eq!(pareja(&l("Purpose in Life and Memory in Retired Adults", "Purpose in Life and Memory in Retired Adults. Neal Krause"), &fichas).unwrap().0.id, 1);
        assert_eq!(pareja(&l("", "doi:10.1/abc Purpose in life and health in retired adults Ryff"), &fichas).unwrap().0.id, 2);
        assert!(pareja(&l("Otra cosa distinta", "Un editorial cualquiera sobre otra cosa"), &fichas).is_none());
    }
}
