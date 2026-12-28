use super::*;

/// La carpeta de datos se puede copiar o mover: los originales se encuentran igual.
#[test]
fn los_originales_van_con_la_carpeta() {
    let base = std::env::temp_dir().join(format!("rr-original-{}", crate::util::unico()));
    let (antes, despues) = (base.join("antes"), base.join("despues"));
    std::fs::create_dir_all(antes.join("originales")).unwrap();
    std::fs::write(antes.join("originales/a.pdf"), "x").unwrap();
    preparar(&antes.join("ragis.sqlite")).unwrap();
    let ver = |con: &Connection| -> Vec<(String, String)> { con.prepare("SELECT archivo, original(archivo) FROM documentos ORDER BY id").unwrap().query_map([], |r| Ok((r.get(0)?, r.get(1)?))).unwrap().map(Result::unwrap).collect() };
    {
        let con = abrir(&antes.join("ragis.sqlite")).unwrap();
        for ruta in [antes.join("originales/a.pdf").to_string_lossy().as_ref(), "/otra/parte/b.pdf", ""] {
            con.execute("INSERT INTO documentos(titulo, archivo, hash, creado, modificado) VALUES ('x', ?1, ?1, 0, 0)", [ruta]).unwrap();
        }
        apuntar_todos(&con).unwrap();
        assert_eq!(ver(&con), [("originales/a.pdf".to_string(), antes.join("originales/a.pdf").to_string_lossy().into_owned()), ("/otra/parte/b.pdf".into(), "/otra/parte/b.pdf".into()), (String::new(), String::new())]);
        assert_eq!(apuntar(&con, &antes.join("originales/c.pdf").to_string_lossy()), "originales/c.pdf");
        // uno que sigue con la ruta entera de otro equipo
        con.execute("UPDATE documentos SET archivo='/otro/equipo/originales/a.pdf' WHERE id=2", []).unwrap();
    }
    std::fs::rename(&antes, &despues).unwrap();
    let con = abrir(&despues.join("ragis.sqlite")).unwrap();
    assert!(ver(&con)[..2].iter().all(|x| x.1 == despues.join("originales/a.pdf").to_string_lossy()), "{:?}", ver(&con));
    std::fs::remove_dir_all(&base).unwrap();
}
