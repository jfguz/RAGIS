//! Cómo se hace cada cosa, paso a paso. La lista es fija: el modelo elige cuál, pero no inventa pasos ni botones. Cada paso dice en
//! qué pantalla se da y qué botón es, y una prueba comprueba que los dos existen.
use crate::ia::Ia;
use crate::texto;
use serde_json::{json, Value};
use std::collections::HashSet;
use std::sync::OnceLock;

/// `ir`: la pantalla («#matriz»). `pulsa`: la acción del botón (`data-accion`). Vacíos si el paso lo da la persona.
pub struct Paso {
    pub ir: &'static str,
    pub pulsa: &'static str,
    pub es: &'static str,
    pub en: &'static str,
}

pub struct Receta {
    pub id: &'static str,
    pub es: &'static str,
    pub en: &'static str,
    /// Otras palabras con las que se pide, en los dos idiomas.
    pub pistas: &'static str,
    pub pasos: &'static [Paso],
}

const fn p(ir: &'static str, pulsa: &'static str, es: &'static str, en: &'static str) -> Paso {
    Paso { ir, pulsa, es, en }
}

macro_rules! recetas {
    ($($id:literal, $es:literal, $en:literal, $pistas:literal => [$($paso:expr),+ $(,)?];)+) => {
        pub const RECETAS: &[Receta] = &[$(Receta { id: $id, es: $es, en: $en, pistas: $pistas, pasos: &[$($paso),+] }),+];
    };
}

recetas! {
    "empezar", "Empezar con RAGIS", "Get started with RAGIS", "por donde empiezo primer paso primeros comenzar nuevo proyecto start begin first" => [
        p("#proyecto", "", "Di de qué va tu estudio y qué datos manejas. Tarda un minuto y decide qué puede salir de este equipo.", "Say what your study is about and what data you handle. It takes a minute and decides what may leave this computer."),
        p("#biblioteca", "bib-carpeta", "Añade tus artículos en PDF, o tráelos de Zotero.", "Add your articles as PDFs, or bring them from Zotero."),
        p("#preguntar", "", "Hazles una pregunta y pulsa los números para leer la página de donde sale cada frase.", "Ask them a question and press the numbers to read the page each sentence comes from."),
        p("#investigacion", "", "Escribe tu pregunta de investigación: a partir de ahí todo se va uniendo a ella.", "Write your research question: from then on everything is linked to it."),
    ];
    "anadir-pdf", "Añadir artículos en PDF", "Add articles as PDF", "subir cargar meter importar carpeta archivo documentos upload import folder files papers" => [
        p("#biblioteca", "bib-carpeta", "Abre «Añadir» y elige «Archivos», o arrástralos a la ventana. Con «Una carpeta» entra todo lo que tenga dentro.", "Open “Add” and choose “Files”, or drag them onto the window. With “A folder”, everything inside it is added."),
        p("", "", "Espera a que termine la lectura: se ve abajo a la izquierda, en Tareas. Un PDF escaneado tarda más.", "Wait until reading finishes: it shows at the bottom left, under Tasks. A scanned PDF takes longer."),
        p("#biblioteca", "", "Repasa la lista: si a una obra le falta el año o el autor, ábrela y corrígelo.", "Go through the list: if a work lacks its year or author, open it and correct it."),
    ];
    "referencias", "Traer una lista de referencias", "Bring in a list of references", "ris bibtex endnote mendeley csv nbib lista archivo exportado list file exported" => [
        p("#biblioteca", "", "Abre «Añadir» y elige «Referencias». Vale un archivo RIS, BibTeX, de EndNote, de PubMed, de Web of Science o un CSV.", "Open “Add” and choose “References”. A RIS, BibTeX, EndNote, PubMed or Web of Science file works, or a CSV."),
        p("#biblioteca", "", "Entran sin su PDF. Para leerlas y preguntarles hay que añadirlo: abre una y pulsa «Buscar su PDF abierto», o suéltalo encima.", "They come in without their PDF. To read them and ask them you must add it: open one and press “Look for its open PDF”, or drop it there."),
        p("#revision", "", "Si son los resultados de una búsqueda para una revisión sistemática, tráelos en la revisión, en «Registros»: así cuentan en el PRISMA.", "If they are the results of a search for a systematic review, bring them inside the review, under “Records”: that way they count in the PRISMA."),
    ];
    "corregir-ficha", "Corregir los datos de un artículo", "Correct an article's details", "año autor título mal equivocado editar cambiar ficha wrong year author title edit" => [
        p("#biblioteca", "", "Abre el documento.", "Open the document."),
        p("", "doc-editar", "En «Ficha», cambia lo que esté mal. Si el año o el DOI no son los de su registro oficial, RAGIS lo avisa arriba.", "Under “Record”, change whatever is wrong. If the year or DOI do not match its official record, RAGIS says so at the top."),
    ];
    "quitar", "Quitar un documento de la biblioteca", "Remove a document from the library", "borrar eliminar sacar documento artículo delete remove document" => [
        p("#biblioteca", "", "Abre el documento, o marca varios en la lista.", "Open the document, or tick several in the list."),
        p("", "doc-borrar", "Abre «Más» y pulsa «Quitar de la biblioteca». RAGIS dice antes dónde se usa y qué se borra con él: su texto, sus notas y sus recortes.", "Open “More” and press “Remove from library”. RAGIS first says where it is used and what is deleted with it: its text, notes and excerpts."),
    ];
    "exportar", "Bajar algo a Excel, Word u otro formato", "Download something to Excel, Word or another format", "exportar descargar sacar guardar tabla excel word csv export download save table" => [
        p("", "", "Ve a la pantalla de lo que quieres bajar: una matriz, una revisión, un análisis, tus códigos. En Biblioteca, marca antes los documentos.", "Go to the screen of what you want to download: a matrix, a review, an analysis, your codes. In Library, tick the documents first."),
        p("", "", "Abre «Exportar» o «Descargar», arriba, y elige el formato: Excel, Word, CSV, RIS, BibTeX o lo que admita esa pantalla.", "Open “Export” or “Download”, at the top, and choose the format: Excel, Word, CSV, RIS, BibTeX or whatever that screen offers."),
    ];
    "aspecto", "Cambiar el idioma, los colores o el tamaño de la letra", "Change the language, colours or text size", "oscuro claro letra grande inglés español tema dark light font bigger english spanish theme" => [
        p("#ajustes", "", "Aquí eliges el idioma, el aspecto claro u oscuro y si quieres que quepa más en la pantalla.", "Here you choose the language, the light or dark appearance and whether to fit more on the screen."),
        p("", "", "Para agrandar la letra usa el zoom del navegador: Cmd y + en un Mac, Ctrl y + en los demás.", "To make the text larger use your browser's zoom: Cmd and + on a Mac, Ctrl and + elsewhere."),
    ];
    "zotero", "Traer mi biblioteca de Zotero", "Bring my Zotero library", "gestor referencias mendeley sincronizar colecciones etiquetas subrayados manager sync collections highlights" => [
        p("#biblioteca", "bib-zotero", "Abre «Añadir» y elige «Desde Zotero». RAGIS solo lee tu Zotero: no cambia nada en él.", "Open “Add” and choose “From Zotero”. RAGIS only reads your Zotero: it changes nothing there."),
        p("", "", "Di qué quieres traer y espera a que termine.", "Say what you want to bring and wait until it finishes."),
    ];
    "buscar-literatura", "Buscar artículos en las bases científicas", "Search the scientific databases", "encontrar nuevos openalex pubmed crossref scopus literatura estudios papers find new" => [
        p("#literatura", "", "Escribe el tema con tus palabras, un título o un DOI, y pulsa «Buscar».", "Type the topic in your own words, a title or a DOI, and press “Search”."),
        p("#literatura", "lit-filtros", "En «Bases y filtros» eliges las bases, los años y el tipo de estudio.", "In “Databases and filters” you choose the databases, years and type of study."),
        p("", "", "Marca los que te sirven y añádelos a tu biblioteca con sus PDF, si son abiertos.", "Tick the ones you need and add them to your library with their PDFs, if they are open."),
    ];
    "vigilar", "Recibir avisos de artículos nuevos", "Get alerts about new articles", "novedades alerta vigilar seguir tema alerts watch follow" => [
        p("#literatura", "", "Haz la búsqueda que quieras repetir.", "Run the search you want to repeat."),
        p("#literatura", "lit-vigilar", "Pulsa «Vigilar». RAGIS la repite y aparta lo que no habías visto.", "Press “Watch”. RAGIS repeats it and sets aside what you had not seen."),
        p("#literatura/novedades/", "", "Lo nuevo sale en «Novedades».", "New items appear under “What's new”."),
    ];
    "preguntar", "Preguntar a mis artículos", "Ask my articles", "pregunta respuesta consultar citas contestar question answer citations" => [
        p("#preguntar", "", "Escribe tu pregunta. «Agente» la reparte si pide varias cosas; «A fondo» lee los artículos uno a uno.", "Type your question. “Agent” splits it if it asks several things; “In depth” reads the articles one by one."),
        p("", "", "Pulsa el número de cada cita: se abre la página del PDF con la frase señalada.", "Press each citation number: the PDF page opens with the sentence marked."),
        p("", "", "Antes de citar, lee esa página. Lo marcado con un aviso no lo respalda su fuente.", "Before citing, read that page. Anything flagged is not supported by its source."),
    ];
    "matriz", "Comparar estudios en una matriz", "Compare studies in a matrix", "tabla extraer datos muestra diseño instrumentos evidencia crear nueva extract table sample design create new" => [
        p("#matriz", "mat-nueva", "Pulsa «Nueva matriz», ponle nombre y elige las columnas: muestra, diseño, instrumentos… o tu propia pregunta.", "Press “New matrix”, name it and choose the columns: sample, design, instruments… or your own question."),
        p("", "mat-rellenar", "Elige los artículos y pulsa «Rellenar». Cada celda sale con su cita y su página.", "Choose the articles and press “Fill in”. Each cell comes with its quote and page."),
        p("", "", "Repasa las celdas marcadas para revisar: ábrelas y confirma o corrige el dato.", "Go through the cells marked for review: open them and confirm or correct the value."),
    ];
    "sintesis", "Resumir lo que dicen varios estudios", "Summarise what several studies say", "síntesis redactar conjunto resumen matriz synthesis summary" => [
        p("#matriz", "", "Abre la matriz con los estudios que quieres resumir.", "Open the matrix with the studies you want to summarise."),
        p("", "mat-sintesis", "Pulsa «Síntesis» y elige la columna. Cada frase lleva los estudios en que se apoya.", "Press “Synthesis” and choose the column. Each sentence carries the studies it rests on."),
        p("", "", "Es un borrador: comprueba cada frase con sus artículos antes de usarla.", "It is a draft: check each sentence against its articles before using it."),
    ];
    "contradicciones", "Ver en qué se contradicen los estudios", "See where the studies contradict each other", "contradicción desacuerdo diferencias resultados opuestos contradiction disagree opposite" => [
        p("#matriz", "", "Abre una matriz con los estudios.", "Open a matrix with the studies."),
        p("", "con-buscar", "En «Contradicciones», pulsa «Buscar contradicciones».", "Under “Contradictions”, press “Look for contradictions”."),
        p("", "con-decidir", "Lee las dos frases de cada pareja y decide si se contradicen. RAGIS solo propone.", "Read both sentences of each pair and decide whether they contradict each other. RAGIS only proposes."),
    ];
    "metaanalisis", "Hacer un metaanálisis", "Run a meta-analysis", "combinar efectos heterogeneidad bosque forest plot odds correlación combine effects pooled" => [
        p("#matriz", "meta-nuevo", "Pulsa «Empezar uno vacío», o ábrelo desde una matriz en «Más → Metaanálisis».", "Press “Start an empty one”, or open it from a matrix under “More → Meta-analysis”."),
        p("", "meta-mas", "Escribe las cifras de cada estudio. Con dos completos ya se combina.", "Type each study's figures. With two complete studies it already combines them."),
        p("", "", "Mira el intervalo y la heterogeneidad (I²), y exporta el guion de R para publicarlo.", "Look at the interval and the heterogeneity (I²), and export the R script to publish it."),
    ];
    "revision", "Empezar una revisión sistemática", "Start a systematic review", "prisma cribado criterios protocolo nueva crear screening criteria new" => [
        p("#revision", "rev-nueva", "Pulsa «Nueva revisión» y escribe la pregunta y los criterios para incluir y excluir.", "Press “New review” and write the question and the inclusion and exclusion criteria."),
        p("", "", "Trae los registros de cada base con «Traer registros». Los repetidos se apartan y se pueden deshacer.", "Bring the records from each database with “Import records”. Duplicates are set aside and can be undone."),
        p("", "rev-si", "Criba por título y resumen: Incluir (i), Excluir (e) o Más tarde (l).", "Screen by title and abstract: Include (i), Exclude (e) or Later (l)."),
        p("", "rev-ft", "Decide a texto completo, con el motivo de cada exclusión. El diagrama PRISMA se hace solo.", "Decide on full text, with the reason for each exclusion. The PRISMA diagram is made for you."),
    ];
    "segunda-persona", "Cribar entre dos personas", "Screen with two people", "acuerdo kappa ciegas doble independiente agreement blind double independent" => [
        p("#revision", "", "Abre la revisión y ve a «Segunda persona».", "Open the review and go to “Second person”."),
        p("", "seg-empezar", "La segunda persona criba sin ver lo que decidió la primera.", "The second person screens without seeing what the first decided."),
        p("", "seg-terminar", "Al terminar se ve el acuerdo (kappa) y se resuelven juntos los desacuerdos.", "At the end you see the agreement (kappa) and settle the disagreements together."),
    ];
    "sesgo", "Valorar el riesgo de sesgo", "Assess risk of bias", "calidad rob robins quadas jbi quips casp quality appraisal" => [
        p("#revision", "", "Abre la revisión y ve a «Riesgo de sesgo».", "Open the review and go to “Risk of bias”."),
        p("", "", "Elige el instrumento según el diseño y contesta cada pregunta con la frase del artículo delante.", "Choose the tool for the design and answer each question with the article's sentence in front of you."),
        p("", "", "El juicio lo pones tú: RAGIS busca la frase, no decide.", "The judgement is yours: RAGIS finds the sentence, it does not decide."),
    ];
    "certeza", "Valorar la certeza de la evidencia", "Rate the certainty of the evidence", "grade resumen de resultados sof summary findings" => [
        p("#revision", "", "Abre la revisión y ve a «Certeza».", "Open the review and go to “Certainty”."),
        p("", "cer-nuevo", "Pulsa «Valorar un resultado» y di, factor por factor, si baja o sube la certeza y por qué.", "Press “Rate an outcome” and say, factor by factor, whether certainty goes down or up and why."),
    ];
    "mapa", "Hacer un mapa de los temas", "Make a topic map", "conocimiento red agrupar temas parecidos visualizar knowledge network cluster topics" => [
        p("#mapa", "temas-preparar", "Pulsa «Hacer el mapa». Hacen falta al menos tres documentos.", "Press “Make the map”. It needs at least three documents."),
        p("#mapa", "", "Los que quedan juntos se parecen en lo que dicen. Pulsa un punto para ver el artículo.", "Those close together say similar things. Press a dot to see the article."),
    ];
    "huecos", "Encontrar qué no se ha estudiado", "Find what has not been studied", "vacíos huecos lagunas falta literatura gaps missing" => [
        p("#mapa/huecos", "", "Elige dos características, por ejemplo población y diseño.", "Choose two features, for example population and design."),
        p("#mapa/huecos", "hueco-buscar", "Una casilla vacía es un hueco en tu biblioteca, no en la literatura: búscalo antes de afirmarlo.", "An empty cell is a gap in your library, not in the literature: search for it before claiming it."),
    ];
    "citas-mapa", "Ver qué obras citadas me faltan", "See which cited works I am missing", "referencias comunes citado clave faltan cited key missing references" => [
        p("#mapa/citas", "citas-pedir", "Pulsa «Pedir las referencias»: se piden a Crossref y OpenAlex por su DOI.", "Press “Get the references”: they are requested from Crossref and OpenAlex by DOI."),
        p("#mapa/citas", "falta-anadir", "Abajo salen las obras que varios de tus artículos citan y tú no tienes.", "Below are the works that several of your articles cite and you do not have."),
    ];
    "datos", "Analizar los datos de una encuesta", "Analyse survey data", "estadística spss excel csv correlación regresión comparar grupos cargar importar statistics compare groups load" => [
        p("#analisis", "", "Pulsa «Cargar datos» y elige tu archivo de Excel, SPSS, OpenDocument o CSV. No sale de este equipo.", "Press “Load data” and choose your Excel, SPSS, OpenDocument or CSV file. It does not leave this computer."),
        p("", "", "Repasa las variables: di cuáles son de grupo, cuáles son números y qué valores significan «sin dato».", "Go through the variables: say which are groups, which are numbers and which values mean “no data”."),
        p("", "", "Elige qué quieres saber. Con el resultado salen sus supuestos, su frase en APA y su guion.", "Choose what you want to know. The result comes with its assumptions, its APA sentence and its script."),
    ];
    "puntuacion", "Calcular la puntuación de una escala", "Score a scale", "sumar ítems invertidos media total alfa cronbach omega reverse items mean fiabilidad reliability" => [
        p("#analisis", "", "Abre tu tabla de datos y ve a «Variables».", "Open your data table and go to “Variables”."),
        p("", "var-puntuacion", "Pulsa «Puntuación de una escala», marca los ítems y di cuáles se invierten.", "Press “Scale score”, tick the items and say which ones are reversed."),
        p("", "", "En «Analizar», «Fiabilidad» da el alfa y el omega con su intervalo.", "Under “Analyse”, “Reliability” gives alpha and omega with their interval."),
    ];
    "muestra", "Saber cuántas personas necesito", "Work out how many people I need", "tamaño muestra potencia cuántos participantes sample size power" => [
        p("#analisis/muestra", "", "Di qué vas a comparar y qué efecto te importaría encontrar.", "Say what you will compare and what effect would matter to you."),
        p("#analisis/muestra", "", "Añade a la cifra las personas que esperas perder por el camino.", "Add to the figure the people you expect to lose along the way."),
    ];
    "mixto", "Cruzar entrevistas con la encuesta", "Combine interviews with the survey", "métodos mixtos cualitativo cuantitativo integrar mixed methods qualitative quantitative" => [
        p("#investigacion/codigos", "cod-propio", "Añade las entrevistas en Códigos y ponles códigos.", "Add the interviews under Codes and code them."),
        p("#analisis", "", "Abre tu tabla de datos y ve a «Entrevistas y códigos».", "Open your data table and go to “Interviews and codes”."),
        p("", "mixto-codigos", "Une cada entrevista con su fila y pasa los códigos a variables.", "Match each interview with its row and turn the codes into variables."),
    ];
    "plan", "Ordenar mi investigación", "Organise my research", "plan pregunta objetivos hipótesis apartados tesis artículo estructura question aims hypotheses sections thesis paper outline" => [
        p("#investigacion", "tesis-nuevo", "Escribe tu pregunta. Después añade objetivos, hipótesis y los apartados de tu texto.", "Write your question. Then add aims, hypotheses and the sections of your text."),
        p("#investigacion", "tesis-buscar", "En cada uno, «Añadir evidencia» le une ideas, recortes, respuestas o análisis.", "In each one, “Add evidence” attaches ideas, excerpts, answers or analyses."),
        p("#investigacion", "", "La matriz de consistencia se hace sola y dice qué queda sin atar.", "The alignment matrix builds itself and says what is still loose."),
    ];
    "codificar", "Codificar entrevistas o artículos", "Code interviews or articles", "cualitativo códigos transcripción temático categorías qualitative codes transcript thematic categories" => [
        p("#investigacion/codigos", "cod-nuevo", "Crea los primeros códigos con «Código».", "Create the first codes with “Code”."),
        p("#investigacion/codigos", "cod-propio", "Añade una entrevista, o abre un artículo de tu biblioteca.", "Add an interview, or open an article from your library."),
        p("", "", "Selecciona una frase con el ratón y elige su código. Todos los recortes quedan reunidos aquí.", "Select a sentence with the mouse and choose its code. All the excerpts are gathered here."),
    ];
    "grabacion", "Pasar una entrevista grabada a texto", "Turn a recorded interview into text", "transcribir audio voz grabación subtítulos srt vtt teams zoom minutos whisper transcribe recording speech subtitles minutes" => [
        p("#investigacion/codigos", "cod-propio", "Pulsa «Añadir entrevista» y elige la grabación, o sus subtítulos (.srt o .vtt) si ya los tienes.", "Press “Add interview” and choose the recording, or its subtitles (.srt or .vtt) if you already have them."),
        p("", "", "La primera vez hace falta un modelo de voz: verás cuánto ocupa y solo se baja si lo pides. La grabación no sale de tu equipo.", "The first time it needs a speech model: you will see its size, and it is only downloaded if you ask. The recording does not leave your computer."),
        p("", "", "Lo que sale está por revisar: corrígelo oyendo la grabación al lado y pulsa «Dar por revisada».", "The result still has to be reviewed: correct it with the recording beside it and press “Mark as reviewed”."),
    ];
    "otro-programa", "Traer lo codificado en NVivo, ATLAS.ti, MAXQDA o QualCoder", "Bring in coding from NVivo, ATLAS.ti, MAXQDA or QualCoder", "refi qda qdpx importar proyecto códigos import project codes" => [
        p("#investigacion/codigos", "cod-propio", "En el otro programa, exporta el proyecto como REFI-QDA (.qdpx). Aquí pulsa «Añadir entrevista» y «Traer un proyecto REFI-QDA».", "In the other program, export the project as REFI-QDA (.qdpx). Here press “Add interview” and “Import a REFI-QDA project”."),
        p("", "", "De cada texto elige si es una entrevista, un artículo, si se junta con uno que ya tienes o si no se trae.", "For each text, choose whether it is an interview, an article, one to merge with a text you already have, or one to leave out."),
        p("", "", "No busca datos personales: quítalos antes de traerlo, o después en cada entrevista, en «Más».", "It does not look for personal data: remove it before importing, or afterwards in each interview, under “More”."),
    ];
    "presentar", "Preparar una presentación o un póster", "Prepare a talk or a poster", "diapositivas powerpoint congreso defensa slides conference defence" => [
        p("#investigacion", "presentar", "Pulsa «Presentar» y elige presentación o póster A0.", "Press “Present” and choose slides or an A0 poster."),
        p("", "", "Dice qué falta en tu plan para llenarlo. Se baja en PowerPoint y se edita como cualquier otro.", "It says what your plan still lacks. It downloads as PowerPoint and you edit it like any other."),
    ];
    "verificar", "Comprobar las citas de mi texto", "Check the citations in my text", "manuscrito word respalda referencias revisar borrador artículo manuscript supports references draft" => [
        p("#verificar", "", "Sube tu texto en Word, OpenDocument, PDF o Markdown.", "Upload your text in Word, OpenDocument, PDF or Markdown."),
        p("", "ver-filtro", "Mira primero lo que no respalda su fuente: cada cita se abre junto a la página del artículo.", "Look first at what its source does not support: each citation opens next to the article's page."),
        p("", "", "Corrige el texto en tu procesador y vuelve a comprobarlo.", "Correct the text in your word processor and check it again."),
    ];
    "escribir", "Comprobar lo que escribo mientras escribo", "Check what I write as I write", "párrafo borrador vivo respaldo pegar paragraph live support paste" => [
        p("#verificar/escribir", "esc-modo", "Pega un párrafo, o elige «Seguir un archivo» para que lo mire cada vez que guardes.", "Paste a paragraph, or choose “Follow a file” so it looks each time you save."),
        p("#verificar/escribir", "esc-proponer", "Donde falte una fuente, busca artículos tuyos que lo digan.", "Where a source is missing, look for articles of yours that say it."),
    ];
    "citar", "Poner las citas en el estilo que me piden", "Format citations in the required style", "apa vancouver chicago csl bibliografía referencias estilo formato style bibliography" => [
        p("#verificar/citar", "", "Sube tu texto con las claves de cita y elige el estilo. También puedes traer uno en CSL.", "Upload your text with the citation keys and choose the style. You can also bring one in CSL."),
        p("#verificar/citar", "citar-bajar", "Descarga el documento con las citas y la lista de referencias puestas.", "Download the document with citations and reference list in place."),
    ];
    "guia-reporte", "Revisar mi texto con una guía de reporte", "Check my text against a reporting guideline", "strobe consort prisma coreq srqr lista checklist" => [
        p("#verificar/guia", "", "Sube tu texto y elige la guía de tu tipo de estudio.", "Upload your text and choose the guideline for your type of study."),
        p("", "bor-decidir", "Decide punto por punto: RAGIS señala dónde parece estar, y tú confirmas.", "Decide item by item: RAGIS shows where it seems to be, and you confirm."),
    ];
    "tribunal", "Prepararme para preguntas difíciles", "Prepare for hard questions", "defensa jurado examen congreso defence examiners viva" => [
        p("#verificar/tribunal", "", "Sube tu texto: salen las preguntas que te haría quien lo revise, con la frase que las provoca.", "Upload your text: you get the questions a reviewer would ask, with the sentence that prompts them."),
        p("", "bor-fuente", "Cada una trae lo que tienes en tu biblioteca para contestarla.", "Each one brings what your library has to answer it."),
    ];
    "revisores", "Responder a los revisores de una revista", "Reply to a journal's reviewers", "carta comentarios editor respuesta letter comments response" => [
        p("#verificar/revisores", "", "Pega la carta: RAGIS separa los comentarios uno a uno.", "Paste the letter: RAGIS splits the comments one by one."),
        p("", "rev-redactar", "En cada uno, di qué cambiaste. Puede hacer un borrador con lo que escribas.", "In each one, say what you changed. It can draft a reply from what you write."),
    ];
    "etica", "Preparar el protocolo de ética", "Prepare the ethics protocol", "comité consentimiento informado participantes datos personales committee informed consent participants" => [
        p("#proyecto", "", "Di qué datos manejas y en qué países. De eso depende qué puede salir de este equipo.", "Say what data you handle and in which countries. What may leave this computer depends on it."),
        p("#proyecto/etica", "", "Mira lo que pide cada país y contesta sobre tu estudio.", "See what each country requires and answer about your study."),
        p("#proyecto/etica/protocolo", "", "Escribe el protocolo y descárgalo en Word con el consentimiento. Compruébalo con tu comité.", "Write the protocol and download it in Word with the consent form. Check it with your committee."),
    ];
    "prerregistro", "Preparar un prerregistro", "Prepare a preregistration", "osf prospero registrar hipótesis antes register protocol" => [
        p("#proyecto/prerregistro", "", "Rellena la plantilla. Lo que ya está en tu plan se propone.", "Fill in the template. What is already in your plan is suggested."),
        p("#proyecto/prerregistro", "plan-congelar", "«Guardar esta versión» deja constancia de cuándo lo escribiste. Subirlo al registro lo haces tú.", "“Save this version” records when you wrote it. Uploading it to the registry is up to you."),
    ];
    "declarar-ia", "Declarar el uso de la IA", "Declare the use of AI", "declaración inteligencia artificial registro modelo statement artificial intelligence log" => [
        p("#investigacion/ia", "copiar", "Aquí está la declaración hecha con lo que consta: qué se usó, cuándo y con qué modelo.", "Here is the statement built from the record: what was used, when and with which model."),
        p("#proyecto/ia", "", "El registro completo, llamada por llamada, está en Proyecto.", "The full log, call by call, is under Project."),
    ];
    "paquete", "Compartir los datos y el análisis", "Share the data and the analysis", "reproducible osf zenodo zip publicar abrir open publish" => [
        p("#proyecto/paquete", "paquete-bajar", "Mira qué entra, quita lo que identifique a alguien y descarga el paquete. Subirlo lo haces tú.", "See what goes in, remove anything that identifies someone and download the package. Uploading it is up to you."),
    ];
    "descubrir", "Encontrar artículos relacionados con los que ya tengo", "Find articles related to the ones I have", "descubrir semillas parecidos red citas recomendar sugerencias discover seeds similar snowball recommend suggestions" => [
        p("#literatura/descubrir", "des-nueva", "Pulsa «Colección nueva», ponle nombre y añade unos pocos artículos que conozcas bien: son las semillas.", "Press “New collection”, name it and add a few articles you know well: they are the seeds."),
        p("#literatura/descubrir", "", "Cada sugerencia dice por qué sale: qué citas comparte con tus semillas. Añade las que sirvan y descarta las demás.", "Each suggestion says why it is there: which citations it shares with your seeds. Add the useful ones and dismiss the rest."),
        p("#literatura/descubrir", "", "El mapa y la línea de tiempo enseñan lo mismo de otra manera: qué trabajos se citan entre sí y de cuándo son.", "The map and the timeline show the same in another way: which works cite each other and when they came out."),
    ];
    "navegador", "Guardar artículos desde el navegador", "Save articles from the browser", "extensión complemento chrome edge firefox página web botón extension plugin connector webpage" => [
        p("#ajustes/navegador", "", "Baja la extensión e instálala: ahí están los pasos para cada navegador.", "Download the extension and install it: the steps for each browser are there."),
        p("#ajustes/navegador", "", "Crea una clave y pégala en la extensión la primera vez que la abras.", "Create a key and paste it into the extension the first time you open it."),
        p("", "", "En la página de un artículo, pulsa el botón de RAGIS del navegador, mira los datos y guárdalo.", "On an article's page, press the RAGIS button in the browser, check the details and save it."),
    ];
    "abierta", "Preguntar a los estudios publicados, no solo a los míos", "Ask published studies, not only mine", "literatura abierta internet fuera cuántos apoyan consenso evidencia open literature outside support consensus evidence" => [
        p("#abierta", "", "Escribe la pregunta. Si es de sí o no, verás cuántos estudios la apoyan y cuántos no.", "Type the question. If it is a yes-or-no one, you will see how many studies support it and how many do not."),
        p("#abierta", "", "Lee la consulta que irá a cada base y acéptala: es lo único que sale de tu equipo.", "Read the query that will go to each database and accept it: it is the only thing that leaves your computer."),
        p("#abierta", "", "Comprueba la frase de cada estudio y corrige su clasificación si no es la suya: el modelo se equivoca en unos tres de cada diez.", "Check each study's sentence and correct its label if it is not right: the model gets about three in ten wrong."),
    ];
    "mis-notas", "Llevarme mis notas y subrayados", "Take my notes and highlights with me", "exportar apuntes recortes markdown csv zotero export annotations excerpts" => [
        p("#biblioteca", "apuntes-sacar", "Abre «Más», pulsa «Llevarme mis notas» y elige el formato.", "Open “More”, press “Take my notes with me” and choose the format."),
        p("#biblioteca", "", "Para traerlas de vuelta, abre «Añadir» y elige «Referencias». Lo que ya está no se repite.", "To bring them back, open “Add” and choose “References”. What is already there is not repeated."),
    ];
    "varias-fichas", "Cambiar los datos de varios artículos a la vez", "Change the details of several articles at once", "muchas fichas etiquetas lote masivo año revista bulk batch edit tags many" => [
        p("#biblioteca", "", "Marca los documentos en la lista.", "Tick the documents in the list."),
        p("", "bib-varias", "Pulsa «Cambiar sus datos», di qué cambia y mira cómo quedará cada ficha antes de aceptar.", "Press “Change their data”, say what changes and see how each record will look before accepting."),
        p("#biblioteca", "varias-ultimos", "¿Te equivocaste? En «Más», «Cambios en varias fichas» lo deshace.", "Made a mistake? Under “More”, “Changes to several records” undoes it."),
    ];
    "escuchar", "Leer un artículo con otra letra o escucharlo", "Read an article in another font or listen to it", "voz alta texto interlineado accesibilidad dislexia audio aloud speech font reader spacing" => [
        p("#biblioteca", "", "Abre el documento.", "Open the document."),
        p("", "doc-como-texto", "Pulsa «Leer su texto»: arriba eliges la letra, el tamaño, el espacio y el fondo.", "Press “Read its text”: at the top you choose the font, size, spacing and background."),
        p("", "", "«Escuchar» lo lee en voz alta, frase a frase, con la voz de tu equipo.", "“Listen” reads it aloud, sentence by sentence, with your computer's voice."),
    ];
    "ecuaciones", "Hacer un modelo de ecuaciones estructurales", "Fit a structural equation model", "sem factorial confirmatorio afc lavaan mediación latente invarianza cfa latent invariance mediation" => [
        p("#analisis", "", "Abre tu tabla de datos y, en «Analizar», elige «Ecuaciones estructurales».", "Open your data table and, under “Analyse”, choose “Structural equations”."),
        p("", "", "Di qué ítems miden cada factor y qué factor explica a cuál. También puedes pegar la sintaxis de lavaan.", "Say which items measure each factor and which factor explains which. You can also paste lavaan syntax."),
        p("", "", "Mira primero el ajuste. Si comparas grupos, haz antes «Invarianza entre grupos».", "Look at the fit first. If you compare groups, run “Invariance across groups” before."),
    ];
    "copia", "Hacer una copia de seguridad", "Make a backup", "respaldo guardar recuperar restaurar restore save" => [
        p("#ajustes/copias", "aj-copia", "Pulsa «Hacer una copia ahora». Guarda la base entera en este equipo.", "Press “Make a backup now”. It saves the whole database on this computer."),
        p("", "", "Llévala también a otro disco: una copia en el mismo sitio no protege si falla.", "Take it to another drive as well: a copy in the same place does not protect you if it fails."),
    ];
    "modelo", "Cambiar el modelo de IA", "Change the AI model", "ollama claude openai gemini lento clave proveedor slow key provider" => [
        p("#ajustes/modelos", "ia-modelos", "Elige el modelo que responde. Los locales no envían nada fuera; uno externo recibe el texto de cada consulta.", "Choose the model that answers. Local ones send nothing out; an external one receives the text of each request."),
        p("#ajustes/modelos", "ia-probar", "Pulsa «Probar» antes de usarlo.", "Press “Test” before using it."),
    ];
    "equipo", "Invitar a alguien a mi proyecto", "Invite someone to my project", "personas permisos papel compartir colaborar people permissions role share collaborate team" => [
        p("#ajustes/personas", "", "En un servidor de equipos, quien dirige añade a cada persona con su papel y sus permisos.", "On a team server, whoever leads adds each person with a role and permissions."),
        p("", "per-cambiar", "«Permisos» cambia qué puede ver y hacer cada una.", "“Permissions” changes what each one can see and do."),
    ];
}

/// Las letras con que empieza cada palabra: «codificar», «codifico» y «códigos» se parecen lo bastante. Sin las que valen para pedir
/// cualquier cosa.
fn raices(t: &str) -> HashSet<String> {
    const DE_PEDIR: &[&str] = &["saber", "hacer", "hago", "quier", "neces", "puedo", "puede", "poner", "tengo", "gusta", "algo", "cosas", "make", "want", "need", "know", "someo", "somet", "progr", "ragis"];
    texto::terminos(t).iter().map(|x| x.chars().take(5).collect::<String>()).filter(|x| !DE_PEDIR.contains(&x.as_str())).collect()
}

/// Las que más palabras comparten con lo que se pide, de más a menos. Cada palabra del título vale por dos, y las que salen en muchas
/// guías («hacer», «artículos») cuentan menos.
pub fn cercanas(pide: &str, cuantas: usize) -> Vec<(f64, &'static Receta)> {
    static POR: OnceLock<Vec<(HashSet<String>, HashSet<String>)>> = OnceLock::new();
    let por = POR.get_or_init(|| RECETAS.iter().map(|r| (raices(&format!("{} {}", r.es, r.en)), raices(r.pistas))).collect());
    let peso = |x: &String| (RECETAS.len() as f64 / por.iter().filter(|(a, b)| a.contains(x) || b.contains(x)).count().max(1) as f64).ln();
    let suyas = raices(pide);
    let mut v: Vec<(f64, &Receta)> = RECETAS
        .iter()
        .zip(por)
        .map(|(r, (titulo, pistas))| (suyas.iter().map(|x| peso(x) * if titulo.contains(x) { 2.0 } else { pistas.contains(x) as u8 as f64 }).sum(), r))
        .filter(|x: &(f64, _)| x.0 > 0.0)
        .collect();
    v.sort_by(|a, b| b.0.total_cmp(&a.0));
    v.truncate(cuantas);
    v
}

/// La que se pide, si no hay duda: se parece mucho y a gran distancia de la siguiente.
pub fn clara(pide: &str) -> Option<&'static Receta> {
    let v = cercanas(pide, 2);
    v.first().filter(|x| x.0 >= 3.5 && v.get(1).is_none_or(|y| x.0 >= y.0 * 1.6)).map(|x| x.1)
}

/// La guía que corresponde, si la hay: la elige el modelo entre las que se parecen.
pub async fn elegir(ia: &Ia, pide: &str, ingles: bool) -> Result<Option<&'static Receta>, String> {
    if let Some(r) = clara(pide) {
        return Ok(Some(r));
    }
    let v = cercanas(pide, 6);
    if v.is_empty() {
        return Ok(None);
    }
    let mut ids: Vec<&str> = v.iter().map(|x| x.1.id).collect();
    ids.push("ninguna");
    let lista: String = v.iter().map(|x| format!("{}: {}\n", x.1.id, x.1.titulo(ingles))).collect();
    let (id, _) = ia.elegir(&format!("Una persona quiere hacer algo con un programa. Di qué guía se lo explica. Si ninguna trata de eso, «ninguna».\n{lista}"), &format!("PIDE: {pide}"), "guia", &ids).await?;
    Ok(v.iter().find(|x| x.1.id == id).map(|x| x.1))
}

/// Qué permiso hace falta en un proyecto compartido para hacer lo que enseña cada guía. Vacío: ninguno.
fn hace_falta(id: &str) -> &'static str {
    match id {
        "anadir-pdf" | "referencias" | "corregir-ficha" | "quitar" | "zotero" | "buscar-literatura" | "vigilar" | "descubrir" | "navegador" | "varias-fichas" => "biblioteca",
        "preguntar" | "sintesis" | "abierta" | "verificar" | "escribir" | "guia-reporte" | "tribunal" => "ia",
        "matriz" | "contradicciones" | "metaanalisis" | "mapa" | "huecos" | "citas-mapa" | "codificar" | "otro-programa" => "analizar",
        "revision" | "segunda-persona" | "sesgo" | "certeza" => "revision",
        "datos" | "puntuacion" | "mixto" | "ecuaciones" | "grabacion" => "datos",
        "plan" | "presentar" | "revisores" | "etica" | "prerregistro" => "escribir",
        "exportar" | "mis-notas" | "paquete" => "exportar",
        "copia" | "modelo" => "ajustes",
        "equipo" => "equipo",
        _ => "",
    }
}

impl Receta {
    pub fn titulo(&self, ingles: bool) -> &'static str {
        if ingles { self.en } else { self.es }
    }

    pub fn en_json(&self, ingles: bool) -> Value {
        let pasos: Vec<Value> = self.pasos.iter().map(|x| json!({"texto": if ingles { x.en } else { x.es }, "ir": x.ir, "pulsa": x.pulsa})).collect();
        let permiso = crate::equipos::permisos::PERMISOS.iter().find(|p| p.0 == hace_falta(self.id)).map_or("", |p| p.1);
        json!({"id": self.id, "titulo": self.titulo(ingles), "pasos": pasos, "hace_falta": hace_falta(self.id), "permiso": permiso})
    }
}

#[cfg(test)]
mod pruebas {
    use super::*;

    #[test]
    fn se_encuentra_la_que_se_pide() {
        for (pide, id) in [
            ("¿cómo hago un metaanálisis?", "metaanalisis"),
            ("quiero traer mis cosas de Zotero", "zotero"),
            ("how do I start a systematic review", "revision"),
            ("cómo calculo el tamaño de la muestra", "muestra"),
            ("quiero codificar unas entrevistas", "codificar"),
            ("how can I make a backup?", "copia"),
            ("quiero artículos parecidos a estos dos", "descubrir"),
            ("save a paper from Chrome", "navegador"),
            ("¿cuántos estudios publicados apoyan esto?", "abierta"),
            ("poner la misma etiqueta a muchas fichas", "varias-fichas"),
            ("quiero que me lea el artículo en voz alta", "escuchar"),
            ("cómo hago un análisis factorial confirmatorio", "ecuaciones"),
            ("exportar mis subrayados", "mis-notas"),
            ("tengo el audio de una entrevista", "grabacion"),
            ("ya codifiqué en NVivo", "otro-programa"),
        ] {
            assert!(cercanas(pide, 3).iter().any(|x| x.1.id == id), "{pide}: {:?}", cercanas(pide, 3).iter().map(|x| (x.0, x.1.id)).collect::<Vec<_>>());
        }
        assert_eq!(clara("How do I make a backup?").map(|r| r.id), Some("copia"));
        assert_eq!(clara("¿por dónde empiezo?").map(|r| r.id), Some("empezar"));
        assert!(cercanas("¿qué tiempo hace hoy?", 3).is_empty());
    }

    /// Un paso que manda a un botón que ya no existe es peor que no tener guía.
    #[test]
    fn cada_paso_lleva_a_algo_que_existe() {
        let raiz = env!("CARGO_MANIFEST_DIR");
        let leer = |c: &str| std::fs::read_dir(format!("{raiz}/web/{c}")).unwrap().filter_map(|f| std::fs::read_to_string(f.unwrap().path()).ok()).collect::<String>();
        let todo = leer("js") + &leer("vistas");
        let mut vistos = HashSet::new();
        for r in RECETAS {
            assert!(vistos.insert(r.id), "dos con el nombre {}", r.id);
            assert!(!r.pasos.is_empty() && r.pasos.len() <= 5, "{}", r.id);
            for x in r.pasos {
                assert!(x.pulsa.is_empty() || todo.contains(&format!("data-accion=\"{}\"", x.pulsa)) || todo.contains(&format!("'{}'", x.pulsa)), "{}: no hay botón «{}»", r.id, x.pulsa);
                if let Some(ruta) = x.ir.strip_prefix('#') {
                    let (vista, resto) = ruta.split_once('/').unwrap_or((ruta, ""));
                    assert!(todo.contains(&format!("{vista}: () => import(")), "{}: no hay pantalla «{vista}»", r.id);
                    let parte = resto.trim_end_matches('/').split('/').next_back().unwrap_or("");
                    assert!(parte.is_empty() || todo.contains(&format!("'{parte}'")) || todo.contains(&format!("{vista}/{parte}")) || todo.contains(&format!("{parte}:")), "{}: no hay «{ruta}»", r.id);
                }
                assert!(!x.es.contains('"') && !x.en.contains('«'), "{}: comillas del otro idioma", r.id);
            }
        }
    }
}
