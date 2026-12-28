use super::*;

fn res(fu: Fuente, titulos: &[(&str, &str, u32)]) -> ResFuente {
    let obras = titulos
        .iter()
        .map(|(t, d, p)| {
            let mut o = ObraFuente::nueva(fu, Referencia { titulo: (*t).into(), doi: (*d).into(), ..Default::default() });
            o.puesto = *p;
            o
        })
        .collect::<Vec<_>>();
    let mut estado = EstadoFuente::nuevo(fu);
    estado.recibidos = obras.len();
    estado.consulta_enviada = "u".into();
    ResFuente { estado, obras }
}

#[tokio::test]
async fn las_listas_de_apoyo_suman_y_nunca_estropean_la_principal() {
    let a = async { Ok(res(Fuente::Crossref, &[("Uno", "10.5555/a", 1), ("Dos", "10.5555/b", 2)])) };
    let b: Pedido = Box::pin(async {
        let mut r = res(Fuente::Crossref, &[("Dos", "10.5555/B", 31), ("Tres", "10.5555/c", 32)]);
        r.obras.iter_mut().for_each(|o| o.lista = Lista::Citas);
        Ok(r)
    });
    let r = con_listas(a, vec![b], Duration::from_secs(5)).await.unwrap();
    assert_eq!(r.estado.consulta_enviada, "u | u");
    let v = fusion::fusionar(vec![r.obras], Orden::Mejores, 2026);
    assert_eq!(v.len(), 3, "el DOI repetido es una sola obra");
    let dos = v.iter().find(|o| o.referencia.doi == "10.5555/b").unwrap();
    assert_eq!(dos.rangos.len(), 2, "cuenta su puesto en las dos listas");
    assert_eq!(dos.posiciones, vec![(Fuente::Crossref, 2)]);
    // una lista de apoyo lenta o fallida no quita la principal
    let lenta: Pedido = Box::pin(async {
        tokio::time::sleep(Duration::from_secs(30)).await;
        Ok(res(Fuente::Crossref, &[]))
    });
    let a = async { Ok(res(Fuente::Crossref, &[("Uno", "10.5555/a", 1)])) };
    let t = std::time::Instant::now();
    let r = con_listas(a, vec![lenta], Duration::from_millis(200)).await.unwrap();
    assert!(t.elapsed() < Duration::from_secs(3));
    assert_eq!(r.obras.len(), 1);
    // y si falla la principal, falla la base (las de apoyo solas no bastan)
    let mala = async { Err(http::ErrorFuente::Respuesta("x".into())) };
    let b: Pedido = Box::pin(async { Ok(res(Fuente::Crossref, &[("Dos", "10.5555/b", 31)])) });
    assert!(con_listas(mala, vec![b], Duration::from_secs(5)).await.is_err());
}

#[test]
fn mide_si_una_obra_es_la_de_la_referencia() {
    let cita = "Steger, M. F., Frazier, P., Oishi, S., & Kaler, M. (2006). The meaning in life questionnaire: Assessing the presence of and search for meaning in life. Journal of Counseling Psychology, 53(1), 80-93.";
    let r = |t: &str, a: &str, y: i64| Referencia { titulo: t.into(), autores: a.into(), anio: Some(y), ..Default::default() };
    assert!(parecido_a_cita(cita, &r("The meaning in life questionnaire: Assessing the presence of and search for meaning in life.", "Steger, Michael F.; Frazier, Patricia", 2006)) > 0.95);
    assert!(parecido_a_cita(cita, &r("Meaning in Life", "Otro, X", 2012)) < 0.75);
    assert!(parecido_a_cita(cita, &r("Meaning in life among psychiatric outpatients", "Debats, D.", 1993)) < 0.75);
}
