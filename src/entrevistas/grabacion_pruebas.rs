use super::*;
use crate::entrevistas::audio::pruebas::wav;
use crate::entrevistas::subtitulos::Frase;

fn app() -> Arc<App> {
    App::nueva(std::env::temp_dir().join(format!("ragis-grabacion-{}", crate::util::unico()))).unwrap()
}

fn con_audio(app: &App) -> Provisional {
    let p = Provisional::nuevo(&app.datos, "wav").unwrap();
    std::fs::write(&p.ruta, wav(16000, 1, &(0..32_000).map(|i| (i as f32 * 0.2).sin() * 0.3).collect::<Vec<_>>())).unwrap();
    p
}

fn modelo() -> Modelo {
    Modelo { id: "prueba".into(), nombre: "Whisper de prueba".into(), para: "".into(), licencia: "MIT".into(), repo: "".into(), version: "1".into(), archivos: vec![] }
}

fn hay(app: &App) -> usize {
    std::fs::read_dir(carpeta(&app.datos)).map(|d| d.count()).unwrap_or(0)
}

#[tokio::test]
async fn el_audio_va_con_su_entrevista_y_se_borra_con_ella() {
    let app = app();
    let mut c = app.conexion().unwrap();
    // lo que nadie se queda, se borra
    drop(con_audio(&app));
    assert_eq!(hay(&app), 0);
    let h = Hecho { frases: vec![Frase { inicio: 0, fin: 900, quien: "".into(), texto: "Hola, buenas tardes.".into() }, Frase { inicio: 8000, fin: 9000, quien: "".into(), texto: "Pase, pase.".into() }], dudas: vec![(0, 2000)], ..Default::default() };
    let e = Encargo { titulo: "P7".into(), etiquetas: "".into(), idioma: "es".into(), modelo: modelo() };
    let id = guardar(&mut c, con_audio(&app), &e, h, 2000).unwrap();
    let g = de(&c, id).unwrap().unwrap();
    assert!(g.por_revisar() && g.dudas == [(0, 2000)] && g.tipo == "audio/wav" && !g.archivo.contains("P7"));
    let r = ruta(&app.datos, &g.archivo).unwrap();
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        assert_eq!((std::fs::metadata(&r).unwrap().permissions().mode() & 0o777, std::fs::metadata(carpeta(&app.datos)).unwrap().permissions().mode() & 0o777), (0o600, 0o700));
    }
    assert_eq!(por_revisar(&c).unwrap(), [id]);
    revisada(&c, id, true, "Ana").unwrap();
    assert!(por_revisar(&c).unwrap().is_empty() && de(&c, id).unwrap().unwrap().quien == "Ana");
    // otra grabación en su lugar: la de antes no se queda
    unir(&app, id, con_audio(&app)).await.unwrap();
    let otra = de(&c, id).unwrap().unwrap();
    assert!(otra.archivo != g.archivo && !r.exists() && hay(&app) == 1 && otra.revisada.is_some() && otra.duracion == 2000);
    // se puede quedar solo el texto, y sigue sabiéndose con qué se hizo
    quitar(&c, &app.datos, id).unwrap();
    assert!(hay(&app) == 0 && de(&c, id).unwrap().unwrap().modelo == "Whisper de prueba" && quitar(&c, &app.datos, id).is_err());
    // una base traída de fuera no lee ni borra lo que no es suyo
    for malo in ["../ragis.sqlite", "/etc/hosts", "..", "", "a/b.wav"] {
        assert_eq!(ruta(&app.datos, malo), None, "{malo}");
    }
    // lo que quedó a medias al cerrarse
    std::fs::write(carpeta(&app.datos).join("parte-x.wav"), "x").unwrap();
    std::fs::write(carpeta(&app.datos).join("suyo.wav"), "x").unwrap();
    limpiar(&app.datos);
    assert_eq!(hay(&app), 1);
    // un artículo no tiene grabación
    c.execute("INSERT INTO documentos(id,titulo,creado,modificado) VALUES (900,'Un artículo',0,0)", []).unwrap();
    assert!(unir(&app, 900, con_audio(&app)).await.is_err() && hay(&app) == 1);
}

#[tokio::test]
async fn si_falla_o_se_para_no_queda_nada() {
    let app = app();
    let e = || Encargo { titulo: "P1".into(), etiquetas: "".into(), idioma: "es".into(), modelo: modelo() };
    // el modelo no está
    let t = app.tareas.nueva(TAREA);
    pasar(app.clone(), t.clone(), con_audio(&app), e()).await;
    assert_eq!((t.json()["estado"].as_str(), hay(&app)), (Some("error"), 0), "{}", t.json());
    // la persona lo para
    let t = app.tareas.nueva(TAREA);
    app.tareas.cancelar(t.id);
    pasar(app.clone(), t.clone(), con_audio(&app), e()).await;
    assert_eq!((t.json()["estado"].as_str(), hay(&app)), (Some("cancelada"), 0), "{}", t.json());
    let n: i64 = app.conexion().unwrap().query_row("SELECT count(*) FROM documentos", [], |r| r.get(0)).unwrap();
    assert_eq!(n, 0);
}

#[cfg(target_os = "macos")]
#[tokio::test]
async fn de_la_grabacion_a_la_entrevista_con_un_modelo_de_mentira() {
    let app = app();
    crate::entrevistas::voz::motor::pruebas::de_mentira(&bajar::carpeta(&app.datos).join("prueba"));
    let t = app.tareas.nueva(TAREA);
    pasar(app.clone(), t.clone(), con_audio(&app), Encargo { titulo: "P1".into(), etiquetas: "".into(), idioma: "".into(), modelo: modelo() }).await;
    let j = t.json();
    // los pesos son al azar: a veces no dice ninguna palabra, y entonces no se guarda nada
    if j["estado"] == "error" {
        assert_eq!((j["mensaje"].as_str(), hay(&app)), (Some("No se entendió ninguna palabra en esa grabación."), 0));
        return;
    }
    assert_eq!((j["estado"].as_str(), hay(&app)), (Some("terminada"), 1), "{j}");
    let c = app.conexion().unwrap();
    let id = j["resultado"]["id"].as_i64().unwrap();
    assert!(!tiempos::frases(&c, id).unwrap().is_empty() && de(&c, id).unwrap().unwrap().por_revisar());
    let (tarea, modelo): (String, String) = c.query_row("SELECT tarea, modelo FROM usos_ia", [], |r| Ok((r.get(0)?, r.get(1)?))).unwrap();
    assert_eq!((tarea.as_str(), modelo.as_str()), (TAREA, "Whisper de prueba"));
}
