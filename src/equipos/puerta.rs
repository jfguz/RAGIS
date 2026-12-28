//! La puerta de cada proyecto: solo pasa quien viene identificado, con los permisos que pide lo que quiere hacer.
use super::permisos::{necesita, Regla, PERMISOS};
use super::{choques, mirada, participantes, personas::Quien, rechazos::SinPermiso};
use crate::estado::App;
use crate::tareas;
use crate::util::{malo, Fallo, Res};
use axum::{
    body::{Body, Bytes},
    extract::{FromRequestParts, MatchedPath, Query, RawPathParams, Request, State},
    http::{header, request::Parts, HeaderMap, HeaderValue, Method, StatusCode},
    middleware::Next,
    response::{IntoResponse, Response},
};
use serde_json::Value;
use std::sync::Arc;
use tokio_stream::StreamExt;

fn no(t: String) -> Response {
    Fallo(StatusCode::FORBIDDEN, t).into_response()
}

pub(super) fn falta(permiso: &str) -> Fallo {
    Fallo(StatusCode::FORBIDDEN, format!("En este proyecto no tienes el permiso «{}». Pídeselo a quien lo dirige.", PERMISOS.iter().find(|p| p.0 == permiso).map_or("", |p| p.1)))
}

pub async fn permiso(State(app): State<Arc<App>>, req: Request, next: Next) -> Response {
    if !app.equipo {
        return next.run(req).await;
    }
    let lee = matches!(*req.method(), Method::GET | Method::HEAD);
    let ruta = req.extensions().get::<MatchedPath>().map(|m| m.as_str().to_string()).unwrap_or_default();
    // la hora se mira antes de leer: un cambio que entre mientras tanto cuenta como posterior
    let hora = req.extensions().get::<choques::Libro>().filter(|_| lee).and_then(|l| HeaderValue::from_str(&l.choques.hora().to_string()).ok());
    let mut r = decidir(app, req, next).await;
    match hora {
        Some(h) if r.status().is_success() => { r.headers_mut().insert(choques::HORA, h); }
        _ if r.status() == StatusCode::FORBIDDEN => { r.extensions_mut().insert(SinPermiso(ruta)); }
        _ => {}
    }
    r
}

async fn decidir(app: Arc<App>, req: Request, next: Next) -> Response {
    let Some(q) = req.extensions().get::<Quien>().cloned() else { return no("Entra primero en el servidor.".into()) };
    // lo que no es de la API no existe aquí dentro: la página y sus archivos los sirve el servidor de fuera
    let Some(ruta) = req.extensions().get::<MatchedPath>().map(|m| m.as_str().to_string()).filter(|r| r.starts_with("/api/")) else {
        return Fallo(StatusCode::NOT_FOUND, "No existe esa ruta.".into()).into_response();
    };
    let lee = matches!(*req.method(), Method::GET | Method::HEAD);
    let esta = (req.method().as_str(), ruta.as_str());
    let espera = if ENTEROS.contains(&esta) { Some(participantes::ENTERO) } else { LIBRO.contains(&esta).then_some(participantes::LIBRO) };
    match necesita(if lee { "GET" } else { req.method().as_str() }, &ruta) {
        Regla::Pide(v) => {
            if let Some(p) = v.iter().find(|p| !q.puede(p)) {
                return falta(p).into_response();
            }
        }
        Regla::Nunca => return no("Eso no se puede hacer en un servidor compartido: sube los archivos desde tu equipo.".into()),
        Regla::SinClasificar => return no("Esa acción no está permitida en un servidor compartido.".into()),
    }
    let nombre = q.persona.nombre.clone();
    if let Some(porque) = espera {
        let quien = nombre.clone();
        if let Err(e) = app.bd(move |c| participantes::exige_comparar(c, &quien, porque)).await {
            return e.into_response();
        }
    }
    let pide = tareas::Pide { persona: q.persona.id, datos: q.puede("datos"), ajustes: q.puede("ajustes") };
    tareas::a_nombre_de(pide, pasar(app, nombre, pide.datos, lee, req, next)).await
}

/// Lo que sale entero, con lo que puso cada persona: espera a que quien codifica a ciegas compare lo suyo. El paquete lo mira
/// él mismo, porque también espera a los cribados.
const ENTEROS: [(&str, &str); 6] = [
    ("GET", "/api/respaldos/{nombre}"),
    ("GET", "/api/ia/llamadas/{id}"),
    ("GET", "/api/ia/llamadas/exportar"),
    ("POST", "/api/paquete"),
    ("POST", "/api/paquete/vista"),
    ("POST", "/api/datos/{id}/codigos"),
];

/// Borrar o unir un código cambia también lo que puso la otra persona. Se dice siempre, lo haya usado o no: si no, se sabría.
const LIBRO: [(&str, &str); 2] = [("DELETE", "/api/codigos/{id}"), ("POST", "/api/codigos/{id}/unir")];

async fn pasar(app: Arc<App>, nombre: String, datos: bool, lee: bool, req: Request, next: Next) -> Response {
    // cada persona lee con sus ojos: sin los participantes si no tiene «Datos del estudio», y sin lo que otra decidió a ciegas
    if lee {
        return mirada::con(mirada::Mirada { nombre: nombre.into(), datos }, next.run(req)).await;
    }
    let quien = nombre.clone();
    if datos && !app.bd(move |c| Ok(mirada::algo_a_ciegas(c, &quien)?)).await.unwrap_or(true) {
        return choques::guardar(req, next).await;
    }
    let (partes, cuerpo) = req.into_parts();
    let (cuerpo, valor) = match leer(&partes.headers, cuerpo).await {
        Ok(x) => x,
        Err(e) => return e.into_response(),
    };
    let (camino, consulta) = match pedido(&partes).await {
        Ok(x) => x,
        Err(e) => return e.into_response(),
    };
    let mira = move |c: &mut rusqlite::Connection| {
        participantes::exige_elegibilidad(c, &nombre, &camino, &consulta, valor.as_ref())?;
        Ok(if datos { participantes::toca_a_ciegas(c, &nombre, &camino, &consulta, valor.as_ref())? } else { participantes::nombra_lo_que_no_ve(c, &camino, &consulta, valor.as_ref())? })
    };
    match app.bd(mira).await {
        Ok(false) => choques::guardar(Request::from_parts(partes, cuerpo), next).await,
        Ok(true) if datos => no(mirada::A_CIEGAS.into()),
        Ok(true) => no(participantes::NO_ESTA.into()),
        Err(e) => e.into_response(),
    }
}

/// La dirección y la consulta como las lee cada ruta: con los «%32» ya en su sitio. Se decide sobre lo mismo que se va a hacer.
pub(crate) async fn pedido(partes: &Parts) -> Res<(String, Vec<(String, String)>)> {
    let mal = || malo("La dirección no se entiende.");
    let ruta = partes.extensions.get::<MatchedPath>().ok_or_else(mal)?.as_str();
    let huecos = RawPathParams::from_request_parts(&mut partes.clone(), &()).await.map_err(|_| mal())?;
    let camino = huecos.iter().fold(ruta.trim_start_matches("/api/").to_string(), |t, (k, v)| t.replacen(&format!("{{{k}}}"), v, 1));
    let Query(consulta) = Query::try_from_uri(&partes.uri).map_err(|_| mal())?;
    Ok((camino, consulta))
}

/// El cuerpo y lo que dice. Se lee como JSON diga lo que diga su cabecera: hay rutas que no la miran. Solo se deja pasar sin
/// leer un formulario con archivos, que puede pesar cientos de megas; y tiene que empezar como uno.
async fn leer(h: &HeaderMap, cuerpo: Body) -> Res<(Body, Option<Value>)> {
    let formulario = h.get(header::CONTENT_TYPE).is_some_and(|v| v.as_bytes().to_ascii_lowercase().starts_with(b"multipart/form-data"));
    let mut trozos = cuerpo.into_data_stream();
    let mut b = Vec::new();
    while let Some(t) = trozos.next().await {
        b.extend_from_slice(&t.map_err(|_| malo("La petición no llegó entera."))?);
        if formulario && b.starts_with(b"--") {
            return Ok((Body::from_stream(tokio_stream::iter([Ok(Bytes::from(b))]).chain(trozos)), None));
        }
        if b.len() > 8 << 20 {
            return Err(malo("La petición es demasiado grande."));
        }
    }
    let valor = serde_json::from_slice(&b).ok();
    Ok((Body::from(b), valor))
}
