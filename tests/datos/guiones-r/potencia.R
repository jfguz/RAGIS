# RAGIS X.Y.Z · potencia
# Paquetes que hacen falta (una sola vez):
# install.packages(c("pwr"))
faltan <- Filter(function(x) !requireNamespace(x, quietly = TRUE), c("pwr"))
if (length(faltan)) stop("Faltan paquetes de R. Ejecuta esto una vez: install.packages(c(", paste0('"', faltan, '"', collapse = ", "), "))", call. = FALSE)
library(pwr)

# El total sale de la z de Fisher, como en RAGIS; pwr usa una aproximación algo distinta y puede pedir una persona menos.
total <- c()
for (pw in c(.80, .90, .95)) {
  r <- tryCatch(pwr.r.test(r = 0.3, sig.level = 0.05, power = pw), error = function(e) list(n = 0, v = 0))   # con un efecto enorme, pwr no encuentra una n
  print(r)
  total[paste0(100 * pw, " %")] <- max(4, ceiling(((qnorm(1 - 0.05 / 2) + qnorm(pw)) / atanh(0.3))^2 + 3))
}
cat("Personas en total, según la potencia:\n")
print(total)
