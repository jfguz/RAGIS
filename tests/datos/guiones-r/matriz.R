# Metaanálisis de «ansiedad/depresión: "2020" » con metafor. Antes de ejecutarlo, revisa en el CSV cada efecto contra su artículo:
# un metaanálisis solo tiene sentido si todas las filas miden lo mismo.
# Paquetes que hacen falta (una sola vez):
# install.packages(c("metafor"))
faltan <- Filter(function(x) !requireNamespace(x, quietly = TRUE), c("metafor"))
if (length(faltan)) stop("Faltan paquetes de R. Ejecuta esto una vez: install.packages(c(", paste0('"', faltan, '"', collapse = ", "), "))", call. = FALSE)
library(metafor)

archivo <- "ansiedad/depresión: \"2020\"\n-metafor.csv"
# el navegador cambia algunos signos al guardar (/ : " …): si no está con ese nombre, vale el que haya en la carpeta
if (!file.exists(archivo)) archivo <- list.files(pattern = "-metafor.*[.]csv$")
if (length(archivo) != 1) stop("En esta carpeta tiene que estar el CSV para metafor de esta matriz, y solo ese. En RStudio, elige Session > Set Working Directory > To Source File Location.", call. = FALSE)
d <- read.csv(archivo, fileEncoding = "UTF-8-BOM", na.strings = "")
if (!nrow(d)) stop("El CSV no tiene ningún tamaño del efecto.", call. = FALSE)

analizar <- function(que, x, vuelta) {
  cat("\n===", que, "·", nrow(x), "estudios\n")
  if (nrow(x) < 2) return(cat("Hacen falta al menos 2.\n"))
  m <- rma(yi, vi, data = x, slab = estudio, method = "REML", test = "knha")
  if (sqrt(m$s2w) < 1e-7) m <- rma(yi, vi, data = x, slab = estudio, method = "REML")   # todos los efectos son iguales
  print(m)                              # I2, tau2, Q
  print(predict(m, transf = vuelta))    # efecto medio, IC 95 % e intervalo de predicción
  forest(m, atransf = vuelta, header = TRUE)
  if (nrow(x) >= 10) { funnel(m); print(regtest(m, model = "lm")) }
  invisible(m)
}

# 1) Correlaciones: r de Pearson con su n (transformación z de Fisher)
es_r <- d$medida %in% "r" & !is.na(d$ri) & !is.na(d$ni) & abs(d$ri) < 1 & d$ni > 3
if (any(es_r)) m_r <- analizar("r", escalc(measure = "ZCOR", ri = ri, ni = ni, data = d[es_r, ]), transf.ztor)

# 2) Razones (OR, RR, HR) con su intervalo de confianza al 95 %: logaritmo y error típico
es_razon <- d$medida %in% c("OR", "RR", "HR") & !is.na(d$li) & !is.na(d$ls) & d$li < d$ls
d$vi <- NA_real_
d$yi[es_razon] <- log(d$valor[es_razon])
d$vi[es_razon] <- ((log(d$ls[es_razon]) - log(d$li[es_razon])) / (2 * qnorm(.975)))^2
m_razon <- list()
for (que in unique(d$medida[es_razon])) m_razon[[que]] <- analizar(que, d[es_razon & d$medida %in% que, ], exp)

# 3) Lo que no entra: sin n o sin intervalo, o medidas que piden más datos (una d o una g, el tamaño de cada grupo)
if (any(!es_r & !es_razon)) { cat("\n=== No entran\n"); print(d[!es_r & !es_razon, c("estudio", "medida", "efecto_original")], row.names = FALSE) }
