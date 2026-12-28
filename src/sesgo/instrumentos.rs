//! Los instrumentos de riesgo de sesgo: sus dominios, su escala y unas preguntas de ayuda.
//!
//! Los dominios y los juicios llevan el nombre que les da cada instrumento. Las preguntas y las explicaciones son de RAGIS:
//! no copian ni sustituyen a las de la guía oficial (RoB 2 y ROBINS-I no permiten publicar versiones modificadas).

/// (id, español, inglés, signo, color)
pub const JUICIOS: [(&str, &str, &str, &str, &str); 8] = [
    ("bajo", "Bajo", "Low", "+", "#2e9e5b"),
    ("dudas", "Algunas dudas", "Some concerns", "−", "#a87b00"),
    ("moderado", "Moderado", "Moderate", "−", "#a87b00"),
    ("alto", "Alto", "High", "×", "#d1453b"),
    ("serio", "Serio", "Serious", "×", "#d1453b"),
    ("critico", "Crítico", "Critical", "!", "#8c1d18"),
    ("incierto", "Poco claro", "Unclear", "?", "#8a94a6"),
    ("sin_info", "Sin información", "No information", "?", "#8a94a6"),
];

/// Lo que se puede contestar a cada pregunta de ayuda: (id, español, inglés). «Sí» es siempre lo bueno.
pub const RESPUESTAS: [(&str, &str, &str); 6] = [
    ("si", "Sí", "Yes"),
    ("prob_si", "Probablemente sí", "Probably yes"),
    ("prob_no", "Probablemente no", "Probably no"),
    ("no", "No", "No"),
    ("sin_info", "No se dice", "Not stated"),
    ("no_aplica", "No procede", "Not applicable"),
];

/// (en español, en inglés, si un «no» basta para el juicio malo)
pub type Pregunta = (&'static str, &'static str, bool);

pub struct Dominio {
    pub nombre: &'static str,
    pub nombre_en: &'static str,
    pub mirar: &'static str,
    pub mirar_en: &'static str,
    /// Con qué buscarlo en el artículo.
    pub buscar: &'static str,
    pub preguntas: &'static [Pregunta],
    /// Lo mejor que se propone con todo a favor.
    pub mejor: &'static str,
}

pub struct Instrumento {
    pub id: &'static str,
    pub nombre: &'static str,
    pub nombre_en: &'static str,
    /// Para qué estudios.
    pub para: &'static str,
    pub para_en: &'static str,
    pub enlace: &'static str,
    /// De mejor a peor.
    pub juicios: &'static [&'static str],
    /// Lo que se propone con dudas, y con un «no» que pesa.
    pub medio: &'static str,
    pub malo: &'static str,
    pub dominios: &'static [Dominio],
    /// Además del sesgo, si el estudio sirve para la pregunta de la revisión (solo QUADAS-2), en los primeros dominios.
    pub aplica: &'static [(&'static str, &'static str)],
}

const fn d(nombre: &'static str, nombre_en: &'static str, mirar: &'static str, mirar_en: &'static str, buscar: &'static str, preguntas: &'static [Pregunta]) -> Dominio {
    Dominio { nombre, nombre_en, mirar, mirar_en, buscar, preguntas, mejor: "bajo" }
}

pub const INSTRUMENTOS: [Instrumento; 6] = [
    Instrumento {
        id: "rob2",
        nombre: "RoB 2",
        nombre_en: "RoB 2",
        para: "Ensayos aleatorizados",
        para_en: "Randomised trials",
        enlace: "https://www.riskofbias.info",
        juicios: &["bajo", "dudas", "alto"],
        medio: "dudas",
        malo: "alto",
        aplica: &[],
        dominios: &[
            d("Proceso de aleatorización", "Randomisation process", "Si el reparto fue al azar y nadie pudo saber de antemano a qué grupo iría cada persona.", "Whether allocation was random and nobody could know in advance which group each person would join.", "randomization allocation concealment baseline differences aleatorización asignación", &[
                ("¿El reparto se hizo de verdad al azar (ordenador, tabla de números, sorteo)?", "Was allocation truly random (computer, number table, draw)?", false),
                ("¿Quien incluía a la gente no podía saber qué grupo tocaba hasta haberla incluido?", "Was the next group unknown to whoever enrolled people until they were in?", true),
                ("¿Los grupos empezaron parecidos, o con diferencias propias del azar?", "Did the groups start out alike, or with differences expected by chance?", false),
            ]),
            d("Desviaciones de la intervención prevista", "Deviations from intended interventions", "Si alguien recibió algo distinto de lo previsto y si se analizó a todos en su grupo.", "Whether anyone received something other than intended, and whether everyone was analysed in their group.", "blinding adherence protocol deviations intention to treat cegamiento", &[
                ("¿Ni las personas ni quienes aplicaban la intervención sabían el grupo de cada una?", "Were both participants and those delivering the intervention unaware of the groups?", false),
                ("Si lo sabían, ¿se siguió lo previsto, sin cambios por el hecho de estar en un estudio?", "If they knew, was the plan followed, without changes caused by being in a study?", false),
                ("Si hubo cambios por eso, ¿es poco probable que afectaran al resultado?", "If there were such changes, are they unlikely to have affected the outcome?", false),
                ("Y si pudieron afectar, ¿fueron parecidos en los grupos?", "And if they could have, were they similar across groups?", true),
                ("¿Se analizó a cada persona en el grupo que le tocó?", "Was each person analysed in the group they were allocated to?", false),
                ("Si no, ¿es poco probable que eso cambiara el resultado?", "If not, is it unlikely to have changed the result?", true),
            ]),
            d("Datos que faltan del resultado", "Missing outcome data", "Cuántas personas se perdieron, por qué, y si pudo cambiar el resultado.", "How many people were lost, why, and whether it could change the result.", "dropout attrition lost to follow-up missing data abandono pérdidas", &[
                ("¿Hay datos del resultado de casi todas las personas?", "Are outcome data available for nearly everyone?", false),
                ("Si faltan, ¿algún análisis muestra que el resultado se mantiene?", "If some are missing, does any analysis show that the result holds?", false),
                ("Si no lo muestra, ¿se puede descartar que falten por algo que tenga que ver con el propio resultado?", "If not, can it be ruled out that they are missing for a reason related to the outcome itself?", false),
                ("Y si no se puede descartar, ¿es poco probable?", "And if it cannot be ruled out, is it unlikely?", true),
            ]),
            d("Medición del resultado", "Measurement of the outcome", "Si se midió igual en los grupos y si quien medía sabía el grupo.", "Whether it was measured the same way in every group and whether assessors knew the group.", "outcome assessment blinded assessors self-report questionnaire medición evaluadores", &[
                ("¿La forma de medir el resultado es adecuada?", "Is the way the outcome was measured appropriate?", true),
                ("¿Se midió igual, y en los mismos momentos, en todos los grupos?", "Was it measured the same way, at the same times, in every group?", true),
                ("¿Quien medía no sabía el grupo? En un cuestionario que contesta la propia persona, quien mide es ella.", "Was the assessor unaware of the group? In a self-report questionnaire, the assessor is the participant.", false),
                ("Si lo sabía, ¿la medida era de las que no cambian por eso (una analítica, una fecha de un registro)?", "If they knew, was the measurement one that knowing cannot change (a blood test, a date in a register)?", false),
                ("Y si podía cambiar, ¿es poco probable que cambiara?", "And if it could change, is it unlikely that it did?", true),
            ]),
            d("Selección del resultado publicado", "Selection of the reported result", "Si lo publicado es lo que estaba previsto en el registro o el protocolo.", "Whether what is reported is what the registration or protocol planned.", "trial registration protocol prespecified analysis plan registro protocolo", &[
                ("¿El análisis coincide con un plan fijado antes de ver los datos?", "Does the analysis match a plan set before seeing the data?", false),
                ("¿El resultado no parece elegido entre varias escalas, medidas o momentos?", "Does the result not look chosen among several scales, measures or time points?", true),
                ("¿Ni entre varios análisis de los mismos datos?", "Nor among several analyses of the same data?", true),
            ]),
        ],
    },
    Instrumento {
        id: "robins-i",
        nombre: "ROBINS-I",
        nombre_en: "ROBINS-I",
        para: "Intervenciones sin asignación al azar",
        para_en: "Non-randomised studies of interventions",
        enlace: "https://www.riskofbias.info",
        juicios: &["bajo", "moderado", "serio", "critico", "sin_info"],
        medio: "moderado",
        malo: "serio",
        aplica: &[],
        dominios: &[
            Dominio {
                // sin asignación al azar siempre puede quedar algo sin medir: lo mejor que se propone es «moderado»
                mejor: "moderado",
                ..d("Confusión", "Confounding", "Si los grupos ya eran distintos en algo que influye en el resultado, y si se tuvo en cuenta. Sin reparto al azar, «bajo» es muy raro aquí.", "Whether groups already differed in something that affects the outcome, and whether it was accounted for. Without random allocation, “low” is very rare here.", "confounding adjusted for covariates propensity confusión ajustado covariables", &[
                    ("¿Se dice en qué cosas importantes para el resultado se diferenciaban los grupos?", "Does it state how the groups differed in things that matter for the outcome?", false),
                    ("¿Se tuvieron en cuenta con un método adecuado (ajuste, emparejamiento, ponderación)?", "Were they accounted for with a suitable method (adjustment, matching, weighting)?", true),
                    ("¿Esas cosas se midieron bien?", "Were those things measured well?", false),
                    ("¿Se evitó ajustar por algo que la propia intervención pudo cambiar?", "Did it avoid adjusting for something the intervention itself could change?", false),
                ])
            },
            d("Selección de participantes", "Selection of participants", "Si quedar en el estudio dependió de algo posterior al inicio de la intervención.", "Whether being in the study depended on something after the intervention started.", "participants selection eligibility recruitment participantes selección criterios", &[
                ("¿Entrar en el estudio no dependió de algo ocurrido después de empezar la intervención?", "Was entry into the study independent of anything after the intervention began?", true),
                ("¿El seguimiento empieza a la vez que la intervención en casi todas las personas?", "Do follow-up and intervention start together for nearly everyone?", false),
                ("Si no, ¿se corrigió en el análisis?", "If not, was it corrected in the analysis?", false),
            ]),
            d("Clasificación de las intervenciones", "Classification of interventions", "Si está claro quién recibió qué, y se anotó antes de saber el resultado.", "Whether it is clear who received what, recorded before the outcome was known.", "intervention group definition exposure grupo intervención definición", &[
                ("¿Está claro qué es cada intervención y quién la recibió?", "Is it clear what each intervention is and who received it?", true),
                ("¿Se anotó al empezar, en vez de reconstruirlo después?", "Was it recorded at the start rather than reconstructed later?", false),
                ("¿Se clasificó a las personas sin que influyera su resultado?", "Were people classified without their outcome having an influence?", true),
            ]),
            d("Desviaciones de la intervención prevista", "Deviations from intended interventions", "Si hubo otros cuidados o cambios de grupo que pudieran influir.", "Whether co-interventions or group changes could have an influence.", "adherence co-intervention deviations adherencia", &[
                ("¿Los cambios respecto a lo previsto fueron los habituales en la práctica?", "Were changes from the plan those expected in usual practice?", false),
                ("¿Los demás cuidados fueron parecidos en los grupos?", "Was other care similar across groups?", false),
                ("¿Casi todas las personas siguieron lo que les tocaba?", "Did nearly everyone follow what they were meant to?", false),
            ]),
            d("Datos que faltan", "Missing data", "Cuánta gente o cuántos datos faltan, y si faltan por igual en los grupos.", "How many people or data are missing, and whether equally across groups.", "missing data attrition lost datos perdidos abandono", &[
                ("¿Hay datos de casi todas las personas?", "Are data available for nearly everyone?", false),
                ("¿Faltan en proporción y por motivos parecidos en los grupos?", "Are they missing in similar proportions and for similar reasons across groups?", true),
                ("Si faltan, ¿el resultado se mantiene con otros supuestos?", "If some are missing, does the result hold under other assumptions?", false),
            ]),
            d("Medición del resultado", "Measurement of outcomes", "Si se midió igual en los grupos y sin saber a cuál pertenecía cada persona.", "Whether it was measured the same way in every group, without knowing the group.", "outcome measurement questionnaire assessment medición escala", &[
                ("¿Quien medía no sabía qué recibió cada persona, o no podía influir en la medida?", "Was the assessor unaware of what each person received, or unable to influence the measurement?", false),
                ("¿Se midió de la misma forma en los grupos?", "Was it measured the same way in every group?", true),
                ("¿Los errores al medir pueden ser iguales en todos los grupos?", "Are measurement errors likely to be the same in every group?", true),
            ]),
            d("Selección del resultado publicado", "Selection of the reported result", "Si se eligió qué publicar entre varias medidas, análisis o subgrupos.", "Whether the report was chosen among several measures, analyses or subgroups.", "registration protocol multiple analyses subgroups registro protocolo", &[
                ("¿El resultado no parece elegido entre varias medidas?", "Does the result not look chosen among several measures?", true),
                ("¿Ni entre varios análisis de los mismos datos?", "Nor among several analyses of the same data?", true),
                ("¿Ni entre varios subgrupos?", "Nor among several subgroups?", true),
            ]),
        ],
    },
    Instrumento {
        id: "quadas-2",
        nombre: "QUADAS-2",
        nombre_en: "QUADAS-2",
        para: "Exactitud de pruebas diagnósticas",
        para_en: "Diagnostic accuracy studies",
        enlace: "https://www.bristol.ac.uk/population-health-sciences/projects/quadas/quadas-2/",
        juicios: &["bajo", "alto", "incierto"],
        medio: "incierto",
        malo: "alto",
        aplica: &[
            ("Si las personas del estudio, el lugar y su situación se parecen a los de tu pregunta. «Alto» es que se parecen poco.", "Whether the people, the setting and their situation resemble those in your question. “High” means they differ a lot."),
            ("Si la prueba, cómo se aplicó y cómo se interpretó se parecen a lo que tú preguntas.", "Whether the test, how it was given and how it was read resemble what you are asking."),
            ("Si lo que la referencia llama «tener el problema» es lo mismo que en tu pregunta.", "Whether what the reference counts as having the condition is the same as in your question."),
        ],
        dominios: &[
            d("Selección de pacientes", "Patient selection", "Si se incluyó a todas las personas seguidas o al azar, sin excluir los casos difíciles.", "Whether people were enrolled consecutively or at random, without leaving out difficult cases.", "consecutive patients enrolled inclusion participantes", &[
                ("¿Se incluyó a las personas seguidas o al azar?", "Were people enrolled consecutively or at random?", true),
                ("¿Se evitó comparar a gente que ya se sabía enferma con gente sana?", "Did it avoid comparing people already known to be ill with healthy people?", true),
                ("¿Se evitó dejar fuera los casos difíciles?", "Did it avoid leaving out difficult cases?", true),
            ]),
            d("Prueba en estudio", "Index test", "Si se interpretó sin saber el resultado de la de referencia y con un punto de corte fijado antes.", "Whether it was interpreted without knowing the reference result and with a preset cut-off.", "cut-off threshold index test punto de corte sensibilidad", &[
                ("¿Se interpretó sin saber el resultado de la referencia?", "Was it read without knowing the reference result?", true),
                ("¿El punto de corte estaba fijado de antemano?", "Was the cut-off set in advance?", true),
            ]),
            d("Prueba de referencia", "Reference standard", "Si la referencia acierta y se interpretó sin saber la otra.", "Whether the reference is accurate and was interpreted without knowing the other.", "reference standard gold standard diagnostic interview criterio", &[
                ("¿La referencia distingue bien quién tiene el problema?", "Does the reference tell well who has the condition?", true),
                ("¿Se interpretó sin saber el resultado de la prueba en estudio?", "Was it read without knowing the result of the test under study?", true),
            ]),
            d("Flujo y tiempos", "Flow and timing", "Si pasó poco tiempo entre las dos y todas las personas hicieron ambas.", "Whether little time passed between the two and everyone took both.", "interval between tests excluded analysis intervalo", &[
                ("¿Pasó poco tiempo entre las dos pruebas?", "Was there little time between the two tests?", true),
                ("¿A todas las personas se les hizo la misma referencia?", "Did everyone get the same reference test?", true),
                ("¿Están todas en el análisis?", "Is everyone in the analysis?", true),
            ]),
        ],
    },
    Instrumento {
        id: "quips",
        nombre: "QUIPS",
        nombre_en: "QUIPS",
        para: "Cohortes y estudios longitudinales: si algo predice un resultado",
        para_en: "Cohort and longitudinal studies: whether something predicts an outcome",
        enlace: "https://doi.org/10.7326/0003-4819-158-4-201302190-00009",
        juicios: &["bajo", "moderado", "alto"],
        medio: "moderado",
        malo: "alto",
        aplica: &[],
        dominios: &[
            d("Participación en el estudio", "Study participation", "Si quienes empezaron se parecen a la población de la que se quiere hablar.", "Whether those who started resemble the population of interest.", "cohort recruitment participants eligibility baseline cohorte participantes criterios", &[
                ("¿Se dice de qué población salen, cómo se llegó a la gente y cuándo?", "Does it state the source population, how people were reached and when?", false),
                ("¿Aceptó participar una parte suficiente de quienes podían?", "Did an adequate share of those eligible agree to take part?", false),
                ("¿Quienes participaron se parecen a esa población en lo importante?", "Do participants resemble that population in what matters?", true),
            ]),
            d("Pérdidas en el seguimiento", "Study attrition", "Cuántas personas se perdieron y si eran distintas de las que siguieron.", "How many people were lost and whether they differed from those who stayed.", "attrition lost to follow-up dropout missing pérdidas seguimiento abandono", &[
                ("¿Siguió hasta el final una parte suficiente de la gente?", "Did an adequate share of people stay until the end?", false),
                ("¿Se dice por qué se fueron los demás y en qué eran distintos?", "Does it say why the rest left and how they differed?", false),
                ("¿Es poco probable que esas pérdidas cambien la relación que se estudia?", "Is it unlikely that those losses change the relation under study?", true),
            ]),
            d("Medición de lo que predice", "Prognostic factor measurement", "Si aquello que se supone que predice se midió bien y a todas las personas por igual.", "Whether the supposed predictor was measured well, and the same way for everyone.", "predictor exposure measurement scale reliability baseline medición escala fiabilidad", &[
                ("¿Está bien definido y se midió con algo válido y fiable?", "Is it well defined and measured with something valid and reliable?", true),
                ("¿Se midió igual a todas las personas?", "Was it measured the same way for everyone?", true),
                ("Si se partió en grupos, ¿los puntos de corte se fijaron sin mirar el resultado?", "If it was split into groups, were the cut-offs set without looking at the outcome?", false),
            ]),
            d("Medición del resultado", "Outcome measurement", "Si el resultado se midió bien y sin que influyera lo que predice.", "Whether the outcome was measured well, without the predictor having an influence.", "outcome assessment diagnosis death registry follow-up resultado diagnóstico registro", &[
                ("¿Está bien definido y se midió con algo válido y fiable?", "Is it well defined and measured with something valid and reliable?", true),
                ("¿Se midió igual, y con el mismo plazo, a todas las personas?", "Was it measured the same way, over the same period, for everyone?", true),
                ("¿Se comprobó que no lo tenían ya al empezar?", "Was it checked that they did not already have it at the start?", false),
            ]),
            d("Confusión", "Study confounding", "Si se tuvo en cuenta lo que puede influir a la vez en lo que predice y en el resultado.", "Whether what may affect both the predictor and the outcome was accounted for.", "adjusted covariates confounders model age sex baseline health ajustado covariables", &[
                ("¿Se midieron las cosas importantes que podían explicar la relación?", "Were the important things that could explain the relation measured?", true),
                ("¿Se midieron bien?", "Were they measured well?", false),
                ("¿Se tuvieron en cuenta en el análisis?", "Were they accounted for in the analysis?", true),
            ]),
            d("Análisis e informe", "Statistical analysis and reporting", "Si el análisis encaja con los datos y no se cuenta solo lo que salió bien.", "Whether the analysis suits the data and the report is not limited to what came out well.", "Cox regression model proportional hazards statistical analysis regresión modelo análisis", &[
                ("¿El modelo encaja con el diseño y los datos, y se explica cómo se construyó?", "Does the model suit the design and the data, and is it explained how it was built?", true),
                ("¿Se dan los resultados completos, también los que no fueron significativos?", "Are full results given, including those that were not significant?", true),
                ("¿Hay suficientes casos para las variables que lleva el modelo?", "Are there enough cases for the variables in the model?", false),
            ]),
        ],
    },
    Instrumento {
        id: "transversal",
        nombre: "Encuestas y estudios transversales",
        nombre_en: "Surveys and cross-sectional studies",
        para: "Preguntas generales de RAGIS; no es un instrumento validado",
        para_en: "General questions by RAGIS; not a validated tool",
        enlace: "",
        juicios: &["bajo", "dudas", "alto", "sin_info"],
        medio: "dudas",
        malo: "alto",
        aplica: &[],
        dominios: &[
            d("Muestra", "Sample", "Si quienes participaron se parecen a la población de la que se habla.", "Whether participants resemble the population being discussed.", "sampling recruitment convenience sample muestreo reclutamiento", &[
                ("¿Se dice de qué población se habla y cómo se llegó a la gente?", "Does it say which population is meant and how people were reached?", false),
                ("¿La muestra se eligió de forma que pueda parecerse a esa población?", "Was the sample chosen so that it may resemble that population?", true),
            ]),
            d("Tamaño", "Sample size", "Si se justificó cuánta gente hacía falta.", "Whether the number of people needed was justified.", "sample size power analysis tamaño muestral", &[
                ("¿Se calculó o se justificó cuánta gente hacía falta?", "Was the number of people needed calculated or justified?", false),
                ("¿Se llegó a esa cantidad?", "Was that number reached?", false),
            ]),
            d("Quienes no respondieron", "Non-respondents", "Cuántas personas no respondieron y si eran distintas.", "How many people did not respond and whether they differed.", "response rate non-response tasa de respuesta", &[
                ("¿Se dice cuántas personas no respondieron?", "Does it say how many people did not respond?", false),
                ("¿Es poco probable que quienes no respondieron fueran distintas en lo que se mide?", "Is it unlikely that those who did not respond differ in what is measured?", true),
            ]),
            d("Medición", "Measurement", "Si las escalas están validadas para esa población y ese idioma.", "Whether scales are validated for that population and language.", "reliability validity Cronbach validated scale fiabilidad validez", &[
                ("¿Las escalas están validadas en ese idioma y con gente parecida?", "Are the scales validated in that language and with similar people?", true),
                ("¿Se da su fiabilidad en este estudio, y es suficiente?", "Is their reliability in this study given, and is it sufficient?", false),
            ]),
            d("Confusión", "Confounding", "Si se tuvo en cuenta lo que podía explicar la relación.", "Whether what could explain the relation was accounted for.", "adjusted covariates control variables ajustado", &[
                ("¿Se midió lo que podía explicar la relación por otro lado?", "Was anything measured that could explain the relation otherwise?", false),
                ("¿Se tuvo en cuenta en el análisis?", "Was it accounted for in the analysis?", true),
            ]),
            d("Análisis", "Analysis", "Si el análisis encaja con los datos y se dan las cifras completas.", "Whether the analysis fits the data and full figures are given.", "statistical analysis assumptions análisis estadístico", &[
                ("¿El análisis encaja con el tipo de datos y sus supuestos?", "Does the analysis suit the kind of data and its assumptions?", true),
                ("¿Se dan los tamaños del efecto con su intervalo, y todos los resultados que se anunciaron?", "Are effect sizes given with their interval, and all the results announced?", false),
                ("¿Se evita decir que una cosa causa la otra?", "Does it avoid saying that one thing causes the other?", false),
            ]),
        ],
    },
    Instrumento {
        id: "cualitativo",
        nombre: "Estudios cualitativos",
        nombre_en: "Qualitative studies",
        para: "Preguntas generales de RAGIS; no es un instrumento validado",
        para_en: "General questions by RAGIS; not a validated tool",
        enlace: "",
        juicios: &["bajo", "dudas", "alto", "sin_info"],
        medio: "dudas",
        malo: "alto",
        aplica: &[],
        dominios: &[
            d("Pregunta y método", "Question and method", "Si el método elegido sirve para lo que se quiere entender.", "Whether the chosen method suits what is to be understood.", "qualitative design phenomenological grounded theory diseño cualitativo", &[
                ("¿Está claro qué se quiere entender?", "Is it clear what is to be understood?", false),
                ("¿El método elegido sirve para eso, y se explica por qué?", "Does the chosen method suit that, with the reason explained?", true),
            ]),
            d("Quiénes participan", "Participants", "Cómo se eligió a las personas y si se explica por qué.", "How people were chosen and whether the reason is explained.", "purposive sampling participants saturation muestreo intencional saturación", &[
                ("¿Se explica por qué se eligió a esas personas?", "Does it explain why those people were chosen?", false),
                ("¿Son las que pueden hablar de lo que se quiere entender?", "Are they the ones who can speak about what is to be understood?", true),
                ("¿Se dice por qué se dejó de buscar gente?", "Does it say why recruitment stopped?", false),
            ]),
            d("Recogida de datos", "Data collection", "Si se cuenta cómo fueron las entrevistas o los grupos, y cuánto duraron.", "Whether interviews or groups are described, and how long they lasted.", "interviews focus group recorded transcribed entrevistas grabadas", &[
                ("¿Se cuenta cómo se recogieron los datos y con qué guion?", "Does it describe how data were collected and with which guide?", false),
                ("¿Se grabaron o se anotaron de forma fiel?", "Were they recorded or noted down faithfully?", false),
            ]),
            d("Análisis", "Analysis", "Si se explica cómo se llegó a los temas y cuántas personas codificaron.", "Whether it explains how themes were reached and how many people coded.", "thematic analysis coding themes codificación categorías", &[
                ("¿Se explica cómo se llegó de los datos a los temas?", "Does it explain how themes were reached from the data?", true),
                ("¿Las citas de las personas sostienen cada tema?", "Do participants' quotes support each theme?", false),
                ("¿Se contrastó el análisis (otra persona, los participantes, los casos que no encajan)?", "Was the analysis checked (another person, participants, cases that do not fit)?", false),
            ]),
            d("Quien investiga", "Researcher", "Si se dice qué relación tenía con las personas y cómo pudo influir.", "Whether the relation with participants and its influence are stated.", "reflexivity researcher role reflexividad investigador", &[
                ("¿Se dice quién investiga y qué relación tenía con las personas?", "Does it say who the researcher is and their relation with participants?", false),
                ("¿Se piensa en cómo pudo influir?", "Is their possible influence considered?", false),
            ]),
            d("Ética", "Ethics", "Si hubo consentimiento y aprobación de un comité.", "Whether there was consent and committee approval.", "ethics committee informed consent comité de ética consentimiento", &[
                ("¿Las personas dieron su consentimiento?", "Did people give their consent?", true),
                ("¿Lo aprobó un comité de ética, o se explica por qué no hacía falta?", "Did an ethics committee approve it, or is the reason for not needing it explained?", false),
            ]),
        ],
    },
];

pub fn instrumento(id: &str) -> Option<&'static Instrumento> {
    INSTRUMENTOS.iter().find(|i| i.id == id)
}

/// RoB 2 y ROBINS-I no juzgan un estudio, sino un resultado suyo: el mismo ensayo puede medir bien una cosa y mal otra.
pub fn por_resultado(ins: &Instrumento) -> bool {
    matches!(ins.id, "rob2" | "robins-i")
}

/// El juicio que sale de contestar a las preguntas de un dominio: en RoB 2, el de su algoritmo; en los demás, una regla sencilla
/// de RAGIS, que no lo tienen o no se resume así. Orienta, y decide la persona. Ninguno mientras falte alguna respuesta necesaria.
pub fn propuesta(ins: &Instrumento, dominio: usize, respuestas: &[String]) -> Option<&'static str> {
    let d = ins.dominios.get(dominio)?;
    if ins.id == "rob2" {
        return super::rob2::juicio(dominio, respuestas);
    }
    if respuestas.len() != d.preguntas.len() || respuestas.iter().any(|r| !RESPUESTAS.iter().any(|x| x.0 == r)) {
        return None;
    }
    let mala = |r: &str| r == "no" || r == "prob_no";
    let buena = |r: &str| ["si", "prob_si", "no_aplica"].contains(&r);
    Some(if d.preguntas.iter().zip(respuestas).any(|(p, r)| p.2 && mala(r)) {
        ins.malo
    } else if respuestas.iter().all(|r| buena(r)) {
        d.mejor
    } else if respuestas.iter().all(|r| r == "sin_info") && ins.juicios.contains(&"sin_info") {
        "sin_info"
    } else {
        ins.medio
    })
}

#[cfg(test)]
mod pruebas {
    use super::*;

    #[test]
    fn cada_instrumento_con_su_escala() {
        assert_eq!(instrumento("robins-i").unwrap().juicios, ["bajo", "moderado", "serio", "critico", "sin_info"]);
        assert_eq!(instrumento("quadas-2").unwrap().aplica.len(), 3);
        for i in &INSTRUMENTOS {
            for x in i.juicios.iter().chain([&i.medio, &i.malo]).chain(i.dominios.iter().map(|d| &d.mejor)) {
                assert!(JUICIOS.iter().any(|j| j.0 == *x) && i.juicios.contains(x), "{} {x}", i.id);
            }
            assert!(i.dominios.iter().all(|d| d.preguntas.len() >= 2), "{}", i.id);
        }
    }

    #[test]
    fn lo_que_se_propone() {
        let r = |v: &[&str]| v.iter().map(|x| x.to_string()).collect::<Vec<_>>();
        let rob = instrumento("rob2").unwrap();
        assert_eq!(propuesta(rob, 0, &r(&["si", "prob_si", "si"])), Some("bajo"));
        assert_eq!(propuesta(rob, 0, &r(&["si", "sin_info", "si"])), Some("dudas"));
        assert_eq!(propuesta(rob, 0, &r(&["si", "prob_no", "si"])), Some("alto"));
        assert_eq!(propuesta(rob, 0, &r(&["no", "si", "si"])), Some("dudas"), "no pesa tanto por sí solo");
        assert_eq!(propuesta(rob, 0, &r(&["si", "si"])), None, "falta una");
        assert_eq!(propuesta(rob, 0, &r(&["si", "si", "quizá"])), None);
        // en cuanto está decidido no hacen falta las demás, y en blanco no se adivina
        assert_eq!(propuesta(rob, 0, &r(&["", "no", ""])), Some("alto"));
        assert_eq!(propuesta(rob, 1, &r(&["si", "", "", "", "si", ""])), Some("bajo"));
        assert_eq!(propuesta(rob, 1, &r(&["no", "", "", "", "si", ""])), None);
        let robins = instrumento("robins-i").unwrap();
        assert_eq!(propuesta(robins, 0, &r(&["si", "si", "si", "si"])), Some("moderado"), "sin reparto al azar no se propone «bajo» en confusión");
        assert_eq!(propuesta(robins, 0, &r(&["si", "no", "si", "si"])), Some("serio"));
        assert_eq!(propuesta(robins, 4, &r(&["sin_info"; 3])), Some("sin_info"));
        assert_eq!(propuesta(instrumento("quadas-2").unwrap(), 1, &r(&["si", "sin_info"])), Some("incierto"));
        assert_eq!(propuesta(rob, 9, &[]), None);
    }
}
