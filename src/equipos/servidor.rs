//! El servidor de equipos: quién entra, a qué proyecto va cada petición y las pantallas de administración.
//! La dirección de cada proyecto es `/p/<número>/`; detrás hay un RAGIS entero que solo conoce su carpeta.
use super::{choques::Libro, freno, miembros, permisos, personas, personas::Persona, personas::Quien, rechazos, Equipos};
use crate::auditoria;
use crate::util::{log, malo, Fallo, Res};
use crate::web::{self, estatico};
use axum::{
    body::Body,
    extract::{ConnectInfo, MatchedPath, Path as Ruta, Query, Request, State},
    http::{header, HeaderMap, HeaderValue, Method, StatusCode, Uri},
    middleware::{self, Next},
    response::{IntoResponse, Redirect, Response},
    routing::{any, get, post, put},
    Extension, Json, Router,
};
use serde::Deserialize;
use serde_json::{json, Value};
use std::sync::Arc;
use tower::ServiceExt;

const COOKIE: &str = "ragis_equipo";
/// Lo que se anota en el registro del servidor, además de lo que ya anota cada proyecto.
pub const ANOTADAS: [&str; 17] = [
    "Entrar en el servidor", "Entrada rechazada", "Intento sin permiso", "Salir del servidor", "Poner la contraseña con una invitación", "Cambiar su contraseña",
    "Dar de alta a una persona", "Crear otra invitación para una persona", "Cambiar el acceso de una persona",
    "Crear un proyecto", "Cambiar un proyecto", "Añadir una persona al proyecto", "Cambiar los permisos de una persona", "Quitar una persona del proyecto",
    "Activar el modo de equipos", "Traer una biblioteca a un proyecto nuevo", "Descargar el paquete reproducible",
];
pub(super) type St = State<Arc<Equipos>>;
pub(super) type Yo = Extension<Persona>;
pub(super) type J = Res<Json<Value>>;

pub fn router(e: Arc<Equipos>) -> Router {
    let mut r = Router::new().route("/", get(portada));
    for (ruta, contenido, tipo) in web::ARCHIVOS.iter().copied().chain([("/favicon.ico", web::ICONO, "image/svg+xml")]) {
        r = r.route(ruta, get(move |h: HeaderMap| async move { estatico(&h, web::al_dia(ruta, contenido).into_owned(), tipo) }));
    }
    r.route("/api/equipos/yo", get(yo))
        .route("/api/equipos/entrar", post(entrar))
        .route("/api/equipos/invitacion", post(aceptar))
        .route("/api/equipos/salir", post(salir))
        .route("/api/equipos/clave", post(clave))
        .route("/api/equipos/personas", get(ver_personas).post(alta))
        .route("/api/equipos/personas/{id}", put(cambiar_persona))
        .route("/api/equipos/personas/{id}/invitacion", post(invitar))
        .route("/api/equipos/proyectos", get(ver_proyectos).post(crear_proyecto))
        .route("/api/equipos/proyectos/{id}", put(cambiar_proyecto))
        .route("/api/equipos/proyectos/{id}/miembros", get(miembros::ver).post(miembros::anadir))
        .route("/api/equipos/proyectos/{id}/miembros/{persona}", put(miembros::cambiar).delete(miembros::quitar))
        .route("/api/equipos/registro", get(registro))
        .route("/api/equipos/servidor", get(servidor))
        .route("/p/{id}", any(barra))
        .route("/p/{id}/", any(proyecto))
        .route("/p/{id}/{*resto}", any(proyecto))
        .fallback(|| async { Fallo(StatusCode::NOT_FOUND, "No existe esa ruta.".into()) })
        .layer(middleware::from_fn_with_state(e.clone(), seguridad))
        .with_state(e)
}

// ------------------------------------------------------------------ la puerta

fn cookie(h: &HeaderMap) -> String {
    h.get_all(header::COOKIE).iter().filter_map(|v| v.to_str().ok()).flat_map(|v| v.split(';')).filter_map(|p| p.trim().split_once('=')).find(|(k, _)| *k == COOKIE).map(|(_, v)| v.to_string()).unwrap_or_default()
}

/// Lo que se puede pedir sin haber entrado: entrar y saber si se está dentro.
const SIN_SESION: &[&str] = &["/api/equipos/yo", "/api/equipos/entrar", "/api/equipos/invitacion"];

async fn seguridad(State(e): St, mut req: Request, next: Next) -> Response {
    let host = req.headers().get(header::HOST).and_then(|v| v.to_str().ok()).map(String::from).or_else(|| req.uri().authority().map(|a| a.to_string())).unwrap_or_default();
    if host.is_empty() || !web::host_permitido(&host, &e.ajustes.nombres) {
        return Fallo(StatusCode::FORBIDDEN, format!("Host no permitido: {host}")).into_response();
    }
    let ruta = req.uri().path().to_string();
    let api = ruta.contains("/api/");
    // la extensión del navegador trae su clave en vez de una sesión, y solo sirve para guardar referencias en ese proyecto
    let suya = ruta.strip_prefix("/p/").and_then(|r| r.split_once('/')).filter(|(_, r)| crate::navegador::es_suya(&format!("/{r}"))).map(|(id, _)| id.parse::<i64>().unwrap_or(0));
    let con_clave = match suya {
        Some(id) => match de_la_extension(&e, id, req.headers()).await {
            Ok((paso, p)) => {
                req.extensions_mut().insert(paso);
                Some(p)
            }
            Err(x) => return x.into_response(),
        },
        None => None,
    };
    if let Some(no) = con_clave.is_none().then(|| web::de_otra_web(&req, &host)).flatten() {
        return no;
    }
    let token = cookie(req.headers());
    let quien = if con_clave.is_some() { con_clave } else if token.is_empty() { None } else { e.bd(move |c| personas::de_sesion(c, &token)).await.unwrap_or(None) };
    let pide = (api && !SIN_SESION.contains(&ruta.as_str())) || ruta.starts_with("/p/");
    if pide && quien.is_none() {
        // una página se lleva a la entrada; una petición recibe la respuesta de siempre
        return if api || req.method() != Method::GET { sin_sesion() } else { Redirect::to("/").into_response() };
    }
    let metodo = req.method().clone();
    let patron = req.extensions().get::<MatchedPath>().map(|m| m.as_str().to_string()).filter(|m| m.starts_with("/api/"));
    if let Some(p) = quien.clone() {
        req.extensions_mut().insert(p);
    }
    let mut r = if ruta.starts_with("/api/equipos/") && de_administrar(&metodo, &ruta) && quien.as_ref().is_some_and(|p| !p.admin) {
        Fallo(StatusCode::FORBIDDEN, "Eso solo lo puede hacer quien administra el servidor.".into()).into_response()
    } else {
        next.run(req).await
    };
    if r.status() == StatusCode::FORBIDDEN {
        // dentro de un proyecto, la ruta la dice su puerta
        let patron = r.extensions().get::<rechazos::SinPermiso>().map(|x| x.0.clone()).or(patron);
        if let (Some(p), Some(x)) = (&quien, patron) {
            rechazos::anotar(&e, p, metodo.as_str(), &ruta, &x).await;
        }
    }
    web::proteger(r.headers_mut(), api);
    if e.ajustes.con_tls() {
        r.headers_mut().insert(header::STRICT_TRANSPORT_SECURITY, HeaderValue::from_static("max-age=31536000"));
    }
    r
}

/// De quién es la clave, si vale en ese proyecto y la persona sigue activa. Que siga siendo miembro lo mira `proyecto`.
async fn de_la_extension(e: &Arc<Equipos>, id: i64, h: &HeaderMap) -> Res<(web::navegador::Paso, Persona)> {
    crate::navegador::credencial(h)?;
    let no = || Fallo(StatusCode::UNAUTHORIZED, crate::navegador::claves::MALA.into());
    let app = e.app(id).ok_or_else(no)?;
    let (paso, persona) = web::navegador::puerta(&app, h).await?;
    Ok((paso, e.bd(move |c| personas::activa(c, persona)).await?.ok_or_else(no)?))
}

fn sin_sesion() -> Response {
    (StatusCode::UNAUTHORIZED, Json(json!({"error": "Entra para continuar.", "login": true}))).into_response()
}

/// Todo lo de `/api/equipos/` es de quien administra, menos lo propio y las personas de un proyecto (que miran su permiso).
fn de_administrar(m: &Method, ruta: &str) -> bool {
    let r = ruta.trim_start_matches("/api/equipos/");
    !(matches!(r, "yo" | "entrar" | "invitacion" | "salir" | "clave") || (r.starts_with("proyectos/") && r.contains("/miembros")) || (*m == Method::GET && r.is_empty()))
}

/// La cookie solo viaja cifrada salvo en este mismo equipo.
fn con_cookie(e: &Equipos, h: &HeaderMap, token: Option<&str>, v: Value) -> Response {
    let host = h.get(header::HOST).and_then(|v| v.to_str().ok()).unwrap_or("");
    let segura = if e.ajustes.con_tls() || !web::host_permitido(host, &[]) { "; Secure" } else { "" };
    let (valor, dura) = token.map(|t| (t, personas::DURACION)).unwrap_or(("", 0));
    let mut r = Json(v).into_response();
    if let Ok(c) = HeaderValue::from_str(&format!("{COOKIE}={valor}; Path=/; HttpOnly; SameSite=Strict; Max-Age={dura}{segura}")) {
        r.headers_mut().insert(header::SET_COOKIE, c);
    }
    r
}

pub(super) async fn anotar(e: &Arc<Equipos>, persona: &str, accion: &'static str, ruta: String, detalle: Value) {
    debug_assert!(ANOTADAS.contains(&accion) || auditoria::ACCIONES.iter().any(|a| a.2 == accion), "acción sin nombre en inglés: {accion}");
    let (p, d) = (persona.to_string(), if detalle.is_null() { String::new() } else { detalle.to_string() });
    if let Err(x) = e.bd(move |c| Ok(auditoria::anotar(c, &p, accion, &ruta, &d)?)).await {
        log("AVISO", &format!("No se pudo anotar en el registro del servidor: {}", x.1));
    }
}

#[derive(Deserialize)]
struct Entrar {
    correo: String,
    clave: String,
}

type De = Option<Extension<ConnectInfo<freno::DeDonde>>>;

async fn entrar(State(e): St, de: De, h: HeaderMap, Json(x): Json<Entrar>) -> Res<Response> {
    let desde = freno::direccion(de.map(|x| x.0 .0), &h, &e.ajustes.proxy);
    let _turno = e.turnos.acquire().await.map_err(|x| Fallo(StatusCode::SERVICE_UNAVAILABLE, x.to_string()))?;
    let correo: String = x.correo.trim().chars().take(254).collect();
    let origen = desde.clone();
    match e.bd(move |c| personas::entrar(c, &x.correo, &x.clave, &desde)).await? {
        Ok((p, t)) => {
            anotar(&e, &p.nombre, "Entrar en el servidor", String::new(), Value::Null).await;
            Ok(con_cookie(&e, &h, Some(&t), json!({"ok": true})))
        }
        Err(()) => {
            rechazos::entrada(&e, &origen, &correo).await;
            Err(Fallo(StatusCode::UNAUTHORIZED, "El correo o la contraseña no son correctos.".into()))
        }
    }
}

#[derive(Deserialize)]
struct Acepta {
    codigo: String,
    clave: String,
}

async fn aceptar(State(e): St, h: HeaderMap, Json(x): Json<Acepta>) -> Res<Response> {
    let _turno = e.turnos.acquire().await.map_err(|x| Fallo(StatusCode::SERVICE_UNAVAILABLE, x.to_string()))?;
    let (p, t) = e.bd(move |c| personas::aceptar(c, &x.codigo, &x.clave)).await?;
    e.sin_claves(p.id).await;
    anotar(&e, &p.nombre, "Poner la contraseña con una invitación", String::new(), Value::Null).await;
    Ok(con_cookie(&e, &h, Some(&t), json!({"ok": true})))
}

async fn salir(State(e): St, Extension(p): Yo, h: HeaderMap) -> Res<Response> {
    let t = cookie(&h);
    e.bd(move |c| personas::salir(c, &t)).await?;
    anotar(&e, &p.nombre, "Salir del servidor", String::new(), Value::Null).await;
    Ok(con_cookie(&e, &h, None, json!({"ok": true})))
}

#[derive(Deserialize)]
struct Clave {
    actual: String,
    nueva: String,
}

async fn clave(State(e): St, Extension(p): Yo, de: De, h: HeaderMap, Json(x): Json<Clave>) -> Res<Response> {
    let _turno = e.turnos.acquire().await.map_err(|x| Fallo(StatusCode::SERVICE_UNAVAILABLE, x.to_string()))?;
    let (id, desde) = (p.id, freno::direccion(de.map(|x| x.0 .0), &h, &e.ajustes.proxy));
    let t = e.bd(move |c| personas::cambiar_clave(c, id, &x.actual, &x.nueva, &desde)).await?;
    e.sin_claves(id).await;
    anotar(&e, &p.nombre, "Cambiar su contraseña", String::new(), Value::Null).await;
    Ok(con_cookie(&e, &h, Some(&t), json!({"ok": true})))
}

async fn yo(State(e): St, p: Option<Yo>) -> J {
    let Some(Extension(p)) = p else { return Ok(Json(json!({"dentro": false}))) };
    let id = p.id;
    let mios = e.bd(move |c| super::de_persona(c, id)).await?;
    Ok(Json(json!({"dentro": true, "persona": {"id": p.id, "nombre": p.nombre, "correo": p.correo, "admin": p.admin}, "proyectos": mios, "version": crate::VERSION, "papeles": permisos::ROLES, "permisos": permisos::PERMISOS})))
}

// ------------------------------------------------------------------ las páginas

/// La página de entrada, con los mismos iconos que el resto.
async fn portada(h: HeaderMap) -> Response {
    let indice = web::al_dia("/", web::INDICE);
    let iconos = indice.split_once("<svg class=\"sprite\"").and_then(|x| x.1.split_once("</defs>\n</svg>")).map(|x| format!("<svg class=\"sprite\"{}</defs>\n</svg>", x.0)).unwrap_or_default();
    let pagina = web::al_dia("/equipos.html", include_str!("../../web/equipos.html")).replacen("<!--iconos-->", &iconos, 1);
    estatico(&h, pagina, "text/html; charset=utf-8")
}

async fn barra(Ruta(id): Ruta<i64>) -> Redirect {
    Redirect::to(&format!("/p/{id}/"))
}

/// La interfaz pide «/api/…» y «/js/…»: dentro de un proyecto, esas direcciones llevan delante el proyecto.
fn dentro_de(texto: &str, base: &str, html: bool) -> String {
    if html {
        return texto.replace("=\"/", &format!("=\"{base}/"));
    }
    texto.replace("/api/", &format!("{base}/api/")).replace(&format!("{base}/api/equipos/"), "/api/equipos/").replace("'/idiomas/", &format!("'{base}/idiomas/"))
}

async fn proyecto(State(e): St, Extension(p): Yo, req: Request) -> Response {
    let entera = req.uri().path_and_query().map(|x| x.as_str().to_string()).unwrap_or_default();
    let resto = entera.strip_prefix("/p/").unwrap_or("");
    let (numero, resto) = resto.split_at(resto.find('/').unwrap_or(resto.len()));
    // no se distingue «no existe» de «no es tuyo»
    let no_hay = || Fallo(StatusCode::NOT_FOUND, "No existe ese proyecto, o no estás en él.".into()).into_response();
    let Ok(id) = numero.parse::<i64>() else { return no_hay() };
    let persona = p.id;
    let miembro = match e.bd(move |c| super::miembro(c, id, persona)).await {
        Ok(Some(m)) => m,
        Ok(None) => return no_hay(),
        Err(x) => return x.into_response(),
    };
    let (camino, base) = (resto.split('?').next().unwrap_or(""), format!("/p/{id}"));
    if camino == "/" {
        let lengua = e.app(id).map(|a| a.cfg().idioma).filter(|i| !i.is_empty()).map(|i| format!(" data-idioma=\"{i}\"")).unwrap_or_default();
        let t = dentro_de(&web::al_dia("/", web::INDICE), &base, true).replacen("<html lang=\"es\"", &format!("<html lang=\"es\" data-proyecto=\"{id}\"{lengua}"), 1);
        return estatico(req.headers(), t, "text/html; charset=utf-8");
    }
    if let Some((ruta, contenido, tipo)) = web::ARCHIVOS.iter().find(|a| a.0 == camino) {
        let t = web::al_dia(ruta, contenido);
        let t = if tipo.starts_with("text/javascript") { dentro_de(&t, &base, false) } else { t.into_owned() };
        return estatico(req.headers(), t, tipo);
    }
    // quien no tiene «Datos del estudio» entra por otras: no ven lo de los participantes, tampoco lo que dejan trabajando. Y quien
    // codifica una entrevista a ciegas, por las suyas cuando escribe o pregunta (lo que solo lee lo tapa `mirada`)
    let lee = matches!(*req.method(), Method::GET | Method::HEAD);
    let nombre = p.nombre.clone();
    let apartadas = if !miembro.permisos.contains(&"datos") {
        Some(("", if lee { &[] } else { super::participantes::escribe(camino) }))
    } else if lee || camino.starts_with("/api/codigos/segundas") {
        None
    } else {
        let (Some(app), quien) = (e.app(id), nombre.clone()) else { return no_hay() };
        match app.bd(move |c| Ok(super::mirada::codifica(c, &quien)?)).await {
            Ok(si) => si.then(|| (nombre.as_str(), super::mirada::escribe_a_ciegas(camino))),
            Err(x) => return x.into_response(),
        }
    };
    let Some(rutas) = e.rutas(id, apartadas) else { return no_hay() };
    // una petición nueva: lo único que pasa de fuera es el método, la dirección, las cabeceras y el cuerpo
    let (partes, cuerpo) = req.into_parts();
    let Ok(destino) = resto.parse::<Uri>() else { return malo("Dirección no válida.").into_response() };
    let mut nueva = Request::new(Body::new(cuerpo));
    *nueva.method_mut() = partes.method.clone();
    *nueva.uri_mut() = destino;
    *nueva.headers_mut() = partes.headers;
    nueva.headers_mut().remove(header::COOKIE);
    if let Some(paso) = partes.extensions.get::<web::navegador::Paso>() {
        nueva.extensions_mut().insert(paso.clone());
    }
    nueva.extensions_mut().insert(Quien { persona: p, miembro });
    nueva.extensions_mut().insert(Libro { proyecto: id, choques: e.choques.clone() });
    let r = rutas.oneshot(nueva).await.unwrap_or_else(|x| match x {});
    // lo que saca del servidor el proyecto entero o puede deshacer su historia queda también en el registro del servidor
    let sensible = match (partes.method.as_str(), camino) {
        ("POST", c) if c.starts_with("/api/respaldos/") && c.ends_with("/restaurar") => Some("Restaurar una copia de seguridad"),
        ("GET", c) if c.starts_with("/api/respaldos/") => Some("Descargar una copia de seguridad"),
        ("POST", "/api/paquete") => Some("Descargar el paquete reproducible"),
        _ => None,
    };
    if let Some(accion) = sensible.filter(|_| r.status().is_success()) {
        anotar(&e, &nombre, accion, format!("{base}{camino}"), Value::Null).await;
    }
    r
}

// ------------------------------------------------------------------ administración

async fn ver_personas(State(e): St) -> J {
    Ok(Json(json!({"personas": e.bd(|c| personas::todas(c)).await?})))
}

#[derive(Deserialize)]
struct Alta {
    nombre: String,
    correo: String,
    #[serde(default)]
    admin: bool,
}

async fn alta(State(e): St, Extension(yo): Yo, Json(x): Json<Alta>) -> J {
    let detalle = json!({"nombre": x.nombre, "correo": x.correo, "administra": x.admin});
    let (id, codigo) = e
        .bd(move |c| {
            let tx = c.transaction()?;
            let id = personas::crear(&tx, &x.nombre, &x.correo, x.admin)?;
            let t = personas::invitar(&tx, id)?;
            tx.commit()?;
            Ok((id, t))
        })
        .await?;
    anotar(&e, &yo.nombre, "Dar de alta a una persona", format!("persona {id}"), detalle).await;
    Ok(Json(json!({"id": id, "invitacion": codigo, "dias": personas::INVITACION / 86_400})))
}

async fn invitar(State(e): St, Extension(yo): Yo, Ruta(id): Ruta<i64>) -> J {
    let (codigo, p) = e.bd(move |c| Ok((personas::invitar(c, id)?, personas::una(c, id)?))).await?;
    anotar(&e, &yo.nombre, "Crear otra invitación para una persona", format!("persona {id}"), json!({"nombre": p.nombre})).await;
    Ok(Json(json!({"id": id, "invitacion": codigo, "dias": personas::INVITACION / 86_400})))
}

#[derive(Deserialize)]
struct CambioPersona {
    activa: Option<bool>,
    admin: Option<bool>,
}

async fn cambiar_persona(State(e): St, Extension(yo): Yo, Ruta(id): Ruta<i64>, Json(x): Json<CambioPersona>) -> J {
    let detalle = json!({"activa": x.activa, "administra": x.admin});
    let p = e
        .bd(move |c| {
            let tx = c.transaction()?;
            if let Some(a) = x.activa {
                personas::activar(&tx, id, a)?;
            }
            if let Some(a) = x.admin {
                personas::hacer_admin(&tx, id, a)?;
            }
            let p = personas::una(&tx, id)?;
            tx.commit()?;
            Ok(p)
        })
        .await?;
    if x.activa == Some(false) {
        e.sin_claves(id).await;
    }
    anotar(&e, &yo.nombre, "Cambiar el acceso de una persona", format!("persona {id} · {}", p.nombre), detalle).await;
    ver_personas(State(e)).await
}

async fn ver_proyectos(State(e): St) -> J {
    Ok(Json(json!({"proyectos": e.bd(|c| super::todos(c)).await?})))
}

#[derive(Deserialize)]
struct Nuevo {
    nombre: String,
    /// Quién lo dirige: sin nadie dentro, nadie podría abrirlo.
    direccion: i64,
}

async fn crear_proyecto(State(e): St, Extension(yo): Yo, Json(x): Json<Nuevo>) -> J {
    let detalle = json!({"nombre": x.nombre, "direccion": x.direccion});
    let id = e
        .bd(move |c| {
            let tx = c.transaction()?;
            let id = super::crear_proyecto(&tx, &x.nombre)?;
            super::poner_miembro(&tx, id, x.direccion, "direccion", None, None)?;
            tx.commit()?;
            Ok(id)
        })
        .await?;
    abrir(&e, id).await?;
    anotar(&e, &yo.nombre, "Crear un proyecto", format!("proyecto {id}"), detalle).await;
    Ok(Json(json!({"id": id})))
}

async fn abrir(e: &Arc<Equipos>, id: i64) -> Res<()> {
    // las tareas de fondo se lanzan desde aquí: hace falta estar dentro del servidor
    let e = e.clone();
    tokio::spawn(async move { e.abrir_proyecto(id) }).await.map_err(|x| Fallo(StatusCode::INTERNAL_SERVER_ERROR, x.to_string()))?.map_err(|x| Fallo(StatusCode::INTERNAL_SERVER_ERROR, x))
}

#[derive(Deserialize)]
struct CambioProyecto {
    nombre: String,
    #[serde(default)]
    archivado: bool,
}

/// Archivar cierra el proyecto a todo el mundo sin borrar nada.
async fn cambiar_proyecto(State(e): St, Extension(yo): Yo, Ruta(id): Ruta<i64>, Json(x): Json<CambioProyecto>) -> J {
    let (detalle, archivado) = (json!({"nombre": x.nombre, "archivado": x.archivado}), x.archivado);
    e.bd(move |c| super::cambiar_proyecto(c, id, &x.nombre, x.archivado)).await?;
    if archivado { e.cerrar_proyecto(id) } else { abrir(&e, id).await? }
    anotar(&e, &yo.nombre, "Cambiar un proyecto", format!("proyecto {id}"), detalle).await;
    ver_proyectos(State(e)).await
}

// ------------------------------------------------------------------ el registro y el estado del servidor

#[derive(Deserialize, Default)]
#[serde(default)]
struct Pagina {
    q: String,
    antes: i64,
}

async fn registro(State(e): St, Query(p): Query<Pagina>) -> J {
    Ok(Json(e.bd(move |c| Ok(json!({"anotaciones": auditoria::listar(c, &p.q, p.antes, 100)?, "estado": auditoria::comprobar(c)?}))).await?))
}

async fn servidor(State(e): St) -> J {
    let e2 = e.clone();
    let comprobado = tokio::task::spawn_blocking(move || super::ordenes::comprobar(&e2)).await.map_err(|x| Fallo(StatusCode::INTERNAL_SERVER_ERROR, x.to_string()))?;
    Ok(Json(json!({"comprobaciones": comprobado.into_iter().map(|(n, estado, d)| json!({"nombre": n, "estado": estado, "detalle": d})).collect::<Vec<_>>()})))
}
