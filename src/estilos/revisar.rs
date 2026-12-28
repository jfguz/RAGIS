//! Un estilo CSL lo puede haber escrito cualquiera. Antes de usarlo se mira que no lleve miles de etiquetas unas dentro de
//! otras ni partes (`macro`) que se llaman en círculo o se multiplican: eso agotaría la memoria y pararía el programa.
use crate::convertir::entidades;
use crate::util::{malo, Res};
use std::collections::HashMap;

/// Etiquetas unas dentro de otras en el archivo.
const NIVELES: usize = 100;
/// Y contando las partes que llaman a otras. De los que trae RAGIS, el que más llega a 74.
const NIVELES_EN_TOTAL: usize = 300;
/// Lo que como mucho hace el estilo una vez por obra. De los que trae RAGIS, el que más llega a 25 067.
const PASOS: u64 = 1_000_000;
const TAMANO: usize = 5_000_000;
/// Con tantos niveles, los 2 MB de un hilo corriente no bastan.
const PILA: usize = 64 << 20;

pub(super) fn revisar(xml: &str) -> Res<()> {
    if xml.len() > TAMANO {
        return Err(malo("Ese archivo es demasiado grande para ser un estilo CSL."));
    }
    if medida(xml).is_none_or(|(niveles, pasos)| niveles > NIVELES_EN_TOTAL || pasos > PASOS) {
        return Err(malo("Ese estilo tiene demasiadas etiquetas unas dentro de otras, o partes que se llaman en círculo: no se puede usar."));
    }
    Ok(())
}

/// Hace algo con sitio de sobra para lo que se llama a sí mismo.
pub(super) fn con_pila<T: Send>(f: impl FnOnce() -> T + Send) -> T {
    std::thread::scope(|s| {
        let h = std::thread::Builder::new().stack_size(PILA).spawn_scoped(s, f).expect("no se pudo abrir un hilo");
        h.join().unwrap_or_else(|e| std::panic::resume_unwind(e))
    })
}

#[derive(Default)]
struct Nodo {
    /// De un `<choose>` solo se hace una rama.
    una_rama: bool,
    /// `<text macro="…"/>` y `<key macro="…"/>`
    llama: Option<String>,
    hijos: Vec<usize>,
}

/// (niveles, pasos) del estilo entero, contando lo que hace cada parte cada vez que se la llama. `None` si no acabaría.
fn medida(xml: &str) -> Option<(usize, u64)> {
    let mut nodos = vec![Nodo::default()];
    let mut partes = HashMap::new();
    let mut dentro_de = vec![0];
    for e in etiquetas(xml) {
        if e.cierra {
            if dentro_de.len() > 1 {
                dentro_de.pop();
            }
            continue;
        }
        let n = nodos.len();
        let nombre = e.nombre.rsplit(':').next().unwrap_or("");
        if nombre == "macro" {
            partes.insert(e.atributo("name"), n);
        }
        nodos.push(Nodo { una_rama: nombre == "choose", llama: Some(e.atributo("macro")).filter(|x| !x.is_empty()), hijos: vec![] });
        nodos[*dentro_de.last()?].hijos.push(n);
        if !e.sola {
            dentro_de.push(n);
            if dentro_de.len() > NIVELES {
                return None;
            }
        }
    }
    medir(0, &nodos, &partes, &mut HashMap::new(), 0)
}

/// `None` si se llama a sí misma o va demasiado hondo.
fn medir(n: usize, nodos: &[Nodo], partes: &HashMap<String, usize>, hechos: &mut HashMap<usize, Option<(usize, u64)>>, hondo: usize) -> Option<(usize, u64)> {
    if let Some(x) = hechos.get(&n) {
        return *x;
    }
    if hondo > NIVELES_EN_TOTAL {
        return None;
    }
    hechos.insert(n, None); // si se vuelve a llegar aquí antes de acabar, es un círculo
    let (mut niveles, mut pasos) = (0, 0u64);
    for h in nodos[n].hijos.iter().chain(nodos[n].llama.as_ref().and_then(|m| partes.get(m))) {
        let (l, p) = medir(*h, nodos, partes, hechos, hondo + 1)?;
        niveles = niveles.max(l);
        pasos = if nodos[n].una_rama { pasos.max(p) } else { pasos.saturating_add(p) };
    }
    let x = Some((niveles + 1, pasos.saturating_add(1)));
    hechos.insert(n, x);
    x
}

struct Etiqueta<'a> {
    nombre: &'a str,
    resto: &'a str,
    cierra: bool,
    sola: bool,
}

impl Etiqueta<'_> {
    fn atributo(&self, cual: &str) -> String {
        let mut t = self.resto;
        while let Some(i) = t.find('=') {
            let nombre = t[..i].trim().rsplit(char::is_whitespace).next().unwrap_or("");
            let v = t[i + 1..].trim_start();
            let Some(c) = v.chars().next().filter(|c| matches!(c, '"' | '\'')) else { return String::new() };
            let Some(fin) = v[1..].find(c) else { return String::new() };
            if nombre == cual {
                return entidades(&v[1..1 + fin]);
            }
            t = &v[fin + 2..];
        }
        String::new()
    }
}

/// Las etiquetas de un XML, en orden: sin lo que haya en comentarios, CDATA e instrucciones, y sin cortar en un «>» que esté
/// entre comillas.
fn etiquetas(xml: &str) -> impl Iterator<Item = Etiqueta<'_>> {
    let mut i = 0;
    std::iter::from_fn(move || loop {
        i += xml[i..].find('<')?;
        let t = &xml[i..];
        if let Some(fin) = [("<!--", "-->"), ("<![CDATA[", "]]>"), ("<?", "?>")].iter().find(|(a, _)| t.starts_with(a)).map(|(a, z)| t[a.len()..].find(z).map(|p| a.len() + p + z.len())) {
            i += fin?;
            continue;
        }
        let mut comilla = None;
        let fin = t.char_indices().skip(1).find(|(_, c)| {
            match comilla {
                Some(q) if *c == q => comilla = None,
                None if matches!(c, '"' | '\'') => comilla = Some(*c),
                None if *c == '>' => return true,
                _ => {}
            }
            false
        })?.0;
        i += fin + 1;
        let dentro = &t[1..fin];
        let cierra = dentro.starts_with('/');
        let sola = dentro.ends_with('/') || dentro.starts_with('!');
        let d = dentro.trim_matches('/');
        let corte = d.find(char::is_whitespace).unwrap_or(d.len());
        return Some(Etiqueta { nombre: &d[..corte], resto: &d[corte..], cierra, sola });
    })
}

#[cfg(test)]
mod pruebas {
    use super::*;

    fn estilo(macros: &str, cuerpo: &str) -> String {
        format!(r#"<?xml version="1.0"?><style xmlns="http://purl.org/net/xbiblio/csl" class="in-text" version="1.0"><info><title>X</title><id>x</id><updated>2020-01-01T00:00:00+00:00</updated></info>{macros}<citation><layout><names variable="author"/>{cuerpo}</layout></citation><bibliography><layout><names variable="author"/>{cuerpo}</layout></bibliography></style>"#)
    }

    #[test]
    fn los_que_tumbarian_el_programa_no_entran() {
        let hondo = format!("{}<text value=\"a\"/>{}", "<group>".repeat(20_000), "</group>".repeat(20_000));
        // cada parte llama dos veces a la siguiente: dos elevado a cuarenta
        let bomba: String = (0..40).map(|i| format!(r#"<macro name="m{i}"><text macro="m{}"/><text macro="m{}"/></macro>"#, i + 1, i + 1)).collect();
        for (que, m, c) in [
            ("muchas dentro de otras", "", hondo.as_str()),
            ("se llama a sí misma", r#"<macro name="a"><text macro="a"/></macro>"#, r#"<text macro="a"/>"#),
            ("en círculo, con el nombre disfrazado", r#"<macro name="a"><text macro="b"/></macro><macro name="b"><!-- </macro> --><text prefix=">" macro='&#97;'/></macro>"#, r#"<text macro="a"/>"#),
            ("se multiplican", &bomba, r#"<text macro="m0"/>"#),
        ] {
            let xml = estilo(m, c);
            assert!(revisar(&xml).is_err_and(|e| e.1.contains("en círculo")), "{que}");
            // y por donde entra de verdad: sin revisarlo antes, el programa entero se para aquí
            assert!(crate::estilos::guardar(&std::env::temp_dir(), "malo.csl", &xml).is_err(), "{que}");
        }
        // lo que sí se admite, hasta el límite, no lo para ni en un hilo corriente
        let parte = |n: usize, sigue: &str| format!("{}{sigue}{}", "<group>".repeat(n), "</group>".repeat(n));
        let justo = |n: usize| estilo(&format!(r#"<macro name="a">{}</macro><macro name="b">{}</macro>"#, parte(97, r#"<text macro="b"/>"#), parte(97, r#"<text value="x"/>"#)), &parte(n, r#"<text macro="a"/>"#));
        let n = (80..NIVELES).rev().find(|n| revisar(&justo(*n)).is_ok()).unwrap();
        assert_eq!((n, medida(&justo(n)).unwrap().0), (96, 299));
        let e = crate::estilos::Estilo::nuevo("x".into(), "x".into(), crate::estilos::propios::leer_csl(std::path::Path::new("/no-hay"), &justo(n)).unwrap());
        let r = crate::formatos::Referencia { titulo: "T".into(), autores: "Vega, Ana".into(), ..Default::default() };
        assert_eq!(std::thread::Builder::new().stack_size(2 << 20).spawn(move || e.lista(&[r], "es").len()).unwrap().join().unwrap(), 1);
        assert!(revisar(&estilo(r#"<macro name="a"><text value="x"/></macro><macro name="b"><text macro="a"/><text macro="a"/></macro>"#, r#"<text macro="b"/>"#)).is_ok());
    }

    #[test]
    fn los_de_verdad_caben_de_sobra() {
        let mut mayor = (0, 0);
        for (id, _, csl) in crate::estilos::ESTILOS {
            let e = hayagriva::archive::ArchivedStyle::by_name(csl).unwrap().get();
            let m = medida(&e.to_xml().unwrap()).unwrap_or_else(|| panic!("{id}"));
            mayor = (mayor.0.max(m.0), mayor.1.max(m.1));
        }
        println!("el mayor: {mayor:?}");
        assert!(mayor.0 * 3 < NIVELES_EN_TOTAL && mayor.1 * 10 < PASOS, "{mayor:?}");
    }
}
