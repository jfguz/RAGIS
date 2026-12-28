//! Cómo se llama en el archivo cada cosa que se puede hacer, por método y ruta. Una prueba obliga a que toda ruta que
//! cambia algo esté aquí: en `ACCIONES`, con su nombre, o en `SIN_ANOTAR`, porque no cambia nada de la investigación.

pub const ACCIONES: &[(&str, &str, &str)] = &[
    ("PUT", "/api/proyecto", "Declarar o cambiar los datos del proyecto"),
    ("PUT", "/api/planes/{clase}", "Escribir en el protocolo o en el prerregistro"),
    ("POST", "/api/planes/{clase}/versiones", "Congelar una versión del protocolo o del prerregistro"),
    ("PUT", "/api/planes/versiones/{id}", "Anotar dónde se registró una versión"),
    ("GET", "/api/planes/{clase}/exportar", "Exportar el protocolo o el prerregistro"),
    // los datos del estudio
    ("POST", "/api/datos", "Cargar una tabla de datos"),
    ("POST", "/api/datos/motor", "Preparar Python para los análisis"),
    ("PUT", "/api/datos/{id}", "Cambiar el nombre de una tabla de datos"),
    ("DELETE", "/api/datos/{id}", "Borrar una tabla de datos y sus análisis"),
    ("GET", "/api/datos/{id}/csv", "Exportar una tabla de datos"),
    ("GET", "/api/datos/{id}/con-diccionario", "Exportar una tabla de datos con su diccionario"),
    ("POST", "/api/datos/{id}/variables", "Crear una variable"),
    ("PUT", "/api/datos/{id}/variables/{nombre}", "Cambiar una variable"),
    ("DELETE", "/api/datos/{id}/variables/{nombre}", "Quitar una variable"),
    ("POST", "/api/datos/{id}/analisis", "Hacer un análisis"),
    ("POST", "/api/datos/{id}/guion", "Bajar el guion de un análisis"),
    ("PUT", "/api/datos/{id}/casos", "Decir qué caso es cada entrevista"),
    ("POST", "/api/datos/{id}/codigos", "Pasar códigos a variables"),
    ("PUT", "/api/datos/analisis/{id}", "Anotar un análisis"),
    ("DELETE", "/api/datos/analisis/{id}", "Borrar un análisis"),
    ("GET", "/api/datos/analisis/{id}/exportar", "Exportar un análisis"),
    ("PUT", "/api/paquete", "Cambiar quién firma el paquete reproducible"),
    ("POST", "/api/paquete", "Descargar el paquete reproducible"),
    ("PUT", "/api/ia", "Cambiar el modelo que responde"),
    ("POST", "/api/ia/aceptar", "Aceptar que el texto salga hacia un servicio externo"),
    ("DELETE", "/api/ia/aceptar", "Retirar el permiso a un servicio externo"),
    ("DELETE", "/api/ia/textos", "Borrar los textos guardados del registro de la IA"),
    ("GET", "/api/ia/llamadas/exportar", "Exportar el registro de la IA"),
    ("GET", "/api/auditoria/exportar", "Exportar el archivo de auditoría"),
    ("PUT", "/api/ajustes", "Cambiar los ajustes"),
    ("POST", "/api/clave", "Cambiar la contraseña de entrada"),
    ("POST", "/api/primeros-pasos/ejemplo", "Cargar la biblioteca de ejemplo"),
    ("POST", "/api/respaldos", "Hacer una copia de seguridad"),
    ("POST", "/api/respaldos/{nombre}/restaurar", "Restaurar una copia de seguridad"),
    ("GET", "/api/respaldos/{nombre}", "Descargar una copia de seguridad"),
    // biblioteca
    ("POST", "/api/subir", "Añadir archivos a la biblioteca"),
    ("POST", "/api/referencias", "Añadir una referencia"),
    ("POST", "/api/importar/carpeta", "Importar una carpeta"),
    ("POST", "/api/importar/vincular", "Unir archivos a sus referencias"),
    ("POST", "/api/importar/zotero", "Importar de Zotero"),
    ("POST", "/api/zotero/aplicar", "Poner al día con Zotero"),
    ("POST", "/api/navegador/guardar", "Guardar desde el navegador"),
    ("POST", "/api/navegador/pdf", "Guardar un PDF desde el navegador"),
    ("POST", "/api/navegador/claves", "Crear una clave para el navegador"),
    ("DELETE", "/api/navegador/claves/{id}", "Anular una clave del navegador"),
    ("POST", "/api/importar/bibliografia", "Importar una bibliografía"),
    ("PUT", "/api/documentos/{id}", "Editar un documento"),
    ("POST", "/api/documentos/varios", "Cambiar varias fichas a la vez"),
    ("POST", "/api/documentos/varios/{id}/deshacer", "Deshacer un cambio hecho a varias fichas"),
    ("DELETE", "/api/documentos/{id}", "Quitar un documento"),
    ("POST", "/api/documentos/{id}/archivo", "Poner su archivo a un documento"),
    ("POST", "/api/documentos/{id}/acceso-abierto", "Buscar el texto abierto de un documento"),
    ("POST", "/api/acceso-abierto", "Buscar los textos abiertos que faltan"),
    ("POST", "/api/titulos", "Escribir títulos como pide APA"),
    ("POST", "/api/documentos/{id}/diferencias", "Resolver diferencias entre la referencia y la base de datos"),
    ("DELETE", "/api/documentos/{id}/diferencias", "Deshacer lo elegido entre la referencia y la base de datos"),
    ("POST", "/api/documentos/{id}/ficha", "Actualizar los datos de un documento"),
    ("POST", "/api/documentos/{id}/verificar-doi", "Comprobar el DOI de un documento"),
    ("POST", "/api/biblioteca/verificar", "Comprobar los DOI de la biblioteca"),
    ("POST", "/api/biblioteca/fichas", "Completar los datos de la biblioteca"),
    ("GET", "/api/exportar", "Exportar referencias"),
    ("POST", "/api/bibliografia/estilos", "Añadir un estilo de citas"),
    ("POST", "/api/bibliografia/estilos/revistas", "Bajar el estilo de una revista"),
    ("POST", "/api/bibliografia/estilos/revistas/lista", "Bajar la lista de revistas del repositorio de estilos"),
    ("DELETE", "/api/bibliografia/estilos/{id}", "Quitar un estilo de citas"),
    ("POST", "/api/citar", "Poner las citas en un documento"),
    ("POST", "/api/citar/word", "Poner al día las citas de un Word"),
    ("POST", "/api/word/panel", "Encender el panel de Word o cambiar su clave"),
    ("DELETE", "/api/word/panel", "Apagar el panel de Word"),
    // lectura y códigos
    ("POST", "/api/documentos/{id}/recortes", "Guardar un recorte"),
    ("PUT", "/api/recortes/{id}", "Editar un recorte"),
    ("DELETE", "/api/recortes/{id}", "Borrar un recorte"),
    ("PUT", "/api/recortes/{id}/codigos", "Codificar un recorte"),
    ("POST", "/api/codigos", "Crear un código"),
    ("PUT", "/api/codigos/{id}", "Cambiar un código"),
    ("DELETE", "/api/codigos/{id}", "Borrar un código"),
    ("POST", "/api/codigos/{id}/unir", "Unir dos códigos"),
    ("POST", "/api/propios/proyecto", "Traer un proyecto de análisis cualitativo"),
    ("PUT", "/api/propios/{id}/texto", "Corregir el texto de una entrevista"),
    ("POST", "/api/codigos/{id}/dividir", "Dividir un código"),
    ("POST", "/api/codigos/segundas", "Empezar una segunda codificación"),
    ("PUT", "/api/codigos/segundas/{id}/unidad", "Codificar como segunda persona"),
    ("PUT", "/api/codigos/segundas/{id}/estado", "Terminar, comparar o apartar una segunda codificación"),
    ("PUT", "/api/codigos/segundas/{id}/acuerdo", "Resolver un desacuerdo entre quienes codifican"),
    ("DELETE", "/api/codigos/segundas/{id}", "Quitar una segunda codificación"),
    ("GET", "/api/codigos/exportar", "Exportar los códigos"),
    ("POST", "/api/propios/voz", "Pasar a texto la grabación de una entrevista"),
    ("POST", "/api/propios/{id}/audio", "Añadir la grabación de una entrevista"),
    ("DELETE", "/api/propios/{id}/audio", "Borrar la grabación de una entrevista"),
    ("PUT", "/api/propios/{id}/revisada", "Dar por revisada una transcripción automática"),
    ("POST", "/api/voz/modelo", "Bajar un modelo de voz"),
    ("DELETE", "/api/voz/modelo/{id}", "Borrar un modelo de voz"),
    ("GET", "/api/propios/{id}/transcripcion", "Sacar la transcripción de una entrevista"),
    ("GET", "/api/codigos/libro", "Exportar el libro de códigos"),
    ("GET", "/api/memos/exportar", "Exportar los memos"),
    ("POST", "/api/memos", "Escribir un memo"),
    ("PUT", "/api/memos/{id}", "Cambiar un memo"),
    ("DELETE", "/api/memos/{id}", "Borrar un memo"),
    ("POST", "/api/propios", "Guardar datos propios"),
    ("POST", "/api/ideas", "Escribir una idea"),
    ("PUT", "/api/ideas/{id}", "Revisar una idea"),
    ("POST", "/api/ideas/sacar", "Pedir a la IA las ideas de los artículos"),
    ("GET", "/api/ideas/exportar", "Exportar las ideas"),
    ("GET", "/api/obsidian", "Exportar las notas para Obsidian"),
    ("POST", "/api/obsidian", "Escribir las notas en Obsidian"),
    // preguntar y verificar
    ("POST", "/api/preguntar", "Preguntar a la biblioteca"),
    ("POST", "/api/preguntar/flujo", "Preguntar a la biblioteca"),
    ("POST", "/api/preguntar/a-fondo", "Preguntar a fondo a la biblioteca"),
    ("DELETE", "/api/preguntas/{id}", "Borrar una respuesta guardada"),
    ("POST", "/api/abierta/flujo", "Preguntar a la literatura abierta"),
    ("PUT", "/api/abierta/{id}/estudios/{n}", "Comprobar la clasificación de un estudio de la literatura abierta"),
    ("DELETE", "/api/abierta/{id}", "Borrar una pregunta a la literatura abierta"),
    ("GET", "/api/abierta/{id}/exportar", "Exportar una pregunta a la literatura abierta"),
    ("POST", "/api/abierta/{id}/matriz", "Llevar estudios de la literatura abierta a una matriz"),
    ("POST", "/api/borradores", "Revisar un borrador"),
    ("PUT", "/api/borradores/{id}/puntos/{i}", "Decidir sobre un punto de un borrador"),
    ("DELETE", "/api/borradores/{id}", "Borrar la revisión de un borrador"),
    ("PUT", "/api/escribir/decision", "Decidir qué respalda una frase del borrador"),
    ("POST", "/api/manuscritos", "Comprobar las citas de un manuscrito"),
    ("DELETE", "/api/manuscritos/{id}", "Borrar la comprobación de un manuscrito"),
    // mapa
    ("PUT", "/api/mapa/temas/nombre", "Poner nombre a un tema del mapa"),
    ("PUT", "/api/mapa/categorias", "Cambiar las categorías del mapa de huecos"),
    // matrices, escalas y metaanálisis
    ("POST", "/api/matrices", "Crear una matriz"),
    ("PUT", "/api/matrices/{id}", "Cambiar una matriz"),
    ("DELETE", "/api/matrices/{id}", "Borrar una matriz"),
    ("POST", "/api/matrices/{id}/documentos", "Añadir estudios a una matriz"),
    ("DELETE", "/api/matrices/{id}/documentos", "Quitar estudios de una matriz"),
    ("POST", "/api/matrices/{id}/rellenar", "Pedir a la IA los datos de una matriz"),
    ("PUT", "/api/matrices/{id}/celda", "Corregir una celda"),
    ("DELETE", "/api/matrices/{id}/celda", "Vaciar una celda"),
    ("POST", "/api/matrices/{id}/segundo", "Empezar una segunda extracción"),
    ("PUT", "/api/matrices/{id}/segundo", "Sacar un dato (segunda persona)"),
    ("DELETE", "/api/matrices/{id}/segundo", "Quitar lo que extrajo una segunda persona"),
    ("PUT", "/api/matrices/{id}/pactado", "Acordar un dato de una matriz"),
    ("POST", "/api/matrices/{id}/sintesis", "Pedir a la IA el resumen de una matriz"),
    ("POST", "/api/matrices/{id}/contradicciones", "Pedir a la IA contradicciones entre estudios"),
    ("PUT", "/api/contradicciones/{id}", "Decidir sobre una contradicción"),
    ("GET", "/api/matrices/{id}/exportar", "Exportar una matriz"),
    ("POST", "/api/escalas", "Crear una ficha de escala"),
    ("PUT", "/api/escalas/{id}", "Cambiar una ficha de escala"),
    ("DELETE", "/api/escalas/{id}", "Borrar una ficha de escala"),
    ("POST", "/api/escalas/{id}/estudios", "Pedir a la IA los datos de una escala"),
    ("PUT", "/api/escalas/{id}/estudios/{doc}", "Corregir los datos de una escala"),
    ("DELETE", "/api/escalas/{id}/estudios/{doc}", "Quitar un estudio de una escala"),
    ("POST", "/api/metaanalisis", "Crear un metaanálisis"),
    ("PUT", "/api/metaanalisis/{id}", "Cambiar un metaanálisis"),
    ("DELETE", "/api/metaanalisis/{id}", "Borrar un metaanálisis"),
    // tesis
    ("POST", "/api/tesis", "Añadir un elemento a la investigación"),
    ("PUT", "/api/tesis/{id}", "Cambiar un elemento de la investigación"),
    ("DELETE", "/api/tesis/{id}", "Borrar un elemento de la investigación"),
    ("POST", "/api/tesis/{id}/mover", "Mover un elemento de la investigación"),
    ("POST", "/api/tesis/{id}/evidencia", "Unir evidencia a la investigación"),
    ("DELETE", "/api/tesis/evidencia/{id}", "Quitar evidencia de la investigación"),
    // responder a los revisores
    ("POST", "/api/revisores", "Empezar una respuesta a revisores"),
    ("DELETE", "/api/revisores/{id}", "Borrar una respuesta a revisores"),
    ("POST", "/api/revisores/{id}/version", "Subir una versión del manuscrito"),
    ("PUT", "/api/revisores/comentarios/{id}", "Responder a un comentario de revisión"),
    ("POST", "/api/revisores/comentarios/{id}/arreglar", "Corregir cómo se partió la carta de los revisores"),
    ("POST", "/api/revisores/comentarios/{id}/redactar", "Pedir a la IA un borrador de respuesta"),
    ("GET", "/api/revisores/{id}/carta", "Descargar la respuesta a los revisores"),
    // revisión sistemática
    ("POST", "/api/revisiones", "Crear una revisión"),
    ("PUT", "/api/revisiones/{id}", "Cambiar una revisión"),
    ("DELETE", "/api/revisiones/{id}", "Borrar una revisión"),
    ("PUT", "/api/revisiones/{id}/fuera", "Anotar los registros quitados antes de importarlos"),
    ("PUT", "/api/revisiones/{id}/ciegas", "Abrir o cerrar las decisiones de una revisión"),
    ("POST", "/api/revisiones/{id}/certeza", "Valorar la certeza de un resultado"),
    ("PUT", "/api/certezas/{id}", "Cambiar la certeza de un resultado"),
    ("DELETE", "/api/certezas/{id}", "Quitar un resultado de la tabla de certeza"),
    ("PUT", "/api/revisiones/{id}/sesgo", "Elegir el instrumento de riesgo de sesgo"),
    ("PUT", "/api/registros/{id}/sesgo/{dominio}", "Juzgar el riesgo de sesgo de un estudio"),
    ("PUT", "/api/registros/{id}/sesgo/{dominio}/pactado", "Acordar un juicio de riesgo de sesgo"),
    ("DELETE", "/api/revisiones/{id}/sesgo/segundo", "Quitar los juicios de una segunda persona"),
    ("POST", "/api/revisiones/{id}/importar", "Importar registros a una revisión"),
    ("POST", "/api/revisiones/{id}/archivo", "Importar un archivo de registros a una revisión"),
    ("POST", "/api/revisiones/{id}/biblioteca", "Llevar documentos de la biblioteca a una revisión"),
    ("POST", "/api/revisiones/{id}/importar-obras", "Llevar resultados de una búsqueda a una revisión"),
    ("POST", "/api/revisiones/{id}/importar-busqueda", "Llevar una búsqueda entera a una revisión"),
    ("POST", "/api/revisiones/{id}/a-biblioteca", "Llevar los incluidos a la biblioteca"),
    ("POST", "/api/revisiones/{id}/cribado", "Importar decisiones de cribado"),
    ("POST", "/api/revisiones/{id}/elegibilidad", "Preparar la lectura a texto completo"),
    ("POST", "/api/revisiones/{id}/posibles", "Decir que dos registros son obras distintas"),
    ("PUT", "/api/importaciones/{id}", "Corregir de dónde salieron unos registros"),
    ("DELETE", "/api/importaciones/{id}", "Quitar lo que se trajo de una base"),
    ("PUT", "/api/registros/{id}/duplicado", "Unir o separar registros repetidos"),
    ("PUT", "/api/registros/{id}/estudio", "Decir que dos publicaciones son del mismo estudio"),
    ("PUT", "/api/registros/{id}", "Decidir sobre un registro"),
    ("PUT", "/api/registros/{id}/segundo", "Decidir sobre un registro (segunda persona)"),
    ("PUT", "/api/registros/{id}/pactado", "Acordar una decisión"),
    ("POST", "/api/revisiones/{id}/segundo", "Importar las decisiones de la segunda persona"),
    ("DELETE", "/api/revisiones/{id}/revisores", "Quitar las decisiones de una persona"),
    // literatura
    ("POST", "/api/literatura/flujo", "Buscar en bases de datos"),
    ("POST", "/api/literatura/anadir", "Añadir un resultado a la biblioteca"),
    ("POST", "/api/novedades", "Vigilar una búsqueda"),
    ("DELETE", "/api/novedades/{id}", "Dejar de vigilar una búsqueda"),
    ("POST", "/api/descubrir", "Crear una colección de artículos semilla"),
    ("PUT", "/api/descubrir/{id}", "Cambiar el nombre de una colección de semillas"),
    ("DELETE", "/api/descubrir/{id}", "Borrar una colección de semillas"),
    ("POST", "/api/descubrir/{id}/semillas", "Añadir semillas a una colección"),
    ("DELETE", "/api/descubrir/{id}/semillas/{semilla}", "Quitar una semilla de una colección"),
    ("POST", "/api/descubrir/{id}/descartes", "Descartar una obra sugerida"),
    ("DELETE", "/api/descubrir/{id}/descartes", "Recuperar una obra descartada"),
    ("POST", "/api/descubrir/{id}/avisos", "Vigilar una colección de semillas"),
    ("DELETE", "/api/descubrir/{id}/avisos", "Dejar de vigilar una colección de semillas"),
];

/// Rutas que no cambian nada de la investigación (calculan, preparan o son de la sesión).
pub const SIN_ANOTAR: &[(&str, &str)] = &[
    ("POST", "/api/entrar"),
    ("POST", "/api/salir"),
    ("POST", "/api/preparar"),
    ("POST", "/api/documentos/varios/vista"),
    ("POST", "/api/ia/probar"),
    ("POST", "/api/citar/word/mirar"),
    ("POST", "/api/paquete/vista"),
    ("POST", "/api/tareas/{id}/cancelar"),
    ("POST", "/api/zotero/comparar"),
    ("POST", "/api/fuentes/probar"),
    ("DELETE", "/api/fuentes/cache"),
    ("POST", "/api/apoyo"),
    ("POST", "/api/abierta/preparar"),
    ("POST", "/api/abierta/leer"),
    ("POST", "/api/asistente"),
    ("POST", "/api/escribir"),
    ("DELETE", "/api/escribir"),
    ("POST", "/api/escribir/proponer"),
    ("POST", "/api/escribir/matizar"),
    ("POST", "/api/escribir/referencias"),
    ("POST", "/api/verificar"),
    ("POST", "/api/doi"),
    ("POST", "/api/doi/verificar"),
    ("POST", "/api/doi/verificar-texto"),
    ("POST", "/api/mapa/temas/preparar"),
    ("POST", "/api/mapa/citas/actualizar"),
    ("POST", "/api/novedades/{id}/mirar"),
    ("POST", "/api/descubrir/{id}/buscar"),
    ("POST", "/api/navegador/mirar"),
    ("POST", "/api/novedades/{id}/vistas"),
    ("POST", "/api/literatura/metadatos"),
    ("POST", "/api/literatura/pdf"),
    ("POST", "/api/propios/leer"),
    ("POST", "/api/propios/revisar"),
    ("POST", "/api/propios/proyecto/mirar"),
];

/// Rutas cuyo contenido no se copia al archivo: contraseñas y textos de personas.
const SIN_DETALLE: &[&str] = &["/api/clave", "/api/propios", "/api/propios/voz", "/api/propios/{id}/texto", "/api/propios/proyecto", "/api/codigos/segundas/{id}/estado", "/api/codigos/segundas/{id}/acuerdo",
    // cómo codificó cada cual: quien lee el archivo podría estar codificando a ciegas (el libro y la historia de los códigos ya lo dicen)
    "/api/documentos/{id}/recortes", "/api/recortes/{id}/codigos", "/api/codigos/segundas/{id}/unidad", "/api/codigos/{id}/dividir"];

/// El nombre de lo que se hace y si se guarda el detalle. `None`: no se anota.
pub fn accion(metodo: &str, ruta: &str) -> Option<(&'static str, bool)> {
    ACCIONES.iter().find(|a| a.0 == metodo && a.1 == ruta).map(|a| (a.2, !SIN_DETALLE.contains(&ruta)))
}

/// Todas las rutas del programa, leídas del código: (método, ruta).
#[cfg(test)]
pub(crate) fn rutas_del_programa() -> Vec<(String, String)> {
    let raiz = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("src");
    let mut texto = std::fs::read_to_string(raiz.join("primeros_pasos.rs")).unwrap();
    for f in std::fs::read_dir(raiz.join("web")).unwrap() {
        texto.push_str(&std::fs::read_to_string(f.unwrap().path()).unwrap());
    }
    let metodos = regex::Regex::new(r"\b(get|post|put|delete)\(\w").unwrap();
    let ruta = regex::Regex::new(r#"^"(/api/[^"]+)","#).unwrap();
    let mut v = vec![];
    for t in texto.split(".route(").skip(1) {
        let t = t.trim_start();
        let Some(r) = ruta.captures(t) else { continue };
        let hasta = t.find('\n').unwrap_or(t.len());
        for m in metodos.captures_iter(&t[..hasta]) {
            v.push((m[1].to_uppercase(), r[1].to_string()));
        }
    }
    v
}

#[cfg(test)]
mod pruebas {
    use super::*;

    #[test]
    fn todo_lo_que_cambia_algo_se_anota() {
        let v = rutas_del_programa();
        assert!(v.len() > 120, "{}", v.len());
        for (m, r) in v.iter().filter(|x| x.0 != "GET") {
            let sin = SIN_ANOTAR.contains(&(m.as_str(), r.as_str()));
            assert!(accion(m, r).is_some() != sin, "{m} {r}: falta en ACCIONES o en SIN_ANOTAR (o está en las dos)");
        }
        for (m, r) in ACCIONES.iter().map(|a| (a.0, a.1)).chain(SIN_ANOTAR.iter().copied()) {
            assert!(v.iter().any(|x| x.0 == m && x.1 == r), "{m} {r} ya no existe");
        }
    }
}
