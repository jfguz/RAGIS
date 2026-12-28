# Privacidad

*(English: [PRIVACY.md](PRIVACY.md).)*

De serie, tus documentos, preguntas, respuestas, notas, datos y manuscritos **no salen de tu equipo**. RAGIS no tiene telemetría ni
cuentas. Hay **tres maneras de que algo salga**, y las tres las decides tú: consultar bases científicas, usar un modelo externo y
conectar un asistente.

## Qué se queda en tu equipo

- `datos/ragis.sqlite` (tu trabajo), `datos/indice.sqlite` (vectores y respuestas guardadas de las bases), `datos/originales/`
  (copia de tus archivos) y `datos/respaldos/`.
- Las grabaciones de entrevistas, si añades alguna, en `datos/audios/`. Se borran con su entrevista y no van en las copias de seguridad. Se
  pasan a texto en tu equipo.
- Los vectores se calculan dentro del programa y las respuestas las escribe el modelo de tu equipo.
- Las claves y el correo de contacto, si los pones, en `datos/config.json`. La interfaz nunca los muestra enteros ni aparecen en los
  registros.

**Nada de esto va cifrado por RAGIS.** Si eliges otra carpeta para las copias, allí va la base entera, también sin cifrar. Sin contraseña,
otra cuenta del mismo equipo puede abrir RAGIS. Si en el equipo hay datos de participantes, cifra el disco: FileVault en macOS, LUKS en Linux.
Comprueba también el disco externo, si la carpeta está en uno.

## 1. Bases científicas

Se consultan cuando buscas literatura, añades una obra, compruebas referencias o abres un PDF de acceso abierto. **También al importar
un archivo:** RAGIS pregunta por su DOI o su título para completar sus datos. Esas consultas **revelan a terceros tu tema de
investigación y tu dirección IP**:

| Servicio | Qué recibe | Cuándo |
|---|---|---|
| OpenAlex, Crossref, PubMed | La búsqueda y sus filtros, o un DOI o un título; tu clave o tu correo si los pusiste | Literatura, datos de un archivo importado, citas, retractaciones |
| OpenAlex, y Crossref si le falta algo | Los identificadores (DOI, PMID) de tus artículos semilla y de las obras cercanas; tu clave si la pusiste. Ni títulos ni textos ni notas | Descubrir y sus avisos, cuando los pides |
| Europe PMC, DOAJ, arXiv | La búsqueda o el identificador | Literatura, si las activas. Europe PMC recibe además el DOI de una obra, aunque no la actives, al buscar su ficha o su copia abierta |
| Las bases que elijas en «Literatura abierta» (OpenAlex, Crossref, PubMed, Europe PMC, DOAJ) | Las palabras de búsqueda que has visto y aceptado, con sus filtros; a Europe PMC, además, el número de hasta cinco artículos abiertos. La pregunta tal como la escribes no se manda. SciELO, Redalyc y salud de América Latina se consultan en OpenAlex, no en esos sitios | Preguntar → Literatura abierta |
| Scopus, Web of Science | La búsqueda y tu clave | Solo si pones la clave |
| Open Library | El ISBN | Libros |
| doi.org, DataCite | Los DOI | Comprobar que existen y de qué obra son |
| Unpaywall | El DOI y tu correo | Buscar copias abiertas, solo si pusiste el correo |
| Editoriales, repositorios y tu biblioteca | La dirección del artículo | Ver o añadir una copia, o abrirlo con tu suscripción |
| Zotero (api.zotero.org) | Tu clave de Zotero y, si lo apruebas, los datos bibliográficos que quieras llevar allí. Nunca el PDF, las notas ni lo de tus participantes | Solo si pones la clave, al pulsar «Comparar ahora» y «Aplicar» |
| zotero.org | La petición de la lista de estilos, nada tuyo. Lo que buscas se busca en tu equipo | La primera vez que buscas por revista, y cuando pulsas actualizar la lista |
| raw.githubusercontent.com (repositorio de CSL) | El nombre del estilo elegido y, si remite a otro, el de ese otro | Al elegir un estilo |
| Microsoft (officeapis.public.onecdn.static.microsoft) | La dirección de internet del equipo y que se usa un complemento | Cada vez que Word abre el panel, solo si lo encendiste |

**La extensión del navegador** solo habla con RAGIS, en tu mismo equipo. Lee la pestaña cuando pulsas su botón, no tiene permiso sobre todas las
páginas y no guarda historial. Al recibir la referencia, RAGIS consulta el DOI en las bases de siempre.

Al **comprobar un manuscrito** salen los DOI de tu lista de referencias y, si una no lo tiene, la referencia tal como está escrita. Puedes
desactivarlo en esa misma pantalla. Si pulsas «Buscar artículos que lo digan», salen hasta seis palabras de esa frase. El resto de tu texto,
nunca. La traducción de las búsquedas la hace el modelo.

Al abrir **Ajustes → Estado**, RAGIS pregunta a cada base activa si responde, con una búsqueda de ejemplo que no
dice nada de ti, y al proveedor de IA, si elegiste uno externo.

**Para cortarlo:** *modo sin red*, en Ajustes → Bases científicas. Todo lo demás sigue funcionando.

## 2. Un modelo externo

De serie, el modelo está en tu equipo. Si en **Ajustes → Modelos** eliges Claude, OpenAI, Gemini, OpenRouter u otro servicio, **salen
hacia ese proveedor tus preguntas y los pasajes de tus documentos que hacen falta para contestarlas**, y lo mismo al rellenar una
matriz, sacar ideas o comprobar un borrador. **El asistente de la derecha** le manda lo que escribes, el nombre de los botones que ves y, si le pides
que explique algo de la pantalla, hasta 6000 letras de lo que hay en ella. Nunca le manda contraseñas ni claves. Solo se lee cuando le escribes.

También cuenta como externo Ollama en otro equipo de la red, y los modelos de Ollama que corren en su nube (acaban en «-cloud»).
RAGIS no puede saber si un programa de tu equipo reenvía los textos a internet.

RAGIS avisa antes, resume las condiciones de cada proveedor con enlace a su página, y pide que lo confirmes. Mientras está activo se ve
en la pantalla. Cada envío queda en **Proyecto → Uso de la IA**.

**Si declaras que tus datos pueden identificar a alguien, RAGIS solo permite modelos de tu equipo**, salvo que tú lo autorices. Antes de
hacerlo, mira si tu consentimiento informado y tu comité lo permiten.

## 3. Otro programa conectado a RAGIS (MCP)

Si conectas RAGIS a Claude u otro asistente, **lo que el asistente lea, incluidos pasajes de tus documentos, va al proveedor de ese
asistente**. El modo sin red y declarar datos identificables **no lo impiden**: para cortarlo, desconéctalo en el asistente. Las entrevistas
y las tablas de participantes no se entregan por esta vía; las notas que escribas en un artículo, sí. Si una matriz tiene filas de entrevistas,
el asistente recibe las demás y un aviso de que faltan.

## En un equipo de varias personas

El servidor guarda además el nombre y el correo de cada persona, su contraseña (con Argon2: no se puede leer) y lo que hizo cada una. Quien
administra el servidor puede leer el disco, y con él todos los proyectos. Está explicado en [EQUIPOS.md](EQUIPOS.md).

## Al instalar

`instalar.sh` descarga Rust (rustup.rs), las dependencias (crates.io) y PDFium (GitHub). Los modelos los descarga Ollama. Para los
análisis de datos, RAGIS descarga las bibliotecas de Python (pypi.org) la primera vez, si lo aceptas. El modelo que pasa la voz a texto, solo
si lo pides, viene de huggingface.co: recibe la petición de esos archivos y tu dirección IP, y nada de tus entrevistas. RAGIS comprueba que lo
bajado es lo esperado.

## Derechos de autor

RAGIS no sube ni comparte tus PDF, y solo descarga copias que una base señala como de acceso abierto. Si compartes tu carpeta
`datos/`, recuerda que lleva tus PDF, tus preguntas y tus respuestas.

## Lo que RAGIS no promete

Ayuda a cumplir las normas de protección de datos, pero no certifica que las cumplas. Eso depende de tu estudio, tu país y tu comité.
