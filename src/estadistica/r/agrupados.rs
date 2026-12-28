//! CR2 y sus grados de libertad en R sin paquetes: se lee entero y se puede comprobar con clubSandwich.
use super::nota;

const CR2: &str = r#"cr2 <- function(m, grupo) {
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
"#;

pub fn funcion(en: bool) -> String {
    nota(en, "Errores robustos por grupos, válidos con pocos grupos: CR2 (Bell y McCaffrey, 2002), grados de libertad de Satterthwaite y prueba conjunta de Pustejovsky y Tipton (2018).", "Cluster-robust errors, valid with few clusters: CR2 (Bell & McCaffrey, 2002), Satterthwaite degrees of freedom, and the joint test of Pustejovsky and Tipton (2018).")
        + &nota(en, "Lo mismo con el paquete clubSandwich: coef_test(m, vcov = \"CR2\", cluster = grupo).", "The same with the clubSandwich package: coef_test(m, vcov = \"CR2\", cluster = grupo).")
        + CR2
}

pub fn tabla(g: &str, en: bool) -> String {
    funcion(en)
        + &format!("grupos <- cr2(m, d${g})\ne <- sqrt(diag(grupos$V))\ntabla <- data.frame(b = coef(m), error = e, t = coef(m) / e, gl = grupos$gl, p = 2 * pt(-abs(coef(m) / e), grupos$gl),\n                    bajo = coef(m) - qt(.975, grupos$gl) * e, alto = coef(m) + qt(.975, grupos$gl) * e)\nprint(tabla)\nprint(grupos$global)\n")
}
