# RAGIS X.Y.Z · pareado
# Paquetes que hacen falta (una sola vez):
# install.packages(c("effectsize"))
faltan <- Filter(function(x) !requireNamespace(x, quietly = TRUE), c("effectsize"))
if (length(faltan)) stop("Faltan paquetes de R. Ejecuta esto una vez: install.packages(c(", paste0('"', faltan, '"', collapse = ", "), "))", call. = FALSE)
if (!file.exists("datos.csv")) stop("No encuentro datos.csv. Ponlo junto a este guion y, en RStudio, elige Session > Set Working Directory > To Source File Location.", call. = FALSE)
library(effectsize)

d <- read.csv("datos.csv", colClasses = "character", check.names = FALSE, encoding = "UTF-8", na.strings = "")
d <- d[c("ronda 1", "ronda 2")]
names(d) <- c("ronda_1", "ronda_2")
d$ronda_1 <- as.numeric(d$ronda_1)
d$ronda_2 <- as.numeric(d$ronda_2)
d <- droplevels(na.omit(d))
cat("Filas completas:", nrow(d), "\n")

print(t.test(d$ronda_2, d$ronda_1, paired = TRUE))
print(hedges_g(d$ronda_2, d$ronda_1, paired = TRUE))
# Wilcoxon: sin las diferencias que son cero, y redondeando lo que añade la coma flotante (52.3 - 50.1 no es 2.2 exacto), que rompe empates.
# p exacta hasta 50 casos sin empates ni ceros, y hasta 13 con ellos; si no, la aproximada sin corrección de continuidad.
dif <- round((d$ronda_2 - d$ronda_1) / max(abs(c(d$ronda_1, d$ronda_2))), 12)
x <- dif[dif != 0]
rangos <- rank(abs(x))
W <- min(sum(rangos[x > 0]), sum(rangos[x < 0]))
limpio <- length(x) == length(dif) && !anyDuplicated(abs(x))
if (!limpio && length(dif) <= 13) {
  sumas <- as.matrix(expand.grid(rep(list(0:1), length(x)))) %*% rangos   # todas las combinaciones de signos
  p_w <- min(1, 2 * mean(sumas <= W + 1e-9))
} else {
  p_w <- wilcox.test(x, exact = limpio && length(x) <= 50, correct = FALSE)$p.value
}
cat("Wilcoxon: W =", W, " p =", p_w, "\n")
