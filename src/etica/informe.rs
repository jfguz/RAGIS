//! Los documentos que salen de aquí: el protocolo para el comité con sus requisitos por país, y el prerregistro.
use super::hoja::{self, hueco, Quien};
use super::{cambios, exigencias, lista_de, situaciones, valor, Foto, Par, Plan, Version, NORMAS, TEXTOS};
use crate::proyecto::Proyecto;
use crate::util::fecha;
use crate::word::{exacto, literal, Bloque, Bloque::*};
use std::collections::{BTreeMap, BTreeSet};
use std::sync::LazyLock;

static PAISES: LazyLock<BTreeMap<String, Par>> = LazyLock::new(|| serde_json::from_str(include_str!("paises.json")).expect("paises.json"));

/// Apartados que van en el protocolo aunque estén vacíos.
pub(super) const SIEMPRE: &[&str] = &["equipo", "antecedentes", "objetivos", "diseno", "participantes", "analisis", "riesgos", "consentimiento", "datos", "financiacion", "difusion", "cronograma"];

/// El nombre de un país; `INT` y `UE` son las bases comunes, y `XX`, ninguno.
pub fn pais(codigo: &str, en: bool) -> String {
    match codigo {
        "UE" => if en { "European Union" } else { "Unión Europea" }.into(),
        "INT" => if en { "International" } else { "Internacional" }.into(),
        "XX" | "" => String::new(),
        x => PAISES.get(x).map(|p| p.en(en).to_string()).unwrap_or_else(|| x.into()),
    }
}

fn parrafos(t: &str) -> impl Iterator<Item = Bloque> + '_ {
    t.lines().map(str::trim).filter(|l| !l.is_empty()).map(|l| match l.strip_prefix("- ").or_else(|| l.strip_prefix("• ")) {
        Some(x) => Punto(exacto(x)),
        None => Parrafo(exacto(l)),
    })
}

pub(super) fn portada(p: &Proyecto, v: Option<&Version>, en: bool, que: &str) -> Vec<Bloque> {
    let d = |es: &str, ingles: &str| if en { ingles } else { es }.to_string();
    // los nombres de las listas de «Proyecto» están en español: en inglés se traducen aquí
    let tipo = match p.tipo.as_str() {
        "cuantitativa" => d("Cuantitativa", "Quantitative"),
        "cualitativa" => d("Cualitativa", "Qualitative"),
        "mixta" => d("Mixta", "Mixed methods"),
        "revision" => d("Revisión sistemática o de alcance", "Systematic or scoping review"),
        "instrumental" => d("Creación o validación de un instrumento", "Creation or validation of an instrument"),
        "teorica" => d("Teórica o documental", "Theoretical or documentary"),
        _ => d("Sin declarar", "Not declared"),
    };
    let datos = match p.datos.as_str() {
        "ninguno" => d("Sin datos de personas", "No personal data"),
        "anonimos" => d("Anónimos", "Anonymous"),
        "identificables" => d("Identificables", "Identifiable"),
        _ => d("Sin declarar", "Not declared"),
    };
    let titulo = if p.nombre.is_empty() { hueco(&d("título de la investigación", "study title"), en) } else { literal(&p.nombre) };
    let mut filas = vec![
        vec![d("Título", "Title"), titulo.clone()],
        vec![d("Tipo de investigación", "Type of research"), tipo],
        vec![d("Países", "Countries"), p.paises.iter().map(|x| pais(x, en)).collect::<Vec<_>>().join(", ")],
        vec![d("Datos de personas", "Personal data"), datos],
    ];
    match v {
        Some(v) => {
            filas.push(vec![d("Versión", "Version"), format!("{} · {}", v.numero, fecha(v.creado))]);
            filas.push(vec![d("Huella SHA-256", "SHA-256 fingerprint"), v.huella.clone()]);
            if !v.enlace.is_empty() {
                filas.push(vec![d("Registrada en", "Registered at"), v.enlace.clone()]);
            }
        }
        None => filas.push(vec![d("Versión", "Version"), format!("{} · {}", d("Borrador", "Draft"), fecha(crate::util::ahora()))]),
    }
    vec![Titulo(1, titulo), Parrafo(format!("**{que}**")), Tabla(filas)]
}

/// Por qué se cambió, y qué, respecto de la versión anterior.
fn desviaciones(anterior: Option<&(Version, Foto)>, actual: &Plan, nota: &str, en: bool, nombre: &dyn Fn(&str) -> String) -> Vec<Bloque> {
    let d = |es: &'static str, ingles: &'static str| if en { ingles } else { es };
    let Some((v, foto)) = anterior else { return vec![] };
    let c: Vec<_> = cambios(&foto.plan, actual).into_iter().filter(|x| !nombre(&x.0).is_empty()).collect();
    if c.is_empty() && nota.is_empty() {
        return vec![];
    }
    let mut b = vec![Titulo(2, format!("{} {} ({})", d("Cambios respecto de la versión", "Changes since version"), v.numero, fecha(v.creado)))];
    if !nota.is_empty() {
        b.push(Parrafo(format!("**{}** {}", d("Motivo:", "Reason:"), literal(nota))));
    }
    if !c.is_empty() {
        let mut t = vec![vec![d("Apartado", "Section").to_string(), d("Antes", "Before").into(), d("Ahora", "Now").into()]];
        t.extend(c.iter().map(|(k, a, z)| vec![nombre(k), exacto(a), exacto(z)]));
        b.push(Tabla(t));
    }
    b
}

pub fn protocolo(p: &Proyecto, plan: &Plan, version: Option<&Version>, anterior: Option<&(Version, Foto)>, en: bool) -> Vec<Bloque> {
    let d = |es: &'static str, ingles: &'static str| if en { ingles } else { es };
    let mut b = portada(p, version, en, d("Protocolo para el comité de ética", "Protocol for the ethics committee"));
    let pedidos: BTreeSet<&str> = exigencias(p, plan).iter().filter(|(e, _)| !e.nota).map(|(e, _)| e.apartado.as_str()).collect();
    for a in &TEXTOS.apartados {
        let t = valor(plan, "campos", &a.id);
        if t.is_empty() && !SIEMPRE.contains(&a.id.as_str()) && !pedidos.contains(a.id.as_str()) {
            continue;
        }
        b.push(Titulo(2, a.nombre.en(en).into()));
        if t.is_empty() {
            b.push(Parrafo(hueco(a.ayuda.en(en), en)));
        } else {
            b.extend(parrafos(t));
        }
    }
    let nombre = |k: &str| match k.split_once('.') {
        Some(("campos", x)) => TEXTOS.apartados.iter().find(|a| a.id == x).map(|a| a.nombre.en(en).to_string()).unwrap_or_default(),
        Some(("hoja", x)) => {
            let (campo, codigo) = x.split_once('.').unwrap_or((x, "XX"));
            let c = TEXTOS.hoja.iter().chain(&TEXTOS.hoja_pais).find(|c| c.id == campo).map(|c| c.nombre.en(en)).unwrap_or(campo);
            format!("{c} {}", pais(codigo, en)).trim().to_string()
        }
        _ => String::new(),
    };
    b.extend(desviaciones(anterior, plan, version.map(|v| v.nota.as_str()).unwrap_or(""), en, &nombre));
    b.push(Salto);
    b.extend(requisitos(p, plan, en));
    b
}

/// Protocolo, requisitos y hojas de cada país en un solo documento.
pub fn todo(p: &Proyecto, plan: &Plan, version: Option<&Version>, anterior: Option<&(Version, Foto)>, en: bool) -> Vec<Bloque> {
    let mut b = protocolo(p, plan, version, anterior, en);
    let s = situaciones(p, plan);
    if !s.contains("personas") {
        return b;
    }
    let mut anexo = |que: String, v: Vec<Bloque>| {
        b.push(Salto);
        b.push(Titulo(1, que));
        b.extend(v.into_iter().map(|x| match x {
            Titulo(n, t) => Titulo((n + 1).min(3), t),
            x => x,
        }));
    };
    let de = |x: &str| if x == "XX" { String::new() } else { format!(" · {}", pais(x, en)) };
    for x in hoja::paises(p) {
        anexo(format!("{}{}", if en { "Annex: information and consent" } else { "Anexo: información y consentimiento" }, de(&x)), hoja::consentimiento(p, plan, &x, Quien::Participante, en));
        if s.contains("menores") || s.contains("capacidad") {
            anexo(format!("{}{}", if en { "Annex: representative’s consent" } else { "Anexo: consentimiento de quien representa" }, de(&x)), hoja::consentimiento(p, plan, &x, Quien::Representante, en));
        }
    }
    if s.contains("menores") {
        anexo(if en { "Annex: minor’s assent" } else { "Anexo: asentimiento del menor" }.into(), hoja::asentimiento(p, plan, en));
    }
    b
}

/// Qué pide cada país, cómo va y en qué norma lo dice, con las normas y el día en que se leyeron.
pub fn requisitos(p: &Proyecto, plan: &Plan, en: bool) -> Vec<Bloque> {
    let d = |es: &'static str, ingles: &'static str| if en { ingles } else { es };
    let v = exigencias(p, plan);
    let mut b = vec![Titulo(1, d("Requisitos por país", "Requirements by country").into())];
    let aviso = d("Esta lista ayuda a preparar la presentación, no sustituye al comité ni a un asesoramiento legal. Confirma cada punto con el comité local y en la fuente oficial: las normas cambian.", "This list helps prepare the submission; it does not replace the committee or legal advice. Check every point with the local committee and the official source: rules change.");
    b.push(Parrafo(aviso.into()));
    let mut paises: Vec<&str> = vec![];
    v.iter().for_each(|(_, f)| if !paises.contains(&f.pais.as_str()) { paises.push(&f.pais) });
    for x in paises {
        b.push(Titulo(2, pais(x, en)));
        let mut t = vec![vec![d("Qué se pide", "What is required").to_string(), d("Norma", "Rule").into(), d("Estado", "Status").into(), d("Dónde", "Where").into()]];
        for (e, f) in v.iter().filter(|(_, f)| f.pais == x) {
            let estado = match (e.nota, valor(plan, "estados", &e.id)) {
                (true, _) => d("Aclaración", "Note"),
                (_, "cumple") => d("Cumple", "Met"),
                (_, "no_aplica") => d("No corresponde", "Not applicable"),
                _ => d("Pendiente", "Pending"),
            };
            t.push(vec![e.texto.en(en).into(), format!("{}, {}", f.nombre.en(en), e.articulo), estado.into(), literal(valor(plan, "donde", &e.id))]);
        }
        b.push(Tabla(t));
    }
    for x in p.paises.iter().filter(|x| lista_de(x) != "propia") {
        b.push(Titulo(2, pais(x, en)));
        b.push(Parrafo(
            if lista_de(x) == "ue" { d("RAGIS no tiene la lista de normas propias de este país, solo la de la Unión Europea. Pregunta al comité local qué más se pide.", "RAGIS has no list of this country’s own rules, only the European Union’s. Ask the local committee what else is required.") } else { d("RAGIS no tiene una lista comprobada para este país: solo se muestra la base internacional. Pregunta al comité local qué se pide.", "RAGIS has no verified list for this country: only the international basis is shown. Ask the local committee what is required.") }.into(),
        ));
    }
    let usadas: BTreeSet<&str> = v.iter().map(|x| x.1.id.as_str()).collect();
    if !usadas.is_empty() {
        b.push(Titulo(2, format!("{} {}", d("Normas, leídas en su fuente el", "Rules, read at their source on"), NORMAS.consultado)));
        b.extend(NORMAS.fuentes.iter().filter(|f| usadas.contains(f.id.as_str())).map(|f| Punto(format!("{}. {} {}", f.nombre.en(en), f.estado.en(en), f.url).replace("  ", " "))));
    }
    b
}

/// El plan que se registra. En español, cada campo lleva también el nombre que tiene en el formulario original.
pub fn prerregistro(p: &Proyecto, plan: &Plan, version: Option<&Version>, anterior: Option<&(Version, Foto)>, en: bool) -> Vec<Bloque> {
    let d = |es: &'static str, ingles: &'static str| if en { ingles } else { es };
    let t = super::plantilla(p, plan);
    let mut b = portada(p, version, en, d("Prerregistro", "Preregistration"));
    b.push(Parrafo(format!("{} {}. {}", d("Plantilla:", "Template:"), t.nombre.en(en), t.fuente)));
    for g in &t.grupos {
        let suyos: Vec<_> = g.campos.iter().filter(|c| c.pide == 1 || !valor(plan, &t.id, &c.id).is_empty()).collect();
        if suyos.is_empty() {
            continue;
        }
        b.push(Titulo(2, g.nombre.en(en).into()));
        for c in suyos {
            b.push(Titulo(3, if en || c.nombre.es == c.nombre.en || t.id == "revision" { c.nombre.en(en).into() } else { format!("{} ({})", c.nombre.es, c.nombre.en) }));
            match valor(plan, &t.id, &c.id) {
                "" => b.push(Parrafo(hueco(if c.ayuda.es.is_empty() { c.nombre.en(en) } else { c.ayuda.en(en) }, en))),
                x => b.extend(parrafos(x)),
            }
        }
    }
    // lo que no es obligatorio y está en blanco no ocupa sitio, pero quien lo lee tiene que saber que existe
    let vacios: Vec<&str> = t.campos().filter(|c| c.pide != 1 && valor(plan, &t.id, &c.id).is_empty()).map(|c| c.nombre.en(en).trim_end_matches('.')).collect();
    if !vacios.is_empty() {
        b.push(Parrafo(format!("**{}** {}.", d("Apartados de la plantilla sin rellenar:", "Template sections left blank:"), vacios.join("; "))));
    }
    let nombre = |k: &str| k.split_once('.').filter(|x| x.0 == t.id).and_then(|x| t.campos().find(|c| c.id == x.1)).map(|c| c.nombre.en(en).to_string()).unwrap_or_default();
    b.extend(desviaciones(anterior, plan, version.map(|v| v.nota.as_str()).unwrap_or(""), en, &nombre));
    b
}
