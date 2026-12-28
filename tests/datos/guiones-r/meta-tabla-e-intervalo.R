# Prueba: meta-tabla-e-intervalo
# Hecho con RAGIS X.Y.Z. Comprueba cada cifra con su artículo antes de publicar.
# Paquetes que hacen falta (una sola vez):
# install.packages(c("metafor"))
faltan <- Filter(function(x) !requireNamespace(x, quietly = TRUE), c("metafor"))
if (length(faltan)) stop("Faltan paquetes de R. Ejecuta esto una vez: install.packages(c(", paste0('"', faltan, '"', collapse = ", "), "))", call. = FALSE)
library(metafor)

d <- data.frame(
  estudio = c("Con los dos", "Solo tabla", "Con un cero", "Solo intervalo", "Tabla a medias", "Fuera del intervalo"),
  est = c(0.9, NA, NA, 0.62, 0.7, 3),
  li = c(0.5, NA, NA, 0.41, 0.4, 0.5),
  ls = c(1.6, NA, NA, 0.94, 1.2, 1.5),
  ee = c(NA, NA, NA, NA, NA, NA),
  a = c(12, 7, 0, NA, 9, NA),
  b = c(38, 53, 25, NA, NA, NA),
  c = c(20, 15, 4, NA, NA, NA),
  d = c(30, 44, 21, NA, NA, NA)
)
# No entran, como en RAGIS. Si completas alguno en los datos de arriba, quita su fila de aquí:
#   6. Fuera del intervalo: el intervalo no contiene la estimación
d <- d[-c(6), ]
if (nrow(d) < 2) stop("Hacen falta al menos 2 estudios con datos completos.", call. = FALSE)

# del intervalo de confianza al 95 %, en logaritmos
d$yi <- log(d$est)
d$vi <- ((log(d$ls) - log(d$li)) / (2 * qnorm(.975)))^2
# de su tabla de 2 × 2, que manda sobre el intervalo; con 0.5 en cada casilla si hay algún cero
t <- escalc(measure = "OR", ai = a, bi = b, ci = c, di = d, data = d)
d$yi <- ifelse(is.na(t$yi), d$yi, t$yi)
d$vi <- ifelse(is.na(t$vi), d$vi, t$vi)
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
forest(m, atransf = exp, header = TRUE)
if (m$k > 2) {
  prediccion <- predict(m, transf = exp)   # con el intervalo de predicción
  print(prediccion)
  sin_uno <- leave1out(m, transf = exp)
  print(sin_uno)
  funnel(m)
  if (diff(range(m$vi)) > 1e-9 && diff(range(m$yi)) > 1e-9) {
    egger <- regtest(m, model = "lm")   # Egger: con menos de 10 estudios dice poco
    print(egger)
  }
} else {
  print(predict(m, transf = exp))
}
