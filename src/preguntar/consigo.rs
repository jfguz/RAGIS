//! A veces un artículo da dos cifras distintas de lo mismo: 34,33 años de media en el resumen y 35,90 en el método. Si la respuesta da
//! una, se dice también la otra y dónde está; elegir es cosa de quien la vaya a citar.
use super::{sin_citas, Contexto, Frase};
use crate::estado::App;
use crate::juez::Veredicto;
use crate::repaso::interna::{self, Contradiccion};
use crate::texto;
use crate::util::Res;
use regex::Regex;
use std::collections::{BTreeMap, BTreeSet};
use std::sync::{Arc, OnceLock};

/// Artículos que se miran, como mucho: con más, la respuesta no va de una cifra.
const ARTICULOS: usize = 3;

fn cifras(t: &str) -> BTreeSet<String> {
    static RE: OnceLock<Regex> = OnceLock::new();
    RE.get_or_init(|| Regex::new(r"\d+(?:[.,]\d+)?").expect("patrón")).find_iter(&sin_citas(t)).map(|m| m.as_str().replace(',', ".")).collect()
}

/// ¿Habla la frase de esa medida? «107 personas» y «el 46,7 %» pueden ser de cualquier cosa.
fn nombra(clase: &str, frase: &str) -> bool {
    static RE: OnceLock<[Regex; 4]> = OnceLock::new();
    let [edad, desviacion, mujeres, hombres] = RE.get_or_init(|| {
        [
            r"\b(edad(es)?|anos?|ages?|aged|years?|idades?)\b",
            r"\b(de|dt|dp|sd|ds|desviacion|desvio|deviation)\b",
            r"\b(mujer(es)?|femenin[oa]s?|women|females?|mulher(es)?|feminin[oa]s?)\b",
            r"\b(hombres?|varones|masculin[oa]s?|men|males?|homens)\b",
        ]
        .map(|r| Regex::new(r).expect("patrón"))
    });
    let t = texto::normalizar(&sin_citas(frase));
    match clase {
        "edad" | "rango" => edad.is_match(&t),
        "desviacion" => desviacion.is_match(&t),
        "mujeres" => mujeres.is_match(&t),
        "hombres" => hombres.is_match(&t),
        _ => false,
    }
}

/// Lo que da esa frase y cómo lo da el artículo en otro sitio: el lado que usa y el otro.
fn el_otro_lado(f: &Frase, c: &Contradiccion) -> Option<(usize, usize)> {
    let apoyo = f.apoyo.as_ref()?;
    if c.valores.len() != 2 || c.lados.len() != 2 || !nombra(c.clase, &f.texto) {
        return None;
    }
    let (dice, lee) = (cifras(&f.texto), cifras(&apoyo.texto));
    let da = |i: usize| { let v = cifras(&c.valores[i]); !v.is_empty() && v.is_subset(&dice) && v.is_subset(&lee) };
    match (da(0), da(1)) {
        (true, false) => Some((0, 1)),
        (false, true) => Some((1, 0)),
        _ => None,
    }
}

/// Una contradicción, con el lado que usa la respuesta y el otro.
type Vista<'a> = (&'a Contradiccion, (usize, usize));

fn paginas((c, (usa, otra)): &Vista) -> (Option<i64>, Option<i64>) {
    (c.lados[*usa].pagina, c.lados[*otra].pagina)
}

/// Una sola frase para las que están en las mismas páginas: la media y la desviación suelen ir juntas.
fn aviso(idioma: &str, fuente: usize, v: &[Vista]) -> Frase {
    let y = if idioma == "en" { " and " } else if idioma == "pt" { " e " } else { " y " };
    let lado = |cual: fn(&(usize, usize)) -> usize, pagina: Option<i64>| {
        let cifras: Vec<&str> = v.iter().map(|(c, l)| c.valores[cual(l)].as_str()).collect();
        format!("{}{}", cifras.join(y), pagina.map(|p| format!(" (p. {p})")).unwrap_or_default())
    };
    let (pa, pb) = paginas(&v[0]);
    let (a, b) = (lado(|l| l.0, pa), lado(|l| l.1, pb));
    let texto = match idioma {
        "en" => format!("This paper does not agree with itself: it gives {a}, and also {b} [{fuente}]. Check it before citing."),
        "pt" => format!("Este artigo não coincide consigo mesmo: dá {a}, e também {b} [{fuente}]. Verifique antes de citar."),
        _ => format!("Este artículo no coincide consigo mismo: da {a}, y también {b} [{fuente}]. Míralo antes de citarlo."),
    };
    Frase { texto, estado: "aviso".into(), citas: vec![fuente], ..Default::default() }
}

/// ¿Es uno de estos avisos? Al juntar las partes de una pregunta, se queda.
pub(crate) fn es(t: &str) -> bool {
    ["no coincide consigo mismo", "does not agree with itself", "não coincide consigo mesmo"].iter().any(|x| t.contains(x))
}

/// Detrás de la frase que da la cifra va la otra que da el mismo artículo.
pub(super) async fn avisar(app: &Arc<App>, ctx: &Contexto, v: &mut Vec<Frase>) -> Res<()> {
    let doc = |f: &Frase| f.apoyo.as_ref().and_then(|a| Some(ctx.fuentes.get(a.fuente.checked_sub(1)?)?.pasaje.doc_id));
    let suyas = |f: &Frase| !f.quitada && !f.de_otros && f.estado == Veredicto::Respalda.id() && !cifras(&f.texto).is_empty();
    let docs: BTreeSet<i64> = v.iter().filter(|f| suyas(f)).filter_map(doc).collect();
    if docs.is_empty() || docs.len() > ARTICULOS {
        return Ok(());
    }
    let suyo: BTreeMap<i64, Vec<Contradiccion>> = app.bd(move |c| docs.into_iter().map(|d| Ok((d, interna::de_documento(c, d)?))).collect::<Res<_>>()).await?;
    let mut dichas = BTreeSet::new();
    let mut i = 0;
    while i < v.len() {
        let mut vistas: Vec<Vista> = vec![];
        if let Some(d) = doc(&v[i]).filter(|_| suyas(&v[i])) {
            for (k, c) in suyo.get(&d).into_iter().flatten().enumerate() {
                if let Some(lados) = el_otro_lado(&v[i], c).filter(|_| dichas.insert((d, k))) {
                    vistas.push((c, lados));
                }
            }
        }
        let fuente = v[i].apoyo.as_ref().map_or(1, |a| a.fuente);
        let nuevos: Vec<Frase> = vistas.chunk_by(|a, b| paginas(a) == paginas(b)).map(|x| aviso(ctx.idioma, fuente, x)).collect();
        let n = nuevos.len();
        v.splice(i + 1..i + 1, nuevos);
        i += n + 1;
    }
    Ok(())
}

#[cfg(test)]
mod pruebas {
    use super::*;
    use crate::preguntar::{resto, Apoyo};
    use crate::repaso::interna::Lado;

    fn lado(frase: &str, pagina: i64) -> Lado {
        Lado { frase: frase.into(), texto: String::new(), pagina: Some(pagina) }
    }

    fn frase(t: &str, apoyo: &str) -> Frase {
        Frase { texto: t.into(), estado: "respalda".into(), citas: vec![1], apoyo: Some(Apoyo { fuente: 1, texto: apoyo.into() }), ..Default::default() }
    }

    #[test]
    fn se_dice_la_otra_cifra() {
        let (a, b) = ("La muestra estuvo conformada por 107 participantes (M= 34.33; DE= 10.64).", "Se recolectaron 107 casos, entre los 30 y 45 años (M= 35.90; DE= 4.90).");
        let c = Contradiccion { clase: "edad", n: Some(107), valores: vec!["34.33".into(), "35.90".into()], sale: String::new(), lados: vec![lado(a, 1), lado(b, 6)] };
        let f = frase("La edad media de los participantes fue de 34,33 años [1].", a);
        assert_eq!(el_otro_lado(&f, &c), Some((0, 1)));
        let x = aviso("es", 1, &[(&c, (0, 1))]);
        assert_eq!(x.texto, "Este artículo no coincide consigo mismo: da 34.33 (p. 1), y también 35.90 (p. 6) [1]. Míralo antes de citarlo.");
        assert!(["es", "en", "pt"].iter().map(|i| aviso(i, 1, &[(&c, (0, 1))]).texto).all(|t| es(&t) && !resto::dice_que_falta(&t)), "no es que falte nada");
        let de = Contradiccion { clase: "desviacion", valores: vec!["10.64".into(), "4.90".into()], ..c.clone() };
        assert!(aviso("es", 1, &[(&c, (0, 1)), (&de, (0, 1))]).texto.contains("da 34.33 y 10.64 (p. 1), y también 35.90 y 4.90 (p. 6) [1]"));
        // ya da las dos, no habla de la edad, o la cifra es de otra frase
        assert_eq!(el_otro_lado(&frase("La edad media es 34.33 en el resumen y 35.90 en el método [1].", &format!("{a} {b}")), &c), None);
        assert_eq!(el_otro_lado(&frase("La puntuación fue de 34.33 [1].", a), &c), None);
        assert_eq!(el_otro_lado(&frase("La edad media fue de 34.33 años [1].", "El apoyo es otra frase del artículo."), &c), None);
        let r = Contradiccion { clase: "rango", valores: vec!["50–101".into(), "28–101".into()], ..c };
        assert_eq!(el_otro_lado(&frase("Participaron 8351 adultos de 50 a 101 años [1].", "N = 8351; range: 50–101; 60 % female"), &r), Some((0, 1)));
    }
}
