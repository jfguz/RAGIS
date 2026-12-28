//! Los estilos que se pueden elegir: los que trae RAGIS y los que añade la persona.
use super::*;
use crate::util::{malo, Res};

/// Los propios se guardan en `estilos/` dentro de la carpeta de datos. Su clave empieza por este prefijo.
const PROPIO: &str = "propio:";

/// Todos: (clave, nombre, ¿lo puso la persona?)
pub fn todos(datos: &Path) -> Vec<(String, String, bool)> {
    let mut v: Vec<_> = ESTILOS.iter().map(|e| (e.0.to_string(), e.1.to_string(), false)).collect();
    let mut propios: Vec<_> = std::fs::read_dir(datos.join("estilos")).into_iter().flatten().flatten().filter_map(|f| f.file_name().to_str()?.strip_suffix(".csl").map(|n| format!("{PROPIO}{n}"))).filter_map(|id| abrir(datos, &id).ok().map(|e| (e.id, e.nombre, true))).collect();
    propios.sort_by(|a, b| a.1.cmp(&b.1));
    v.extend(propios);
    v
}

pub(super) fn nombre_seguro(n: &str) -> bool {
    !n.is_empty() && n.len() <= 120 && n.chars().all(|c| c.is_ascii_alphanumeric() || matches!(c, '-' | '_' | '.')) && !n.starts_with('.')
}

pub fn abrir(datos: &Path, id: &str) -> Res<Estilo> {
    if let Some(n) = id.strip_prefix(PROPIO).filter(|n| nombre_seguro(n)) {
        let xml = std::fs::read_to_string(datos.join("estilos").join(format!("{n}.csl"))).map_err(|_| malo("Ese estilo ya no está."))?;
        let csl = leer_csl(datos, &xml)?;
        return Ok(Estilo::nuevo(id.into(), csl.info.title.value.clone(), csl));
    }
    let (id, nombre, csl) = ESTILOS.iter().find(|e| e.0 == id).ok_or_else(|| malo(format!("No conozco el estilo «{id}».")))?;
    let Some(Style::Independent(csl)) = ArchivedStyle::by_name(csl).map(ArchivedStyle::get) else { return Err(malo(format!("Falta la definición del estilo «{id}»."))) };
    Ok(Estilo::nuevo(id.to_string(), nombre.to_string(), csl))
}

fn en_bruto(xml: &str) -> Res<Style> {
    revisar::revisar(xml)?;
    revisar::con_pila(|| Style::from_xml(xml)).map_err(|_| malo("Ese archivo no es un estilo CSL que se pueda leer."))
}

const EN_ZOTERO: &str = "http://www.zotero.org/styles/";

fn incluido(nombre: &str) -> Option<IndependentStyle> {
    match ArchivedStyle::by_id(&format!("{EN_ZOTERO}{nombre}")).map(ArchivedStyle::get) {
        Some(Style::Independent(e)) => Some(e),
        _ => None,
    }
}

/// El nombre del estilo al que remite, si solo dice «igual que este otro» y ese otro no viene con RAGIS.
pub(super) fn remite(xml: &str) -> Res<Option<String>> {
    let Style::Dependent(d) = en_bruto(xml)? else { return Ok(None) };
    Ok(Some(ultimo(&d.parent_link.href).to_string()).filter(|p| incluido(p).is_none()))
}

fn ultimo(direccion: &str) -> &str {
    direccion.rsplit('/').next().unwrap_or(direccion)
}

/// Un archivo CSL. Muchos de los de Zotero solo dicen «igual que este otro»: ese otro viene incluido o se bajó con él.
pub(super) fn leer_csl(datos: &Path, xml: &str) -> Res<IndependentStyle> {
    let d = match en_bruto(xml)? {
        Style::Independent(mut e) => {
            nombres::poner(&mut e);
            return Ok(e);
        }
        Style::Dependent(d) => d,
    };
    let padre = ultimo(&d.parent_link.href);
    let bajado = || {
        let xml = std::fs::read_to_string(repositorio::padre(datos, padre)).ok().filter(|_| nombre_seguro(padre))?;
        match en_bruto(&xml) {
            Ok(Style::Independent(e)) => Some(e),
            _ => None,
        }
    };
    let mut e = incluido(padre).or_else(bajado).ok_or_else(|| malo(format!("Ese estilo solo remite a otro: «{padre}». Búscalo por el nombre de la revista, o baja y añade ese.")))?;
    e.info.title = d.info.title;
    nombres::poner(&mut e);
    Ok(e)
}

pub fn guardar(datos: &Path, archivo: &str, xml: &str) -> Res<Estilo> {
    let csl = leer_csl(datos, xml)?;
    let n: String = archivo.trim_end_matches(".csl").chars().map(|c| if c.is_ascii_alphanumeric() || matches!(c, '-' | '_') { c } else { '-' }).take(100).collect();
    let e = Estilo::nuevo(format!("{PROPIO}{n}"), csl.info.title.value.clone(), csl);
    // se prueba con una obra: mejor saber ahora que no sirve
    let prueba = Referencia { titulo: "Obra".into(), autores: "Prueba, Ana".into(), anio: Some(2020), revista: "Revista".into(), ..Default::default() };
    let r = e.escribir(&[prueba], &[vec![Citada::default()]], "es");
    if !nombre_seguro(&n) || r.lista.first().is_none_or(|x| !x.0.contains("Prueba") && !x.0.contains("PRUEBA")) {
        return Err(malo("Ese estilo no escribe bien los autores con el programa que usa RAGIS."));
    }
    repositorio::escribir(&datos.join("estilos").join(format!("{n}.csl")), xml)?;
    Ok(e)
}

pub fn quitar(datos: &Path, id: &str) -> Res<()> {
    let n = id.strip_prefix(PROPIO).filter(|n| nombre_seguro(n)).ok_or_else(|| malo("Los estilos incluidos no se quitan."))?;
    std::fs::remove_file(datos.join("estilos").join(format!("{n}.csl"))).map_err(|_| malo("Ese estilo ya no está."))
}
