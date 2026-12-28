//! Títulos y nombres que llevan su propia forma: «p53», «Smith & Nephew».
use super::*;

fn obra(titulo: &str, autores: &str) -> Referencia {
    Referencia { titulo: titulo.into(), autores: autores.into(), anio: Some(2020), revista: "Revista Imaginaria".into(), tipo: "article".into(), ..Default::default() }
}

#[test]
fn p53_no_es_p53() {
    let r = [obra("p53 and cancer in the elderly", "Vega, Ana"), obra("mRNA vaccines: iPhone users", "Vega, Ana"), obra("COVID-19, HbA1c and pH in McDonald’s data with lavaanR and IL-6", "Vega, Ana")];
    for (id, ..) in ESTILOS {
        let l = abrir(std::path::Path::new("/no-existe"), id).unwrap().lista(&r, "en");
        let todo = l.iter().map(|x| x.0.as_str()).collect::<Vec<_>>().join(" ");
        for w in ["p53 ", "mRNA", "iPhone", "COVID-19", "HbA1c", "pH ", "McDonald’s", "lavaanR", "IL-6"] {
            assert!(todo.contains(w), "{id}, {w}: {todo}");
        }
    }
    // y los que ponen Mayúsculas En Cada Palabra las siguen poniendo
    let l = abrir(std::path::Path::new("/no-existe"), "chicago").unwrap().lista(&r, "en");
    assert!(l.iter().any(|x| x.0.contains("p53 and Cancer in the Elderly")), "{l:?}");
}

#[test]
fn una_institucion_con_su_signo() {
    for (autores, frase, paren) in [
        ("{Smith & Nephew}", "Smith & Nephew (2020)", "(Smith & Nephew, 2020)"),
        ("Paz, Ana; {Smith & Nephew}", "Paz y Smith & Nephew (2020)", "(Paz & Smith & Nephew, 2020)"),
        ("{Smith & Nephew}; Paz, Ana", "Smith & Nephew y Paz (2020)", "(Smith & Nephew & Paz, 2020)"),
        ("Paz, Ana; Ibarra, Luz", "Paz e Ibarra (2020)", "(Paz & Ibarra, 2020)"),
    ] {
        let e = abrir(std::path::Path::new("/no-existe"), "apa").unwrap();
        let c = |f: bool| vec![Citada { obra: 0, en_la_frase: f, ..Default::default() }];
        let v = e.escribir(&[obra("T", autores)], &[c(true), c(false)], "es").citas;
        assert_eq!([plano(&v[0]), plano(&v[1])], [frase, paren]);
    }
}

/// La ñ detrás de la n en todos los estilos que ordenan por apellido.
#[test]
fn la_enie_en_cada_estilo() {
    let r = [obra("A", "Nunzio, Ana"), obra("B", "Nuñez, Ana"), obra("C", "Ñandú, Ana"), obra("D", "Nz, Ana"), obra("E", "Oca, Ana"), obra("F", "Álvarez, Ana")];
    for (id, ..) in ESTILOS {
        let e = abrir(std::path::Path::new("/no-existe"), id).unwrap();
        if e.numerico() || e.csl.bibliography.as_ref().is_none_or(|b| b.sort.is_none()) {
            continue;
        }
        let orden = |idioma: &str| e.lista(&r, idioma).iter().map(|x| ["Nunzio", "Nuñez", "Ñandú", "Nz", "Oca", "Álvarez"].iter().position(|a| x.0.to_lowercase().contains(&a.to_lowercase())).unwrap().to_string()).collect::<String>();
        println!("{id} {} {}", orden("es"), orden("en"));
        assert_eq!([orden("es"), orden("en")], ["501324", "521034"], "{id}");
    }
}
