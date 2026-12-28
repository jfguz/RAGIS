# RAGIS X.Y.Z · precision

margen <- 4 / 100
esperado <- 30 / 100
N <- 1500
confianza <- c("90 %" = .90, "95 %" = .95, "99 %" = .99)
respuestas <- sapply(confianza, function(k) {
  n0 <- qnorm(.5 + k / 2)^2 * esperado * (1 - esperado) / margen^2 * 1.6   # Cochran
  max(2, ceiling(n0 / (1 + (n0 - 1) / N)))
})
print(respuestas)
print(ceiling(respuestas / (1 - 35 / 100)))   # invitaciones
