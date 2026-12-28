# RAGIS X.Y.Z · lineal
# Paquetes que hacen falta (una sola vez):
# install.packages(c("sandwich", "lmtest"))
faltan <- Filter(function(x) !requireNamespace(x, quietly = TRUE), c("sandwich", "lmtest"))
if (length(faltan)) stop("Faltan paquetes de R. Ejecuta esto una vez: install.packages(c(", paste0('"', faltan, '"', collapse = ", "), "))", call. = FALSE)
if (!file.exists("datos.csv")) stop("No encuentro datos.csv. Ponlo junto a este guion y, en RStudio, elige Session > Set Working Directory > To Source File Location.", call. = FALSE)
library(sandwich)
library(lmtest)

d <- read.csv("datos.csv", colClasses = "character", check.names = FALSE, encoding = "UTF-8", na.strings = "")
d <- d[c("Satisfacción vital", "Edad (años)", "Centro")]
names(d) <- c("Satisfacci_n_vital", "Edad__a_os_", "Centro")
# Las categorías, en el orden de RAGIS: el de sus códigos, igual en cualquier equipo.
en_orden <- function(x) {
  u <- sort(unique(x), method = "radix")
  if (all(grepl("^-?[0-9]+([.][0-9]+)?$", u))) u <- u[order(as.numeric(u))]   # 1, 2, 10
  factor(x, levels = u)
}
d$Satisfacci_n_vital <- as.numeric(d$Satisfacci_n_vital)
d$Edad__a_os_ <- as.numeric(d$Edad__a_os_)
d$Centro <- en_orden(d$Centro)
d <- droplevels(na.omit(d))
cat("Filas completas:", nrow(d), "\n")

m <- lm(Satisfacci_n_vital ~ Edad__a_os_ + Centro, data = d)
print(summary(m))
# Errores típicos robustos (HC3): son los que enseña RAGIS.
V <- vcovHC(m, type = "HC3")
print(waldtest(m, vcov = V))
print(coeftest(m, vcov. = V))
print(coefci(m, vcov. = V))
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
