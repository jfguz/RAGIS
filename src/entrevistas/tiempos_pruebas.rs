use super::super::subtitulos::{a_vtt, leer};
use super::*;
use crate::codigos::{corregir, propios};

fn f(inicio: i64, fin: i64, quien: &str, texto: &str) -> Frase {
    Frase { inicio, fin, quien: quien.into(), texto: texto.into() }
}

fn entrevista() -> Vec<Frase> {
    vec![
        f(0, 3000, "Ana Ruiz", "¿Cómo está, Carmen?"),
        f(3200, 6000, "Carmen Soto", "Bien. Mi hijo Raúl vive en Tarija."),
        f(6000, 9000, "Carmen Soto", "Los domingos, sola."),
        f(8500, 9500, "", "Suena el timbre."),
        f(10_000, 12_000, "Ana Ruiz", "¿Y Raúl?"),
        f(12_500, 90_000, "Carmen Soto", "Sola."),
    ]
}

fn sitio_de(t: &str, que: &str, vez: usize) -> Tramo {
    let a = t.match_indices(que).nth(vez).map(|(i, _)| t[..i].chars().count()).unwrap();
    (a, a + que.chars().count())
}

#[test]
fn el_texto_y_sus_minutos() {
    let t = componer(&entrevista());
    assert_eq!(t.texto, "Ana Ruiz: ¿Cómo está, Carmen?\nCarmen Soto: Bien. Mi hijo Raúl vive en Tarija. Los domingos, sola.\n?: Suena el timbre.\nAna Ruiz: ¿Y Raúl?\nCarmen Soto: Sola.");
    assert_eq!(cuando(&t.marcas, sitio_de(&t.texto, "Tarija. Los", 0)), Some((3200, 9000)));
    assert_eq!(cuando(&t.marcas, sitio_de(&t.texto, "Raúl", 1)), Some((10_000, 12_000)));
    // sin saber quién habla, un renglón nuevo donde hay una pausa
    let v = [f(0, 1000, "", "Una cosa."), f(1100, 2000, "", "Y otra."), f(6000, 7000, "", "Aquí calló un rato."), f(7000, 8000, "", "- ¿Sí?\n- Sí.")];
    assert_eq!(componer(&v).texto, "Una cosa. Y otra.\nAquí calló un rato.\n- ¿Sí?\n- Sí.");
    // calló un minuto y siguió: renglón nuevo, con su minuto
    let v = [f(4500, 9800, "Nélida", "Mis nietos."), f(10_000, 11_000, "Nélida", "Son ellos."), f(70_000, 75_000, "Nélida", "Antes trabajaba.")];
    assert_eq!(componer(&v).texto, "Nélida: Mis nietos. Son ellos.\nNélida: Antes trabajaba.");
    // lo largo se parte por el final de una frase, y se sabe de quién es cada trozo
    let largo: Vec<Frase> = (0..100).map(|i| f(i * 1000, i * 1000 + 900, "P1", &format!("Esta es la frase número {i} de un tirón."))).collect();
    let t = componer(&largo);
    assert!(t.texto.lines().count() > 3 && t.texto.lines().all(|l| l.starts_with("P1: Esta") && l.ends_with('.') && l.chars().count() < 900));
}

/// Guardar cambiando los nombres, corregir después y volver a sacar el .vtt: ni una palabra ni un minuto de menos, y ningún nombre.
#[test]
fn los_minutos_siguen_a_su_frase() {
    let mut con = crate::db::de_prueba("tiempos");
    let t = componer(&entrevista());
    let cambio = |a: &str, b: &str| propios::Cambio { texto: a.into(), por: b.into(), tipo: "persona".into(), veces: 1 };
    let cambios = [cambio("Ana Ruiz", "E"), cambio("Carmen Soto", "[Persona 1]"), cambio("Carmen", "[Persona 1]"), cambio("Raúl", "[Persona 2]"), cambio("Tarija", "[Lugar 1]")];
    // antes de guardar, la persona corrige una errata en la pantalla
    let texto = t.texto.replace("Los domingos, sola", "Los domingos estoy sola");
    let doc = propios::guardar_con_tiempos(&con, ("P1", &texto, ""), &cambios, &t).unwrap();
    let v = frases(&con, doc).unwrap();
    let espero = [
        f(0, 3000, "E", "¿Cómo está, [Persona 1]?"),
        f(3200, 6000, "[Persona 1]", "Bien. Mi hijo [Persona 2] vive en [Lugar 1]."),
        f(6000, 9000, "[Persona 1]", "Los domingos estoy sola."),
        f(8500, 9500, "", "Suena el timbre."),
        f(10_000, 12_000, "E", "¿Y [Persona 2]?"),
        f(12_500, 90_000, "[Persona 1]", "Sola."),
    ];
    assert_eq!(v, espero);
    let lleva: String = con.query_row("SELECT group_concat(texto) FROM pasajes", [], |r| r.get(0)).unwrap();
    assert!(!a_vtt(&v, "").contains("Raúl") && !lleva.contains("Carmen"));
    // subrayada la segunda vez que lo dice, el minuto es el de esa
    let letras = sitio::Texto::de(&con, doc).unwrap().letras.iter().collect::<String>();
    let (a, b) = sitio_de(&letras, "[Persona 2]", 1);
    con.execute("INSERT INTO recortes(doc_id,texto,creado,desde,hasta) VALUES (?,'[Persona 2]',0,?,?)", params![doc, a, b]).unwrap();
    assert_eq!(dicho(Minutos::default().de(&con, doc, 1).unwrap()).as_deref(), Some("min 0:10"));
    // y tras corregir el texto guardado
    let hay = corregir::leer(&con, doc).unwrap();
    let nuevo = format!("(Empieza tarde.)\n{}\nE: Gracias.", hay.texto.replace("Bien. ", "Bien, bien. ").replace("Suena el timbre.", "Suena el timbre otra vez."));
    corregir::corregir(&mut con, doc, &nuevo, &hay.huella).unwrap();
    assert_eq!(de_recortes(&con, doc).unwrap()[&1], (10_000, 12_000));
    let v = frases(&con, doc).unwrap();
    assert_eq!((v[0].texto.as_str(), v[2].texto.as_str(), v[4].texto.as_str()), ("(Empieza tarde.)", "Bien, bien. Mi hijo [Persona 2] vive en [Lugar 1].", "Suena el timbre otra vez."));
    assert_eq!(v.last(), Some(&f(90_000, 90_000, "E", "Gracias.")));
    let sueltas = |t: &str| t.chars().filter(|c| !c.is_whitespace()).collect::<String>();
    let junto: String = v.iter().map(|x| if x.quien.is_empty() { x.texto.clone() } else { format!("{}: {}", x.quien, x.texto) }).collect();
    // solo falta quién habla cuando sigue la misma persona, que en el texto no se repite, y el «?» de quien no se sabe
    assert!(sueltas(&junto).len() >= sueltas(&nuevo).len() - 2, "{junto}\n{nuevo}");
    // el que ya no tiene nada que ver no entra con minutos inventados
    let otro: String = (0..4000).map(|i| format!("w{i} ")).collect();
    assert!(propios::guardar_con_tiempos(&con, ("P2", &otro, ""), &[], &t).is_err());
    assert!(propios::guardar_con_tiempos(&con, ("P2", "Hola.", ""), &[], &Tiempos { texto: "Hola.".into(), marcas: vec![Marca { desde: 2, hasta: 90, inicio: 0, fin: 1, voz: false }] }).is_err());
}

/// Cada archivo de prueba: del archivo a la base y otra vez a .vtt, las mismas frases a la misma hora.
#[test]
fn de_la_base_sale_lo_que_entro() {
    let con = crate::db::de_prueba("tiempos-ida");
    let mut n = 0;
    for e in std::fs::read_dir(std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/datos/transcripciones")).unwrap() {
        let e = e.unwrap();
        let Ok(r) = leer(&std::fs::read(e.path()).unwrap()) else { continue };
        let t = componer(&r.frases);
        let doc = propios::guardar_con_tiempos(&con, (&e.file_name().to_string_lossy(), &t.texto, ""), &[], &t).unwrap();
        assert_eq!(leer(a_vtt(&frases(&con, doc).unwrap(), "una nota").as_bytes()).unwrap().frases, r.frases, "{:?}", e.file_name());
        n += 1;
    }
    assert_eq!(n, 19);
}
