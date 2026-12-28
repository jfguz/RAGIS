# Prueba: meta-medias
# Hecho con RAGIS X.Y.Z. Comprueba cada cifra con su artículo antes de publicar.
# Paquetes que hacen falta (una sola vez):
# install.packages(c("metafor"))
faltan <- Filter(function(x) !requireNamespace(x, quietly = TRUE), c("metafor"))
if (length(faltan)) stop("Faltan paquetes de R. Ejecuta esto una vez: install.packages(c(", paste0('"', faltan, '"', collapse = ", "), "))", call. = FALSE)
library(metafor)

d <- data.frame(
  estudio = c("M1", "M2", "Con d", "DE cero", "M4"),
  di = c(NA, NA, 0.41, NA, NA),
  m1 = c(24.1, 21.3, 1, 3, 19),
  de1 = c(4.2, 5, 1, 0, 3.1),
  n1 = c(30, 45, 30, 20, 12),
  m2 = c(22, 20.9, 9, 2, 17.2),
  de2 = c(3.9, 4.4, 1, 1, 3.6),
  n2 = c(28, 41, 33, 20, 14)
)
# No entran, como en RAGIS. Si completas alguno en los datos de arriba, quita su fila de aquí:
#   4. DE cero: falta DE 1 (mayor que 0)
d <- d[-c(4), ]
if (nrow(d) < 2) stop("Hacen falta al menos 2 estudios con datos completos.", call. = FALSE)

# d de Cohen dada, o calculada con las medias y las desviaciones
d$di <- ifelse(is.na(d$di), (d$m1 - d$m2) / sqrt(((d$n1 - 1) * d$de1^2 + (d$n2 - 1) * d$de2^2) / (d$n1 + d$n2 - 2)), d$di)
d <- escalc(measure = "SMD", di = di, n1i = n1, n2i = n2, data = d)
d <- as.data.frame(d)
class(d) <- "data.frame"   # sin esto, una columna que se llame n o r cambia lo que hace d[filas, ]

# DerSimonian-Laird, con intervalo normal
ajustar <- function(x) {
  if (nrow(x) < 2) return(rma(yi, vi, data = x, slab = estudio, method = "FE"))
  rma(yi, vi, data = x, slab = estudio, method = "DL")
}

m <- ajustar(d)
print(m)
heterogeneidad <- confint(m)   # los límites de tau^2 e I^2
print(heterogeneidad)
forest(m, header = TRUE)
if (m$k > 2) {
  prediccion <- predict(m, predtype = "riley")   # con el intervalo de predicción
  print(prediccion)
  sin_uno <- leave1out(m)
  print(sin_uno)
  funnel(m)
  if (diff(range(m$vi)) > 1e-9 && diff(range(m$yi)) > 1e-9) {
    egger <- regtest(m, model = "lm")   # Egger: con menos de 10 estudios dice poco
    print(egger)
  }
} else {
  print(predict(m))
}
