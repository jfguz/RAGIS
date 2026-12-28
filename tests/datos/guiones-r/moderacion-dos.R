# RAGIS X.Y.Z · moderacion
# Paquetes que hacen falta (una sola vez):
# install.packages(c("sandwich", "lmtest"))
faltan <- Filter(function(x) !requireNamespace(x, quietly = TRUE), c("sandwich", "lmtest"))
if (length(faltan)) stop("Faltan paquetes de R. Ejecuta esto una vez: install.packages(c(", paste0('"', faltan, '"', collapse = ", "), "))", call. = FALSE)
if (!file.exists("datos.csv")) stop("No encuentro datos.csv. Ponlo junto a este guion y, en RStudio, elige Session > Set Working Directory > To Source File Location.", call. = FALSE)
library(sandwich)
library(lmtest)

d <- read.csv("datos.csv", colClasses = "character", check.names = FALSE, encoding = "UTF-8", na.strings = "")
d <- d[c("Satisfacción vital", "¿Tratamiento?", "sexo", "Edad (años)")]
names(d) <- c("Satisfacci_n_vital", "v_Tratamiento_", "sexo", "Edad__a_os_")
# Las categorías, en el orden de RAGIS: el de sus códigos, igual en cualquier equipo.
en_orden <- function(x) {
  u <- sort(unique(x), method = "radix")
  if (all(grepl("^-?[0-9]+([.][0-9]+)?$", u))) u <- u[order(as.numeric(u))]   # 1, 2, 10
  factor(x, levels = u)
}
# Dos códigos con la misma etiqueta siguen siendo dos categorías.
rotular <- function(x, codigos, rotulos) {
  i <- match(x, codigos)
  make.unique(ifelse(is.na(i), x, rotulos[i]), sep = " ")
}
d$Satisfacci_n_vital <- as.numeric(d$Satisfacci_n_vital)
d$v_Tratamiento_ <- en_orden(d$v_Tratamiento_)
d$sexo <- en_orden(d$sexo)
levels(d$sexo) <- rotular(levels(d$sexo), c("1", "2"), c("Varón", "Mujer"))
d$Edad__a_os_ <- as.numeric(d$Edad__a_os_)
d <- droplevels(na.omit(d))
cat("Filas completas:", nrow(d), "\n")

# Lo que tiene dos valores va como dos grupos; lo demás, restada su media.
dos <- function(v) if (!is.factor(v) && length(unique(v)) == 2) factor(v) else v
y <- d$Satisfacci_n_vital
x <- dos(d$v_Tratamiento_)
x <- if (is.factor(x)) as.numeric(x) - 1 else x - mean(x)
en_grupos <- is.factor(dos(d$sexo))
w <- if (en_grupos) dos(d$sexo) else d$sexo - mean(d$sexo)
C <- scale(model.matrix(~ Edad__a_os_, data = d)[, -1, drop = FALSE], scale = FALSE)
robusta <- function(m) vcovHC(m, type = "HC3")
completo <- lm(y ~ x * w + C)
sin <- lm(y ~ x + w + C)
V <- robusta(completo)
print(coeftest(completo, vcov. = V))
print(coefci(completo, vcov. = V))
interaccion <- waldtest(sin, completo, vcov = V)
print(interaccion)
R2 <- c(summary(sin)$r.squared, summary(completo)$r.squared)
delta <- c(dR2 = diff(R2), f2 = diff(R2) / (1 - R2[2]))
print(delta)
gl <- df.residual(completo)
# El efecto de x en cada punto del moderador: el modelo otra vez, con el cero puesto ahí.
alli <- function(w) {
  r <- lm(y ~ x * w + C)
  c(coeftest(r, vcov. = robusta(r))["x", ], coefci(r, vcov. = robusta(r))["x", ])
}
efectos <- if (en_grupos) t(sapply(levels(w), function(g) alli(relevel(w, g)))) else t(sapply(c("−1 DE" = -sd(w), "Media" = 0, "+1 DE" = sd(w)), function(k) alli(w - k)))
print(efectos)
if (en_grupos && nlevels(w) > 2) {
  pares <- do.call(rbind, combn(levels(w), 2, simplify = FALSE, FUN = function(k) {
    r <- lm(y ~ x * relevel(w, k[1]) + C)
    i <- match(k[2], setdiff(levels(w), k[1]))
    z <- coeftest(r, vcov. = robusta(r))
    data.frame(par = paste(rev(k), collapse = " - "), t(z[grep("^x:", rownames(z))[i], ]), check.names = FALSE)
  }))
  pares$p_holm <- p.adjust(pares[[5]], "holm")
  print(pares)
}
if (!en_grupos) {
  # Johnson-Neyman: dónde el efecto de x empieza o deja de distinguirse de cero (5 %).
  b <- coef(completo)
  k <- qt(.975, gl)^2
  u <- polyroot(c(b[["x"]]^2 - k * V["x", "x"], 2 * (b[["x"]] * b[["x:w"]] - k * V["x", "x:w"]), b[["x:w"]]^2 - k * V["x:w", "x:w"]))
  jn <- sort(Re(u[abs(Im(u)) < 1e-6 * Mod(u)])) + mean(d$sexo)
  print(jn)
  print(range(d$sexo))
  eje <- seq(min(w), max(w), length.out = 50)
  curva <- t(sapply(eje, function(k) alli(w - k)))
  matplot(eje + mean(d$sexo), curva[, c(1, 5, 6)], type = "l", lty = c(1, 2, 2), col = 1, xlab = "sexo", ylab = "Efecto de x (b) e IC 95 %")
  abline(h = 0, v = jn, lty = 3)
}
# Lo menor que esta muestra detecta con un 80 % de potencia.
q <- interaccion$Df[2]
f2_minimo <- uniroot(function(f2) pf(qf(.95, q, gl), q, gl, ncp = f2 * nrow(d), lower.tail = FALSE) - .8, c(1e-6, 100), tol = 1e-12)$root
cat("f2 =", f2_minimo, "\n")
