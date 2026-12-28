//! Un artículo sobre algo cercano puede dar la respuesta en una sola frase de sus resultados: «higher PiL was very modestly
//! correlated with younger age», en un estudio sobre demencia. Antes de dejarlo entre los que solo se acercan, se miran las frases
//! de todo el artículo que nombran a la vez las cosas de la pregunta.
use super::*;
use regex::Regex;
use std::sync::OnceLock;

/// Cuántos artículos se vuelven a mirar, y cuántas frases de cada uno se le enseñan al modelo.
pub(super) const ARTICULOS: usize = 10;
const FRASES: usize = 8;

// Darle 24 frases y que eligiera le hacía contar otra vez el tema del artículo. Que diga qué relaciona cada una, y escoge el programa.
const QUE_RELACIONA: &str = "Te doy FRASES numeradas de un artículo científico. Para cada una, escribe qué resultado da:
- n: el número de la frase.
- a_que: lo que se midió y resulta distinto, igual o asociado. Con las palabras del texto, corto y sin cifras.
- b_segun: la lista de todo aquello según lo cual cambia, se compara o se asocia: otras variables, unos grupos, el paso del tiempo o de los años, un tratamiento. Con las palabras del texto, corto y sin cifras. Vacía si la frase no da un resultado.
No cuentes de quiénes era la muestra, en qué momento se midió ni por qué se ajustó.";

// Ya se ha comprobado que las frases son de eso. Sin decírselo, ante «very modestly correlated (ρ = −0.07)» contestaba que no había nada.
const NOTA: &str = "\n(Las frases de abajo ya se comprobaron: relacionan «UNA» con «OTRA». Elige las que lo hacen y cuenta en el resumen SOLO ese resultado, con su cifra si la hay. Una correlación pequeña también es una respuesta. No añadas nada más.)";
// Con tres cosas no se puede comprobar así: se le dan todas y elige él.
const NOTA_DE_PASO: &str = "\n(De este artículo ya se leyó otra cosa: «DICE». Mira si alguna de las frases de abajo contesta la PREGUNTA aunque sea de paso: una correlación, una comparación entre grupos o un cambio con el tiempo. Que un análisis se ajuste o se controle por una cosa no dice nada de esa cosa.)";

fn nota(dice: &str, cosas: &[String]) -> String {
    match cosas {
        [a, b] => NOTA.replace("UNA", a).replace("OTRA", b),
        _ => NOTA_DE_PASO.replace("DICE", &dice.chars().take(300).collect::<String>()),
    }
}

/// «purpose in life (PiL)»: desde ahí el artículo lo llama PiL.
pub(super) fn siglas(llano: &str, nombres: &[String]) -> Vec<String> {
    let de = |n: &String| {
        let i = llano.find(&format!("{n} ("))? + n.len() + 2;
        let s = &llano[i..i + llano[i..].find(')')?];
        (2..=6).contains(&s.len()).then(|| s.to_string()).filter(|s| s.chars().all(char::is_alphanumeric))
    };
    nombres.iter().filter_map(de).collect()
}

/// El análisis se ajustó por eso: la frase lo nombra, pero no dice nada de ello.
fn solo_ajusta(f: &str) -> bool {
    static RE: OnceLock<Regex> = OnceLock::new();
    RE.get_or_init(|| Regex::new(r"\b((adjust|control|account)\w* for|covari\w+|ajust\w+ (por|para)|control\w+ (por|para|el|la))\b").expect("patrón")).is_match(f)
}

/// Cuenta una relación o una diferencia, no solo nombra.
fn relaciona(f: &str) -> bool {
    static RE: OnceLock<Regex> = OnceLock::new();
    RE.get_or_init(|| Regex::new(r"\b(correlat|associat|relate|differ|increas|decreas|declin|higher|lower|greater|older|younger|predict|vary|varie|chang|asocia|correlac|relacion|difer|difir|aument|incrementa|dismin|descend|mayor|menor|predic|vari[ao]|cambi)\w*").expect("patrón")).is_match(f)
}

/// De qué trata el artículo aparte de lo que se pregunta: las palabras de su título que no son de esas cosas.
fn otros_temas(titulo: &str, cosas: &[Vec<String>]) -> Vec<String> {
    const GENERICAS: &[&str] = &["estud", "study", "studi", "anali", "relac", "relat", "betwe", "entre", "adult", "perso", "peopl", "efect", "effec", "sampl", "muest", "assoc", "asoci", "among", "sobre"];
    let raiz = |w: &str| w.chars().take(6).collect::<String>();
    let suyas: Vec<String> = cosas.iter().flatten().flat_map(|n| texto::normalizar(n).split(|c: char| !c.is_alphanumeric()).map(raiz).collect::<Vec<_>>()).collect();
    let t = texto::normalizar(titulo);
    let mut v: Vec<String> = t.split(|c: char| !c.is_alphabetic()).filter(|w| w.chars().count() >= 5 && !GENERICAS.iter().any(|g| w.starts_with(g))).map(raiz).filter(|r| !suyas.contains(r)).collect();
    v.dedup();
    v
}

struct Candidata<'a> {
    frase: Numerada<'a>,
    /// Con la de delante, si ahí está el nombre de una de las cosas: «It declined between the ages of 52 and 70».
    entera: String,
}

/// Las frases que nombran todas las cosas, ellas solas o con la de delante. Las primeras, las que cuentan un resultado sobre ellas y no
/// sobre el tema del artículo.
fn candidatas<'a>(todos: &'a [Pasaje], titulo: &str, cosas: &[Vec<String>], ya: &[Literal]) -> Vec<Candidata<'a>> {
    if cosas.len() < 2 {
        return vec![];
    }
    let temas = otros_temas(titulo, cosas);
    let nombra = |f: &str| cosas.iter().map(|c| palabras::nombra(f, std::slice::from_ref(c))).collect::<Vec<_>>();
    let mut v: Vec<(i32, usize, Candidata)> = vec![];
    let mut delante = (0, vec![false; cosas.len()], String::new());
    for f in numerar(todos, &[]) {
        let suyas = nombra(&f.texto);
        let sola = suyas.iter().all(|x| *x);
        let juntas = f.pasaje.id == delante.0 && suyas.iter().any(|x| *x) && suyas.iter().zip(&delante.1).all(|(a, b)| *a || *b);
        let antes = std::mem::replace(&mut delante, (f.pasaje.id, suyas, f.texto.clone())).2;
        if !(sola || juntas) || ya.iter().any(|l| l.texto == f.texto) {
            continue;
        }
        let llana = texto::normalizar(&f.texto);
        let palabra = |t: &String| llana.split(|c: char| !c.is_alphanumeric()).any(|w| w.starts_with(t.as_str()));
        let puntos = i32::from(relaciona(&llana)) * 2 + i32::from(f.pasaje.seccion == "Resultados") * 2 + i32::from(llana.contains(|c: char| c.is_ascii_digit()))
            - i32::from(juntas && !sola)
            - i32::from(temas.iter().any(palabra)) * 2
            - i32::from(solo_ajusta(&llana)) * 3
            - i32::from(ajena::es_ajena(&f.texto, &f.pasaje.seccion)) * 3;
        if puntos >= 1 {
            let entera = if sola { f.texto.clone() } else { format!("{antes} {}", f.texto) };
            v.push((puntos, v.len(), Candidata { frase: f, entera }));
        }
    }
    v.sort_by_key(|x| (std::cmp::Reverse(x.0), x.1));
    v.truncate(FRASES);
    v.into_iter().map(|x| x.2).collect()
}

/// «There were no differences in age, ethnicity or purpose in life»: compara dos grupos, no la edad con el propósito.
fn compara_grupos(f: &str) -> bool {
    static RE: OnceLock<Regex> = OnceLock::new();
    RE.get_or_init(|| Regex::new(r"\b(differences?|differ(ed|s)?|diferencias?|difer(en|ian|ieron)|difir(io|ieron)) (in|en)\b").expect("patrón")).is_match(f)
}

/// ¿Habla de una relación entre las dos cosas?
pub(super) fn las_une(dice: &str, cosas: &[Vec<String>]) -> bool {
    let llano = texto::normalizar(dice);
    cosas.len() == 2 && cosas.iter().all(|c| dos::la_nombra(dice, c)) && relaciona(&llano) && !solo_ajusta(&llano)
}

/// ¿Lo que relaciona la frase es lo que se pregunta? A veces el modelo pone una sola de las cosas («edad y estudios») y calla la otra.
fn es_esa(a_que: &str, b_segun: &[String], entera: &str, cosas: &[Vec<String>]) -> bool {
    let [a, b] = cosas else { return true };
    if !b_segun.is_empty() {
        return b_segun.iter().any(|s| responde::son_esas(&[(a_que.to_string(), s.clone())], cosas));
    }
    let (x, y) = (dos::la_nombra(a_que, a), dos::la_nombra(a_que, b));
    x != y && las_une(entera, cosas) && !compara_grupos(&texto::normalizar(entera))
}

impl Lector<'_> {
    /// Con el resumen entre otros veinte trozos, a veces el modelo no elegía ninguna frase aunque el resumen contestara.
    pub(super) async fn solo_su_resumen(&self, d: &Documento, pide: &partes::Pide, lecturas: &[(usize, Vec<Pasaje>)]) -> Res<Leido> {
        let id = d.id;
        let resumen = del_resumen(self.app.bd(move |c| Ok(biblioteca::pasajes_de(c, id)?)).await?, &d.resumen);
        let mut junto = Leido::Nada(vec![]);
        for (parte, _) in lecturas {
            let mut uno = leer(self.ia, &pide.todo[*parte].pregunta, self.idioma, d, numerar(&resumen, &[]), "").await.map_err(crate::util::externo)?;
            if let Leido::Aporta(a) = &mut uno {
                a.dichos = vec![Dicho::de(*parte, a)];
            }
            junto = junto.unir(uno);
        }
        Ok(junto)
    }

    async fn las_que_son<'a>(&self, v: Vec<Candidata<'a>>, cosas: &[Vec<String>]) -> Result<Vec<Numerada<'a>>, String> {
        if v.is_empty() || cosas.len() != 2 {
            return Ok(v.into_iter().map(|x| x.frase).collect());
        }
        let lista: Vec<String> = v.iter().enumerate().map(|(i, x)| format!("[{}] {}", i + 1, x.entera.chars().take(700).collect::<String>())).collect();
        let suya = json!({"type": "object", "required": ["n", "a_que", "b_segun"], "properties": {"n": {"type": "integer"}, "a_que": {"type": "string"}, "b_segun": {"type": "array", "maxItems": 5, "items": {"type": "string"}}}});
        let forma = json!({"type": "object", "required": ["frases"], "properties": {"frases": {"type": "array", "minItems": 1, "maxItems": v.len(), "items": suya}}});
        let r = match self.ia.json_con_forma(QUE_RELACIONA, &lista.join("\n"), 100 + 80 * v.len() as u32, forma).await {
            Err(e) if e == SIN_FORMATO => return Ok(vec![]),
            r => r?,
        };
        let suyas: Vec<usize> = r["frases"].as_array().into_iter().flatten().filter_map(|x| {
            let i = (x["n"].as_u64()? as usize).checked_sub(1)?;
            let segun: Vec<String> = x["b_segun"].as_array().into_iter().flatten().filter_map(|s| s.as_str()).filter(|s| !s.trim().is_empty()).map(String::from).collect();
            es_esa(x["a_que"].as_str()?, &segun, &v.get(i)?.entera, cosas).then_some(i)
        }).collect();
        Ok(v.into_iter().enumerate().filter(|(i, _)| suyas.contains(i)).map(|x| x.1.frase).collect())
    }

    /// Lo leído no contesta ninguna de estas partes de la pregunta: ¿y alguna otra frase del artículo?
    pub(super) async fn otra_mirada(&mut self, pide: &partes::Pide, docs: &[Documento], a: &Aporte, partes: &[usize]) -> Result<Option<Aporte>, String> {
        let Some(d) = docs.iter().find(|d| d.id == a.doc_id) else { return Ok(None) };
        let id = d.id;
        let todos = self.app.bd(move |c| Ok(biblioteca::pasajes_de(c, id)?)).await.unwrap_or_default();
        let dice = a.dicho();
        let entero = texto::normalizar(&todos.iter().map(|p| p.texto.as_str()).collect::<Vec<_>>().join(" "));
        for &parte in partes {
            let pregunta = &pide.todo[parte].pregunta;
            let nombradas = self.nombres.cosas(self.ia, pregunta).await?;
            let cosas: Vec<Vec<String>> = self.cosas_de(pregunta).await?.into_iter().map(|n| siglas(&entero, &n).into_iter().chain(n).collect()).collect();
            let fs = self.las_que_son(candidatas(&todos, &d.titulo, &cosas, &a.frases), &cosas).await?;
            if fs.is_empty() {
                continue;
            }
            let Leido::Aporta(mut b) = leer(self.ia, pregunta, self.idioma, d, fs, &nota(&dice, &nombradas)).await? else { continue };
            b.dichos = vec![Dicho::de(parte, &b)];
            // a «mayor sentido de vida, menor edad (ρ = −0.07)» el modelo decía que no contesta si cambia con la edad
            if las_une(&b.dichos[0].texto, &cosas) || self.contesta(pregunta, &b, false).await? {
                return Ok(Some(*b));
            }
        }
        Ok(None)
    }
}

#[cfg(test)]
mod pruebas {
    use super::*;

    fn p(id: i64, seccion: &str, texto: &str) -> Pasaje {
        Pasaje { id, doc_id: 1, titulo: String::new(), autores: String::new(), anio: None, pagina: Some(1), seccion: seccion.into(), texto: texto.into(), saltos: vec![] }
    }

    #[test]
    fn la_frase_de_paso_que_contesta() {
        let v = [
            p(1, "Resumen", "We studied purpose in life (PiL) and cognitive impairment in adults. People with higher PiL had a lower risk after adjusting for age and sex."),
            p(2, "Resultados", "Overall, higher PiL was very modestly correlated with younger age (rho = -0.07). The hazard was lower in the highest tertile of the sample."),
            p(3, "Resultados", "Purpose in life was measured three times during the follow-up. It declined slightly between the ages of 52 and 70 years."),
        ];
        let cosas = [vec!["sentido de la vida".to_string(), "purpose in life".into(), "pil".into()], vec!["edad".to_string(), "age".into()]];
        let f = |ya: &[Literal], n: usize| candidatas(&v, "Life purpose lowers risk for cognitive impairment", &cosas[..n], ya).into_iter().map(|x| x.entera).collect::<Vec<_>>();
        let todas = f(&[], 2);
        assert!(todas[0].contains("rho") && todas.iter().any(|x| x.starts_with("Purpose in life was measured") && x.contains("It declined")), "{todas:?}");
        assert!(!todas.iter().any(|x| x.contains("tertile")), "{todas:?}");
        let ya = [Literal { texto: todas[0].clone(), ..Default::default() }];
        assert!(!f(&ya, 2).iter().any(|x| x.contains("rho")), "la que ya se leyó no se repite");
        assert!(f(&[], 1).is_empty(), "con una sola cosa no hay relación que buscar");
        assert!(solo_ajusta("after adjusting for age") && solo_ajusta("ajustado por edad") && !solo_ajusta("correlated with age"));
    }

    #[test]
    fn la_frase_que_relaciona_lo_que_se_pregunta() {
        let cosas = [vec!["sentido de la vida".to_string(), "purpose in life".into(), "propósito en la vida".into(), "pil".into()], vec!["edad".to_string(), "age".into()]];
        let es = |a: &str, b: &[&str], f: &str| es_esa(a, &b.iter().map(|x| x.to_string()).collect::<Vec<_>>(), f, &cosas);
        assert!(es("higher PiL", &["educational levels", "younger baseline age"], ""));
        assert!(es("educational levels y baseline age", &[], "higher PiL was very modestly correlated with younger baseline age"));
        assert!(!es("onset age for cognitive impairment", &["highest and lowest PiL tertile groups"], ""));
        assert!(!es("edad, etnicidad o propósito de vida", &[], "There were no differences in age, ethnicity or purpose in life"));
        assert!(!es("age", &[], "There were no differences in age, ethnicity or purpose in life"));
        assert!(las_une("Un propósito en la vida más alto se correlacionó con una edad más joven (ρ = −0.07).", &cosas));
        assert!(!las_une("Un propósito en la vida más alto se asoció con menos demencia, tras ajustar por edad.", &cosas));
        assert!(!es("la disminución del propósito", &["individuos con demencia"], ""));
    }
}
