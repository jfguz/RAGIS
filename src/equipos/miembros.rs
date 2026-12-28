//! Las personas de un proyecto: quién está, con qué papel y qué puede hacer. Lo cambia quien administra el servidor o quien
//! tiene el permiso «Personas» en ese proyecto.
use super::servidor::{anotar, Yo, J, St};
use super::{personas, personas::Persona, Equipos};
use crate::auditoria;
use crate::util::{log, malo, Fallo, Res};
use axum::{
    extract::{Path as Ruta, State},
    http::StatusCode,
    Extension, Json,
};
use serde::Deserialize;
use serde_json::{json, Value};
use std::sync::Arc;

/// Quien administra, o quien tenga el permiso «Personas» en ese proyecto. Devuelve los permisos que limitan lo que puede dar.
async fn sobre_miembros(e: &Arc<Equipos>, yo: &Persona, id: i64, cambiar: bool) -> Res<Option<Vec<&'static str>>> {
    if yo.admin {
        return Ok(None);
    }
    let persona = yo.id;
    let m = e.bd(move |c| super::miembro(c, id, persona)).await?.ok_or_else(|| Fallo(StatusCode::NOT_FOUND, "No existe ese proyecto, o no estás en él.".into()))?;
    if cambiar && !m.permisos.contains(&"equipo") {
        return Err(super::puerta::falta("equipo"));
    }
    Ok(Some(m.permisos))
}

pub(super) async fn ver(State(e): St, Extension(yo): Yo, Ruta(id): Ruta<i64>) -> J {
    let lleva = sobre_miembros(&e, &yo, id, false).await?.is_none_or(|p| p.contains(&"equipo"));
    let (nombre, mut v) = e.bd(move |c| Ok((super::proyecto(c, id)?.0, super::miembros(c, id)?))).await?;
    // con quién se trabaja lo ve todo el proyecto; los correos y los permisos, quien los lleva, y cada cual los suyos
    for m in v.iter_mut().filter(|m| !lleva && m["id"] != yo.id).filter_map(Value::as_object_mut) {
        m.retain(|k, _| matches!(k.as_str(), "id" | "nombre" | "rol" | "activa"));
    }
    Ok(Json(json!({"proyecto": nombre, "miembros": v})))
}

#[derive(Deserialize)]
pub(super) struct Papel {
    #[serde(default)]
    correo: String,
    rol: String,
    permisos: Option<Vec<String>>,
}

pub(super) async fn anadir(State(e): St, Extension(yo): Yo, Ruta(id): Ruta<i64>, Json(x): Json<Papel>) -> J {
    let correo = x.correo.trim().to_lowercase();
    let persona = e
        .bd(move |c| {
            use rusqlite::OptionalExtension;
            Ok(c.query_row("SELECT id FROM personas WHERE correo=? AND activa=1", [correo], |r| r.get::<_, i64>(0)).optional()?)
        })
        .await?;
    // antes de decir si alguien está dado de alta, que pueda preguntarlo
    sobre_miembros(&e, &yo, id, true).await?;
    let persona = persona.ok_or_else(|| malo("Nadie está dado de alta con ese correo. Pídeselo a quien administra el servidor."))?;
    poner(e, yo, id, persona, x, "Añadir una persona al proyecto").await
}

pub(super) async fn cambiar(State(e): St, Extension(yo): Yo, Ruta((id, persona)): Ruta<(i64, i64)>, Json(x): Json<Papel>) -> J {
    poner(e, yo, id, persona, x, "Cambiar los permisos de una persona").await
}

async fn poner(e: Arc<Equipos>, yo: Persona, id: i64, persona: i64, x: Papel, accion: &'static str) -> J {
    let limite = sobre_miembros(&e, &yo, id, true).await?;
    if limite.is_some() && persona == yo.id {
        return Err(malo("Tus propios permisos los cambia otra persona."));
    }
    let nueva = accion.starts_with("Añadir");
    if e.bd(move |c| Ok(super::miembro(c, id, persona)?.is_some())).await? == nueva {
        return Err(malo(if nueva { "Esa persona ya está en el proyecto." } else { "Esa persona no está en el proyecto." }));
    }
    let (m, p) = e.bd(move |c| Ok((super::poner_miembro(c, id, persona, &x.rol, x.permisos.as_deref(), limite.as_deref())?, personas::una(c, persona)?))).await?;
    en_los_dos(&e, &yo, id, accion, json!({"persona": p.nombre, "papel": m.rol, "permisos": m.permisos})).await;
    ver(State(e), Extension(yo), Ruta(id)).await
}

pub(super) async fn quitar(State(e): St, Extension(yo): Yo, Ruta((id, persona)): Ruta<(i64, i64)>) -> J {
    // una persona siempre puede irse de un proyecto, si queda quien lo lleve
    let yo_admin = yo.admin;
    let limite = if persona == yo.id { None } else { sobre_miembros(&e, &yo, id, true).await? };
    let p = e
        .bd(move |c| {
            let m = super::miembro(c, id, persona)?;
            if let (Some(l), Some(m)) = (&limite, &m) {
                if m.permisos.iter().any(|x| !l.contains(x)) {
                    return Err(Fallo(StatusCode::FORBIDDEN, "No puedes quitar a alguien que tiene permisos que tú no tienes.".into()));
                }
            }
            // quien se va por su cuenta no deja el proyecto sin nadie que pueda añadir o quitar personas
            if limite.is_none() && !yo_admin && m.is_some_and(|m| m.permisos.contains(&"equipo")) && !super::miembros(c, id)?.iter().any(|x| x["id"] != persona && x["activa"] == true && x["permisos"].as_array().is_some_and(|v| v.iter().any(|p| p == "equipo"))) {
                return Err(malo("Nadie más lleva las personas de este proyecto. Antes de irte, da el permiso «Personas» a otra persona."));
            }
            super::quitar_miembro(c, id, persona)?;
            personas::una(c, persona)
        })
        .await?;
    // sin pertenecer al proyecto ya no valían; si algún día vuelve, que no revivan
    if let Some(app) = e.app(id) {
        app.bd(move |c| Ok(crate::navegador::claves::anular_todas(c, persona)?)).await?;
    }
    en_los_dos(&e, &yo, id, "Quitar una persona del proyecto", json!({"persona": p.nombre})).await;
    Ok(Json(json!({"ok": true})))
}

/// Los cambios de personas quedan en el registro del servidor y en el archivo de auditoría del proyecto.
async fn en_los_dos(e: &Arc<Equipos>, yo: &Persona, id: i64, accion: &'static str, detalle: Value) {
    anotar(e, &yo.nombre, accion, format!("proyecto {id}"), detalle.clone()).await;
    if let Some(app) = e.app(id) {
        let nombre = yo.nombre.clone();
        if let Err(x) = app.bd(move |c| Ok(auditoria::anotar(c, &nombre, accion, "", &detalle.to_string())?)).await {
            log("AVISO", &format!("No se pudo anotar en la auditoría del proyecto: {}", x.1));
        }
    }
}
