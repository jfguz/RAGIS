//! Cada análisis en R, con los resultados que enseña RAGIS. Donde R o un paquete da otra cifra porque la define o la calcula de
//! otra manera, el guion da la de RAGIS o dice en un comentario por qué cambia y cuánto (medido con R 4.6.2).
use super::{ampliados, cadena, comentario, es_numero, llano, modelos, nota, vector, Nombres, Pedido};
use crate::estadistica::leer::numero;
use serde_json::Value;
use std::collections::BTreeSet;

pub fn paquetes(p: &Pedido) -> Vec<&'static str> {
    if p.parametros["opciones"]["faltan"] == "imputar" {
        return if p.parametros["opciones"]["errores"] == "hc3" { vec!["mice", "sandwich"] } else { vec!["mice"] };
    }
    match p.analisis.id {
        "describir" | "fiabilidad" | "correlaciones" => vec!["psych"],
        "exploratorio" => vec!["psych", "GPArotation"],
        "dos_grupos" | "pareado" | "tabla_cruzada" | "varios_grupos" => vec!["effectsize"],
        "lineal" | "moderacion" | "ancova" if p.parametros["opciones"]["errores"] == "hc3" => vec!["sandwich", "lmtest"],
        "lineal" | "moderacion" | "ancova" => vec!["lmtest"],
        "medidas_repetidas" => vec!["effectsize"],
        "perdidos" => vec!["lavaan"],
        "logistica" | "precision" | "porcentajes" => vec![],
        "mediacion" | "confirmatorio" | "ecuaciones" | "invarianza" => vec!["lavaan"],
        _ => vec!["pwr"],
    }
}

pub fn cuerpo(p: &Pedido, n: &Nombres, usados: &mut BTreeSet<String>, en: bool) -> String {
    let par = &p.parametros;
    let de = |k: &str| par[k].as_str().and_then(|x| n.get(x)).cloned().unwrap_or_default();
    let vars: Vec<String> = par["vars"].as_array().into_iter().flatten().filter_map(|x| n.get(x.as_str()?).cloned()).collect();
    let opcion = |k: &str| par["opciones"][k].as_str().unwrap_or("").to_string();
    let (y, g) = (de("dependiente"), de("grupo"));
    if par["opciones"]["faltan"] == "imputar" {
        return super::imputar::imputado(p, &y, &g, &vars, par["opciones"]["conjunto"].as_str().and_then(|x| n.get(x)).map(String::as_str), en);
    }
    match p.analisis.id {
        "describir" => describir(p, n),
        "dos_grupos" => dos_grupos(&y, &g, en),
        "pareado" => pareado(&vars[0], &vars[1], en),
        "varios_grupos" => varios_grupos(&y, &g, en),
        "medidas_repetidas" => ampliados::medidas_repetidas(en),
        "ancova" => ampliados::ancova([&y, &de("antes"), &g], opcion("errores") == "hc3", en),
        "precision" => ampliados::precision(p, en),
        "porcentajes" => ampliados::porcentajes(p, en),
        "perdidos" => ampliados::perdidos(en),
        "correlaciones" => correlaciones(&opcion("metodo"), en),
        "tabla_cruzada" => tabla_cruzada(&vars[0], &vars[1], en),
        "lineal" => lineal(&y, &vars.join(" + "), &opcion("errores"), &par["opciones"]["conjunto"].as_str().and_then(|x| n.get(x)).cloned().unwrap_or_default(), en),
        "logistica" => logistica(&y, &vars.join(" + "), en),
        "moderacion" => ampliados::moderacion([&y, &de("independiente"), &de("moderador")], &vars, opcion("errores") == "hc3", en),
        "mediacion" => mediacion(p, n, [&de("independiente"), &de("mediador"), &y], &vars, en),
        "fiabilidad" => fiabilidad(p, n, en),
        "exploratorio" => exploratorio(p, en),
        "confirmatorio" => confirmatorio(p, n, usados, en),
        "invarianza" => modelos::invarianza(p, n, &g, usados, en),
        "ecuaciones" => modelos::ecuaciones(p, n, usados, en),
        _ => potencia(p, en),
    }
}

fn describir(p: &Pedido, n: &Nombres) -> String {
    let (numeros, categorias): (Vec<_>, Vec<_>) = p.usadas.iter().partition(|x| es_numero(p, x));
    let mut s = String::new();
    if !numeros.is_empty() {
        s += &format!("num <- d[{}]\n", vector(numeros.iter().map(|x| &n[x.as_str()])));
        s += "resumen <- describe(num, quant = c(.25, .75), type = 2)
print(resumen)
intervalos <- do.call(rbind, lapply(num, function(x) {
  y <- x[!is.na(x)]
  e <- if (length(y) > 1) qt(.975, length(y) - 1) * sd(y) / sqrt(length(y)) else NA
  data.frame(perdidos = sum(is.na(x)), li = mean(y) - e, ls = mean(y) + e)
}))
print(intervalos)
";
    }
    for x in categorias {
        s += &format!("print(table(d${0}, useNA = \"ifany\")); print(round(100 * prop.table(table(d${0})), 1))\n", n[x.as_str()]);
    }
    s
}

/// La media, la dispersión y la mediana de cada grupo.
fn por_grupo(y: &str, g: &str) -> String {
    format!("print(aggregate({y} ~ {g}, data = d, FUN = function(x) c(n = length(x), M = mean(x), DE = sd(x), mediana = median(x))))\n")
}

fn levene(y: &str, g: &str) -> String {
    format!("desvio <- abs(d${y} - ave(d${y}, d${g}, FUN = median))\nlevene <- oneway.test(desvio ~ d${g}, var.equal = TRUE)   # Levene, center = median\nprint(levene)\n")
}

fn dos_grupos(y: &str, g: &str, en: bool) -> String {
    por_grupo(y, g)
        + &format!("print(t.test({y} ~ {g}, data = d))\n")
        + &format!("print(hedges_g({y} ~ {g}, data = d))\n")
        + &nota(en, "p exacta si un grupo tiene 8 casos o menos y no hay empates; si no, la aproximada.", "Exact p if one group has 8 cases or fewer and there are no ties; otherwise, the approximate one.")
        + &format!("exacta <- min(table(d${g})) <= 8 && !anyDuplicated(d${y})\nprint(wilcox.test({y} ~ {g}, data = d, exact = exacta))\nprint(rank_biserial({y} ~ {g}, data = d))\n")
        + &levene(y, g)
}

fn pareado(a: &str, b: &str, en: bool) -> String {
    format!("print(t.test(d${b}, d${a}, paired = TRUE))\n")
        + &format!("print(hedges_g(d${b}, d${a}, paired = TRUE))\n")
        + &nota(
            en,
            "Wilcoxon: sin las diferencias que son cero, y redondeando lo que añade la coma flotante (52.3 - 50.1 no es 2.2 exacto), que rompe empates.",
            "Wilcoxon: without the differences that are zero, and rounding off floating-point noise (52.3 - 50.1 is not exactly 2.2), which breaks ties.",
        )
        + &nota(en, "p exacta hasta 50 casos sin empates ni ceros, y hasta 13 con ellos; si no, la aproximada sin corrección de continuidad.", "Exact p up to 50 cases without ties or zeros, and up to 13 with them; otherwise, the approximate one without continuity correction.")
        + &format!(
            "dif <- round((d${b} - d${a}) / max(abs(c(d${a}, d${b}))), 12)
x <- dif[dif != 0]
rangos <- rank(abs(x))
W <- min(sum(rangos[x > 0]), sum(rangos[x < 0]))
limpio <- length(x) == length(dif) && !anyDuplicated(abs(x))
if (!limpio && length(dif) <= 13) {{
  sumas <- as.matrix(expand.grid(rep(list(0:1), length(x)))) %*% rangos   # todas las combinaciones de signos
  p_w <- min(1, 2 * mean(sumas <= W + 1e-9))
}} else {{
  p_w <- wilcox.test(x, exact = limpio && length(x) <= 50, correct = FALSE)$p.value
}}
cat(\"Wilcoxon: W =\", W, \" p =\", p_w, \"\\n\")
"
        )
}

fn varios_grupos(y: &str, g: &str, en: bool) -> String {
    nota(en, "Un grupo con un solo caso no se puede comparar.", "A group with a single case cannot be compared.")
        + &format!("d <- droplevels(d[ave(d${y}, d${g}, FUN = length) > 1, ])\n")
        + &por_grupo(y, g)
        + &format!(
            "w <- oneway.test({y} ~ {g}, data = d)
print(w)
x <- unname(w$parameter[1] * (w$statistic - 1))
omega2_welch <- max(0, x / (x + nrow(d)))
cat(\"omega2 ({}) =\", omega2_welch, \"\\n\")
m <- aov({y} ~ {g}, data = d)
print(summary(m))
print(eta_squared(m, partial = FALSE))
print(omega_squared(m, partial = FALSE))
print(kruskal.test({y} ~ {g}, data = d))
print(rank_eta_squared({y} ~ {g}, data = d, ci = NULL))
pares <- do.call(rbind, combn(levels(d${g}), 2, simplify = FALSE, FUN = function(k) {{
  a <- d${y}[d${g} == k[1]]
  b <- d${y}[d${g} == k[2]]
  w <- t.test(a, b)
  data.frame(par = paste(k, collapse = \" - \"), dif = mean(a) - mean(b), li = w$conf.int[1], ls = w$conf.int[2], p = w$p.value, g = hedges_g(a, b, ci = NULL)$Hedges_g)
}}))
pares$p_holm <- p.adjust(pares$p, \"holm\")
print(pares)
",
            if en { "from Welch’s F" } else { "F de Welch" }
        )
        + &levene(y, g)
}

fn correlaciones(metodo: &str, en: bool) -> String {
    let mut s = nota(en, "Una fila con un solo dato no entra en ningún par.", "A row with a single value enters no pair.");
    s += &format!(
        "d <- d[rowSums(!is.na(d)) >= 2, ]
print(sapply(d, function(x) c(M = mean(x, na.rm = TRUE), DE = sd(x, na.rm = TRUE))))
r <- corr.test(d, method = {}, adjust = \"holm\")
print(r, short = FALSE)
",
        cadena(metodo)
    );
    if metodo == "spearman" {
        s += &nota(en, "Los intervalos de RAGIS son los de Bonett y Wright (2000); los de corr.test son los de Fisher, pensados para Pearson, y salen más estrechos.", "RAGIS’s intervals are Bonett and Wright’s (2000); those of corr.test are Fisher’s, meant for Pearson, and come out narrower.");
        s += "bonett_wright <- do.call(rbind, combn(names(d), 2, simplify = FALSE, FUN = function(k) {
  x <- na.omit(d[k])
  rs <- cor(x[[1]], x[[2]], method = \"spearman\")
  z <- atanh(max(-.999999, min(.999999, rs)))
  e <- qnorm(.975) * sqrt((1 + rs^2 / 2) / (nrow(x) - 3))
  data.frame(par = paste(k, collapse = \" - \"), n = nrow(x), rs = rs, li = tanh(z - e), ls = tanh(z + e))
}))
print(bonett_wright)
";
    }
    s
}

fn tabla_cruzada(a: &str, b: &str, en: bool) -> String {
    format!(
        "t <- table(d${a}, d${b})
print(addmargins(t))
print(round(100 * prop.table(t, 1), 1))   # % {}
x <- chisq.test(t, correct = FALSE)
print(x)
print(x$stdres)
print(cramers_v(t, adjust = FALSE))
if (all(dim(t) == 2)) {{
  fisher <- fisher.test(t)
  print(fisher)
",
        if en { "by row" } else { "por filas" }
    ) + "  "
        + &nota(en, "La OR de RAGIS es la de la muestra (con 0.5 en cada casilla si hay algún cero); la de fisher.test es la condicional.", "RAGIS’s OR is the sample one (adding 0.5 to each cell if there is a zero); that of fisher.test is the conditional one.")
        + "  o <- t + if (any(t == 0)) .5 else 0
  razon <- exp(log(o[1, 1] * o[2, 2] / (o[1, 2] * o[2, 1])) + c(OR = 0, li = -1, ls = 1) * 1.96 * sqrt(sum(1 / o)))
  print(razon)
} else if (mean(x$expected < 5) > .2 || min(x$expected) < 1) {
  "
        + &nota(en, "Casillas con pocos casos: p por simulación. Cambia un poco con la semilla.", "Cells with few cases: p by simulation. It varies slightly with the seed.")
        + "  set.seed(20260101)
  print(chisq.test(t, simulate.p.value = TRUE, B = 9999))
}
"
}

/// El VIF de cada columna del modelo, como en RAGIS.
fn vif(en: bool) -> String {
    nota(
        en,
        "VIF de cada columna del modelo. car::vif() da otra cosa con categorías (GVIF) y, en la logística, usa los pesos del modelo.",
        "VIF of each model column. car::vif() gives something else with categories (GVIF) and, in logistic regression, uses the model weights.",
    ) + "if (ncol(X) > 1) {\n  vif_columnas <- diag(solve(cor(X)))\n  print(vif_columnas)\n}\n"
}

fn lineal(y: &str, xs: &str, errores: &str, juntos: &str, en: bool) -> String {
    let mut s = format!("m <- lm({y} ~ {xs}, data = d)\nprint(summary(m))\n");
    s += &if errores == "cr2" {
        super::agrupados::tabla(juntos, en)
    } else if errores == "hc3" {
        nota(en, "Errores típicos robustos (HC3): son los que enseña RAGIS.", "Robust standard errors (HC3): the ones RAGIS shows.")
            + "V <- vcovHC(m, type = \"HC3\")\nprint(waldtest(m, vcov = V))\nprint(coeftest(m, vcov. = V))\nprint(coefci(m, vcov. = V))\n"
    } else {
        "print(confint(m))\n".into()
    };
    s += &format!("X <- model.matrix(m)[, -1, drop = FALSE]\nbeta <- coef(m)[-1] * apply(X, 2, sd) / sd(d${y})   # {}\nprint(beta)\n", if en { "standardised" } else { "estandarizados" });
    s += &vif(en);
    s + "print(bptest(m))\ncook <- max(cooks.distance(m))\ncat(\"Cook:\", cook, \"\\n\")\npar(mfrow = c(2, 2))\nplot(m)\npar(mfrow = c(1, 1))\n"
}

fn logistica(y: &str, xs: &str, en: bool) -> String {
    let (predice, frente) = if en { ("Predicted event:", "versus") } else { ("Se predice:", "frente a") };
    format!(
        "cat(\"{predice}\", levels(d${y})[2], \"{frente}\", levels(d${y})[1], \"\\n\")
m <- glm({y} ~ {xs}, data = d, family = binomial, control = glm.control(epsilon = 1e-12, maxit = 100))
print(summary(m))
print(exp(cbind(OR = coef(m), confint.default(m))))
nulo <- update(m, . ~ 1)
print(anova(nulo, m, test = \"Chisq\"))
p <- fitted(m)
si <- m$y == 1
ajuste <- c(
  Nagelkerke = (1 - exp((m$deviance - m$null.deviance) / nobs(m))) / (1 - exp(-m$null.deviance / nobs(m))),
  AUC = (sum(rank(p)[si]) - sum(si) * (sum(si) + 1) / 2) / (sum(si) * sum(!si))
)
print(ajuste)
X <- model.matrix(m)[, -1, drop = FALSE]
"
    ) + &vif(en)
}

fn mediacion(p: &Pedido, n: &Nombres, [x, m, y]: [&str; 3], covariables: &[String], en: bool) -> String {
    let hay_categorias = p.parametros["vars"].as_array().into_iter().flatten().filter_map(Value::as_str).any(|v| !es_numero(p, v));
    let mas = |v: &[String]| v.iter().map(|v| format!(" + {v}")).collect::<String>();
    // lavaan no entiende de categorías: van en columnas de 0 y 1, como en RAGIS
    let (previo, extra, cierra) = if hay_categorias {
        let mut nuevo = "cov".to_string();
        while n.values().any(|v| v.starts_with(&nuevo)) {
            nuevo.push('_');
        }
        let previo = nota(en, "Las covariables, con las categorías en columnas de 0 y 1 frente a la primera:", "Covariates, with categories as 0/1 columns against the first one:")
            + &format!("cov <- data.frame(model.matrix(~ {}, data = d)[, -1, drop = FALSE])\nprint(names(cov))\nnames(cov) <- paste0(\"{nuevo}\", seq_along(cov))\nd <- cbind(d[{}], cov)\nmas <- paste0(\" + \", names(cov), collapse = \"\")\n", covariables.join(" + "), vector([x, m, y]));
        (previo, "', mas, '".to_string(), true)
    } else {
        (String::new(), mas(covariables), false)
    };
    let (abre, cierra) = if cierra { ("paste0('", "')") } else { ("'", "'") };
    let c = if hay_categorias { "mas".to_string() } else { cadena(&mas(covariables)) };
    previo
        + &format!(
            "modelo <- {abre}
  {m} ~ a*{x}{extra}
  {y} ~ c1*{x} + b*{m}{extra}
  indirecto := a*b
  total := c1 + a*b
{cierra}
set.seed(20260101)
m <- sem(modelo, data = d, se = \"bootstrap\", bootstrap = {})
print(parameterEstimates(m, boot.ci.type = \"perc\", standardized = TRUE))
",
            numero(p.parametros["opciones"]["remuestras"].as_str().and_then(|x| x.parse().ok()).unwrap_or(5000.0))
        )
        + &nota(
            en,
            "El intervalo de a*b sale de remuestras al azar: con otro generador cambia un poco. Los errores y las p de a, b, c y c' que enseña RAGIS son los de la regresión:",
            "The interval of a*b comes from random resamples: it changes slightly with another generator. The errors and p values of a, b, c and c' shown by RAGIS are those of the regressions:",
        )
        + &format!(
            "camino <- function(formula, v) {{
  r <- lm(as.formula(formula), data = d)
  c(summary(r)$coefficients[v, ], confint(r)[v, ])
}}
caminos <- rbind(
  a = camino(paste0(\"{m} ~ {x}\", {c}), \"{x}\"),
  b = camino(paste0(\"{y} ~ {x} + {m}\", {c}), \"{m}\"),
  \"c (total)\" = camino(paste0(\"{y} ~ {x}\", {c}), \"{x}\"),
  \"c' (directo)\" = camino(paste0(\"{y} ~ {x} + {m}\", {c}), \"{x}\")
)
print(caminos)
"
        )
}

fn fiabilidad(p: &Pedido, n: &Nombres, en: bool) -> String {
    let op = &p.parametros["opciones"];
    let inv: Vec<&str> = op["invertidos"].as_array().into_iter().flatten().filter_map(|x| Some(n.get(x.as_str()?)?.as_str())).collect();
    let mut s = String::new();
    if let (false, Some((a, b))) = (inv.is_empty(), op["minimo"].as_f64().zip(op["maximo"].as_f64())) {
        s += &format!("inv <- {}\nd[inv] <- {} - d[inv]\n", vector(inv), numero(a + b));
    }
    s += "alfa <- alpha(d)\nprint(alfa)\n";
    s += &nota(
        en,
        "omega con las cargas de un solo factor, en las unidades de los ítems, como la suma que se usa. psych::omega(d, nfactors = 1) da otra: estandariza los ítems y da la vuelta por su cuenta a los que cargan en negativo.",
        "omega from the loadings of a single factor, in the units of the items, like the sum that is used. psych::omega(d, nfactors = 1) gives another one: it standardises the items and reverses by itself those that load negatively.",
    );
    s + "f <- factanal(d, 1)
carga <- f$loadings[, 1] * ifelse(sum(f$loadings[, 1]) < 0, -1, 1)
print(carga)
de <- sapply(d, sd)
omega_ml <- sum(carga * de)^2 / (sum(carga * de)^2 + sum(f$uniquenesses * de^2))
cat(\"omega =\", omega_ml, \"\\n\")
"
}

fn exploratorio(p: &Pedido, en: bool) -> String {
    let op = &p.parametros["opciones"];
    let (ejes, rotacion) = (op["extraccion"] == "ejes", op["rotacion"].as_str().unwrap_or("oblimin"));
    let factores = op["factores"].as_f64().map_or("max(1, k$ncomp, na.rm = TRUE)".into(), numero);
    let mut s = format!(
        "kmo <- KMO(d)
print(kmo)
print(cortest.bartlett(cor(d), n = nrow(d)))
{}set.seed(20260101)
k <- fa.parallel(d, fa = \"pc\", quant = .95, n.iter = 300)
q <- {factores}
",
        nota(
            en,
            "Análisis paralelo: el corte sale de datos al azar. Si un valor propio queda justo en el límite, aquí puede salir un factor más o menos que en RAGIS.",
            "Parallel analysis: the cut-off comes from random data. If an eigenvalue is right at the limit, there may be one factor more or fewer here than in RAGIS.",
        )
    );
    let extrae = |rota: &str| format!("f <- fa(d, nfactors = q, rotate = {rota}, fm = {})\n", if ejes { "\"pa\", min.err = 1e-8, max.iter = 2000" } else { "\"ml\"" });
    s += &match rotacion {
        "varimax" => {
            extrae("\"none\"")
                + &nota(
                    en,
                    "varimax() de R se para antes de llegar al máximo (las cargas cambian en la segunda cifra); con esta tolerancia sí llega, como RAGIS.",
                    "R’s varimax() stops before reaching the maximum (loadings change in the second decimal); with this tolerance it gets there, like RAGIS.",
                )
                + "if (q > 1) f$loadings <- structure(GPArotation::Varimax(unclass(f$loadings), normalize = TRUE, eps = 1e-8, maxit = 10000)$loadings, class = \"loadings\")\nprint(f$loadings, cutoff = .3, sort = TRUE)\nprint(f$communality)\n"
        }
        "ninguna" => extrae("\"none\"") + "print(f, cut = .3, sort = TRUE)\n",
        _ => extrae("if (q > 1) \"oblimin\" else \"none\"") + "print(f, cut = .3, sort = TRUE)\n",
    };
    s
}

fn confirmatorio(p: &Pedido, n: &Nombres, usados: &mut BTreeSet<String>, en: bool) -> String {
    let (mut modelo, mut nombres) = (String::new(), String::new());
    for f in p.parametros["opciones"]["modelo"].as_array().into_iter().flatten() {
        let items: Vec<&str> = f["items"].as_array().into_iter().flatten().filter_map(|x| n.get(x.as_str()?).map(String::as_str)).collect();
        let nombre = f["nombre"].as_str().unwrap_or("F");
        let corto = llano(nombre, usados);
        if corto != nombre {
            nombres += &format!("# {corto}: {}\n", comentario(nombre));
        }
        modelo += &format!("  {corto} =~ {}\n", items.join(" + "));
    }
    format!(
        "{nombres}modelo <- '
{modelo}'
m <- cfa(modelo, data = d, std.lv = TRUE)
print(summary(m, fit.measures = TRUE, standardized = TRUE, rsquare = TRUE))
estandar <- standardizedSolution(m)
cargas <- estandar[estandar$op == \"=~\", ]
print(cargas)
"
    ) + &nota(en, "Fiabilidad compuesta y varianza media extraída (AVE) de cada factor:", "Composite reliability and average variance extracted (AVE) of each factor:")
        + "fiabilidad <- do.call(rbind, lapply(split(abs(cargas$est.std), factor(cargas$lhs, unique(cargas$lhs))), function(l) data.frame(compuesta = sum(l)^2 / (sum(l)^2 + sum(1 - l^2)), AVE = mean(l^2))))
print(fiabilidad)
print(round(resid(m, type = \"cor.bollen\")$cov, 3))

"
        + &nota(
            en,
            "Con ítems de pocas opciones (hasta 5) es preferible tratarlos como ordinales. Solo se calcula si ninguno tiene más de 7 valores distintos.",
            "With items of few options (up to 5), treating them as ordinal is preferable. Only computed if none has more than 7 distinct values.",
        )
        + "if (all(sapply(d, function(x) length(unique(x))) <= 7)) {
  o <- cfa(modelo, data = d, std.lv = TRUE, ordered = TRUE, estimator = \"WLSMV\")
  print(summary(o, fit.measures = TRUE, standardized = TRUE))
}
"
}

fn potencia(p: &Pedido, en: bool) -> String {
    let op = &p.parametros["opciones"];
    let num = |k: &str, o: f64| op[k].as_f64().unwrap_or(o);
    let tope = if op["para"] == "correlacion" { 0.9999 } else { f64::MAX };
    let (e, a, k, pierde) = (numero(num("efecto", 0.5).abs().min(tope)), numero(num("alfa", 0.05)), numero(num("grupos", 3.0)), num("perdida", 0.0).clamp(0.0, 90.0));
    let para = op["para"].as_str().unwrap_or("");
    // cuántas personas en total, y las que hacen falta como poco para que haya algo que calcular
    let (prueba, total, minimo) = match para {
        "dos_grupos" => (format!("pwr.t.test(d = {e}, sig.level = {a}, power = pw, type = \"two.sample\")"), "2 * ceiling(r$n)".to_string(), "4".to_string()),
        "pareado" => (format!("pwr.t.test(d = {e}, sig.level = {a}, power = pw, type = \"paired\")"), "ceiling(r$n)".into(), "3".into()),
        "varios_grupos" => (format!("pwr.anova.test(k = {k}, f = {e}, sig.level = {a}, power = pw)"), format!("{k} * ceiling(r$n)"), format!("2 * {k}")),
        "correlacion" => (format!("pwr.r.test(r = {e}, sig.level = {a}, power = pw)"), format!("ceiling(((qnorm(1 - {a} / 2) + qnorm(pw)) / atanh({e}))^2 + 3)"), "4".into()),
        _ => (format!("pwr.f2.test(u = {k}, f2 = {e}, sig.level = {a}, power = pw)"), format!("ceiling(r$v) + {k} + 1"), format!("{k} + 2")),
    };
    let mut s = match para {
        "dos_grupos" | "varios_grupos" => nota(en, "n es por grupo.", "n is per group."),
        "regresion" => nota(en, "El total es v + número de predictores + 1.", "The total is v + number of predictors + 1."),
        "correlacion" => nota(en, "El total sale de la z de Fisher, como en RAGIS; pwr usa una aproximación algo distinta y puede pedir una persona menos.", "The total comes from Fisher’s z, as in RAGIS; pwr uses a slightly different approximation and may ask for one person fewer."),
        _ => String::new(),
    };
    s += &format!("total <- c()\nfor (pw in c(.80, .90, .95)) {{\n  r <- tryCatch({prueba}, error = function(e) list(n = 0, v = 0))   # {}\n  print(r)\n  total[paste0(100 * pw, \" %\")] <- max({minimo}, {total})\n}}\ncat(\"{}\\n\")\nprint(total)\n", if en { "with a huge effect, pwr finds no n" } else { "con un efecto enorme, pwr no encuentra una n" }, if en { "People in total, by power:" } else { "Personas en total, según la potencia:" });
    if pierde > 0.0 {
        s += &format!("print(ceiling(total / (1 - {} / 100)))   # {} {} %\n", numero(pierde), if en { "if you lose" } else { "si se pierde el" }, numero(pierde));
    }
    s
}
