//! El sitio del año: letras, «en prensa» y el orden alfabético.
use super::*;

fn obra(titulo: &str, autores: &str, anio: Option<i64>) -> Referencia {
    Referencia { titulo: titulo.into(), autores: autores.into(), anio, revista: "Revista Imaginaria".into(), tipo: "article".into(), ..Default::default() }
}

fn en_prensa(titulo: &str, autores: &str) -> Referencia {
    Referencia { libro: Libro { en_prensa: true, ..Default::default() }, ..obra(titulo, autores, None) }
}

#[test]
fn dos_obras_del_mismo_autor_y_anio_llevan_letra() {
    let v = [
        obra("La vejez", "Soler, María", Some(2020)),
        obra("El azar", "Soler, María", Some(2020)), // «azar» va antes: el artículo no cuenta
        obra("Otra", "Soler, María; Paz, Luis", Some(2020)),
        obra("Una", "Soler, María", Some(2021)),
        obra("Sin fecha B", "Soler, María", None),
        obra("Sin fecha A", "Soler, María", None),
        obra("Guía", "", Some(2020)),
        obra("Manual", "", Some(2020)),
    ];
    let l = lista_apa(&v, false);
    let citas: Vec<&str> = l.iter().map(|x| x.cita.as_str()).collect();
    assert_eq!(citas, ["(Soler, 2020b)", "(Soler, 2020a)", "(Soler & Paz, 2020)", "(Soler, 2021)", "(Soler, s. f.-b)", "(Soler, s. f.-a)", "(“Guía”, 2020)", "(“Manual”, 2020)"]);
    assert_eq!(l[0].texto, "Soler, M. (2020b). La vejez. Revista Imaginaria.");
    assert!(l[4].html.starts_with("Soler, M. (s. f.-b). Sin fecha B."), "{}", l[4].html);
    assert_eq!([l[0].anio.as_str(), l[4].anio.as_str()], ["2020b", "s. f.-b"]);
    assert!(lista_apa(&v[..1], false)[0].texto.contains("(2020)"), "sola, sin letra");
}

#[test]
fn en_prensa_en_el_sitio_del_anio() {
    let v = [en_prensa("Uno", "Vega, Ana"), en_prensa("Dos", "Vega, Ana"), en_prensa("Tres", "Ibarra, Eva")];
    let l = lista_apa(&v, false);
    assert_eq!([l[0].texto.as_str(), l[1].cita.as_str(), l[2].cita.as_str()], ["Vega, A. (en prensa-b). Uno. Revista Imaginaria.", "(Vega, en prensa-a)", "(Ibarra, en prensa)"]);
    assert_eq!(apa_en(&v[2], true).0, "Ibarra, E. (in press). Tres. Revista Imaginaria.");
    // con año, el año
    let con_anio = Referencia { anio: Some(2026), ..v[0].clone() };
    assert!(!con_anio.en_prensa() && apa(&con_anio).0.contains("(2026)"));
    // va y vuelve, y se reconoce como lo escriben otros programas
    for t in [escribir_ris(&v), escribir_bibtex(&v)] {
        let r = leer_todas(&t);
        assert!(r.len() == 3 && r.iter().all(Referencia::en_prensa), "{t}");
    }
    for t in ["@article{a, title={T}, author={Vega, Ana}, year={forthcoming}}", "@article{a, title={T}, pubstate={inpress}}", "TY  - JOUR\nTI  - T\nPY  - In press\nER  - \n"] {
        assert!(leer_todas(t)[0].en_prensa(), "{t}");
    }
    assert!(!leer_todas("TY  - JOUR\nTI  - T\nPY  - 2020\nER  - \n")[0].en_prensa() && !dice_en_prensa("prensa escrita") && dice_en_prensa("0000-00-00 in press"));
}

fn leer_todas(t: &str) -> Vec<Referencia> {
    if t.starts_with('@') { leer_bibtex(t) } else { leer_ris(t) }
}

/// En la lista, en el texto y en otro estilo.
#[test]
fn en_prensa_en_cada_estilo() {
    use crate::estilos::{abrir, plano, Citada};
    let v = [obra("Antes", "Vega, Ana", Some(2025)), en_prensa("Uno", "Vega, Ana"), en_prensa("Dos", "Vega, Ana"), obra("Sin", "Vega, Ana", None)];
    let nada = std::path::Path::new("/no-existe");
    let en = |estilo: &str, idioma: &str| {
        let citas: Vec<Vec<Citada>> = (0..4).map(|obra| vec![Citada { obra, en_la_frase: obra == 1, ..Default::default() }]).collect();
        let e = abrir(nada, estilo).unwrap().escribir(&v, &citas, idioma);
        (e.citas.iter().map(|c| plano(c)).collect::<Vec<_>>(), e.lista.into_iter().map(|x| x.0).collect::<Vec<_>>())
    };
    let (citas, lista) = en("apa", "es");
    assert_eq!(citas, ["(Vega, 2025)", "Vega (en prensa-b)", "(Vega, en prensa-a)", "(Vega, s. f.)"]);
    assert!(lista[0].contains("(s. f.)") && lista[1].contains("(2025)") && lista[2].contains("(en prensa-a). Dos") && lista[3].contains("(en prensa-b). Uno"), "{lista:#?}");
    for (estilo, idioma) in [("chicago", "en"), ("vancouver", "en"), ("abnt", "es"), ("harvard", "es")] {
        let Ok(e) = abrir(nada, estilo) else { continue };
        let todo = format!("{:?}", { let x = e.escribir(&v, &[vec![Citada { obra: 1, ..Default::default() }]], idioma); (x.citas.iter().map(|c| plano(c)).collect::<Vec<_>>(), x.lista) });
        assert!(todo.contains(if idioma == "en" { "in press" } else { "en prensa" }) && !todo.contains("29"), "{estilo}: {todo}");
        println!("{estilo}: {todo}");
    }
}

/// La ñ es una letra: va después de la n, no con ella. En inglés, no.
#[test]
fn la_enie_va_detras_de_la_ene() {
    let mut v = ["Ñandú", "Nuñez", "nz", "Núñez", "Nunzio", "Ola", "Álvarez", "Azar", "Nunez"].to_vec();
    v.sort_by(|a, b| texto::comparar(a, b));
    assert_eq!(v, ["Álvarez", "Azar", "Nunez", "Nunzio", "Nuñez", "Núñez", "nz", "Ñandú", "Ola"]);
    let o = |a: &str, en: bool| crate::estilos::orden(&obra("T", a, Some(2020)), en);
    assert!(o("Nunzio, A.", false) < o("Nuñez, A.", false) && o("Nuñez, A.", true) < o("Nunzio, A.", true));
    assert!(o("Muñoz, B.", false) > o("Munz, B.", false) && o("Pérez, A.", false) < o("Pérez, B.", false));
}
