//! De bytes a texto: UTF-8, UTF-16 y la codificación de Windows para Europa occidental, que contiene Latin-1.

/// El texto de un archivo, con la codificación en la que venga.
pub fn de_bytes(b: &[u8]) -> String {
    match b {
        [0xFF, 0xFE, x @ ..] => utf16(x, u16::from_le_bytes),
        [0xFE, 0xFF, x @ ..] => utf16(x, u16::from_be_bytes),
        _ => match std::str::from_utf8(b) {
            // sin marca, un UTF-16 de letras corrientes es UTF-8 válido con un cero de cada dos bytes
            Ok(_) if ceros(b, 1) => utf16(b, u16::from_le_bytes),
            Ok(_) if ceros(b, 0) => utf16(b, u16::from_be_bytes),
            Ok(s) => s.trim_start_matches('\u{feff}').to_string(),
            Err(_) if ceros(b, 1) => utf16(b, u16::from_le_bytes),
            Err(_) if ceros(b, 0) => utf16(b, u16::from_be_bytes),
            Err(e) if cortado(b, &e) => String::from_utf8_lossy(&b[..e.valid_up_to()]).trim_start_matches('\u{feff}').to_string(),
            Err(_) => windows(b),
        },
    }
}

fn utf16(b: &[u8], f: fn([u8; 2]) -> u16) -> String {
    String::from_utf16_lossy(&b.as_chunks::<2>().0.iter().map(|x| f(*x)).collect::<Vec<_>>())
}

/// ¿Son cero casi todos los bytes que caen en esa mitad de cada par?
fn ceros(b: &[u8], mitad: usize) -> bool {
    let v = b[..b.len().min(4000)].as_chunks::<2>().0;
    v.len() >= 4 && v.iter().filter(|x| x[mitad] == 0 && x[1 - mitad] != 0).count() * 10 >= v.len() * 7
}

/// Un UTF-8 al que le falta el final de la última letra: el archivo se cortó ahí.
fn cortado(b: &[u8], e: &std::str::Utf8Error) -> bool {
    e.error_len().is_none() && e.valid_up_to() > 0 && b.len() - e.valid_up_to() < 4 && !b[..e.valid_up_to()].is_ascii()
}

/// Windows-1252.
pub fn windows(b: &[u8]) -> String {
    const ALTOS: [char; 32] = [
        '€', '\u{81}', '‚', 'ƒ', '„', '…', '†', '‡', 'ˆ', '‰', 'Š', '‹', 'Œ', '\u{8d}', 'Ž', '\u{8f}', '\u{90}', '‘', '’', '“', '”', '•', '–', '—', '˜', '™', 'š', '›', 'œ', '\u{9d}', 'ž', 'Ÿ',
    ];
    b.iter().map(|&x| if (0x80..0xA0).contains(&x) { ALTOS[x as usize - 0x80] } else { x as char }).collect()
}

/// Un programa o una imagen con nombre de texto: lleva signos que ningún texto usa.
pub fn es_binario(t: &str) -> bool {
    let (mut raros, mut n) = (0usize, 0usize);
    for c in t.chars().take(20_000) {
        n += 1;
        raros += usize::from(c == '\0' || c == '\u{fffd}' || (c.is_control() && !matches!(c, '\n' | '\r' | '\t' | '\u{c}' | '\u{b}' | '\u{1a}' | '\u{85}')));
    }
    raros * 50 > n
}

#[cfg(test)]
mod pruebas {
    use super::*;

    #[test]
    fn cada_codificacion_da_el_mismo_texto() {
        let t = "TI  - Año de la niñez: «sí»\n";
        let par = |f: fn(u16) -> [u8; 2]| t.encode_utf16().flat_map(f).collect::<Vec<u8>>();
        let con = |marca: &[u8], b: Vec<u8>| [marca.to_vec(), b].concat();
        let latin: Vec<u8> = t.chars().map(|c| c as u32 as u8).collect();
        for b in [t.as_bytes().to_vec(), con(&[0xEF, 0xBB, 0xBF], t.into()), latin, con(&[0xFF, 0xFE], par(u16::to_le_bytes)), con(&[0xFE, 0xFF], par(u16::to_be_bytes)), par(u16::to_le_bytes), par(u16::to_be_bytes)] {
            assert_eq!(de_bytes(&b), t);
        }
        assert_eq!(de_bytes(b"x\x93s\xed\x94 \x80"), "x“sí” €");
        assert_eq!(de_bytes("王小明 α≤β".as_bytes()), "王小明 α≤β");
        // cortado a mitad de una letra: no se lee como Windows todo lo de antes
        let b = "Canción ñ".as_bytes();
        assert_eq!(de_bytes(&b[..b.len() - 1]), "Canción ");
        assert_eq!(de_bytes(b""), "");
    }

    #[test]
    fn lo_que_no_es_texto() {
        assert!(es_binario(&de_bytes(&(0..=255u8).cycle().take(5000).collect::<Vec<_>>())));
        assert!(es_binario("a\0b\0"));
        assert!(!es_binario("Texto normal\r\n\tcon tabulador, ñ, 王 y salto de página\u{c}.") && !es_binario(""));
    }
}
