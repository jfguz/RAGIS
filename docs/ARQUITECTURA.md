# Arquitectura

Un solo programa de Rust que sirve una interfaz web local y guarda todo en SQLite. Para quien quiera entenderlo o colaborar.

```
navegador ── HTTP ──► src/web/ (axum) ──┬─► biblioteca, búsqueda, preguntar, matriz, revisión, manuscrito
                                        ├─► src/literatura/ ──► OpenAlex, Crossref, PubMed… (con caché)
                                        └─► tareas en segundo plano
rust-ragis mcp ── stdio ──► las mismas funciones para Claude y otros asistentes
rust-ragis equipos ────────► un RAGIS por proyecto, tras una puerta común con cuentas y permisos
                                        │
        datos/ragis.sqlite (tu trabajo) ┴ datos/indice.sqlite (vectores y caché: se puede borrar) ┴ datos/originales/
```

| Parte | Archivos en `src/` | Qué hace |
|---|---|---|
| Leer documentos | `importar`, `pdf`, `extraer`, `convertir`, `texto`, `zotero`, `formatos`, `vincular` | PDFium da el texto de cada página con su posición; de ahí salen título, secciones, párrafos, tablas y referencias. Word, OpenDocument, HTML y EPUB pasan a Markdown |
| Datos de cada obra | `identificar`, `literatura/ficha`, `ideas`, `repaso`, `escalas`, `pendientes` | DOI, ISBN, PMID… comprobados y con su procedencia; ideas con su frase; cuentas repasadas |
| Vectores y búsqueda | `vectores`, `busqueda` | `bge-m3` dentro del programa (`candle`, con la GPU del Mac). Significado y, solo si la consulta lleva siglas, cifras, apellidos o comillas, palabras exactas (FTS5) |
| Modelos | `ia/`, `usos` | El único sitio por el que se habla con un modelo, local o externo. Aquí se decide si está permitido y aquí se anota |
| Preguntar | `preguntar/`, `a_fondo`, `juez/` | Responde y comprueba cada frase: reglas de cifras, frases cercanas y un juez que lee también lo que rodea al pasaje. «A fondo» recorre los artículos uno a uno |
| Comparar | `matriz/`, `metaanalisis/`, `mapa/` | Una respuesta con forma fija por celda y su cita literal; contradicciones; REML con Knapp-Hartung; temas, citas y huecos |
| Revisión | `revision/`, `cribado`, `prioridad`, `segundo`, `sesgo/`, `certeza` | Duplicados, decisiones de dos personas, elegibilidad, riesgo de sesgo, GRADE y PRISMA |
| Datos del estudio | `estadistica/` | Tablas y análisis. Los cálculos los hace Python con guiones revisados, en un entorno propio que se prepara la primera vez |
| Escribir | `tesis/`, `codigos/`, `manuscrito/`, `borrador`, `revisores/`, `citar` | Plan y evidencia, códigos y memos, verificación del texto, guías de reporte, respuesta a revisores y citas puestas |
| Archivos que salen | `word`, `odt`, `latex`, `diapositivas`, `obsidian`, `paquete`, `estilos` | Un mismo contenido por bloques, en cada formato. Los estilos, con `hayagriva` y CSL |
| Literatura | `literatura/`, `traducir`, `previas`, `vigilancia` | Un conector por base, unión sin repetidos, ficha completa, retractaciones y vista previa de PDF |
| Proyecto | `proyecto`, `etica/`, `auditoria/` | Clase de datos, exigencias por país y registro encadenado de lo que se hizo |
| Equipos | `equipos/`, `auth` | Cuentas, papeles, permisos y un proyecto por carpeta: [EQUIPOS.md](EQUIPOS.md) |
| Guardar | `db`, `migrar`, `respaldo`, `config`, `tareas` | Esquema, cambios de versión (con copia antes), copias, restauración y trabajos en segundo plano |
| Interfaz | `web/` (raíz del repositorio) | Un archivo por pantalla en `web/vistas/`, piezas comunes en `web/js/`, textos en `web/idiomas/`. Sin herramientas de compilación ni bibliotecas |

## Decisiones y por qué

- **Licencia AGPL-3.0 o posterior** (25-12-2026; antes, GPL-3.0): quien publique una versión modificada, o la ponga en un servidor para
  otras personas, comparte también su código. Se cambió por el modo de equipos.
- **Sin editor de texto:** se escribe en Word, LibreOffice o lo que cada quien use, y RAGIS sigue el archivo.
- **El metaanálisis, los códigos, el mapa y las guías de reporte volvieron en la 0.1.0 Beta.** En la interna 0.4.0 se quitaron porque otros programas
  los hacen mejor; hacían falta para llevar una tesis de principio a fin. Todo se exporta a esos programas.
- **Lo que propone la IA no cuenta hasta que alguien lo acepta.** Ideas, celdas, juicios de sesgo y códigos llevan esa marca.
- **Los cálculos estadísticos no los hace la IA.** Son guiones escritos y revisados, comprobados contra valores publicados.
- **Vectores dentro del programa:** con `OLLAMA_MAX_LOADED_MODELS=1`, alternar modelos costaba unos 11 s por pregunta.
- **Palabras exactas solo a veces:** mezclarlas siempre empeoraba el resultado en las mediciones.
- **El juez es el mismo modelo que responde**, una frase por llamada: ya está cargado y dio menos falsos «respalda» que en lotes.
- **Sin reordenador aparte:** se midieron dos, con el modelo de respuestas y con los vectores, y ninguno mejoró lo suficiente. Uno hecho
  para eso (`bge-reranker-v2-m3`) no se ha probado.
- **La interfaz no se escribe en Rust:** costaría mucho y quien investiga no notaría la diferencia.
- **Contraseña única en el modo personal.** Las cuentas y los permisos están solo en el modo de equipos.
- **Un proyecto, una base de datos** (modo de equipos): un error en una consulta no puede enseñar los datos de otro proyecto, porque no
  están en el mismo sitio.

## Reglas

- La interfaz nunca llama a servicios externos: todo pasa por el servidor local.
- Ningún archivo de código (Rust, JavaScript, CSS o HTML) de `src/` o `web/` pasa de 500 líneas; las traducciones de `web/idiomas/` son
  datos y no cuentan. No hay estilos ni código en línea, y todo texto tiene su traducción.
  Lo comprueba `tests/interfaz.rs`.
- Toda cita guarda documento y página. Una celda sin cita literal no se da por buena.
- Un fallo de red nunca se presenta como «no existe».
- Los datos de prueba son inventados (`tests/datos/`). Nada de textos de artículos ni datos personales en el repositorio:
  `sh scripts/revisar_publicacion.sh`.
- Lo que cambie la búsqueda, el juez o las instrucciones se mide antes y se anota en [VALIDACION.md](VALIDACION.md).

## Añadir una base de literatura

1. `src/literatura/<base>.rs`, con `buscar` y una función pura `convertir`; añade la variante a `Fuente` en `mod.rs`.
2. Una respuesta inventada en `tests/datos/fuentes/` y su prueba.
3. La dirección en `Urls` (`http.rs`), su imitación en `tests/comun/bases.rs` y una prueba en vivo en `tests/red.rs`.
4. Su fila en [PRIVACIDAD.md](PRIVACIDAD.md).

## Variables de entorno

| Variable | Para qué |
|---|---|
| `RAGIS_RAIZ` | Carpeta con `datos/` y `registro/` |
| `RAGIS_PUERTO` | Puerto (19991) |
| `RAGIS_PDFIUM` | Ruta de la biblioteca PDFium, si no está junto al programa |
| `RAGIS_VECTORES=ollama` | Pedir los vectores a Ollama en vez de calcularlos dentro |
| `RAGIS_PRUEBAS_RED=1`, `RAGIS_PRUEBAS_OLLAMA=1` | Activan las pruebas contra servicios reales |
