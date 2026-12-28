# RAGIS X.Y.Z · fiabilidad
# Paquetes que hacen falta (una sola vez):
# install.packages(c("psych"))
faltan <- Filter(function(x) !requireNamespace(x, quietly = TRUE), c("psych"))
if (length(faltan)) stop("Faltan paquetes de R. Ejecuta esto una vez: install.packages(c(", paste0('"', faltan, '"', collapse = ", "), "))", call. = FALSE)
if (!file.exists("datos.csv")) stop("No encuentro datos.csv. Ponlo junto a este guion y, en RStudio, elige Session > Set Working Directory > To Source File Location.", call. = FALSE)
library(psych)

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

inv <- c("v_tem_4")
d[inv] <- 6 - d[inv]
alfa <- alpha(d)
print(alfa)
# omega con las cargas de un solo factor, en las unidades de los ítems, como la suma que se usa. psych::omega(d, nfactors = 1) da otra: estandariza los ítems y da la vuelta por su cuenta a los que cargan en negativo.
f <- factanal(d, 1)
carga <- f$loadings[, 1] * ifelse(sum(f$loadings[, 1]) < 0, -1, 1)
print(carga)
de <- sapply(d, sd)
omega_ml <- sum(carga * de)^2 / (sum(carga * de)^2 + sum(f$uniquenesses * de^2))
cat("omega =", omega_ml, "\n")
