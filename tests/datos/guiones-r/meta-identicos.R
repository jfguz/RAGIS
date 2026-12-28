# Prueba: meta-identicos
# Hecho con RAGIS X.Y.Z. Comprueba cada cifra con su artículo antes de publicar.
# Paquetes que hacen falta (una sola vez):
# install.packages(c("metafor"))
faltan <- Filter(function(x) !requireNamespace(x, quietly = TRUE), c("metafor"))
if (length(faltan)) stop("Faltan paquetes de R. Ejecuta esto una vez: install.packages(c(", paste0('"', faltan, '"', collapse = ", "), "))", call. = FALSE)
library(metafor)

d <- data.frame(
  estudio = c("I1", "I2", "I3"),
  r = c(0.3, 0.3, 0.3),
  n = c(40, 90, 160)
)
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
  prediccion <- predict(m, transf = transf.ztor, predtype = "riley")   # con el intervalo de predicción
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
