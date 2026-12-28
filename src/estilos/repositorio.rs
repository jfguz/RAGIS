//! El repositorio oficial de estilos CSL (más de diez mil revistas; CC BY-SA 3.0). De internet solo se baja la lista de
//! nombres, cuando la persona la pide, y después el estilo que elija: lo que se busca no sale del equipo.
use super::propios::{leer_csl, nombre_seguro, remite};
use super::*;
use crate::util::{al_escribir, externo, malo, Res};
use serde_json::{json, Value};
use std::time::Duration;

const LISTA: &str = "https://www.zotero.org/styles-files/styles.json";
const ESTILOS_CSL: &str = "https://raw.githubusercontent.com/citation-style-language/styles/master";
/// La lista ocupa hoy unos 3 MB; un estilo, menos de 200 KB.
const TOPE: usize = 20 << 20;

impl Estilo {
    /// Su dirección en el repositorio: con ella lo conocen Zotero y Mendeley.
    pub fn direccion(&self) -> String {
        self.csl.info.id.clone()
    }
}

/// Una revista de la lista: (nombre del archivo, título, siglas, ¿remite a otro estilo?)
type Entrada = (String, String, String, bool);

fn guardada(datos: &Path) -> std::path::PathBuf {
    datos.join("estilos").join("repositorio.json")
}

/// Dónde se guardan los estilos a los que remiten otros.
pub(super) fn padre(datos: &Path, nombre: &str) -> std::path::PathBuf {
    datos.join("estilos").join("padres").join(format!("{nombre}.csl"))
}

pub(super) fn escribir(ruta: &Path, texto: &str) -> Res<()> {
    std::fs::create_dir_all(ruta.parent().unwrap_or(ruta)).and_then(|_| std::fs::write(ruta, texto)).map_err(|e| malo(al_escribir("el estilo", &e)))
}

async fn bajar(url: &str) -> Res<String> {
    use futures_util::StreamExt;
    let no = |_| externo("No se pudo llegar al repositorio de estilos. Comprueba la conexión y vuelve a intentarlo.");
    let cliente = reqwest::Client::builder().user_agent(concat!("RAGIS/", env!("CARGO_PKG_VERSION"), " (local research library)")).redirect(reqwest::redirect::Policy::none()).connect_timeout(Duration::from_secs(12)).timeout(Duration::from_secs(60)).build().map_err(no)?;
    let r = cliente.get(url).send().await.map_err(no)?;
    if !r.status().is_success() {
        return Err(externo(format!("El repositorio de estilos respondió {}.", r.status().as_u16())));
    }
    let (mut b, mut flujo) = (vec![], r.bytes_stream());
    while let Some(t) = flujo.next().await {
        b.extend_from_slice(&t.map_err(no)?);
        if b.len() > TOPE {
            return Err(externo("El repositorio de estilos mandó algo demasiado grande."));
        }
    }
    String::from_utf8(b).map_err(|_| externo("El repositorio de estilos mandó algo que no se entiende."))
}

/// De dónde se baja (en las pruebas, de un servidor de mentira).
fn sitio(variable: &str, normal: &str) -> String {
    std::env::var(variable).unwrap_or_else(|_| normal.to_string())
}

/// Baja la lista de nombres y la guarda, sin lo que no hace falta. Devuelve cuántos hay.
pub async fn actualizar(datos: &Path) -> Res<usize> {
    let v = resumir(&bajar(&sitio("RAGIS_CSL_LISTA", LISTA)).await?)?;
    escribir(&guardada(datos), &serde_json::to_string(&v).unwrap_or_default())?;
    Ok(v.len())
}

fn resumir(texto: &str) -> Res<Vec<Entrada>> {
    let v: Vec<Value> = serde_json::from_str(texto).map_err(|_| externo("El repositorio de estilos mandó algo que no se entiende."))?;
    let s = |x: &Value, k: &str| x[k].as_str().unwrap_or("").trim().to_string();
    let v: Vec<Entrada> = v.iter().map(|x| (s(x, "name"), s(x, "title"), s(x, "titleShort"), x["dependent"].as_i64() == Some(1))).filter(|x| nombre_seguro(&x.0) && !x.1.is_empty()).collect();
    if v.is_empty() {
        return Err(externo("El repositorio de estilos mandó algo que no se entiende."));
    }
    Ok(v)
}

fn lista(datos: &Path) -> Option<(Vec<Entrada>, i64)> {
    let ruta = guardada(datos);
    let v = serde_json::from_str(&std::fs::read_to_string(&ruta).ok()?).ok()?;
    let dias = ruta.metadata().and_then(|m| m.modified()).ok().and_then(|m| m.elapsed().ok()).map_or(0, |d| d.as_secs() as i64 / 86_400);
    Some((v, dias))
}

/// Busca por el nombre de la revista, sin tildes ni mayúsculas. `falta` si todavía no se ha bajado la lista.
pub fn buscar(datos: &Path, que: &str) -> Value {
    let Some((v, dias)) = lista(datos) else { return json!({"falta": true, "estilos": []}) };
    let que = crate::texto::normalizar(que);
    let palabras: Vec<&str> = que.split_whitespace().collect();
    let mut hallados: Vec<(u8, usize, &Entrada)> = v
        .iter()
        .filter(|_| !palabras.is_empty())
        .filter_map(|e| {
            let (titulo, siglas) = (crate::texto::normalizar(&e.1), crate::texto::normalizar(&e.2));
            let todo = format!(" {titulo} {siglas} {}", e.0.replace('-', " "));
            let puesto = if titulo == que || siglas == que {
                0
            } else if titulo.starts_with(&que) {
                1
            } else if palabras.iter().all(|p| todo.contains(&format!(" {p}"))) {
                2
            } else if palabras.iter().all(|p| todo.contains(p)) {
                3
            } else {
                return None;
            };
            Some((puesto, titulo.len(), e))
        })
        .collect();
    hallados.sort_by(|a, b| (a.0, a.1, &a.2 .1).cmp(&(b.0, b.1, &b.2 .1)));
    json!({"falta": false, "dias": dias, "total": v.len(), "hallados": hallados.len(), "estilos": hallados.iter().take(30).map(|(_, _, e)| json!({"nombre": e.0, "titulo": e.1, "siglas": e.2})).collect::<Vec<_>>()})
}

/// Baja el estilo elegido y, si solo remite a otro que RAGIS no tiene, también ese. Se guardan tal como vienen.
pub async fn elegir(datos: &Path, nombre: &str) -> Res<Estilo> {
    let (v, _) = lista(datos).ok_or_else(|| malo("Falta la lista de revistas: bájala primero."))?;
    let e = v.iter().find(|e| e.0 == nombre).ok_or_else(|| malo("Ese estilo no está en la lista de revistas."))?;
    let base = sitio("RAGIS_CSL", ESTILOS_CSL);
    let xml = bajar(&format!("{base}/{}{nombre}.csl", if e.3 { "dependent/" } else { "" })).await?;
    if let Some(p) = remite(&xml)?.filter(|p| nombre_seguro(p)) {
        let suyo = bajar(&format!("{base}/{p}.csl")).await?;
        leer_csl(datos, &suyo)?;
        escribir(&padre(datos, &p), &suyo)?;
    }
    guardar(datos, nombre, &xml)
}

#[cfg(test)]
mod pruebas {
    use super::*;

    #[test]
    fn busca_en_la_lista_guardada() {
        let datos = std::env::temp_dir().join(format!("rr-csl-{}", crate::util::unico()));
        assert_eq!(buscar(&datos, "algo")["falta"], true);
        let v = resumir(r#"[{"name":"cancer-cell","title":"Cancer Cell","dependent":1},{"name":"cell","title":"Cell","dependent":0},{"name":"revista-espanola-de-cardiologia","title":"Revista Española de Cardiología","titleShort":"REC","dependent":1},{"name":"../malo","title":"Malo","dependent":0},{"name":"cellular-x","title":"Cellular X","dependent":0}]"#).unwrap();
        assert_eq!(v.len(), 4, "el nombre con barras no se admite");
        escribir(&guardada(&datos), &serde_json::to_string(&v).unwrap()).unwrap();
        let de = |q: &str| buscar(&datos, q)["estilos"].as_array().unwrap().iter().map(|x| x["nombre"].as_str().unwrap().to_string()).collect::<Vec<_>>();
        assert_eq!(de("CELL"), ["cell", "cellular-x", "cancer-cell"]);
        assert_eq!((de("cardiologia española"), de("rec")[0].as_str()), (vec!["revista-espanola-de-cardiologia".to_string()], "revista-espanola-de-cardiologia"));
        assert!(de("nada parecido").is_empty() && de("  ").is_empty() && resumir("{}").is_err() && resumir("[]").is_err());
        let _ = std::fs::remove_dir_all(datos);
    }
}
