//! Lo que `instalar.sh` le pide al programa: escribir la configuración sin pisar lo que no se nombra, copiar la base antes
//! de actualizar y decir qué piezas hay. Aquí no se pide ni se acepta ninguna clave: esas se ponen en Ajustes.
use crate::config::{self, Config};
use crate::ia::proveedores;
use crate::respaldo;
use std::path::{Path, PathBuf};

pub const AYUDA: &str = "Uso: rust-ragis configurar [opciones]   (sin opciones, enseña lo que hay)\n  \
    --puerto <n>              dónde escucha\n  --idioma es|en\n  \
    --copia-cada <horas>      copia automática; 0 = ninguna\n  --copia-en <carpeta>      repetir cada copia en otra carpeta; «» = no\n  \
    --ollama <dirección>      --modelo-chat <m>   --modelo-vectores <m>\n  \
    --responde ollama|lmstudio|local   --direccion <dirección>   --modelo <m>\n  --sin-internet si|no";

/// `--nombre valor --otro valor`: cada opción con su valor, y solo las que se conocen.
pub(crate) fn opciones(args: &[String], validas: &[&str]) -> Result<Vec<(String, String)>, String> {
    let mut v = vec![];
    let mut i = args.iter();
    while let Some(o) = i.next() {
        let n = o.strip_prefix("--").filter(|n| validas.contains(n)).ok_or_else(|| format!("Opción desconocida: {o}"))?;
        let x = i.next().ok_or_else(|| format!("Falta el valor de {o}"))?;
        if x.contains(char::is_control) {
            return Err(format!("El valor de {o} no puede llevar saltos de línea."));
        }
        v.push((n.to_string(), x.trim().to_string()));
    }
    Ok(v)
}

pub(crate) fn puerto(x: &str) -> Result<u16, String> {
    x.parse::<u16>().ok().filter(|p| *p > 0).ok_or_else(|| format!("El puerto es un número de 1 a 65535: «{x}»"))
}

pub(crate) fn si_no(x: &str) -> Result<bool, String> {
    match x {
        "si" | "sí" | "yes" => Ok(true),
        "no" => Ok(false),
        _ => Err(format!("Se responde si o no: «{x}»")),
    }
}

pub(crate) fn horas(x: &str) -> Result<u64, String> {
    x.parse::<u64>().ok().filter(|h| *h <= 720).ok_or_else(|| format!("Las horas entre copias son un número de 0 (ninguna) a 720: «{x}»"))
}

/// La carpeta de la segunda copia: vacía, o una que exista.
pub(crate) fn carpeta(x: &str) -> Result<String, String> {
    if x.is_empty() {
        return Ok(String::new());
    }
    let p = crate::util::ruta_escrita(x);
    if !p.is_absolute() || !p.is_dir() {
        return Err(format!("No encuentro la carpeta para la segunda copia: {x}"));
    }
    Ok(p.to_string_lossy().into_owned())
}

pub(crate) fn direccion(x: &str) -> Result<String, String> {
    let bien = reqwest::Url::parse(x).is_ok_and(|u| matches!(u.scheme(), "http" | "https") && u.host_str().is_some() && u.username().is_empty() && u.password().is_none());
    if !bien {
        return Err(format!("La dirección debe empezar por http:// o https://, sin usuario ni contraseña: «{x}»"));
    }
    Ok(x.trim_end_matches('/').to_string())
}

pub(crate) fn no_vacio(x: &str, que: &str) -> Result<String, String> {
    if x.is_empty() { Err(format!("Falta {que}.")) } else { Ok(x.into()) }
}

const CONOCIDAS: &[&str] = &["puerto", "idioma", "copia-cada", "copia-en", "ollama", "modelo-chat", "modelo-vectores", "responde", "direccion", "modelo", "sin-internet"];

fn aplicar(mut c: Config, args: &[String]) -> Result<Config, String> {
    let v = opciones(args, CONOCIDAS)?;
    // quién responde va primero: la dirección y el modelo son suyos
    if let Some((_, x)) = v.iter().find(|o| o.0 == "responde") {
        let p = proveedores::de(x).filter(|p| p.local).ok_or_else(|| format!("«{x}» no es un programa de este equipo: los servicios por internet se eligen en Ajustes → Modelos, con su clave."))?;
        c.ia_proveedor = p.id.into();
    }
    for (o, x) in &v {
        match o.as_str() {
            "puerto" => c.puerto = puerto(x)?,
            "idioma" if config::idioma_valido(x) => c.idioma = x.clone(),
            "idioma" => return Err("La interfaz está en español (es) y en inglés (en).".into()),
            "copia-cada" => c.respaldo_cada_horas = horas(x)?,
            "copia-en" => c.respaldo_carpeta = carpeta(x)?,
            "ollama" => c.ollama = direccion(x)?,
            "modelo-chat" => c.modelo_chat = no_vacio(x, "el modelo de respuestas")?,
            "modelo-vectores" => c.modelo_vectores = no_vacio(x, "el modelo de vectores")?,
            "sin-internet" => c.modo_sin_red = si_no(x)?,
            "direccion" | "modelo" if c.ia_proveedor == "ollama" => return Err(format!("--{o} es para otro programa: con Ollama se usan --ollama y --modelo-chat.")),
            "direccion" => _ = c.ia_direcciones.insert(c.ia_proveedor.clone(), direccion(x)?),
            "modelo" => _ = c.ia_modelos.insert(c.ia_proveedor.clone(), x.clone()),
            _ => {}
        }
    }
    if c.ia_proveedor == "local" && c.ia_direcciones.get("local").is_none_or(|d| d.is_empty()) {
        return Err("Falta la dirección del programa que responde (--direccion).".into());
    }
    Ok(c)
}

/// Las líneas «clave=valor» que lee el instalador. Ninguna es una clave de acceso.
fn ver(c: &Config) -> String {
    let (d, m) = c.destino();
    format!(
        "puerto={}\nidioma={}\ncopia_cada={}\ncopia_en={}\nollama={}\nmodelo_chat={}\nmodelo_vectores={}\nresponde={}\ndireccion={}\nmodelo={m}\nsin_internet={}\n",
        c.puerto, c.idioma, c.respaldo_cada_horas, c.respaldo_carpeta, c.ollama, c.modelo_chat, c.modelo_vectores, d.id, d.url, if c.modo_sin_red { "si" } else { "no" }
    )
}

/// `rust-ragis configurar …`: cambia lo que se nombra y conserva lo demás. Va con el servicio parado: en marcha, él guarda lo suyo.
pub fn configurar(datos: &Path, args: &[String]) -> Result<String, String> {
    let c = config::leer_o_nada(datos)?;
    if args.is_empty() {
        return Ok(ver(&c));
    }
    let nueva = aplicar(c, args)?;
    std::fs::create_dir_all(datos).map_err(|e| format!("No se pudo crear {}: {e}", datos.display()))?;
    crate::util::solo_dueno(datos, 0o700);
    config::guardar(datos, &nueva).map_err(|e| format!("No se pudo guardar la configuración: {e}"))?;
    Ok(ver(&nueva))
}

/// La base tal como está, sin abrirla como lo haría esta versión (que la cambiaría): (base, copia).
pub(crate) fn copiar_biblioteca(datos: &Path) -> Result<Option<(PathBuf, PathBuf)>, String> {
    let base = datos.join("ragis.sqlite");
    if !base.is_file() {
        return Ok(None);
    }
    let cfg = config::leer_o_nada(datos).unwrap_or_default();
    let c = respaldo::crear(datos, &base, cfg.respaldo_retener)?;
    let copia = respaldo::carpeta(datos).join(&c.nombre);
    crate::util::solo_dueno(&copia, 0o600);
    // el otro disco puede no estar conectado: se dice, y la copia de aquí vale igual
    let segunda = cfg.respaldo_carpeta.trim();
    if let Some(Err(e)) = (!segunda.is_empty()).then(|| respaldo::repetir_en(datos, &c.nombre, Path::new(segunda), cfg.respaldo_retener)) {
        eprintln!("{e}");
    }
    Ok(Some((base, copia)))
}

/// `rust-ragis copiar`: una línea por base, con la copia detrás de un tabulador.
pub fn copiar(datos: &Path) -> Result<String, String> {
    Ok(copiar_biblioteca(datos)?.map(|(b, c)| format!("{}\t{}\n", b.display(), c.display())).unwrap_or_default())
}

/// `rust-ragis componentes`: lo que de verdad se puede cargar, no solo si el archivo está.
pub fn componentes() -> String {
    let ocr = crate::extraer::motor_ocr().map(|m| m.nombre().to_string()).unwrap_or("no".into());
    format!("version={}\npdfium={}\nocr={ocr}\n", crate::VERSION, if crate::pdf::disponible() { "si" } else { "no" })
}

/// Enseña el resultado y da el código de salida.
pub fn decir(r: Result<String, String>) -> i32 {
    match r {
        Ok(t) => {
            print!("{t}");
            0
        }
        Err(e) => {
            eprintln!("{e}");
            1
        }
    }
}

#[cfg(test)]
mod pruebas {
    use super::*;

    fn args(t: &[&str]) -> Vec<String> {
        t.iter().map(|x| x.to_string()).collect()
    }

    fn carpeta_nueva(n: &str) -> PathBuf {
        let d = std::env::temp_dir().join(format!("rr-inst-{n}-{}", crate::util::unico()));
        std::fs::create_dir_all(&d).unwrap();
        d
    }

    #[test]
    fn cambia_lo_nombrado_y_conserva_lo_demas() {
        let d = carpeta_nueva("conf").join("datos con ñ");
        // ver no crea nada
        assert!(configurar(&d, &[]).unwrap().contains("puerto=19991\n") && !d.exists());
        config::guardar({ std::fs::create_dir_all(&d).unwrap(); &d }, &Config { openalex_clave: "secreta".into(), respaldo_retener: 3, ..Default::default() }).unwrap();
        let otra = d.join("otro disco");
        std::fs::create_dir_all(&otra).unwrap();
        let t = configurar(&d, &args(&["--puerto", "19963", "--copia-cada", "6", "--copia-en", otra.to_str().unwrap(), "--sin-internet", "si", "--idioma", "en", "--ollama", "http://127.0.0.1:9/"])).unwrap();
        assert!(t.contains("puerto=19963\n") && t.contains("sin_internet=si\n") && !t.contains("secreta"), "{t}");
        let c = config::leer(&d).unwrap();
        assert_eq!((c.puerto, c.respaldo_cada_horas, c.idioma.as_str(), c.ollama.as_str(), c.modo_sin_red), (19963, 6, "en", "http://127.0.0.1:9", true));
        assert_eq!((c.openalex_clave.as_str(), c.respaldo_retener, c.respaldo_carpeta), ("secreta", 3, otra.to_string_lossy().into_owned()));
        // lo que no vale no cambia nada
        for mal in [&["--puerto", "0"][..], &["--puerto", "70000"], &["--copia-cada", "-1"], &["--copia-en", "/no/existe"], &["--ollama", "ftp://x"], &["--ollama", "http://ana:clave@x"], &["--clave", "x"], &["--puerto"], &["--sin-internet", "quizás"], &["--responde", "openai"], &["--responde", "local"], &["--modelo", "x"]] {
            assert!(configurar(&d, &args(mal)).is_err(), "{mal:?}");
        }
        assert_eq!(config::leer(&d).unwrap().puerto, 19963);
        #[cfg(unix)]
        {
            use std::os::unix::fs::PermissionsExt;
            let modo = |p: &Path| std::fs::metadata(p).unwrap().permissions().mode() & 0o777;
            assert_eq!((modo(&d), modo(&d.join("config.json"))), (0o700, 0o600));
        }
        std::fs::write(d.join("config.json"), "{ esto no es JSON").unwrap();
        assert!(configurar(&d, &args(&["--puerto", "19964"])).is_err());
        assert_eq!(std::fs::read_to_string(d.join("config.json")).unwrap(), "{ esto no es JSON");
    }

    #[test]
    fn otro_programa_de_este_equipo() {
        let c = aplicar(Config::default(), &args(&["--direccion", "http://127.0.0.1:8080/v1/", "--modelo", "mi-modelo", "--responde", "local"])).unwrap();
        let (d, m) = c.destino();
        assert_eq!((d.id.as_str(), d.url.as_str(), m.as_str(), d.externo), ("local", "http://127.0.0.1:8080/v1", "mi-modelo", false));
        // en otro equipo de la red, RAGIS lo trata como de fuera y pide permiso antes de enviarle nada
        assert!(aplicar(Config::default(), &args(&["--responde", "local", "--direccion", "http://192.168.1.20:8080/v1"])).unwrap().destino().0.externo);
        assert_eq!(aplicar(c, &args(&["--responde", "ollama"])).unwrap().destino().0.id, "ollama");
    }

    #[test]
    fn copia_sin_tocar_el_esquema() {
        let d = carpeta_nueva("copia");
        assert_eq!(copiar(&d).unwrap(), "");
        let base = d.join("ragis.sqlite");
        crate::db::preparar(&base).unwrap();
        crate::db::abrir(&base).unwrap().execute_batch("PRAGMA main.user_version=3; INSERT INTO documentos(titulo,creado,modificado) VALUES ('x',0,0)").unwrap();
        let otro = carpeta_nueva("copia-otro-disco");
        configurar(&d, &args(&["--copia-en", otro.to_str().unwrap()])).unwrap();
        let t = copiar(&d).unwrap();
        let (b, c) = t.trim_end().split_once('\t').unwrap();
        assert!(otro.join(Path::new(c).file_name().unwrap()).is_file(), "se repite en la segunda carpeta");
        std::fs::remove_dir_all(&otro).unwrap();
        assert!(copiar(&d).unwrap().contains('\t'), "sin el otro disco, la copia de aquí se hace igual");
        assert_eq!(Path::new(b), base);
        for f in [b, c] {
            let con = rusqlite::Connection::open(f).unwrap();
            assert_eq!(con.query_row("PRAGMA user_version", [], |r| r.get::<_, i64>(0)).unwrap(), 3, "copiar no actualiza la base");
            assert_eq!(con.query_row("SELECT count(*) FROM documentos", [], |r| r.get::<_, i64>(0)).unwrap(), 1);
        }
    }
}
