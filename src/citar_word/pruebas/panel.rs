//! El panel de Word sin Word: lo que haría con los campos, y que el motor de archivos entiende el documento que deja.
use super::super::panel::{citadas, componer, nueva, Leido, Marca, Pedida};
use super::super::{campos, escribir, leer};
use super::*;

/// Un documento como lo tiene el panel en la mano: campos y marcadores.
/// Su código, su texto y el marcador de su nombre.
type Puesta = (String, String, Option<(String, String)>);

#[derive(Default)]
struct Falso {
    citas: Vec<Puesta>,
    lista: String,
}

impl Falso {
    fn poner(&mut self, donde: usize, obras: &[(&str, &str)], forma: &str) {
        let v: Vec<Pedida> = obras.iter().map(|(k, p)| Pedida { clave: k.to_string(), pagina: p.to_string(), ..Default::default() }).collect();
        let c = nueva(&v, forma == "frase", forma == "anio", &refs()).unwrap();
        let s = |k: &str| c[k].as_str().unwrap().to_string();
        self.citas.insert(donde, (s("codigo"), String::new(), (forma == "frase").then(|| (s("marca"), s("nombre")))));
    }
    fn actualizar(&mut self, id: &str, a_mano: bool) -> Value {
        let campos: Vec<Leido> = self.citas.iter().map(|c| Leido { codigo: c.0.clone(), texto: c.1.clone() }).collect();
        let marcas: Vec<Marca> = self.citas.iter().filter_map(|c| c.2.clone()).map(|(nombre, texto)| Marca { nombre, texto }).collect();
        let r = componer(&campos, &marcas, &refs(), &estilo(id), "es", a_mano);
        for c in r["citas"].as_array().unwrap().iter().filter(|c| c["codigo"].is_string()) {
            let suya = &mut self.citas[c["i"].as_u64().unwrap() as usize];
            (suya.0, suya.1) = (c["codigo"].as_str().unwrap().into(), c["despues"].as_str().unwrap().into());
            if c["nombre"].is_object() {
                assert_eq!(suya.2.as_ref().unwrap().0, c["nombre"]["de"].as_str().unwrap());
                suya.2 = Some((c["nombre"]["a"].as_str().unwrap().into(), c["nombre"]["texto"].as_str().unwrap().into()));
            }
        }
        if r["por_archivo"] == false {
            self.lista = r["lista"].as_array().unwrap().iter().map(|e| e.as_array().unwrap().iter().map(|t| t["texto"].as_str().unwrap()).collect::<String>()).collect::<Vec<_>>().join("\n");
        }
        r
    }
    fn textos(&self) -> Vec<String> {
        self.citas.iter().map(|c| format!("{}{}", c.2.as_ref().map_or("", |m| &m.1), c.1)).collect()
    }
    /// Lo que Word guardaría.
    fn docx(&self) -> Vec<u8> {
        let t = |x: &str| format!("<w:r><w:t xml:space=\"preserve\">{}</w:t></w:r>", crate::word::xml(x));
        let c: String = self.citas.iter().enumerate().map(|(i, c)| format!("<w:p>{}{}{}{}</w:p>", t("Dice "), c.2.as_ref().map_or(String::new(), |m| format!("<w:bookmarkStart w:id=\"{i}\" w:name=\"{}\"/>{}<w:bookmarkEnd w:id=\"{i}\"/>", m.0, t(&m.1))), escribir::campo(&c.0, &t(&c.1), ""), t(" que sí."))).collect();
        let partes = [("[Content_Types].xml", "<Types xmlns=\"http://schemas.openxmlformats.org/package/2006/content-types\"></Types>".to_string()), ("_rels/.rels", "<Relationships xmlns=\"http://schemas.openxmlformats.org/package/2006/relationships\"></Relationships>".into()), (CUERPO, format!("<w:document {RAIZ}><w:body>{c}<w:sectPr/></w:body></w:document>"))];
        comprimir(&partes.map(|(a, b)| (a.to_string(), b))).unwrap()
    }
}

#[test]
fn citar_y_cambiar_de_estilo_desde_el_panel() {
    let mut d = Falso::default();
    d.poner(0, &[("obra1", "5")], "normal");
    d.actualizar("apa-y", false);
    d.poner(1, &[("obra2", "")], "frase");
    d.poner(0, &[("obra0", ""), ("obra3", "7-9")], "normal");
    d.poner(3, &[("obra0", "")], "anio");
    let r = d.actualizar("apa-y", false);
    let antes = d.textos();
    assert_eq!(antes, ["(Íñiguez, 2003, pp. 7-9; Prueba, 2000)", "(Ejemplo y Muestra, 2001, p. 5)", "Ficticia et\u{a0}al. (2002)", "(2000)"].map(|x| x.replace("7-9", "7–9")), "{r}");
    assert!(d.lista.lines().count() == 4 && d.lista.contains("Título inventado número 2"));
    // el motor de archivos entiende lo que deja el panel, y lo escribe igual
    let v = leer(&d.docx(), &refs()).unwrap();
    assert!(v["citas"].as_array().unwrap().iter().zip(&antes).all(|(c, a)| c["estado"] == "viva" && c["antes"] == json!(a)), "{v}");
    let e = pasar(&d.docx(), "apa-y").informe;
    assert!(e["citas"].as_array().unwrap().iter().all(|c| c["antes"] == c["despues"]), "{e}");
    // y al revés: lo que deja el motor lo entiende el panel
    let otra = mirar(&parte(&pasar(&d.docx(), "ieee").archivo, CUERPO));
    assert_eq!(otra.campos.iter().filter(|c| campos::es_cita(&c.codigo)).count(), 4);
    // numérico y vuelta
    d.actualizar("ieee", false);
    assert_eq!(d.textos(), ["[1]; [2, pp. 7–9]", "[3, p. 5]", "Ficticia et al. [4]", "[1]"].map(String::from));
    d.actualizar("apa-y", false);
    assert_eq!(d.textos(), antes);
    // la que cambió la persona se queda, salvo que pida lo contrario
    d.citas[1].1 = "(como dice Ejemplo)".into();
    let r = d.actualizar("ieee", false);
    assert_eq!((r["citas"][1]["estado"].as_str(), d.citas[1].1.as_str()), (Some("a_mano"), "(como dice Ejemplo)"));
    d.actualizar("ieee", true);
    assert_eq!(d.citas[1].1, "[3, p. 5]");
    // en MLA, el nombre en la frase puede bastar: la cita queda vacía, y no por eso es nueva
    d.actualizar("mla", false);
    assert_eq!(d.citas[2].1, "");
    d.actualizar("nature", false);
    assert_eq!(d.citas[2].1, "");
    d.poner(4, &[("obra5", "")], "frase");
    d.actualizar("nature", false);
    assert_eq!(d.textos()[4], "O'Hara (2005)");
    d.citas.pop();
    d.actualizar("ieee", false);
    // las notas al pie y los números volados se dejan al archivo: aquí solo se escribe la recién puesta
    for id in ["chicago-notas", "nature"] {
        let antes = d.textos();
        d.poner(4, &[("obra5", "")], "normal");
        let r = d.actualizar(id, false);
        assert!(r["por_archivo"] == true && d.textos()[..4] == antes[..] && d.citas[4].1 == "(O'Hara, 2005)", "{id}: {:?}", d.textos());
        assert!(leer(&d.docx(), &refs()).unwrap()["citas"].as_array().unwrap().iter().all(|c| c["estado"] == "viva"));
        assert_eq!(pasar(&d.docx(), id).informe["citas"].as_array().unwrap().len(), 5);
        d.citas.pop();
    }
    assert_eq!(citadas(&d.citas[0].0, &refs()), [(0, None), (3, Some(7))]);
    assert!(nueva(&[], false, false, &refs()).is_err() && nueva(&[Pedida { clave: "nada".into(), ..Default::default() }], false, false, &refs()).is_err());
}

/// Pegar dos veces la misma cita repite su identificador: la copia recibe otro.
#[test]
fn una_cita_copiada_y_pegada() {
    let mut d = Falso::default();
    d.poner(0, &[("obra2", "")], "frase");
    d.actualizar("apa-y", false);
    let copia = (d.citas[0].0.clone(), d.citas[0].1.clone(), None);
    d.citas.push(copia);
    d.actualizar("apa-y", false);
    let id = |c: &str| codigo::leer(c).unwrap().1["citationID"].clone();
    assert_ne!(id(&d.citas[0].0), id(&d.citas[1].0));
    assert_eq!(d.textos(), ["Ficticia et\u{a0}al. (2002)", "(2002)"]);
}

/// La frase que se comprueba es la de esa cita, sin ella ni las demás.
#[test]
fn que_se_le_atribuye_a_una_cita() {
    let p = "El autocontrol amortigua el estrés (Prueba y Otro, 2020, p. 5). El sentido media la relación entre dos síntomas (Ficticia et\u{a0}al., 2002). Después pasa otra cosa distinta (Prueba y Otro, 2020, p. 5). Según Ficticia et\u{a0}al. (2002), hace falta más tiempo. Y el [3] es otro número.";
    let f = |c: &str, vez: usize| crate::manuscrito::atribuido(p, c, vez);
    assert_eq!(f("(Ficticia et\u{a0}al., 2002)", 0), "El sentido media la relación entre dos síntomas.");
    assert_eq!(f("(Prueba y Otro, 2020, p. 5)", 0), "El autocontrol amortigua el estrés.");
    assert_eq!(f("(Prueba y Otro, 2020, p. 5)", 1), "Después pasa otra cosa distinta.");
    assert_eq!(f("(2002)", 0), "Según el estudio, hace falta más tiempo.");
    assert_eq!(f("[3]", 0), "Y el es otro número.");
    assert!(f("", 0).starts_with("El autocontrol") && f("", 0).ends_with("número."));
}
