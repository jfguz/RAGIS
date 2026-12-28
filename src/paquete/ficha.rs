//! Lo que acompaña al paquete: quién lo firma, el LÉEME, cómo citarlo, la ficha RO-Crate y las huellas de cada archivo.
use super::{Paquete, Pieza};
use crate::proyecto::Proyecto;
use crate::util::{malo, sha256, Res};
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};

#[derive(Serialize, Deserialize, Default, Debug, Clone, PartialEq)]
#[serde(default)]
pub struct Autor {
    /// «Apellido, Nombre»
    pub nombre: String,
    pub orcid: String,
    pub filiacion: String,
}

#[derive(Serialize, Deserialize, Default, Debug, Clone, PartialEq)]
#[serde(default)]
pub struct Firma {
    pub titulo: String,
    pub autores: Vec<Autor>,
    pub descripcion: String,
    pub palabras: Vec<String>,
    pub licencia: String,
    pub version: String,
}

/// Clave SPDX, qué permite y su dirección.
pub const LICENCIAS: &[(&str, &str, &str)] = &[
    ("", "Sin elegir: nadie más puede reutilizarlo", ""),
    ("CC-BY-4.0", "CC BY 4.0: cualquiera puede usarlo si te cita", "https://creativecommons.org/licenses/by/4.0/"),
    ("CC-BY-SA-4.0", "CC BY-SA 4.0: si te cita y comparte igual", "https://creativecommons.org/licenses/by-sa/4.0/"),
    ("CC-BY-NC-4.0", "CC BY-NC 4.0: si te cita y no es para vender", "https://creativecommons.org/licenses/by-nc/4.0/"),
    ("CC0-1.0", "CC0: sin condiciones", "https://creativecommons.org/publicdomain/zero/1.0/"),
];

/// Los nombres de las partes, en inglés, para el LÉEME.
pub(super) const EN: &[(&str, &str)] = &[
    ("proyecto", "Protocol, preregistration, and plan"),
    ("literatura", "Literature"),
    ("datos", "Study data"),
    ("analisis", "Analysis"),
    ("codigos", "Codebook"),
    ("citas", "What people said"),
    ("ia", "AI use"),
    ("auditoria", "Audit record"),
    ("textos", "AI and audit texts"),
];

/// El último carácter de un ORCID es de control (ISO 7064, módulo 11-2).
pub fn orcid_valido(o: &str) -> bool {
    let c: Vec<char> = o.chars().filter(|c| *c != '-').collect();
    if o.len() != 19 || c.len() != 16 || !c[..15].iter().all(char::is_ascii_digit) || !o.split('-').all(|g| g.len() == 4) {
        return false;
    }
    let suma = c[..15].iter().filter_map(|x| x.to_digit(10)).fold(0, |a, x| (a + x) * 2);
    let resto = (12 - suma % 11) % 11;
    c[15] == if resto == 10 { 'X' } else { char::from_digit(resto, 10).unwrap_or('?') }
}

impl Firma {
    pub fn revisada(mut self) -> Res<Firma> {
        let corto = |s: &str, n: usize| s.trim().chars().take(n).collect::<String>();
        self.titulo = corto(&self.titulo, 300);
        self.descripcion = corto(&self.descripcion, 5000);
        self.version = corto(&self.version, 30);
        self.palabras = self.palabras.iter().map(|p| corto(p, 80)).filter(|p| !p.is_empty()).take(30).collect();
        self.autores.retain(|a| !a.nombre.trim().is_empty());
        for a in &mut self.autores {
            (a.nombre, a.filiacion) = (corto(&a.nombre, 200), corto(&a.filiacion, 300));
            a.orcid = a.orcid.trim().trim_start_matches("https://orcid.org/").to_uppercase();
            if !a.orcid.is_empty() && !orcid_valido(&a.orcid) {
                return Err(malo(format!("El ORCID de {} no es válido: revisa sus cifras.", a.nombre)));
            }
        }
        if !LICENCIAS.iter().any(|l| l.0 == self.licencia) {
            return Err(malo("Esa licencia no está en la lista."));
        }
        Ok(self)
    }
}

fn yaml(s: &str) -> String {
    format!("\"{}\"", s.replace('\\', "\\\\").replace('"', "\\\"").replace('\n', " "))
}

fn cita_cff(f: &Firma, titulo: &str, dia: &str, en: bool) -> String {
    let mut s = format!("cff-version: 1.2.0\nmessage: {}\ntype: dataset\ntitle: {}\nauthors:\n", yaml(if en { "If you use this material, please cite it." } else { "Si usas este material, cítalo." }), yaml(titulo));
    for a in &f.autores {
        match a.nombre.split_once(',') {
            Some((ap, n)) => s += &format!("  - family-names: {}\n    given-names: {}\n", yaml(ap.trim()), yaml(n.trim())),
            None => s += &format!("  - name: {}\n", yaml(&a.nombre)),
        }
        if !a.orcid.is_empty() {
            s += &format!("    orcid: \"https://orcid.org/{}\"\n", a.orcid);
        }
        if !a.filiacion.is_empty() && a.nombre.contains(',') {
            s += &format!("    affiliation: {}\n", yaml(&a.filiacion));
        }
    }
    s += &format!("date-released: \"{dia}\"\n");
    for (k, v) in [("version", &f.version), ("license", &f.licencia), ("abstract", &f.descripcion)] {
        if !v.is_empty() {
            s += &format!("{k}: {}\n", yaml(v));
        }
    }
    if !f.palabras.is_empty() {
        s += &format!("keywords:\n{}", f.palabras.iter().map(|p| format!("  - {}\n", yaml(p))).collect::<String>());
    }
    s
}

fn tipo_de(ruta: &str) -> &'static str {
    match ruta.rsplit('.').next().unwrap_or("") {
        "csv" => "text/csv",
        "json" => "application/json",
        "md" => "text/markdown",
        "svg" => "image/svg+xml",
        "py" => "text/x-python",
        "R" => "text/x-r",
        "bib" => "application/x-bibtex",
        _ => "text/plain",
    }
}

/// La ficha del paquete según RO-Crate 1.1: la leen repositorios y programas.
fn ro_crate(q: &Paquete, f: &Firma, titulo: &str, dia: &str) -> String {
    let id = |x: &str| json!({"@id": x});
    let quien = |a: &Autor| if a.orcid.is_empty() { format!("#{}", super::llano(&a.nombre)) } else { format!("https://orcid.org/{}", a.orcid) };
    let licencia = LICENCIAS.iter().find(|l| l.0 == f.licencia && !l.0.is_empty());
    let mut raiz = json!({"@id": "./", "@type": "Dataset", "name": titulo, "datePublished": dia,
        "description": if f.descripcion.is_empty() { titulo } else { &f.descripcion },
        "author": f.autores.iter().map(|a| id(&quien(a))).collect::<Vec<_>>(),
        "hasPart": q.piezas.iter().map(|p| id(&p.ruta)).collect::<Vec<_>>()});
    if let Some(l) = licencia {
        raiz["license"] = id(l.2);
    }
    if !f.palabras.is_empty() {
        raiz["keywords"] = json!(f.palabras.join(", "));
    }
    if !f.version.is_empty() {
        raiz["version"] = json!(f.version);
    }
    let mut g = vec![json!({"@id": "ro-crate-metadata.json", "@type": "CreativeWork", "conformsTo": id("https://w3id.org/ro/crate/1.1"), "about": id("./")}), raiz];
    for a in &f.autores {
        let mut x = json!({"@id": quien(a), "@type": "Person", "name": a.nombre});
        if !a.filiacion.is_empty() {
            x["affiliation"] = json!(a.filiacion);
        }
        g.push(x);
    }
    if let Some(l) = licencia {
        g.push(json!({"@id": l.2, "@type": "CreativeWork", "name": l.0}));
    }
    g.push(json!({"@id": "#ragis", "@type": "SoftwareApplication", "name": "RAGIS", "version": crate::VERSION}));
    g.extend(q.piezas.iter().map(|p| json!({"@id": p.ruta, "@type": "File", "name": p.que, "encodingFormat": tipo_de(&p.ruta), "contentSize": p.datos.len().to_string(), "sha256": sha256(&p.datos)})));
    for (base, con_datos) in &q.analisis {
        let mut x = json!({"@id": format!("#{}", base.rsplit('/').next().unwrap_or("")), "@type": "CreateAction", "name": base, "instrument": id(&format!("{base}/{}", q.d("guion.py", "script.py"))), "result": id(&format!("{base}/{}", q.d("resultado.json", "result.json")))});
        if *con_datos && q.piezas.iter().any(|p| p.ruta == format!("{base}/datos.csv")) {
            x["object"] = id(&format!("{base}/datos.csv"));
        }
        g.push(x);
    }
    serde_json::to_string_pretty(&json!({"@context": "https://w3id.org/ro/crate/1.1/context", "@graph": g})).unwrap_or_default()
}

fn leeme(q: &Paquete, p: &Proyecto, f: &Firma, titulo: &str, dia: &str) -> String {
    let d = |es: &str, en: &str| q.d(es, en).to_string();
    let mut s = format!("# {titulo}\n\n");
    if !f.autores.is_empty() {
        for a in &f.autores {
            let mas: Vec<String> = [(!a.orcid.is_empty()).then(|| format!("https://orcid.org/{}", a.orcid)), (!a.filiacion.is_empty()).then(|| a.filiacion.clone())].into_iter().flatten().collect();
            s += &format!("- {}{}\n", a.nombre, if mas.is_empty() { String::new() } else { format!(" ({})", mas.join("; ")) });
        }
        s.push('\n');
    }
    s += &format!("{dia}{}\n\n", if f.version.is_empty() { String::new() } else { format!(" · {} {}", d("versión", "version"), f.version) });
    for x in [&f.descripcion, &p.pregunta] {
        if !x.is_empty() {
            s += &format!("{x}\n\n");
        }
    }
    s += &format!("## {}\n\n| {} | {} |\n|---|---|\n", d("Qué hay aquí", "What is here"), d("Archivo", "File"), d("Qué es", "What it is"));
    for x in &q.piezas {
        s += &format!("| `{}` | {} |\n", x.ruta, x.que.replace('|', "\\|").replace('\n', " "));
    }
    if !q.analisis.is_empty() {
        let python = if q.python.is_empty() { "3".to_string() } else { q.python.iter().cloned().collect::<Vec<_>>().join(", ") };
        s += &format!("\n## {}\n\n{}\n\n```\ncd {}\npython3 -m pip install -r requirements.txt\npython3 {}\n```\n\n{}\n", d("Repetir los análisis", "Repeating the analyses"),
            d("Se calcularon con Python {} y los paquetes de `requirements.txt`. Con otras versiones cercanas también funciona, aunque alguna cifra puede variar. El programa repite cada análisis y lo compara con lo guardado, hasta la sexta cifra:",
                "They were calculated with Python {} and the packages in `requirements.txt`. Nearby versions also work, although some figures may vary. The program repeats each analysis and compares it with what was saved, to six figures:").replace("{}", &python), d("4_analisis", "4_analysis"), d("comprobar.py", "check.py"),
            d("Cada carpeta lleva también el mismo análisis en R (`guion.R`). R y Python pueden diferir un poco en algunos métodos.", "Each folder also has the same analysis in R (`script.R`). R and Python may differ slightly in some methods."));
    }
    s += &format!("\n## {}\n\n{}\n\n```\nshasum -a 256 -c SHA256SUMS\n```\n", d("Comprobar que nada cambió", "Checking that nothing changed"),
        d("`SHA256SUMS` tiene la huella de cada archivo. En macOS y Linux:", "`SHA256SUMS` has the hash of each file. On macOS and Linux:"));
    let audita = |fin: &str| q.piezas.iter().any(|p| p.ruta.starts_with("7_") && p.ruta.ends_with(fin));
    if audita(".py") {
        s += &format!("\n{}\n", d("En el archivo de auditoría, cada huella sale de la acción y de la huella anterior: no se puede quitar ni cambiar una sin que se note. Lo comprueba `7_auditoria/comprobar.py`.",
            "In the audit record, each hash comes from the action and the previous hash: none can be removed or changed without it showing. `7_audit/check.py` checks it."));
    } else if audita(".csv") {
        s += &format!("\n{}\n", d("En el archivo de auditoría, cada huella sale de la acción y de la huella anterior: no se puede quitar ni cambiar una sin que se note. Sin la columna `detalle` no se pueden volver a calcular; quien firma conserva el archivo entero, que termina en el mismo sello.",
            "In the audit record, each hash comes from the action and the previous hash: none can be removed or changed without it showing. Without the `detalle` column they cannot be recomputed; the authors keep the full file, which ends in the same seal."));
    }
    s += &format!("\n## {}\n\n", d("Qué no va", "What is not here"));
    s += &q.fuera.iter().map(|x| format!("- {x}\n")).collect::<String>();
    s += &format!("- {}\n", d("Los artículos leídos: tienen sus propios derechos. Cada referencia lleva su DOI.", "The articles read: they have their own rights. Each reference has its DOI."));
    let l = LICENCIAS.iter().find(|l| l.0 == f.licencia && !l.0.is_empty());
    s += &format!("\n## {}\n\n{}\n", d("Licencia", "Licence"), l.map(|l| format!("{} ({})", l.0, l.2)).unwrap_or_else(|| d("No se ha elegido ninguna: para reutilizarlo hay que pedir permiso a quien firma.", "None has been chosen: ask the authors for permission to reuse it.")));
    s + &format!("\n{} RAGIS {}.\n", d("Preparado con", "Prepared with"), crate::VERSION)
}

/// Añade los cuatro archivos que explican los demás. Las huellas, al final: cubren todo lo anterior.
pub fn acompanar(q: &mut Paquete, p: &Proyecto, f: &Firma, dia: &str) {
    let titulo = [f.titulo.as_str(), p.nombre.as_str(), q.d("Investigación", "Research")].into_iter().find(|t| !t.is_empty()).unwrap_or_default().to_string();
    let texto = leeme(q, p, f, &titulo, dia);
    q.piezas.insert(0, Pieza { ruta: "README.md".into(), que: q.d("Este archivo", "This file").into(), datos: texto.into_bytes() });
    if !f.autores.is_empty() {
        q.pon("CITATION.cff".into(), q.d("Cómo citarlo", "How to cite it"), cita_cff(f, &titulo, dia, q.en));
    }
    let crate_ = ro_crate(q, f, &titulo, dia);
    q.pon("ro-crate-metadata.json".into(), q.d("Ficha del paquete para programas (RO-Crate 1.1)", "Package record for programs (RO-Crate 1.1)"), crate_);
    let huellas: String = q.piezas.iter().map(|p| format!("{}  {}\n", sha256(&p.datos), p.ruta)).collect();
    q.pon("SHA256SUMS".into(), q.d("La huella de cada archivo", "The hash of each file"), huellas);
}

/// Lo que haya de JSON en una pieza, para las pruebas y la vista previa.
pub fn json_de(q: &Paquete, ruta: &str) -> Value {
    q.piezas.iter().find(|p| p.ruta == ruta).and_then(|p| serde_json::from_slice(&p.datos).ok()).unwrap_or_default()
}
