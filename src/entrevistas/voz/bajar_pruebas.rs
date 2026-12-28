use super::*;
use axum::{extract::{Path as Ruta, State}, http::{HeaderMap, StatusCode}, response::IntoResponse, routing::get};
use std::sync::{atomic::{AtomicUsize, Ordering}, Arc};

/// Un servidor que da un archivo por trozos, como el de verdad. La primera vez se corta a la mitad.
async fn servidor(datos: Vec<u8>, corta: usize) -> (String, Arc<AtomicUsize>) {
    let veces = Arc::new(AtomicUsize::new(0));
    let r = axum::Router::new()
        .route("/{*r}", get(move |State((datos, veces)): State<(Arc<Vec<u8>>, Arc<AtomicUsize>)>, Ruta(r): Ruta<String>, h: HeaderMap| async move {
            if r.ends_with("falta") {
                return StatusCode::NOT_FOUND.into_response();
            }
            let n = veces.fetch_add(1, Ordering::Relaxed);
            let desde: usize = h.get("range").and_then(|v| v.to_str().ok()?.strip_prefix("bytes=")?.strip_suffix('-')?.parse().ok()).unwrap_or(0);
            let trozo = datos[desde..].to_vec();
            let sigue = futures_util::stream::iter(trozo.chunks(1000).map(<[u8]>::to_vec).collect::<Vec<_>>()).enumerate().map(move |(i, x)| if n < corta && i == 40 { Err(std::io::Error::other("corte")) } else { Ok(x) });
            let c = if desde > 0 { StatusCode::PARTIAL_CONTENT } else { StatusCode::OK };
            (c, axum::body::Body::from_stream(sigue)).into_response()
        }))
        .with_state((Arc::new(datos), veces.clone()));
    let l = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
    let dir = format!("http://{}", l.local_addr().unwrap());
    tokio::spawn(async move { axum::serve(l, r).await });
    (dir, veces)
}

#[tokio::test]
async fn baja_sigue_por_donde_iba_y_comprueba() {
    let datos: Vec<u8> = (0..100_000u32).map(|i| (i * 7 % 251) as u8).collect();
    let huella: String = Sha256::digest(&datos).iter().map(|b| format!("{b:02x}")).collect();
    let (dir, veces) = servidor(datos.clone(), 1).await;
    let d = std::env::temp_dir().join(format!("ragis-bajar-{}", crate::util::unico()));
    std::fs::create_dir_all(&d).unwrap();
    let final_ = d.join("model.safetensors");
    let a = |sha: &str, bytes: u64| Archivo { nombre: "model.safetensors".into(), bytes, sha256: sha.into() };
    let http = reqwest::Client::new();
    let bien = a(&huella, 100_000);
    // se corta: lo bajado se queda, y no se da por bueno
    let e = uno(&http, &dir_de(&dir), &bien, &final_, &|_| true).await.unwrap_err();
    assert!(e.contains("Se cortó") && !final_.exists() && parte(&final_).metadata().unwrap().len() <= 40_000, "{e}");
    // se para a medias, y sigue desde ahí
    assert_eq!(uno(&http, &dir_de(&dir), &bien, &final_, &|n| n < 60_000).await.unwrap_err(), PARADA);
    let llevaba = parte(&final_).metadata().unwrap().len();
    assert!((60_000..100_000).contains(&llevaba));
    uno(&http, &dir_de(&dir), &bien, &final_, &|n| n > llevaba).await.unwrap();
    assert!(std::fs::read(&final_).unwrap() == datos && !parte(&final_).exists() && veces.load(Ordering::Relaxed) == 3);
    // otro contenido, más de la cuenta, o no está
    std::fs::remove_file(&final_).unwrap();
    for (malo, que) in [(a(&"0".repeat(64), 100_000), "no es el archivo"), (a(&huella, 50_000), "no es el archivo"), (a("", 100_000), "no es el archivo")] {
        let e = uno(&http, &dir_de(&dir), &malo, &final_, &|_| true).await.unwrap_err();
        assert!(e.contains(que) && !final_.exists() && !parte(&final_).exists(), "{e}");
    }
    assert!(uno(&http, &format!("{dir}/falta"), &bien, &final_, &|_| true).await.unwrap_err().contains("404"));
    assert!(uno(&http, "http://127.0.0.1:9/x", &bien, &final_, &|_| true).await.unwrap_err().contains("conectar"));
}

fn dir_de(d: &str) -> String {
    format!("{d}/repo/resolve/1/model.safetensors")
}

#[test]
fn la_lista_y_lo_que_esta() {
    let v = modelos();
    // versión exacta, huella del archivo grande y licencia que permite usarlo
    for m in &v {
        assert!(m.version.len() == 40 && m.archivos.iter().all(|a| a.bytes < 10_000_000 || a.sha256.len() == 64) && ["MIT", "Apache-2.0"].contains(&m.licencia.as_str()), "{}", m.id);
    }
    let d = std::env::temp_dir().join(format!("ragis-puesto-{}", crate::util::unico()));
    let m = Modelo { archivos: vec![Archivo { nombre: "config.json".into(), bytes: 2, sha256: "".into() }], ..v[0].clone() };
    let s = d.join(&m.id);
    std::fs::create_dir_all(&s).unwrap();
    std::fs::write(s.join("config.json"), "{}").unwrap();
    assert!(!puesto(&d, &m) && llevaba(&d, &m) == 2);
    std::fs::write(s.join("listo"), &m.version).unwrap();
    assert!(puesto(&d, &m));
    std::fs::write(s.join("config.json"), "{").unwrap();
    assert!(!puesto(&d, &m) && elegido(&d, "").is_none());
    // al quitarlo se va lo suyo, y nada más
    std::fs::write(s.join("otro.txt"), "x").unwrap();
    quitar(&d, &m.id).unwrap();
    assert!(!s.join("listo").exists() && s.join("otro.txt").exists() && quitar(&d, "../x").is_err());
}
