# Prueba: meta-varias-del-mismo
# Hecho con RAGIS X.Y.Z. Comprueba cada cifra con su artículo antes de publicar.
# Paquetes que hacen falta (una sola vez):
# install.packages(c("metafor"))
faltan <- Filter(function(x) !requireNamespace(x, quietly = TRUE), c("metafor"))
if (length(faltan)) stop("Faltan paquetes de R. Ejecuta esto una vez: install.packages(c(", paste0('"', faltan, '"', collapse = ", "), "))", call. = FALSE)
library(metafor)

d <- data.frame(
  estudio = c("Artículo 1, resultado 1", "Artículo 1, resultado 2", "Artículo 1, resultado 3", "Artículo 2, resultado 4", "Artículo 2, resultado 5", "Artículo 3, resultado 6", "Artículo 4, resultado 7", "Artículo 4, resultado 8", "Artículo 5, resultado 9", "Sin error típico"),
  est = c(0.42, 0.55, 0.31, 0.08, 0.19, 0.61, -0.05, 0.12, 0.27, 0.3),
  li = c(NA, NA, NA, NA, NA, NA, NA, NA, NA, NA),
  ls = c(NA, NA, NA, NA, NA, NA, NA, NA, NA, NA),
  ee = c(0.11, 0.13, 0.12, 0.15, 0.16, 0.2, 0.14, 0.14, 0.09, NA),
  a = c(NA, NA, NA, NA, NA, NA, NA, NA, NA, NA),
  b = c(NA, NA, NA, NA, NA, NA, NA, NA, NA, NA),
  c = c(NA, NA, NA, NA, NA, NA, NA, NA, NA, NA),
  d = c(NA, NA, NA, NA, NA, NA, NA, NA, NA, NA),
  de_que_estudio = c(1, 1, 1, 4, 4, 6, 7, 7, 9, 9)
)
# No entran, como en RAGIS. Si completas alguno en los datos de arriba, quita su fila de aquí:
#   10. Sin error típico: falta el error estándar o el intervalo
d <- d[-c(10), ]
if (nrow(d) < 2) stop("Hacen falta al menos 2 estudios con datos completos.", call. = FALSE)

# con su error típico o, si no lo da, con su intervalo de confianza al 95 %
d$yi <- d$est
d$vi <- ifelse(!is.na(d$ee) & d$ee > 0, d$ee, (d$ls - d$li) / (2 * qnorm(.975)))^2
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

# hay varias filas de un mismo estudio: error típico robusto por estudio, que no las supone independientes
robusta <- robust(rma(yi, vi, data = d, slab = estudio, method = "DL"), cluster = de_que_estudio)
print(robusta)
print(predict(robusta))
