//! El proyecto: de qué investigación es esta biblioteca, en qué países se hace y qué clase de datos maneja. De esa
//! declaración depende lo que puede salir del equipo. Una carpeta de datos, un proyecto.
use crate::config::{destino_aceptable, Config};
use crate::ia::{Destino, VETADO};
use crate::paquete::Firma;
use crate::util::{ahora, malo, Res};
use rusqlite::{params, Connection, OptionalExtension};
use serde::{Deserialize, Serialize};
use serde_json::Value;

pub const TIPOS: &[(&str, &str)] = &[
    ("cuantitativa", "Cuantitativa"),
    ("cualitativa", "Cualitativa"),
    ("mixta", "Mixta"),
    ("revision", "Revisión sistemática o de alcance"),
    ("instrumental", "Creación o validación de un instrumento"),
    ("teorica", "Teórica o documental"),
    ("otra", "Otra"),
];

/// Qué datos de personas maneja, y qué quiere decir cada opción.
pub const DATOS: &[(&str, &str, &str)] = &[
    ("ninguno", "Sin datos de personas", "Solo literatura, documentos públicos o teoría."),
    ("anonimos", "Datos anónimos", "Nadie, ni tú, puede volver a saber de quién es cada dato."),
    ("identificables", "Datos identificables", "Nombres, voces, correos, o códigos que se pueden volver a unir a una persona. Lo seudonimizado cuenta como identificable."),
];

#[derive(Clone, Debug, Default, Serialize, Deserialize, PartialEq)]
#[serde(default)]
pub struct Proyecto {
    pub nombre: String,
    pub pregunta: String,
    pub tipo: String,
    /// Diseño, con palabras de la persona.
    pub enfoque: String,
    /// Códigos de país (UY, AR, ES…).
    pub paises: Vec<String>,
    pub datos: String,
    /// Con datos identificables: ¿se permiten modelos de fuera?
    pub externos: bool,
    /// Guardar en el libro de la IA lo que recibió y respondió. `None`: sí, salvo con datos identificables.
    pub guardar_textos: Option<bool>,
    pub declarado: Option<i64>,
}

impl Proyecto {
    pub fn guarda_textos(&self) -> bool {
        self.guardar_textos.unwrap_or(self.datos != "identificables")
    }
}

/// Por qué no se puede enviar nada a `d`. `None`: se puede.
pub fn veto(p: &Proyecto, c: &Config, d: &Destino) -> Option<String> {
    if !d.externo {
        return None;
    }
    let razon = if c.modo_sin_red {
        "está puesto el modo sin red. Se quita en «Ajustes».".into()
    } else if p.datos.is_empty() {
        "antes hay que declarar qué datos maneja la investigación, en «Proyecto».".into()
    } else if p.datos == "identificables" && !p.externos {
        "el proyecto tiene datos identificables y solo permite modelos de este equipo. Se cambia en «Proyecto».".into()
    } else if !c.ia_aceptados.contains_key(&destino_aceptable(d)) {
        format!("falta que aceptes enviar texto a {} ({}). Se hace en «Ajustes», «Modelos».", d.nombre(), d.url)
    } else {
        return None;
    };
    Some(format!("{VETADO}: {razon}"))
}

pub fn leer(con: &Connection) -> rusqlite::Result<Proyecto> {
    let p = con
        .query_row("SELECT nombre, pregunta, tipo, enfoque, paises, datos, externos, declarado, extra FROM proyecto WHERE id=1", [], |r| {
            let extra: Value = serde_json::from_str(&r.get::<_, String>(8)?).unwrap_or_default();
            Ok(Proyecto {
                nombre: r.get(0)?,
                pregunta: r.get(1)?,
                tipo: r.get(2)?,
                enfoque: r.get(3)?,
                paises: serde_json::from_str(&r.get::<_, String>(4)?).unwrap_or_default(),
                datos: r.get(5)?,
                externos: r.get(6)?,
                declarado: r.get(7)?,
                guardar_textos: extra["guardar_textos"].as_bool(),
            })
        })
        .optional()?;
    Ok(p.unwrap_or_default())
}

fn extra(con: &Connection) -> rusqlite::Result<Value> {
    let t: Option<String> = con.query_row("SELECT extra FROM proyecto WHERE id=1", [], |r| r.get(0)).optional()?;
    Ok(t.and_then(|t| serde_json::from_str(&t).ok()).filter(Value::is_object).unwrap_or_else(|| serde_json::json!({})))
}

/// Quién firma el paquete reproducible, con qué licencia y cómo se describe.
pub fn firma(con: &Connection) -> rusqlite::Result<Firma> {
    Ok(serde_json::from_value(extra(con)?["firma"].take()).unwrap_or_default())
}

pub fn guardar_firma(con: &Connection, f: Firma) -> Res<Firma> {
    let f = f.revisada()?;
    let mut x = extra(con)?;
    x["firma"] = serde_json::to_value(&f).unwrap_or_default();
    con.execute("INSERT INTO proyecto(id, extra, creado, modificado) VALUES (1,?1,?2,?2) ON CONFLICT(id) DO UPDATE SET extra=?1, modificado=?2", params![x.to_string(), ahora()])?;
    Ok(f)
}

pub fn guardar(con: &Connection, mut p: Proyecto) -> Res<Proyecto> {
    let corto = |s: &str, n: usize| s.trim().chars().take(n).collect::<String>();
    (p.nombre, p.pregunta, p.enfoque) = (corto(&p.nombre, 300), corto(&p.pregunta, 2000), corto(&p.enfoque, 500));
    if !p.tipo.is_empty() && !TIPOS.iter().any(|t| t.0 == p.tipo) {
        return Err(malo("Ese tipo de investigación no está en la lista."));
    }
    if !p.datos.is_empty() && !DATOS.iter().any(|t| t.0 == p.datos) {
        return Err(malo("Esa clase de datos no está en la lista."));
    }
    p.paises = p.paises.iter().map(|x| x.trim().to_uppercase()).filter(|x| x.len() == 2 && x.chars().all(|c| c.is_ascii_alphabetic())).collect();
    p.paises.dedup();
    if p.datos != "identificables" {
        p.externos = false; // el permiso es para ese caso: si vuelve a serlo, se decide otra vez
    }
    let antes = leer(con)?;
    if p.datos.is_empty() && !antes.datos.is_empty() {
        return Err(malo("La declaración de datos se puede cambiar, pero no borrar."));
    }
    p.declarado = if p.datos == antes.datos { antes.declarado } else { Some(ahora()) };
    let mut mas = extra(con)?;
    mas["guardar_textos"] = serde_json::json!(p.guardar_textos);
    con.execute(
        "INSERT INTO proyecto(id, nombre, pregunta, tipo, enfoque, paises, datos, externos, declarado, extra, creado, modificado) VALUES (1,?1,?2,?3,?4,?5,?6,?7,?8,?9,?10,?10)
         ON CONFLICT(id) DO UPDATE SET nombre=?1, pregunta=?2, tipo=?3, enfoque=?4, paises=?5, datos=?6, externos=?7, declarado=?8, extra=?9, modificado=?10",
        params![p.nombre, p.pregunta, p.tipo, p.enfoque, serde_json::to_string(&p.paises).unwrap_or_default(), p.datos, p.externos, p.declarado, mas.to_string(), ahora()],
    )?;
    Ok(p)
}

#[cfg(test)]
mod pruebas {
    use super::*;

    #[test]
    fn nada_sale_sin_declarar_y_aceptar() {
        let mut c = Config { ia_proveedor: "anthropic".into(), ..Default::default() };
        c.ia_modelos.insert("anthropic".into(), "claude-x".into());
        let (d, m) = c.destino();
        assert!(d.externo && m == "claude-x" && d.url == "https://api.anthropic.com");
        let mut p = Proyecto::default();
        let porque = |p: &Proyecto, c: &Config| veto(p, c, &c.destino().0).unwrap_or_default();
        assert!(porque(&p, &c).contains("declarar"));
        p.datos = "anonimos".into();
        assert!(porque(&p, &c).contains("falta que aceptes"));
        c.ia_aceptados.insert(destino_aceptable(&d), 1);
        assert_eq!(veto(&p, &c, &d), None);
        // los identificables cierran la puerta aunque el servicio ya estuviera aceptado
        p.datos = "identificables".into();
        assert!(porque(&p, &c).contains("identificables"));
        p.externos = true;
        assert_eq!(veto(&p, &c, &d), None);
        // otra dirección es otro destino, y lo local no pide permiso
        c.ia_direcciones.insert("anthropic".into(), "https://otra.ejemplo.org".into());
        assert!(porque(&p, &c).contains("falta que aceptes"));
        assert_eq!(veto(&Proyecto::default(), &c, &Config::default().destino().0), None);
        // un Ollama de otro equipo, o un modelo suyo que corre en la nube, también es salir
        assert!(Config { ollama: "http://192.168.1.9:11434".into(), ..Default::default() }.destino().0.externo);
        assert!(Config { modelo_chat: "gpt-oss:120b-cloud".into(), ..Default::default() }.destino().0.externo);
    }

    #[test]
    fn la_declaracion_no_se_borra_y_el_permiso_no_se_hereda() {
        let con = crate::db::de_prueba("proyecto");
        let p = guardar(&con, Proyecto { nombre: " Sentido ".into(), datos: "identificables".into(), externos: true, paises: vec!["uy".into(), "Francia".into()], ..Default::default() }).unwrap();
        assert!(p.nombre == "Sentido" && p.externos && p.declarado.is_some() && p.paises == ["UY"] && !p.guarda_textos());
        assert!(guardar(&con, Proyecto { datos: String::new(), ..p.clone() }).is_err());
        let q = guardar(&con, Proyecto { datos: "anonimos".into(), ..p }).unwrap();
        assert!(!q.externos && q.guarda_textos() && leer(&con).unwrap() == q);
    }
}
