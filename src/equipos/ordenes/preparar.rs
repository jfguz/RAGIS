//! Lo que `instalar.sh` le pide al servidor de equipos: escribir `servidor.json` comprobado, y copiar las bases antes de actualizar.
use super::super::{carpeta_de, tls, Ajustes, Equipos};
use crate::ordenes::instalacion::{self as comun, opciones};
use crate::util::solo_dueno;
use std::path::{Path, PathBuf};

pub const AYUDA: &str = "Uso: rust-ragis equipos configurar [opciones]   (sin opciones, enseña lo que hay)\n  \
    --puerto <n>   --escucha <dirección IP>   --proxy <IP del proxy>|no\n  \
    --nombre <con qué nombres se entra, separados por comas>|no\n  --certificado <PEM>|no   --llave <PEM>|no\n  \
    --ollama <dirección>   --modelo-chat <m>   --modelo-vectores <m>\n  \
    --copia-cada <horas>   --copia-en <carpeta>|no   --sin-internet si|no   --idioma es|en      (para los proyectos nuevos)";

const CONOCIDAS: &[&str] = &["puerto", "escucha", "proxy", "nombre", "certificado", "llave", "ollama", "modelo-chat", "modelo-vectores", "copia-cada", "copia-en", "sin-internet", "idioma"];

fn leer(ruta: &Path) -> Result<Ajustes, String> {
    match std::fs::read_to_string(ruta) {
        Ok(t) => serde_json::from_str(&t).map_err(|e| format!("{} no se entiende: {e}. No se ha cambiado nada.", ruta.display())),
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => Ok(Ajustes::default()),
        Err(e) => Err(format!("No se pudo leer {}: {e}", ruta.display())),
    }
}

/// Un nombre de equipo o una dirección IP, sin protocolo, puerto ni ruta. Con IPv6, entre corchetes, como lo manda el navegador.
fn nombre_valido(x: &str) -> Result<String, String> {
    if x.trim_matches(['[', ']']).parse::<std::net::Ipv6Addr>().is_ok() {
        return Ok(format!("[{}]", x.trim_matches(['[', ']'])));
    }
    let parte = |p: &str| !p.is_empty() && p.len() <= 63 && p.chars().all(|c| c.is_ascii_alphanumeric() || c == '-') && !p.starts_with('-') && !p.ends_with('-');
    if x.len() <= 253 && x.split('.').all(parte) { Ok(x.to_lowercase()) } else { Err(format!("«{x}» no es un nombre de equipo ni una dirección. Va sin https:// y sin puerto: ragis.universidad.edu")) }
}

fn archivo(x: &str) -> Result<String, String> {
    let p = crate::util::ruta_escrita(x);
    p.canonicalize().ok().filter(|p| p.is_file()).map(|p| p.to_string_lossy().into_owned()).ok_or_else(|| format!("No encuentro el archivo {x}"))
}

fn aplicar(mut a: Ajustes, args: &[String]) -> Result<Ajustes, String> {
    for (o, x) in &opciones(args, CONOCIDAS)? {
        let ninguno = x.is_empty() || x == "no";
        match o.as_str() {
            "puerto" => a.puerto = comun::puerto(x)?,
            "escucha" => a.escucha = x.clone(),
            "proxy" => a.proxy = if ninguno { String::new() } else { x.clone() },
            "nombre" => a.nombres = if ninguno { vec![] } else { x.split(',').map(|n| nombre_valido(n.trim())).collect::<Result<_, _>>()? },
            "certificado" => a.certificado = if ninguno { String::new() } else { archivo(x)? },
            "llave" => a.llave = if ninguno { String::new() } else { archivo(x)? },
            "ollama" => a.ollama = comun::direccion(x)?,
            "modelo-chat" => a.modelo_chat = comun::no_vacio(x, "el modelo de respuestas")?,
            "modelo-vectores" => a.modelo_vectores = comun::no_vacio(x, "el modelo de vectores")?,
            "copia-cada" => a.respaldo_cada_horas = comun::horas(x)?,
            "copia-en" => a.respaldo_carpeta = if ninguno { String::new() } else { comun::carpeta(x)? },
            "sin-internet" => a.modo_sin_red = comun::si_no(x)?,
            "idioma" if crate::config::idioma_valido(x) => a.idioma = x.clone(),
            _ => return Err("La interfaz está en español (es) y en inglés (en).".into()),
        }
    }
    if a.certificado.is_empty() != a.llave.is_empty() {
        return Err("El certificado y la llave van juntos: indica los dos archivos.".into());
    }
    // lo mismo que se comprueba al arrancar, pero antes de guardar: fuera de este equipo, nunca sin cifrar
    a.direccion()?;
    if a.con_tls() {
        tls::configurar(Path::new(&a.certificado), Path::new(&a.llave))?;
    }
    Ok(a)
}

/// La dirección y las carpetas las decide quien administra: si cambian, también en los proyectos que seguían las de antes.
fn poner_en_los_proyectos(raiz: &Path, antes: &Ajustes, ahora: &Ajustes) -> Result<(), String> {
    for (id, datos) in proyectos(raiz) {
        let Some(mut c) = crate::config::leer_si_hay(&datos) else { continue };
        let vieja = antes.segunda_copia(&format!("proyecto-{id}"));
        let (sigue_ollama, sigue_copia) = (c.ollama == antes.ollama, c.respaldo_carpeta == vieja);
        if sigue_ollama {
            c.ollama = ahora.ollama.clone();
        }
        if sigue_copia {
            c.respaldo_carpeta = ahora.crear_segunda_copia(&format!("proyecto-{id}"));
        }
        crate::config::guardar(&datos, &c).map_err(|e| format!("No se pudo cambiar el proyecto {id}: {e}"))?;
    }
    Ok(())
}

fn proyectos(raiz: &Path) -> Vec<(i64, PathBuf)> {
    let mut v: Vec<(i64, PathBuf)> = std::fs::read_dir(carpeta_de(raiz).join("proyectos")).into_iter().flatten().flatten().filter_map(|f| Some((f.file_name().to_str()?.parse().ok()?, f.path().join("datos")))).collect();
    v.sort();
    v
}

/// Quién administra y si alguna de esas personas tiene ya su contraseña: sin ella no podría entrar nadie.
fn quien_administra(raiz: &Path) -> Result<(i64, String), String> {
    if !carpeta_de(raiz).join("equipos.sqlite").is_file() {
        return Ok((0, String::new()));
    }
    let e = Equipos::abrir(raiz)?;
    let con = e.conexion().map_err(|x| x.to_string())?;
    let r = con.query_row(
        "SELECT count(*), coalesce((SELECT correo FROM personas WHERE admin=1 AND activa=1 AND NOT EXISTS(SELECT 1 FROM personas WHERE admin=1 AND activa=1 AND hash<>'') ORDER BY id LIMIT 1), '') FROM personas WHERE admin=1 AND activa=1",
        [],
        |r| Ok((r.get(0)?, r.get(1)?)),
    );
    r.map_err(|x| x.to_string())
}

fn ver(raiz: &Path, a: &Ajustes) -> Result<String, String> {
    let (admin, pendiente) = quien_administra(raiz)?;
    Ok(format!(
        "puerto={}\nescucha={}\nnombre={}\nproxy={}\ncertificado={}\nllave={}\nollama={}\nmodelo_chat={}\nmodelo_vectores={}\ncopia_cada={}\ncopia_en={}\nsin_internet={}\nidioma={}\nadministran={admin}\nsin_contrasena={pendiente}\nproyectos={}\n",
        a.puerto, a.escucha, a.nombres.join(","), a.proxy, a.certificado, a.llave, a.ollama, a.modelo_chat, a.modelo_vectores, a.respaldo_cada_horas, a.respaldo_carpeta, if a.modo_sin_red { "si" } else { "no" }, a.idioma, proyectos(raiz).len()
    ))
}

/// `rust-ragis equipos configurar …`. Va con el servidor parado y antes de `activar`, para que la dirección ya salga bien.
pub fn configurar(raiz: &Path, args: &[String]) -> Result<String, String> {
    let c = carpeta_de(raiz);
    let ruta = c.join("servidor.json");
    let antes = leer(&ruta)?;
    if args.is_empty() {
        return ver(raiz, &antes);
    }
    let ahora = aplicar(antes.clone(), args)?;
    std::fs::create_dir_all(&c).map_err(|e| format!("No se pudo crear {}: {e}", c.display()))?;
    solo_dueno(&c, 0o700);
    crate::config::escribir_atomico(&ruta, serde_json::to_string_pretty(&ahora).unwrap_or_default().as_bytes()).map_err(|e| format!("No se pudo guardar {}: {e}", ruta.display()))?;
    solo_dueno(&ruta, 0o600);
    poner_en_los_proyectos(raiz, &antes, &ahora)?;
    ver(raiz, &ahora)
}

/// `rust-ragis equipos copiar`: la base de personas y la de cada proyecto, cada una con su copia detrás de un tabulador.
pub fn copiar(raiz: &Path) -> Result<String, String> {
    let e = Equipos::abrir(raiz)?;
    let personas = e.respaldar()?;
    if let Err(x) = repetir(&e, &personas) {
        eprintln!("{x}");
    }
    let mut v = vec![(e.carpeta.join("equipos.sqlite"), personas)];
    for (id, datos) in proyectos(raiz) {
        v.extend(comun::copiar_biblioteca(&datos).map_err(|x| format!("Proyecto {id}: {x}"))?);
    }
    Ok(v.iter().map(|(b, c)| format!("{}\t{}\n", b.display(), c.display())).collect())
}

/// Lo que se dice en la terminal, con la misma traducción que la pantalla. Sin traducción, como está.
pub fn en_su_idioma(e: &Equipos, texto: &str) -> String {
    if e.ajustes.idioma != "en" {
        return texto.into();
    }
    let textos: std::collections::HashMap<String, String> = crate::web::ARCHIVOS.iter().find(|a| a.0 == "/idiomas/en.json").and_then(|a| serde_json::from_str(a.1).ok()).unwrap_or_default();
    let numero: String = texto.chars().skip_while(|c| !c.is_ascii_digit()).take_while(char::is_ascii_digit).collect();
    let carpeta = e.carpeta.display().to_string();
    // las frases con un dato dentro están escritas con su hueco
    for (dato, hueco) in [("", ""), (carpeta.as_str(), "{x}"), (numero.as_str(), "{n}")] {
        if let (true, Some(t)) = (dato.is_empty() == hueco.is_empty(), textos.get(&texto.replacen(dato, hueco, 1))) {
            return t.replacen(hueco, dato, 1);
        }
    }
    texto.into()
}

/// Repite la copia de la base de personas en la segunda carpeta, si la hay, y guarda las 14 últimas.
pub fn repetir(e: &Equipos, copia: &Path) -> Result<(), String> {
    let destino = e.ajustes.crear_segunda_copia("personas");
    if destino.is_empty() {
        return Ok(());
    }
    let (destino, error) = (PathBuf::from(destino), |x: std::io::Error| format!("Segunda copia de la base de personas: {x}"));
    let final_ = destino.join(copia.file_name().unwrap_or_default());
    std::fs::copy(copia, &final_).map_err(error)?;
    solo_dueno(&final_, 0o600);
    let mut v: Vec<PathBuf> = std::fs::read_dir(&destino).map_err(error)?.flatten().map(|x| x.path()).filter(|p| p.file_name().is_some_and(|n| n.to_string_lossy().starts_with("equipos-"))).collect();
    v.sort();
    for p in v.iter().rev().skip(14) {
        let _ = std::fs::remove_file(p);
    }
    Ok(())
}

#[cfg(test)]
mod pruebas {
    use super::*;

    fn args(t: &[&str]) -> Vec<String> {
        t.iter().map(|x| x.to_string()).collect()
    }

    fn raiz() -> PathBuf {
        let d = std::env::temp_dir().join(format!("rr-eq-inst-{}", crate::util::unico()));
        std::fs::create_dir_all(&d).unwrap();
        d
    }

    #[test]
    fn se_configura_antes_de_activar_y_se_conserva() {
        let r = raiz();
        assert!(configurar(&r, &[]).unwrap().contains("administran=0\n") && !carpeta_de(&r).exists(), "ver no crea nada");
        let copias = r.join("copias aparte");
        std::fs::create_dir_all(&copias).unwrap();
        configurar(&r, &args(&["--puerto", "19962", "--nombre", "RAGIS.Ejemplo.org, 10.0.0.5", "--proxy", "127.0.0.1", "--copia-en", copias.to_str().unwrap(), "--sin-internet", "si", "--idioma", "en"])).unwrap();
        super::super::activar(&r, "ana@ejemplo.org", "Ana").unwrap();
        let t = configurar(&r, &args(&["--copia-cada", "12"])).unwrap();
        for x in ["puerto=19962\n", "nombre=ragis.ejemplo.org,10.0.0.5\n", "proxy=127.0.0.1\n", "administran=1\n", "sin_contrasena=ana@ejemplo.org\n", "copia_cada=12\n", "sin_internet=si\n"] {
            assert!(t.contains(x), "{x} · {t}");
        }
        // un proyecto nuevo empieza con lo elegido, y su segunda copia va a su propia carpeta
        let e = Equipos::abrir(&r).unwrap();
        let id = crate::equipos::crear_proyecto(&e.conexion().unwrap(), "Uno").unwrap();
        let rt = tokio::runtime::Runtime::new().unwrap();
        rt.block_on(async { e.abrir_proyecto(id) }).unwrap();
        let c = crate::config::leer(&e.raiz_de(id).join("datos")).unwrap();
        assert_eq!((c.respaldo_cada_horas, c.modo_sin_red, c.idioma.as_str()), (12, true, "en"));
        // y la terminal habla ese idioma, también con un número o una ruta dentro
        for (n, _, d) in super::super::comprobar(&e) {
            assert!(en_su_idioma(&e, n) != n && en_su_idioma(&e, &d) != d, "sin traducir: {n}: {d}");
        }
        assert_eq!(en_su_idioma(&e, "2 anotaciones, sin cambios."), "2 entries, unchanged.");
        let otras = format!("Otras cuentas de este equipo pueden leer {}. Ciérralo con: chmod 700", e.carpeta.display());
        assert!(en_su_idioma(&e, &otras).starts_with(&format!("Other accounts on this computer can read {}", e.carpeta.display())));
        assert!(c.respaldo_carpeta.ends_with(&format!("proyecto-{id}")) && Path::new(&c.respaldo_carpeta).is_dir());
        // las dos bases se copian y la de personas se repite fuera
        let t = copiar(&r).unwrap();
        assert_eq!(t.lines().count(), 2, "{t}");
        assert!(t.lines().all(|l| l.split_once('\t').is_some_and(|(a, b)| Path::new(a).is_file() && Path::new(b).is_file())));
        repetir(&e, &e.respaldar().unwrap()).unwrap();
        // la copia lleva la hora en el nombre: son dos si entre una y otra cambió el segundo
        assert!((1..=2).contains(&std::fs::read_dir(copias.join("personas")).unwrap().count()));
        // al cambiar la carpeta, el proyecto que seguía la del servidor también cambia
        configurar(&r, &args(&["--copia-en", "no", "--ollama", "http://127.0.0.1:9"])).unwrap();
        let c = crate::config::leer(&e.raiz_de(id).join("datos")).unwrap();
        assert_eq!((c.respaldo_carpeta.as_str(), c.ollama.as_str()), ("", "http://127.0.0.1:9"));
    }

    #[test]
    fn nunca_fuera_sin_cifrar_ni_con_datos_que_no_valen() {
        let r = raiz();
        let suelto = r.join("no-es-un-certificado.pem");
        std::fs::write(&suelto, "hola").unwrap();
        let s = suelto.to_str().unwrap();
        for mal in [&["--escucha", "0.0.0.0"][..], &["--escucha", "192.168.1.4"], &["--escucha", "casa"], &["--nombre", "https://x.org"], &["--nombre", "x.org:443"], &["--nombre", "a b"], &["--nombre", "-x.org"], &["--proxy", "caddy"], &["--certificado", s], &["--certificado", s, "--llave", s], &["--certificado", "/no/existe", "--llave", s], &["--idioma", "fr"], &["--clave", "x"]] {
            assert!(configurar(&r, &args(mal)).is_err(), "{mal:?}");
        }
        assert!(!carpeta_de(&r).exists(), "lo que no vale no deja nada");
        assert_eq!(nombre_valido("::1").unwrap(), "[::1]");
    }
}
