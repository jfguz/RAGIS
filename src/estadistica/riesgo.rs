//! Qué variables pueden llevar a una persona concreta: solas (un correo) o juntas (edad, sexo y ciudad).
use super::{Tabla, Variable};
use std::collections::HashMap;

/// ¿Parece decir quién es la persona? Por el nombre de la columna o por la forma de los datos.
pub fn identifica(v: &Variable, t: &Tabla, i: usize) -> bool {
    const PALABRAS: [&str; 24] = [
        "nombre", "nombres", "apellido", "apellidos", "name", "surname", "correo", "email", "mail", "telefono", "celular", "movil", "phone", "whatsapp", "dni", "cedula", "ci", "pasaporte", "passport", "direccion", "domicilio", "address",
        "ip", "instagram",
    ];
    let llano = crate::texto::normalizar(&format!("{} {}", v.nombre, v.etiqueta).replace(['_', '-', '.'], " "));
    if v.receta.is_none() && v.valores.is_empty() && llano.split_whitespace().any(|p| PALABRAS.contains(&p.trim_matches(|c: char| !c.is_alphanumeric()))) {
        return true;
    }
    let (mut n, mut si) = (0, 0);
    for x in t.datos(i).flatten().take(200) {
        n += 1;
        si += usize::from(x.split_once('@').is_some_and(|(a, b)| !a.is_empty() && b.contains('.') && !x.contains(' ')));
    }
    n > 0 && si * 2 > n
}

/// Las que parecen identificar a alguien, y las copias que se hicieron de ellas.
pub fn quien_es(t: &Tabla) -> Vec<String> {
    let directas: Vec<&str> = t.variables.iter().enumerate().filter(|(i, v)| identifica(v, t, *i)).map(|(_, v)| v.nombre.as_str()).collect();
    let copia = |v: &Variable| v.receta.as_ref().is_some_and(|r| r.como == "recodificar" && r.de.iter().any(|d| directas.contains(&d.as_str())));
    t.variables.iter().filter(|v| directas.contains(&v.nombre.as_str()) || copia(v)).map(|v| v.nombre.clone()).collect()
}

/// Los datos corrientes que juntos señalan a alguien, y cuántos casos son los únicos con su combinación.
pub fn unicos<'a>(t: &'a Tabla, quitadas: &[String]) -> Option<(Vec<&'a str>, usize)> {
    const JUNTAS: [&str; 40] = [
        "edad", "age", "sexo", "sex", "genero", "gender", "pais", "country", "ciudad", "city", "departamento", "provincia", "region", "localidad", "barrio", "municipio", "ocupacion", "occupation", "profesion", "profession", "trabajo", "job", "cargo",
        "nacimiento", "birth", "educacion", "education", "estudios", "escolaridad", "civil", "marital", "religion", "etnia", "ethnicity", "raza", "race", "nacionalidad", "nationality", "institucion", "escuela",
    ];
    let is: Vec<usize> = (0..t.variables.len())
        .filter(|&i| {
            let v = &t.variables[i];
            let llano = crate::texto::normalizar(&format!("{} {}", v.nombre, v.etiqueta).replace(['_', '-', '.'], " "));
            v.receta.is_none() && !quitadas.contains(&v.nombre) && llano.split_whitespace().any(|p| JUNTAS.contains(&p.trim_matches(|c: char| !c.is_alphanumeric())))
        })
        .collect();
    if is.is_empty() {
        return None;
    }
    let mut cuentas: HashMap<Vec<&str>, usize> = HashMap::new();
    t.filas.iter().for_each(|f| *cuentas.entry(is.iter().map(|&i| f[i].as_str()).collect()).or_default() += 1);
    let n = cuentas.values().filter(|n| **n == 1).count();
    (n > 0).then(|| (is.iter().map(|&i| t.variables[i].nombre.as_str()).collect(), n))
}
