# RAGIS X.Y.Z · varios_grupos
# Paquetes que hacen falta (una sola vez):
# install.packages(c("effectsize"))
faltan <- Filter(function(x) !requireNamespace(x, quietly = TRUE), c("effectsize"))
if (length(faltan)) stop("Faltan paquetes de R. Ejecuta esto una vez: install.packages(c(", paste0('"', faltan, '"', collapse = ", "), "))", call. = FALSE)
if (!file.exists("datos.csv")) stop("No encuentro datos.csv. Ponlo junto a este guion y, en RStudio, elige Session > Set Working Directory > To Source File Location.", call. = FALSE)
library(effectsize)

d <- read.csv("datos.csv", colClasses = "character", check.names = FALSE, encoding = "UTF-8", na.strings = "")
d <- d[c("puntos", "clase")]
names(d) <- c("puntos", "clase")
# Las categorías, en el orden de RAGIS: el de sus códigos, igual en cualquier equipo.
en_orden <- function(x) {
  u <- sort(unique(x), method = "radix")
  if (all(grepl("^-?[0-9]+([.][0-9]+)?$", u))) u <- u[order(as.numeric(u))]   # 1, 2, 10
  factor(x, levels = u)
}
d$puntos <- as.numeric(d$puntos)
d$clase <- en_orden(d$clase)
d <- droplevels(na.omit(d))
cat("Filas completas:", nrow(d), "\n")

# Un grupo con un solo caso no se puede comparar.
d <- droplevels(d[ave(d$puntos, d$clase, FUN = length) > 1, ])
print(aggregate(puntos ~ clase, data = d, FUN = function(x) c(n = length(x), M = mean(x), DE = sd(x), mediana = median(x))))
w <- oneway.test(puntos ~ clase, data = d)
print(w)
x <- unname(w$parameter[1] * (w$statistic - 1))
omega2_welch <- max(0, x / (x + nrow(d)))
cat("omega2 (F de Welch) =", omega2_welch, "\n")
m <- aov(puntos ~ clase, data = d)
print(summary(m))
print(eta_squared(m, partial = FALSE))
print(omega_squared(m, partial = FALSE))
print(kruskal.test(puntos ~ clase, data = d))
print(rank_eta_squared(puntos ~ clase, data = d, ci = NULL))
pares <- do.call(rbind, combn(levels(d$clase), 2, simplify = FALSE, FUN = function(k) {
  a <- d$puntos[d$clase == k[1]]
  b <- d$puntos[d$clase == k[2]]
  w <- t.test(a, b)
  data.frame(par = paste(k, collapse = " - "), dif = mean(a) - mean(b), li = w$conf.int[1], ls = w$conf.int[2], p = w$p.value, g = hedges_g(a, b, ci = NULL)$Hedges_g)
}))
pares$p_holm <- p.adjust(pares$p, "holm")
print(pares)
desvio <- abs(d$puntos - ave(d$puntos, d$clase, FUN = median))
levene <- oneway.test(desvio ~ d$clase, var.equal = TRUE)   # Levene, center = median
print(levene)
