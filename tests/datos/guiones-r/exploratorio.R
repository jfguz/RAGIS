# RAGIS X.Y.Z · exploratorio
# Paquetes que hacen falta (una sola vez):
# install.packages(c("psych", "GPArotation"))
faltan <- Filter(function(x) !requireNamespace(x, quietly = TRUE), c("psych", "GPArotation"))
if (length(faltan)) stop("Faltan paquetes de R. Ejecuta esto una vez: install.packages(c(", paste0('"', faltan, '"', collapse = ", "), "))", call. = FALSE)
if (!file.exists("datos.csv")) stop("No encuentro datos.csv. Ponlo junto a este guion y, en RStudio, elige Session > Set Working Directory > To Source File Location.", call. = FALSE)
library(psych)
library(GPArotation)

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

kmo <- KMO(d)
print(kmo)
print(cortest.bartlett(cor(d), n = nrow(d)))
# Análisis paralelo: el corte sale de datos al azar. Si un valor propio queda justo en el límite, aquí puede salir un factor más o menos que en RAGIS.
set.seed(20260101)
k <- fa.parallel(d, fa = "pc", quant = .95, n.iter = 300)
q <- 2
f <- fa(d, nfactors = q, rotate = "none", fm = "ml")
# varimax() de R se para antes de llegar al máximo (las cargas cambian en la segunda cifra); con esta tolerancia sí llega, como RAGIS.
if (q > 1) f$loadings <- structure(GPArotation::Varimax(unclass(f$loadings), normalize = TRUE, eps = 1e-8, maxit = 10000)$loadings, class = "loadings")
print(f$loadings, cutoff = .3, sort = TRUE)
print(f$communality)
