//! Los guiones de R de la moderación, las medidas repetidas, la ANCOVA, la precisión de una encuesta y los datos perdidos.
use super::{cadena, nota, Pedido};
use crate::estadistica::leer::numero;

pub fn moderacion([y, x, m]: [&str; 3], covariables: &[String], robusto: bool, en: bool) -> String {
    let (c, mas) = if covariables.is_empty() { (String::new(), "") } else { (format!("C <- scale(model.matrix(~ {}, data = d)[, -1, drop = FALSE], scale = FALSE)\n", covariables.join(" + ")), " + C") };
    let v = if robusto { "vcovHC(m, type = \"HC3\")" } else { "vcov(m)" };
    let di = |es: &str, ing: &str| cadena(if en { ing } else { es });
    nota(en, "Lo que tiene dos valores va como dos grupos; lo demás, restada su media.", "What has two values goes as two groups; the rest, centred on its mean.")
        + &format!("dos <- function(v) if (!is.factor(v) && length(unique(v)) == 2) factor(v) else v
y <- d${y}
x <- dos(d${x})
x <- if (is.factor(x)) as.numeric(x) - 1 else x - mean(x)
en_grupos <- is.factor(dos(d${m}))
w <- if (en_grupos) dos(d${m}) else d${m} - mean(d${m})
{c}robusta <- function(m) {v}
completo <- lm(y ~ x * w{mas})
sin <- lm(y ~ x + w{mas})
V <- robusta(completo)
print(coeftest(completo, vcov. = V))
print(coefci(completo, vcov. = V))
interaccion <- waldtest(sin, completo, vcov = V)
print(interaccion)
R2 <- c(summary(sin)$r.squared, summary(completo)$r.squared)
delta <- c(dR2 = diff(R2), f2 = diff(R2) / (1 - R2[2]))
print(delta)
gl <- df.residual(completo)
")
        + &nota(en, "El efecto de x en cada punto del moderador: el modelo otra vez, con el cero puesto ahí.", "The effect of x at each point of the moderator: the model again, with the zero moved there.")
        + &format!("alli <- function(w) {{
  r <- lm(y ~ x * w{mas})
  c(coeftest(r, vcov. = robusta(r))[\"x\", ], coefci(r, vcov. = robusta(r))[\"x\", ])
}}
efectos <- if (en_grupos) t(sapply(levels(w), function(g) alli(relevel(w, g)))) else t(sapply(c({} = -sd(w), {} = 0, {} = sd(w)), function(k) alli(w - k)))
print(efectos)
if (en_grupos && nlevels(w) > 2) {{
  pares <- do.call(rbind, combn(levels(w), 2, simplify = FALSE, FUN = function(k) {{
    r <- lm(y ~ x * relevel(w, k[1]){mas})
    i <- match(k[2], setdiff(levels(w), k[1]))
    z <- coeftest(r, vcov. = robusta(r))
    data.frame(par = paste(rev(k), collapse = \" - \"), t(z[grep(\"^x:\", rownames(z))[i], ]), check.names = FALSE)
  }}))
  pares$p_holm <- p.adjust(pares[[5]], \"holm\")
  print(pares)
}}
", di("−1 DE", "−1 SD"), di("Media", "Mean"), di("+1 DE", "+1 SD"))
        + "if (!en_grupos) {
  "
        + &nota(en, "Johnson-Neyman: dónde el efecto de x empieza o deja de distinguirse de cero (5 %).", "Johnson-Neyman: where the effect of x starts or stops being distinct from zero (5%).")
        + &format!("  b <- coef(completo)
  k <- qt(.975, gl)^2
  u <- polyroot(c(b[[\"x\"]]^2 - k * V[\"x\", \"x\"], 2 * (b[[\"x\"]] * b[[\"x:w\"]] - k * V[\"x\", \"x:w\"]), b[[\"x:w\"]]^2 - k * V[\"x:w\", \"x:w\"]))
  jn <- sort(Re(u[abs(Im(u)) < 1e-6 * Mod(u)])) + mean(d${m})
  print(jn)
  print(range(d${m}))
  eje <- seq(min(w), max(w), length.out = 50)
  curva <- t(sapply(eje, function(k) alli(w - k)))
  matplot(eje + mean(d${m}), curva[, c(1, 5, 6)], type = \"l\", lty = c(1, 2, 2), col = 1, xlab = {}, ylab = {})
  abline(h = 0, v = jn, lty = 3)
}}
", cadena(m), di("Efecto de x (b) e IC 95 %", "Effect of x (b) and 95% CI"))
        + &nota(en, "Lo menor que esta muestra detecta con un 80 % de potencia.", "The smallest this sample detects with 80% power.")
        + "q <- interaccion$Df[2]
f2_minimo <- uniroot(function(f2) pf(qf(.95, q, gl), q, gl, ncp = f2 * nrow(d), lower.tail = FALSE) - .8, c(1e-6, 100), tol = 1e-12)$root
cat(\"f2 =\", f2_minimo, \"\\n\")
"
}

pub fn medidas_repetidas(en: bool) -> String {
    let di = |es: &str, ing: &str| cadena(if en { ing } else { es });
    "Z <- as.matrix(d)
k <- ncol(Z)
print(data.frame(n = nrow(Z), M = colMeans(Z), DE = apply(Z, 2, sd), mediana = apply(Z, 2, median)))
".to_string()
        + &nota(en, "La F sin corregir y con Greenhouse-Geisser y Huynh-Feldt.", "F uncorrected and with Greenhouse-Geisser and Huynh-Feldt.")
        + "a <- anova(lm(Z ~ 1), X = ~1, test = \"Spherical\")
print(a)
"
        + &nota(
            en,
            "Mauchly, en contrastes ya hechos: mauchly.test(m, X = ~1) da una p algo distinta (cuarta cifra) porque en un término usa el número de medidas en lugar del de contrastes.",
            "Mauchly, on contrasts already made: mauchly.test(m, X = ~1) gives a slightly different p (fourth figure) because one term uses the number of measures instead of that of contrasts.",
        )
        + "contrastes <- contr.helmert(k)
contrastes <- sweep(contrastes, 2, sqrt(colSums(contrastes^2)), \"/\")
V <- cov(Z %*% contrastes)
epsilon_gg <- sum(diag(V))^2 / ((k - 1) * sum(V^2))
cat(\"epsilon (Greenhouse-Geisser) =\", epsilon_gg, \"\\n\")
esfericidad <- tryCatch(mauchly.test(lm(Z %*% contrastes ~ 1)), error = function(e) conditionMessage(e))
print(esfericidad)
largo <- data.frame(y = c(Z), persona = factor(rep(seq_len(nrow(Z)), k)), momento = factor(rep(seq_len(k), each = nrow(Z))))
m <- aov(y ~ momento + Error(persona / momento), data = largo)
print(eta_squared(m))
print(eta_squared(m, generalized = TRUE))
friedman <- friedman.test(Z)
print(friedman)
cat(\"W (Kendall) =\", friedman$statistic / (nrow(Z) * (k - 1)), \"\\n\")
pares <- do.call(rbind, combn(k, 2, simplify = FALSE, FUN = function(i) {
  dif <- Z[, i[2]] - Z[, i[1]]
  if (max(dif) - min(dif) < 1e-12 * max(abs(Z))) return(data.frame(par = paste(colnames(Z)[rev(i)], collapse = \" - \"), dif = mean(dif), li = NA, ls = NA, p = NA, gz = NA))
  w <- t.test(dif)
  data.frame(par = paste(colnames(Z)[rev(i)], collapse = \" - \"), dif = mean(dif), li = w$conf.int[1], ls = w$conf.int[2], p = w$p.value, gz = hedges_g(dif, ci = NULL)$Hedges_g)
}))
pares$p_holm <- p.adjust(pares$p, \"holm\")
print(pares)
"
        + &format!("plot(colMeans(Z), type = \"b\", pch = 19, xaxt = \"n\", xlab = \"\", ylab = {})\naxis(1, at = seq_len(k), labels = colnames(Z))\n", di("Media", "Mean"))
}

pub fn ancova([y, x, g]: [&str; 3], robusto: bool, en: bool) -> String {
    let v = if robusto { "vcovHC(m, type = \"HC3\")" } else { "vcov(m)" };
    nota(en, "Un grupo con un solo caso no se puede comparar.", "A group with a single case cannot be compared.")
        + &format!(
            "d <- droplevels(d[ave(seq_len(nrow(d)), d${g}, FUN = length) > 1, ])
y <- d${y}
x <- d${x} - mean(d${x})   # {}
g <- d${g}
robusta <- function(m) {v}
print(aggregate(cbind(x + mean(d${x}), y) ~ g, FUN = function(v) c(n = length(v), M = mean(v), DE = sd(v))))
m <- lm(y ~ x + g)
V <- robusta(m)
ancova <- waldtest(lm(y ~ x), m, vcov = V)
print(ancova)
print(coeftest(m, vcov. = V))
antes <- coeftest(m, vcov. = V)[\"x\", 3]^2
suma <- drop1(m)[[\"Sum of Sq\"]]
eta2p <- c(antes = suma[2], grupo = suma[3]) / (c(suma[2], suma[3]) + deviance(m))
print(eta2p)
",
            if en { "centred: the constant is the adjusted mean" } else { "centrada: la constante es la media ajustada" }
        )
        + &nota(en, "Medias ajustadas: el modelo otra vez, con cada grupo como referencia.", "Adjusted means: the model again, with each group as reference.")
        + "ajustadas <- t(sapply(levels(g), function(k) {
  r <- lm(y ~ x + relevel(g, k))
  c(coeftest(r, vcov. = robusta(r))[1, 1:2], coefci(r, vcov. = robusta(r))[1, ])
}))
print(ajustadas)
junta <- sigma(lm(y ~ g))
pares <- do.call(rbind, combn(levels(g), 2, simplify = FALSE, FUN = function(k) {
  r <- lm(y ~ x + relevel(g, k[1]))
  i <- 2 + match(k[2], setdiff(levels(g), k[1]))
  data.frame(par = paste(rev(k), collapse = \" - \"), dif = coef(r)[[i]], li = coefci(r, vcov. = robusta(r))[i, 1], ls = coefci(r, vcov. = robusta(r))[i, 2], p = coeftest(r, vcov. = robusta(r))[i, 4], d = coef(r)[[i]] / junta)
}))
pares$p_holm <- p.adjust(pares$p, \"holm\")
print(pares)
"
        + &nota(en, "Que lo de antes pese igual en todos los grupos. Si no, una sola media ajustada los resume mal.", "The earlier measure should weigh the same in every group. If not, a single adjusted mean summarises them poorly.")
        + "distintas <- lm(y ~ x * g)
pendientes <- waldtest(m, distintas, vcov = robusta(distintas))
print(pendientes)
print(bptest(m))
"
}

/// Cuántas personas elegidas al azar simple valdrían lo mismo, como en RAGIS.
fn efectiva(p: &Pedido, n: &str) -> String {
    let op = &p.parametros["opciones"];
    let diseno = numero(op["diseno"].as_f64().unwrap_or(1.0));
    match op["poblacion"].as_f64() {
        Some(x) => format!("{n} / {diseno} * ({0} - 1) / ({0} - {n})", numero(x)),
        None => format!("{n} / {diseno}"),
    }
}

pub fn precision(p: &Pedido, en: bool) -> String {
    let op = &p.parametros["opciones"];
    let num = |k: &str, o: f64| numero(op[k].as_f64().unwrap_or(o));
    let (diseno, poblacion) = (num("diseno", 1.0), op["poblacion"].as_f64().map_or("Inf".into(), numero));
    let confianza = "confianza <- c(\"90 %\" = .90, \"95 %\" = .95, \"99 %\" = .99)\n";
    let mut s = match op["para"].as_str().unwrap_or("") {
        "ya_hecha" => {
            return format!("n <- {}\nx <- {}\n", num("n", 1.0), num("dijeron", 0.0))
                + &nota(en, "El intervalo de Wilson es el de prop.test sin corrección. Con población finita o efecto del diseño, con las personas que valdrían lo mismo elegidas una a una.", "Wilson’s interval is that of prop.test without correction. With a finite population or a design effect, with the people who would be worth the same chosen one by one.")
                + &format!("efectiva <- {}\n{confianza}wilson <- t(sapply(confianza, function(k) prop.test(x / n * efectiva, efectiva, correct = FALSE, conf.level = k)$conf.int))\nprint(100 * x / n)\nprint(100 * wilson)\n", efectiva(p, "n"));
        }
        "media" => format!(
            "margen <- {}\nde <- {}\nN <- {poblacion}\n{confianza}respuestas <- sapply(confianza, function(k) {{\n  n0 <- (qnorm(.5 + k / 2) * de / margen)^2 * {diseno}\n  n <- max(2, floor(n0 / (1 + n0 / N)))   # {}\n  while (n < N && qt(.5 + k / 2, n - 1) * de * sqrt({diseno} * (1 / n - 1 / N)) > margen) n <- n + 1\n  n\n}})\n",
            num("margen", 1.0),
            num("dispersion", 1.0),
            if en { "with the normal; from there, with t" } else { "con la normal; desde ahí, con la t" }
        ),
        _ => format!(
            "margen <- {} / 100\nesperado <- {} / 100\nN <- {poblacion}\n{confianza}respuestas <- sapply(confianza, function(k) {{\n  n0 <- qnorm(.5 + k / 2)^2 * esperado * (1 - esperado) / margen^2 * {diseno}   # Cochran\n  max(2, ceiling(n0 / (1 + (n0 - 1) / N)))\n}})\n",
            num("margen", 5.0),
            num("esperado", 50.0)
        ),
    };
    s += "print(respuestas)\n";
    let pierde = op["perdida"].as_f64().unwrap_or(0.0);
    if pierde > 0.0 {
        s += &format!("print(ceiling(respuestas / (1 - {} / 100)))   # {}\n", numero(pierde), if en { "invitations" } else { "invitaciones" });
    }
    s
}

pub fn porcentajes(p: &Pedido, en: bool) -> String {
    nota(en, "El intervalo de Wilson es el de prop.test sin corrección, con las personas que valdrían lo mismo elegidas una a una.", "Wilson’s interval is that of prop.test without correction, with the people who would be worth the same chosen one by one.")
        + &format!(
            "porcentajes <- lapply(d, function(x) {{
  t <- table(x)
  n <- sum(t)
  efectiva <- {}
  ic <- t(sapply(c(t), function(k) if (is.finite(efectiva)) prop.test(k / n * efectiva, efectiva, correct = FALSE)$conf.int else c(k, k) / n))
  data.frame(n = c(t), porcentaje = 100 * c(t) / n, li = 100 * ic[, 1], ls = 100 * ic[, 2])
}})
print(porcentajes)
",
            efectiva(p, "n")
        )
}

pub fn perdidos(en: bool) -> String {
    "faltan <- colSums(is.na(d))
print(data.frame(faltan, porcentaje = 100 * faltan / nrow(d)))
combinaciones <- sort(table(apply(is.na(d), 1, function(x) paste(names(d)[x], collapse = \"; \"))), decreasing = TRUE)
print(combinaciones)
".to_string()
        + &nota(en, "Little (1988): si quienes dejaron huecos distintos tienen la misma media. Las medias y covarianzas con huecos (algoritmo EM) son las de lavaan.", "Little (1988): whether those with different gaps have the same mean. Means and covariances with gaps (EM algorithm) are lavaan’s.")
        + "num <- names(d)[sapply(d, function(x) is.numeric(x) && length(unique(na.omit(x))) > 1)]
if (length(num) > 1 && anyNA(d[num])) {
  z <- as.data.frame(scale(d[num]))
  z <- z[rowSums(!is.na(z)) > 0, ]
  names(z) <- paste0(\"z\", seq_along(z))
  u <- lavInspect(lavCor(z, missing = \"ml\", output = \"fit\", se = \"none\"), \"sampstat\")
  mu <- as.numeric(u$mean)
  S <- matrix(as.numeric(u$cov), ncol(z))
  little <- c(ji2 = 0, gl = -ncol(z))
  for (filas in split(seq_len(nrow(z)), apply(is.na(z), 1, paste, collapse = \"\"))) {
    o <- !is.na(unlist(z[filas[1], ]))
    e <- colMeans(z[filas, o, drop = FALSE]) - mu[o]
    little <- little + c(length(filas) * sum(e * solve(S[o, o], e)), sum(o))
  }
  p_little <- pchisq(little[[1]], little[[2]], lower.tail = FALSE)
  print(c(little, p = p_little))
}
"
        + &nota(en, "Quienes dejaron un hueco frente a quienes no, en todo lo demás.", "Those who left a gap against those who did not, on everything else.")
        + "comparaciones <- do.call(rbind, lapply(names(d)[faltan >= 2 & faltan <= nrow(d) - 2], function(v) do.call(rbind, lapply(setdiff(names(d), v), function(w) {
  hueco <- is.na(d[[v]])
  a <- na.omit(d[[w]][hueco])
  b <- na.omit(d[[w]][!hueco])
  if (length(a) < 2 || length(b) < 2 || length(unique(c(as.character(a), as.character(b)))) < 2) return(NULL)
  p <- if (is.numeric(a)) t.test(a, b)$p.value else suppressWarnings(chisq.test(table(hueco, droplevels(d[[w]])), correct = FALSE)$p.value)
  data.frame(falta = v, comparada = w, p = p)
}))))
if (!is.null(comparaciones)) {
  comparaciones$p_holm <- p.adjust(comparaciones$p, \"holm\")
  print(comparaciones[order(comparaciones$p), ])
}
"
}
