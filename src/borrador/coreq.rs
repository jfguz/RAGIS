//! COREQ (Tong et al., 2007): los 32 puntos de un estudio con entrevistas o grupos focales, dichos con palabras de aquí.
use super::guias::Punto;

pub const E: &str = "Equipo que investiga";
pub const D: &str = "Diseño del estudio";
pub const A: &str = "Análisis y hallazgos";

pub const COREQ: &[Punto] = &[
    ("1", E, "quién hizo las entrevistas o condujo los grupos", "who conducted the interviews or facilitated the groups", &["interviewer", "conducted by", "facilitator", "moderator", "entrevistadora", "entrevistador", "realizadas por", "moderador"]),
    ("2", E, "los títulos académicos de quienes investigan", "the academic credentials of the researchers", &["phd", "msc", "credentials", "doctora", "magister", "licenciad", "titulacion"]),
    ("3", E, "en qué trabajaban durante el estudio", "their occupation at the time of the study", &["occupation", "worked as", "psychologist", "nurse", "ocupacion", "trabajaba como", "psicolog", "docente"]),
    ("4", E, "el género de quien entrevistó", "the gender of the interviewer", &["female", "male", "woman", "gender", "mujer", "varon", "genero"]),
    ("5", E, "qué experiencia y formación tenía para hacerlo", "the experience and training they had for it", &["experience in", "trained in", "training", "experiencia en", "formacion en", "capacitacion"]),
    ("6", E, "si había relación con los participantes antes de empezar", "whether there was a relationship with participants before the study began", &["prior relationship", "no relationship", "knew the", "relacion previa", "conocia a", "vinculo previo"]),
    ("7", E, "qué sabían los participantes de quien les entrevistaba y de sus motivos", "what participants knew about the interviewer and their reasons for the research", &["were informed", "were told", "purpose of the study", "se les informo", "se les explico", "conocian el objetivo"]),
    ("8", E, "los intereses, supuestos y sesgos de quien entrevistó", "the interests, assumptions and biases of the interviewer", &["reflexiv", "assumptions", "positionality", "bias", "supuestos", "posicionamiento", "sesgos"]),
    ("9", D, "la orientación metodológica: fenomenología, teoría fundamentada, análisis de contenido u otra", "the methodological orientation: phenomenology, grounded theory, content analysis or another", &["phenomenolog", "grounded theory", "ethnograph", "content analysis", "fenomenolog", "teoria fundamentada", "etnograf", "analisis de contenido", "analisis tematico"]),
    ("10", D, "cómo se eligió a los participantes: por conveniencia, por criterio, en bola de nieve", "how participants were selected: convenience, purposive, snowball", &["purposive", "convenience", "snowball", "consecutive", "intencional", "por conveniencia", "bola de nieve", "muestreo"]),
    ("11", D, "cómo se les contactó: en persona, por teléfono, por correo", "how they were approached: face to face, by telephone, by mail", &["were approached", "invited by", "recruited", "contacted", "se contacto", "fueron invitad", "convocatoria", "reclutamiento"]),
    ("12", D, "cuántas personas participaron", "how many people took part", &["participants were", "a total of", "sample size", "participaron", "un total de", "la muestra"]),
    ("13", D, "cuántas no quisieron participar o lo dejaron, y por qué", "how many refused to take part or dropped out, and why", &["refused", "declined", "dropped out", "withdrew", "rechaz", "no quisieron", "abandon", "se retir"]),
    ("14", D, "dónde se recogieron los datos: en casa, en un centro, por videollamada", "where the data were collected: at home, in a clinic, by video call", &["at home", "took place in", "workplace", "zoom", "en su domicilio", "tuvieron lugar", "videollamada", "se realizaron en"]),
    ("15", D, "si había alguien más delante", "whether anyone else was present", &["no one else", "was present", "were present", "nadie mas", "a solas", "estuvo presente", "acompanante"]),
    ("16", D, "cómo eran los participantes y en qué fechas se hizo", "what the participants were like and the dates of the study", &["mean age", "aged", "characteristics of the", "years old", "edad media", "anos de edad", "caracteristicas de los participantes"]),
    ("17", D, "el guion de preguntas, y si se probó antes", "the interview guide, and whether it was pilot tested", &["interview guide", "pilot", "open-ended", "semi-structured", "guion", "prueba piloto", "preguntas abiertas", "semiestructurad"]),
    ("18", D, "si se repitieron entrevistas, y cuántas", "whether interviews were repeated, and how many", &["repeat interview", "second interview", "follow-up interview", "segunda entrevista", "entrevistas de seguimiento", "una sola entrevista"]),
    ("19", D, "si se grabó en audio o en vídeo", "whether audio or video recording was used", &["audio-record", "audio record", "recorded", "se grabaron", "fueron grabadas", "grabacion"]),
    ("20", D, "si se tomaron notas de campo, y cuándo", "whether field notes were taken, and when", &["field notes", "notas de campo", "diario de campo"]),
    ("21", D, "cuánto duraron las entrevistas o los grupos", "how long the interviews or groups lasted", &["lasted", "minutes", "duration", "duraron", "duracion", "minutos"]),
    ("22", D, "si se habló de la saturación, y cómo se valoró", "whether saturation was discussed, and how it was assessed", &["saturation", "no new", "information power", "saturacion", "poder de informacion"]),
    ("23", D, "si se devolvieron las transcripciones para que las comentaran o corrigieran", "whether transcripts were returned for comment or correction", &["transcripts were returned", "returned to participants", "se devolvieron", "devolucion de las transcripciones", "revisaron sus transcripciones"]),
    ("24", A, "cuántas personas codificaron", "how many people coded the data", &["two researchers", "independently coded", "coders", "coded by", "codificaron", "codificadora", "dos investigador"]),
    ("25", A, "cómo es el árbol de códigos", "what the coding tree looks like", &["coding tree", "codebook", "coding frame", "arbol de codigos", "libro de codigos", "arbol de categorias"]),
    ("26", A, "si los temas se fijaron antes o salieron de los datos", "whether themes were set in advance or derived from the data", &["inductive", "deductive", "derived from the data", "emerged", "inductiv", "deductiv", "surgieron", "a priori"]),
    ("27", A, "qué programa se usó para manejar los datos", "what software was used to manage the data", &["nvivo", "atlas.ti", "maxqda", "qualcoder", "software", "programa"]),
    ("28", A, "si los participantes opinaron sobre los hallazgos", "whether participants gave feedback on the findings", &["member check", "participant validation", "feedback on the findings", "validacion por los participantes", "devolucion a los participantes"]),
    ("29", A, "citas textuales de los participantes, cada una con su identificador", "participant quotations, each with its identifier", &["participant 1", "p1", "\"", "«", "entrevistad", "e1"]),
    ("30", A, "que los hallazgos se correspondan con los datos que se muestran", "that the findings are consistent with the data presented", &["as one participant", "illustrat", "for example", "como dijo", "como expres", "ilustra", "por ejemplo"]),
    ("31", A, "los temas principales, presentados con claridad", "the major themes, clearly presented", &["main theme", "major theme", "themes were", "temas principales", "tema 1", "categorias principales"]),
    ("32", A, "los temas menores y los casos distintos", "the minor themes and the diverse cases", &["subtheme", "sub-theme", "minor theme", "in contrast", "subtema", "subcategoria", "en cambio", "a diferencia de"]),
];
