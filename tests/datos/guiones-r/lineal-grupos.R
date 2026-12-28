# RAGIS X.Y.Z · lineal
# Paquetes que hacen falta (una sola vez):
# install.packages(c("lmtest"))
faltan <- Filter(function(x) !requireNamespace(x, quietly = TRUE), c("lmtest"))
if (length(faltan)) stop("Faltan paquetes de R. Ejecuta esto una vez: install.packages(c(", paste0('"', faltan, '"', collapse = ", "), "))", call. = FALSE)
if (!file.exists("datos.csv")) stop("No encuentro datos.csv. Ponlo junto a este guion y, en RStudio, elige Session > Set Working Directory > To Source File Location.", call. = FALSE)
library(lmtest)

d <- read.csv("datos.csv", colClasses = "character", check.names = FALSE, encoding = "UTF-8", na.strings = "")
d <- d[c("Satisfacción vital", "Edad (años)", "¿Tratamiento?", "Centro")]
names(d) <- c("Satisfacci_n_vital", "Edad__a_os_", "v_Tratamiento_", "Centro")
# Las categorías, en el orden de RAGIS: el de sus códigos, igual en cualquier equipo.
en_orden <- function(x) {
  u <- sort(unique(x), method = "radix")
  if (all(grepl("^-?[0-9]+([.][0-9]+)?$", u))) u <- u[order(as.numeric(u))]   # 1, 2, 10
  factor(x, levels = u)
}
d$Satisfacci_n_vital <- as.numeric(d$Satisfacci_n_vital)
d$Edad__a_os_ <- as.numeric(d$Edad__a_os_)
d$v_Tratamiento_ <- en_orden(d$v_Tratamiento_)
d$Centro <- en_orden(d$Centro)
d <- droplevels(na.omit(d))
cat("Filas completas:", nrow(d), "\n")

m <- lm(Satisfacci_n_vital ~ Edad__a_os_ + v_Tratamiento_, data = d)
print(summary(m))
# Errores robustos por grupos, válidos con pocos grupos: CR2 (Bell y McCaffrey, 2002), grados de libertad de Satterthwaite y prueba conjunta de Pustejovsky y Tipton (2018).
# Lo mismo con el paquete clubSandwich: coef_test(m, vcov = "CR2", cluster = grupo).
cr2 <- function(m, grupo) {
  X <- model.matrix(m)
  M <- solve(crossprod(X))
  filas <- split(seq_len(nrow(X)), grupo, drop = TRUE)
  A <- lapply(filas, function(i) {
    x <- X[i, , drop = FALSE]
    h <- eigen(diag(length(i)) - x %*% M %*% t(x), symmetric = TRUE)
    h$vectors %*% (ifelse(h$values > 1e-10, 1 / sqrt(pmax(h$values, 1e-10)), 0) * t(h$vectors)) %*% x %*% M
  })
  V <- Reduce(`+`, Map(function(a, i) tcrossprod(crossprod(a, residuals(m)[i])), A, filas))
  # lo que cada pareja de grupos comparte en dos contrastes
  P <- function(a, b) {
    w <- function(z) sapply(names(filas), function(g) crossprod(X[filas[[g]], , drop = FALSE], A[[g]] %*% z))
    diag(sapply(A, function(q) sum((q %*% a) * (q %*% b)))) - t(w(a)) %*% M %*% w(b)
  }
  I <- diag(ncol(X))
  gl <- apply(I, 2, function(z) { p <- P(z, z); sum(diag(p))^2 / sum(p^2) })
  # todos los predictores a la vez (AHT)
  k <- ncol(X) - 1
  C <- I[, -1, drop = FALSE]
  h <- eigen(t(C) %*% M %*% C, symmetric = TRUE)
  C <- C %*% h$vectors %*% (h$values^-0.5 * t(h$vectors))
  v <- 0
  for (s in 1:k) for (t in 1:k) v <- v + sum(P(C[, s], C[, s]) * P(C[, t], C[, t])) + sum(P(C[, s], C[, t]) * P(C[, t], C[, s]))
  eta <- k * (k + 1) / v
  b <- coef(m)[-1]
  F <- if (eta > k - 1 && qr(V[-1, -1])$rank == k) drop((eta - k + 1) / (eta * k) * b %*% solve(V[-1, -1], b)) else NA
  # si lo que no cambia dentro de cada grupo basta para distinguirlos todos, su error no se puede estimar
  fija <- apply(X, 2, function(x) all(sapply(filas, function(i) diff(range(x[i]))) < 1e-12))
  if (any(fija) && qr(X[sapply(filas, `[`, 1), fija, drop = FALSE])$rank == length(filas)) {
    diag(V)[fija] <- gl[fija] <- NA
    F <- NA
  }
  dimnames(V) <- list(names(coef(m)), names(coef(m)))
  list(V = V, gl = gl, global = c(F = F, gl1 = k, gl2 = eta - k + 1, p = pf(F, k, eta - k + 1, lower.tail = FALSE)))
}
grupos <- cr2(m, d$Centro)
e <- sqrt(diag(grupos$V))
tabla <- data.frame(b = coef(m), error = e, t = coef(m) / e, gl = grupos$gl, p = 2 * pt(-abs(coef(m) / e), grupos$gl),
                    bajo = coef(m) - qt(.975, grupos$gl) * e, alto = coef(m) + qt(.975, grupos$gl) * e)
print(tabla)
print(grupos$global)
X <- model.matrix(m)[, -1, drop = FALSE]
beta <- coef(m)[-1] * apply(X, 2, sd) / sd(d$Satisfacci_n_vital)   # estandarizados
print(beta)
# VIF de cada columna del modelo. car::vif() da otra cosa con categorías (GVIF) y, en la logística, usa los pesos del modelo.
if (ncol(X) > 1) {
  vif_columnas <- diag(solve(cor(X)))
  print(vif_columnas)
}
print(bptest(m))
cook <- max(cooks.distance(m))
cat("Cook:", cook, "\n")
par(mfrow = c(2, 2))
plot(m)
par(mfrow = c(1, 1))
