# RAGIS X.Y.Z · ecuaciones
# Paquetes que hacen falta (una sola vez):
# install.packages(c("lavaan"))
faltan <- Filter(function(x) !requireNamespace(x, quietly = TRUE), c("lavaan"))
if (length(faltan)) stop("Faltan paquetes de R. Ejecuta esto una vez: install.packages(c(", paste0('"', faltan, '"', collapse = ", "), "))", call. = FALSE)
if (!file.exists("datos.csv")) stop("No encuentro datos.csv. Ponlo junto a este guion y, en RStudio, elige Session > Set Working Directory > To Source File Location.", call. = FALSE)
library(lavaan)

d <- read.csv("datos.csv", colClasses = "character", check.names = FALSE, encoding = "UTF-8", na.strings = "")
d <- d[c("Ítem 1", "Ítem 2", "Ítem 3", "Ítem 4", "Ítem 5", "Ítem 6", "Ítem 7", "Ítem 8", "Edad (años)", "Satisfacción vital")]
names(d) <- c("v_tem_1", "v_tem_2", "v_tem_3", "v_tem_4", "v_tem_5", "v_tem_6", "v_tem_7", "v_tem_8", "Edad__a_os_", "Satisfacci_n_vital")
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
d$Edad__a_os_ <- as.numeric(d$Edad__a_os_)
d$Satisfacci_n_vital <- as.numeric(d$Satisfacci_n_vital)
d <- droplevels(na.omit(d))
cat("Filas completas:", nrow(d), "\n")

# Apoyo_percibido: Apoyo percibido
modelo <- '
  Apoyo_percibido =~ v_tem_1 + v_tem_2 + v_tem_3 + v_tem_4
  F2 =~ v_tem_5 + v_tem_6 + v_tem_7 + v_tem_8
  F2 ~ a*Apoyo_percibido + p10*Edad__a_os_
  Satisfacci_n_vital ~ b*F2 + p12*Apoyo_percibido
  Apoyo_percibido ~~ Edad__a_os_
  ind := (a*b)
  efecto1 := a*b
  efecto2 := a*b + p12
  efecto3 := p10*b
'
m <- sem(modelo, data = d, estimator = "MLR", fixed.x = FALSE)
print(summary(m, fit.measures = TRUE, standardized = TRUE, rsquare = TRUE))
estandar <- standardizedSolution(m)
print(estandar)
indices <- fitMeasures(m)
print(head(sort(residuals(m, type = "cor.bentler")$cov[lower.tri(diag(length(lavNames(m))))], decreasing = TRUE), 5))
