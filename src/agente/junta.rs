//! La respuesta entera de una pregunta repartida: las frases de cada parte, con una sola lista de fuentes y sin repetir.
use super::vueltas::Leida;
use crate::busqueda::Encontrado;
use crate::juez::Veredicto;
use crate::preguntar::{self, Frase};
use crate::texto;
use regex::Regex;
use std::collections::{BTreeSet, HashMap, HashSet};
use std::sync::OnceLock;

/// Pasajes que se enseñan cuando ninguna parte se contestó, para que se vea qué se leyó.
const LEIDOS: usize = 8;

#[derive(Default)]
pub struct Junta {
    pub fuentes: Vec<Encontrado>,
    pub frases: Vec<Frase>,
    pub aviso: Option<String>,
    pub parecido: Option<f32>,
    /// Lo que se leyó de las partes que se quedaron sin contestar.
    leidos: Vec<Encontrado>,
}

/// ¿Dice algo, aunque esté sin confirmar?
pub fn afirma_algo(v: &[Frase]) -> bool {
    v.iter().any(|f| !f.quitada && f.estado != "aviso")
}

impl Junta {
    /// Lo que afirma, sin las frases que dicen que algo no está (de eso se ocupa el plan) ni las que repiten lo ya dicho. Avisar
    /// de lo que se daba por hecho sí queda. Si no se contestó del todo, lo que no se pudo confirmar se quita: sería dar un dato
    /// de lo mismo que se dice que falta. Si no se llegó a comprobar, se queda y se ve que está sin comprobar.
    pub fn anadir(&mut self, mut l: Leida, completa: bool) {
        let dudosa = |f: &Frase| f.estado != Veredicto::Respalda.id() && f.estado != "aviso" && !preguntar::segunda::es_premisa(&f.texto);
        for f in l.frases.iter_mut().filter(|f| !completa && l.comprobada && dudosa(f)) {
            f.quitada = true;
        }
        let afirma = |f: &Frase| preguntar::segunda::es_premisa(&f.texto) || preguntar::consigo::es(&f.texto) || preguntar::del_total::es(&f.texto) || (f.estado != "aviso" && f.falta.is_empty() && !preguntar::resto::dice_que_falta(&f.texto));
        let mut usa: Vec<Frase> = l.frases.into_iter().filter(|f| f.quitada || (afirma(f) && !self.frases.iter().any(|g| !g.quitada && lo_mismo(&g.texto, &f.texto)))).collect();
        if let Some(u) = usa.last_mut() {
            u.corte = true;
        }
        let mut numero: HashMap<usize, usize> = HashMap::new();
        // primero las que se citan: son las que se van a abrir
        for (i, e) in l.ctx.fuentes.into_iter().enumerate() {
            let viejo = i + 1;
            let suyo = match self.fuentes.iter().position(|x| x.pasaje.id == e.pasaje.id) {
                Some(j) => j + 1,
                None if usa.iter().any(|f| f.citas.contains(&viejo)) => {
                    self.fuentes.push(e);
                    self.fuentes.len()
                }
                None => continue,
            };
            numero.insert(viejo, suyo);
        }
        for mut f in usa {
            renumerar(&mut f, &numero);
            self.frases.push(f);
        }
        self.avisar(l.ctx.aviso, l.ctx.parecido);
    }

    /// Lo que se leyó para una parte que se quedó sin nada que decir.
    pub fn sin_nada(&mut self, l: Leida) {
        self.leidos.extend(l.ctx.fuentes);
        self.avisar(l.ctx.aviso, l.ctx.parecido);
    }

    fn avisar(&mut self, aviso: Option<String>, parecido: Option<f32>) {
        for a in aviso.iter().flat_map(|a| a.split(" · ")) {
            match &mut self.aviso {
                Some(x) if x.contains(a) => {}
                Some(x) => x.push_str(&format!(" · {a}")),
                None => self.aviso = Some(a.into()),
            }
        }
        self.parecido = self.parecido.into_iter().chain(parecido).reduce(f32::max);
    }

    /// Una parte sin contestar: si se terminó de buscar, no está en lo que se leyó; si no, no se sabe. `elegidos`: solo se miró
    /// en los documentos que eligió la persona.
    pub fn falta(&mut self, idioma: &str, parte: &str, buscada: bool, elegidos: bool) {
        let dice = match (idioma, buscada, elegidos) {
            ("en", true, false) => "The passages read from your library do not answer this part",
            ("en", true, true) => "The passages read from the chosen documents do not answer this part",
            ("en", false, _) => "This part could not be finished",
            ("pt", true, false) => "Os trechos lidos da sua biblioteca não respondem a esta parte",
            ("pt", true, true) => "Os trechos lidos dos documentos escolhidos não respondem a esta parte",
            ("pt", false, _) => "Não foi possível terminar de buscar esta parte",
            (_, true, false) => "Los pasajes leídos de tu biblioteca no responden esta parte",
            (_, true, true) => "Los pasajes leídos de los documentos elegidos no responden esta parte",
            (_, false, _) => "No se pudo terminar de buscar esta parte",
        };
        let (abre, cierra) = if idioma == "en" { ('“', '”') } else { ('«', '»') };
        let texto = format!("{dice}: {abre}{}{cierra}", parte.trim());
        self.frases.push(Frase { texto, estado: "aviso".into(), corte: true, ..Default::default() });
    }

    /// Las fuentes de la respuesta. Si no se cita ninguna, las que se leyeron: que se vea en qué se miró.
    pub fn cerrar(&mut self) {
        if self.fuentes.is_empty() {
            let mut puestos = HashSet::new();
            self.fuentes = std::mem::take(&mut self.leidos).into_iter().filter(|e| puestos.insert(e.pasaje.id)).take(LEIDOS).collect();
        }
    }
}

/// ¿Está ya dicho todo lo que dice la nueva? Sus mismas palabras y cifras, y las mismas que le dan o le quitan el sentido:
/// «se asoció» y «no se asoció», o «en hombres» y «en mujeres», no son lo mismo aunque casi todo coincida.
fn lo_mismo(dicha: &str, nueva: &str) -> bool {
    static SENTIDO: OnceLock<Regex> = OnceLock::new();
    let re = SENTIDO.get_or_init(|| {
        Regex::new(r"\b(no|ni|sin|nunca|tampoco|ningun[oa]?|solo|mas|menos|mayor(es)?|menor(es)?|not|nor|without|never|neither|only|more|less|fewer|higher|lower|greater|nao|nem|sem|mais)\b").expect("patrón")
    });
    let (dicha, nueva) = (preguntar::sin_citas(dicha), preguntar::sin_citas(nueva));
    let palabras = |t: &str| texto::terminos(t).into_iter().map(|w| w.chars().take(6).collect::<String>()).collect::<BTreeSet<_>>();
    let cifras = |t: &str| t.split(|c: char| !c.is_ascii_digit()).filter(|n| !n.is_empty()).map(String::from).collect::<BTreeSet<_>>();
    let sentido = |t: &str| {
        let llano = texto::normalizar(t);
        let mut v: Vec<String> = re.find_iter(&llano).map(|m| m.as_str().to_string()).collect();
        v.sort();
        v
    };
    let b = palabras(&nueva);
    !b.is_empty() && b.is_subset(&palabras(&dicha)) && cifras(&nueva).is_subset(&cifras(&dicha)) && sentido(&nueva) == sentido(&dicha)
}

/// «[2, 5]» con los números de la lista entera.
fn renumerar(f: &mut Frase, numero: &HashMap<usize, usize>) {
    static RE: OnceLock<Regex> = OnceLock::new();
    let re = RE.get_or_init(|| Regex::new(r"\[(\d[\d,; ]*)\]").expect("patrón"));
    let nuevo = |n: usize| numero.get(&n).copied();
    f.texto = re
        .replace_all(&f.texto, |c: &regex::Captures| {
            c[1].split([',', ';', ' ']).filter_map(|x| x.trim().parse::<usize>().ok()).filter_map(nuevo).map(|n| format!("[{n}]")).collect::<String>()
        })
        .into_owned();
    f.citas = f.citas.iter().filter_map(|&n| nuevo(n)).collect();
    if let Some(a) = &mut f.apoyo {
        a.fuente = nuevo(a.fuente).unwrap_or(a.fuente);
    }
}

#[cfg(test)]
mod pruebas {
    use super::*;
    use crate::biblioteca::Pasaje;
    use crate::preguntar::{armar, Apoyo};

    fn leida(ids: &[i64], frases: Vec<Frase>) -> Leida {
        let fuentes = ids.iter().map(|&id| Encontrado { pasaje: Pasaje { id, doc_id: id, titulo: format!("Obra {id}"), ..Default::default() }, puntuacion: 0.0, por_palabras: None, por_significado: None, fragmento: String::new() }).collect();
        Leida { ctx: armar("¿Qué?", fuentes, None, None), frases, texto: String::new(), comprobada: true, terminada: true }
    }

    fn frase(t: &str, estado: &str) -> Frase {
        Frase { texto: t.into(), citas: vec![1], estado: estado.into(), ..Default::default() }
    }

    #[test]
    fn una_sola_lista_de_fuentes() {
        let f = |t: &str, citas: Vec<usize>| Frase { texto: t.into(), apoyo: Some(Apoyo { fuente: citas[0], texto: "x".into() }), citas, estado: "respalda".into(), ..Default::default() };
        let mut j = Junta::default();
        j.anadir(leida(&[10, 11, 12], vec![f("Uno [3].", vec![3])]), true);
        let resto = Frase { texto: "Los pasajes no mencionan más.".into(), estado: "aviso".into(), ..Default::default() };
        j.anadir(leida(&[12, 20, 21], vec![f("Dos [1][3], tres [3, 1].", vec![1, 3]), resto]), true);
        j.sin_nada(leida(&[40], vec![]));
        j.falta("es", "¿Qué dosis?", true, false);
        j.cerrar();
        assert_eq!(j.fuentes.iter().map(|e| e.pasaje.id).collect::<Vec<_>>(), vec![12, 21], "solo las que se citan, sin repetir");
        assert_eq!(j.frases[0].texto, "Uno [1].");
        assert_eq!((j.frases[1].texto.as_str(), j.frases[1].citas.clone(), j.frases[1].apoyo.as_ref().unwrap().fuente), ("Dos [1][2], tres [2][1].", vec![1, 2], 1));
        assert_eq!(preguntar::montar(&j.frases), "Uno [1].\n\nDos [1][2], tres [2][1].\n\nLos pasajes leídos de tu biblioteca no responden esta parte: «¿Qué dosis?»");
        // sin nada que citar, se enseña lo que se leyó
        let mut j = Junta::default();
        j.sin_nada(leida(&[40, 41], vec![]));
        j.sin_nada(leida(&[41, 42], vec![]));
        j.cerrar();
        assert_eq!(j.fuentes.iter().map(|e| e.pasaje.id).collect::<Vec<_>>(), vec![40, 41, 42]);
    }

    /// «El método fue la extracción principal» y, debajo, «tu biblioteca no responde qué método»: o una cosa o la otra.
    #[test]
    fn lo_dudoso_de_lo_que_falta_se_quita() {
        let v = || vec![frase("Se usaron JASP y Jamovi [1].", "respalda"), frase("El método fue la extracción principal [1].", "no_consta")];
        for (completa, frases) in [(true, 2), (false, 1)] {
            let mut j = Junta::default();
            j.anadir(leida(&[10], v()), completa);
            assert_eq!((j.frases.len(), j.frases.iter().filter(|f| !f.quitada).count()), (2, frases), "la quitada se sigue contando");
        }
        // sin comprobar no es dudoso: no se ha mirado
        let mut j = Junta::default();
        j.anadir(Leida { comprobada: false, ..leida(&[10], vec![frase("El método fue la extracción principal [1].", "sin_comprobar")]) }, false);
        assert!(!j.frases[0].quitada);
    }

    #[test]
    fn no_se_repite() {
        let a = "Se eliminó el ítem 15 por su correlación inferior a .20, y al eliminarlo el alfa de Cronbach pasó de .89 a .90 [1].";
        assert!(lo_mismo(a, "El alfa de Cronbach pasó de .89 a .90 al eliminar el ítem 15 [1][2]."));
        assert!(!lo_mismo(a, "El alfa de Cronbach pasó de .71 a .90 al eliminar el ítem 15 [1]."), "otra cifra");
        assert!(!lo_mismo(a, "El ítem 15 preguntaba por la preparación para la muerte [3]."), "otra cosa");
    }

    /// Lo que se diferencia en una palabra puede decir lo contrario, o decirlo de otras personas: no se borra.
    #[test]
    fn casi_igual_no_es_lo_mismo() {
        for (a, b) in [
            ("En hombres, el propósito en la vida se asoció con menor mortalidad por todas las causas [1].", "En mujeres, el propósito en la vida se asoció con menor mortalidad por todas las causas [2]."),
            ("El propósito en la vida se asoció con la mortalidad cardiovascular en la cohorte [1].", "El propósito en la vida no se asoció con la mortalidad cardiovascular en la cohorte [2]."),
            ("El propósito se asoció con mayor mortalidad en la cohorte [1].", "El propósito se asoció con menor mortalidad en la cohorte [2]."),
            ("Purpose was associated with lower mortality in the cohort [1].", "Purpose was not associated with lower mortality in the cohort [2]."),
        ] {
            assert!(!lo_mismo(a, b) && !lo_mismo(b, a), "{b}");
        }
    }
}
