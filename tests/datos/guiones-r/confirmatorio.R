# RAGIS X.Y.Z · confirmatorio
# Paquetes que hacen falta (una sola vez):
# install.packages(c("lavaan"))
faltan <- Filter(function(x) !requireNamespace(x, quietly = TRUE), c("lavaan"))
if (length(faltan)) stop("Faltan paquetes de R. Ejecuta esto una vez: install.packages(c(", paste0('"', faltan, '"', collapse = ", "), "))", call. = FALSE)
if (!file.exists("datos.csv")) stop("No encuentro datos.csv. Ponlo junto a este guion y, en RStudio, elige Session > Set Working Directory > To Source File Location.", call. = FALSE)
library(lavaan)

d <- read.csv("datos.csv", colClasses = "character", check.names = FALSE, encoding = "UTF-8", na.strings = "")
d <- d[c("Ítem 1", "Ítem 2", "Ítem 3", "Ítem 4", "Ítem 5", "Ítem 6", "Ítem 7", "Ítem 8")]
names(d) <- c("v_tem_1", "v_tem_2", "v_tem_3", "v_tem_4", "v_tem_5", "v_tem_6", "v_tem_7", "v_tem_8")
d$v_tem_1[d$v_tem_1 %in% c("99")] <- NA
d$v_tem_1 <- as.numeric(d$v_tem_1)
d$v_tem_2[d$v_tem_2 %in% c("99")] <- NA
d$v_tem_2 <- as.numeric(d$v_tem_2)
d$v_tem_3[d$v_tem_3 %in% c("99")] <- NA
d$v_tem_3 <- as.numeric(d$v_tem_3)
d$v_tem_4[d$v_tem_4 %in% c("99")] <- NA
d$v_tem_4 <- as.numeric(d$v_tem_4)
d$v_tem_5[d$v_tem_5 %in% c("99")] <- NA
d$v_tem_5 <- as.numeric(d$v_tem_5)
d$v_tem_6[d$v_tem_6 %in% c("99")] <- NA
d$v_tem_6 <- as.numeric(d$v_tem_6)
d$v_tem_7[d$v_tem_7 %in% c("99")] <- NA
d$v_tem_7 <- as.numeric(d$v_tem_7)
d$v_tem_8[d$v_tem_8 %in% c("99")] <- NA
d$v_tem_8 <- as.numeric(d$v_tem_8)
d <- droplevels(na.omit(d))
cat("Filas completas:", nrow(d), "\n")

# v_nimo: Ánimo
modelo <- '
  v_nimo =~ v_tem_1 + v_tem_2 + v_tem_3 + v_tem_4
  Apoyo =~ v_tem_5 + v_tem_6 + v_tem_7 + v_tem_8
'
m <- cfa(modelo, data = d, std.lv = TRUE)
print(summary(m, fit.measures = TRUE, standardized = TRUE, rsquare = TRUE))
estandar <- standardizedSolution(m)
cargas <- estandar[estandar$op == "=~", ]
print(cargas)
# Fiabilidad compuesta y varianza media extraída (AVE) de cada factor:
fiabilidad <- do.call(rbind, lapply(split(abs(cargas$est.std), factor(cargas$lhs, unique(cargas$lhs))), function(l) data.frame(compuesta = sum(l)^2 / (sum(l)^2 + sum(1 - l^2)), AVE = mean(l^2))))
print(fiabilidad)
print(round(resid(m, type = "cor.bollen")$cov, 3))

# Con ítems de pocas opciones (hasta 5) es preferible tratarlos como ordinales. Solo se calcula si ninguno tiene más de 7 valores distintos.
if (all(sapply(d, function(x) length(unique(x))) <= 7)) {
  o <- cfa(modelo, data = d, std.lv = TRUE, ordered = TRUE, estimator = "WLSMV")
  print(summary(o, fit.measures = TRUE, standardized = TRUE))
}
