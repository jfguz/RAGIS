//! El mapa para llevar: dibujo SVG (para el texto o una presentación) y GraphML (para Gephi, Cytoscape o R).
use super::{Arista, Nodo, ALTO, ANCHO};
use crate::formatos::{esc, figura};

/// Colores de los grupos: se distinguen entre sí también con las formas más comunes de daltonismo.
pub const COLORES: [&str; 10] = ["#3b5bdb", "#e8590c", "#0b8f6a", "#c2255c", "#7048e8", "#a67c00", "#1098ad", "#868e96", "#5c940d", "#ae3ec9"];

pub fn svg(titulo: &str, nodos: &[Nodo], aristas: &[Arista], grupos: &[String], anios: &[(i64, f64)], en: bool) -> String {
    let leyenda = if grupos.is_empty() { 0.0 } else { 26.0 + grupos.len() as f64 * 22.0 };
    let alto = ALTO + 60.0 + leyenda;
    let mut s = format!(
        "<svg xmlns=\"http://www.w3.org/2000/svg\" viewBox=\"0 0 {ANCHO} {alto}\" width=\"{ANCHO}\" height=\"{alto}\" font-family=\"Helvetica, Arial, sans-serif\">\n<rect width=\"100%\" height=\"100%\" fill=\"#ffffff\"/>\n<text x=\"24\" y=\"32\" font-size=\"19\" font-weight=\"bold\" fill=\"#141a2a\">{}</text>\n<g transform=\"translate(0 44)\">\n",
        esc(titulo)
    );
    for (a, x) in anios {
        s.push_str(&format!("<line x1=\"{x}\" y1=\"0\" x2=\"{x}\" y2=\"{ALTO}\" stroke=\"#eceff6\"/><text x=\"{x}\" y=\"{}\" font-size=\"12\" text-anchor=\"middle\" fill=\"#5d6880\">{a}</text>\n", ALTO + 4.0));
    }
    let pos: std::collections::HashMap<i64, &Nodo> = nodos.iter().map(|n| (n.id, n)).collect();
    for a in aristas {
        if let (Some(p), Some(q)) = (pos.get(&a.a), pos.get(&a.b)) {
            let color = if p.grupo == q.grupo { COLORES[p.grupo % 10] } else { "#adb5bd" };
            s.push_str(&format!("<line x1=\"{}\" y1=\"{}\" x2=\"{}\" y2=\"{}\" stroke=\"{color}\" stroke-opacity=\"0.28\"/>\n", p.x, p.y, q.x, q.y));
        }
    }
    for n in nodos {
        let c = COLORES[n.grupo % 10];
        s.push_str(&format!("<circle cx=\"{}\" cy=\"{}\" r=\"{:.1}\" fill=\"{}\" stroke=\"{c}\" stroke-width=\"1.6\"><title>{}</title></circle>\n", n.x, n.y, n.r, if n.con_texto { c } else { "#ffffff" }, esc(&n.titulo)));
    }
    for (n, x, y, ancla) in rotulos(nodos) {
        s.push_str(&format!("<text x=\"{x:.1}\" y=\"{y:.1}\" font-size=\"11\" text-anchor=\"{ancla}\" fill=\"#141a2a\" stroke=\"#ffffff\" stroke-width=\"3\" paint-order=\"stroke\">{}</text>\n", esc(&n.cita)));
    }
    s.push_str("</g>\n");
    for (i, g) in grupos.iter().enumerate() {
        let y = ALTO + 78.0 + i as f64 * 22.0;
        s.push_str(&format!("<circle cx=\"32\" cy=\"{}\" r=\"6\" fill=\"{}\"/><text x=\"46\" y=\"{y}\" font-size=\"13\" fill=\"#141a2a\">{}</text>\n", y - 4.5, COLORES[i % 10], esc(g)));
    }
    s.push_str("</svg>\n");
    figura(s, titulo, &en_palabras(nodos, aristas, grupos, !anios.is_empty(), en))
}

/// Cuántos hay, en qué temas y cuáles son los más unidos: lo que se ve de un vistazo.
fn en_palabras(nodos: &[Nodo], aristas: &[Arista], grupos: &[String], citas: bool, en: bool) -> String {
    let tr = |es: &'static str, ing: &'static str| if en { ing } else { es };
    let (n, m) = (nodos.len(), aristas.len());
    let enlaces = match (citas, m == 1) {
        (true, true) => tr("cita", "citation"),
        (true, _) => tr("citas", "citations"),
        (_, true) => tr("enlace", "link"),
        _ => tr("enlaces", "links"),
    };
    let mut s = format!("{n} {}, {m} {enlaces}", if n == 1 { tr("documento", "document") } else { tr("documentos", "documents") });
    let anios = || nodos.iter().filter_map(|n| n.anio);
    if let (true, Some(a), Some(b)) = (citas, anios().min(), anios().max()) {
        s += &format!(", {a}–{b}");
    }
    s.push('.');
    if !grupos.is_empty() {
        let v: Vec<String> = grupos.iter().enumerate().map(|(i, g)| format!("{g} ({})", nodos.iter().filter(|n| n.grupo == i).count())).collect();
        s += &format!(" {}: {}.", tr("Temas", "Topics"), v.join("; "));
    }
    let mut unidos: Vec<(usize, &Nodo)> = nodos.iter().map(|n| (aristas.iter().filter(|a| a.b == n.id || (!citas && a.a == n.id)).count(), n)).filter(|x| x.0 > 0).collect();
    unidos.sort_by_key(|x| std::cmp::Reverse(x.0));
    if !unidos.is_empty() {
        let v: Vec<String> = unidos.iter().take(5).map(|(k, n)| format!("{} ({k})", n.cita)).collect();
        s += &format!(" {}: {}.", if citas { tr("Los más citados", "Most cited") } else { tr("Los más enlazados", "Most linked") }, v.join("; "));
    }
    s
}

/// Rótulos que caben sin pisarse, empezando por los puntos más grandes.
pub fn rotulos(nodos: &[Nodo]) -> Vec<(&Nodo, f64, f64, &'static str)> {
    let mut orden: Vec<&Nodo> = nodos.iter().collect();
    orden.sort_by(|a, b| b.r.total_cmp(&a.r).then(a.id.cmp(&b.id)));
    let mut cajas: Vec<(f64, f64, f64, f64)> = nodos.iter().map(|n| (n.x - n.r, n.y - n.r, n.x + n.r, n.y + n.r)).collect();
    let mut sal = vec![];
    for n in orden {
        let w = n.cita.chars().count() as f64 * 5.7 + 4.0;
        let sitios = [(n.x + n.r + 3.0, n.y + 4.0, "start"), (n.x - n.r - 3.0, n.y + 4.0, "end"), (n.x, n.y - n.r - 4.0, "middle"), (n.x, n.y + n.r + 12.0, "middle")];
        for (x, y, ancla) in sitios {
            let x0 = match ancla { "start" => x, "end" => x - w, _ => x - w / 2.0 };
            let caja = (x0, y - 10.0, x0 + w, y + 3.0);
            if x0 < 2.0 || caja.2 > ANCHO - 2.0 || caja.1 < 0.0 || caja.3 > ALTO {
                continue;
            }
            if cajas.iter().all(|c| caja.2 < c.0 || c.2 < caja.0 || caja.3 < c.1 || c.3 < caja.1) {
                cajas.push(caja);
                sal.push((n, x, y, ancla));
                break;
            }
        }
    }
    sal
}

pub fn graphml(nodos: &[Nodo], aristas: &[Arista], grupos: &[String], dirigido: bool) -> String {
    let mut s = String::from("<?xml version=\"1.0\" encoding=\"UTF-8\"?>\n<graphml xmlns=\"http://graphml.graphdrawing.org/xmlns\">\n");
    for (k, para, tipo) in [("label", "node", "string"), ("titulo", "node", "string"), ("anio", "node", "int"), ("grupo", "node", "string"), ("x", "node", "double"), ("y", "node", "double"), ("weight", "edge", "double")] {
        s.push_str(&format!("<key id=\"{k}\" for=\"{para}\" attr.name=\"{k}\" attr.type=\"{tipo}\"/>\n"));
    }
    s.push_str(&format!("<graph id=\"ragis\" edgedefault=\"{}\">\n", if dirigido { "directed" } else { "undirected" }));
    for n in nodos {
        let grupo = grupos.get(n.grupo).cloned().unwrap_or_else(|| format!("Grupo {}", n.grupo + 1));
        s.push_str(&format!("<node id=\"n{}\"><data key=\"label\">{}</data><data key=\"titulo\">{}</data>{}<data key=\"grupo\">{}</data><data key=\"x\">{}</data><data key=\"y\">{}</data></node>\n",
            n.id, esc(&n.cita), esc(&n.titulo), n.anio.map(|a| format!("<data key=\"anio\">{a}</data>")).unwrap_or_default(), esc(&grupo), n.x, n.y));
    }
    for (i, a) in aristas.iter().enumerate() {
        s.push_str(&format!("<edge id=\"e{i}\" source=\"n{}\" target=\"n{}\"><data key=\"weight\">{}</data></edge>\n", a.a, a.b, a.peso));
    }
    s.push_str("</graph>\n</graphml>\n");
    s
}

#[cfg(test)]
mod pruebas {
    use super::*;

    #[test]
    fn svg_y_graphml_bien_formados() {
        let n = |id: i64, x: f64| Nodo { id, titulo: "A & B <c>".into(), cita: "Uno & Dos, 2001".into(), anio: Some(2001), x, y: 100.0, r: 8.0, con_texto: id == 1, ..Default::default() };
        let (ns, ar) = (vec![n(1, 100.0), n(2, 118.0), n(3, 600.0)], vec![Arista { a: 1, b: 2, peso: 1.0 }]);
        let s = svg("Mapa <x>", &ns, &ar, &["Tema & uno".into()], &[(2001, 100.0)], false);
        assert!(s.contains("Mapa &lt;x&gt;") && s.contains("Tema &amp; uno") && !s.contains("<c>"));
        assert!(s.contains(" role=\"img\"><title>Mapa &lt;x&gt;</title><desc>3 documentos, 1 cita, 2001–2001. Temas: Tema &amp; uno (3). Los más citados: Uno &amp; Dos, 2001 (1).</desc>"), "{s}");
        assert!(svg("Map", &ns, &ar, &[], &[], true).contains("<desc>3 documents, 1 link. Most linked: Uno &amp; Dos, 2001 (1); Uno &amp; Dos, 2001 (1).</desc>"));
        assert_eq!(s.matches("<circle").count(), 4);
        assert_eq!(rotulos(&ns).len(), 3);
        let g = graphml(&ns, &ar, &[], true);
        assert!(g.contains("edgedefault=\"directed\"") && g.contains("<edge id=\"e0\" source=\"n1\" target=\"n2\">") && g.contains("Uno &amp; Dos"));
    }
}
