use super::*;

#[test]
fn el_intervalo_es_ancho_con_pocas_preguntas_y_se_estrecha() {
    // 17 aciertos de 20 (0,85): el intervalo del 95 % es ancho (más de 0,25) y contiene la media
    let v: Vec<f64> = (0..20).map(|i| if i < 17 { 1.0 } else { 0.0 }).collect();
    let [a, b] = ic_bootstrap(&v);
    assert!(a < 0.85 && b > 0.85 && b - a > 0.25 && b <= 1.0, "{a} {b}");
    // con 10 veces más datos se estrecha
    let g: Vec<f64> = (0..200).map(|i| if i < 170 { 1.0 } else { 0.0 }).collect();
    let [c, d] = ic_bootstrap(&g);
    assert!(d - c < (b - a) * 0.5, "{c} {d}");
    // reproducible
    assert_eq!(ic_bootstrap(&v), [a, b]);
    assert_eq!(ic_bootstrap(&[]), [0.0, 0.0]);
}


#[test]
fn hechos_y_kappa() {
    let r = plano("El HR fue 0,87 (IC 95 %: 0,82–0,92) y la carga se atenuó.");
    assert!(cumple(&r, &["0.87".into()]));
    assert!(cumple(&r, &["atenu".into()]));
    assert!(!cumple(&r, &["0.8".into(), "87".into()]));
    assert!(!cumple(&r, &["0.9".into()]));
    assert_eq!(kappa(&[(true, true), (false, false), (true, true), (false, false)]), 1.0);
    assert_eq!(kappa(&[(true, false), (false, true)]), -1.0);
    assert_eq!(plano("( _r_ = 0.369"), "r 0.369");
    assert!(cumple(&plano("N = 1.056 personas, 18 años."), &["1056".into(), "1.056".into()]));
    assert!(!cumple(&plano("Edad media 180."), &["18".into()]));
}

#[test]
fn huellas_de_fragmentos() {
    let oro = json!({"preguntas": [{"id": "q1", "evidencia": [{"doc_id": 1, "fragmento": "Mean age was 67,9 years."}]}]});
    let publico = oro_con_huellas(&oro);
    let ev = &publico["preguntas"][0]["evidencia"][0];
    assert!(ev.get("fragmento").is_none() && ev["fragmento_largo"] == 23);
    let pasaje = plano("The sample (n = 30). Mean   age was 67.9 years, and 60% were women.");
    let (texto, huella) = (Fragmento::de(&oro["preguntas"][0]["evidencia"][0]).unwrap(), Fragmento::de(ev).unwrap());
    assert!(texto.en(&pasaje) && huella.en(&pasaje));
    let otro = plano("Mean age was 68.9 years.");
    assert!(!texto.en(&otro) && !huella.en(&otro));
}
