//! Una figura que también se oye: `role="img"`, su título y, en `<desc>`, lo que se lee en ella (SVG-AAM, WCAG 2.2, 1.1.1).
use super::esc;

/// El mismo SVG con su nombre y su descripción, que van los primeros. La descripción lleva las cifras, no «un gráfico».
pub fn figura(svg: String, titulo: &str, dice: &str) -> String {
    let Some((raiz, dentro)) = svg.split_once('>') else { return svg };
    let dice = dice.split_whitespace().collect::<Vec<_>>().join(" ");
    let desc = if dice.is_empty() { String::new() } else { format!("<desc>{}</desc>", esc(&dice)) };
    format!("{raiz} role=\"img\"><title>{}</title>{desc}{dentro}", esc(titulo))
}
