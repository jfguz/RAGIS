# Guía de RAGIS

Para quien investiga y no programa. *(English: [GUIDE.md](GUIDE.md).)*

1. [Instalar](#1-instalar) · 2. [Moverse](#2-moverse) · 3. [Proyecto](#3-proyecto) · 4. [Biblioteca](#4-biblioteca) ·
5. [Literatura](#5-literatura) · 6. [Revisión sistemática](#6-revisión-sistemática) · 7. [Preguntar](#7-preguntar) ·
8. [Matriz](#8-matriz) · 9. [Mapa](#9-mapa) · 10. [Análisis de datos](#10-análisis-de-datos) · 11. [Mi investigación](#11-mi-investigación) ·
12. [Verificar lo que escribes](#12-verificar-lo-que-escribes) · 13. [Ajustes](#13-ajustes) · 14. [Usarlo bien](#14-usarlo-bien) ·
15. [Lo que no hace bien](#15-lo-que-no-hace-bien) · 16. [Si algo falla](#16-si-algo-falla)

**Un recorrido de principio a fin:** declara tu proyecto → reúne artículos en *Literatura* → críbalos en *Revisión* → compáralos en
una *Matriz* → pregunta y mira los huecos en el *Mapa* → analiza tus datos → ordénalo todo en *Mi investigación* → escribe en tu procesador
de textos y compruébalo en *Verificar*. Cada parte sirve también por separado.

## 1. Instalar

Necesitas un Mac o Linux con **8 GB de memoria** como mínimo (16 GB recomendado) y 10 GB de disco.

1. Descarga el paquete de tu sistema, descomprímelo y, en una terminal, ejecuta el instalador dentro de su carpeta. Con el código, en vez
   del paquete, es la misma orden, y tarda más porque compila:

   ```sh
   sh instalar.sh
   ```

   Pregunta el idioma y si es para ti o para un equipo, mira tu ordenador, propone un valor para cada cosa y enseña un resumen. **No toca
   nada hasta que dices que sí.** Al final deja escrita la dirección y cómo parar, actualizar, copiar y quitar.
2. Instala [Ollama](https://ollama.com), que es gratis y hace funcionar los modelos en tu equipo. El instalador dice si contesta y qué
   modelos faltan (unos 5 GB entre los dos), y los descarga si se lo pides. A mano:

   ```sh
   ollama pull bge-m3
   ollama pull qwen3.5:4b-mlx
   ```

   La variante `-mlx` es para Mac con Apple Silicon; en Linux o Mac Intel es `qwen3.5:4b`, y el instalador ya lo tiene en cuenta.
3. Abre http://127.0.0.1:19991. **Ajustes → Puesta a punto** dice qué falta y te lleva a cada cosa.

Lo demás (un servidor, instalar sin preguntas, actualizar, quitarlo, usarlo sin instalar) está en [INSTALAR.md](INSTALAR.md).

El idioma se cambia en la bienvenida, en **Ajustes → General** o con `rust-ragis idioma en`.

## 2. Moverse

El menú va por fases: **Reunir** (Literatura, Revisión, Biblioteca), **Analizar** (Preguntar, Matriz, Mapa, Análisis) y **Escribir**
(Mi investigación, Verificar). Cada cosa que abres queda en una pestaña de arriba, hasta doce.

- **⌘K** (Ctrl+K en Linux) lleva a cualquier pantalla, artículo o matriz escribiendo su nombre, aunque lleve una errata.
- **/** busca en el texto de todos tus documentos.
- **Dos cosas a la vez:** en el botón **…** de las pestañas, «Ver al lado» abre otra pestaña a la derecha: dos artículos, un artículo y su
  matriz, tu plan y una respuesta. Cada lado se usa por su cuenta. Hace falta una ventana de al menos 1000 px de ancho.
- En ese mismo botón, «Fijar esta pestaña» la pone la primera y hace que no se cierre sola.
- Los paneles se ensanchan arrastrando la línea que los separa, y el menú se puede recoger.

Lo que tarda va a **Tareas**: puedes seguir trabajando, y pararlo. Si es largo, se ven sus fases (Buscar, Leer, Redactar, Comprobar) y en
cuál está de verdad; en una pregunta de dos partes puede volver de Leer a Buscar.

### Lo que espera tu decisión

En **Inicio**, «Por decidir» junta lo que propuso la IA o dice una base de datos y no cuenta hasta que lo decides tú: ideas sacadas de tus
artículos, celdas de una matriz por revisar, referencias que no coinciden con su registro oficial, DOI que no existen o son de otra obra,
contradicciones entre estudios y desacuerdos entre dos personas.
Cada cosa enseña en qué se basa (la frase del artículo con su página, o tu referencia al lado de la oficial) y, donde se puede, sus dos
respuestas. Si la frase no está tal cual en el artículo, no hay respuestas rápidas: hay que abrirlo con «Verlo». Todo lo que respondas se
deshace con «Deshacer» mientras no recargues la página.

### Ver la fuente sin salir de lo que lees

Pasa el ratón por una cita, llega a ella con el tabulador o tócala: sale una ficha con el autor, la página y el pasaje, con la frase que la
respalda señalada. Puedes entrar en la ficha con el ratón o con el tabulador; Escape la cierra. Funciona en las respuestas de Preguntar, en
el asistente, en las celdas y la síntesis de una matriz y en «Mientras escribes». Al pulsar la cita pasa lo mismo de siempre. En una
pantalla táctil, el primer toque de una cita de Preguntar o de la síntesis abre la ficha, y su botón, la fuente; en una celda, en el
asistente y en «Mientras escribes», el toque abre directamente lo de siempre, que ya la enseña.

### Filtros

En Biblioteca y Literatura, cada filtro puesto sale como una etiqueta: tócala para quitarlo, o usa «Quitar todos». En Literatura, los
filtros que van a las bases (años, tipo, idioma, acceso abierto) vuelven a buscar al quitarlos; los que se ponen sobre lo ya encontrado, no.

### El asistente

El botón redondo de la derecha (abajo; en una ventana estrecha, arriba) abre un panel que acompaña en cualquier pantalla. Escríbele con tus palabras:

- **«¿Qué dicen mis artículos sobre…?»** Contesta como Preguntar en modo Agente, con la cita y la página. Se abre y se guarda allí.
- **«Crea una matriz que se llame Duelo», «ordena por año», «baja mi plan en Word».** Hace el paso en la pantalla que tienes delante. Moverse o
  abrir un menú lo hace solo; lo demás, también bajar un archivo, te lo propone antes y espera tu «Hazlo». Escribe solo lo que tú dijiste. **Lo que borra o quita algo no
  lo pulsa nunca**: te señala el botón y lo decides tú.
- **«¿Cómo trabajo con otra persona?»** Una guía paso a paso que te lleva a cada pantalla y te enseña qué pulsar.
- **«¿Qué significa I²?», «¿por qué esta celda está en amarillo?»** Una definición fija, escrita y revisada de antemano, con la cifra que
  tengas en la pantalla.
- **«Revisa esta tabla»**, o el botón «Repasa esta pantalla». Mira con reglas fijas, sin IA, qué falta o qué está en duda: celdas por revisar,
  estudios sin peso, objetivos sin nada que los sostenga. No juzga si un estudio es bueno.
- **«¿Me puedo fiar de ti?»** Contesta con lo medido en [VALIDACION.md](VALIDACION.md), también lo que sale mal.

Si duda entre dos cosas, hace la más probable y ofrece las otras en «¿No era esto?». Cuando explica algo de la pantalla con el modelo, comprueba
cada frase con lo que se ve y calla las que no se sostienen. **Se equivoca:** entiende mal una de cada varias peticiones raras. Sin modelo
siguen funcionando las guías, las definiciones y el repaso. En un proyecto compartido, sin el permiso de IA también: solo te enseña lo que
puedes hacer y, si te falta un permiso, te dice cuál.

## 3. Proyecto

- **Datos del proyecto:** qué investigas, en qué países y si tus datos son anónimos o permiten identificar a alguien. Si lo permiten,
  RAGIS solo deja usar modelos de tu equipo, salvo que tú lo autorices, y queda anotado.
- **Ética:** las exigencias de cada país con su artículo y su fuente (Uruguay, Argentina, España, Unión Europea, Brasil, Chile, México,
  Colombia y Estados Unidos, más Helsinki y CIOMS), un protocolo, el consentimiento para cada país y versiones con fecha y huella.
  Para otros países no hay lista comprobada, y la aplicación lo dice. En México falta el Reglamento de la Ley General de Salud en
  Materia de Investigación, que no se pudo leer en la web oficial.
- **Prerregistro:** cuatro plantillas para escribirlo antes de recoger datos.
- **Uso de la IA:** qué se pidió a qué modelo, cuándo y con qué respuesta. Se exporta como anexo.
- **Archivo de auditoría:** cada cambio, con su fecha, en una cadena que delata si alguien la toca.
- **Paquete reproducible:** datos, guiones, resultados y bibliografía en un ZIP listo para OSF o Zenodo, con un programa que repite los
  análisis. Lo subes tú.

## 4. Biblioteca

**Añadir** admite PDF, Word (`.docx`), OpenDocument, EPUB, Markdown, HTML y texto; una carpeta entera; tu **Zotero** (con etiquetas,
subrayados y notas); un DOI o un ISBN; y listas de referencias en RIS, BibTeX, PubMed (`.nbib`), EndNote (`.enw`, `.xml`), CSL-JSON,
Web of Science y CSV con una columna de título.

Al escribir los autores a mano, una institución lleva una coma al final: `Naciones Unidas,`. Así no se parte en nombre y apellido. En los CSV
que bajas, un apóstrofo delante de `=`, `+`, `-` o `@` impide que la hoja de cálculo lo tome por una fórmula; RAGIS lo quita al volver a leerlo.

De cada archivo, RAGIS guarda una copia, lee el texto página por página y busca sus datos oficiales. **El archivo no sale de tu
equipo;** sale su DOI o su título, para preguntar a Crossref y a otras bases. En modo sin red, ni eso.

Si vuelves a traer una referencia que ya estaba, se completan sus campos vacíos y no se toca lo que habías escrito.

**Si un artículo se contradice, su ficha lo dice:** la edad media del resumen que no es la del método, hombres y mujeres que suman más gente
de la que hay, o un porcentaje que no sale de su base. Ves las dos frases y un botón abre el PDF en cada una. RAGIS solo compara números, sin
ningún modelo, y calla si no está claro que hablen de las mismas personas: que no diga nada no significa que el artículo esté bien.
**Preguntar** también avisa: si contesta con una de esas dos cifras, dice la otra y en qué página está. Y si toma de una tabla un porcentaje de
toda la muestra, dice cuánto es dentro del grupo.

Al abrir un documento ves el PDF al lado. En sus pestañas:

- **Ficha:** los datos de la obra y de qué base sale cada uno. Si el año o el DOI no son los de su registro, lo dice arriba, y también
  al exportar, porque así saldría en tu cita. Si ninguna base conoce la obra, RAGIS lee quién la firma y de qué año es en la primera
  página, y te pide que lo compruebes; si no lo tiene claro, lo deja en blanco. En **Corregir los datos** cambias cualquiera, y también la
  clave con la que la citas al escribir (`@soto2020`).
- **Ideas:** qué dice el artículo (hallazgos, definiciones, límites…), cada idea con su frase y su página. Las propone el modelo; valen
  cuando tú las aceptas.
- **Notas y recortes:** elige texto en el PDF para guardarlo, ponerle un código o copiarlo con su cita. Si lo escribes a mano, RAGIS lo
  busca en el texto palabra por palabra y, si no está, te lo dice antes de guardarlo como cita.
- **Cifras:** los resultados estadísticos del texto, los que no cuadran al recalcularlos y qué declara el artículo sobre datos,
  registro, financiación, intereses y ética.

En el menú **Más** de la Biblioteca:

- **Comprobar los identificadores:** que existan, que sean de esa obra y que no esté retractada.
- **Completar los datos:** ORCID, palabras clave, licencia, financiación.
- **Títulos como pide APA:** pasa «Meaning In Life» a «Meaning in life» y respeta los nombres propios que reconoce. Repásalos antes de
  aceptar.
- **Unir los PDF que ya tengo** y **buscar los PDF que faltan**, solo en copias legales de acceso abierto.
- **Lista de referencias** en 28 estilos (APA 7, Vancouver, Chicago, MLA, IEEE, ABNT, ISO 690…) o con el archivo CSL de tu revista. Si tu
  facultad pide «y» en vez de «&», elige «APA 7 en español (con «y»)».
- **Tu biblioteca en cifras:** obras por año, tipo y revista.
- **Notas para Obsidian**, enlazadas por artículo, tema y código, con un lienzo de la literatura.

**Traducciones y tesis.** Una traducción o una reedición se cita con sus dos años: rellena «Año de la obra original» en su ficha y sale
«(Frankl, 1946/2015)». En una tesis, «Repositorio» es donde está publicada; si no lo está, escribe «Tesis de doctorado no publicada» en su tipo.

### Llevarte lo tuyo

**Biblioteca → Más → Llevarme mis notas** (o el botón «Exportar» con varias obras elegidas, o el menú de un documento) saca tus notas, tus
subrayados con su página y el estado de lectura:
- **Markdown** y **CSV**: vuelven exactos.
- **RIS** (campo `N1`) y **BibTeX** (campo `annote`): las referencias con tus notas dentro, para Zotero, EndNote o Mendeley. Los saltos de
  línea viajan como «¶».

Para traerlas, **Añadir → Referencias** y elige el archivo. Lo que ya está no se repite y lo que tengas escrito no se cambia. Los códigos y
las entrevistas no van aquí: tienen su propia exportación.

### Cambiar varias fichas a la vez

Elige las obras y pulsa **Cambiar sus datos**: etiquetas (poner y quitar), año, revista, tipo y estado de lectura. Antes de aplicar ves cada
ficha con lo que tenía y lo que tendrá. **Deshacer** devuelve cada ficha a como estaba, también después de recargar o de cerrar RAGIS: está
en **Más → Cambios en varias fichas**, con los 100 últimos cambios. Si alguien de tu equipo cambió una ficha después, esa no se pisa y te lo
dice.

### Leer y escuchar

En un artículo, **Leer su texto** cambia las páginas del PDF por su texto, en la misma página; **Ver el PDF** vuelve. En **Letra y voz**
eliges el tamaño, el espacio entre líneas, el ancho y el fondo (claro, sepia u oscuro); se recuerdan en ese navegador. Puedes subrayar igual
que en el PDF.

**Escuchar** lee desde lo que ves, o desde lo que hayas elegido, y marca la frase. Teclas, con el texto enfocado: `P` lee o hace pausa, `←`
y `→` cambian de frase, `Esc` para. Con la lectura en marcha, pulsa una frase para seguir desde ella. Solo se usan voces instaladas en tu
equipo; si el navegador solo ofrece voces de internet, RAGIS lo dice y no las usa.

### Guardar desde el navegador
Estás leyendo un artículo en su página, pulsas el botón de RAGIS y la referencia pasa a tu biblioteca.

1. En RAGIS, abre **Ajustes, Navegador** y pulsa **Bajar la extensión**. Descomprímela y deja la carpeta «ragis-navegador» en un sitio fijo.
2. Instálala:
   - **Chrome**: abre `chrome://extensions`, enciende «Modo de desarrollador», pulsa «Cargar descomprimida» y elige la carpeta.
   - **Edge**: lo mismo, en `edge://extensions`.
   - **Firefox**: abre `about:debugging#/runtime/this-firefox`, pulsa «Cargar complemento temporal…» y elige «manifest.json». Firefox la quita al cerrarse, porque aún no está firmada por Mozilla.
   - **Safari**: todavía no.
3. En la misma pantalla, pulsa **Crear clave**, cópiala entera y pégala en la extensión. Se enseña una sola vez. Crea una por navegador.

Desde entonces, en la página de un artículo:

- Pulsa el icono de RAGIS. Verás el título, los autores, el año, la revista y el DOI, y puedes corregirlos.
- RAGIS comprueba el DOI y te dice si la obra está retractada, si hay una versión abierta y si ya la tienes. Si no hay DOI y encuentra uno que encaja, te lo propone.
- Añade etiquetas o una nota si quieres, y pulsa **Guardar**. No se guarda nada antes.
- Si la página es una lista de resultados, eliges cuáles (hasta 50 de una vez).
- El PDF se guarda si es de acceso abierto. Si ya lo tienes abierto en la pestaña, puedes pulsar **Guardar también este PDF**. La extensión no salta muros de pago.

La clave solo sirve para guardar: no deja leer tu biblioteca. La extensión solo habla con un RAGIS de tu mismo equipo. Para cortar el acceso, pulsa **Anular** en Ajustes, Navegador.

### Poner al día Zotero y RAGIS
Para traer tu biblioteca por primera vez, con sus PDF y subrayados, sigue usando **Biblioteca, Añadir, Desde Zotero**: no necesita internet ni clave. Para mantener las dos al día:

1. Abre **Ajustes, Zotero**. Crea una clave en zotero.org con «Allow library access». Si quieres llevar cambios a Zotero, marca también «Allow write access». Pégala en RAGIS.
2. Pulsa **Comparar ahora**. Verás qué dice cada lado: título, autores, año, DOI, revista, volumen, número, páginas, resumen y etiquetas.
3. Decide dato a dato: no tocar, traer a RAGIS o llevar a Zotero. Las etiquetas también se pueden juntar. RAGIS propone según quién cambió desde la última vez. Si cambió en los dos lados, no propone nada.
4. Pulsa **Aplicar**. Si algo cambió después de comparar, se salta y te dice qué fue.

Nunca se borra nada en ningún lado. No se comparan las notas, los adjuntos, las colecciones, el tipo de obra ni las bibliotecas de grupo. En un servidor de equipos, Zotero no está disponible.

## 5. Literatura

Busca a la vez en OpenAlex, Crossref y PubMed (y, si las activas, Europe PMC, DOAJ, arXiv, SciELO, Redalyc y salud de América Latina), quita los repetidos y ordena.

| Escribes | Qué hace |
|---|---|
| `sentido de vida en adultos mayores` | Busca el tema y también su traducción al inglés, que puedes corregir |
| `autor:Steger "meaning in life" año:2006-2012` | Campos (`autor:`, `título:`, `revista:`, `año:`), frase exacta y `-palabra` para excluir |
| `10.1037/0022-0167.53.1.80` | Un DOI, PMID, PMCID, ISBN o número de arXiv (o varios) |
| Una referencia copiada de otro artículo | La encuentra |

De cada resultado ves el resumen, los metadatos con su procedencia, el PDF si hay copia abierta, y qué cita y quién la cita. **Añadir
con su PDF** la guarda con el texto listo para preguntar. **Traerla entera a una revisión** lleva los resultados de la búsqueda, hasta 1 000 por base (o los
que pongas, con 5 000 como máximo). Si una base dio más, se dice cuántos: hay que acotar la búsqueda o bajarlos de su página.

**Vigilar** guarda una búsqueda. Cuando la vuelves a mirar en **Novedades**, solo sale lo que no había salido antes.

**Con la suscripción de tu universidad:** en **Ajustes → Bases científicas** puedes poner tu clave de Scopus o de Web of Science y la
dirección de acceso de tu biblioteca. Si no hay copia abierta, RAGIS te escribe la carta para pedir el artículo a quien lo firma. No
usa Sci-Hub ni sitios parecidos.

Sin clave, OpenAlex comparte un cupo diario pequeño entre todos los equipos de tu red. Una
[clave gratuita](https://openalex.org/settings/api) lo quita.

### Descubrir: de unos artículos que ya conoces a otros relacionados

En **Literatura → Descubrir** eliges unos artículos, las *semillas*, y salen otros relacionados con ellos por sus citas. No usa IA.

1. **Elige las semillas.** En la Biblioteca marca uno o varios documentos (o filtra y pulsa «Elegir todos») y pulsa «Descubrir a partir de
   estos». También desde la ficha de un documento, en «Más», o escribiendo sus DOI en «Colección nueva». Con una basta; con cinco o seis del
   mismo tema sale mejor. Caben 100.
2. **Espera.** Suele tardar menos de un minuto. Se ve el avance y se puede parar: lo que ya se consultó queda guardado.
3. **Mira por qué sale cada uno.** Por ejemplo: «Lo citan 4 de tus 7 artículos · Comparte 12 referencias con 3 de ellos». En «Con cuáles» está
   el desglose, semilla por semilla.
4. **Decide.** «Añadir a la biblioteca», «Descartar» (no vuelve a salir; se recupera en «Descartados») o «Explorar desde aquí» (pasa a ser
   semilla y se vuelve a buscar). Se pueden marcar varios a la vez.

Hay cinco maneras de verlo: **lista** (primero, los más cercanos), **mapa** (los 60 más cercanos; los puntos llenos son tus semillas; se puede
ordenar por año), **por autor**, **línea de tiempo** y **descartados**. Los filtros de año, idioma, tipo, acceso abierto y «Ocultar los que ya
tengo» valen para todas. Lo retractado sale marcado.

**Las colecciones** se guardan con su nombre. Volver a abrir una no pregunta nada a internet. Si añades o quitas semillas, «Buscar con los
cambios» solo pregunta por lo que aún no se sabía. «Más → Volver a consultarlo todo» lo pide de nuevo.

**Avisos.** «Avisarme de lo nuevo» vigila la colección. En «Novedades» salen los artículos desde el año pasado que citan alguna semilla o
comparten al menos tres referencias con ellas, con su motivo. Se miran cuando tú lo pides, como las demás búsquedas vigiladas.

**Qué se busca.** Lo que citan tus semillas, quién las cita, lo que comparte referencias con ellas y lo que se cita junto a ellas. El número
total de citas cuenta poco, para no enterrar lo reciente ni lo de regiones menos citadas.

**Lo que no hace.**
- Si una semilla no está en OpenAlex (muchos libros y revistas sin DOI), se dice cuál es y se sigue con las demás. Si Crossref tiene su lista
  de referencias, se usa.
- Dos artículos del mismo tema que no comparten ninguna cita no se encuentran así: para eso está la búsqueda por palabras. Pasa más en
  temas con pocas revistas en OpenAlex o con muchos libros.
- «Por autor» junta por apellido e inicial: dos personas con el mismo nombre salen como una.
- Sin clave, OpenAlex da un cupo diario pequeño para toda tu red. Una colección de cinco semillas gasta alrededor del 2 % de ese cupo. Con la
  clave gratuita (Ajustes → Bases científicas) es diez veces mayor. Si se acaba, se usan las referencias de Crossref y se avisa.

### Revistas latinoamericanas

En **Literatura** hay tres fuentes nuevas y un filtro por país (con «América Latina y el Caribe»):
- **SciELO**: no permite que un programa busque en ella. RAGIS busca en sus revistas a través de OpenAlex.
- **Redalyc**: no tiene búsqueda para programas (solo descarga completa por OAI-PMH). RAGIS busca, a través de OpenAlex, en la parte de
  Redalyc que OpenAlex guarda.
- **Salud, América Latina**: LILACS no admite programas sin una clave de BIREME. En su lugar, RAGIS busca en las revistas de salud de la
  región que están en OpenAlex. **No es LILACS**: para una revisión sistemática, busca también a mano en la BVS e importa el archivo RIS.

El país es el de la afiliación de los autores (o el de la revista en DOAJ). Crossref no sabe el país: con el filtro puesto no se le
pregunta.

## 6. Revisión sistemática

1. **Registros:** tráelos de Literatura, de archivos o de tu biblioteca. De cada búsqueda se guarda la base, la cadena, la fecha y
   cuántos resultados dio. Los duplicados se quitan solos, se ven y se pueden deshacer; dos informes del mismo estudio se pueden unir.
   Un artículo y su versión previa, su acta o su protocolo son dos publicaciones del mismo estudio: dilo ahí y PRISMA los cuenta como uno.
2. **Título y resumen:** se decide con el teclado. Cuando llevas unas cuantas decisiones, RAGIS puede poner delante lo que más se parece
   a lo que incluiste. **No excluye nada ni dice cuándo parar.**
   Si cambias los criterios cuando ya hay registros decididos, pide por qué, guarda lo que decían antes y lo pone en el anexo de la
   búsqueda. Con el protocolo ya guardado, lo pide siempre. No vuelve a cribar por ti.
3. **Texto completo:** contesta cada criterio con su pasaje y su página. Decides tú.
4. **Segunda persona:** criba a ciegas, ve el acuerdo (kappa) y resuelve los desacuerdos. En un servidor, cada persona ve lo que decidieron
   las demás cuando termina lo suyo. Una vez vistos los desacuerdos, lo que dijo cada quien queda fijo: los cambios se acuerdan ahí y se
   anota quién resuelve. De esas notas sale la frase para el método. Si casi todo se excluye, la kappa baja aunque coincidáis: la pantalla
   lo dice y da la kappa ajustada.
5. **Riesgo de sesgo:** RoB 2, ROBINS-I, QUADAS-2, QUIPS o preguntas para encuestas y estudios cualitativos. Unas preguntas de ayuda proponen
   un juicio; el que vale es el tuyo, con su razón. También puede hacerlo una segunda persona. Da la figura y la tabla.
   Escribe qué resultado valoras: RoB 2 juzga un resultado, no el estudio entero. La propuesta sigue su algoritmo.
6. **Certeza:** la tabla GRADE de resumen de resultados, por resultado, con sus motivos para bajar o subir. Sale «Sin valorar» hasta que
   decides los cinco motivos para bajar; «No baja» también se decide. Si pones a cuántas personas de cada 1000 les pasa sin la
   intervención, calcula cuántas más o menos serían, con su intervalo, a partir de un OR, un RR o un HR.
7. **PRISMA:** el diagrama de 2020 con sus dos vías y la lista de búsquedas de PRISMA-S. Si quitaste registros en la base antes de traerlos,
   ponlo en **Quitados antes de importarlos**: RAGIS no puede saberlo. Si guardaste una versión del prerregistro antes de empezar, aquí sale
   qué cambió desde entonces, cuándo y por qué. Lo que marca **Para repasar** no siempre es un cambio: compara palabras, no significados.

Los registros van y vuelven con ASReview y Rayyan. Las preguntas de ayuda del riesgo de sesgo son de RAGIS, no el texto oficial de cada
herramienta: enlaza al original.

## 7. Preguntar

Primero aparecen los pasajes de tu biblioteca; debajo se escribe la respuesta, con citas `[1]` que abren el PDF en su página.

| Señal | Qué significa |
|---|---|
| ✓ | El pasaje citado lo dice |
| ? | No consta en el pasaje: compruébalo |
| ✗ | El pasaje dice otra cosa. RAGIS la corrige o la quita, y te avisa |

Si tu biblioteca no trata el tema, dice **qué falta** en vez de inventar. Si preguntas por qué algo *causa* otra cosa y tus artículos
solo hablan de asociación, te lo dice y cuenta lo que sí encontraron.

- **Agente** (así empieza RAGIS): si pides varias cosas, hace un plan y busca cada una; si con lo que encuentra no basta, busca otra vez por
  sus otros nombres, con otras palabras o dentro de los artículos más cercanos, tres vueltas como mucho. Contesta lo que está y dice qué
  parte falta. En **Cómo lo buscó** se abre cada paso (qué buscó, qué encontró y cuánto tardó) y puedes **corregir el plan**: una pregunta por línea.
  Si preguntas cuántos estudios cumplen algo, lo cuenta además en tus matrices; si preguntas por *tus datos*, trae la frase de tus análisis.
  El recuento cuenta palabras tal como están escritas: con «no», «o», cifras o comparaciones no cuenta, y hay que mirarlo en la matriz.
  Si nombras a quien lo escribió («la cohorte de Howard»), lee primero su artículo. «No se encontró» quiere decir que no estaba en los
  pasajes leídos, no que no esté en tu biblioteca.
  Con **Si no está, buscarlo también en las bases de literatura** te da candidatos para lo que falte: solo sale la pregunta, y nada entra en tu
  biblioteca sin ti. No se busca fuera en modo sin red, ni si la conversación es sobre documentos que elegiste, entrevistas o los datos de
  tu estudio: la pregunta saldría a internet.
  Con «¿qué estudios encontraron que…?» lee uno a uno los seis artículos más cercanos y dice qué encontró cada uno, también el que lo
  matiza; tarda de uno a tres minutos. No es una búsqueda completa: para recorrerlos todos, una matriz. Con «¿coinciden Sutin et al. (2024)
  y Howard et al. (2025) en que…?» lee los dos, comprueba en cada uno lo que preguntas si comparten y dice qué encontró cada cual.
- **Rápida:** busca una sola vez y contesta. En el equipo de prueba (Mac mini M4) tarda entre 5 y 20 segundos; si pide una cifra difícil,
  hasta minuto y medio.
- **A fondo:** lee los artículos uno a uno y dice qué aporta cada uno. Encuentra más y tarda minutos. Los que solo hablan de algo cercano se
  vuelven a mirar enteros, por si lo dicen de paso; si no, van aparte y no entran en el resumen; con pocos artículos, el resumen cuenta lo de cada uno con su nombre. Arriba va un resumen comprobado contra lo que dicen esos artículos: si una frase decía de más, se cambia por lo que sí dicen, y
  puedes ver la que había. Si pides varias cosas a la vez, busca cada una; si pides un dato de un estudio concreto, no lo toma de otro. Un
  dato que el artículo copia de otro trabajo no lo da por suyo. Para dos o tres datos concretos en la misma pregunta, **Agente** acierta
  más y tarda menos.

Para «¿cuántos estudios usan el PIL?» hace falta una matriz, y RAGIS te la propone.

### Preguntar a la literatura abierta

Abre **Preguntar** y pulsa **Literatura abierta**. Escribe la pregunta y pulsa **Ver qué se buscaría**. RAGIS propone unas pocas palabras,
en tu idioma y en inglés, y enseña la cadena exacta que recibiría cada base. Todavía no ha salido nada. Cambia lo que quieras y pulsa
**Aceptar y buscar**.

Hay dos respuestas, separadas:
- **En tu biblioteca**: la misma que daría Preguntar en modo rápido.
- **En la literatura abierta**: lo que dicen los estudios encontrados, con un número en cada frase. Cada frase se comprueba con el texto que
  se leyó; lo que no se sostiene va marcado o se quita.

De fuera se lee el **resumen**. Si el resumen no responde y el artículo está abierto en Europe PMC, se leen además los párrafos que tratan
de lo que preguntas. Cada estudio dice cuál de los dos se leyó: un resumen no es el artículo.

**Cuántos apoyan.** Si la pregunta es de sí o no y responden cinco estudios o más, verás cuántos apoyan el sí, cuántos no y cuántos dan
resultados mixtos. Pulsa un número para ver su lista, con la frase, el diseño y la muestra de cada uno. Las revisiones van aparte, porque
juntan estudios que quizá ya estén en la lista. Un estudio repetido cuenta una vez; los preprints van marcados; los retractados se enseñan y
no cuentan. **Contar estudios no es pesar la evidencia**, y la clasificación la hace un modelo que en nuestra prueba acertó unas 7 de cada
10: compruébala en la frase. Su fallo más común es dar por respuesta un estudio que trata de algo parecido. En cada estudio puedes
decir que sí o cambiarlo: se vuelve a contar, y al exportar consta cuántas comprobó una persona y cuáles cambió.

**Guardar.** Elige estudios y llévalos a tu biblioteca, a una matriz o a una revisión. **Exportar** da un texto con la respuesta, un párrafo
para el método (bases, fecha, consulta, cuántos se miraron) y la tabla de estudios.

Con datos identificables de participantes, o con el modo sin red, no sale nada: solo contestan tu biblioteca y el modelo de este equipo.

## 8. Matriz

Una fila por artículo y una columna por dato: diseño, n, país, instrumentos, resultado, tamaño del efecto… Hay plantillas de
psicometría, marco teórico, calidad y ensayos, y puedes escribir tus columnas. Se rellena en segundo plano, artículo por artículo. La de
ensayos saca n, media y desviación de cada grupo, o cuántas personas tuvieron el suceso, y pasa sola al metaanálisis: compruébala antes con
sus frases.

Cada celda guarda su frase literal y su página:

- **Comprobada:** la frase existe y las cifras coinciden. No garantiza que el dato esté bien entendido: en la prueba con diez
  artículos, 3 de cada 100 estaban mal y otras 6 incompletas. Con otros tres artículos salió peor: 25 de 30 bien, y 1 de las malas llevaba
  esta marca.
- **Por revisar:** no se encontró la frase exacta. **No consta:** el artículo no lo dice. **Corregida por ti:** no se vuelve a tocar.

En **Comparar → Segunda persona**, otra persona saca los mismos datos sin ver los tuyos. Después se comparan, se acuerda lo que no coincide y
sale una frase para el método. Si ya había visto la matriz, dilo: no es independiente.

Desde ella:

- **Contradicciones:** estudios que dicen lo contrario y en qué se diferencian (población, medida, diseño).
- **Metaanálisis:** efectos aleatorios (REML con Knapp-Hartung), gráfico de bosque, heterogeneidad, subgrupos y, con bastantes estudios, metarregresión y
  sesgo de publicación. Descarga también el guion de R para `metafor`. Si todos los estudios usan la misma escala, elige la diferencia de
  medias en puntos. «Antes de fiarte» avisa de un estudio repetido, del mismo grupo de comparación en varias filas, de intervalos
  descentrados y de errores típicos puestos como desviaciones. Avisa: no quita nada. Si un estudio aporta varias filas, al lado sale el
  intervalo que lo tiene en cuenta, y si cambia la conclusión.
- **Escalas e instrumentos:** qué escalas aparecen en tu biblioteca, en qué estudios y con qué fiabilidad.
- **Exportar** a Excel (con la frase y la página de cada celda en otra hoja), Word, OpenDocument, CSV, R y Markdown. Word sale en A4 o en
  carta, según **Ajustes → General**.

## 9. Mapa

- **Temas:** qué se estudia junto y con qué fuerza. Al tocar un tema o una línea salen los artículos.
- **Citas:** quién cita a quién dentro de tu biblioteca, y qué obras citan varios de tus artículos y tú no tienes.
- **Huecos:** cruces de temas, poblaciones o métodos que casi nadie ha mirado **en tu biblioteca**. Que falte ahí no quiere decir que
  no exista: búscalo en las bases antes de llamarlo hueco.
- **Historia de un concepto:** cómo lo define cada autor, por años.

Se bajan como SVG o como GraphML (Gephi, Cytoscape, R).

## 10. Análisis de datos

Trae tu tabla en Excel, SPSS (`.sav`), OpenDocument o CSV. Dice qué análisis pide cada pregunta:

- **Conocer los datos:** describir, porcentajes con su intervalo, y qué datos faltan y dónde.
- **Comparar:** dos grupos, tres o más, antes y después, tres momentos o más de las mismas personas, y grupos descontando cómo empezó cada
  persona (ANCOVA).
- **Relacionar:** correlaciones, tabla cruzada, regresión lineal y logística, mediación y moderación: si la relación cambia según otra
  variable, y desde qué valor.
- **Medir:** fiabilidad, factorial exploratorio y confirmatorio, e invarianza entre grupos.
- **Modelar:** ecuaciones estructurales, con efectos indirectos.
- **Planear:** cuántas personas hacen falta, y qué margen de error tiene una encuesta.

De cada uno obtienes la frase en APA, una lectura en palabras sencillas, las tablas, una gráfica, **los supuestos que no se cumplen** y
el guion en Python y en R para repetirlo. Los cálculos los hace Python: la primera vez, un botón descarga lo que falta (tu equipo
necesita Python 3.9 o posterior). Con pocos casos, la conclusión
de una tabla sale de la prueba exacta; con muchas correlaciones, la p va corregida por Holm. Si faltan datos, RAGIS no los rellena por
su cuenta: puedes pedir la imputación múltiple, y se ve al lado lo que darían solo las filas completas.

**Entrevistas y códigos** cruza lo que dijo cada persona con lo que contestó en la encuesta. Antes de importar una entrevista, RAGIS
marca nombres, teléfonos, correos y lugares para que los quites. Una entrevista que aún no tiene códigos no cuenta en la tabla: RAGIS dice
cuántas son. El archivo de auditoría anota qué hiciste con una entrevista, no lo que dijo la persona. Si borras una entrevista, tus memos sobre ella se quedan: bórralos en Memos si la persona retira su participación.

### Ecuaciones estructurales

**Análisis → Predecir y explicar → Ecuaciones estructurales.** Junta factores y regresiones en un mismo modelo. Se escribe de dos maneras
que son la misma: con los botones (un factor, una flecha, una relación sin dirección) o en el recuadro, con la sintaxis de lavaan:

    Apoyo =~ item1 + item2 + item3
    Bienestar =~ item4 + item5 + item6
    Bienestar ~ a*Apoyo + edad
    notas ~ b*Bienestar
    ind := a*b

Un nombre con espacios va entre comillas `` `así` ``. Dos valores con la misma etiqueta son el mismo. Salen los coeficientes con su error, p
y estandarizados; χ², CFI, TLI, RMSEA con intervalo y SRMR; cada recorrido indirecto y el total con su intervalo por remuestreo (1000 o 5000
remuestras); R², residuos mayores y el dibujo.

- **Estimación.** MLR (la de omisión) corrige errores y ji cuadrado si los datos no son normales. ML es la clásica.
- **Si faltan datos.** FIML usa a todas las personas. Supone que lo que falta depende solo de lo que sí se contestó, y eso no se puede
  comprobar.
- **Avisa** si el modelo no está identificado (y dice qué valores no se pueden separar), si no llega a una solución o si la solución es
  imposible (varianza negativa): entonces no se interpreta.
- **No hace:** ítems de menos de cinco opciones con WLSMV, modelos multinivel, índices de modificación. El guion de R sirve de punto de
  partida.

### Invarianza entre grupos

**Análisis → Validar una escala → Invarianza entre grupos.** Prueba cuatro pasos, cada uno más exigente: configural, métrica, escalar y
estricta. Da Δχ², ΔCFI y ΔRMSEA, y dice qué se puede comparar hasta donde se sostiene: relaciones (métrica), medias de los factores
(escalar), puntuaciones sumadas (estricta). Un paso se da por bueno si el CFI no baja más de 0,010 y el RMSEA no sube más de 0,015: son
orientaciones, no una prueba.

La invarianza **parcial** solo se hace si la pides y marcas qué queda libre; el resultado lo dice. RAGIS enseña qué ítem empeora más el
ajuste, pero no lo libera por su cuenta.

### Imputar lo que falta

En **Describir, Comparar dos grupos, Correlaciones, Regresión lineal y Regresión logística**, en «Si faltan datos», elige **Imputar varias
veces y unir**. Cada hueco se rellena varias veces con valores posibles, el análisis se hace en cada copia y todo se une con las reglas de
Rubin. Al lado sale siempre lo que darían solo las filas completas.

- **Copias, vueltas y semilla** están a la vista. Con la misma semilla sale siempre lo mismo.
- **Otras variables que ayudan** no entran en el resultado, pero hacen mejor la imputación.
- **Info. perdida** es la parte de lo que se sabría con todos los datos que se perdió con los huecos.
- **Cómo se rellenan los números.** «Una persona parecida» (pmm) da siempre valores reales de la escala. Si falta mucho y sobre todo en los
  valores altos o en los bajos, sus intervalos salen estrechos: usa «una regresión y su azar» (norm) y compara.
- Supone que los huecos dependen solo de lo que sí está en la tabla (MAR). Con los datos no se puede comprobar: hay que razonarlo.
- Para comparar tres grupos o más con imputación, usa la regresión lineal con el grupo como predictor.

### Personas que van por grupos

En la **Regresión lineal**, elige los errores **Robustos por grupos (CR2)** y di quiénes van juntos (clase, centro, familia). Sirve también
con pocos grupos: cada coeficiente lleva sus grados de libertad (Satterthwaite). Con menos de 4, su p no es de fiar y se avisa.

### Datos con su diccionario

En **Análisis → tu archivo**, en el menú de la rueda, **Descargar con su diccionario** da un ZIP con dos CSV: los datos y las etiquetas,
códigos y valores perdidos. RAGIS vuelve a leer ese ZIP sin perder nada.

## 11. Mi investigación

- **Plan:** preguntas, objetivos, hipótesis, variables, método y los apartados de tu texto: un artículo, un informe, un libro o una tesis. A cada uno le unes lo que lo sostiene: ideas, recortes,
  respuestas comprobadas, celdas, análisis. La ficha de cada pregunta pide también **qué la refutaría**.
- **Matriz de consistencia**, a partir del plan.
- **Códigos** y **memos** para el análisis cualitativo. Al unir dos códigos, la descripción del que desaparece
  se añade a la del otro. Se exportan en REFI-QDA, el formato que leen QualCoder,
  ATLAS.ti y NVivo; no se ha probado a abrirlos en ninguno de los tres. **Exportar** baja también el libro de códigos y los memos para
  el anexo, en Word, OpenDocument, Markdown, LaTeX o CSV. Si en la descripción de un código escribes «Cuándo se usa:», «Cuándo no:» o
  «Ejemplo:», cada cosa sale en su columna. Revisa los ejemplos: son palabras de tus participantes.
  - **Segunda persona.** En Códigos → Método, otra persona codifica la misma entrevista sin ver lo tuyo. Al comparar ves, código a código, en
    cuánto coinciden y la kappa de Cohen, y entre las dos personas resuelven cada desacuerdo diciendo por qué. Con menos de 20 partes, la kappa no es de fiar.
  - **Historia de los códigos:** cuándo se creó, cambió, unió, dividió o borró cada uno, quién lo hizo y por qué.
  - **Códigos nuevos por entrevista:** cuántos aporta cada una. No dice si ya basta: eso lo decides tú.
  - **Corregir el texto** de una entrevista ya codificada, por una errata o un nombre que se escapó: los recortes y sus códigos se quedan en
    su sitio. Lo de antes puede seguir en copias de seguridad, notas, memos y preguntas.
- **Presentar:** la charla según los minutos que tengas, o un póster A0, en PowerPoint, con las fuentes en las notas.
- **Uso de la IA:** la declaración para tu publicación.

El texto lo escribes tú: RAGIS no lo redacta por ti.

### Entrevistas con sus minutos

**Códigos → Añadir entrevista** admite texto y también transcripciones con tiempos: **.srt**, **.vtt** (las de Teams, Zoom y YouTube) y
**.sbv**. RAGIS guarda quién habla y cuándo. Al lado de cada intervención sale su minuto, y al codificar o citar, el recorte lleva el suyo
(«min 12:40»). Si el archivo viene dañado, entra lo que se entiende y te dice qué no.

**Exportar**, en la página de la entrevista, la devuelve en .vtt, .srt o CSV (una fila por frase, con sus tiempos), y en Word, OpenDocument,
Markdown y LaTeX. Corregir el texto o quitar datos personales no mueve los minutos.

### De la grabación al texto, sin salir de tu equipo

En el mismo sitio, elige la grabación (.m4a, .mp3, .wav, .mp4, .mov, .flac u .ogg; hasta 2 GB). La pasa a texto Whisper, dentro de RAGIS: ni
el audio ni el texto salen de tu equipo. Hace falta un modelo, que **solo se baja si lo pides**; antes ves su tamaño, su licencia y de dónde
viene:

- **Whisper large-v3-turbo:** 1,62 GB, licencia MIT. Es el que mejor entiende.
- **Whisper small:** 0,97 GB, licencia Apache-2.0. Ocupa menos y se equivoca más.

Una hora de entrevista tarda unos 18 minutos en un M4; puedes pararla y seguir trabajando mientras. Lo que sale entra siempre como **por
revisar**: el modelo cambia palabras, se salta otras y **no sabe quién habla**. Corrígelo con la grabación al lado (**Alt+P** la hace sonar
desde donde está el cursor) y pulsa **Dar por revisada**. RAGIS señala los minutos donde el modelo estuvo menos seguro. **Mira
bien los nombres de personas y lugares:** es lo que más confunde, y un nombre mal escrito también se le puede escapar a **Quitar datos
personales**.

Solo funciona en Mac. En otro sistema, transcribe con otro programa y trae su .srt o .vtt. Las notas de voz de WhatsApp (.opus) no se leen:
expórtalas antes como .m4a o .mp3. **Las grabaciones no van en las copias de seguridad de RAGIS:** guárdalas donde diga tu plan de datos.
**Más → Borrar la grabación** quita la de RAGIS y deja el texto.

### Traer un proyecto de otro programa

**Traer un proyecto REFI-QDA**, en Añadir entrevista, trae códigos con el nombre de quien puso cada uno, textos codificados y memos de
QualCoder, NVivo, ATLAS.ti o MAXQDA. De cada texto propone qué hacer, y tú lo cambias si no acierta: añadirlo como **entrevista**, como
**artículo** de la biblioteca, **juntar** lo codificado con un texto que ya tienes (aunque le hayas cambiado nombres o erratas) o **no
traerlo**.

Al juntar, tus palabras, códigos y notas se quedan como están y solo se suma lo que falta. Traer dos veces lo mismo no repite nada. No trae
PDF, audio ni vídeo, y no busca datos personales: quítalos antes, o después con «Más → Quitar datos personales». Admite hasta 300 MB y 200
niveles de códigos. Se ha probado con archivos hechos para la prueba, no con uno de esos programas.

## 12. Verificar lo que escribes

- **Un manuscrito** (Word, OpenDocument, Markdown, Quarto, LaTeX o PDF): lee cada artículo citado que tengas y dice si respalda tu frase.
  Señala citas que no están en la lista, referencias que nadie cita, DOI que no existen o son de otra obra y artículos retractados.
- **Mientras escribes:** sigue tu archivo, o un párrafo pegado, y dice de cada frase qué la respalda, qué la contradice, qué cita lleva
  otro año o no existe, y qué cuentas no cuadran. Si la frase afirma más que su fuente, propone hasta dónde llegar.
- **Poner las citas:** escribe `[@clave]` en tu documento y RAGIS las cambia por citas y añade la lista de referencias.
- **Guía de reporte:** qué falta según PRISMA (sus 42 apartados), STROBE, COSMIN, SRQR o COREQ (entrevistas y grupos focales).
- **Tribunal:** las preguntas que te haría un jurado, con el punto débil del que salen.
- **Revisores:** parte la carta de la revista en comentarios, une a cada uno el cambio y el artículo que lo respalda, y arma la
  respuesta. El borrador de la IA solo dice lo que hayas anotado: cuanto más cuentes, mejor saldrá.
- **Una frase** y **Referencias y DOI:** para comprobar algo suelto. Si Crossref no encuentra una referencia, se dice: puede ser un libro o
  una tesis, o puede no existir.

RAGIS no cambia tu archivo: te da otro.

### Citar en Word y cambiar de estilo
Un documento de Word con citas de RAGIS se puede pasar de un estilo a otro cuando quieras, con su lista de referencias. Las citas se guardan
con el mismo formato que usa Zotero: el documento vale en los dos programas, y sin ninguno se lee como texto normal.

1. En **Verificar, Poner las citas**, elige tu documento (`.docx`). RAGIS te dice cuántas citas tiene, en qué estilo están y cuáles no están
   en tu biblioteca.
2. Elige el estilo y el idioma de la lista, y pulsa **Poner las citas**.
3. Baja el resultado. Tu archivo no se guarda en RAGIS.

Para añadir citas, escribe su clave en el texto y vuelve a subir el documento:

| Escribes | Sale en APA |
|---|---|
| `[@soto2020]` | (Soto, 2020) |
| `[véase @soto2020, p. 15; @perez2019]` | (Pérez, 2019; véase Soto, 2020, p. 15) |
| `@soto2020` | Soto (2020) |
| `[-@soto2020]` | (2020) |
| `[@bibliografia]` | La lista de referencias, en ese sitio |

- Valen dentro de tablas, notas al pie y cuadros de texto.
- Lo que no es una cita no cambia: ni comentarios, ni imágenes, ni notas, ni cambios controlados.
- Si cambiaste una cita a mano, se queda como la dejaste. Puedes marcar que se vuelva a escribir.
- Una cita que está dentro de un cambio sin aceptar no se toca, y se te dice.
- Con un estilo de notas al pie, las citas pasan a notas; si vuelves a un estilo de paréntesis, vuelven al texto.

**LibreOffice:** abre el `.docx` y guárdalo como `.docx`. **Google Docs:** al subir el documento, las citas pasan a ser texto corriente y ya
no se pueden cambiar de estilo. Escribe allí con claves, baja el documento con Archivo, Descargar, Microsoft Word, y pon las citas al final.

### El estilo de tu revista
Junto al estilo, pulsa **Buscar por revista**. La primera vez, RAGIS baja la lista oficial de estilos (unos 3 MB). Después buscas en tu
equipo y, al elegir uno, baja solo ese. Si la revista usa el estilo de otra, RAGIS baja también ese y te lo dice. Los nombres de las
revistas salen enteros: si tu revista los pide abreviados, abrévialos al final.

### Panel para Word (sin probar todavía en Word de verdad)
Un panel a la derecha de Word para buscar en tu biblioteca, citar donde está el cursor, cambiar de estilo y mirar si la fuente dice lo que
escribes. Hace falta Word 16.70 o posterior (Office 2024 o Microsoft 365). Úsalo primero con una copia de tu documento.

1. En **Verificar, Poner las citas, Panel para Word**, pulsa **Encender el panel** y copia la clave. Se enseña una sola vez.
2. Word solo abre el panel si tu equipo se fía del certificado de RAGIS. Lo decides tú: la pantalla te da la orden para Terminal, o puedes
   bajarlo y abrirlo con Acceso a Llaveros. Solo vale para «localhost» y no puede firmar otros. RAGIS no lo instala por ti.
3. Baja el archivo del panel y guárdalo en `~/Library/Containers/com.microsoft.Word/Data/Documents/wef`. Si la carpeta no existe, créala. En
   Windows, la pantalla explica cómo ponerlo en una carpeta compartida.
4. Cierra Word del todo y ábrelo. El panel está en Inicio, Complementos, RAGIS. Pega la clave.

- Con estilos de notas al pie o de números volados, el panel no puede cambiar las citas: guarda el documento y súbelo en «Poner las citas».
- **Apagar el panel** borra la clave y el certificado de RAGIS. Si dijiste a tu equipo que se fiara de él, quítalo también en Acceso a
  Llaveros: busca «RAGIS en este equipo».

## 13. Ajustes

- **Modelos:** de serie, los de tu equipo (Ollama, LM Studio u otro compatible). También Claude, OpenAI, Gemini u OpenRouter con tu
  clave: entonces **las preguntas y los pasajes que se usan van a ese proveedor**, y se te avisa antes. Más en
  [PRIVACIDAD.md](PRIVACIDAD.md).
- **Copias de seguridad:** una al día con los PDF, y se guardan las 7 últimas. Puedes tener otra en un segundo disco. Copiar la carpeta
  `datos/` es copiar RAGIS entero, también a otro equipo.
- **Puesta a punto:** todo lo que se decide al empezar, cómo está, qué falta y dónde se cambia.
- **Contraseña:** si alguien más usa este equipo. RAGIS solo escucha en él: para entrar desde otro hace falta además un programa que lleve
  la conexión con cifrado (Tailscale Serve, Caddy…) y escribir aquí el nombre con el que entras. Para trabajar entre varias personas, mira
  [EQUIPOS.md](EQUIPOS.md).
- **Con Claude:** `claude mcp add ragis -- <carpeta>/bin/rust-ragis mcp` le da acceso a tu biblioteca.

## 14. Usarlo bien

1. **Lee el pasaje antes de citar.** Un ✓ quiere decir que la fuente lo dice, no que sea verdad.
2. **Cita el artículo, no a RAGIS.**
3. **Asociación no es causa.** El verificador lo tiene en cuenta, pero tú también.
4. **Relee los números**, sobre todo los que vienen de tablas.
5. **Ninguna búsqueda es exhaustiva.** Para una revisión, busca también en las bases de tu campo.
6. **Lo que propone la IA es una propuesta** hasta que tú la aceptas: ideas, celdas, juicios, códigos.
7. **Revisa las normas de tu universidad o revista** sobre declarar el uso de inteligencia artificial.

## 15. Lo que no hace bien

- **Las cifras de calidad las midió la misma IA que escribió el programa**, sobre una sola biblioteca de psicología. Faltan preguntas y
  etiquetas hechas por personas. Detalle en [VALIDACION.md](VALIDACION.md).
- **El modelo local es pequeño.** A veces calla algo que sí está, o pone en duda una frase buena.
- **Las tablas de los PDF** se leen mejor que antes, pero las complicadas se confunden. Los PDF escaneados dependen del OCR (Vision en
  macOS, Tesseract en Linux).
- **La matriz no detecta una mala traducción.** Caso real: puso «hispanohablantes» donde el artículo decía *English-speaking*.
- **«Mejores» favorece lo muy citado**, es decir, lo antiguo y lo escrito en inglés. Para lo nuevo, ordena por fecha.
- **No todos los artículos abiertos se pueden ver:** algunas editoriales bloquean la descarga aunque el artículo sea gratis.
- **SciELO, Redalyc y LILACS** no dejan que un programa busque en ellas. RAGIS llega a sus revistas por OpenAlex, y lo dice. No equivale a buscar
  en LILACS.
- **Literatura abierta** clasifica bien unos 7 de cada 10 estudios: a veces da por respuesta uno que trata de algo parecido, y casi no reconoce los
  resultados mixtos.
- **Los guiones de R** se han ejecutado con R 4.6.2 y datos inventados; casi todos los números coinciden. No se han probado con otras versiones.
- **Pasar la voz a texto** solo funciona en Mac. En español cambia entre 1 y 3 palabras de cada 100, pero está medido con voces sintéticas: con
  personas saldrá peor. Revisa siempre lo que sale con la grabación.
- **Linux** solo se ha probado en simulación y **Windows**, nunca.

## 16. Si algo falla

**Ajustes → Estado** revisa la base, Ollama, los modelos, el OCR y las copias, y dice cómo arreglar lo que falte. Si el problema
sigue, abre un aviso en el repositorio con lo que hiciste, lo que esperabas y lo que pasó; no pegues texto de tus artículos.
