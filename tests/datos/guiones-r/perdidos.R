# RAGIS X.Y.Z · perdidos
# Paquetes que hacen falta (una sola vez):
# install.packages(c("lavaan"))
faltan <- Filter(function(x) !requireNamespace(x, quietly = TRUE), c("lavaan"))
if (length(faltan)) stop("Faltan paquetes de R. Ejecuta esto una vez: install.packages(c(", paste0('"', faltan, '"', collapse = ", "), "))", call. = FALSE)
if (!file.exists("datos.csv")) stop("No encuentro datos.csv. Ponlo junto a este guion y, en RStudio, elige Session > Set Working Directory > To Source File Location.", call. = FALSE)
library(lavaan)

d <- read.csv("datos.csv", colClasses = "character", check.names = FALSE, encoding = "UTF-8", na.strings = "")
d <- d[c("Satisfacción vital", "Edad (años)", "apoyo.social", "antes", "Centro", "sexo", "nivel")]
names(d) <- c("Satisfacci_n_vital", "Edad__a_os_", "apoyo.social", "antes", "Centro", "sexo", "nivel")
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
d$Edad__a_os_ <- as.numeric(d$Edad__a_os_)
d$apoyo.social <- as.numeric(d$apoyo.social)
d$antes <- as.numeric(d$antes)
d$Centro <- en_orden(d$Centro)
d$sexo <- en_orden(d$sexo)
levels(d$sexo) <- rotular(levels(d$sexo), c("1", "2"), c("Varón", "Mujer"))
d$nivel <- as.numeric(d$nivel)

faltan <- colSums(is.na(d))
print(data.frame(faltan, porcentaje = 100 * faltan / nrow(d)))
combinaciones <- sort(table(apply(is.na(d), 1, function(x) paste(names(d)[x], collapse = "; "))), decreasing = TRUE)
print(combinaciones)
# Little (1988): si quienes dejaron huecos distintos tienen la misma media. Las medias y covarianzas con huecos (algoritmo EM) son las de lavaan.
num <- names(d)[sapply(d, function(x) is.numeric(x) && length(unique(na.omit(x))) > 1)]
if (length(num) > 1 && anyNA(d[num])) {
  z <- as.data.frame(scale(d[num]))
  z <- z[rowSums(!is.na(z)) > 0, ]
  names(z) <- paste0("z", seq_along(z))
  u <- lavInspect(lavCor(z, missing = "ml", output = "fit", se = "none"), "sampstat")
  mu <- as.numeric(u$mean)
  S <- matrix(as.numeric(u$cov), ncol(z))
  little <- c(ji2 = 0, gl = -ncol(z))
  for (filas in split(seq_len(nrow(z)), apply(is.na(z), 1, paste, collapse = ""))) {
    o <- !is.na(unlist(z[filas[1], ]))
    e <- colMeans(z[filas, o, drop = FALSE]) - mu[o]
    little <- little + c(length(filas) * sum(e * solve(S[o, o], e)), sum(o))
  }
  p_little <- pchisq(little[[1]], little[[2]], lower.tail = FALSE)
  print(c(little, p = p_little))
}
# Quienes dejaron un hueco frente a quienes no, en todo lo demás.
comparaciones <- do.call(rbind, lapply(names(d)[faltan >= 2 & faltan <= nrow(d) - 2], function(v) do.call(rbind, lapply(setdiff(names(d), v), function(w) {
  hueco <- is.na(d[[v]])
  a <- na.omit(d[[w]][hueco])
  b <- na.omit(d[[w]][!hueco])
  if (length(a) < 2 || length(b) < 2 || length(unique(c(as.character(a), as.character(b)))) < 2) return(NULL)
  p <- if (is.numeric(a)) t.test(a, b)$p.value else suppressWarnings(chisq.test(table(hueco, droplevels(d[[w]])), correct = FALSE)$p.value)
  data.frame(falta = v, comparada = w, p = p)
}))))
if (!is.null(comparaciones)) {
  comparaciones$p_holm <- p.adjust(comparaciones$p, "holm")
  print(comparaciones[order(comparaciones$p), ])
}
