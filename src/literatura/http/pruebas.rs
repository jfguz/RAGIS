use super::*;
use axum::{extract::State, http::StatusCode, response::IntoResponse, routing::get, Router};
use std::sync::atomic::{AtomicU32, Ordering};
use std::sync::Arc;

async fn servidor(r: Router) -> String {
    let l = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
    let dir = format!("http://{}", l.local_addr().unwrap());
    tokio::spawn(async move { axum::serve(l, r).await.unwrap() });
    dir
}

fn fuentes(ritmo: f64) -> Fuentes {
    Fuentes::nuevo(Urls::desde_entorno(), Cache::en_memoria(), ritmo).unwrap()
}

#[test]
fn tapa_claves_y_correos() {
    assert_eq!(url_segura("https://x.org/w?q=a&api_key=SECRETO123&mailto=yo@x.org#z"), "https://x.org/w?q=a&api_key=***&mailto=***#z");
    assert_eq!(url_segura("https://x.org/w?EMAIL=a@b.c&q=1"), "https://x.org/w?EMAIL=***&q=1");
    assert_eq!(url_segura("https://x.org/sin"), "https://x.org/sin");
    let e = ErrorFuente::Red(url_segura("error sending https://x?api_key=ZZ"));
    assert!(!e.mensaje("X").contains("ZZ"));
}

#[test]
fn codifica() {
    assert_eq!(codificar("10.1016/S0140-6736(97)11096-0", true), "10.1016/S0140-6736%2897%2911096-0");
    assert_eq!(codificar("a b&c", false), "a%20b%26c");
    assert_eq!(codificar("á/", false), "%C3%A1%2F");
}

#[tokio::test]
async fn reintenta_503_y_no_404() {
    let n = Arc::new(AtomicU32::new(0));
    let n2 = n.clone();
    let dir = servidor(
        Router::new()
            .route("/inestable", get(move |State(n): State<Arc<AtomicU32>>| async move { if n.fetch_add(1, Ordering::SeqCst) < 2 { StatusCode::SERVICE_UNAVAILABLE.into_response() } else { "{\"ok\":true}".into_response() } }))
            .route("/falta", get(|| async { StatusCode::NOT_FOUND }))
            .with_state(n2),
    )
    .await;
    let f = fuentes(0.0);
    let r = f.pedir(&Pet::nueva(Fuente::Crossref, format!("{dir}/inestable"))).await.unwrap();
    assert_eq!(r.json().unwrap()["ok"], true);
    assert_eq!(n.load(Ordering::SeqCst), 3, "dos fallos y un acierto");
    let e = f.pedir(&Pet::nueva(Fuente::Crossref, format!("{dir}/falta"))).await.err().unwrap();
    assert_eq!(e, ErrorFuente::NoEncontrado);
    assert_eq!(*f.contadores.lock().unwrap().get(&Fuente::Crossref).unwrap(), 4, "el 404 no se reintenta");
}

#[tokio::test]
async fn respeta_retry_after() {
    let n = Arc::new(AtomicU32::new(0));
    let n2 = n.clone();
    let dir = servidor(
        Router::new()
            .route("/p", get(move |State(n): State<Arc<AtomicU32>>| async move { if n.fetch_add(1, Ordering::SeqCst) == 0 { ([("retry-after", "1")], StatusCode::TOO_MANY_REQUESTS).into_response() } else { "{}".into_response() } }))
            .route("/largo", get(|| async { ([("retry-after", "60")], StatusCode::TOO_MANY_REQUESTS) }))
            .with_state(n2),
    )
    .await;
    let f = fuentes(0.0);
    let t = Instant::now();
    f.pedir(&Pet::nueva(Fuente::PubMed, format!("{dir}/p"))).await.unwrap();
    assert!(t.elapsed() >= Duration::from_millis(900), "esperó el Retry-After de 1 s: {:?}", t.elapsed());
    let e = f.pedir(&Pet::nueva(Fuente::PubMed, format!("{dir}/largo"))).await.err().unwrap();
    assert_eq!(e, ErrorFuente::Limitada { reintentar_en: Some(60) });
    assert_eq!(e.estado(), "limitada");
}

#[tokio::test]
async fn arxiv_no_insiste_ante_un_429() {
    let n = Arc::new(AtomicU32::new(0));
    let n2 = n.clone();
    let dir = servidor(Router::new().route("/p", get(move |State(n): State<Arc<AtomicU32>>| async move { n.fetch_add(1, Ordering::SeqCst); StatusCode::TOO_MANY_REQUESTS })).with_state(n2)).await;
    let f = fuentes(0.0);
    assert!(matches!(f.pedir(&Pet::nueva(Fuente::Arxiv, format!("{dir}/p"))).await, Err(ErrorFuente::Limitada { .. })));
    assert_eq!(n.load(Ordering::SeqCst), 1, "una sola petición");
}

#[tokio::test]
async fn una_base_limitada_se_deja_en_paz() {
    let n = Arc::new(AtomicU32::new(0));
    let n2 = n.clone();
    let dir = servidor(Router::new().route("/p", get(move |State(n): State<Arc<AtomicU32>>| async move { n.fetch_add(1, Ordering::SeqCst); StatusCode::TOO_MANY_REQUESTS })).with_state(n2)).await;
    let f = fuentes(0.0);
    let e = f.pedir(&Pet::nueva(Fuente::PubMed, format!("{dir}/p"))).await.err().unwrap();
    assert!(matches!(e, ErrorFuente::Limitada { .. }));
    let tras_reintentos = n.load(Ordering::SeqCst);
    assert_eq!(tras_reintentos, 3, "tres intentos y se rinde");
    // durante el enfriamiento no se hace ni una petición más, y el error dice cuánto falta
    let e2 = f.pedir(&Pet::nueva(Fuente::PubMed, format!("{dir}/p"))).await.err().unwrap();
    assert!(matches!(e2, ErrorFuente::Limitada { reintentar_en: Some(s) } if s > 0 && s <= 61), "{e2:?}");
    assert_eq!(n.load(Ordering::SeqCst), tras_reintentos);
    // otra base no se ve afectada
    assert!(f.pedir(&Pet::nueva(Fuente::Crossref, format!("{dir}/p"))).await.is_err());
    assert!(n.load(Ordering::SeqCst) > tras_reintentos);
}

#[tokio::test]
async fn separa_las_peticiones_y_agota_el_tiempo() {
    let dir = servidor(Router::new().route("/r", get(|| async { "{}" })).route("/lento", get(|| async { tokio::time::sleep(Duration::from_secs(3)).await; "{}" }))).await;
    let f = fuentes(1.0);
    let mut p = Pet::nueva(Fuente::Crossref, format!("{dir}/r"));
    p.intervalo_ms = 300;
    let t = Instant::now();
    for _ in 0..3 {
        f.pedir(&p).await.unwrap();
    }
    assert!(t.elapsed() >= Duration::from_millis(580), "3 peticiones con 300 ms entre ellas: {:?}", t.elapsed());
    let mut l = Pet::nueva(Fuente::Doaj, format!("{dir}/lento"));
    l.tiempo = Duration::from_millis(300);
    let e = f.pedir(&l).await.err().unwrap();
    assert!(matches!(e, ErrorFuente::Tiempo(_) | ErrorFuente::Red(_)), "{e:?}");
    assert_eq!(e.estado(), "error");
}

#[tokio::test]
async fn la_cache_ahorra_peticiones_y_caduca() {
    let n = Arc::new(AtomicU32::new(0));
    let n2 = n.clone();
    let dir = servidor(Router::new().route("/c", get(move |State(n): State<Arc<AtomicU32>>| async move { n.fetch_add(1, Ordering::SeqCst); "{\"v\":1}" })).with_state(n2)).await;
    let f = fuentes(0.0);
    let p = || Pet::nueva(Fuente::Crossref, format!("{dir}/c")).param("q", "x").secreto("mailto", "yo@x.org").vigencia(100);
    assert!(!f.pedir_con(&p(), 1000).await.unwrap().de_cache);
    assert!(f.pedir_con(&p(), 1050).await.unwrap().de_cache);
    assert!(!f.pedir_con(&p(), 1200).await.unwrap().de_cache, "caducada");
    assert_eq!(n.load(Ordering::SeqCst), 2);
    // el correo no forma parte de la clave: con otro correo se reutiliza
    let q = Pet::nueva(Fuente::Crossref, format!("{dir}/c")).param("q", "x").secreto("mailto", "otro@x.org").vigencia(100);
    assert!(f.pedir_con(&q, 1250).await.unwrap().de_cache);
}

#[tokio::test]
async fn lee_el_cupo_de_openalex() {
    let dir = servidor(Router::new().route("/c", get(|| async { ([("x-ratelimit-remaining-usd", "0.0979"), ("x-ratelimit-limit-usd", "0.1"), ("x-ratelimit-reset", "24007")], "{}") }))).await;
    let f = fuentes(0.0);
    f.pedir(&Pet::nueva(Fuente::OpenAlex, format!("{dir}/c"))).await.unwrap();
    let c = f.cupo_openalex.lock().unwrap().clone().unwrap();
    assert_eq!((c.restante_usd, c.limite_usd, c.reinicia_en_s), (Some(0.0979), Some(0.1), Some(24007)));
}
