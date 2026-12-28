//! El paquete reproducible, como lo usaría quien lo recibe: se baja, se abre en una carpeta y su propio programa repite
//! los análisis. Y si alguien cambia un resultado, se nota.
mod comun;
use comun::{pedir, preparar, subir};
use serde_json::json;
use std::path::Path;
use std::process::Command;

fn abrir(zip: &[u8], donde: &Path) {
    zip::ZipArchive::new(std::io::Cursor::new(zip.to_vec())).unwrap().extract(donde).unwrap();
}

#[tokio::test(flavor = "multi_thread")]
async fn quien_lo_recibe_puede_repetirlo() {
    let (app, r) = preparar(false).await;
    let csv: String = "correo,edad,grupo,bien\n".to_string() + &(0..40).map(|i| format!("p{i}@ejemplo.org,{},{},{}\n", 20 + i % 25, if i % 2 == 0 { "a" } else { "b" }, 10 + (i * 7) % 13 + i % 2 * 3)).collect::<String>();
    let t = subir(&r, "/api/datos", &[("encuesta.csv", &csv)]).await.json()["id"].as_i64().unwrap();
    let pide = json!({"partes": ["datos", "analisis", "auditoria"], "idioma": "es"});
    // sin declarar qué datos son, no sale
    let x = pedir(&r, "POST", "/api/paquete", Some(pide.clone()), None).await;
    assert!(x.estado == 400 && x.texto.contains("declara qué datos"), "{}", x.texto);
    assert_eq!(pedir(&r, "PUT", "/api/proyecto", Some(json!({"nombre": "Prueba", "datos": "anonimos"})), None).await.estado, 200);
    let mala = pedir(&r, "PUT", "/api/paquete", Some(json!({"autores": [{"nombre": "Pérez, Ana", "orcid": "0000-0002-1825-0098"}]})), None).await;
    assert_eq!(mala.estado, 400, "{}", mala.texto);

    let m = pedir(&r, "GET", "/api/datos/motor", None, None).await.json();
    let python = m["ruta"].as_str().map(String::from);
    if python.is_some() {
        for p in [json!({"tipo": "dos_grupos", "roles": {"dependiente": ["bien"], "grupo": ["grupo"]}}), json!({"tipo": "correlaciones", "roles": {"vars": ["edad", "bien"]}})] {
            let x = pedir(&r, "POST", &format!("/api/datos/{t}/analisis"), Some(json!({"pedido": p, "idioma": "es"})), None).await;
            assert_eq!(x.estado, 200, "{}", x.texto);
        }
    }
    let vista = pedir(&r, "POST", "/api/paquete/vista", Some(pide.clone()), None).await.json();
    let x = pedir(&r, "POST", "/api/paquete", Some(pide), None).await;
    assert_eq!((x.estado.as_u16(), x.cabeceras["content-type"].to_str().unwrap()), (200, "application/zip"));
    let donde = app.datos.join("abierto");
    abrir(&x.bytes, &donde);
    for a in vista["archivos"].as_array().unwrap() {
        assert!(donde.join(a["ruta"].as_str().unwrap()).is_file(), "{a}");
    }
    assert!(!std::fs::read_to_string(donde.join("3_datos/1-encuesta.csv")).unwrap().contains('@'));

    // con los textos, la cadena de la auditoría se puede volver a calcular fuera de RAGIS
    let x = pedir(&r, "POST", "/api/paquete", Some(json!({"partes": ["auditoria", "textos"], "idioma": "en"})), None).await;
    let otra = app.datos.join("auditoria");
    abrir(&x.bytes, &otra);
    let cadena = || Command::new("python3").args(["-B", "check.py"]).current_dir(otra.join("7_audit")).output();
    match cadena() {
        Ok(s) => {
            let dice = String::from_utf8_lossy(&s.stdout).to_string();
            assert!(s.status.success() && dice.starts_with("ok"), "{dice}{}", String::from_utf8_lossy(&s.stderr));
            let ruta = otra.join("7_audit/audit.csv");
            let t = std::fs::read_to_string(&ruta).unwrap().replacen("/api/datos", "/api/dudas", 1);
            std::fs::write(&ruta, t).unwrap();
            assert!(!cadena().unwrap().status.success(), "no notó el cambio");
        }
        Err(_) => eprintln!("OMITIDA la comprobación de la cadena: no hay python3."),
    }

    let Some(python) = python else {
        eprintln!("OMITIDA la repetición: no hay un Python con los paquetes de cálculo.");
        return;
    };
    let analisis = donde.join("4_analisis");
    let comprobar = || {
        let s = Command::new(&python).args(["-B", "comprobar.py"]).current_dir(&analisis).env("PYTHONDONTWRITEBYTECODE", "1").output().unwrap();
        (s.status.success(), String::from_utf8_lossy(&s.stdout).to_string() + &String::from_utf8_lossy(&s.stderr))
    };
    let (bien, dice) = comprobar();
    assert!(bien && dice.contains("2 / 2"), "{dice}");
    // un resultado tocado a mano
    let una = std::fs::read_dir(&analisis).unwrap().flatten().map(|e| e.path().join("resultado.json")).find(|p| p.is_file()).unwrap();
    let mut v: serde_json::Value = serde_json::from_str(&std::fs::read_to_string(&una).unwrap()).unwrap();
    v["n"] = json!(41);
    std::fs::write(&una, v.to_string()).unwrap();
    let (bien, dice) = comprobar();
    assert!(!bien && dice.contains("1 / 2") && dice.contains("41"), "{dice}");
}

/// Quien recibe el paquete ve también qué decían los criterios antes de cambiarlos y por qué se cambiaron.
#[tokio::test(flavor = "multi_thread")]
async fn los_criterios_van_con_sus_cambios() {
    let (app, r) = preparar(false).await;
    assert_eq!(pedir(&r, "PUT", "/api/proyecto", Some(json!({"nombre": "Prueba", "datos": "ninguno"})), None).await.estado, 200);
    let antes = json!([{"fecha": 1_798_000_000, "pregunta": "¿Sirve?", "incluir": "Mayores de 60", "excluir": "", "motivo": "Había pocos estudios", "decididos": 7, "quien": ""}]).to_string();
    app.bd(move |c| Ok(c.execute("INSERT INTO revisiones(id, nombre, pregunta, incluir, excluir, creada, criterios_antes) VALUES (1, 'R', '¿Sirve?', 'Mayores de 55', 'Cartas al director', 0, ?)", [antes])?)).await.unwrap();
    let x = pedir(&r, "POST", "/api/paquete", Some(json!({"partes": ["literatura"], "idioma": "es"})), None).await;
    assert_eq!(x.estado, 200, "{}", x.texto);
    let mut z = zip::ZipArchive::new(std::io::Cursor::new(x.bytes.to_vec())).unwrap();
    let nombre = z.file_names().find(|n| n.ends_with("criterios.md")).unwrap().to_string();
    let t = std::io::read_to_string(z.by_name(&nombre).unwrap()).unwrap();
    for x in ["# R\n", "- Mayores de 55", "- Cartas al director", "- Mayores de 60", "Había pocos estudios", "7"] {
        assert!(t.contains(x), "falta «{x}» en\n{t}");
    }
}
