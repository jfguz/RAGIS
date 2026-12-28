//! Lo que `hayagriva` no escribe bien en todos los estilos: libros con editores, tesis, informes y restos de puntuación.
use crate::formatos::{self, y_ante, Referencia};
use hayagriva::types::{Date, EntryType, FormatString, Person, PersonRole, PersonsWithRoles, Publisher};

/// Con estos, un libro sin autores pierde el nombre o el año, o lo escribe al revés: sus editores van como autores y la
/// marca se pone aquí.
const EDITORES_COMO_AUTORES: &[&str] = &["vancouver", "chicago", "chicago-notas", "iso690", "nature"];

/// Con estos, un trabajo de unas actas sale como un «special issue» inventado o pierde el nombre de las actas. Sus manuales lo
/// citan como un capítulo.
const ACTAS_COMO_LIBRO: &[&str] = &["chicago", "chicago-notas", "mla", "abnt"];
/// «de la Cruz J», no «Cruz J de la» (Citing Medicine, cap. 1).
const PARTICULA_DELANTE: &[&str] = &["vancouver", "bmj", "lancet", "plos", "nature", "cell", "frontiers", "mdpi"];

/// Como se le pasa a la biblioteca que escribe los estilos.
pub(super) fn preparada(r: &Referencia, estilo: &str) -> Referencia {
    let mut r = r.clone();
    r.titulo = r.titulo.trim().trim_end_matches('.').to_string(); // el punto final lo pone el estilo
    // la primera edición no se dice; las demás, con su número y cada estilo lo escribe a su manera
    let e = formatos::edicion(&r.libro.edicion, true);
    let n: String = e.chars().take_while(char::is_ascii_digit).collect();
    r.libro.edicion = if e.is_empty() { e } else if n.is_empty() { r.libro.edicion } else { n };
    if editores_delante(&r, estilo) {
        r.autores = std::mem::take(&mut r.libro.editores);
    }
    if r.tipo == "conference" && !r.revista.trim().is_empty() && ACTAS_COMO_LIBRO.contains(&estilo) {
        r.tipo = "chapter".into();
    }
    r
}

fn editores_delante(r: &Referencia, estilo: &str) -> bool {
    EDITORES_COMO_AUTORES.contains(&estilo) && r.autores.trim().is_empty() && !r.firma().trim().is_empty()
}

/// En «Di Marco» o «De la Cruz» la partícula, con mayúscula, es parte del apellido: `hayagriva` la pasaría detrás del nombre
/// («Marco, María Elisa Di»). Este signo ocupa el sitio del espacio y vuelve a serlo al escribir. Al ordenar va detrás de la
/// coma y delante de las letras: así «García, Zoe» queda antes que «García Pérez, Ana», y esta antes que «Garcías, Ana».
pub(super) const UNIDO: &str = "\u{2E31}";

fn con_apellido_entero(personas: &[Person], estilo: &str) -> Vec<Person> {
    let mut v = personas.to_vec();
    for p in v.iter_mut() {
        // «De la Cruz» llega ya partido: «De la» y «Cruz»
        if let Some(antes) = p.prefix.take_if(|x| x.starts_with(char::is_uppercase)) {
            p.name = format!("{} {}", antes.trim(), p.name);
        }
        if let Some(antes) = p.prefix.take_if(|_| PARTICULA_DELANTE.contains(&estilo)) {
            p.name = format!("{} {}", antes.trim(), p.name).replace(' ', UNIDO);
        }
        if p.given_name.is_some() && p.name.starts_with(char::is_uppercase) {
            p.name = p.name.replace(' ', UNIDO);
        }
        while let Some(i) = p.name_particle().map(str::len).filter(|_| p.name.starts_with(char::is_uppercase)) {
            p.name.replace_range(i..i + 1, UNIDO);
        }
    }
    v
}

/// La misma entrada con otra clave (la biblioteca no deja cambiarla) y con la universidad y el tipo de tesis donde los
/// buscan los estilos.
pub(super) fn con_clave(e: &hayagriva::Entry, clave: &str, r: &Referencia, estilo: &str, en: bool) -> hayagriva::Entry {
    let mut n = hayagriva::Entry::new(clave, *e.entry_type());
    n.set_parents(e.parents().to_vec());
    macro_rules! copiar { ($($leer:ident => $poner:ident),*) => { $(if let Some(x) = e.$leer() { n.$poner(x.to_owned()); })* } }
    copiar!(title => set_title, date => set_date, publisher => set_publisher, volume => set_volume, issue => set_issue, page_range => set_page_range, edition => set_edition);
    if let Some(a) = e.authors() {
        n.set_authors(con_apellido_entero(a, estilo));
    }
    if let Some(a) = e.editors() {
        n.set_editors(con_apellido_entero(a, estilo));
    }
    if matches!(r.tipo.as_str(), "thesis" | "report") {
        // el informe que no dice de qué clase es saldría como «technical report»
        let genero = if r.tipo == "thesis" { formatos::genero(&r.libro.genero, en) } else { r.libro.genero.clone() };
        if !genero.is_empty() {
            n.set_genre(FormatString::from(genero));
        }
        if !r.revista.trim().is_empty() && !formatos::es_quien_firma(&r.revista, r) {
            n.set_publisher(Publisher::new(Some(FormatString::from(r.revista.trim().to_string())), (!r.libro.lugar.is_empty()).then(|| FormatString::from(r.libro.lugar.clone()))));
        }
    }
    if !r.libro.traductores.trim().is_empty() {
        let v: Vec<Person> = r.libro.traductores.split(';').map(str::trim).filter(|a| !a.is_empty()).map(persona).collect();
        n.set_affiliated(vec![PersonsWithRoles::new(con_apellido_entero(&v, estilo), PersonRole::Translator)]);
    }
    // sin el año de la edición, los demás estilos ponen el original en su sitio: «Paidós, 1934»
    if let Some(a) = anio_original(r).filter(|_| r.anio.is_some() || estilo.starts_with("apa")) {
        let mut original = hayagriva::Entry::new("original", EntryType::Original);
        original.set_date(Date::from_year(a));
        n.set_parents([e.parents(), &[original]].concat());
    }
    // «El Hombre En Busca De Sentido»: esas mayúsculas son de los títulos en inglés, aunque el texto lo esté
    if let (true, Ok(es)) = (en && matches!(crate::literatura::consulta::idioma(&r.titulo), "es" | "pt"), "es".parse()) {
        n.set_language(es);
    }
    if let Some(d) = e.doi() {
        n.set_doi(d.to_string());
    } else if let Some(u) = e.url() {
        n.set_url(u.clone());
    }
    n
}

/// La cifra con la que se le pasa el año original: «ca. 350 a. C.» → 350. Al escribir vuelve a ser lo que era.
pub(super) fn anio_original(r: &Referencia) -> Option<i32> {
    let t = r.original()?;
    t.chars().skip_while(|c| !c.is_ascii_digit()).take_while(char::is_ascii_digit).collect::<String>().parse().ok().filter(|a| *a < 3000)
}

fn persona(a: &str) -> Person {
    let (apellido, nombre) = match a.split_once(',') {
        Some((ap, no)) if !formatos::es_institucion(a) => (ap.trim().to_string(), Some(no.trim().to_string())),
        _ => (formatos::sin_marca(a), None),
    };
    Person { name: apellido, given_name: nombre, prefix: None, suffix: None, alias: None, comma_suffix: false }
}

/// Los editores de un capítulo cuando el estilo se los deja: «Batthyány A, Russo-Netzer P, eds. »
fn editores_sueltos(editores: &str) -> String {
    let v: Vec<String> = editores.split(';').map(str::trim).filter(|a| !a.is_empty()).map(|a| match a.split_once(',').filter(|_| !formatos::es_institucion(a)) {
        Some((ap, no)) => format!("{} {}", ap.trim(), no.split([' ', '-']).filter_map(|p| p.chars().next()).filter(|c| c.is_uppercase()).collect::<String>()),
        None => formatos::sin_marca(a),
    }).collect();
    format!("{}, {}. ", v.join(", "), if v.len() > 1 { "eds" } else { "ed" })
}

/// Espacios de más, la puntuación que sobra cuando a la obra le falta un dato, el libro repetido en los capítulos y los
/// editores que el estilo no puso.
pub(super) fn limpiar(t: &str, r: &Referencia, estilo: &str, en: bool, html: bool) -> String {
    let e = |x: &str| if html { formatos::esc(x) } else { x.to_string() };
    let mut t = t.split_whitespace().collect::<Vec<_>>().join(" ");
    for (a, b) in [(".. ", ". "), (",.", "."), (", ,", ","), (";.", "."), (",</em>.", "</em>."), ("..)", ".)"), (". . ", ". "), ("eds.A", "eds. A"), (". En. ", ". En: ")] {
        t = t.replace(a, b);
    }
    // la fecha sin mes de los estilos de NLM: «2006 ;53»
    if let Some(a) = r.anio {
        for z in [';', '.', ')', ','] {
            t = t.replacen(&format!("{a} {z}"), &format!("{a}{z}"), 1);
        }
    }
    // que falte el volumen no quiere decir que sea una «publicación anticipada»: eso no lo sabe nadie
    t = t.replace(". Published Online First: ", ". ").replace(", advance online publication", "").replace(". Advance online publication ", ". ").replace(". Advance online publication.", ".").replace(". Epub ahead of print ", " ").replace(", ahead of print", "");
    // ni que un artículo sin volumen sea un preprint
    if estilo == "harvard" && formatos::repositorio(r).is_none() && r.libro.genero != formatos::PREPRINT {
        t = t.replacen(" [Preprint]", "", 1);
    }
    if estilo == "chicago" {
        t = t.replacen(&format!("{} : ", e(r.volumen.trim())), &format!("{}: ", e(r.volumen.trim())), 1);
    }
    let (doi, enlace) = (e(&format!("https://doi.org/{}", r.doi)), e(&formatos::enlace_doi(&r.doi)));
    if doi != enlace {
        t = t.replace(&doi, &enlace);
    }
    if let ("vancouver", Some(donde)) = (estilo, formatos::repositorio(r)) {
        t = t.replacen(&format!("{donde}</em>. "), &format!("{donde}</em> [preprint]. "), 1).replacen(&format!("{donde}. "), &format!("{donde} [preprint]. "), 1);
    }
    if estilo.starts_with("iso690") {
        // «3.» a secas no dice que es la edición; la numérica viene con los espacios del francés
        let n = formatos::edicion(&r.libro.edicion, en);
        let cifra: String = n.chars().take_while(char::is_ascii_digit).collect();
        if !cifra.is_empty() {
            t = t.replacen(&format!(". {cifra}. "), &format!(". {n} "), 1);
        }
        t = t.replacen(". In : ", ". In: ", 1);
        let lugar = e(r.libro.lugar.trim());
        if !lugar.is_empty() {
            t = t.replacen(&format!("{lugar} : "), &format!("{lugar}: "), 1);
        }
    }
    if estilo.starts_with("iso690") && !en {
        // la definición de la norma solo está en inglés
        for (a, b) in [(". Online. ", ". En línea. "), (" Available from: ", " Disponible en: "), (". In: ", ". En: "), ("[no date]", "[sin fecha]")] {
            t = t.replace(a, b);
        }
    }
    if estilo == "frontiers" {
        let titulo = e(r.titulo.trim().trim_end_matches('.'));
        t = t.replacen(&format!("{titulo}., "), &format!("{titulo}, "), 1).replace(", ed.", ", ed. ").replace(", eds.", ", eds. ").replace("  ", " ");
    }
    t = super::traductores::poner(t, r, estilo, en, html);
    let genero = &r.libro.genero;
    if !genero.is_empty() {
        t = t.replace(&format!("{} thesis", e(genero)), &e(genero));
    }
    if r.es_parte() && !r.revista.is_empty() {
        let libro = e(&r.revista);
        for (a, z) in [("", ""), ("<em>", "</em>")] {
            for sep in [": ", ", ", ". "] {
                t = t.replace(&format!("{a}{libro}{z}{sep}{a}{libro}{z}"), &format!("{a}{libro}{z}")).replace(&format!("{a}{libro}{sep}{libro}{z}"), &format!("{a}{libro}{z}"));
            }
            // Chicago con notas: «en Hitos, en Hitos, ed. A. Leyte»
            for c in ["en", "in", "em"] {
                let uno = format!("{c} {a}{libro}{z}");
                t = t.replacen(&format!("{uno}, {uno}"), &uno, 1);
            }
            // MLA lo repite al final
            if let Some(corto) = t.strip_suffix(&format!(" {a}{libro}{z}.")).filter(|x| x.contains(&libro)) {
                t = corto.to_string();
            }
            // y Chicago, detrás de la edición o de los editores
            let otra = format!(", {a}{libro}{z}");
            if let Some(p) = t.find(&libro).map(|p| p + libro.len()).filter(|p| t[*p..].contains(&otra)) {
                t = format!("{}{}", &t[..p], t[p..].replacen(&otra, "", 1));
            }
        }
        // AMA no dice quién editó el libro
        let primero = e(&formatos::apellido_cita(r.libro.editores.split(';').next().unwrap_or("")));
        if !primero.is_empty() && !t.to_lowercase().contains(&primero.to_lowercase()) {
            let cursiva = format!("<em>{libro}</em>");
            let sitio = if t.contains(&cursiva) { cursiva } else { libro };
            t = t.replacen(&sitio, &format!("{}{sitio}", e(&editores_sueltos(&r.libro.editores))), 1);
        }
    }
    if editores_delante(r, estilo) {
        t = con_marca(t, r, estilo, html);
    }
    t
}

/// El año que el estilo se deja: ABNT, el de los capítulos y la letra («2020b») de todo lo que no es un libro.
pub(super) fn con_anio(t: String, anio: Option<i64>, letra: Option<&str>) -> String {
    let Some(a) = anio.map(|a| a.to_string()) else { return t };
    if !t.contains(&a) {
        return t.replacen("[S.l.: S.n.].", &format!("[S.l.: S.n.], {a}."), 1).replacen("[sin fecha]", &a, 1).replacen("[no date]", &a, 1);
    }
    match letra.filter(|l| !t.contains(&format!("{a}{l}"))).zip(t.rfind(&a)) {
        Some((l, p)) => format!("{}{l}{}", &t[..p + a.len()], &t[p + a.len()..]),
        None => t,
    }
}

/// La cita de una obra que no firma nadie. Springer la deja en «(2020)»; y dentro de la frase, «(«La vejez en el sur», 2020)»
/// es «La vejez en el sur» (2020).
pub(super) fn con_titulo(v: &mut [super::Trozo], r: &Referencia, en_la_frase: bool) {
    static FECHA: std::sync::OnceLock<regex::Regex> = std::sync::OnceLock::new();
    let fecha = FECHA.get_or_init(|| regex::Regex::new(r"^(.*?),?([”»]?),? ((?:\d{4}|s\. f\.|n\.d\.)[^)]*)\)$").expect("expresión fija"));
    if !v.first().is_some_and(|x| x.texto.starts_with('(')) {
        return;
    }
    if !super::plano(v).chars().any(char::is_alphabetic) {
        let corta = formatos::cita_corta(r);
        let titulo = corta.trim_start_matches('(').rsplit_once(", ").map_or("", |x| x.0);
        v[0].texto.insert_str(1, &format!("{titulo} "));
    }
    if !en_la_frase {
        return;
    }
    v[0].texto.remove(0);
    let Some(u) = v.last_mut() else { return };
    if fecha.is_match(&u.texto) {
        u.texto = fecha.replace(&u.texto, "$1$2 ($3)").into_owned();
    } else if u.texto.ends_with(')') {
        u.texto.pop();
    }
}

/// En una nota, «en Hitos, Hitos, ed. Arturo Leyte» → «en Hitos, ed. Arturo Leyte».
pub(super) fn sin_repetir(v: &mut Vec<super::Trozo>, libro: &str) {
    let es = |x: &super::Trozo| !libro.is_empty() && x.texto.trim() == libro;
    let Some(i) = v.iter().position(es) else { return };
    let solo_comas = |x: &super::Trozo| x.texto.chars().all(|c| c == ',' || c == ' ');
    if let Some(j) = (i + 1..v.len()).find(|&j| !solo_comas(&v[j])).filter(|&j| es(&v[j])) {
        v.drain(i + 1..=j);
    }
}

/// «Diener E, Oishi S. Handbook…» → «Diener E, Oishi S, eds. Handbook…»: la marca va detrás de los nombres, que acaban donde
/// empieza el año o el título.
fn con_marca(t: String, r: &Referencia, estilo: &str, html: bool) -> String {
    let titulo = r.titulo.trim().trim_end_matches('.');
    let titulo = if html { formatos::esc(titulo) } else { titulo.to_string() };
    let anio = r.anio.map(|a| a.to_string()).unwrap_or_else(|| titulo.clone());
    let Some(fin) = [t.find(&titulo), t.find(&anio)].into_iter().flatten().min().filter(|f| *f > 0) else { return t };
    let fin = t[..fin].strip_suffix("<em>").map_or(fin, str::len);
    let nombres = t[..fin].trim_end_matches([' ', ',', '.', '«', '“', '"']);
    // «Oishi, S.»: ese punto es de la inicial
    let nombres = if estilo == "nature" && t[nombres.len()..].starts_with('.') && nombres.chars().rev().nth(1).is_some_and(|c| !c.is_alphanumeric()) { &t[..nombres.len() + 1] } else { nombres };
    let varios = r.libro.editores.split(';').filter(|x| !x.trim().is_empty()).count() > 1;
    let marca = match (estilo, varios) {
        ("iso690" | "nature", true) => " (eds.)",
        ("iso690" | "nature", false) => " (ed.)",
        (_, true) => ", eds.",
        _ => ", ed.",
    };
    let resto = &t[nombres.len()..];
    let resto = if marca.ends_with('.') { resto.strip_prefix('.').unwrap_or(resto) } else { resto };
    format!("{nombres}{marca}{}{resto}", if resto.starts_with([' ', ',', '.']) { "" } else { " " })
}

fn limpio(x: &str, en: bool) -> String {
    crate::texto::clave_de_orden(x, en).chars().filter(|c| c.is_alphanumeric() || *c == ' ').collect::<String>().split_whitespace().collect::<Vec<_>>().join(" ")
}

/// El título, para ordenar por él.
pub(super) fn sin_articulo(titulo: &str, en: bool) -> String {
    let t = limpio(titulo, en);
    ["el ", "la ", "los ", "las ", "un ", "una ", "the ", "a ", "an "].iter().find_map(|a| t.strip_prefix(a)).unwrap_or(&t).to_string()
}

/// Por qué obra va antes en APA 7 (9.44 a 9.48): apellido e iniciales de cada persona, una detrás de otra; quien firma solo,
/// antes que con otros; después, las que no tienen fecha, el año y, al final, las que están en prensa.
pub(super) fn orden_apa(r: &Referencia, en: bool) -> (Vec<String>, i64) {
    // el apellido entero va antes que las iniciales: «García, Z.» y después «García Pérez, A.»
    let uno = |a: &str| formatos::autor_apa(a).splitn(2, ',').map(|x| limpio(x, en)).collect::<Vec<_>>().join("\u{1}");
    let mut v: Vec<String> = r.firma().split(';').map(str::trim).filter(|a| !a.is_empty()).map(uno).collect();
    if v.is_empty() {
        v.push(sin_articulo(&r.titulo, en));
    }
    (v, r.anio.unwrap_or(if r.en_prensa() { i64::MAX } else { 0 }))
}

/// El año original como lo escribió la persona: «[350] 1995» → «[ca. 350 a. C.] 1995».
pub(super) fn con_original(t: String, r: &Referencia, en: bool) -> String {
    let (Some(o), Some(n)) = (r.original_en(en), anio_original(r)) else { return t };
    if o == n.to_string() || !t.contains(&n.to_string()) {
        return t;
    }
    // los años de antes del mil llevan su era
    let e = regex::Regex::new(&format!(r"([\[(/ ]|^){n}(?:[ \u{{a0}}]?(?:d\.[ \u{{a0}}]?C\.|AD|C\.?E\.?))?([\])/. ;:,])")).expect("expresión fija");
    e.replace(&t, |m: &regex::Captures| format!("{}{o}{}", &m[1], &m[2])).into_owned()
}

/// «&» es para el paréntesis: dentro de la frase los nombres se unen con la palabra (APA 7, 8.17). El de una institución
/// («Smith & Nephew») es de su nombre y se queda.
pub(crate) fn en_la_frase(t: &str, r: &Referencia, en: bool) -> String {
    let v: Vec<String> = r.firma().split(';').map(str::trim).filter(|a| !a.is_empty()).map(formatos::apellido_cita).collect();
    let Some(z) = v.last().filter(|_| v.len() > 1) else { return t.to_string() };
    let sitio = t.rfind(&format!(" & {z}")).or_else(|| t.rfind(" & ").filter(|_| !v.iter().any(|a| a.contains(" & "))));
    sitio.map_or_else(|| t.to_string(), |p| { let b = &t[p + 3..]; format!("{} {} {b}", &t[..p], if en { "and" } else { y_ante(b) }) })
}

/// «(Ana & Eva, 2001; Ana & Luz, 2002)» → «(Ana y Eva, 2001; Ana y Luz, 2002)». Solo entre los nombres, no en un título.
pub(super) fn con_y(t: String, r: &Referencia) -> String {
    let v: Vec<String> = r.firma().split(';').map(str::trim).filter(|a| !a.is_empty()).map(formatos::apellido_cita).collect();
    let Some(primero) = v.first().filter(|a| v.len() > 1 && !a.is_empty()) else { return t };
    let (mut hecho, mut queda) = (String::new(), t.as_str());
    // la misma primera firma puede estar en varias obras del paréntesis; y puede llevar su propio «&»: «Smith & Nephew»
    while let Some(p) = queda.find(primero.as_str()).map(|p| p + primero.len()) {
        hecho.push_str(&queda[..p]);
        queda = &queda[p..];
        let fin = queda.find(|c: char| c.is_ascii_digit() || c == ';').unwrap_or(queda.len());
        let nombres = &queda[..fin];
        if let Some((a, z)) = nombres.split_once(", & ").or_else(|| nombres.split_once(" & ")) {
            hecho.push_str(&format!("{a} {} {z}", y_ante(z)));
            queda = &queda[fin..];
        }
    }
    hecho + queda
}
