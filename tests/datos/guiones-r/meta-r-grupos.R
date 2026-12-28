# Prueba: meta-r-grupos
# Hecho con RAGIS X.Y.Z. Comprueba cada cifra con su artículo antes de publicar.
# Paquetes que hacen falta (una sola vez):
# install.packages(c("metafor"))
faltan <- Filter(function(x) !requireNamespace(x, quietly = TRUE), c("metafor"))
if (length(faltan)) stop("Faltan paquetes de R. Ejecuta esto una vez: install.packages(c(", paste0('"', faltan, '"', collapse = ", "), "))", call. = FALSE)
library(metafor)

d <- data.frame(
  estudio = c("Lee, 2010", "Núñez, 2012", "Estudio 3", "Lee, 2010", "Díaz, 2015", "Ramos, 2016", "Sosa, 2018", "Vega, 2020", "Ibarra, 2021"),
  r = c(0.31, 0.12, 0.45, 0.27, 0.05, 0.52, 0.22, 0.38, 0.19),
  n = c(120, 85, 60, 210, 44, 3, 150, 96, 77),
  grupo = c("Adultos", "Adultos", "Niñez", "Niñez", "Adultos", "Adultos", "Mayores", "Niñez", NA),
  moderador = c(34.5, 41.2, 9.8, 11.1, 52, 33, NA, 12.4, 60.3),
  de_que_estudio = c(1, 2, 3, 1, 5, 6, 7, 8, 9)
)
# No entran, como en RAGIS. Si completas alguno en los datos de arriba, quita su fila de aquí:
#   6. Ramos, 2016: n debe ser mayor que 3
d <- d[-c(6), ]
if (nrow(d) < 2) stop("Hacen falta al menos 2 estudios con datos completos.", call. = FALSE)

d <- escalc(measure = "ZCOR", ri = r, ni = n, data = d)
d <- as.data.frame(d)
class(d) <- "data.frame"   # sin esto, una columna que se llame n o r cambia lo que hace d[filas, ]

# REML con intervalo de Knapp-Hartung. Si todos los efectos son iguales, ese intervalo tendría anchura cero: se da el normal.
ajustar <- function(x) {
  if (nrow(x) < 2) return(rma(yi, vi, data = x, slab = estudio, method = "FE"))
  m <- rma(yi, vi, data = x, slab = estudio, method = "REML", test = "knha")
  if (sqrt(m$s2w) < 1e-7) rma(yi, vi, data = x, slab = estudio, method = "REML") else m
}

m <- ajustar(d)
print(m)
heterogeneidad <- confint(m)   # los límites de tau^2 e I^2
print(heterogeneidad)
forest(m, atransf = transf.ztor, header = TRUE)
if (m$k > 2) {
  prediccion <- predict(m, transf = transf.ztor)   # con el intervalo de predicción
  print(prediccion)
  sin_uno <- leave1out(m, transf = transf.ztor)
  print(sin_uno)
  funnel(m)
  if (diff(range(m$vi)) > 1e-9 && diff(range(m$yi)) > 1e-9) {
    egger <- regtest(m, model = "lm")   # Egger: con menos de 10 estudios dice poco
    print(egger)
  }
} else {
  print(predict(m, transf = transf.ztor))
}

# hay varias filas de un mismo estudio: error típico robusto por estudio, que no las supone independientes
robusta <- robust(rma(yi, vi, data = d, slab = estudio, method = "REML"), cluster = de_que_estudio)   # sin Knapp-Hartung: robust() sumaría los dos ajustes
print(robusta)
print(predict(robusta, transf = transf.ztor))

# Edad: cada grupo con su media, y si las medias difieren (con su error típico sin el ajuste de Knapp-Hartung)
g <- lapply(split(d, factor(d$grupo, unique(d$grupo))), ajustar)
g <- g[!is.na(names(g))]
for (x in names(g)) { cat("\n", x, "\n"); print(g[[x]]); print(predict(g[[x]], transf = transf.ztor)) }
if (length(g) > 1) {
  comp <- data.frame(grupo = names(g), est = sapply(g, function(x) as.numeric(coef(x))), ee = sapply(g, function(x) 1 / sqrt(sum(1 / (x$vi + x$tau2)))))
  entre <- rma(est, sei = ee, mods = ~ grupo, data = comp, method = "FE")
  print(entre)
}

# metarregresión: Edad "media". Hacen falta 4 estudios con su cifra, y que no sea la misma en todos.
cifras <- d$moderador[!is.na(d$moderador)]
if (length(cifras) > 3 && length(unique(cifras)) > 1) {
  mr <- rma(yi, vi, mods = ~ moderador, data = d, method = "REML", test = "knha")
  print(mr)
  regplot(mr, transf = transf.ztor, xlab = "Edad  media ")
}
