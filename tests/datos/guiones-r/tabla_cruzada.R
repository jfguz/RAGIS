# RAGIS X.Y.Z · tabla_cruzada
# Paquetes que hacen falta (una sola vez):
# install.packages(c("effectsize"))
faltan <- Filter(function(x) !requireNamespace(x, quietly = TRUE), c("effectsize"))
if (length(faltan)) stop("Faltan paquetes de R. Ejecuta esto una vez: install.packages(c(", paste0('"', faltan, '"', collapse = ", "), "))", call. = FALSE)
if (!file.exists("datos.csv")) stop("No encuentro datos.csv. Ponlo junto a este guion y, en RStudio, elige Session > Set Working Directory > To Source File Location.", call. = FALSE)
library(effectsize)

d <- read.csv("datos.csv", colClasses = "character", check.names = FALSE, encoding = "UTF-8", na.strings = "")
d <- d[c("código", "Resultado")]
names(d) <- c("c_digo", "Resultado")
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
d$c_digo <- en_orden(d$c_digo)
levels(d$c_digo) <- rotular(levels(d$c_digo), c("1", "2", "3"), c("Otro", "Otro", "Ninguno"))
d$Resultado <- en_orden(d$Resultado)
d <- droplevels(na.omit(d))
cat("Filas completas:", nrow(d), "\n")

t <- table(d$c_digo, d$Resultado)
print(addmargins(t))
print(round(100 * prop.table(t, 1), 1))   # % por filas
x <- chisq.test(t, correct = FALSE)
print(x)
print(x$stdres)
print(cramers_v(t, adjust = FALSE))
if (all(dim(t) == 2)) {
  fisher <- fisher.test(t)
  print(fisher)
  # La OR de RAGIS es la de la muestra (con 0.5 en cada casilla si hay algún cero); la de fisher.test es la condicional.
  o <- t + if (any(t == 0)) .5 else 0
  razon <- exp(log(o[1, 1] * o[2, 2] / (o[1, 2] * o[2, 1])) + c(OR = 0, li = -1, ls = 1) * 1.96 * sqrt(sum(1 / o)))
  print(razon)
} else if (mean(x$expected < 5) > .2 || min(x$expected) < 1) {
  # Casillas con pocos casos: p por simulación. Cambia un poco con la semilla.
  set.seed(20260101)
  print(chisq.test(t, simulate.p.value = TRUE, B = 9999))
}
