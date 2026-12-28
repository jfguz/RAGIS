//! El programa de verdad, como lo arranca una persona, ante archivos hechos para tirarlo.
use std::io::Write;
use std::path::{Path, PathBuf};
use std::process::Command;

fn pdf_de<T: AsRef<[u8]>>(objetos: &[T]) -> Vec<u8> {
    let (mut b, mut donde) = (b"%PDF-1.4\n".to_vec(), String::new());
    for (i, o) in objetos.iter().enumerate() {
        donde += &format!("{:010} 00000 n \n", b.len());
        b.extend([format!("{} 0 obj\n", i + 1).as_bytes(), o.as_ref(), b"\nendobj\n"].concat());
    }
    let (n, k) = (objetos.len() + 1, b.len());
    b.extend(format!("xref\n0 {n}\n0000000000 65535 f \n{donde}trailer<</Size {n}/Root 1 0 R>>\nstartxref\n{k}\n%%EOF").into_bytes());
    b
}

/// Sin PDFium, un PDF que agota la pila tiraba RAGIS entero: eso no se puede recoger. Ahora lo lee otro proceso.
#[test]
fn un_pdf_hecho_para_tirarlo_no_lo_tira() {
    let raiz = std::env::temp_dir().join(format!("rr-programa-{}", rust_ragis::util::unico()));
    let (datos, carpeta) = (raiz.join("datos"), raiz.join("pdf"));
    std::fs::create_dir_all(&datos).unwrap();
    std::fs::create_dir_all(&carpeta).unwrap();
    let chorro = |t: &str| format!("<</Length {}>>stream\n{t}\nendstream", t.len());
    let hoja = |mas: &str| format!("<</Type/Page/Parent 2 0 R/MediaBox[0 0 200 200]{mas}>>");
    let (cat, pags) = ("<</Type/Catalog/Pages 2 0 R>>".to_string(), "<</Type/Pages/Kids[3 0 R]/Count 1>>".to_string());
    let hondo = 60_000;
    let malos = [
        ("listas", vec![format!("<</Type/Catalog/Pages 2 0 R/X {}{}>>", "[".repeat(hondo), "]".repeat(hondo)), pags.clone(), hoja("")]),
        ("diccionarios", vec![format!("<</Type/Catalog/Pages 2 0 R/X {}1{}>>", "<</A ".repeat(hondo), ">>".repeat(hondo)), pags.clone(), hoja("")]),
        ("contenido", vec![cat.clone(), pags.clone(), hoja("/Contents 4 0 R"), chorro(&format!("BT {}{} TJ ET", "[".repeat(hondo), "]".repeat(hondo)))]),
        ("parentesis", vec![cat.clone(), pags.clone(), hoja("/Contents 4 0 R"), chorro(&format!("BT {}{} Tj ET", "(".repeat(hondo), ")".repeat(hondo)))]),
        ("bucle", vec![cat.clone(), "<</Type/Pages/Kids[2 0 R 3 0 R]/Count 2/Parent 2 0 R>>".into(), hoja("")]),
        ("dibujo", vec![cat, pags, hoja("/Resources<</XObject<</F 4 0 R>>>>/Contents 5 0 R"), "<</Type/XObject/Subtype/Form/BBox[0 0 9 9]/Resources<</XObject<</F 4 0 R>>>>/Length 5>>stream\n/F Do\nendstream".into(), chorro("/F Do")]),
    ];
    for (que, objetos) in &malos {
        std::fs::write(carpeta.join(format!("{que}.pdf")), pdf_de(objetos)).unwrap();
    }
    let t = vincular(&raiz, &carpeta, &raiz.join("no-hay"));
    for (que, _) in &malos {
        assert!(t.contains(&format!("{que}.pdf")), "{que}\n{t}");
    }
    let _ = std::fs::remove_dir_all(&raiz);
}

/// El programa une una carpeta de archivos y llega hasta el último sin caerse. Devuelve lo que escribió.
fn vincular(raiz: &Path, carpeta: &Path, pdfium: &Path) -> String {
    std::fs::copy(concat!(env!("CARGO_MANIFEST_DIR"), "/", "Cargo.toml"), carpeta.join("zz.txt")).unwrap();
    let o = Command::new(env!("CARGO_BIN_EXE_rust-ragis"))
        .arg("vincular")
        .arg(carpeta)
        .env("RAGIS_RAIZ", raiz)
        .env("RAGIS_PRUEBA", "1")
        .env("RAGIS_PDFIUM", pdfium)
        .env("RAGIS_TOPE_PDF", "20")
        .env_remove("CARGO_MANIFEST_DIR")
        .output()
        .unwrap();
    let t = String::from_utf8_lossy(&o.stdout).into_owned() + &String::from_utf8_lossy(&o.stderr);
    assert!(o.status.code().is_some(), "se cayó: {:?}\n{t}", o.status);
    assert!(t.contains("zz.txt"), "no llegó al último\n{t}");
    t
}

/// Con PDFium, 1 KB lo tenía dando vueltas sin fin y 200 KB le hacían ocupar varios GB.
#[test]
fn un_pdf_sin_fin_o_enorme_se_deja() {
    let nombre = if cfg!(target_os = "macos") { "libpdfium.dylib" } else { "libpdfium.so" };
    let sitios = [std::env::var_os("RAGIS_PDFIUM").map(PathBuf::from), Some(Path::new(env!("CARGO_MANIFEST_DIR")).join(".herramientas/pdfium").join(nombre))];
    let Some(pdfium) = sitios.into_iter().flatten().find(|p| p.is_file()) else { return eprintln!("sin PDFium: no se prueba") };
    let raiz = std::env::temp_dir().join(format!("rr-programa-{}", rust_ragis::util::unico()));
    let carpeta = raiz.join("pdf");
    std::fs::create_dir_all(raiz.join("datos")).unwrap();
    std::fs::create_dir_all(&carpeta).unwrap();
    let chorro = |mas: &str, d: &[u8]| [format!("<<{mas}/Length {}>>stream\n", d.len()).as_bytes(), d, b"\nendstream"].concat();
    let ini = |mas: &str| vec![b"<</Type/Catalog/Pages 2 0 R>>".to_vec(), b"<</Type/Pages/Kids[3 0 R]/Count 1>>".to_vec(), format!("<</Type/Page/Parent 2 0 R/MediaBox[0 0 200 200]{mas}/Contents 4 0 R>>").into_bytes()];
    let mut vueltas = ini("/Resources<</XObject<</X 5 0 R>>>>");
    vueltas.push(chorro("", b"/X Do"));
    vueltas.push(chorro("/Type/XObject/Subtype/Form/BBox[0 0 9 9]/Resources<</XObject<</X 5 0 R>>>>", b"/X Do /X Do"));
    let mut z = flate2::write::ZlibEncoder::new(vec![], flate2::Compression::best());
    let trozo = b"0 0 m 9 9 l S ".repeat(70_000);
    (0..200).for_each(|_| z.write_all(&trozo).unwrap());
    let mut enorme = ini("");
    enorme.push(chorro("/Filter/FlateDecode", &z.finish().unwrap()));
    for (que, o) in [("vueltas", &vueltas), ("enorme", &enorme)] {
        std::fs::write(carpeta.join(format!("{que}.pdf")), pdf_de(o)).unwrap();
    }
    let t = vincular(&raiz, &carpeta, &pdfium);
    assert_eq!(t.matches(rust_ragis::pdf::MUY_PESADO).count(), 2, "{t}");
    let _ = std::fs::remove_dir_all(&raiz);
}
