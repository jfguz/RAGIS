# Prueba: meta-descartes
# Hecho con RAGIS X.Y.Z. Comprueba cada cifra con su artículo antes de publicar.
# Paquetes que hacen falta (una sola vez):
# install.packages(c("metafor"))
faltan <- Filter(function(x) !requireNamespace(x, quietly = TRUE), c("metafor"))
if (length(faltan)) stop("Faltan paquetes de R. Ejecuta esto una vez: install.packages(c(", paste0('"', faltan, '"', collapse = ", "), "))", call. = FALSE)
library(metafor)

d <- data.frame(
  estudio = c("G1", "G2", "G3", "G4", "Varianza cero", "Error negativo con intervalo", "Al revés"),
  est = c(1.2, 0.8, 1.9, 1.1, 2, 1.4, 2),
  li = c(NA, NA, NA, NA, NA, 0.9, 3),
  ls = c(NA, NA, NA, NA, NA, 1.9, 1),
  ee = c(0.3, 0.25, 0.4, 0.5, 0, -1, NA),
  a = c(NA, NA, NA, NA, NA, NA, NA),
  b = c(NA, NA, NA, NA, NA, NA, NA),
  c = c(NA, NA, NA, NA, NA, NA, NA),
  d = c(NA, NA, NA, NA, NA, NA, NA)
)
# No entran, como en RAGIS. Si completas alguno en los datos de arriba, quita su fila de aquí:
#   5. Varianza cero: el error estándar es 0 (varianza cero): no se puede ponderar; metafor también lo rechaza
#   7. Al revés: el intervalo no contiene la estimación
d <- d[-c(5, 7), ]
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
