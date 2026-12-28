//! El instalador, de principio a fin, en una carpeta temporal y con el programa de verdad. Los servicios del equipo no se tocan
//! nunca: `launchctl` y `systemctl` son de mentira y apuntan lo que se les pide.
#![cfg(unix)]
use std::os::unix::fs::PermissionsExt;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};

struct Ensayo {
    dir: PathBuf,
}

struct Salida {
    codigo: i32,
    texto: String,
}

fn escribir(p: &Path, t: &str, modo: u32) {
    std::fs::create_dir_all(p.parent().unwrap()).unwrap();
    std::fs::write(p, t).unwrap();
    std::fs::set_permissions(p, std::fs::Permissions::from_mode(modo)).unwrap();
}

fn puerto_libre() -> u16 {
    std::net::TcpListener::bind("127.0.0.1:0").unwrap().local_addr().unwrap().port()
}

fn codigo_fuente(ruta: &str) -> String {
    std::fs::read_to_string(Path::new(env!("CARGO_MANIFEST_DIR")).join(ruta)).unwrap()
}

const GUIONES: [&str; 8] = ["instalar.sh", "desinstalar.sh", "iniciar.sh", "scripts/servicio.sh", "scripts/escritos.sh", "scripts/instalador.sh", "scripts/cambios.sh", "scripts/pdfium.sh"];

impl Ensayo {
    /// Un paquete descomprimido, con el programa recién compilado.
    fn nuevo(nombre: &str) -> Ensayo {
        let dir = std::env::temp_dir().join(format!("rr-instalador-{nombre}-{}", rust_ragis::util::unico()));
        let e = Ensayo { dir };
        for g in GUIONES {
            escribir(&e.dir.join("paquete").join(g), &codigo_fuente(g), 0o755);
        }
        std::fs::create_dir_all(e.dir.join("paquete/bin")).unwrap();
        std::fs::create_dir_all(e.dir.join("paquete/docs")).unwrap();
        std::fs::write(e.dir.join("paquete/docs/GUIA.md"), "guía").unwrap();
        std::fs::copy(env!("CARGO_BIN_EXE_rust-ragis"), e.dir.join("paquete/bin/rust-ragis")).unwrap();
        let apunta = format!("#!/bin/sh\necho \"$0 $*\" >> '{}'\n", e.dir.join("llamadas").display());
        for x in ["launchctl", "systemctl", "journalctl", "sudo"] {
            escribir(&e.dir.join("falsos").join(x), &format!("{apunta}exit 1\n"), 0o755);
        }
        std::fs::create_dir_all(e.dir.join("casa")).unwrap();
        e
    }

    fn casa(&self) -> PathBuf {
        self.dir.join("casa")
    }

    fn corre(&self, guion: &str, args: &[&str], entrada: &str) -> Salida {
        use std::io::Write;
        let mut h = Command::new("sh")
            .arg(guion)
            .args(args)
            .env_clear()
            .env("HOME", self.casa())
            .env("PATH", format!("{}:/usr/bin:/bin:/usr/sbin:/sbin", self.dir.join("falsos").display()))
            .env("LANG", "es_ES.UTF-8")
            .env("RAGIS_OLLAMA", "http://127.0.0.1:9")
            .env("RAGIS_ESPERA", "60")
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .stderr(Stdio::piped())
            .spawn()
            .unwrap();
        let _ = h.stdin.take().unwrap().write_all(entrada.as_bytes());
        let o = h.wait_with_output().unwrap();
        Salida { codigo: o.status.code().unwrap_or(-1), texto: format!("{}{}", String::from_utf8_lossy(&o.stdout), String::from_utf8_lossy(&o.stderr)) }
    }

    fn instala(&self, args: &[&str]) -> Salida {
        self.corre(self.dir.join("paquete/instalar.sh").to_str().unwrap(), args, "")
    }

    fn llamadas(&self) -> String {
        std::fs::read_to_string(self.dir.join("llamadas")).unwrap_or_default()
    }
}

impl Drop for Ensayo {
    fn drop(&mut self) {
        if !std::thread::panicking() {
            let _ = std::fs::remove_dir_all(&self.dir);
        }
    }
}

fn modo(p: &Path) -> u32 {
    std::fs::metadata(p).unwrap().permissions().mode() & 0o777
}

#[test]
fn los_guiones_son_de_sh_y_solo_uno_para_servicios() {
    for g in GUIONES {
        for sh in ["/bin/sh", "/bin/dash", "/bin/bash"].iter().filter(|s| Path::new(s).exists()) {
            let o = Command::new(sh).arg("-n").arg(Path::new(env!("CARGO_MANIFEST_DIR")).join(g)).output().unwrap();
            assert!(o.status.success(), "{sh} {g}: {}", String::from_utf8_lossy(&o.stderr));
        }
    }
    // lo que para o quita un servicio de la cuenta está en scripts/servicio.sh, detrás de la comprobación de a quién pertenece
    let para = |l: &str| {
        let l = l.trim_start();
        !l.starts_with('#') && ["launchctl bootout", "launchctl kickstart", "launchctl remove", "systemctl --user stop", "systemctl --user disable"].iter().any(|x| l.starts_with(x))
    };
    for g in GUIONES.iter().filter(|g| **g != "scripts/servicio.sh") {
        assert!(!codigo_fuente(g).lines().any(para), "{g} para un servicio por su cuenta");
    }
    let s = codigo_fuente("scripts/servicio.sh");
    assert_eq!(s.lines().filter(|l| para(l)).count(), 3);
    let parar = s.split("parar_servicio() {").nth(1).unwrap().split("\n}").next().unwrap();
    assert!(parar.find("nuestro) ;;").unwrap() < parar.find("bootout").unwrap() && parar.contains("return 3"));
    // el sh de macOS toma la primera letra de «» o de una tilde como parte del nombre: «$X»» busca otra variable y se para
    let re = regex::Regex::new(r"(^|[^\\])\$[A-Za-z_][A-Za-z0-9_]*[^\x00-\x7F]").unwrap();
    for g in GUIONES {
        assert!(!codigo_fuente(g).lines().any(|l| l.trim_start().starts_with("sudo ")), "{g} ejecuta sudo");
        for (i, l) in codigo_fuente(g).lines().enumerate() {
            assert!(!re.is_match(l), "{g}:{}: falta ${{…}} en «{l}»", i + 1);
        }
    }
}

#[test]
fn la_ayuda_nombra_todas_las_opciones() {
    let e = Ensayo::nuevo("ayuda");
    let guion = codigo_fuente("instalar.sh");
    let conocidas: Vec<&str> = guion.lines().filter(|l| l.trim_start().starts_with("--idioma|") || l.trim_start().starts_with("--quitar-cuarentena|")).flat_map(|l| l.trim().trim_end_matches(") ;;").split('|')).collect();
    assert!(conocidas.len() > 20, "{conocidas:?}");
    for i in ["es", "en"] {
        let a = e.instala(&["--ayuda", "--idioma", i]);
        assert_eq!(a.codigo, 0);
        for o in &conocidas {
            assert!(a.texto.contains(&format!("{o} ")), "falta {o} en la ayuda ({i})");
        }
    }
    assert_eq!(e.llamadas(), "");
}

#[test]
fn comprobar_no_toca_nada() {
    let e = Ensayo::nuevo("comprobar");
    let p = puerto_libre().to_string();
    let r = e.instala(&["--comprobar", "--puerto", &p]);
    assert_eq!(r.codigo, 0, "{}", r.texto);
    assert!(r.texto.contains(&format!("http://127.0.0.1:{p}")) && r.texto.contains("no se ha tocado nada"), "{}", r.texto);
    assert_eq!(std::fs::read_dir(e.casa()).unwrap().count(), 0);
    assert!(r.texto.contains("Sin PDFium"), "{}", r.texto);
    let pdfium = e.dir.join("paquete/bin/libpdfium.dylib");
    std::fs::write(&pdfium, "x").unwrap();
    let r = e.instala(&["--comprobar", "--puerto", &p]);
    assert!(!r.texto.contains("Sin PDFium") && r.texto.contains("PDFium, que lee y dibuja"), "{}", r.texto);
    std::fs::remove_file(pdfium).unwrap();
    let r = e.instala(&["--comprobar", "--puerto", &p, "--idioma", "en", "--modo", "servidor"]);
    assert!(r.codigo == 0 && r.texto.contains("nothing was touched") && r.texto.contains("only from this computer"), "{}", r.texto);
    for mal in [&["--modo", "otro"][..], &["--puerto", "0"], &["--clave", "x"], &["--puerto"], &["--copia-cada", "mucho"], &["--modo", "servidor", "--sin-preguntas"], &["--copia-en", "/no/existe/x"], &["--ollama", "127.0.0.1"], &["--carpeta", "/tmp/a$b"]] {
        let r = e.instala(&[&["--puerto", &p], mal].concat());
        assert_eq!(r.codigo, 2, "{mal:?}: {}", r.texto);
    }
    assert_eq!(std::fs::read_dir(e.casa()).unwrap().count(), 0);
}

#[test]
fn individual_se_actualiza_y_vuelve_atras() {
    let e = Ensayo::nuevo("individual");
    let (p, copias) = (puerto_libre().to_string(), e.dir.join("otro disco"));
    std::fs::create_dir_all(&copias).unwrap();
    let r = e.instala(&["--arranque", "manual", "--puerto", &p, "--copia-cada", "6", "--copia-en", copias.to_str().unwrap(), "--sin-internet", "si", "--idioma", "es"]);
    assert_eq!(r.codigo, 0, "{}", r.texto);
    let d = e.casa().join("RAGIS");
    let config = || -> serde_json::Value { serde_json::from_str(&std::fs::read_to_string(d.join("datos/config.json")).unwrap()).unwrap() };
    let c = config();
    assert_eq!((c["puerto"].to_string(), c["respaldo_cada_horas"].as_u64(), c["modo_sin_red"].as_bool(), c["respaldo_carpeta"].as_str()), (p.clone(), Some(6), Some(true), copias.to_str()));
    for x in ["", "datos", "registro"] {
        assert_eq!(modo(&d.join(x)), 0o700, "{x}");
    }
    assert_eq!((modo(&d.join("INSTALACION.txt")), modo(&d.join("datos/config.json"))), (0o600, 0o600));
    assert!(d.join("docs/GUIA.md").is_file() && d.join("scripts/cambios.sh").is_file());

    // algo que conservar, incluida una clave
    let con = rust_ragis::db::abrir(&d.join("datos/ragis.sqlite")).unwrap();
    con.execute("INSERT INTO documentos(titulo,creado,modificado) VALUES ('el mío',0,0)", []).unwrap();
    let mut c = config();
    c["openalex_clave"] = "clave-de-prueba".into();
    std::fs::write(d.join("datos/config.json"), c.to_string()).unwrap();
    let cuenta = || -> i64 { rusqlite::Connection::open(d.join("datos/ragis.sqlite")).unwrap().query_row("SELECT count(*) FROM documentos WHERE titulo='el mío'", [], |r| r.get(0)).unwrap() };
    let r = e.instala(&["--arranque", "manual", "--copia-cada", "12"]);
    assert_eq!(r.codigo, 0, "{}", r.texto);
    let c = config();
    assert_eq!((c["puerto"].to_string(), c["respaldo_cada_horas"].as_u64(), c["openalex_clave"].as_str(), cuenta()), (p.clone(), Some(12), Some("clave-de-prueba"), 1));
    assert!(r.texto.contains("Copia de la base antes de actualizar") && !r.texto.contains("clave-de-prueba"), "{}", r.texto);

    // una versión nueva que cambia la base y no arranca
    let (bien, malo) = (d.join("bin/rust-ragis"), e.dir.join("paquete/bin/rust-ragis"));
    let antes = std::fs::read(&bien).unwrap();
    std::fs::rename(&malo, e.dir.join("bueno")).unwrap();
    escribir(&malo, &format!("#!/bin/sh\n[ $# -gt 0 ] && exec '{}' \"$@\"\necho \"base cambiada\" > \"$RAGIS_RAIZ/datos/ragis.sqlite\"\necho 'no puedo arrancar'; exit 1\n", e.dir.join("bueno").display()), 0o755);
    let r = e.instala(&["--arranque", "manual", "--copia-cada", "48"]);
    assert_eq!(r.codigo, 1, "{}", r.texto);
    assert!(r.texto.contains("no puedo arrancar") && r.texto.contains("como estaba"), "{}", r.texto);
    assert!(std::fs::read(&bien).unwrap() == antes, "vuelve el programa de antes");
    assert_eq!((config()["respaldo_cada_horas"].as_u64(), config()["openalex_clave"].as_str(), cuenta()), (Some(12), Some("clave-de-prueba"), 1));
    assert!(std::fs::read_dir(d.join("datos/respaldos")).unwrap().flatten().any(|f| f.file_name().to_string_lossy().starts_with("antes-de-volver-")));
    let sobra: Vec<_> = std::fs::read_dir(d.join("bin")).unwrap().flatten().map(|f| f.file_name()).filter(|n| n.to_string_lossy().ends_with(".nuevo")).collect();
    assert!(sobra.is_empty() && !d.join(".anterior-individual").exists(), "{sobra:?}");
    assert!(!e.llamadas().contains("bootout") && !e.llamadas().contains(" stop ") && !e.llamadas().contains("sudo"), "{}", e.llamadas());

    // si quien lee la salida se va a mitad, también vuelve atrás, y lo que no se pudo escribir no se cuela en los nombres de los archivos
    let tubo = e.dir.join("tubo.sh");
    escribir(&tubo, &format!("sh '{}' --arranque manual --carpeta '{}' | head -n 3\n", e.dir.join("paquete/instalar.sh").display(), d.display()), 0o755);
    e.corre(tubo.to_str().unwrap(), &[], "");
    let en_bin: Vec<_> = std::fs::read_dir(d.join("bin")).unwrap().flatten().map(|f| f.file_name()).collect();
    assert!(en_bin == ["rust-ragis"] && std::fs::read(&bien).unwrap() == antes && !d.join(".anterior-individual").exists() && cuenta() == 1, "{en_bin:?}");

    let r = e.corre(d.join("desinstalar.sh").to_str().unwrap(), &[], "");
    assert!(r.codigo == 0 && r.texto.contains("Tus datos siguen en") && cuenta() == 1, "{}", r.texto);
}

#[test]
fn no_toca_lo_ajeno() {
    let e = Ensayo::nuevo("ajeno");
    let otra = e.dir.join("otra carpeta");
    std::fs::create_dir_all(&otra).unwrap();
    // el mismo nombre, en marcha y de otra carpeta
    if cfg!(target_os = "macos") {
        let apunta = e.dir.join("llamadas");
        escribir(&e.dir.join("falsos/launchctl"), &format!("#!/bin/sh\necho \"launchctl $*\" >> '{}'\ncase \"$*\" in print*org.ragis.ensayo.x) printf '\\tpid = 1\\n\\tenvironment = {{\\n\\t\\tRAGIS_RAIZ => {}\\n\\t}}\\n';; *) exit 1;; esac\n", apunta.display(), otra.display()), 0o755);
    } else {
        escribir(&e.casa().join(".config/systemd/user/org.ragis.ensayo.x.service"), &format!("[Service]\nExecStart=\"{0}/bin/rust-ragis\"\nEnvironment=\"RAGIS_RAIZ={0}\"\n", otra.display()), 0o644);
    }
    let p = puerto_libre().to_string();
    let r = e.instala(&["--servicio", "org.ragis.ensayo.x", "--puerto", &p]);
    assert_eq!(r.codigo, 3, "{}", r.texto);
    assert!(r.texto.contains("otra carpeta") && r.texto.contains("--servicio"), "{}", r.texto);

    // el mismo, abierto a mano sobre los mismos datos
    let d = e.dir.join("paquete");
    let mio = puerto_libre();
    let mut h = Command::new("sh").arg(d.join("iniciar.sh")).env_clear().env("PATH", "/usr/bin:/bin").env("RAGIS_IDIOMA", "es").env("RAGIS_PUERTO", mio.to_string()).stdout(Stdio::null()).stderr(Stdio::null()).spawn().unwrap();
    for _ in 0..100 {
        if std::net::TcpStream::connect(("127.0.0.1", mio)).is_ok() {
            break;
        }
        std::thread::sleep(std::time::Duration::from_millis(200));
    }
    let r = e.instala(&["--arranque", "manual", "--puerto", &p, "--carpeta", d.to_str().unwrap()]);
    let _ = h.kill();
    let _ = h.wait();
    assert!(r.codigo == 1 && r.texto.contains("abierto a mano"), "{}", r.texto);

    // un puerto que usa otro programa
    let escucha = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
    let ocupado = escucha.local_addr().unwrap().port();
    std::thread::spawn(move || {
        use std::io::Write;
        for c in escucha.incoming().flatten() {
            let _ = { c }.write_all(b"HTTP/1.1 200 OK\r\ncontent-length: 0\r\n\r\n");
        }
    });
    let r = e.instala(&["--arranque", "manual", "--puerto", &ocupado.to_string()]);
    assert_eq!(r.codigo, 3, "{}", r.texto);
    assert!(r.texto.contains("otro programa") && r.texto.contains("No se ha tocado nada"), "{}", r.texto);

    // lo mismo si el equipo está tan cargado que no se puede ni preguntar
    escribir(&e.dir.join("falsos/curl"), "#!/bin/sh\nexit 7\n", 0o755);
    let r = e.instala(&["--arranque", "manual", "--puerto", &ocupado.to_string()]);
    assert!(r.codigo == 3 && r.texto.contains("otro programa"), "{}", r.texto);
    std::fs::remove_file(e.dir.join("falsos/curl")).unwrap();

    // una carpeta con otras cosas
    std::fs::write(otra.join("tesis.odt"), "x").unwrap();
    assert_eq!(e.instala(&["--carpeta", otra.to_str().unwrap(), "--puerto", &p]).codigo, 3);
    assert!(!e.casa().join("RAGIS").exists() && !e.llamadas().contains("bootout") && !e.llamadas().contains("bootstrap"), "{}", e.llamadas());
}

#[test]
fn servidor_preguntando_y_sin_dejar_secretos() {
    let e = Ensayo::nuevo("servidor");
    let p = puerto_libre().to_string();
    // idioma, modo, carpeta con espacios y tildes, entrada, quién administra (un correo mal), arranque, puerto, copias, respuestas, sin internet y sí
    let d = e.casa().join("Mi equipo ñandú");
    let entrada = format!("1\n2\n{}\n1\nAna Pérez\nana\nana@ejemplo.org\n3\n{p}\n24\nno\n2\nn\n1\n", d.display());
    let r = e.corre(e.dir.join("paquete/instalar.sh").to_str().unwrap(), &["--preguntar"], &entrada);
    assert_eq!(r.codigo, 0, "{}", r.texto);
    assert!(r.texto.contains("Escribe un correo válido") && r.texto.contains("solo desde este equipo"), "{}", r.texto);
    let enlace = r.texto.lines().find(|l| l.contains("#invitacion/")).expect("la dirección para la contraseña").trim();
    assert!(enlace.starts_with(&format!("http://127.0.0.1:{p}/#invitacion/")));
    let codigo = enlace.rsplit('/').next().unwrap();
    let nota = std::fs::read_to_string(d.join("INSTALACION-servidor.txt")).unwrap();
    assert!(!nota.contains(codigo) && !nota.contains("invitacion/") && nota.contains("equipos invitar"), "{nota}");
    assert_eq!((modo(&d.join("equipos")), modo(&d.join("equipos/servidor.json")), modo(&d.join("equipos/equipos.sqlite"))), (0o700, 0o600, 0o600));
    // al repetirlo se conserva todo, y como nadie puso la contraseña, sale otra dirección
    let r = e.instala(&["--modo", "servidor", "--carpeta", d.to_str().unwrap(), "--arranque", "manual", "--entrada", "proxy", "--nombre", "https://RAGIS.ejemplo.org/"]);
    assert_eq!(r.codigo, 0, "{}", r.texto);
    assert!(r.texto.contains("https://ragis.ejemplo.org/#invitacion/") && r.texto.contains(&format!("http://127.0.0.1:{p}/#invitacion/")), "{}", r.texto);
    let caddy = std::fs::read_to_string(d.join("servicio/Caddyfile.ejemplo")).unwrap();
    assert!(caddy.contains("ragis.ejemplo.org {") && caddy.contains(&format!("reverse_proxy 127.0.0.1:{p}")), "{caddy}");
    // sin certificado no se escucha fuera, se pida como se pida
    let r = e.instala(&["--modo", "servidor", "--carpeta", d.to_str().unwrap(), "--arranque", "manual", "--entrada", "local", "--escucha", "0.0.0.0"]);
    assert_eq!(r.codigo, 2, "{}", r.texto);
}

#[test]
fn se_acaba_la_entrada_o_se_dice_que_no() {
    let e = Ensayo::nuevo("cancelar");
    let guion = e.dir.join("paquete/instalar.sh");
    for entrada in ["1\n1\n", &format!("1\n1\n\n{}\n24\nno\n3\nn\n3\n", puerto_libre())] {
        let r = e.corre(guion.to_str().unwrap(), &["--preguntar"], entrada);
        assert_eq!(r.codigo, 130, "{}", r.texto);
        assert!(r.texto.contains("No se ha tocado nada"), "{}", r.texto);
    }
    assert_eq!(std::fs::read_dir(e.casa()).unwrap().count(), 0);
}
