//! Lo que hace falta para llevar una investigación con el teclado o con un lector de pantalla y que se rompe sin que se note con el
//! ratón. Aquí se mira lo escrito; lo que solo se ve con la página en marcha (contraste, tamaños, desbordes) lo cuenta
//! `tests/barrido.js`, que se pega en la consola del navegador.
use std::path::Path;

fn leer(ruta: &str) -> String {
    std::fs::read_to_string(Path::new(env!("CARGO_MANIFEST_DIR")).join("web").join(ruta)).unwrap()
}

fn todos(carpetas: &[&str], ext: &str) -> Vec<(String, String)> {
    let mut v = vec![];
    for c in carpetas {
        for e in std::fs::read_dir(Path::new(env!("CARGO_MANIFEST_DIR")).join("web").join(c)).unwrap().flatten() {
            if e.path().extension().is_some_and(|x| x == ext) {
                v.push((format!("{c}/{}", e.file_name().to_string_lossy()), std::fs::read_to_string(e.path()).unwrap()));
            }
        }
    }
    v.sort();
    v
}

/// Las plantillas de todas las pantallas y las dos páginas.
fn paginas() -> Vec<(String, String)> {
    let mut v = todos(&["js", "vistas"], "js");
    v.extend(["index.html", "equipos.html"].map(|x| (x.to_string(), leer(x))));
    v
}

fn re(x: &str) -> regex::Regex {
    regex::Regex::new(x).unwrap()
}

/// Cada etiqueta de apertura que cumple `cual`, con su archivo.
fn etiquetas(cual: &str) -> Vec<(String, String)> {
    // dentro de una etiqueta puede haber `${…}` con comparaciones: un nivel de llaves basta para lo que hay escrito
    let r = re(&format!(r"<[a-z][\w-]*(?:\$\{{(?:[^{{}}]|\{{[^{{}}]*\}})*\}}|[^<>$]|\$)*?{cual}(?:\$\{{(?:[^{{}}]|\{{[^{{}}]*\}})*\}}|[^<>$]|\$)*>"));
    paginas().into_iter().flat_map(|(f, s)| r.find_iter(&s).map(|m| (f.clone(), m.as_str().to_string())).collect::<Vec<_>>()).collect()
}

fn luz(hex: &str) -> f64 {
    let hex = if hex.len() == 3 { hex.chars().flat_map(|c| [c, c]).collect() } else { hex.to_string() };
    let c = |i: usize| {
        let x = f64::from(u8::from_str_radix(&hex[i..i + 2], 16).unwrap()) / 255.0;
        if x <= 0.04045 { x / 12.92 } else { ((x + 0.055) / 1.055).powf(2.4) }
    };
    0.2126 * c(0) + 0.7152 * c(2) + 0.0722 * c(4)
}
fn contraste(a: &str, b: &str) -> f64 {
    let (a, b) = (luz(a), luz(b));
    (a.max(b) + 0.05) / (a.min(b) + 0.05)
}

/// 1.4.11 y 1.4.3: el borde de un campo se ve (3 a 1) y el texto se lee (4,5 a 1) sobre los dos fondos, en claro y en oscuro.
#[test]
fn los_campos_y_el_texto_se_distinguen_del_fondo() {
    let css = leer("estilos/base.css");
    let color = |n: &str| {
        let c = re(&format!(r"--{n}:\s*light-dark\(#(\w+),\s*#(\w+)\)")).captures(&css).unwrap_or_else(|| panic!("falta --{n}"));
        [c[1].to_string(), c[2].to_string()]
    };
    let fondos = [color("fondo"), color("panel")];
    for (n, pide) in [("campo", 3.0), ("texto", 4.5), ("tenue", 4.5), ("acento", 4.5), ("error", 4.5)] {
        let c = color(n);
        for f in &fondos {
            for tema in 0..2 {
                let k = contraste(&c[tema], &f[tema]);
                assert!(k >= pide, "--{n} sobre #{}: {k:.2}, y hacen falta {pide}", f[tema]);
            }
        }
    }
    assert!(re(r"input, select, textarea[^{]*\{[^}]*border: 1px solid var\(--campo\)").is_match(&css), "los campos usan --campo");
}

/// Un color que no existe no da error: el borde rojo del dato mal escrito del metaanálisis no se veía por esto.
#[test]
fn todo_color_que_se_usa_existe() {
    let css: String = todos(&["estilos"], "css").into_iter().map(|x| x.1).collect();
    let js: String = todos(&["js", "vistas"], "js").into_iter().map(|x| x.1).collect();
    let mut faltan: Vec<String> = re(r"var\((--[\w-]+)\)").captures_iter(&css).map(|c| c[1].to_string()).filter(|n| !css.contains(&format!("{n}:")) && !js.contains(&format!("'{n}'"))).collect();
    faltan.sort();
    faltan.dedup();
    assert!(faltan.is_empty(), "se usan y no se definen: {faltan:?}");
}

/// 1.3.1 y 4.1.2: un grupo o una zona sin nombre se anuncia como «grupo», y ya.
#[test]
fn los_grupos_tienen_nombre() {
    let v = etiquetas(r#"role="(?:group|region|toolbar|listbox|img)""#);
    assert!(v.len() >= 18, "solo {} grupos: ¿ha cambiado la forma de escribirlos?", v.len());
    let sin: Vec<_> = v.iter().filter(|(_, x)| !x.contains("aria-label")).collect();
    assert!(sin.is_empty(), "grupos sin nombre: {sin:#?}");
}

/// 1.3.1: cada columna dice qué es, también la de los botones.
#[test]
fn las_tablas_tienen_encabezados() {
    let vacio = re(r"<th[^>]*></th>");
    let tabla = re(r"(?s)<table.*?</table>");
    let mut mal = vec![];
    let mut n = 0;
    for (f, s) in paginas() {
        for l in tabla.find_iter(&s) {
            n += 1;
            // la ficha de una obra pone sus filas con `linea`, que sí las encabeza
            if !l.as_str().contains("<th") && !(l.as_str().contains("compacta ficha") && s.contains(r#"<tr><th scope="row">${t(n)}</th>"#)) {
                mal.push(format!("{f}: tabla sin encabezados: {}", l.as_str().chars().take(140).collect::<String>()));
            }
        }
        mal.extend(vacio.find_iter(&s).map(|m| format!("{f}: encabezado vacío {}", m.as_str())));
    }
    assert!(n > 20, "solo {n} tablas");
    assert!(mal.is_empty(), "{}", mal.join("\n"));
}

/// 4.1.2: dentro de la etiqueta de un campo, un botón o un enlace se lee como parte del nombre y al pulsar la etiqueta no se sabe cuál actúa.
#[test]
fn ninguna_etiqueta_lleva_un_boton_dentro() {
    let r = re(r"<label\b[^>]*>(.*?)</label>");
    let mut mal = vec![];
    for (f, s) in paginas() {
        for c in r.captures_iter(&s).filter(|c| c[1].contains("<button") || c[1].contains("<a ")) {
            mal.push(format!("{f}: {}", c[0].chars().take(160).collect::<String>()));
        }
    }
    assert!(mal.is_empty(), "{}", mal.join("\n"));
}

/// 1.3.5 y 3.3.8: el gestor de contraseñas y el navegador rellenan lo que ya saben.
#[test]
fn lo_que_el_navegador_puede_rellenar_lo_dice() {
    // el correo de otra persona, con su propia lista de contactos, no es un dato de quien escribe
    let v: Vec<_> = etiquetas(r#"type="(?:password|email)""#).into_iter().filter(|(_, x)| !x.contains(" list=")).collect();
    assert!(v.len() >= 8, "solo {}", v.len());
    let sin: Vec<_> = v.iter().filter(|(_, x)| !x.contains("autocomplete=")).collect();
    assert!(sin.is_empty(), "sin autocomplete: {sin:#?}");
}

/// 2.1.4: la tecla que se ve en un botón se dice como atajo, no como parte de su nombre, y se puede apagar.
#[test]
fn los_atajos_se_anuncian_y_se_apagan() {
    let r = re(r"<button\b(?:[^<>]|=>)*>(?:[^<]|<svg.*?</svg>)*?<kbd[^>]*>");
    let mut n = 0;
    for (f, s) in todos(&["vistas"], "js") {
        for b in r.find_iter(&s) {
            n += 1;
            assert!(b.as_str().contains("aria-keyshortcuts=") && b.as_str().ends_with(r#"<kbd aria-hidden="true">"#), "{f}: {}", b.as_str());
        }
    }
    assert!(n >= 8, "solo {n} botones con tecla");
    assert!(leer("js/app.js").contains("!atajos()"), "las teclas sueltas se pueden apagar en Ajustes");
}

/// 2.4.3: el foco no se pierde. Cada regla de aquí se rompió y dejaba el teclado al principio de la página.
#[test]
fn el_foco_sigue_donde_estaba() {
    let dialogos = leer("js/dialogos.js");
    assert!(dialogos.contains("huella(") && dialogos.contains("recuperar("), "al cerrar un cuadro se vuelve al botón que lo abrió");
    assert!(!re(r"\bb\.disabled\s*=\s*true").is_match(&dialogos), "un botón apagado suelta el foco: se usa `enMarcha`");
    assert!(!re(r"\bb\.disabled\s*=\s*true").is_match(&leer("js/base.js")), "`ocupado` tampoco lo apaga");
    let teclado = leer("js/teclado.js");
    assert!(teclado.contains("new MutationObserver(") && teclado.contains("checkVisibility"), "lo que se vuelve a pintar recupera el foco");
    // tras cada decisión de cribado se empieza por el registro nuevo
    let decisiones = [("vistas/revision.js", "async function decidirTa"), ("vistas/revision.js", "'rev-luego'"), ("vistas/revision.js", "'rev-atras'"), ("vistas/acuerdo.js", "async function decidir("), ("vistas/acuerdo.js", "'seg-luego'"), ("vistas/acuerdo.js", "'seg-atras'")];
    for (f, donde) in decisiones {
        let s = leer(f);
        let i = s.find(donde).unwrap_or_else(|| panic!("{f}: falta {donde}"));
        let fin = s[i..].find(if donde.starts_with('\'') { " },\n" } else { "\n}\n" }).unwrap();
        assert!(s[i..i + fin].contains("alSiguiente()"), "{f}: {donde} deja el foco sin sitio");
    }
}

/// El panel que se abre al lado de una lista: se pasa a él, Escape lo cierra y se vuelve a donde se estaba.
#[test]
fn a_los_paneles_de_lectura_se_entra_y_se_sale() {
    for f in ["js/fuente.js", "vistas/literatura.js", "vistas/novedades.js", "vistas/escribir.js"] {
        let s = leer(f);
        assert!(s.contains("entrarEn(") && s.contains("salirDe("), "{f} abre un panel sin llevar allí el teclado");
    }
    // y sin ratón se puede guardar una cita: desde la fuente y desde el documento
    assert!(leer("js/fuente.js").contains(r#"data-accion="fuente-guardar""#) && leer("vistas/documento.js").contains("guardarCita("));
}

/// 4.1.3: lo que pasa se dice por una región que ya estaba en la página; si se crea a la vez que el texto, muchos lectores callan.
#[test]
fn los_avisos_tienen_por_donde_salir() {
    for p in ["index.html", "equipos.html"] {
        let s = leer(p);
        assert!(s.contains(r#"class="voz oculto-visual" role="status""#) && s.contains(r#"class="voz oculto-visual" role="alert""#), "{p}");
        assert!(!re(r#"id="avisos"[^>]*aria-live"#).is_match(&s), "{p}: el aviso se diría dos veces");
    }
    // la lista entera de resultados no se lee en voz alta: se dice cuántos hay
    assert!(!re(r#"id="hallados"[^>]*aria-live"#).is_match(&leer("vistas/buscar.js")));
}

/// 2.4.7: quitar el contorno del foco solo vale donde otra cosa lo enseña.
#[test]
fn el_foco_se_ve() {
    const CON_OTRA_SENAL: &[&str] = &["main", "campo-grande", "paleta", "busqueda-rapida", ".red .punto", "tabindex=\"-1\"", ":focus", "marca-dato", "tirador"];
    for (f, s) in todos(&["estilos"], "css") {
        for c in re(r"(?m)([^{}]+)\{[^{}]*outline:\s*(?:none|0)\b[^{}]*\}").captures_iter(&s) {
            assert!(CON_OTRA_SENAL.iter().any(|x| c[1].contains(x)), "{f}: sin contorno al enfocar: {}", c[1].trim());
        }
    }
    let base = leer("estilos/base.css");
    assert!(base.contains(":focus-visible { outline: 2px solid") && base.contains("forced-colors: active"));
    // y quien pide menos movimiento, no lo tiene
    assert!(leer("estilos/vistas.css").contains("prefers-reduced-motion: reduce) { *, *::before, *::after { animation: none !important; transition: none !important; } }"));
    for (f, s) in todos(&["js", "vistas"], "js") {
        for l in s.lines().filter(|l| l.contains("'smooth'")) {
            assert!(l.contains("prefers-reduced-motion"), "{f}: {}", l.trim());
        }
    }
}

/// 2.5.7: todo lo que se arrastra se puede hacer también con un toque o con las flechas.
#[test]
fn nada_pide_arrastrar() {
    for f in ["js/taller.js", "js/lado.js"] {
        let s = leer(f);
        assert!(s.contains("ArrowLeft") && s.contains("desde !== null"), "{f}: el ancho solo se cambia arrastrando");
    }
    let mapa = leer("js/lienzo.js");
    assert!(mapa.contains("unaParada(") && mapa.contains("ArrowRight"), "el mapa se recorre con las flechas");
}

#[test]
fn nada_tapa_lo_que_recibe_el_foco() {
    let base = leer("estilos/base.css");
    for (x, por) in [
        ("html { scroll-padding: 4rem 0 5.5rem; }", "las barras fijas"),
        ("html:has(.pie-pregunta) { scroll-padding-bottom:", "el cuadro de preguntar"),
        (".caja-matriz { scroll-padding:", "la primera columna de la matriz"),
        ("@media (max-height: 480px)", "lo que se queda pegado, con mucho aumento"),
    ] {
        assert!(base.contains(x), "{por} taparía lo que recibe el foco: falta «{x}» en base.css");
    }
    let t = leer("js/teclado.js");
    let i = t.find("addEventListener('focusin'").expect("nadie mira dónde está el foco");
    assert!(t[i..].contains("'.panel-lectura'") && t[i..].contains("ragisSalir()"), "en una pantalla estrecha el panel taparía lo que se enfoca detrás");
}
