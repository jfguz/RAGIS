# RAGIS X.Y.Z · porcentajes
if (!file.exists("datos.csv")) stop("No encuentro datos.csv. Ponlo junto a este guion y, en RStudio, elige Session > Set Working Directory > To Source File Location.", call. = FALSE)

d <- read.csv("datos.csv", colClasses = "character", check.names = FALSE, encoding = "UTF-8", na.strings = "")
d <- d[c("Centro", "nivel")]
names(d) <- c("Centro", "nivel")
# Las categorías, en el orden de RAGIS: el de sus códigos, igual en cualquier equipo.
en_orden <- function(x) {
  u <- sort(unique(x), method = "radix")
  if (all(grepl("^-?[0-9]+([.][0-9]+)?$", u))) u <- u[order(as.numeric(u))]   # 1, 2, 10
  factor(x, levels = u)
}
d$Centro <- en_orden(d$Centro)
d$nivel <- as.numeric(d$nivel)

# El intervalo de Wilson es el de prop.test sin corrección, con las personas que valdrían lo mismo elegidas una a una.
porcentajes <- lapply(d, function(x) {
  t <- table(x)
  n <- sum(t)
  efectiva <- n / 1.5 * (900 - 1) / (900 - n)
  ic <- t(sapply(c(t), function(k) if (is.finite(efectiva)) prop.test(k / n * efectiva, efectiva, correct = FALSE)$conf.int else c(k, k) / n))
  data.frame(n = c(t), porcentaje = 100 * c(t) / n, li = 100 * ic[, 1], ls = 100 * ic[, 2])
})
print(porcentajes)
