//! Qué puede hacer cada persona en un proyecto. Cada ruta de la API pide uno o varios permisos; la que no está aquí se niega.

/// Id, nombre y qué permite. «Leer» no está: lo tiene quien pertenece al proyecto.
pub const PERMISOS: [(&str, &str, &str); 9] = [
    ("biblioteca", "Biblioteca", "Añadir, corregir y quitar artículos y referencias, y buscar en bases científicas"),
    ("analizar", "Análisis de la literatura", "Recortes, códigos, notas, matrices, escalas, metaanálisis y mapas"),
    ("revision", "Revisión sistemática", "Cribar, juzgar el riesgo de sesgo y resolver desacuerdos"),
    ("escribir", "Escritura", "El plan de la investigación, los borradores y las respuestas a revisores"),
    ("datos", "Datos del estudio", "Ver y analizar las tablas con respuestas de participantes y sus entrevistas"),
    ("ia", "Modelos de IA", "Preguntar a la biblioteca y pedir propuestas al modelo"),
    ("exportar", "Sacar archivos", "Descargar informes, tablas, referencias y paquetes"),
    ("ajustes", "Ajustes del proyecto", "Modelo, claves, copias de seguridad y archivo de auditoría"),
    ("equipo", "Personas", "Añadir personas al proyecto y cambiar sus permisos"),
];

/// Id, nombre y permisos de partida. El administrador y quien tenga «Personas» los cambian en cada persona.
pub const ROLES: [(&str, &str, &[&str]); 6] = [
    ("direccion", "Dirección", &["biblioteca", "analizar", "revision", "escribir", "datos", "ia", "exportar", "ajustes", "equipo"]),
    ("codireccion", "Codirección", &["biblioteca", "analizar", "revision", "escribir", "datos", "ia", "exportar", "ajustes"]),
    ("investigacion", "Investigación", &["biblioteca", "analizar", "revision", "escribir", "datos", "ia", "exportar"]),
    ("asesoria", "Asesoría", &["analizar", "ia"]),
    ("revision", "Revisión", &["revision"]),
    ("asistencia", "Asistencia", &["biblioteca", "revision"]),
];

pub fn de_rol(rol: &str) -> Option<&'static [&'static str]> {
    ROLES.iter().find(|r| r.0 == rol).map(|r| r.2)
}

/// Solo los que existen, sin repetir y en su orden.
pub fn limpios(v: &[String]) -> Vec<&'static str> {
    PERMISOS.iter().map(|p| p.0).filter(|p| v.iter().any(|x| x == p)).collect()
}

/// Lo que no se hace en un servidor compartido: leer o escribir carpetas del servidor, la contraseña única del modo personal
/// e instalar programas.
const NUNCA: &[(&str, &str)] = &[
    ("GET", "/api/sesion"),
    ("POST", "/api/entrar"),
    ("POST", "/api/salir"),
    ("POST", "/api/clave"),
    ("POST", "/api/importar/carpeta"),
    ("POST", "/api/importar/vincular"),
    ("GET", "/api/importar/zotero"),
    ("POST", "/api/importar/zotero"),
    ("GET", "/api/zotero"),
    ("POST", "/api/zotero/comparar"),
    ("POST", "/api/zotero/aplicar"),
    ("POST", "/api/obsidian"),
    ("POST", "/api/datos/motor"),
    ("POST", "/api/voz/modelo"),
    ("DELETE", "/api/voz/modelo/{id}"),
    ("GET", "/api/word/panel"),
    ("POST", "/api/word/panel"),
    ("DELETE", "/api/word/panel"),
    ("GET", "/api/word/manifiesto"),
    ("GET", "/api/word/certificado"),
];

#[derive(Debug, PartialEq)]
pub enum Regla {
    /// Los permisos que hacen falta, todos. Vacío: basta con pertenecer al proyecto.
    Pide(&'static [&'static str]),
    Nunca,
    /// Una ruta que nadie clasificó: se niega.
    SinClasificar,
}
use Regla::*;

/// Qué hace falta para `metodo` en `ruta` (con sus huecos: «/api/documentos/{id}»).
pub fn necesita(metodo: &str, ruta: &str) -> Regla {
    if NUNCA.contains(&(metodo, ruta)) {
        return Nunca;
    }
    let r = ruta.strip_prefix("/api/").unwrap_or("");
    let grupo = r.split('/').next().unwrap_or("");
    let lee = metodo == "GET";
    let acaba = |x: &str| r.ends_with(x);
    // lo que enseña datos de participantes, claves o lo que hizo cada persona
    match grupo {
        "datos" if r == "datos/catalogo" || r == "datos/motor" => return Pide(&[]),
        "datos" if lee && (acaba("/exportar") || acaba("/csv") || acaba("/con-diccionario")) || acaba("/guion") => return Pide(&["datos", "exportar"]),
        "datos" => return Pide(&["datos"]),
        // lo que dijo cada participante, por partes, y cuántas entrevistas hay
        "codigos" if r.starts_with("codigos/segundas") && !lee => return Pide(&["datos", "analizar"]),
        "codigos" if r.starts_with("codigos/segundas") || r == "codigos/saturacion" => return Pide(&["datos"]),
        // también crea códigos y memos
        "propios" if r.starts_with("propios/proyecto") => return Pide(&["datos", "analizar"]),
        "propios" if acaba("/transcripcion") => return Pide(&["datos", "exportar"]),
        "voz" => return Pide(&["datos"]),
        "propios" => return Pide(if acaba("/revisar") || r == "propios/voz" { &["datos", "ia"] } else { &["datos"] }),
        "paquete" => return Pide(if lee { &["exportar"] } else { &["datos", "exportar"] }),
        // una copia es la base entera, y el registro de la IA guarda lo que recibió: ahí están los participantes
        "respaldos" if lee && r != grupo => return Pide(&["datos", "ajustes", "exportar"]),
        "auditoria" | "respaldos" => return Pide(if lee && r != grupo { &["ajustes", "exportar"] } else { &["ajustes"] }),
        "ia" if acaba("llamadas/exportar") => return Pide(&["datos", "ajustes", "exportar"]),
        "ia" if r.starts_with("ia/llamadas") => return Pide(if lee && r != "ia/llamadas" { &["datos", "ajustes"] } else { &["ajustes"] }),
        "ia" if lee => return Pide(&[]),
        "ia" | "clave" => return Pide(&["ajustes"]),
        "ajustes" if !lee => return Pide(&["ajustes"]),
        "proyecto" if !lee => return Pide(&["ajustes"]),
        "primeros-pasos" if !lee => return Pide(&["biblioteca"]),
        "fuentes" if !lee => return Pide(&["ajustes"]),
        // preguntan a las bases de fuera en nombre del proyecto, y la búsqueda queda anotada
        "literatura" if r == "literatura/metadatos" => return Pide(if lee { &["biblioteca", "exportar"] } else { &["biblioteca"] }),
        "literatura" if lee && matches!(r, "literatura" | "literatura/ficha" | "literatura/relacionadas") => return Pide(&["biblioteca"]),
        "documentos" if acaba("/pdfs-abiertos") => return Pide(&["biblioteca"]),
        _ => {}
    }
    if lee {
        // lo que se baja como archivo; lo que se ve en pantalla (diagramas, páginas de un PDF) solo pide pertenecer
        let archivo = matches!(r, "exportar" | "obsidian" | "codigos/libro" | "tesis/presentacion" | "literatura/estrategias.csv" | "literatura/estrategias.md") || ["/exportar", "/csv", "/carta", "/informe", "/incluidos", "/cribado", "/sesgo/figura", "/markdown", "/r"].iter().any(|x| acaba(x));
        return Pide(if archivo { &["exportar"] } else { &[] });
    }
    match grupo {
        // lo que pide algo al modelo
        "preguntar" | "apoyo" | "verificar" | "asistente" => Pide(&["ia"]),
        "preguntas" => Pide(&["ia"]),
        // busca en las bases y lee con el modelo
        "abierta" if acaba("/matriz") => Pide(&["biblioteca", "analizar"]),
        "abierta" => Pide(&["biblioteca", "ia"]),
        "escribir" if r == "escribir/decision" => Pide(&["escribir"]),
        "escribir" => Pide(&["escribir", "ia"]),
        "borradores" | "manuscritos" if metodo == "POST" => Pide(&["escribir", "ia"]),
        "revisores" if acaba("/redactar") => Pide(&["escribir", "ia"]),
        "ideas" if acaba("/sacar") => Pide(&["analizar", "ia"]),
        "matrices" if ["/rellenar", "/sintesis", "/contradicciones"].iter().any(|x| acaba(x)) => Pide(&["analizar", "ia"]),
        "escalas" if acaba("/estudios") => Pide(&["analizar", "ia"]),
        // la biblioteca y las bases externas
        "subir" | "titulos" | "referencias" | "importar" | "acceso-abierto" | "biblioteca" | "bibliografia" | "literatura" | "novedades" | "descubrir" | "doi" | "navegador" => Pide(&["biblioteca"]),
        "documentos" if acaba("/recortes") => Pide(&["analizar"]),
        "documentos" => Pide(&["biblioteca"]),
        "recortes" | "codigos" | "memos" | "ideas" | "matrices" | "contradicciones" | "escalas" | "metaanalisis" | "mapa" => Pide(&["analizar"]),
        "revisiones" if acaba("/ciegas") => Pide(&["ajustes"]),
        "revisiones" if acaba("/a-biblioteca") => Pide(&["revision", "biblioteca"]),
        "revisiones" | "registros" | "importaciones" | "certezas" => Pide(&["revision"]),
        "borradores" | "manuscritos" | "revisores" | "tesis" | "planes" => Pide(&["escribir"]),
        "citar" => Pide(&["exportar"]),
        // preparar el modelo o parar una tarea no cambia nada
        "preparar" | "tareas" => Pide(&[]),
        _ => SinClasificar,
    }
}

#[cfg(test)]
mod pruebas {
    use super::*;

    #[test]
    fn toda_ruta_dice_que_permiso_pide() {
        let v = crate::auditoria::rutas_del_programa();
        assert!(v.len() > 250);
        let sin: Vec<_> = v.iter().filter(|(m, r)| necesita(m, r) == SinClasificar).collect();
        assert!(sin.is_empty(), "{sin:?}");
        // todo lo que cambia algo de la investigación pide algún permiso
        for (m, r) in v.iter().filter(|x| x.0 != "GET") {
            let anotada = crate::auditoria::accion(m, r).is_some();
            assert!(!anotada || necesita(m, r) != Pide(&[]), "{m} {r} se anota y no pide permiso");
        }
        for (m, r) in NUNCA {
            assert!(v.iter().any(|x| x.0 == *m && x.1 == *r), "{m} {r} ya no existe");
        }
        for r in ROLES.iter().flat_map(|r| r.2) {
            assert!(PERMISOS.iter().any(|p| p.0 == *r));
        }
    }

    #[test]
    fn casos_que_importan() {
        assert_eq!(necesita("GET", "/api/datos/{id}/filas"), Pide(&["datos"]));
        assert_eq!(necesita("GET", "/api/datos/{id}/csv"), Pide(&["datos", "exportar"]));
        assert_eq!(necesita("GET", "/api/datos/{id}/con-diccionario"), Pide(&["datos", "exportar"]));
        assert_eq!(necesita("GET", "/api/datos/analisis/{id}"), Pide(&["datos"]));
        assert_eq!(necesita("POST", "/api/paquete"), Pide(&["datos", "exportar"]));
        assert_eq!(necesita("GET", "/api/auditoria"), Pide(&["ajustes"]));
        assert_eq!(necesita("GET", "/api/respaldos/{nombre}"), Pide(&["datos", "ajustes", "exportar"]));
        assert_eq!(necesita("POST", "/api/respaldos"), Pide(&["ajustes"]));
        assert_eq!(necesita("GET", "/api/ia/llamadas"), Pide(&["ajustes"]));
        assert_eq!(necesita("GET", "/api/ia/llamadas/{id}"), Pide(&["datos", "ajustes"]));
        assert_eq!(necesita("GET", "/api/ia/llamadas/exportar"), Pide(&["datos", "ajustes", "exportar"]));
        assert_eq!(necesita("DELETE", "/api/documentos/{id}"), Pide(&["biblioteca"]));
        assert_eq!(necesita("GET", "/api/documentos/{id}/pagina/{n}"), Pide(&[]));
        assert_eq!(necesita("GET", "/api/revisiones/{id}/prisma.svg"), Pide(&[]));
        for r in ["revisiones/{id}/cribado", "revisiones/{id}/sesgo/figura", "documentos/{id}/markdown"] {
            assert_eq!(necesita("GET", &format!("/api/{r}")), Pide(&["exportar"]));
        }
        for r in ["literatura", "literatura/ficha", "literatura/relacionadas", "documentos/{id}/pdfs-abiertos"] {
            assert_eq!(necesita("GET", &format!("/api/{r}")), Pide(&["biblioteca"]));
        }
        assert_eq!(necesita("GET", "/api/literatura/metadatos"), Pide(&["biblioteca", "exportar"]));
        assert_eq!(necesita("GET", "/api/literatura/estrategias"), Pide(&[]));
        assert_eq!(necesita("POST", "/api/importar/carpeta"), Nunca);
        assert_eq!(necesita("POST", "/api/lo-que-sea"), SinClasificar);
        assert_eq!(limpios(&["ia".into(), "root".into(), "biblioteca".into(), "ia".into()]), ["biblioteca", "ia"]);
    }
}
