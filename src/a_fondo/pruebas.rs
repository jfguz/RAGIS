use super::*;

fn p(id: i64, seccion: &str, texto: &str) -> Pasaje {
    Pasaje { id, doc_id: 1, titulo: String::new(), autores: String::new(), anio: None, pagina: Some(1), seccion: seccion.into(), texto: texto.into(), saltos: vec![] }
}

#[test]
fn una_frase_se_entiende_con_las_de_delante() {
    let (a, b) = (p(1, "", ""), p(2, "", ""));
    let fs: Vec<Numerada> = [("Otro pasaje.", &a), ("We tested a four-factor model.", &b), ("The model showed acceptable fit.", &b), ("Ítems.", &b), ("Final.", &b)].iter().map(|(t, p)| Numerada { texto: t.to_string(), pasaje: p }).collect();
    assert_eq!(con_las_de_delante(&fs, &[2]), "We tested a four-factor model. The model showed acceptable fit.");
    assert_eq!(con_las_de_delante(&fs, &[4, 0]), "Otro pasaje. The model showed acceptable fit. Ítems. Final.");
}

#[test]
fn un_articulo_leido_para_dos_partes_es_uno() {
    let a = |parte: usize, dice: &str, frase: &str| {
        Leido::Aporta(Box::new(Aporte { doc_id: 7, dice: dice.into(), dichos: vec![Dicho { parte, texto: dice.into(), literal: dice.is_empty(), ..Default::default() }], frases: vec![Literal { texto: frase.into(), ..Default::default() }], ..Default::default() }))
    };
    let Leido::Aporta(x) = Leido::Nada(vec![]).unir(a(0, "Explica el 88 %.", "It explained 88%.")).unir(Leido::Nada(vec!["edad".into()])).unir(a(1, "Tenían 67,9 años.", "Mean age was 67.9.")).unir(a(1, "", "It explained 88%.")) else { panic!("aporta") };
    assert_eq!((x.dice.as_str(), x.frases.len(), x.dichos.len()), ("Explica el 88 %. Tenían 67,9 años.", 2, 3));
    let nada = |a: &[&str], b: &[&str]| match Leido::Nada(a.iter().map(|x| x.to_string()).collect()).unir(Leido::Nada(b.iter().map(|x| x.to_string()).collect())) { Leido::Nada(v) => v.len(), _ => 9 };
    assert_eq!((nada(&[], &["a", "b"]), nada(&["a", "b"], &["c"]), nada(&["a"], &[])), (2, 1, 1), "se dice lo que falta de la parte a la que más se acerca");
}

#[test]
fn siempre_se_lee_el_resumen_del_articulo() {
    let v = vec![p(1, "", "Portada"), p(2, "Resumen", "Objetivo"), p(3, "Resumen", "Resultados"), p(4, "Introducción", "Texto")];
    assert_eq!(del_resumen(v.clone(), "").iter().map(|x| x.id).collect::<Vec<_>>(), [2, 3]);
    // el que ya venía por parecerse a la pregunta no se repite, y van en el orden del artículo
    assert_eq!(juntar(&[p(9, "", "x"), p(2, "Resumen", "Objetivo")], del_resumen(v, "")).iter().map(|x| x.id).collect::<Vec<_>>(), [2, 3, 9]);
}

#[test]
fn sin_seccion_se_reconoce_por_la_ficha() {
    let ficha = "Este estudio siguió durante doce años a mil personas mayores de tres ciudades para saber si el propósito en la vida se asocia con vivir más tiempo. Quienes tenían más propósito vivieron más, pero la diferencia se redujo al tener en cuenta la salud del comienzo.";
    let v = vec![p(1, "", "Revista de prueba, volumen 3"), p(2, "", ficha), p(3, "", "La introducción habla de otros trabajos sobre el tema.")];
    assert_eq!(del_resumen(v, ficha).iter().map(|x| x.id).collect::<Vec<_>>(), [2]);
}
