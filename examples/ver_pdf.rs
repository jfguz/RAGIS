//! Muestra lo que RAGIS lee de un PDF: `cargo run --example ver_pdf -- archivo.pdf [todo]`
fn main() {
    let mut a = std::env::args().skip(1);
    let ruta = a.next().expect("archivo.pdf");
    let todo = a.next().is_some();
    let b = std::fs::read(&ruta).expect("leer");
    let t = std::time::Instant::now();
    match rust_ragis::pdf::leer(&b) {
        Err(e) => println!("ERROR {e}"),
        Ok(ps) => {
            let e = rust_ragis::pdf::estructura(&ps);
            let p = rust_ragis::texto::trocear(&e.cuerpo, 900);
            let mut s: Vec<String> = vec![];
            for x in &p {
                if s.last() != Some(&x.seccion) {
                    s.push(x.seccion.clone());
                }
            }
            println!("{} págs · {} pasajes · {} ms · vacías {:?}\n  título: {}\n  resumen: {}…\n  secciones: {}", ps.len(), p.len(), t.elapsed().as_millis(), e.vacias, e.titulo, e.resumen.chars().take(90).collect::<String>(), s.join(" > "));
            if todo {
                println!("{}", e.cuerpo);
            }
        }
    }
}
