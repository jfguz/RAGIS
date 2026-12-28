# RAGIS X.Y.Z · mediacion
# Paquetes que hacen falta (una sola vez):
# install.packages(c("lavaan"))
faltan <- Filter(function(x) !requireNamespace(x, quietly = TRUE), c("lavaan"))
if (length(faltan)) stop("Faltan paquetes de R. Ejecuta esto una vez: install.packages(c(", paste0('"', faltan, '"', collapse = ", "), "))", call. = FALSE)
if (!file.exists("datos.csv")) stop("No encuentro datos.csv. Ponlo junto a este guion y, en RStudio, elige Session > Set Working Directory > To Source File Location.", call. = FALSE)
library(lavaan)

d <- read.csv("datos.csv", colClasses = "character", check.names = FALSE, encoding = "UTF-8", na.strings = "")
d <- d[c("antes", "apoyo.social", "Satisfacción vital", "Edad (años)", "Centro")]
names(d) <- c("antes", "apoyo.social", "Satisfacci_n_vital", "Edad__a_os_", "Centro")
# Las categorías, en el orden de RAGIS: el de sus códigos, igual en cualquier equipo.
en_orden <- function(x) {
  u <- sort(unique(x), method = "radix")
  if (all(grepl("^-?[0-9]+([.][0-9]+)?$", u))) u <- u[order(as.numeric(u))]   # 1, 2, 10
  factor(x, levels = u)
}
d$antes <- as.numeric(d$antes)
d$apoyo.social <- as.numeric(d$apoyo.social)
d$Satisfacci_n_vital <- as.numeric(d$Satisfacci_n_vital)
d$Edad__a_os_ <- as.numeric(d$Edad__a_os_)
d$Centro <- en_orden(d$Centro)
d <- droplevels(na.omit(d))
cat("Filas completas:", nrow(d), "\n")

# Las covariables, con las categorías en columnas de 0 y 1 frente a la primera:
cov <- data.frame(model.matrix(~ Edad__a_os_ + Centro, data = d)[, -1, drop = FALSE])
print(names(cov))
names(cov) <- paste0("cov", seq_along(cov))
d <- cbind(d[c("antes", "apoyo.social", "Satisfacci_n_vital")], cov)
mas <- paste0(" + ", names(cov), collapse = "")
modelo <- paste0('
  apoyo.social ~ a*antes', mas, '
  Satisfacci_n_vital ~ c1*antes + b*apoyo.social', mas, '
  indirecto := a*b
  total := c1 + a*b
')
set.seed(20260101)
m <- sem(modelo, data = d, se = "bootstrap", bootstrap = 1000)
print(parameterEstimates(m, boot.ci.type = "perc", standardized = TRUE))
# El intervalo de a*b sale de remuestras al azar: con otro generador cambia un poco. Los errores y las p de a, b, c y c' que enseña RAGIS son los de la regresión:
camino <- function(formula, v) {
  r <- lm(as.formula(formula), data = d)
  c(summary(r)$coefficients[v, ], confint(r)[v, ])
}
caminos <- rbind(
  a = camino(paste0("apoyo.social ~ antes", mas), "antes"),
  b = camino(paste0("Satisfacci_n_vital ~ antes + apoyo.social", mas), "apoyo.social"),
  "c (total)" = camino(paste0("Satisfacci_n_vital ~ antes", mas), "antes"),
  "c' (directo)" = camino(paste0("Satisfacci_n_vital ~ antes + apoyo.social", mas), "antes")
)
print(caminos)
