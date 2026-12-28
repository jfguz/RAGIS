# RAGIS X.Y.Z · medidas_repetidas
# Paquetes que hacen falta (una sola vez):
# install.packages(c("effectsize"))
faltan <- Filter(function(x) !requireNamespace(x, quietly = TRUE), c("effectsize"))
if (length(faltan)) stop("Faltan paquetes de R. Ejecuta esto una vez: install.packages(c(", paste0('"', faltan, '"', collapse = ", "), "))", call. = FALSE)
if (!file.exists("datos.csv")) stop("No encuentro datos.csv. Ponlo junto a este guion y, en RStudio, elige Session > Set Working Directory > To Source File Location.", call. = FALSE)
library(effectsize)

d <- read.csv("datos.csv", colClasses = "character", check.names = FALSE, encoding = "UTF-8", na.strings = "")
d <- d[c("Ítem 1", "Ítem 2", "Ítem 3", "Ítem 4")]
names(d) <- c("v_tem_1", "v_tem_2", "v_tem_3", "v_tem_4")
d$v_tem_1[d$v_tem_1 %in% c("99")] <- NA
d$v_tem_1 <- as.numeric(d$v_tem_1)
d$v_tem_2[d$v_tem_2 %in% c("99")] <- NA
d$v_tem_2 <- as.numeric(d$v_tem_2)
d$v_tem_3[d$v_tem_3 %in% c("99")] <- NA
d$v_tem_3 <- as.numeric(d$v_tem_3)
d$v_tem_4[d$v_tem_4 %in% c("99")] <- NA
d$v_tem_4 <- as.numeric(d$v_tem_4)
d <- droplevels(na.omit(d))
cat("Filas completas:", nrow(d), "\n")

Z <- as.matrix(d)
k <- ncol(Z)
print(data.frame(n = nrow(Z), M = colMeans(Z), DE = apply(Z, 2, sd), mediana = apply(Z, 2, median)))
# La F sin corregir y con Greenhouse-Geisser y Huynh-Feldt.
a <- anova(lm(Z ~ 1), X = ~1, test = "Spherical")
print(a)
# Mauchly, en contrastes ya hechos: mauchly.test(m, X = ~1) da una p algo distinta (cuarta cifra) porque en un término usa el número de medidas en lugar del de contrastes.
contrastes <- contr.helmert(k)
contrastes <- sweep(contrastes, 2, sqrt(colSums(contrastes^2)), "/")
V <- cov(Z %*% contrastes)
epsilon_gg <- sum(diag(V))^2 / ((k - 1) * sum(V^2))
cat("epsilon (Greenhouse-Geisser) =", epsilon_gg, "\n")
esfericidad <- tryCatch(mauchly.test(lm(Z %*% contrastes ~ 1)), error = function(e) conditionMessage(e))
print(esfericidad)
largo <- data.frame(y = c(Z), persona = factor(rep(seq_len(nrow(Z)), k)), momento = factor(rep(seq_len(k), each = nrow(Z))))
m <- aov(y ~ momento + Error(persona / momento), data = largo)
print(eta_squared(m))
print(eta_squared(m, generalized = TRUE))
friedman <- friedman.test(Z)
print(friedman)
cat("W (Kendall) =", friedman$statistic / (nrow(Z) * (k - 1)), "\n")
pares <- do.call(rbind, combn(k, 2, simplify = FALSE, FUN = function(i) {
  dif <- Z[, i[2]] - Z[, i[1]]
  if (max(dif) - min(dif) < 1e-12 * max(abs(Z))) return(data.frame(par = paste(colnames(Z)[rev(i)], collapse = " - "), dif = mean(dif), li = NA, ls = NA, p = NA, gz = NA))
  w <- t.test(dif)
  data.frame(par = paste(colnames(Z)[rev(i)], collapse = " - "), dif = mean(dif), li = w$conf.int[1], ls = w$conf.int[2], p = w$p.value, gz = hedges_g(dif, ci = NULL)$Hedges_g)
}))
pares$p_holm <- p.adjust(pares$p, "holm")
print(pares)
plot(colMeans(Z), type = "b", pch = 19, xaxt = "n", xlab = "", ylab = "Media")
axis(1, at = seq_len(k), labels = colnames(Z))
