//! Varias obras en el mismo paréntesis, y obras sin año de las que solo se sabe el original.

use super::*;
use crate::formatos::Libro;

fn obra(titulo: &str, autores: &str, anio: Option<i64>) -> Referencia {
    Referencia { titulo: titulo.into(), autores: autores.into(), anio, revista: "Paidós".into(), tipo: "book".into(), ..Default::default() }
}

fn escribe(clave: &str, refs: &[Referencia], grupos: &[&[usize]], idioma: &str) -> (Vec<String>, Vec<String>) {
    let g: Vec<Vec<Citada>> = grupos.iter().map(|g| g.iter().map(|i| Citada { obra: *i, ..Default::default() }).collect()).collect();
    let e = abrir(Path::new("/no-hay"), clave).unwrap().escribir(refs, &g, idioma);
    (e.citas.iter().map(|c| plano(c).replace('\u{a0}', " ")).collect(), e.lista.into_iter().map(|x| x.0).collect())
}

#[test]
fn varias_obras_de_la_misma_primera_firma() {
    let v = [
        obra("Uno", "Soler, Ana; Ruiz, Eva", Some(2002)),
        obra("Dos", "Soler, Ana; Paz, Luz", Some(2001)),
        obra("Tres", "Soler, Ana; Vidal, Rosa; Zea, Leo", Some(2003)),
        obra("Cuatro", "Vega, Paz; Ybarra, Juan", Some(2021)),
        obra("Cinco", "Vega, Paz; Ibarra, Inés", Some(2020)),
        obra("Seis", "Vega, Paz; Yuste, Ada", None),
        obra("Siete", "{Smith & Nephew}; Soler, Ana", Some(2016)),
        obra("Ocho", "Soler, Ana", Some(2010)),
    ];
    let grupos: &[&[usize]] = &[&[0, 1], &[2, 0, 1], &[3, 4, 5], &[6], &[2, 7]];
    let (citas, lista) = escribe("apa-y", &v, grupos, "es");
    assert_eq!(
        citas,
        [
            "(Soler y Paz, 2001; Soler y Ruiz, 2002)",
            "(Soler y Paz, 2001; Soler y Ruiz, 2002; Soler et al., 2003)",
            "(Vega e Ibarra, 2020; Vega e Ybarra, 2021; Vega y Yuste, s. f.)",
            "(Smith & Nephew y Soler, 2016)",
            "(Soler, 2010; Soler et al., 2003)",
        ]
    );
    // el mismo orden que la lista
    let sitio = |t: &str| lista.iter().position(|x| x.contains(t)).unwrap();
    assert!(sitio("Ocho") < sitio("Dos") && sitio("Dos") < sitio("Uno") && sitio("Uno") < sitio("Tres"), "{lista:#?}");
    assert_eq!(escribe("apa", &v, &grupos[..2], "en").0, ["(Soler & Paz, 2001; Soler & Ruiz, 2002)", "(Soler & Paz, 2001; Soler & Ruiz, 2002; Soler et al., 2003)"]);
}

/// El año de la obra original no puede pasar por el de la edición que se leyó.
#[test]
fn sin_ano_no_se_pone_el_original() {
    let r = Referencia { libro: Libro { anio_original: "1934".into(), ..Default::default() }, ..obra("Mente y sociedad", "Mead, George", None) };
    for (clave, ..) in ESTILOS {
        let (citas, lista) = escribe(clave, std::slice::from_ref(&r), &[&[0]], "es");
        let todo = format!("{} {}", citas[0], lista.join(" "));
        if clave.starts_with("apa") {
            assert!(todo.contains("1934/s. f.") && todo.contains("Obra original publicada en 1934"), "{clave}: {todo}");
        } else {
            assert!(!todo.contains("1934"), "{clave}: {todo}");
        }
    }
}
