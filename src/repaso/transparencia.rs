//! Qué declara un artículo de lo que hace falta para fiarse de él: dónde están sus datos y su código, si se registró antes,
//! quién lo pagó, si hay intereses, si pasó por un comité y cómo se decidió cuánta gente hacía falta. Se busca por palabras,
//! sin modelo, y se enseña la frase. No encontrarla no quiere decir que el artículo no lo diga.
//!
//! La idea es de ODDPub (Riedel, Kip y Bobrov, AGPL-3) y de rtransparent (Serghiou, GPL-3); los patrones son propios.
use crate::biblioteca::Pasaje;
use crate::texto;
use regex::Regex;
use serde::Serialize;
use std::sync::OnceLock;

#[derive(Serialize, Debug, Clone, PartialEq)]
pub struct Senal {
    /// datos | codigo | registro | financiacion | intereses | etica | muestra
    pub clase: &'static str,
    /// declara | peticion (hay que pedirlos) | no (dice que no hay) | «» (no se encontró)
    pub estado: &'static str,
    pub frase: String,
    pub pagina: Option<i64>,
}

struct Regla {
    clase: &'static str,
    /// Para que cuente, la frase tiene que tener esto…
    si: Regex,
    /// …y con esto, hay que pedirlo o no lo hay.
    peticion: Option<Regex>,
    no: Option<Regex>,
    /// Con esto habla de otra cosa.
    otra: Option<Regex>,
}

fn reglas() -> &'static Vec<Regla> {
    static R: OnceLock<Vec<Regla>> = OnceLock::new();
    R.get_or_init(|| {
        let re = |p: &str| Regex::new(&format!("(?i){p}")).expect("patrón");
        let deposito = r"(?:osf\.io|zenodo|figshare|dryad|dataverse|github\.com|gitlab\.com|openneuro|10\.5281|10\.6084|10\.17605|open science framework)";
        vec![
            Regla {
                clase: "datos",
                si: re(&format!(
                    r"\b(?:data ?sets?|data|materials) (?:\w+ ){{0,14}}?(?:is|are|will be|can be|were|be)(?: \w+)? (?:\w+ )?(?:available|accessible|accessed|shared|deposited)\b|data availability[^.]{{0,12}}[.:]?\s+\S+ \S+|\b(?:los |el )?(?:conjuntos? de )?datos (?:\w+ ){{0,14}}?(?:está[n]?|se encuentran?|estarán) (?:\w+ )?(?:disponibles?|accesibles?|deposita\w+)|disponibilidad de (?:los )?datos[^.]{{0,12}}[.:]?\s+\S+ \S+|\bdata ?sets? .{{0,160}}{deposito}"
                )),
                peticion: Some(re(r"(?:up)?on (?:reasonable )?request|by the (?:corresponding )?authors?|contact(?:ing)? the (?:corresponding )?author|previa solicitud|a petición|bajo solicitud|a solicitud|(?:solicit|contact|pedir)\w* .{0,30}\bautor")),
                no: Some(re(r"data (?:is|are|were|cannot|can not|will) (?:\w+ )?(?:not|be) (?:\w+ )?(?:available|shared|accessible)|not (?:publicly )?available|no (?:está[n]?|se encuentran?) disponibles?|no new data were (?:created|generated)|not applicable|no aplica")),
                otra: Some(re(r"supplementa(?:ry|l) (?:data|material)|\bno data (?:for|on|about)|follow-up data|data .{0,60}not available (?:yet|at|for)")),
            },
            Regla {
                clase: "codigo",
                si: re(&format!(r"\b(?:code|scripts?|syntax|código|sintaxis)\b.{{0,120}}(?:available|disponible|accessible|{deposito})|{deposito}.{{0,120}}\b(?:code|scripts?|syntax|código)\b|code availability")),
                peticion: Some(re(r"(?:up)?on (?:reasonable )?request|previa solicitud|a petición")),
                no: Some(re(r"not applicable|not available|no aplica|no está disponible")),
                otra: Some(re(r"(?:postal|zip|post|dress|qr|ethics|moral) code")),
            },
            Regla {
                clase: "registro",
                si: re(r"\bpre-?regist(?:ered|ration)\b|\bpre-?registr(?:o|ado|ada|ados|adas)\b|\bCRD ?42\d{6,}|\bNCT\d{8}|\bISRCTN\d+|(?:registered|registrad[oa]|inscrit[oa]|registro) .{0,120}(?:prospero|clinicaltrials|aspredicted|osf|open science framework|international prospective register)|(?:prospero|clinicaltrials\.gov).{0,60}(?:registr|number|número|\bid\b)"),
                peticion: None,
                no: Some(re(r"\b(?:not|no|neither|without)\b.{0,30}pre-?regist|no (?:fue|se|está) .{0,20}pre-?registr|not registered|no (?:fue|se) registr")),
                otra: None,
            },
            Regla {
                clase: "financiacion",
                si: re(r"\b(?:research|study|studies|work|project|paper|article|authors?|manuscript|survey|publication|cohort|HRS|MIDUS)\b[^.;]{0,90}\b(?:funded|supported|financed|sponsored) (?:in part |partly |by a grant )?(?:by|from)\b|funding (?:statement|source|information)?\s*[:.]\s*\S+ \S+|\b(?:received|recibió|recibieron|obtuvo) .{0,60}(?:funding|financial support|grant|financiación|financiamiento|financiamento|apoyo financiero|subvenci)|\bfinanci(?:ado|ada|ación|amiento)\b\s*(?:por|:)|\bfinancial support\b.{0,60}(?:from|by|for)\b|(?:supported|sponsored|funded) by .{0,60}(?:grant|foundation|institute|national|council|ministry|university)|fuentes? de financi|sin financiación|no contó con .{0,30}financi"),
                peticion: None,
                no: Some(re(r"\bno (?:\w+ ){0,3}(?:funding|financial support|grant|external)|not receive|did not receive|unfunded|sin financiación|no (?:recibi|contó|contaron|tuvo|obtuv|ha recibido)|ningun[ao]? (?:\w+ ){0,2}(?:financiación|financiamiento|apoyo|fuente)")),
                otra: Some(re(r"supported by (?:the )?(?:\w+ )?(?:evidence|breadth|coefficients|literature|findings|data|results|research|controlled)")),
            },
            Regla {
                clase: "intereses",
                si: re(r"(?:conflicts? of interests?|competing interests?|conflicting interests?|declaration of (?:\w+ )?interests?|conflictos? (?:potenciales? )?de inter[eé]s(?:es)?)"),
                peticion: None,
                no: Some(re(r"\b(?:no|not|none|nothing|neither|without|ninguno|ningún|no existen?|sin|niegan)\b")),
                otra: None,
            },
            Regla {
                clase: "etica",
                si: re(r"(?:ethic(?:s|al)|institutional review|\bIRB\b).{0,120}(?:approv|granted|waived|exempt|committee|board|number|protocol)|(?:approv|aprob|avalad|autorizad)\w*.{0,120}(?:ethic|review board|\bIRB\b|comité|comisión|bioética|\bética)|(?:comité|comisión) (?:\w+ ){0,4}(?:bio)?ética|helsinki"),
                peticion: None,
                no: Some(re(r"not required|\bwaived|exempt|no (?:fue|se) requiri|not applicable|no aplica")),
                otra: Some(re(r"virtue ethic")),
            },
            Regla {
                clase: "muestra",
                si: re(r"\b(?:a priori |post[- ]hoc |sample size )?power (?:analys[ie]s|calculations?)\b|\bG\*?Power\b|sample size (?:was|were) (?:\w+ )?(?:determined|calculated|estimated|based|justified)|(?:tamaño|cálculo) (?:de la muestra|muestral|de muestra) .{0,50}(?:calcul|estim|determin|potencia)|análisis de potencia|potencia estadística"),
                peticion: None,
                no: Some(re(r"\b(?:no|not)\b.{0,30}(?:power analys|sample size|análisis de potencia|cálculo)")),
                otra: None,
            },
        ]
    })
}

pub const CLASES: [&str; 7] = ["datos", "codigo", "registro", "financiacion", "intereses", "etica", "muestra"];

/// La mejor frase de cada clase. Un título suelto («Conflicto de intereses:») se une a lo que sigue.
pub fn mirar(pasajes: &[Pasaje]) -> Vec<Senal> {
    // las bibliografías hablan de los datos y del registro de otros
    let propios: Vec<(&Pasaje, Vec<String>)> = pasajes.iter().filter(|p| !es_bibliografia(&p.seccion)).map(|p| (p, frases(&p.texto))).collect();
    reglas()
        .iter()
        .map(|r| {
            let mut mejor: Option<(u8, Senal)> = None;
            for (p, fs) in &propios {
                for f in fs.iter().filter(|f| !r.otra.as_ref().is_some_and(|x| x.is_match(f))) {
                    let Some(donde) = r.si.find(f) else { continue };
                    let estado = if r.no.as_ref().is_some_and(|x| x.is_match(f)) {
                        "no"
                    } else if r.peticion.as_ref().is_some_and(|x| x.is_match(f)) {
                        "peticion"
                    } else {
                        "declara"
                    };
                    // una declaración formal vale más que una mención de paso
                    let valor = u8::from(formal(f)) * 2 + u8::from(estado == "declara");
                    if mejor.as_ref().is_none_or(|(v, _)| valor > *v) {
                        mejor = Some((valor, Senal { clase: r.clase, estado, frase: recortar(f, donde.start()), pagina: p.pagina_de(f) }));
                    }
                }
            }
            mejor.map_or(Senal { clase: r.clase, estado: "", frase: String::new(), pagina: None }, |x| x.1)
        })
        .collect()
}

fn formal(f: &str) -> bool {
    static F: OnceLock<Regex> = OnceLock::new();
    F.get_or_init(|| {
        Regex::new(r"(?i)availability|disponibilidad|^(?:declaration|statement|funding|financ|conflict|competing|ethic|consideraciones éticas|aprobación)|osf\.io|zenodo|figshare|CRD ?42|NCT\d{8}|declar|approv|aprob|G\*?Power|a priori").expect("patrón")
    })
    .is_match(f)
}

fn es_bibliografia(seccion: &str) -> bool {
    let s = texto::normalizar(seccion);
    ["referenc", "bibliogra", "literature cited", "works cited"].iter().any(|x| s.contains(x))
}

fn frases(t: &str) -> Vec<String> {
    let mut v: Vec<String> = vec![];
    for f in texto::frases(&t.replace('\n', " ")) {
        match v.last_mut() {
            // un título suelto, o un corte en «Grant No.»
            Some(u) if u.split_whitespace().count() <= 6 || u.to_lowercase().ends_with(" no.") => {
                u.push(' ');
                u.push_str(f.trim());
            }
            _ => v.push(f.trim().to_string()),
        }
    }
    v
}

/// Hasta 45 palabras, desde un poco antes de lo que se encontró.
fn recortar(f: &str, donde: usize) -> String {
    let p: Vec<&str> = f.split_whitespace().collect();
    if p.len() <= 45 {
        return p.join(" ");
    }
    let desde = f[..donde].split_whitespace().count().saturating_sub(4);
    let hasta = (desde + 45).min(p.len());
    format!("{}{}{}", if desde > 0 { "… " } else { "" }, p[desde..hasta].join(" "), if hasta < p.len() { "…" } else { "" })
}

#[cfg(test)]
mod pruebas {
    use super::*;

    fn de(t: &str) -> Vec<(&'static str, &'static str)> {
        let p = Pasaje { texto: t.into(), pagina: Some(3), ..Default::default() };
        mirar(&[p]).into_iter().filter(|s| !s.estado.is_empty()).map(|s| (s.clase, s.estado)).collect()
    }

    #[test]
    fn lo_que_declara_y_lo_que_no() {
        assert_eq!(de("Data availability. The datasets supporting the findings of this study, together with the analysis code, are publicly available on Figshare at https://doi.org/10.6084/m9.figshare.1."), [("datos", "declara"), ("codigo", "declara")]);
        assert_eq!(de("The raw data supporting the conclusions of this article will be made available by the corresponding author on request."), [("datos", "peticion")]);
        assert_eq!(de("Conflictos de intereses: Ninguno que declarar."), [("intereses", "no")]);
        assert_eq!(de("El protocolo fue registrado en la base de datos PROSPERO con el número CRD42019132385."), [("registro", "declara")]);
        assert_eq!(de("This research received no external funding."), [("financiacion", "no")]);
        assert_eq!(de("The study was funded by the National Institute on Aging (R01AG053297)."), [("financiacion", "declara")]);
        assert_eq!(de("El estudio fue aprobado por el Comité de Ética de la universidad."), [("etica", "declara")]);
        assert_eq!(de("An a priori power analysis using G*Power indicated 128 participants."), [("muestra", "declara")]);
    }

    #[test]
    fn lo_que_no_es_una_declaracion() {
        for t in ["Los datos muestran que el propósito protege la salud.", "Participants registered their mood on the application every day.", "The power of meaning is available to everyone.", "Emotional support by family members was high.", "Internal consistency was supported by item correlations.", "Supplementary data are available at the journal site.", "Work and family are in conflict and interest declines with age."] {
            assert!(de(t).is_empty(), "{t}: {:?}", de(t));
        }
        let mut p = Pasaje { texto: "Smith, J. (2020). Preregistered trial of purpose. https://osf.io/abcd".into(), ..Default::default() };
        p.seccion = "Referencias".into();
        assert!(mirar(&[p]).iter().all(|s| s.estado.is_empty()));
    }
}
