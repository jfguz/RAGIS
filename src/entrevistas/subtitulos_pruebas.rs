use super::*;

/// (archivo, frases, sin tiempo, hacia atrás, solapadas, repetidas). `Err`: lo que se le dice a la persona.
type Esperado = (&'static str, Result<(usize, usize, usize, usize, usize), &'static str>);
const ARCHIVOS: [Esperado; 22] = [
    ("01-corriente.srt", Ok((3, 0, 0, 0, 0))),
    ("02-con-personas.srt", Ok((5, 0, 0, 0, 0))),
    ("03-windows-1252.srt", Ok((2, 0, 0, 0, 0))),
    ("04-utf16.srt", Ok((2, 0, 0, 0, 0))),
    ("05-bom-y-mac.srt", Ok((2, 0, 0, 0, 0))),
    ("06-solapados.srt", Ok((4, 0, 0, 2, 0))),
    ("07-desordenado.srt", Ok((3, 1, 1, 0, 0))),
    ("08-tiempos-raros.srt", Ok((5, 2, 0, 0, 0))),
    ("09-sin-huecos.srt", Ok((4, 0, 0, 0, 0))),
    ("10-hueco-dentro.srt", Ok((3, 0, 0, 0, 0))),
    ("11-etiquetas.srt", Ok((2, 0, 0, 0, 0))),
    ("12-dialogo-con-rayas.srt", Ok((2, 0, 0, 0, 0))),
    ("13-cortado.srt", Ok((1, 1, 0, 0, 0))),
    ("14-teams.vtt", Ok((3, 0, 0, 1, 0))),
    ("15-zoom.vtt", Ok((4, 0, 0, 0, 0))),
    ("16-youtube-automatico.vtt", Ok((3, 0, 0, 0, 5))),
    ("17-notas-y-estilos.vtt", Ok((2, 0, 0, 0, 0))),
    ("18-dos-voces-en-una.vtt", Ok((4, 0, 0, 1, 0))),
    ("19-youtube.sbv", Ok((2, 0, 0, 0, 0))),
    ("20-solo-cabecera.vtt", Err("solo su cabecera")),
    ("21-sin-tiempos.srt", Err("No encontré ningún tiempo")),
    ("22-no-es-texto.srt", Err("no es de texto")),
];

fn archivo(n: &str) -> Vec<u8> {
    std::fs::read(std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/datos/transcripciones").join(n)).unwrap()
}

fn de(n: &str) -> Vec<Frase> {
    leer(&archivo(n)).unwrap().frases
}

fn f(inicio: i64, fin: i64, quien: &str, texto: &str) -> Frase {
    Frase { inicio, fin, quien: quien.into(), texto: texto.into() }
}

#[test]
fn los_22_archivos_entran_o_dicen_por_que_no() {
    let mut mal = vec![];
    for (n, esperado) in ARCHIVOS {
        let sale = leer(&archivo(n)).map(|r| (r.frases.len(), r.sin_tiempo, r.hacia_atras, r.solapadas, r.repetidas));
        let bien = match (&sale, &esperado) {
            (Ok(a), Ok(b)) => a == b,
            (Err(a), Err(b)) => a.contains(b),
            _ => false,
        };
        if !bien {
            mal.push(format!("{n}: {sale:?}, se esperaba {esperado:?}"));
        }
    }
    assert!(mal.is_empty(), "{}", mal.join("\n"));
}

#[test]
fn que_dicen_y_quien() {
    assert_eq!(de("01-corriente.srt")[2], f(3_723_450, 3_726_000, "", "Y eso es todo."));
    let v = de("02-con-personas.srt");
    assert_eq!(v[1], f(3200, 9000, "Rosa Méndez", "Largo. Muy largo. Me sobraban las tardes."));
    assert_eq!(v[2].texto, "Y me acordaba de una cosa: el ruido de la fábrica.");
    assert_eq!(de("03-windows-1252.srt").iter().map(|x| x.texto.as_str()).collect::<Vec<_>>(), ["¿Está sola, señora Núñez?", "Mi niñez… «allí» – sí."]);
    assert_eq!(de("04-utf16.srt")[0].texto, "Qué alegría, vecinos.");
    assert_eq!(de("07-desordenado.srt")[2], f(9000, 9000, "", "Segunda, con el final antes que el principio."));
    assert_eq!(de("08-tiempos-raros.srt"), [
        f(1500, 3000, "", "Con punto y una sola raya."), f(4000, 6000, "", "Con raya larga de Word y coordenadas."), f(6000, 9000, "", "El tiempo tiene una O en vez de un cero."),
        f(10_000, 3_725_000, "", "Sin el final."), f(3_725_000, 3_780_000, "", "Solo minutos y segundos.")]);
    assert_eq!(de("09-sin-huecos.srt")[2].texto, "Tengo 42");
    assert_eq!(de("10-hueco-dentro.srt")[0].texto, "Antes del hueco. Después del hueco, la misma frase.");
    assert_eq!(de("11-etiquetas.srt").iter().map(|x| x.texto.as_str()).collect::<Vec<_>>(), ["En cursiva y en rojo arriba.", "Si a < b y b > c, entonces 3 < 4 & ya."]);
    assert_eq!(de("12-dialogo-con-rayas.srt")[0].texto, "- ¿Vive solo?\n- Solo no: con el perro.");
    assert_eq!(de("14-teams.vtt"), [
        f(3120, 6480, "Lucía Ferrer", "Vale, ya está grabando. ¿Me dices tu edad?"), f(6480, 8010, "Lucía Ferrer", "Si quieres."),
        f(7900, 14_250, "Participante 07", "Sí, setenta y dos. Vivo en la parte de arriba & mi hermana abajo.")]);
    assert_eq!(de("15-zoom.vtt")[2], f(7500, 12_000, "iPhone de Mario", "Te cuento: el taller me cambió la semana."));
    assert_eq!(de("16-youtube-automatico.vtt").iter().map(|x| x.texto.as_str()).collect::<Vec<_>>(), ["hola a todos", "hoy hablamos del barrio", "y de su gente"]);
    assert_eq!(de("17-notas-y-estilos.vtt"), [f(60_000, 62_500, "", "NOTE que esto lo dice alguien."), f(120_000, 124_000, "", "Con minutos solo.")]);
    assert_eq!(de("18-dos-voces-en-una.vtt"), [f(1000, 5000, "Ana", "¿Y luego?"), f(1000, 5000, "Beto", "Luego nada."), f(5000, 7000, "", "[risas]"), f(7000, 9000, "Ana", "Bueno.")]);
    assert_eq!(de("19-youtube.sbv")[0], f(1000, 3500, "", "Primera línea del .sbv y su segunda"));
}

/// Escrito y vuelto a leer dice lo mismo, a la misma hora y de la misma persona.
#[test]
fn ida_y_vuelta() {
    for (n, _) in ARCHIVOS.iter().filter(|x| x.1.is_ok()) {
        let v = de(n);
        assert_eq!(leer(a_vtt(&v, "").as_bytes()).unwrap().frases, v, "{n} en .vtt");
        // en un .srt quién habla va en el texto: se reconoce cuando se repite o casi todos lo llevan
        assert_eq!(leer(a_srt(&v).as_bytes()).unwrap().frases, v, "{n} en .srt");
    }
}

/// Un rótulo suelto no es una persona, y un archivo roto por cualquier sitio no rompe el programa ni pierde lo que sí se lee.
#[test]
fn ni_personas_inventadas_ni_roturas() {
    let v = de_texto("1\n00:00:01,000 --> 00:00:02,000\nTe digo una cosa: volví.\n\n2\n00:00:03,000 --> 00:00:04,000\nY nada más.\n\n3\n00:00:05,000 --> 00:00:06,000\nEn fin.\n").unwrap().frases;
    assert!(v.iter().all(|x| x.quien.is_empty()) && v[0].texto == "Te digo una cosa: volví.");
    let mut x = 20270101u64;
    let mut azar = move |n: usize| {
        x = x.wrapping_mul(6364136223846793005).wrapping_add(1442695040888963407);
        (x >> 33) as usize % n
    };
    for (n, _) in ARCHIVOS {
        let bueno = archivo(n);
        for _ in 0..60 {
            let mut b = bueno.clone();
            for _ in 0..1 + azar(12) {
                let i = azar(b.len());
                match azar(3) {
                    0 => b[i] = azar(256) as u8,
                    1 => b.truncate(i.max(1)),
                    _ => b.insert(i, b"\n->:<{&0"[azar(8)]),
                }
            }
            if let Ok(r) = leer(&b) {
                assert!(!r.frases.is_empty() && r.frases.iter().all(|f| f.fin >= f.inicio && !f.texto.is_empty()));
                let _ = (a_srt(&r.frases), a_vtt(&r.frases, ""), a_csv(&r.frases, false));
            }
        }
    }
    assert_eq!((minuto(754_900), minuto(3_723_000), minuto(-5)), ("12:34".into(), "1:02:03".into(), "0:00".into()));
}
