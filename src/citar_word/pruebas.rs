use super::campos::{es_cita, es_lista, mirar};
use super::*;
use crate::word::comprimir;
use std::path::Path;

pub(super) fn refs() -> Vec<Referencia> {
    let nombres = ["Prueba, Ana", "Ejemplo, Luis; Muestra, Eva", "Ficticia, Noa; Otra, Eva; Más, Luz", "Íñiguez, Íñigo", "Zeta, Zoe; Alfa, Abel", "O'Hara, Kim", "Instituto Inventado de Pruebas", "Núñez, Peña; Gil, Ada; Ros, Leo; Sanz, Iris"];
    (0..24)
        .map(|i| Referencia {
            titulo: format!("Título inventado número {i} & «cosas» <raras>"),
            autores: nombres[i % nombres.len()].into(),
            anio: if i == 17 { None } else { Some(2000 + (i as i64 % 11)) },
            revista: format!("Revista Imaginaria {}", i % 5),
            volumen: format!("{}", i + 1),
            numero: "2".into(),
            paginas: format!("{}-{}", i + 10, i + 20),
            doi: if i % 3 == 0 { format!("10.5555/prueba.{i}") } else { String::new() },
            tipo: "article".into(),
            clave: format!("obra{i}"),
            ..Default::default()
        })
        .collect()
}

pub(super) fn estilo(id: &str) -> Estilo {
    estilos::abrir(Path::new("/no-hay"), id).unwrap()
}

pub(super) fn parte(b: &[u8], ruta: &str) -> String {
    de_zip(&mut crate::convertir::abrir_zip(b).unwrap(), ruta).unwrap_or_default()
}

pub(super) fn pasar(b: &[u8], id: &str) -> Citado {
    rehacer(b, &refs(), &estilo(id), "es", &Opciones { lista: true, ..Default::default() }).unwrap_or_else(|e| panic!("{id}: {e}"))
}

/// Un cuadro de texto como los guarda Word: el nuevo y, repetido, el de los programas antiguos.
fn cuadro(dentro: &str) -> String {
    let c = format!("<w:txbxContent><w:p><w:r><w:t>{dentro}</w:t></w:r></w:p></w:txbxContent>");
    format!("<w:r><mc:AlternateContent><mc:Choice Requires=\"wps\"><w:drawing><wps:txbx>{c}</wps:txbx></w:drawing></mc:Choice><mc:Fallback><w:pict><v:textbox>{c}</v:textbox></w:pict></mc:Fallback></mc:AlternateContent></w:r>")
}

const RAIZ: &str = r#"xmlns:a="http://schemas.openxmlformats.org/drawingml/2006/main" xmlns:w="http://schemas.openxmlformats.org/wordprocessingml/2006/main" xmlns:mc="http://schemas.openxmlformats.org/markup-compatibility/2006" xmlns:wps="http://schemas.microsoft.com/office/word/2010/wordprocessingShape" xmlns:v="urn:schemas-microsoft-com:vml" xmlns:r="http://schemas.openxmlformats.org/officeDocument/2006/relationships""#;

/// Cien citas de todas las formas, con lo que un documento de verdad tiene alrededor.
pub(super) fn de_cien() -> Vec<u8> {
    let r = |t: &str| format!("<w:r><w:rPr><w:rFonts w:ascii=\"Garamond\"/><w:sz w:val=\"24\"/></w:rPr><w:t xml:space=\"preserve\">{t}</w:t></w:r>");
    let k = |i: usize| i % 24;
    let formas: [&dyn Fn(usize) -> String; 14] = [
        &|i| r(&format!("Una frase con su cita [@obra{}]. Y sigue.", k(i))),
        &|i| r(&format!("Con página [@obra{}, p. {}], y más texto.", k(i), i + 3)),
        &|i| r(&format!("Con palabras [véase @obra{}, pp. 10-12, énfasis añadido].", k(i))),
        &|i| r(&format!("Varias a la vez [@obra{}; @obra{}, p. 7; cf. @obra{}] &amp; ya.", k(i), k(i + 5), k(i + 9))),
        &|i| r(&format!("Según @obra{}, sí. El resto sigue.", k(i))),
        &|i| r(&format!("Como dice @obra{} [p. {}], también.", k(i), i + 1)),
        &|i| r(&format!("Solo el año [-@obra{}] aquí.", k(i))),
        &|i| format!("{}<w:tab/><w:t>[@obra{}]</w:t></w:r><w:r><w:t>, detrás.</w:t></w:r>", r("Antes").replace("</w:r>", ""), k(i)),
        &|i| r(&format!("Con espacio duro\u{a0}[@obra{}, cap. 3].", k(i))),
        &|i| format!("<w:ins w:id=\"9{i:03}\" w:author=\"A\" w:date=\"2026-01-01T00:00:00Z\">{}</w:ins>", r(&format!("Añadida con control de cambios [@obra{}].", k(i)))),
        &|i| format!("<w:commentRangeStart w:id=\"8{i:03}\"/><w:r><w:rPr><w:i/></w:rPr><w:t>Comentada [@obra{}]</w:t></w:r><w:commentRangeEnd w:id=\"8{i:03}\"/><w:r><w:commentReference w:id=\"8{i:03}\"/></w:r>{}", k(i), r(". <resto>").replace("<resto>", "&lt;resto&gt;")),
        &|i| format!("<w:r><w:rPr><w:b/></w:rPr><w:t>[@ob</w:t></w:r><w:proofErr w:type=\"spellStart\"/><w:r><w:t>ra{}</w:t></w:r><w:r><w:rPr><w:i/></w:rPr><w:t>, tabla 2] abre el párrafo partida en trozos.</w:t></w:r>", k(i)),
        &|i| cuadro(&format!("En un cuadro [@obra{}].", k(i))),
        &|i| r(&format!("Seguidas [@obra{}][@obra{}].", k(i), k(i + 1))),
    ];
    let (mut s, mut n) = (String::new(), 0);
    let mut i = 0;
    while n < 84 {
        let f = i % formas.len();
        n += 1 + usize::from(f == 13);
        let p = format!("<w:p w:rsidR=\"00A{i:03}\"><w:pPr><w:jc w:val=\"both\"/></w:pPr>{}</w:p>", formas[f](i));
        // una de cada seis, en una tabla
        s.push_str(&if i % 6 == 5 { format!("<w:tbl><w:tblPr/><w:tr><w:tc>{p}</w:tc><w:tc><w:p/></w:tc></w:tr></w:tbl>") } else { p });
        i += 1;
    }
    // las demás, en notas de la persona
    let (mut pies, mut finales) = (String::new(), String::new());
    for j in 0..16 {
        let (que, v) = if j % 4 == 3 { ("endnote", &mut finales) } else { ("footnote", &mut pies) };
        let texto = if j % 5 == 0 { format!("[@obra{}]", k(j)) } else { format!("Una nota mía sobre @obra{} y [@obra{}].", k(j), k(j)).replacen(&format!("@obra{} y ", k(j)), "esto ", 1) };
        v.push_str(&format!("<w:{que} w:id=\"{}\"><w:p><w:pPr><w:pStyle w:val=\"Textonotapie\"/></w:pPr><w:r><w:{que}Ref/></w:r><w:r><w:t xml:space=\"preserve\"> {texto}</w:t></w:r></w:p></w:{que}>", j + 1));
        s.push_str(&format!("<w:p>{}<w:r><w:rPr><w:rStyle w:val=\"Refdenotaalpie\"/></w:rPr><w:{que}Reference w:id=\"{}\"/></w:r></w:p>", r("Con nota mía"), j + 1));
    }
    let quitado = "<w:p><w:del w:id=\"7001\" w:author=\"A\"><w:r><w:delText>borrado [@obra1]</w:delText></w:r></w:del><w:r><w:drawing><a:blip r:embed=\"rId9\"/></w:drawing></w:r><w:hyperlink r:id=\"rId8\"><w:r><w:t>un enlace</w:t></w:r></w:hyperlink></w:p>";
    let toc = "<w:p><w:r><w:fldChar w:fldCharType=\"begin\"/></w:r><w:r><w:instrText> TOC \\o </w:instrText></w:r><w:r><w:fldChar w:fldCharType=\"separate\"/></w:r><w:r><w:t>Índice [@obra1]</w:t></w:r><w:r><w:fldChar w:fldCharType=\"end\"/></w:r></w:p>";
    let cuerpo = format!("<?xml version=\"1.0\" encoding=\"UTF-8\" standalone=\"yes\"?>\n<w:document {RAIZ}><w:body>{toc}{s}{quitado}<w:p><w:pPr><w:pStyle w:val=\"Ttulo1\"/></w:pPr><w:r><w:t>Referencias</w:t></w:r></w:p><w:p><w:pPr><w:pStyle w:val=\"Lista\"/><w:sectPr><w:pgSz w:w=\"2\"/></w:sectPr></w:pPr><w:r><w:t>[@bibliografia]</w:t></w:r></w:p><w:p><w:r><w:t>Anexo</w:t></w:r></w:p><w:sectPr><w:pgSz w:w=\"1\"/></w:sectPr></w:body></w:document>");
    let notas = |que: &str, v: &str| format!("<w:{que}s {RAIZ}><w:{que} w:type=\"separator\" w:id=\"-1\"><w:p><w:r><w:separator/></w:r></w:p></w:{que}><w:{que} w:type=\"continuationSeparator\" w:id=\"0\"><w:p><w:r><w:continuationSeparator/></w:r></w:p></w:{que}>{v}</w:{que}s>");
    let estilos = "<w:styles><w:style w:type=\"character\" w:styleId=\"Refdenotaalpie\"><w:name w:val=\"footnote reference\"/></w:style><w:style w:type=\"paragraph\" w:styleId=\"Textonotapie\"><w:name w:val=\"footnote text\"/></w:style></w:styles>";
    comprimir(&[
        ("[Content_Types].xml".into(), "<Types xmlns=\"http://schemas.openxmlformats.org/package/2006/content-types\"><Default Extension=\"xml\" ContentType=\"application/xml\"/></Types>".into()),
        ("_rels/.rels".into(), "<Relationships xmlns=\"http://schemas.openxmlformats.org/package/2006/relationships\"><Relationship Id=\"rId1\" Type=\"http://schemas.openxmlformats.org/officeDocument/2006/relationships/officeDocument\" Target=\"word/document.xml\"/></Relationships>".into()),
        ("word/document.xml".into(), cuerpo),
        ("word/footnotes.xml".into(), notas("footnote", &pies)),
        ("word/endnotes.xml".into(), notas("endnote", &finales)),
        ("word/styles.xml".into(), estilos.into()),
        ("word/comments.xml".into(), "<w:comments/>".into()),
        ("word/media/image1.png".into(), "una imagen".into()),
    ])
    .unwrap()
}

/// El XML sin sus citas: lo que tiene que quedar siempre igual. Un espacio quitado por una cita cuenta como puesto.
pub(super) fn esqueleto(b: &[u8]) -> Vec<String> {
    let cuerpo = mirar(&parte(b, CUERPO));
    [CUERPO, PIES, FINALES]
        .iter()
        .map(|ruta| {
            let xml = parte(b, ruta);
            let m = mirar(&xml);
            let mut quitar: Vec<(usize, usize, &str)> = vec![];
            for c in &m.campos {
                quitar.push((c.desde, c.hasta, if es_lista(&c.codigo) { "{LISTA}" } else { "{CITA}" }));
            }
            for k in &m.marcadores {
                quitar.push((k.desde, k.hasta, if k.clase == 'f' { "{CITA}" } else { "" }));
                if let ('e' | 'd', Some(p)) = (k.clase, k.detras_de) {
                    quitar.push((p, p, if k.clase == 'e' { " " } else { "\u{a0}" }));
                }
            }
            // las notas que hizo un estilo de notas
            for l in cuerpo.llamadas.iter().filter(|l| cuerpo.marcadores.iter().any(|k| k.clase == 'f' && k.desde <= l.desde && k.hasta >= l.hasta)) {
                if let Some(n) = m.notas.iter().find(|n| n.0 == l.nota) {
                    quitar.retain(|q| q.0 < n.1 || q.0 >= n.2);
                    quitar.push((n.1, n.2, ""));
                }
            }
            quitar.sort();
            let (mut s, mut i) = (String::new(), 0);
            for (a, z, x) in quitar {
                assert!(a >= i, "se pisan en {ruta}: {}", &xml[a.saturating_sub(200)..z.min(a + 200)]);
                s.push_str(&xml[i..a]);
                s.push_str(x);
                i = z;
            }
            s + &xml[i..]
        })
        .collect()
}

pub(super) fn cuantas(b: &[u8]) -> usize {
    [CUERPO, PIES, FINALES].iter().map(|r| mirar(&parte(b, r)).campos.iter().filter(|c| es_cita(&c.codigo) && !c.copia).count()).sum()
}

/// Todas las partes de una cita (capítulo, tabla, figura…) en español.
#[test]
fn las_partes_de_una_obra_en_espanol() {
    for id in ["apa-y", "ieee", "nature", "chicago", "chicago-notas", "iso690"] {
        for (l, n) in codigo::PARTES {
            let u = citar::lector::Una { clave: String::new(), antes: String::new(), parte: Some((*l, "3".into())), despues: String::new(), en_la_frase: false, solo_anio: false };
            let h = citar::componer(&[("", &[(0, u)])], &refs()[..1], &estilo(id), "es");
            let t = estilos::plano(&h.citas[0]);
            assert!(!["Table", "tbl", "Tbl", "ppendix", "pp. 3", "quation", "q. 3", "Rule", "upplement", "upp.", "Location", "loc.", "cene", "Article", "Title"].iter().any(|x| t.contains(x)), "{id} {n}: {t}");
        }
    }
    let u = |p: &str| citar::lector::Una { clave: String::new(), antes: String::new(), parte: citar::lector::parte(p).0, despues: String::new(), en_la_frase: false, solo_anio: false };
    let una = |id: &str, p: &str| estilos::plano(&citar::componer(&[("", &[(0, u(p))])], &refs()[..1], &estilo(id), "es").citas[0]);
    assert_eq!((una("apa", "Tabla 2"), una("ieee", "tabla 2-3")), ("(Prueba, 2000, Tabla 2)".into(), "[1, Tablas 2–3]".into()));
}

/// Cada etiqueta se cierra, y en su orden.
pub(super) fn bien_formado(xml: &str, donde: &str) {
    use crate::convertir::{piezas, Pieza};
    let mut pila = vec![];
    for p in piezas(xml) {
        match p {
            Pieza::Abre(n, _, false) if !n.starts_with('?') => pila.push(n),
            Pieza::Cierra(n) => assert_eq!(pila.pop(), Some(n), "{donde}"),
            _ => {}
        }
    }
    assert!(pila.is_empty(), "{donde}: {pila:?}");
}

#[test]
fn cien_citas_por_cinco_estilos_y_vuelta() {
    let partida = de_cien();
    let a = pasar(&partida, "apa-y");
    assert_eq!(cuantas(&a.archivo), 100, "{}", a.informe["avisos"]);
    let ver = std::env::var("RAGIS_VER").ok();
    let guardar = |n: &str, b: &[u8]| ver.as_ref().map(|d| std::fs::write(Path::new(d).join(n), b).unwrap());
    // el nombre que va fuera del campo tiene la letra del texto
    assert!(parte(&a.archivo, CUERPO).split("_RAGIS_n_").skip(1).all(|x| x[..90].contains("<w:r><w:rPr><w:rFonts w:ascii=\"Garamond\"/>")));
    guardar("00-partida.docx", &partida);
    guardar("01-apa-y.docx", &a.archivo);
    let base = esqueleto(&a.archivo);
    let mut b = a.archivo.clone();
    for (n, id) in ["ieee", "nature", "chicago-notas", "mla", "vancouver", "chicago", "chicago-notas", "apa-y"].into_iter().enumerate() {
        let c = pasar(&b, id);
        guardar(&format!("{:02}-{id}.docx", n + 2), &c.archivo);
        assert_eq!(cuantas(&c.archivo), 100, "{id}");
        let t = crate::extraer::a_texto("x.docx", &c.archivo).unwrap();
        assert!(!["nature", "chicago-notas", "vancouver"].contains(&id) || !t.contains("su cita ") && !t.contains("duro\u{a0}"), "{id}: queda el espacio");
        for r in [CUERPO, PIES, FINALES, paquete::RUTA, "[Content_Types].xml", "_rels/.rels"] {
            bien_formado(&parte(&c.archivo, r), &format!("{id} {r}"));
        }
        for (x, y) in base.iter().zip(esqueleto(&c.archivo)) {
            assert!(*x == y, "{id}: {}", diferencia(x, &y));
        }
        assert!(c.informe["citas"].as_array().unwrap().iter().all(|x| x["estado"] == "viva"), "{id}");
        // dos veces lo mismo no cambia nada
        let otra = pasar(&c.archivo, id).archivo;
        for r in [CUERPO, PIES, FINALES, paquete::RUTA] {
            let (x, y) = (parte(&c.archivo, r), parte(&otra, r));
            assert!(x == y, "{id}, dos veces, {r}: {}", diferencia(&x, &y));
        }
        b = c.archivo;
    }
    for r in [CUERPO, PIES, FINALES, paquete::RUTA] {
        let (x, y) = (parte(&a.archivo, r), parte(&b, r));
        assert!(x == y, "{r}: {}", diferencia(&x, &y));
    }
}

fn diferencia(a: &str, b: &str) -> String {
    let i = a.bytes().zip(b.bytes()).take_while(|(x, y)| x == y).count();
    let trozo = |t: &str| t.bytes().skip(i.saturating_sub(300)).take(700).map(char::from).collect::<String>();
    format!("en {i}\n--- antes\n{}\n--- después\n{}", trozo(a), trozo(b))
}

mod formas;
mod origenes;
mod panel;
