//! El guion de R de los análisis con imputación múltiple: mice rellena, y lo demás es R sin paquetes, a la vista.
use super::{nota, Pedido};

/// Las reglas de Rubin, y cómo se pasan todas las copias por ellas.
const RUBIN: &str = r#"rubin <- function(q, u, gl) {
  m <- nrow(q)
  dentro <- colMeans(u)
  entre <- (1 + 1 / m) * apply(q, 2, var)
  total <- dentro + entre
  lambda <- pmax(entre / total, 1e-4)
  viejos <- (m - 1) / lambda^2
  vistos <- (gl + 1) / (gl + 3) * gl * (1 - lambda)
  gl <- ifelse(is.finite(gl), viejos * vistos / (viejos + vistos), viejos)
  e <- sqrt(total)
  est <- colMeans(q)
  r <- entre / dentro
  data.frame(estimacion = est, error = e, gl = gl, bajo = est - qt(.975, gl) * e, alto = est + qt(.975, gl) * e,
             p = 2 * pt(-abs(est / e), gl), fmi = (r + 2 / (gl + 3)) / (r + 1))
}
"#;

const UNIR: &str = r#"cada <- lapply(copias, una)
filas <- function(k) do.call(rbind, lapply(cada, function(z) rep_len(z[[k]], length(z$q))))
junto <- rubin(filas("q"), filas("u"), colMeans(filas("gl")))
rownames(junto) <- names(cada[[1]]$q)
print(junto)
"#;

/// Todos los predictores a la vez (D1, con los grados de libertad de Reiter) y R², por la z de Fisher.
const GLOBAL: &str = r#"k <- length(cada[[1]]$q) - 1
m <- length(cada)
Q <- filas("q")[, -1, drop = FALSE]
Q0 <- colMeans(Q)
U0 <- Reduce(`+`, lapply(cada, function(z) z$V[-1, -1, drop = FALSE])) / m
r <- (1 + 1 / m) * sum(diag(cov(Q) %*% solve(U0))) / k
F <- drop(Q0 %*% solve((1 + r) * U0, Q0)) / k
if (k == 1) {
  gl2 <- junto$gl[2]
} else {
  t <- k * (m - 1)
  gl <- cada[[1]]$gl
  a <- r * t / (t - 2)
  vistos <- (gl + 1) / (gl + 3) * gl
  c0 <- 1 / (t - 4)
  c1 <- vistos - 2 * (1 + a)
  c2 <- vistos - 4 * (1 + a)
  gl2 <- 4 + 1 / (1 / c2 + c0 * (a^2 * c1 / ((1 + a)^2 * c2) + 8 * a^2 * c1 / ((1 + a) * c2^2) + 4 * a^2 / ((1 + a) * c2) +
                                  4 * a^2 / (c2 * c1) + 16 * a^2 * c1 / c2^3 + 8 * a^2 / c2^2))
}
R2 <- tanh(mean(atanh(sqrt(sapply(cada, `[[`, "R2")))))^2
global <- c(F = F, gl1 = k, gl2 = gl2, p = pf(F, k, gl2, lower.tail = FALSE), R2 = R2)
print(global)
"#;

pub fn imputado(p: &Pedido, y: &str, g: &str, vars: &[String], juntos: Option<&str>, en: bool) -> String {
    let op = &p.parametros["opciones"];
    let n = |k: &str| op[k].as_f64().unwrap_or(0.0);
    let norm = op["numeros"] == "norm";
    let usa: Vec<&str> = [y, g].into_iter().filter(|x| !x.is_empty()).chain(vars.iter().map(String::as_str)).collect();
    let mut s = String::new();
    if let Some(j) = juntos {
        // el grupo no se imputa: quien no lo tiene, no entra
        s += &format!("quien <- d${j}\nd <- d[!is.na(quien), {}]\nquien <- quien[!is.na(quien)]\n", if usa.contains(&j) { String::new() } else { format!("names(d) != {}", super::cadena(j)) });
        s += &super::agrupados::funcion(en);
        s += &format!("lleno <- rowSums(!is.na(d[{}])) > 0\nd <- d[lleno, ]\nquien <- quien[lleno]\n\n", super::vector(&usa));
    } else {
        s += &format!("d <- d[rowSums(!is.na(d[{}])) > 0, ]\n\n", super::vector(&usa));
    }
    s += &if norm {
        nota(en, "Cada hueco se rellena varias veces: números con una regresión y su azar (norm), categorías con regresión logística.", "Each gap is filled in several times: numbers with a regression and its noise (norm), categories with logistic regression.")
    } else {
        nota(en, "Cada hueco se rellena varias veces: números con el valor de una persona parecida (pmm), categorías con regresión logística.", "Each gap is filled in several times: numbers with the value of a similar person (pmm), categories with logistic regression.")
    };
    s += &nota(en, "El azar de R no es el de RAGIS: los números se parecen, no son iguales. Con más copias se acercan.", "R’s random numbers are not RAGIS’s: results are close, not identical. With more copies they get closer.");
    s += &format!("{}imp <- mice(d, m = {}, maxit = {}, seed = {}, printFlag = FALSE{})\nprint(imp$loggedEvents)\nplot(imp)\ncopias <- complete(imp, \"all\")\n\n", if norm { "metodos <- make.method(d)\nmetodos[metodos == \"pmm\"] <- \"norm\"\n" } else { "" }, n("copias"), n("vueltas"), n("semilla"), if norm { ", method = metodos" } else { "" });
    s += &nota(en, "Las reglas de Rubin, con los grados de libertad de Barnard y Rubin (1999).", "Rubin’s rules, with Barnard and Rubin’s (1999) degrees of freedom.");
    s += RUBIN;
    s += "\n";
    s += &nota(en, "El análisis en una copia: estimaciones, varianzas y grados de libertad.", "The analysis in one copy: estimates, variances and degrees of freedom.");
    s += &match p.analisis.id {
        "describir" => format!(
            "una <- function(x) {{\n  q <- u <- numeric()\n  for (v in {}) {{\n    z <- if (is.factor(x[[v]])) sapply(levels(x[[v]]), function(k) x[[v]] == k) * 1 else cbind(x[[v]])\n    q <- c(q, setNames(colMeans(z), if (is.factor(x[[v]])) paste(v, levels(x[[v]])) else v))\n    u <- c(u, if (is.factor(x[[v]])) colMeans(z) * (1 - colMeans(z)) / nrow(x) else var(x[[v]]) / nrow(x))\n  }}\n  list(q = q, u = u, gl = nrow(x) - 1)\n}}\n",
            super::vector(vars)
        ),
        "dos_grupos" => format!(
            "una <- function(x) {{\n  k <- levels(x${g})\n  a <- x${y}[x${g} == k[1]]\n  b <- x${y}[x${g} == k[2]]\n  va <- var(a) / length(a)\n  vb <- var(b) / length(b)\n  n <- length(a) + length(b)\n  junta <- sqrt(((length(a) - 1) * var(a) + (length(b) - 1) * var(b)) / (n - 2))\n  hedges <- (mean(a) - mean(b)) / junta * exp(lgamma((n - 2) / 2) - lgamma((n - 3) / 2) - log((n - 2) / 2) / 2)\n  list(q = c(diferencia = mean(a) - mean(b), g = hedges), u = c(va + vb, n / (length(a) * length(b)) + hedges^2 / (2 * n)),\n       gl = c((va + vb)^2 / (va^2 / (length(a) - 1) + vb^2 / (length(b) - 1)), n - 2))\n}}\n"
        ),
        "correlaciones" => format!(
            "una <- function(x) {{\n  q <- u <- numeric()\n  v <- {}\n  for (i in 2:length(v)) for (j in 1:(i - 1)) {{\n    r <- cor(x[[v[j]]], x[[v[i]]], method = \"{}\")\n    q[paste(v[j], v[i])] <- atanh(r)\n    u <- c(u, {} / (nrow(x) - 3))\n  }}\n  list(q = q, u = u, gl = Inf)\n}}\n",
            super::vector(vars),
            if op["metodo"] == "spearman" { "spearman" } else { "pearson" },
            if op["metodo"] == "spearman" { "(1 + r^2 / 2)" } else { "1" }
        ),
        "lineal" => format!(
            "una <- function(x) {{\n  m <- lm({y} ~ {}, data = x)\n  V <- {}\n  list(q = coef(m), u = diag(V), V = V, gl = {}, R2 = summary(m)$r.squared)\n}}\n",
            vars.join(" + "),
            match (juntos, op["errores"] == "hc3") {
                (Some(_), _) => "cr2(m, quien)$V",
                (_, true) => "sandwich::vcovHC(m, type = \"HC3\")",
                _ => "vcov(m)",
            },
            if juntos.is_some() { "cr2(m, quien)$gl" } else { "df.residual(m)" }
        ),
        _ => format!(
            "una <- function(x) {{\n  m <- glm({y} ~ {}, data = x, family = binomial, control = list(epsilon = 1e-12))\n  n <- nrow(x)\n  list(q = coef(m), u = diag(vcov(m)), V = vcov(m), gl = df.residual(m),\n       R2 = (1 - exp((m$deviance - m$null.deviance) / n)) / (1 - exp(-m$null.deviance / n)))\n}}\n",
            vars.join(" + ")
        ),
    };
    s += UNIR;
    match p.analisis.id {
        "correlaciones" => s + &nota(en, "De la z de Fisher a la correlación.", "From Fisher’s z to the correlation.") + "print(tanh(junto[c(\"estimacion\", \"bajo\", \"alto\")]))\nprint(p.adjust(junto$p, \"holm\"))\n",
        "lineal" if juntos.is_some() => s,
        "lineal" | "logistica" => s + "\n" + &nota(en, "Todos los predictores a la vez (D1, con los grados de libertad de Reiter, 2007) y R² (Harel, 2009).", "All the predictors at once (D1, with Reiter’s 2007 degrees of freedom) and R² (Harel, 2009).") + GLOBAL,
        _ => s,
    }
}
