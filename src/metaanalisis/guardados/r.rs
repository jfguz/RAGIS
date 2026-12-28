//! El mismo metaanálisis para R, con metafor: es el que se publica. Entran los mismos estudios que en RAGIS y con los mismos
//! datos; comprobado ejecutándolo con R 4.6.2 y metafor 5.2.1.
use crate::estadistica::r::{cabecera, cadena, comentario};
use crate::metaanalisis::{calcular, efecto, Entrada, Estudio, Metodo};
use crate::texto::normalizar;

fn cifra(x: Option<f64>) -> String {
    x.map_or_else(|| "NA".into(), |v| v.to_string())
}

fn columna(e: &Entrada, nombre: &str, f: impl Fn(&Estudio) -> Option<f64>) -> String {
    format!("  {nombre} = c({})", e.estudios.iter().map(|s| cifra(f(s))).collect::<Vec<_>>().join(", "))
}

fn nombre(s: &Estudio, i: usize, en: bool) -> String {
    let n = s.nombre.trim();
    if n.is_empty() { format!("{} {}", if en { "Study" } else { "Estudio" }, i + 1) } else { n.to_string() }
}

/// El grupo de cada estudio con el nombre que enseña RAGIS: «Adultos» y «adultos» son el mismo, y se llama como el primero que entra.
fn grupos(e: &Entrada, fuera: &[(usize, String)]) -> String {
    let entran = (0..e.estudios.len()).filter(|i| !fuera.iter().any(|x| x.0 == *i));
    let orden: Vec<&str> = entran.chain(fuera.iter().map(|x| x.0)).map(|i| e.estudios[i].grupo.trim()).collect();
    let de = |s: &Estudio| orden.iter().find(|g| normalizar(g) == normalizar(s.grupo.trim())).map_or_else(|| "NA".into(), |g| if g.is_empty() { "NA".into() } else { cadena(g) });
    format!("  grupo = c({})", e.estudios.iter().map(de).collect::<Vec<_>>().join(", "))
}

/// ¿Da su tabla de 2 × 2 entera? Entonces manda sobre el intervalo.
fn con_tabla(e: &Entrada, s: &Estudio) -> bool {
    matches!(e.medida.as_str(), "or" | "rr") && [s.a, s.b, s.c, s.d2].iter().all(Option::is_some)
}

/// Por qué no entra un estudio, en inglés: `efecto` lo dice en español.
fn motivo(m: &str) -> String {
    let que = |x: &str| match x {
        "la media 1" => "mean 1".into(),
        "la media 2" => "mean 2".into(),
        "d o las medias" => "d or the means".into(),
        "la estimación" => "the estimate".into(),
        "el límite inferior" => "the lower limit".into(),
        "el límite superior" => "the upper limit".into(),
        "r (entre −1 y 1)" => "r (between −1 and 1)".into(),
        "el error estándar o el intervalo" => "the standard error or the interval".into(),
        x => x.replace("DE ", "SD "),
    };
    match m {
        "valores no válidos" => "invalid values".into(),
        "n debe ser mayor que 3" => "n must be greater than 3".into(),
        "cada grupo debe tener 2 personas o más" => "each group must have 2 people or more".into(),
        "las celdas de la tabla 2×2 no pueden ser negativas" => "the cells of the 2×2 table cannot be negative".into(),
        "el intervalo no contiene la estimación" => "the interval does not contain the estimate".into(),
        m if m.starts_with("el error estándar es 0") => "the standard error is 0 (zero variance): it cannot be weighted; metafor rejects it too".into(),
        m => match m.strip_prefix("falta ") {
            Some(x) => match x.strip_suffix(" (mayor que 0)") {
                Some(x) => format!("missing {} (greater than 0)", que(x)),
                None => format!("missing {}", que(x)),
            },
            None => m.into(),
        },
    }
}

pub fn guion_r(e: &Entrada) -> String {
    guion(e, false)
}

/// El guion con sus comentarios en español o en inglés; lo que se ejecuta es lo mismo.
pub fn guion(e: &Entrada, en: bool) -> String {
    let di = |es: &'static str, ingles: &'static str| if en { ingles } else { es };
    let reml = e.metodo == Metodo::Reml;
    let log = matches!(e.medida.as_str(), "or" | "rr" | "hr");
    let (transf, atransf) = match e.medida.as_str() {
        "r" => (", transf = transf.ztor", ", atransf = transf.ztor"),
        _ if log => (", transf = exp", ", atransf = exp"),
        _ => ("", ""),
    };
    let (hay_grupo, hay_cifra) = (!e.grupo.trim().is_empty(), !e.moderador.trim().is_empty());

    // los que RAGIS deja fuera, y por qué
    let fuera: Vec<(usize, String)> = e.estudios.iter().enumerate().filter_map(|(i, s)| match efecto(&e.medida, s) {
        Ok((y, v)) if y.is_finite() && v.is_finite() && v > 0.0 => None,
        Ok(_) => Some((i, di("valores no válidos", "invalid values").into())),
        Err(m) => Some((i, if en { motivo(&m) } else { m })),
    }).collect();

    let ya_g = e.medida == "smd" && e.estudios.iter().any(|s| s.corregida && s.d.is_some());

    // los datos, todos: también los de los estudios que no entran
    let mut columnas = vec![format!("  estudio = c({})", e.estudios.iter().enumerate().map(|(i, s)| cadena(&nombre(s, i, en))).collect::<Vec<_>>().join(", "))];
    match e.medida.as_str() {
        "r" => columnas.extend([columna(e, "r", |s| s.r), columna(e, "n", |s| s.n)]),
        "smd" | "md" => {
            if e.medida == "smd" {
                columnas.push(columna(e, "di", |s| s.d));
                if ya_g {
                    columnas.push(format!("  ya_es_g = c({})", e.estudios.iter().map(|s| if s.corregida && s.d.is_some() { "TRUE" } else { "FALSE" }).collect::<Vec<_>>().join(", ")));
                }
            }
            columnas.extend([columna(e, "m1", |s| s.m1), columna(e, "de1", |s| s.de1), columna(e, "n1", |s| s.n1)]);
            columnas.extend([columna(e, "m2", |s| s.m2), columna(e, "de2", |s| s.de2), columna(e, "n2", |s| s.n2)]);
        }
        _ => {
            columnas.extend([columna(e, "est", |s| s.estimacion), columna(e, "li", |s| s.li), columna(e, "ls", |s| s.ls), columna(e, "ee", |s| s.ee)]);
            columnas.extend([columna(e, "a", |s| s.a), columna(e, "b", |s| s.b), columna(e, "c", |s| s.c), columna(e, "d", |s| s.d2)]);
        }
    }
    if hay_grupo {
        columnas.push(grupos(e, &fuera));
    }
    if hay_cifra {
        columnas.push(columna(e, "moderador", |s| s.moderador));
    }

    let robusto = calcular(e).is_ok_and(|r| r.robusto.is_some());
    if robusto {
        columnas.push(format!("  de_que_estudio = c({})", super::super::avisos::de_que_estudio(e).iter().map(|x| (x + 1).to_string()).collect::<Vec<_>>().join(", ")));
    }

    let mut quita = String::new();
    if !fuera.is_empty() {
        quita += di("# No entran, como en RAGIS. Si completas alguno en los datos de arriba, quita su fila de aquí:\n", "# Left out, as in RAGIS. If you complete one in the data above, remove its row from here:\n");
        for (i, m) in &fuera {
            quita += &format!("#   {}. {}: {}\n", i + 1, comentario(&nombre(&e.estudios[*i], *i, en)), comentario(m));
        }
        quita += &format!("d <- d[-c({}), ]\n", fuera.iter().map(|(i, _)| (i + 1).to_string()).collect::<Vec<_>>().join(", "));
    }
    let entra = |f: &dyn Fn(&Estudio) -> bool| e.estudios.iter().enumerate().any(|(i, s)| !fuera.iter().any(|x| x.0 == i) && f(s));

    let normal = !reml || calcular(e).is_ok_and(|r| r.aleatorio.gl.is_none());

    let mut calculo = match e.medida.as_str() {
        "r" => "d <- escalc(measure = \"ZCOR\", ri = r, ni = n, data = d)\n".to_string(),
        "md" => "d <- escalc(measure = \"MD\", m1i = m1, sd1i = de1, n1i = n1, m2i = m2, sd2i = de2, n2i = n2, data = d)\n".into(),
        "smd" => di("# d de Cohen dada, o calculada con las medias y las desviaciones\n", "# Cohen’s d as given, or computed from the means and standard deviations\n").to_string() + "d$di <- ifelse(is.na(d$di), (d$m1 - d$m2) / sqrt(((d$n1 - 1) * d$de1^2 + (d$n2 - 1) * d$de2^2) / (d$n1 + d$n2 - 2)), d$di)\n"
            + &if ya_g { di("# estas ya eran g de Hedges: se les quita la corrección, que escalc() vuelve a poner\n", "# these were already Hedges’ g: the correction is removed, since escalc() applies it again\n").to_string() + "gl <- d$n1 + d$n2 - 2\nd$di <- ifelse(d$ya_es_g, d$di / exp(lgamma(gl / 2) - log(sqrt(gl / 2)) - lgamma((gl - 1) / 2)), d$di)\n" } else { String::new() }
            + "d <- escalc(measure = \"SMD\", di = di, n1i = n1, n2i = n2, data = d)\n",
        _ if log => {
            let (tablas, intervalos) = (entra(&|s| con_tabla(e, s)), entra(&|s| !con_tabla(e, s)));
            let mut t = String::new();
            if intervalos || !tablas {
                t += di("# del intervalo de confianza al 95 %, en logaritmos\n", "# from the 95% confidence interval, in logarithms\n");
                t += "d$yi <- log(d$est)\nd$vi <- ((log(d$ls) - log(d$li)) / (2 * qnorm(.975)))^2\n";
            }
            if tablas {
                t += di("# de su tabla de 2 × 2, que manda sobre el intervalo; con 0.5 en cada casilla si hay algún cero\n", "# from its 2 × 2 table, which overrides the interval; with 0.5 added to each cell if there is a zero\n");
                t += &format!("t <- escalc(measure = \"{}\", ai = a, bi = b, ci = c, di = d, data = d)\n", e.medida.to_uppercase());
                t += if intervalos { "d$yi <- ifelse(is.na(t$yi), d$yi, t$yi)\nd$vi <- ifelse(is.na(t$vi), d$vi, t$vi)\n" } else { "d$yi <- as.numeric(t$yi)\nd$vi <- t$vi\n" };
            }
            t
        }
        _ => di("# con su error típico o, si no lo da, con su intervalo de confianza al 95 %\n", "# with its standard error or, if not given, its 95% confidence interval\n").to_string() + "d$yi <- d$est\nd$vi <- ifelse(!is.na(d$ee) & d$ee > 0, d$ee, (d$ls - d$li) / (2 * qnorm(.975)))^2\n",
    };
    calculo += &format!("d <- as.data.frame(d)\nclass(d) <- \"data.frame\"   # {}\n", di("sin esto, una columna que se llame n o r cambia lo que hace d[filas, ]", "without this, a column named n or r changes what d[rows, ] does"));

    let ajuste = if reml {
        di("# REML con intervalo de Knapp-Hartung. Si todos los efectos son iguales, ese intervalo tendría anchura cero: se da el normal.\n", "# REML with the Knapp-Hartung interval. If all effects are equal, that interval would have zero width: the normal one is given.\n").to_string()
            + "ajustar <- function(x) {
  if (nrow(x) < 2) return(rma(yi, vi, data = x, slab = estudio, method = \"FE\"))
  m <- rma(yi, vi, data = x, slab = estudio, method = \"REML\", test = \"knha\")
  if (sqrt(m$s2w) < 1e-7) rma(yi, vi, data = x, slab = estudio, method = \"REML\") else m
}
"
    } else {
        di("# DerSimonian-Laird, con intervalo normal\n", "# DerSimonian-Laird, with a normal interval\n").to_string()
            + "ajustar <- function(x) {
  if (nrow(x) < 2) return(rma(yi, vi, data = x, slab = estudio, method = \"FE\"))
  rma(yi, vi, data = x, slab = estudio, method = \"DL\")
}
"
    };
    let mut s = format!("# {}\n# {} RAGIS {}. {}\n", comentario(e.titulo.trim()), di("Hecho con", "Made with"), env!("CARGO_PKG_VERSION"), di("Comprueba cada cifra con su artículo antes de publicar.", "Check every figure against its article before publishing."));
    s += &cabecera(&["metafor"], None, en);
    s += &format!("d <- data.frame(\n{}\n)\n{quita}if (nrow(d) < 2) stop({}, call. = FALSE)\n\n{calculo}\n{ajuste}\n", columnas.join(",\n"), cadena(di("Hacen falta al menos 2 estudios con datos completos.", "At least 2 studies with complete data are needed.")));
    s += &format!(
        "m <- ajustar(d)
print(m)
heterogeneidad <- confint(m)   # {}
print(heterogeneidad)
forest(m{atransf}, header = TRUE)
if (m$k > 2) {{
  prediccion <- predict(m{transf}{})   # {}
  print(prediccion)
  sin_uno <- leave1out(m{transf})
  print(sin_uno)
  funnel(m)
  if (diff(range(m$vi)) > 1e-9 && diff(range(m$yi)) > 1e-9) {{
    egger <- regtest(m, model = \"lm\")   # {}
    print(egger)
  }}
}} else {{
  print(predict(m{transf}))
}}
",
        di("los límites de tau^2 e I^2", "the limits of tau^2 and I^2"),
        // como RAGIS: con el intervalo normal, el de predicción usa la t con k - 2 grados de libertad
        if normal { ", predtype = \"riley\"" } else { "" },
        di("con el intervalo de predicción", "with the prediction interval"),
        di("Egger: con menos de 10 estudios dice poco", "Egger: with fewer than 10 studies it says little")
    );
    if robusto {
        s += &format!(
            "
# {}
robusta <- robust(rma(yi, vi, data = d, slab = estudio, method = \"{}\"), cluster = de_que_estudio){}
print(robusta)
print(predict(robusta{transf}))
",
            di("hay varias filas de un mismo estudio: error típico robusto por estudio, que no las supone independientes", "several rows come from the same study: standard error robust by study, which does not assume they are independent"),
            if reml { "REML" } else { "DL" },
            if reml { di("   # sin Knapp-Hartung: robust() sumaría los dos ajustes", "   # without Knapp-Hartung: robust() would apply both adjustments") } else { "" }
        );
    }
    if hay_grupo {
        s += &format!(
            "
# {}: {}{}
g <- lapply(split(d, factor(d$grupo, unique(d$grupo))), ajustar)
g <- g[!is.na(names(g))]
for (x in names(g)) {{ cat(\"\\n\", x, \"\\n\"); print(g[[x]]); print(predict(g[[x]]{transf})) }}
if (length(g) > 1) {{
  comp <- data.frame(grupo = names(g), est = sapply(g, function(x) as.numeric(coef(x))), ee = sapply(g, function(x) 1 / sqrt(sum(1 / (x$vi + x$tau2)))))
  entre <- rma(est, sei = ee, mods = ~ grupo, data = comp, method = \"FE\")
  print(entre)
}}
",
            comentario(e.grupo.trim()),
            di("cada grupo con su media, y si las medias difieren", "each group with its mean, and whether the means differ"),
            if reml { di(" (con su error típico sin el ajuste de Knapp-Hartung)", " (with their standard error without the Knapp-Hartung adjustment)") } else { "" }
        );
    }
    if hay_cifra {
        s += &format!(
            "
# {}: {}. {}
cifras <- d$moderador[!is.na(d$moderador)]
if (length(cifras) > 3 && length(unique(cifras)) > 1) {{
  mr <- rma(yi, vi, mods = ~ moderador, data = d, method = \"{}\"{})
  print(mr)
  regplot(mr{}, xlab = {})
}}
",
            di("metarregresión", "meta-regression"),
            comentario(e.moderador.trim()),
            di("Hacen falta 4 estudios con su cifra, y que no sea la misma en todos.", "It needs 4 studies with their figure, and not the same in all of them."),
            if reml { "REML" } else { "DL" },
            if reml { ", test = \"knha\"" } else { "" },
            transf,
            cadena(&e.moderador.trim().replace(['"', '\\'], " "))
        );
    }
    s
}
