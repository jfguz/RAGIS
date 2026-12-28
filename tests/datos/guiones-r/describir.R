# RAGIS X.Y.Z · describir
# Paquetes que hacen falta (una sola vez):
# install.packages(c("psych"))
faltan <- Filter(function(x) !requireNamespace(x, quietly = TRUE), c("psych"))
if (length(faltan)) stop("Faltan paquetes de R. Ejecuta esto una vez: install.packages(c(", paste0('"', faltan, '"', collapse = ", "), "))", call. = FALSE)
if (!file.exists("datos.csv")) stop("No encuentro datos.csv. Ponlo junto a este guion y, en RStudio, elige Session > Set Working Directory > To Source File Location.", call. = FALSE)
library(psych)

d <- read.csv("datos.csv", colClasses = "character", check.names = FALSE, encoding = "UTF-8", na.strings = "")
d <- d[c("Satisfacción vital", "Edad (años)", "Centro", "sexo")]
names(d) <- c("Satisfacci_n_vital", "Edad__a_os_", "Centro", "sexo")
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
d$Centro <- en_orden(d$Centro)
d$sexo <- en_orden(d$sexo)
levels(d$sexo) <- rotular(levels(d$sexo), c("1", "2"), c("Varón", "Mujer"))

num <- d[c("Satisfacci_n_vital", "Edad__a_os_")]
resumen <- describe(num, quant = c(.25, .75), type = 2)
print(resumen)
intervalos <- do.call(rbind, lapply(num, function(x) {
  y <- x[!is.na(x)]
  e <- if (length(y) > 1) qt(.975, length(y) - 1) * sd(y) / sqrt(length(y)) else NA
  data.frame(perdidos = sum(is.na(x)), li = mean(y) - e, ls = mean(y) + e)
}))
print(intervalos)
print(table(d$Centro, useNA = "ifany")); print(round(100 * prop.table(table(d$Centro)), 1))
print(table(d$sexo, useNA = "ifany")); print(round(100 * prop.table(table(d$sexo)), 1))
