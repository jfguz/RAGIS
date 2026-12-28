//! `hayagriva` 0.10 no escribe los autores de un `<names>` que no lleve su `<name/>`, y la norma CSL deja omitirlo: así vienen
//! los estilos de Vancouver (NLM), a los que remiten muchas revistas médicas.
use hayagriva::citationberg::{ChooseBranch, IndependentStyle, LayoutRenderingElement as Pieza, Name, NamesChild};

pub(super) fn poner(csl: &mut IndependentStyle) {
    csl.macros.iter_mut().for_each(|m| en(&mut m.children));
    en(&mut csl.citation.layout.elements);
    if let Some(b) = csl.bibliography.as_mut() {
        en(&mut b.layout.elements);
    }
}

fn en(v: &mut [Pieza]) {
    let rama = |b: &mut ChooseBranch| en(&mut b.children);
    for p in v {
        match p {
            Pieza::Group(g) => en(&mut g.children),
            Pieza::Choose(c) => {
                rama(&mut c.if_);
                c.else_if.iter_mut().for_each(rama);
                if let Some(o) = c.otherwise.as_mut() {
                    en(&mut o.children);
                }
            }
            Pieza::Names(n) => {
                if !n.children.iter().any(|h| matches!(h, NamesChild::Name(_))) {
                    n.children.insert(0, NamesChild::Name(Name::default()));
                }
                // un `<names>` dentro de `<substitute>` sin su `<name/>` quiere decir «como el de fuera»: ese no se toca
                for h in n.children.iter_mut() {
                    if let NamesChild::Substitute(s) = h {
                        s.children.iter_mut().filter(|x| !matches!(x, Pieza::Names(_))).for_each(|x| en(std::slice::from_mut(x)));
                    }
                }
            }
            _ => {}
        }
    }
}
