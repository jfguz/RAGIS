# RAGIS X.Y.Z · correlaciones
# Paquetes que hacen falta (una sola vez):
# install.packages(c("psych"))
faltan <- Filter(function(x) !requireNamespace(x, quietly = TRUE), c("psych"))
if (length(faltan)) stop("Faltan paquetes de R. Ejecuta esto una vez: install.packages(c(", paste0('"', faltan, '"', collapse = ", "), "))", call. = FALSE)
if (!file.exists("datos.csv")) stop("No encuentro datos.csv. Ponlo junto a este guion y, en RStudio, elige Session > Set Working Directory > To Source File Location.", call. = FALSE)
library(psych)

d <- read.csv("datos.csv", colClasses = "character", check.names = FALSE, encoding = "UTF-8", na.strings = "")
d <- d[c("Satisfacción vital", "Edad (años)", "apoyo.social")]
names(d) <- c("Satisfacci_n_vital", "Edad__a_os_", "apoyo.social")
d$Satisfacci_n_vital <- as.numeric(d$Satisfacci_n_vital)
d$Edad__a_os_ <- as.numeric(d$Edad__a_os_)
d$apoyo.social <- as.numeric(d$apoyo.social)

# Una fila con un solo dato no entra en ningún par.
d <- d[rowSums(!is.na(d)) >= 2, ]
print(sapply(d, function(x) c(M = mean(x, na.rm = TRUE), DE = sd(x, na.rm = TRUE))))
r <- corr.test(d, method = "spearman", adjust = "holm")
print(r, short = FALSE)
# Los intervalos de RAGIS son los de Bonett y Wright (2000); los de corr.test son los de Fisher, pensados para Pearson, y salen más estrechos.
bonett_wright <- do.call(rbind, combn(names(d), 2, simplify = FALSE, FUN = function(k) {
  x <- na.omit(d[k])
  rs <- cor(x[[1]], x[[2]], method = "spearman")
  z <- atanh(max(-.999999, min(.999999, rs)))
  e <- qnorm(.975) * sqrt((1 + rs^2 / 2) / (nrow(x) - 3))
  data.frame(par = paste(k, collapse = " - "), n = nrow(x), rs = rs, li = tanh(z - e), ls = tanh(z + e))
}))
print(bonett_wright)
