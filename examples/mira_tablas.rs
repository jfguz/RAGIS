//! Muestra las tablas que RAGIS reconoce en unos PDF: `cargo run --release --example mira_tablas -- a.pdf b.pdf`
fn main() {
    for ruta in std::env::args().skip(1) {
        let t = std::time::Instant::now();
        let ps = rust_ragis::pdf::leer(&std::fs::read(&ruta).expect("leer")).expect("PDF");
        println!("\n######## {} ({} ms)", ruta.rsplit('/').next().unwrap_or(""), t.elapsed().as_millis());
        for (i, p) in ps.iter().enumerate() {
            for x in &p.tablas {
                println!("\n--- p. {} · {}x{} (línea {})\n{}", i + 1, x.filas.len(), x.cabecera.len(), x.antes_de, x.markdown());
            }
        }
    }
}
