# RAGIS X.Y.Z · potencia
# Paquetes que hacen falta (una sola vez):
# install.packages(c("pwr"))
faltan <- Filter(function(x) !requireNamespace(x, quietly = TRUE), c("pwr"))
if (length(faltan)) stop("Faltan paquetes de R. Ejecuta esto una vez: install.packages(c(", paste0('"', faltan, '"', collapse = ", "), "))", call. = FALSE)
library(pwr)

# n es por grupo.
total <- c()
for (pw in c(.80, .90, .95)) {
  r <- tryCatch(pwr.t.test(d = 0.5, sig.level = 0.001, power = pw, type = "two.sample"), error = function(e) list(n = 0, v = 0))   # con un efecto enorme, pwr no encuentra una n
  print(r)
  total[paste0(100 * pw, " %")] <- max(4, 2 * ceiling(r$n))
}
cat("Personas en total, según la potencia:\n")
print(total)
