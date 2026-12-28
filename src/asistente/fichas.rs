//! Respuestas ya escritas: qué es RAGIS, cuánto se puede fiar uno de él, qué hace con los datos y para qué sirve cada pantalla. Van aquí y no
//! en el modelo porque son las preguntas en que inventar hace más daño. Una prueba comprueba que sus cifras son las de VALIDACION.md.
use crate::texto;

pub struct Ficha {
    pub id: &'static str,
    pub es_titulo: &'static str,
    pub en_titulo: &'static str,
    /// Maneras de nombrarlo, sin acentos y separadas por «|».
    pub pistas: &'static str,
    pub es: &'static str,
    pub en: &'static str,
}

pub const fn ficha(id: &'static str, es_titulo: &'static str, en_titulo: &'static str, pistas: &'static str, es: &'static str, en: &'static str) -> Ficha {
    Ficha { id, es_titulo, en_titulo, pistas, es, en }
}

impl Ficha {
    pub fn titulo(&self, ingles: bool) -> &'static str {
        if ingles { self.en_titulo } else { self.es_titulo }
    }
    pub fn texto(&self, ingles: bool) -> &'static str {
        if ingles { self.en } else { self.es }
    }
}

/// Lo escrito, en minúsculas, sin acentos ni signos y con un espacio a cada lado: así «p» no se encuentra dentro de «papel».
pub fn llano(m: &str) -> String {
    let t = texto::normalizar(&m.replace('²', "2"));
    let t: String = t.chars().map(|c| if c.is_alphanumeric() || "'%-".contains(c) { c } else { ' ' }).collect();
    format!(" {} ", t.split_whitespace().collect::<Vec<_>>().join(" "))
}

/// La que se nombra. Si se nombran varias, la que se dice con más palabras.
pub fn nombrada(m: &str, v: &'static [Ficha]) -> Option<&'static Ficha> {
    let t = llano(m);
    v.iter().filter_map(|f| f.pistas.split('|').filter(|p| t.contains(&format!(" {p} "))).map(str::len).max().map(|n| (n, f))).max_by_key(|x| x.0).map(|x| x.1)
}

/// Preguntas sobre el propio RAGIS.
pub const SOBRE: &[Ficha] = &[
    ficha("fiable", "Cuánto te puedes fiar", "How far you can trust it", "fiarme|fiar|fiable|confiar|confiable|te equivocas|se equivoca|equivocas|aciertas|precision de las respuestas|trust|reliable|accurate|accuracy|answers wrong|be wrong|how often",
        "Para encontrar la página, bastante; para copiar sin mirar, no. En sus propias pruebas RAGIS contesta bien 9 de cada 10 preguntas y se calla en las que su biblioteca no contesta. Con preguntas nuevas de un revisor aparte acertó menos: 62 de 90. Falla más en las que piden juntar varios artículos, en listas largas y en datos que solo están en tablas. Todas estas medidas las hizo una IA, con una sola biblioteca de psicología. Lee siempre la página citada antes de usar un dato.",
        "For finding the page, quite far; for copying without looking, no. In its own tests RAGIS answers 9 out of 10 questions correctly and stays silent on those its library does not answer. With new questions from a separate reviewer it did worse: 62 of 90. It fails more when several articles must be combined, in long lists and in data found only in tables. All these measurements were made by an AI, with a single psychology library. Always read the cited page before using a fact."),
    ficha("limites", "Qué no hace bien", "What it does not do well", "no haces bien|no hace bien|no sabes hacer|no sabe hacer|limites|limitaciones|debilidades|puntos debiles|peor|limitations|weaknesses|not do well|not good at|can't you do|cannot do",
        "Las tablas complicadas de un PDF se le mezclan, y uno escaneado depende de lo bien que se lea. En la matriz no detecta una mala traducción. Resume peor que cita: una síntesis es un borrador. No juzga si un estudio está bien hecho. A veces calla algo que sí está, sobre todo si solo aparece en una tabla o una figura. Y nunca ha pasado una prueba con personas ajenas al proyecto.",
        "Complicated tables in a PDF get mixed up, and a scanned one depends on how well it reads. In the matrix it does not detect a bad translation. It summarises worse than it cites: a synthesis is a draft. It does not judge whether a study is well done. Sometimes it stays silent about something that is there, especially if it only appears in a table or a figure. And it has never been tested by people outside the project."),
    ficha("internet", "Qué sale de este equipo", "What leaves this computer", "internet|a la nube|la nube|salen de|sale de este|se envia|se envian|se suben mis|quien ve mis|privacidad|privado|privados|the cloud|leave my computer|leaves my computer|sent anywhere|are sent|uploaded|privacy|private",
        "Con un modelo de este equipo, tus artículos, tus datos y tus preguntas no salen de aquí. Lo que sale es lo que buscas en las bases científicas y los DOI que se comprueban en Crossref y OpenAlex. Si eliges un modelo externo en Ajustes, ese servicio recibe el texto de cada consulta: RAGIS te lo avisa y pide permiso antes.",
        "With a model on this computer, your articles, data and questions do not leave it. What goes out is what you search in the scientific databases and the DOIs checked in Crossref and OpenAlex. If you choose an external model in Settings, that service receives the text of each request: RAGIS warns you and asks for permission first."),
    ficha("participantes", "Los datos de tus participantes", "Your participants' data", "datos de mis participantes|datos de los participantes|mis participantes|datos personales|datos identificables|entrevistas son seguras|participants' data|participants data|participant data|personal data|identifiable data",
        "Se guardan en este equipo, sin cifrar por RAGIS: los protege el cifrado de tu disco, así que actívalo. Si en Proyecto dices que son identificables, RAGIS no deja usar modelos externos salvo que lo autorices. Antes de compartir algo, quita lo que identifique a alguien. RAGIS ayuda a cumplir las normas, pero no certifica que las cumplas: eso lo dice tu comité.",
        "They are stored on this computer, not encrypted by RAGIS: your disk's encryption protects them, so turn it on. If you declare them identifiable under Project, RAGIS does not allow external models unless you authorise it. Before sharing anything, remove whatever identifies someone. RAGIS helps you follow the rules but does not certify that you do: your committee decides that."),
    ficha("quien", "Quién hizo RAGIS", "Who made RAGIS", "quien hizo|quien te hizo|quien creo|quien te creo|quien desarrollo|autor de ragis|autores de ragis|who made|who created|who built|who developed|author of ragis",
        "Lo escribió Claude, una IA de Anthropic, por encargo y bajo la dirección de José Fernando Guzmán Madrid. En Ajustes → «Saber más» están los créditos y los proyectos ajenos que usa.",
        "It was written by Claude, an AI from Anthropic, commissioned and directed by José Fernando Guzmán Madrid. The credits and the third-party projects it uses are in Settings → “About”."),
    ficha("licencia", "Licencia y precio", "Licence and price", "licencia|es gratis|cuanto cuesta|codigo abierto|software libre|licence|license|is it free|open source|how much does it cost",
        "Es software libre con licencia AGPL-3.0: puedes usarlo, estudiarlo, cambiarlo y compartirlo gratis. Si das servicio a otras personas con una versión cambiada, tienes que ofrecerles su código.",
        "It is free software under the AGPL-3.0 licence: you can use, study, change and share it at no cost. If you provide a service to others with a modified version, you must offer them its code."),
    ficha("sistematica", "¿Sirve para una revisión sistemática?", "Is it fit for a systematic review?", "revision sistematica de verdad|sirve para una revision|sirve para publicar|serio|juguete|toy|fit for a systematic|suitable for a systematic|good enough to publish",
        "Sirve para llevarla: registros, repetidos, cribado entre dos personas con su acuerdo, riesgo de sesgo, certeza y PRISMA. Las decisiones son tuyas: no excluye nada ni te dice cuándo parar. La búsqueda hazla también en las bases que pida tu protocolo y trae aquí sus resultados. Todavía no lo ha usado un equipo ajeno en una revisión publicada.",
        "It is fit for running it: records, duplicates, screening by two people with their agreement, risk of bias, certainty and PRISMA. The decisions are yours: it excludes nothing and does not tell you when to stop. Also run your search in the databases your protocol requires and bring the results here. No outside team has yet used it for a published review."),
    ficha("r", "¿Las cifras son como las de R?", "Do the figures match R?", "que r|como r|con r|spss|jamovi|jasp|igual que r|same as r|match r|like r|against r",
        "Los cálculos los hacen SciPy y statsmodels, no la IA. Se compararon con R 4.6.2 con datos inventados y coinciden casi todas las cifras; las pocas que no, por usar otro método, están en VALIDACION.md. Cada análisis se baja con su guion para repetirlo en R o en Python.",
        "The calculations are done by SciPy and statsmodels, not by the AI. They were compared with R 4.6.2 using made-up data and almost every figure matches; the few that do not, because they use another method, are listed in VALIDACION.md. Each analysis downloads with its script so you can repeat it in R or Python."),
    ficha("escribe", "¿Escribe por ti?", "Does it write for you?", "escribes mi|escribe mi|escribir mi articulo|escribeme|redactame|redactar mi|escribir por mi|escribir el articulo|write my|write it for me|write the paper|write for me",
        "No. Te da la evidencia con su página, comprueba tus citas y dice qué queda sin atar, pero el texto es tuyo. Lo que sí redacta son borradores cortos: una síntesis de la matriz o la respuesta a un revisor. Revísalos y declara que usaste IA.",
        "No. It gives you the evidence with its page, checks your citations and says what is still loose, but the text is yours. What it does draft are short pieces: a synthesis of the matrix or a reply to a reviewer. Check them and declare that you used AI."),
    ficha("asistente", "Qué puede hacer el asistente", "What the assistant can do", "que puedes hacer|que sabes hacer|que haces|quien eres|como me ayudas|en que me ayudas|para que sirves|what can you do|who are you|how can you help|what do you do",
        "Contesto con tus artículos y sus citas, te enseño paso a paso cómo se hace algo, repaso lo que tienes en la pantalla y puedo pulsar o escribir por ti si me dices que sí. Veo el texto y los botones de esta pantalla, nunca contraseñas ni claves. Lo que borra algo lo pulsas tú. Lo que cambies conmigo queda en el registro igual que si lo hubieras hecho a mano.",
        "I answer with your articles and their citations, show you step by step how something is done, review what is on your screen and can press or type for you if you say yes. I see this screen's text and buttons, never passwords or keys. Anything that deletes, you press yourself. What you change with me is logged just as if you had done it by hand."),
    ficha("lento", "Por qué tarda", "Why it is slow", "lento|tarda tanto|tardas|tan despacio|slow|takes so long|so long",
        "El modelo funciona en este equipo, así que depende de su memoria. La primera pregunta tarda más porque hay que cargarlo. «Rápida» busca una vez; «Agente» busca cada parte y comprueba lo que falta; «A fondo» lee artículo por artículo y tarda minutos. Cerrar programas pesados ayuda.",
        "The model runs on this computer, so it depends on its memory. The first question takes longer because the model must load. “Quick” searches once; “Agent” searches each part and checks what is missing; “In depth” reads article by article and takes minutes. Closing heavy programs helps."),
    ficha("idiomas", "Idiomas", "Languages", "que idiomas|en que idioma|en ingles|otros idiomas|which languages|what languages|other languages|in spanish",
        "RAGIS se usa en español o en inglés, y se cambia en Ajustes. Tus artículos pueden estar en otros idiomas: pregunta en español y encontrará lo que dicen los ingleses. Con otras lenguas funciona peor y no está medido.",
        "RAGIS is used in Spanish or English, and you change it in Settings. Your articles can be in other languages: ask in English and it will find what the Spanish ones say. With other languages it works less well and has not been measured."),
    ficha("pdf", "De dónde salen los PDF", "Where the PDFs come from", "sci-hub|scihub|de donde salen los pdf|descargar cualquier|articulos de pago|where do the pdfs|paywalled|paywall",
        "Solo de copias legales en abierto: editoriales, repositorios y PubMed Central. Si un artículo es de pago, RAGIS guarda la referencia y tú añades el PDF que consigas por tu biblioteca.",
        "Only from legal open copies: publishers, repositories and PubMed Central. If an article is behind a paywall, RAGIS saves the reference and you add the PDF you get through your library."),
];

/// Para qué sirve cada pantalla. Gana la dirección más larga que coincida.
pub const PANTALLAS: &[Ficha] = &[
    ficha("inicio", "Inicio", "Home", "", "Aquí ves cómo va tu investigación: qué tienes en marcha y qué queda pendiente. Empieza por lo marcado en rojo: son referencias retractadas o con un DOI que no existe. Cada línea lleva al sitio donde se arregla.",
        "Here you see how your research is going: what is under way and what is pending. Start with anything in red: retracted references or DOIs that do not exist. Each line takes you to where it is fixed."),
    ficha("proyecto", "Proyecto", "Project", "", "Aquí dices de qué va el estudio, qué datos manejas y en qué países. De eso depende qué puede salir de este equipo y qué normas te enseña. También están la ética, el prerregistro, el registro de la IA y el paquete para compartir.",
        "Here you say what the study is about, what data you handle and in which countries. What may leave this computer, and which rules you are shown, depend on it. Ethics, preregistration, the AI log and the package for sharing are also here."),
    ficha("proyecto/etica", "Ética", "Ethics", "", "Aquí tienes lo que pide cada país en que trabajas, con su fuente, y el protocolo para tu comité. Contesta sobre tu estudio y baja el documento. Es una ayuda para prepararlo: quien aprueba es el comité.",
        "Here is what each country you work in requires, with its source, and the protocol for your committee. Answer about your study and download the document. It helps you prepare it: the committee is the one that approves."),
    ficha("proyecto/prerregistro", "Prerregistro", "Preregistration", "", "Aquí escribes qué vas a preguntar y cómo lo vas a analizar antes de ver los datos. Guarda la versión para dejar constancia de la fecha. Registrarla en OSF o PROSPERO lo haces tú.",
        "Here you write what you will ask and how you will analyse it before seeing the data. Save the version to record the date. Registering it on OSF or PROSPERO is up to you."),
    ficha("proyecto/ia", "Uso de la IA", "Use of AI", "", "Aquí queda cada petición a un modelo: cuándo, cuál, qué recibió y si salió de este equipo. Sirve para declarar el uso de la IA y para comprobar qué se envió.",
        "Every request to a model is kept here: when, which one, what it received and whether it left this computer. Use it to declare the use of AI and to check what was sent."),
    ficha("proyecto/auditoria", "Archivo de auditoría", "Audit trail", "", "Aquí queda cada cambio, encadenado con el anterior: si alguien toca uno, se nota. Puedes buscarlo, exportarlo y comprobar que la cadena está entera.",
        "Every change is kept here, chained to the previous one: if someone alters one, it shows. You can search it, export it and check that the chain is intact."),
    ficha("proyecto/paquete", "Paquete reproducible", "Reproducible package", "", "Aquí se junta en un archivo lo que otra persona necesita para repetir tu estudio. Mira la lista antes de bajarlo y quita lo que identifique a alguien.",
        "Here everything another person needs to repeat your study is gathered in one file. Check the list before downloading it and remove whatever identifies someone."),
    ficha("literatura", "Literatura", "Literature", "", "Aquí buscas artículos nuevos en varias bases científicas a la vez. Mira el resumen o el PDF si es abierto, y añade a tu biblioteca los que te sirvan. Para una revisión sistemática, guarda la búsqueda y su recuento.",
        "Here you search several scientific databases at once for new articles. Look at the abstract, or the PDF if it is open, and add the ones you need to your library. For a systematic review, save the search and its counts."),
    ficha("literatura/novedades", "Novedades", "What's new", "", "Aquí sale lo que han publicado tus búsquedas vigiladas desde la última vez. Añade lo que te interese y marca lo demás como visto.",
        "Here is what your watched searches have brought since last time. Add what interests you and mark the rest as seen."),
    ficha("literatura/descubrir", "Descubrir", "Discover", "", "Aquí partes de unos artículos que ya conoces, las semillas, y salen otros relacionados por sus citas. Cada uno dice por qué sale. Guarda los que te sirvan, descarta los que no, o explora desde uno de ellos.",
        "Here you start from articles you already know, the seeds, and get others related to them through citations. Each one says why it is there. Save the ones you need, discard the rest, or explore from one of them."),
    ficha("revision", "Revisión", "Review", "", "Aquí llevas una revisión sistemática de principio a fin: traer registros, quitar repetidos, cribar, valorar el riesgo de sesgo y la certeza, y sacar el PRISMA. Escribe la pregunta y los criterios antes de cribar. Las decisiones son tuyas.",
        "Here you run a systematic review from start to finish: bring records, remove duplicates, screen, assess risk of bias and certainty, and get the PRISMA. Write the question and criteria before screening. The decisions are yours."),
    ficha("biblioteca", "Biblioteca", "Library", "", "Aquí están tus documentos. Puedes buscar dentro de ellos, filtrar, corregir una ficha y elegir varios para preguntarles o compararlos. Los que solo son una referencia no se pueden leer hasta que añadas su PDF.",
        "Your documents are here. You can search inside them, filter, correct a record and choose several to ask or compare. Those that are only a reference cannot be read until you add their PDF."),
    ficha("biblioteca/ideas", "Ideas", "Ideas", "", "Aquí RAGIS propone lo que dice cada artículo: objetivos, métodos, hallazgos y límites, cada uno con su frase. Son propuestas: acepta, corrige o descarta cada una.",
        "Here RAGIS suggests what each article says: aims, methods, findings and limits, each with its sentence. They are suggestions: accept, correct or discard each one."),
    ficha("documento", "Un documento", "A document", "", "Aquí lees un documento, corriges su ficha y guardas recortes. Selecciona una frase para guardarla, ponerle un código o copiarla con su cita. Si me preguntas ahora, busco solo en este documento.",
        "Here you read a document, correct its record and save excerpts. Select a sentence to save it, code it or copy it with its citation. If you ask me now, I search only in this document."),
    ficha("buscar", "Buscar", "Search", "", "Aquí salen los pasajes de tus documentos que más se acercan a lo que buscas, por las palabras y por el sentido. Pulsa uno para leerlo en su página.",
        "Here are the passages in your documents closest to what you search for, by words and by meaning. Press one to read it on its page."),
    ficha("preguntar", "Preguntar", "Ask", "", "Aquí preguntas a tus artículos. Cada frase de la respuesta lleva su cita y RAGIS la compara con esa página. Pulsa los números y lee antes de citar. Si tu biblioteca no lo dice, lo dirá.",
        "Here you ask your articles. Each sentence of the answer carries its citation and RAGIS compares it with that page. Press the numbers and read before citing. If your library does not say it, it will tell you."),
    ficha("matriz", "Matriz", "Matrix", "", "Aquí comparas estudios en una tabla: una fila por artículo y una columna por dato. RAGIS la rellena con la cita y la página de cada celda. Revisa las amarillas: el dato no se encontró tal cual en su cita.",
        "Here you compare studies in a table: one row per article and one column per item. RAGIS fills it in with the quote and page of each cell. Check the yellow ones: the value was not found as such in its quote."),
    ficha("matriz/meta", "Metaanálisis", "Meta-analysis", "", "Aquí se combinan las cifras de varios estudios. Mira el intervalo del promedio, cuánto difieren los estudios y qué pasa al quitar cada uno. Con pocos estudios o muy distintos, preséntalo como exploratorio.",
        "Here the figures of several studies are combined. Look at the interval of the average, how much the studies differ and what happens when each one is removed. With few or very different studies, present it as exploratory."),
    ficha("matriz/escalas", "Escalas", "Scales", "", "Aquí reúnes los instrumentos de tu campo y sus datos en cada estudio: ítems, población, fiabilidad. Sirve para elegir con cuál medir. La fiabilidad de otro país no vale para tu muestra: calcúlala en la tuya.",
        "Here you gather the instruments in your field and their data in each study: items, population, reliability. It helps you choose what to measure with. Reliability from another country does not hold for your sample: compute it in yours."),
    ficha("mapa", "Mapa", "Map", "", "Aquí ves tu biblioteca de un vistazo. Cada punto es un documento, y los que quedan juntos dicen cosas parecidas. Los otros apartados enseñan qué obras citan en común, qué combinaciones no ha estudiado nadie de tu biblioteca y desde cuándo se habla de un concepto.",
        "Here you see your library at a glance. Each dot is a document, and those close together say similar things. The other sections show which works they cite in common, which combinations nobody in your library has studied and since when a concept has been discussed."),
    ficha("mapa/huecos", "Huecos", "Gaps", "", "Aquí se cruzan dos características de tus estudios. Una casilla vacía es algo que tu biblioteca no tiene, no algo que nadie haya estudiado: búscalo en Literatura antes de escribir que es un hueco.",
        "Here two features of your studies are crossed. An empty cell is something your library lacks, not something nobody has studied: search for it in Literature before writing that it is a gap."),
    ficha("analisis", "Análisis", "Analysis", "", "Aquí analizas los datos de tu estudio. Di qué es cada variable, elige qué quieres saber y sale el resultado con sus supuestos, su frase en APA y su guion. Mira primero los avisos: un código 999 sin declarar lo estropea todo.",
        "Here you analyse your study's data. Say what each variable is, choose what you want to know and you get the result with its assumptions, its APA sentence and its script. Look at the warnings first: an undeclared 999 code ruins everything."),
    ficha("analisis/muestra", "Cuántas personas", "How many people", "", "Aquí calculas cuántas personas necesitas para detectar un efecto o para que una encuesta sea precisa. Elige el efecto que te importaría, no el que esperas encontrar, y suma las que vas a perder.",
        "Here you work out how many people you need to detect an effect or for a survey to be precise. Choose the effect that would matter to you, not the one you expect to find, and add those you will lose."),
    ficha("investigacion", "Mi investigación", "My research", "", "Aquí ordenas tu trabajo: pregunta, objetivos, hipótesis, variables y apartados, cada uno unido a la evidencia que lo sostiene. La matriz de consistencia se hace sola y dice qué queda sin atar.",
        "Here you organise your work: question, aims, hypotheses, variables and sections, each linked to the evidence that supports it. The alignment matrix builds itself and says what is still loose."),
    ficha("investigacion/codigos", "Códigos", "Codes", "", "Aquí están tus códigos y todos los trozos que llevan cada uno, de artículos o de entrevistas. Puedes crearlos, unirlos, dividirlos y codificar entre dos personas para ver el acuerdo.",
        "Your codes are here, with every piece that carries each one, from articles or interviews. You can create, merge and split them, and code with a second person to see the agreement."),
    ficha("investigacion/memos", "Memos", "Memos", "", "Aquí escribes lo que vas entendiendo: ideas, dudas y decisiones. Llevan fecha, y sirven para explicar después cómo llegaste a tus conclusiones.",
        "Here you write what you are coming to understand: ideas, doubts and decisions. They are dated, and help you explain later how you reached your conclusions."),
    ficha("verificar", "Verificar", "Verify", "", "Aquí compruebas lo que escribes. Sube tu texto y RAGIS compara cada cita con su artículo. Los otros apartados ponen las citas en el estilo que te pidan, repasan una guía de reporte y te ayudan a contestar a los revisores.",
        "Here you check what you write. Upload your text and RAGIS compares each citation with its article. The other sections format citations in the required style, go through a reporting guideline and help you reply to reviewers."),
    ficha("ajustes", "Ajustes", "Settings", "", "Aquí cambias el idioma, el aspecto y el modelo que responde, y haces copias de seguridad. Haz una copia de vez en cuando y guárdala en otro disco.",
        "Here you change the language, the appearance and the model that answers, and make backups. Make one from time to time and keep it on another drive."),
];

/// La ficha de una dirección: la de «matriz/meta/4» es la de «matriz/meta».
pub fn de_pantalla(ruta: &str) -> &'static Ficha {
    let r = ruta.trim_start_matches('#');
    PANTALLAS.iter().filter(|f| r == f.id || r.strip_prefix(f.id).is_some_and(|x| x.starts_with('/'))).max_by_key(|f| f.id.len()).unwrap_or(&PANTALLAS[0])
}

#[cfg(test)]
mod pruebas {
    use super::super::glosario::GLOSARIO;
    use super::*;

    #[test]
    fn se_reconoce_lo_que_se_nombra() {
        let g = |m: &str| nombrada(m, GLOSARIO).map(|f| f.id);
        for (m, id) in [("¿Qué significa I²?", "i2"), ("¿Qué quiere decir este valor p?", "p"), ("Is this heterogeneity high?", "i2"), ("¿Por qué esta celda está en amarillo?", "amarillo"), ("¿Qué representan los colores?", "colores"), ("no entiendo este diagrama", "prisma"), ("what is Cronbach's alpha", "alfa"), ("¿qué es el riesgo de sesgo?", "rob")] {
            assert_eq!(g(m), Some(id), "{m}");
        }
        assert!(g("¿Qué dice Frankl del vacío existencial?").is_none() && g("explícame este papel").is_none());
        let s = |m: &str| nombrada(m, SOBRE).map(|f| f.id);
        for (m, id) in [("¿Puedo fiarme de lo que respondes?", "fiable"), ("How often are the answers wrong?", "fiable"), ("¿Qué cosas no haces bien?", "limites"), ("¿Mis artículos se envían a internet?", "internet"), ("Is my participants' data safe here?", "participantes"), ("¿Quién hizo RAGIS?", "quien"), ("¿Los análisis dan lo mismo que R?", "r"), ("¿qué puedes hacer?", "asistente")] {
            assert_eq!(s(m), Some(id), "{m}");
        }
    }

    #[test]
    fn cada_pantalla_tiene_su_ficha() {
        for (r, id) in [("#matriz/meta/4", "matriz/meta"), ("matriz/3", "matriz"), ("", "inicio"), ("investigacion/codigos/acuerdo/1", "investigacion/codigos"), ("matrizada", "inicio"), ("verificar/tribunal", "verificar")] {
            assert_eq!(de_pantalla(r).id, id, "{r}");
        }
        let app = std::fs::read_to_string(format!("{}/web/js/app.js", env!("CARGO_MANIFEST_DIR"))).unwrap();
        for f in PANTALLAS {
            assert!(app.contains(&format!("{}: () => import(", f.id.split('/').next().unwrap())), "no hay pantalla «{}»", f.id);
        }
    }

    /// Lo que RAGIS dice de sus aciertos tiene que ser lo medido.
    #[test]
    fn sus_cifras_son_las_de_validacion() {
        let medido = include_str!("../../docs/VALIDACION.md");
        for f in SOBRE {
            for t in [f.es, f.en] {
                let sueltas = crate::juez::cifras_ausentes(t, &[medido]);
                assert!(sueltas.is_empty(), "«{}» dice {sueltas:?} y VALIDACION.md no", f.id);
            }
        }
        for f in SOBRE.iter().chain(PANTALLAS).chain(GLOSARIO) {
            assert!(!f.en.contains('«') && !f.es.contains('“') && f.es.len() > 80 && f.en.len() > 80, "{}", f.id);
            assert!(f.pistas.split('|').all(|p| p.is_empty() || llano(p).trim() == p), "{}: una pista con acentos o signos", f.id);
        }
    }
}
