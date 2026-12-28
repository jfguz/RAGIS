//! El mismo análisis en R, para correrlo en RStudio junto a `datos.csv`.
use super::{catalogo::Pedido, Tipo};
use serde_json::Value;
use std::collections::{BTreeMap, BTreeSet};

mod ampliados;
mod analisis;
mod agrupados;
mod imputar;
mod modelos;

type Nombres<'a> = BTreeMap<&'a str, String>;

/// Lo que no se ve o cambia el sentido de lo que se lee: controles, saltos de línea de Unicode y marcas de dirección.
fn escondido(c: char) -> bool {
    c.is_control() || matches!(c, '\u{2028}' | '\u{2029}' | '\u{200e}' | '\u{200f}' | '\u{202a}'..='\u{202e}' | '\u{2066}'..='\u{2069}')
}

/// Un texto entre comillas para R. **Todo lo que escribe la persona** (nombres, etiquetas, códigos, títulos) entra en un guion
/// por aquí o por `comentario`, también en el metaanálisis y en la matriz: un salto de línea o unas comillas en un nombre no
/// pueden ejecutar nada en el R de quien abre el guion. RStudio toma el retorno de carro por un salto de línea.
pub fn cadena(s: &str) -> String {
    let mut t = String::from("\"");
    for c in s.chars().filter(|c| *c != '\0') {
        match c {
            '\\' | '"' => t.extend(['\\', c]),
            '\n' => t += "\\n",
            '\r' => t += "\\r",
            '\t' => t += "\\t",
            c if escondido(c) => t += &format!("\\u{:04x}", c as u32),
            c => t.push(c),
        }
    }
    t + "\""
}

/// Un texto de la persona dentro de un comentario: siempre en una sola línea.
pub fn comentario(s: &str) -> String {
    s.chars().map(|c| if escondido(c) { ' ' } else { c }).collect()
}

/// Un comentario del guion, en su idioma.
fn nota(en: bool, es: &str, ingles: &str) -> String {
    format!("# {}\n", if en { ingles } else { es })
}

/// El principio de los guiones: qué paquetes hacen falta y, si falta alguno o los datos, un aviso que dice qué hacer.
pub fn cabecera(paquetes: &[&str], datos: Option<&str>, en: bool) -> String {
    let mut s = String::new();
    let lista = vector(paquetes);
    if !paquetes.is_empty() {
        s += &nota(en, "Paquetes que hacen falta (una sola vez):", "Packages needed (only once):");
        s += &format!("# install.packages({lista})\n");
        s += &format!(
            "faltan <- Filter(function(x) !requireNamespace(x, quietly = TRUE), {lista})\nif (length(faltan)) stop({}, paste0('\"', faltan, '\"', collapse = \", \"), \"))\", call. = FALSE)\n",
            cadena(if en { "Some R packages are missing. Run this once: install.packages(c(" } else { "Faltan paquetes de R. Ejecuta esto una vez: install.packages(c(" })
        );
    }
    if let Some(d) = datos {
        let que = if en {
            format!("Cannot find {d}. Put it next to this script and, in RStudio, choose Session > Set Working Directory > To Source File Location.")
        } else {
            format!("No encuentro {d}. Ponlo junto a este guion y, en RStudio, elige Session > Set Working Directory > To Source File Location.")
        };
        s += &format!("if (!file.exists({})) stop({}, call. = FALSE)\n", cadena(d), cadena(&que));
    }
    paquetes.iter().for_each(|x| s += &format!("library({x})\n"));
    s + "\n"
}

/// Una palabra que R se guarda para sí.
pub fn reservada(s: &str) -> bool {
    ["if", "else", "for", "while", "function", "in", "next", "break", "TRUE", "FALSE", "NULL", "NA", "Inf", "NaN", "repeat"].contains(&s) || s.starts_with("NA_")
}

/// Un nombre que R y lavaan acepten sin comillas.
fn llano(n: &str, usados: &mut BTreeSet<String>) -> String {
    let mut s: String = n.chars().map(|c| if c.is_ascii_alphanumeric() || c == '_' || c == '.' { c } else { '_' }).collect();
    if !s.starts_with(|c: char| c.is_ascii_alphabetic()) {
        s.insert(0, 'v');
    }
    if reservada(&s) {
        s.push('_');
    }
    super::nombre_libre(&s, usados)
}

/// Varios textos como un vector de R.
fn vector<T: AsRef<str>>(v: impl IntoIterator<Item = T>) -> String {
    format!("c({})", v.into_iter().map(|x| cadena(x.as_ref())).collect::<Vec<_>>().join(", "))
}

pub fn guion(p: &Pedido) -> String {
    let par = &p.parametros;
    let en = par["idioma"] == "en";
    let mut usados = BTreeSet::from(["d".to_string()]);
    let n: BTreeMap<&str, String> = p.usadas.iter().map(|x| (x.as_str(), llano(x, &mut usados))).collect();
    let mut s = format!("# RAGIS {} · {}\n", env!("CARGO_PKG_VERSION"), p.analisis.id);
    s += &cabecera(&analisis::paquetes(p), (!p.usadas.is_empty()).then_some("datos.csv"), en);
    if !p.usadas.is_empty() {
        s += &datos(p, &n, en);
    }
    s + &analisis::cuerpo(p, &n, &mut usados, en)
}

/// Un texto que hay que encontrar en el CSV: al leerlo, R deja los retornos de carro en saltos de línea.
fn leido(s: &str) -> String {
    s.replace("\r\n", "\n").replace('\r', "\n")
}

/// Los datos como los lee RAGIS: los valores perdidos fuera, los números como números y las categorías por su código, en un
/// orden que no depende del idioma del equipo. De ese orden salen la categoría de referencia y qué suceso se predice.
fn datos(p: &Pedido, n: &BTreeMap<&str, String>, en: bool) -> String {
    let par = &p.parametros;
    let mut s = String::from("d <- read.csv(\"datos.csv\", colClasses = \"character\", check.names = FALSE, encoding = \"UTF-8\", na.strings = \"\")\n");
    s += &format!("d <- d[{}]\n", vector(p.usadas.iter().map(|x| leido(x))));
    s += &format!("names(d) <- {}\n", vector(p.usadas.iter().map(|x| &n[x.as_str()])));
    let mut variables = String::new();
    for x in &p.usadas {
        let (v, r) = (&par["variables"][x], &n[x.as_str()]);
        let perdidos: Vec<String> = v["perdidos"].as_array().into_iter().flatten().filter_map(Value::as_str).map(leido).collect();
        if !perdidos.is_empty() {
            variables += &format!("d${r}[d${r} %in% {}] <- NA\n", vector(perdidos));
        }
        let numero = es_numero(p, x);
        // en las variables que hacen de grupo, los números son códigos
        let de_grupo = par["grupo"].as_str() == Some(x) || (p.analisis.id == "logistica" && par["dependiente"].as_str() == Some(x));
        if p.analisis.id == "tabla_cruzada" && numero {
            variables += &format!("d${r} <- factor(as.numeric(d${r}))\n");
        } else if numero && !de_grupo {
            variables += &format!("d${r} <- as.numeric(d${r})\n");
            continue;
        } else if numero {
            variables += &format!("d${r} <- en_orden(ifelse(is.na(d${r}), NA, sprintf(\"%.15g\", as.numeric(d${r}))))\n");
        } else {
            variables += &format!("d${r} <- en_orden(d${r})\n");
        }
        let (codigos, rotulos): (Vec<String>, Vec<&str>) = v["valores"].as_object().into_iter().flatten().filter_map(|(k, e)| Some((leido(k), e.as_str()?))).unzip();
        if !codigos.is_empty() {
            variables += &format!("levels(d${r}) <- rotular(levels(d${r}), {}, {})\n", vector(codigos), vector(rotulos));
        }
    }
    if variables.contains("en_orden(") {
        s += &nota(en, "Las categorías, en el orden de RAGIS: el de sus códigos, igual en cualquier equipo.", "Categories in RAGIS’s order: that of their codes, the same on any computer.");
        s += "en_orden <- function(x) {\n  u <- sort(unique(x), method = \"radix\")\n  if (all(grepl(\"^-?[0-9]+([.][0-9]+)?$\", u))) u <- u[order(as.numeric(u))]   # 1, 2, 10\n  factor(x, levels = u)\n}\n";
    }
    if variables.contains("rotular(") {
        s += &nota(en, "Dos códigos con la misma etiqueta siguen siendo dos categorías.", "Two codes with the same label remain two categories.");
        s += "rotular <- function(x, codigos, rotulos) {\n  i <- match(x, codigos)\n  make.unique(ifelse(is.na(i), x, rotulos[i]), sep = \" \")\n}\n";
    }
    s += &variables;
    let con_huecos = ["describir", "correlaciones", "porcentajes", "perdidos"].contains(&p.analisis.id) || ["fiml", "imputar"].contains(&p.parametros["opciones"]["faltan"].as_str().unwrap_or(""));
    if !con_huecos {
        s += &format!("d <- droplevels(na.omit(d))\ncat({}, nrow(d), \"\\n\")\n", cadena(if en { "Complete rows:" } else { "Filas completas:" }));
    }
    s + "\n"
}

fn es_numero(p: &Pedido, x: &str) -> bool {
    serde_json::from_value::<Tipo>(p.parametros["variables"][x]["tipo"].clone()).is_ok_and(Tipo::es_numero)
}
