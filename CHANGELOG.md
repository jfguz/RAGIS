# Cambios

Formato de [Keep a Changelog](https://keepachangelog.com/es-ES/1.1.0/). La 0.1.0 Beta es la primera versión pública.

## 0.1.0 Beta — 28 de diciembre de 2026

RAGIS acompaña ahora una investigación de principio a fin. Lo que se midió está en
[docs/VALIDACION.md](docs/VALIDACION.md).

### Nuevo
- **Proyecto:** datos del estudio, exigencias éticas de ocho países y de la Unión Europea con su fuente, protocolo y consentimiento,
  prerregistro, registro del uso de la IA, archivo de auditoría y paquete reproducible para OSF o Zenodo.
- **Mapa:** temas, citas, huecos e historia de un concepto.
- **Análisis:** tablas de Excel, SPSS, OpenDocument o CSV; 21 análisis con su frase en APA, sus supuestos y sus guiones de Python y R;
  encuestas y entrevistas juntas.
- **Mi investigación:** plan, matriz de consistencia, códigos, memos, y la charla o el póster en PowerPoint. El libro de códigos y los memos se bajan
  para el anexo. Una segunda persona codifica a ciegas y se mide el acuerdo, y se corrige el texto de una entrevista sin perder sus códigos.
- **Entrevistas con sus minutos:** se traen transcripciones .srt, .vtt (Teams, Zoom, YouTube) y .sbv con quién habla y cuándo; el minuto va en
  cada recorte y cita, y se exportan con sus tiempos.
- **De la grabación al texto**, dentro del Mac, con Whisper. El modelo solo se baja si lo pides y lo que sale entra «por revisar», con la
  grabación al lado. Con voces sintéticas falló 1 palabra de cada 80 en español y 1 de cada 40 con ruido; con voces reales no se ha medido.
- **Proyectos REFI-QDA** de otro programa: de cada texto eliges si es una entrevista, un artículo, si se junta con uno que ya tienes o si no
  se trae.
- **Un artículo que se contradice** (dos cifras para lo mismo, partes que no suman, porcentajes que no salen de su base) lo dice en su ficha, y también en
  Preguntar cuando la respuesta usa una de esas dos cifras.
- **Preguntar** nombra la escala o el cuestionario cuando se pregunta con qué se midió; aclara si un porcentaje de una tabla es de toda la muestra o
  del grupo, y **A fondo** responde a «¿qué ventajas encontró X?» aunque X encontrara lo contrario, y dice qué daba por hecho la pregunta.
- Si una revista publica el **resumen en varios idiomas**, Preguntar y A fondo leen uno solo y usan el sitio para el cuerpo del artículo. Antes, las tres
  versiones ocupaban casi todo lo que se leía de él.
- **A fondo** contesta entero en el idioma de la pregunta, y ya no deja entre los «cercanos» un artículo que sí relaciona lo que se pregunta.
- **A fondo** pregunta aparte lo que su resumen deja sin contestar; si tampoco sale, dice qué parte falta. Cada cita abre la frase de la que
  salió.
- **«¿Qué estudios encontraron…?»** en Preguntar se contesta estudio por estudio, con su nombre. Antes salía una frase general.
  «¿Coinciden X e Y en que…?» lee los dos artículos, comprueba en cada uno lo que se pregunta si comparten y dice qué encontró cada uno.
- **Comparar estudios nombrados por su tema, su revista o su muestra** («la escala adaptada al cingalés y la china», «los dos artículos de la
  Revista…»): RAGIS averigua cuáles son, le pregunta a cada uno y dice de cuál no halló respuesta. Antes contestaba que no estaba.
- **Verificar** avisa cuando el artículo dice en otra frase lo contrario de lo que se le atribuye, y no toma por resultado lo que solo era
  la pregunta del estudio.
- «No encontró un efecto sobre X» ya no se dice de un estudio que no midió X, y una razón de momios o un alfa que se pide no se cambia por
  otra clase de cifra.
- Una respuesta que se queda entera sin citas ya no se enseña: se dice que la biblioteca no lo responde. Y **A fondo**, antes de decir que ningún
  artículo contesta, vuelve a leer el resumen de los tres más cercanos.
- **El asistente** termina los encargos de dos pasos: «apunta una idea: …», «busca en la lista los de…», «comprueba este DOI».
- Un número de personas que el artículo no dice («un total de 5 sujetos», una cuenta del modelo) ya no pasa por comprobado.
- **Las preguntas anteriores se abren todas**, por antiguas que sean, y la lista sigue con «Ver más antiguas». Antes, pasadas las cien
  últimas, el enlace guardado decía que la pregunta ya no existía.
- En una ventana estrecha, el botón del asistente va en la barra de arriba y no tapa los botones de la página.
- **La matriz recoge todos los instrumentos** de cada artículo, uno por uno, con su página y la fiabilidad en esa muestra, y no solo el
  principal. Ya no confunde η² con R², ni pone a un coeficiente estandarizado el intervalo del que no lo está.
- **Descubrir (en Literatura):** a partir de unos artículos semilla, otros relacionados por sus citas, cada uno con su motivo en números.
  Colecciones con nombre, lista, mapa, por autor y línea de tiempo; guardar, descartar y explorar desde cualquiera; avisos de lo nuevo.
- **Guardar desde el navegador:** extensión para Chrome y Edge (y Firefox, de forma temporal) que guarda la página que estás leyendo, con el DOI comprobado. Se instala y se conecta en Ajustes, Navegador.
- **Citar en Word:** las citas de un `.docx` cambian de estilo y vuelven sin tocar el resto, con el formato de campos de Zotero (el
  documento vale en los dos). Admite páginas, varias obras, «Soto (2020)», notas al pie, tablas y cuadros de texto. Buscador entre los
  estilos oficiales de CSL por nombre de revista, que baja solo el elegido. Panel para Word, apagado por defecto y sin probar todavía en
  Word de verdad.
- **Preguntar a la literatura abierta.** Tu biblioteca y las bases públicas contestan por separado. Antes de salir se ve y se acepta la
  consulta exacta de cada base. En las preguntas de sí o no, cuántos estudios apoyan, no apoyan o dan resultados mixtos, con la lista, la
  frase, el diseño y la muestra detrás de cada número. Se guarda la búsqueda y se exporta con un párrafo para el método. Cada
  clasificación se confirma o se corrige con un clic, y lo exportado dice cuáles comprobó una persona.
- **SciELO, Redalyc y salud de América Latina** como fuentes de Literatura (a través de OpenAlex, y dicho así), y filtro por país en
  OpenAlex, PubMed, Europe PMC, DOAJ y Scopus.
- **Corregido:** en los resúmenes de Europe PMC se perdía el texto que seguía a un «p < .05».
- **Estadística que faltaba:** ecuaciones estructurales (ML, MLR y FIML, efectos indirectos por remuestreo, sintaxis de lavaan y dibujo),
  invarianza entre grupos (también parcial, si se pide), imputación múltiple con las reglas de Rubin en cinco análisis y errores por grupos
  CR2 en la regresión lineal. Todo con su guion de Python y de R.
- Arreglado: los avisos quedaban borrosos detrás de un cuadro abierto, y los códigos anidados se salían de su columna.
- Arreglado: a quien criba a ciegas se le podía escapar lo que decidió la otra persona, por los totales del diagrama PRISMA o al
  llegar al texto completo; y lo que las dos acordaban podía cambiarse desde el cribado de una sola.
- Arreglado: los **dos apellidos** de quien firma en español. OpenAlex da a menudo solo el último como apellido; ahora se toman de Crossref,
  y al añadir una obra o exportar una cita se avisa si la revista la firma de otra manera.
- Arreglado: un PDF sin DOI que ninguna base conoce quedaba «Sin autor». Se proponen los autores y el año de su primera página, y se
  dice que hay que comprobarlos. La clave para citarla cambia al saberse quién la firma, y se puede escribir otra.
- Arreglado: un recorte escrito a mano se guardaba como cita literal aunque no estuviera en el texto. Se busca, y si no está se pregunta.
- Arreglado: la declaración de uso de la IA no contaba las búsquedas que se tradujeron con ella.
- Arreglado: si un cuadro no se podía guardar, se perdía lo escrito. Ahora sigue ahí, con el motivo junto a los botones.
- Arreglado: los títulos de algunas bases traían marcas de formato (`<br>`, `<i>`) a la vista.
- Arreglado: el asistente podía bajar un archivo o abrir otra web sin preguntar.
- Arreglado: las cifras escritas sobre el dibujo de mediación salían con punto en español.
- **Llevarte lo tuyo:** notas, subrayados y estado de lectura salen en Markdown, CSV, RIS y BibTeX, y vuelven sin repetirse.
- **Varias fichas a la vez:** cambiar etiquetas, año, revista, tipo o lectura de muchas fichas a la vez, con vista previa y un «Deshacer»
  que se guarda.
- **Leer y escuchar:** los artículos se pueden leer como texto, con letra, interlineado, ancho y fondo a gusto, y escuchar con la voz del
  equipo, frase a frase.
- **Detalles de datos y citas:** datos en CSV con su diccionario; «en prensa» como año; letras a/b para dos obras del mismo autor y año; la
  ñ detrás de la n; «p53» y «pH» conservan su forma; las instituciones con «&» lo conservan en la cita; un texto igual a uno que no puedes
  ver ya no da error de base de datos; lo ajeno y lo que no existe responden lo mismo.
- **Zotero en los dos sentidos:** RAGIS compara las dos bibliotecas y tú decides, dato a dato, qué se trae y qué se lleva. En Ajustes, Zotero.
- **Por decidir, en Inicio:** lo que propuso la IA o no coincide con un registro oficial, con aquello en que se basa, sus dos respuestas y
  vuelta atrás.
- **La fuente de una cita** se ve al pasar el ratón, con el teclado o al tocar, sin salir de lo que lees. Los pasos del Agente se abren, los
  trabajos largos dicen en qué fase están y los filtros puestos se quitan con un toque.
- **Asistente en todas las pantallas:** un panel a la derecha que contesta con tus artículos, hace el paso que le pides (lo que cambia algo, con
  tu permiso; lo que borra, solo lo señala), enseña paso a paso, explica lo que se ve y repasa tu trabajo con reglas fijas. En un proyecto
  compartido solo enseña lo que esa persona puede hacer y, si no, qué permiso le falta.
- **Preguntar como agente:** reparte una pregunta que pide varias cosas, busca cada parte, repite de otra manera lo que no encuentra y dice
  qué falta. El plan se ve y se corrige. Cuenta en tus matrices, mira tus análisis y, si lo marcas, busca fuera lo que no está.
- **Preguntar a fondo:** lee los artículos uno a uno y dice qué aporta cada uno, con un resumen comprobado contra lo que dicen. Lo que un
  artículo solo cuenta de otros se marca: antes de citarlo hay que ir al original.
- **Verificar** crece con «Mientras escribes», «Poner las citas», guías de reporte (PRISMA con sus 42 apartados), preguntas de tribunal y
  respuesta a los revisores. Una referencia sin DOI que Crossref no encuentra se dice: puede ser un libro, o puede no existir. Si hay una
  casi igual con otro año u otra revista, se dice en qué difiere.
- **Matriz:** contradicciones, metaanálisis con subgrupos y metarregresión, y escalas. Una segunda persona puede sacar los
  mismos datos a ciegas. Se baja también en Excel (con la frase y la página de cada celda en otra hoja) y en Word.
- **Revisión:** cribado entre dos personas, riesgo de sesgo con las escalas de cada herramienta (también QUIPS, para estudios de
  pronóstico), tabla GRADE con el efecto por cada 1000 personas, orden de cribado, PRISMA 2020 completo
  y qué cambió desde el protocolo.
- **Biblioteca:** ideas de cada artículo con su frase, EPUB y HTML, obras sin DOI, traducciones con sus dos años, 28 estilos y los tuyos en CSL, notas y lienzo para
  Obsidian, repaso de las cuentas de cada artículo y títulos como pide APA.
- **Literatura:** Scopus y Web of Science con tu clave, acceso por tu biblioteca y carta para pedir un artículo a quien lo firma.
- **Modelos:** además de Ollama, LM Studio y otros locales; Claude, OpenAI, Gemini y OpenRouter con tu clave, con aviso previo.
- **Modo de equipos:** un servidor, proyectos separados, seis papeles y permisos por persona. El cribado y el riesgo de sesgo van a ciegas:
  cada persona ve lo que decidieron las demás cuando termina lo suyo.
- **En equipo, sin pisarse:** si otra persona cambió lo mismo después de que lo abrieras, se te dice antes de guardar. Los correos y los
  permisos solo los ve quien lleva las personas, lo que se niega queda en el registro del servidor, y quien prueba contraseñas desde otro
  sitio no te deja fuera del tuyo.
- **Mesa de trabajo:** pestañas que se fijan, dos pantallas a la vez, ⌘K para ir a cualquier sitio, paneles que se ensanchan. Instalador para Linux.
- **Licencia:** AGPL-3.0 o posterior (antes, GPL-3.0). Quien ponga una versión modificada en un servidor ofrece también su código.
- **Instalador:** una sola orden, para una persona o para el servidor de un equipo. Pregunta lo necesario, dice qué falta, actualiza conservando
  los datos y vuelve a la versión anterior si la nueva no arranca.
- **Puesta a punto:** toda la configuración inicial en una pantalla, con lo que está listo, lo que falta y dónde se cambia.
- **Órdenes escondidas en un artículo** para una IA: no le llegan al modelo, y se avisa de cuál las lleva.

### Cambiado
- **«Mi tesis» se llama «Mi investigación»**, y sus capítulos, apartados: sirve igual para un artículo, un informe, un libro o una tesis. Los enlaces
  y las pestañas de antes siguen llevando al mismo sitio.
- **Preguntar** ya no atribuye a un artículo lo que ese artículo cuenta de otros, a veces para rebatirlo: vuelve a leer lo que encontró y, si no
  dice nada propio, la respuesta lo avisa («de otros estudios, citados en [4]»). Una fiabilidad de una validación anterior no pasa por la del estudio.
- **A fondo**: si la pregunta nombra obras con su año, lee esas; al comparar dos estudios ya no exige a cada uno que hable del otro. Lee también
  los resultados de cada artículo, aparta los que solo hablan de algo cercano y, con pocos, cuenta lo de cada uno con su nombre y sus cifras.
  A los que solo se acercan los mira otra vez, por si lo dicen de paso: busca en todo el artículo las frases que relacionan las dos cosas
  por las que preguntas («más propósito, algo menos de edad», en un estudio sobre demencia).
- **La página de cada cita** es la de la frase, no la del principio del trozo donde está.
- **La síntesis de una matriz** dice qué encontró cada estudio leyendo solo lo suyo. Que coinciden o se oponen, solo si cada estudio citado lo
  dice; y siempre cuáles y en qué.
- **Una conclusión de la matriz** que dice más que su cita queda «por revisar». Que algo falte en un artículo, también.
- **«¿Qué ítems forman el factor…?»** se contesta con la tabla de cargas del artículo, sin IA.
- **Síntesis de una matriz**: tiene delante el resumen de cada artículo y comprueba por separado lo que cada frase dice de cada estudio.
- Un porcentaje sacado de una tabla con el signo en la cabecera ya no se marca como inventado, y «el 10 % de las mujeres» se rechaza cuando ese
  10 % es de toda la muestra. Al copiar una cita, la página es la de la frase aunque el pasaje empiece en la anterior.
- **En español, los decimales van con coma en todas partes**, también en las frases de los análisis («r(238) = 0,54»), que antes salían con
  punto y sin el cero. Los guiones de Python y R no cambian, y en inglés sigue el punto.
- Los libros, capítulos, tesis e informes guardan editores, editorial, edición y lugar, y se citan como lo que son.
- Lo que un objetivo o una respuesta tenían de un documento borrado se queda con su título y dice que ya no está. Antes podía aparecer en su
  lugar otro documento añadido después.
- «¿Por qué…?» sobre algo que los artículos no dicen, o niegan, ya no se explica como si fuera cierto: se avisa primero.
- A «¿cuántos…?» se contesta con la cifra y a «¿qué ítems…?», con cuáles: si el borrador no lo dice y el artículo sí, se busca y se comprueba
  antes de enseñarlo. Y si el artículo concluye que no, la respuesta empieza por ahí.
- En el texto, varias obras dentro de un paréntesis salen en el orden de la lista de referencias y todas con «y», no «&». Una obra antigua
  lleva su era en el idioma de la cita («398 a. C.», «398 B.C.E.»).
- Un proyecto de otro programa que llega cortado se rechaza entero, dos códigos que se llaman igual no se juntan, y al traer se dice qué
  no se pudo traer.
- Cribar a ciegas: quien no ha terminado ve en PRISMA solo sus números, porque los de todos dejaban deducir cada decisión; tampoco evalúa a
  texto completo antes de tiempo, y RAGIS avisa antes de pasar los incluidos a la biblioteca si alguien sigue cribando.
- Equipos: recuperar una copia no pierde lo que otra persona guarda en ese momento; la contraseña nueva o la baja anulan las claves de la
  extensión; sin «Sacar archivos» o sin «Biblioteca» se cierran cuatro descargas y las consultas a bases externas que quedaban abiertas; el
  título de una entrevista no se busca en ninguna base; y la copia de las cuentas es diaria aunque el servidor se reinicie.
- Quien codifica a ciegas no ve por ninguna otra pantalla, exportación ni recuento lo que codificó la otra persona hasta que termina. Tampoco
  lo borra ni lo cambia: mientras, no se baja la copia de seguridad ni el paquete, ni borra o une códigos.
- Un proyecto REFI-QDA lleva quién puso cada código, y al traer uno se conserva ese nombre.
- Dos autores distintos con el mismo apellido se distinguen en el texto por sus iniciales, y «García» va antes que «García Pérez». Una obra
  sin firma no pierde el título dentro de la frase, y un artículo sin volumen ya no sale como «preprint» ni «ahead of print».
- Una tabla de datos con unas comillas sin cerrar o un Excel dañado no entran a medias: se dice dónde está el fallo. Se reconocen la línea
  «sep=;» y las dos filas que Qualtrics añade.
- En una lista de referencias en CSV, «Smith J Jr, Soler A, et al.» son dos autores, no uno. Y se avisa de los años que no se entienden y de las
  etiquetas que una tabla no trae.
- Al exportar en RIS o BibTeX salen también tus etiquetas.
- La matriz de elegibilidad elige el artículo cuyo título más se parece, y no confunde «… en hombres» con «… en mujeres» ni el estudio 1 con el 2.
- Ningún diálogo borra lo escrito al pulsar fuera o Esc sin preguntar. Las pestañas y los menús se manejan con el teclado.
- Al traer datos, un 99 o un 999 que no encaja se propone como «sin dato» antes de calcular nada.
- Word, OpenDocument y LaTeX salen en A4 o en carta, como se elija en Ajustes.
- El metaanálisis usa REML con Knapp-Hartung, igual que el guion de R que exporta.
- El verificador comprueba también que una cifra sea la del análisis por el que se pregunta.
- El verificador duda menos de lo que es cierto: desempata cuando sus dos comprobaciones no coinciden, comprueba por separado las dos
  mitades de una frase que compara dos estudios, y si la cita estaba en el pasaje de al lado, la corrige.
- Una universidad que la revista registró como autora ya no firma la cita, y «Di Marco» o «De la Cruz» se ordenan bien en todos los estilos.
- Dos obras con DOI distinto ya no se unen aunque compartan título y año, y toda unión se puede deshacer.
- Se criba con el resumen de la revista. Si solo hay una traducción, se avisa.
- Si el año o el DOI de una obra no son los de su registro, se dice en su ficha y al exportar.
- Los archivos se guardan con su ruta dentro de la carpeta: copiar `datos/` a otro equipo basta.
- Un párrafo largo de un PDF ya no se parte por el decimal de una cifra. Los PDF que ya tienes se vuelven a leer solos al actualizar.
- Si RAGIS se actualiza con una pestaña abierta, lo dice y ofrece recargarla.
- Los informes llevan la fecha de tu equipo, y las carpetas se pueden pegar como las copian el Finder o la terminal.

### Arreglado
- RAGIS se compila en Linux: `libc` solo estaba declarada para macOS.
- Un `config.json` dañado se leía como si estuviera vacío y el siguiente guardado lo pisaba, con sus claves y su modo sin red. Ahora RAGIS no
  arranca, dice qué archivo y qué línea, y no lo toca.
- Volver a preparar el Python de los análisis cuando ya estaba fallaba: intentaba rehacerlo con el que iba a borrar.
- Un tema del mapa ya no empieza por «: ».
