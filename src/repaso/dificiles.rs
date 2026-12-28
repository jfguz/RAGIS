//! Las 62 frases de la revisión independiente de estadística que antes se leían mal o no se leían, y las que no son un error. Lo que
//! debía salir se calculó con scipy (stats.t.sf, f.sf, chi2.sf) o a mano.
use super::*;

/// Lo que se dice de una frase: «clase estado sale», o nada.
fn ver(t: &str) -> String {
    repasar(t, None).iter().map(|c| format!("{} {} {}", c.clase, c.estado, c.sale)).collect::<Vec<_>>().join(" | ")
}

#[test]
fn una_cola_solo_si_lo_dice_la_prueba() {
    for t in [
        "We found a bidirectional association in the sample, t(28) = 1.80, p = .041.",
        "We found unidirectional causality from income to health, t(28) = 1.80, p = .041.",
        "Se midió la atrofia unilateral de cadera; los grupos difirieron, t(28) = 1,80, p = 0,041.",
        "The first test was one-tailed. The groups differed, t(28) = 1.80, p = .041.",
        "Con una prueba unilateral mejoró la memoria. En lo demás, t(28) = 1,80, p = 0,041.",
        "All tests were two-tailed, never one-tailed. Then t(28) = 1.80, p = .041.",
        "Todos los pacientes tenían atrofia unilateral. Los grupos difirieron, t(28) = 1,80, p = 0,041.",
    ] {
        assert_eq!(ver(t), "t una_cola p = .083", "{t}");
    }
    // toda la p de una cola «unilateral» lejos no arregla otra cuenta del mismo texto
    let v = repasar("La prueba unilateral dio t(28) = 1,80, p = 0,041. Más tarde, t(28) = 1,75, p = 0,045.", None);
    assert_eq!(v.iter().map(|c| c.estado.as_str()).collect::<Vec<_>>(), ["ok", "una_cola"]);
    for t in [
        "A one-tailed test was used, t(28) = 1.80, p = .041.",
        "El test fue unilateral, t(28) = 1,80, p = 0,041.",
        "Los grupos difirieron, t(28) = 1,80, p = 0,041 (unilateral).",
        "Mejoraron a una cola, t(28) = 1,80, p = 0,041.",
        "The directional hypothesis was tested, t(28) = 1.80, p = .041.",
        "All statistical tests were one-tailed. The groups differed, t(28) = 1.80, p = .041.",
        "Todas las pruebas son unilaterales. Los grupos difirieron, t(28) = 1,80, p = 0,041.",
    ] {
        assert_eq!(ver(t), "t ok p = .083", "{t}");
    }
}

#[test]
fn otras_formas_de_escribirlo() {
    for (t, sale) in [
        ("The interaction was F1,45 = 4.20, p = .20.", "F cambia p = .046"),
        ("The interaction was F₁,₄₅ = 4.20, p = .046.", "F ok p = .046"),
        ("Los grupos difirieron, t₂₈ = 1,80, p = 0,03.", "t cambia p = .083"),
        ("Groups differed (t28 = 1.80, p = .03).", "t cambia p = .083"),
        ("Hubo asociación, χ²₍₃₎ = 4,51, p = 0,034.", "chi2 cambia p = .211"),
        ("El cambio fue ΔF(1, 95) = 2,10, p = 0,01.", "F cambia p = .151"),
        ("No hubo diferencias, t(60) = 2,90, n.s.", "t cambia p = .005"),
        ("There were none, F(1, 28) = 0.52, ns.", "F ok p = .477"),
        ("El valor fue t de 1,80 con 28 grados de libertad y una p de 0,03.", "t cambia p = .083"),
        ("We got t = 2.20 with 28 degrees of freedom (p = .036).", "t ok p = .036"),
        ("Groups differed, t(28) = 2.20 (p = .36).", "t cambia p = .036"),
        ("La correlación fue r = 0,35, n = 50, p = 0,30.", "r cambia p = .013"),
        ("La correlación fue r = 0,35 (n = 50), p = 0,013.", "r ok p = .013"),
        ("They correlated, r(N = 50) = .35, p = .013.", "r ok p = .013"),
        ("The effect was F(2, 57) = 4.10, p = 2.2e-02.", "F ok p = .022"),
        ("The effect was F(2, 57) = 4.10, p = 2.2 × 10-4.", "F no_cuadra p = .022"),
        ("The effect was t(40) = 5.85, p < 1 × 10-5.", "t ok p < .001"),
    ] {
        assert_eq!(ver(t), sale, "{t}");
    }
    // las palabras, como estaban
    assert_eq!(repasar("Los grupos difirieron, t₂₈ = 1,80, p = 0,03.", None)[0].texto, "t₂₈ = 1,80, p = 0,03");
    // «t1» puede ser la primera medida, y «Q10», una pregunta
    for t in ["At t1 = 2.50, p = .01.", "En Q10 = 4,2, p = 0,03.", "The items r12 = .45, p = .01."] {
        assert_eq!(ver(t), "", "{t}");
    }
}

#[test]
fn lo_que_no_se_puede_dar_por_error() {
    for t in [
        // 10 ítems × 21 personas = 210 respuestas: 3,47 es posible. Sin decir cuántos ítems, no se sabe
        "La puntuación de la escala (media de 10 ítems) fue M = 3,47, DE = 0,80, n = 21.",
        "El promedio de los ítems fue M = 3,47, DE = 0,80, n = 21.",
        "Significativo con corrección de Bonferroni, t(28) = 2,60, p = 0,044.",
        "Tukey’s test showed t(28) = 2.60, p = .044.",
        "La correlación parcial fue r = 0,35, n = 50, p = 0,016.",
    ] {
        assert_eq!(ver(t), "", "{t}");
    }
    // tres ítems por 9 personas son 27 respuestas: 3,45 no sale (93/27 = 3,444; 94/27 = 3,481)
    assert_eq!(ver("La media de los tres ítems fue M = 3,45, n = 9."), "media no_cuadra 3.444");
    // la corrección sube la p: una más baja que la calculada sigue sin cuadrar
    assert_eq!(ver("With Bonferroni correction, t(28) = 1.20, p = .01."), "t cambia p = .240");
}

#[test]
fn lo_que_se_contradice() {
    for (t, sale) in [
        ("The odds ratio was 1.80, 95% CI [2.10, 3.40].", "intervalo no_cuadra 1.80"),
        ("La diferencia fue M = 4,20, IC 95 % [1,10; 3,90].", "intervalo no_cuadra 4,20"),
        ("(b = 0.30, 95% CI 0.35 to 0.60)", "intervalo no_cuadra 0.30"),
        // ln 1,80 / ((ln 2,95 − ln 1,10) / 3,92) = 2,336
        ("La razón fue OR = 1,80 (IC 95 % 1,10-2,95), p = 0,60.", "p_intervalo cambia p = .020"),
        ("HR = 1.40, 95% CI [0.90, 2.18], p = .01", "p_intervalo cambia p = .136"),
        ("La mediación fue significativa, B = 0,40, ET = 0,10, p = 0,50.", "coeficiente cambia p < .001"),
        ("b = 0.10, SE = 0.10, p = .01", "coeficiente cambia p = .317"),
        // 8 · 3 / (8 · 3 + 96) = 0,20
        ("El modelo explicó la varianza, R² = 0,45, F(3, 96) = 8,00, p < 0,001.", "r2 no_cuadra .20 | F ok p < .001"),
    ] {
        assert_eq!(ver(t), sale, "{t}");
    }
    for t in [
        "OR = 1.80, 95% CI [1.10, 2.95], p = .020",
        "OR = 1.8 (IC 95 % 1,0-3,2), p = 0,04",
        "RR = 0,71 (IC 95 % 0,58 a 0,87)",
        "La diferencia fue M = 4,20, IC 95 % [1,10; 7,30].",
        "b = 0.25, SE = 0.10, p = .054",
        "b = −0.30, 95% CI [−0.55, −0.05]",
        "OR = 1.50, 90% CI [1.02, 2.21], p = .08",
    ] {
        assert_eq!(ver(t), "", "{t}");
    }
    assert_eq!(ver("R² = .20, F(3, 96) = 8.00, p < .001"), "F ok p < .001");
}
