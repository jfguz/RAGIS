//! Referencias: exportarlas, escribirlas en el estilo que pidan, estilos propios y poner las citas en un documento.
use super::{descarga, ids, J, St, SUBIDA};
use crate::biblioteca::{self, Filtro};
use crate::estado::App;
use crate::formatos::{self, Referencia};
use crate::util::{externo, malo, Res};
use crate::word::{self, Bloque};
use crate::{citar, estilos};
use axum::{
    extract::{DefaultBodyLimit, Multipart, Path as Ruta, Query, State},
    response::Response,
    routing::{delete, get, post},
    Json, Router,
};
use serde::Deserialize;
use serde_json::{json, Value};
use std::sync::Arc;

pub fn rutas() -> Router<Arc<App>> {
    Router::new()
        .route("/api/exportar", get(exportar))
        .route("/api/biblioteca/apuntes", get(cuantos_apuntes))
        .route("/api/exportar/avisos", get(avisos))
        .route("/api/bibliografia", get(bibliografia))
        .route("/api/bibliografia/lista", get(bibliografia_en_estilo))
        .route("/api/bibliografia/estilos", get(ver_estilos).post(poner_estilo))
        .route("/api/bibliografia/estilos/{id}", delete(quitar_estilo))
        .route("/api/bibliografia/estilos/revistas", get(buscar_revista).post(elegir_revista))
        .route("/api/bibliografia/estilos/revistas/lista", post(bajar_revistas))
        .route("/api/bibliografia/claves", get(claves))
        .route("/api/citar", post(poner_citas).layer(DefaultBodyLimit::max(SUBIDA)))
}

/// Cómo se llama un documento que se descarga y cómo va la hoja.
pub(crate) struct Papel<'a> {
    pub nombre: &'a str,
    pub titulo: &'a str,
    pub apaisado: bool,
    pub en: bool,
}

/// El mismo documento en Word, OpenDocument, Markdown o LaTeX.
pub(crate) async fn documento(app: &Arc<App>, p: Papel<'_>, bloques: &[Bloque], formato: &str) -> Res<Response> {
    let nombre = |ext: &str| format!("{}.{ext}", p.nombre);
    let hoja = word::Hoja { apaisado: p.apaisado, carta: app.cfg().papel == "carta" };
    Ok(match formato {
        "docx" => descarga(&nombre("docx"), "application/vnd.openxmlformats-officedocument.wordprocessingml.document", word::docx(p.titulo, bloques, hoja, p.en).map_err(malo)?),
        "odt" => descarga(&nombre("odt"), "application/vnd.oasis.opendocument.text", crate::odt::odt(p.titulo, bloques, hoja, p.en).map_err(malo)?),
        "md" => descarga(&nombre("md"), "text/markdown; charset=utf-8", word::markdown(bloques)),
        "tex" => {
            let refs: Vec<Referencia> = referencias_de(app, "").await?.into_iter().map(|x| x.1).collect();
            descarga(&nombre("latex.zip"), "application/zip", crate::latex::paquete(p.titulo, bloques, hoja, &refs, p.en).map_err(malo)?)
        }
        _ => return Err(malo("Formato no válido (docx, odt, md o tex).")),
    })
}

/// Campos y archivo de un formulario.
pub(crate) async fn formulario(mut m: Multipart) -> Res<(std::collections::HashMap<String, String>, Option<(String, axum::body::Bytes)>)> {
    let (mut campos, mut archivo) = (std::collections::HashMap::new(), None);
    while let Some(c) = m.next_field().await.map_err(super::mal_subido)? {
        let campo = c.name().unwrap_or("").to_string();
        let nombre = c.file_name().map(String::from);
        let b = c.bytes().await.map_err(super::mal_subido)?;
        match nombre {
            Some(n) if !n.is_empty() => archivo = Some((n, b)),
            Some(_) => {}
            None => drop(campos.insert(campo, String::from_utf8_lossy(&b).trim().to_string())),
        }
    }
    Ok((campos, archivo))
}

async fn poner_estilo(State(app): St, m: Multipart) -> J {
    let (_, archivo) = formulario(m).await?;
    let (nombre, b) = archivo.ok_or_else(|| malo("Elige el archivo .csl del estilo."))?;
    let e = estilos::guardar(&app.datos, &nombre, &String::from_utf8_lossy(&b))?;
    Ok(Json(json!({"id": e.id, "nombre": e.nombre})))
}

#[derive(Deserialize)]
struct Revista {
    #[serde(default)]
    q: String,
}

async fn buscar_revista(State(app): St, Query(b): Query<Revista>) -> J {
    Ok(Json(estilos::repositorio::buscar(&app.datos, &b.q)))
}

fn con_red(app: &App) -> Res<()> {
    if app.cfg().modo_sin_red {
        return Err(malo("Modo sin red activado en Ajustes: no se puede bajar nada del repositorio de estilos."));
    }
    Ok(())
}

async fn bajar_revistas(State(app): St) -> J {
    con_red(&app)?;
    Ok(Json(json!({"total": estilos::repositorio::actualizar(&app.datos).await?})))
}

async fn elegir_revista(State(app): St, Json(b): Json<Revista>) -> J {
    con_red(&app)?;
    let e = estilos::repositorio::elegir(&app.datos, &b.q).await?;
    Ok(Json(json!({"id": e.id, "nombre": e.nombre})))
}

async fn quitar_estilo(State(app): St, Ruta(id): Ruta<String>) -> J {
    estilos::quitar(&app.datos, &id)?;
    Ok(Json(json!({"ok": true})))
}

/// Las claves de todas las obras, para citarlas al escribir.
async fn claves(State(app): St) -> J {
    let mut v = referencias_de(&app, "").await?;
    v.sort_by(|a, b| a.1.clave.cmp(&b.1.clave));
    let v: Vec<Value> = v.iter().map(|(id, r)| json!({"id": id, "clave": r.clave, "cita": formatos::cita_corta(r), "titulo": r.titulo})).collect();
    Ok(Json(json!({"claves": v})))
}

/// Las citas con clave de un documento, escritas en un estilo. El documento vuelve en la respuesta y no se guarda.
async fn poner_citas(State(app): St, m: Multipart) -> J {
    use base64::Engine;
    let (campos, archivo) = formulario(m).await?;
    let (nombre, bytes) = archivo.ok_or_else(|| malo(format!("Elige tu documento ({}).", citar::FORMATOS.join(", "))))?;
    let campo = |k: &str, otro: &str| campos.get(k).filter(|x| !x.is_empty()).cloned().unwrap_or_else(|| otro.into());
    let estilo = estilos::abrir(&app.datos, &campo("estilo", "apa"))?;
    let idioma = campo("idioma", "es");
    let refs: Vec<Referencia> = referencias_de(&app, "").await?.into_iter().map(|x| x.1).collect();
    let n = nombre.clone();
    let r = tokio::task::spawn_blocking(move || citar::citar(&n, &bytes, &refs, &estilo, &idioma)).await.map_err(|e| externo(e.to_string()))?.map_err(malo)?;
    let (base, ext) = nombre.rsplit_once('.').unwrap_or((&nombre, "docx"));
    let mut v = r.informe;
    v["nombre"] = json!(format!("{base}-con-citas.{ext}"));
    v["archivo"] = json!(base64::engine::general_purpose::STANDARD.encode(r.archivo));
    Ok(Json(v))
}

#[derive(Deserialize)]
pub(crate) struct Exportar {
    #[serde(default)]
    pub formato: String,
    #[serde(default)]
    ids: String,
    /// Con formato «lista»: estilo (src/estilos.rs) e idioma de los términos.
    #[serde(default)]
    estilo: String,
    #[serde(default)]
    idioma: String,
    /// Con formato «lista»: txt, docx u odt.
    #[serde(default)]
    como: String,
    /// Con notas, subrayados y estado de lectura.
    #[serde(default)]
    apuntes: bool,
}

async fn ver_estilos(State(app): St) -> J {
    Ok(Json(json!({"estilos": estilos::todos(&app.datos).into_iter().map(|(id, nombre, propio)| json!({"id": id, "nombre": nombre, "propio": propio})).collect::<Vec<_>>()})))
}

pub(crate) async fn referencias_de(app: &Arc<App>, ids_txt: &str) -> Res<Vec<(i64, Referencia)>> {
    let lista = ids(ids_txt);
    app.bd(move |c| {
        biblioteca::poner_claves(c)?;
        let docs = biblioteca::listar(c, &Filtro::default())?;
        Ok(docs.iter().filter(|d| lista.is_empty() || lista.contains(&d.id)).map(|d| (d.id, biblioteca::a_referencia(d))).collect())
    })
    .await
}

fn orden_apa(v: &mut [(i64, Referencia)], en: bool) {
    v.sort_by_cached_key(|(_, r)| estilos::orden(r, en));
}

#[derive(Deserialize, Default)]
#[serde(default)]
struct Avisos {
    ids: String,
    /// «tesis»: solo las obras que se usan en «Mi tesis».
    de: String,
}

/// Lo que conviene saber antes de dar por buena una lista de referencias.
async fn avisos(State(app): St, Query(q): Query<Avisos>) -> J {
    let v = app
        .bd(move |c| {
            let ids: Option<Vec<i64>> = if q.de == "tesis" { Some(crate::pendientes::de_la_tesis(c)?) } else { (!q.ids.is_empty()).then(|| q.ids.split(',').filter_map(|x| x.trim().parse().ok()).collect()) };
            crate::pendientes::al_exportar(c, ids.as_deref())
        })
        .await?;
    Ok(Json(json!({"avisos": v})))
}

/// Cuánto hay que llevarse, para decirlo antes.
async fn cuantos_apuntes(State(app): St, Query(e): Query<Exportar>) -> J {
    let mut refs = referencias_de(&app, &e.ids).await?;
    refs = app.bd(move |c| { biblioteca::apuntes::con_lo_propio(c, &mut refs)?; Ok(refs) }).await?;
    let n = |f: &dyn Fn(&formatos::Apuntes) -> bool| refs.iter().filter(|r| f(&r.1.apuntes)).count();
    Ok(Json(json!({"notas": n(&|a| !a.notas.trim().is_empty()), "lectura": n(&|a| !a.lectura.is_empty()), "etiquetas": n(&|a| !a.etiquetas.is_empty()), "favoritos": n(&|a| a.favorito), "subrayados": refs.iter().map(|r| r.1.apuntes.subrayados.len()).sum::<usize>()})))
}

async fn exportar(State(app): St, Query(e): Query<Exportar>) -> Res<Response> {
    let mut refs = referencias_de(&app, &e.ids).await?;
    if refs.is_empty() {
        return Err(malo("No hay referencias que exportar."));
    }
    orden_apa(&mut refs, e.idioma == "en");
    let lo_propio = matches!(e.formato.as_str(), "apuntes" | "apuntes-csv");
    if e.apuntes || lo_propio {
        refs = app.bd(move |c| { biblioteca::apuntes::con_lo_propio(c, &mut refs)?; Ok(refs) }).await?;
    }
    let solo: Vec<Referencia> = refs.into_iter().map(|x| x.1).collect();
    if lo_propio && !solo.iter().any(|r| r.apuntes.hay()) {
        return Err(malo("Ahí no hay notas, subrayados, etiquetas ni estado de lectura que llevarse."));
    }
    Ok(match e.formato.as_str() {
        "apuntes" => descarga("mis-notas.md", "text/markdown; charset=utf-8", formatos::en_markdown(&solo, e.idioma == "en")),
        "apuntes-csv" => descarga("mis-notas.csv", "text/csv; charset=utf-8", formatos::en_csv(&solo, e.idioma == "en")),
        "ris" => descarga("biblioteca.ris", "application/x-research-info-systems; charset=utf-8", formatos::escribir_ris(&solo)),
        "apa" => descarga("referencias-apa.txt", "text/plain; charset=utf-8", formatos::lista_apa(&solo, e.idioma == "en").into_iter().map(|x| x.texto).collect::<Vec<_>>().join("\n\n")),
        "lista" => {
            let estilo = estilos::abrir(&app.datos, &e.estilo)?;
            let lista = estilo.lista(&solo, &e.idioma);
            let nombre = format!("referencias-{}", e.estilo.trim_start_matches("propio:"));
            if matches!(e.como.as_str(), "" | "txt") {
                descarga(&format!("{nombre}.txt"), "text/plain; charset=utf-8", lista.into_iter().map(|x| x.0).collect::<Vec<_>>().join("\n\n"))
            } else {
                let en = e.idioma == "en";
                let titulo = if en { "References" } else { "Referencias" };
                let bloques: Vec<Bloque> = std::iter::once(Bloque::Titulo(1, titulo.into())).chain(lista.iter().map(|x| Bloque::Referencia(estilos::en_marcas(&x.1)))).collect();
                documento(&app, Papel { nombre: &nombre, titulo, apaisado: false, en }, &bloques, &e.como).await?
            }
        }
        _ => descarga("biblioteca.bib", "application/x-bibtex; charset=utf-8", formatos::bibtex_con_resumen(&solo)),
    })
}

async fn bibliografia_en_estilo(State(app): St, Query(e): Query<Exportar>) -> J {
    let mut refs = referencias_de(&app, &e.ids).await?;
    orden_apa(&mut refs, e.idioma == "en");
    let solo: Vec<Referencia> = refs.into_iter().map(|x| x.1).collect();
    let v: Vec<Value> = estilos::abrir(&app.datos, &e.estilo)?.lista(&solo, &e.idioma).into_iter().map(|(t, h)| json!({"texto": t, "html": h})).collect();
    Ok(Json(json!({"referencias": v})))
}

async fn bibliografia(State(app): St, Query(e): Query<Exportar>) -> J {
    let mut refs = referencias_de(&app, &e.ids).await?;
    orden_apa(&mut refs, e.idioma == "en");
    let (ids, solo): (Vec<i64>, Vec<Referencia>) = refs.into_iter().unzip();
    let v: Vec<Value> = ids.iter().zip(formatos::lista_apa(&solo, e.idioma == "en")).map(|(id, x)| json!({"id": id, "apa": x.texto, "apa_html": x.html, "cita": x.cita, "anio": x.anio})).collect();
    Ok(Json(json!({"referencias": v})))
}
