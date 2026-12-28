<p align="center"><img src="docs/imagenes/portada-es.svg" alt="RAGIS: de tus PDF a una afirmación comprobada, con su página" width="100%"></p>

<p align="center">
  <a href="README.md"><img src="https://img.shields.io/badge/English-8791aa?style=for-the-badge" alt="English"></a>
  <a href="README.es.md"><img src="https://img.shields.io/badge/Espa%C3%B1ol-3b5bdb?style=for-the-badge" alt="Español"></a>
</p>

<p align="center">
  <a href="CHANGELOG.md"><img src="https://img.shields.io/badge/versi%C3%B3n-0.1.0_Beta-3b5bdb" alt="Versión 0.1.0 Beta"></a>
  <a href="LICENSE"><img src="https://img.shields.io/badge/licencia-AGPL--3.0-18794e" alt="Licencia AGPL-3.0"></a>
  <img src="https://img.shields.io/badge/hecho_en-Rust-9a5b00" alt="Hecho en Rust">
  <img src="https://img.shields.io/badge/macOS_%C2%B7_Linux-2f4a7d" alt="macOS y Linux">
</p>



<p align="center">
  <a href="#qué-lo-hace-distinto">Qué lo hace distinto</a> · <a href="#todo-lo-que-hace">Todo lo que hace</a> · <a href="#empezar">Empezar</a> ·
  <a href="#qué-tan-bien-funciona">Qué tan bien funciona</a> · <a href="#documentación">Documentación</a>
</p>

**RAGIS acompaña una investigación de principio a fin.** Reúne la literatura, la criba, la compara, analiza tus datos, ordena tu trabajo y
comprueba que cada cita diga lo que dices que dice. Funciona en tu propio equipo con modelos locales de [Ollama](https://ollama.com): de
serie, tus documentos no salen de él.

![Una respuesta de RAGIS: cada frase con su cita, su página y su veredicto](docs/imagenes/es/preguntar.webp)

## Qué lo hace distinto

| | |
|---|---|
| **Cada frase lleva su prueba** | ✓ la fuente lo dice · ? no consta · ✗ la fuente dice otra cosa. La cita abre el PDF en su página |
| **Dice «no está»** | Si tus artículos no contestan una parte de la pregunta, te dice cuál, en vez de rellenarla |
| **Todo queda en tu equipo** | Sin cuentas y sin telemetría. Lo que consulta fuera, y cómo cortarlo, está en [Privacidad](docs/PRIVACIDAD.md) |
| **Un solo sitio** | De la búsqueda en bases científicas a la respuesta a los revisores, sin pasar de programa en programa |
| **Tú decides** | No escribe por ti. Lo que propone la IA es una propuesta hasta que la aceptas |
| **Sin encierro** | Sale en Word, Excel, CSV, R, Python, RIS, BibTeX, REFI-QDA, GraphML, PowerPoint y Obsidian |

## Un recorrido completo

![Reunir, analizar y escribir](docs/imagenes/recorrido-es.svg)

## Todo lo que hace

### 1 · Reunir

![La biblioteca, con artículos de acceso abierto](docs/imagenes/es/biblioteca.webp)

**Literatura.** Busca a la vez en OpenAlex, Crossref y PubMed, y si las activas en Europe PMC, DOAJ, arXiv y otras; Scopus y Web of Science,
con tu clave. Traduce la búsqueda al inglés, quita repetidos y guarda la obra con su PDF abierto.
**Descubrir** parte de artículos que ya conoces y saca otros relacionados por sus citas, con el motivo de cada uno.

**Biblioteca.** PDF, Word, EPUB, HTML, carpetas enteras y tu **Zotero**, que se pone al día en los dos sentidos. Una **extensión del
navegador** guarda el artículo que estás leyendo. Comprueba cada DOI o ISBN, avisa de obras retractadas y de artículos que se contradicen a
sí mismos, y lee el texto en voz alta.

**Revisión sistemática.** Duplicados, cribado a ciegas entre dos personas, texto completo, extracción doble, riesgo de sesgo, certeza GRADE
y diagrama PRISMA 2020.

![El diagrama PRISMA 2020, dibujado con las decisiones de la revisión](docs/imagenes/es/revision.webp)

<details>
<summary><b>Reunir, en detalle</b></summary>

| | |
|---|---|
| **Busca como piensas** | Un tema, campos (`autor:Steger "meaning in life" año:2006-2012`), un DOI, PMID, ISBN o número de arXiv, o una referencia pegada de otro artículo. Lo que escribes en español se busca también en inglés |
| **Bases** | OpenAlex, Crossref, PubMed, Europe PMC, DOAJ y arXiv. SciELO, Redalyc y salud de América Latina, a través de OpenAlex. Scopus y Web of Science, con tu clave |
| **Vigilar** | Guarda una búsqueda y mira solo lo nuevo desde la última vez |
| **Descubrir** | Hasta 100 artículos de partida; resultados en lista, mapa, por autor o en línea de tiempo. No usa IA |
| **Importar** | PDF, Word, OpenDocument, EPUB, Markdown, HTML y texto; RIS, BibTeX, PubMed, EndNote, CSL-JSON, Web of Science y CSV; Zotero con etiquetas, subrayados y notas |
| **La ficha de cada artículo** | Datos oficiales con su procedencia, ideas con su frase y su página, notas y subrayados, cifras que no cuadran al recalcularlas y lo que declara sobre datos, financiación y ética |
| **PDF escaneados** | Se leen con OCR: Vision en macOS, Tesseract en Linux |
| **Revisión sistemática** | Traer y quitar duplicados, cribar con el teclado, segunda persona a ciegas con kappa, RoB 2, ROBINS-I, QUADAS-2 o QUIPS, tabla GRADE, PRISMA 2020 y PRISMA-S. Los registros van y vienen de ASReview y Rayyan. Ordena lo que conviene leer antes, pero nunca excluye por ti |
</details>

### 2 · Analizar

**Preguntar.** Tres maneras: *Rápida*, *Agente* (hace un plan que puedes corregir, busca cada parte y repite lo que no encuentra) y
*A fondo* (lee artículo por artículo). **Literatura abierta** pregunta también a las bases públicas y cuenta cuántos estudios apoyan un
«sí» y cuántos no.

**Matriz de evidencia.** Una fila por artículo y una columna por dato, cada celda con su frase literal. De ahí salen las contradicciones
entre estudios y el **metaanálisis**: efectos aleatorios, gráfico de bosque, subgrupos y sesgo de publicación.

![Una matriz de evidencia rellenada desde los PDF](docs/imagenes/es/matriz.webp)

**Mapa.** Qué temas se estudian juntos, quién cita a quién, qué huecos hay en tu biblioteca y cómo ha cambiado un concepto.

![Obras que citan varios de tus artículos y aún no tienes](docs/imagenes/es/mapa.webp)

**Análisis de datos.** Excel, SPSS o CSV, y 21 análisis: de una comparación de grupos a **ecuaciones estructurales**, invarianza e
imputación múltiple. Cada uno con su frase en APA, su lectura sencilla, los supuestos que no se cumplen y el guion en Python y en R para
repetirlo. Los cálculos los hacen guiones estadísticos, no la IA.

![Un modelo de ecuaciones estructurales, con datos inventados](docs/imagenes/es/analisis.webp)

<details>
<summary><b>Analizar, en detalle</b></summary>

| | |
|---|---|
| **Las tres maneras de preguntar** | *Rápida*: una sola búsqueda. *Agente*, la de partida: reparte la pregunta, busca cada parte y dice cuál falta. *A fondo*: recorre los artículos uno a uno y cuenta qué dice cada uno |
| **Matriz** | Columnas ya preparadas o tuyas; cada celda está comprobada, por revisar, no consta o corregida por ti. Otra persona puede extraer a ciegas. Sale en Excel, Word, OpenDocument, CSV, R y Markdown |
| **Metaanálisis** | REML con Knapp-Hartung, gráfico de bosque, heterogeneidad, subgrupos, metarregresión y sesgo de publicación, con su guion de R para `metafor`. Avisa de estudios repetidos y de errores sospechosos |
| **Mapa** | Temas, citas, huecos e historia de un concepto. Sale en SVG y GraphML (Gephi, Cytoscape, R) |

**Los 21 análisis:** describir variables · porcentajes con su margen · datos que faltan · comparar dos grupos · antes y después · tres grupos o más ·
tres momentos o más · ANCOVA · correlaciones · tabla cruzada · regresión lineal · regresión logística · mediación · moderación · ecuaciones
estructurales · fiabilidad · factorial exploratorio · factorial confirmatorio · invarianza entre grupos · cuántas personas hacen falta ·
precisión de una encuesta.
</details>

### 3 · Escribir

**Mi investigación.** Preguntas, objetivos, hipótesis, método y apartados, cada uno unido a lo que lo sostiene. RAGIS señala lo que aún no
tiene evidencia, arma la matriz de consistencia y prepara la charla o el póster en PowerPoint.

![El plan de una investigación y lo que queda por atar](docs/imagenes/es/investigacion.webp)

**Entrevistas y análisis cualitativo.** De la grabación al texto sin salir de tu equipo (en Mac), con el minuto de cada frase. Códigos,
memos, segunda persona a ciegas con kappa de Cohen, e intercambio en REFI-QDA.

**Verificar.** Sigue tu borrador y dice qué frase respalda cada artículo, cuál no y qué cuentas no cuadran. Encuentra citas sin referencia,
DOI que no existen y obras retractadas. Prepara la respuesta a los revisores y las preguntas de un tribunal.

![Un borrador con citas que dicen otra cosa y una que falta en la lista](docs/imagenes/es/verificar.webp)

**Citas en Word.** Escribe `[@soto2020]` y RAGIS pone la cita y la lista en 28 estilos, o en el de tu revista. Cambiar de estilo no toca el
resto del documento, y las citas valen también en Zotero.

<details>
<summary><b>Escribir, en detalle</b></summary>

| | |
|---|---|
| **Comprobar un manuscrito** | Word, OpenDocument, Markdown, Quarto, LaTeX o PDF. Lee cada artículo citado que tengas y dice si respalda tu frase |
| **Mientras escribes** | Sigue tu archivo. Si una frase afirma más que su fuente, propone hasta dónde llegar |
| **Guías de reporte** | Qué falta según PRISMA, STROBE, COSMIN, SRQR o COREQ |
| **Revisores y tribunal** | Parte la carta de la revista en comentarios y arma la respuesta con tus notas; te hace las preguntas que haría un jurado |
| **Entrevistas** | Texto, `.srt`, `.vtt`, `.sbv` o una grabación. Whisper funciona dentro de RAGIS y su modelo solo se baja si lo pides. Lo transcrito entra siempre como «por revisar» |
| **Datos personales** | Marca nombres, teléfonos, correos y lugares de una entrevista para que los quites |
| **Intercambio** | Códigos y memos en REFI-QDA, probado con archivos hechos para ello, todavía no con NVivo, ATLAS.ti o MAXQDA |
| **Panel para Word** | Buscar y citar donde está el cursor. Está incluido, pero aún no se ha probado en Word de verdad: úsalo con una copia |
</details>

### Y alrededor de todo

| | |
|---|---|
| **Proyecto** | Exigencias éticas por país, consentimiento, prerregistro, registro del uso de la IA y paquete reproducible para OSF o Zenodo |
| **Asistente** | Un botón en todas las pantallas: contesta con tus artículos, enseña los pasos y propone acciones. Nunca borra |
| **Equipos** | Un equipo hace de servidor: cuentas, papeles y permisos, con cada proyecto aparte ([EQUIPOS.md](docs/EQUIPOS.md)) |
| **Claude y otros asistentes** | Tu biblioteca por MCP: `claude mcp add ragis -- <carpeta>/bin/rust-ragis mcp` |

## Cómo funciona por dentro

```mermaid
flowchart LR
  A[Tus PDF, Word y Zotero] --> B[Texto página por página]
  B --> C[Búsqueda por significado<br/>bge-m3]
  Q[Tu pregunta] --> C
  C --> D[Modelo local<br/>con Ollama]
  D --> E{¿Lo dice<br/>la fuente?}
  E -->|✓ ? ✗| F[Respuesta con cita,<br/>página y veredicto]
```

Un solo programa en Rust sirve la interfaz web local y guarda todo en SQLite. Una segunda comprobación compara cada frase con el pasaje que
cita. Más en [Arquitectura](docs/ARQUITECTURA.md).

## Tus datos

| Se queda en tu equipo | Sale solo cuando tú lo decides |
|---|---|
| PDF, preguntas, respuestas, notas, entrevistas, grabaciones, datos y manuscritos | Búsquedas, DOI y títulos que van a las bases científicas, también al importar un archivo. El *modo sin red* lo corta |
| El modelo que responde y el índice de búsqueda | Pasajes y preguntas, si eliges Claude, OpenAI, Gemini u OpenRouter en vez del modelo local |
| Un registro encadenado de cada cambio | Lo que lea un asistente, si conectas uno por MCP |

Si declaras que tus datos pueden identificar a alguien, RAGIS solo permite modelos de tu equipo, salvo que tú lo autorices. RAGIS no cifra su
carpeta: activa FileVault o LUKS si trabajas con datos de participantes.

## Empezar

Necesitas macOS o Linux, 8 GB de memoria (mejor 16) y unos 10 GB de disco.

```sh
git clone https://github.com/jfguz/RAGIS.git && cd RAGIS
sh instalar.sh
```

El instalador pregunta lo necesario, enseña un resumen antes de tocar nada y dice qué falta: [Ollama](https://ollama.com) y dos modelos,
unos 5 GB. Después abre `http://127.0.0.1:19991`. La misma orden sirve para actualizar.

**¿Solo quieres verlo?** La pantalla de inicio ofrece una [biblioteca de ejemplo](ejemplo/LEEME.md) de acceso abierto: es la de estas
capturas.

<details>
<summary>Otras órdenes</summary>

```
sh instalar.sh --comprobar     mira si se puede instalar, sin cambiar nada
sh iniciar.sh                  lo abre sin instalarlo como servicio
sh desinstalar.sh              quita el programa y conserva tus datos
rust-ragis mcp                 servidor para asistentes
rust-ragis equipos             servidor para varias personas
rust-ragis idioma es|en        idioma de la interfaz
rust-ragis vincular <carpeta>  une tus PDF con los documentos que ya están
rust-ragis restaurar [copia]   vuelve a una copia de seguridad
rust-ragis fuentes             comprueba las bases de literatura
rust-ragis eval                mide la calidad con el conjunto de referencia
```

Todo lo tuyo está en `datos/`: copiar esa carpeta es copiar RAGIS entero.
</details>

Se ha instalado desde cero en macOS; **en Linux, solo en simulación**, y en Windows no se ha probado. Paso a paso:
[docs/INSTALAR.md](docs/INSTALAR.md).

## Qué tan bien funciona

Medido en un Mac mini M4 de 16 GB con un modelo local pequeño:

| | |
|---|---|
| Preguntas de un revisor sobre 13 artículos que RAGIS no había visto | **24 de 34 bien (71 %)** |
| Preguntas reservadas de la biblioteca de siempre, usadas una sola vez | 28 de 30 con todos los datos; se abstuvo en las 6 sin respuesta |
| Preguntas que piden varias cosas (Agente) | 23 de 26 partes; dijo cuáles faltaban en 6 de 6 |
| Celdas aceptadas de la matriz, artículos nuevos | 51 de 54 correctas en una medida y 23 de 26 en otra |
| Comprobador de citas, casos ya vistos | 0 de 120 frases falsas dadas por buenas; 2 de 80 verdaderas sin confirmar |

**Con tus artículos, espera unas tres respuestas buenas de cada cuatro.** Por eso cada frase lleva su cita, su veredicto y su página: abre
el PDF antes de citar.

> **Estado: V 0.1.0 Beta, la primera versión pública.** Hasta ahora la ha usado una sola persona. Las cifras las midieron la IA que escribió
> el programa y otras que no habían visto el código, todavía sin personas ajenas. Los límites, lo que falla y cómo repetir cada medida están en
> [docs/VALIDACION.md](docs/VALIDACION.md).

> **Idiomas, por ahora:** la interfaz y las respuestas salen en español o en inglés, pero lo que la IA escribe en las celdas de la matriz y los
> motivos que da *Verificar* salen siempre en español. Las citas se quedan en el idioma del artículo.

## Documentación

| Para usarlo | Para decidir si confiar | Para colaborar |
|---|---|---|
| [Guía de uso](docs/GUIA.md) | [Validación](docs/VALIDACION.md) | [Arquitectura](docs/ARQUITECTURA.md) |
| [Instalar](docs/INSTALAR.md) | [Privacidad](docs/PRIVACIDAD.md) | [Contribuir](CONTRIBUTING.md) |
| [Equipos](docs/EQUIPOS.md) | [Con qué se compara](docs/COMPARACION.md) | [Cambios](CHANGELOG.md) |
| | [Seguridad](SECURITY.md) | [Licencias](docs/LICENCIAS.md) |

## Licencia y cita

[AGPL-3.0 o posterior](LICENSE). Usarlo en tu investigación no te obliga a nada; publicar una versión modificada, o ponerla en un servidor
para otras personas, obliga a compartir su código. Los proyectos en los que se apoya están en [NOTICE](NOTICE). Para citarlo:
[CITATION.cff](CITATION.cff).

Hecho por **José Fernando Guzmán Madrid** · [jfguz.com](https://jfguz.com) · [ORCID](https://orcid.org/0000-0001-6447-2048)

<sub>El artículo de la primera captura es Sias y Turtle (2026), *The importance of baseline health in linking life purpose to longevity*,
[PLOS One](https://doi.org/10.1371/journal.pone.0349401), CC BY 4.0. Los datos del análisis son inventados.</sub>
