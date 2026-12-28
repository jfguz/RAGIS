//! Lo que se guarda como artículo y no es de una revista: páginas web y preprints. En APA 7 su título va en cursiva y el sitio
//! o el repositorio, en redonda (10.8 y 10.16).
use super::*;

/// Lo dice `libro.genero`, si quien exportó la referencia lo dijo.
pub const WEB: &str = "Página web";
pub const PREPRINT: &str = "Preprint";

/// (nombre, cómo empieza en el campo de la revista, sus DOI)
const REPOSITORIOS: &[(&str, &str, &str)] = &[
    ("arXiv", "arxiv", "10.48550/"), ("PsyArXiv", "psyarxiv", "10.31234/"), ("SocArXiv", "socarxiv", "10.31235/"), ("OSF Preprints", "osf preprints", "10.31219/"), ("EdArXiv", "edarxiv", "10.35542/"),
    ("bioRxiv", "biorxiv", "-"), ("medRxiv", "medrxiv", "-"), ("SSRN", "ssrn", "10.2139/ssrn"), ("Research Square", "research square", "10.21203/rs."), ("Preprints.org", "preprints.org", "10.20944/preprints"),
    ("SciELO Preprints", "scielo preprints", "10.1590/scielopreprints"), ("ChemRxiv", "chemrxiv", "10.26434/chemrxiv"), ("JMIR Preprints", "jmir preprints", "10.2196/preprints"), ("PeerJ Preprints", "peerj preprints", "10.7287/peerj.preprints"),
];

/// El repositorio de preprints donde está, por su nombre o por su DOI.
pub fn repositorio(r: &Referencia) -> Option<&'static str> {
    if r.tipo != "article" && !r.tipo.is_empty() {
        return None;
    }
    let (en, doi) = (texto::normalizar(&r.revista), r.doi.to_lowercase());
    REPOSITORIOS.iter().find(|x| if en.trim().is_empty() { doi.starts_with(x.2) } else { en.starts_with(x.1) }).map(|x| x.0)
}

/// Quien firma, como se compara con la editorial o con el sitio web: si son lo mismo no se dice dos veces (APA 7, 9.29).
pub(crate) fn es_quien_firma(casa: &str, r: &Referencia) -> bool {
    texto::normalizar(casa) == texto::normalizar(&sin_marca(r.firma()))
}

pub fn es_web(r: &Referencia) -> bool {
    if !(r.tipo == "article" || r.tipo.is_empty()) || !r.doi.is_empty() || repositorio(r).is_some() {
        return false;
    }
    // sin que lo diga nadie: una dirección, nada propio de una revista y, como sitio, quien la firma
    r.libro.genero == WEB || (r.otro_id.starts_with("url:") && [&r.volumen, &r.numero, &r.paginas].iter().all(|x| x.trim().is_empty()) && (r.revista.trim().is_empty() || es_quien_firma(&r.revista, r)))
}

/// Una obra entera por sí misma, no un artículo dentro de una revista.
pub(super) fn suelta(r: &Referencia) -> bool {
    es_web(r) || repositorio(r).is_some() || (r.tipo == "article" && r.libro.genero == PREPRINT)
}

/// «e0229999» y «1332640» no son páginas sino el número del artículo: «Artículo e0229999» (APA 7, 9.27).
pub(super) fn paginas_apa(p: &str, en: bool) -> String {
    let p = p.trim().replace("--", "–").replace('-', "–");
    let letras = p.chars().take_while(char::is_ascii_alphabetic).count();
    let (l, cifras) = p.split_at(letras);
    let de_articulo = cifras.bytes().all(|c| c.is_ascii_digit())
        && match l {
            "" => cifras.len() >= 5,
            "e" | "E" => cifras.len() >= 2,
            _ => l.len() == 1 && l.starts_with(|c: char| c.is_ascii_lowercase()) && cifras.len() >= 2,
        };
    if de_articulo { format!("{} {p}", if en { "Article" } else { "Artículo" }) } else { p }
}

#[cfg(test)]
mod pruebas {
    use super::*;

    fn apas(r: &Referencia) -> [String; 2] {
        [apa(r).1, apa_en(r, true).0]
    }

    /// Los ejemplos del manual: 10.16 (111 a 114), 10.8 (73) y 9.27.
    #[test]
    fn paginas_web_preprints_y_articulos_con_numero() {
        let web = Referencia { titulo: "Envejecimiento y salud".into(), autores: "Organización Mundial de la Salud".into(), anio: Some(2022), otro_id: "url:https://www.who.int/es/x".into(), tipo: "article".into(), ..Default::default() };
        let bien = "Organización Mundial de la Salud. (2022). <i>Envejecimiento y salud</i>. <a href=\"https://www.who.int/es/x\">https://www.who.int/es/x</a>";
        assert_eq!(apas(&web)[0], bien);
        assert_eq!(apas(&Referencia { revista: "Organización Mundial de la Salud".into(), ..web.clone() })[0], bien);
        let con_sitio = Referencia { revista: "Infobae".into(), autores: "Vega, Ana".into(), libro: Libro { genero: WEB.into(), ..Default::default() }, ..web.clone() };
        assert_eq!(apas(&con_sitio)[1], "Vega, A. (2022). Envejecimiento y salud. Infobae. https://www.who.int/es/x");
        assert!(apas(&con_sitio)[0].contains("<i>Envejecimiento y salud</i>. Infobae."));
        // una revista sin volumen no es una página web, aunque tenga dirección
        assert!(apas(&Referencia { libro: Libro::default(), ..con_sitio.clone() })[0].contains("Envejecimiento y salud. <i>Infobae</i>."));

        let pre = Referencia { titulo: "Meaning".into(), autores: "Vega, Ana".into(), anio: Some(2021), revista: "arXiv preprint arXiv:2101.00001".into(), doi: "10.48550/arxiv.2101.00001".into(), tipo: "article".into(), ..Default::default() };
        assert_eq!(apas(&pre)[1], "Vega, A. (2021). Meaning. arXiv. https://doi.org/10.48550/arxiv.2101.00001");
        assert!(apas(&pre)[0].contains("<i>Meaning</i>. arXiv. <a"));
        assert_eq!(repositorio(&Referencia { revista: String::new(), doi: "10.31234/osf.io/ab".into(), ..pre.clone() }), Some("PsyArXiv"));
        assert_eq!(repositorio(&Referencia { revista: "Aging & Mental Health".into(), ..pre.clone() }), None);

        let e = Referencia { revista: "PLOS ONE".into(), volumen: "15".into(), numero: "3".into(), paginas: "e0229999".into(), doi: "10.1371/x".into(), ..pre };
        assert_eq!(apas(&e)[1], "Vega, A. (2021). Meaning. PLOS ONE, 15(3), Article e0229999. https://doi.org/10.1371/x");
        assert!(apas(&e)[0].contains("(3), Artículo e0229999. <a"));
        for (p, sale) in [("1332640", "Artículo 1332640"), ("n71", "Artículo n71"), ("e12-e20", "e12–e20"), ("S45", "S45"), ("123", "123"), ("12-20", "12–20"), ("iv", "iv"), ("", "")] {
            assert_eq!(paginas_apa(p, false), sale);
        }
    }

    #[test]
    fn la_editorial_que_firma_no_se_repite() {
        let r = Referencia { titulo: "Guía".into(), autores: "Acme Salud,".into(), anio: Some(2020), revista: "Acme Salud".into(), tipo: "report".into(), ..Default::default() };
        assert_eq!(apa(&r).0, "Acme Salud. (2020). Guía.");
        // y de qué clase de informe se trata (10.4)
        let con = |numero: &str| Referencia { numero: numero.into(), libro: Libro { genero: "Informe técnico".into(), ..Default::default() }, ..r.clone() };
        assert_eq!([apa(&con("12")).0, apa(&con("")).0], ["Acme Salud. (2020). Guía (Informe técnico N.º 12).", "Acme Salud. (2020). Guía [Informe técnico]."]);
    }

    /// Vuelven siendo lo que eran.
    #[test]
    fn ida_y_vuelta() {
        let w = Referencia { titulo: "Una página".into(), autores: "Vega, Ana".into(), anio: Some(2022), revista: "El sitio".into(), otro_id: "url:https://e.org/x".into(), tipo: "article".into(), libro: Libro { genero: WEB.into(), ..Default::default() }, ..Default::default() };
        assert_eq!(leer_ris(&escribir_ris(std::slice::from_ref(&w))), std::slice::from_ref(&w));
        let b = escribir_bibtex(std::slice::from_ref(&w));
        assert!(b.starts_with("@online{"), "{b}");
        assert_eq!(leer_bibtex(&b), [w]);
    }
}
