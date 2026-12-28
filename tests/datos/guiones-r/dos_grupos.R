# RAGIS X.Y.Z · dos_grupos
# Paquetes que hacen falta (una sola vez):
# install.packages(c("effectsize"))
faltan <- Filter(function(x) !requireNamespace(x, quietly = TRUE), c("effectsize"))
if (length(faltan)) stop("Faltan paquetes de R. Ejecuta esto una vez: install.packages(c(", paste0('"', faltan, '"', collapse = ", "), "))", call. = FALSE)
if (!file.exists("datos.csv")) stop("No encuentro datos.csv. Ponlo junto a este guion y, en RStudio, elige Session > Set Working Directory > To Source File Location.", call. = FALSE)
library(effectsize)

d <- read.csv("datos.csv", colClasses = "character", check.names = FALSE, encoding = "UTF-8", na.strings = "")
d <- d[c("Satisfacción vital", "Resultado")]
names(d) <- c("Satisfacci_n_vital", "Resultado")
# Las categorías, en el orden de RAGIS: el de sus códigos, igual en cualquier equipo.
en_orden <- function(x) {
  u <- sort(unique(x), method = "radix")
  if (all(grepl("^-?[0-9]+([.][0-9]+)?$", u))) u <- u[order(as.numeric(u))]   # 1, 2, 10
  factor(x, levels = u)
}
d$Satisfacci_n_vital <- as.numeric(d$Satisfacci_n_vital)
d$Resultado <- en_orden(d$Resultado)
d <- droplevels(na.omit(d))
cat("Filas completas:", nrow(d), "\n")

print(aggregate(Satisfacci_n_vital ~ Resultado, data = d, FUN = function(x) c(n = length(x), M = mean(x), DE = sd(x), mediana = median(x))))
print(t.test(Satisfacci_n_vital ~ Resultado, data = d))
print(hedges_g(Satisfacci_n_vital ~ Resultado, data = d))
# p exacta si un grupo tiene 8 casos o menos y no hay empates; si no, la aproximada.
exacta <- min(table(d$Resultado)) <= 8 && !anyDuplicated(d$Satisfacci_n_vital)
print(wilcox.test(Satisfacci_n_vital ~ Resultado, data = d, exact = exacta))
print(rank_biserial(Satisfacci_n_vital ~ Resultado, data = d))
desvio <- abs(d$Satisfacci_n_vital - ave(d$Satisfacci_n_vital, d$Resultado, FUN = median))
levene <- oneway.test(desvio ~ d$Resultado, var.equal = TRUE)   # Levene, center = median
print(levene)
