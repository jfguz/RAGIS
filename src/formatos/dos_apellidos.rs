//! «Francisco Javier Abad Zamora» firma «Abad Zamora», no «Zamora»: quien usa dos apellidos, cuando la base da el nombre
//! entero y no dice dónde empiezan. Se decide por los nombres de pila que se conocen; si no está claro, el último es el apellido.
use super::personas::{es_sufijo, PARTICULAS};
use super::{es_institucion, invertir_nombre};
use crate::codigos::nombres::puede_ser_de_pila;

/// Apellidos corrientes que también son nombres: entre un nombre y otro apellido, son el primer apellido («Elena Lorenzo Serrano»).
const TAMBIEN_APELLIDOS: &str = " vicente tomas simon salvador lucas gregorio nicolas german flor paz luz rosario trinidad cristobal bruno mateo bernardo felix abraham isidro esteban fermin camilo elias matias oliver miguel ramon ";
/// Los que lo son incluso detrás de «José» o «María», que casi siempre llevan otro nombre: «José Alonso Pérez».
const CASI_SIEMPRE_APELLIDOS: &str = " alonso martin marcos benito lorenzo santiago roman franco domingo gil leon cruz rey blanca ";
const LLEVAN_OTRO: &str = " jose juan maria ana luis carlos ma francisco pedro jesus miguel ";

fn en(lista: &str, n: &str) -> bool {
    lista.contains(&format!(" {} ", crate::texto::normalizar(n)))
}

fn inicial(t: &str) -> bool {
    let letras = t.chars().filter(|c| c.is_alphabetic()).count();
    (1..=2).contains(&letras) && t.starts_with(char::is_uppercase) && (t.ends_with('.') || t.chars().all(|c| !c.is_lowercase()))
}

/// «de la Fuente» y «del Rocío» cuentan como una sola palabra.
fn palabras(n: &str) -> Vec<String> {
    let (mut v, mut suelto): (Vec<String>, String) = (vec![], String::new());
    for p in n.split_whitespace() {
        suelto.push_str(p);
        if PARTICULAS.contains(&p) {
            suelto.push(' ');
        } else {
            v.push(std::mem::take(&mut suelto));
        }
    }
    if !suelto.is_empty() {
        v.push(suelto.trim().to_string());
    }
    v
}

/// Con los dos apellidos delante. `en_espanol`: la obra está en español, y basta con que haya dos posibles apellidos; si no,
/// hace falta reconocer el nombre de pila.
pub fn invertir_con_dos_apellidos(n: &str, en_espanol: bool) -> String {
    partir(n, en_espanol).map(|(de_pila, apellidos)| format!("{apellidos}, {de_pila}")).unwrap_or_else(|| invertir_nombre(n))
}

fn partir(n: &str, en_espanol: bool) -> Option<(String, String)> {
    let sueltas: Vec<&str> = n.split_whitespace().collect();
    if n.contains(',') || es_sufijo(sueltas.last()?) || sueltas.iter().any(|p| matches!(*p, "y" | "e" | "i")) || es_institucion(n) {
        return None;
    }
    let v = palabras(n);
    if v.len() < 3 {
        return None;
    }
    let ultima = |i: usize| v[i].rsplit(' ').next().unwrap_or("");
    let iniciales = v[..v.len() - 1].iter().take_while(|p| inicial(p)).count();
    if !en_espanol && !puede_ser_de_pila(&v[0]) {
        return None;
    }
    let ambiguos = |p: &str| en(CASI_SIEMPRE_APELLIDOS, p) || !en(LLEVAN_OTRO, &v[0]) && en(TAMBIEN_APELLIDOS, p);
    let mut k = iniciales.max(1);
    while k < v.len() - 1 && (inicial(&v[k]) || puede_ser_de_pila(ultima(k))) {
        // detrás de una inicial en medio ya solo hay apellidos: «Jose H. Marco Salvador»
        if v.len() - k == 2 && !inicial(&v[k]) && !v[k].contains(' ') && (ambiguos(&v[k]) || iniciales == 0 && inicial(&v[k - 1])) {
            break;
        }
        k += 1;
    }
    let con_guion = |i: usize| v[i].contains(['-', '\u{2010}']);
    // «Andrea López-Fernández» ya los trae unidos: lo de delante es otro nombre
    if v.len() - k == 2 && con_guion(v.len() - 1) && !con_guion(k) {
        return None;
    }
    // «Ponce de León Chelle»: el primero ya es compuesto
    let compuesto = v.len() - k == 3 && v[k + 1].contains(' ') && !v[k].contains(' ');
    k = if compuesto { k } else { k.max(v.len() - 2) };
    (compuesto || v.len() - k == 2).then(|| (v[..k].join(" "), v[k..].join(" ")))
}

#[cfg(test)]
mod pruebas {
    use super::*;

    #[test]
    fn los_dos_apellidos_de_quien_los_usa() {
        for (n, bien) in [
            ("Francisco Javier Abad Zamora", "Abad Zamora, Francisco Javier"),
            ("Iranzu Hermoso de Mendoza", "Hermoso de Mendoza, Iranzu"),
            ("Pablo Usán Supervía", "Usán Supervía, Pablo"),
            ("Carlos Salavera Bordás", "Salavera Bordás, Carlos"),
            ("María del Rocío Hernández Pozo", "Hernández Pozo, María del Rocío"),
            ("Juan de Dios Pérez Soto", "Pérez Soto, Juan de Dios"),
            ("M. A. Terán Pérez", "Terán Pérez, M. A."),
            // un solo apellido detrás de dos nombres
            ("María Celeste Cerdá", "Cerdá, María Celeste"),
            ("José Miguel Zapata", "Zapata, José Miguel"),
            ("Juan Martínez", "Martínez, Juan"),
            // un nombre que ahí es apellido
            ("Elena Lorenzo Serrano", "Lorenzo Serrano, Elena"),
            ("José Alonso Pérez", "Alonso Pérez, José"),
            ("Rodrigo Andrés Ponce de León Chelle", "Ponce de León Chelle, Rodrigo Andrés"),
            ("José H. Marco Salvador", "Marco Salvador, José H."),
            // lo que ya se leía bien
            ("José Ortega y Gasset", "Ortega y Gasset, José"),
            ("Universidad de la República", "Universidad de la República"),
            ("Abad Zamora, Francisco", "Abad Zamora, Francisco"),
            ("Renato Maia Neto", "Maia, Renato, Neto"),
        ] {
            assert_eq!(invertir_con_dos_apellidos(n, true), bien, "{n}");
        }
        assert_eq!(invertir_con_dos_apellidos("Nora Isela Ruiz-Colorado", true), "Ruiz-Colorado, Nora Isela");
        // en otro idioma solo si el nombre se conoce
        assert_eq!(invertir_con_dos_apellidos("Cristina Liaño Arriola", false), "Liaño Arriola, Cristina");
        assert_eq!(invertir_con_dos_apellidos("Juan Carlos García-Pérez", false), "García-Pérez, Juan Carlos");
        assert_eq!(invertir_con_dos_apellidos("Lindsay Willingham Piersol", false), "Piersol, Lindsay Willingham");
    }
}
