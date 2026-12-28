//! Las citas de vuelta al documento. Todo son cambios sobre el XML de partida: lo que no es una cita no se toca.
use super::campos::{es_lista, Campo, Llamada, Marcador, MARCA};
use super::{codigo, paquete, Documento, Estado, CUERPO, PIES};
use crate::citar::documento::{aplicar, con_letra, con_sangria, sin, tramos, Cambio};
use crate::convertir::{abrir_zip, de_zip};
use crate::estilos::{self, Estilo, Trozo};
use crate::word::xml as escapar;
use serde_json::json;
use std::collections::HashMap;

fn letra_xml(letra: &str) -> String {
    if letra.is_empty() { String::new() } else { format!("<w:rPr>{letra}</w:rPr>") }
}

/// Un campo entero de Word: su código, escondido, y lo que se lee.
pub(super) fn campo(codigo: &str, dentro: &str, letra: &str) -> String {
    let (abre, cierra) = puntas(codigo, letra);
    format!("{abre}{dentro}{cierra}")
}

fn puntas(codigo: &str, letra: &str) -> (String, String) {
    let l = letra_xml(letra);
    (
        format!("<w:r>{l}<w:fldChar w:fldCharType=\"begin\"/></w:r><w:r>{l}<w:instrText xml:space=\"preserve\">{}</w:instrText></w:r><w:r>{l}<w:fldChar w:fldCharType=\"separate\"/></w:r>", escapar(codigo)),
        format!("<w:r>{l}<w:fldChar w:fldCharType=\"end\"/></w:r>"),
    )
}

/// Un marcador oculto. Su nombre empieza por «_», que es como Word no lo enseña.
pub(super) fn marcador(clase: char, de: &str, id: &str, dentro: &str) -> String {
    format!("<w:bookmarkStart w:id=\"{id}\" w:name=\"{MARCA}{clase}_{de}\"/>{dentro}<w:bookmarkEnd w:id=\"{id}\"/>")
}

/// Una huella corta del nombre que se escribió, para saber después si la persona lo cambió.
pub(super) fn huella(nombre: &str) -> String {
    crate::util::sha256(nombre.trim().as_bytes())[..6].to_string()
}

/// «Soto (2020, p. 5)» → «Soto» y «(2020, p. 5)». En los estilos con número, `aparte`, el nombre va en el primer trozo.
pub(super) fn partir(mut v: Vec<Trozo>, aparte: bool) -> (Vec<Trozo>, Vec<Trozo>) {
    if aparte {
        let resto = v.split_off(1.min(v.len()));
        return (v, resto);
    }
    let todo = estilos::plano(&v);
    let mut hondo = 0i32;
    let corte = todo.trim_end().ends_with([')', ']']).then(|| {
        todo.char_indices().rev().find_map(|(i, c)| {
            hondo += match c {
                ')' | ']' => 1,
                '(' | '[' => -1,
                _ => 0,
            };
            (hondo == 0 && "([".contains(c)).then_some(i)
        })
    });
    let mut corte = corte.flatten().unwrap_or(todo.len());
    let mut nombre = vec![];
    while corte > 0 && !v.is_empty() {
        let mut t = v.remove(0);
        if t.texto.len() > corte {
            v.insert(0, Trozo { texto: t.texto.split_off(corte), ..t.clone() });
        }
        corte -= t.texto.len();
        nombre.push(t);
    }
    (nombre, v)
}

/// Los datos de cada obra, como están hoy en la biblioteca, y si el autor va fuera del campo.
pub(super) fn poner_al_dia(valor: &mut serde_json::Value, suyas: &[super::Obra], obras: &super::Obras, con_nombre: bool, en_nota: bool) {
    for (x, (o, _)) in valor["citationItems"].as_array_mut().into_iter().flatten().zip(suyas) {
        if codigo::es_de_ragis(x) && obras.en[*o].is_some() {
            let datos = codigo::a_csl(&obras.refs[*o]);
            (x["id"], x["uris"]) = (datos["id"].clone(), json!([datos["id"]]));
            x["itemData"] = datos;
        }
        if con_nombre {
            // en una nota la referencia va entera
            if en_nota {
                x.as_object_mut().and_then(|x| x.remove("suppress-author"));
            } else {
                x["suppress-author"] = json!(true);
            }
        }
    }
}

/// ¿Está en un sitio donde cabe una nota al pie?
fn a_nota(c: &super::Cita) -> bool {
    c.parte == 0 && !c.campo.en_cuadro && !c.campo.copia
}

struct Obrador<'a> {
    d: &'a Documento,
    cambios: Vec<Vec<Cambio>>,
    /// Notas al pie nuevas, y el número de la siguiente.
    notas: String,
    nota: i64,
    marca: i64,
    /// Los estilos de la llamada y del texto de una nota.
    de_nota: (Option<String>, Option<String>),
    avisos: Vec<String>,
}

fn cambio(desde: usize, hasta: usize, nuevo: impl Into<String>) -> Cambio {
    Cambio { desde, hasta, nuevo: nuevo.into() }
}

impl Obrador<'_> {
    fn xml(&self, parte: usize) -> &str {
        &self.d.partes[parte].1
    }

    fn siguiente(&mut self) -> String {
        self.marca += 1;
        self.marca.to_string()
    }

    /// Un número volado va pegado a la palabra: se quita el espacio de delante, y queda anotado para devolverlo.
    fn quitar_hueco(&mut self, parte: usize, detras_de: Option<usize>, de: &str) -> String {
        let Some(p) = detras_de else { return String::new() };
        let antes = &self.xml(parte)[..p];
        let Some(c) = antes.chars().next_back().filter(|c| matches!(c, ' ' | '\u{a0}')) else { return String::new() };
        let mut resto = &antes[..p - c.len_utf8()];
        // el espacio está solo en su tramo: lo que cuenta es la palabra del tramo de antes
        if let (true, Some((a, medio))) = (resto.ends_with('>'), resto.rsplit_once("</w:t>")) {
            if !["<w:p>", "<w:p ", "<w:tab", "<w:br", "<w:cr", "<w:sym", "<w:del", "<w:fldChar", "<w:drawing", "<w:pict", "<w:object", "Reference"].iter().any(|x| medio.contains(x)) {
                resto = a;
            }
        }
        if !resto.ends_with(|c: char| c.is_alphanumeric() || ".,;:)»”\"".contains(c)) {
            return String::new();
        }
        self.cambios[parte].push(cambio(p - c.len_utf8(), p, ""));
        let id = self.siguiente();
        marcador(if c == ' ' { 'e' } else { 'd' }, de, &id, "")
    }

    fn devolver_hueco(&mut self, parte: usize, m: &Marcador, letra: &str) {
        let c = if m.clase == 'e' { " " } else { "\u{a0}" };
        match m.detras_de {
            Some(p) => {
                self.cambios[parte].push(cambio(p, p, c));
                self.cambios[parte].push(cambio(m.desde, m.hasta, ""));
            }
            None => self.cambios[parte].push(cambio(m.desde, m.hasta, tramos(&[Trozo { texto: c.into(), ..Default::default() }], letra, false))),
        }
    }

    /// Lo que va en el sitio de un campo, sin perder los comentarios y marcadores que empezaban o acababan dentro.
    fn en_su_sitio(&mut self, parte: usize, c: &Campo, nuevo: String) {
        let antes = if c.a_medias.0 { "</w:r>" } else { "" };
        let despues = if c.a_medias.1 { format!("<w:r>{}", letra_xml(&c.letra_fin)) } else { String::new() };
        self.cambios[parte].push(cambio(c.desde, c.hasta, format!("{antes}{}{nuevo}{}{despues}", c.rescate.0, c.rescate.1)));
    }

    /// La letra de una llamada: la del texto, con el estilo de Word para las llamadas.
    fn letra_de_llamada(&self, letra: &str) -> String {
        match &self.de_nota.0 {
            Some(e) if !letra.contains("<w:rStyle ") => con_letra(letra, &format!("<w:rStyle w:val=\"{}\"/>", escapar(e))),
            _ => con_letra(letra, "<w:vertAlign w:val=\"superscript\"/>"),
        }
    }

    fn letra_sin_llamada(&self, letra: &str) -> String {
        let (sin_estilo, estilo) = sin(letra, "w:rStyle");
        let suyo = self.de_nota.0.as_ref().is_some_and(|e| estilo.contains(&format!("\"{}\"", escapar(e))));
        if suyo { sin_estilo } else { sin(letra, "w:vertAlign").0 }
    }

    fn nota_nueva(&mut self, dentro: &str) -> i64 {
        let n = self.nota;
        self.nota += 1;
        let parrafo = self.de_nota.1.as_ref().map_or(String::new(), |e| format!("<w:pPr><w:pStyle w:val=\"{}\"/></w:pPr>", escapar(e)));
        self.notas.push_str(&format!("<w:footnote w:id=\"{n}\"><w:p>{parrafo}<w:r>{}<w:footnoteRef/></w:r><w:r><w:t xml:space=\"preserve\"> </w:t></w:r>{dentro}</w:p></w:footnote>", letra_xml(&self.letra_de_llamada(""))));
        n
    }

    fn cita(&mut self, i: usize, escrita: &[Trozo], estilo: &Estilo, orden_de_nota: usize) {
        let d = self.d;
        let c = &d.citas[i];
        let id = c.valor["citationID"].as_str().unwrap_or("").to_string();
        let (mut nombre, cuerpo) = if c.nombre.is_some() { partir(escrita.to_vec(), estilo.numerico() || estilo.de_notas()) } else { (vec![], escrita.to_vec()) };
        let a_nota = estilo.de_notas() && a_nota(c);
        // con su llamada en el texto, en vez de escrita en él
        let con_llamada = a_nota || (estilo.de_notas() && c.llamada.is_some());
        let queda_en_nota = con_llamada || (c.parte > 0 && c.llamada.is_none());
        let pegada = con_llamada || cuerpo.first().is_some_and(|x| x.volada);
        // «Soto» y su espacio van juntos, fuera del campo
        if let Some(m) = &c.nombre {
            if cuerpo.is_empty() || pegada {
                if let Some(t) = nombre.last_mut() {
                    t.texto.truncate(t.texto.trim_end().len());
                }
            }
            self.nombre(if c.llamada.is_some() { 0 } else { c.parte }, m, &id, &nombre);
        }
        let mut valor = c.valor.clone();
        codigo::apuntar(&mut valor, &cuerpo, if queda_en_nota { orden_de_nota } else { 0 });
        poner_al_dia(&mut valor, &c.obras, &d.obras, c.nombre.is_some(), estilo.de_notas());
        let codigo = codigo::escribir(&c.delante, &valor);
        let hacer = |letra: &str| campo(&codigo, &tramos(&cuerpo, letra, false), letra);
        match (&c.llamada, a_nota) {
            // del texto a una nota
            (None, true) => {
                let hueco = if c.nombre.is_none() && c.hueco.is_none() { self.quitar_hueco(0, c.campo.detras_de, &id) } else { String::new() };
                let n = self.nota_nueva(&hacer(""));
                let ficha = self.siguiente();
                let llamada = marcador('f', &id, &ficha, &format!("<w:r>{}<w:footnoteReference w:id=\"{n}\"/></w:r>", letra_xml(&self.letra_de_llamada(&c.campo.letra))));
                self.en_su_sitio(0, &c.campo, hueco + &llamada);
            }
            // de la nota al texto
            (Some((l, movida)), _) if !estilo.de_notas() => self.al_texto(i, l, movida.as_ref(), &hacer, pegada),
            _ => {
                let mut antes = String::new();
                if c.nombre.is_none() && c.llamada.is_none() {
                    match &c.hueco {
                        Some(h) if !pegada => self.devolver_hueco(c.parte, h, &c.campo.letra),
                        None if pegada => antes = self.quitar_hueco(c.parte, c.campo.detras_de, &id),
                        _ => {}
                    }
                }
                self.en_su_sitio(c.parte, &c.campo, antes + &hacer(&c.campo.letra));
            }
        }
    }

    fn al_texto(&mut self, i: usize, l: &Llamada, movida: Option<&Marcador>, hacer: &dyn Fn(&str) -> String, pegada: bool) {
        let d = self.d;
        let c = &d.citas[i];
        let letra = self.letra_sin_llamada(&l.letra);
        match &c.hueco {
            Some(h) if !pegada && c.nombre.is_none() => self.devolver_hueco(0, h, &letra),
            // la nota la puso Zotero: su llamada iba pegada a la palabra
            None if !pegada && movida.is_none() => {
                if let Some(p) = l.detras_de.filter(|p| !self.xml(0)[..*p].ends_with([' ', '\u{a0}', '('])) {
                    self.cambios[0].push(cambio(p, p, " "));
                }
            }
            _ => {}
        }
        let (desde, hasta) = movida.map_or((l.desde, l.hasta), |m| (m.desde, m.hasta));
        self.cambios[0].push(cambio(desde, hasta, format!("{}{}{}", c.campo.rescate.0, hacer(&letra), c.campo.rescate.1)));
        if let Some((_, a, z)) = d.mirados[c.parte].notas.iter().find(|n| n.0 == l.nota) {
            self.cambios[c.parte].push(cambio(*a, *z, ""));
        }
    }

    /// El nombre que va delante de «(2020)». Si la persona lo cambió, se deja como está.
    fn nombre(&mut self, parte: usize, m: &Marcador, id: &str, nuevo: &[Trozo]) {
        let xml = self.xml(parte);
        let intacto = m.de.rsplit('_').next() == Some(huella(&m.texto).as_str());
        let raro = ["<w:ins ", "<w:del ", "<w:comment", "<w:fldChar", "<w:footnoteRef"].iter().any(|x| xml[m.dentro.0..m.dentro.1].contains(x));
        if intacto && !raro {
            let de = format!("{id}_{}", huella(&estilos::plano(nuevo)));
            self.cambios[parte].push(cambio(m.desde, m.hasta, marcador('n', &de, &m.id, &tramos(nuevo, &m.letra, false))));
        }
    }

    /// La lista entera, en el campo que ya ocupa.
    fn lista(&mut self, c: &Campo, lista: &[(String, String)]) {
        if let Some(e) = c.estorbo {
            return self.avisos.push(format!("La lista de referencias no se tocó. {e}"));
        }
        let mut v: Vec<String> = lista.iter().map(|x| tramos(&estilos::de_html(&x.1), &c.letra, true)).collect();
        if v.is_empty() {
            v.push(String::new());
        }
        let (formato, corte) = sin(&c.parrafo, "w:sectPr");
        let corte = if c.cruza { sin(&c.parrafo_fin, "w:sectPr").1 } else { corte };
        let limpio = sin(&formato, "w:pPrChange").0;
        // el corte de sección va en el último párrafo
        if !c.cruza && !corte.is_empty() && v.len() > 1 {
            self.cambios[0].push(cambio(c.parrafo_en, c.parrafo_en + c.parrafo.len(), formato));
        }
        let (abre, cierra) = puntas(&c.codigo, &c.letra);
        let n = v.len();
        let mut s = abre;
        for (i, x) in v.iter().enumerate() {
            if i > 0 {
                s.push_str(&format!("</w:p><w:p><w:pPr>{limpio}{}</w:pPr>", if i + 1 == n { corte.as_str() } else { "" }));
            }
            s.push_str(x);
        }
        // si solo queda una y antes había más, el corte se va con los párrafos que sobran
        if c.cruza && n == 1 && !corte.is_empty() {
            self.cambios[0].push(cambio(c.parrafo_en + c.parrafo.len(), c.parrafo_en + c.parrafo.len(), corte));
        }
        self.en_su_sitio(0, c, s + &cierra);
    }
}

pub(super) const LISTA: &str = " ADDIN ZOTERO_BIBL {\"uncited\":[],\"omitted\":[],\"custom\":[]} CSL_BIBLIOGRAPHY ";

/// El párrafo donde irá la lista, con el aspecto de otro. Se llena después.
pub(super) fn hueco_de_lista(formato: &str, letra: &str) -> String {
    let (f, _) = sin(formato, "w:numPr");
    let f = sin(&f, "w:pPrChange").0;
    let f = if f.contains("<w:ind ") { f } else { con_sangria(&f, "<w:ind w:left=\"720\" w:hanging=\"720\"/>") };
    format!("<w:p><w:pPr>{f}</w:pPr>{}</w:p>", campo(LISTA, "", letra))
}

/// Las partes del documento que cambian: (ruta dentro del ZIP, contenido).
pub(super) fn escribir(d: &mut Documento, bytes: &[u8], escritas: &HashMap<usize, Vec<Trozo>>, lista: &[(String, String)], estilo: &Estilo, idioma: &str) -> Result<Vec<(String, String)>, String> {
    let mut z = abrir_zip(bytes)?;
    let de_nota = paquete::estilos_de_nota(de_zip(&mut z, "word/styles.xml").as_deref());
    let pies = d.partes.iter().position(|p| p.0 == PIES);
    let mayor = |v: &[super::Mirado]| v.iter().map(|m| m.mayor_id).max().unwrap_or(0);
    let mayor_nota = pies.map_or(0, |i| d.mirados[i].notas.iter().filter_map(|n| n.0[1..].parse::<i64>().ok()).max().unwrap_or(0)).max(0);
    let mut o = Obrador { d, cambios: d.partes.iter().map(|_| vec![]).collect(), notas: String::new(), nota: mayor_nota + 1, marca: mayor(&d.mirados), de_nota, avisos: vec![] };
    let mut v: Vec<usize> = (0..d.citas.len()).filter(|i| d.citas[*i].estado == Estado::Viva).collect();
    v.sort_by_key(|i| (d.citas[*i].orden, *i));
    let mut en_cuadro = false;
    // las notas al pie que quedarán, en su orden: con él se sabe el número de cada una
    let se_va = |nota: &str| !estilo.de_notas() && v.iter().any(|i| d.citas[*i].llamada.as_ref().is_some_and(|l| l.0.nota == nota));
    let mut notas: Vec<usize> = d.mirados[0].llamadas.iter().filter(|l| !l.copia && l.nota.starts_with('f') && !se_va(&l.nota)).map(|l| l.desde).collect();
    notas.extend(v.iter().filter(|i| estilo.de_notas() && a_nota(&d.citas[**i])).map(|i| d.citas[*i].orden.0));
    notas.sort();
    for i in &v {
        let c = &d.citas[*i];
        let Some(t) = escritas.get(&c.copia_de.unwrap_or(*i)) else { continue };
        en_cuadro |= estilo.de_notas() && c.campo.en_cuadro;
        o.cita(*i, t, estilo, notas.partition_point(|p| *p <= c.orden.0));
    }
    if en_cuadro {
        o.avisos.push("Word no admite notas al pie dentro de un cuadro de texto: esas citas se escribieron enteras en su sitio.".into());
    }
    for c in d.mirados[0].campos.iter().filter(|c| es_lista(&c.codigo) && !c.copia) {
        if c.codigo.contains("\"uncited\":[[") || c.codigo.contains("\"uncited\":[\"") {
            o.avisos.push("La lista tenía en Zotero obras añadidas sin citar: RAGIS no las escribe. Zotero las recupera al actualizar.".into());
        }
        o.lista(c, lista);
    }
    let (cambios, notas, avisos) = (o.cambios, o.notas, o.avisos);
    let mut nuevas: Vec<(String, String)> = d.partes.iter().zip(cambios).map(|(p, c)| (p.0.to_string(), aplicar(&p.1, c))).collect();
    let mut leer = |ruta: &str| de_zip(&mut z, ruta);
    let mut tipos = leer("[Content_Types].xml").ok_or("El documento no tiene su lista de partes.")?;
    if !notas.is_empty() {
        let i = pies.unwrap_or_else(|| {
            nuevas.push((PIES.into(), paquete::sin_notas(&d.partes[0].1)));
            nuevas.len() - 1
        });
        let xml = &nuevas[i].1;
        let fin = xml.rfind("</w:footnotes>").ok_or("Las notas al pie del documento están dañadas.")?;
        nuevas[i].1 = format!("{}{notas}{}", &xml[..fin], &xml[fin..]);
        if pies.is_none() {
            tipos = paquete::con_tipo(&tipos, PIES, "wordprocessingml.footnotes");
            let ruta = "word/_rels/document.xml.rels";
            nuevas.push((ruta.into(), paquete::con_relacion(leer(ruta).as_deref(), "footnotes", "footnotes.xml")));
        }
    }
    let custom = leer(paquete::RUTA);
    if custom.is_none() {
        tipos = paquete::con_tipo(&tipos, paquete::RUTA, "custom-properties");
        nuevas.push(("_rels/.rels".into(), paquete::con_relacion(leer("_rels/.rels").as_deref(), "custom-properties", paquete::RUTA)));
    }
    nuevas.push((paquete::RUTA.into(), paquete::con_estilo(custom.as_deref(), estilo, idioma, &super::identificador(&d.partes[0].1.chars().take(4000).collect::<String>()))));
    nuevas.push(("[Content_Types].xml".into(), tipos));
    debug_assert!(nuevas.iter().any(|x| x.0 == CUERPO));
    d.avisos.extend(avisos);
    Ok(nuevas)
}
