//! La hoja de información y el consentimiento de un país, y el asentimiento de un menor, armados con lo que escribió la
//! persona. Lo que falta queda marcado entre corchetes: nada se inventa.
use super::{se_da, situaciones, valor, Campo, Plan, TEXTOS};
use crate::proyecto::Proyecto;
use crate::word::{literal, Bloque, Bloque::*};

/// Para quién es el documento.
#[derive(Clone, Copy, PartialEq)]
pub enum Quien {
    Participante,
    Representante,
}

/// El hueco de lo que falta por escribir.
pub fn hueco(nombre: &str, en: bool) -> String {
    format!("[{}: {nombre}]", if en { "to complete" } else { "completar" })
}

struct Hoja<'a> {
    plan: &'a Plan,
    en: bool,
}

impl Hoja<'_> {
    /// Lo escrito en un campo, o su hueco.
    fn v(&self, id: &str) -> String {
        let (clave, lista): (&str, &[Campo]) = match id.split_once('.') {
            Some((k, _)) => (k, &TEXTOS.hoja_pais),
            None => (id, &TEXTOS.hoja),
        };
        match valor(self.plan, "hoja", id) {
            "" => hueco(lista.iter().find(|c| c.id == clave).map(|c| c.nombre.en(self.en)).unwrap_or(id), self.en),
            x => literal(x),
        }
    }
    fn hay(&self, id: &str) -> bool {
        !valor(self.plan, "hoja", id).is_empty()
    }
    fn t<'b>(&self, es: &'b str, en: &'b str) -> &'b str {
        if self.en {
            en
        } else {
            es
        }
    }
}

/// Con punto al final, para poder seguir la frase.
fn punto(s: String) -> String {
    if s.ends_with(['.', ']', '?', '!']) {
        s
    } else {
        s + "."
    }
}

pub fn consentimiento(p: &Proyecto, plan: &Plan, pais: &str, quien: Quien, en: bool) -> Vec<Bloque> {
    let h = Hoja { plan, en };
    let s = situaciones(p, plan);
    let hay = |x: &str| s.contains(x);
    let titulo = if p.nombre.is_empty() { hueco(h.t("título de la investigación", "study title"), en) } else { literal(&p.nombre) };
    let mut v = vec![Titulo(1, h.t("Hoja de información", "Information sheet").into()), Parrafo(format!("**{titulo}**"))];
    if quien == Quien::Representante {
        v.push(Parrafo(h.t("Usted decide en nombre de una persona a su cargo. Donde esta hoja dice «usted», habla de esa persona. Además, se le preguntará a ella, con palabras que entienda, y se respetará si dice que no.", "You are deciding on behalf of a person in your care. Where this sheet says “you”, it means that person. They will also be asked, in words they understand, and a refusal will be respected.").into()));
    }
    let anonimo = p.datos == "anonimos";
    let datos = match p.datos.as_str() {
        "anonimos" => h.t("Sus respuestas son anónimas: no se guarda nada que permita saber quién es usted.", "Your answers are anonymous: nothing is stored that could reveal who you are.").to_string(),
        "identificables" => h.t("Sus datos son confidenciales, pero no anónimos: el equipo puede saber de quién son y no lo dirá ni lo publicará. Solo se comunicaría algo sin su permiso si una ley obligara a hacerlo.", "Your data are confidential but not anonymous: the team can know whose they are, and will neither disclose nor publish it. Something would be disclosed without your permission only if a law required it.").to_string(),
        _ => hueco(h.t("si los datos son anónimos o confidenciales (se declara en «Proyecto»)", "whether data are anonymous or confidential (declared in “Project”)"), en),
    };
    v.extend([
        Titulo(2, h.t("Lo más importante", "The key points").into()),
        Punto(h.t("Participar es voluntario. Puede decir que no, y puede dejarlo cuando quiera, sin explicaciones y sin consecuencias.", "Taking part is voluntary. You can say no, and you can stop at any time, without explanation and without consequences.").into()),
        Punto(format!("{} {}", punto(h.v("tareas")), format_args!("{} {}", h.t("Duración:", "Duration:"), punto(h.v("duracion"))))),
        Punto(punto(h.v("riesgos"))),
        Punto(datos.clone()),
    ]);
    let mut parte = |es: &str, ingles: &str, parrafos: Vec<String>| {
        v.push(Titulo(2, if en { ingles } else { es }.into()));
        v.extend(parrafos.into_iter().map(Parrafo));
    };
    parte("¿Quién hace esta investigación y para qué?", "Who is doing this research, and why?", vec![format!("{} ({}).", h.v("responsable"), h.v("institucion")), punto(h.v("objetivo"))]);
    parte("¿Por qué se le invita?", "Why are you invited?", vec![punto(h.v("invitacion"))]);
    let mut hara = vec![punto(h.v("tareas")), format!("{} {}", h.t("Duración:", "Duration:"), punto(h.v("duracion")))];
    if h.hay("temas") {
        hara.push(format!("{} {}", h.t("Se tocan estos temas delicados:", "These sensitive topics come up:"), punto(h.v("temas"))));
    }
    if hay("grabacion") {
        hara.push(punto(h.v("grabacion")));
    }
    if hay("intervencion") {
        hara.push(format!("{} {}", h.t("Si prefiere no participar, tiene estas opciones:", "If you prefer not to take part, you have these options:"), punto(h.v("alternativas"))));
    }
    parte("¿Qué tendrá que hacer?", "What will you have to do?", hara);
    parte("¿Qué molestias o riesgos hay?", "Are there any discomforts or risks?", vec![punto(h.v("riesgos")), h.t("Puede saltarse cualquier pregunta que no quiera contestar.", "You can skip any question you do not want to answer.").into()]);
    parte("¿Qué beneficios hay?", "Are there any benefits?", vec![punto(h.v("beneficios"))]);
    parte(
        "¿Se paga algo?",
        "Is there any payment?",
        vec![if hay("pago") { punto(h.v("gastos")) } else { h.t("No se paga por participar, y participar no le cuesta nada.", "There is no payment for taking part, and it costs you nothing.").into() }],
    );
    let mut d = vec![datos, format!("{} {} {} {}", h.t("Se guardan en:", "They are stored in:"), punto(h.v("donde")), h.t("Pueden verlos:", "They can be seen by:"), punto(h.v("quien"))), format!("{} {}", h.t("Tiempo que se guardan y cómo se eliminan:", "How long they are kept and how they are deleted:"), punto(h.v("plazo")))];
    for (cuando, campo, es, ingles) in [
        ("linea", "metadatos", "Datos técnicos:", "Technical data:"),
        ("fuera", "fuera", "Salen del país o van a un servicio externo:", "They leave the country or go to an external service:"),
        ("ia", "ia", "Los trata una inteligencia artificial:", "They are processed by artificial intelligence:"),
    ] {
        if hay(cuando) {
            d.push(format!("{} {}", h.t(es, ingles), punto(h.v(campo))));
        }
    }
    d.push(if h.hay("futuro") { format!("{} {}", h.t("Otros usos, solo si usted los acepta aparte:", "Other uses, only if you accept them separately:"), punto(h.v("futuro"))) } else { h.t("Se usarán solo para esta investigación. Los resultados se publican en conjunto, sin nombrar a nadie.", "They will be used only for this research. Results are published as a whole, without naming anyone.").into() });
    parte("¿Qué pasa con sus datos?", "What happens to your data?", d);
    let mut r = vec![h.t("Puede dejar de participar en cualquier momento.", "You can stop taking part at any time.").to_string() + " " + &punto(h.v("retiro"))];
    if !anonimo {
        r.push(format!("{} {}.", h.t("Puede pedir ver sus datos, corregirlos o que se eliminen, y retirar su permiso. Escriba a", "You can ask to see, correct or delete your data, and withdraw your permission. Write to"), h.v("contacto")));
        let quien = TEXTOS.autoridades.get(pais).map(|a| a.en(en).to_string()).unwrap_or_else(|| hueco(h.t("autoridad de protección de datos de este país", "data protection authority of this country"), en));
        r.push(format!("{} {quien}.", h.t("Si cree que no se respetan sus derechos, puede reclamar ante", "If you think your rights are not respected, you can complain to")));
    }
    parte("¿Puede cambiar de idea?", "Can you change your mind?", r);
    parte(
        "¿Y si algo le hace sentir mal?",
        "What if something makes you feel unwell?",
        vec![format!("{} {}", h.t("Puede pedir ayuda aquí:", "You can ask for help here:"), punto(h.v(&format!("ayuda.{pais}")))), format!("{} {}", h.t("Si sufre un daño por participar:", "If you are harmed by taking part:"), punto(h.v("danos")))],
    );
    parte("¿Cómo sabrá los resultados?", "How will you learn the results?", vec![punto(h.v("resultados"))]);
    parte("¿Quién la paga y quién la aprobó?", "Who pays for it and who approved it?", vec![format!("{} {}", h.t("Paga:", "Paid for by:"), punto(h.v("financia"))), format!("{} {}", h.t("La revisó este comité de ética, al que puede preguntar por sus derechos:", "It was reviewed by this ethics committee, which you can ask about your rights:"), punto(h.v(&format!("comite.{pais}"))))]);
    parte("¿A quién puede preguntar?", "Who can you ask?", vec![format!("{}: {}.", h.v("responsable"), h.v("contacto"))]);
    v.extend(firma(&h, &s, pais, quien));
    v
}

fn firma(h: &Hoja, s: &std::collections::BTreeSet<String>, pais: &str, quien: Quien) -> Vec<Bloque> {
    let en_linea = s.contains("linea");
    let mut v = vec![Salto, Titulo(1, h.t("Consentimiento", "Consent").into())];
    let casilla = |t: &str| Punto(format!("☐ {t}"));
    v.push(casilla(h.t("He leído la información, o me la leyeron, y la entendí.", "I have read the information, or it was read to me, and I understood it.")));
    v.push(casilla(h.t("Pude hacer preguntas y tuve tiempo para decidir.", "I was able to ask questions and had time to decide.")));
    v.push(casilla(h.t("Sé que puedo dejarlo cuando quiera, sin dar explicaciones.", "I know I can stop at any time, without explanation.")));
    v.push(casilla(match quien {
        Quien::Participante => h.t("Soy mayor de edad.", "I am of legal age."),
        Quien::Representante => h.t("Soy madre, padre, tutor o representante legal de la persona que participa.", "I am the parent, guardian or legal representative of the person taking part."),
    }));
    if s.contains("grabacion") {
        v.push(casilla(h.t("Acepto que se grabe como se explica en la hoja.", "I agree to being recorded as explained in the sheet.")));
    }
    if s.contains("fuera") || s.contains("ia") {
        v.push(casilla(h.t("Acepto que mis datos vayan al servicio o al país que dice la hoja.", "I agree to my data going to the service or country stated in the sheet.")));
    }
    if h.hay("futuro") {
        v.push(casilla(h.t("Opcional: acepto que mis datos se usen en los otros estudios que dice la hoja.", "Optional: I agree to my data being used in the other studies stated in the sheet.")));
    }
    if en_linea {
        v.push(Parrafo(format!("**{}**", h.t("☐ Acepto participar      ☐ No acepto", "☐ I agree to take part      ☐ I do not agree"))));
        v.push(Parrafo(h.t("Puede guardar o imprimir esta hoja antes de empezar.", "You can save or print this sheet before starting.").into()));
        return v;
    }
    let mut filas = vec![vec![String::new(), h.t("Nombre", "Name").into(), h.t("Firma", "Signature").into(), h.t("Fecha", "Date").into()]];
    let mut fila = |t: &str| filas.push(vec![t.into(), String::new(), String::new(), String::new()]);
    if quien == Quien::Representante {
        fila(h.t("Persona que participa", "Person taking part"));
        fila(h.t("Representante y parentesco", "Representative and relationship"));
    } else {
        fila(h.t("Participante", "Participant"));
    }
    fila(h.t("Quien investiga", "Researcher"));
    match pais {
        // Resolución 8430, art. 16
        "CO" => {
            fila(h.t("Testigo 1 y relación con la persona", "Witness 1 and relationship to the person"));
            fila(h.t("Testigo 2 y relación con la persona", "Witness 2 and relationship to the person"));
        }
        // Ley 20.120, art. 11
        "CL" => fila(h.t("Dirección del centro, que da fe", "Head of the centre, certifying")),
        _ => {}
    }
    v.push(Tabla(filas));
    v.push(Parrafo(h.t("Se firman dos ejemplares iguales. Uno es para usted.", "Two identical copies are signed. One is for you.").into()));
    v
}

/// Para menores, con palabras sencillas.
pub fn asentimiento(p: &Proyecto, plan: &Plan, en: bool) -> Vec<Bloque> {
    let h = Hoja { plan, en };
    let s = situaciones(p, plan);
    let mut v = vec![
        Titulo(1, h.t("¿Quieres participar?", "Would you like to take part?").into()),
        Parrafo(format!("{} {} ({}). {}", h.t("Hola. Esta investigación la hace", "Hello. This research is done by"), h.v("responsable"), h.v("institucion"), punto(h.v("objetivo")))),
        Titulo(2, h.t("Qué harías", "What you would do").into()),
        Parrafo(format!("{} {} {}", punto(h.v("tareas")), h.t("Se tarda:", "It takes:"), punto(h.v("duracion")))),
        Titulo(2, h.t("Tú decides", "You decide").into()),
        Parrafo(h.t("Aunque tu mamá, tu papá o quien te cuida haya dicho que sí, tú puedes decir que no. Nadie se va a enojar. Si empiezas y quieres parar, dilo y paramos.", "Even if your mum, your dad or whoever looks after you has said yes, you can say no. Nobody will be upset. If you start and want to stop, just say so and we will stop.").into()),
        Titulo(2, h.t("Si algo no te gusta", "If you don't like something").into()),
        Parrafo(format!("{} {}", punto(h.v("riesgos")), h.t("Puedes no contestar lo que no quieras y puedes contárselo a un adulto de confianza.", "You can skip anything you don't want to answer, and you can tell an adult you trust."))),
        Titulo(2, h.t("Lo que nos cuentes", "What you tell us").into()),
        Parrafo(match p.datos.as_str() {
            "anonimos" => h.t("No escribimos tu nombre: nadie sabrá qué contestaste.", "We don't write your name: nobody will know what you answered.").into(),
            _ => h.t("No le contaremos a nadie lo que digas. Solo lo haríamos si tú o alguien estuviera en peligro.", "We won't tell anyone what you say. We would only do so if you or someone else were in danger.").to_string(),
        }),
        Titulo(2, h.t("¿Tienes preguntas?", "Do you have questions?").into()),
        Parrafo(format!("{} {}: {}.", h.t("Pregunta lo que quieras, ahora o después, a", "Ask anything you like, now or later:"), h.v("responsable"), h.v("contacto"))),
    ];
    if s.contains("grabacion") {
        v.push(Parrafo(punto(h.v("grabacion"))));
    }
    v.push(Parrafo(format!("**{}**", h.t("☐ Sí, quiero participar      ☐ No quiero", "☐ Yes, I want to take part      ☐ I don't want to"))));
    if !s.contains("linea") {
        v.push(Tabla(vec![vec![h.t("Mi nombre", "My name").into(), h.t("Fecha", "Date").into()], vec![String::new(), String::new()]]));
    }
    v
}

/// Los países para los que se hace una hoja. Sin países declarados, una general.
pub fn paises(p: &Proyecto) -> Vec<String> {
    if p.paises.is_empty() {
        vec!["XX".into()]
    } else {
        p.paises.clone()
    }
}

/// Los campos de la hoja que siguen vacíos y hacen falta.
pub fn faltan(p: &Proyecto, plan: &Plan) -> Vec<String> {
    let s = situaciones(p, plan);
    let opcional = |x: &str| x == "temas" || x == "futuro";
    let mut v: Vec<String> = TEXTOS.hoja.iter().filter(|c| se_da(&c.si, &s) && !opcional(&c.id) && valor(plan, "hoja", &c.id).is_empty()).map(|c| c.id.clone()).collect();
    for x in paises(p).iter().filter(|x| x.as_str() != "XX") {
        v.extend(TEXTOS.hoja_pais.iter().map(|c| format!("{}.{x}", c.id)).filter(|k| valor(plan, "hoja", k).is_empty()));
    }
    v
}
