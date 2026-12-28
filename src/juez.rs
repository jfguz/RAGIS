//! El verificador: ¿dice de verdad el pasaje lo que afirma la frase? Tres pasos, de barato a caro:
//! 1) las cifras de la frase tienen que estar en el pasaje, enteras y con su unidad (17 no es 2017, ni 0,4 es 0,48);
//! 2) se localiza en el pasaje la frase que hay que mirar;
//! 3) el modelo que redacta, que ya está en memoria, da dos opiniones independientes: compara la afirmación con su
//!    pasaje (`respalda`, `contradice` o `no_consta`) y contesta si «¿es cierto que…?» con lo que dice el pasaje. Solo
//!    hay respaldo si coinciden: cada una, por su cuenta, deja pasar negaciones o papeles cambiados que la otra ve. Si
//!    la afirmación es causal, una tercera pregunta mira si el pasaje solo habla de asociación.
//!    Se mide con `rust-ragis eval --juez` (ver docs/VALIDACION.md).
use crate::ia::Ia;
use crate::texto;
pub use fuente::{obra, piezas, sueltos, Pieza};
use serde::{Deserialize, Serialize};
use std::collections::HashSet;
use std::sync::OnceLock;

pub mod cola;
pub mod conceptos;
mod confirmar;
mod fuente;
mod partes;
pub mod sentido;

#[derive(Serialize, Deserialize, Debug, Clone, Copy, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum Veredicto {
    Respalda,
    Contradice,
    NoConsta,
}

impl Veredicto {
    pub fn id(self) -> &'static str {
        match self {
            Veredicto::Respalda => "respalda",
            Veredicto::Contradice => "contradice",
            Veredicto::NoConsta => "no_consta",
        }
    }
}

#[derive(Serialize, Debug, Clone, PartialEq)]
pub struct Juicio {
    pub veredicto: Veredicto,
    pub motivo: String,
    /// Posición del pasaje (en la lista recibida) y la frase suya que hay que mirar.
    pub pasaje: usize,
    pub apoyo: String,
}

// ---------------------------------------------------------------- 1. cifras

#[derive(Debug, Clone, PartialEq)]
pub struct Cifra {
    pub escrita: String,
    /// Lecturas posibles: «1.240» puede ser mil doscientos cuarenta o uno coma veinticuatro.
    valores: Vec<f64>,
    porcentaje: bool,
}

impl Cifra {
    /// La lectura más probable: con separador de miles, el número grande.
    pub fn valor(&self) -> Option<f64> {
        self.valores.first().copied()
    }
    /// Mide algo: lleva decimales o es un porcentaje (no un año ni un número de tabla).
    pub fn es_medida(&self) -> bool {
        self.porcentaje || self.valores.iter().any(|x| x.fract() != 0.0)
    }
    /// ¿Pueden ser la misma, escritas de otra forma?
    pub fn igual(&self, otra: &Cifra) -> bool {
        self.valores.iter().any(|x| otra.valores.iter().any(|y| (x - y).abs() < 1e-9))
    }
}

/// Números escritos con letra que aparecen en los artículos («Thirty participants», «ocho sesiones»).
fn con_letra(p: &str) -> Option<f64> {
    Some(match p {
        "dos" | "two" => 2.0,
        "tres" | "three" => 3.0,
        "cuatro" | "four" => 4.0,
        "cinco" | "five" => 5.0,
        "seis" | "six" => 6.0,
        "siete" | "seven" => 7.0,
        "ocho" | "eight" => 8.0,
        "nueve" | "nine" => 9.0,
        "diez" | "ten" => 10.0,
        "once" | "eleven" => 11.0,
        "doce" | "twelve" => 12.0,
        "trece" | "thirteen" => 13.0,
        "catorce" | "fourteen" => 14.0,
        "quince" | "fifteen" => 15.0,
        "dieciseis" | "sixteen" => 16.0,
        "diecisiete" | "seventeen" => 17.0,
        "dieciocho" | "eighteen" => 18.0,
        "diecinueve" | "nineteen" => 19.0,
        "veinte" | "twenty" => 20.0,
        "treinta" | "thirty" => 30.0,
        "cuarenta" | "forty" => 40.0,
        "cincuenta" | "fifty" => 50.0,
        "sesenta" | "sixty" => 60.0,
        "setenta" | "seventy" => 70.0,
        "ochenta" | "eighty" => 80.0,
        "noventa" | "ninety" => 90.0,
        "cien" => 100.0,
        _ => return None,
    })
}

/// Hasta dónde llega un número con sus millares separados por espacios: «13 765», «1 234 567,8». Si no lo es, `hasta`.
fn con_espacios(cs: &[char], ini: usize, hasta: usize) -> usize {
    let cabeza = &cs[ini..hasta];
    if cabeza.len() > 3 || cabeza[0] == '0' || !cabeza.iter().all(char::is_ascii_digit) || (ini > 0 && (cs[ini - 1].is_alphanumeric() || matches!(cs[ini - 1], '.' | ',' | '-'))) {
        return hasta;
    }
    let digito = |i: usize| cs.get(i).is_some_and(|c| c.is_ascii_digit());
    let mut fin = hasta;
    while matches!(cs.get(fin), Some(' ' | '\u{a0}' | '\u{202f}' | '\u{2009}')) && (1..=3).all(|k| digito(fin + k)) && !digito(fin + 4) {
        fin += 4;
    }
    if fin > hasta && matches!(cs.get(fin), Some('.' | ',')) && digito(fin + 1) {
        fin += 1;
        while digito(fin) {
            fin += 1;
        }
    }
    // «13 765.4.2» o «13 765a» no son un número
    if cs.get(fin).is_some_and(|c| c.is_alphanumeric()) || (matches!(cs.get(fin), Some('.' | ',')) && digito(fin + 1)) { hasta } else { fin }
}

/// Todas las cifras de un texto, enteras: «0,45», «.45», «1,240», «23 %», «2020». `letras` incluye las escritas con letra.
pub fn cifras(t: &str, letras: bool) -> Vec<Cifra> {
    let cs: Vec<char> = t.chars().collect();
    let digito = |i: usize| cs.get(i).is_some_and(|c| c.is_ascii_digit());
    let mut v = vec![];
    let mut i = 0;
    while i < cs.len() {
        let punto_inicial = matches!(cs[i], '.' | ',') && digito(i + 1) && (i == 0 || !cs[i - 1].is_alphanumeric());
        if digito(i) || punto_inicial {
            let ini = i;
            i += 1;
            while digito(i) || (matches!(cs.get(i), Some('.' | ',')) && digito(i + 1)) {
                i += 1;
            }
            let fin = con_espacios(&cs, ini, i);
            if fin > i {
                // «13 765»: en español los millares se separan con un espacio. En un pasaje también pueden ser dos cifras seguidas
                // de una tabla: valen las dos lecturas
                let junta: String = cs[ini..fin].iter().filter(|c| !c.is_whitespace()).collect();
                let sueltas = if letras { cifras(&cs[ini..fin].iter().map(|c| if c.is_whitespace() { ';' } else { *c }).collect::<String>(), false) } else { vec![] };
                let mut una = cifras(&format!("{junta}{}", cs[fin..(fin + 14).min(cs.len())].iter().collect::<String>()), false).swap_remove(0);
                una.escrita = una.escrita.replacen(&junta, &cs[ini..fin].iter().collect::<String>(), 1);
                v.push(una);
                v.extend(sueltas);
                i = fin;
                continue;
            }
            let s: String = cs[ini..i].iter().collect();
            let resto: String = cs[i..(i + 14).min(cs.len())].iter().collect::<String>().to_lowercase();
            let r = resto.trim_start();
            let porcentaje = r.starts_with('%') || r.starts_with("por ciento") || r.starts_with("percent") || r.starts_with("per cent");
            let mut valores = vec![];
            let partes: Vec<&str> = s.split(['.', ',']).collect();
            // separador de miles: grupos de tres cifras, y el primero no empieza por cero
            if partes.len() > 1 && !partes[0].is_empty() && !partes[0].starts_with('0') && partes[0].len() <= 3 && partes[1..].iter().all(|p| p.len() == 3) {
                valores.extend(partes.concat().parse::<f64>());
            }
            if partes.len() <= 2 {
                valores.extend(s.replace(',', ".").parse::<f64>());
            } else if valores.is_empty() {
                // «1,234.56» o «1.234,56»
                let (entera, decimal) = partes.split_at(partes.len() - 1);
                valores.extend(format!("{}.{}", entera.concat(), decimal[0]).parse::<f64>());
            }
            v.push(Cifra { escrita: format!("{s}{}", if porcentaje { " %" } else { "" }), valores, porcentaje });
        } else if letras && cs[i].is_alphabetic() {
            let ini = i;
            while cs.get(i).is_some_and(|c| c.is_alphabetic()) {
                i += 1;
            }
            let p = texto::normalizar(&cs[ini..i].iter().collect::<String>());
            if let Some(x) = con_letra(&p) {
                let resto: String = cs[i..(i + 14).min(cs.len())].iter().collect::<String>().to_lowercase();
                let porcentaje = resto.trim_start().starts_with("por ciento") || resto.trim_start().starts_with("percent");
                v.push(Cifra { escrita: p, valores: vec![x], porcentaje });
            }
        } else {
            i += 1;
        }
    }
    v
}

/// Cifras de la afirmación que no están en los pasajes. No cuentan los años de las citas de autor («Li (2026)») ni las
/// cifras sueltas de un solo dígito (se escriben con letra o son numeración): esas las mira el juez. Sí cuentan si dicen cuántas personas:
/// «un total de 5 sujetos» era una cuenta del modelo.
pub fn cifras_ausentes(afirmacion: &str, pasajes: &[&str]) -> Vec<String> {
    static CITA: OnceLock<regex::Regex> = OnceLock::new();
    let re = CITA.get_or_init(|| regex::Regex::new(r"(?:\(|,\s*|\by\s+|&\s*)(?:19|20)\d{2}[a-z]?\s*(?:\)|;)").expect("patrón"));
    static GENTE: OnceLock<regex::Regex> = OnceLock::new();
    let gente = GENTE.get_or_init(|| {
        regex::Regex::new(r"(?i)\b(\d) (?:sujet[oa]s|participantes|personas|pacientes|estudiantes|alumn[oa]s|mujeres|hombres|adolescentes|adultos|niñ[oa]s|enfermer[oa]s|participants|people|persons|patients|students|women|men|adolescents|adults|children|nurses|subjects|pessoas|mulheres|homens|estudantes|sujeitos)\b").expect("patrón")
    });
    let contadas: Vec<&str> = gente.captures_iter(afirmacion).filter_map(|c| Some(c.get(1)?.as_str())).collect();
    let propias = cifras(&re.replace_all(afirmacion, " "), false);
    let ajenas: Vec<Cifra> = pasajes.iter().flat_map(|p| cifras(p, true).into_iter().chain(fuente::porcentajes_de_tabla(p)).chain(fuente::varianza_explicada(afirmacion, p))).collect();
    propias
        .into_iter()
        .filter(|c| c.porcentaje || c.escrita.chars().filter(char::is_ascii_digit).count() >= 2 || contadas.contains(&c.escrita.as_str()))
        .filter(|c| !ajenas.iter().any(|a| (!c.porcentaje || a.porcentaje) && a.igual(c)))
        // «en la tabla 2 134 participantes»: si no era un millar, están sus dos partes
        .filter(|c| !c.escrita.contains(char::is_whitespace) || c.porcentaje || !c.escrita.split_whitespace().all(|p| cifras(p, false).iter().all(|x| ajenas.iter().any(|a| a.igual(x)))))
        .map(|c| c.escrita)
        .collect()
}

// ---------------------------------------------------------------- 2. dónde mirar

/// Trozo máximo que se muestra como apoyo: una «frase» sin puntos (una tabla) se parte en ventanas de palabras.
const TROZO: usize = 400;

fn partir_largo(f: String) -> Vec<String> {
    if f.chars().count() <= TROZO {
        return vec![f];
    }
    let mut sal: Vec<String> = vec![];
    for p in f.split(['\n', '|']).flat_map(|l| l.split_whitespace().map(|p| (p, false)).chain([(" | ", true)])) {
        match sal.last_mut() {
            Some(u) if u.chars().count() + p.0.chars().count() < TROZO / 2 => {
                if p.1 {
                    if !u.ends_with(" | ") {
                        u.push_str(" | ");
                    }
                } else {
                    if !u.ends_with(' ') {
                        u.push(' ');
                    }
                    u.push_str(p.0);
                }
            }
            _ if !p.1 => sal.push(p.0.to_string()),
            _ => {}
        }
    }
    sal.iter().map(|s| s.trim_end_matches(" | ").trim().to_string()).filter(|s| !s.is_empty()).collect()
}

pub fn frases_de(pasaje: &str) -> Vec<String> {
    let v: Vec<String> = texto::frases(pasaje).into_iter().flat_map(partir_largo).filter(|f| f.chars().count() >= 20).collect();
    if v.is_empty() {
        vec![pasaje.chars().take(TROZO).collect()]
    } else {
        v
    }
}

fn raices(t: &str) -> HashSet<String> {
    texto::terminos(t).iter().map(|x| x.chars().take(5).collect()).collect()
}

/// La frase de los pasajes que más se parece a la afirmación: por palabras y, si casi no comparten ninguna (otro
/// idioma, una paráfrasis), por significado.
pub async fn localizar(ia: &Ia, afirmacion: &str, pasajes: &[&str]) -> (usize, String) {
    let propias = raices(afirmacion);
    let numeros = cifras(afirmacion, false);
    let trozos = sentido::sin_intenciones(afirmacion, pasajes.iter().enumerate().flat_map(|(i, p)| frases_de(p).into_iter().map(move |f| (i, f))).collect());
    let puntos = |f: &str| {
        let r = raices(f);
        let comunes = propias.iter().filter(|x| r.contains(*x)).count();
        let n = cifras(f, true);
        let cifra = numeros.iter().filter(|c| n.iter().any(|a| a.igual(c))).count();
        comunes + 2 * cifra
    };
    let lexico = trozos.iter().enumerate().map(|(i, (_, f))| (i, puntos(f))).max_by_key(|(i, p)| (*p, std::cmp::Reverse(trozos[*i].1.len())));
    let Some((mejor, p)) = lexico else { return (0, String::new()) };
    if p * 2 >= propias.len().max(1) || trozos.len() == 1 {
        return trozos[mejor].clone();
    }
    let mut textos = vec![afirmacion.to_string()];
    textos.extend(trozos.iter().take(40).map(|x| x.1.clone()));
    let Ok(v) = ia.vectores(&textos).await else { return trozos[mejor].clone() };
    let coseno = |b: &[f32]| v[0].iter().zip(b).map(|(x, y)| x * y).sum::<f32>();
    let i = (1..v.len()).max_by(|a, b| coseno(&v[*a]).total_cmp(&coseno(&v[*b]))).unwrap_or(1) - 1;
    trozos[i].clone()
}

// ---------------------------------------------------------------- 3. el juez

const JUEZ: &str = "Eres un verificador estricto. Compara la AFIRMACIÓN con el PASAJE.
«respalda»: el pasaje dice lo mismo, aunque con otras palabras o en otro idioma: misma dirección, misma población, mismas cifras, mismos papeles (quién predice a quién).
«contradice»: el pasaje dice lo contrario o da otra cifra, otro grupo, otro diseño.
«no_consta»: el pasaje no lo dice, o dice menos: convierte una asociación en causa, cambia la población, exagera la certeza, o añade un dato que no está.
Fíjate en tres trampas: «se asocia con» no es «causa», «mejora» ni «reduce»; «en promedio» o «algunos» no es «todos»; y si la afirmación da un dato que el pasaje no menciona, es «no_consta» aunque el tema sea el mismo.
Responde solo JSON: {\"veredicto\":\"respalda\"} o, si no respalda, {\"veredicto\":\"contradice\"|\"no_consta\",\"motivo\":\"qué dice el pasaje, en menos de 15 palabras\"}";

/// Se pregunta solo por el pasaje, sin enseñar la afirmación: con ella delante, el modelo la da por buena.
const CAUSA: &str = "Clasifica el estudio que describe el PASAJE. No juzgues si la idea es plausible: mira solo cómo se obtuvo el dato.
«experimento»: los investigadores aplicaron algo a un grupo (programa, terapia, entrenamiento, condición, ensayo aleatorizado, antes y después).
«afirma_causa»: el pasaje dice con un verbo propio que una cosa produce, reduce o mejora la otra.
«observacion»: se compara a quienes ya tenían algo con quienes no, o se dice que dos cosas se asocian, correlacionan o que una predice la otra.
Responde solo JSON: {\"tipo\":\"experimento\"|\"afirma_causa\"|\"observacion\"}";

/// ¿Afirma la frase que una cosa produce otra? («reduce la ansiedad», «provoca»; no «se redujo» ni «la reducción»).
pub fn es_causal(afirmacion: &str) -> bool {
    static RE: OnceLock<regex::Regex> = OnceLock::new();
    let re = RE.get_or_init(|| {
        regex::Regex::new(
            r"(?:^|[^a-z])(se |el |un |del |al |su |the |an? |was |were |is |are )?(causan?|causo|causaron|provocan?|provoco|provocaron|producen?|produjo|produjeron|generan?|genero|generaron|aumentan?|aumento|aumentaron|incrementan?|incremento|incrementaron|mejoran?|mejoro|mejoraron|reducen?|redujo|redujeron|disminuyen?|disminuyo|disminuyeron|protegen?|previenen?|previno|evitan?|prolongan?|elevan?|elevo|favorecen?|favorecio|conducen? a|llevan? a|gracias a|causes?|caused|leads? to|led to|improves?|improved|reduces?|reduced|increases?|increased|decreases?|decreased|protects?|prevents?|prevented|enhances?|enhanced)\b",
        )
        .expect("patrón")
    });
    let n = texto::normalizar(afirmacion);
    // «el aumento» es un nombre, y «aumentó con la edad» o «aumentó.» no dicen que una cosa produzca otra: hace falta un
    // objeto detrás (los adverbios no cuentan: «aumentó significativamente la ansiedad»)
    let sin_objeto = |resto: &str| {
        let r = resto.trim_start_matches(' ');
        !r.starts_with(char::is_alphanumeric)
            || r.split_whitespace().find(|w| !w.ends_with("mente") && !w.ends_with("ly")).is_none_or(|w| {
                matches!(w.trim_matches(|c: char| !c.is_alphanumeric()), "" | "durante" | "tras" | "con" | "en" | "de" | "desde" | "hasta" | "a" | "al" | "despues" | "antes" | "entre" | "segun" | "y" | "ni" | "pero" | "mas" | "menos" | "mucho" | "poco" | "after" | "pasando" | "llegando" | "going" | "rising" | "during" | "with" | "over" | "by" | "from" | "in" | "across" | "between" | "and" | "but" | "among")
            })
    };
    // «no hay apoyo para la hipótesis de que cause…» cuenta lo que otros pensaron, no afirma que cause nada
    static AJENA: OnceLock<regex::Regex> = OnceLock::new();
    let ajena = AJENA.get_or_init(|| regex::Regex::new(r"hipotesis de que|hypothesis that|hipotese de que|\b(no|ni|sin|not?|without|nao|sem)\b[^.;]{0,40}\b(apoyo|respaldo|evidencias?|pruebas?|support|evidence|apoio)\b[^.;]{0,30}\b(de que|que|that)\b").expect("patrón"));
    let v = re.captures_iter(&n).any(|c| {
        let verbo = c.get(2).expect("grupo");
        if ajena.find(&n[..verbo.start()]).is_some_and(|a| !n[a.end()..verbo.start()].contains(['.', ';'])) {
            return false;
        }
        let con_preposicion = [" a", "gracias a", " to"].iter().any(|x| verbo.as_str().ends_with(x));
        c.get(1).is_none() && (con_preposicion || !sin_objeto(&n[verbo.end()..]))
    });
    v
}

/// El motivo cuando una afirmación causal se apoya en un pasaje que solo cuenta una asociación.
pub const SOLO_ASOCIA: &str = "El pasaje habla de una asociación, no de una causa.";

/// Juzga una afirmación contra los pasajes que cita. Falla solo si el modelo no responde.
pub async fn juzgar(ia: &Ia, afirmacion: &str, pasajes: &[Pieza<'_>]) -> Result<Juicio, String> {
    let textos: Vec<&str> = pasajes.iter().map(|p| p.texto).collect();
    let (pasaje, apoyo) = localizar(ia, afirmacion, &textos).await;
    let j = con_apoyo(ia, afirmacion, pasajes, pasaje, apoyo).await?;
    if j.veredicto == Veredicto::Respalda || pasajes.len() < 2 {
        return Ok(j);
    }
    // cita varios y juntos no convencen: si uno solo lo dice entero, basta (los demás lo tapaban)
    for (i, p) in pasajes.iter().enumerate().take(3) {
        let (_, apoyo) = localizar(ia, afirmacion, &[p.texto]).await;
        let solo = con_apoyo(ia, afirmacion, std::slice::from_ref(p), 0, apoyo).await?;
        if solo.veredicto == Veredicto::Respalda {
            return Ok(Juicio { pasaje: i, ..solo });
        }
    }
    Ok(partes::por_mitades(ia, afirmacion, pasajes).await?.unwrap_or(j))
}

/// Lo mismo cuando ya se sabe en qué frase mirar.
pub async fn con_apoyo(ia: &Ia, afirmacion: &str, pasajes: &[Pieza<'_>], pasaje: usize, apoyo: String) -> Result<Juicio, String> {
    let faltan = cifras_ausentes(afirmacion, &pasajes.iter().flat_map(|p| [p.de, p.texto]).collect::<Vec<_>>());
    if !faltan.is_empty() {
        let motivo = if faltan.len() == 1 { format!("La cifra {} no está en el pasaje citado.", faltan[0]) } else { format!("Las cifras {} no están en el pasaje citado.", faltan.join(", ")) };
        return Ok(Juicio { veredicto: Veredicto::NoConsta, motivo, pasaje, apoyo });
    }
    if let Some(quien) = fuente::autor_ajeno(afirmacion, pasajes) {
        return Ok(Juicio { veredicto: Veredicto::NoConsta, motivo: format!("El pasaje citado no es de {quien} ni lo nombra."), pasaje, apoyo });
    }
    if let Some((dice, era)) = conceptos::vecino(afirmacion, pasajes) {
        return Ok(Juicio { veredicto: Veredicto::NoConsta, motivo: format!("El pasaje citado habla de {era}, no de {dice}."), pasaje, apoyo });
    }
    if let Some(grupo) = fuente::base_equivocada(afirmacion, pasajes) {
        return Ok(Juicio { veredicto: Veredicto::NoConsta, motivo: format!("Ese porcentaje es sobre todas las personas estudiadas, no solo sobre {grupo}."), pasaje, apoyo });
    }
    let texto = recortar(afirmacion, pasajes, &apoyo);
    let v = ia.json_corto(JUEZ, &format!("PASAJE: {texto}\nAFIRMACIÓN: {}", afirmacion.trim()), 80).await?;
    let mut motivo = v["motivo"].as_str().unwrap_or("").trim().to_string();
    let mut veredicto = match v["veredicto"].as_str().unwrap_or("") {
        "respalda" => Veredicto::Respalda,
        "contradice" => Veredicto::Contradice,
        _ => Veredicto::NoConsta,
    };
    if veredicto == Veredicto::Respalda {
        motivo.clear();
        if let Some(m) = confirmar::reparo(ia, &texto, afirmacion).await? {
            (veredicto, motivo) = (Veredicto::NoConsta, m.into());
        }
    }
    if veredicto == Veredicto::Respalda && es_causal(afirmacion) && !(confirmar::como_hipotesis(afirmacion) && es_causal(&apoyo)) {
        let cerca = alrededores(pasajes[pasaje.min(pasajes.len() - 1)].texto, &apoyo, 900);
        let c = ia.json_corto(CAUSA, &format!("PASAJE: {cerca}"), 20).await?;
        if c["tipo"] == "observacion" && !lo_dice_igual(afirmacion, pasajes) {
            veredicto = Veredicto::NoConsta;
            motivo = SOLO_ASOCIA.into();
        }
    }
    Ok(Juicio { veredicto, motivo, pasaje, apoyo })
}

/// ¿Lo dice una frase del pasaje, con un verbo de causa y casi las mismas palabras? «La cubierta redujo la producción un 18 %» no
/// afirma más que ella, aunque el modelo tome el estudio por una comparación.
fn lo_dice_igual(afirmacion: &str, pasajes: &[Pieza<'_>]) -> bool {
    const ASOCIA: &[&str] = &["asoci", "relacion", "correla", "vincul", "predi", "associat", "relat", "correlat", "link"];
    let suyas = crate::texto::terminos(afirmacion);
    let minimo = suyas.len() * 7;
    pasajes.iter().flat_map(|p| crate::texto::frases(p.texto)).any(|f| {
        let de = crate::texto::terminos(&f);
        es_causal(&f) && !de.iter().any(|t| ASOCIA.iter().any(|a| t.starts_with(a))) && suyas.iter().filter(|t| de.contains(t)).count() * 10 >= minimo
    })
}

/// Los pasajes enteros si caben; si no, los alrededores de la frase localizada. Delante, de qué obra son; detrás, dónde
/// están en sus tablas las cifras de la afirmación.
fn recortar(afirmacion: &str, pasajes: &[Pieza<'_>], apoyo: &str) -> String {
    let mut texto = alrededores(&pasajes.iter().map(|p| p.texto).collect::<Vec<_>>().join("\n\n"), apoyo, 1600);
    for f in fuente::con_sus_cifras(afirmacion, &texto, pasajes) {
        texto.push_str(&format!("\n[…] {f}"));
    }
    let mut obras: Vec<&str> = pasajes.iter().map(|p| p.de).filter(|x| !x.is_empty()).collect();
    obras.dedup();
    let mut t = if obras.is_empty() { texto } else { format!("(De {})\n{texto}", obras.join("; ")) };
    let celdas: Vec<String> = pasajes.iter().flat_map(|p| fuente::coordenadas(afirmacion, p.texto)).collect();
    if !celdas.is_empty() {
        t.push_str(&format!("\n(En la tabla: {})", celdas.join("; ")));
    }
    t
}

fn alrededores(t: &str, apoyo: &str, maximo: usize) -> String {
    let cs: Vec<char> = t.chars().collect();
    if cs.len() <= maximo {
        return t.to_string();
    }
    let centro = t.find(apoyo.chars().take(60).collect::<String>().as_str()).map(|b| t[..b].chars().count()).unwrap_or(0);
    let ini = centro.saturating_sub(maximo / 3);
    cs[ini..(ini + maximo).min(cs.len())].iter().collect()
}

#[cfg(test)]
mod pruebas {
    use super::*;

    #[test]
    fn cifras_enteras_y_con_unidad() {
        let falta = |a: &str, p: &str| cifras_ausentes(a, &[p]);
        assert_eq!(falta("El 13,1 % practica CrossFit, un total de 5 sujetos.", "el 13,1% practica CrossFit y el 1,5% ambos"), ["5"]);
        assert!(falta("Se eliminaron 5 participantes.", "Five participants were removed, y cinco no volvieron.").is_empty());
        assert!(falta("Tiene 3 factores.", "The structure was tridimensional.").is_empty(), "lo demás lo mira el juez");
        assert_eq!(falta("El riesgo se redujo un 17 %.", "En 2017 el riesgo se redujo."), vec!["17 %"]);
        assert_eq!(falta("La correlación fue 0,4.", "La correlación fue 0.48."), vec!["0,4"]);
        assert_eq!(falta("Participaron 340 personas.", "Participaron 304 personas."), vec!["340"]);
        assert!(falta("Participaron 1240 jubilados.", "A total of 1,240 retirees").is_empty());
        assert!(falta("Participaron 1.240 jubilados.", "A total of 1240 retirees").is_empty());
        assert!(falta("El alfa fue 0,90 (p < 0,001).", "Cronbach's alpha = .90, p < .001").is_empty());
        assert!(falta("Abandonaron 30 participantes.", "Thirty participants dropped out").is_empty());
        assert_eq!(falta("Abandonó el 30 %.", "Thirty participants dropped out"), vec!["30 %"]);
        assert!(falta("Se redujo un 17 % (Li, 2026).", "a 17% reduction").is_empty());
        assert_eq!(falta("Costó 1.234,56 euros", "1,234.56"), Vec::<String>::new());
        // el espacio de los millares, normal, duro o fino
        for e in [" ", "\u{a0}", "\u{202f}", "\u{2009}"] {
            assert!(falta(&format!("Entre 1820 de 13{e}765 participantes."), "Of 13,765 participants, 1,820 died").is_empty());
            assert!(falta("Participaron 13.765 personas.", &format!("Participaron 13{e}765 personas")).is_empty());
        }
        assert_eq!(falta("Participaron 13 765 personas.", "Of 13,675 participants"), vec!["13 765"]);
        assert!(falta("Costó 1 234 567,8 euros", "1,234,567.8").is_empty());
        // dos cifras seguidas de una tabla siguen siendo dos
        assert!(falta("Fueron 134 mujeres.", "Women 12 134 256").is_empty() && falta("En la tabla 2 134 mujeres.", "Table 2: 134 women").is_empty());
        assert!(falta("En 2020 345 personas.", "In 2020, 345 people").is_empty());
    }

    #[test]
    fn verbos_causales() {
        assert!(es_causal("El ejercicio físico mejora el propósito vital."));
        assert!(es_causal("La lectura reduce el deterioro cognitivo."));
        assert!(es_causal("Meaning in life reduces mortality."));
        assert!(!es_causal("El riesgo se redujo un 17 %."));
        assert!(!es_causal("El aumento de la edad se asoció con más sentido."));
        assert!(!es_causal("Mortality was reduced among participants."));
        assert!(!es_causal("El sentido de vida disminuyó durante el confinamiento."));
        assert!(!es_causal("La soledad aumentó con la edad."));
        assert!(!es_causal("No encuentran apoyo para la hipótesis de que un mayor propósito causa vidas más sanas."));
        assert!(!es_causal("There is no evidence that purpose reduces mortality."));
        assert!(es_causal("Hay pruebas de que el ejercicio reduce la ansiedad."));
        assert!(es_causal("No hubo pruebas de sesgo; el programa redujo la ansiedad."));
        assert!(!es_causal("Loneliness increased after the pandemic."));
        assert!(!es_causal("La mortalidad se redujo. La soledad aumentó."));
        assert!(!es_causal("Tras eliminarlo, el coeficiente alfa mejoró pasando de .89 a .90."));
        assert!(es_causal("La soledad conduce a la depresión."));
        assert!(es_causal("El programa aumentó significativamente la ansiedad."));
    }

    #[test]
    fn tablas_en_trozos_cortos() {
        let tabla = (0..60).map(|i| format!("|Fila {i}|{}|{}%|", i * 3, i)).collect::<Vec<_>>().join("\n");
        let t = frases_de(&format!("El alfa fue .87 en la muestra total. {tabla}"));
        assert!(t.iter().all(|x| x.chars().count() <= TROZO), "{t:?}");
        assert!(t.iter().any(|x| x.contains("Fila 30")));
        assert!(t.iter().any(|x| x == "El alfa fue .87 en la muestra total."));
    }
}
