# RAGIS X.Y.Z · ancova
# Paquetes que hacen falta (una sola vez):
# install.packages(c("sandwich", "lmtest"))
faltan <- Filter(function(x) !requireNamespace(x, quietly = TRUE), c("sandwich", "lmtest"))
if (length(faltan)) stop("Faltan paquetes de R. Ejecuta esto una vez: install.packages(c(", paste0('"', faltan, '"', collapse = ", "), "))", call. = FALSE)
if (!file.exists("datos.csv")) stop("No encuentro datos.csv. Ponlo junto a este guion y, en RStudio, elige Session > Set Working Directory > To Source File Location.", call. = FALSE)
library(sandwich)
library(lmtest)

d <- read.csv("datos.csv", colClasses = "character", check.names = FALSE, encoding = "UTF-8", na.strings = "")
d <- d[c("después", "antes", "clase")]
names(d) <- c("despu_s", "antes", "clase")
# Las categorías, en el orden de RAGIS: el de sus códigos, igual en cualquier equipo.
en_orden <- function(x) {
  u <- sort(unique(x), method = "radix")
  if (all(grepl("^-?[0-9]+([.][0-9]+)?$", u))) u <- u[order(as.numeric(u))]   # 1, 2, 10
  factor(x, levels = u)
}
d$despu_s <- as.numeric(d$despu_s)
d$antes <- as.numeric(d$antes)
d$clase <- en_orden(d$clase)
d <- droplevels(na.omit(d))
cat("Filas completas:", nrow(d), "\n")

# Un grupo con un solo caso no se puede comparar.
d <- droplevels(d[ave(seq_len(nrow(d)), d$clase, FUN = length) > 1, ])
y <- d$despu_s
x <- d$antes - mean(d$antes)   # centrada: la constante es la media ajustada
g <- d$clase
robusta <- function(m) vcovHC(m, type = "HC3")
print(aggregate(cbind(x + mean(d$antes), y) ~ g, FUN = function(v) c(n = length(v), M = mean(v), DE = sd(v))))
m <- lm(y ~ x + g)
V <- robusta(m)
ancova <- waldtest(lm(y ~ x), m, vcov = V)
print(ancova)
print(coeftest(m, vcov. = V))
antes <- coeftest(m, vcov. = V)["x", 3]^2
suma <- drop1(m)[["Sum of Sq"]]
eta2p <- c(antes = suma[2], grupo = suma[3]) / (c(suma[2], suma[3]) + deviance(m))
print(eta2p)
# Medias ajustadas: el modelo otra vez, con cada grupo como referencia.
ajustadas <- t(sapply(levels(g), function(k) {
  r <- lm(y ~ x + relevel(g, k))
  c(coeftest(r, vcov. = robusta(r))[1, 1:2], coefci(r, vcov. = robusta(r))[1, ])
}))
print(ajustadas)
junta <- sigma(lm(y ~ g))
pares <- do.call(rbind, combn(levels(g), 2, simplify = FALSE, FUN = function(k) {
  r <- lm(y ~ x + relevel(g, k[1]))
  i <- 2 + match(k[2], setdiff(levels(g), k[1]))
  data.frame(par = paste(rev(k), collapse = " - "), dif = coef(r)[[i]], li = coefci(r, vcov. = robusta(r))[i, 1], ls = coefci(r, vcov. = robusta(r))[i, 2], p = coeftest(r, vcov. = robusta(r))[i, 4], d = coef(r)[[i]] / junta)
}))
pares$p_holm <- p.adjust(pares$p, "holm")
print(pares)
# Que lo de antes pese igual en todos los grupos. Si no, una sola media ajustada los resume mal.
distintas <- lm(y ~ x * g)
pendientes <- waldtest(m, distintas, vcov = robusta(distintas))
print(pendientes)
print(bptest(m))
