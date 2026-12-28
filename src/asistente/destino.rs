//! A qué se parece lo que se pide. Se compara por significado con los ejemplos, sin gastar una llamada al modelo; él solo desempata.
use super::ejemplos::EJEMPLOS;
use super::fichas::{Ficha, SOBRE};
use super::glosario::GLOSARIO;
use super::mando::SITIOS;
use super::recetas::{Receta, RECETAS};
use crate::busqueda::{a_bytes, Indice};
use crate::ia::Ia;
use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::sync::{Arc, OnceLock};
use std::time::Duration;

#[derive(Clone, Copy)]
pub enum Destino {
    Guia(&'static Receta),
    Sobre(&'static Ficha),
    Termino(&'static Ficha),
    Sitio(usize),
    Clase(&'static str),
}

impl Destino {
    fn de(clave: &'static str) -> Option<Destino> {
        let ficha = |v: &'static [Ficha], id: &str| v.iter().find(|f| f.id == id);
        match clave.split_once(':') {
            Some(("g", id)) => RECETAS.iter().find(|r| r.id == id).map(Destino::Guia),
            Some(("s", id)) => ficha(SOBRE, id).map(Destino::Sobre),
            Some(("t", id)) => ficha(GLOSARIO, id).map(Destino::Termino),
            Some(("i", id)) => SITIOS.iter().position(|s| s.0 == id).map(Destino::Sitio),
            _ => Some(Destino::Clase(clave)),
        }
    }

    /// La clave, para volver a pedirlo cuando la persona dice que no era lo primero.
    pub fn clave(self) -> String {
        match self {
            Destino::Guia(r) => format!("g:{}", r.id),
            Destino::Sobre(f) => format!("s:{}", f.id),
            Destino::Termino(f) => format!("t:{}", f.id),
            Destino::Sitio(i) => format!("i:{}", SITIOS[i].0),
            Destino::Clase(c) => c.into(),
        }
    }

    /// Cómo se lee en un botón. Las clases las nombra la interfaz.
    pub fn nombre(self, ingles: bool) -> &'static str {
        match self {
            Destino::Guia(r) => r.titulo(ingles),
            Destino::Sobre(f) | Destino::Termino(f) => f.titulo(ingles),
            Destino::Sitio(i) => if ingles { SITIOS[i].2 } else { SITIOS[i].1 },
            Destino::Clase(_) => "",
        }
    }

    pub fn leer(clave: &str) -> Option<Destino> {
        EJEMPLOS.iter().find(|e| e.0 == clave).and_then(|e| Destino::de(e.0))
    }

    /// Cómo se le cuenta al modelo.
    fn dice(self) -> String {
        match self {
            Destino::Guia(r) => format!("quiere aprender o hacer esto con el programa: {}", crate::texto::minuscula(r.es)),
            Destino::Sobre(f) => format!("pregunta por el propio programa: {}", crate::texto::minuscula(f.es_titulo)),
            Destino::Termino(f) => format!("pregunta qué significa: {}", f.es_titulo),
            Destino::Sitio(i) => format!("quiere ir a la pantalla «{}»", SITIOS[i].1),
            Destino::Clase("contenido") => "quiere saber qué dicen los estudios o autores sobre su tema".into(),
            Destino::Clase("pantalla") => "pregunta por algo que está viendo ahora: una cifra, una tabla, un aviso".into(),
            Destino::Clase("programa") => "pregunta otra cosa sobre el programa: requisitos, formatos, dónde guarda, qué hace cada modo".into(),
            Destino::Clase("revisar") => "quiere que se repase su trabajo o saber qué le falta".into(),
            Destino::Clase(_) => "ordena hacer algo ahora en esta pantalla: pulsar, filtrar, ordenar, escribir, marcar".into(),
        }
    }
}

/// (clave, frase) de todo lo que se compara: los títulos y los ejemplos. A una pantalla se va con un verbo delante.
fn frases() -> Vec<(&'static str, String)> {
    let mut v = vec![];
    for (clave, x) in EJEMPLOS {
        for f in x.split('|') {
            if clave.starts_with("i:") {
                v.extend([format!("llévame a {f}"), format!("abre {f}"), format!("go to {f}")].map(|f| (*clave, f)));
            } else {
                v.push((*clave, f.to_string()));
            }
        }
        match Destino::de(clave) {
            Some(Destino::Guia(r)) => v.extend([(*clave, format!("¿cómo puedo {}?", crate::texto::minuscula(r.es))), (*clave, format!("how do I {}?", crate::texto::minuscula(r.en)))]),
            Some(Destino::Sobre(f) | Destino::Termino(f)) => v.extend([(*clave, f.es_titulo.to_string()), (*clave, f.en_titulo.to_string())]),
            _ => {}
        }
    }
    v
}

type Vectores = Arc<Vec<Vec<f32>>>;
static LISTOS: tokio::sync::Mutex<Option<(String, Vectores)>> = tokio::sync::Mutex::const_new(None);
static ARCHIVO: OnceLock<PathBuf> = OnceLock::new();

/// Dónde se guardan entre arranques: calcularlos lleva unos segundos.
pub fn recordar_en(archivo: PathBuf) {
    let _ = ARCHIVO.set(archivo);
}

/// Los vectores de los ejemplos. Se calculan otra vez solo si cambian los ejemplos o el modelo.
pub async fn preparar(ia: &Ia) -> Result<Vectores, String> {
    let mut listos = LISTOS.lock().await;
    let v: Vec<String> = frases().into_iter().map(|x| x.1).collect();
    let huella = crate::util::sha256(format!("{}\n{}", ia.modelo_vectores, v.join("\n")).as_bytes());
    if let Some((_, v)) = listos.as_ref().filter(|x| x.0 == huella) {
        return Ok(v.clone());
    }
    let r: Vectores = Arc::new(match ARCHIVO.get().and_then(|a| leer(a, &huella, v.len())) {
        Some(r) => r,
        None => {
            let r = ia.vectores(&v).await?;
            if let Some(a) = ARCHIVO.get() {
                let _ = std::fs::write(a, [huella.as_bytes().to_vec(), r.iter().flat_map(|x| a_bytes(x)).collect()].concat());
            }
            r
        }
    });
    *listos = Some((huella, r.clone()));
    Ok(r)
}

fn leer(archivo: &Path, huella: &str, cuantos: usize) -> Option<Vec<Vec<f32>>> {
    let b = std::fs::read(archivo).ok()?;
    let datos = b.strip_prefix(huella.as_bytes())?;
    let dim = datos.len() / 4 / cuantos;
    (dim > 0 && datos.len() == dim * cuantos * 4).then(|| datos.chunks_exact(dim * 4).map(|v| v.as_chunks::<4>().0.iter().map(|c| f32::from_le_bytes(*c)).collect()).collect())
}

/// Cuánto se parece cada texto a lo que se pide. Los botones de una pantalla se repiten de un mensaje a otro: se recuerdan.
pub async fn parecidos(ia: &Ia, pide: &str, textos: &[String]) -> Result<Vec<f32>, String> {
    static VISTOS: std::sync::Mutex<Option<HashMap<String, Vec<f32>>>> = std::sync::Mutex::new(None);
    let faltan: Vec<String> = {
        let mut ya = VISTOS.lock().map_err(|e| e.to_string())?;
        let ya = ya.get_or_insert_default();
        if ya.len() > 3000 {
            ya.clear();
        }
        let mut v: Vec<String> = textos.iter().filter(|t| !ya.contains_key(*t)).cloned().collect();
        v.sort();
        v.dedup();
        v
    };
    let mut nuevos = ia.vectores(&[&faltan[..], &[pide.to_string()]].concat()).await?;
    let suyo = nuevos.pop().ok_or("sin vector")?;
    let mut ya = VISTOS.lock().map_err(|e| e.to_string())?;
    let ya = ya.get_or_insert_default();
    ya.extend(faltan.into_iter().zip(nuevos));
    Ok(textos.iter().map(|t| ya.get(t).map_or(0.0, |v| v.iter().zip(&suyo).map(|(a, b)| a * b).sum())).collect())
}

/// «Revisa mi tabla», «¿hay errores?»: el repaso son reglas fijas y sale al momento; no hace falta que nadie lo adivine.
fn pide_repaso(m: &str) -> bool {
    let t = super::fichas::llano(m);
    let hay = |v: &[&str]| v.iter().any(|x| t.contains(x));
    let mirar = hay(&["un vistazo", "revisa ", "repasa ", "revisame", "repasame", "have a look", "take a look", "check my", "check this", "review my"]);
    let mal = hay(&["error", "algo mal", "esta mal", "me falta", "que falta", "corregir", "mistake", "wrong", "missing"]);
    // «¿qué me queda pendiente hoy?»
    if hay(&["pendiente", "a medias", "left to do", "por hacer"]) && hay(&["que me ", "que tengo", "que queda", "what is ", "what do i ", "que cosas"]) && !hay(&["articulo", "estudios", "como ", "how "]) {
        return true;
    }
    let suyo = hay(&[" mi ", " mis ", " esta ", " este ", " esto ", " my ", " this ", "aqui"]);
    mirar && (mal || suyo) && !hay(&["como ", "how ", "articulo", "estudios dicen", "sistematica", "guia"])
}

/// «Escribe mi introducción», «redáctame la discusión»: RAGIS no lo hace, y se dice en vez de buscar un botón que se parezca.
pub fn pide_que_lo_escriba(m: &str) -> bool {
    let t = super::fichas::llano(m);
    let hay = |v: &[&str]| v.iter().any(|x| t.contains(x));
    hay(&["escribe", "escribi", "redacta", " write", " draft"])
        && hay(&["introduccion", "discusion", "conclusiones", "marco teorico", "capitulo", " mi tesis", " mi articulo", "introduction", "discussion", "conclusions", "chapter", " my thesis", " my paper", " my article"])
        && !hay(&["como ", "how ", "titulo", "title"])
}

/// Algo que podría ser lo que se pide: su clave, cuánto se parece y con qué ejemplo.
#[derive(Clone)]
pub struct Posible {
    pub clave: &'static str,
    pub parecido: f32,
    ejemplo: String,
}

/// Lo que más se parece a lo que se pide, de más a menos. «contenido» puntúa también por lo cerca que está de los documentos: una
/// pregunta sobre el tema se parece más a ellos que a nada del programa.
async fn cercanos(ia: &Ia, pide: &str, biblioteca: &Indice) -> Result<Vec<Posible>, String> {
    // la primera vez de todas se están calculando: siguen aparte, y mientras tanto no se espera por ellos
    let aparte = ia.clone();
    let ejemplos = tokio::time::timeout(Duration::from_secs(8), tokio::spawn(async move { preparar(&aparte).await })).await.map_err(|_| "aún no están")?.map_err(|e| e.to_string())??;
    let suyo = ia.vectores(&[pide.to_string()]).await?.pop().ok_or("sin vector")?;
    let mut v: Vec<Posible> = vec![];
    let mut anotar = |clave: &'static str, parecido: f32, ejemplo: String| match v.iter_mut().find(|x| x.clave == clave) {
        Some(x) if x.parecido >= parecido => {}
        Some(x) => (x.parecido, x.ejemplo) = (parecido, ejemplo),
        None => v.push(Posible { clave, parecido, ejemplo }),
    };
    for ((clave, frase), e) in frases().into_iter().zip(ejemplos.iter()) {
        anotar(clave, e.iter().zip(&suyo).map(|(a, b)| a * b).sum(), frase);
    }
    if let Some((_, p)) = biblioteca.buscar(&suyo, 1, None).first() {
        anotar("contenido", *p, "qué dicen los estudios sobre esto".into());
    }
    v.sort_by(|a, b| b.parecido.total_cmp(&a.parecido));
    Ok(v)
}

/// Sin vectores (Ollama cerrado, otro sistema): por las palabras que comparten.
fn por_palabras(pide: &str) -> Vec<Posible> {
    let posible = |c: String, ejemplo: &str| EJEMPLOS.iter().find(|e| e.0 == c).map(|e| Posible { clave: e.0, parecido: LEJOS, ejemplo: ejemplo.into() });
    let ficha = |v: &'static [Ficha], x: &str| super::fichas::nombrada(pide, v).and_then(|f| posible(format!("{x}:{}", f.id), f.es_titulo));
    let guias = super::recetas::cercanas(pide, 4).into_iter().filter_map(|x| posible(format!("g:{}", x.1.id), x.1.es));
    ficha(SOBRE, "s").into_iter().chain(ficha(GLOSARIO, "t")).chain(guias).collect()
}

// Salen de 170 frases de prueba: con SEGURO y esa VENTAJA decide dos de cada tres y falla en 2 de 110; por debajo de LEJOS nada del
// programa se le parece y es del tema.
const SEGURO: f32 = 0.68;
const VENTAJA: f32 = 0.06;
const LEJOS: f32 = 0.55;
/// Entre las que quedan a esta distancia de la primera acierta más el modelo; más lejos, acierta más la primera.
const CERCA: f32 = 0.07;

const PIDE: &str = "Una persona escribe al asistente de un programa para investigar. Di qué quiere, eligiendo UNA opción de la lista. Cada \
opción lleva un ejemplo de lo que diría quien la quiere: elige aquella cuyo ejemplo pide lo mismo. No contestes a la persona.";

/// Lo que se pide y, si no estaba claro, qué otras cosas podría ser. Si se parece mucho más a una que a las demás, es esa; si no,
/// desempata el modelo.
pub async fn de_lo_que_pide(ia: &Ia, pide: &str, pantalla: &str, biblioteca: &Indice) -> Result<(Destino, Vec<Destino>), String> {
    if pide_repaso(pide) {
        return Ok((Destino::Clase("revisar"), vec![]));
    }
    let v = cercanos(ia, pide, biblioteca).await.unwrap_or_else(|_| por_palabras(pide));
    let del_tema = Destino::Clase("contenido");
    let Some(p) = v.first() else { return Ok((del_tema, vec![])) };
    let ventaja = p.parecido - v.get(1).map_or(0.0, |x| x.parecido);
    if p.parecido < LEJOS {
        return Ok((del_tema, vec![]));
    }
    if ventaja >= VENTAJA && (p.parecido >= SEGURO || p.clave == "contenido") {
        return Ok((Destino::de(p.clave).unwrap_or(del_tema), vec![]));
    }
    let tope = p.parecido - CERCA;
    let otras: Vec<Posible> = v.iter().take(4).cloned().collect();
    let mut v: Vec<Posible> = v.into_iter().filter(|x| x.parecido >= tope).take(5).collect();
    if !v.iter().any(|x| x.clave == "contenido") {
        v.push(Posible { clave: "contenido", parecido: 0.0, ejemplo: "¿qué dicen los estudios sobre este tema?".into() });
    }
    let claves: Vec<&str> = v.iter().map(|x| x.clave).collect();
    let lista: String = v.iter().filter_map(|x| Destino::de(x.clave).map(|d| format!("- {}: {}. Ejemplo: «{}»\n", x.clave, d.dice(), x.ejemplo))).collect();
    let (c, _) = ia.elegir(PIDE, &format!("OPCIONES:\n{lista}\nESTÁ EN LA PANTALLA: {pantalla}\nESCRIBE: «{pide}»"), "quiere", &claves).await?;
    let otras = otras.iter().filter(|x| x.clave != c).take(3).filter_map(|x| Destino::de(x.clave)).collect();
    Ok((v.iter().find(|x| x.clave == c).and_then(|x| Destino::de(x.clave)).unwrap_or(del_tema), otras))
}

#[cfg(test)]
mod pruebas {
    use super::*;

    #[test]
    fn que_lo_escriba_ragis() {
        for m in ["escribe mi introducción", "redáctame la discusión", "write the introduction for me", "escribe un capítulo sobre el duelo"] {
            assert!(pide_que_lo_escriba(m), "{m}");
        }
        for m in ["redacta la síntesis", "escribe «Propósito» en el buscador", "¿cómo escribo la discusión?", "¿qué dice la introducción de Soler?"] {
            assert!(!pide_que_lo_escriba(m), "{m}");
        }
    }

    #[test]
    fn pedir_un_repaso() {
        for m in ["échale un vistazo a mi tabla y dime si hay errores", "revisa esta pantalla", "Repasa mi matriz, a ver si hay algo mal", "take a look at this and tell me what is wrong"] {
            assert!(pide_repaso(m), "{m}");
        }
        for m in ["¿cómo reviso mi texto?", "¿qué dice la revisión de Soler?", "empieza una revisión sistemática", "revisa mi texto con una guía de reporte", "¿este artículo está mal citado?"] {
            assert!(!pide_repaso(m), "{m}");
        }
    }

    #[test]
    fn los_vectores_guardados_solo_valen_para_sus_ejemplos() {
        let a = std::env::temp_dir().join(format!("ragis-asistente-{}.vec", std::process::id()));
        std::fs::write(&a, [b"abc".to_vec(), a_bytes(&[1.0, 2.0, 3.0, 4.0])].concat()).unwrap();
        assert_eq!(leer(&a, "abc", 2), Some(vec![vec![1.0, 2.0], vec![3.0, 4.0]]));
        assert!(leer(&a, "abd", 2).is_none() && leer(&a, "abc", 3).is_none() && leer(Path::new("/no/esta"), "abc", 2).is_none());
        std::fs::remove_file(a).unwrap();
    }

    #[test]
    fn todo_lo_que_existe_tiene_sus_ejemplos() {
        for (clave, x) in EJEMPLOS {
            assert!(Destino::de(clave).is_some(), "«{clave}» no existe");
            assert!(x.split('|').all(|f| !f.trim().is_empty()) && EJEMPLOS.iter().filter(|e| e.0 == *clave).count() == 1, "{clave}");
        }
        let tiene = |c: String| assert!(EJEMPLOS.iter().any(|e| e.0 == c), "«{c}» no tiene ejemplos");
        RECETAS.iter().for_each(|r| tiene(format!("g:{}", r.id)));
        SOBRE.iter().for_each(|f| tiene(format!("s:{}", f.id)));
        GLOSARIO.iter().for_each(|f| tiene(format!("t:{}", f.id)));
        SITIOS.iter().for_each(|s| tiene(format!("i:{}", s.0)));
    }
}
