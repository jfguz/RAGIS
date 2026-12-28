# RAGIS X.Y.Z · invarianza
# Paquetes que hacen falta (una sola vez):
# install.packages(c("lavaan"))
faltan <- Filter(function(x) !requireNamespace(x, quietly = TRUE), c("lavaan"))
if (length(faltan)) stop("Faltan paquetes de R. Ejecuta esto una vez: install.packages(c(", paste0('"', faltan, '"', collapse = ", "), "))", call. = FALSE)
if (!file.exists("datos.csv")) stop("No encuentro datos.csv. Ponlo junto a este guion y, en RStudio, elige Session > Set Working Directory > To Source File Location.", call. = FALSE)
library(lavaan)

d <- read.csv("datos.csv", colClasses = "character", check.names = FALSE, encoding = "UTF-8", na.strings = "")
d <- d[c("sexo", "Ítem 1", "Ítem 2", "Ítem 3", "Ítem 4", "Ítem 5", "Ítem 6", "Ítem 7", "Ítem 8")]
names(d) <- c("sexo", "v_tem_1", "v_tem_2", "v_tem_3", "v_tem_4", "v_tem_5", "v_tem_6", "v_tem_7", "v_tem_8")
# Las categorías, en el orden de RAGIS: el de sus códigos, igual en cualquier equipo.
en_orden <- function(x) {
  u <- sort(unique(x), method = "radix")
  if (all(grepl("^-?[0-9]+([.][0-9]+)?$", u))) u <- u[order(as.numeric(u))]   # 1, 2, 10
  factor(x, levels = u)
}
# Dos códigos con la misma etiqueta siguen siendo dos categorías.
rotular <- function(x, codigos, rotulos) {
  i <- match(x, codigos)
  make.unique(ifelse(is.na(i), x, rotulos[i]), sep = " ")
}
d$sexo <- en_orden(d$sexo)
levels(d$sexo) <- rotular(levels(d$sexo), c("1", "2"), c("Varón", "Mujer"))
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

# Red_social: Red social
d <- droplevels(d[!is.na(d$sexo), ])
modelo <- '
  Apoyo =~ v_tem_1 + v_tem_2 + v_tem_3 + v_tem_4
  Red_social =~ v_tem_5 + v_tem_6 + v_tem_7 + v_tem_8
'
libres <- c("Apoyo =~ v_tem_2", "v_tem_2 ~ 1", "v_tem_7 ~ 1")   # invarianza parcial
configural <- cfa(modelo, data = d, group = "sexo", group.label = levels(d$sexo), std.lv = TRUE, estimator = "ML", missing = "ml")
metrica <- cfa(modelo, data = d, group = "sexo", group.label = levels(d$sexo), std.lv = TRUE, estimator = "ML", missing = "ml", group.equal = c("loadings"), group.partial = libres)
escalar <- cfa(modelo, data = d, group = "sexo", group.label = levels(d$sexo), std.lv = TRUE, estimator = "ML", missing = "ml", group.equal = c("loadings", "intercepts"), group.partial = libres)
estricta <- cfa(modelo, data = d, group = "sexo", group.label = levels(d$sexo), std.lv = TRUE, estimator = "ML", missing = "ml", group.equal = c("loadings", "intercepts", "residuals"), group.partial = libres)
pasos <- list(configural = configural, metrica = metrica, escalar = escalar, estricta = estricta)
indices <- sapply(pasos, fitMeasures)
print(round(indices[grep("^(chisq|df|pvalue|cfi|rmsea|srmr)", rownames(indices)), ], 3))
comparacion <- lavTestLRT(configural, metrica, escalar, estricta)
print(comparacion)
# Las medias de los factores frente al primer grupo, en desviaciones típicas de ese grupo.
medias <- subset(parameterEstimates(escalar), op == "~1" & lhs %in% lavNames(escalar, "lv"))
print(medias)
